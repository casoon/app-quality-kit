# aqk-first-time-user-testing Procedure

## Prerequisites

- Fresh profile/empty data directory; no docs, README, or prior knowledge. Do not read the code or `.aqk/scenarios/` before the session.
- Manual mode: a person (or you) acts as the newcomer and thinks aloud in notes. Agent mode: use only the visible UI (screenshots/accessibility tree via `playwright` or `tauri-mcp`), not the source; log every point of hesitation.
- Pick the primary task from the product's one-line description (e.g. "create and share a first project").

## Method

Timebox 20-30 minutes. At each screen write down: what you think this is, what you expect to happen next, and what actually happened. Record every hesitation, wrong click, and moment you would have searched for help.

## Checks

### ftu-01 Purpose and next action
- **How:** Look at the first screen for 10 seconds, then write one sentence on what the app is for and what to do next.
- **Expected:** Purpose is stated or inferable, and one primary action is visually dominant.
- **Stop:** After the first screen and one follow-up (welcome/onboarding) if present.
- **Severity:** No idea what to do = `major`; unclear but discoverable = `minor`.

### ftu-02 Empty states
- **How:** Visit every main view with zero data.
- **Expected:** Each explains what belongs here and offers the action to create the first item; no blank tables or bare "No data".
- **Stop:** All main views once.
- **Severity:** Dead-end empty view on the primary path = `major`; bare "No data" on secondary views = `minor`.

### ftu-03 Terminology
- **How:** List every label, button, status, and message you do not understand without context (abbreviations, internal names, technical terms). Check whether a tooltip or help text explains it.
- **Expected:** Terms are plain, consistent (the same thing has the same name), or explained on the spot.
- **Stop:** End of the session; collect, do not interrupt the flow.
- **Severity:** Unexplained term on the primary path = `major`; elsewhere = `minor`.

### ftu-04 Task without documentation
- **How:** Try to complete the primary task with no help. If stuck for 2 minutes or after 3 wrong attempts, note the blocker and then use the minimal hint, recording it as "help needed".
- **Expected:** Task completes unaided in a reasonable time (first-time target: under 5 minutes for a basic task).
- **Stop:** On completion, or after two hints for the same step.
- **Severity:** Task impossible without help = `major` (`critical` if it blocks core value entirely); completed with detours = `minor`.

### ftu-05 Mistakes and recovery
- **How:** Deliberately click the wrong item, enter invalid input, delete something, close a dialog by accident, then try to go back.
- **Expected:** Undo/back/cancel is obvious; destructive steps ask for confirmation or are undoable; messages say how to continue.
- **Stop:** One mistake per type.
- **Severity:** Irreversible loss without warning = `critical`; no obvious way back = `major`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Findings: screen, what you expected, what you saw, number of attempts, evidence.
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3). Same-cause confusion points are one finding.
