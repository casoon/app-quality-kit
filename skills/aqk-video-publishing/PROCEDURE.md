# aqk-video-publishing Procedure

## Objective

Generate VTT/SRT captions, thumbnail, YouTube title/description/chapters, and video-object.json; never auto-publish.

## Execution Steps

1. Verify `pub-01`: VTT and SRT subtitle files align with scenario steps and timing
2. Verify `pub-02`: Thumbnail is generated cleanly from a key verified frame
3. Verify `pub-03`: YouTube title, description, and chapter timestamps are complete and accurate
4. Verify `pub-04`: schema.org VideoObject JSON-LD (video-object.json) is valid
5. Verify `pub-05`: Explicit user approval is obtained before any external upload or publishing

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
