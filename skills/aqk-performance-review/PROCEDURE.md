# aqk-performance-review Procedure

## Objective

Measure perceived and actual responsiveness during startup, navigation, search, and large-list rendering.

## Execution Steps

1. Verify `perf-01`: Application cold startup reaches an interactive state within acceptable bounds
2. Verify `perf-02`: View transitions and form inputs respond without noticeable jank or lag
3. Verify `perf-03`: Long-running operations display clear progress or loading indicators
4. Verify `perf-04`: Large tables or lists scroll smoothly without freezing the main thread
5. Verify `perf-05`: Memory and CPU usage remain stable across repeated workflows

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
