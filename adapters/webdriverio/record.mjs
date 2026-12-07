/**
 * Desktop recording for the WebdriverIO adapter (`--record`): interaction trace plus a video made
 * from WebDriver screenshots of the app's web content, encoded with ffmpeg. The screen is never
 * captured, so other windows (even ones covering the app) cannot end up in the video. Pure and
 * injectable so it can be tested without ffmpeg or a driver.
 *
 * Rules (AGENTS.md): a recording is only ever what the screenshots really showed. If ffmpeg is
 * missing or no screenshot could be taken, recording is skipped with a note and nothing is
 * written; step results are never touched by anything in here.
 *
 * The trace format is the one `crates/aqk-core/src/video.rs` reads (`RecordedTrace`) and the
 * Playwright adapter writes: times in milliseconds since the start of the video.
 */
import { spawn as nodeSpawn } from "node:child_process";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Human-readable target description for the trace (never the typed value: no secrets in traces). */
export function describeTarget(t) {
  if (t == null) return null;
  if (typeof t === "string") return t;
  return t.test_id || t.label || t.text || t.selector || (t.role ? `role:${t.role}` : null);
}

/**
 * Collects trace events and keeps them monotonic: a step never starts before the previous one
 * ended and never ends before it started (video.rs rejects anything else).
 */
export function createTraceRecorder() {
  const events = [];
  let lastEnd = 0;
  return {
    events,
    add({ step, action, target, startMs, endMs, outcome, screenshot = null, bbox = null }) {
      const start = Math.max(Math.round(startMs), lastEnd);
      const end = Math.max(Math.round(endMs), start);
      lastEnd = end;
      events.push({
        step,
        action,
        target: describeTarget(target),
        selector: target && typeof target === "object" ? target.selector ?? null : null,
        start_ms: start,
        end_ms: end,
        outcome,
        screenshot,
        bbox,
      });
    },
  };
}

export function buildTrace({ scenarioId, startedAtMs, durationMs, video, viewport, events }) {
  return {
    version: 1,
    scenario_id: scenarioId,
    viewport,
    video: video ?? null,
    duration_ms: Math.max(0, Math.round(durationMs)),
    started_at: new Date(startedAtMs).toISOString(),
    events,
  };
}

const even = (n) => Math.max(2, Math.round(n / 2) * 2);

/** `{ width, height }` from a PNG header, or null when the bytes are not a PNG. */
export function pngSize(buf) {
  if (!buf || buf.length < 24 || buf.readUInt32BE(0) !== 0x89504e47 || buf.toString("latin1", 12, 16) !== "IHDR") return null;
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}

/**
 * Video size: the page width in CSS px and the screenshot's aspect ratio, both even (yuv420p).
 * The screenshot can be taller than `window.innerHeight` reports; scaling by width keeps the
 * picture undistorted and element boxes (CSS px from the top left) on target.
 */
export function videoSize(cssWidth, shot) {
  const width = even(cssWidth);
  return { width, height: even((shot.height * width) / shot.width) };
}

/** Warning text for a recording that was not made. Always says nothing was recorded. */
export function skippedNote(reason) {
  return `Recording skipped, no video was captured: ${reason}.`;
}

function runOnce(spawnFn, cmd, args) {
  return new Promise((resolve) => {
    let out = "";
    let child;
    try {
      child = spawnFn(cmd, args, { stdio: ["ignore", "pipe", "pipe"] });
    } catch (error) {
      return resolve({ error, out, code: null });
    }
    child.stdout?.on("data", (d) => (out += d));
    child.stderr?.on("data", (d) => (out += d));
    child.on("error", (error) => resolve({ error, out, code: null }));
    child.on("close", (code) => resolve({ out, code }));
  });
}

/** `{ ok: true }` when ffmpeg runs, else `{ ok: false, note }`. Checked before any frame is taken. */
export async function checkFfmpeg({ env = process.env, spawn = nodeSpawn } = {}) {
  const ffmpeg = env.AQK_FFMPEG || "ffmpeg";
  const probe = await runOnce(spawn, ffmpeg, ["-hide_banner", "-version"]);
  if (probe.error || probe.code !== 0) {
    const why = probe.error ? probe.error.code || probe.error.message : `exit ${probe.code}`;
    return { ok: false, note: skippedNote(`ffmpeg is not installed or not runnable (${why}); install it, e.g. \`brew install ffmpeg\``) };
  }
  return { ok: true, ffmpeg };
}

/**
 * Takes screenshots of the app's web content (`grab`, e.g. `browser.takeScreenshot()`, base64
 * PNG) one after another, at most one per `intervalMs`, into `frameDir`. Only the webview is ever
 * in a frame: other windows on the screen, even ones covering the app, cannot get into the video.
 * A failed screenshot (e.g. while the app restarts) is skipped; the previous frame stays on screen.
 * Returns `{ startedAtMs, stop, kill }`; `stop()` resolves to the frames `[{ file, atMs }]` with
 * `atMs` relative to `startedAtMs`.
 */
export function startFrameCapture({
  grab,
  frameDir,
  intervalMs = 100,
  now = Date.now,
  sleep = (ms) => new Promise((r) => setTimeout(r, ms)),
  write = writeFileSync,
}) {
  const startedAtMs = now();
  const frames = [];
  let running = true;
  let lastError = null;
  const loop = (async () => {
    while (running) {
      const t0 = now();
      try {
        const png = await grab();
        const file = join(frameDir, `frame-${String(frames.length).padStart(6, "0")}.png`);
        write(file, Buffer.from(png, "base64"));
        frames.push({ file, atMs: Math.max(0, now() - startedAtMs) });
      } catch (e) {
        lastError = e;
      }
      const wait = intervalMs - (now() - t0);
      if (running && wait > 0) await sleep(wait);
    }
  })();
  return {
    startedAtMs,
    stop: async () => {
      running = false;
      await loop;
      return { frames, lastError };
    },
    kill: () => {
      running = false;
    },
  };
}

const quote = (p) => `'${String(p).replace(/'/g, "'\\''")}'`;

/**
 * ffmpeg concat list: each frame stays until the next one; the first from 0, the last until
 * `durationMs`, so video time equals trace time. The last file is listed twice (concat demuxer).
 */
export function concatList(frames, durationMs) {
  const lines = ["ffconcat version 1.0"];
  frames.forEach((f, i) => {
    const from = i === 0 ? 0 : f.atMs;
    const to = i + 1 < frames.length ? frames[i + 1].atMs : Math.max(durationMs, f.atMs + 34);
    lines.push(`file ${quote(f.file)}`, `duration ${(Math.max(to - from, 1) / 1000).toFixed(3)}`);
  });
  if (frames.length) lines.push(`file ${quote(frames[frames.length - 1].file)}`);
  return `${lines.join("\n")}\n`;
}

/** ffmpeg arguments: frames -> constant 30 fps H.264 at the page's CSS size (element boxes match). */
export function encodeArgs({ listFile, outFile, size }) {
  return [
    "-hide_banner", "-f", "concat", "-safe", "0", "-i", listFile,
    "-vf", `scale=${size.width}:${size.height}:flags=lanczos,setsar=1,fps=30`,
    "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-y", outFile,
  ];
}

/**
 * Encodes the frames to `outFile` at `videoSize(cssWidth, <first frame>)`. Resolves to
 * `{ ok: true, size }` only if a non-empty video exists afterwards, else `{ ok: false, note }`.
 */
export async function encodeFrames({
  frames,
  durationMs,
  cssWidth,
  outFile,
  listFile,
  lastError = null,
  env = process.env,
  spawn = nodeSpawn,
  fileSize = (p) => (existsSync(p) ? statSync(p).size : 0),
  readFile = readFileSync,
}) {
  if (!frames.length) {
    const why = lastError ? `: ${String(lastError.message || lastError).split("\n")[0]}` : "";
    return { ok: false, note: skippedNote(`no screenshot of the app could be taken${why}`) };
  }
  const shot = pngSize(readFile(frames[0].file));
  if (!shot || !shot.width || !shot.height) return { ok: false, note: skippedNote("the screenshots are not PNG images") };
  const size = videoSize(cssWidth, shot);
  writeFileSync(listFile, concatList(frames, durationMs));
  const r = await runOnce(spawn, env.AQK_FFMPEG || "ffmpeg", encodeArgs({ listFile, outFile, size }));
  if (!r.error && r.code === 0 && fileSize(outFile) > 0) return { ok: true, size };
  const tail = `${r.error ? r.error.message : ""}${r.out}`.trim().split("\n").filter(Boolean).slice(-2).join(" | ").slice(0, 300);
  return { ok: false, note: skippedNote(`ffmpeg could not encode the screenshots: ${tail || "no output"}`) };
}
