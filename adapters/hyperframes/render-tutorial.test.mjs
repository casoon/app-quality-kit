// node --test adapters/hyperframes/render-tutorial.test.mjs
// The CLI is replaced by a test double (a tiny node script) that only records how it was called
// and writes a placeholder file. These tests cover input validation, exit codes and error
// reporting; they do not prove that a real HyperFrames render works.
import { test } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { buildComposition, findCli, run, validateTrace } from "./render-tutorial.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const script = join(here, "render-tutorial.mjs");

const trace = () => ({
  scenario_id: "demo",
  video: "recording-raw.webm",
  viewport: { width: 1280, height: 720 },
  duration_ms: 3000,
  events: [
    { step: 1, timestamp_ms: 0, duration_ms: 900, action: "click", caption: "Open <menu>", bbox: { x: 10, y: 10, width: 100, height: 40 } },
    { step: 2, timestamp_ms: 1000, duration_ms: 900, action: "fill", bbox: { x: 10, y: 80, width: 200, height: 30 } },
  ],
});

function bundle(t = trace(), { video = true } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "aqk-hf-"));
  writeFileSync(join(dir, "interaction-trace.json"), JSON.stringify(t));
  if (video) writeFileSync(join(dir, "recording-raw.webm"), "not a real video");
  return dir;
}

function fakeCli(mode) {
  const file = join(mkdtempSync(join(tmpdir(), "aqk-hf-cli-")), "fake-cli.mjs");
  writeFileSync(
    file,
    `import { writeFileSync } from "node:fs";
const [cmd, ...rest] = process.argv.slice(2);
const mode = ${JSON.stringify(mode)};
if (cmd === "--version") process.exit(mode === "broken" ? 3 : 0);
if (cmd === "check") { if (mode === "check_fail") { console.error("lint error"); process.exit(1); } process.exit(0); }
if (cmd === "render") {
  if (mode === "render_fail") { console.error("render boom"); process.exit(1); }
  const out = rest[rest.indexOf("-o") + 1];
  if (mode !== "no_output") writeFileSync(out, mode === "empty_output" ? "" : "placeholder-not-a-video");
  process.exit(0);
}
process.exit(9);
`,
  );
  return { AQK_HYPERFRAMES_CMD: `${process.execPath} ${file}` };
}

const env = (extra) => ({ ...process.env, ...extra });
const NO_CLI = { AQK_HYPERFRAMES_CMD: join(tmpdir(), "aqk-hf-no-such-cli") };

test("validateTrace accepts a well-formed trace", () => {
  validateTrace(trace());
});

test("validateTrace names the first problem", () => {
  const cases = [
    [(t) => delete t.scenario_id, /scenario_id/],
    [(t) => delete t.video, /no recording/],
    [(t) => (t.video = "../evil.webm"), /plain file name/],
    [(t) => (t.video = ".."), /plain file name/],
    [(t) => (t.viewport = { width: 0, height: 720 }), /viewport/],
    [(t) => (t.events = []), /non-empty array/],
    [(t) => (t.events[1].timestamp_ms = "soon"), /events\[1\]\.timestamp_ms/],
    [(t) => (t.events[0].bbox.x = null), /bbox\.x/],
  ];
  for (const [mutate, pattern] of cases) {
    const t = trace();
    mutate(t);
    assert.throws(() => validateTrace(t), pattern);
  }
});

test("buildComposition escapes caption text", () => {
  const html = buildComposition(trace(), "recording-raw.webm");
  assert.match(html, /Open &lt;menu&gt;/);
  assert.doesNotMatch(html, /Open <menu>/);
});

test("run: missing directory, trace and video are errors", () => {
  assert.throws(() => run(join(tmpdir(), "aqk-hf-does-not-exist")), /Not a directory/);
  assert.throws(() => run(mkdtempSync(join(tmpdir(), "aqk-hf-"))), /Missing interaction trace/);
  assert.throws(() => run(bundle(trace(), { video: false })), /recorded video recording-raw\.webm/);
});

test("run: unparsable trace is an error", () => {
  const dir = bundle();
  writeFileSync(join(dir, "interaction-trace.json"), "{ nope");
  assert.throws(() => run(dir), /Cannot parse/);
});

test("run: no CLI -> not_available, exit 2, composition still written, no video", () => {
  const dir = bundle();
  const { code, result } = run(dir, env(NO_CLI));
  assert.equal(code, 2);
  assert.equal(result.status, "not_available");
  assert.ok(existsSync(join(dir, "hyperframes", "index.html")));
  assert.ok(!existsSync(join(dir, "tutorial.mp4")));
});

test("run: a CLI whose --version fails counts as not available", () => {
  const { code, result } = run(bundle(), env(fakeCli("broken")));
  assert.equal(code, 2);
  assert.equal(result.status, "not_available");
});

test("run: failing check -> check_failed, exit 1, nothing rendered", () => {
  const dir = bundle();
  const { code, result } = run(dir, env(fakeCli("check_fail")));
  assert.equal(code, 1);
  assert.equal(result.status, "check_failed");
  assert.match(result.detail, /lint error/);
  assert.ok(!existsSync(join(dir, "tutorial.mp4")));
});

test("run: failing, missing or empty render output -> render_failed, exit 1", () => {
  for (const mode of ["render_fail", "no_output", "empty_output"]) {
    const dir = bundle();
    const { code, result } = run(dir, env(fakeCli(mode)));
    assert.equal(code, 1, mode);
    assert.equal(result.status, "render_failed", mode);
    assert.ok(!existsSync(join(dir, "tutorial.mp4")), mode);
  }
});

test("run: successful render -> rendered, exit 0, previous transcode kept as tutorial-plain.mp4", () => {
  const dir = bundle();
  writeFileSync(join(dir, "tutorial.mp4"), "ffmpeg transcode");
  const { code, result } = run(dir, env(fakeCli("ok")));
  assert.equal(code, 0);
  assert.equal(result.status, "rendered");
  assert.equal(readFileSync(join(dir, "tutorial.mp4"), "utf8"), "placeholder-not-a-video");
  assert.equal(readFileSync(join(dir, "tutorial-plain.mp4"), "utf8"), "ffmpeg transcode");
});

test("cli: usage error and input errors exit 1 with a message on stderr", () => {
  const noArgs = spawnSync(process.execPath, [script], { encoding: "utf8" });
  assert.equal(noArgs.status, 1);
  assert.match(noArgs.stderr, /Usage:/);
  const missing = spawnSync(process.execPath, [script, join(tmpdir(), "aqk-hf-does-not-exist")], { encoding: "utf8" });
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /Not a directory/);
  assert.equal(missing.stdout, "");
});

test("cli: not_available prints JSON and exits 2", () => {
  const r = spawnSync(process.execPath, [script, bundle()], { encoding: "utf8", env: env(NO_CLI) });
  assert.equal(r.status, 2);
  assert.equal(JSON.parse(r.stdout).status, "not_available");
});

test("buildComposition loads a pinned GSAP before the timeline script", () => {
  const html = buildComposition(trace(), "recording-raw.webm");
  const m = html.match(/<script src="(https:\/\/[^"]*gsap@\d+\.\d+\.\d+[^"]*)"><\/script>/);
  assert.ok(m, "pinned gsap script tag");
  assert.ok(html.indexOf(m[0]) < html.indexOf("gsap.timeline"));
});

test("findCli: falls back to the locally installed CLI, an override wins alone", () => {
  const dir = mkdtempSync(join(tmpdir(), "aqk-hf-bin-"));
  const bin = join(dir, "hyperframes");
  writeFileSync(bin, "#!/bin/sh\nexit 0\n");
  chmodSync(bin, 0o755);
  assert.deepEqual(findCli({ PATH: "" }, bin), [bin]);
  assert.equal(findCli({ PATH: "" }, join(dir, "missing")), null);
  assert.equal(findCli({ PATH: "", AQK_HYPERFRAMES_CMD: join(dir, "nope") }, bin), null);
});
