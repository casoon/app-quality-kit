# HyperFrames + FFmpeg Video Adapter (`hyperframes`)

Produces tutorial videos strictly from **verified passing** AQK scenario runs.

## Pipeline

1. **Gate**: `aqk video create <scenario>` checks that the latest run for `<scenario>` passed with zero blocking findings.
2. **Screen Capture (macOS)**: Record raw footage using `screencapture -v -k recording-raw.mp4` (or OBS / FFmpeg AVFoundation).
3. **Trace**: `interaction-trace.json` aligns scenario steps, timestamps, targets, and captions.
4. **Compose**: HyperFrames renders `templates/video/tutorial-composition.html` with title card, step overlays, and click highlights.
5. **Post-process**: FFmpeg encodes `tutorial.mp4` (`yuv420p`, `+faststart`) and extracts `thumbnail.png`.
6. **Publishing Metadata**: Generates `captions.vtt`, `captions.srt`, `documentation.md`, `youtube-title.txt`, `youtube-description.md`, `youtube-chapters.txt`, and `video-object.json` (schema.org `VideoObject`).

## Rules

- Zero secrets or PII in recordings.
- No automatic external uploads (`publishing.require_approval: true`).
