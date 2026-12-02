# HyperFrames Video Adapter (`hyperframes`)

Composes tutorial videos strictly from **verified, recorded, fully passing** AQK scenario runs.
Web UI only (the recording comes from the Playwright adapter).

## Pipeline

1. **Record**: `aqk scenario run <id> --automated --driver playwright --record` writes
   `recording.webm` and `interaction-trace.json` (real per-step timestamps, outcomes, element boxes)
   to `.aqk/runs/<run-id>/recording/`.
2. **Gate + bundle**: `aqk video create <id>` checks that the latest run passed with zero
   blocking findings and has a recording (no synthetic fallback), then writes the bundle:
   trace, `captions.vtt`/`.srt`, `documentation.md`, YouTube metadata, `video-object.json`,
   and an FFmpeg transcode (`tutorial.mp4`, `thumbnail.png`) when FFmpeg is installed.
3. **Compose**: `node render-tutorial.mjs <bundle-dir>` writes a HyperFrames project to
   `<bundle-dir>/hyperframes/` (`index.html` root composition at the recording's size, the
   video in `assets/`) with step captions and click/focus markers positioned from the trace's
   bounding boxes, then runs `hyperframes check` and `hyperframes render`. The result replaces
   `tutorial.mp4`; a previous FFmpeg transcode is kept as `tutorial-plain.mp4`.

## HyperFrames CLI

Not bundled and never installed by AQK. `render-tutorial.mjs` uses `hyperframes` from `PATH`, or
the command in `AQK_HYPERFRAMES_CMD` (for example `npx hyperframes`, which downloads the CLI;
only set it if you accept that). If neither works, the script still writes the composition and
prints `{"status": "not_available", ...}`; no video is claimed. Other statuses: `rendered`,
`check_failed`, `render_failed`.

Status of this adapter: the composition generator is tested with a hand-made trace; the render
step has not been run against a real HyperFrames CLI yet. Edit the generated project with the
HyperFrames preview before delivering.

## Rules

- Zero secrets or PII in recordings; typed values are not written to the trace.
- No automatic external uploads (`publishing.require_approval: true`).
