// Run with: node --test motion-metrics.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { computeCls, evaluateIdle, evaluateRendering } from "./motion-metrics.mjs";

const metrics = (over = {}) => ({
  LayoutCount: 10,
  RecalcStyleCount: 10,
  ScriptDuration: 0.1,
  LayoutDuration: 0.01,
  RecalcStyleDuration: 0.01,
  TaskDuration: 0.2,
  JSHeapUsedSize: 1_000_000,
  ...over,
});
const frame = (duration_ms, scripts = []) => ({
  start_ms: 0,
  duration_ms,
  blocking_ms: duration_ms - 50,
  render_start_ms: 0,
  style_and_layout_start_ms: 0,
  style_and_layout_ms: 4,
  scripts,
});
const full = { long_animation_frame: true, layout_shift: true, cdp: true };
const base = { url: "http://localhost/", support: full, loaf: [], shifts: [], cdp: { start: metrics(), end: metrics() }, emulation: {} };

test("rendering: within budget passes, worst frame over budget fails and is sorted first", () => {
  const ok = evaluateRendering({ ...base, budgets: {}, loaf: [frame(60)] });
  assert.equal(ok.outcome, "passed");
  const bad = evaluateRendering({ ...base, budgets: { max_loaf_ms: 100 }, loaf: [frame(60), frame(250)] });
  assert.equal(bad.outcome, "failed");
  assert.equal(bad.report.worst_frames[0].duration_ms, 250);
});

test("rendering: LoAF unsupported is not_checked, never passed", () => {
  const r = evaluateRendering({ ...base, budgets: {}, support: { ...full, long_animation_frame: false } });
  assert.equal(r.outcome, "not_checked");
  assert.match(r.note, /long-animation-frame is not supported/);
  assert.equal(r.report.summary.loaf_count, null);
});

test("rendering: CLS can still fail while LoAF is unsupported; unmeasured budgets are reported", () => {
  const r = evaluateRendering({
    ...base,
    budgets: {},
    support: { ...full, long_animation_frame: false },
    shifts: [{ start_ms: 1, value: 0.5, sources: [] }],
  });
  assert.equal(r.outcome, "failed");
  assert.match(r.note, /Not measured/);
});

test("rendering: heap budget without CDP is not_checked", () => {
  const r = evaluateRendering({
    ...base,
    budgets: { max_loaf_ms: 100, max_loaf_count: 5, max_cls: 1, max_heap_growth_bytes: 10 },
    support: { ...full, cdp: false, cdp_reason: "no CDP session" },
    cdp: { start: null, end: null },
  });
  assert.equal(r.outcome, "not_checked");
  assert.match(r.note, /max_heap_growth_bytes/);
});

test("rendering: a requested CPU throttle that was not applied is never passed", () => {
  const r = evaluateRendering({
    ...base,
    budgets: {},
    emulation: { cpu_throttle: { requested: 4, applied: false, reason: "no CDP session" } },
  });
  assert.equal(r.outcome, "not_checked");
  assert.match(r.note, /CPU throttle x4/);
});

test("cls takes the largest session window and ignores nothing else", () => {
  const { cls, cls_total } = computeCls([
    { start_ms: 0, value: 0.1 },
    { start_ms: 500, value: 0.1 },
    { start_ms: 5000, value: 0.05 },
  ]);
  assert.equal(cls, 0.2);
  assert.equal(cls_total, 0.25);
});

const idleWindow = (over = {}) => ({ duration_ms: 2000, raf_callbacks: 0, animations: [], loaf: [], ...over });

test("idle: quiet window passes, rAF loop and infinite animation fail", () => {
  const quiet = evaluateIdle({ ...base, budgets: {}, window: idleWindow() });
  assert.equal(quiet.outcome, "passed");
  const busy = evaluateIdle({
    ...base,
    budgets: {},
    window: idleWindow({ raf_callbacks: 120, animations: [{ infinite: true, name: "spin" }, { infinite: false }] }),
  });
  assert.equal(busy.outcome, "failed");
  assert.equal(busy.report.window.raf_per_second, 60);
  assert.equal(busy.report.window.running_infinite_animations, 1);
});

test("idle: script budget without CDP is not_checked; without a window nothing passes", () => {
  const noCdp = evaluateIdle({ ...base, budgets: {}, window: idleWindow(), support: { ...full, cdp: false, cdp_reason: "x" }, cdp: { start: null, end: null } });
  assert.equal(noCdp.outcome, "not_checked");
  const noWindow = evaluateIdle({ ...base, budgets: {}, window: null });
  assert.equal(noWindow.outcome, "not_checked");
});
