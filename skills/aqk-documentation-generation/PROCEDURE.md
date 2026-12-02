# aqk-documentation-generation Procedure

## Objective

Transform a passing scenario and its interaction trace + screenshots into step-by-step user documentation.

## Execution Steps

1. Verify `doc-01`: Documentation is derived strictly from a passing scenario run
2. Verify `doc-02`: Every step matches actual UI labels and screenshots from the verified trace
3. Verify `doc-03`: Language matches review.language in .aqk/project.yaml
4. Verify `doc-04`: Prerequisites, expected outcomes, and troubleshooting tips are included
5. Verify `doc-05`: No internal debug artifacts, secrets, or personal data appear in screenshots

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
