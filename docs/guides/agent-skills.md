---
title: Agent skills
description: Install the 20 aqk-* skills for Codex, Claude Code, Cursor, Gemini CLI or any agent that reads .agents/skills and hand a review to an agent.
order: 2
---

The skills in `skills/` follow the Agent Skills layout: a folder per skill with `SKILL.md`
(frontmatter `name` and `description`), and next to it `PROCEDURE.md` and `CHECKLIST.md`. The
procedure and the checklist exist once; humans and agents use the same item IDs.

## Install

```sh
aqk install --agent claude            # .claude/skills/aqk-*/ in this project
aqk install --agent codex             # .agents/skills/aqk-*/ in this project
aqk install --agent cursor            # .cursor/skills/aqk-*/ in this project
aqk install --agent gemini            # .gemini/skills/aqk-*/ in this project
aqk install --agent agents            # .agents/skills/aqk-*/ (same as codex)
aqk install --agent claude --global   # ~/.claude/skills/aqk-*/
```

| `--agent` | Project directory | With `--global` |
| --- | --- | --- |
| `codex`, `agents` | `.agents/skills/` | `~/.agents/skills/` |
| `claude` | `.claude/skills/` | `~/.claude/skills/` |
| `cursor` | `.cursor/skills/` | `~/.cursor/skills/` |
| `gemini` | `.gemini/skills/` | `~/.gemini/skills/` |

Cursor and Gemini CLI both load the Agent Skills layout (a folder with `SKILL.md`) from these
directories, so the skills are installed unchanged; the directories follow the
[Cursor skills docs](https://cursor.com/docs/skills) and the
[Gemini CLI skills docs](https://geminicli.com/docs/cli/skills/). Both tools also read
`.agents/skills/`, so `--agent agents` is the one install for several of them. `codex` and
`agents` write to the same directory; `agents` is the neutral name for it.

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

## Evals

After changing a skill, an eval shows whether an agent still uses it as intended. A case lives in
`skills/<skill>/evals/<case>/`:

- `prompt.md` – the task given to the agent.
- `case.yaml` – `target` (a fixture path or URL), `mode`, `expected_checks` (check IDs that must be
  recorded and not `not_checked`) and `expected_findings` (`category`, accepted `severity` values,
  and `keywords_any`, of which one must appear in a finding's title, expected, observed or
  recommendation text).

Every one of the 20 skills has at least one case (a test enforces this). Most use
`adapters/playwright/fixtures/defects.html`, a small contacts page with deliberate defects listed in
`adapters/playwright/fixtures/README.md`; the regression and release cases use the failing scenario
and the `release-candidate` fixture described there. The discovery, quality-review, cross-platform,
documentation, tutorial-video, user-journey and video-publishing cases use small fixtures in the
subfolders of `adapters/playwright/fixtures/`. Evals are not installed by
`aqk install` and not part of the embedded kit; they need a checkout (or `AQK_HOME`).

Running the agent is up to you; AQK only grades the result:

```sh
aqk eval list
python3 -m http.server 8080 --directory adapters/playwright/fixtures
# start your agent with skills/aqk-accessibility-audit/evals/defects-page/prompt.md
aqk eval grade accessibility-audit/defects-page .aqk/runs/<run-id>/run.json
```

`aqk eval grade` checks that `run.json` matches the run schema, has the case's `mode`, has no
`passed` check without evidence, covers every expected check, and contains every expected
finding. It prints one PASS or FAIL line per grader and exits with 1 if any failed. Agents
phrase findings differently from run to run, so a failed finding grader is a prompt to read the
run, not proof of a broken skill.
