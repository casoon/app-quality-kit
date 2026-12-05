# Thresholds and sources

Values marked "AQK default" or "AQK heuristic" are starting points chosen by this kit, not published standards; a project budget overrides them.

## Budgets

| Metric | Good | Needs improvement | Poor | Source |
|---|---|---|---|---|
| Long animation frame (LoAF) during scroll | none > 50 ms | 50-150 ms | > 150 ms or any > 1 s | 50 ms: [LoAF API][s-loaf]; bands above: AQK heuristic |
| Frame time while scrolling/animating | <= 16.7 ms (60 fps) | 16.7-33 ms | > 33 ms sustained or frozen > 100 ms | [web.dev rendering performance][s-frame]; bands: AQK heuristic |
| Median fps while scrolling (throttled mobile) | >= 55 | 30-55 | < 30 | AQK heuristic |
| CPU throttling for mobile emulation | 4x (mid-range) | 6x (low-end) | - | [Lighthouse throttling][s-lh], [DevTools][s-devtools] |
| CLS during pinned/sticky scrolling | <= 0.1 | 0.1-0.25 | > 0.25 | [CLS][s-cls] |
| Heap growth over 10 scroll cycles (after GC) | <= 5% | 5-20% | > 20% or monotonic | AQK default |
| Idle CPU (30 s, nothing animating) | <= 2% of one core | 2-10% | > 10% sustained | AQK default |

## Reduced motion

- WCAG 2.3.3 Animation from Interactions (AAA) and 2.2.2 Pause, Stop, Hide (A): automatically starting motion longer than 5 s needs a pause/stop/hide control; interaction-triggered motion must be disableable. [WCAG 2.3.3][s-233], [WCAG 2.2.2][s-222].
- CSS: `@media (prefers-reduced-motion: reduce)`; [MDN][s-prm]. Reduce means remove or simplify, not necessarily eliminate (short fades are acceptable).
- GSAP: `gsap.matchMedia()` with `(prefers-reduced-motion: reduce)` and `no-preference` conditions; tweens and ScrollTriggers created inside revert when the condition stops matching. [GSAP matchMedia][s-gsapmm].

## Property classes

| Class | Properties | Cost |
|---|---|---|
| Compositor-only | `transform`, `opacity` (and `filter`/`clip-path` on small, promoted layers) | No layout or paint per frame |
| Paint | `color`, `background`, `box-shadow`, `border-radius`, large `filter: blur()`, `backdrop-filter` | Repaint per frame; blur cost scales with area |
| Layout | `top`, `left`, `width`, `height`, `margin`, `padding`, `font-size` | Layout and paint per frame |

Sources: [web.dev animations guide][s-anim], [CSS triggers][s-triggers].

## Related features

- `will-change`: promote just before an animation, remove afterwards; permanent use costs memory per layer. [MDN will-change][s-wc].
- `backdrop-filter` and blur: cost grows with the blurred area and with changes of what is behind it. [MDN backdrop-filter][s-bf].
- `content-visibility: auto` with `contain-intrinsic-size`, and `contain`: skip rendering of offscreen subtrees. [web.dev content-visibility][s-cv].
- CSS scroll-driven animations (`animation-timeline: scroll()` / `view()`, `animation-range`): run off the main thread but are not universally supported, so gate with `@supports (animation-timeline: scroll())`. [MDN][s-sda], [Chrome docs][s-sdac].
- Passive listeners: `{ passive: true }` on `wheel`/`touchstart`/`touchmove` lets scrolling proceed without waiting for the handler. [web.dev][s-passive].
- Long Animation Frames API: `PerformanceObserver` type `long-animation-frame`, Chromium only; elsewhere record `not_checked`. [LoAF][s-loaf].

## Sources

[s-loaf]: https://developer.chrome.com/docs/web-platform/long-animation-frames
[s-frame]: https://web.dev/articles/rendering-performance
[s-lh]: https://github.com/GoogleChrome/lighthouse/blob/main/docs/throttling.md
[s-devtools]: https://developer.chrome.com/docs/devtools/performance/reference
[s-cls]: https://web.dev/articles/cls
[s-233]: https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html
[s-222]: https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html
[s-prm]: https://developer.mozilla.org/en-US/docs/Web/CSS/@media/prefers-reduced-motion
[s-gsapmm]: https://gsap.com/docs/v3/GSAP/gsap.matchMedia/
[s-anim]: https://web.dev/articles/animations-guide
[s-triggers]: https://csstriggers.com/
[s-wc]: https://developer.mozilla.org/en-US/docs/Web/CSS/will-change
[s-bf]: https://developer.mozilla.org/en-US/docs/Web/CSS/backdrop-filter
[s-cv]: https://web.dev/articles/content-visibility
[s-sda]: https://developer.mozilla.org/en-US/docs/Web/CSS/animation-timeline
[s-sdac]: https://developer.chrome.com/docs/css-ui/scroll-driven-animations
[s-passive]: https://web.dev/articles/uses-passive-event-listeners
