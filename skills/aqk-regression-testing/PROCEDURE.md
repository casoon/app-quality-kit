# aqk-regression-testing Procedure

## Prerequisites

- Clean working tree on the commit under test; known git commit hash.
- Drivers from `.aqk/project.yaml` (`webdriverio` for desktop, `playwright` for web). The suite runs automated; manual mode means a person replays the scenario steps by hand and compares against recorded expectations.
- Previous run and visual baselines available (`aqk report latest --compare` to diff against the prior run).

## Checks

### reg-01 Fixture reset
- **How:** Reset demo data/profile (delete the test data dir, restore fixture files, clear local storage and caches) before the suite. Run it twice on a scratch scenario and compare initial state.
- **Expected:** Identical start state each time; no leftovers from earlier runs (records, settings, window state).
- **Stop:** After two identical starts; if state differs, fix the reset before running anything else.
- **Severity:** Non-deterministic start state = `major` (makes all other results untrustworthy).

### reg-02 Assertions pass
- **How:** Run the full scenario suite. For each failure, re-run once to classify: reproducible failure, flaky (passes on retry), or environment error. Inspect the failing assertion and the trace.
- **Expected:** All assertions pass unchanged. Never loosen assertions, add retries/sleeps, or skip steps to get green; a failure is either a finding or a test bug fixed in the test with justification.
- **Stop:** Per failure: one re-run. A test that fails 2 of 3 runs is a finding; one that passes only on retry is flaky and reported separately.
- **Severity:** Failing assertion on a core flow = `major` (`critical` if data loss/crash); flaky test = `minor`.

### reg-03 Visual baselines
- **How:** Compare screenshots with baselines at the configured tolerance, per theme and window size. Open each diff image; classify as intended change, rendering noise (fonts/anti-aliasing), or regression.
- **Expected:** Diffs within tolerance; every intended diff is reviewed and the baseline updated deliberately in its own commit; no baseline updated just to pass.
- **Stop:** All diffs viewed once; if more than ~10% of baselines differ, suspect an environment change (OS, fonts, scale) and fix that first.
- **Severity:** Visible regression (clipped, missing, wrong) = `major`; slight spacing change = `minor`.

### reg-04 Closed findings stay fixed
- **How:** For every finding with status fixed/closed, re-run its original reproduction steps (or linked scenario) on the current commit.
- **Expected:** The defect does not reproduce. Only a fresh run counts as verification.
- **Stop:** Each closed finding once; reopen at the first reproduction.
- **Severity:** Reopened finding keeps its original severity; a regression of a `critical` fix is also `critical`.

### reg-05 Run metadata
- **How:** Inspect the saved run: git commit (full hash, dirty flag), OS, app version, driver and browser/runtime versions, fixture version, timestamp.
- **Expected:** Every field present and correct; the commit equals the tested build and is not dirty.
- **Stop:** One inspection after the run.
- **Severity:** Missing commit/tool versions = `minor` (blocks release-validation `rel-04` until fixed).

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. If a tool/driver is unavailable record `not_checked`, never `passed`.
- Findings: scenario, step, expected vs. observed, trace and diff images. Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
