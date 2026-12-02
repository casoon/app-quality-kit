# aqk-regression-testing Procedure

## Objective

Execute automated WebdriverIO/Playwright suites and compare outcomes and visual baselines against prior runs.

## Execution Steps

1. Verify `reg-01`: Test fixtures reset cleanly before the regression suite begins
2. Verify `reg-02`: All automated scenario assertions pass without weakened conditions
3. Verify `reg-03`: Visual baselines match within configured tolerance or intentional diffs are reviewed
4. Verify `reg-04`: Previously closed findings remain fixed on the current commit
5. Verify `reg-05`: Run metadata records git commit and exact tool versions

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
