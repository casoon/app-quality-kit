# Checklists

Each skill keeps its checklist once, in `skills/<skill>/CHECKLIST.md`; `aqk review <skill> --manual`
runs it. This folder holds only the checklists that have no skill of their own:

| Checklist | IDs |
| --- | --- |
| [desktop.md](desktop.md) – window, menus, dialogs, scaling, shutdown | `desk-*` |
| [functional.md](functional.md) – journeys, CRUD, search, forms, persistence, import/export | `func-*` |
| [security.md](security.md) – test data, bridges, secrets, permissions, approvals | `sec-*` |

Checklists of the skills, for example:

- Usability: [aqk-usability-review](../skills/aqk-usability-review/CHECKLIST.md) (`usab-*`)
- Visual: [aqk-visual-ui-audit](../skills/aqk-visual-ui-audit/CHECKLIST.md) (`vis-*`)
- Accessibility: [aqk-accessibility-audit](../skills/aqk-accessibility-audit/CHECKLIST.md) (`a11y-*`) and
  [aqk-keyboard-navigation](../skills/aqk-keyboard-navigation/CHECKLIST.md) (`kbd-*`)
- Motion and rendering: [aqk-motion-rendering-audit](../skills/aqk-motion-rendering-audit/CHECKLIST.md) (`mot-*`)
- Release: [aqk-release-validation](../skills/aqk-release-validation/CHECKLIST.md) (`rel-*`)

An item whose ID is followed by `` `real-backend` `` (for example `` - [ ] `data-01` `real-backend` … ``)
cannot be proven against a mock backend: with `testing.backend: mock`, workflow runs start it as
`not_checked` with that reason.

Every checklist item ID is unique across the kit, so a check ID in a run means the same thing
everywhere.
