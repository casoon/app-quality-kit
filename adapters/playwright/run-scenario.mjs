#!/usr/bin/env node
/**
 * AQK Playwright + axe-core scenario runner.
 *
 * Reads a scenario from AQK_SCENARIO_JSON, drives a Chromium browser against AQK_APP_URL
 * and writes CheckResult[] JSON to stdout (the contract `aqk` reads).
 *
 * Rules (AGENTS.md): never report `passed` without evaluating; whatever cannot be evaluated
 * here is `not_checked` with a note saying why.
 *
 * Environment:
 *   AQK_SCENARIO_JSON  scenario as JSON (required)
 *   AQK_APP_URL        base URL of the running web app (default http://localhost:1420)
 *   AQK_PROJECT_ROOT   project directory; evidence paths are written relative to it
 *   AQK_DRY_RUN=1      do not start a browser; everything is `not_checked`
 *   AQK_RECORD=1       record a video (Playwright `recordVideo`) and write an interaction trace
 *   AQK_RUN_ID         run id; evidence (axe JSON, screenshots) goes to <root>/.aqk/runs/<run id>/evidence/,
 *                      with AQK_RECORD the recording to <root>/.aqk/runs/<run id>/recording/
 *                      (`recording.webm`, `interaction-trace.json`). Without it: <root>/.aqk/runs/evidence/<scenario>/
 *   AQK_STEP_CACHE_JSON valid step cache entries as `{"<step number>": <concrete target>}` (validated by `aqk`);
 *                      a step tries its cached target first, see step-cache.mjs
 *   AQK_STEP_HOLD_MS   pause after each step while recording so the result is visible (default 700)
 *
 * Motion/rendering: `emulate`, `scroll_sweep` and `idle_wait` steps and `rendering_budget` / `idle_budget`
 * assertions (see motion-metrics.mjs); `reduced_motion_safe` / `css_compositor_audit` (see motion-audit.mjs). Their evidence JSON lands next to the other evidence.
 *
 * axe impact -> AQK severity: critical -> critical, serious -> major, moderate -> minor,
 * minor -> improvement.
 */
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { StaleCacheError, parseStepCache, performCacheFirst } from "./step-cache.mjs";
import {
  HIDDEN_OPACITY,
  PAUSE_PATTERN,
  RAF_WINDOW_MS,
  REDUCED_DEFAULTS,
  auditInitScript,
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
  installCollector,
} from "./motion-metrics.mjs";

const raw = process.env.AQK_SCENARIO_JSON;
if (!raw) {
  console.error("AQK_SCENARIO_JSON environment variable is required.");
  process.exit(1);
}

/** Replaces `{{fixture.<key>}}` in every string of steps and assertions (the CLI hands the scenario over unresolved). */
function resolveFixtures(node, fixtures) {
  if (typeof node === "string") {
    return node.replace(/\{\{fixture\.([^}]+)\}\}/g, (m, k) => (k in fixtures ? String(fixtures[k]) : m));
  }
  if (Array.isArray(node)) return node.map((n) => resolveFixtures(n, fixtures));
  if (node && typeof node === "object") {
    return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, resolveFixtures(v, fixtures)]));
  }
  return node;
}

const parsed = JSON.parse(raw);
const fixtureValues = parsed.fixtures ?? {};
const scenario = {
  ...parsed,
  steps: resolveFixtures(parsed.steps ?? [], fixtureValues),
  assertions: resolveFixtures(parsed.assertions ?? [], fixtureValues),
};
const category = scenario.category || "functional";
const adapterDir = dirname(fileURLToPath(import.meta.url));
const baseUrl = process.env.AQK_APP_URL || "http://localhost:1420";
const allowedHosts = (process.env.AQK_ALLOWED_HOSTS ??
  "localhost,127.0.0.1,::1,*.localhost,*.test").split(",").map((h) => h.trim().toLowerCase()).filter(Boolean);
const dryRun = process.env.AQK_DRY_RUN === "1";
const record = process.env.AQK_RECORD === "1";
const stepHoldMs = Number(process.env.AQK_STEP_HOLD_MS ?? 700);
const VIEWPORT = { width: 1280, height: 720 };
const steps = scenario.steps || [];
const assertions = scenario.assertions || [];

const IMPACT_TO_SEVERITY = {
  critical: "critical",
  serious: "major",
  moderate: "minor",
  minor: "improvement",
};

const MOTION_ASSERTIONS = ["rendering_budget", "idle_budget", "reduced_motion_safe", "css_compositor_audit"];
const needsMotion =
  steps.some((s) => s.action === "idle_wait") ||
  assertions.some((a) => a && typeof a === "object" && MOTION_ASSERTIONS.includes(a.type));

const stepId = (i) => `step-${String(i + 1).padStart(2, "0")}`;
const assertId = (a, i) => `assert-${typeof a === "string" ? a : a.id || i + 1}`;

function firstLine(e) {
  return String(e && e.message ? e.message : e).split("\n")[0];
}

const TYPED_ACTIONS = ["fill", "select", "upload"];

/** The action of a step for `aqk scenario extract`; typed values are never copied, only the fixture name. */
function stepRecord(s) {
  const rec = { action: s.action };
  if (s.target != null) rec.target = s.target;
  if (s.value != null) {
    const m = typeof s.value === "string" ? /^\{\{fixture\.([^{}]+)\}\}$/.exec(s.value) : null;
    if (m) rec.fixture = m[1];
    else if (!TYPED_ACTIONS.includes(s.action) && typeof s.value !== "object") rec.value = s.value;
  }
  return rec;
}

/** `extra`: `resolution` ("cache" | "scenario"), `reason`, or the `target` actually used. */
function stepResult(i, outcome, note, evidence = [], { target, ...extra } = {}) {
  const step = stepRecord(steps[i]);
  if (target != null) step.target = target;
  return {
    id: stepId(i),
    category,
    title: `Step ${i + 1}: ${steps[i].action}`,
    outcome,
    note,
    evidence,
    step,
    ...extra,
  };
}

function assertionResult(a, i, outcome, note, evidence = []) {
  const id = typeof a === "string" ? a : a.id || `assertion-${i + 1}`;
  const isA11y = typeof a === "object" && a.type === "a11y_no_violations";
  const isMotion = typeof a === "object" && MOTION_ASSERTIONS.includes(a.type);
  return {
    id: assertId(a, i),
    category: isA11y ? "accessibility" : isMotion ? "performance" : category,
    title: isA11y ? `axe-core accessibility check: ${id}` : `Assertion: ${id}`,
    outcome,
    note,
    evidence,
  };
}

function emit(results) {
  process.stdout.write(JSON.stringify(results, null, 2));
}

function allNotChecked(reason) {
  return [
    ...steps.map((_, i) => stepResult(i, "not_checked", reason)),
    ...assertions.map((a, i) => assertionResult(a, i, "not_checked", reason)),
  ];
}

if (dryRun) {
  const hasPw = existsSync(join(adapterDir, "node_modules", "@playwright", "test"));
  emit(
    allNotChecked(
      hasPw
        ? "Dry run requested (--dry-run / AQK_DRY_RUN=1); no browser session started."
        : "@playwright/test not installed in adapters/playwright (run `npm install` there to enable live execution); dry run.",
    ),
  );
  process.exit(0);
}

let chromium;
let AxeBuilder = null;
try {
  ({ chromium } = await import("@playwright/test"));
} catch {
  emit(allNotChecked("@playwright/test is not installed in adapters/playwright (run `npm install` there)."));
  process.exit(0);
}
try {
  AxeBuilder = (await import("@axe-core/playwright")).default;
} catch {
  // axe assertions become not_checked below
}

let browser;
try {
  browser = await chromium.launch();
} catch (e) {
  emit(
    allNotChecked(
      `Could not launch Chromium (run \`npx playwright install chromium\` in adapters/playwright): ${firstLine(e)}`,
    ),
  );
  process.exit(0);
}

const projectRoot = process.env.AQK_PROJECT_ROOT || process.cwd();

/** Relative upload paths are relative to the project's `.aqk/` directory (where fixtures live), else to the root. */
function resolveUploadPath(p) {
  if (isAbsolute(p)) return p;
  const inAqk = join(projectRoot, ".aqk", p);
  return existsSync(inAqk) ? inAqk : join(projectRoot, p);
}
const runDir = process.env.AQK_RUN_ID ? join(projectRoot, ".aqk", "runs", process.env.AQK_RUN_ID) : null;
const evidenceDir = runDir
  ? join(runDir, "evidence")
  : join(projectRoot, ".aqk", "runs", "evidence", scenario.id || "scenario");
const recordingDir = runDir ? join(runDir, "recording") : join(evidenceDir, "recording");
function writeEvidence(name, content) {
  mkdirSync(evidenceDir, { recursive: true });
  const p = join(evidenceDir, name);
  writeFileSync(p, content);
  return relative(projectRoot, p).split(sep).join("/");
}


// The video starts when the page is created; trace timestamps are relative to this moment.
const videoT0 = Date.now();
const context = await browser.newContext({
  viewport: VIEWPORT,
  ...(record ? { recordVideo: { dir: join(recordingDir, "tmp"), size: VIEWPORT } } : {}),
});
if (needsMotion) {
  await context.addInitScript(installCollector);
  await context.addInitScript({ content: auditInitScript() });
}
const page = await context.newPage();
const sinceStart = () => Date.now() - videoT0;
const consoleErrors = [];
page.on("console", (m) => {
  if (m.type() === "error") consoleErrors.push(m.text());
});
page.on("pageerror", (e) => consoleErrors.push(`Uncaught: ${firstLine(e)}`));

// ---- target resolution -------------------------------------------------------------------

function locateAll(target) {
  if (target == null) throw new Error("target required");
  if (typeof target === "string") return byLabelOrText(target);
  if (target.test_id) return page.getByTestId(target.test_id);
  if (target.selector) return page.locator(target.selector);
  if (target.role) {
    const name = target.label || target.text;
    return page.getByRole(target.role, name ? { name } : {});
  }
  if (target.label) return byLabelOrText(target.label);
  if (target.text) return page.getByText(target.text);
  throw new Error("empty target");
}

function byLabelOrText(s) {
  return page
    .getByLabel(s)
    .or(page.getByRole("button", { name: s }))
    .or(page.getByRole("link", { name: s }))
    .or(page.getByText(s, { exact: true }));
}

const locate = (target) => locateAll(target).first();

// ---- motion / rendering measurement -------------------------------------------------------

const emulation = { reduced_motion: null, viewport: null, cpu_throttle: null };
const idleWindows = []; // measured by `idle_wait` steps; `idle_budget` uses the last one
let cdpPromise = null;
let cdpBaseline = null; // CDP metrics at the start of the current document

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

const hasAllMetrics = (m) => m && CDP_METRICS.every((k) => k in m);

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
  return { window: win, cdp: { start: cdp0, end: cdp1 }, support: { long_animation_frame: Boolean(c1?.loafSupported), ...(await cdpSupport()) } };
}

async function applyEmulation(v) {
  if (v == null || typeof v !== "object" || Array.isArray(v)) {
    throw new Error("emulate needs an object `value`: { reduced_motion, cpu_throttle, viewport }");
  }
  const unknown = Object.keys(v).filter((k) => !["reduced_motion", "cpu_throttle", "viewport"].includes(k));
  if (unknown.length) throw new Error(`emulate: unknown field(s) ${unknown.join(", ")}`);
  const notes = [];
  if (v.reduced_motion != null) {
    if (!["reduce", "no-preference"].includes(v.reduced_motion)) throw new Error('reduced_motion must be "reduce" or "no-preference"');
    await page.emulateMedia({ reducedMotion: v.reduced_motion });
    emulation.reduced_motion = v.reduced_motion;
  }
  if (v.viewport != null) {
    const vp = typeof v.viewport === "string" ? VIEWPORT_PRESETS[v.viewport] : v.viewport;
    if (!vp || !(vp.width > 0) || !(vp.height > 0)) throw new Error('viewport must be "desktop", "mobile" or { width, height }');
    await page.setViewportSize({ width: vp.width, height: vp.height });
    emulation.viewport = { preset: typeof v.viewport === "string" ? v.viewport : null, width: vp.width, height: vp.height };
  }
  if (v.cpu_throttle != null) {
    if (typeof v.cpu_throttle !== "number" || !(v.cpu_throttle >= 1)) throw new Error("cpu_throttle must be a number >= 1 (1 = no throttling)");
    const c = await getCdp();
    if (c.session) {
      await c.session.send("Emulation.setCPUThrottlingRate", { rate: v.cpu_throttle });
      emulation.cpu_throttle = { requested: v.cpu_throttle, applied: true };
    } else {
      emulation.cpu_throttle = { requested: v.cpu_throttle, applied: false, reason: `no CDP session: ${c.error}` };
      notes.push(`CPU throttling x${v.cpu_throttle} could not be applied (${emulation.cpu_throttle.reason}); budget assertions will be not_checked.`);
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
  const maxY = () => page.evaluate(() => Math.max(0, document.documentElement.scrollHeight - window.innerHeight));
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

async function sweepEvidence(cond, kind, result) {
  const name = `${kind.replace(/_/g, "-")}-${String(cond.id || kind).replace(/[^A-Za-z0-9._-]/g, "_")}.json`;
  return { outcome: result.outcome, note: result.note, evidence: [writeEvidence(name, JSON.stringify(result.report, null, 2))] };
}

/** Collector, CDP metrics and URL as they are now: the inputs of a `rendering_budget` check. */
async function snapshotRendering() {
  return { c: await readCollector(), cdpEnd: await sampleCdp(), cdpStart: cdpBaseline, url: page.url(), cdpSupport: await cdpSupport() };
}

/**
 * Rendering as it was when the last step finished. Taken before the first assertion runs: assertions run code of
 * their own in the page (axe-core, the motion audits) and may reload it, and those frames are not the app's.
 */
let renderingAtStepsEnd = null;

async function evalRenderingBudget(cond) {
  const r = renderingAtStepsEnd ?? (await snapshotRendering());
  const c = r.c;
  if (!c) return { outcome: "not_checked", note: "The page collector is not installed in this document, so rendering was not measured." };
  return sweepEvidence(
    cond,
    "rendering_budget",
    evaluateRendering({
      url: r.url,
      budgets: cond,
      support: { long_animation_frame: c.loafSupported, layout_shift: c.shiftSupported, ...r.cdpSupport },
      loaf: c.loaf,
      shifts: c.shifts,
      cdp: { start: hasAllMetrics(r.cdpStart) ? r.cdpStart : null, end: r.cdpEnd },
      emulation,
    }),
  );
}

async function evalIdleBudget(cond) {
  const m = idleWindows.length ? idleWindows[idleWindows.length - 1] : await measureIdleWindow(cond.duration_ms ?? DEFAULT_IDLE_MS);
  return sweepEvidence(cond, "idle_budget", evaluateIdle({ url: page.url(), budgets: cond, emulation, ...m }));
}

/** Not-checked result for an audit that could not run (never a pass, never a fabricated failure). */
const auditGap = (what, e) => ({ outcome: "not_checked", note: `${what} could not be measured: ${firstLine(e)}` });

async function evalCompositorAudit(cond) {
  let data;
  try {
    data = await page.evaluate(collectCompositor);
  } catch (e) {
    return auditGap("The compositor audit", e);
  }
  return sweepEvidence(cond, "css_compositor_audit", evaluateCompositor({ url: page.url(), budgets: cond, emulation, data }));
}

/**
 * Applies (or verifies) `prefers-reduced-motion: reduce`. A page decides at load time, so when the
 * emulation was not already active the page is reloaded under it; the emulation then stays active.
 */
async function ensureReducedMotion() {
  const matches = () => page.evaluate(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const info = { applied_by_assertion: false, reloaded: false, media_matches: false };
  if (emulation.reduced_motion === "reduce" && (await matches())) return { ...info, media_matches: true };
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
    page.evaluate(() => ({ max: Math.max(0, document.documentElement.scrollHeight - innerHeight), vh: innerHeight, sh: document.documentElement.scrollHeight }));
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
    return auditGap("prefers-reduced-motion: reduce could not be applied, so reduced-motion behavior", e);
  }
  if (!reduced.media_matches) {
    return { outcome: "not_checked", note: "prefers-reduced-motion: reduce is not reported by the page after emulation, so reduced-motion behavior was not measured." };
  }
  let sweep;
  let data;
  let raf = null;
  try {
    sweep = await reducedMotionSweep(options.selector);
    await page.waitForTimeout(options.settle_ms);
    data = await page.evaluate(collectReducedMotion, { hidden_opacity: HIDDEN_OPACITY, pause_pattern: PAUSE_PATTERN });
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
    evaluateReducedMotion({ url: page.url(), budgets: cond, options, reduced, sweep, data, raf, emulation: { ...emulation } }),
  );
}

// ---- condition evaluation ----------------------------------------------------------------
// Shared by step `expect` and scenario assertions. Returns {outcome, note, evidence?}.

const NOT_FEASIBLE = {
  command_exit_zero: "Shell commands are not executed by the browser adapter.",
  custom: "Custom expectations have no machine-evaluable definition.",
};

async function poll(deadline, check) {
  for (;;) {
    const r = await check();
    if (r.done || Date.now() > deadline) return r;
    await page.waitForTimeout(100);
  }
}

async function evaluate(cond) {
  const type = cond.type;
  const timeout = cond.timeout_ms || 5000;
  const v = cond.value;
  const pass = (note) => ({ outcome: "passed", note });
  const fail = (note) => ({ outcome: "failed", note });
  const skip = (note) => ({ outcome: "not_checked", note });
  try {
    switch (type) {
      case "persisted_after_restart": {
        if (!restarted) return skip("No restart_app step ran before this check, so persistence was not exercised.");
        if (cond.target == null) return skip("No `target` given to look for after the restart.");
        const r = await evaluate({ ...cond, type: v != null ? "text_contains" : "visible" });
        return { ...r, note: `After restart: ${r.note}` };
      }
      case "visible":
        await locate(cond.target).waitFor({ state: "visible", timeout });
        return pass("Target is visible.");
      case "hidden":
        await locate(cond.target).waitFor({ state: "hidden", timeout });
        return pass("Target is hidden or absent.");
      case "text_contains":
      case "text_equals": {
        if (v == null) return skip("No expected `value` given.");
        const loc = locate(cond.target);
        const want = String(v);
        const r = await poll(Date.now() + timeout, async () => {
          const got = ((await loc.textContent({ timeout })) ?? "").trim();
          return { done: type === "text_equals" ? got === want : got.includes(want), got };
        });
        const rel = type === "text_equals" ? "equal to" : "containing";
        return r.done
          ? pass(`Text is ${rel} "${want}".`)
          : fail(`Expected text ${rel} "${want}", got "${r.got.slice(0, 200)}".`);
      }
      case "url_contains": {
        if (v == null) return skip("No expected `value` given.");
        const r = await poll(Date.now() + timeout, async () => ({ done: page.url().includes(String(v)) }));
        return r.done ? pass(`URL contains "${v}".`) : fail(`URL "${page.url()}" does not contain "${v}".`);
      }
      case "count_equals":
      case "count_gte": {
        if (typeof v !== "number") return skip("No numeric `value` given.");
        const loc = locateAll(cond.target);
        const r = await poll(Date.now() + timeout, async () => {
          const n = await loc.count();
          return { done: type === "count_equals" ? n === v : n >= v, n };
        });
        const op = type === "count_equals" ? "==" : ">=";
        return r.done ? pass(`Count ${r.n} ${op} ${v}.`) : fail(`Count is ${r.n}, expected ${op} ${v}.`);
      }
      case "enabled":
      case "disabled": {
        const loc = locate(cond.target);
        await loc.waitFor({ state: "attached", timeout });
        const en = await loc.isEnabled();
        return (type === "enabled") === en ? pass(`Target is ${type}.`) : fail(`Target is ${en ? "enabled" : "disabled"}.`);
      }
      case "attribute_equals": {
        if (!cond.attribute) return skip("No `attribute` given.");
        const got = await locate(cond.target).getAttribute(cond.attribute, { timeout });
        return got === String(v)
          ? pass(`Attribute ${cond.attribute} equals "${v}".`)
          : fail(`Attribute ${cond.attribute} is ${got === null ? "absent" : `"${got}"`}, expected "${v}".`);
      }
      case "no_console_errors":
        return consoleErrors.length === 0
          ? pass("No console errors or uncaught exceptions observed during the session.")
          : fail(`${consoleErrors.length} console error(s): ${consoleErrors.slice(0, 3).join(" | ").slice(0, 300)}`);
      case "a11y_no_violations":
        return await runAxe();
      case "rendering_budget":
        return await evalRenderingBudget(cond);
      case "idle_budget":
        return await evalIdleBudget(cond);
      case "css_compositor_audit":
        return await evalCompositorAudit(cond);
      case "reduced_motion_safe":
        return await evalReducedMotionSafe(cond);
      case "visual_baseline": {
        // The adapter only captures; `aqk` compares against .aqk/baselines/ after the run.
        const shot = { animations: "disabled", caret: "hide" };
        const png = cond.target
          ? await locate(cond.target).screenshot({ ...shot, timeout })
          : await page.screenshot({ ...shot, fullPage: true });
        const name = `visual-${String(cond.id).replace(/[^A-Za-z0-9._-]/g, "_")}.png`;
        return { outcome: "not_checked", note: "pending baseline comparison", evidence: [writeEvidence(name, png)] };
      }
      default:
        return skip(NOT_FEASIBLE[type] || `Unsupported type "${type}".`);
    }
  } catch (e) {
    return fail(`Could not evaluate: ${firstLine(e)}`);
  }
}

async function runAxe() {
  if (!AxeBuilder) {
    return { outcome: "not_checked", note: "@axe-core/playwright is not installed (run `npm install` in adapters/playwright)." };
  }
  const res = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  const ev = writeEvidence(
    `axe-${Date.now()}.json`,
    JSON.stringify({ url: res.url, violations: res.violations, incomplete: res.incomplete }, null, 2),
  );
  const incomplete = res.incomplete.length
    ? ` ${res.incomplete.length} rule(s) need manual review (axe "incomplete"); not counted as passed or failed.`
    : "";
  if (res.violations.length === 0) {
    return { outcome: "passed", note: `axe-core ${res.testEngine.version}: no violations for WCAG 2.0-2.2 A/AA rules.${incomplete}`, evidence: [ev] };
  }
  const list = res.violations
    .map((x) => `[${IMPACT_TO_SEVERITY[x.impact] || "minor"}] ${x.id} (${x.nodes.length} node${x.nodes.length === 1 ? "" : "s"})`)
    .join("; ");
  return { outcome: "failed", note: `${res.violations.length} violation(s): ${list}.${incomplete}`, evidence: [ev] };
}

// ---- network bounds ----------------------------------------------------------------------

// Same matching as aqk-core `host_allowed`: `host`, `host:port`, `*.host` (subdomains only).
function hostAllowed(href) {
  const u = new URL(href);
  if (u.protocol === "file:") return true; // a local file is not a network target
  if (u.protocol !== "http:" && u.protocol !== "https:") return false;
  const host = u.hostname.replace(/^\[|\]$/g, "").toLowerCase();
  const port = Number(u.port || (u.protocol === "https:" ? 443 : 80));
  return allowedHosts.some((entry) => {
    let pattern = entry;
    let entryPort = null;
    const v6 = entry.match(/^\[(.+)\](?::(\d+))?$/);
    if (v6) {
      pattern = v6[1];
      entryPort = v6[2] ? Number(v6[2]) : null;
    } else if (entry.split(":").length === 2) {
      const [h, p] = entry.split(":");
      if (/^\d+$/.test(p)) { pattern = h; entryPort = Number(p); }
    }
    if (entryPort !== null && entryPort !== port) return false;
    if (pattern.startsWith("*.")) {
      const suffix = pattern.slice(1);
      return host.length > suffix.length && host.endsWith(suffix);
    }
    return pattern === host;
  });
}

// ---- step execution ----------------------------------------------------------------------

const stepCache = parseStepCache(process.env.AQK_STEP_CACHE_JSON);

async function runStep(step, i, T = { timeout: 5000 }) {
  const t = step.target;
  const v = step.value;
  switch (step.action) {
    case "navigate": {
      const dest = typeof v === "string" ? v : typeof t === "string" ? t : "";
      const href = dest ? new URL(dest, baseUrl).href : baseUrl;
      if (!hostAllowed(href)) {
        throw new Error(`Navigation to ${href} blocked: host is neither local nor listed in testing.allowed_hosts.`);
      }
      await page.goto(href);
      return;
    }
    case "open_navigation": // in a web app a navigation entry is a link or a button
    case "click": return void (await locate(t).click(T));
    case "double_click": return void (await locate(t).dblclick(T));
    case "right_click": return void (await locate(t).click({ button: "right", ...T }));
    case "fill": return void (await locate(t).fill(String(v ?? ""), T));
    case "clear": return void (await locate(t).clear(T));
    case "select": return void (await locate(t).selectOption(Array.isArray(v) ? v.map(String) : String(v), T));
    case "check": return void (await locate(t).check(T));
    case "uncheck": return void (await locate(t).uncheck(T));
    case "press":
      if (t != null) return void (await locate(t).press(String(v), T));
      return void (await page.keyboard.press(String(v)));
    case "hover": return void (await locate(t).hover(T));
    case "scroll":
      if (t != null) return void (await locate(t).scrollIntoViewIfNeeded(T));
      return void (await page.mouse.wheel(0, typeof v === "number" ? v : 400));
    case "wait":
      if (typeof v === "number") return void (await page.waitForTimeout(v));
      if (step.expect) return; // the expectation does the waiting
      throw new Error("wait needs a numeric `value` (ms) or an `expect`");
    case "upload": {
      const files = Array.isArray(v) ? v.map((f) => resolveUploadPath(String(f))) : resolveUploadPath(String(v));
      return void (await locate(t).setInputFiles(files, T));
    }
    case "resize_window": {
      const [w, h] = (Array.isArray(v) ? v : String(v).split(/[x,]/)).map(Number);
      if (!w || !h) throw new Error('resize_window needs a value like "800x600"');
      return void (await page.setViewportSize({ width: w, height: h }));
    }
    case "emulate": {
      const notes = await applyEmulation(v);
      return notes.length ? { notChecked: notes.join(" ") } : undefined;
    }
    case "scroll_sweep":
      return void (await scrollSweep(v));
    case "idle_wait": {
      const ms = typeof v === "number" ? v : v && typeof v === "object" ? (v.duration_ms ?? DEFAULT_IDLE_MS) : DEFAULT_IDLE_MS;
      if (!(ms > 0)) throw new Error("idle_wait needs a duration_ms > 0");
      idleWindows.push(await measureIdleWindow(ms));
      return;
    }
    case "screenshot":
      return { evidence: [writeEvidence(`${stepId(i)}.png`, await page.screenshot())] };
    case "assert":
      if (!step.expect) throw new Error("assert step needs `expect`");
      return;
    case "restart_app": {
      // A web app restarts when its page is gone: in-memory state and sessionStorage are lost,
      // persistent storage (cookies, localStorage, IndexedDB) stays, as after reopening the app.
      // The same page is reused so a recording stays one video.
      await page.evaluate(() => { try { sessionStorage.clear(); } catch { /* opaque origin */ } });
      await page.goto("about:blank");
      await page.goto(baseUrl);
      restarted = true;
      return;
    }
    default:
      return { unsupported: true };
  }
}

function normalizeExpect(e) {
  if (e == null) return null;
  if (typeof e === "string") return { type: "custom", description: e };
  return e;
}

const results = [];
let aborted = null;
let notPerformed = null; // first step whose action could not be performed
let restarted = false; // a restart_app step ran: persisted_after_restart can be evaluated

if (needsMotion) {
  // CDP metrics per document: baseline taken when the main frame commits a navigation.
  page.on("framenavigated", (f) => {
    if (f === page.mainFrame()) sampleCdp().then((m) => { cdpBaseline = m; });
  });
  await getCdp();
}

// Reachability: never run steps against a dead server.
try {
  await page.goto(baseUrl, { timeout: 10000 });
} catch (e) {
  await browser.close();
  emit(allNotChecked(`App not reachable at ${baseUrl} (start the dev server or set the project's application.url): ${firstLine(e)}`));
  process.exit(0);
}

const traceEvents = [];

/** Human-readable target description for the trace (never the typed value: no secrets in traces). */
function describeTarget(t) {
  if (t == null) return null;
  if (typeof t === "string") return t;
  return t.test_id || t.label || t.text || t.selector || (t.role ? `role:${t.role}` : null);
}

async function boundingBoxOf(step) {
  if (!record || step.target == null) return null;
  const NO_BOX = ["navigate", "screenshot", "assert", "wait", "resize_window"];
  if (NO_BOX.includes(step.action)) return null;
  try {
    const loc = locate(step.target);
    await loc.waitFor({ state: "visible", timeout: 1500 });
    await loc.scrollIntoViewIfNeeded({ timeout: 1500 });
    const b = await loc.boundingBox({ timeout: 1500 });
    return b ? { x: Math.round(b.x), y: Math.round(b.y), width: Math.round(b.width), height: Math.round(b.height) } : null;
  } catch {
    return null;
  }
}

async function execStep(step, i) {
  if (aborted) {
    results.push(stepResult(i, "not_checked", `Skipped: step ${aborted} failed.`));
    return;
  }
  if (notPerformed) {
    results.push(stepResult(i, "not_checked", `Skipped: step ${notPerformed} was not performed, so the app is not in the state this step expects.`));
    return;
  }
  let evidence = [];
  let how; // { resolution, target, note? } of the target that performed the action
  try {
    how = await performCacheFirst(step, stepCache.get(i), (s, t) => runStep(s, i, t));
    const r = how.value;
    if (r && r.unsupported) {
      notPerformed = i + 1;
      results.push(stepResult(i, "not_checked", `Action "${step.action}" is not supported by the Playwright adapter.`));
      return;
    }
    if (r && r.evidence) evidence = r.evidence;
    if (r && r.notChecked) {
      // Performed only in part: the rest of the scenario still runs, budget assertions say why they cannot pass.
      results.push(stepResult(i, "not_checked", `Action only partly performed: ${r.notChecked}`, evidence, { resolution: how.resolution }));
      return;
    }
  } catch (e) {
    if (e instanceof StaleCacheError) {
      // Never a pass: an agent has to resolve this step again (`aqk run check --action/--target`).
      notPerformed = i + 1;
      results.push(
        stepResult(i, "not_checked", `Step cache is stale and the step's own target failed: ${e.message}. An agent must resolve this step again.`, [], { reason: "other" }),
      );
      return;
    }
    aborted = i + 1;
    results.push(stepResult(i, "failed", `Action failed: ${firstLine(e)}`, [], { resolution: "scenario" }));
    return;
  }
  const extra = { resolution: how.resolution, target: how.resolution === "cache" ? how.target : undefined };
  const lead = how.note ? `${how.note} ` : how.resolution === "cache" ? "Cached target used. " : "";
  const exp = normalizeExpect(step.expect);
  if (!exp) {
    results.push(stepResult(i, "passed", `${lead}Action executed.`, evidence, extra));
    return;
  }
  const ev = await evaluate(exp);
  if (ev.outcome === "failed") {
    aborted = i + 1;
    results.push(stepResult(i, "failed", `${lead}Action executed; expectation failed: ${ev.note}`, evidence, extra));
  } else if (ev.outcome === "passed") {
    results.push(stepResult(i, "passed", `${lead}Action executed; expectation met: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  } else {
    // Action ran but its expectation could not be evaluated: not a pass.
    results.push(stepResult(i, "not_checked", `${lead}Action executed; expectation not evaluated: ${ev.note}`, evidence, extra));
  }
}

for (let i = 0; i < steps.length; i++) {
  const step = steps[i];
  const skipped = Boolean(aborted || notPerformed);
  const startMs = sinceStart();
  const bbox = skipped ? null : await boundingBoxOf(step);
  await execStep(step, i);
  if (record && !skipped && stepHoldMs > 0) await page.waitForTimeout(stepHoldMs);
  const res = results[results.length - 1];
  if (record && !skipped) {
    traceEvents.push({
      step: i + 1,
      action: step.action,
      target: describeTarget(step.target),
      selector: step.target && typeof step.target === "object" ? step.target.selector ?? null : null,
      start_ms: startMs,
      end_ms: sinceStart(),
      outcome: res.outcome,
      screenshot: res.evidence.find((e) => e.endsWith(".png")) ?? null,
      bbox,
    });
  }
}

if (!aborted && !notPerformed && assertions.some((a) => a && typeof a === "object" && a.type === "rendering_budget")) {
  renderingAtStepsEnd = await snapshotRendering();
}

for (let i = 0; i < assertions.length; i++) {
  const a = assertions[i];
  if (typeof a === "string") {
    results.push(assertionResult(a, i, "not_checked", "Assertion has no `type`; nothing machine-evaluable."));
    continue;
  }
  if (aborted && a.type !== "no_console_errors") {
    results.push(assertionResult(a, i, "not_checked", `Not evaluated: step ${aborted} failed, page state is not the one the scenario describes.`));
    continue;
  }
  if (notPerformed && a.type !== "no_console_errors") {
    results.push(assertionResult(a, i, "not_checked", `Not evaluated: step ${notPerformed} could not be performed here, page state is not the one the scenario describes.`));
    continue;
  }
  const ev = await evaluate(a);
  results.push(assertionResult(a, i, ev.outcome, ev.note, ev.evidence || []));
}

const endMs = sinceStart();
const video = page.video();
await context.close();
if (record) await finishRecording();
await browser.close();
emit(results);

async function finishRecording() {
  let videoFile = null;
  try {
    if (video) {
      videoFile = join(recordingDir, "recording.webm");
      await video.saveAs(videoFile);
    }
  } catch (e) {
    videoFile = null;
    console.error(`Could not save the recording: ${firstLine(e)}`);
  }
  rmSync(join(recordingDir, "tmp"), { recursive: true, force: true });
  mkdirSync(recordingDir, { recursive: true });
  writeFileSync(
    join(recordingDir, "interaction-trace.json"),
    JSON.stringify(
      {
        version: 1,
        scenario_id: scenario.id || "scenario",
        app_url: baseUrl,
        viewport: VIEWPORT,
        video: videoFile ? "recording.webm" : null,
        duration_ms: endMs,
        started_at: new Date(videoT0).toISOString(),
        events: traceEvents,
      },
      null,
      2,
    ),
  );
}
