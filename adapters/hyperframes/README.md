# HyperFrames Video Adapter (`hyperframes`)

Composes tutorial videos strictly from **verified, recorded, fully passing** AQK scenario runs.
The recording comes from the Playwright adapter (web) or the WebdriverIO adapter (Tauri desktop).

## Pipeline

1. **Record**: `aqk scenario run <id> --automated --driver playwright --record` writes
   `recording.webm` (WebdriverIO: `--driver webdriverio`, `recording.mp4`) and `interaction-trace.json` (real per-step timestamps, outcomes, element boxes)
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

Not bundled and never installed by AQK. Verified with **HyperFrames 0.10.15** (pinned in
`package.json`). Install it locally, in this directory only (without a checkout, the directory of
the adapter embedded in `aqk`, as named by `aqk doctor`):

```sh
cd adapters/hyperframes && npm install
```

`render-tutorial.mjs` takes the CLI from `AQK_HYPERFRAMES_CMD` (used alone when set; the value
is split on whitespace), else `hyperframes` on `PATH`, else the copy from `npm install` in this
directory. It probes `--version`, then runs `hyperframes check --json` and
`hyperframes render --quality delivery -o <file>` inside `<bundle-dir>/hyperframes/`.

Prerequisites: Node.js 22.19+ (the CLI's `engines`), FFmpeg/FFprobe on `PATH`, and network
access: the composition loads a pinned GSAP (`gsap@3.12.5`) from jsDelivr, because HyperFrames
does not bundle it, and the CLI fetches its Chrome on first use and font files on demand. TTS
and music (`doctor` warnings) are not needed.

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

Verified on macOS (arm64), Node 24, HyperFrames 0.10.15:

- Input: a real run of a 3-step scenario on `fixtures/index.html`
  (`aqk scenario run <id> --automated --driver playwright --record`, then `aqk video create <id>`).
- `hyperframes check --json`: lint, runtime, layout and contrast report no findings. The first
  run failed with `missing_gsap_script`, fixed by the GSAP script tag in the composition;
  tweens on `.clip` elements did not trigger findings.
- `hyperframes render --quality delivery`: `tutorial.mp4`, H.264, 1280x720, 30 fps, 2.9 s,
  about 89 kB. Decoded frames show the recording with the step caption and the click/focus
  marker at each step.
- Tauri: a recorded WebdriverIO run of the `persist-note` scenario on the Tauri fixture
  (`adapters/webdriverio/fixtures/tauri-app`, four steps including `restart_app`) rendered to an
  800x600 `tutorial.mp4`; the click marker sits on the clicked button.
- Not verified: other HyperFrames versions, Linux/Windows, longer or larger recordings, and
  runs against apps other than the fixtures. The focus frame follows the trace's element
  box, so for a `label` target it can mark the label instead of the input.
- Unit tests: `node --test adapters/hyperframes/render-tutorial.test.mjs` (composition, input
  validation, exit codes, CLI discovery; a test double stands in for the CLI).

Edit the generated project with the HyperFrames preview before delivering.

## Rules

- Zero secrets or PII in recordings; typed values are not written to the trace.
- No automatic external uploads (`publishing.require_approval: true`).
