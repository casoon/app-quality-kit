# Usability Review Procedure

## Prerequisites

- Application starts in a test/development environment with demo fixtures (`allow_production_data: false`).
- Window sizes and themes from `.aqk/project.yaml` are known.
- Manual mode: use the app and note every hesitation. Agent mode: `playwright`/`tauri-mcp` for screenshots, accessibility tree, and key events.

## Execution Steps

1. **First Impression & Navigation** (`usab-01`, `usab-02`)
   - Open the application home screen and inspect the primary navigation structure.
   - Verify that top-level labels clearly describe what each section does without internal jargon.
   - Check that same-meaning actions use the same wording everywhere (Delete vs. Remove) and buttons start with a verb.
   - Severity: primary path unrecognizable = `major`; ambiguous label = `minor`.
2. **Action Hierarchy & State Visibility** (`usab-03`, `usab-04`)
   - On each core screen and dialog, distinguish primary actions (e.g., Save, Submit) from secondary or destructive actions (e.g., Cancel, Delete).
   - Confirm active navigation items, loading indicators, disabled controls, and selection states are visually unmistakable.
   - After a rejected or cancelled action, compare the displayed state (counters, dirty/error markers, form values) with the persisted state (reload, reopen, or export view); they must match.
   - Oracle: one visually dominant primary action per screen; destructive actions are styled differently and not adjacent to the primary one without separation; destructive actions of the same weight behave alike (all confirm or all offer undo).
   - Severity: destructive action looks like the primary = `major`; display differs from persisted state after reject/cancel = `major`; inconsistent confirm/undo across same-weight destructive actions or weak state indicator = `minor`.
3. **Feedback & Error Prevention** (`usab-05`, `usab-06`, `usab-07`)
   - Perform create, edit, and delete flows. Verify clear success confirmation after saving; it must be visible on screen, an `aria-live` region alone does not count.
   - Trigger validation errors (empty required field, malformed email, out-of-range number) and verify messages explain *what* went wrong and *how* to fix it.
   - Edit a form, then trigger each exit: Escape/close, switching the selection to another item, navigating to another view/panel, reload/window close. Verify unsaved changes are not silently lost (prompt, keep, or autosave).
   - Severity: loss of persisted data = `critical`; loss of unsaved form input without prompt = `major`; no feedback after save = `minor` (`major` if users resubmit); unhelpful error text = `minor`.
4. **Efficiency & Responsiveness** (`usab-08`, `usab-09`, `usab-10`)
   - Count clicks and tab stops for the main user workflow; flag redundant modal confirmations, dead ends (screens without a way forward or back), or deep nesting. Oracle: frequent tasks take no more than about 3-4 steps.
   - Resize the window to the smallest configured target (e.g., `1024x768`) and confirm no controls are clipped or unreachable.
   - Traverse the view using only the keyboard (`Tab`, `Shift+Tab`, `Enter`, `Escape`); from every panel, dialog, and edit state there is a keyboard path back to the previous level with focus returned to a sensible place. For detail see `aqk-keyboard-navigation`.
   - Severity: core workflow blocked (dead end, unreachable control) = `major`; extra clicks = `minor`; shortcut suggestions = `improvement`.

## Stop Criteria

- Each core workflow once; each screen once per size. Do not repeat the same defect pattern, group it in one finding.

## Recording Results

- Mark every checklist item `passed`, `failed`, `not_checked`, or `na`.
- Document every `failed` item as an `AQK-XXXX` finding with expected vs. observed behavior, reproducibility, evidence, severity (`critical`/P0, `major`/P1, `minor`/P2, `improvement`/P3), and a concrete recommendation.
