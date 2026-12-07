# aqk-performance-review Procedure

## Objective

Measure perceived and actual responsiveness during startup, navigation, input, search, and large-list rendering against concrete thresholds.

Severity: [references/severity.md](references/severity.md). Thresholds below are defaults (sourced where a standard exists, otherwise marked "AQK default"/"AQK heuristic"); a project-specific budget in `.aqk/project.yaml` or the docs overrides them (record the source used).

## Measurement rules

- Reference machine: state hardware, OS, browser/runtime version, power mode (plugged in), battery saver off. Measure on a mid-range device, not only the developer machine.
- Cold start = first launch after reboot or cache clear; warm = relaunch. Run each measurement **5 times**, report median and worst; judge on the median (p75 for web vitals).
- Use demo data of realistic size. No production data.
- Tools: browser Performance panel/Lighthouse/`web-vitals`, Playwright `performance.mark`/tracing, OS tools (Instruments, Activity Monitor/`ps`, Task Manager, `perf`), app logs. Missing tool: `not_checked`.
- Agent mode: measure input latency in the page with the Event Timing API (`PerformanceObserver` type `event`, `durationThreshold: 16`, take the max `duration` per `interactionId`) and long tasks with type `longtask`. Timings taken by the driver around an action include driver overhead and are only an upper bound.
- Dev servers, mock backends, and debug builds do not represent release startup, progress, or memory: record `perf-01`, `perf-03`, and `perf-05` `not_checked` with the raw numbers in the note.

## Threshold table

| Metric | Good | Needs improvement | Poor | Source |
|---|---|---|---|---|
| Response to direct input (click, key, toggle) feels instant | <= 100 ms | 100–300 ms | > 300 ms | 100 ms: [Nielsen][s-nn], [RAIL][s-rail]; bands above 100 ms: AQK heuristic |
| Interaction to Next Paint (INP, web) | <= 200 ms | 200–500 ms | > 500 ms | [web.dev Core Web Vitals][s-cwv], [INP][s-inp] (p75) |
| Largest Contentful Paint (LCP, web) | <= 2.5 s | 2.5–4 s | > 4 s | [web.dev Core Web Vitals][s-cwv], [LCP][s-lcp] (p75) |
| Cumulative Layout Shift (CLS, web) | <= 0.1 | 0.1–0.25 | > 0.25 | [web.dev Core Web Vitals][s-cwv], [CLS][s-cls] (p75) |
| Time to First Byte (web, informational) | <= 0.8 s | 0.8–1.8 s | > 1.8 s | [web.dev TTFB][s-ttfb] ("rough guide", not a Core Web Vital) |
| Frame time while scrolling/animating | <= 16.7 ms (60 fps) | 16.7–33 ms | > 33 ms or frozen > 100 ms | [web.dev rendering performance][s-frame] (16.66 ms per frame at 60 Hz, ~10 ms for your own work; [RAIL][s-rail]); 33 ms and 100 ms bands: AQK heuristic |
| Desktop/mobile native cold start to interactive | <= 2 s (first frame <= 400 ms) | 2–5 s | > 5 s | First frame <= 400 ms: [Apple WWDC19 "Optimizing App Launch"][s-apple]; > 5 s poor: [Android vitals][s-android] (cold >= 5 s, warm >= 2 s, hot >= 1.5 s excessive); 2 s "good": AQK heuristic |
| Web app first load to interactive (mid-range device, 4G) | <= 3 s | 3–5 s | > 5 s | [RAIL][s-rail] (interactive <= 5 s first load on mid-range mobile, slow 3G); [Google 2016 data][s-3s] (53% of mobile visits abandoned > 3 s); 3 s on 4G: AQK heuristic |
| Operation with progress feedback needed | any op > 1 s shows busy state; > 10 s shows determinate progress and a cancel option | – | no feedback > 1 s, or > 10 s without progress | [Nielsen][s-nn] 1 s / 10 s limits |
| Memory growth over 20 repeats of a workflow (after GC/idle) | <= 5% | 5–20% | > 20% or monotonic growth to crash | AQK default |
| Idle CPU after workflow ends | <= 2% of one core | 2–10% | > 10% sustained | AQK default |
| Main-thread long task (web) | none > 50 ms on primary flows | 50–200 ms | > 200 ms or any > 1 s | 50 ms: [web.dev long tasks][s-long]; 200 ms / 1 s bands: AQK heuristic |

"Poor" on a primary flow is `major`, "needs improvement" is `minor`, within "good" is `passed`; hangs > 10 s or leaks ending in a crash are `critical` (see severity.md).

## Per-check guidance

### perf-01 Cold startup
- **Approach:** Launch from cold (reboot/cache cleared) 5 times; measure launch to first frame and to interactive (first input accepted, main data visible). Also warm start.
- **Test data:** Empty profile and a realistic profile (e.g. 1 000 records).
- **Oracle:** Table row "cold start"; splash/skeleton within 400 ms; no blocking network calls before interaction.
- **Stop:** 5 runs per data profile; stop early if two runs are already "poor".
- **Severity:** by band.

### perf-02 Transitions and input
- **Approach:** Time click-to-visual-change for route/view changes, dialog open, menu open, typing in inputs (keystroke to character painted), toggles. Record a trace and look for long tasks and dropped frames.
- **Oracle:** <= 100 ms feedback, INP <= 200 ms, no frame > 33 ms during transitions; typing never drops characters.
- **Stop:** Every primary view transition and form measured 5 times.
- **Severity:** by band; dropped characters: `major`.

### perf-03 Progress and loading indicators
- **Approach:** Throttle or delay long operations (import, export, save, search, upload); watch feedback timing and content.
- **Oracle:** Busy state within 1 s; determinate progress or steps for > 10 s; cancel available for long operations; no layout jump when results arrive; errors end the busy state.
- **Stop:** Every operation expected to take > 1 s on the large dataset.
- **Severity:** No feedback on a > 10 s operation: `major`; indicator without cancel: `minor`.

### perf-04 Large lists and scrolling
- **Approach:** With 1 000 and 10 000 rows, scroll continuously for 10 s, jump to the end, sort, filter, select all; record frame times and long tasks. Canvas/diagram apps: judge frame times while panning and zooming a large diagram instead.
- **Oracle:** >= 55 fps median while scrolling (or panning/zooming), no main-thread block > 100 ms, virtualization or pagination for > 1 000 rows, DOM nodes bounded for document-style lists only (Lighthouse warns above ~800 and fails above ~1 400 body nodes, [source][s-dom]; the 55 fps, 100 ms, 1 000-row, and 5 s freeze values are AQK heuristics).
- **Stop:** Each list view, each size; stop scaling at first "poor".
- **Severity:** by band; frozen UI > 5 s: `major`.

### perf-05 Memory and CPU stability
- **Approach:** Repeat the main workflow 20 times (open, edit, save, close, navigate away). Sample memory (heap/RSS) after forced GC or 30 s idle, before and after; log CPU at idle afterwards. Soak: leave open 30 min with auto-refresh active.
- **Oracle:** Growth within the table limit; heap returns near baseline; no growing listener/DOM/timer counts; idle CPU near zero. Heap growth that is retained by the undo history or a mock store is expected, not a leak.
- **Stop:** 20 iterations or earlier on a clear monotonic leak (record the slope).
- **Severity:** by band; leak ending in crash or OOM: `critical`.

### perf-06 Core Web Vitals (web apps)
- **Approach:** Lighthouse/`web-vitals` on key pages, 5 runs each, mobile profile (Lighthouse default: 4x CPU slowdown, simulated Slow 4G; [source][s-lh]); collect field data if available (CrUX/RUM). Check LCP element, layout shifts (images without size, late banners), INP via real interactions.
- **Oracle:** LCP <= 2.5 s, INP <= 200 ms, CLS <= 0.1 at p75.
- **Stop:** All key pages measured; `na` for non-web apps, including desktop webview apps (Tauri/Electron; INP is covered by `perf-02`).
- **Severity:** by band.

### perf-07 Data scale
- **Approach:** Pick the app's own scale unit (rows, records, entities, nodes, files) and realistic steps for it (e.g. 1k/10k/100k records, or 25/100/300/1000 entities); generate them by script (see `aqk-edge-case-testing` list sizes). At each size measure open, search, sort, filter, export, import, and at least one edit+save; compare growth across sizes (a quadratic save cost shows only this way). Check pagination, indexing, and memory at the largest size.
- **Oracle:** Search/filter results <= 300 ms at 10k (AQK heuristic, between the 100 ms and 1 s limits of [Nielsen][s-nn]); every operation > 1 s shows progress; limit is documented and enforced with a message, no crash; time grows no worse than roughly linearly with size.
- **Stop:** At the first size where an operation is "poor"; record that size as the practical limit.
- **Severity:** Crash or data loss at documented size: `critical`; "poor" at documented size: `major`; at undocumented extreme size: `improvement`.

### perf-08 Throttled network, CPU, offline
- **Approach:** Network profiles Slow 3G / Fast 3G / offline; CPU 4x and 6x slowdown; drop the connection mid-request and restore it.
- **Oracle:** Usable at Fast 3G (primary flow completes), loading states shown, requests time out with a retry option, no data loss, offline state announced and auto-recovered.
- **Stop:** Each profile on the primary flows. Desktop webview apps whose primary flow uses local IPC: network and offline parts `na`, judge CPU throttling only.
- **Severity:** Hang with no message: `major`; data loss on reconnect: `critical`; slow but communicated: `minor`.

## Evidence & Findings

- Attach traces, Lighthouse JSON, memory graphs, or timing tables (raw numbers, 5 runs, environment) for every failed check.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.

## Sources

[s-nn]: https://www.nngroup.com/articles/response-times-3-important-limits/
[s-rail]: https://web.dev/articles/rail
[s-cwv]: https://web.dev/articles/vitals
[s-inp]: https://web.dev/articles/inp
[s-lcp]: https://web.dev/articles/lcp
[s-cls]: https://web.dev/articles/cls
[s-ttfb]: https://web.dev/articles/ttfb
[s-frame]: https://web.dev/articles/rendering-performance
[s-long]: https://web.dev/articles/long-tasks-devtools
[s-apple]: https://developer.apple.com/videos/play/wwdc2019/423/
[s-android]: https://developer.android.com/google/play/vitals/launch-time
[s-3s]: https://www.thinkwithgoogle.com/intl/en-gb/marketing-strategies/app-and-mobile/mobile-page-speed-new-industry-benchmarks/
[s-lh]: https://github.com/GoogleChrome/lighthouse/blob/main/docs/throttling.md
[s-dom]: https://developer.chrome.com/docs/lighthouse/performance/dom-size

Values marked "AQK default" or "AQK heuristic" are starting points chosen by this kit, not published standards; a project budget overrides them.
