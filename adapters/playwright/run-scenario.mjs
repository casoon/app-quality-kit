#!/usr/bin/env node
/**
 * AQK Playwright + axe-core scenario runner.
 *
 * Reads a scenario from AQK_SCENARIO_JSON, drives a Chromium browser against AQK_APP_URL
 * and writes CheckResult[] JSON to stdout (the contract `aqk` reads).
 *
 * Rules (AGENTS.md): never report `passed` without evaluating; whatever cannot be evaluated
 * here is `not_checked` with a note saying why.
 *
 * Environment:
 *   AQK_SCENARIO_JSON  scenario as JSON (required)
 *   AQK_APP_URL        base URL of the running web app; without it everything is `not_checked` (no guessed
 *                      default: another app could be running there)
 *   AQK_PROJECT_ROOT   project directory; evidence paths are written relative to it
 *   AQK_DRY_RUN=1      do not start a browser; everything is `not_checked`
 *   AQK_RECORD=1       record a video (Playwright `recordVideo`) and write an interaction trace
 *   AQK_RUN_ID         run id; evidence (axe JSON, screenshots) goes to <root>/.aqk/runs/<run id>/evidence/,
 *                      with AQK_RECORD the recording to <root>/.aqk/runs/<run id>/recording/
 *                      (`recording.webm`, `interaction-trace.json`). Without it: <root>/.aqk/runs/evidence/<scenario>/
 *   AQK_STEP_CACHE_JSON valid step cache entries as `{"<step number>": <concrete target>}` (validated by `aqk`);
 *                      a step tries its cached target first, see step-cache.mjs
 *   AQK_STEP_HOLD_MS   pause after each step while recording so the result is visible (default 700)
 *
 * Motion/rendering: `emulate`, `scroll_sweep` and `idle_wait` steps and `rendering_budget` / `idle_budget`
 * assertions (see motion-metrics.mjs); `reduced_motion_safe` / `css_compositor_audit` (see motion-audit.mjs). Their evidence JSON lands next to the other evidence.
 *
 * axe impact -> AQK severity: critical -> critical, serious -> major, moderate -> minor,
 * minor -> improvement.
 */
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { StaleCacheError, parseStepCache, performCacheFirst } from "./step-cache.mjs";
import { auditInitScript } from "./motion-audit.mjs";
import { DEFAULT_IDLE_MS, installCollector } from "./motion-metrics.mjs";
import { guardNavigation, watchNewWindows } from "./navigation-guard.mjs";
import {
  IMPACT_TO_SEVERITY,
  MOTION_ASSERTIONS,
  assertId,
  firstLine,
  hostAllowed as checkHostAllowed,
  normalizeExpect,
  resolveFixtures,
  stepId,
  stepRecord,
  describesErrorPage,
} from "./helpers.mjs";
import { createMotionRunner } from "./motion-runner.mjs";

const raw = process.env.AQK_SCENARIO_JSON;
if (!raw) {
  console.error("AQK_SCENARIO_JSON environment variable is required.");
  process.exit(1);
}

const parsed = JSON.parse(raw);
const fixtureValues = parsed.fixtures ?? {};
const scenario = {
  ...parsed,
  steps: resolveFixtures(parsed.steps ?? [], fixtureValues),
  assertions: resolveFixtures(parsed.assertions ?? [], fixtureValues),
};
const category = scenario.category || "functional";
const adapterDir = dirname(fileURLToPath(import.meta.url));
const baseUrl = process.env.AQK_APP_URL;
const allowedHosts = (process.env.AQK_ALLOWED_HOSTS ??
  "localhost,127.0.0.1,::1,*.localhost,*.test").split(",").map((h) => h.trim().toLowerCase()).filter(Boolean);
const dryRun = process.env.AQK_DRY_RUN === "1";
const record = process.env.AQK_RECORD === "1";
const stepHoldMs = Number(process.env.AQK_STEP_HOLD_MS ?? 700);
const VIEWPORT = { width: 1280, height: 720 };
const steps = scenario.steps || [];
const assertions = scenario.assertions || [];

const needsMotion =
  steps.some((s) => s.action === "idle_wait") ||
  assertions.some((a) => a && typeof a === "object" && MOTION_ASSERTIONS.includes(a.type));

/** `extra`: `resolution` ("cache" | "scenario"), `reason`, or the `target` actually used. */
function stepResult(i, outcome, note, evidence = [], { target, ...extra } = {}) {
  const step = stepRecord(parsed.steps[i]); // unresolved: keeps fixture names, not their values
  if (target != null) step.target = target;
  return {
    id: stepId(i),
    category,
    title: `Step ${i + 1}: ${steps[i].action}`,
    outcome,
    note,
    evidence,
    step,
    ...extra,
  };
}

function assertionResult(a, i, outcome, note, evidence = []) {
  const id = typeof a === "string" ? a : a.id || `assertion-${i + 1}`;
  const isA11y = typeof a === "object" && a.type === "a11y_no_violations";
  const isMotion = typeof a === "object" && MOTION_ASSERTIONS.includes(a.type);
  return {
    id: assertId(a, i),
    category: isA11y ? "accessibility" : isMotion ? "performance" : category,
    title: isA11y ? `axe-core accessibility check: ${id}` : `Assertion: ${id}`,
    outcome,
    note,
    evidence,
  };
}

function emit(results) {
  process.stdout.write(JSON.stringify(results, null, 2));
}

function allNotChecked(reason) {
  return [
    ...steps.map((_, i) => stepResult(i, "not_checked", reason)),
    ...assertions.map((a, i) => assertionResult(a, i, "not_checked", reason)),
  ];
}

if (dryRun) {
  const hasPw = existsSync(join(adapterDir, "node_modules", "@playwright", "test"));
  emit(
    allNotChecked(
      hasPw
        ? "Dry run requested (--dry-run / AQK_DRY_RUN=1); no browser session started."
        : "@playwright/test not installed in adapters/playwright (run `npm install` there to enable live execution); dry run.",
    ),
  );
  process.exit(0);
}

if (!baseUrl) {
  emit(allNotChecked("No app URL given (AQK_APP_URL): set `application.url` in .aqk/project.yaml to the address of the app under test."));
  process.exit(0);
}

let chromium;
let AxeBuilder = null;
try {
  ({ chromium } = await import("@playwright/test"));
} catch {
  emit(allNotChecked("@playwright/test is not installed in adapters/playwright (run `npm install` there)."));
  process.exit(0);
}
try {
  AxeBuilder = (await import("@axe-core/playwright")).default;
} catch {
  // axe assertions become not_checked below
}

let browser;
try {
  browser = await chromium.launch();
} catch (e) {
  emit(
    allNotChecked(
      `Could not launch Chromium (run \`npx playwright install chromium\` in adapters/playwright): ${firstLine(e)}`,
    ),
  );
  process.exit(0);
}

const projectRoot = process.env.AQK_PROJECT_ROOT || process.cwd();

/** Relative upload paths are relative to the project's `.aqk/` directory (where fixtures live), else to the root. */
function resolveUploadPath(p) {
  if (isAbsolute(p)) return p;
  const inAqk = join(projectRoot, ".aqk", p);
  return existsSync(inAqk) ? inAqk : join(projectRoot, p);
}
const runDir = process.env.AQK_RUN_ID ? join(projectRoot, ".aqk", "runs", process.env.AQK_RUN_ID) : null;
const evidenceDir = runDir
  ? join(runDir, "evidence")
  : join(projectRoot, ".aqk", "runs", "evidence", scenario.id || "scenario");
const recordingDir = runDir ? join(runDir, "recording") : join(evidenceDir, "recording");
function writeEvidence(name, content) {
  mkdirSync(evidenceDir, { recursive: true });
  const p = join(evidenceDir, name);
  writeFileSync(p, content);
  return relative(projectRoot, p).split(sep).join("/");
}


// The video starts when the page is created; trace timestamps are relative to this moment.
const videoT0 = Date.now();
const context = await browser.newContext({
  viewport: VIEWPORT,
  ...(record ? { recordVideo: { dir: join(recordingDir, "tmp"), size: VIEWPORT } } : {}),
});
if (needsMotion) {
  await context.addInitScript(installCollector);
  await context.addInitScript({ content: auditInitScript() });
}
const page = await context.newPage();
let blockedNavigation = null; // address of a navigation the guard cancelled, until a step reports it
const guard = {
  hostAllowed: (href) => checkHostAllowed(href, allowedHosts),
  onBlocked: (href) => (blockedNavigation = href),
};
await guardNavigation(context, page, guard);
watchNewWindows(context, page, guard);
let currentStep = steps[0]; // its `dialog` answers native dialogs; the first step's also covers the initial load
let dialogNote = ""; // the last dialog the current step opened, and how it was answered
let unansweredDialog = null; // a confirm/prompt the scenario gives no answer for, until a step reports it
context.on("dialog", (dialog) => {
  const kind = dialog.type();
  const answer = currentStep?.dialog;
  const text = `${kind} dialog "${dialog.message().slice(0, 120)}"`;
  if (!answer && (kind === "confirm" || kind === "prompt")) unansweredDialog ??= text;
  // An alert has one button, and leaving the page is what the step asked for.
  const accept = answer ? answer === "accept" : kind === "alert" || kind === "beforeunload";
  dialogNote = `${text} ${accept ? "accepted" : "dismissed"}. `;
  const done = accept ? dialog.accept(kind === "prompt" ? dialog.defaultValue() : undefined) : dialog.dismiss();
  done.catch(() => {}); // the page is already gone
});
const sinceStart = () => Date.now() - videoT0;
const consoleErrors = [];
page.on("console", (m) => {
  if (m.type() === "error") consoleErrors.push(m.text());
});
page.on("pageerror", (e) => consoleErrors.push(`Uncaught: ${firstLine(e)}`));

// ---- target resolution -------------------------------------------------------------------

function locateAll(target) {
  if (target == null) throw new Error("target required");
  if (typeof target === "string") return byLabelOrText(target);
  if (target.test_id) return page.getByTestId(target.test_id);
  if (target.selector) return page.locator(target.selector);
  if (target.role) {
    const name = target.label || target.text;
    return page.getByRole(target.role, name ? { name } : {});
  }
  if (target.label) return byLabelOrText(target.label);
  if (target.text) return page.getByText(target.text);
  throw new Error("empty target");
}

function byLabelOrText(s) {
  return page
    .getByLabel(s)
    .or(page.getByRole("button", { name: s }))
    .or(page.getByRole("link", { name: s }))
    .or(page.getByText(s, { exact: true }));
}

const locate = (target) => locateAll(target).first();

// ---- motion / rendering measurement -------------------------------------------------------

const motion = createMotionRunner({ context, page, writeEvidence });

// ---- condition evaluation ----------------------------------------------------------------
// Shared by step `expect` and scenario assertions. Returns {outcome, note, evidence?}.

const NOT_FEASIBLE = {
  command_exit_zero: "Shell commands are not executed by the browser adapter.",
  custom: "Custom expectations have no machine-evaluable definition.",
};

async function poll(deadline, check) {
  for (;;) {
    const r = await check();
    if (r.done || Date.now() > deadline) return r;
    await page.waitForTimeout(100);
  }
}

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
        if (!restarted) return skip("No restart_app step ran before this check, so persistence was not exercised.");
        if (cond.target == null) return skip("No `target` given to look for after the restart.");
        const r = await evaluate({ ...cond, type: v != null ? "text_contains" : "visible" });
        return { ...r, note: `After restart: ${r.note}` };
      }
      case "visible":
        await locate(cond.target).waitFor({ state: "visible", timeout });
        return pass("Target is visible.");
      case "hidden":
        await locate(cond.target).waitFor({ state: "hidden", timeout });
        return pass("Target is hidden or absent.");
      case "text_contains":
      case "text_equals": {
        if (v == null) return skip("No expected `value` given.");
        const loc = locate(cond.target);
        const want = String(v);
        const r = await poll(Date.now() + timeout, async () => {
          const got = ((await loc.textContent({ timeout })) ?? "").trim();
          return { done: type === "text_equals" ? got === want : got.includes(want), got };
        });
        const rel = type === "text_equals" ? "equal to" : "containing";
        return r.done
          ? pass(`Text is ${rel} "${want}".`)
          : fail(`Expected text ${rel} "${want}", got "${r.got.slice(0, 200)}".`);
      }
      case "url_contains": {
        if (v == null) return skip("No expected `value` given.");
        const r = await poll(Date.now() + timeout, async () => ({ done: page.url().includes(String(v)) }));
        return r.done ? pass(`URL contains "${v}".`) : fail(`URL "${page.url()}" does not contain "${v}".`);
      }
      case "count_equals":
      case "count_gte": {
        if (typeof v !== "number") return skip("No numeric `value` given.");
        const loc = locateAll(cond.target);
        const r = await poll(Date.now() + timeout, async () => {
          const n = await loc.count();
          return { done: type === "count_equals" ? n === v : n >= v, n };
        });
        const op = type === "count_equals" ? "==" : ">=";
        return r.done ? pass(`Count ${r.n} ${op} ${v}.`) : fail(`Count is ${r.n}, expected ${op} ${v}.`);
      }
      case "enabled":
      case "disabled": {
        const loc = locate(cond.target);
        await loc.waitFor({ state: "attached", timeout });
        const { done, en } = await poll(Date.now() + timeout, async () => {
          const en = await loc.isEnabled({ timeout });
          return { done: (type === "enabled") === en, en };
        });
        return done ? pass(`Target is ${type}.`) : fail(`Target is ${en ? "enabled" : "disabled"}.`);
      }
      case "attribute_equals": {
        if (!cond.attribute) return skip("No `attribute` given.");
        const loc = locate(cond.target);
        const { done, got } = await poll(Date.now() + timeout, async () => {
          const got = await loc.getAttribute(cond.attribute, { timeout });
          return { done: got === String(v), got };
        });
        return done
          ? pass(`Attribute ${cond.attribute} equals "${v}".`)
          : fail(`Attribute ${cond.attribute} is ${got === null ? "absent" : `"${got}"`}, expected "${v}".`);
      }
      case "no_console_errors":
        return consoleErrors.length === 0
          ? pass("No console errors or uncaught exceptions observed during the session.")
          : fail(`${consoleErrors.length} console error(s): ${consoleErrors.slice(0, 3).join(" | ").slice(0, 300)}`);
      case "a11y_no_violations":
        return await runAxe();
      case "rendering_budget":
        return await motion.evalRenderingBudget(cond);
      case "idle_budget":
        return await motion.evalIdleBudget(cond);
      case "css_compositor_audit":
        return await motion.evalCompositorAudit(cond);
      case "reduced_motion_safe":
        return await motion.evalReducedMotionSafe(cond);
      case "visual_baseline": {
        // The adapter only captures; `aqk` compares against .aqk/baselines/ after the run.
        const shot = { animations: "disabled", caret: "hide" };
        const png = cond.target
          ? await locate(cond.target).screenshot({ ...shot, timeout })
          : await page.screenshot({ ...shot, fullPage: true });
        const name = `visual-${String(cond.id).replace(/[^A-Za-z0-9._-]/g, "_")}.png`;
        return { outcome: "not_checked", note: "pending baseline comparison", evidence: [writeEvidence(name, png)] };
      }
      default:
        return skip(NOT_FEASIBLE[type] || `Unsupported type "${type}".`);
    }
  } catch (e) {
    return fail(`Could not evaluate: ${firstLine(e)}`);
  }
}

async function runAxe() {
  if (!AxeBuilder) {
    return { outcome: "not_checked", note: "@axe-core/playwright is not installed (run `npm install` in adapters/playwright)." };
  }
  const res = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  const ev = writeEvidence(
    `axe-${Date.now()}.json`,
    JSON.stringify({ url: res.url, violations: res.violations, incomplete: res.incomplete }, null, 2),
  );
  const incomplete = res.incomplete.length
    ? ` ${res.incomplete.length} rule(s) need manual review (axe "incomplete"); not counted as passed or failed.`
    : "";
  if (res.violations.length === 0) {
    return { outcome: "passed", note: `axe-core ${res.testEngine.version}: no violations for WCAG 2.0-2.2 A/AA rules.${incomplete}`, evidence: [ev] };
  }
  const list = res.violations
    .map((x) => `[${IMPACT_TO_SEVERITY[x.impact] || "minor"}] ${x.id} (${x.nodes.length} node${x.nodes.length === 1 ? "" : "s"})`)
    .join("; ");
  return { outcome: "failed", note: `${res.violations.length} violation(s): ${list}.${incomplete}`, evidence: [ev] };
}

// ---- network bounds ----------------------------------------------------------------------

const { hostAllowed } = guard;

/** Fails the step during (or right after) which the guard cancelled a navigation. */
function reportBlockedNavigation(i) {
  if (!blockedNavigation) return;
  const note = `Navigation to ${blockedNavigation} blocked: host is neither local nor listed in testing.allowed_hosts.`;
  blockedNavigation = null;
  if (i < 0 || (aborted && aborted !== i + 1)) return;
  aborted = i + 1;
  results[i] = { ...results[i], outcome: "failed", note };
}

/** A dialog without an answer in the scenario was dismissed: the step did not do what it describes. */
function reportUnansweredDialog(i) {
  if (!unansweredDialog || i < 0) return;
  const note = `The step opened a ${unansweredDialog} and the scenario does not say how to answer it; it was dismissed. Set \`dialog: accept\` or \`dialog: dismiss\` on the step.`;
  unansweredDialog = null;
  if (notPerformed || (aborted && aborted !== i + 1)) return;
  aborted = null;
  notPerformed = i + 1;
  results[i] = { ...results[i], outcome: "not_checked", note };
}

// ---- HTTP errors -------------------------------------------------------------------------

const httpStatus = (response) => response?.status() ?? 0; // no response: same-document navigation

/** Fails a page load answered with an HTTP error, unless the step's `expect` describes that error page. */
function checkResponse(response, step) {
  const status = httpStatus(response);
  if (status < 400) return undefined;
  const what = `HTTP ${status} from ${response.url()}.`;
  if (describesErrorPage(step.expect)) return { note: `${what} ` };
  throw new Error(`${what} If the step is meant to open this error page, add an \`expect\` for its content.`);
}

// ---- step execution ----------------------------------------------------------------------

const stepCache = parseStepCache(process.env.AQK_STEP_CACHE_JSON);

async function runStep(step, i, T = { timeout: 5000 }) {
  const t = step.target;
  const v = step.value;
  switch (step.action) {
    case "navigate": {
      const dest = typeof v === "string" ? v : typeof t === "string" ? t : "";
      const href = dest ? new URL(dest, baseUrl).href : baseUrl;
      if (!hostAllowed(href)) {
        throw new Error(`Navigation to ${href} blocked: host is neither local nor listed in testing.allowed_hosts.`);
      }
      return checkResponse(await page.goto(href), step);
    }
    case "open_navigation": // in a web app a navigation entry is a link or a button
    case "click": return void (await locate(t).click(T));
    case "double_click": return void (await locate(t).dblclick(T));
    case "right_click": return void (await locate(t).click({ button: "right", ...T }));
    case "fill": return void (await locate(t).fill(String(v ?? ""), T));
    case "clear": return void (await locate(t).clear(T));
    case "select": return void (await locate(t).selectOption(Array.isArray(v) ? v.map(String) : String(v), T));
    case "check": return void (await locate(t).check(T));
    case "uncheck": return void (await locate(t).uncheck(T));
    case "press":
      if (t != null) return void (await locate(t).press(String(v), T));
      return void (await page.keyboard.press(String(v)));
    case "hover": return void (await locate(t).hover(T));
    case "scroll":
      if (t != null) return void (await locate(t).scrollIntoViewIfNeeded(T));
      return void (await page.mouse.wheel(0, typeof v === "number" ? v : 400));
    case "wait":
      if (typeof v === "number") return void (await page.waitForTimeout(v));
      if (step.expect) return; // the expectation does the waiting
      throw new Error("wait needs a numeric `value` (ms) or an `expect`");
    case "upload": {
      const files = Array.isArray(v) ? v.map((f) => resolveUploadPath(String(f))) : resolveUploadPath(String(v));
      return void (await locate(t).setInputFiles(files, T));
    }
    case "resize_window": {
      const [w, h] = (Array.isArray(v) ? v : String(v).split(/[x,]/)).map(Number);
      if (!w || !h) throw new Error('resize_window needs a value like "800x600"');
      return void (await page.setViewportSize({ width: w, height: h }));
    }
    case "emulate": {
      const notes = await motion.applyEmulation(v);
      return notes.length ? { notChecked: notes.join(" ") } : undefined;
    }
    case "scroll_sweep":
      return void (await motion.scrollSweep(v));
    case "idle_wait": {
      const ms = typeof v === "number" ? v : v && typeof v === "object" ? (v.duration_ms ?? DEFAULT_IDLE_MS) : DEFAULT_IDLE_MS;
      if (!(ms > 0)) throw new Error("idle_wait needs a duration_ms > 0");
      await motion.recordIdleWindow(ms);
      return;
    }
    case "screenshot":
      return { evidence: [writeEvidence(`${stepId(i)}.png`, await page.screenshot())] };
    case "assert":
      if (!step.expect) throw new Error("assert step needs `expect`");
      return;
    case "restart_app": {
      // A web app restarts when its page is gone: in-memory state and sessionStorage are lost,
      // persistent storage (cookies, localStorage, IndexedDB) stays, as after reopening the app.
      // The same page is reused so a recording stays one video.
      await page.evaluate(() => { try { sessionStorage.clear(); } catch { /* opaque origin */ } });
      await page.goto("about:blank");
      const response = await page.goto(baseUrl);
      restarted = true;
      return startFailed ? undefined : checkResponse(response, step);
    }
    default:
      return { unsupported: true };
  }
}

const results = [];
let aborted = null;
let notPerformed = null; // first step whose action could not be performed
let restarted = false; // a restart_app step ran: persisted_after_restart can be evaluated

if (needsMotion) {
  await motion.installBaselineHook();
}

// Reachability: never run steps against a dead server.
let startStatus;
try {
  startStatus = httpStatus(await page.goto(baseUrl, { timeout: 10000 }));
} catch (e) {
  await browser.close();
  if (blockedNavigation) {
    emit(allNotChecked(`${baseUrl} redirects to ${blockedNavigation}, a host that is neither local nor listed in testing.allowed_hosts.`));
    process.exit(0);
  }
  emit(allNotChecked(`App not reachable at ${baseUrl} (start the dev server or set the project's application.url): ${firstLine(e)}`));
  process.exit(0);
}

// An app may have no page at its base URL; then the scenario has to open one before it does anything else.
const startFailed = startStatus >= 400;
if (startFailed && steps.find((s) => !["emulate", "resize_window"].includes(s.action))?.action !== "navigate") {
  await browser.close();
  emit(allNotChecked(`${baseUrl} answered HTTP ${startStatus}; the app was not tested. Fix the app or application.url, or start the scenario with a \`navigate\` step.`));
  process.exit(0);
}

const MAY_NAVIGATE = ["open_navigation", "click", "double_click", "press", "check", "uncheck", "select"];
const traceEvents = [];

/** Human-readable target description for the trace (never the typed value: no secrets in traces). */
function describeTarget(t) {
  if (t == null) return null;
  if (typeof t === "string") return t;
  return t.test_id || t.label || t.text || t.selector || (t.role ? `role:${t.role}` : null);
}

async function boundingBoxOf(step) {
  if (!record || step.target == null) return null;
  const NO_BOX = ["navigate", "screenshot", "assert", "wait", "resize_window"];
  if (NO_BOX.includes(step.action)) return null;
  try {
    const loc = locate(step.target);
    await loc.waitFor({ state: "visible", timeout: 1500 });
    await loc.scrollIntoViewIfNeeded({ timeout: 1500 });
    const b = await loc.boundingBox({ timeout: 1500 });
    return b ? { x: Math.round(b.x), y: Math.round(b.y), width: Math.round(b.width), height: Math.round(b.height) } : null;
  } catch {
    return null;
  }
}

async function execStep(step, i) {
  if (aborted) {
    results.push(stepResult(i, "not_checked", `Skipped: step ${aborted} failed.`));
    return;
  }
  if (notPerformed) {
    results.push(stepResult(i, "not_checked", `Skipped: step ${notPerformed} was not performed, so the app is not in the state this step expects.`));
    return;
  }
  let evidence = [];
  let how; // { resolution, target, note? } of the target that performed the action
  dialogNote = "";
  try {
    how = await performCacheFirst(step, stepCache.get(i), (s, t) => runStep(s, i, t));
    const r = how.value;
    if (r && r.unsupported) {
      notPerformed = i + 1;
      results.push(stepResult(i, "not_checked", `Action "${step.action}" is not supported by the Playwright adapter.`));
      return;
    }
    if (r && r.evidence) evidence = r.evidence;
    if (r && r.notChecked) {
      // Performed only in part: the rest of the scenario still runs, budget assertions say why they cannot pass.
      results.push(stepResult(i, "not_checked", `Action only partly performed: ${r.notChecked}`, evidence, { resolution: how.resolution }));
      return;
    }
  } catch (e) {
    if (e instanceof StaleCacheError) {
      // Never a pass: an agent has to resolve this step again (`aqk run check --action/--target`).
      notPerformed = i + 1;
      results.push(
        stepResult(i, "not_checked", `Step cache is stale and the step's own target failed: ${e.message}. An agent must resolve this step again.`, [], { reason: "other" }),
      );
      return;
    }
    aborted = i + 1;
    results.push(stepResult(i, "failed", `Action failed: ${firstLine(e)}`, [], { resolution: "scenario" }));
    return;
  }
  const extra = { resolution: how.resolution, target: how.resolution === "cache" ? how.target : undefined };
  if (unansweredDialog) {
    // Its effect did not happen, so there is nothing to expect; reportUnansweredDialog() writes the note.
    results.push(stepResult(i, "not_checked", undefined, evidence, extra));
    return;
  }
  const noDialog = step.dialog && !dialogNote ? "No dialog had opened when the action finished. " : "";
  const lead =
    (how.note ? `${how.note} ` : how.resolution === "cache" ? "Cached target used. " : "") +
    (how.value?.note ?? "") + dialogNote + noDialog;
  const exp = normalizeExpect(step.expect);
  if (!exp) {
    results.push(stepResult(i, "passed", `${lead}Action executed.`, evidence, extra));
    return;
  }
  const ev = await evaluate(exp);
  if (ev.outcome === "failed") {
    aborted = i + 1;
    results.push(stepResult(i, "failed", `${lead}Action executed; expectation failed: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  } else if (ev.outcome === "passed") {
    results.push(stepResult(i, "passed", `${lead}Action executed; expectation met: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  } else {
    // Action ran but its expectation could not be evaluated: not a pass.
    results.push(stepResult(i, "not_checked", `${lead}Action executed; expectation not evaluated: ${ev.note}`, [...evidence, ...(ev.evidence || [])], extra));
  }
}

for (let i = 0; i < steps.length; i++) {
  const step = steps[i];
  reportUnansweredDialog(i - 1);
  reportBlockedNavigation(i - 1);
  currentStep = step;
  const skipped = Boolean(aborted || notPerformed);
  const startMs = sinceStart();
  const bbox = skipped ? null : await boundingBoxOf(step);
  await execStep(step, i);
  if (!skipped && MAY_NAVIGATE.includes(step.action)) await page.waitForTimeout(50); // the request follows the event
  reportUnansweredDialog(i);
  reportBlockedNavigation(i);
  if (record && !skipped && stepHoldMs > 0) await page.waitForTimeout(stepHoldMs);
  const res = results[results.length - 1];
  if (record && !skipped) {
    traceEvents.push({
      step: i + 1,
      action: step.action,
      target: describeTarget(step.target),
      selector: step.target && typeof step.target === "object" ? step.target.selector ?? null : null,
      start_ms: startMs,
      end_ms: sinceStart(),
      outcome: res.outcome,
      screenshot: res.evidence.find((e) => e.endsWith(".png")) ?? null,
      bbox,
    });
  }
}

reportUnansweredDialog(steps.length - 1);
reportBlockedNavigation(steps.length - 1);

if (!aborted && !notPerformed && assertions.some((a) => a && typeof a === "object" && a.type === "rendering_budget")) {
  await motion.captureStepsEnd();
}

for (let i = 0; i < assertions.length; i++) {
  const a = assertions[i];
  if (typeof a === "string") {
    results.push(assertionResult(a, i, "not_checked", "Assertion has no `type`; nothing machine-evaluable."));
    continue;
  }
  if (aborted && a.type !== "no_console_errors") {
    results.push(assertionResult(a, i, "not_checked", `Not evaluated: step ${aborted} failed, page state is not the one the scenario describes.`));
    continue;
  }
  if (notPerformed && a.type !== "no_console_errors") {
    results.push(assertionResult(a, i, "not_checked", `Not evaluated: step ${notPerformed} could not be performed here, page state is not the one the scenario describes.`));
    continue;
  }
  const ev = await evaluate(a);
  results.push(assertionResult(a, i, ev.outcome, ev.note, ev.evidence || []));
}

const endMs = sinceStart();
const video = page.video();
await context.close();
if (record) await finishRecording();
await browser.close();
emit(results);

async function finishRecording() {
  let videoFile = null;
  try {
    if (video) {
      videoFile = join(recordingDir, "recording.webm");
      await video.saveAs(videoFile);
    }
  } catch (e) {
    videoFile = null;
    console.error(`Could not save the recording: ${firstLine(e)}`);
  }
  rmSync(join(recordingDir, "tmp"), { recursive: true, force: true });
  mkdirSync(recordingDir, { recursive: true });
  writeFileSync(
    join(recordingDir, "interaction-trace.json"),
    JSON.stringify(
      {
        version: 1,
        scenario_id: scenario.id || "scenario",
        app_url: baseUrl,
        viewport: VIEWPORT,
        video: videoFile ? "recording.webm" : null,
        duration_ms: endMs,
        started_at: new Date(videoT0).toISOString(),
        events: traceEvents,
      },
      null,
      2,
    ),
  );
}
