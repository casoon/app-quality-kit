---
title: CLI
description: Every aqk command with its options.
order: 1
---

`aqk` without a command opens the interactive menu. All commands work in the current directory
(the project) and read the kit from `AQK_HOME`.

| Command | Purpose |
| --- | --- |
| `aqk init [--name N] [--framework F] [--start CMD]` | create `.aqk/` with `project.yaml` and a sample scenario (defaults: directory name, `tauri`, `npm run tauri dev`) |
| `aqk doctor` | check tools, project config and the Tauri MCP guard; fails on errors |
| `aqk install --agent codex\|claude [--global]` | copy the `aqk-*` skills into the project or home directory |
| `aqk skills list` | list skills with their descriptions |
| `aqk review <skill> [--manual\|--agent]` | guided checklist (default) or the hand-over for an agent |
| `aqk scenario run <id> [--guided\|--automated] [--driver webdriverio\|playwright] [--dry-run]` | guided (default) or automated run; Playwright executes live, `--dry-run` records everything as `not_checked` |
| `aqk workflow list` | list workflow profiles |
| `aqk workflow run <id>` | show the steps of a workflow and how to run each |
| `aqk video create <scenario> [--recording FILE]` | build the tutorial bundle from the latest passing run |
| `aqk report latest [--format md\|html\|json\|all] [--compare]` | write reports for the latest run |
| `aqk release check [--require-all-checked]` | evaluate the release gate; exit 1 unless `READY` |
| `aqk issues export --repo OWNER/NAME --approve` | create GitHub Issues for confirmed findings |

## Environment

| Variable | Meaning |
| --- | --- |
| `AQK_HOME` | path to the kit (a checkout of this repository) |

## Help output

```text
App Quality Kit (AQK) — reusable, agent-assisted application quality assurance.

Usage: aqk [COMMAND]

Commands:
  init      Initialize .aqk/ in the current project
  doctor    Check required tools, environment safety, and Tauri MCP production guards
  install   Install AQK skills into .agents/skills/ (codex) or .claude/skills/ (claude)
  skills    Manage and inspect AQK skills
  review    Run a skill review (manual checklist or agent-assisted)
  scenario  Run a scenario in guided or automated (preview) mode
  workflow  List or run YAML workflow profiles
  video     Generate tutorial video artifacts from a verified passing scenario run
  report    Render quality reports and compare runs
  release   Evaluate release readiness gate from the latest run
  issues    Export confirmed findings to GitHub Issues (approval required)
  help      Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```
