# aqk-app-quality-review Procedure

## Objective

Orchestrate the selected review skills into one run and decide release readiness honestly.

## Prerequisites

- `.aqk/project.yaml` exists; `testing.allow_production_data` is `false`.
- You know which skills are in scope (discovery, journeys, usability, visual, accessibility, keyboard, data, errors, performance, regression).

## Checks

### aqr-01 Configuration and environment safety
- **How:** Read `.aqk/project.yaml`. Confirm `allow_production_data: false`, test command, drivers, themes, window sizes, `review.language`. Confirm the app uses demo data (no real accounts, tokens, or customer records).
- **Expected:** All required keys present; the environment is clearly a test one.
- **Stop:** Any sign of production data or real secrets: stop the run and report; do not continue.
- **Severity:** Production data in the test environment = `critical`; missing optional config = `minor`.

### aqr-02 Layers executed or marked not_checked
- **How:** Start with `aqk-app-discovery`, then run each selected skill following its own PROCEDURE.md within one run. Tally per skill: passed / failed / not_checked / na.
- **Expected:** Every selected skill has results; none is silently missing. A missing tool/driver means `not_checked` with the reason, never `passed`.
- **Stop:** When all selected skills have a result. Do not re-run a skill just to improve numbers.
- **Severity:** A layer skipped without a record = `major` (process finding).

### aqr-03 Deduplicate and classify
- **How:** Sort findings by screen and cause and merge those with the same root cause (one missing-label pattern on 5 screens = one finding listing all screens). Re-check severities against one rubric: `critical` = data loss, crash, or blocker without workaround; `major` = core flow broken or badly impaired, workaround exists; `minor` = low impact or cosmetic; `improvement` = suggestion.
- **Expected:** No duplicates; the same defect type has the same severity everywhere.
- **Stop:** One pass over all findings.
- **Severity:** Inconsistencies are corrected in place, not reported.

### aqr-04 Reports generated
- **How:** Run `aqk report latest`; confirm `report.md`, `report.html`, and `report.json` exist in the run directory and open correctly.
- **Expected:** All three formats present; finding counts and statuses equal the run data.
- **Stop:** After one successful generation; regenerate only after run data changed.
- **Severity:** Missing or corrupt report = `major`.

### aqr-05 Release readiness status
- **How:** Count open findings by severity. Readiness is "not ready" with any open `critical` or `major`; list `not_checked` items as residual risk. Compare with the status in the report.
- **Expected:** Reported status matches the counts exactly.
- **Stop:** After the comparison; the full gate is `aqk-release-validation`.
- **Severity:** Status "ready" while critical/major findings are open = `critical`.

## Recording Results

- Mark every checklist item `passed`, `failed`, `not_checked`, or `na`; save run data per `schemas/run.schema.json`.
- Classify with `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3). Never fabricate passes; never mark a finding fixed without a fresh run.
