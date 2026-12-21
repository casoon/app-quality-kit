/**
 * CDP/motion/rendering orchestration for the AQK Playwright scenario runner.
 */
import { firstLine } from "./helpers.mjs";
import {
  HIDDEN_OPACITY,
  PAUSE_PATTERN,
  RAF_WINDOW_MS,
  REDUCED_DEFAULTS,
  collectCompositor,
  collectReducedMotion,
  evaluateCompositor,
  evaluateReducedMotion,
  markSeen,
} from "./motion-audit.mjs";
import {
  CDP_METRICS,
  DEFAULT_IDLE_MS,
  VIEWPORT_PRESETS,
  evaluateIdle,
  evaluateRendering,
} from "./motion-metrics.mjs";

const hasAllMetrics = (m) => m && CDP_METRICS.every((k) => k in m);
const auditGap = (what, e) => ({
  outcome: "not_checked",
  note: `${what} could not be measured: ${firstLine(e)}`,
});

export function createMotionRunner({ context, page, writeEvidence }) {
  const emulation = { reduced_motion: null, viewport: null, cpu_throttle: null };
  const idleWindows = []; // measured by `idle_wait` steps; `idle_budget` uses the last one
  let cdpPromise = null;
  let cdpBaseline = null; // CDP metrics at the start of the current document
  let renderingAtStepsEnd = null;

  /** One CDP session per run (Chromium only); `{ error }` when it cannot be had. */
  function getCdp() {
    cdpPromise ??= (async () => {
      try {
        const session = await context.newCDPSession(page);
        await session.send("Performance.enable");
        return { session };
      } catch (e) {
        return { error: firstLine(e) };
      }
    })();
    return cdpPromise;
  }

  async function sampleCdp() {
    const { session } = await getCdp();
    if (!session) return null;
    try {
      const { metrics } = await session.send("Performance.getMetrics");
      const all = Object.fromEntries(metrics.map((m) => [m.name, m.value]));
      return Object.fromEntries(CDP_METRICS.filter((k) => k in all).map((k) => [k, all[k]]));
    } catch {
      return null;
    }
  }

  async function readCollector() {
    return page.evaluate(
      () =>
        new Promise((resolve) =>
          (window.__aqk?.rawRaf ?? requestAnimationFrame)(() => {
            const s = window.__aqk;
            if (!s) return resolve(null);
            s.flush();
            resolve({
              now: performance.now(),
              raf: s.rafCount,
              loafSupported: s.loafSupported,
              shiftSupported: s.shiftSupported,
              loaf: s.loaf,
              shifts: s.shifts,
            });
          }),
        ),
    );
  }

  function runningAnimations() {
    return page.evaluate(() =>
      document
        .getAnimations()
        .filter((a) => a.playState === "running")
        .map((a) => {
          const t = a.effect && a.effect.getComputedTiming ? a.effect.getComputedTiming() : null;
          const el = a.effect && a.effect.target;
          return {
            type: a.constructor.name,
            name: a.animationName || a.transitionProperty || a.id || "",
            target: el && el.tagName ? el.tagName.toLowerCase() + (el.id ? `#${el.id}` : "") : null,
            infinite: t ? t.iterations === Infinity : false,
          };
        }),
    );
  }

  async function cdpSupport() {
    const c = await getCdp();
    return c.session ? { cdp: true } : { cdp: false, cdp_reason: c.error };
  }

  /** Observes `ms` without any input; the result is what `idle_budget` evaluates. */
  async function measureIdleWindow(ms) {
    const c0 = await readCollector();
    const cdp0 = await sampleCdp();
    await page.waitForTimeout(ms);
    const c1 = await readCollector();
    const cdp1 = await sampleCdp();
    const win =
      c0 && c1
        ? {
            duration_ms: c1.now - c0.now,
            raf_callbacks: c1.raf - c0.raf,
            animations: await runningAnimations(),
            loaf: c1.loaf.filter((f) => f.start_ms >= c0.now),
          }
        : null;
    return {
      window: win,
      cdp: { start: cdp0, end: cdp1 },
      support: { long_animation_frame: Boolean(c1?.loafSupported), ...(await cdpSupport()) },
    };
  }

  async function applyEmulation(v) {
    if (v == null || typeof v !== "object" || Array.isArray(v)) {
      throw new Error("emulate needs an object `value`: { reduced_motion, cpu_throttle, viewport }");
    }
    const unknown = Object.keys(v).filter((k) => !["reduced_motion", "cpu_throttle", "viewport"].includes(k));
    if (unknown.length) throw new Error(`emulate: unknown field(s) ${unknown.join(", ")}`);
    const notes = [];
    if (v.reduced_motion != null) {
      if (!["reduce", "no-preference"].includes(v.reduced_motion)) {
        throw new Error('reduced_motion must be "reduce" or "no-preference"');
      }
      await page.emulateMedia({ reducedMotion: v.reduced_motion });
      emulation.reduced_motion = v.reduced_motion;
    }
    if (v.viewport != null) {
      const vp = typeof v.viewport === "string" ? VIEWPORT_PRESETS[v.viewport] : v.viewport;
      if (!vp || !(vp.width > 0) || !(vp.height > 0)) {
        throw new Error('viewport must be "desktop", "mobile" or { width, height }');
      }
      await page.setViewportSize({ width: vp.width, height: vp.height });
      emulation.viewport = {
        preset: typeof v.viewport === "string" ? v.viewport : null,
        width: vp.width,
        height: vp.height,
      };
    }
    if (v.cpu_throttle != null) {
      if (typeof v.cpu_throttle !== "number" || !(v.cpu_throttle >= 1)) {
        throw new Error("cpu_throttle must be a number >= 1 (1 = no throttling)");
      }
      const c = await getCdp();
      if (c.session) {
        await c.session.send("Emulation.setCPUThrottlingRate", { rate: v.cpu_throttle });
        emulation.cpu_throttle = { requested: v.cpu_throttle, applied: true };
      } else {
        emulation.cpu_throttle = {
          requested: v.cpu_throttle,
          applied: false,
          reason: `no CDP session: ${c.error}`,
        };
        notes.push(
          `CPU throttling x${v.cpu_throttle} could not be applied (${emulation.cpu_throttle.reason}); budget assertions will be not_checked.`,
        );
      }
    }
    return notes;
  }

  async function scrollSweep(v) {
    const o = typeof v === "object" && v && !Array.isArray(v) ? v : {};
    const stepPx = o.step_px ?? 200;
    const pauseMs = o.pause_ms ?? 100;
    const cycles = o.cycles ?? 1;
    if (!(stepPx > 0) || !(pauseMs >= 0) || !Number.isInteger(cycles) || cycles < 1) {
      throw new Error("scroll_sweep: step_px > 0, pause_ms >= 0, cycles integer >= 1");
    }
    const maxY = () =>
      page.evaluate(() => Math.max(0, document.documentElement.scrollHeight - window.innerHeight));
    const goto = async (y) => {
      await page.evaluate((top) => window.scrollTo(0, top), y);
      await page.waitForTimeout(pauseMs);
    };
    let moves = 0;
    for (let c = 0; c < cycles; c++) {
      await goto(0);
      for (let y = stepPx; ; y += stepPx) {
        const max = await maxY();
        await goto(Math.min(y, max));
        if (y >= max || ++moves > 5000) break;
      }
      for (let y = (await maxY()) - stepPx; ; y -= stepPx) {
        await goto(Math.max(y, 0));
        if (y <= 0 || ++moves > 5000) break;
      }
    }
  }

  function sweepEvidence(cond, kind, result) {
    const name = `${kind.replace(/_/g, "-")}-${String(cond.id || kind).replace(/[^A-Za-z0-9._-]/g, "_")}.json`;
    return {
      outcome: result.outcome,
      note: result.note,
      evidence: [writeEvidence(name, JSON.stringify(result.report, null, 2))],
    };
  }

  /** Collector, CDP metrics and URL as they are now: the inputs of a `rendering_budget` check. */
  async function snapshotRendering() {
    return {
      c: await readCollector(),
      cdpEnd: await sampleCdp(),
      cdpStart: cdpBaseline,
      url: page.url(),
      cdpSupport: await cdpSupport(),
    };
  }

  async function captureStepsEnd() {
    renderingAtStepsEnd = await snapshotRendering();
  }

  async function evalRenderingBudget(cond) {
    const r = renderingAtStepsEnd ?? (await snapshotRendering());
    const c = r.c;
    if (!c) {
      return {
        outcome: "not_checked",
        note: "The page collector is not installed in this document, so rendering was not measured.",
      };
    }
    return sweepEvidence(
      cond,
      "rendering_budget",
      evaluateRendering({
        url: r.url,
        budgets: cond,
        support: {
          long_animation_frame: c.loafSupported,
          layout_shift: c.shiftSupported,
          ...r.cdpSupport,
        },
        loaf: c.loaf,
        shifts: c.shifts,
        cdp: { start: hasAllMetrics(r.cdpStart) ? r.cdpStart : null, end: r.cdpEnd },
        emulation,
      }),
    );
  }

  async function evalIdleBudget(cond) {
    const m = idleWindows.length
      ? idleWindows[idleWindows.length - 1]
      : await measureIdleWindow(cond.duration_ms ?? DEFAULT_IDLE_MS);
    return sweepEvidence(
      cond,
      "idle_budget",
      evaluateIdle({ url: page.url(), budgets: cond, emulation, ...m }),
    );
  }

  async function evalCompositorAudit(cond) {
    let data;
    try {
      data = await page.evaluate(collectCompositor);
    } catch (e) {
      return auditGap("The compositor audit", e);
    }
    return sweepEvidence(
      cond,
      "css_compositor_audit",
      evaluateCompositor({ url: page.url(), budgets: cond, emulation, data }),
    );
  }

  /**
   * Applies (or verifies) `prefers-reduced-motion: reduce`. A page decides at load time, so when the
   * emulation was not already active the page is reloaded under it; the emulation then stays active.
   */
  async function ensureReducedMotion() {
    const matches = () => page.evaluate(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
    const info = { applied_by_assertion: false, reloaded: false, media_matches: false };
    if (emulation.reduced_motion === "reduce" && (await matches())) {
      return { ...info, media_matches: true };
    }
    await page.emulateMedia({ reducedMotion: "reduce" });
    emulation.reduced_motion = "reduce";
    await page.reload({ waitUntil: "load" });
    return { applied_by_assertion: true, reloaded: true, media_matches: await matches() };
  }

  /** Scrolls through the page in half-viewport steps and records what was in view; ends at the top. */
  async function reducedMotionSweep(selector, pauseMs = 100) {
    await page.evaluate(() => {
      window.__aqkSeen = new Set();
    });
    const dims = () =>
      page.evaluate(() => ({
        max: Math.max(0, document.documentElement.scrollHeight - innerHeight),
        vh: innerHeight,
        sh: document.documentElement.scrollHeight,
      }));
    let positions = 0;
    let y = 0;
    let last = await dims();
    for (;;) {
      last = await dims();
      const top = Math.min(y, last.max);
      await page.evaluate((t) => window.scrollTo({ top: t, behavior: "instant" }), top);
      await page.waitForTimeout(pauseMs);
      await page.evaluate(markSeen, selector);
      positions++;
      if (top >= last.max || positions > 2000) break;
      y += Math.max(100, Math.round(last.vh * 0.5));
    }
    return { positions, scroll_height: last.sh, viewport_height: last.vh };
  }

  async function evalReducedMotionSafe(cond) {
    const options = {
      selector: cond.selector ?? REDUCED_DEFAULTS.selector,
      settle_ms: cond.settle_ms ?? REDUCED_DEFAULTS.settle_ms,
    };
    let reduced;
    try {
      reduced = await ensureReducedMotion();
    } catch (e) {
      return auditGap(
        "prefers-reduced-motion: reduce could not be applied, so reduced-motion behavior",
        e,
      );
    }
    if (!reduced.media_matches) {
      return {
        outcome: "not_checked",
        note: "prefers-reduced-motion: reduce is not reported by the page after emulation, so reduced-motion behavior was not measured.",
      };
    }
    let sweep;
    let data;
    let raf = null;
    try {
      sweep = await reducedMotionSweep(options.selector);
      await page.waitForTimeout(options.settle_ms);
      data = await page.evaluate(collectReducedMotion, {
        hidden_opacity: HIDDEN_OPACITY,
        pause_pattern: PAUSE_PATTERN,
      });
      const c0 = await readCollector();
      await page.waitForTimeout(RAF_WINDOW_MS);
      const c1 = await readCollector();
      if (c0 && c1) raf = { window_ms: Math.round(c1.now - c0.now), callbacks: c1.raf - c0.raf };
      await page.evaluate(() => window.scrollTo({ top: 0, behavior: "instant" }));
    } catch (e) {
      return auditGap("The reduced-motion check", e);
    }
    return sweepEvidence(
      cond,
      "reduced_motion_safe",
      evaluateReducedMotion({
        url: page.url(),
        budgets: cond,
        options,
        reduced,
        sweep,
        data,
        raf,
        emulation: { ...emulation },
      }),
    );
  }

  async function installBaselineHook() {
    // CDP metrics per document: baseline taken when the main frame commits a navigation.
    page.on("framenavigated", (f) => {
      if (f === page.mainFrame()) {
        sampleCdp().then((m) => {
          cdpBaseline = m;
        });
      }
    });
    await getCdp();
  }

  async function recordIdleWindow(ms) {
    idleWindows.push(await measureIdleWindow(ms));
  }

  return {
    applyEmulation,
    scrollSweep,
    recordIdleWindow,
    captureStepsEnd,
    installBaselineHook,
    evalRenderingBudget,
    evalIdleBudget,
    evalCompositorAudit,
    evalReducedMotionSafe,
  };
}
