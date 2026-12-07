# aqk-motion-rendering-audit Procedure

## Objective

Find rendering bottlenecks, CPU/GPU overload, and reduced-motion failures on animation-heavy web pages (GSAP/ScrollTrigger, CSS scroll-driven animations, parallax, filters, Canvas/WebGL). Web only, including webview UIs (Tauri, Electron); use `na` for native apps. On canvas and editor apps (diagram, schema, map views) "scroll" means wheel zoom, pan, and dragging objects: the adapter's scroll sweep does not exercise them, so measure those interactions directly.

Thresholds, sources, and property classes: [references/thresholds.md](references/thresholds.md). Severity: [references/severity.md](references/severity.md). A project budget in `.aqk/project.yaml` or the docs overrides the defaults (record the source used).

## Measurement rules

- Demo or staging data only. State browser version, OS, viewport, device pixel ratio, and throttling for every measurement.
- Run each measurement **3 times** and judge the worst; animation jank is bursty and a median hides it.
- Passes: **desktop** (e.g. 1440x900, no throttle), **mobile** (e.g. 390x844 touch, CPU throttle 4x, then 6x), and **reduced motion** (`prefers-reduced-motion: reduce`, desktop and mobile). For desktop apps the mobile pass uses the smallest size in `review.window_sizes` with CPU throttle 4x and 6x instead of a phone viewport. Warm up the page (scroll once) before measuring.
- Tools: Chromium DevTools Performance panel and Rendering tab (paint flashing, layer borders, FPS meter), Layers panel, `PerformanceObserver` for `long-animation-frame`, `layout-shift`, and `longtask`, Playwright tracing, Lighthouse. Missing tool or browser feature (for example LoAF outside Chromium): `not_checked`.
- Automation path: the Playwright adapter provides actions to emulate reduced motion, CPU throttle, and viewport presets, to sweep-scroll the page, and to wait idle, plus assertions for rendering budget, idle budget, reduced-motion safety, and a CSS compositor audit. Use them when available and attach their output as evidence; otherwise run the manual steps below. Automated output never replaces the visual judgement in `mot-03` and `mot-09`.
- Absent feature: if the scan finds nothing the check targets (no animation for `mot-01`/`mot-04`, no JS motion library or canvas for `mot-02`, no `will-change` for `mot-05`, no blur for `mot-06`, no heavy offscreen section for `mot-10`, no newer feature for `mot-12`), record `na` with the scan as evidence. `passed` only when the oracle was evaluated on motion that exists.

## Per-check guidance

### mot-01 Reduced motion: CSS
- **Approach:** Emulate `prefers-reduced-motion: reduce` (DevTools Rendering tab or browser setting). Inspect stylesheets for a `@media (prefers-reduced-motion: reduce)` block; reload and scroll the whole page; check `scroll-behavior`, parallax, marquees, looping and autoplay animations, hover/entrance transitions.
- **Oracle:** Non-essential animation is removed or reduced to a short fade; no parallax, no auto-scrolling, no looping motion; `scroll-behavior: smooth` is off. Essential state changes may remain.
- **Stop:** Every distinct animated component and one full page scroll.
- **Severity:** Large parallax or looping motion that ignores the preference: `major` (WCAG 2.3.3, 2.2.2); small decorative transitions: `minor`.

### mot-02 Reduced motion: JS and canvas
- **Approach:** Same emulation. Search the source for GSAP, ScrollTrigger, Lenis, Lottie, and Canvas/WebGL setup. Programmatic viewport and scroll animations count too: library calls with a `duration` (e.g. `fitView`, `setCenter`, `zoomTo`), `scrollIntoView({behavior: 'smooth'})`, `window.scrollTo` with smooth behavior, and d3 transitions. Check that setup is gated by `gsap.matchMedia()` (or `matchMedia('(prefers-reduced-motion: reduce)')` with a change listener), and toggle the emulation live without reloading.
- **Oracle:** Timelines and ScrollTriggers are not created or are reverted for `reduce`; smooth-scroll libraries are off; Canvas/WebGL renders a static frame or poster; videos do not autoplay; the page reacts to the preference changing at runtime.
- **Stop:** Every JS animation library and every Canvas/WebGL element.
- **Severity:** Full-page scroll-scrubbed motion or autoplay video under `reduce`: `major`; ignored runtime change only: `minor`.

### mot-03 Reduced motion: no stuck content
- **Approach:** Under `reduce`, load the page and scroll it completely; screenshot each section. Compute opacity, visibility, and transform of every element meant to be revealed. Also disable JS animation libraries and re-check the page.
- **Oracle:** All text, images, and controls end visible, in place, and reachable by keyboard and screen reader; no element remains at `opacity: 0`, `visibility: hidden`, or translated off-screen because an entrance animation never ran.
- **Stop:** Every section of every audited page.
- **Severity:** Content or a primary action invisible or unreachable: `critical`; secondary content hidden: `major`.

### mot-04 Compositor-friendly properties
- **Approach:** Record a Performance trace while the animations run. Inspect keyframes, transitions, and GSAP tweens for the animated property list. Look at paint flashing and per-frame Layout/Paint cost in the trace.
- **Oracle:** Animated properties are `transform`, `opacity`, and (with care) `clip-path`/`filter` on small areas; no animation of `top`, `left`, `width`, `height`, `margin`, `padding`, `box-shadow`, or large `filter: blur()`; no layout reads inside animation callbacks that force layout thrash.
- **Stop:** Every animation that runs during scroll or on load.
- **Severity:** Layout-property animation causing frames > 33 ms on a primary flow: `major`; elsewhere: `minor`.

### mot-05 Layer promotion and will-change
- **Approach:** Open the Layers panel and count layers and estimated memory; search for `will-change` and `translateZ(0)`; check whether `will-change` is applied only around the animation.
- **Oracle:** `will-change` is set shortly before and removed after an animation, or limited to a few elements; no blanket `* { will-change: ... }`; no layer explosion and no viewport-sized layers without need.
- **Stop:** Whole page once per pass.
- **Severity:** Dozens of permanent layers or large layers causing memory growth on mobile: `major`; a few unneeded declarations: `improvement`.

### mot-06 backdrop-filter and blur cost
- **Approach:** Find `backdrop-filter` and `filter: blur()` usage; scroll and animate the page beneath and behind them with the FPS meter and a trace; repeat at mobile viewport with CPU throttle.
- **Oracle:** Blur surfaces are small, static, or sit over static content; no full-viewport `backdrop-filter` over scrolling, video, or animated areas; the frame budget holds.
- **Stop:** Every blur or backdrop surface.
- **Severity:** Visible jank on a primary flow: `major`; cost only visible in traces: `minor`.

### mot-07 Scroll frame budget
- **Approach:** Scroll the whole page top to bottom at a steady pace and with quick flicks, on desktop and throttled mobile; collect LoAF entries, long tasks, and frame times. Canvas apps: wheel-zoom, pan, and drag objects instead. Repeat at data extremes (large data set, objects far apart) and count rAF callbacks and layout/routing/recalculation work per zoom or pan tick.
- **Oracle:** No LoAF above 50 ms during scroll on desktop; no sustained frames above the frame-time band on throttled mobile (see thresholds); scroll-linked work does not block input; viewport changes alone (zoom, pan) do not re-run layout, edge routing, or other recalculation every frame.
- **Stop:** 3 full-page scrolls per pass; stop early after two poor runs.
- **Severity:** By band in thresholds; frozen scroll > 1 s: `major`.

### mot-08 Passive listeners and layout stability while scrolling
- **Approach:** List `wheel`, `touchstart`, `touchmove`, and `scroll` listeners (DevTools Event Listeners, Lighthouse passive-listeners audit). Scroll through sticky and ScrollTrigger-pinned sections and record layout shifts. A non-passive touch listener you cannot attribute, with no touch emulation available: `not_checked` (reason `other`) naming the listener (target, type, source).
- **Oracle:** Wheel/touch listeners are passive unless they call `preventDefault()` for a stated reason; pinning adds no CLS (pin spacers sized before load); CLS stays within the "good" band of the thresholds table.
- **Stop:** Every pinned or sticky section and every global input listener.
- **Severity:** Non-passive listener causing scroll jank on mobile: `major`; pin-induced CLS in the "poor" band: `major`.

### mot-09 Idle and offscreen work
- **Approach:** Load the page, stop interacting, and sample CPU/GPU and frame activity for 30 s; then scroll the animated section out of view and switch tabs (`visibilitychange`). Check rAF loops, the GSAP ticker, Canvas/WebGL render loops, autoplay video/audio, and Lottie.
- **Oracle:** Loops pause when the element is offscreen (IntersectionObserver) or the tab is hidden; the GSAP ticker is idle without active tweens; autoplay media pauses offscreen; idle CPU is within the "good" band.
- **Stop:** Every loop or media element; 30 s idle plus one offscreen and one hidden-tab sample.
- **Severity:** Continuous full-rate rendering while idle or hidden: `major`; small offscreen loop: `minor`.

### mot-10 Rendering containment
- **Approach:** Identify long pages with heavy offscreen sections. Check for `content-visibility: auto` (with `contain-intrinsic-size`) and `contain` on independent widgets; compare rendering cost with and without in a trace.
- **Oracle:** Heavy offscreen sections skip rendering; no scrollbar jumps from missing intrinsic size; containment does not clip required overflow. `na` for short pages.
- **Stop:** Each heavy section.
- **Severity:** Missing on a page with obvious rendering cost: `minor`; layout broken by containment: `major`.

### mot-11 Mobile and low-end stability
- **Approach:** Mobile viewport (touch, device pixel ratio 2-3), CPU throttle 4x and 6x. Repeat the full scroll cycle 10 times and switch routes or open and close dialogs and panels. Playwright locators can keep detached DOM alive: confirm a suspected leak with page-driven input (`element.click()`, Escape, `close()` via `page.evaluate`) before reporting. Sample JS heap after GC, ScrollTrigger and `gsap.context()` counts (for example `ScrollTrigger.getAll().length`), DOM nodes, and listeners before and after.
- **Oracle:** Frames and heap stay within the memory-growth band; ScrollTrigger and context counts return to baseline after route changes; contexts are reverted (`ctx.revert()`); no tab crash.
- **Stop:** 10 cycles, or earlier on a clear monotonic leak (record the slope).
- **Severity:** Leak ending in crash or OOM: `critical`; growth in the "poor" band: `major`; "needs improvement": `minor`.

### mot-12 Progressive enhancement
- **Approach:** Inspect CSS for `animation-timeline`, `view-timeline`, `@container`, `:has()`, and `startViewTransition` use. Verify `@supports` or feature-detection fallbacks; test in a browser or flag setup lacking the feature and with JS animations disabled.
- **Oracle:** Without support, content is visible and usable (static or JS-driven fallback); no `opacity: 0` base state that only a timeline can reveal; View Transitions fall back to an instant update.
- **Stop:** Every use of a newer feature.
- **Severity:** Content unreachable without the feature: `major`; degraded polish only: `improvement`.

## Evidence & Findings

- Attach traces, LoAF/long-task dumps, layer screenshots, heap samples, and timing tables (raw numbers, 3 runs, environment, throttling) for every failed check; for reduced-motion failures attach before/after screenshots.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.
