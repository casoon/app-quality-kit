---
title: Skills
description: The 20 aqk-* skills and what each one checks.
order: 3
---

Each skill lives in `skills/<name>/` with `SKILL.md`, `PROCEDURE.md` and `CHECKLIST.md`.

| Skill | Checks |
| --- | --- |
| `aqk-accessibility-audit` | Audit WCAG 2.2 AA compliance, semantics, contrast, and axe-core checks. |
| `aqk-app-discovery` | Discover and catalog application views, dialogs, navigation paths, and core workflows. |
| `aqk-app-quality-review` | Coordinate a comprehensive multi-layer quality review across skills; last step of a workflow with at least two review skills. |
| `aqk-cross-platform-testing` | Evaluate behavioral and visual consistency across macOS, Windows, and Linux, including a static platform review of source and build config (`xplat-06`) that works on a single host. |
| `aqk-data-integrity-testing` | Verify persisted data consistency across edits, reloads, restarts, and imports. |
| `aqk-documentation-generation` | Generate accurate user documentation from verified scenarios and traces. |
| `aqk-edge-case-testing` | Test boundary values, empty inputs, extreme lengths, and unusual sequences. |
| `aqk-error-handling-review` | Provoke controlled error conditions and evaluate clarity and recovery. |
| `aqk-exploratory-testing` | Independently probe the application for unexpected behavior and subtle defects. |
| `aqk-first-time-user-testing` | Operate the application without prior knowledge to surface onboarding friction. |
| `aqk-keyboard-navigation` | Verify complete application operability using only the keyboard. |
| `aqk-motion-rendering-audit` | Audit animation-heavy web pages and webview UIs (GSAP/ScrollTrigger, CSS scroll-driven animations, parallax, filters, Canvas/WebGL, zoomable canvas editors) for rendering bottlenecks, CPU/GPU overload, and reduced-motion failures. |
| `aqk-performance-review` | Assess startup time, interaction responsiveness, loading states, and resource use. |
| `aqk-regression-testing` | Re-run established scenarios and baselines to catch unintended regressions. |
| `aqk-release-validation` | Validate release readiness gates, security hygiene, and re-verification. |
| `aqk-tutorial-video` | Produce a polished tutorial video strictly from a passing user scenario. |
| `aqk-usability-review` | Evaluate application clarity, labels, user feedback, navigation ergonomics, and workflow efficiency. |
| `aqk-user-journey-testing` | Execute complete business user journeys end to end against scenarios. |
| `aqk-video-publishing` | Prepare captions, thumbnail, YouTube metadata, and schema.org VideoObject. |
| `aqk-visual-ui-audit` | Audit visual hierarchy, typography, spacing, alignment, theme consistency, and responsive layouts. |

## Motion and rendering audit

`aqk-motion-rendering-audit` is for web pages and webview UIs (Tauri/Electron); `na` for native
apps. It runs on desktop, on a throttled mobile viewport (desktop apps: the smallest
`review.window_sizes` entry with CPU throttling) and with `prefers-reduced-motion: reduce`, and
judges the worst of three measurements. On canvas or editor apps, wheel zoom, pan and dragging take
the place of scrolling and are measured directly. Short alias for `aqk review`: `motion`. Thresholds and sources are in
`skills/aqk-motion-rendering-audit/references/thresholds.md`.

| Check | Item |
| --- | --- |
| `mot-01` | With reduced motion, CSS animations, transitions and smooth scrolling stop or are simplified. |
| `mot-02` | With reduced motion, JS-driven motion (GSAP, ScrollTrigger, Canvas/WebGL, video, programmatic smooth scroll and viewport animations) is disabled or simplified. |
| `mot-03` | With reduced motion, no content stays stuck at `opacity: 0`, `visibility: hidden` or off-screen. |
| `mot-04` | Animations use compositor-friendly properties (`transform`, `opacity`, `clip-path`). |
| `mot-05` | `will-change` and layer promotion are used sparingly. |
| `mot-06` | Large `backdrop-filter` or blur is not applied over scrolling or animated areas. |
| `mot-07` | Scrolling (on canvas apps: zoom, pan, drag) produces no long animation frames (> 50 ms) and no sustained dropped frames, also at data extremes. |
| `mot-08` | Scroll, wheel and touch listeners are passive; sticky or pinned sections cause no layout shift. |
| `mot-09` | Idle and offscreen pages stop animation loops and pause autoplay media when hidden. |
| `mot-10` | Heavy offscreen sections are skipped by rendering via `content-visibility: auto` or `contain`. |
| `mot-11` | Repeated scroll cycles on a throttled CPU and mobile viewport keep frames and JS heap stable. |
| `mot-12` | Newer features (`animation-timeline`, `@container`, `:has()`, View Transitions) have `@supports` fallbacks. |

The Playwright adapter measures part of this and the scenario templates map their assertions to
these IDs with `checks:` (see [Motion and rendering](../../guides/automated-runs/#motion-and-rendering)):
`mot-01` to `mot-03` by `reduced_motion_safe` and `idle_budget` (`mot-09`), `mot-04` to `mot-06` by
`css_compositor_audit`, `mot-07` and `mot-11` by `rendering_budget`. Listener, `content-visibility`,
JS-library and `@supports` checks stay manual.
