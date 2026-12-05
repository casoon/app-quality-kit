---
title: Workflows
description: The eleven workflow profiles that combine skills, scenarios and reports.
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
| `web-experience-review` | hybrid | Review an animation-heavy website across desktop, mobile and reduced-motion passes for visual quality, accessibility, performance and motion rendering. |
| `visual-review` | hybrid | Evaluate UI polish, typography, spacing, themes, and responsive window sizes. |

## Web experience review

`aqk workflow run web-experience-review` is for interactive, animation-heavy websites. Its steps
(default mode `hybrid`, release gate blocks on `critical` and `major`, all checks required):

1. skills `aqk-visual-ui-audit`, `aqk-accessibility-audit`, `aqk-performance-review` and
   `aqk-motion-rendering-audit`, covering desktop, throttled mobile and reduced-motion passes;
2. scenarios `scroll-and-motion`, `mobile-throttled-scroll` and `reduced-motion-and-idle`
   (see [bundled scenarios](../../guides/scenarios/#bundled-scenarios));
3. a report and the release gate.

The scenarios assume `application.url` points at the page under test.
