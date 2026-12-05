/**
 * Desktop recording for the WebdriverIO adapter (`--record`): interaction trace plus an ffmpeg
 * window capture. Pure and injectable so it can be tested without ffmpeg or a display.
 *
 * Rules (AGENTS.md): a recording is only ever what ffmpeg really captured. If ffmpeg, the
 * display or the screen-recording permission is missing, capture is skipped with a note and
 * nothing is written; step results are never touched by anything in here.
 *
 * The trace format is the one `crates/aqk-core/src/video.rs` reads (`RecordedTrace`) and the
 * Playwright adapter writes: times in milliseconds since the start of the video.
 */
import { spawn as nodeSpawn } from "node:child_process";
import { existsSync, statSync } from "node:fs";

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

/** Window rect (CSS px, `browser.getWindowRect()`) -> pixels of the screen, even-sized for yuv420p. */
export function captureGeometry(rect, scale = 1) {
  const s = Number.isFinite(scale) && scale > 0 ? scale : 1;
  return {
    outW: even(rect.width),
    outH: even(rect.height),
    x: Math.max(0, Math.round(rect.x * s)),
    y: Math.max(0, Math.round(rect.y * s)),
    w: even(rect.width * s),
    h: even(rect.height * s),
  };
}

/** Index of the first "Capture screen" device in `ffmpeg -f avfoundation -list_devices true -i ""` output. */
export function parseAvfoundationScreen(listing) {
  const m = /\[(\d+)\]\s+Capture screen \d+/.exec(listing || "");
  return m ? m[1] : null;
}

/**
 * ffmpeg arguments capturing the window region; the output is scaled back to the window's CSS
 * size so that element boxes in the trace (CSS px) match the video pixels.
 * Returns `{ args }` or `{ unavailable }` with the reason capture cannot work on this platform.
 */
export function captureArgs(platform, { rect, scale = 1, outFile, fps = 30, screenIndex, display }) {
  const g = captureGeometry(rect, scale);
  const out = ["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-y", outFile];
  const resize = `scale=${g.outW}:${g.outH}`;
  switch (platform) {
    case "darwin":
      if (screenIndex == null) return { unavailable: "no screen capture device found (ffmpeg avfoundation lists none)" };
      return {
        args: ["-hide_banner", "-f", "avfoundation", "-framerate", String(fps), "-capture_cursor", "1", "-i", `${screenIndex}:none`,
          "-vf", `crop=${g.w}:${g.h}:${g.x}:${g.y},${resize}`, ...out],
      };
    case "linux":
      if (!display) return { unavailable: "no X11 display (DISPLAY is not set; Wayland-only sessions are not supported by x11grab)" };
      return {
        args: ["-hide_banner", "-f", "x11grab", "-framerate", String(fps), "-video_size", `${g.w}x${g.h}`, "-i", `${display}+${g.x},${g.y}`,
          "-vf", resize, ...out],
      };
    case "win32":
      return {
        args: ["-hide_banner", "-f", "gdigrab", "-framerate", String(fps), "-offset_x", String(g.x), "-offset_y", String(g.y),
          "-video_size", `${g.w}x${g.h}`, "-i", "desktop", "-vf", resize, ...out],
      };
    default:
      return { unavailable: `window capture is not supported on platform "${platform}"` };
  }
}

const PERMISSION_HINT = /not permitted|permission|denied|not authorized/i;

/** Warning text for a capture that did not start. Always says nothing was recorded. */
export function skippedNote(platform, reason) {
  const hint =
    platform === "darwin" && PERMISSION_HINT.test(reason)
      ? " Grant Screen Recording to the terminal (or host app) running aqk in System Settings > Privacy & Security."
      : "";
  return `Recording skipped, no video was captured: ${reason}.${hint}`;
}

function runOnce(spawnFn, cmd, args) {
  return new Promise((resolve) => {
    let out = "";
    let child;
    try {
      child = spawnFn(cmd, args, { stdio: ["ignore", "pipe", "pipe"] });
    } catch (error) {
      return resolve({ error, out });
    }
    child.stdout?.on("data", (d) => (out += d));
    child.stderr?.on("data", (d) => (out += d));
    child.on("error", (error) => resolve({ error, out }));
    child.on("close", () => resolve({ out }));
  });
}

/**
 * Starts the window capture. Resolves to `{ ok: false, note }` (nothing is running, nothing is
 * written) or `{ ok: true, startedAtMs, stop }` where `stop()` ends ffmpeg cleanly and resolves
 * to `{ ok, note? }`; `ok` is only true if a non-empty video file exists afterwards.
 */
export async function startCapture({
  platform = process.platform,
  env = process.env,
  rect,
  scale = 1,
  outFile,
  spawn = nodeSpawn,
  now = Date.now,
  fileSize = (p) => (existsSync(p) ? statSync(p).size : 0),
  readyTimeoutMs = 8000,
  stopTimeoutMs = 8000,
}) {
  const skip = (reason) => ({ ok: false, note: skippedNote(platform, reason) });
  const ffmpeg = env.AQK_FFMPEG || "ffmpeg";
  if (!rect || !(rect.width > 0) || !(rect.height > 0)) return skip("the window size is unknown");

  const probe = await runOnce(spawn, ffmpeg, ["-hide_banner", "-version"]);
  if (probe.error) {
    return skip(`ffmpeg is not installed or not runnable (${probe.error.code || probe.error.message}); install it, e.g. \`brew install ffmpeg\``);
  }

  let screenIndex = env.AQK_RECORD_SCREEN_DEVICE;
  if (platform === "darwin" && screenIndex == null) {
    const listing = await runOnce(spawn, ffmpeg, ["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""]);
    screenIndex = parseAvfoundationScreen(listing.out);
  }
  const plan = captureArgs(platform, { rect, scale, outFile, screenIndex, display: env.DISPLAY });
  if (plan.unavailable) return skip(plan.unavailable);

  let child;
  try {
    child = spawn(ffmpeg, plan.args, { stdio: ["pipe", "ignore", "pipe"] });
  } catch (e) {
    return skip(`ffmpeg could not be started (${e.message})`);
  }
  let log = "";
  let exited = null;
  const exitWaiters = [];
  const onExit = (code) => {
    if (exited) return;
    exited = { code };
    for (const w of exitWaiters) w();
  };
  child.on("error", (e) => {
    log += `\n${e.message}`;
    onExit(-1);
  });
  child.on("close", onExit);
  const tail = () => log.trim().split("\n").filter(Boolean).slice(-2).join(" | ").slice(0, 300) || "no output";

  // Ready once ffmpeg reports the output stream (input opened); an early exit means it failed.
  const ready = await new Promise((resolve) => {
    const timer = setTimeout(() => resolve("timeout"), readyTimeoutMs);
    const done = (v) => {
      clearTimeout(timer);
      resolve(v);
    };
    exitWaiters.push(() => done("exited"));
    child.stderr?.on("data", (d) => {
      log = (log + d).slice(-4000);
      if (/Output #0|frame=/.test(log)) done("ready");
    });
    if (exited) done("exited");
  });
  if (ready !== "ready") {
    try {
      child.kill("SIGKILL");
    } catch {
      // already gone
    }
    return skip(`ffmpeg did not start capturing (${ready === "timeout" ? "timed out" : `exit ${exited?.code}`}): ${tail()}`);
  }
  const startedAtMs = now();

  const stop = async () => {
    if (!exited) {
      try {
        child.stdin?.write("q");
        child.stdin?.end();
      } catch {
        // ffmpeg already closed stdin
      }
      await new Promise((resolve) => {
        exitWaiters.push(resolve);
        setTimeout(() => {
          if (!exited) {
            try {
              child.kill("SIGINT");
            } catch {
              // already gone
            }
          }
        }, stopTimeoutMs).unref?.();
        setTimeout(resolve, stopTimeoutMs * 2).unref?.();
      });
    }
    if (fileSize(outFile) > 0) return { ok: true };
    return { ok: false, note: skippedNote(platform, `ffmpeg produced no video file: ${tail()}`) };
  };
  const kill = () => {
    try {
      if (!exited) child.kill("SIGKILL");
    } catch {
      // already gone
    }
  };
  return { ok: true, startedAtMs, stop, kill };
}
