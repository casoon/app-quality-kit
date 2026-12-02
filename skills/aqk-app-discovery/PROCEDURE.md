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
- **How:** List every sidebar/tab/menu entry (agent: accessibility tree roles `link`, `tab`, `menuitem`). Open each one. Record title, route/identifier, and how you reached it.
- **Data:** Demo fixtures with some data and a fresh empty profile (empty states often hide routes).
- **Expected:** Each entry opens a view whose title matches its label; no dead entries or blank views.
- **Stop:** When every entry is visited once; do not go deeper than two levels unless a view clearly hosts further navigation.
- **Severity:** Dead/unreachable entry = `major`; label/title mismatch = `minor`.

### disc-03 Dialogs and drawers
- **How:** From each view trigger every button/menu item that looks like it opens a dialog, drawer, or popover. Close each via the close button and again via `Escape`; reopen once.
- **Expected:** Opens, closes, reopens with no leftover overlay, scroll lock, or lost focus. Destructive dialogs: open and cancel only.
- **Stop:** When every visible trigger was tried; never confirm a destructive action.
- **Severity:** Dialog that cannot be closed = `critical`; stale overlay or lost focus = `major`.

### disc-04 Forms, tables, detail views
- **How:** For each view record forms (fields, required marks), tables (columns, sort, filter, pagination), and detail views (how reached). Note missing test hooks (`data-testid`, accessible names) for later scenarios.
- **Expected:** The inventory per view is complete enough that someone else can write a scenario from it.
- **Stop:** One inventory entry per view; do not submit forms here.
- **Severity:** Missing test hooks on core controls = `improvement`; a control that cannot be identified at all = `minor`.

### disc-05 Desktop shell (`na` for pure web apps)
- **How:** Inspect menu bar, tray icon, window controls (minimize/maximize/close), and OS shortcuts (quit, preferences). Use each once.
- **Expected:** Entries work and match in-app functionality; closing/quitting behaves as documented.
- **Stop:** After each menu/tray entry was triggered once.
- **Severity:** Broken menu entry = `major`; missing standard entry (e.g. Quit) = `minor`.

### disc-06 Startup logs
- **How:** Collect console and IPC/backend logs from launch until after disc-02. Agent: `tauri-mcp` log or `playwright` console listener; manual: dev tools / terminal output.
- **Expected:** No unhandled exceptions, failed IPC calls, or 4xx/5xx for app assets. Known benign warnings are listed, not silently ignored.
- **Stop:** After the navigation sweep; note source and count of warnings, do not chase them.
- **Severity:** Unhandled exception = `major`; repeated error log without visible impact = `minor`.

### disc-07 Candidate scenarios
- **How:** From the inventory propose 3-7 journeys (create/edit/delete core entity, import/export, settings change, onboarding), each with preconditions, steps, and post-conditions, saved under `.aqk/scenarios/`.
- **Expected:** Each scenario uses only reachable, documented views and demo data.
- **Stop:** Cover each core entity once; leave edge cases to other skills.
- **Severity:** Output is scenarios, not findings; an app with no identifiable journey = `improvement` (missing hooks/docs).

## Recording Results

- Mark every checklist item `passed`, `failed`, `not_checked`, or `na`.
- Record every `failed` item as an `AQK-XXXX` finding with expected vs. observed behavior, steps, evidence, and severity (`critical`/P0, `major`/P1, `minor`/P2, `improvement`/P3).
- Keep the inventory (views, dialogs, hooks) as discovery notes for the following skills.
