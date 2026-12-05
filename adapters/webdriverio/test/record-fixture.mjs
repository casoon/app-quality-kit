// Deterministic trace used by record.test.mjs and by crates/aqk-core/tests/core_tests.rs
// (fixtures/wdio-interaction-trace.json). Regenerate with:
//   node adapters/webdriverio/test/record-fixture.mjs > crates/aqk-core/tests/fixtures/wdio-interaction-trace.json
import { buildTrace, createTraceRecorder } from "../record.mjs";

export function fixtureTrace() {
  const rec = createTraceRecorder();
  rec.add({ step: 1, action: "navigate", target: null, startMs: 0, endMs: 1200, outcome: "passed" });
  rec.add({ step: 2, action: "click", target: { label: "Add", selector: "#add" }, startMs: 1900, endMs: 2600, outcome: "passed", bbox: { x: 24, y: 80, width: 96, height: 32 } });
  rec.add({ step: 3, action: "fill", target: { test_id: "name" }, startMs: 2500, endMs: 4000, outcome: "passed" });
  rec.add({ step: 4, action: "press", target: null, startMs: 4700, endMs: 5400, outcome: "passed" });
  return buildTrace({
    scenarioId: "wdio-demo",
    startedAtMs: Date.UTC(2026, 11, 2, 10, 0, 0),
    durationMs: 6100,
    video: "recording.mp4",
    viewport: { width: 1000, height: 700 },
    events: rec.events,
  });
}

if (import.meta.url === `file://${process.argv[1]}`) process.stdout.write(`${JSON.stringify(fixtureTrace(), null, 2)}\n`);
