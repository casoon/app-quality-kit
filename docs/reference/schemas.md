---
title: Schemas
description: The JSON Schemas behind project config, scenarios, findings, runs and workflows.
order: 5
---

All files AQK reads or writes are validated against the schemas in `schemas/` (JSON Schema
2020-12). An agent that writes a run must match them too.

| Schema | Validates | Required fields |
| --- | --- | --- |
| `project.schema.json` | `.aqk/project.yaml` | `project`, `application` |
| `scenario.schema.json` | scenario YAML | `id`, `title`, `objective`, `steps` |
| `workflow.schema.json` | workflow YAML | `id`, `title`, `description`, `steps` |
| `run.schema.json` | `.aqk/runs/<run-id>/run.json` | `run_id`, `project`, `started_at`, `mode`, `checks`, `findings` |
| `finding.schema.json` | each finding in a run | `id`, `category`, `severity`, `status`, `title`, `expected`, `observed`, `reproducible` |

## Values

- **Check outcome:** `passed`, `failed`, `not_checked`, `na`.
- **Check reason** (optional, only with `not_checked`): `no_evidence`, `blocked_login`, `blocked_approval`, `blocked_by_failure`, `tool_missing`, `out_of_scope`, `other`. Run files without it stay valid. In `agent` and `hybrid` runs a `passed` check without any `evidence` item is stored as `not_checked` with reason `no_evidence`; the same rule applies when such a run is read, so the release gate never counts it as passed.
- **Severity:** `critical`, `major`, `minor`, `improvement` – displayed as P0 to P3. `critical`
  and `major` block a release unless the workflow's `release_gate.block_on` says otherwise.
- **Finding status:** `open`, `confirmed`, `retested_pass`, `wont_fix`, `duplicate`,
  `accepted_risk` (requires `acceptance` with `reason`, `accepted_by` and `expires`, a date).
- **Finding ID:** `AQK-` followed by at least four digits.
- **Execution mode:** `manual`, `guided`, `agent`, `automated`, `hybrid`.
- **Run warnings** (optional): `warnings`, a list of texts about the run itself, for example an app window that did not render ([Automated runs](../../guides/automated-runs/#window-visibility-macos)). They never change a check's outcome. An adapter writes the checks as a bare array or as `{"checks": [...], "warnings": [...]}`.

- **Scenario category:** `authentication`, `crud`, `tables`, `forms`, `navigation`, `permissions`, `files`, `import-export`, `desktop`, `settings`, `database`, `network`, `search`, `web`, `other`.
- **Scenario step actions:** `open_navigation`, `navigate`, `click`, `double_click`, `right_click`, `fill`, `clear`, `select`, `check`, `uncheck`, `press`, `hover`, `scroll`, `wait`, `upload`, `resize_window`, `restart_app`, `screenshot`, `assert`, `emulate`, `scroll_sweep`, `idle_wait`. The last three take an object `value`: `emulate` `{ reduced_motion, cpu_throttle, viewport }` (at least one field), `scroll_sweep` `{ step_px, pause_ms, cycles }`, `idle_wait` a number of ms or `{ duration_ms }`; see [Motion and rendering](../../guides/automated-runs/#motion-and-rendering).
- **Scenario step `dialog`** (optional): `accept` or `dismiss`, the answer to a native dialog the step opens; see [Automated runs](../../guides/automated-runs/#playwright-web-ui).
- **Scenario assertion types:** `visible`, `hidden`, `text_contains`, `text_equals`, `count_equals`, `count_gte`, `persisted_after_restart`, `no_console_errors`, `a11y_no_violations`, `visual_baseline`, `command_exit_zero`, `rendering_budget`, `idle_budget`, `reduced_motion_safe`, `css_compositor_audit`. The budget fields of the last four are flat fields of the assertion (`max_loaf_ms`, `max_raf_per_second`, ...); `checks` lists the checklist item IDs an assertion covers.

The template `templates/bug-report/finding.yaml` shows a complete finding.
- **`finding.check`:** optional ID of the run check a finding belongs to, or a list of IDs when one
  finding covers several checks. A failed check tied to a finding does not block on its own; the
  finding's severity decides.
- **`finding.steps`:** optional list of steps to reproduce, in order.
- **`run.retest_of`:** optional run ID of the run a `regression` retest was derived from.
