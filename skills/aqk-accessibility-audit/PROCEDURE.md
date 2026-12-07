# aqk-accessibility-audit Procedure

## Objective

Combine automated axe-core scans with manual inspection of contrast, labels, ARIA roles, focus, reflow, motion, and a screen reader pass, covering WCAG 2.2 Level AA.

References: [references/wcag-22-aa-mapping.md](references/wcag-22-aa-mapping.md) (every SC mapped to a check), [references/severity.md](references/severity.md) (incl. axe impact mapping).

## Scope and test data

- Page/screen inventory: every distinct view and every state (empty, error, dialog, menu open, loading, dark/light theme). Run per state, not only per page.
- Use demo data only. For forms, include one invalid submission per form.
- Stop criterion for the run: every inventoried view has had a11y-05 run and every manual check has been executed on the primary flows plus one view of each type; unvisited views are `not_checked`.
- Single-window and desktop apps (Tauri, Electron, canvas editors): the "views" are the window's states (panels, dialogs, selections), not routes. Checks tied to pages or routes say how they apply.
- Overlap: if the workflow also contains `aqk-keyboard-navigation` or `aqk-visual-ui-audit`, record a defect once and reference that finding id in the note of the other check instead of filing it again.

## Per-check guidance

### a11y-01 Contrast (1.4.3, 1.4.11, 1.4.1)
- **Approach:** axe `color-contrast` plus manual sampling of states axe skips (hover, focus, disabled is exempt, gradients, images, placeholder, charts, icons, borders of inputs).
- **Test data:** Both themes; text over images; focus rings; chart series; link text inside paragraphs (needs non-color cue or 3:1 to surroundings).
- **Oracle:** 4.5:1 text, 3:1 large text and UI components/graphics; information not conveyed by color alone.
- **Stop:** All text styles and component states in the design tokens checked.
- **Severity:** Body text or primary control below ratio: `major`; secondary/decorative: `minor`.

### a11y-02 Names and roles (1.1.1, 2.4.4, 2.5.3, 4.1.2, 1.3.1)
- **Approach:** Accessibility tree inspection (browser devtools); axe rules `button-name`, `link-name`, `image-alt`, `aria-*`. Check icon-only buttons, custom widgets (tabs, menus, comboboxes), and visible label vs. accessible name.
- **Oracle:** Each control has name, role, state, value; accessible name contains the visible label text; images have meaningful alt or `alt=""` when decorative; native elements preferred over ARIA.
- **Stop:** All interactive elements in the inventory.
- **Severity:** Unnamed control on a core flow: `major`/`critical` if it blocks a task; wrong role on secondary UI: `minor`.

### a11y-03 Forms and errors (1.3.1, 1.3.5, 3.2.1, 3.2.2, 3.3.1–3.3.4)
- **Approach:** For each field check label association, required/format hints, `autocomplete` tokens; submit invalid data and check error text, `aria-describedby`/`aria-invalid`, focus handling. Also submit data only the backend/model rejects (duplicate name, over the maximum length). For legal/financial/data forms check review, confirm, or undo.
- **Oracle:** Error identifies the field and says how to fix it, is attached to the field (`aria-invalid`, `aria-describedby`) and announced (a11y-04), also for errors the backend returns; no context change on focus or input without warning.
- **Stop:** Every form with one valid and one invalid submission.
- **Severity:** Errors not exposed to AT: `major`; missing autocomplete: `minor`.

### a11y-04 Status messages (4.1.3)
- **Approach:** Trigger toasts, save confirmations, validation summaries, loading/progress, live counts. Check `role=status|alert` or `aria-live`; verify with a screen reader (a11y-15).
- **Oracle:** Message announced without moving focus; `alert` only for urgent items; region exists in the DOM before content is injected. Agent check: query the live region before the trigger; a `role=status`/`aria-live` element inserted together with its text counts as `failed`.
- **Stop:** Every dynamic message type.
- **Severity:** Silent success/error of a primary action: `major`; over-announcing: `minor`.

### a11y-05 Automated axe-core scan
- **Approach:** Run axe with tags `wcag2a wcag2aa wcag21a wcag21aa wcag22aa best-practice` on each view and state; save raw JSON as evidence. In an agent session, `aqk axe serve --run <run-id>` serves the bundled axe and records each posted scan in `a11y-05` with its JSON as evidence.
- **Oracle:** No `critical` or `serious` violation, else `failed` (the rule `aqk axe serve` applies). `moderate`/`minor` violations do not fail a11y-05; record them as findings on the manual check the rule belongs to (landmarks/headings → a11y-18, names → a11y-02, contrast → a11y-01). "Incomplete" results are reviewed manually and recorded.
- **Stop:** All views and states in the inventory scanned.
- **Severity:** Use the axe impact mapping in [references/severity.md](references/severity.md); keep rule id and impact in the finding. Missing tool: `not_checked`.

### a11y-06 Target size (2.5.8)
- **Approach:** Measure bounding boxes (devtools or axe `target-size`). For targets under 24x24 CSS px check the exceptions listed in the mapping file (spacing, equivalent, inline, user agent, essential).
- **Oracle:** >= 24x24 px, or one documented exception applies. Canvas edges/handles: see a11y-16.
- **Stop:** All pointer targets, including icon buttons, table row actions, close buttons.
- **Severity:** Primary control under size without exception: `minor` (`major` on touch-first apps); AAA 44 px: `improvement`.

### a11y-07 Focus not obscured (2.4.11)
- **Approach:** Tab through each page with sticky header/footer, cookie banner, chat widget, toast open; also at 200% zoom.
- **Oracle:** The focused element is at least partially visible without scrolling by the user.
- **Stop:** All views with fixed-position overlays.
- **Severity:** Focus completely hidden on a core flow: `major`; rare overlay: `minor`.

### a11y-08 Reflow (1.4.10, 1.3.4)
- **Approach:** Viewport 1280x1024 at 400% zoom (equals 320 CSS px wide) and 256 px height for horizontal-scroll content; also rotate portrait/landscape on mobile. Desktop apps with a `minWidth` reach 320 CSS px only via zoom: test with zoom as in a11y-09 instead of skipping; no zoom = fail a11y-09 and record a11y-08 `not_checked` (`blocked_by_failure`).
- **Oracle:** No horizontal scrolling for vertical-scroll content, no loss of content or function; exceptions: data tables, maps, diagrams, code, toolbars that need two-dimensional layout.
- **Stop:** All primary views.
- **Severity:** Content/function lost or unreachable: `major`; horizontal scroll on secondary page: `minor`.

### a11y-09 Resize text (1.4.4)
- **Approach:** Browser text zoom 200% (not only page zoom), and OS text-size settings on mobile. Agent/headless: simulate 200% by halving the viewport in CSS px. Tauri/Electron: check zoom is enabled (e.g. Tauri `zoomHotkeysEnabled`, Electron View-menu `zoomIn`/`zoomOut`/`resetZoom` roles); no way to zoom = `failed` (1.4.4).
- **Oracle:** No clipped, overlapping, or hidden text and controls; all functions still usable.
- **Stop:** All primary views at 200%.
- **Severity:** Content or action lost: `major`; clipped decoration: `minor`.

### a11y-10 Text spacing (1.4.12)
- **Approach:** Apply the text-spacing bookmarklet/user stylesheet: line-height 1.5, paragraph spacing 2x font size, letter-spacing 0.12 em, word-spacing 0.16 em.
- **Oracle:** No loss of content or function (no clipping, overlap, truncation of fixed-height containers).
- **Stop:** All primary views and dialogs.
- **Severity:** Content lost: `major`; layout glitch only: `minor`.

### a11y-11 Flashing, pause, timing (2.3.1, 2.2.2, 2.2.1, 1.4.2)
- **Approach:** Identify animations, carousels, auto-updating feeds, video/audio, session timeouts. Check frequency (> 3 flashes in any one second, or flashes below the general/red flash thresholds), pause/stop/hide controls, `prefers-reduced-motion`, timeout warnings.
- **Oracle:** No flashing above threshold; motion longer than 5 s can be paused; timeouts adjustable or at least 20 h; audio that plays > 3 s can be stopped.
- **Stop:** All animated or timed elements.
- **Severity:** Seizure-risk flashing: `critical`; no pause for auto-moving content: `major`. Ignored `prefers-reduced-motion` is AAA (2.3.3): `improvement`, does not fail the check.

### a11y-12 Focus order (2.4.3, 1.3.2, 1.4.13)
- **Approach:** Tab through each view and compare order to visual and reading order; open dialogs, menus, popovers; check `tabindex > 0` and DOM reordering via CSS. Hover/focus tooltips must be dismissible, hoverable, persistent.
- **Oracle:** Order follows meaning; opening a dialog moves focus into it and closing returns it to the trigger; no focus jumps to hidden elements.
- **Stop:** Every view and each overlay type.
- **Severity:** Order that breaks a task: `major`; confusing but operable: `minor`.

### a11y-13 Redundant entry (3.3.7)
- **Approach:** Walk multi-step flows (checkout, onboarding, wizard) and look for fields asking again for data entered earlier in the same session (address, email, name).
- **Oracle:** Previously entered data is pre-filled, selectable, or reused ("same as billing"); exceptions: re-entry essential for security (password confirmation), or the data is no longer valid.
- **Stop:** Every multi-step flow completed once.
- **Severity:** Whole blocks re-entered: `major`; single field: `minor`.

### a11y-14 Accessible authentication (3.3.8)
- **Approach:** Sign in with keyboard only, with a password manager, with paste into password/OTP fields; review CAPTCHA, puzzle, memory, transcription tasks, OTP entry.
- **Oracle:** No step requires remembering, transcribing, or solving unless an alternative exists (password manager/paste allowed, magic link, passkey, copy-able OTP); object-recognition and personal-content CAPTCHAs only when an alternative exists.
- **Stop:** Each sign-in/recovery path.
- **Severity:** Paste blocked or cognitive test without alternative: `major`; with partial alternative: `minor`. `na` for apps without authentication.

### a11y-15 Screen reader pass
- **Approach:** Run the primary flows with VoiceOver (macOS + Safari; iOS if mobile) and NVDA (Windows + Firefox or Chrome). Navigate by headings, landmarks, links, forms list and by linear reading. Verify names, roles, states, live announcements, dialog focus, and table navigation.
- **Test data:** Same flows as the functional scenarios; one error state; one dynamic update.
- **Oracle:** Each step can be understood and completed audio-only; same information as the visual UI; no unlabeled or "clickable" stops.
- **Stop:** Primary flows complete per reader, or first blocker found (record it, then continue with the next flow). Reader not available: `not_checked`, never `passed`.
- **Severity:** Task cannot be completed: `critical`; wrong/missing announcement on core control: `major`; verbosity or order quirks: `minor`.

### a11y-16 Canvas and graph UIs (nodes and edges)
- **Approach:** For canvas, SVG, or WebGL editors (node graphs, diagrams, maps): Tab/arrow into the canvas, move between nodes and edges, open detail with Enter, activate with Space, delete/move with keyboard, escape out. Inspect for an accessibility tree representation (ARIA roles, `aria-label` per node, hidden DOM mirror or list view).
- **Test data:** Graph with 1, 5, and 50 nodes including edges and one selected/connected state.
- **Oracle:** Every node and edge is reachable and operable without a pointer, has a name and state (selected, connected-to), shows a visible focus indicator (3:1 against background), and focus is never trapped; an equivalent list/table view is acceptable. Edge handles smaller than 24 px need that alternative (see 2.5.8 "essential" note). Keyboard moves and edits persist exactly like pointer ones: after the keyboard action trigger a re-render (select another element, open a dialog, reload) and compare.
- **Stop:** All node/edge actions available by pointer have been tried by keyboard.
- **Severity:** No keyboard access to core canvas actions: `critical`/`major`; no focus ring or name on nodes: `major`; missing shortcuts help: `minor`.

### a11y-17 Dragging and gestures (2.5.7, 2.5.1, 2.5.2, 2.5.4, 2.1.1)
- **Approach:** List every drag, swipe, pinch, path, and shake interaction; try the same outcome with single clicks/taps, buttons, or keyboard. After the alternative, trigger a re-render (select another element, open a dialog, reload) and compare with the result of the pointer action.
- **Oracle:** A single-pointer or keyboard alternative exists and its result persists exactly like the pointer action's; pointer-down alone does not trigger irreversible actions (up-event or undo).
- **Stop:** Every gesture in the inventory.
- **Severity:** No alternative for a core action: `major`; secondary: `minor`.

### a11y-18 Structure, language, consistent help (3.1.1, 3.1.2, 2.4.1, 2.4.2, 2.4.5, 2.4.6, 3.2.3, 3.2.4, 3.2.6, 1.3.1)
- **Approach:** Check `lang` on the document and on foreign-language passages, unique descriptive titles per view, one `h1`, no skipped heading levels, landmarks, skip link, multiple ways to find content, same position for help/contact across pages, identical components named identically.
- **Oracle:** Structure conveyed by markup matches visual structure; titles change with the view (also in SPAs). Titles per view apply only when the app has navigable views/routes; a single-window desktop app whose window title is the app name meets 2.4.2.
- **Stop:** All views in the inventory.
- **Severity:** Missing `lang` or title: `minor` (`major` on SPA where title never changes); help placement inconsistency: `minor`.

## Evidence & Findings

- Capture screenshots, axe JSON, accessibility-tree dumps, or screen reader transcripts for every failed check.
- Classify severity with [references/severity.md](references/severity.md) (`critical` P0, `major` P1, `minor` P2, `improvement` P3).
- Never mark a finding fixed without re-executing the check in a new run.
