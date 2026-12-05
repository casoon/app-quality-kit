#!/usr/bin/env bash
# Live check of the WebdriverIO adapter against the built fixture app: runs scenarios/persist-note.json
# (fill, click, screenshot, restart_app, persisted_after_restart) in a throwaway AQK project and fails
# unless every check passed and run.json validates.
#
# Usage: live-check.sh <aqk binary> <fixture app binary> <project dir>
# Needs AQK_HOME pointing at the kit checkout and `npm install` in adapters/webdriverio.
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
