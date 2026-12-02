# aqk-exploratory-testing Procedure

## Objective

Explore uncharted navigation paths, rapid interactions, and multi-step combinations beyond scripted scenarios.

## Execution Steps

1. Verify `exp-01`: Rapid repeated clicks on submit/save buttons do not create duplicate records
2. Verify `exp-02`: Switching views mid-operation does not corrupt state or leak stale data
3. Verify `exp-03`: Back/forward navigation and dialog escape sequences behave consistently
4. Verify `exp-04`: Simultaneous filters, sorts, and search queries combine accurately
5. Verify `exp-05`: No unhandled console errors or frozen UI states appear during exploration

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
