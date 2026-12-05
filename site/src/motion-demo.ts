// Shared by the English and German start pages. Every value below comes from real runs of
// `aqk scenario run <id> --automated --driver playwright` against the fixture pages in
// adapters/playwright/fixtures/, served on 127.0.0.1:8765: `motion-check` on
// motion-defects.html, and fixtures/scenario-motion-jank.json on motion.html?mode=jank.
// The JSON blocks are excerpts of the evidence files: fields left out, values unchanged.

export const motionScenario = `id: motion-check
title: Motion check
objective: Scroll the page and audit reduced motion and compositor use.
category: web
steps:
  - action: navigate
    value: /motion-defects.html
  - action: scroll_sweep
    value: { step_px: 200, pause_ms: 100 }
assertions:
  - id: compositor
    type: css_compositor_audit
    checks: [mot-04, mot-05, mot-06]
  - id: reduced_motion
    type: reduced_motion_safe
    checks: [mot-01, mot-03]`;

export const motionRun = `$ aqk scenario run motion-check --automated --driver playwright
Automated run run-20261205-083334-ec08d1 (playwright)
  passed 2 · failed 2 · not_checked 0
  saved to .aqk/runs/run-20261205-083334-ec08d1/run.json`;

export const renderingEvidence = `{
  "outcome": "failed",
  "summary": {
    "loaf_count": 10,
    "worst_loaf_ms": 348.3,
    "total_blocking_ms": 2804.5,
    "cls": 0.5659
  },
  "worst_frames": [{
    "duration_ms": 348.3,
    "blocking_ms": 282.1,
    "scripts": [{
      "source_url": "http://127.0.0.1:8765/motion.js",
      "function": "onScrollJank",
      "invoker": "DOMWindow.onscroll",
      "duration_ms": 329.7,
      "forced_style_and_layout_ms": 29.2
    }]
  }]
}`;

export const compositorEvidence = `{
  "outcome": "failed",
  "budgets": [
    { "name": "max_layout_animations",
      "limit": 0, "actual": 2 },
    { "name": "max_will_change",
      "limit": 10, "actual": 17 },
    { "name": "max_backdrop_filter_area_ratio",
      "limit": 0.25, "actual": 0.57 }
  ],
  "layout_animations": [
    { "label": "div.slider",
      "properties": ["left", "margin-left", "top", "width"] },
    { "label": "div.panel",
      "properties": ["box-shadow", "height"] }
  ],
  "backdrop_filter": { "surfaces": [
    { "label": "div.glass", "value": "blur(24px)",
      "position": "sticky", "area_ratio": 0.57 }
  ] }
}`;

export const reducedMotionEvidence = `{
  "outcome": "failed",
  "budgets": [
    { "name": "max_infinite_animations",
      "limit": 0, "actual": 1 },
    { "name": "max_hidden_elements",
      "limit": 0, "actual": 2 },
    { "name": "max_raf_per_second",
      "limit": 2, "actual": 59.98 }
  ],
  "hidden_elements": [
    { "selector": "body > section:nth-of-type(1) > p",
      "reason": "opacity", "opacity": 0 },
    { "selector": "body > section:nth-of-type(2) > p",
      "reason": "opacity", "opacity": 0 }
  ],
  "infinite_animations": [
    { "name": "slide", "label": "div.slider",
      "controlled": false }
  ]
}`;
