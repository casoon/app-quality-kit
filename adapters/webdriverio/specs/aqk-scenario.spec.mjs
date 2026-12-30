/**
 * Executes the AQK scenario (AQK_SCENARIO_JSON) against the Tauri app that @wdio/tauri-service
 * launched, and writes CheckResult[] to AQK_RESULTS_FILE (read by run-scenario.mjs).
 * Semantics mirror adapters/playwright/run-scenario.mjs; see lib.mjs for the shared pure parts.
 *
 * Never reports `passed` without evaluating; what cannot be evaluated is `not_checked` with a note.
 */
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import {
  IMPACT_TO_SEVERITY,
  NOT_FEASIBLE,
  UNSUPPORTED_ACTION,
  actionabilityInPage,
  actionabilityStep,
  assertionResult,
  countMatches,
  elementId,
  elementRef,
  evaluatePersisted,
  formatDuration,
  findAllInPage,
  firstLine,
  hostAllowed,
  installErrorHook,
  rectInPage,
  describeProbe,
  visibilityProbeInPage,
  visibilityWarning,
  isAbortError,
  isSessionDead,
  isStaleError,
  normalizeExpect,
  parseAllowedHosts,
  parseSessionTimeout,
  parseSize,
  pollDelay,
  prepareScenario,
  remainingNotChecked,
  restartApp,
  selectInPage,
  stepId,
  stepResult,
  textMatches,
  visualEvidenceName,
} from "../lib.mjs";
import { StaleCacheError, parseStepCache, performCacheFirst } from "../step-cache.mjs";
import { cleanupRespawned, createRelaunch } from "../restart.mjs";
import { buildTrace, checkFfmpeg, createTraceRecorder, encodeFrames, startFrameCapture } from "../record.mjs";
import { driverProvider } from "../wdio.conf.mjs";

const scenario = prepareScenario(process.env.AQK_SCENARIO_JSON);
const steps = scenario.steps;
const assertions = scenario.assertions;
const stepCache = parseStepCache(process.env.AQK_STEP_CACHE_JSON);
const allowedHosts = parseAllowedHosts(process.env.AQK_ALLOWED_HOSTS);
const projectRoot = process.env.AQK_PROJECT_ROOT || process.cwd();
const runDir = process.env.AQK_RUN_ID ? join(projectRoot, ".aqk", "runs", process.env.AQK_RUN_ID) : null;
const evidenceDir = runDir
  ? join(runDir, "evidence")
  : join(projectRoot, ".aqk", "runs", "evidence", scenario.id || "scenario");
const WCAG_TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

function evidencePath(name) {
  mkdirSync(evidenceDir, { recursive: true });
  const p = join(evidenceDir, name);
  return { abs: p, rel: relative(projectRoot, p).split(sep).join("/") };
}
function writeEvidence(name, content) {
  const p = evidencePath(name);
  writeFileSync(p.abs, content);
  return p.rel;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function poll(deadline, check) {
  for (let n = 0; ; n++) {
    const r = await check();
    if (r.done || Date.now() > deadline) return r;
    await sleep(pollDelay(n));
  }
}

// Elements are handled as W3C element ids and driven with raw protocol commands. WebdriverIO's
// `$(ref)` / `el.click()` path costs 5-70 s per call against the embedded Tauri driver, the raw
// commands 5-100 ms. Clicks go through pointer actions: the driver's own element click takes
// ~5 s whenever the click changes the DOM, pointer actions ~20 ms (see docs/guides/automated-runs.md).
const TIMEOUT_MS = parseSessionTimeout(process.env.AQK_SESSION_TIMEOUT_MS);

/** Element gone between locate and use (the app re-rendered): `fallback` instead of an error. */
async function unlessStale(fn, fallback) {
  try {
    return await fn();
  } catch (e) {
    if (isStaleError(e)) return fallback;
    throw e;
  }
}

/** `browser.execute` with one retry when the embedded driver aborts the command. */
async function exec(fn, ...args) {
  try {
    return await browser.execute(fn, ...args);
  } catch (e) {
    if (!isAbortError(e)) throw e;
    await sleep(200);
    return await browser.execute(fn, ...args);
  }
}

// ---- target resolution ---------------------------------------------------------------------

async function locateAll(target) {
  if (target == null) throw new Error("target required");
  const paths = (await exec(findAllInPage, target)) || [];
  const ids = [];
  for (const p of paths) {
    if (typeof p === "string") {
      try {
        const id = elementId(await browser.findElement("css selector", p));
        if (id) ids.push(id);
      } catch {
        // element disappeared between execute and findElement
      }
    } else {
      const id = elementId(p);
      if (id) ids.push(id);
    }
  }
  return ids;
}

async function locate(target, timeout = 5000) {
  const r = await poll(Date.now() + timeout, async () => {
    const els = await locateAll(target);
    return { done: els.length > 0, el: els[0] };
  });
  if (!r.el) throw new Error(`Target not found: ${JSON.stringify(target)}`);
  return r.el;
}

// ---- conditions ----------------------------------------------------------------------------

async function evaluate(cond) {
  const type = cond.type;
  const timeout = cond.timeout_ms || 5000;
  const v = cond.value;
  const pass = (note) => ({ outcome: "passed", note });
  const fail = (note) => ({ outcome: "failed", note });
  const skip = (note) => ({ outcome: "not_checked", note });
  try {
    switch (type) {
      case "persisted_after_restart": {
        const { evidence, ...rest } = await evaluatePersisted(cond, {
          restarted,
          evaluate,
          capture: async () => {
            const p = evidencePath(`persisted-${String(cond.id || "check").replace(/[^A-Za-z0-9._-]/g, "_")}.png`);
            await browser.saveScreenshot(p.abs);
            return p.rel;
          },
        });
        return evidence ? { ...rest, evidence } : rest;
      }
      case "visible":
      case "hidden": {
        const want = type === "visible";
        const r = await poll(Date.now() + timeout, async () => {
          const els = await locateAll(cond.target);
          const shown = els.length > 0 && (await unlessStale(() => browser.isElementDisplayed(els[0]), false));
          return { done: shown === want };
        });
        return r.done ? pass(want ? "Target is visible." : "Target is hidden or absent.") : fail(want ? "Target is not visible." : "Target is still visible.");
      }
      case "text_contains":
      case "text_equals": {
        if (v == null) return skip("No expected `value` given.");
        const want = String(v);
        const r = await poll(Date.now() + timeout, async () => {
          const els = await locateAll(cond.target);
          const got = els.length ? ((await unlessStale(() => browser.getElementText(els[0]), "")) ?? "").trim() : "";
          return { done: els.length > 0 && textMatches(type, got, want), got };
        });
        const rel = type === "text_equals" ? "equal to" : "containing";
        return r.done
          ? pass(`Text is ${rel} "${want}".`)
          : fail(`Expected text ${rel} "${want}", got "${(r.got ?? "").slice(0, 200)}".`);
      }
      case "url_contains": {
        if (v == null) return skip("No expected `value` given.");
        let url = "";
        const r = await poll(Date.now() + timeout, async () => {
          url = await browser.getUrl();
          return { done: url.includes(String(v)) };
        });
        return r.done ? pass(`URL contains "${v}".`) : fail(`URL "${url}" does not contain "${v}".`);
      }
      case "count_equals":
      case "count_gte": {
        if (typeof v !== "number") return skip("No numeric `value` given.");
        const r = await poll(Date.now() + timeout, async () => {
          const n = (await locateAll(cond.target)).length;
          return { done: countMatches(type, n, v), n };
        });
        const op = type === "count_equals" ? "==" : ">=";
        return r.done ? pass(`Count ${r.n} ${op} ${v}.`) : fail(`Count is ${r.n}, expected ${op} ${v}.`);
      }
      case "enabled":
      case "disabled": {
        const { done, en } = await poll(Date.now() + timeout, async () => {
          const el = await locate(cond.target, timeout);
          const en = await unlessStale(() => browser.isElementEnabled(el), null);
          return { done: (type === "enabled") === en, en };
        });
        return done ? pass(`Target is ${type}.`) : fail(`Target is ${en ? "enabled" : "disabled"}.`);
      }
      case "attribute_equals": {
        if (!cond.attribute) return skip("No `attribute` given.");
        const { done, got } = await poll(Date.now() + timeout, async () => {
          const el = await locate(cond.target, timeout);
          const got = await unlessStale(() => browser.getElementAttribute(el, cond.attribute), null);
          return { done: got === String(v), got };
        });
        return done
          ? pass(`Attribute ${cond.attribute} equals "${v}".`)
          : fail(`Attribute ${cond.attribute} is ${got == null ? "absent" : `"${got}"`}, expected "${v}".`);
      }
      case "no_console_errors": {
        const errs = (await exec(() => window.__aqkErrors || [])) || [];
        return errs.length === 0
          ? pass("No console errors or uncaught exceptions observed since the error hook was installed (start of the session or last page load).")
          : fail(`${errs.length} console error(s): ${errs.slice(0, 3).join(" | ").slice(0, 300)}`);
      }
      case "a11y_no_violations":
        return await runAxe();
      case "visual_baseline": {
        // Only captures; `aqk` compares against .aqk/baselines/ after the run. The webview
        // viewport (not the full scroll height) is captured: WebDriver has no full-page shot.
        const p = evidencePath(visualEvidenceName(cond.id));
        if (cond.target) writeFileSync(p.abs, Buffer.from(await browser.takeElementScreenshot(await locate(cond.target, timeout)), "base64"));
        else await browser.saveScreenshot(p.abs);
        return { outcome: "not_checked", note: "pending baseline comparison", evidence: [p.rel] };
      }
      default:
        return skip(NOT_FEASIBLE[type] || `Unsupported type "${type}".`);
    }
  } catch (e) {
    if (isSessionDead(e)) return { outcome: "not_checked", note: `session ended: ${describeDead(e)}`, dead: true };
    return fail(`Could not evaluate: ${firstLine(e)}`);
  }
}

function describeDead(e) {
  return isAbortError(e) ? `the WebDriver aborted a command (${firstLine(e)})` : firstLine(e);
}

async function runAxe() {
  let axe;
  try {
    axe = (await import("axe-core")).default;
  } catch {
    return { outcome: "not_checked", note: "axe-core is not installed (run `npm install` in adapters/webdriverio)." };
  }
  await exec(axe.source);
  const res = await browser.executeAsync((tags, done) => {
    window.axe
      .run(document, { runOnly: { type: "tag", values: tags } })
      .then((r) => done({ url: r.url, version: r.testEngine.version, violations: r.violations, incomplete: r.incomplete }))
      .catch((e) => done({ error: String(e && e.message ? e.message : e) }));
  }, WCAG_TAGS);
  if (res.error) return { outcome: "not_checked", note: `axe-core could not run in the webview: ${res.error}` };
  const ev = writeEvidence(
    `axe-${Date.now()}.json`,
    JSON.stringify({ url: res.url, violations: res.violations, incomplete: res.incomplete }, null, 2),
  );
  const incomplete = res.incomplete.length
    ? ` ${res.incomplete.length} rule(s) need manual review (axe "incomplete"); not counted as passed or failed.`
    : "";
  if (res.violations.length === 0) {
    return { outcome: "passed", note: `axe-core ${res.version}: no violations for WCAG 2.0-2.2 A/AA rules.${incomplete}`, evidence: [ev] };
  }
  const list = res.violations
    .map((x) => `[${IMPACT_TO_SEVERITY[x.impact] || "minor"}] ${x.id} (${x.nodes.length} node${x.nodes.length === 1 ? "" : "s"})`)
    .join("; ");
  return { outcome: "failed", note: `${res.violations.length} violation(s): ${list}.${incomplete}`, evidence: [ev] };
}

// ---- steps ---------------------------------------------------------------------------------

/**
 * Playwright-style actionability before a pointer action: visible, enabled, rect unchanged across
 * two consecutive probes (not animating or re-rendering) and receiving events at its click point.
 * Short polls with early exit, bounded; fails naming the condition that never held.
 */
async function waitActionable(el, timeout = 2000) {
  const deadline = Date.now() + timeout;
  let prev = null;
  let cur;
  for (let n = 0; ; n++) {
    cur = await exec(actionabilityInPage, elementRef(el));
    const st = actionabilityStep(prev, cur);
    if (st.ready) return cur.rect ?? null;
    prev = st.prev;
    if (Date.now() > deadline) break;
    await sleep(pollDelay(n));
  }
  throw new Error(`Element is not actionable after ${timeout} ms: ${cur.reason || "its position keeps changing"}`);
}

let actionRect = null; // [x, y, w, h] in CSS px of the element the step acted on, for the recording trace

/** Remembers the element's box for the trace of a recorded run (typing steps have no pointer). */
async function noteRect(el) {
  if (!recording) return;
  actionRect = await exec(rectInPage, elementRef(el)).catch(() => null);
}

/** Pointer actions on an element: `clicks` presses of `button` (null: only move over it). */
async function pointerClicks(el, button, clicks) {
  actionRect = await waitActionable(el);
  const actions = [{ type: "pointerMove", origin: elementRef(el), x: 0, y: 0 }];
  for (let k = 0; k < clicks; k++) actions.push({ type: "pointerDown", button }, { type: "pointerUp", button });
  await browser.performActions([{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions }]);
  await browser.releaseActions();
}

/**
 * Selects options of a native <select>. The embedded driver's option click leaves select.value
 * unchanged, so the result is verified and, if needed, applied in the page with input/change events.
 */
async function selectOptions(el, wanted) {
  const check = (mutate) => exec(selectInPage, elementRef(el), wanted, mutate);
  let r = await check(false);
  if (r.missing.length) throw new Error(`select: no option ${r.missing.map((m) => `"${m}"`).join(", ")}`);
  if (r.applied) return;
  r = await check(true);
  if (!r.applied) throw new Error(`select had no effect: selected value is "${r.values.join(", ")}", expected ${wanted.map((w) => `"${w}"`).join(", ")}`);
}

async function runStep(step, i, T = {}) {
  const t = step.target;
  const v = step.value;
  if (step.dialog) return { unsupported: true, note: "Answering native dialogs (`dialog`) is not supported by the WebdriverIO adapter; do this step manually." };
  switch (step.action) {
    case "navigate": {
      const dest = typeof v === "string" ? v : typeof t === "string" ? t : "";
      if (!dest) return { unsupported: true, note: "navigate needs a `value`: the desktop app is already loaded, there is no base URL to open." };
      const href = new URL(dest, await browser.getUrl()).href;
      if (!hostAllowed(href, allowedHosts)) {
        throw new Error(`Navigation to ${href} blocked: host is neither local nor listed in testing.allowed_hosts.`);
      }
      await browser.url(href);
      await exec(installErrorHook);
      await probeVisibility(`after ${stepId(i)} (navigate)`);
      return;
    }
    case "open_navigation": // in a desktop webview a navigation entry is a link or a button
    case "click": return void (await pointerClicks(await locate(t, T.timeout), 0, 1));
    case "double_click": return void (await pointerClicks(await locate(t, T.timeout), 0, 2));
    case "right_click": return void (await pointerClicks(await locate(t, T.timeout), 2, 1));
    case "fill": {
      const el = await locate(t, T.timeout);
      await browser.elementClear(el);
      await browser.elementSendKeys(el, String(v ?? ""));
      return void (await noteRect(el));
    }
    case "clear": {
      const el = await locate(t, T.timeout);
      await browser.elementClear(el);
      return void (await noteRect(el));
    }
    case "select": {
      const el = await locate(t, T.timeout);
      await selectOptions(el, (Array.isArray(v) ? v : [v]).map(String));
      return void (await noteRect(el));
    }
    case "check":
    case "uncheck": {
      const el = await locate(t, T.timeout);
      const want = step.action === "check";
      if ((await browser.isElementSelected(el)) === want) return;
      await pointerClicks(el, 0, 1);
      if ((await browser.isElementSelected(el)) === want) return;
      await exec((e) => e.click(), elementRef(el)); // the driver click did not toggle it
      if ((await browser.isElementSelected(el)) !== want) throw new Error(`${step.action} had no effect: the element is still ${want ? "unchecked" : "checked"}`);
      return;
    }
    case "press":
      if (t != null) await pointerClicks(await locate(t, T.timeout), 0, 1);
      return void (await browser.keys(String(v)));
    case "hover": return void (await pointerClicks(await locate(t, T.timeout), null, 0));
    case "scroll":
      if (t != null) return void (await exec((e) => e.scrollIntoView({ block: "center" }), elementRef(await locate(t, T.timeout))));
      return void (await exec((dy) => window.scrollBy(0, dy), typeof v === "number" ? v : 400));
    case "wait":
      if (typeof v === "number") return void (await sleep(v));
      if (step.expect) return; // the expectation does the waiting
      throw new Error("wait needs a numeric `value` (ms) or an `expect`");
    case "resize_window": {
      const size = parseSize(v);
      if (!size) throw new Error('resize_window needs a value like "800x600"');
      return void (await browser.setWindowSize(size[0], size[1]));
    }
    case "screenshot": {
      const p = evidencePath(`${stepId(i)}.png`);
      await browser.saveScreenshot(p.abs);
      return { evidence: [p.rel] };
    }
    case "assert":
      if (!step.expect) throw new Error("assert step needs `expect`");
      return;
    case "restart_app": {
      const relaunch = createRelaunch({
        binary: browser.capabilities?.["tauri:options"]?.application || process.env.AQK_APP_BINARY,
        port: browser.options?.port,
        provider: driverProvider,
        state: restartState,
      });
      const r = await restartApp(browser, undefined, { relaunch });
      if (!r.ok) return { unsupported: true, note: r.note };
      restarted = true;
      await browser.execute(installErrorHook);
      await probeVisibility(`after ${stepId(i)} (restart_app)`);
      return;
    }
    default:
      return { unsupported: true };
  }
}

const results = [];
const warnings = []; // conditions of the run itself (run.json `warnings`), never an outcome

/**
 * Records a warning when the app window does not render (rAF paused, #22). Diagnostic only. A
 * window that is still opening gets a few tries (about 2 s) before it counts as not rendering.
 */
async function probeVisibility(when) {
  try {
    let w = null;
    for (let n = 0; n < 4; n++) {
      if (n) await sleep(200);
      w = visibilityWarning(await exec(visibilityProbeInPage, 300), when);
      if (!w) return;
    }
    if (!warnings.includes(w)) warnings.push(w);
  } catch {
    // the probe is a diagnostic; a failing page call shows up in the checks themselves
  }
}

let aborted = null;
let notPerformed = null;
const restartState = { child: null }; // app process respawned by restart_app, stopped in after()
let restarted = false; // a restart_app step was confirmed: persisted_after_restart can be evaluated
let ended = null; // reason once the session is gone or the time is up; nothing is recorded after

function record(r) {
  if (!ended) results.push(r);
}

async function execStep(step, i) {
  if (ended) return;
  const t0 = Date.now();
  try {
    return await execStepInner(step, i);
  } finally {
    if (process.env.AQK_WDIO_TIMING === "1") console.error(`[aqk-wdio] ${stepId(i)} ${step.action}: ${Date.now() - t0} ms`);
  }
}

async function execStepInner(step, i) {
  if (aborted) return void record(stepResult(scenario, i, "not_checked", `Skipped: step ${aborted} failed.`));
  if (notPerformed) {
    return void record(stepResult(scenario, i, "not_checked", `Skipped: step ${notPerformed} was not performed, so the app is not in the state this step expects.`));
  }
  let evidence = [];
  let how; // { resolution, target, note? } of the target that performed the action
  try {
    how = await performCacheFirst(step, stepCache.get(i), (s, t) => runStep(s, i, t));
    const r = how.value;
    if (r && r.unsupported) {
      notPerformed = i + 1;
      return void record(stepResult(scenario, i, "not_checked", r.note || UNSUPPORTED_ACTION[step.action] || `Action "${step.action}" is not supported by the WebdriverIO adapter.`));
    }
    if (r && r.evidence) evidence = r.evidence;
  } catch (e) {
    if (isSessionDead(e)) {
      ended = `session ended: ${describeDead(e)}`;
      return;
    }
    if (e instanceof StaleCacheError) {
      // Never a pass: an agent has to resolve this step again (`aqk run check --action/--target`).
      notPerformed = i + 1;
      return void record(
        stepResult(scenario, i, "not_checked", `Step cache is stale and the step's own target failed: ${e.message}. An agent must resolve this step again.`, [], { reason: "other" }),
      );
    }
    aborted = i + 1;
    return void record(stepResult(scenario, i, "failed", `Action failed: ${firstLine(e)}`, [], { resolution: "scenario" }));
  }
  const extra = { resolution: how.resolution };
  const lead = how.note ? `${how.note} ` : how.resolution === "cache" ? "Cached target used. " : "";
  const exp = normalizeExpect(step.expect);
  if (!exp) return void record(stepResult(scenario, i, "passed", `${lead}Action executed.`, evidence, extra));
  const ev = await evaluate(exp);
  if (ev.dead) {
    ended = ev.note;
    return;
  }
  if (ev.outcome === "failed") {
    aborted = i + 1;
    record(stepResult(scenario, i, "failed", `${lead}Action executed; expectation failed: ${ev.note} [${describeProbe(await exec(visibilityProbeInPage, 300).catch(() => null))}]`, [...evidence, ...(ev.evidence || [])], extra));
  } else if (ev.outcome === "passed") {
    record(stepResult(scenario, i, "passed", `${lead}Action executed; expectation met: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  } else {
    record(stepResult(scenario, i, "not_checked", `${lead}Action executed; expectation not evaluated: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  }
}

// Whatever was not done when the session ended or mocha timed out is `not_checked` with the reason.
function persist(reason) {
  if (!ended && results.length < steps.length + assertions.length) ended = reason;
  if (ended) results.push(...remainingNotChecked(scenario, results.length, ended));
  writeFileSync(process.env.AQK_RESULTS_FILE, JSON.stringify({ checks: results, warnings }, null, 2));
}
let persisted = false;

// ---- recording (AQK_RECORD=1): video from WebDriver screenshots + interaction trace -----------
// Only the app's web content is in the video (never the screen). A recording is only kept when
// ffmpeg encoded real screenshots; otherwise a warning says why and no trace is written. Step
// results are never affected.
const recordRequested = process.env.AQK_RECORD === "1";
const recordingDir = runDir ? join(runDir, "recording") : null;
const stepHoldMs = Number(process.env.AQK_STEP_HOLD_MS ?? 700) || 0;
const traceRecorder = createTraceRecorder();
let recording = null; // { stop, kill, startedAtMs, cssWidth, file, frameDir }
const sinceStart = () => (recording ? Date.now() - recording.startedAtMs : 0);

function recordingWarning(note) {
  if (!warnings.includes(note)) warnings.push(note);
}

async function beginRecording() {
  if (!recordRequested) return;
  if (!recordingDir) return recordingWarning("Recording skipped, no video was captured: no run directory (AQK_RUN_ID is not set).");
  try {
    const ff = await checkFfmpeg();
    if (!ff.ok) return recordingWarning(ff.note);
    const cssWidth = await exec(() => window.innerWidth);
    const frameDir = join(recordingDir, "frames");
    rmSync(frameDir, { recursive: true, force: true });
    mkdirSync(frameDir, { recursive: true });
    const cap = startFrameCapture({ grab: () => browser.takeScreenshot(), frameDir });
    recording = {
      stop: cap.stop,
      kill: cap.kill,
      startedAtMs: cap.startedAtMs,
      file: join(recordingDir, "recording.mp4"),
      frameDir,
      cssWidth,
    };
  } catch (e) {
    recordingWarning(`Recording skipped, no video was captured: ${firstLine(e)}`);
  }
}

/** Element box ([x, y, w, h], CSS px in the page) in video coordinates (the video is the page). */
function boxInVideo(r) {
  if (!recording || !r) return null;
  return { x: Math.round(r[0]), y: Math.round(r[1]), width: Math.round(r[2]), height: Math.round(r[3]) };
}

async function finishRecording() {
  if (!recording) return;
  const rec = recording;
  recording = null;
  const endMs = Date.now() - rec.startedAtMs;
  try {
    const { frames, lastError } = await rec.stop();
    const enc = await encodeFrames({
      frames,
      lastError,
      durationMs: endMs,
      cssWidth: rec.cssWidth,
      outFile: rec.file,
      listFile: join(rec.frameDir, "frames.txt"),
    });
    if (!enc.ok) return recordingWarning(enc.note);
    writeFileSync(
      join(recordingDir, "interaction-trace.json"),
      JSON.stringify(
        buildTrace({
          scenarioId: scenario.id || "scenario",
          startedAtMs: rec.startedAtMs,
          durationMs: endMs,
          video: "recording.mp4",
          viewport: enc.size,
          events: traceRecorder.events,
        }),
        null,
        2,
      ),
    );
  } catch (e) {
    recordingWarning(`Recording skipped, no video was captured: ${firstLine(e)}`);
  } finally {
    rmSync(rec.frameDir, { recursive: true, force: true });
  }
}

// The service only knows the original app PID, so the respawned process is stopped here.
process.on("exit", () => {
  try {
    if (restartState.child?.pid) process.kill(restartState.child.pid, "SIGKILL");
  } catch {
    // already gone
  }
  recording?.kill?.(); // a capture left running when the session was cut short
});

describe("AQK scenario", () => {
  after(async () => {
    const r = await cleanupRespawned(restartState);
    if (!r.ok) console.error(`AQK: ${r.note}`);
  });

  afterEach(() => {
    // Reached without the test body finishing: mocha's timeout fired (the body may still run).
    if (!persisted) {
      persisted = true;
      persist(`session ended: timeout after ${formatDuration(TIMEOUT_MS)} (AQK_SESSION_TIMEOUT_MS)`);
    }
  });

  it(`runs ${scenario.id || "scenario"}`, async () => {
    try {
      await exec(installErrorHook);
      await probeVisibility("at session start");
      await beginRecording();
      for (let i = 0; i < steps.length; i++) {
        const skipped = Boolean(aborted || notPerformed || ended);
        const before = results.length;
        const startMs = sinceStart();
        actionRect = null;
        await execStep(steps[i], i);
        if (recording && !skipped && results.length > before) {
          if (stepHoldMs > 0) await sleep(stepHoldMs);
          const res = results[before];
          traceRecorder.add({
            step: i + 1,
            action: steps[i].action,
            target: steps[i].target,
            startMs,
            endMs: sinceStart(),
            outcome: res.outcome,
            screenshot: (res.evidence || []).find((e) => e.endsWith(".png")) ?? null,
            bbox: boxInVideo(actionRect),
          });
        }
      }

      for (let i = 0; i < assertions.length && !ended; i++) {
        const a = assertions[i];
        if (typeof a === "string") {
          record(assertionResult(scenario, a, i, "not_checked", "Assertion has no `type`; nothing machine-evaluable."));
          continue;
        }
        if (aborted && a.type !== "no_console_errors") {
          record(assertionResult(scenario, a, i, "not_checked", `Not evaluated: step ${aborted} failed, app state is not the one the scenario describes.`));
          continue;
        }
        if (notPerformed && a.type !== "no_console_errors") {
          record(assertionResult(scenario, a, i, "not_checked", `Not evaluated: step ${notPerformed} could not be performed here, app state is not the one the scenario describes.`));
          continue;
        }
        const ev = await evaluate(a);
        if (ev.dead) ended = ev.note;
        else record(assertionResult(scenario, a, i, ev.outcome, ev.note, ev.evidence || []));
      }
    } catch (e) {
      ended = ended || `session ended: ${describeDead(e)}`;
    } finally {
      await finishRecording();
      if (!persisted) {
        persisted = true;
        persist("session ended before this check ran");
      }
    }
  });
});
