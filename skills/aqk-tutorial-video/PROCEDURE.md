# aqk-tutorial-video Procedure

## Objective

Verify the scenario passes, capture raw video + interaction trace, and render with HyperFrames + FFmpeg.

## Execution Steps

1. Verify `vid-01`: Target scenario has a verified passing run with zero blocking findings
2. Verify `vid-02`: Recording environment contains demo data only and zero secrets or PII
3. Verify `vid-03`: Raw screen capture and interaction-trace.json are synchronized
4. Verify `vid-04`: HyperFrames + FFmpeg render produces tutorial.mp4 at target resolution
5. Verify `vid-05`: Rendered video is visually verified before any publishing step

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
