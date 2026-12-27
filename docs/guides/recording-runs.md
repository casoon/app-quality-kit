---
title: Recording runs
description: Create a run for a workflow, record check outcomes and findings from the command line, and retest.
order: 8
---

An agent or a script records a review with `aqk run`; nobody has to write `run.json` by hand.
Every command validates the saved run against `run.schema.json`.

```sh
aqk run new --workflow full-review --mode agent     # prints the run id
aqk run check <run-id> kbd-02 failed --note "no focus ring on nodes" --evidence shots/kbd-02.png
aqk run finding add <run-id> --severity minor --title "No focus ring on canvas nodes" \
  --expected "Visible focus indicator" --observed "No indicator" --check kbd-02 --skill keyboard
aqk run validate <run-id>
aqk report <run-id>
```

`--evidence` takes a file path or a URL. A file outside the project (for example in a temp
directory) is copied to `.aqk/runs/<run-id>/evidence/` and stored with that path, so the evidence
stays with the run; files inside the project and URLs are stored as given.

`aqk run new` creates one check per checklist item of every skill in the workflow, all
`not_checked`. A check you never touch stays `not_checked`; nothing is ever marked passed for you.
`aqk workflow run <id>` prints the steps and creates the same run.

In `agent` and `hybrid` runs a check needs evidence to count as `passed`: `aqk run check ... passed`
without `--evidence` stores it as `not_checked` with reason `no_evidence` and says so. The same
rule applies when a run is read, so `aqk release check` and reports never count such a check as
passed. Say why an item stays unchecked with `--reason`: `blocked_login`, `blocked_approval`,
`blocked_by_failure`, `tool_missing`, `out_of_scope` or `other`. Reports list the unchecked items
grouped by reason.

`aqk run finding add` assigns the next free `AQK-NNNN` id of the run, status `open`. After a successful retest, set it with `aqk run finding status <run-id> <finding-id> retested_pass`; the release gate counts every other status as not retested.
`--check` ties the finding to a check; repeat it for a finding that covers several checks. The
finding takes the category of the first check, without `--check` the category of `--skill`, else
`functional`. Repeat `--steps` once per step to reproduce, in order; reports and exported issues
list them numbered. `--reproducible false` marks a finding that does not reproduce reliably
(default `true`).

## axe in an agent session

When the agent drives the app in its own browser or webview, `aqk axe serve` hands it axe-core
(4.14.1, bundled in `aqk`) and records the result:

```sh
aqk axe serve --run <run-id>          # 127.0.0.1:4719; --port, --check (default a11y-05)
```

It prints a JavaScript snippet. The agent runs it in the page (for example with `javascript_exec`)
in every view and state; the snippet loads axe from the server, scans with the WCAG 2.0-2.2 A/AA
rules and posts the result back. Each scan is stored in `.aqk/runs/<run-id>/evidence/` and sets the
check: `failed` as soon as one scan has a `critical` or `serious` violation, otherwise `passed`.
The note lists every scan with its violations and the rules axe could not decide. Findings for the
violations are still added with `aqk run finding add`. If the app's Content Security Policy
blocks the script, the snippet throws and the check stays as it was.

## Recording steps for extraction

An agent that drives the app records each verified step with the action it performed, so that
`aqk scenario extract` can turn the run into a scenario later:

```sh
aqk run check <run-id> s-01 passed --action navigate --value /login --evidence shots/s-01.png
aqk run check <run-id> s-02 passed --action fill --target '{"label":"Email"}' --fixture demo_user --evidence shots/s-02.png
aqk run check <run-id> s-03 passed --action click --target '{"role":"button","label":"Sign in"}' --evidence shots/s-03.png
```

A check id the run does not have yet is added as a step check (category `functional`). `--target`
is a label or text, or a JSON object with `label`, `role`, `test_id`, `selector` or `text`.
The check stores them in the optional `step` object (`action`, `target`, `value`, `fixture`).
Typed values are never stored: `fill`, `select` and `upload` take `--fixture <name>` (the name of
the scenario fixture that holds the value) and refuse `--value`. Runs from the Playwright adapter
carry `step` on every step check; recorded runs from before that fall back to the interaction trace.

A check recorded with `--action` gets `resolution: agent`. With `--scenario <id>` (and a check id
`step-NN`) in an `agent` or `hybrid` run, a verified step also fills the
[step cache](../scenarios/#step-cache) that automated runs replay.

## One run per workflow

Decision: a workflow is recorded as **one run**, not one run per skill. The run carries
`workflow`, each finding names its `skill`, and each check keeps the category of the checklist
(the skill) it comes from. The category of a check is derived from the checklist and is never
free text, so check and finding categories use the same set (`functional`, `usability`,
`accessibility`, ...).

## Retest

```sh
aqk run retest <run-id>
```

Creates a new run with `workflow: regression` and `retest_of: <run-id>`. It contains the failed
checks (reset to `not_checked`) and the open findings of the source run, copied with their ids.
Re-run the checks, set the outcomes with `aqk run check` and the finding status with
`aqk run finding status`. `aqk release check` applies these results to the source run, so everything
the retest did not cover still counts; `--run <retest-id>` evaluates the retest on its own. A finding
is only fixed once the retest has verified it.

## Release gate per workflow

`aqk release check` reads the blocking rule from the `release_gate` of the run's workflow:
`block_on` (default `critical` and `major`) and the coverage rule. With `require_all_checked: true`
every check must be `passed`, `failed` or `na`; a check that does not apply is set to `na`, not left
`not_checked`. All bundled workflows set it. A project that wants a looser rule copies the workflow
to `.aqk/workflows/` and sets `require_all_checked: false` with, for example, `min_checked: 0.8`
(at least 80 % of checks evaluated); `require_all_checked` takes precedence. A failed check that is tied
(`--check`) to a finding which does not block under that rule does not block on its own: the
finding already carries the decision. A failed check without any finding blocks.
