---
title: Automated runs
description: What the Playwright and WebdriverIO adapters execute, what stays not_checked, and how to run them.
order: 6
---

```sh
aqk scenario run create-record --automated --driver playwright             # live: Playwright + axe-core
aqk scenario run create-record --automated --driver playwright --dry-run   # no browser, all not_checked
aqk scenario run create-record --automated                                 # WebdriverIO (preview)
```

`aqk` resets fixtures (`testing.reset_command`), hands the scenario as JSON to
`adapters/<driver>/run-scenario.mjs` and stores the `CheckResult[]` the adapter returns.

## Playwright (web UI)

Live execution is the default. Setup once:

```sh
cd adapters/playwright && npm install && npx playwright install chromium
```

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

## WebdriverIO (preview)

The WebdriverIO adapter does not execute anything yet: every step and assertion is `not_checked`, with
a note saying so, whether or not `@wdio/cli` is installed.

The adapters stay in TypeScript and JavaScript; they are not reimplemented in Rust. Their configuration
is in `adapters/webdriverio/wdio.conf.ts` and `adapters/playwright/playwright.config.ts`. A static
example page and scenarios used by the tests live in `adapters/playwright/fixtures/`.
