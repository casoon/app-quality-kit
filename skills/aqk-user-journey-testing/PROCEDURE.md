# aqk-user-journey-testing Procedure

## Prerequisites

- A scenario under `.aqk/scenarios/` with preconditions, steps, and post-conditions (from `aqk-app-discovery` or the user). If none fits the environment (e.g. needs a real backend that is mocked here), use the `disc-07` candidates and name the ones used in the run.
- Demo fixtures only (`allow_production_data: false`).
- Manual mode: `aqk scenario run <id> --guided` and confirm each step by hand. Agent mode: `--automated` with `--driver playwright` (web) or `webdriverio` / `tauri-mcp` (desktop). Without a driver, record `not_checked`. An agent that drives its own browser executes the steps directly and records each with `aqk run check <run-id> <check> passed --action ... --evidence ...` (see `docs/guides/recording-runs.md`). `aqk scenario run` first runs the project's `testing.reset_command`; check what it does before using it on a working copy.

## Checks

### uj-01 Preconditions established
- **How:** Reset to the fixture state, create required users/records/settings, and verify them before step 1 (visible in the UI or the store; with a mock backend an export view such as generated DDL/JSON serves as store proxy).
- **Expected:** All preconditions hold exactly as written; start state is identical on every run.
- **Stop:** If a precondition cannot be created, stop the scenario and record `not_checked` with the reason (not `failed`, unless the app prevents it incorrectly).
- **Severity:** Fixture that cannot be created through the app = `major`; flaky setup = `minor`.

### uj-02 Steps complete
- **How:** Execute steps in order, waiting for visible state (not fixed sleeps). After each step compare with the expected UI change; note unexpected dialogs, toasts, spinners longer than ~5 s. Each journey includes at least one rejected or invalid step (invalid value, duplicate name, cancelled dialog); afterwards check that the UI shows a clear message and the previous valid state is intact.
- **Expected:** Each step succeeds on the first attempt without error messages, blocking dialogs, or workarounds.
- **Stop:** At the first blocking failure; capture screenshot, console log, and the state, then do not continue dependent steps. Independent steps may continue.
- **Severity:** Journey cannot be completed = `critical` if no workaround, `major` with workaround; recoverable glitch = `minor`.

### uj-03 Post-conditions
- **How:** Check each assertion against the actual UI value and, if possible, the store (not just the success toast): counts, names, status, amounts, dates, created files. With a mock backend use an export view (generated DDL/JSON, file preview) as store proxy and say so in the note.
- **Expected:** Every post-condition holds exactly; do not weaken an assertion to pass.
- **Stop:** After all assertions; each failing assertion is its own finding with expected vs. actual.
- **Severity:** Wrong persisted business data = `critical`; wrong display only = `major`; cosmetic = `minor`.

### uj-04 Persistence
- **How:** After the final step navigate away and back, reload (web), then fully quit and restart the app, and open the created/changed items.
- **Expected:** Data identical after navigation, reload, and restart.
- **Stop:** One restart cycle.
- **Severity:** Data lost after restart = `critical`; stale view fixed by reload = `minor`.

### uj-05 Logs clean
- **How:** Capture console, IPC, and backend logs for the whole journey (agent: console listener or tauri-mcp log). Filter by error/warn.
- **Expected:** No unhandled exceptions, rejected promises, failed requests, or panics. Known harmless warnings are listed with their source.
- **Stop:** One pass; do not investigate beyond noting source and frequency.
- **Severity:** Unhandled exception = `major`; recurring error without visible effect = `minor`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Save the run, trace, and screenshots per step.
- Findings: scenario id, step number, expected vs. observed, evidence. Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
