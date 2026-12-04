#!/usr/bin/env node
/**
 * Builds a HyperFrames composition from an AQK video bundle and renders it.
 *
 * Input: a bundle directory made by `aqk video create` (`interaction-trace.json` plus the
 * recorded video it names, e.g. `recording-raw.webm`). Output, next to it:
 *   hyperframes/index.html          root composition: recording, step captions, click markers
 *   hyperframes/assets/<video>      the recording
 *   tutorial.mp4                    only after a successful `hyperframes render`
 *                                   (an FFmpeg transcode made before is kept as tutorial-plain.mp4)
 *
 * The composition is always written (plain files, no tool needed). Rendering needs the
 * HyperFrames CLI; without it the result says `not_available` and no video is produced.
 * Nothing is installed or downloaded by this script: the CLI is taken from AQK_HYPERFRAMES_CMD,
 * else from PATH, else from `npm install` in this directory (see README). The composition loads
 * GSAP from a CDN, so rendering needs network access.
 *
 * Prints one JSON object on stdout: {status, ...}. Exit codes: 0 only for `rendered`;
 * 1 for bad input, `check_failed` and `render_failed`; 2 for `not_available` (no CLI, nothing
 * rendered). Usage and input errors go to stderr as a single line, without a JSON object.
 */
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const CLICK_ACTIONS = new Set(["click", "double_click", "right_click", "check", "uncheck", "select"]);
const FOCUS_ACTIONS = new Set(["fill", "clear", "press", "hover", "upload"]);
const MARKER_MS = 1000;
// HyperFrames does not bundle GSAP; the composition must load it (lint `missing_gsap_script`).
const GSAP_URL = "https://cdn.jsdelivr.net/npm/gsap@3.12.5/dist/gsap.min.js";

const esc = (s) =>
  String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const sec = (ms) => Math.round(ms) / 1000;

/** Pure: trace -> HTML of the root composition. Exported for tests. */
export function buildComposition(trace, videoFile) {
  const width = trace.viewport?.width ?? 1280;
  const height = trace.viewport?.height ?? 720;
  const events = trace.events ?? [];
  const lastEnd = events.reduce((m, e) => Math.max(m, e.timestamp_ms + e.duration_ms), 0);
  const durationMs = Math.max(trace.duration_ms ?? 0, lastEnd);
  const total = events.length;

  const captions = [];
  const markers = [];
  const tweens = [];
  for (const e of events) {
    const start = sec(e.timestamp_ms);
    const dur = sec(e.duration_ms);
    const text = e.caption || e.action;
    captions.push(
      `      <div id="cap-${e.step}" class="clip caption" data-start="${start}" data-duration="${dur}" data-track-index="2">` +
        `<span class="badge">${e.step}/${total}</span>${esc(text)}</div>`,
    );
    tweens.push(
      `tl.fromTo("#cap-${e.step}", { opacity: 0, y: 12 }, { opacity: 1, y: 0, duration: 0.2, ease: "power2.out" }, ${start});`,
    );
    const b = e.bbox;
    if (!b || b.width <= 0 || b.height <= 0) continue;
    const mDur = sec(Math.min(MARKER_MS, e.duration_ms));
    if (CLICK_ACTIONS.has(e.action)) {
      const cx = b.x + b.width / 2;
      const cy = b.y + b.height / 2;
      markers.push(
        `      <div id="mark-${e.step}" class="clip ring" data-start="${start}" data-duration="${mDur}" data-track-index="3" ` +
          `style="left:${cx - 30}px;top:${cy - 30}px"></div>`,
      );
      tweens.push(
        `tl.fromTo("#mark-${e.step}", { scale: 1.8, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.25, ease: "power2.out" }, ${start});`,
      );
    } else if (FOCUS_ACTIONS.has(e.action)) {
      markers.push(
        `      <div id="mark-${e.step}" class="clip frame" data-start="${start}" data-duration="${mDur}" data-track-index="3" ` +
          `style="left:${b.x - 4}px;top:${b.y - 4}px;width:${b.width + 8}px;height:${b.height + 8}px"></div>`,
      );
      tweens.push(`tl.fromTo("#mark-${e.step}", { opacity: 0 }, { opacity: 1, duration: 0.2 }, ${start});`);
    }
  }

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>${esc(trace.scenario_id)} tutorial</title>
  <style>
    html, body { margin: 0; background: #0f172a; }
    #root { position: relative; width: ${width}px; height: ${height}px; overflow: hidden; font-family: Inter, sans-serif; }
    #rec { position: absolute; left: 0; top: 0; width: ${width}px; height: ${height}px; object-fit: contain; }
    .caption { position: absolute; left: ${Math.round(width * 0.1)}px; right: ${Math.round(width * 0.1)}px; bottom: ${Math.round(height * 0.1)}px;
      background: rgba(15, 23, 42, 0.88); color: #f8fafc; border-radius: 10px; padding: 14px 22px;
      font-size: 26px; font-weight: 700; display: flex; align-items: center; gap: 14px; z-index: 5; }
    .badge { background: #38bdf8; color: #0f172a; border-radius: 999px; padding: 2px 12px; font-size: 20px; }
    .ring { position: absolute; width: 60px; height: 60px; box-sizing: border-box; border-radius: 50%;
      border: 5px solid #38bdf8; background: rgba(56, 189, 248, 0.18); z-index: 4; }
    .frame { position: absolute; box-sizing: border-box; border: 4px solid #38bdf8; border-radius: 6px; z-index: 4; }
  </style>
</head>
<body>
  <div id="root" data-composition-id="main" data-start="0" data-duration="${sec(durationMs)}" data-width="${width}" data-height="${height}">
    <video id="rec" class="clip" src="assets/${esc(encodeURI(videoFile))}" data-start="0" data-duration="${sec(durationMs)}" data-track-index="1" muted playsinline></video>
${markers.join("\n")}
${captions.join("\n")}
  </div>
  <script src="${GSAP_URL}"></script>
  <script>
    const tl = gsap.timeline({ paused: true });
    ${tweens.join("\n    ")}
    window.__timelines["main"] = tl;
  </script>
</body>
</html>
`;
}

/** Pure: throws an Error naming the first problem in a parsed interaction trace. Exported for tests. */
export function validateTrace(trace) {
  const bad = (msg) => {
    throw new Error(`Invalid interaction trace: ${msg}`);
  };
  if (!trace || typeof trace !== "object" || Array.isArray(trace)) bad("expected a JSON object");
  if (typeof trace.scenario_id !== "string" || !trace.scenario_id) bad("`scenario_id` must be a non-empty string");
  if (typeof trace.video !== "string" || !trace.video) {
    bad("`video` is missing: the run has no recording. Run `aqk scenario run <id> --automated --driver playwright --record` first");
  }
  if (basename(trace.video) !== trace.video || trace.video === "." || trace.video === "..") {
    bad("`video` must be a plain file name inside the bundle directory");
  }
  if (trace.viewport !== undefined && trace.viewport !== null) {
    const { width, height } = trace.viewport;
    if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
      bad("`viewport` needs a positive `width` and `height`");
    }
  }
  if (trace.duration_ms !== undefined && trace.duration_ms !== null && !(Number.isFinite(trace.duration_ms) && trace.duration_ms >= 0)) {
    bad("`duration_ms` must be a non-negative number");
  }
  if (!Array.isArray(trace.events) || trace.events.length === 0) bad("`events` must be a non-empty array");
  trace.events.forEach((e, i) => {
    const at = `events[${i}]`;
    if (!e || typeof e !== "object") bad(`${at} must be an object`);
    if (!Number.isInteger(e.step)) bad(`${at}.step must be an integer`);
    if (!Number.isFinite(e.timestamp_ms) || e.timestamp_ms < 0) bad(`${at}.timestamp_ms must be a non-negative number`);
    if (!Number.isFinite(e.duration_ms) || e.duration_ms < 0) bad(`${at}.duration_ms must be a non-negative number`);
    if (typeof e.action !== "string" || !e.action) bad(`${at}.action must be a non-empty string`);
    if (e.bbox != null) {
      for (const k of ["x", "y", "width", "height"]) {
        if (!Number.isFinite(e.bbox[k])) bad(`${at}.bbox.${k} must be a number`);
      }
    }
  });
}

const LOCAL_BIN = join(dirname(fileURLToPath(import.meta.url)), "node_modules", ".bin", "hyperframes");

/**
 * The HyperFrames CLI command as [cmd, ...args], or null when it is not available. Order:
 * AQK_HYPERFRAMES_CMD (alone, when set), `hyperframes` on PATH, the copy installed by
 * `npm install` in this directory. Exported for tests.
 */
export function findCli(env = process.env, localBin = LOCAL_BIN) {
  const override = env.AQK_HYPERFRAMES_CMD;
  const candidates = override ? [override.split(/\s+/).filter(Boolean)] : [["hyperframes"], ...(existsSync(localBin) ? [[localBin]] : [])];
  for (const candidate of candidates) {
    if (candidate.length === 0) continue;
    const probe = spawnSync(candidate[0], [...candidate.slice(1), "--version"], { encoding: "utf8", timeout: 120_000, env });
    if (!probe.error && probe.status === 0) return candidate;
  }
  return null;
}

const tail = (r, n = 2000) => `${r.error ? `${r.error.message}\n` : ""}${r.stderr || r.stdout || ""}`.slice(-n);

/**
 * Builds the composition in `<bundleDir>/hyperframes/` and renders it. Returns
 * `{code, result}` (exit code and the JSON object to print); throws an Error for bad input.
 * Exported for tests.
 */
export function run(bundleDir, env = process.env) {
  if (!existsSync(bundleDir) || !statSync(bundleDir).isDirectory()) {
    throw new Error(`Not a directory: ${bundleDir}`);
  }
  const tracePath = join(bundleDir, "interaction-trace.json");
  if (!existsSync(tracePath)) {
    throw new Error(`Missing interaction trace: ${tracePath}. Run \`aqk video create <scenario>\` first.`);
  }
  let trace;
  try {
    trace = JSON.parse(readFileSync(tracePath, "utf8"));
  } catch (e) {
    throw new Error(`Cannot parse ${tracePath}: ${e.message}`);
  }
  validateTrace(trace);
  const videoFile = trace.video;
  if (!existsSync(join(bundleDir, videoFile))) {
    throw new Error(
      `The recorded video ${videoFile} named by the trace is missing in ${bundleDir}. Run \`aqk scenario run <id> --automated --driver playwright --record\` and \`aqk video create <id>\` again.`,
    );
  }

  const projectDir = join(bundleDir, "hyperframes");
  mkdirSync(join(projectDir, "assets"), { recursive: true });
  copyFileSync(join(bundleDir, videoFile), join(projectDir, "assets", videoFile));
  writeFileSync(join(projectDir, "index.html"), buildComposition(trace, videoFile));
  const base = { scenario: trace.scenario_id, steps: trace.events.length, composition: join(projectDir, "index.html") };

  const cli = findCli(env);
  if (!cli) {
    return {
      code: 2,
      result: {
        status: "not_available",
        reason: "HyperFrames CLI not found or not working (PATH or AQK_HYPERFRAMES_CMD, probed with `--version`); composition written, nothing rendered.",
        ...base,
      },
    };
  }

  const exec = (args) => spawnSync(cli[0], [...cli.slice(1), ...args], { cwd: projectDir, encoding: "utf8", env, maxBuffer: 64 * 1024 * 1024 });
  const check = exec(["check", "--json"]);
  if (check.status !== 0) {
    return { code: 1, result: { status: "check_failed", detail: tail(check), ...base } };
  }
  const out = join(projectDir, "render.mp4");
  rmSync(out, { force: true });
  const render = exec(["render", "--quality", "delivery", "-o", out]);
  if (render.status !== 0 || !existsSync(out) || statSync(out).size === 0) {
    return { code: 1, result: { status: "render_failed", detail: tail(render), ...base } };
  }
  const final = join(bundleDir, "tutorial.mp4");
  const plain = join(bundleDir, "tutorial-plain.mp4");
  if (existsSync(final) && !existsSync(plain)) renameSync(final, plain);
  renameSync(out, final);
  return { code: 0, result: { status: "rendered", video: final, ...base } };
}

function main() {
  const [bundleDir, ...extra] = process.argv.slice(2);
  if (!bundleDir || extra.length > 0) {
    console.error("Usage: node render-tutorial.mjs <video-bundle-dir>");
    process.exit(1);
  }
  let outcome;
  try {
    outcome = run(bundleDir);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
  console.log(JSON.stringify(outcome.result));
  process.exit(outcome.code);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main();
