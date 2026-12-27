---
title: Reports and release gate
description: Turn runs into Markdown, HTML and JSON reports, compare runs and gate a release.
order: 4
---

## Reports

```sh
aqk report latest                      # report.md, report.html, report.json, report.sarif
aqk report <run-id>                    # the same for a specific run
aqk report latest --format html        # md | html | json | sarif | pr-comment | all
aqk report latest --compare            # also compare with the previous run
aqk report latest --format sarif       # SARIF 2.1.0 for GitHub Code Scanning / IDEs
aqk report latest --format pr-comment  # compact Markdown summary for pull request comments
```

Reports are written next to the latest run in `.aqk/runs/<run-id>/`. They show passed, failed,
not checked and N/A per category, and every finding with severity, expected and observed
behaviour, evidence and recommendation. Unchecked items are listed grouped by their `reason`.

**Report language.** Reports follow `review.language` in `.aqk/project.yaml`. English (`en`) and German (`de`, also `de-AT` and other regional variants) are available; any other language falls back to English and `aqk report` prints a note. Headings, labels, table headers, severity and outcome names and the release reason are translated, and the HTML `lang` attribute follows. Dates stay ISO, JSON field names stay English (the JSON gains a `language` field), and text you wrote yourself, such as finding titles and notes, is not translated. The output of `aqk release check` is always English.

**Pass rates count executed checks only** (`passed / (passed + failed)`). A category in which
nothing was executed shows *not checked* instead of a percentage.

`--compare` prints the change in pass rate and the findings that are new or no longer open. A run is
compared with the run it retests, otherwise with the previous run of the same workflow, scenario
and skill; `pr-comment` uses the same run. Findings are matched by scenario, checks and title, because
every run numbers its findings from `AQK-0001`.

In `report.sarif` every result is located in `.aqk/project.yaml`, with the evidence and `run.json` as
related locations. The path and the fingerprint stay the same from run to run, so GitHub Code
Scanning recognises a finding again instead of opening a new alert.

### Trend across runs

```sh
aqk report --trend                           # last 10 runs, chronological
aqk report --trend --last 5 --workflow web-experience-review
aqk report --trend --scenario login --format md
```

`--trend` writes `trend.md`, `trend.html` and `trend.json` to `.aqk/trend/` (or the one `--format`
you ask for). `--last N` takes the N most recent runs that match `--workflow` and `--scenario`;
the report lists them oldest first. It contains:

- a **timeline** per run: run ID, start time, mode, pass rate over executed checks, failed,
  not checked, open findings by severity (P0 critical to P3 improvement; `open` and `confirmed`
  count as open) and the gate verdict of the run's workflow;
- a **change summary** from the oldest to the newest run of the window. Regressions are flagged:
  a lower pass rate, more failed or not-checked checks, more open findings of any severity, more
  warnings, more failed motion/rendering checks, or a worse gate verdict;
- the number of **run warnings** and of **motion/rendering checks** per run (checks whose ID,
  category or title names motion, rendering, LoAF, CLS, animation, compositor or jank), and how
  many of them failed. These counts are informational: they never change the pass rate, which
  stays `passed / (passed + failed)` and ignores `not_checked` and `na`;
- **flaky checks**: checks that failed after they had passed on the same commit, within the same
  workflow, scenario and skill. A check that was fixed (`failed`, then `passed`) or fails on a later
  commit is not listed.

With no matching run the command prints a message and writes nothing; with one run it writes the
timeline and says that a trend needs at least two runs. The report language follows
`review.language` like the single-run reports. `--trend` cannot be combined with a run ID or
`--compare`.

## Release gate

```sh
aqk release check
aqk release check --run <run-id>
aqk release check --require-all-checked
```

| Status | When |
| --- | --- |
| `BLOCKED` | findings not yet retested (any status except `retested_pass` and a valid `accepted_risk`, so also `open`, `confirmed`, `wont_fix`, `duplicate` and an expired `accepted_risk`) of a severity the workflow blocks on (default `critical` and `major`), or a failed check that no finding is tied to |
| `INCOMPLETE` | nothing passed; any check is `not_checked` while the workflow sets `require_all_checked` (all bundled workflows do) or `--require-all-checked` is given; or fewer checks are evaluated than the workflow's `min_checked` share |
| `READY` | every finding of a blocking severity is `retested_pass` or a valid `accepted_risk`, and all executed checks passed or tied to a non-blocking finding |

Without `--run` the gate evaluates the newest run of a workflow. A run of a single scenario or skill
does not stand for a release and only counts when the project has no workflow run. Retest runs
(`retest_of`) are applied to the run they retest: a check or finding the retest verified replaces the
one of the source run, everything else keeps its state. If the newest run of another workflow is
`BLOCKED`, the gate reports that run; clear it with a retest, or name the run to gate on with `--run`,
which evaluates exactly that run.

The blocking rule comes from the `release_gate` of the run's workflow (`block_on`, `require_all_checked`, `min_checked`; see [Recording runs](../recording-runs/)). A run without a workflow, or a workflow without `release_gate`, uses the default. If the run's workflow file is missing or invalid, `aqk release check` and `aqk report` stop with an error instead of using the default, and `--trend` skips the run with a warning.

The gate enforces retest for all findings: `wont_fix` and `duplicate` do not clear it, only `retested_pass` does. An accepted `wont_fix` minor still passes under the default rule and blocks only if the workflow blocks on `minor`. The reason names the statuses, e.g. `1 P1 Major finding(s) not retested (wont_fix)`.

A finding that is deliberately not fixed for this release gets a dated risk acceptance:

```sh
aqk run finding accept-risk <run-id> AQK-0003 --reason "Fix ships in 1.1" --by "QA lead" --until 2027-01-31
```

The status becomes `accepted_risk` with reason, owner and expiry date in `acceptance`. The gate lets
the finding pass until the end of that day and says so in its reason (`1 finding(s) pass as accepted
risk`); the report shows the acceptance with the finding. From the next day it blocks again as
`accepted_risk expired`. The date must lie in the future, and setting any other status removes the
acceptance.

The command exits with 1 for `BLOCKED` and `INCOMPLETE`, so it can stop a release script. To
run it as a GitHub Actions step, see [Release gate in CI](../ci-release-gate/).

## GitHub Issues

```sh
aqk issues export --repo owner/name --approve
```

Exports the findings with status `confirmed` from the latest run through `gh issue create`.
Without `--approve` nothing is created. New findings start as `open`; set `status: confirmed`
in `run.json` once a finding has been reproduced.
