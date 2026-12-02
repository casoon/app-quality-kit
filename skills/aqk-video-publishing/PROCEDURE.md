# aqk-video-publishing Procedure

## Prerequisites

- A verified `tutorial.mp4` and its `interaction-trace.json` from `aqk-tutorial-video`; the scenario and `review.language`.
- Tools: FFmpeg/ffprobe for thumbnail and duration; a JSON validator (e.g. `python -m json.tool`, `jq`). Missing tool: `not_checked`.
- Everything here is prepared locally. Nothing is uploaded or published.

## Checks

### pub-01 Captions
- **How:** Generate VTT and SRT from the scenario steps and trace timestamps. Compare cue start/end with the video at 3 points; check line length (max ~42 chars/line, 2 lines), no overlaps, UTF-8, correct language, header `WEBVTT` and comma vs. dot milliseconds (SRT `,`, VTT `.`).
- **Expected:** Cues match speech/on-screen action within 0.3 s, are readable (about 15-17 chars/s), and both files are equivalent. Load them in a player to confirm.
- **Stop:** Three sampled points plus first and last cue.
- **Severity:** Unparsable file or wrong language = `major`; timing off by more than 1 s = `major`; small drift = `minor`.

### pub-02 Thumbnail
- **How:** Extract a frame with `ffmpeg -ss <t> -i tutorial.mp4 -frames:v 1 thumb.png` from a key step in the verified video. Check size (1280x720, 16:9, under 2 MB), legibility, and absence of private data.
- **Expected:** Sharp, representative frame, readable at small size (view at 320 px wide), no cursor or tooltip clutter, no PII.
- **Stop:** One accepted thumbnail; try at most 3 candidates.
- **Severity:** Private data = `critical`; blurry/unrepresentative = `minor`.

### pub-03 YouTube metadata
- **How:** Write title (under 70 chars, keyword up front), description (summary, prerequisites, links to docs), and chapters from the trace. Chapters must start at `0:00`, have at least 3 entries, each 10 s or longer, ascending. Verify timestamps against the video.
- **Expected:** Accurate, in `review.language`, no unverified claims or promises, no secrets or internal URLs.
- **Stop:** One pass; compare each chapter time with the frame at that time.
- **Severity:** Wrong chapters or misleading description = `major`; style issues = `minor`.

### pub-04 VideoObject JSON-LD
- **How:** Create `video-object.json` with `@context` `https://schema.org`, `@type` `VideoObject`, `name`, `description`, `thumbnailUrl`, `uploadDate` (ISO 8601), `duration` (ISO 8601, e.g. `PT2M30S`, matches ffprobe), `contentUrl` or `embedUrl`. Validate JSON syntax and, if possible, with the Rich Results / schema.org validator.
- **Expected:** Valid JSON, required properties present, duration equals the video, URLs placeholders clearly marked until upload.
- **Stop:** One validation.
- **Severity:** Invalid JSON or missing required property = `major`; optional property missing = `improvement`.

### pub-05 Explicit approval
- **How:** Show the user the video, captions, thumbnail, title, description, and target channel; ask for explicit approval to publish. Do not use stored credentials or the upload API without it.
- **Expected:** A clear yes from the user for this upload; otherwise stay local.
- **Stop:** No approval = no upload; record `not_checked` for the publishing step.
- **Severity:** Publishing without approval = `critical` (process violation).

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Keep all artifacts in the run directory.
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
