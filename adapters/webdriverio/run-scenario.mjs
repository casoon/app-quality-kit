#!/usr/bin/env node
/**
 * AQK WebdriverIO scenario runner bridge.
 * Evaluates a scenario JSON passed via AQK_SCENARIO_JSON and emits CheckResult[] JSON.
 * If @wdio/cli is not installed or AQK_DRY_RUN=1, every step and assertion is marked
 * `not_checked` (never fabricated as `passed`).
 */
import { existsSync } from "node:fs";
import { join } from "node:path";

const raw = process.env.AQK_SCENARIO_JSON;
if (!raw) {
  console.error("AQK_SCENARIO_JSON environment variable is required.");
  process.exit(1);
}

const scenario = JSON.parse(raw);
const hasWdio = existsSync(join(process.cwd(), "node_modules", "@wdio", "cli"));
const dryRun = process.env.AQK_DRY_RUN === "1";

const results = [];
const category = scenario.category || "functional";

for (let i = 0; i < (scenario.steps || []).length; i++) {
  const step = scenario.steps[i];
  results.push({
    id: `step-${String(i + 1).padStart(2, "0")}`,
    category,
    title: `Step ${i + 1}: ${step.action}`,
    outcome: "not_checked",
    note: !hasWdio
      ? "@wdio/cli not installed in adapters/webdriverio; live execution is not implemented in this adapter yet (preview), so installing it would not change this result."
      : dryRun
        ? "Dry-run mode active; live WebdriverIO session not started."
        : "Live WebdriverIO execution is not implemented yet (preview).",
    evidence: [],
  });
}

for (let i = 0; i < (scenario.assertions || []).length; i++) {
  const a = scenario.assertions[i];
  const id = typeof a === "string" ? a : a.id || `assert-${i + 1}`;
  results.push({
    id: `assert-${id}`,
    category,
    title: `Assertion: ${id}`,
    outcome: "not_checked",
    note: "Awaiting live WebdriverIO session with @wdio/tauri-service.",
    evidence: [],
  });
}

process.stdout.write(JSON.stringify(results, null, 2));
