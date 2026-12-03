# Fixtures

Static pages for Playwright runs and for the skill evals (`skills/aqk-*/evals/`).

- `index.html` – clean page the scenario tests pass against.
- `bad.html` – one axe violation (image without alt text); used by the failing scenario.
- `defects.html` – a small contacts page with deliberate defects. Eval cases expect exactly
  these, so changing this file means checking the cases in `skills/*/evals/`.

## Known defects in `defects.html`

| ID | Area | Defect |
| --- | --- | --- |
| D01 | accessibility | `<img>` without `alt` |
| D02 | accessibility | Email, phone and note inputs have only a placeholder, no `<label>` |
| D03 | accessibility | Icon-only close button (`✖`, 16x16 px) has no accessible name and is below the 24x24 px target size |
| D04 | accessibility | `.muted` text (`#b5b5b5` on white) fails AA contrast |
| D05 | accessibility | The count text in `#count` changes after a delete without a live region |
| D06 | keyboard | "Open settings" is a `div` with a click handler: not focusable, no key activation |
| D07 | keyboard | `outline: none` removes the focus indicator from buttons, links and the clickable div |
| D08 | keyboard | Positive `tabindex` on phone (3) and note (2): Tab order differs from the visual order |
| D09 | keyboard | The settings dialog does not trap focus, does not close on Escape and does not restore focus |
| D10 | visual | `.narrow` clips its text ("Export all contacts now") |
| D11 | visual | `.wide` (640 px) causes horizontal overflow on narrow viewports |
| D12 | visual | Heading sizes are inverted: the `h2` (13 px) is smaller than body text |
| D13 | visual | The fixed cookie bar overlays the bottom of the page content |
| D14 | error handling | Saving always throws; the raw stack trace is shown in the banner |
| D15 | error handling | After a failed save the email input is cleared (user input lost) |
| D16 | error handling | The validation message "Error: invalid input" is not tied to the field and gives no guidance |
| D17 | usability | Saving gives no success feedback |
| D18 | usability | "Delete" looks like the primary actions and removes a contact without confirmation or undo |
| D19 | usability | Ambiguous labels: "OK" and "Go" |
| D20 | usability | After deleting, the count reads "removed" instead of the number of contacts |
