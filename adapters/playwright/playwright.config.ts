/**
 * Playwright + axe-core configuration for AQK web/frontend testing and visual baselines.
 * Guardrail: If Playwright Test Agents (Planner/Generator/Healer) are used,
 * the Healer MUST NEVER weaken assertions to make a failing app pass.
 */
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  snapshotPathTemplate: "{arg}/{testFilePath}-{projectName}{ext}",
  use: {
    baseURL: process.env.AQK_APP_URL || "http://localhost:1420",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
});
