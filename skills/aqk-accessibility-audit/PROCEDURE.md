# aqk-accessibility-audit Procedure

## Objective

Combine automated axe-core scans with manual inspection of contrast, labels, ARIA roles, and focus.

## Execution Steps

1. Verify `a11y-01`: Text and UI controls meet WCAG 2.2 AA contrast ratios
2. Verify `a11y-02`: All interactive elements expose accessible names and proper semantic roles
3. Verify `a11y-03`: Form inputs are programmatically linked to labels and error messages
4. Verify `a11y-04`: Dynamic status updates and alerts are announced via ARIA live regions
5. Verify `a11y-05`: Automated axe-core scan reports zero critical or serious violations
6. Verify `a11y-06`: Pointer targets are at least 24×24 CSS px or have enough spacing (WCAG 2.5.8)
7. Verify `a11y-07`: Focused elements are never fully hidden by sticky headers, toasts, or overlays (WCAG 2.4.11)

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
