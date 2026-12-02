# Visual UI Audit Procedure

## Steps

1. Review each core screen in every configured theme (`light`, `dark`, `high-contrast`).
2. Resize the application window to each configured size in `.aqk/project.yaml` (e.g., `1024x768`, `1440x900`, `1920x1080`).
3. Inspect:
   - Typography hierarchy, font sizes, line height, and text truncation/overflow
   - Consistent padding, margins, grid alignment, and icon sizing
   - Color contrast of text, borders, badges, and disabled states in both light and dark modes
   - Empty states, loading skeletons, and long-text stress cases
   - Absence of overlapping elements, horizontal scrollbars, or clipped dialogs
4. Capture evidence screenshots for every visual defect found.
