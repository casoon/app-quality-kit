# aqk-keyboard-navigation Procedure

## Prerequisites

- Demo fixtures; for each core view, one state with data and one empty.
- Manual mode: unplug/ignore the mouse; use `Tab`, `Shift+Tab`, `Enter`, `Space`, arrows, `Escape`. Agent mode: `playwright` `page.keyboard.press` plus `document.activeElement` queries after each press; `tauri-mcp` the same via key events. Screenshot every focus step that is questionable.
- On macOS enable full keyboard access (System Settings > Keyboard) or Safari/WebKit skips controls.
- Overlap: if the workflow also contains `aqk-accessibility-audit` or `aqk-visual-ui-audit`, record a defect once and reference that finding id in the note of the other check instead of filing it again.

## Checks

### kbd-01 Reachability
- **How:** From the top of each view, press `Tab` repeatedly until focus cycles back; list each stop (role + accessible name). Compare with the list of interactive elements from the DOM/accessibility tree (buttons, links, inputs, menus, tabs, rows with actions, close buttons).
- **Expected:** Every interactive control is reached and operable; composite widgets (tabs, menus, grids, radio groups) use one tab stop plus arrow keys; non-interactive elements are skipped.
- **Stop:** After a full cycle per view; limit to 100 presses to detect loops.
- **Severity:** Core action unreachable = `critical` (unavailable to keyboard users); secondary control unreachable = `major`.

### kbd-02 Focus visibility
- **How:** While tabbing screenshot each stop (agent: zoom). Check on light and dark themes and on colored backgrounds. SVG elements (nodes, edges, handles): compare computed `stroke`, `stroke-width`, and `filter` focused vs. unfocused; a matching `:focus-visible` rule in the stylesheet is not evidence.
- **Expected:** A clear indicator on every focused element, contrast at least 3:1 against adjacent colors, not clipped by overflow, not removed via `outline: none` without replacement.
- **Stop:** All stops of the primary view, then one sample per other view.
- **Severity:** No visible focus on a core control = `major`; weak contrast or clipped = `minor`.

### kbd-03 Order and traps
- **How:** Compare tab order with the visual reading order; check `Shift+Tab` mirrors it; look for positive `tabindex`, focus jumping across the page, and hidden elements receiving focus. Try to leave every widget (editor, map, canvas, embedded frame, date picker) with keyboard only.
- **Expected:** Logical left-to-right/top-to-bottom order, no jumps; no keyboard trap; every widget can be exited (document the exit key if non-standard, e.g. `Escape`).
- **Stop:** One pass forward and one backward per view.
- **Severity:** Keyboard trap = `critical`; illogical order on core flow = `major`; minor jump = `minor`.

### kbd-04 Dialogs
- **How:** Open each dialog/drawer/menu with the keyboard. Tab through; press `Escape`; reopen.
- **Expected:** Focus moves into the dialog on open, is trapped inside (modal) and wraps, `Escape` closes it (unless unsaved-change confirmation), and focus returns to the trigger. Background content is not reachable while modal; a native `<dialog>` opened with `showModal()` may pass focus through the browser chrome/`body` between last and first element as long as no background element is reachable. After submit/confirm (not only `Escape`) focus lands on the result or a logical neighbour, never on `<body>`.
- **Stop:** Every dialog type once.
- **Severity:** Focus escapes behind modal or no close by keyboard = `major`; focus not restored = `minor` (`major` when it resets to page top).

### kbd-05 Shortcuts and activation
- **How:** Activate buttons with `Enter` and `Space`, links with `Enter`, checkboxes with `Space`; test every documented shortcut; check for conflicts with browser/OS/screen-reader keys and single-key shortcuts that fire while typing in inputs.
- **Expected:** Standard activation keys work; shortcuts are documented, do not fire inside text fields, and have a visible discoverable list or menu hint.
- **Stop:** Every documented shortcut once, plus one input-field typing check.
- **Severity:** Activation fails by keyboard = `major`; undocumented or conflicting shortcut = `minor`.

## Canvas, graph, and custom widgets

For canvases (nodes/edges, maps, drawing areas): verify nodes can be focused (roving `tabindex`/arrow keys), selected, moved, connected, deleted, and that the selected item is exposed as text. Keyboard moves and edits must persist like pointer ones: after the keyboard action trigger a re-render (select another element, open a dialog, reload) and check the result is still there. Missing or non-persisting keyboard alternative for a core canvas action = `major`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Findings: view, key sequence, expected vs. observed focus target, screenshot.
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
