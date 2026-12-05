/**
 * WebdriverIO configuration for live Tauri v2 runs via @wdio/tauri-service with the embedded
 * WebDriver provider (tauri-plugin-wdio-webdriver inside a debug/test build of the app; no
 * external tauri-driver). Used by run-scenario.mjs; stays in JavaScript, never reimplemented in Rust.
 *
 * Environment: AQK_APP_BINARY (path of the built debug/test binary, set by `aqk` from
 * `application.binary`), AQK_SESSION_TIMEOUT_MS (whole-session time limit, default 60 min).
 */
import { parseSessionTimeout } from "./lib.mjs";

const binary = process.env.AQK_APP_BINARY;
export const driverProvider = "embedded";

export const config = {
  runner: "local",
  specs: ["./specs/aqk-scenario.spec.mjs"],
  maxInstances: 1,
  capabilities: [
    {
      browserName: "tauri",
      "tauri:options": { application: binary },
    },
  ],
  services: [["tauri", { appBinaryPath: binary, driverProvider }]],
  framework: "mocha",
  reporters: [],
  logLevel: "error",
  mochaOpts: { ui: "bdd", timeout: parseSessionTimeout(process.env.AQK_SESSION_TIMEOUT_MS) },
};
