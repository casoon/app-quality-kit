# aqk-keyboard-navigation Procedure

## Objective

Disconnect pointer usage and traverse every view, form, table, and modal with keyboard controls.

## Execution Steps

1. Verify `kbd-01`: Every interactive control is reachable via Tab and Shift+Tab
2. Verify `kbd-02`: Focus indicator is clearly visible on every focused element
3. Verify `kbd-03`: Tab order matches visual layout without unexpected jumps or traps
4. Verify `kbd-04`: Dialogs trap focus while open, close on Escape, and restore trigger focus
5. Verify `kbd-05`: Primary shortcuts and Enter/Space activation work predictably

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
