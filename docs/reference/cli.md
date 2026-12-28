---
title: CLI
description: Every aqk command with its options.
order: 1
---

`aqk` without a command opens the interactive menu. All commands work in the current directory
(the project) and read the kit from `AQK_HOME` or, without it, from the copy embedded in the binary.

| Command | Purpose |
| --- | --- |
| `aqk init [--name N] [--framework F] [--start CMD]` | create `.aqk/` with `project.yaml` and a sample scenario (defaults: directory name; without flags the package manager comes from the lockfile, the framework is `tauri` if `src-tauri/` or a Tauri package exists, else `web`, and the start command is `<pm> run <script>` for the first `package.json` script among `dev:mock`, `tauri` (Tauri only, as `tauri dev`) and `dev`; the sources are printed) |
| `aqk doctor [--fix]` | check tools, project config, `application.url`, the configured drivers and the Tauri MCP guard; `--fix` installs missing npm dependencies for configured Node adapters; fails on errors |
| `aqk knowledge [<url-or-window-label>]` | print the domain hints of all matching `knowledge` entries (secrets masked); without an argument list the entries and flag missing files; see [Project config](../project-config/#domain-hints-knowledge) |
| `aqk install --agent codex\|claude\|cursor\|gemini\|agents [--global]` | copy the `aqk-*` skills into the project or home directory |
| `aqk skills list` | list skills with their descriptions |
| `aqk review <skill> [--manual\|--agent]` | guided checklist (default) or the hand-over for an agent |
| `aqk scenario run <id> [--guided\|--automated] [--driver webdriverio\|playwright] [--dry-run]` | guided (default) or automated run; without `--driver` web projects use Playwright, others `drivers.regression` or WebdriverIO; runs are live, `--dry-run` records everything as `not_checked` |
| `aqk scenario extract <run-id> [--name ID] [--out FILE] [--force]` | build a scenario from the `passed` steps with evidence of a run; typed values become fixture references; see [Scenarios](../../guides/scenarios/#extract-a-scenario-from-a-run) |
| `aqk scenario cache list` | list the cached step resolutions (scenario, step, target, verifying run, app state); see [Scenarios](../../guides/scenarios/#step-cache) |
| `aqk scenario cache clear [<scenario>]` | delete the step cache of a scenario, or of all |
| `aqk workflow list` | list workflow profiles |
| `aqk workflow run <id>` | show the steps of a workflow and how to run each, and create a run for it (same as `aqk run new`) |
| `aqk run new --workflow <id> [--mode M]` | create a run: one `not_checked` check per checklist item of the workflow's skills |
| `aqk run check <run-id> <check-id> passed\|failed\|not_checked\|na [--note T] [--evidence PATH] [--reason R] [--action A [--target T] [--value V] [--fixture NAME]] [--scenario ID]` | record the outcome of one check; `--reason` (`no_evidence`, `blocked_login`, `blocked_approval`, `blocked_by_failure`, `tool_missing`, `out_of_scope`, `other`) only with `not_checked`; with `--action` the check also records the step it performed (an unknown check id is added as a step check), see [Recording runs](../../guides/recording-runs/#recording-steps-for-extraction); `--scenario` ties the run to a scenario so a verified step fills the [step cache](../../guides/scenarios/#step-cache) |
| `aqk run finding add <run-id> --severity S --title T --expected E --observed O [--skill SKILL] [--check CHECK-ID]... [--steps STEP]... [--reproducible true\|false] [--evidence PATH] [--recommendation T]` | add an open finding with the next free `AQK-NNNN` id |
| `aqk run finding status <run-id> <finding-id> open\|confirmed\|retested_pass\|wont_fix\|duplicate [--evidence PATH]` | set a finding's status, e.g. `retested_pass` after a successful retest |
| `aqk run finding accept-risk <run-id> <finding-id> --reason T --by NAME --until YYYY-MM-DD` | mark a finding `accepted_risk`; the release gate lets it pass until the date; see [Reports and release gate](../../guides/reports-and-release-gate/) |
| `aqk run finding retest <run-id> <finding-id>` | create a focused `regression` run for a single finding with its linked checks reset to `not_checked` and print the next re-verification commands |
| `aqk run validate <run-id>` | validate `run.json` against `run.schema.json` |
| `aqk run import <run-id> --from <automated-run-id>` | set checks of a run from an automated scenario run, for every assertion that names them in `checks:`; see [Automated runs](../../guides/automated-runs/#results-in-a-workflow-run) |
| `aqk axe serve --run <run-id> [--check ID] [--port N]` | serve the bundled axe-core to a page the agent drives and record posted results in the check (default `a11y-05`); see [Recording runs](../../guides/recording-runs/#axe-in-an-agent-session) |
| `aqk eval list` | list the eval cases of all skills (kit checkout only) |
| `aqk eval grade <skill>/<case> <run.json>` | grade the run an agent produced for an eval case; exit 1 if a grader fails; see [Agent skills](../../guides/agent-skills/#evals) |
| `aqk eval summary [--dir PATH] [--format md\|json]` | grade all matching eval run JSON files in a directory (default `.aqk/eval-results`) and print a benchmark summary table; missing cases stay `not_checked` |
| `aqk baseline accept <run-id> [--assertion ID]` | copy the run's `visual_baseline` screenshots over the baselines in `.aqk/baselines/` and print what was replaced; see [Automated runs](../../guides/automated-runs/#visual-baselines) |
| `aqk run retest <run-id>` | create a `regression` run with the failed checks and open findings of a run, referencing it as `retest_of` |
| `aqk video create <scenario> [--recording FILE]` | build the tutorial bundle from the latest passing run |
| `aqk report [<run-id>] [--format md\|html\|json\|sarif\|pr-comment\|all] [--compare]` | write reports for a run (default: the latest) |
| `aqk report latest [--format md\|html\|json\|sarif\|pr-comment\|all] [--compare]` | same, always for the latest run |
| `aqk report --trend [--last N] [--workflow ID] [--scenario ID] [--format md\|html\|json\|all]` | trend report over the last N (default 10) matching runs in chronological order, written to `.aqk/trend/`; see [Reports and release gate](../../guides/reports-and-release-gate/) |
| `aqk release check [--run RUN-ID] [--require-all-checked]` | evaluate the release gate of the given run (default: the newest workflow run with its retests applied; a blocked run of another workflow is reported first), using the blocking rule of the run's workflow; exit 1 unless `READY` |
| `aqk issues export --repo OWNER/NAME --approve` | create GitHub Issues for confirmed findings |

Runs that are not valid JSON or fail `run.schema.json` are skipped by every command that lists
runs, with one `warning: Skipping invalid run <file>: <reason>` on stderr per file.

## Environment

| Variable | Meaning |
| --- | --- |
| `AQK_HOME` | path to a kit directory (a checkout of this repository); overrides the embedded kit |
| `AQK_EMBEDDED_ONLY` | `1` ignores every kit directory on disk and uses the embedded kit only |

## Help output

```text
App Quality Kit (AQK) — reusable, agent-assisted application quality assurance.

Usage: aqk [COMMAND]

Commands:
  init       Initialize .aqk/ in the current project
  doctor     Check required tools, environment safety, and Tauri MCP production guards
  install    Install AQK skills into .agents/skills/ (codex, agents), .claude/skills/ (claude), .cursor/skills/ (cursor) or .gemini/skills/ (gemini)
  skills     Manage and inspect AQK skills
  review     Run a skill review (manual checklist or agent-assisted)
  scenario   Run a scenario guided, or automated (Playwright for web apps, WebdriverIO for Tauri desktop apps)
  workflow   List or run YAML workflow profiles
  video      Generate tutorial video artifacts from a verified passing scenario run
  axe        axe-core for agent sessions: serve the bundled axe and record the posted result
  eval       Skill evals: list cases and grade an agent's run.json against one
  baseline   Manage visual baselines of `visual_baseline` assertions
  run        Create, fill in and validate runs (for agents and scripts)
  knowledge  Print the domain hints for a URL or window label (`knowledge` in project.yaml); without an argument, list the entries
  report     Render quality reports for a run (`aqk report <run-id>`) or the latest one, and compare runs
  release    Evaluate the release gate of the newest workflow run
  issues     Export confirmed findings to GitHub Issues (approval required)
  help       Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```
