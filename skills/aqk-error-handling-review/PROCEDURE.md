# aqk-error-handling-review Procedure

## Objective

Trigger validation, network, permission, and file errors in test mode and inspect user-facing recovery.

## Execution Steps

1. Verify `err-01`: Validation errors point directly to the offending field with actionable guidance
2. Verify `err-02`: Backend or IPC failures show human-readable messages instead of raw stack traces
3. Verify `err-03`: Offline or timeout states allow safe retry without losing user input
4. Verify `err-04`: Invalid file uploads or malformed imports fail safely with clear explanation
5. Verify `err-05`: Application remains responsive and recoverable after any error condition

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
