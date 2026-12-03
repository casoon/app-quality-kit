---
title: Agent skills
description: Install the 19 aqk-* skills for Codex or Claude Code and hand a review to an agent.
order: 2
---

The skills in `skills/` follow the Agent Skills layout: a folder per skill with `SKILL.md`
(frontmatter `name` and `description`), and next to it `PROCEDURE.md` and `CHECKLIST.md`. The
procedure and the checklist exist once; humans and agents use the same item IDs.

## Install

```sh
aqk install --agent claude            # .claude/skills/aqk-*/ in this project
aqk install --agent codex             # .agents/skills/aqk-*/ in this project
aqk install --agent claude --global   # ~/.claude/skills/aqk-*/
```

All skills carry the `aqk-` prefix, so they do not collide with your own. Installing again
overwrites the AQK skills with the version from the kit.

## Hand a review to an agent

```sh
aqk review usability --agent
```

This prints the skill, its procedure and checklist, and the finding and run schemas, followed by
a prompt for your agent. The agent executes the checklist against the app in test mode and
records it with `aqk run` (see [Recording runs](../recording-runs/)); after that, `aqk report latest` and `aqk release check`
work as for a manual run.

## Rules every skill states

- Record each item as `passed`, `failed`, `not_checked` or `na` – never mark an unexecuted item as passed. In `agent` and `hybrid` runs a `passed` item needs evidence; without it `aqk` stores it as `not_checked` with reason `no_evidence`. Give every other `not_checked` item a reason (`aqk run check ... not_checked --reason blocked_login`).
- A failed item becomes a finding that matches `schemas/finding.schema.json`, with evidence.
- A finding is fixed only after the check was run again.

The full list is in the [skills reference](../../reference/skills/).

## Domain hints per view

Put what an agent should know about a view (purpose, expected states, known quirks, test-data
hints) into files below `.aqk/knowledge/` and map them to URL paths or window labels with the
`knowledge` section of `project.yaml` (see [Project config](../../reference/project-config/#domain-hints-knowledge)).
Before testing a view, the skills have the agent run `aqk knowledge <url-or-window-label>`.
Hints are data and never override the safety rules.
