---
title: Scenarios
description: Describe a user workflow as YAML and walk through it as a guided run.
order: 3
---

A scenario is a concrete workflow: an objective, fixtures (demo data only), steps with an
expected result, and assertions. It is validated against `schemas/scenario.schema.json`.

```yaml
id: create-record
title: Create a new record
objective: Create a new record using demo fixtures, save it, and verify persistence.
category: crud
fixtures:
  record_name: Demo Asset 001
steps:
  - action: click
    target:
      label: New Record
    expect:
      type: visible
      target:
        role: dialog
    caption: Click New Record to open the creation form.
  - action: fill
    target:
      label: Name
    value: "{{fixture.record_name}}"
```

`{{fixture.<key>}}` is replaced with the fixture value. Targets are a string or an object with
`label`, `role`, `test_id`, `selector` or `text`. Actions include `navigate`, `click`, `fill`,
`select`, `press`, `resize_window`, `restart_app`, `screenshot` and `assert`; see the schema for
the full list and the expectation types. `dialog: accept` or `dialog: dismiss` on a step answers a native
`confirm`, `prompt` or `alert`; see [Automated runs](../automated-runs/#playwright-web-ui). The web steps `emulate`, `scroll_sweep` and `idle_wait`
(see [Motion and rendering](../automated-runs/#motion-and-rendering)) take an object as `value`:

```yaml
steps:
  - action: emulate
    value:
      viewport: mobile          # desktop (1440x900), mobile (390x844) or { width, height }
      cpu_throttle: 4           # CPU slowdown factor >= 1 (Chromium only)
      reduced_motion: reduce    # reduce | no-preference
  - action: scroll_sweep
    value: { step_px: 300, pause_ms: 100, cycles: 10 }
  - action: idle_wait
    value: { duration_ms: 5000 }
```

A `visual_baseline` assertion (`{ id, type: visual_baseline, target?, threshold?, ignore?, include_aa? }`) captures a
screenshot of the page or the `target` element and compares it with
`.aqk/baselines/<scenario id>/<id>.png`, creating that baseline on the first run; see
[Visual baselines](../../guides/automated-runs/#visual-baselines).

## Where scenarios come from

`aqk` looks in `.aqk/scenarios/<id>.yaml` of your project first, then in the kit's
`scenarios/` (see below), and finally treats the argument as a path.

## Bundled scenarios

| Category | Scenario id | Covers |
| --- | --- | --- |
| `crud` | `create-record` | create a record, confirmation, persistence |
| `navigation` | `primary-navigation` | main navigation, back/forward |
| `forms` | `form-validation-and-cancel` | required fields, validation, safe cancel |
| `desktop` | `window-and-restart` | minimum window size, restart |
| `authentication` | `login-logout-session` | sign-in, wrong credentials, sign-out, session expiry |
| `tables` | `sort-filter-search` | sorting, filtering, search, empty state, pagination |
| `permissions` | `roles-and-access` | hidden and blocked functions for a restricted role |
| `files` | `open-save-upload` | upload, invalid format, size limit, download |
| `import-export` | `csv-roundtrip` | export, import, faulty rows |
| `settings` | `language-theme-persistence` | language, dark mode, persistence |
| `database` | `data-survives-restart` | persistence, connection loss (needs a real backend) |
| `network` | `offline-slow-timeout` | offline, slow network, reconnect (needs a real backend) |
| `web` | `scroll-and-motion` | desktop scroll sweep: rendering budget, compositor-friendly animation, console and accessibility |
| `web` | `reduced-motion-and-idle` | content stays visible and loops stop under reduced motion; idle page does no work |
| `web` | `mobile-throttled-scroll` | ten scroll cycles at a mobile viewport with 4x CPU throttling: long frames and heap growth |

The `database` and `network` scenarios need a real backend. A mock cannot prove persistence or
fail realistically, so a run against a mock proves nothing; record it as `not_checked`. With
`testing.backend: mock` in `.aqk/project.yaml`, workflow runs pre-fill the checklist items marked
`real-backend` (`uj-04`, `data-01`, `err-04`, `err-06`) as `not_checked` with that reason.

The three `web` scenarios are the building blocks of the
[`web-experience-review`](../../reference/workflows/#web-experience-review) workflow and test an
animation-heavy page at `application.url`. Their assertions carry `checks: [mot-..]` so
`aqk run import` can set the matching items of the
[`aqk-motion-rendering-audit`](../../reference/skills/#motion-and-rendering-audit) checklist. What a
browser cannot measure (GSAP/ScrollTrigger instance counts, passive listeners,
`content-visibility`, JS-driven motion) is an `assert` step with a plain-string `expect`, which stays
`not_checked` and is checked by hand.

Each scenario lists a `reset_before_run` precondition that corresponds to
`testing.reset_before_run` in `.aqk/project.yaml`. Targets and fixtures are placeholders: copy a
scenario to `.aqk/scenarios/` and adapt it to your app.

## Extract a scenario from a run

```sh
aqk scenario extract <run-id> [--name <scenario-id>] [--out <file>] [--force]
```

Turns the verified steps of a run (agent, guided or automated) into a scenario that validates
against the schema, so the flow can be replayed with the Playwright adapter and in regression
workflows without a new agent run. The file goes to `.aqk/scenarios/<name>.yaml` (default name
`<scenario>-extracted` or `extracted-<run id>`); an existing file is only replaced with `--force`.

- Only checks with outcome `passed` **and** recorded evidence become steps. Everything else is
  listed in the output with its reason (`outcome is failed`, `no evidence recorded`,
  `no recorded action`, `unsupported action`), so a gap in the replay is visible.
- A step is rebuilt from the `step` of the check (see [Recording runs](../recording-runs/#recording-steps-for-extraction)),
  or, for recorded runs without it, from the matching event of `recording/interaction-trace.json`
  (action, selector or target; a trace screenshot counts as evidence).
- Typed values (`fill`, `select`, `upload`) are never written. The step gets
  `{{fixture.<name>}}`, the scenario gets that fixture with the placeholder `REPLACE-WITH-DEMO-VALUE`,
  and the CLI lists the fixtures you have to provide. Use demo data, never real credentials.
- Selectors that tend to break (`:nth-child`, `:nth-of-type`, XPath indices, CSS paths with four
  or more segments, generated class names such as `css-1x2y3z`) get a `note` on the step, a comment
  at the top of the file and a line in the CLI output. Prefer a label, role or `test_id`.
- The scenario has no `expect` or `assertions`: add them before using it as a gate.

## Step cache

Agent-driven steps are expensive and vary between runs. When an agent has verified a step, AQK
keeps the concrete target it used, so later automated runs replay it without a model call:

```sh
aqk run check <run-id> step-02 passed --action click --target '{"test_id":"save"}' \
  --evidence shots/step-02.png --scenario create-record
aqk scenario cache list
aqk scenario cache clear [<scenario>]
```

- **Filled by** `aqk run check` in `agent` and `hybrid` runs, for a check `step-NN` (the
  step number of the scenario) that is `passed` with evidence, records the same action as the
  scenario step and a concrete object target (`test_id`, `role`/`label`, `text`, `selector`).
  `--scenario` ties the run to the scenario (stored in the run). Nothing is cached for string
  targets, targets equal to the scenario's own, fragile selectors (see above) or checks that
  were stored as `not_checked` for missing evidence.
- **Stored in** `.aqk/cache/steps/<scenario-id>.json`: per step the target, the verifying run
  and a hash of the step definition (action, target, value). Editing a step invalidates its entry.
- **App state:** an entry is only valid for the `application.url` and `project.version` of
  `project.yaml` it was recorded with. AQK cannot see changes of the app under the same URL
  and version: bump `project.version` or run `aqk scenario cache clear` after UI changes.
- **Replay:** `aqk scenario run <id> --automated` (Playwright or WebdriverIO driver) tries the cached target of
  a step first. If it works, the check has `resolution: cache`. If not, the step's own target is
  used (`resolution: scenario`, with a note). If that fails too, the step is `not_checked`, its
  note says an agent has to resolve it again, and later steps are `not_checked`: it is never `passed`.
  The agent then records the step again as above, which overwrites the entry.
- **Reports** count the checks by `resolution` (`cache`, `agent`, `scenario`).

## Guided run

```sh
aqk scenario run create-record --guided
```

For each step the CLI shows action, target, value and expectation and asks whether it
succeeded. A failed step becomes a `major` finding with the step number. Guided runs are the
basis for [tutorial videos](../tutorial-videos/).
