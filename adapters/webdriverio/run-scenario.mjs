#!/usr/bin/env node
/**
 * AQK WebdriverIO scenario runner for Tauri desktop apps.
 *
 * Reads a scenario from AQK_SCENARIO_JSON, launches the app binary AQK_APP_BINARY (a debug/test
 * build containing tauri-plugin-wdio-webdriver) through @wdio/tauri-service with the embedded
 * WebDriver provider, runs the steps and assertions (specs/aqk-scenario.spec.mjs) and writes
 * `{ checks: CheckResult[], warnings: string[] }` JSON to stdout (the contract `aqk` reads; the
 * Playwright adapter writes the bare CheckResult[] array, which `aqk` accepts as well).
 *
 * Rules (AGENTS.md): never report `passed` without evaluating; whatever cannot be evaluated
 * here is `not_checked` with a note saying why.
 *
 * Environment:
 *   AQK_SCENARIO_JSON  scenario as JSON (required)
 *   AQK_APP_BINARY     path of the built debug/test binary (project.yaml `application.binary`)
 *   AQK_PROJECT_ROOT   project directory; evidence paths are written relative to it
 *   AQK_DRY_RUN=1      do not start the app; everything is `not_checked`
 *   AQK_RUN_ID         run id; evidence goes to <root>/.aqk/runs/<run id>/evidence/
 *   AQK_ALLOWED_HOSTS  hosts `navigate` may open
 *   AQK_RECORD=1       capture the app window with ffmpeg to <root>/.aqk/runs/<run id>/recording/recording.mp4
 *                      and write interaction-trace.json there (adapters/webdriverio/record.mjs); when
 *                      capture is not possible a warning says why and no recording is written
 *   AQK_STEP_HOLD_MS   pause after each recorded step (default 700)
 *   AQK_FFMPEG, AQK_RECORD_SCREEN_DEVICE  ffmpeg binary / macOS avfoundation screen index override
 */
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { allNotChecked, firstLine, prepareScenario } from "./lib.mjs";

const raw = process.env.AQK_SCENARIO_JSON;
if (!raw) {
  console.error("AQK_SCENARIO_JSON environment variable is required.");
  process.exit(1);
}

const scenario = prepareScenario(raw);
const adapterDir = dirname(fileURLToPath(import.meta.url));
const emit = (results) => process.stdout.write(JSON.stringify(results, null, 2));
const notChecked = (reason) => {
  emit(allNotChecked(scenario, reason));
  process.exit(0);
};

const REQUIRED = [
  ["@wdio", "cli"],
  ["@wdio", "local-runner"],
  ["@wdio", "mocha-framework"],
  ["@wdio", "tauri-service"],
];
const missing = REQUIRED.map((p) => p.join("/")).filter(
  (name) => !existsSync(join(adapterDir, "node_modules", name)),
);

if (process.env.AQK_DRY_RUN === "1") {
  notChecked(
    missing.length
      ? `${missing.join(", ")} not installed in adapters/webdriverio (run \`npm install\` there to enable live execution); dry run.`
      : "Dry run requested (--dry-run / AQK_DRY_RUN=1); no app session started.",
  );
}
if (missing.length) {
  notChecked(`${missing.join(", ")} not installed in adapters/webdriverio (run \`npm install\` there).`);
}

const projectRoot = process.env.AQK_PROJECT_ROOT || process.cwd();
const configured = process.env.AQK_APP_BINARY;
if (!configured) {
  notChecked(
    "No app binary configured: set `application.binary` in .aqk/project.yaml to the debug/test build of the Tauri app (with tauri-plugin-wdio-webdriver).",
  );
}
const binary = isAbsolute(configured) ? configured : resolve(projectRoot, configured);
if (!existsSync(binary)) {
  notChecked(`App binary not found at ${binary}; build the debug/test binary first (see docs/guides/automated-runs.md).`);
}

const workDir = mkdtempSync(join(tmpdir(), "aqk-wdio-"));
const resultsFile = join(workDir, "results.json");
process.env.AQK_APP_BINARY = binary;
process.env.AQK_RESULTS_FILE = resultsFile;
process.env.AQK_PROJECT_ROOT = projectRoot;

let exitCode;
try {
  const { Launcher } = await import("@wdio/cli");
  // wdio logs to stdout; stdout must stay clean JSON for `aqk`.
  const realWrite = process.stdout.write.bind(process.stdout);
  process.stdout.write = (chunk, ...rest) => process.stderr.write(chunk, ...rest);
  try {
    exitCode = await new Launcher(join(adapterDir, "wdio.conf.mjs"), {}).run();
  } finally {
    process.stdout.write = realWrite;
  }
} catch (e) {
  rmSync(workDir, { recursive: true, force: true });
  notChecked(`WebdriverIO could not start the app session: ${firstLine(e)}`);
}

let results = null;
if (existsSync(resultsFile)) {
  try {
    results = JSON.parse(readFileSync(resultsFile, "utf8"));
  } catch {
    results = null;
  }
}
rmSync(workDir, { recursive: true, force: true });

if (!results) {
  notChecked(
    `No results from the app session (wdio exit code ${exitCode}). The app did not start or the WebDriver plugin did not answer; check that the binary is a debug/test build with tauri-plugin-wdio and tauri-plugin-wdio-webdriver registered. The app was not tested.`,
  );
}
emit(results);
process.exit(0);
