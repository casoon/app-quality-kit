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
the full list and the expectation types.

A `visual_baseline` assertion (`{ id, type: visual_baseline, target?, threshold? }`) captures a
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

The `database` and `network` scenarios need a real backend. A mock cannot prove persistence or
fail realistically, so a run against a mock proves nothing; record it as `not_checked`. With
`testing.backend: mock` in `.aqk/project.yaml`, workflow runs pre-fill the checklist items marked
`real-backend` (`uj-04`, `data-01`, `err-02`, `err-04`) as `not_checked` with that reason.

Each scenario lists a `reset_before_run` precondition that corresponds to
`testing.reset_before_run` in `.aqk/project.yaml`. Targets and fixtures are placeholders: copy a
scenario to `.aqk/scenarios/` and adapt it to your app.

## Guided run

```sh
aqk scenario run create-record --guided
```

For each step the CLI shows action, target, value and expectation and asks whether it
succeeded. A failed step becomes a `major` finding with the step number. Guided runs are the
basis for [tutorial videos](../tutorial-videos/).
