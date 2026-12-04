import assert from "node:assert/strict";
import { test } from "node:test";
import {
  allNotChecked,
  countMatches,
  evaluatePersisted,
  findAllInPage,
  hostAllowed,
  normalizeExpect,
  parseAllowedHosts,
  parseSize,
  prepareScenario,
  restartApp,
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
