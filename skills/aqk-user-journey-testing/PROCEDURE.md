# aqk-user-journey-testing Procedure

## Objective

Verify complete business workflows from preconditions through final assertions.

## Execution Steps

1. Verify `uj-01`: All scenario preconditions and demo fixtures are established before execution
2. Verify `uj-02`: Every scenario step completes without unexpected errors or blocking dialogs
3. Verify `uj-03`: All post-condition assertions pass and are verified against actual UI/data state
4. Verify `uj-04`: Data created or modified persists cleanly across view navigation and restart
5. Verify `uj-05`: Console and backend logs remain free of unhandled exceptions during the journey

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
