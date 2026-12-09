import assert from "node:assert/strict";
import { test } from "node:test";
import { describeProbe, visibilityProbeInPage, visibilityWarning } from "../lib.mjs";

test("visibility warning: only when the page is hidden or rAF did not run", () => {
  assert.equal(visibilityWarning({ visibility: "visible", frames: 18 }, "at session start"), null);
  assert.equal(visibilityWarning(null, "at session start"), null);
  const hidden = visibilityWarning({ visibility: "hidden", frames: 0 }, "after step-02 (restart_app)");
  assert.match(hidden, /^App window not rendering after step-02 \(restart_app\): the page reported visibilityState "hidden"/);
  assert.match(visibilityWarning({ visibility: "visible", frames: 0 }, "at session start"), /the page was visible and no requestAnimationFrame callback ran/);
  assert.match(visibilityWarning({ visibility: "hidden", frames: 5 }, "x"), /visibilityState "hidden"/);
});

test("visibility probe counts rAF callbacks and resolves via setTimeout", async () => {
  const saved = { raf: globalThis.requestAnimationFrame, doc: globalThis.document };
  try {
    globalThis.document = { visibilityState: "hidden", hasFocus: () => false };
    globalThis.requestAnimationFrame = () => {}; // paused webview: callbacks never run
    assert.deepEqual(await visibilityProbeInPage(5), { visibility: "hidden", focused: false, frames: 0 });
    globalThis.document = { visibilityState: "visible", hasFocus: () => true };
    let runs = 0;
    globalThis.requestAnimationFrame = (cb) => { if (runs++ < 3) queueMicrotask(cb); };
    assert.deepEqual(await visibilityProbeInPage(5), { visibility: "visible", focused: true, frames: 3 });
  } finally {
    globalThis.requestAnimationFrame = saved.raf;
    if (saved.doc === undefined) delete globalThis.document;
    else globalThis.document = saved.doc;
  }
});

test("describeProbe: one line for failure notes", () => {
  assert.equal(describeProbe(null), "render probe unavailable");
  assert.equal(
    describeProbe({ visibility: "visible", focused: false, frames: 0 }),
    "visibilityState=visible, hasFocus=false, 0 rAF callbacks in the probe window",
  );
});
