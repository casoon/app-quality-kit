# aqk-performance-review Checklist

- [ ] `perf-01` Application cold startup reaches an interactive state within acceptable bounds
- [ ] `perf-02` View transitions and form inputs respond without noticeable jank or lag
- [ ] `perf-03` Long-running operations display clear progress or loading indicators
- [ ] `perf-04` Large tables or lists scroll smoothly without freezing the main thread
- [ ] `perf-05` Memory and CPU usage remain stable across repeated workflows
- [ ] `perf-06` Web apps meet Core Web Vitals "good" thresholds (LCP, INP, CLS) at the 75th percentile of runs
- [ ] `perf-07` Behavior at data scale (the app's own unit in realistic steps, including edit/save) degrades gracefully with documented limits
- [ ] `perf-08` App stays usable under throttled network and CPU, and recovers from offline
