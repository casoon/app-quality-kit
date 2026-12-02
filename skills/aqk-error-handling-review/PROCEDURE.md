# aqk-error-handling-review Procedure

## Prerequisites

- Test environment with demo data only (`allow_production_data: false`).
- Manual mode: induce errors by hand (airplane mode, read-only file, wrong input). Agent mode: `playwright` request interception (`route.abort()`, delayed/500 responses) or `tauri-mcp` with a failing mock backend; record `not_checked` where an error cannot be induced.
- Never induce errors against real services or real data.

## Checks

### err-01 Validation errors
- **Data:** Empty required field; text in a number field; `-1`, `0`, `999999999999`; invalid email `a@`; date `2026-02-30`; 10,000-char string; whitespace only.
- **How:** Submit each invalid value in the main forms.
- **Expected:** Message appears next to the field (and is announced to assistive tech), says what is wrong and how to fix it, input is kept, focus moves to the first invalid field, valid fields stay untouched.
- **Stop:** One main form fully, then a sample of others; stop per form after all data items.
- **Severity:** Silent failure or input wiped = `major`; generic message ("Invalid input") = `minor`.

### err-02 Backend/IPC failures
- **How:** Make a backend call fail (stop the backend, return 500, reject the IPC command, return malformed JSON) during save, load, and delete.
- **Expected:** Human-readable message, no stack trace, raw error codes, file paths, or `[object Object]`; technical detail only behind a "Details" control or in logs.
- **Stop:** One failure per core operation type.
- **Severity:** Stack trace/secret in UI = `major` (`critical` if it leaks credentials); blank screen = `critical`; terse but readable = `minor`.

### err-03 Offline, timeout, retry
- **How:** Go offline (or delay the response beyond the timeout) while saving a filled form; then restore connectivity and retry.
- **Expected:** Clear offline/timeout state, a retry action, no lost input, no duplicate record after retry, no endless spinner (timeout within ~30 s unless documented).
- **Stop:** One cycle per core write operation.
- **Severity:** Input lost or duplicate created = `critical`; spinner never ends = `major`; no retry hint = `minor`.

### err-04 Invalid files and imports
- **Data:** Zero-byte file, wrong extension, renamed binary, truncated/corrupt file, file with wrong encoding, oversize file (above documented limit), file name with special characters, read-only target for export.
- **How:** Import/upload each; try export to an unwritable location.
- **Expected:** Rejected before or during processing with a specific reason; existing data untouched; no partial import without notice.
- **Stop:** Each file type once per import path; `na` if no import/upload exists.
- **Severity:** Crash or partial silent import = `critical`; vague message = `minor`.

### err-05 Recovery
- **How:** After each error above, continue normally: dismiss the message, retry, navigate, close and reopen the dialog, restart if offered. Check CPU/UI responsiveness and that state is consistent.
- **Expected:** App stays responsive; errors are dismissible; no stuck overlays, disabled buttons, or inconsistent state; a restart restores a valid state.
- **Stop:** After each error scenario was followed by one normal action.
- **Severity:** Needs restart/force quit = `critical`; stuck control with workaround = `major`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Findings: induced condition, exact input, shown message, expected behavior, evidence (screenshot + log).
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
