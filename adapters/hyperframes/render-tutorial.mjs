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
 * Nothing is installed or downloaded: the CLI is taken from PATH, or from AQK_HYPERFRAMES_CMD
 * (for example "npx hyperframes" if you accept that npx fetches it).
 *
 * Prints one JSON object on stdout: {status, ...}.
 */
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { basename, join } from "node:path";

const CLICK_ACTIONS = new Set(["click", "double_click", "right_click", "check", "uncheck", "select"]);
const FOCUS_ACTIONS = new Set(["fill", "clear", "press", "hover", "upload"]);
const MARKER_MS = 1000;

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
    <video id="rec" class="clip" src="assets/${esc(videoFile)}" data-start="0" data-duration="${sec(durationMs)}" data-track-index="1" muted playsinline></video>
${markers.join("\n")}
${captions.join("\n")}
  </div>
  <script>
    const tl = gsap.timeline({ paused: true });
    ${tweens.join("\n    ")}
    window.__timelines["main"] = tl;
  </script>
</body>
</html>
`;
}

/** The HyperFrames CLI command as [cmd, ...args], or null when it is not available. */
function findCli() {
  const override = process.env.AQK_HYPERFRAMES_CMD;
  const candidate = override ? override.split(/\s+/).filter(Boolean) : ["hyperframes"];
  const probe = spawnSync(candidate[0], [...candidate.slice(1), "--version"], { encoding: "utf8" });
  return probe.error || probe.status !== 0 ? null : candidate;
}

function main() {
  const bundleDir = process.argv[2];
  if (!bundleDir) {
    console.error("Usage: node render-tutorial.mjs <video-bundle-dir>");
    process.exit(1);
  }
  const tracePath = join(bundleDir, "interaction-trace.json");
  if (!existsSync(tracePath)) {
    console.error(`Missing interaction trace: ${tracePath}`);
    process.exit(1);
  }
  const trace = JSON.parse(readFileSync(tracePath, "utf8"));
  if (!trace.video || !existsSync(join(bundleDir, trace.video))) {
    console.error(`The trace names no recorded video in ${bundleDir} (video: ${trace.video ?? "none"}). Run \`aqk scenario run <id> --automated --driver playwright --record\` first.`);
    process.exit(1);
  }

  const projectDir = join(bundleDir, "hyperframes");
  mkdirSync(join(projectDir, "assets"), { recursive: true });
  const videoFile = basename(trace.video);
  copyFileSync(join(bundleDir, trace.video), join(projectDir, "assets", videoFile));
  writeFileSync(join(projectDir, "index.html"), buildComposition(trace, videoFile));
  const base = { scenario: trace.scenario_id, steps: trace.events.length, composition: join(projectDir, "index.html") };

  const cli = findCli();
  if (!cli) {
    console.log(
      JSON.stringify({
        status: "not_available",
        reason: "HyperFrames CLI not found (PATH or AQK_HYPERFRAMES_CMD); composition written, nothing rendered.",
        ...base,
      }),
    );
    return;
  }

  const run = (args) => spawnSync(cli[0], [...cli.slice(1), ...args], { cwd: projectDir, encoding: "utf8" });
  const check = run(["check", "--json"]);
  if (check.status !== 0) {
    console.log(JSON.stringify({ status: "check_failed", detail: (check.stdout || check.stderr || "").slice(0, 2000), ...base }));
    process.exit(1);
  }
  const out = join(projectDir, "render.mp4");
  const render = run(["render", "--quality", "delivery", "-o", out]);
  if (render.status !== 0 || !existsSync(out)) {
    console.log(JSON.stringify({ status: "render_failed", detail: (render.stderr || render.stdout || "").slice(-2000), ...base }));
    process.exit(1);
  }
  const final = join(bundleDir, "tutorial.mp4");
  if (existsSync(final)) renameSync(final, join(bundleDir, "tutorial-plain.mp4"));
  renameSync(out, final);
  console.log(JSON.stringify({ status: "rendered", video: final, ...base }));
}

import { fileURLToPath } from "node:url";
if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main();
