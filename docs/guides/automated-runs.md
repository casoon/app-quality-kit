---
title: Automated runs
description: What the Playwright and WebdriverIO adapters execute, what stays not_checked, and how to run them.
order: 6
---

```sh
aqk scenario run create-record --automated --driver playwright             # live: Playwright + axe-core
aqk scenario run create-record --automated --driver playwright --dry-run   # no browser, all not_checked
aqk scenario run create-record --automated --driver webdriverio            # Tauri desktop app (preview)
```

`aqk` resets fixtures (`testing.reset_command`), hands the scenario as JSON to
`adapters/<driver>/run-scenario.mjs` and stores the `CheckResult[]` the adapter returns.

## Playwright (web UI)

Live execution is the default. Setup once:

```sh
cd adapters/playwright && npm install && npx playwright install chromium
```

Without a checkout (standalone `aqk` binary, no `AQK_HOME`) the adapters are extracted from the
binary to the cache directory. Run `aqk doctor` in the project: it reports where the adapters
resolve from (kit directory or embedded copy) and the exact directory to run `npm install` in
instead of `adapters/playwright`. See [Installation](../../getting-started/installation/#kit-directory-and-adapters).

Start your dev server and set `application.url` in `.aqk/project.yaml` (e.g. `http://localhost:1420`);
the adapter opens it in Chromium and does not start the server itself. If the URL is not reachable,
every check is `not_checked`.

**Steps** run as browser actions: `navigate`, `click`, `double_click`, `right_click`, `fill`, `clear`,
`select`, `check`, `uncheck`, `press`, `hover`, `scroll`, `wait`, `upload`, `resize_window`,
`open_navigation` (a click on the navigation entry), `screenshot` (saved under `.aqk/runs/<run-id>/evidence/`) and `assert`. A step's `expect` is
evaluated right after it; an unmet expectation or a failing action marks the step `failed`, the
remaining steps `not_checked`. `restart_app` unloads the page and opens `application.url` again in
the same browser profile: in-memory state and `sessionStorage` are gone, cookies, `localStorage` and
IndexedDB stay, as after reopening a web app. A desktop app's own restart is not covered. `{{fixture.<key>}}`
is replaced in steps and assertions; relative `upload` paths are relative to the project's `.aqk/`
directory. A step whose `expect` is a plain string (a manual precondition such as "switch the network
offline") is `not_checked`. Targets resolve by `test_id`, `selector`, `role` (+ name) or `label`/`text`; a plain string
tries label, button, link and exact text in that order.

**Assertions** evaluated for real: `visible`, `hidden`, `text_contains`, `text_equals`,
`count_equals`, `count_gte`, `persisted_after_restart` (after a `restart_app` step: `target` is
visible, or contains `value`), `no_console_errors` (console errors and uncaught exceptions of the whole
session) and `a11y_no_violations`. Step expectations additionally support `url_contains`, `enabled`,
`disabled` and `attribute_equals`.

**Stay `not_checked`, with a note:** `persisted_after_restart` without a preceding `restart_app`
step, `command_exit_zero` (the browser adapter runs no
shell commands), `custom` expectations and plain-string assertions (no machine-evaluable definition).

### Visual baselines

`visual_baseline` assertions compare a screenshot with a stored baseline. The adapter only captures
(full page, or the element named by `target`; animations disabled, caret hidden) and saves
`.aqk/runs/<run-id>/evidence/visual-<assertion id>.png`; `aqk` does the comparison afterwards.

- **First run:** no baseline exists, so the screenshot is copied to
  `.aqk/baselines/<scenario id>/<assertion id>.png` and the check stays `not_checked` ("Baseline
  created ..."). Review the image and commit it; a first run is never `passed`.
- **Later runs:** both PNGs are compared pixel by pixel (YIQ colour distance, per-pixel threshold
  0.1 as in pixelmatch). The check is `passed` when at most 0.1 % of the pixels changed, otherwise
  `failed` with the ratio, the number of changed pixels and `visual-<assertion id>-diff.png`
  (changed pixels red over a dimmed screenshot) as evidence. Another image size is a failure.
  The assertion field `threshold` (0 to 1) overrides the allowed ratio.
- **Intended UI change:** `aqk baseline accept <run-id> [--assertion ID]` copies that run's
  screenshots over the baselines and prints what it replaced. Commit the result.

Baselines belong in version control. Fonts and anti-aliasing differ between browsers and operating
systems, so run the comparison on the same browser and OS that created the baselines.

### axe-core

`a11y_no_violations` runs `@axe-core/playwright` against the current page with the WCAG 2.0-2.2 A/AA
rule tags. Any violation makes the check `failed`; the note lists each rule with its severity and node
count and the full axe result is stored as evidence. axe impact maps to the kit's severity:

| axe impact | AQK severity |
| --- | --- |
| critical | critical |
| serious | major |
| moderate | minor |
| minor | improvement |

axe cannot decide everything: rules it reports as `incomplete` need a manual review and are counted
neither as passed nor failed (the note says how many). Automated checks find only part of the
accessibility issues.

`@axe-core/playwright` and `axe-core` are MPL-2.0 licensed. They are installed from npm as dev
dependencies of the adapter (pinned versions) and are not bundled or modified by the kit.

## Step cache replay

If the [step cache](../scenarios/#step-cache) holds valid entries for the scenario, `aqk` passes
them to the adapter as `AQK_STEP_CACHE_JSON` (`{"<step number>": <target>}`). The Playwright
adapter tries the cached target first (2 s), then the step's own target, and sets `resolution`
on every executed step check. The fallback logic is in `adapters/playwright/step-cache.mjs`;
`npm run test:unit` there runs its tests.

## Results in a workflow run

An automated run is a run of its own. To count its results in a workflow run (for example an
`accessibility-review` you work through as an agent), name the checklist items an assertion covers:

```yaml
assertions:
  - id: axe
    type: a11y_no_violations
    checks: [a11y-05]
```

```bash
aqk run import <workflow-run-id> --from <automated-run-id>
```

Each mapped assertion that `passed` or `failed` sets its checks, with a note naming the automated
run and its evidence copied over; `not_checked` leaves the check alone. If several assertions map to
one check, a failure wins. A mapping to a check the workflow run does not have is refused.

## Dry run and missing dependencies

`--dry-run` (or `AQK_DRY_RUN=1`) starts no session: every step and assertion is `not_checked`. The
same happens automatically when Node.js or the adapter's `node_modules` are missing, or Chromium
cannot start. The app was not tested then, so nothing is counted against it either.

## WebdriverIO (Tauri desktop, preview)

The adapter launches your Tauri app and runs the same scenario semantics as the Playwright adapter
(steps, `expect`, assertions, axe-core, `visual_baseline`, fixtures, `allowed_hosts`, masking of
secrets) through `@wdio/tauri-service` with the **embedded** WebDriver provider: a W3C server runs
inside the app, so no external `tauri-driver` is needed, also on macOS.

**Status: preview, verified on macOS only.** Verified live against a real Tauri v2 debug app (fixture
`adapters/webdriverio/fixtures/tauri-app/`; macOS 27.3 on Apple silicon, Tauri 2.11.6,
`@wdio/tauri-service` 1.5.1 with `tauri-plugin-wdio` and `tauri-plugin-wdio-webdriver` 1.5.1,
WebdriverIO 9.33.1): launching the app, `fill`, `click`, `screenshot`, step `expect`,
`no_console_errors`, `restart_app` with `persisted_after_restart` (the app process had a new PID
afterwards and the saved note was still there) and a schema-valid `run.json` with evidence. The label
stays preview because Linux and Windows have not been run: the Linux path (same code, `lsof`/`ps`)
is untested and Windows is not supported for `restart_app`. Anything the adapter cannot do or cannot
start is `not_checked`, never `passed`.

`restart_app` is managed by the adapter (`adapters/webdriverio/restart.mjs`), because
`@wdio/tauri-service` starts the embedded app once per run and has no restart API (and
`browser.reloadSession()` alone keeps the process). The adapter sets an in-memory marker in the page,
looks up the app process that listens on the embedded WebDriver port (`lsof`) and checks that it is
your binary, terminates it (SIGTERM, SIGKILL after 5 s), waits for the port to be free, starts the
same binary again with the service's launch environment (`TAURI_WEBDRIVER_PORT`,
`WDIO_EMBEDDED_SERVER=true`), waits until the WebDriver server answers, and opens a new session. It
only counts as a restart when the marker is gone afterwards. The restarted process is stopped at the
end of the run. The app data directory is never touched, so persistent storage stays.

If any stage fails (process not found, not terminable, port not freed, app not starting or not ready,
marker still there) the step and everything after it are `not_checked` with the precise reason.
`restart_app` is `not_checked` with "adapter-managed restart not supported" on Windows and other
platforms. Limitation: the launch mirrors the internals of `@wdio/tauri-service` 1.5.1 (isolated in
`buildLaunch`); re-check it when the service is updated. `persisted_after_restart` then looks for its
`target` (with `value`: containing that text) in the restarted app and is `passed` only with a
screenshot as evidence, `failed` when the value is missing.

### Setup in your Tauri app

1. Add the crates to `src-tauri/Cargo.toml` as **optional** dependencies behind a feature, so a
   release build does not contain them:

   ```toml
   [features]
   e2e = ["dep:tauri-plugin-wdio", "dep:tauri-plugin-wdio-webdriver"]

   [dependencies]
   tauri-plugin-wdio = { version = "1", optional = true }
   tauri-plugin-wdio-webdriver = { version = "1", optional = true }
   ```

2. Register them only with that feature (`src-tauri/src/lib.rs`):

   ```rust
   let builder = tauri::Builder::default();
   #[cfg(feature = "e2e")]
   let builder = builder
       .plugin(tauri_plugin_wdio::init())
       .plugin(tauri_plugin_wdio_webdriver::init());
   ```

   `tauri-plugin-wdio` also needs permissions (`wdio:default`, `wdio-webdriver:default`). They must not
   sit in `capabilities/*.json`, which Tauri loads in every build and which fails when the plugins
   are absent; grant them only for the e2e build, for example with `--config tauri.e2e.conf.json`
   (inline capability), as the fixture does. See the
   [plugin setup of @wdio/tauri-service](https://github.com/webdriverio/desktop-mobile/blob/main/packages/tauri-service/docs/plugin-setup.md).
3. Build a test binary and point the project at it (relative paths are relative to the project root):

   ```sh
   cargo tauri build --debug --features e2e --no-bundle --config tauri.e2e.conf.json
   ```

   ```yaml
   application:
     binary: src-tauri/target/debug/my-app
   ```

4. Install the adapter once: `cd adapters/webdriverio && npm install` (with the standalone binary, in
   the adapter directory `aqk doctor` prints), then
   `aqk scenario run <id> --automated --driver webdriverio`.

The bridge opens the app to remote control, so it must exist only in debug/test builds. `aqk doctor`
reports `tauri-plugin-wdio`, `tauri-plugin-wdio-webdriver`, `tauri-plugin-webdriver` and MCP
bridges in `src-tauri/Cargo.toml` as an error unless they are `optional = true` or in
`[dev-dependencies]`. A `[target.'cfg(debug_assertions)'.dependencies]` table is not accepted as a
guard, because Cargo does not evaluate `debug_assertions` there reliably. Never ship the `e2e`
feature.

### What runs

Steps: `navigate` (needs a `value`; the app is already loaded), `click`, `double_click`,
`right_click`, `fill`, `clear`, `select`, `check`, `uncheck`, `press`, `hover`, `scroll`, `wait`,
`resize_window`, `open_navigation`, `screenshot` and `assert`. Assertions: `visible`, `hidden`,
`text_contains`, `text_equals`, `url_contains`, `count_equals`, `count_gte`, `enabled`, `disabled`,
`attribute_equals`, `no_console_errors`, `a11y_no_violations` (axe-core injected into the webview),
`visual_baseline` (viewport screenshot; compared by `aqk`).

Also supported: `restart_app` and `persisted_after_restart` (see above).

Elements are driven with raw W3C commands on element ids, not through WebdriverIO's `$(ref)` and
`el.click()`: against the embedded driver those cost 5-70 s per call, the raw commands 5-100 ms.
Clicks use pointer actions (the driver's own element click takes about 5 s whenever it changes the
DOM). Before a pointer action the adapter waits, up to 2 s, until the element is visible, enabled, has the same position in two consecutive probes and is the element at its click point (`elementFromPoint`); otherwise the step fails and names what covers it. A typical step takes well under 100 ms; polling starts at 10 ms and backs off to 100 ms.
`select` verifies `select.value` afterwards and, because the embedded driver's option click does not
change it, sets the option in the page and dispatches bubbling `input` and `change` events; the step
fails if the value is still not applied or the option does not exist. `check` and `uncheck` verify
the state the same way. A command the driver aborts (`This operation was aborted`) is retried once
for page scripts; if the session or app is gone, the check that hit it and everything after it is
`not_checked` with `session ended: <error>`.

The whole session may take 60 minutes by default; set `AQK_SESSION_TIMEOUT_MS` (milliseconds) in the
environment of `aqk` to change it. When it runs out, the remaining checks are `not_checked` with
`session ended: timeout after <duration>`.

Stays `not_checked`: `upload`, `command_exit_zero`, `custom`. Differences to Playwright: `no_console_errors` only sees errors after the adapter's hook
was installed (session start or last `navigate`); `visual_baseline` captures the viewport, not the
full page; `--record` is not available.

### Window visibility (macOS)

On macOS the webview (WKWebView) stops rendering while the app window is hidden or completely
covered: `document.visibilityState` is `hidden` and `requestAnimationFrame` callbacks do not run
(`setTimeout` and `setInterval` keep running). The test app often opens behind the active
application, so an app that defers work to the next frame (for example fitting a diagram after its
nodes are measured) does not do that work, and steps that depend on the layout can fail or race.
A real user, who sees the window, never hits this.

The adapter cannot bring the window to the front: the embedded driver has no command for it, and
macOS does not let a background process activate another app reliably. It checks instead, at
session start, after `navigate` and after `restart_app`, whether the page renders (visibility state
plus a short `requestAnimationFrame` probe, retried for about 2 s while the window opens). If not,
the run gets a warning in `run.json` (`warnings`), printed by `aqk scenario run` and listed in the
reports. A warning never changes the outcome of a check.

Workaround: keep the app window visible and uncovered while the run is active, for example on its
own display or desktop space, and do not cover it with a full-screen terminal. Polling with
`setTimeout` in the app instead of `requestAnimationFrame` only hides the problem.

The adapters stay in TypeScript and JavaScript; they are not reimplemented in Rust. Their configuration
is in `adapters/webdriverio/wdio.conf.ts` and `adapters/playwright/playwright.config.ts`. A static
example page and scenarios used by the tests live in `adapters/playwright/fixtures/`; the Tauri
fixture app is in `adapters/webdriverio/fixtures/tauri-app/`.
