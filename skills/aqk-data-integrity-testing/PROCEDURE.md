# aqk-data-integrity-testing Procedure

## Prerequisites

- Demo fixtures only (`allow_production_data: false`); a way to restart the app and, ideally, to inspect the store (DB file, JSON, or API) independently of the UI.
- Agent mode: `tauri-mcp`/`playwright` for UI steps, plus a read-only look at the storage (sqlite CLI, file diff). Manual mode: write down the exact values entered.

## Mock backend

With a stand-in backend (`testing.backend: mock`, a mocked IPC layer), every finding states whether the cause is the UI or the stand-in. Defects of the stand-in itself (missing cascade, wrong uniqueness rule) are recorded separately as mock-only notes, not as product findings.

## Test data (use across checks)

Record with: long text (5,000 chars), Unicode (`Zoë 日本語 😀`), leading/trailing spaces, multi-line text, quotes/backslashes/`<b>`, numbers `0.1`, `1234567.89`, `-0`, `9007199254740993`, dates `2024-02-29`, `2026-03-29 02:30` (DST gap), `2026-12-31 23:59` in a non-UTC time zone, an empty optional field.

## Checks

### data-01 Persistence across restart
- **How:** Create one record containing the data set above. Note exact values. Quit the app fully (not just close the window), restart, open the record. Compare the stored value, not only the display.
- **Expected:** Every field identical, including whitespace, line breaks, and numeric precision; date/time unchanged (no timezone shift).
- **Stop:** One restart cycle per record type; a second cycle only if values changed.
- **Severity:** Lost or altered user data = `critical`; trimmed whitespace or reformatted display only = `minor`.

### data-02 Consistency across views
- **How:** Edit a field (name, status, amount) in the detail view. Without reloading, check list row, detail, summary/dashboard counters, search results, and any cache/sidebar. Repeat after reload.
- **Expected:** Same value and updated totals everywhere, immediately and after reload.
- **Stop:** When all views showing the entity were compared once.
- **Severity:** Stale value that stays wrong after reload = `major`; stale until refresh = `minor`.

### data-03 Delete and dependencies
- **How:** Delete a record that others reference (parent with children, tag used by items, item in a list/selection); also drop referenced parts of a record (a column or key used by a relation or index). Check the dependents, counters, and undo/trash if present. Restart and check again. Do this only on demo data.
- **Expected:** Behavior is deliberate: cascade, block with explanation, or detach cleanly. No dangling references, orphan rows, or crashes on opening dependents. The confirmation text matches what actually happens (what is deleted along with it).
- **Stop:** One scenario per relationship type.
- **Severity:** Broken or crashing dependents / orphaned data = `major`; unclear confirmation text = `minor`.

### data-04 Duplicates and conflicts
- **How:** Create a record with an existing unique name/key; rename a record onto an existing name; add the same index/unique key twice; double-click Save quickly; edit the same record in two windows/tabs/sessions and save both; import a file containing an existing ID.
- **Expected:** Duplicate rejected or explicitly handled; no double-create; the second writer is warned or merged, never silently overwriting the first.
- **Stop:** One attempt per scenario; stop at the first silent overwrite and capture both states.
- **Severity:** Silent overwrite/data loss = `critical`; duplicate created without warning = `major`.

### data-05 Import/export round trip
- **How:** Export all demo data, wipe or use a clean profile, import the export, then export again and diff both files and the visible records.
- **Data:** The Unicode, date, and number values above; CSV with comma/semicolon decimals and quoted newlines if CSV is supported.
- **Expected:** Second export equals the first (modulo documented fields like timestamps); encoding is UTF-8 without mojibake; dates keep value and zone; numbers keep precision.
- **Stop:** One full round trip per supported format.
- **Severity:** Precision/encoding loss = `critical` if lossy for business data, otherwise `major`; ordering-only difference = `minor`.

## Recording Results

- Mark each item `passed`, `failed`, `not_checked`, or `na` (e.g. `na` if no import/export exists).
- Findings: expected vs. observed stored value, exact input, steps, evidence. Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
