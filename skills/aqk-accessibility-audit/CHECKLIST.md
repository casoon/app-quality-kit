# aqk-accessibility-audit Checklist

- [ ] `a11y-01` Text and UI controls meet WCAG 2.2 AA contrast ratios
- [ ] `a11y-02` All interactive elements expose accessible names and proper semantic roles
- [ ] `a11y-03` Form inputs are programmatically linked to labels and error messages
- [ ] `a11y-04` Dynamic status updates and alerts are announced via ARIA live regions
- [ ] `a11y-05` Automated axe-core scan reports zero critical or serious violations
- [ ] `a11y-06` Pointer targets are at least 24×24 CSS px or have enough spacing (WCAG 2.5.8)
- [ ] `a11y-07` Focused elements are never fully hidden by sticky headers, toasts, or overlays (WCAG 2.4.11)
- [ ] `a11y-08` Content reflows at 320 CSS px width (400% zoom) without two-dimensional scrolling (WCAG 1.4.10)
- [ ] `a11y-09` Text resizes to 200% without loss of content or function (WCAG 1.4.4)
- [ ] `a11y-10` Text spacing overrides (line 1.5, paragraph 2, letter 0.12, word 0.16 em) cause no clipping or overlap (WCAG 1.4.12)
- [ ] `a11y-11` Nothing flashes more than three times per second; moving or auto-updating content can be paused (WCAG 2.3.1, 2.2.2)
- [ ] `a11y-12` Focus order is logical and preserves meaning and operability (WCAG 2.4.3)
- [ ] `a11y-13` Information already entered in the same process is auto-populated or selectable, not requested again (WCAG 3.3.7)
- [ ] `a11y-14` Authentication needs no cognitive function test; paste and password managers work (WCAG 3.3.8)
- [ ] `a11y-15` Screen reader pass (VoiceOver and NVDA) completes the primary flows with correct names, roles, states, and announcements
- [ ] `a11y-16` Canvas and graph UIs expose nodes and edges to keyboard and assistive technology with visible focus and Enter/Space actions
- [ ] `a11y-17` Drag-and-drop and path-based gestures have a single-pointer or keyboard alternative (WCAG 2.5.7, 2.1.1)
- [ ] `a11y-18` Page language, titles, headings, landmarks, and consistent help placement are provided (WCAG 3.1.1, 2.4.2, 1.3.1, 3.2.6)
