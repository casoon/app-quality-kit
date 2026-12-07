# aqk-edge-case-testing Procedure

## Objective

Systematically challenge forms, tables, and actions with boundary and adversarial demo inputs, derived with classical test-design techniques.

Ready-made input lists: [assets/strings.txt](assets/strings.txt), [assets/numbers-and-dates.txt](assets/numbers-and-dates.txt), [assets/locales.txt](assets/locales.txt). Severity: [references/severity.md](references/severity.md).

## Test-design techniques

1. **Equivalence classes:** per input list valid and invalid classes (type, range, format, length, required/optional). Test one representative per class.
2. **Boundary values:** for each ordered range test min-1, min, min+1, max-1, max, max+1 (lengths, numbers, dates, counts, file sizes).
3. **Decision table:** list conditions (rows) and rule combinations (columns) for logic such as pricing, permissions, validation. 2^n combinations; collapse only provably irrelevant ones. One test per column.
4. **State transitions:** draw states and events (e.g. draft, submitted, approved, archived). Test every valid transition once, every invalid event per state (expect rejection, no state change), and repeated or out-of-order events.

Keep the derived tables (classes, boundaries, rules, states) as evidence; they are the test-design deliverable.

## Per-check guidance

### edge-01 Empty and whitespace-only input
- **Approach:** Submit each required field with `empty`, `space`, `spaces-only`, `tab-only`, `newline-only`, `zero-width-only`, `bidi-override-only`, `nbsp`, `zero-width-space`; also submit the whole form blank.
- **Oracle:** Field-level error naming the field, no record created, focus moves to the first error; trimming/rejection consistent on client and server. Input made only of Unicode `Cc`/`Cf` characters (zero-width, bidi controls) counts as empty.
- **Stop:** Every required field x these inputs; stop per field at first failure.
- **Severity:** Empty record persisted: `major`. Error shown but unclear: `minor`.

### edge-02 Long strings, Unicode, emoji, special characters (rendering)
- **Approach:** Enter `long-255/256/1000/65536`, `long-no-spaces`, `emoji*`, `rtl-*`, `bidi-*`, `cjk`, `combining-stack` into every text field; inspect every place the value appears (list, header, tooltip, dialog, toast, breadcrumb).
- **Oracle:** No overflow, overlap, or clipped controls; long text truncates with ellipsis or wraps and the full text stays reachable; RTL and mixed bidi render in correct order; no tofu boxes for supported scripts.
- **Stop:** All field x list combinations on at least the main list view and detail view.
- **Severity:** `major` only if an action or the identity of the object (e.g. the name in a delete confirmation) becomes unreachable; otherwise `minor` (cosmetic break, truncation without access to the full text).

### edge-03 Boundary dates, numbers, extreme values
- **Scope vs. edge-06:** edge-03 covers type and value semantics (overflow, NaN, rounding, meaning of 0/empty); edge-06 covers the documented limits table.
- **Approach:** Use sections Integers, Decimals, Dates of numbers-and-dates.txt; apply boundary analysis to every numeric/date field and every computed value. For parameter fields whose empty or 0 value changes meaning (length → unlimited, precision → default), clear them and check the resulting type/definition.
- **Oracle:** No overflow, wrap-around, NaN, `-0`, or float artifacts; negatives accepted only where meaningful; an empty/0 parameter never changes the type silently; the app honours browser constraint validation (`min`/`max`/`step`, `validity`) instead of saving values the input marks invalid.
- **Stop:** Every numeric/date field has min-1 to max+1 tested.
- **Severity:** Wrong stored or computed value: `major` (`critical` for money). Accepted invalid value: `major`. Unclear message: `minor`.

### edge-04 Zero, single, large lists
- **Approach:** Prepare (script-generated demo) datasets with 0, 1, 2, page size, page size + 1, 1 000, 10 000, 100 000 items; canvas/graph views (nodes, tables in a diagram) count as lists. Seed large data through the app's API/IPC or fixture files, not UI clicks. Check empty state, singular/plural labels, pagination, selection, select-all, sort; measure select and save, not only rendering.
- **Oracle:** Empty state explains the next step; "1 item", not "1 items"; counts and pages correct; scrolling stays responsive (thresholds in `aqk-performance-review`).
- **Stop:** Each size on each list view; stop scaling at the first unusable size and record it (larger steps are then optional).
- **Severity:** Freeze or crash: `major`/`critical`. Lag: `minor`. Wrong label: `improvement`.

### edge-05 Cancel mid-flow
- **Approach:** Cancel, close, navigate away, cut the network, and reload at every step of multi-step flows and during save/upload. In-memory or local-IPC backends (desktop apps) may have no network to cut or no reload; then cancel while the call is pending (delay it in a mock) and continue working.
- **Oracle:** No partial or orphan record, temp file, or half-applied change; a draft restore or discard warning appears when input would be lost; the reply to an operation the user cancelled does not change UI state opened after the cancel.
- **Stop:** Every step of each multi-step flow, once with cancel and once with interruption.
- **Severity:** Orphaned or inconsistent data: `major`. Leftover UI state only: `minor`.

### edge-06 Equivalence classes and boundary values
- **Approach:** Build the class/boundary table for every field from the documented limits (docs, schema, validation messages) and execute it; attach the table as evidence.
- **Oracle:** Valid class accepted, invalid rejected with a specific message; boundaries exactly as specified. Without a documented limit: record a question plus the observed limit.
- **Stop:** All table rows executed.
- **Severity:** Off-by-one at a documented limit: `major`. Undocumented limit: `improvement`.

### edge-07 Decision tables
- **Approach:** Build the table for each rule-driven feature (permissions, discounts, validation dependencies, conditional fields); execute one case per column.
- **Oracle:** Outcome equals the specified action in each column; conditional fields are cleared or ignored when their condition turns false.
- **Stop:** All columns executed (or collapsed with written justification).
- **Severity:** Wrong outcome: `major` (`critical` for authorization or money). Stale conditional data: `minor`.

### edge-08 State transitions
- **Approach:** Draw the state model, test valid transitions, invalid events per state (also via direct URL/API), repeated events (double approve), and parallel changes from two sessions.
- **Oracle:** Invalid events are rejected without state change; each transition has exactly one side effect; both sessions end consistent.
- **Stop:** Transition matrix (states x events) filled.
- **Severity:** Illegal state reachable or duplicate side effect: `major`/`critical`. Wrong message: `minor`.

### edge-09 Time, time zones, locales
- **Approach:** Use the Dates section and locales.txt. Change device/browser time zone and locale; create data in one, read in another; test DST gap/overlap, leap day, month end, week numbers, clock skew.
- **Oracle:** Instants stored in UTC and shown in the viewer's zone (or an explicitly labeled zone); the same moment is the same instant everywhere; nonexistent local times rejected or visibly shifted; locale formats follow the locale; pseudo-locale reveals no hard-coded text or truncation.
- **Stop:** At least 3 time zones (one half-hour offset, one DST zone) and 3 locales (one RTL). Without user-editable date/time fields check only system-made timestamps (created, modified, exported) for a stated time zone; without any timestamps: `na`.
- **Severity:** Shifted or lost data/appointments: `major`. Display-only format error: `minor`.

### edge-10 Round trip of special text
- **Approach:** Save strings.txt values, reload, search, sort, export (CSV/JSON/PDF) and re-import, copy/paste, use in deep links.
- **Oracle:** Output equals input apart from documented normalization (NFC/NFD treated consistently; names NFC-normalised before uniqueness checks); no HTML/SQL/CSV-formula execution; CSV exports neutralize formulas; search finds NFC and NFD forms. Generators/exporters (DDL, SQL, CSV, code) escape quotes, backslashes, and `--` in identifiers and comments, so the generated output parses and means the same.
- **Stop:** All value classes through every persistence/export path.
- **Severity:** Corruption or injection effect: `critical`/`major`. Lossy but non-corrupting handling: `minor`.

## Evidence & Findings

- Capture screenshots or traces for every failed check; put the exact input label from the asset file in the finding.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.
