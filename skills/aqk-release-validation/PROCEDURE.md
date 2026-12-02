# aqk-release-validation Procedure

## Objective

Confirm zero open P0/P1 findings, clean release artifacts without test bridges, and verified fixes.

## Execution Steps

1. Verify `rel-01`: Zero open critical (P0) findings exist in the latest run
2. Verify `rel-02`: Zero open major (P1) findings exist in the latest run
3. Verify `rel-03`: No Tauri MCP or WebDriver test bridges are bundled in production release builds
4. Verify `rel-04`: All required regression checks ran and passed on the exact release commit
5. Verify `rel-05`: Changelog, version metadata, and documentation match the tested state
6. Verify `rel-06`: Every finding marked fixed was re-verified by a fresh run

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
