import assert from "node:assert/strict";
import { test } from "node:test";
import {
  actionabilityInPage,
  actionabilityStep,
  rectsEqual,
  rectInPage,
  allNotChecked,
  countMatches,
  evaluatePersisted,
  findAllInPage,
  hostAllowed,
  installErrorHook,
  normalizeExpect,
  parseAllowedHosts,
  parseSize,
  prepareScenario,
  ELEMENT_KEY,
  elementId,
  formatDuration,
  isAbortError,
  isSessionDead,
  isStaleError,
  parseSessionTimeout,
  pollDelay,
  remainingNotChecked,
  restartApp,
  selectInPage,
  textMatches,
  visualEvidenceName,
} from "../lib.mjs";

test("fixtures are resolved in steps and assertions, unknown keys stay", () => {
  const s = prepareScenario(
    JSON.stringify({
      fixtures: { user: "demo" },
      steps: [{ action: "fill", value: "{{fixture.user}} {{fixture.nope}}" }],
      assertions: [{ type: "text_contains", value: "{{fixture.user}}" }],
    }),
  );
  assert.equal(s.steps[0].value, "demo {{fixture.nope}}");
  assert.equal(s.assertions[0].value, "demo");
});

test("allNotChecked covers every step and assertion and never passes", () => {
  const s = { steps: [{ action: "click" }], assertions: ["x", { id: "a", type: "a11y_no_violations" }] };
  const r = allNotChecked(s, "why");
  assert.equal(r.length, 3);
  assert.ok(r.every((c) => c.outcome === "not_checked" && c.note === "why"));
  assert.equal(r[2].category, "accessibility");
  assert.equal(r[0].id, "step-01");
  assert.equal(r[1].id, "assert-x");
});

test("host matching mirrors aqk-core", () => {
  const hosts = parseAllowedHosts(undefined);
  assert.ok(hostAllowed("http://localhost:1420/x", hosts));
  assert.ok(hostAllowed("tauri://localhost/", hosts));
  assert.ok(!hostAllowed("https://example.com/", hosts));
  assert.ok(hostAllowed("https://staging.example.com/", ["*.example.com"]));
  assert.ok(!hostAllowed("https://example.com/", ["*.example.com"]));
  assert.ok(!hostAllowed("ftp://localhost/", hosts));
});

test("comparisons and helpers", () => {
  assert.ok(textMatches("text_contains", "hello world", "lo w"));
  assert.ok(!textMatches("text_equals", "hello world", "hello"));
  assert.ok(countMatches("count_gte", 3, 2));
  assert.ok(!countMatches("count_equals", 3, 2));
  assert.deepEqual(parseSize("800x600"), [800, 600]);
  assert.deepEqual(parseSize([1, 2]), [1, 2]);
  assert.equal(parseSize("nope"), null);
  assert.deepEqual(normalizeExpect("free text"), { type: "custom", description: "free text" });
  assert.equal(visualEvidenceName("a b/c"), "visual-a_b_c.png");
});

/** Mock driver: `page` holds in-memory state that survives only when `keepsState` is set. */
function mockDriver({ keepsState = false, reloadError = null, executeErrorAfterReload = null } = {}) {
  const calls = [];
  let page = {};
  const d = {
    calls,
    async execute(fn, ...args) {
      calls.push("execute");
      if (executeErrorAfterReload && calls.includes("reloadSession")) throw new Error(executeErrorAfterReload);
      globalThis.window = page;
      try {
        return fn(...args);
      } finally {
        delete globalThis.window;
      }
    },
    async reloadSession() {
      calls.push("reloadSession");
      if (reloadError) throw new Error(reloadError);
      if (!keepsState) page = {};
    },
  };
  return d;
}

test("restart_app: session reloaded and in-memory marker gone is a confirmed restart", async () => {
  const d = mockDriver();
  assert.deepEqual(await restartApp(d, "tok"), { ok: true });
  assert.ok(d.calls.includes("reloadSession"));
});

test("restart_app: restart failure is not performed, with the reason", async () => {
  const r = await restartApp(mockDriver({ reloadError: "binary vanished\nstack" }), "tok");
  assert.equal(r.ok, false);
  assert.match(r.note, /not performed.*could not be restarted \(binary vanished\)/);
});

test("restart_app: page state that survives the reload is not confirmed as a restart", async () => {
  const r = await restartApp(mockDriver({ keepsState: true }), "tok");
  assert.equal(r.ok, false);
  assert.match(r.note, /not confirmed.*not restarted/);
});

test("restart_app: restarted app that does not answer is not confirmed", async () => {
  const r = await restartApp(mockDriver({ executeErrorAfterReload: "no such window" }), "tok");
  assert.equal(r.ok, false);
  assert.match(r.note, /not confirmed.*did not answer \(no such window\)/);
});

const persistedDeps = (overrides = {}) => ({
  restarted: true,
  evaluate: async () => ({ outcome: "passed", note: "Text is containing \"x\"." }),
  capture: async () => ".aqk/runs/r/evidence/persisted-p.png",
  ...overrides,
});

test("persisted_after_restart: found value passes only with evidence", async () => {
  const seen = [];
  const r = await evaluatePersisted(
    { target: "#list", value: "x" },
    persistedDeps({ evaluate: async (c) => (seen.push(c.type), { outcome: "passed", note: "ok" }) }),
  );
  assert.equal(r.outcome, "passed");
  assert.deepEqual(r.evidence, [".aqk/runs/r/evidence/persisted-p.png"]);
  assert.match(r.note, /^After restart:/);
  assert.deepEqual(seen, ["text_contains"]);
});

test("persisted_after_restart: without a value the target must be visible", async () => {
  const seen = [];
  await evaluatePersisted(
    { target: "#list" },
    persistedDeps({ evaluate: async (c) => (seen.push(c.type), { outcome: "passed", note: "ok" }) }),
  );
  assert.deepEqual(seen, ["visible"]);
});

test("persisted_after_restart: missing value fails", async () => {
  const r = await evaluatePersisted(
    { target: "#list", value: "x" },
    persistedDeps({ evaluate: async () => ({ outcome: "failed", note: 'Expected text containing "x", got "".' }) }),
  );
  assert.equal(r.outcome, "failed");
  assert.match(r.note, /^After restart:/);
});

test("persisted_after_restart: no evidence means not_checked, never passed", async () => {
  const r = await evaluatePersisted(
    { target: "#list", value: "x" },
    persistedDeps({
      capture: async () => {
        throw new Error("disk full");
      },
    }),
  );
  assert.equal(r.outcome, "not_checked");
  assert.match(r.note, /disk full/);
  assert.equal(r.evidence, undefined);
});

test("persisted_after_restart: without a confirmed restart or target it is not_checked", async () => {
  const a = await evaluatePersisted({ target: "#l" }, persistedDeps({ restarted: false }));
  assert.equal(a.outcome, "not_checked");
  assert.match(a.note, /No restart_app step ran/);
  const b = await evaluatePersisted({}, persistedDeps());
  assert.equal(b.outcome, "not_checked");
  assert.match(b.note, /No `target`/);
});

test("findAllInPage returns serializable CSS paths, never DOM nodes", () => {
  // Minimal DOM: html > body > (button, button, span)
  const mk = (tagName, parentElement, text = "") => ({ tagName, nodeType: 1, parentElement, children: [], textContent: text, childNodes: [], getAttribute: () => null });
  const html = mk("HTML", null);
  const body = mk("BODY", html);
  html.children.push(body);
  const b1 = mk("BUTTON", body, "Save");
  const b2 = mk("BUTTON", body, "Cancel");
  const span = mk("SPAN", body, "x");
  body.children.push(b1, b2, span);
  const nodes = { button: [b1, b2] };
  const prev = globalThis.document;
  globalThis.document = {
    documentElement: html,
    querySelectorAll: (sel) => (sel === "button" ? nodes.button : []),
  };
  try {
    assert.deepEqual(findAllInPage({ selector: "button" }), [
      "html > body:nth-of-type(1) > button:nth-of-type(1)",
      "html > body:nth-of-type(1) > button:nth-of-type(2)",
    ]);
    assert.deepEqual(findAllInPage({ selector: "nope" }), []);
    assert.deepEqual(findAllInPage(null), []);
  } finally {
    globalThis.document = prev;
  }
});

test("element ids come from W3C references", () => {
  assert.equal(elementId({ [ELEMENT_KEY]: "abc" }), "abc");
  assert.equal(elementId({ ELEMENT: "old" }), "old");
  assert.equal(elementId("x"), "x");
  assert.equal(elementId(null), null);
});

test("session timeout: env value or 60 min default", () => {
  assert.equal(parseSessionTimeout(undefined), 3600000);
  assert.equal(parseSessionTimeout(""), 3600000);
  assert.equal(parseSessionTimeout("nope"), 3600000);
  assert.equal(parseSessionTimeout("-5"), 3600000);
  assert.equal(parseSessionTimeout("90000"), 90000);
  assert.equal(formatDuration(3600000), "60 min");
  assert.equal(formatDuration(90000), "1.5 min");
  assert.equal(formatDuration(30000), "30 s");
});

test("poll delay is short, grows and is capped", () => {
  assert.deepEqual([0, 1, 2, 3, 4, 20].map(pollDelay), [10, 20, 40, 80, 100, 100]);
});

test("abort and dead-session errors are recognised", () => {
  const abort = new Error('This operation was aborted when running "execute/sync"');
  assert.ok(isAbortError(abort) && isSessionDead(abort));
  assert.ok(isSessionDead(new Error("A sessionId is required for this command")));
  assert.ok(!isSessionDead(new Error("Target not found")));
  assert.ok(!isAbortError(new Error("Target not found")));
  assert.ok(isStaleError(new Error("WebDriverError: Element is no longer attached to the DOM")));
  assert.ok(!isStaleError(new Error("Target not found")));
});

test("remainingNotChecked covers what was not done yet with the reason", () => {
  const s = { steps: [{ action: "click" }, { action: "fill" }], assertions: [{ id: "a", type: "visible" }] };
  const r = remainingNotChecked(s, 1, "session ended: timeout after 1 min");
  assert.deepEqual(r.map((c) => c.id), ["step-02", "assert-a"]);
  assert.ok(r.every((c) => c.outcome === "not_checked" && c.note === "session ended: timeout after 1 min"));
  assert.equal(remainingNotChecked(s, 3, "x").length, 0);
});

function fakeSelect(multiple = false) {
  const events = [];
  const options = [
    { value: "a", textContent: " Alpha ", selected: true },
    { value: "b", textContent: "Beta", selected: false },
  ];
  return { options, multiple, events, dispatchEvent: (e) => events.push([e.type, e.bubbles]) };
}

test("selectInPage reads without mutating, selects by value or text and fires input+change", () => {
  const el = fakeSelect();
  assert.deepEqual(selectInPage(el, ["b"], false), { missing: [], values: ["a"], applied: false });
  assert.equal(el.events.length, 0);
  const r = selectInPage(el, ["Beta"], true);
  assert.equal(r.applied, true);
  assert.deepEqual(r.values, ["a", "b"].filter((_, i) => el.options[i].selected));
  assert.deepEqual(el.events, [["input", true], ["change", true]]);
});

test("selectInPage reports unknown options and changes nothing", () => {
  const el = fakeSelect();
  const r = selectInPage(el, ["zzz"], true);
  assert.deepEqual(r, { missing: ["zzz"], values: ["a"], applied: false });
  assert.equal(el.events.length, 0);
});

test("selectInPage handles multiple selects", () => {
  const el = fakeSelect(true);
  const r = selectInPage(el, ["b"], true);
  assert.deepEqual(r.values, ["b"]);
  assert.ok(r.applied);
});

function fakeEl({ rect = { left: 10, top: 10, right: 110, bottom: 50, width: 100, height: 40, x: 10, y: 10 }, connected = true, disabled = false, visibility = "visible", topNode } = {}) {
  const el = { tagName: "BUTTON", isConnected: connected, disabled, getAttribute: () => null, getBoundingClientRect: () => rect, scrolled: false, scrollIntoView() { this.scrolled = true; }, contains: (n) => n === el.child };
  el.child = { tagName: "SPAN" };
  globalThis.window = { innerWidth: 800, innerHeight: 600 };
  globalThis.getComputedStyle = () => ({ visibility, display: "block" });
  globalThis.document = { elementFromPoint: () => (topNode === undefined ? el : topNode) };
  if (topNode) topNode.getBoundingClientRect = () => ({ x: 0, y: 0, width: 5, height: 5 });
  return el;
}

test("actionability: clear element, descendant on top, and blockers", () => {
  assert.equal(actionabilityInPage(fakeEl()).reason, null);
  const el = fakeEl();
  globalThis.document.elementFromPoint = () => el.child;
  assert.equal(actionabilityInPage(el).reason, null);
  assert.match(actionabilityInPage(fakeEl({ topNode: { tagName: "DIV", id: "", className: "pane x" } })).reason, /<div\.pane\.x> .*covers/);
  assert.match(actionabilityInPage(fakeEl({ connected: false })).reason, /detached/);
  assert.match(actionabilityInPage(fakeEl({ disabled: true })).reason, /disabled/);
  assert.match(actionabilityInPage(fakeEl({ visibility: "hidden" })).reason, /not visible/);
  assert.match(actionabilityInPage(fakeEl({ rect: { left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0, x: 0, y: 0 } })).reason, /not visible/);
});

test("actionability scrolls an off-screen element into view", () => {
  const el = fakeEl({ rect: { left: 10, top: 900, right: 110, bottom: 940, width: 100, height: 40, x: 10, y: 900 } });
  actionabilityInPage(el);
  assert.ok(el.scrolled);
});

test("actionability needs two consecutive equal rects", () => {
  const a = { reason: null, rect: [10, 10, 100, 40] };
  let st = actionabilityStep(null, a);
  assert.equal(st.ready, false);
  st = actionabilityStep(st.prev, { reason: null, rect: [10, 30, 100, 40] }); // moved
  assert.equal(st.ready, false);
  st = actionabilityStep(st.prev, { reason: null, rect: [10.2, 30, 100, 40] });
  assert.equal(st.ready, true);
  assert.deepEqual(actionabilityStep([1, 1, 1, 1], { reason: "covered" }), { ready: false, prev: null });
  assert.ok(!rectsEqual(null, [1, 1, 1, 1]));
});

/** Runs installErrorHook against a fake page; `webview` stands in for WebView2's chrome.webview. */
function hookedPage(webview) {
  const page = { addEventListener() {}, chrome: webview ? { webview } : undefined };
  const realError = console.error;
  const logged = [];
  console.error = (...a) => logged.push(a);
  globalThis.window = page;
  installErrorHook();
  const hooked = console.error;
  delete globalThis.window;
  console.error = realError;
  return {
    page,
    logged,
    error: (...a) => {
      globalThis.window = page;
      try {
        hooked(...a);
      } finally {
        delete globalThis.window;
      }
    },
  };
}

const DRIVER_MSG = JSON.stringify({ handler: "webdriver_async", id: "a1", result: [{ label: "main" }], error: null });
const TAURI_PARSE_ERROR = "JSON error: invalid type: null, expected u32 at line 1 column 166";

test("error hook: each WebView2 driver result message cancels one Tauri parse error (Windows)", () => {
  const posted = [];
  const webview = { postMessage(m) { posted.push(m); } };
  const p = hookedPage(webview);
  webview.postMessage(DRIVER_MSG);
  webview.postMessage(DRIVER_MSG.replace('"error":null', '"error":"boom"'));
  p.error(TAURI_PARSE_ERROR);
  p.error('JSON error: invalid type: string "boom", expected u32 at line 1 column 180');
  assert.deepEqual(p.page.__aqkErrors, []);
  assert.equal(posted.length, 2, "messages still reach the driver");
  assert.equal(p.logged.length, 2, "the console still shows them");
  // No driver message left: the same text is recorded.
  p.error(TAURI_PARSE_ERROR);
  assert.deepEqual(p.page.__aqkErrors, [TAURI_PARSE_ERROR]);
});

test("error hook: app errors and app IPC messages are never suppressed", () => {
  const webview = { postMessage() {} };
  const p = hookedPage(webview);
  webview.postMessage(JSON.stringify({ cmd: "save", callback: 1, error: 2 })); // the app's own IPC
  p.error(TAURI_PARSE_ERROR);
  webview.postMessage(DRIVER_MSG);
  p.error("TypeError: x is undefined");
  p.error(TAURI_PARSE_ERROR, "extra");
  assert.deepEqual(p.page.__aqkErrors, [TAURI_PARSE_ERROR, "TypeError: x is undefined", `${TAURI_PARSE_ERROR} extra`]);
});

test("error hook: without chrome.webview (macOS, Linux) every console error is recorded", () => {
  const p = hookedPage(null);
  p.error(TAURI_PARSE_ERROR);
  assert.deepEqual(p.page.__aqkErrors, [TAURI_PARSE_ERROR]);
});

test("rectInPage returns the viewport box, or null for an element without size", () => {
  const el = (x, y, width, height) => ({ getBoundingClientRect: () => ({ x, y, width, height }) });
  assert.deepEqual(rectInPage(el(10, 20, 200, 32)), [10, 20, 200, 32]);
  assert.equal(rectInPage(el(10, 20, 0, 32)), null);
});
