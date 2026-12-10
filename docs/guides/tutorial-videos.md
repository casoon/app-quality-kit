---
title: Tutorial videos
description: Record a scenario in the browser, then build captions, documentation and publishing metadata from the real run.
order: 5
---

A tutorial must show what the app really does. AQK therefore builds video material only from
a **recorded** run of the scenario in which every check passed. Video and interaction trace
come straight from the recorded run; nothing is synthesized. Web UIs are recorded with
Playwright, desktop (Tauri) apps with WebdriverIO screenshots encoded by FFmpeg.

```sh
aqk scenario run create-record --automated --driver playwright --record
aqk video create create-record
node <hyperframes adapter>/render-tutorial.mjs .aqk/runs/<run-id>/video/create-record
```

`aqk video create` prints the render command with the full path of the HyperFrames adapter, which
is embedded in `aqk` like the Playwright and WebdriverIO adapters.

## Recording

`--record` makes the Playwright adapter record the browser session (`recordVideo`, 1280x720)
and write an interaction trace while the steps run. Both are plain files; the check results
stay the same. Each step is held for 700 ms (`AQK_STEP_HOLD_MS`) so its result is visible.

Written to `.aqk/runs/<run-id>/recording/`:

| File | Content |
| --- | --- |
| `recording.webm` | the browser session |
| `interaction-trace.json` | per step: action, target, `start_ms`/`end_ms` since video start, outcome, screenshot path (for `screenshot` steps), element bounding box for markers |

### Desktop (Tauri) apps

```sh
aqk scenario run create-record --automated --driver webdriverio --record
```

The WebdriverIO adapter builds `recording.mp4` from WebDriver screenshots of the app's web
content (encoded with FFmpeg) and writes the same `interaction-trace.json` format. Only the app is
in the video, never other windows on the screen; there is no title bar and no mouse pointer.
Prerequisite: FFmpeg on `PATH` (see
[Automated runs](../automated-runs/#recording-a-desktop-run---record)). Without it the run is
unaffected, a warning notes that recording was skipped, and `aqk video create` has nothing to build
from.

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
| `tutorial.mp4`, `thumbnail.png` | FFmpeg render of the recording (see [Effects](#effects)), when FFmpeg is installed |
| `tutorial.srt`, `tutorial.vtt` | captions retimed for the sped-up `tutorial.mp4`; only written when idle segments were sped up |

Captions use the step's `caption`. Without one, the caption is a short sentence built from the
action and target, followed by the step's `expect.description`, for example
`Press Escape. The dialog closes.` Typed values never appear in a caption; only key names and
navigation paths do. No caption is shorter than 0.5 seconds.

## Effects

With FFmpeg, `tutorial.mp4` is rendered from the recording and the interaction trace. All
effects are optional and set in `.aqk/project.yaml`:

```yaml
video:
  effects:
    idle_speedup: 4        # playback factor for idle segments; 1 = off
    idle_threshold_ms: 1500 # gaps longer than this count as idle
    click_highlight: true  # marker at the recorded position of click steps
    zoom: false            # briefly zoom in on the target of click steps
    zoom_factor: 1.6
    soft_subtitles: true   # mux the captions as a switchable subtitle track
```

- **Idle speed-up:** gaps between steps and the long part of `wait`/`navigate` steps (network
  waits) play at `idle_speedup`; each step plays at normal speed, with a short lead-in and
  lead-out around every sped-up part. Captions of `tutorial.mp4` follow the new timeline
  (`tutorial.srt`, `tutorial.vtt`); `captions.srt` and `captions.vtt` keep matching the raw
  recording and `interaction-trace.json`.
- **Click highlight:** an expanding orange square at the centre of the recorded element box,
  for `click`, `double_click` and `right_click` steps.
- **Zoom:** a 1.5 second hard-cut zoom (crop and scale) around the same click target.
  Fields and typed text are never zoomed or marked.
- **Soft subtitles:** the captions are muxed into `tutorial.mp4` as a `mov_text` track (`webvtt`
  for WebM), in addition to the SRT and VTT files. They require `video.captions: true`.

Overlays are geometry only: no caption, typed value or redacted text is drawn into the picture.
The effects run only for bundles that passed the gate above. If rendering with effects fails,
AQK falls back to a plain transcode and says so.

## Composition with HyperFrames

`render-tutorial.mjs` builds a HyperFrames composition from the bundle (recording, step
captions, click markers at the recorded element positions) in `<bundle>/hyperframes/` and
renders it to `tutorial.mp4` with the HyperFrames CLI (`hyperframes check --json`, then
`hyperframes render --quality delivery`). It validates the interaction trace first and exits
non-zero unless a video was rendered:

| `status` | Exit | Meaning |
| --- | --- | --- |
| `rendered` | 0 | `tutorial.mp4` written; a previous FFmpeg transcode is kept as `tutorial-plain.mp4` |
| `not_available` | 2 | no working HyperFrames CLI; composition written, nothing rendered |
| `check_failed`, `render_failed` | 1 | the CLI reported errors or produced no video |

Invalid input (missing trace or recorded video, malformed trace) exits `1` with a message.

Setup, once: `npm install` in the HyperFrames adapter directory that `aqk doctor` names
(`hyperframes-adapter`; in a checkout `adapters/hyperframes`) installs the pinned HyperFrames CLI
(0.10.15) into that directory only. The script uses `AQK_HYPERFRAMES_CMD` if set, else
`hyperframes` on `PATH`, else that local copy. AQK itself never installs it. Prerequisites:
Node.js 22.19+, FFmpeg, and network access (the composition loads a pinned GSAP from jsDelivr;
the CLI fetches its Chrome on first use).

**Verification status:** verified end to end with HyperFrames 0.10.15 on macOS (arm64): a
recorded Playwright run of a three-step scenario passed `hyperframes check` without findings and
rendered to a 1280x720 H.264 `tutorial.mp4` with captions and click markers; a recorded
WebdriverIO run of the Tauri fixture (four steps including `restart_app`) rendered to an 800x600
`tutorial.mp4` with the click marker on the clicked button. The WebdriverIO recording itself
(video and element boxes) is also checked on Linux and Windows by the Tauri live workflow; rendering
with HyperFrames there, other versions and larger recordings are not verified; preview the result in the HyperFrames preview
before use. Details: `adapters/hyperframes/README.md`.

Nothing is uploaded. Publishing stays a manual step behind `publishing.require_approval`.
