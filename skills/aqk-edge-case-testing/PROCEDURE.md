# aqk-edge-case-testing Procedure

## Objective

Systematically challenge forms, tables, and actions with boundary and adversarial demo inputs.

## Execution Steps

1. Verify `edge-01`: Empty required fields and whitespace-only inputs are rejected cleanly
2. Verify `edge-02`: Very long strings, Unicode, emoji, and special characters render without breaking layout
3. Verify `edge-03`: Boundary dates, zero/negative numbers, and extreme values are validated properly
4. Verify `edge-04`: Zero-item, single-item, and large-list states behave without lag or overflow
5. Verify `edge-05`: Canceling mid-flow leaves no partial or orphaned records behind

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
