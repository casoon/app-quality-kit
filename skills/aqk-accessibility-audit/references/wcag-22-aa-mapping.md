# WCAG 2.2 Level A + AA mapping

Every Level A and AA success criterion (SC) of WCAG 2.2 mapped to the check that covers it. `kbd-*` checks live in `aqk-keyboard-navigation`. Level AAA is out of scope (report as `improvement` only). SC 4.1.1 Parsing was removed in 2.2.

Automation: **A** = axe-core detects part of it, **M** = manual only. axe finds roughly a third of WCAG issues, so every row still needs the manual check.

| SC | Name | Lvl | Check | Auto |
|---|---|---|---|---|
| 1.1.1 | Non-text Content | A | a11y-02, a11y-05 | A |
| 1.2.1–1.2.5 | Time-based media (captions, audio description, alternatives) | A/AA | a11y-15 (record `na` if no media) | M |
| 1.3.1 | Info and Relationships | A | a11y-02, a11y-03, a11y-18 | A |
| 1.3.2 | Meaningful Sequence | A | a11y-12 | M |
| 1.3.3 | Sensory Characteristics | A | a11y-02 | M |
| 1.3.4 | Orientation | AA | a11y-08 | M |
| 1.3.5 | Identify Input Purpose | AA | a11y-03 (autocomplete tokens) | A |
| 1.4.1 | Use of Color | A | a11y-01 | M |
| 1.4.2 | Audio Control | A | a11y-11 | M |
| 1.4.3 | Contrast (Minimum) | AA | a11y-01 | A |
| 1.4.4 | Resize Text | AA | a11y-09 | M |
| 1.4.5 | Images of Text | AA | a11y-02 | M |
| 1.4.10 | Reflow | AA | a11y-08 | M |
| 1.4.11 | Non-text Contrast | AA | a11y-01 | M |
| 1.4.12 | Text Spacing | AA | a11y-10 | M |
| 1.4.13 | Content on Hover or Focus | AA | a11y-12 | M |
| 2.1.1 | Keyboard | A | kbd-01, a11y-16, a11y-17 | M |
| 2.1.2 | No Keyboard Trap | A | kbd-03, kbd-04 | M |
| 2.1.4 | Character Key Shortcuts | A | kbd-05 | M |
| 2.2.1 | Timing Adjustable | A | a11y-11 | M |
| 2.2.2 | Pause, Stop, Hide | A | a11y-11 | M |
| 2.3.1 | Three Flashes or Below | A | a11y-11 | M |
| 2.4.1 | Bypass Blocks | A | a11y-18 | A |
| 2.4.2 | Page Titled | A | a11y-18 | A |
| 2.4.3 | Focus Order | A | a11y-12 | M |
| 2.4.4 | Link Purpose (In Context) | A | a11y-02 | A |
| 2.4.5 | Multiple Ways | AA | a11y-18 | M |
| 2.4.6 | Headings and Labels | AA | a11y-18 | M |
| 2.4.7 | Focus Visible | AA | kbd-02 | M |
| 2.4.11 | Focus Not Obscured (Minimum) | AA | a11y-07 | M |
| 2.5.1 | Pointer Gestures | A | a11y-17 | M |
| 2.5.2 | Pointer Cancellation | A | a11y-17 | M |
| 2.5.3 | Label in Name | A | a11y-02 | A |
| 2.5.4 | Motion Actuation | A | a11y-17 (`na` if no motion input) | M |
| 2.5.7 | Dragging Movements | AA | a11y-17 | M |
| 2.5.8 | Target Size (Minimum) | AA | a11y-06 | A |
| 3.1.1 | Language of Page | A | a11y-18 | A |
| 3.1.2 | Language of Parts | AA | a11y-18 | A |
| 3.2.1 | On Focus | A | a11y-03 | M |
| 3.2.2 | On Input | A | a11y-03 | M |
| 3.2.3 | Consistent Navigation | AA | a11y-18 | M |
| 3.2.4 | Consistent Identification | AA | a11y-18 | M |
| 3.2.6 | Consistent Help | A | a11y-18 | M |
| 3.3.1 | Error Identification | A | a11y-03 | M |
| 3.3.2 | Labels or Instructions | A | a11y-03 | A |
| 3.3.3 | Error Suggestion | AA | a11y-03 | M |
| 3.3.4 | Error Prevention (Legal, Financial, Data) | AA | a11y-03 | M |
| 3.3.7 | Redundant Entry | A | a11y-13 | M |
| 3.3.8 | Accessible Authentication (Minimum) | AA | a11y-14 | M |
| 4.1.2 | Name, Role, Value | A | a11y-02, a11y-15 | A |
| 4.1.3 | Status Messages | AA | a11y-04, a11y-15 | M |

## SC 2.5.8 Target Size (Minimum): exceptions

A target smaller than 24x24 CSS px passes if any of these holds. Record which one in the finding or the `passed` note:

- **Spacing:** a 24 CSS px diameter circle centred on the target's bounding box does not intersect another target or its circle.
- **Equivalent:** the same function is available through another control that is large enough.
- **Inline:** the target sits in a sentence or is constrained by the line height of surrounding text.
- **User agent control:** size is set by the browser/OS and unmodified by the author.
- **Essential:** the size is legally or functionally required. For canvas graph UIs (nodes/edges, handles, resize grips) "essential" is accepted only when a keyboard or list-based alternative covers the same action; otherwise measure and report.

## Tooling hints

- axe-core (Playwright `@axe-core/playwright`, tags `wcag2a wcag2aa wcag21a wcag21aa wcag22aa`); map impact to severity via [severity.md](severity.md).
- Screen readers: VoiceOver (macOS Safari, iOS Safari), NVDA with Firefox/Chrome (Windows). Add JAWS/TalkBack if the audience requires it.
- Contrast: 4.5:1 normal text, 3:1 large text (>= 24 px, or >= 18.66 px bold) and UI components/graphics.
