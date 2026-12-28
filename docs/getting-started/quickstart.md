---
title: Quickstart
description: Initialize a project, run a first manual review, read the report and check the release gate.
order: 2
---

Run these in the root of the app you want to review.

## 1. Initialize

```sh
aqk init
```

This creates `.aqk/` with `project.yaml`, a sample scenario `scenarios/smoke-check.yaml`, folders
for fixtures, baselines and tests, and a `.gitignore` that keeps `runs/` out of Git. Adjust
`project.yaml` – at least `application.start`, `review.language` and, for a web app, `application.url`: without
it automated runs are `not_checked`. See
[Project config](../../reference/project-config/).

Without flags, `init` detects the package manager from the lockfile (`pnpm-lock.yaml`, `yarn.lock`,
`bun.lock`/`bun.lockb`, `package-lock.json`, else npm), the framework (`tauri` when `src-tauri/` or a
Tauri package exists, else `web`) and the start command from the `package.json` scripts (`dev:mock`,
then `tauri` for Tauri apps, then `dev`). It prints where each value came from; `--framework` and
`--start` override detection.

## 2. Check the environment

```sh
aqk doctor
```

Missing tools appear as `NOT CHECKED`. With a project config, `doctor` also checks that
`application.url` is set and accepts connections, and that the configured Playwright or
WebdriverIO adapter has its npm dependencies (including axe-core) installed. Drivers that live in
the agent session, such as `tauri-mcp`, cannot be verified and stay `NOT CHECKED`. An `ERROR` (for example a Tauri MCP bridge in the
production dependencies) makes the command fail.

## 3. Review

```sh
aqk review usability --manual
```

The CLI walks through the checklist of `aqk-usability-review`. For each item you choose
*OK*, *Fail*, *N/A* or *Not Checked*; a failure asks for severity, observed behaviour, evidence
and a recommendation. The run is saved to `.aqk/runs/<run-id>/run.json`.

## 4. Report and gate

```sh
aqk report latest
aqk release check
```

`report latest` writes `report.md`, `report.html`, `report.json` and `report.sarif` next to the run.
`release check` prints the gate status and exits with 1 unless it is `READY`.

Next: [agent skills](../../guides/agent-skills/) to let Codex or Claude Code run the same checks.
