# aqk-tutorial-video Procedure

## Prerequisites

- A scenario and its latest passing run (see `aqk-user-journey-testing`).
- Demo data only. Recording tools: `aqk scenario run <id> --automated --record` (Playwright video for web apps, WebdriverIO screenshot video for Tauri apps), HyperFrames, FFmpeg (check with `ffmpeg -version`; missing = `not_checked`).
- Target resolution/framerate from `.aqk/project.yaml` or the scenario (default 1920x1080, 30 fps).

## Checks

### vid-01 Verified scenario
- **How:** Open the run record: status passed, zero open `critical`/`major` findings for this scenario, build equals the one you will record.
- **Expected:** Verified pass on the current build.
- **Stop:** If not, stop; fix first, then re-run. Do not record a failing flow.
- **Severity:** Recording an unverified scenario = `major` (process finding).

### vid-02 Clean recording environment
- **How:** Before recording check: demo profile, no real accounts or notifications, hidden bookmarks/dock/tray items with personal info, no dev tools or test-bridge banners, system language/theme as intended, clock/notifications disabled (Do Not Disturb), window at target size.
- **Expected:** Nothing personal or secret can appear on screen.
- **Stop:** Do a 10-second test recording and review it frame-by-frame before the real take.
- **Severity:** Secret or PII in a recording = `critical`; debug UI visible = `minor`.

### vid-03 Capture and trace sync
- **How:** Record raw video while the scenario runs and write `interaction-trace.json` (timestamps per step). Compare 3 step timestamps (start, middle, end) against the video frames.
- **Expected:** Each step's timestamp lands within about 0.5 s of the visible action; trace and video lengths are consistent.
- **Stop:** If drift is more than 1 s, re-record with a trace started at the same instant (e.g. with a visible sync action).
- **Severity:** Drifting sync = `major`; ~0.5-1 s off = `minor`.

### vid-04 Render
- **How:** Render with HyperFrames + FFmpeg to `tutorial.mp4`; check with `ffprobe` for resolution, framerate, codec (H.264/AAC for broad playback), duration, and file size.
- **Expected:** Output matches the target; no dropped frames or audio mismatch; captions/callouts correspond to scenario steps.
- **Stop:** One successful render; re-render only after fixes.
- **Severity:** Render fails or wrong format = `major`; small timing/styling flaw = `minor`.

### vid-05 Visual verification
- **How:** Watch the whole video (agent: extract frames every few seconds and at each step boundary and inspect them). Check text legibility at 100% and mobile size, cursor visibility, step order, cut points, and again for private data.
- **Expected:** Matches the scenario, readable, nothing sensitive, no black frames or glitches.
- **Stop:** One full watch; do not hand over to `aqk-video-publishing` before this passes.
- **Severity:** Wrong content or sensitive data = `critical`; unreadable text = `major`; cosmetic glitch = `minor`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Never publish; publishing belongs to `aqk-video-publishing` and needs explicit user approval.
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3). Attach frame screenshots for each defect.
