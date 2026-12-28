# Changelog

All notable changes to App Quality Kit (AQK) are listed here. AQK follows
[Semantic Versioning](https://semver.org/): while the version is 0.x, a minor release may change
schemas and CLI behaviour.

## [Unreleased]

### Breaking

- **Adapters:** a Playwright run without `application.url` is `not_checked` instead of testing whatever runs on `localhost:1420`.
- **Adapters:** in Playwright runs, `navigate` and `restart_app` fail when the page answers with an HTTP error, unless the step's `expect` describes that page; an app that answers its start URL with an error is `not_checked`. Details: [Playwright](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#playwright-web-ui).
- **Adapters:** a Playwright step that opens a `confirm` or `prompt` is `not_checked` until the scenario says how to answer it with `dialog`; before, the dialog was dismissed silently.

### Added

- **Scenarios:** `dialog: accept` or `dialog: dismiss` on a step answers the native dialog it opens (Playwright).

### Changed

- **CLI:** `aqk scenario run --automated` without `--driver` uses Playwright for web projects and `drivers.regression` for others, instead of always WebdriverIO.
- **Adapters:** the WebdriverIO adapter installs exact versions of its npm dependencies.
- **Contributors:** lockfiles for the Playwright and WebdriverIO adapters, and a dependency audit of the Rust crates in CI.

### Fixed

- **CLI:** `aqk init` writes Playwright drivers, the platform `web` and a hint for `application.url` for web projects, not the Tauri drivers.
- **CLI:** the help of `aqk release check --run` names the run that is evaluated by default.

### Security

- **CLI:** `serde_json` 1.0.157 fixes RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

## [0.9.0] - 2026-12-27

### Breaking

- **Adapters:** the Playwright adapter blocks links, scripts and redirects to hosts outside `testing.allowed_hosts`, not only `navigate` steps; the step fails. An app that redirects to an external login must list that host. Details: [Network bounds](https://casoon.github.io/app-quality-kit/docs/guides/safety/#network-bounds).
- **Release gate:** `aqk release check` without `--run` evaluates the newest workflow run with its retests applied; a newer scenario, review or retest run no longer hides a blocked one. Details: [Release gate](https://casoon.github.io/app-quality-kit/docs/guides/reports-and-release-gate/#release-gate).
- **Release gate:** `aqk release check` and `aqk report` stop with an error when the run's workflow is missing or invalid, instead of using the default gate.

### Added

- **CLI:** `aqk doctor --fix` installs missing npm dependencies for configured Node adapters (`playwright`, `webdriverio`, `hyperframes`) before running the diagnostics.
- **CLI:** `aqk run finding retest <run-id> <finding-id>` creates a focused regression run with the finding's linked checks reset to `not_checked` and prints the follow-up verification commands.
- **CLI:** `aqk eval summary [--dir PATH] [--format md|json]` grades a directory of eval run JSON files (default `.aqk/eval-results`) into a benchmark summary table; missing cases stay `not_checked`.
- **Reports:** `--format sarif` writes a SARIF 2.1.0 report (`report.sarif`, also included in `--format all`) for GitHub Code Scanning and IDEs; `retested_pass` findings are skipped and active `accepted_risk` findings are emitted as `note`.
- **Reports:** `--format pr-comment` writes a compact Markdown summary (`pr-comment.md`) with gate status, executed-only pass rate, delta against the previous run, active findings, `not_checked` reasons and warnings.
- **Reports:** `report.html` renders a visual evidence gallery for checks that carry visual screenshot images.
- **Trends:** `aqk report --trend` lists flaky checks: checks that failed after they had passed on the same commit.

### Changed

- **Adapters:** split `adapters/playwright/run-scenario.mjs` into focused modules (`helpers.mjs`, `motion-runner.mjs`, `run-scenario.mjs`).
- **Core/Report:** split `crates/aqk-report/src/lib.rs` into focused modules (`gate`, `summary`, `render_md`, `render_html`, `render_json`, `render_pr_comment`, `sarif`, `trend`, `github`) with the same public API.
- **Pages:** the project site uses the current shared theme (0.30.4).
- **Contributors:** CI runs the live Playwright adapter tests with Chromium; with `AQK_REQUIRE_LIVE_TESTS` set, they fail instead of skipping when the adapter cannot run. The unit tests of the motion audits run in CI as well.

### Fixed

- **Adapters:** `enabled`, `disabled` and `attribute_equals` wait for the state up to `timeout_ms` instead of looking once.
- **Adapters:** automated runs mask secrets in their JSON evidence, and Playwright step records keep the fixture name instead of the resolved value. Details: [Masking of secrets](https://casoon.github.io/app-quality-kit/docs/guides/safety/#masking-of-secrets).
- **CLI:** a guided scenario run with a failed step is saved, and `aqk run finding add --check step-NN` works for scenarios of every category.
- **CLI:** findings of manual reviews and guided scenarios are tied to their check, so minor findings and accepted risks no longer block the gate.
- **CLI:** `aqk init` accepts project names such as `@acme/app`, `App: Beta` or `2048`.
- **Core:** map `aqk-motion-rendering-audit` to category `performance` in `skill_category()` instead of falling through to `functional`.
- **Core:** masking also covers recorded steps, titles, warnings, steps to reproduce and evidence URLs.
- **Reports:** `--compare` compares with the previous run of the same workflow, scenario and skill (or the retested run) and matches findings by content instead of their ID.
- **Reports:** finding cards in `report.html` show status, recommendation, steps, evidence and risk acceptance.

## [0.8.1] - 2026-12-15

### Fixed

- **Adapters:** `rendering_budget` in the Playwright adapter measures up to the end of the last step; long frames of assertions that ran before it (axe-core, `reduced_motion_safe`, `css_compositor_audit`) no longer count against the app. Details: [Motion and rendering](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#motion-and-rendering).

## [0.8.0] - 2026-12-12

### Added

- **CLI:** `aqk run finding add` takes `--steps` (repeated, one step to reproduce each), `--reproducible false` and `--check` more than once for a finding that covers several checks; reports and exported issues list the steps. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/).
- **Schema:** findings have an optional `steps` list, and `check` takes a list of check IDs besides a single ID; a failed check counts as tied when any finding lists it.

### Changed

- **Adapters:** a failed WebdriverIO step notes whether the app window was visible, had focus and rendered frames at that moment, so a window paused in the background can be told apart from an app bug. Details: [Window visibility (macOS)](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#window-visibility-macos).
- **Pages:** the project site uses the current shared theme (0.27.0).

### Fixed

- **Docs:** the links between the guides Automated runs and Tutorial videos open the page instead of a missing `.md` file.

## [0.7.0] - 2026-12-07

### Added

- **Adapters:** the HyperFrames adapter is embedded in `aqk` like Playwright and WebdriverIO; `aqk video create` prints the render command with its full path and `aqk doctor` checks it as `hyperframes-adapter`. Details: [Composition with HyperFrames](https://casoon.github.io/app-quality-kit/docs/guides/tutorial-videos/#composition-with-hyperframes).
- **Skills:** new checks `disc-08` (core controls addressable by role and name or test id), `xplat-06` (static platform review on a single host) and `err-06` (error texts of the real backend, tagged `real-backend`; `err-02` now covers the UI side and runs against a mock).

### Changed

- **Adapters:** recorded WebdriverIO runs store the element box for `fill`, `clear` and `select` steps too, so the video marks typed fields as well as clicks.
- **CLI:** `aqk run check` and `aqk run finding` copy evidence files from outside the project into `.aqk/runs/<run-id>/evidence/`. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/).
- **Skills:** procedures of 15 skills cover desktop webview, single-window and canvas apps and mock backends after a dry run against a real Tauri app; among others: lost unsaved input, state after rejected changes, edit cost at growing data size, keyboard changes that must persist, and zoom/pan as the motion test on canvases.
- **Contributors:** the Tauri live workflow also runs the fixture scenario with `--record` on Linux and Windows.

### Fixed

- **CLI:** `aqk scenario run --dry-run` no longer runs `testing.reset_command`; the reset runs only when the adapter really drives the app.
- **Skills:** `aqk-tutorial-video` names `--record` (Playwright video, WebdriverIO screenshot video) as the recording source instead of OS screen capture.

## [0.6.1] - 2026-12-07

### Security

- **Adapters:** `--record` with the WebdriverIO driver builds the video from screenshots of the app instead of the screen region of its window, so windows covering the app can no longer end up in the recording; no screen-recording permission is needed. Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#recording-a-desktop-run---record).

## [0.6.0] - 2026-12-07

### Added

- **Adapters:** the WebdriverIO adapter replays the verified step cache (`AQK_STEP_CACHE_JSON`) cache first, falls back to the scenario target and records `resolution` per check ([#29](https://github.com/casoon/app-quality-kit/issues/29)). Details: [Scenarios](https://casoon.github.io/app-quality-kit/docs/guides/scenarios/).
- **Adapters:** `--record` works with the WebdriverIO driver: it writes an `interaction-trace.json` for `aqk video create` and captures the app window with `ffmpeg`; without `ffmpeg` or screen-recording permission the capture is skipped with a warning ([#30](https://github.com/casoon/app-quality-kit/issues/30)). Details: [Motion and rendering](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#motion-and-rendering).
- **Reports:** `aqk report --trend` writes a trend report over the last runs (pass rate, `not_checked`, open findings, gate verdict, change from the oldest to the newest run), filterable by workflow or scenario ([#31](https://github.com/casoon/app-quality-kit/issues/31)). Details: [Reports and release gate](https://casoon.github.io/app-quality-kit/docs/guides/reports-and-release-gate/#trend-across-runs).
- **Scenarios:** `visual_baseline` assertions take `ignore` regions (left out of the comparison, e.g. clocks or cursors) and `include_aa` ([#12](https://github.com/casoon/app-quality-kit/issues/12)). Details: [Visual baselines](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#visual-baselines).
- **Skills:** all 20 skills have eval cases now (seven were missing), and a core test checks this for every bundled skill ([#32](https://github.com/casoon/app-quality-kit/issues/32)). Details: [Agent skills](https://casoon.github.io/app-quality-kit/docs/guides/agent-skills/#evals).

### Changed

- **Adapters:** the WebdriverIO adapter is no longer a preview: the `Tauri live` CI workflow verifies it against the Tauri v2 fixture on Linux and Windows, in addition to macOS ([#18](https://github.com/casoon/app-quality-kit/issues/18)). Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#webdriverio-tauri-desktop).
- **Build:** the release profile uses `lto = "thin"` and `codegen-units = 1`, which shrinks the `aqk` binary by about 17 % (10.1 MB to 8.8 MB on macOS arm64). `serde` and `serde_yaml_ng` are no longer direct dependencies of `aqk-cli`.
- **Scenarios:** visual baselines are compared with the `pixel-diff` crate; anti-aliased pixels no longer count as changes unless `include_aa: true` is set ([#12](https://github.com/casoon/app-quality-kit/issues/12)). Details: [Visual baselines](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#visual-baselines).

## [0.5.0] - 2026-12-05

### Added

- **Adapters:** the Playwright and WebdriverIO adapter scripts ship inside the `aqk` binary, so `aqk scenario run --automated` works without a checkout or `AQK_HOME`; `aqk doctor` names the adapter directory that needs `npm install`. Details: [Installation](https://casoon.github.io/app-quality-kit/docs/getting-started/installation/#kit-directory-and-adapters).
- **Adapters:** the WebdriverIO adapter is verified live against a Tauri v2 debug app on macOS (fixture included) and restarts the app itself for `restart_app`, so `persisted_after_restart` is evaluated; still a preview because Linux and Windows are not verified. Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#webdriverio-tauri-desktop).
- **Adapters:** the WebdriverIO adapter warns when the app window does not render (hidden or covered on macOS, `requestAnimationFrame` paused) at session start, after `navigate` or after `restart_app` ([#22](https://github.com/casoon/app-quality-kit/issues/22)). Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#window-visibility-macos).
- **Adapters:** the Playwright adapter has the steps `emulate` (reduced motion, CPU throttle, viewport), `scroll_sweep` and `idle_wait`, and the assertions `rendering_budget` and `idle_budget` with JSON evidence ([#24](https://github.com/casoon/app-quality-kit/issues/24)). Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#motion-and-rendering).
- **Adapters:** the Playwright assertions `reduced_motion_safe` and `css_compositor_audit` check stuck content, infinite animations, layout-property animations, `will-change` and large `backdrop-filter` surfaces ([#25](https://github.com/casoon/app-quality-kit/issues/25)). Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#motion-and-rendering).
- **CLI:** `aqk install --agent cursor|gemini|agents [--global]` installs the skills into `.cursor/skills/`, `.gemini/skills/` or `.agents/skills/` (project or home directory). Details: [Agent skills](https://casoon.github.io/app-quality-kit/docs/guides/agent-skills/#install).
- **Release gate:** the GitHub Action reports the gate status (`READY`, `BLOCKED`, `INCOMPLETE`) as the `verdict` output, also when the gate fails. Details: [Release gate action](https://github.com/casoon/app-quality-kit/tree/main/integrations/github-actions/release-gate#outputs).
- **Runs:** `run.json` has an optional `warnings` list for conditions of the run itself; `aqk scenario run` prints them and the Markdown and HTML reports list them. Adapters may write `{"checks": [...], "warnings": [...]}` instead of the bare check array. Details: [Schemas](https://casoon.github.io/app-quality-kit/docs/reference/schemas/#values).
- **Scenarios:** category `web` with the templates `scroll-and-motion`, `reduced-motion-and-idle` and `mobile-throttled-scroll` ([#23](https://github.com/casoon/app-quality-kit/issues/23)). Details: [Scenarios](https://casoon.github.io/app-quality-kit/docs/guides/scenarios/#bundled-scenarios).
- **Site:** the project page has a German start page at [/de/](https://casoon.github.io/app-quality-kit/de/), with a language switch in the header; the documentation stays in English.
- **Skills:** `aqk-motion-rendering-audit` (checks `mot-01` to `mot-12`, alias `motion`) audits animation-heavy web pages for rendering bottlenecks, idle work and `prefers-reduced-motion` failures ([#23](https://github.com/casoon/app-quality-kit/issues/23)). Details: [Skills](https://casoon.github.io/app-quality-kit/docs/reference/skills/#motion-and-rendering-audit).
- **Skills:** eval cases for seven more skills, from `aqk-edge-case-testing` to `aqk-release-validation`, with new defects in the fixture page and a `release-candidate` fixture. Details: [Agent skills](https://casoon.github.io/app-quality-kit/docs/guides/agent-skills/#evals).
- **Workflows:** `web-experience-review` combines visual, accessibility, performance and motion-rendering review across desktop, mobile and reduced-motion passes, with the three web scenarios, a report and the release gate ([#23](https://github.com/casoon/app-quality-kit/issues/23)). Details: [Workflows](https://casoon.github.io/app-quality-kit/docs/reference/workflows/#web-experience-review).

### Changed

- **CLI:** the interactive menu (`aqk` without arguments) creates tutorial videos like `aqk video create` and runs the full review like `aqk workflow run full-review`; it used to only list the workflow's steps.
- **Pages:** the project site uses the current shared theme (0.23.2).
- **Videos:** `render-tutorial.mjs` checks its input and exits non-zero unless a video was rendered; verified with HyperFrames 0.10.15. Details: [Tutorial videos](https://casoon.github.io/app-quality-kit/docs/guides/tutorial-videos/#composition-with-hyperframes).
- **Contributors:** the `release-gate-smoke` workflow runs the release-gate action against a `READY` and a `BLOCKED` fixture run and checks the `verdict` of each. Details: [Release gate action](https://github.com/casoon/app-quality-kit/tree/main/integrations/github-actions/release-gate).
- **Contributors:** CI runs the unit tests of the Playwright, WebdriverIO and HyperFrames adapters.

### Fixed

- **Adapters:** the WebdriverIO adapter drives elements with raw W3C commands and pointer actions instead of WebdriverIO's element path, which took 5-70 s per step against the embedded Tauri driver; steps now take milliseconds ([#20](https://github.com/casoon/app-quality-kit/issues/20)). Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#webdriverio-tauri-desktop).
- **Adapters:** the WebdriverIO `select` step verifies the value, applies it in the page with `input` and `change` events when the driver does not, and fails if it still is not applied ([#21](https://github.com/casoon/app-quality-kit/issues/21)); `check` and `uncheck` verify their state.
- **Adapters:** the WebdriverIO session limit is 60 minutes and set with `AQK_SESSION_TIMEOUT_MS`; when the session ends or times out, the remaining checks are `not_checked` with the reason instead of a misleading error.
- **Release gate:** the GitHub Action writes the gate output to the job summary also when the gate is not `READY`; the step used to stop at the failing check. Details: [Release gate action](https://github.com/casoon/app-quality-kit/tree/main/integrations/github-actions/release-gate).

## [0.4.0] - 2026-12-04

### Breaking

- **Runs:** in `agent` and `hybrid` runs a `passed` check without evidence is stored as `not_checked` with the new `reason` `no_evidence`; `not_checked` checks can carry a `reason` (`--reason`), and reports group them by it. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/).

### Added

- **Adapters:** the WebdriverIO adapter runs Tauri scenarios live through `@wdio/tauri-service` with an embedded WebDriver; still a preview until verified against a real app. Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#webdriverio-tauri-desktop).
- **Agents:** `knowledge` entries in `.aqk/project.yaml` map URL paths or window labels to hint files that `aqk knowledge <url-or-view>` prints for agents. Details: [Project config](https://casoon.github.io/app-quality-kit/docs/reference/project-config/#domain-hints-knowledge).
- **Checklists:** `testing.backend: mock` marks a project that runs against a mock backend; workflow runs then start the checks a mock cannot prove (`uj-04`, `data-01`, `err-02`, `err-04`) as `not_checked` with the reason, and `aqk init` sets it for a `dev:mock` start command. Details: [Project config](https://casoon.github.io/app-quality-kit/docs/reference/project-config/).
- **CLI:** `aqk doctor` reports the WebDriver plugins (`tauri-plugin-wdio`, `tauri-plugin-wdio-webdriver`, `tauri-plugin-webdriver`) in unguarded production dependencies as an error, and checks that `@wdio/tauri-service` is installed.
- **Release gate:** `aqk run finding accept-risk` records a dated risk acceptance (reason, owner, expiry); the gate lets an `accepted_risk` finding pass until it expires, names it in its reason and blocks again afterwards. Details: [Reports and release gate](https://casoon.github.io/app-quality-kit/docs/guides/reports-and-release-gate/).
- **Safety:** `testing.redaction_allow` lists values masking leaves readable, such as a demo account or a whole `@domain`. Details: [Safety](https://casoon.github.io/app-quality-kit/docs/guides/safety/#masking-of-secrets).
- **Scenarios:** `aqk scenario extract <run-id>` builds a scenario from the passed, evidenced steps of a run, with fixture references instead of typed values and flagged fragile selectors; `aqk run check --action` records the steps. Details: [Scenarios](https://casoon.github.io/app-quality-kit/docs/guides/scenarios/#extract-a-scenario-from-a-run).
- **Scenarios:** verified agent steps are cached in `.aqk/cache/steps/` and replayed by automated runs before the agent resolves them again; checks record their `resolution` (`cache`, `agent`, `scenario`), reports count it, and `aqk scenario cache list|clear` manages the cache. Details: [Scenarios](https://casoon.github.io/app-quality-kit/docs/guides/scenarios/#step-cache).
- **Skills:** eval cases per skill (`skills/aqk-*/evals/`) on a fixture page with documented defects, and `aqk eval list` / `aqk eval grade` to grade an agent's `run.json` (schema, evidence, expected checks and findings). Details: [Agent skills](https://casoon.github.io/app-quality-kit/docs/guides/agent-skills/#evals).
- **Videos:** `tutorial.mp4` speeds up idle segments (captions follow), marks and optionally zooms into clicks, and carries the captions as a soft subtitle track; configured under `video.effects`. Details: [Tutorial videos](https://casoon.github.io/app-quality-kit/docs/guides/tutorial-videos/#effects).

### Changed

- **CI:** the release-gate action installs the `aqk` release matching its own tag when `version` is empty (`@v0.3.0` runs `aqk` v0.3.0) instead of the latest release.
- **Playwright:** `restart_app` restarts a web app (page unloaded, storage kept) instead of stopping the run, and `persisted_after_restart` is evaluated after it. Details: [Motion and rendering](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#motion-and-rendering).
- **Safety:** masking leaves addresses at reserved example domains (`example.com`, `*.test` …) and placeholders such as `<token>` or `${API_KEY}` readable.

## [0.3.0] - 2026-12-03

### Breaking

- **Safety:** automated and agent runs only reach local hosts and the hosts listed in the new `testing.allowed_hosts`; a project whose `application.url` points to a staging host must list it there, otherwise `aqk doctor` reports an error and automated runs stay `not_checked`. Details: [Safety](https://casoon.github.io/app-quality-kit/docs/guides/safety/#network-bounds).

### Added

- **CI:** a reusable GitHub Action, `integrations/github-actions/release-gate`, downloads a verified `aqk` (checksum and build provenance) and runs `aqk release check` in your project. Details: [CI release gate](https://casoon.github.io/app-quality-kit/docs/guides/ci-release-gate/).
- **Reports:** Markdown, HTML and JSON reports follow `review.language` (English and German; other languages fall back to English with a note). `aqk release check` stays English.
- **Safety:** tokens, passwords, private keys and e-mail addresses are masked in check notes, finding text, axe evidence and video captions before they are stored; the CLI says how many values it masked. Details: [Safety](https://casoon.github.io/app-quality-kit/docs/guides/safety/#masking-of-secrets).
- **Scenarios:** `visual_baseline` assertions compare a screenshot with a committed baseline (compared in Rust, created on the first run); `aqk baseline accept` takes intended changes over. Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#visual-baselines).

### Changed

- **CLI:** `aqk init` takes the package manager, framework (Tauri or web) and start command from the lockfile, `src-tauri/` and the `package.json` scripts (`dev:mock` first) and prints where each value came from; `--framework` and `--start` still override.
- **CLI:** guided scenario runs show each step's `note`, e.g. a manual setup instruction.
- **CLI:** the help text of `aqk scenario` names Playwright as live and only WebdriverIO as a preview.
- **Pages:** the project site uses the current shared theme (0.22.1).
- **Skills:** `aqk-performance-review` cites primary sources for its thresholds (web.dev, Nielsen Norman Group, Apple, Android vitals, Lighthouse) and marks AQK's own values as heuristics; the DOM size hint and the Lighthouse throttling profile are corrected.

### Fixed

- **Playwright:** `{{fixture.<key>}}` placeholders are resolved in automated runs, relative `upload` paths resolve against `.aqk/`, `open_navigation` is performed as a click, and after a step the adapter cannot perform (such as `restart_app`) the remaining steps and assertions are `not_checked` instead of being evaluated against the wrong page.
- **Reports:** a finding's status reads as in `run.json` (`retested_pass`) instead of the internal name (`RetestedPass`).
- **Scenarios:** steps that need a manual setup in the auth, persistence and network templates (expired session, database outage, offline network) stay `not_checked` instead of failing against the unchanged page.

## [0.2.0] - 2026-12-03

### Breaking

- **Release gate:** all bundled workflows set `release_gate.require_all_checked`, so a run with `not_checked` checks is `INCOMPLETE`; checks that don't apply are set to `na`. A project workflow may instead require a share with `min_checked`. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/#release-gate-per-workflow).
- **Release gate:** every finding that is not `retested_pass` counts as open, including `wont_fix` and `duplicate`; the reason names the status.
- **Video:** `aqk video create` needs a recorded, fully passed run of the scenario (it takes the scenario's newest run) and no longer generates a synthetic trace.

### Added

- **Accessibility:** axe-core scans run in Playwright scenarios; violations map to AQK severities (serious → major).
- **CLI:** `aqk run new|check|finding add|validate|retest` record a run step by step, including agent runs; `aqk report <run-id>` reports a specific run. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/).
- **CLI:** `aqk run finding status` sets a finding's status, e.g. `retested_pass` after a retest; `aqk release check --run <run-id>` evaluates a specific run and every gate check names the run it evaluated.
- **CLI:** `aqk run import <run-id> --from <automated-run-id>` takes the results of an automated scenario run into a workflow run; scenario assertions name the checks they cover with `checks: [a11y-05]`. Details: [Automated runs](https://casoon.github.io/app-quality-kit/docs/guides/automated-runs/#results-in-a-workflow-run).
- **CLI:** `aqk axe serve --run <run-id>` hands the bundled axe-core 4.14.1 to a page the agent drives in its own browser or webview and records each scan in `a11y-05`, with the result as evidence. Details: [Recording runs](https://casoon.github.io/app-quality-kit/docs/guides/recording-runs/#axe-in-an-agent-session).
- **CLI:** `aqk doctor` checks that `application.url` is set and reachable, and that the configured Playwright/WebdriverIO adapter and axe-core are installed; `tauri-mcp` and `computer-use` are reported `not_checked` instead of passing silently.
- **CLI:** `aqk workflow run` creates a run with one check per checklist item instead of only listing the steps.
- **Install:** `aqk` carries the skills, schemas, workflows and scenarios inside the binary, so `aqk install` works without a checkout; a kit on disk (`AQK_HOME`) still takes precedence.
- **Playwright:** scenarios run live in Chromium against `application.url`; assertions the browser can't evaluate stay `not_checked` with a reason. `aqk scenario run --dry-run` keeps the old behaviour.
- **Releases:** prebuilt binaries for macOS (arm64, x86_64), Linux and Windows with `SHA256SUMS` and build provenance attestation. Details: [Installation](https://casoon.github.io/app-quality-kit/docs/getting-started/installation/).
- **Scenarios:** templates for authentication, tables, permissions, files, import/export, settings, persistence and network.
- **Schema:** findings may name the `check` they belong to; runs may name the run they retest (`retest_of`).
- **Skills:** exploratory, edge-case, accessibility and performance gained references and assets: session charters and test heuristics, input lists, a full WCAG 2.2 AA mapping, a severity matrix and performance thresholds; new checks `exp-06`–`08`, `edge-06`–`10`, `a11y-08`–`18`, `perf-06`–`08`.
- **Video:** `aqk scenario run --automated --driver playwright --record` records the run as video with a real interaction trace; `aqk video create` builds captions and chapters from it, and the HyperFrames adapter writes a composition with step captions and click markers.

### Changed

- **Playwright:** axe results and screenshots of a scenario run are stored in the run's own directory (`.aqk/runs/<run-id>/evidence/`) and referenced by paths relative to the project.
- **Release gate:** applies the `release_gate` of the run's workflow; a failed check tied to a non-blocking finding no longer blocks.
- **Runs:** invalid `run.json` files are reported as warnings instead of being skipped silently; runs are validated against the schema when loaded.
- **Skills:** every `PROCEDURE.md` describes each check with steps, test data, expected result, stop criterion and severity.
- **Video:** captions of steps without `caption` read as a sentence with the expected result (`Click New entity. The New entity dialog opens.`) instead of the raw action name.
- **Video:** `aqk video create` runs FFmpeg quietly; only a failure is reported, as a note with the end of FFmpeg's error output.

## [0.1.1] - 2026-12-02

### Changed

- **Checklists:** each skill's `CHECKLIST.md` is the only copy; the duplicated usability, visual, accessibility and release checklists in `checklists/` are gone, and `aqk-release-validation` gained `rel-06` (fixed findings re-verified). Item IDs are now unique across the kit.
- **Contributors:** smoke tests cover `aqk` argument parsing and exit codes; CI type-checks and builds the documentation site on every pull request.

### Fixed

- **CLI:** tool detection (`node`, `ffmpeg`) and the fixture reset command work on Windows; they no longer depend on `which` and `sh`.

## [0.1.0] - 2026-12-02

### Added

- **Skills:** 19 `aqk-*` skills (accessibility against WCAG 2.2 AA), each with `SKILL.md`, `CHECKLIST.md` and `PROCEDURE.md`, plus standalone manual checklists under `checklists/`.
- **Schemas:** JSON Schemas for `project`, `scenario`, `finding`, `run` and `workflow`; every file the CLI reads or writes is validated against them.
- **Workflows:** 10 YAML workflow profiles, from `quick-review` to `release-review` and `tutorial-production`.
- **Scenarios:** templates for navigation, forms, CRUD and desktop window behaviour.
- **CLI:** `aqk` with an interactive menu and the commands `init`, `doctor`, `install`, `skills`, `review`, `scenario`, `workflow`, `video`, `report`, `release check` and `issues export`.
- **CLI:** `aqk install --agent codex|claude [--global]` copies the skills into `.agents/skills/` or `.claude/skills/`.
- **Doctor:** detects missing tools as `not_checked` and blocks when a Tauri MCP bridge is a regular production dependency.
- **Reports:** Markdown, HTML and JSON reports with pass rates over executed checks only, run comparison and a release gate that blocks on open P0/P1 findings.
- **Issues:** export of confirmed findings to GitHub Issues via `gh`, only with `--approve`.
- **Video:** tutorial bundle (interaction trace, VTT/SRT captions, documentation, YouTube metadata, schema.org `VideoObject`) generated only from a fully verified scenario run; FFmpeg encodes a supplied recording, `adapters/hyperframes/render-tutorial.mjs` composes it with HyperFrames.
- **Adapters:** `tauri-mcp`, `manual` and `computer-use` guides; WebdriverIO and Playwright bridges for automated runs (preview: they record every step as `not_checked` until live execution lands).
