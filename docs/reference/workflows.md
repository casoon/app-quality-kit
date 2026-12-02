---
title: Workflows
description: The ten workflow profiles that combine skills, scenarios and reports.
order: 4
---

A workflow is a YAML profile in `workflows/` (or `.aqk/workflows/` in your project) that lists
steps of kind `skill`, `scenario`, `automated_suite`, `video`, `report` or `release_gate`, each with a mode (`manual`, `guided`, `agent`, `automated`, `hybrid`). `aqk workflow run <id>` shows the
steps and creates a run for the workflow (see [Recording runs](../../guides/recording-runs/)); you run each step with `aqk review` or `aqk scenario run`.

| Workflow | Default mode | Purpose |
| --- | --- | --- |
| `accessibility-review` | hybrid | Dedicated WCAG accessibility and keyboard navigation evaluation. |
| `cross-platform` | hybrid | Compare behavior, shortcuts, window chrome, and rendering across macOS, Windows, and Linux. |
| `feature-review` | hybrid | Focused quality evaluation of a single newly implemented feature. |
| `first-use` | manual | Evaluate onboarding and discoverability from the perspective of a new user without prior knowledge. |
| `full-review` | hybrid | Comprehensive quality review across functional, visual, accessibility, and data integrity layers. |
| `quick-review` | hybrid | Fast sanity check after a focused change. |
| `regression` | automated | Deterministic re-execution of known scenarios and visual baselines. |
| `release-review` | hybrid | Pre-release validation combining regression, data integrity, and release gate checks. |
| `tutorial-production` | guided | Verify a user scenario, record an interaction trace, produce a tutorial video, documentation, and publishing metadata. |
| `visual-review` | hybrid | Evaluate UI polish, typography, spacing, themes, and responsive window sizes. |
