#!/usr/bin/env bash
# Live check of the WebdriverIO adapter against the built fixture app: runs scenarios/persist-note.json
# (fill, click, screenshot, restart_app, persisted_after_restart) in a throwaway AQK project and fails
# unless every check passed and run.json validates. A second run with `--record` must also pass and
# leave a non-empty recording.mp4 and an interaction trace with a box for the fill and click steps.
#
# Usage: live-check.sh <aqk binary> <fixture app binary> <project dir>
# Needs AQK_HOME pointing at the kit checkout, `npm install` in adapters/webdriverio and ffmpeg.
set -euo pipefail
aqk="$1"; app="$2"; proj="$3"
here="$(cd "$(dirname "$0")" && pwd)"

rm -rf "$proj"
mkdir -p "$proj/.aqk/scenarios" "$proj/.aqk/fixtures" "$proj/.aqk/runs"
cp "$here/scenarios/persist-note.json" "$proj/.aqk/scenarios/"
cat > "$proj/.aqk/project.yaml" <<YAML
project:
  name: tauri-fixture
  framework: web
  version: 2
application:
  start: $app
  binary: $app
  platform: [macos, windows, linux]
drivers:
  regression: webdriverio
testing:
  environment: development
  data: fixtures/
  allow_production_data: false
YAML

cd "$proj"
"$aqk" scenario run .aqk/scenarios/persist-note.json --automated --driver webdriverio
run_dir="$(ls -d .aqk/runs/*/ | tail -n 1)"
"$aqk" run validate "$(basename "$run_dir")"
node - "$run_dir/run.json" <<'JS'
const run = JSON.parse(require("node:fs").readFileSync(process.argv[2], "utf8"));
const required = ["step-04", "assert-note-persisted", "assert-no-errors"];
const ids = run.checks.map((c) => c.id);
const missing = required.filter((id) => !ids.includes(id));
const failed = run.checks.filter((c) => c.outcome !== "passed");
for (const c of run.checks) console.log(`${c.outcome.padEnd(12)} ${c.id}: ${c.note}`);
if (missing.length || failed.length) {
  console.error(`live check failed: missing ${JSON.stringify(missing)}, not passed ${JSON.stringify(failed.map((c) => c.id))}`);
  process.exit(1);
}
console.log(`live check passed on ${process.platform}`);
JS

"$aqk" scenario run .aqk/scenarios/persist-note.json --automated --driver webdriverio --record
run_dir="$(ls -d .aqk/runs/*/ | tail -n 1)"
"$aqk" run validate "$(basename "$run_dir")"
node - "$run_dir" <<'JS'
const fs = require("node:fs");
const path = require("node:path");
const dir = process.argv[2];
const run = JSON.parse(fs.readFileSync(path.join(dir, "run.json"), "utf8"));
const problems = run.checks.filter((c) => c.outcome !== "passed").map((c) => `${c.id} is ${c.outcome}: ${c.note}`);
for (const w of run.warnings || []) problems.push(`warning: ${w}`);
const video = path.join(dir, "recording", "recording.mp4");
const size = fs.existsSync(video) ? fs.statSync(video).size : 0;
if (size === 0) problems.push("recording.mp4 is missing or empty");
const tracePath = path.join(dir, "recording", "interaction-trace.json");
const trace = fs.existsSync(tracePath) ? JSON.parse(fs.readFileSync(tracePath, "utf8")) : { events: [] };
for (const action of ["fill", "click"]) {
  const ev = trace.events.find((e) => e.action === action);
  if (!ev?.bbox || ev.bbox.width <= 0 || ev.bbox.height <= 0) problems.push(`trace has no box for the ${action} step`);
}
console.log(`recording: ${size} bytes, viewport ${JSON.stringify(trace.viewport)}, events ${JSON.stringify(trace.events.map((e) => [e.action, e.bbox]))}`);
if (problems.length) {
  console.error(`recorded live check failed:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`recorded live check passed on ${process.platform}`);
JS
