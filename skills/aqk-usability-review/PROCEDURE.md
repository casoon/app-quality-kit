# Usability Review Procedure

## Prerequisites

- Application starts in a test/development environment with demo fixtures (`allow_production_data: false`).
- Window sizes and themes from `.aqk/project.yaml` are known.

## Execution Steps

1. **First Impression & Navigation**
   - Open the application home screen and inspect the primary navigation structure.
   - Verify that top-level labels clearly describe what each section does without internal jargon.
2. **Action Hierarchy & State Visibility**
   - On each core screen and dialog, distinguish primary actions (e.g., Save, Submit) from secondary or destructive actions (e.g., Cancel, Delete).
   - Confirm active navigation items, loading indicators, disabled controls, and selection states are visually unmistakable.
3. **Feedback & Error Prevention**
   - Perform create, edit, and delete flows. Verify clear success confirmation after saving.
   - Trigger validation errors and verify messages explain *what* went wrong and *how* to fix it.
   - Edit a form and attempt to navigate away or close the dialog; verify unsaved changes are not silently lost.
4. **Efficiency & Responsiveness**
   - Count clicks and tab stops for the main user workflow; flag redundant modal confirmations or deep nesting.
   - Resize the window to the smallest configured target (e.g., `1024x768`) and confirm no controls are clipped or unreachable.
   - Traverse the view using only the keyboard (`Tab`, `Shift+Tab`, `Enter`, `Escape`).

## Recording Results

- Mark every checklist item `passed`, `failed`, `not_checked`, or `na`.
- Document every `failed` item as an `AQK-XXXX` finding with expected vs. observed behavior, reproducibility, evidence, and a concrete recommendation.
