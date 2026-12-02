#!/usr/bin/env node
/**
 * AQK Playwright + axe-core scenario runner bridge.
 * Emits CheckResult[] JSON. Missing dependencies always produce `not_checked`.
 */
import { existsSync } from "node:fs";
import { join } from "node:path";

const raw = process.env.AQK_SCENARIO_JSON;
if (!raw) {
  console.error("AQK_SCENARIO_JSON environment variable is required.");
  process.exit(1);
}

const scenario = JSON.parse(raw);
const hasPw = existsSync(join(process.cwd(), "node_modules", "@playwright", "test"));
const category = scenario.category || "functional";

const results = (scenario.steps || []).map((step, i) => ({
  id: `step-${String(i + 1).padStart(2, "0")}`,
  category,
  title: `Step ${i + 1}: ${step.action}`,
  outcome: "not_checked",
  note: !hasPw
    ? "@playwright/test not installed in adapters/playwright (run `npm install` to enable live execution)."
    : "Dry-run mode active; live Playwright browser session not started.",
  evidence: [],
}));

for (const a of scenario.assertions || []) {
  const id = typeof a === "string" ? a : a.id || "assertion";
  const isA11y = typeof a === "object" && a.type === "a11y_no_violations";
  results.push({
    id: `assert-${id}`,
    category: isA11y ? "accessibility" : category,
    title: isA11y ? `axe-core accessibility check: ${id}` : `Assertion: ${id}`,
    outcome: "not_checked",
    note: isA11y
      ? "Requires @axe-core/playwright against a live page."
      : "Awaiting live Playwright session.",
    evidence: [],
  });
}

process.stdout.write(JSON.stringify(results, null, 2));
