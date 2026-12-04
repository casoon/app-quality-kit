/**
 * Executes the AQK scenario (AQK_SCENARIO_JSON) against the Tauri app that @wdio/tauri-service
 * launched, and writes CheckResult[] to AQK_RESULTS_FILE (read by run-scenario.mjs).
 * Semantics mirror adapters/playwright/run-scenario.mjs; see lib.mjs for the shared pure parts.
 *
 * Never reports `passed` without evaluating; what cannot be evaluated is `not_checked` with a note.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import {
  IMPACT_TO_SEVERITY,
  NOT_FEASIBLE,
  UNSUPPORTED_ACTION,
  assertionResult,
  countMatches,
  evaluatePersisted,
  findAllInPage,
  firstLine,
  hostAllowed,
  installErrorHook,
  normalizeExpect,
  parseAllowedHosts,
  parseSize,
  prepareScenario,
  restartApp,
  stepId,
  stepResult,
  textMatches,
  visualEvidenceName,
} from "../lib.mjs";
import { cleanupRespawned, createRelaunch } from "../restart.mjs";
import { driverProvider } from "../wdio.conf.mjs";

const scenario = prepareScenario(process.env.AQK_SCENARIO_JSON);
const steps = scenario.steps;
const assertions = scenario.assertions;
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
  for (;;) {
    const r = await check();
    if (r.done || Date.now() > deadline) return r;
    await sleep(100);
  }
}

// ---- target resolution ---------------------------------------------------------------------

async function locateAll(target) {
  if (target == null) throw new Error("target required");
  const paths = await browser.execute(findAllInPage, target);
  return Promise.all((paths || []).map((p) => $(p)));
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
          const shown = els.length > 0 && (await els[0].isDisplayed());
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
          const got = els.length ? ((await els[0].getText()) ?? "").trim() : "";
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
        const el = await locate(cond.target, timeout);
        const en = await el.isEnabled();
        return (type === "enabled") === en ? pass(`Target is ${type}.`) : fail(`Target is ${en ? "enabled" : "disabled"}.`);
      }
      case "attribute_equals": {
        if (!cond.attribute) return skip("No `attribute` given.");
        const el = await locate(cond.target, timeout);
        const got = await el.getAttribute(cond.attribute);
        return got === String(v)
          ? pass(`Attribute ${cond.attribute} equals "${v}".`)
          : fail(`Attribute ${cond.attribute} is ${got == null ? "absent" : `"${got}"`}, expected "${v}".`);
      }
      case "no_console_errors": {
        const errs = (await browser.execute(() => window.__aqkErrors || [])) || [];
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
        if (cond.target) await (await locate(cond.target, timeout)).saveScreenshot(p.abs);
        else await browser.saveScreenshot(p.abs);
        return { outcome: "not_checked", note: "pending baseline comparison", evidence: [p.rel] };
      }
      default:
        return skip(NOT_FEASIBLE[type] || `Unsupported type "${type}".`);
    }
  } catch (e) {
    return fail(`Could not evaluate: ${firstLine(e)}`);
  }
}

async function runAxe() {
  let axe;
  try {
    axe = (await import("axe-core")).default;
  } catch {
    return { outcome: "not_checked", note: "axe-core is not installed (run `npm install` in adapters/webdriverio)." };
  }
  await browser.execute(axe.source);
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

async function runStep(step, i) {
  const t = step.target;
  const v = step.value;
  switch (step.action) {
    case "navigate": {
      const dest = typeof v === "string" ? v : typeof t === "string" ? t : "";
      if (!dest) return { unsupported: true, note: "navigate needs a `value`: the desktop app is already loaded, there is no base URL to open." };
      const href = new URL(dest, await browser.getUrl()).href;
      if (!hostAllowed(href, allowedHosts)) {
        throw new Error(`Navigation to ${href} blocked: host is neither local nor listed in testing.allowed_hosts.`);
      }
      await browser.url(href);
      await browser.execute(installErrorHook);
      return;
    }
    case "open_navigation": // in a desktop webview a navigation entry is a link or a button
    case "click": return void (await (await locate(t)).click());
    case "double_click": return void (await (await locate(t)).doubleClick());
    case "right_click": return void (await (await locate(t)).click({ button: "right" }));
    case "fill": return void (await (await locate(t)).setValue(String(v ?? "")));
    case "clear": return void (await (await locate(t)).clearValue());
    case "select": {
      const el = await locate(t);
      for (const o of Array.isArray(v) ? v : [v]) {
        try {
          await el.selectByAttribute("value", String(o));
        } catch {
          await el.selectByVisibleText(String(o));
        }
      }
      return;
    }
    case "check":
    case "uncheck": {
      const el = await locate(t);
      if ((await el.isSelected()) !== (step.action === "check")) await el.click();
      return;
    }
    case "press":
      if (t != null) await (await locate(t)).click();
      return void (await browser.keys(String(v)));
    case "hover": return void (await (await locate(t)).moveTo());
    case "scroll":
      if (t != null) return void (await (await locate(t)).scrollIntoView());
      return void (await browser.execute((dy) => window.scrollBy(0, dy), typeof v === "number" ? v : 400));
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
      return;
    }
    default:
      return { unsupported: true };
  }
}

const results = [];
let aborted = null;
let notPerformed = null;
const restartState = { child: null }; // app process respawned by restart_app, stopped in after()
let restarted = false; // a restart_app step was confirmed: persisted_after_restart can be evaluated

async function execStep(step, i) {
  if (aborted) return void results.push(stepResult(scenario, i, "not_checked", `Skipped: step ${aborted} failed.`));
  if (notPerformed) {
    return void results.push(stepResult(scenario, i, "not_checked", `Skipped: step ${notPerformed} was not performed, so the app is not in the state this step expects.`));
  }
  let evidence = [];
  try {
    const r = await runStep(step, i);
    if (r && r.unsupported) {
      notPerformed = i + 1;
      return void results.push(stepResult(scenario, i, "not_checked", r.note || UNSUPPORTED_ACTION[step.action] || `Action "${step.action}" is not supported by the WebdriverIO adapter.`));
    }
    if (r && r.evidence) evidence = r.evidence;
  } catch (e) {
    aborted = i + 1;
    return void results.push(stepResult(scenario, i, "failed", `Action failed: ${firstLine(e)}`));
  }
  const exp = normalizeExpect(step.expect);
  if (!exp) return void results.push(stepResult(scenario, i, "passed", "Action executed.", evidence));
  const ev = await evaluate(exp);
  if (ev.outcome === "failed") {
    aborted = i + 1;
    results.push(stepResult(scenario, i, "failed", `Action executed; expectation failed: ${ev.note}`, evidence));
  } else if (ev.outcome === "passed") {
    results.push(stepResult(scenario, i, "passed", `Action executed; expectation met: ${ev.note}`, [...evidence, ...(ev.evidence || [])]));
  } else {
    results.push(stepResult(scenario, i, "not_checked", `Action executed; expectation not evaluated: ${ev.note}`, evidence));
  }
}

function persist() {
  writeFileSync(process.env.AQK_RESULTS_FILE, JSON.stringify(results, null, 2));
}

// The service only knows the original app PID, so the respawned process is stopped here.
process.on("exit", () => {
  try {
    if (restartState.child?.pid) process.kill(restartState.child.pid, "SIGKILL");
  } catch {
    // already gone
  }
});

describe("AQK scenario", () => {
  after(async () => {
    const r = await cleanupRespawned(restartState);
    if (!r.ok) console.error(`AQK: ${r.note}`);
  });

  it(`runs ${scenario.id || "scenario"}`, async () => {
    await browser.execute(installErrorHook);
    for (let i = 0; i < steps.length; i++) await execStep(steps[i], i);

    for (let i = 0; i < assertions.length; i++) {
      const a = assertions[i];
      if (typeof a === "string") {
        results.push(assertionResult(scenario, a, i, "not_checked", "Assertion has no `type`; nothing machine-evaluable."));
        continue;
      }
      if (aborted && a.type !== "no_console_errors") {
        results.push(assertionResult(scenario, a, i, "not_checked", `Not evaluated: step ${aborted} failed, app state is not the one the scenario describes.`));
        continue;
      }
      if (notPerformed && a.type !== "no_console_errors") {
        results.push(assertionResult(scenario, a, i, "not_checked", `Not evaluated: step ${notPerformed} could not be performed here, app state is not the one the scenario describes.`));
        continue;
      }
      const ev = await evaluate(a);
      results.push(assertionResult(scenario, a, i, ev.outcome, ev.note, ev.evidence || []));
    }
    persist();
  });
});
