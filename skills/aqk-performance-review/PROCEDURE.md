# aqk-performance-review Procedure

## Objective

Measure perceived and actual responsiveness during startup, navigation, input, search, and large-list rendering against concrete thresholds.

Severity: [references/severity.md](references/severity.md). Thresholds below are defaults; a project-specific budget in `.aqk/project.yaml` or the docs overrides them (record the source used).

## Measurement rules

- Reference machine: state hardware, OS, browser/runtime version, power mode (plugged in), battery saver off. Measure on a mid-range device, not only the developer machine.
- Cold start = first launch after reboot or cache clear; warm = relaunch. Run each measurement **5 times**, report median and worst; judge on the median (p75 for web vitals).
- Use demo data of realistic size. No production data.
- Tools: browser Performance panel/Lighthouse/`web-vitals`, Playwright `performance.mark`/tracing, OS tools (Instruments, Activity Monitor/`ps`, Task Manager, `perf`), app logs. Missing tool: `not_checked`.

## Threshold table

| Metric | Good | Needs improvement | Poor | Source |
|---|---|---|---|---|
| Response to direct input (click, key, toggle) feels instant | <= 100 ms | 100–300 ms | > 300 ms | Nielsen 0.1 s limit; RAIL "respond within 100 ms" |
| Interaction to Next Paint (INP, web) | <= 200 ms | 200–500 ms | > 500 ms | web.dev Core Web Vitals |
| Largest Contentful Paint (LCP, web) | <= 2.5 s | 2.5–4 s | > 4 s | web.dev Core Web Vitals |
| Cumulative Layout Shift (CLS, web) | <= 0.1 | 0.1–0.25 | > 0.25 | web.dev Core Web Vitals |
| Time to First Byte (web, informational) | <= 0.8 s | 0.8–1.8 s | > 1.8 s | web.dev TTFB guidance |
| Frame time while scrolling/animating | <= 16.7 ms (60 fps) | 16.7–33 ms | > 33 ms or frozen > 100 ms | RAIL "produce a frame in 10 ms" budget on a 16 ms frame |
| Desktop/mobile native cold start to interactive | <= 2 s (first frame <= 400 ms) | 2–5 s | > 5 s | Apple "Optimizing App Launch" (first frame < 400 ms); Android vitals "excessive cold start" >= 5 s |
| Web app first load to interactive (mid-range device, 4G) | <= 3 s | 3–5 s | > 5 s | Google mobile page-speed guidance (3 s abandonment) |
| Operation with progress feedback needed | any op > 1 s shows busy state; > 10 s shows determinate progress and a cancel option | – | no feedback > 1 s, or > 10 s without progress | Nielsen 1 s / 10 s limits |
| Memory growth over 20 repeats of a workflow (after GC/idle) | <= 5% | 5–20% | > 20% or monotonic growth to crash | AQK default |
| Idle CPU after workflow ends | <= 2% of one core | 2–10% | > 10% sustained | AQK default |
| Main-thread long task (web) | none > 50 ms on primary flows | 50–200 ms | > 200 ms or any > 1 s | web.dev Long Tasks |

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
- **Approach:** With 1 000 and 10 000 rows, scroll continuously for 10 s, jump to the end, sort, filter, select all; record frame times and long tasks.
- **Oracle:** >= 55 fps median while scrolling, no main-thread block > 100 ms, virtualization or pagination for > 1 000 rows, DOM nodes bounded (< ~1 500 nodes per list page is a hint, not a limit).
- **Stop:** Each list view, each size; stop scaling at first "poor".
- **Severity:** by band; frozen UI > 5 s: `major`.

### perf-05 Memory and CPU stability
- **Approach:** Repeat the main workflow 20 times (open, edit, save, close, navigate away). Sample memory (heap/RSS) after forced GC or 30 s idle, before and after; log CPU at idle afterwards. Soak: leave open 30 min with auto-refresh active.
- **Oracle:** Growth within the table limit; heap returns near baseline; no growing listener/DOM/timer counts; idle CPU near zero.
- **Stop:** 20 iterations or earlier on a clear monotonic leak (record the slope).
- **Severity:** by band; leak ending in crash or OOM: `critical`.

### perf-06 Core Web Vitals (web apps)
- **Approach:** Lighthouse/`web-vitals` on key pages, 5 runs each, mobile profile with 4x CPU slowdown and Fast 4G; collect field data if available (CrUX/RUM). Check LCP element, layout shifts (images without size, late banners), INP via real interactions.
- **Oracle:** LCP <= 2.5 s, INP <= 200 ms, CLS <= 0.1 at p75.
- **Stop:** All key pages measured; `na` for non-web apps.
- **Severity:** by band.

### perf-07 Data scale
- **Approach:** Generate 1k, 10k, 100k records (script, see `aqk-edge-case-testing` list sizes). Measure open, search, sort, filter, save, export, import at each size; check pagination, indexing, and memory at 100k.
- **Oracle:** Search/filter results <= 300 ms at 10k; every operation > 1 s shows progress; limit is documented and enforced with a message, no crash; time grows no worse than roughly linearly with size.
- **Stop:** At the first size where an operation is "poor"; record that size as the practical limit.
- **Severity:** Crash or data loss at documented size: `critical`; "poor" at documented size: `major`; at undocumented extreme size: `improvement`.

### perf-08 Throttled network, CPU, offline
- **Approach:** Network profiles Slow 3G / Fast 3G / offline; CPU 4x and 6x slowdown; drop the connection mid-request and restore it.
- **Oracle:** Usable at Fast 3G (primary flow completes), loading states shown, requests time out with a retry option, no data loss, offline state announced and auto-recovered.
- **Stop:** Each profile on the primary flows.
- **Severity:** Hang with no message: `major`; data loss on reconnect: `critical`; slow but communicated: `minor`.

## Evidence & Findings

- Attach traces, Lighthouse JSON, memory graphs, or timing tables (raw numbers, 5 runs, environment) for every failed check.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.
