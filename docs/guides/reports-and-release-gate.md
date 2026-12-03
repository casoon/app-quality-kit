---
title: Reports and release gate
description: Turn runs into Markdown, HTML and JSON reports, compare runs and gate a release.
order: 4
---

## Reports

```sh
aqk report latest                 # report.md, report.html, report.json
aqk report <run-id>               # the same for a specific run
aqk report latest --format html   # md | html | json | all
aqk report latest --compare       # also compare with the previous run
```

Reports are written next to the latest run in `.aqk/runs/<run-id>/`. They show passed, failed,
not checked and N/A per category, and every finding with severity, expected and observed
behaviour, evidence and recommendation. Unchecked items are listed grouped by their `reason`.

**Report language.** Reports follow `review.language` in `.aqk/project.yaml`. English (`en`) and German (`de`, also `de-AT` and other regional variants) are available; any other language falls back to English and `aqk report` prints a note. Headings, labels, table headers, severity and outcome names and the release reason are translated, and the HTML `lang` attribute follows. Dates stay ISO, JSON field names stay English (the JSON gains a `language` field), and text you wrote yourself, such as finding titles and notes, is not translated. The output of `aqk release check` is always English.

**Pass rates count executed checks only** (`passed / (passed + failed)`). A category in which
nothing was executed shows *not checked* instead of a percentage.

`--compare` prints the change in pass rate and the findings that are new or no longer open.

## Release gate

```sh
aqk release check
aqk release check --run <run-id>
aqk release check --require-all-checked
```

| Status | When |
| --- | --- |
| `BLOCKED` | findings not yet retested (any status except `retested_pass`, so also `open`, `confirmed`, `wont_fix`, `duplicate`) of a severity the workflow blocks on (default `critical` and `major`), or a failed check that no finding is tied to |
| `INCOMPLETE` | nothing passed; any check is `not_checked` while the workflow sets `require_all_checked` (all bundled workflows do) or `--require-all-checked` is given; or fewer checks are evaluated than the workflow's `min_checked` share |
| `READY` | every finding of a blocking severity is `retested_pass` and all executed checks passed or tied to a non-blocking finding |

The blocking rule comes from the `release_gate` of the run's workflow (`block_on`, `require_all_checked`, `min_checked`; see [Recording runs](../recording-runs/)). A run without a workflow, or a workflow without `release_gate`, uses the default.

The gate enforces retest for all findings: `wont_fix` and `duplicate` do not clear it, only `retested_pass` does. An accepted `wont_fix` minor still passes under the default rule and blocks only if the workflow blocks on `minor`. The reason names the statuses, e.g. `1 P1 Major finding(s) not retested (wont_fix)`.

The command exits with 1 for `BLOCKED` and `INCOMPLETE`, so it can stop a release script. To
run it as a GitHub Actions step, see [Release gate in CI](../ci-release-gate/).

## GitHub Issues

```sh
aqk issues export --repo owner/name --approve
```

Exports the findings with status `confirmed` from the latest run through `gh issue create`.
Without `--approve` nothing is created. New findings start as `open`; set `status: confirmed`
in `run.json` once a finding has been reproduced.
