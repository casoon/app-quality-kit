import assert from "node:assert/strict";
import { test } from "node:test";
import {
  allNotChecked,
  countMatches,
  hostAllowed,
  normalizeExpect,
  parseAllowedHosts,
  parseSize,
  prepareScenario,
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
