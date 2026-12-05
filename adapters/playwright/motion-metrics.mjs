/**
 * Rendering and idle measurements for the `rendering_budget` / `idle_budget` assertions.
 *
 * Pure functions (no browser): `run-scenario.mjs` collects raw measurements, this module turns them
 * into budget verdicts and the evidence report. A budget whose metric was not measured is
 * `not_checked` with a reason, never `passed` (AGENTS.md).
 */

export const VIEWPORT_PRESETS = {
  desktop: { width: 1440, height: 900 },
  mobile: { width: 390, height: 844 },
};

export const RENDERING_DEFAULTS = { max_loaf_ms: 100, max_loaf_count: 5, max_cls: 0.1 };
export const IDLE_DEFAULTS = { max_raf_per_second: 2, max_running_animations: 0, max_script_ms: 50 };
export const DEFAULT_IDLE_MS = 3000;

export const CDP_METRICS = [
  "LayoutCount",
  "RecalcStyleCount",
  "ScriptDuration",
  "LayoutDuration",
  "RecalcStyleDuration",
  "TaskDuration",
  "JSHeapUsedSize",
];

const round = (n, d = 2) => (typeof n === "number" && Number.isFinite(n) ? Math.round(n * 10 ** d) / 10 ** d : n);

/**
 * Runs inside every document (`addInitScript`): buffers long-animation-frame and layout-shift entries
 * and counts requestAnimationFrame callbacks. Must stay self-contained (it is serialized).
 */
export function installCollector() {
  if (window.__aqk) return;
  const state = {
    loaf: [],
    shifts: [],
    rafCount: 0,
    loafSupported: false,
    shiftSupported: false,
    observers: [],
  };
  Object.defineProperty(window, "__aqk", { value: state, enumerable: false });
  const r = (n) => Math.round(n * 100) / 100;
  const describe = (node) => {
    if (!node || !node.tagName) return null;
    let s = node.tagName.toLowerCase();
    if (node.id) s += `#${node.id}`;
    else if (typeof node.className === "string" && node.className.trim()) s += `.${node.className.trim().split(/\s+/).join(".")}`;
    return s;
  };
  const rect = (x) => (x ? { x: r(x.x), y: r(x.y), width: r(x.width), height: r(x.height) } : null);
  const supported = (typeof PerformanceObserver !== "undefined" && PerformanceObserver.supportedEntryTypes) || [];
  const observe = (type, flag, onEntry) => {
    if (!supported.includes(type)) return;
    try {
      const o = new PerformanceObserver((list) => list.getEntries().forEach(onEntry));
      o.observe({ type, buffered: true });
      state.observers.push({ o, onEntry });
      state[flag] = true;
    } catch {
      /* stays unsupported */
    }
  };
  observe("long-animation-frame", "loafSupported", (e) => {
    const end = e.startTime + e.duration;
    state.loaf.push({
      start_ms: r(e.startTime),
      duration_ms: r(e.duration),
      blocking_ms: r(e.blockingDuration || 0),
      render_start_ms: r(e.renderStart || 0),
      style_and_layout_start_ms: r(e.styleAndLayoutStart || 0),
      style_and_layout_ms: e.styleAndLayoutStart > 0 ? r(Math.max(0, end - e.styleAndLayoutStart)) : 0,
      scripts: (e.scripts || []).map((s) => ({
        source_url: s.sourceURL || "",
        function: s.sourceFunctionName || "",
        invoker: s.invoker || "",
        invoker_type: s.invokerType || "",
        duration_ms: r(s.duration),
        forced_style_and_layout_ms: r(s.forcedStyleAndLayoutDuration || 0),
      })),
    });
  });
  observe("layout-shift", "shiftSupported", (e) => {
    if (e.hadRecentInput) return;
    state.shifts.push({
      start_ms: r(e.startTime),
      value: e.value,
      sources: (e.sources || []).map((s) => ({
        node: describe(s.node),
        previous_rect: rect(s.previousRect),
        current_rect: rect(s.currentRect),
      })),
    });
  });
  state.flush = () => state.observers.forEach(({ o, onEntry }) => o.takeRecords().forEach(onEntry));
  const raf = window.requestAnimationFrame.bind(window);
  state.rawRaf = raf; // unwrapped, for the adapter's own measurements
  window.requestAnimationFrame = (cb) =>
    raf((t) => {
      state.rafCount++;
      return cb(t);
    });
}

/** Cumulative layout shift as the largest session window (gap < 1 s, window <= 5 s) and the plain sum. */
export function computeCls(shifts) {
  let best = 0;
  let cur = 0;
  let winStart = 0;
  let last = 0;
  let total = 0;
  for (const s of shifts) {
    total += s.value;
    if (cur === 0 || s.start_ms - last > 1000 || s.start_ms - winStart > 5000) {
      cur = 0;
      winStart = s.start_ms;
    }
    cur += s.value;
    last = s.start_ms;
    best = Math.max(best, cur);
  }
  return { cls: round(best, 4), cls_total: round(total, 4) };
}

/** CDP metric snapshot -> delta in ms/counts/bytes. A counter that went down was reset by a navigation. */
export function cdpDelta(start, end) {
  if (!start || !end || !CDP_METRICS.every((k) => k in start && k in end)) return null;
  const d = (k) => {
    const reset = end[k] < start[k];
    return { value: reset ? end[k] : end[k] - start[k], reset };
  };
  const out = {};
  const resets = [];
  for (const k of ["LayoutCount", "RecalcStyleCount"]) {
    const x = d(k);
    out[k === "LayoutCount" ? "layout_count" : "recalc_style_count"] = x.value;
    if (x.reset) resets.push(k);
  }
  for (const [k, name] of [
    ["ScriptDuration", "script_ms"],
    ["LayoutDuration", "layout_ms"],
    ["RecalcStyleDuration", "recalc_style_ms"],
    ["TaskDuration", "task_ms"],
  ]) {
    const x = d(k);
    out[name] = round(x.value * 1000);
    if (x.reset) resets.push(k);
  }
  out.heap_used_growth_bytes = end.JSHeapUsedSize - start.JSHeapUsedSize;
  if (resets.length) out.counter_reset = resets;
  return out;
}

function aggregateScripts(frames) {
  const map = new Map();
  for (const f of frames) {
    for (const s of f.scripts) {
      const key = `${s.source_url}|${s.function}|${s.invoker}`;
      const e = map.get(key) ?? {
        source_url: s.source_url,
        function: s.function,
        invoker: s.invoker,
        invoker_type: s.invoker_type,
        count: 0,
        duration_ms: 0,
        forced_style_and_layout_ms: 0,
      };
      e.count++;
      e.duration_ms += s.duration_ms;
      e.forced_style_and_layout_ms += s.forced_style_and_layout_ms;
      map.set(key, e);
    }
  }
  return [...map.values()]
    .map((e) => ({ ...e, duration_ms: round(e.duration_ms), forced_style_and_layout_ms: round(e.forced_style_and_layout_ms) }))
    .sort((a, b) => b.duration_ms - a.duration_ms)
    .slice(0, 10);
}

export function budget(name, unit, limit, actual, reason) {
  if (limit == null) return null;
  if (actual == null) return { name, unit, limit, actual: null, status: "not_checked", reason };
  return { name, unit, limit, actual, status: actual > limit ? "failed" : "passed" };
}

export function verdict(budgets, subject, extraNotChecked) {
  const failed = budgets.filter((b) => b.status === "failed");
  const unchecked = budgets.filter((b) => b.status === "not_checked");
  const notes = (list) => list.map((b) => `${b.name} ${b.actual}${b.unit} > ${b.limit}${b.unit}`).join("; ");
  const why = [...new Set([...unchecked.map((b) => `${b.name}: ${b.reason}`), ...extraNotChecked])].join("; ");
  if (failed.length) {
    return {
      outcome: "failed",
      note: `${subject} budget exceeded: ${notes(failed)}.${why ? ` Not measured: ${why}.` : ""}`,
    };
  }
  if (unchecked.length || extraNotChecked.length) {
    return { outcome: "not_checked", note: `${subject} budget not fully measured, so not reported as passed: ${why}.` };
  }
  const ok = budgets.map((b) => `${b.name} ${b.actual}${b.unit} <= ${b.limit}${b.unit}`).join("; ");
  return { outcome: "passed", note: `${subject} within budget: ${ok}.` };
}

function throttleGap(emulation) {
  const t = emulation?.cpu_throttle;
  return t && t.requested > 1 && !t.applied
    ? [`requested CPU throttle x${t.requested} could not be applied (${t.reason}); budgets assume the throttled device`]
    : [];
}

/**
 * @param m { url, budgets, support:{long_animation_frame, layout_shift, cdp, cdp_reason}, loaf[], shifts[], cdp:{start,end}, emulation }
 * @returns { outcome, note, report }
 */
export function evaluateRendering(m) {
  const b = { ...RENDERING_DEFAULTS, ...stripNull(m.budgets) };
  const frames = [...m.loaf].sort((x, y) => y.duration_ms - x.duration_ms);
  const delta = cdpDelta(m.cdp?.start, m.cdp?.end);
  const { cls, cls_total } = computeCls(m.shifts);
  const loafWhy = "long-animation-frame is not supported by this browser (PerformanceObserver.supportedEntryTypes)";
  const clsWhy = "layout-shift is not supported by this browser (PerformanceObserver.supportedEntryTypes)";
  const cdpWhy = `Chrome DevTools Protocol metrics unavailable (${m.support.cdp_reason || "no CDP session"})`;
  const loafOk = m.support.long_animation_frame;
  const budgets = [
    budget("max_loaf_ms", "ms", b.max_loaf_ms, loafOk ? round(frames[0]?.duration_ms ?? 0) : null, loafWhy),
    budget("max_loaf_count", "", b.max_loaf_count, loafOk ? frames.length : null, loafWhy),
    budget(
      "max_style_layout_ms",
      "ms",
      b.max_style_layout_ms,
      loafOk ? round(Math.max(0, ...frames.map((f) => f.style_and_layout_ms))) : null,
      loafWhy,
    ),
    budget("max_cls", "", b.max_cls, m.support.layout_shift ? cls : null, clsWhy),
    budget("max_heap_growth_bytes", "", b.max_heap_growth_bytes, delta ? delta.heap_used_growth_bytes : null, cdpWhy),
  ].filter(Boolean);
  const gaps = throttleGap(m.emulation);
  const v = verdict(budgets, "Rendering", gaps);
  const worst = frames[0];
  const notes = [];
  if (loafOk && frames.length && !frames.some((f) => f.scripts.length) && /^file:/.test(m.url || "")) {
    notes.push("Long frames have no script attribution: the browser hides it for file:// pages. Serve the app over http(s) for sourceURL/invoker details.");
  }
  const lead = worst
    ? ` Worst frame ${worst.duration_ms} ms (style/layout ${worst.style_and_layout_ms} ms${worst.scripts[0] ? `, top script ${worst.scripts[0].source_url || "?"} ${worst.scripts[0].function || worst.scripts[0].invoker}` : ""}).`
    : "";
  return {
    outcome: v.outcome,
    note: v.note + (loafOk && frames.length ? lead : ""),
    report: {
      version: 1,
      type: "rendering_budget",
      url: m.url,
      outcome: v.outcome,
      emulation: m.emulation,
      support: m.support,
      notes,
      budgets,
      summary: {
        loaf_count: loafOk ? frames.length : null,
        worst_loaf_ms: loafOk ? round(frames[0]?.duration_ms ?? 0) : null,
        total_blocking_ms: loafOk ? round(frames.reduce((s, f) => s + f.blocking_ms, 0)) : null,
        worst_style_and_layout_ms: loafOk ? round(Math.max(0, ...frames.map((f) => f.style_and_layout_ms))) : null,
        cls: m.support.layout_shift ? cls : null,
        cls_total: m.support.layout_shift ? cls_total : null,
      },
      worst_frames: frames.slice(0, 10),
      top_scripts: aggregateScripts(frames),
      layout_shifts: [...m.shifts].sort((x, y) => y.value - x.value).slice(0, 10),
      cdp: m.cdp?.start && m.cdp?.end ? { start: m.cdp.start, end: m.cdp.end, delta } : null,
    },
  };
}

/**
 * @param m { url, budgets, window:{duration_ms, raf_callbacks, animations[], loaf[]}, support, cdp:{start,end}, emulation }
 * @returns { outcome, note, report }
 */
export function evaluateIdle(m) {
  const b = { ...IDLE_DEFAULTS, ...stripNull(m.budgets) };
  const w = m.window;
  const delta = cdpDelta(m.cdp?.start, m.cdp?.end);
  const seconds = w && w.duration_ms > 0 ? w.duration_ms / 1000 : null;
  const rafPerSecond = w && seconds ? round(w.raf_callbacks / seconds) : null;
  const infinite = w ? w.animations.filter((a) => a.infinite) : null;
  const cdpWhy = `Chrome DevTools Protocol metrics unavailable (${m.support.cdp_reason || "no CDP session"})`;
  const noWindow = "no idle window could be measured (page collector missing)";
  const budgets = [
    budget("max_raf_per_second", "/s", b.max_raf_per_second, rafPerSecond, noWindow),
    budget("max_running_animations", "", b.max_running_animations, infinite ? infinite.length : null, noWindow),
    budget("max_script_ms", "ms", b.max_script_ms, delta ? delta.script_ms : null, cdpWhy),
  ].filter(Boolean);
  const v = verdict(budgets, "Idle", throttleGap(m.emulation));
  return {
    outcome: v.outcome,
    note: v.note,
    report: {
      version: 1,
      type: "idle_budget",
      url: m.url,
      outcome: v.outcome,
      emulation: m.emulation,
      support: m.support,
      budgets,
      window: w
        ? {
            duration_ms: round(w.duration_ms),
            raf_callbacks: w.raf_callbacks,
            raf_per_second: rafPerSecond,
            running_animations: w.animations,
            running_infinite_animations: infinite.length,
            long_animation_frames: w.loaf,
          }
        : null,
      cdp: m.cdp?.start && m.cdp?.end ? { start: m.cdp.start, end: m.cdp.end, delta } : null,
    },
  };
}

export function stripNull(o) {
  return Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => v != null));
}
