/**
 * WebdriverIO configuration for Tauri v2 desktop regression testing via @wdio/tauri-service.
 * Stays in TypeScript/Node — never reimplemented in Rust.
 */
export const config = {
  runner: "local",
  specs: ["./specs/**/*.spec.ts"],
  maxInstances: 1,
  capabilities: [
    {
      "tauri:options": {
        application: process.env.AQK_APP_BINARY || "../target/debug/app",
      },
    },
  ],
  services: [["tauri", { autoInstallTauriDriver: true }]],
  framework: "mocha",
  reporters: ["spec"],
  mochaOpts: {
    ui: "bdd",
    timeout: 60000,
  },
};
