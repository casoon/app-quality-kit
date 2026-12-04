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
only set it if you accept that; the value is split on whitespace). The CLI is probed with
`--version`, then called as `hyperframes check --json` and
`hyperframes render --quality delivery -o <file>` inside `<bundle-dir>/hyperframes/`.

Prerequisites: Node.js 22+, FFmpeg, and a HyperFrames CLI that supports those two commands.

### Result and exit codes

The script prints one JSON object on stdout. Bad input (missing or invalid trace, missing
recorded video, wrong arguments) prints one line on stderr instead and exits `1`.

| `status` | Exit | Meaning |
| --- | --- | --- |
| `rendered` | 0 | `tutorial.mp4` was written from a non-empty HyperFrames render |
| `not_available` | 2 | no working HyperFrames CLI; the composition is written, no video |
| `check_failed` | 1 | `hyperframes check` reported errors (`detail` has the output) |
| `render_failed` | 1 | `hyperframes render` failed or produced no or an empty file |

### Verification status

- Verified (unit tests, `node --test adapters/hyperframes/render-tutorial.test.mjs`): composition
  generation from a hand-made trace, input validation, exit codes and status mapping, using a
  test double in place of the CLI.
- **Not verified:** a render with a real HyperFrames CLI. The CLI was not installed where this
  adapter was last reviewed (it was neither on `PATH` nor installed for `npx`), so no composition
  was run through `hyperframes check` or `hyperframes render`, and no HyperFrames version is
  recorded as compatible. Likely points to fix on the first real run are lint findings about the
  generated composition (for example tweens on `.clip` elements). Also open: a Playwright run
  recorded with `--record` against a real app as the input.
- Once verified, record here the HyperFrames version, the Playwright adapter run and the result
  of `check` and `render`. Edit the generated project with the HyperFrames preview before
  delivering.

## Rules

- Zero secrets or PII in recordings; typed values are not written to the trace.
- No automatic external uploads (`publishing.require_approval: true`).
