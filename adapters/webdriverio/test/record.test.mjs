import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  buildTrace,
  captureArgs,
  captureGeometry,
  createTraceRecorder,
  describeTarget,
  parseAvfoundationScreen,
  skippedNote,
  startCapture,
} from "../record.mjs";
import { fixtureTrace } from "./record-fixture.mjs";

const RECT = { x: 100, y: 50, width: 1000, height: 700 };

test("trace events are monotonic even when steps report overlapping or reversed times", () => {
  const rec = createTraceRecorder();
  rec.add({ step: 1, action: "navigate", startMs: 100, endMs: 90, outcome: "passed" });
  rec.add({ step: 2, action: "click", startMs: 50, endMs: 400, outcome: "passed" });
  rec.add({ step: 3, action: "press", startMs: 380, endMs: 900.4, outcome: "failed" });
  let prevEnd = 0;
  for (const e of rec.events) {
    assert.ok(e.start_ms >= prevEnd, `start ${e.start_ms} < previous end ${prevEnd}`);
    assert.ok(e.end_ms >= e.start_ms);
    prevEnd = e.end_ms;
  }
  assert.deepEqual(rec.events.map((e) => [e.start_ms, e.end_ms]), [[100, 100], [100, 400], [400, 900]]);
});

test("trace carries what video.rs reads and never typed values", () => {
  const t = fixtureTrace();
  assert.equal(t.scenario_id, "wdio-demo");
  assert.equal(t.video, "recording.mp4");
  assert.deepEqual(t.viewport, { width: 1000, height: 700 });
  assert.equal(t.started_at, "2026-12-02T10:00:00.000Z");
  assert.equal(t.events[1].target, "Add");
  assert.equal(t.events[1].selector, "#add");
  assert.deepEqual(t.events[1].bbox, { x: 24, y: 80, width: 96, height: 32 });
  assert.ok(!JSON.stringify(t).includes("value"));
  assert.equal(describeTarget({ role: "button" }), "role:button");
  assert.equal(describeTarget(null), null);
});

test("fixture used by the Rust test is what the generator writes", () => {
  const file = new URL("../../../crates/aqk-core/tests/fixtures/wdio-interaction-trace.json", import.meta.url);
  assert.deepEqual(JSON.parse(readFileSync(file, "utf8")), fixtureTrace());
});

test("buildTrace without video leaves video null", () => {
  assert.equal(buildTrace({ scenarioId: "s", startedAtMs: 0, durationMs: -5, viewport: null, events: [] }).video, null);
});

test("capture geometry scales to screen pixels and stays even", () => {
  assert.deepEqual(captureGeometry({ x: 10, y: 20, width: 501, height: 300 }, 2), { outW: 502, outH: 300, x: 20, y: 40, w: 1002, h: 600 });
});

test("ffmpeg arguments per platform", () => {
  const mac = captureArgs("darwin", { rect: RECT, scale: 2, outFile: "/r/recording.mp4", screenIndex: "1" }).args;
  assert.deepEqual(mac.slice(0, 9), ["-hide_banner", "-f", "avfoundation", "-framerate", "30", "-capture_cursor", "1", "-i", "1:none"]);
  assert.ok(mac.includes("crop=2000:1400:200:100,scale=1000:700"));
  assert.equal(mac.at(-1), "/r/recording.mp4");

  const lin = captureArgs("linux", { rect: RECT, outFile: "o.mp4", display: ":1" }).args;
  assert.deepEqual(lin.slice(1, 7), ["-f", "x11grab", "-framerate", "30", "-video_size", "1000x700"]);
  assert.ok(lin.includes(":1+100,50"));

  const win = captureArgs("win32", { rect: RECT, outFile: "o.mp4" }).args;
  assert.deepEqual(win.slice(1, 11), ["-f", "gdigrab", "-framerate", "30", "-offset_x", "100", "-offset_y", "50", "-video_size", "1000x700"]);
  assert.ok(win.includes("desktop"));
  for (const a of [mac, lin, win]) assert.ok(a.includes("libx264") && a.includes("yuv420p"));
});

test("capture is unavailable, not guessed, without display, screen device or on unknown platforms", () => {
  assert.match(captureArgs("linux", { rect: RECT, outFile: "o" }).unavailable, /DISPLAY/);
  assert.match(captureArgs("darwin", { rect: RECT, outFile: "o" }).unavailable, /capture device/);
  assert.match(captureArgs("freebsd", { rect: RECT, outFile: "o" }).unavailable, /not supported/);
});

test("avfoundation device listing yields the first screen index", () => {
  const listing = "[AVFoundation indev] AVFoundation video devices:\n[0] FaceTime HD Camera\n[1] Capture screen 0\n[2] Capture screen 1\n";
  assert.equal(parseAvfoundationScreen(listing), "1");
  assert.equal(parseAvfoundationScreen("[0] FaceTime HD Camera"), null);
  assert.equal(parseAvfoundationScreen(undefined), null);
});

/** Fake child process: records stdin writes, emits stderr lines and exits like ffmpeg. */
function fakeSpawn(script) {
  const calls = [];
  const spawn = (cmd, args) => {
    calls.push({ cmd, args });
    const child = new EventEmitter();
    child.stdout = new EventEmitter();
    child.stderr = new EventEmitter();
    child.stdin = {
      written: "",
      write(d) {
        this.written += d;
        if (d === "q") setImmediate(() => child.emit("close", 0));
      },
      end() {},
    };
    child.kill = (sig) => {
      child.killed = sig;
      setImmediate(() => child.emit("close", 255));
    };
    setImmediate(() => script({ cmd, args, child }));
    return child;
  };
  spawn.calls = calls;
  return spawn;
}

test("missing ffmpeg: capture is skipped with a note and nothing is started", async () => {
  const spawn = fakeSpawn(({ child }) => child.emit("error", Object.assign(new Error("spawn ffmpeg ENOENT"), { code: "ENOENT" })));
  const r = await startCapture({ platform: "linux", env: { DISPLAY: ":0" }, rect: RECT, outFile: "o.mp4", spawn });
  assert.equal(r.ok, false);
  assert.match(r.note, /Recording skipped, no video was captured: ffmpeg is not installed/);
  assert.match(r.note, /ENOENT/);
  assert.equal(spawn.calls.length, 1, "only the version probe ran");
});

test("no display on Linux: capture is skipped with a note", async () => {
  const spawn = fakeSpawn(({ child }) => child.emit("close", 0));
  const r = await startCapture({ platform: "linux", env: {}, rect: RECT, outFile: "o.mp4", spawn });
  assert.equal(r.ok, false);
  assert.match(r.note, /no X11 display/);
});

test("macOS without screen-recording permission: ffmpeg fails early, no recording, hint in the note", async () => {
  const spawn = fakeSpawn(({ args, child }) => {
    if (args.includes("-list_devices")) {
      child.stderr.emit("data", "[1] Capture screen 0\n");
      return child.emit("close", 1);
    }
    if (args.includes("-version")) return child.emit("close", 0);
    child.stderr.emit("data", "[avfoundation] Operation not permitted\n");
    child.emit("close", 1);
  });
  const r = await startCapture({ platform: "darwin", env: {}, rect: RECT, scale: 2, outFile: "o.mp4", spawn });
  assert.equal(r.ok, false);
  assert.match(r.note, /did not start capturing/);
  assert.match(r.note, /Screen Recording/);
  const capture = spawn.calls.at(-1);
  assert.ok(capture.args.includes("1:none"));
});

test("running capture starts the clock when ffmpeg is ready and stops cleanly with q", async () => {
  const spawn = fakeSpawn(({ args, child }) => {
    if (args.includes("-version")) return child.emit("close", 0);
    child.stderr.emit("data", "Output #0, mp4, to 'o.mp4':\n");
  });
  let clock = 1000;
  const r = await startCapture({ platform: "win32", env: {}, rect: RECT, outFile: "o.mp4", spawn, now: () => clock, fileSize: () => 4096 });
  assert.equal(r.ok, true);
  assert.equal(r.startedAtMs, 1000);
  const stopped = await r.stop();
  assert.deepEqual(stopped, { ok: true });
  assert.equal(spawn.calls.at(-1).cmd, "ffmpeg");
});

test("a capture that leaves no file is reported as skipped, never as a recording", async () => {
  const spawn = fakeSpawn(({ args, child }) => {
    if (args.includes("-version")) return child.emit("close", 0);
    child.stderr.emit("data", "Output #0\n");
  });
  const r = await startCapture({ platform: "win32", env: {}, rect: RECT, outFile: "o.mp4", spawn, fileSize: () => 0 });
  const stopped = await r.stop();
  assert.equal(stopped.ok, false);
  assert.match(stopped.note, /produced no video file/);
});

test("skipped note only mentions the permission on macOS", () => {
  assert.match(skippedNote("darwin", "Operation not permitted"), /Screen Recording/);
  assert.doesNotMatch(skippedNote("linux", "Operation not permitted"), /Screen Recording/);
});
