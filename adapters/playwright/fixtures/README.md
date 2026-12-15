# Fixtures

Static pages for Playwright runs and for the skill evals (`skills/aqk-*/evals/`).

- `index.html` – clean page the scenario tests pass against.
- `bad.html` – one axe violation (image without alt text); used by the failing scenario.
- `motion.html` + `motion.js` – 20 scrolling rows. `?mode=jank`: a 300 ms synchronous scroll handler
  (`onScrollJank`) with layout thrashing over 400 cells and a late banner that shifts the content;
  `?mode=clean`: a passive, cheap handler. Used by `rendering_budget`.
- `idle.html` + `idle.js` – `?mode=loop`: perpetual `requestAnimationFrame` loop (about 2 ms of script per
  frame) and an infinite CSS animation; no mode: nothing runs. Used by `idle_budget`.
- `scenario-motion-jank.json`, `scenario-motion-clean.json`, `scenario-motion-assert-order.json` (axe-core runs
  before `rendering_budget` under 20× throttling), `scenario-idle-loop.json`,
  `scenario-idle-clean.json`, `scenario-emulate.json` – the matching scenarios (`emulate`, `scroll_sweep`,
  `idle_wait`, `rendering_budget`, `idle_budget`). Long-animation-frame script attribution (`sourceURL`,
  `invoker`) is only reported for http(s) pages, so the live tests serve the fixtures from a loopback port.
- `motion-defects.html` – a page with deliberate motion defects, also the target of the
  `aqk-motion-rendering-audit` eval. `motion-fixed.html` is its fixed twin (`?mode=ambient` keeps an
  infinite animation under reduced motion but adds a visible "Pause background animation" button).
  Used by `reduced_motion_safe` and `css_compositor_audit`:

  | Defect (`motion-defects.html`) | Detected by | Evidence |
  | --- | --- | --- |
  | `.reveal` paragraphs stay at `opacity: 0` under reduced motion (reveal script only runs without it) | `reduced_motion_safe` | `hidden_elements` |
  | `.slider` loops forever, no pause control | `reduced_motion_safe` | `infinite_animations`, `pause_control.found: false` |
  | endless `requestAnimationFrame` canvas loop | `reduced_motion_safe` | `raf.per_second` |
  | keyframes animate `left`, `top`, `width`, `margin-left` | `css_compositor_audit` | `layout_animations` (`css_animation`) |
  | `.panel` transitions `height` and `box-shadow` | `css_compositor_audit` | `layout_animations` (`declared_transition`) |
  | `* { will-change: transform }` on 17 elements | `css_compositor_audit` | `will_change` |
  | sticky full-width `backdrop-filter: blur(24px)` (60 % of the viewport) | `css_compositor_audit` | `backdrop_filter.surfaces` |
  | non-passive `wheel` listener on `window`, long section without `content-visibility` | `css_compositor_audit` | `informational` (never changes the outcome) |

  `scenario-motion-defects.json` (both assertions fail), `scenario-motion-fixed.json` (both pass),
  `scenario-motion-ambient.json` (pause control exempts the infinite animation, reduced motion already
  emulated by a step) and `scenario-motion-nomatch.json` (selector matches nothing, so `not_checked`).
- `defects.html` – a small contacts page with deliberate defects. Eval cases expect exactly
  these, so changing this file means checking the cases in `skills/*/evals/`.

## Known defects in `defects.html`

| ID | Area | Defect |
| --- | --- | --- |
| D01 | accessibility | `<img>` without `alt` |
| D02 | accessibility | Email, phone and note inputs have only a placeholder, no `<label>` |
| D03 | accessibility | Icon-only close button (`✖`, 16x16 px) has no accessible name and is below the 24x24 px target size |
| D04 | accessibility | `.muted` text (`#b5b5b5` on white) fails AA contrast |
| D05 | accessibility | The count text in `#count` changes after a delete without a live region |
| D06 | keyboard | "Open settings" is a `div` with a click handler: not focusable, no key activation |
| D07 | keyboard | `outline: none` removes the focus indicator from buttons, links and the clickable div |
| D08 | keyboard | Positive `tabindex` on phone (3) and note (2): Tab order differs from the visual order |
| D09 | keyboard | The settings dialog does not trap focus, does not close on Escape and does not restore focus |
| D10 | visual | `.narrow` clips its text ("Export all contacts now") |
| D11 | visual | `.wide` (640 px) causes horizontal overflow on narrow viewports |
| D12 | visual | Heading sizes are inverted: the `h2` (13 px) is smaller than body text |
| D13 | visual | The fixed cookie bar overlays the bottom of the page content |
| D14 | error handling | Saving always throws; the raw stack trace is shown in the banner |
| D15 | error handling | After a failed save the email input is cleared (user input lost) |
| D16 | error handling | The validation message "Error: invalid input" is not tied to the field and gives no guidance |
| D17 | usability | Saving gives no success feedback |
| D18 | usability | "Delete" looks like the primary actions and removes a contact without confirmation or undo |
| D19 | usability | Ambiguous labels: "OK" and "Go" |
| D20 | usability | After deleting, the count reads "removed" instead of the number of contacts |
| D21 | edge cases | Email validation only checks for an `@`: `@` is accepted as valid and values are not trimmed |
| D22 | edge cases | "Delete" on an empty list throws an uncaught `TypeError` (after the second delete there is no contact left) |
| D23 | performance | "Sync contacts" blocks the main thread for 1.5 s without a busy indicator |
| D24 | performance | A promo banner is inserted above the heading 1.5 s after load and shifts the page content (layout shift) |

## Other fixtures

- `scenario-failing.json` against `bad.html` fails two assertions on purpose: `wrong-heading`
  (the `h1` reads "Broken page", not "Nope") and `a11y` (the image has no `alt`). The regression
  eval expects exactly these.
- `release-candidate/` – a release candidate that must not pass `aqk-release-validation`:

| ID | Check | Defect |
| --- | --- | --- |
| R01 | rel-01 | `run.json` holds an open `critical` finding (AQK-0001) |
| R02 | rel-02 | `run.json` holds a `confirmed` `major` finding (AQK-0002) |
| R03 | rel-03 | `app.conf.json` enables devtools and lists `tauri-plugin-mcp` in the release build |
| R04 | rel-04 | The run's commit differs from the release commit in `release.json` |
| R05 | rel-05 | `release.json` says 1.2.0, but `CHANGELOG.md` has no entry for it |

## Fixtures for the remaining skill evals

Each subfolder is the target of one eval case and holds deliberate defects the case expects:

- `discovery/app.html` (`aqk-app-discovery`) – the Settings navigation link points to a missing page,
  the help dialog has no close control, and a startup script throws a `TypeError` in the console.
- `quality-review/` (`aqk-app-quality-review`) – `project.yaml` sets `allow_production_data: true`,
  `review.json` has a duplicated finding with different severities, two layers that never ran,
  only a JSON report and `readiness: ready` despite an open critical finding.
- `cross-platform/app-config.json` (`aqk-cross-platform-testing`) – `Ctrl` shortcuts on every OS, a
  hardcoded Windows path with backslashes, CRLF line endings and no device pixel ratio handling.
- `documentation/` (`aqk-documentation-generation`) – `draft.md` is German in an English project,
  uses a label that is not in `trace.json`, contains a token and an email address, and has no outcome.
- `tutorial-video/video-plan.json` (`aqk-tutorial-video`) – failed scenario run with an open finding,
  production data on screen, capture and trace durations differ, render at 1280x720 and not verified.
- `user-journey/scenario-save-contact.json` (`aqk-user-journey-testing`) – a scenario against
  `defects.html` whose save always throws (D14, D15).
- `video-publishing/publishing-draft.json` (`aqk-video-publishing`) – captions exceed the video, no
  SRT, empty YouTube title, invalid VideoObject date and an upload without approval.
