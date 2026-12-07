# Application Discovery Procedure

## Prerequisites

- Test command, driver, and demo fixtures are defined in `.aqk/project.yaml` (`allow_production_data: false`).
- Manual mode: you drive the app and note what you see. Agent mode: `tauri-mcp` (desktop) or `playwright` (web) for screenshots, accessibility tree/DOM, and console/IPC logs.

## Checks

### disc-01 Clean launch
- **How:** Start the app with the configured test command from a fresh profile/data directory. Wait until the first screen is interactive.
- **Expected:** Main window/page appears without crash, blank screen, or error dialog.
- **Stop:** After the first interactive screen. Two failed launches with the same error: stop the whole run and record `not_checked` for the rest.
- **Severity:** Launch failure = `critical`; recoverable warning dialog = `minor`.

### disc-02 Primary navigation
- **How:** List every sidebar/tab/menu entry (agent: accessibility tree roles `link`, `tab`, `menuitem`). Open each one. Record title, route/identifier, and how you reached it. Single-view/canvas apps: panels, inspectors, and side areas that replace each other count as destinations; record the trigger (selection, toolbar, shortcut) for each and verify a way back from each (close, Escape, back control).
- **Data:** Demo fixtures with some data and a fresh empty profile (empty states often hide routes). If the setup cannot start empty (fixed fixture or mock backend), empty the data through the UI (delete/new document) or note in the inventory that empty states were not seen.
- **Expected:** Each entry opens a view whose title matches its label; no dead entries or blank views; every panel can be left again.
- **Stop:** When every entry is visited once; do not go deeper than two levels unless a view clearly hosts further navigation.
- **Severity:** Dead/unreachable entry = `major`; label/title mismatch = `minor`.

### disc-03 Dialogs and drawers
- **How:** From each view trigger every button/menu item that looks like it opens a dialog, drawer, or popover. Close each via the close button and again via `Escape`; reopen once.
- **Expected:** Opens, closes, reopens with no leftover overlay, scroll lock, or lost focus. Destructive dialogs: open and cancel only.
- **Stop:** When every visible trigger was tried; never confirm a destructive action.
- **Severity:** Dialog that cannot be closed = `critical`; stale overlay or lost focus = `major`.

### disc-04 Forms, tables, detail views
- **How:** For each view record forms (fields, required marks), tables (columns, sort, filter, pagination), and detail views (how reached), with the role+name or test id of each core control (input to `disc-08`).
- **Expected:** The inventory per view is complete enough that someone else can write a scenario from it. Complete inventory = `passed`; addressability gaps are judged in `disc-08`, not here.
- **Stop:** One inventory entry per view; do not submit forms here.
- **Severity:** Views left out of the inventory = `not_checked` for them, not a finding.

### disc-05 Desktop shell (`na` only if the product has no desktop shell)
- **How:** Inspect menu bar, tray icon, window controls (minimize/maximize/close), and OS shortcuts (quit, preferences). Use each once.
- **Expected:** Entries work and match in-app functionality; closing/quitting behaves as documented.
- **Stop:** After each menu/tray entry was triggered once. A shell that exists but is not running in this setup (e.g. web UI of a Tauri/Electron app): `not_checked` with reason `out_of_scope`, not `na`.
- **Severity:** Broken menu entry = `major`; missing standard entry (e.g. Quit) = `minor`.

### disc-06 Startup logs
- **How:** Collect console and IPC/backend logs from launch until after disc-02. Agent: `tauri-mcp` log or `playwright` console listener; manual: dev tools / terminal output.
- **Expected:** No unhandled exceptions, failed IPC calls, or 4xx/5xx for app assets. Known benign warnings are listed, not silently ignored.
- **Stop:** After the navigation sweep; note source and count of warnings, do not chase them.
- **Severity:** Unhandled exception = `major`; repeated error log without visible impact = `minor`.

### disc-07 Candidate scenarios
- **How:** From the inventory propose 3-7 journeys (create/edit/delete core entity, import/export, settings change, onboarding), each with preconditions, steps, and post-conditions, saved under `.aqk/scenarios/` (in the run directory `.aqk/runs/<run-id>/` when the project is read-only). Steps follow `schemas/scenario.schema.json`: `action` from its list, `target` as role+label or test id, typed values as `{{fixture.<key>}}` placeholders with the values under `fixtures` (demo data only).
- **Expected:** Each scenario uses only reachable, documented views and demo data.
- **Stop:** Cover each core entity once; leave edge cases to other skills.
- **Severity:** Output is scenarios, not findings; an app with no identifiable journey = `improvement` (missing hooks/docs).

### disc-08 Core controls addressable
- **How:** For every core control from `disc-04` (primary actions, form fields, list items, panel toggles) check that it has a unique role+accessible name or a `data-testid` (agent: accessibility tree; canvas nodes: test id or accessible label on the node element).
- **Expected:** Each core control can be targeted by role+name or test id without positional selectors; same-named controls in one view are distinguishable.
- **Stop:** One pass over the core controls of each view; group same-cause gaps.
- **Severity:** Missing test hooks or indistinct names on core controls = `improvement`; a core control that cannot be identified at all = `minor` (accessibility impact is judged in the accessibility skills).

## Recording Results

- Mark every checklist item `passed`, `failed`, `not_checked`, or `na`.
- Record every `failed` item as an `AQK-XXXX` finding with expected vs. observed behavior, steps, evidence, and severity (`critical`/P0, `major`/P1, `minor`/P2, `improvement`/P3).
- Keep the inventory (views, dialogs, hooks) as discovery notes for the following skills.
