# aqk-data-integrity-testing Procedure

## Objective

Confirm that every mutation is stored accurately, survives restart, and preserves relational integrity.

## Execution Steps

1. Verify `data-01`: Created records retain exact field values after full application restart
2. Verify `data-02`: Edited fields update consistently across list, detail, and summary views
3. Verify `data-03`: Deleted records are removed cleanly without breaking dependent references
4. Verify `data-04`: Duplicate or conflicting operations do not silently overwrite data
5. Verify `data-05`: Import/export round-trips preserve encoding, dates, and numeric precision

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
