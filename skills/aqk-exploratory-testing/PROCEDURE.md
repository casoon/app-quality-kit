# aqk-exploratory-testing Procedure

## Objective

Explore uncharted navigation paths, rapid interactions, and multi-step combinations beyond scripted scenarios, using session-based test management (SBTM).

References: [assets/session-charter.md](assets/session-charter.md), [references/heuristics.md](references/heuristics.md), [references/severity.md](references/severity.md).

## Session workflow

1. Before testing, determine which layer answers each function under test: real core, dev mock, or fixture (start command, `testing.backend`, network/IPC calls). Behaviour that only comes from a mock or fixture goes under Issues/Questions, not a bug.
2. Write 4–8 charters from the risk areas of the app (use SFDPOT to find gaps). Copy the charter template per session to `.aqk/runs/<run-id>/evidence/charters/<nn>-<slug>.md`.
3. Timebox each session to 30/60/90 minutes. Keep timestamped notes while testing.
4. Log every defect in the Bugs table with steps, data, oracle, actual result, and evidence. Unclear behavior goes under Questions, blockers under Issues.
5. Debrief after each session: coverage, on-charter vs. opportunity time, follow-up charters. Turn bugs into `AQK-XXXX` findings.
6. Stop criteria for the run: all charters done, or two consecutive sessions without a new finding of severity `minor` or above, or timebox of the run reached. Record unexplored areas as `not_checked`.

## Per-check guidance

### exp-01 Rapid repeated clicks on submit/save
- **Approach:** Double-click, triple-click, Enter-key repeat, click while the request is pending, click after throttling the network (slow 3G). Also on lists that reflow after apply/delete/dismiss: check whether the second click hits a different control that moved under the pointer.
- **Data:** Any create/save/import/export action with demo data; also submit with the form unchanged.
- **Oracle (Product, Purpose):** Exactly one record/request results; a double-click changes exactly one item; button shows busy/disabled state.
- **Stop:** Each submit action tried 5 times at ≥ 5 clicks/s; stop earlier on first duplicate.
- **Severity:** Duplicate or corrupted persisted data → `major` (`critical` if money/irreversible); duplicate only visible, cleaned on reload → `minor`.

### exp-02 Switching views mid-operation
- **Approach:** Start a load/save/search/drag, switch tab/view/route/window, return; repeat with undo and reload.
- **Data:** Large dataset (slow operation), partially filled form.
- **Oracle (Product, User expectations):** No stale data from the previous view, no lost input without warning, operation completes or is cancelled cleanly.
- **Stop:** All primary views switched from at least 3 operations each.
- **Severity:** Data from another record shown or saved → `critical`; lost unsaved input without warning → `major` for a multi-field form or long text, `minor` for one short field; flicker of stale data → `minor`.

### exp-03 Back/forward and dialog escape
- **Approach:** Browser back/forward and deep links after each step of a flow; Escape, backdrop click, close button on every dialog and nested dialog; reload on each step. Desktop and single-route apps: replace back/forward/deep links with closing and reopening the window, app-menu navigation, and Cmd/Ctrl+W.
- **Oracle (Comparable products, User expectations):** History reflects navigation, Escape closes the top-most layer only, state is preserved or reset predictably.
- **Stop:** Every dialog and every step of the main flows visited.
- **Severity:** Back leads to broken/blank state or repeats a submit → `major`; inconsistent but recoverable → `minor`.

### exp-04 Simultaneous filters, sorts, search
- **Approach:** No filter/sort/search in the app: check counters and badges against the lists they summarise instead, or record `na`. Otherwise combine 2–3 filters + sort + search; change order of application; clear one at a time; paginate during combination. Verify counts against a known demo dataset (calculate expected result by hand or script).
- **Oracle (Claims, Product):** Result set equals the intersection of filters; count label equals rows; sort stable; clearing restores the previous set.
- **Stop:** All filter pairs tried, plus one triple and one empty-result case.
- **Severity:** Wrong rows or counts → `major`; wrong only after reset/stale label → `minor`.

### exp-05 Console errors and frozen UI
- **Approach:** Keep dev tools console/log open in every session; note unhandled exceptions, failed requests, warnings, and any UI unresponsive > 2 s.
- **Oracle (Product, Statutes):** Zero unhandled errors; failed requests surface a user message.
- **Stop:** End of all sessions; dedupe identical errors.
- **Severity:** Unhandled error plus broken function → per function; frozen UI > 5 s → `major`; console noise with no effect → `improvement`.

### exp-06 Charter sessions and debrief
- **Approach:** Follow the session workflow above; keep all charter files as evidence.
- **Oracle:** Process check: each session has mission, timebox, notes, bugs/issues/questions, debrief.
- **Stop:** All planned charters debriefed.
- **Severity:** Missing sessions are recorded `not_checked`, not as a finding.

### exp-07 SFDPOT coverage and tours
- **Approach:** Coverage check only: tick each SFDPOT dimension against charters; run Landmark, Money, Saboteur, Garbage at minimum.
- **Oracle:** Every dimension has ≥ 1 charter and ≥ 4 tours were run; uncovered dimensions are listed with reason.
- **Stop:** Coverage table complete.
- **Severity:** None: `passed` when covered, otherwise `not_checked`. Bugs found on the way belong to the check they violate (`exp-01`…`exp-05`, `exp-08`).

### exp-08 HICCUPPS oracle consistency
- **Approach:** For every suspicious behavior, check the eight oracles; compare to docs (Claims), to the previous release (History), and to the same function elsewhere in the app (Product).
- **Oracle:** The bug names the violated oracle; unresolved doubts go to Questions.
- **Stop:** All sessions' suspicious items classified (bug/question/not-a-bug).
- **Severity:** Via [references/severity.md](references/severity.md).

## Evidence & Findings

- Capture screenshots, recordings, or traces for every failed check; keep charters as evidence.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.
