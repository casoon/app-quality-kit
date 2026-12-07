import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
  buildTrace,
  checkFfmpeg,
  concatList,
  createTraceRecorder,
  describeTarget,
  encodeArgs,
  encodeFrames,
  pngSize,
  startFrameCapture,
  videoSize,
} from "../record.mjs";
import { fixtureTrace } from "./record-fixture.mjs";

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

test("video size: page width, screenshot aspect ratio, even", () => {
  // Tauri on macOS: 1600x1200 screenshot at DPR 2 of a page that reports innerWidth 800
  assert.deepEqual(videoSize(800, { width: 1600, height: 1200 }), { width: 800, height: 600 });
  assert.deepEqual(videoSize(801, { width: 1000, height: 333 }), { width: 802, height: 268 });
});

test("png size is read from the header, anything else is null", () => {
  const head = Buffer.alloc(24);
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(head, 0);
  head.write("IHDR", 12, "latin1");
  head.writeUInt32BE(1600, 16);
  head.writeUInt32BE(1200, 20);
  assert.deepEqual(pngSize(head), { width: 1600, height: 1200 });
  assert.equal(pngSize(Buffer.from("not a png at all, really not")), null);
});

test("concat list: frames cover 0..duration so video time is trace time", () => {
  const list = concatList(
    [
      { file: "/r/frames/frame-000000.png", atMs: 120 },
      { file: "/r/frames/it's.png", atMs: 300 },
    ],
    1000,
  );
  assert.equal(
    list,
    "ffconcat version 1.0\nfile '/r/frames/frame-000000.png'\nduration 0.300\nfile '/r/frames/it'\\''s.png'\nduration 0.700\nfile '/r/frames/it'\\''s.png'\n",
  );
});

test("encode arguments: concat input, scaled to the page size, constant 30 fps", () => {
  const args = encodeArgs({ listFile: "l.txt", outFile: "o.mp4", size: { width: 800, height: 600 } });
  assert.deepEqual(args.slice(0, 7), ["-hide_banner", "-f", "concat", "-safe", "0", "-i", "l.txt"]);
  assert.ok(args.includes("scale=800:600:flags=lanczos,setsar=1,fps=30"));
  assert.equal(args.at(-1), "o.mp4");
  // the screen is never an input
  assert.ok(!args.some((a) => /avfoundation|x11grab|gdigrab/.test(a)));
});

/** Fake child process exiting with `code` after emitting `stderr`. */
function fakeSpawn({ code = 0, stderr = "", error = null, onSpawn = () => {} } = {}) {
  const calls = [];
  const spawn = (cmd, args) => {
    calls.push({ cmd, args });
    const child = new EventEmitter();
    child.stdout = new EventEmitter();
    child.stderr = new EventEmitter();
    setImmediate(() => {
      if (error) return child.emit("error", error);
      onSpawn(args);
      if (stderr) child.stderr.emit("data", stderr);
      child.emit("close", code);
    });
    return child;
  };
  spawn.calls = calls;
  return spawn;
}

test("missing ffmpeg: recording is skipped with a note", async () => {
  const r = await checkFfmpeg({ env: {}, spawn: fakeSpawn({ error: Object.assign(new Error("spawn ffmpeg ENOENT"), { code: "ENOENT" }) }) });
  assert.equal(r.ok, false);
  assert.match(r.note, /^Recording skipped, no video was captured: ffmpeg is not installed.*ENOENT/);
});

test("AQK_FFMPEG selects the binary", async () => {
  const spawn = fakeSpawn();
  assert.equal((await checkFfmpeg({ env: { AQK_FFMPEG: "/opt/ff" }, spawn })).ok, true);
  assert.equal(spawn.calls[0].cmd, "/opt/ff");
});

test("frame capture takes screenshots in order, skips failed ones and stops", async () => {
  let t = 1000;
  let n = 0;
  const written = [];
  const sleeps = [];
  let fourth;
  const reachedFourth = new Promise((r) => (fourth = r));
  const cap = startFrameCapture({
    grab: async () => {
      t += 30; // a screenshot takes 30 ms
      n += 1;
      if (n === 2) throw new Error("session restarting");
      return Buffer.from(`png${n}`).toString("base64");
    },
    frameDir: "/f",
    intervalMs: 100,
    now: () => t,
    sleep: async (ms) => {
      sleeps.push(ms);
      t += ms;
      if (n === 4) fourth();
    },
    write: (file, buf) => written.push([file, buf.toString()]),
  });
  await reachedFourth;
  const { frames, lastError } = await cap.stop();
  assert.equal(cap.startedAtMs, 1000);
  assert.deepEqual(written, [
    ["/f/frame-000000.png", "png1"],
    ["/f/frame-000001.png", "png3"],
    ["/f/frame-000002.png", "png4"],
  ]);
  assert.deepEqual(frames.map((f) => f.atMs), [30, 230, 330]);
  assert.deepEqual(sleeps, [70, 70, 70, 70]);
  assert.match(lastError.message, /session restarting/);
});

test("no frames: nothing is encoded and the note says why", async () => {
  const spawn = fakeSpawn();
  const r = await encodeFrames({ frames: [], lastError: new Error("no such window\nmore"), durationMs: 10, cssWidth: 2, outFile: "o", listFile: "l", spawn });
  assert.equal(r.ok, false);
  assert.match(r.note, /no screenshot of the app could be taken: no such window\.$/);
  assert.equal(spawn.calls.length, 0);
});

test("an encode that leaves no file is reported as skipped, never as a recording", async () => {
  const dir = mkdtempSync(join(tmpdir(), "aqk-rec-"));
  const frames = [{ file: join(dir, "f.png"), atMs: 0 }];
  const png = Buffer.alloc(24);
  Buffer.from([0x89, 0x50, 0x4e, 0x47]).copy(png, 0);
  png.write("IHDR", 12, "latin1");
  png.writeUInt32BE(800, 16);
  png.writeUInt32BE(600, 20);
  const fail = await encodeFrames({
    frames, durationMs: 500, cssWidth: 400, outFile: join(dir, "o.mp4"), listFile: join(dir, "l.txt"), readFile: () => png,
    spawn: fakeSpawn({ code: 1, stderr: "Invalid data found\n" }), fileSize: () => 0,
  });
  assert.equal(fail.ok, false);
  assert.match(fail.note, /could not encode the screenshots: Invalid data found/);
  const ok = await encodeFrames({
    frames, durationMs: 500, cssWidth: 400, outFile: join(dir, "o.mp4"), listFile: join(dir, "l.txt"), readFile: () => png,
    spawn: fakeSpawn(), fileSize: () => 42,
  });
  assert.equal(ok.ok, true);
  assert.deepEqual(ok.size, { width: 400, height: 300 });
  const notPng = await encodeFrames({
    frames, durationMs: 500, cssWidth: 400, outFile: join(dir, "o.mp4"), listFile: join(dir, "l.txt"), readFile: () => Buffer.from("x"),
    spawn: fakeSpawn(), fileSize: () => 42,
  });
  assert.match(notPng.note, /not PNG images/);
  assert.match(readFileSync(join(dir, "l.txt"), "utf8"), /duration 0\.500/);
  rmSync(dir, { recursive: true, force: true });
});
