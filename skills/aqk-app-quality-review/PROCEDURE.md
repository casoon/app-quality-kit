# aqk-app-quality-review Procedure

## Objective

Orchestrate discovery, functional, usability, visual, accessibility, and data checks into a unified run.

## Execution Steps

1. Verify `aqr-01`: Project configuration (.aqk/project.yaml) and environment safety are verified
2. Verify `aqr-02`: All selected review layers are executed or explicitly marked not_checked
3. Verify `aqr-03`: Findings are deduplicated and classified with consistent severities
4. Verify `aqr-04`: Quality report is generated in Markdown, HTML, and JSON formats
5. Verify `aqr-05`: Release readiness status accurately reflects open critical/major findings

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
