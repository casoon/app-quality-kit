# Visual UI Audit Procedure

## Prerequisites

- Demo fixtures only. Themes (`light`, `dark`, `high-contrast`) and window sizes (e.g. `1024x768`, `1440x900`, `1920x1080`) from `.aqk/project.yaml`.
- Manual mode: screenshot each core screen per theme and size and review at 100%. Agent mode: `playwright` (`page.screenshot`, `setViewportSize`, `colorScheme`) or `tauri-mcp` screenshots plus computed styles via DOM queries; zoom into details.
- Build the screen list from `aqk-app-discovery`; core screens = main views, forms, dialogs, settings. In single-window and canvas apps the screens are the window's states (panels, dialogs, selections, zoom levels).
- Overlap: if the workflow also contains `aqk-accessibility-audit` or `aqk-keyboard-navigation`, record a defect once and reference that finding id in the note of the other check instead of filing it again.

## Stress data

Names/titles of 1 char and of 200 chars without spaces, `Zoë 日本語 العربية 😀`, 50+ table rows, 5,000-char description, numbers like `1,234,567.89` and `-0.00`, empty and error states.

## Checks

### vis-01 Typography hierarchy
- **How:** For each screen list font family, size, weight, line height of headings, body, captions, labels (agent: `getComputedStyle`). Compare across screens.
- **Expected:** Few distinct styles (a type scale), same role = same style, clear heading levels, line height 1.4-1.6 for body text; body at least the platform default (web 14-16 px, macOS 13 px, Windows 12 px). Zoomable canvases: measure the effective size (font-size x transform scale) at the initial zoom and the smallest window size; below 9 px = `minor`.
- **Stop:** All core screens once.
- **Severity:** Unreadable or contradictory hierarchy on core screens = `major`; inconsistent sizes = `minor`.

### vis-02 Spacing and alignment
- **How:** Inspect margins/paddings between sections, form rows, cards; overlay a grid or measure with the inspector. Compare left edges and baselines.
- **Expected:** Spacing follows a scale (e.g. 4/8 px steps), equal gaps for equal relationships, aligned edges, no 1-2 px offsets.
- **Stop:** All core screens once.
- **Severity:** Misalignment that hurts comprehension = `major`; small irregularities = `minor`.

### vis-03 Themes and contrast
- **How:** Switch themes, view each core screen. Measure contrast of text, icons, borders, badges, disabled and placeholder states (agent: compute ratios, or use axe color-contrast).
- **Expected:** Body text at least 4.5:1, large text and UI components (borders of inputs, icons) at least 3:1; no unthemed white/black surfaces, unreadable shadows, or invisible controls. If the app has its own theme setting, the choice persists after restart; if it follows the system, switch `prefers-color-scheme` (or the OS theme) at runtime and check the app follows without reload.
- **Stop:** All themes x core screens; sample states (hover, disabled, error) on the main view.
- **Severity:** Unreadable text/control = `major`; just under threshold = `minor`.

### vis-04 Sizes, truncation, overlap
- **How:** Open each core screen at every configured size, then at the smallest allowed; open dialogs there too.
- **Expected:** No clipped text or buttons, no overlap, no unreachable controls, dialogs fit the window, scrolling works.
- **Stop:** All sizes x core screens.
- **Severity:** Unreachable/clipped primary action = `major`; clipped secondary text = `minor`.

### vis-05 Icons, borders, radii
- **How:** Compare icon set, sizes (e.g. 16/20/24), stroke weight, border widths/colors, corner radii across screens and components.
- **Expected:** One icon style, consistent sizes and radii per component type.
- **Stop:** One sample of each component type.
- **Severity:** Mixed styles = `minor`; broken/missing icon = `major` when it carries meaning.

### vis-06 Empty, loading, error states
- **How:** Reach each state (empty data, slow load via throttling, failed request) per core view. Make unreachable states reachable via fixture or mock (empty store, delayed or rejected backend call); if that is impossible, record `not_checked` (`other`) naming the missing state. Partial coverage is never `passed`.
- **Expected:** Designed, styled consistently with the rest, aligned, readable in all themes; no raw text, layout collapse, or flash of unstyled content.
- **Stop:** One of each state per view.
- **Severity:** Broken layout = `major`; unstyled but readable = `minor`.

### vis-07 Long content
- **How:** Enter the stress data in names, descriptions, table cells, tabs, buttons; also long unbroken strings and many rows.
- **Expected:** Text wraps or ellipsizes with the full value accessible (tooltip/detail); layout stays intact; buttons do not grow beyond their container.
- **Stop:** Each stress item once per field type.
- **Severity:** Layout break or hidden controls = `major`; ellipsis without full-value access = `minor`.

### vis-08 Overflow and layout shift
- **How:** Check for horizontal scrollbars at each size; interact (open menus, load data, toggle themes, hover) and watch the layout; agent: record CLS or compare element positions before/after.
- **Expected:** No unintended horizontal scroll; no jumping content while loading or after actions (CLS about 0.1 or less on web).
- **Stop:** Each size once; each major interaction once.
- **Severity:** Content shifts under the pointer or causes mis-clicks = `major`; slight shift = `minor`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Capture a screenshot with theme and size in the file name for every defect.
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3). Group the same defect across screens in one finding.
