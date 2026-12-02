#!/usr/bin/env node
/**
 * HyperFrames + FFmpeg composition helper for AQK tutorial videos.
 * Reads `interaction-trace.json` in the target video bundle directory and
 * invokes `hyperframes render` if installed, or reports `not_checked`.
 */
import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";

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
const hfCheck = spawnSync("which", ["hyperframes"], { encoding: "utf8" });
if (hfCheck.status !== 0) {
  console.log(
    JSON.stringify({
      status: "not_checked",
      reason: "hyperframes CLI not installed",
      scenario: trace.scenario_id,
      steps: trace.events.length,
    })
  );
  process.exit(0);
}

const outputMp4 = join(bundleDir, "tutorial.mp4");
const res = spawnSync("hyperframes", ["render", "--out", outputMp4], {
  cwd: bundleDir,
  stdio: "inherit",
});
process.exit(res.status ?? 1);
