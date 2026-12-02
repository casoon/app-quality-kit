---
title: Tutorial videos
description: Record a scenario in the browser, then build captions, documentation and publishing metadata from the real run.
order: 5
---

A tutorial must show what the app really does. AQK therefore builds video material only from
a **recorded** run of the scenario in which every check passed. Video and interaction trace
come straight from the Playwright run; nothing is synthesized. This applies to web UIs; the
desktop (Tauri) app has no recorder yet.

```sh
aqk scenario run create-record --automated --driver playwright --record
aqk video create create-record
node "$AQK_HOME/adapters/hyperframes/render-tutorial.mjs" .aqk/runs/<run-id>/video/create-record
```

## Recording

`--record` makes the Playwright adapter record the browser session (`recordVideo`, 1280x720)
and write an interaction trace while the steps run. Both are plain files; the check results
stay the same. Each step is held for 700 ms (`AQK_STEP_HOLD_MS`) so its result is visible.

Written to `.aqk/runs/<run-id>/recording/`:

| File | Content |
| --- | --- |
| `recording.webm` | the browser session |
| `interaction-trace.json` | per step: action, target, `start_ms`/`end_ms` since video start, outcome, screenshot path (for `screenshot` steps), element bounding box for markers |

Typed values are never written to the trace. A run without `--record`, a dry run, or a run
whose browser session did not start has no recording.

## The gate

`aqk video create <scenario>` uses the latest run and stops when

- the run belongs to another scenario or is not a scenario run,
- any check failed or is `not_checked`,
- a `critical` or `major` finding is open,
- the run has no recording (there is no fallback to made-up timings; the message names the
  `--record` command),
- the recorded trace does not match the scenario (other steps, a step that is not `passed`,
  timestamps not monotonic).

`--recording <file>` replaces the recorded video with your own file; the trace still comes
from the run.

## The bundle

Written to `.aqk/runs/<run-id>/video/<scenario>/`:

| File | Content |
| --- | --- |
| `interaction-trace.json` | the recorded steps with real timestamps, targets, captions, bounding boxes |
| `recording-raw.webm` | copy of the recorded video |
| `captions.vtt`, `captions.srt` | one caption per step, at the recorded times |
| `documentation.md` | the steps as a user guide |
| `youtube-title.txt`, `youtube-description.md`, `youtube-chapters.txt` | publishing metadata; chapters follow `video.chapters` when set, otherwise one per step |
| `video-object.json` | schema.org `VideoObject` |
| `tutorial.mp4`, `thumbnail.png` | FFmpeg transcode of the recording, when FFmpeg is installed |

Captions use the step's `caption`. Without one, the caption is a short sentence built from the
action and target, followed by the step's `expect.description`, for example
`Press Escape. The dialog closes.` Typed values never appear in a caption; only key names and
navigation paths do. No caption is shorter than 0.5 seconds.

## Composition with HyperFrames

`render-tutorial.mjs` builds a HyperFrames composition from the bundle (recording, step
captions, click markers at the recorded element positions) in `<bundle>/hyperframes/` and
renders it to `tutorial.mp4` with the HyperFrames CLI. Without the CLI it writes the
composition, prints `"status": "not_available"` and renders nothing. See
`adapters/hyperframes/README.md`.

Nothing is uploaded. Publishing stays a manual step behind `publishing.require_approval`.
