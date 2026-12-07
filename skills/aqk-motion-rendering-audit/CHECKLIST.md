# aqk-motion-rendering-audit Checklist

- [ ] `mot-01` With `prefers-reduced-motion: reduce`, CSS animations, transitions, and smooth scrolling stop or are simplified
- [ ] `mot-02` With `prefers-reduced-motion: reduce`, JS-driven motion (GSAP, ScrollTrigger, Canvas/WebGL, video, programmatic smooth scroll/viewport animations) is disabled or simplified, for example via `gsap.matchMedia()`
- [ ] `mot-03` With reduced motion, no content stays stuck at `opacity: 0`, `visibility: hidden`, or off-screen transforms
- [ ] `mot-04` Animations use compositor-friendly properties (`transform`, `opacity`, `clip-path`) instead of layout or paint properties
- [ ] `mot-05` `will-change` and layer promotion are used sparingly and not permanently on many elements
- [ ] `mot-06` Large `backdrop-filter` or blur filters are not applied over scrolling or animated areas
- [ ] `mot-07` Scrolling (on canvas apps: zoom, pan, drag) produces no long animation frames (> 50 ms) and no sustained dropped frames, also at data extremes
- [ ] `mot-08` Scroll, wheel, and touch listeners are passive, and sticky or pinned sections cause no layout shift
- [ ] `mot-09` Idle and offscreen pages stop animation loops (rAF, GSAP ticker, Canvas/WebGL) and pause autoplay media when hidden
- [ ] `mot-10` Heavy offscreen sections are skipped by rendering via `content-visibility: auto` or `contain`
- [ ] `mot-11` Repeated scroll cycles on a throttled CPU and mobile viewport keep frames and JS heap stable, with no leaked `gsap.context()` or ScrollTrigger instances
- [ ] `mot-12` Newer features (`animation-timeline`, `@container`, `:has()`, View Transitions) have `@supports` fallbacks and keep content usable without them
