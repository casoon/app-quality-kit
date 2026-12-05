---
title: Manual reviews
description: Run a skill's checklist as a guided review in the terminal, without any AI.
order: 1
---

Every skill has a `CHECKLIST.md`. `aqk review` turns it into a guided review:

```sh
aqk review usability --manual
aqk review a11y
aqk review aqk-keyboard-navigation
```

The skill can be named in full, by its short name (`usability-review`), by a prefix, or by an
alias: `usability`, `discovery`, `visual`, `accessibility`, `a11y`, `keyboard`, `edge-case`,
`cross-platform`, `performance`, `motion`, `regression`, `release`, `video`, `docs`, `publishing`.

## Outcomes

| Choice | Recorded as | Counts toward pass rate |
| --- | --- | --- |
| OK | `passed` | yes |
| Fail | `failed` plus a finding | yes |
| N/A | `na` | no |
| Not Checked | `not_checked` | no |

A failed item asks for a severity (`critical`, `major`, `minor`, `improvement`, shown as P0–P3),
the observed behaviour, an optional evidence path and a recommendation. Findings get IDs
`AQK-0001`, `AQK-0002`, … and start with status `open`.

## Without the CLI

Every skill keeps its checklist once, in `skills/<skill>/CHECKLIST.md`, and every item ID is
unique across the kit. `checklists/` adds three checklists without a skill of their own –
desktop, functional and security – for use on paper or in an issue; they do not produce a run.

## Interactive menu

`aqk` without arguments opens a menu with the most common reviews, the video bundle, the release
gate, the full-review workflow and the list of previous runs.
