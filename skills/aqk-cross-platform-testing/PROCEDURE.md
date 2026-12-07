# aqk-cross-platform-testing Procedure

## Prerequisites

- Access to each target OS from `.aqk/project.yaml` (real machines or VMs). Agent mode (`tauri-mcp`/`playwright`) usually covers only the host OS; record other OSes as `not_checked` or have the user run the manual checklist there. `xplat-06` runs on a single host.
- Same build/commit and same demo fixtures on every OS. Note OS version, scale factor, and display per run.

## Checks

### xplat-01 Shortcut conventions
- **How:** From the app's menus/docs trigger each shortcut: save, open, new, undo/redo, copy/paste, find, preferences, quit, close window. macOS expects `Cmd`, Windows/Linux `Ctrl`; quit/preferences follow platform norms (`Cmd+Q`/`Cmd+,` vs `Alt+F4`/`Ctrl+Q`).
- **Expected:** The platform's modifier works; the foreign one triggers no different action (accepting both for the same action is fine); menu items show the platform's notation.
- **Stop:** After each shortcut was tried once per OS.
- **Severity:** Core shortcut (copy/paste/save) broken = `major`; non-standard modifier on a secondary action = `minor`.

### xplat-02 Native chrome and dialogs
- **How:** Compare menu bar (macOS global vs in-window), title bar/window controls, open/save dialogs, notifications, context menus. Save a file with a name containing a space and a non-ASCII character; open it again; cancel a dialog once.
- **Expected:** Native dialogs are used and return correct paths; window controls behave natively (maximize, fullscreen, close-quits-or-hides).
- **Stop:** One pass per OS; intentional differences go to xplat-05.
- **Severity:** Dialog unusable or wrong path returned = `major`; looks non-native but works = `minor`.

### xplat-03 Paths and line endings
- **Data:** Paths with spaces, non-ASCII (`Ünï/日本`), a long path (>200 chars; Windows `MAX_PATH`), a hidden file, one CRLF and one LF file, a case-only duplicate (`a.txt`/`A.txt`), a second drive/volume.
- **How:** Import/export these files and save then reopen in the app; compare results byte-wise with the originals and across OSes.
- **Expected:** Content is byte-identical after a round trip unless conversion is documented; no separator errors; the same input gives the same result on every OS.
- **Stop:** Every data item run once per OS; on the first data-loss case record it and stop that item.
- **Severity:** Corruption or lost file = `critical`; import failure for a valid path = `major`; cosmetic path display = `minor`.

### xplat-04 High-DPI and scaling
- **How:** Check 100%, 150%, 200% (plus fractional 125%/175% on Windows/Linux), Retina vs. non-Retina, and moving the window between monitors of different scale if available. Zoom screenshots on text, icons, 1px borders.
- **Expected:** No blurry text or icons, no clipped or overlapping controls, consistent spacing, no layout jump on monitor change.
- **Stop:** Each scale factor once per OS.
- **Severity:** Clipped/unusable controls = `major`; blurry assets = `minor`.

### xplat-05 Differences documented
- **How:** Collect deviations from 01-04 and 06 in a table (area, macOS, Windows, Linux, intentional?). Check docs or ask the user whether each is intended. Without access to every OS, a partial table from docs and config is allowed; mark rows not observed on that OS as "unverified".
- **Expected:** Every difference is either an `AQK-XXXX` finding or listed as expected with a reason; none stays undecided.
- **Stop:** When no row is "unknown" ("unverified" rows count as residual risk, not as passed).
- **Severity:** An unintended difference takes the severity of the check that found it.

### xplat-06 Static platform review
- **How:** Read source and build config against `application.platform`: path handling (`canonicalize` returning the Windows `\\?\` verbatim prefix, hard-coded separators, case-sensitive comparisons), `cfg(target_os)` branches missing a declared OS, `metaKey`/`ctrlKey` handling, bundle targets and the CI build matrix vs the declared platforms, font stacks without a fallback per OS, and webview engine differences (WKWebView on macOS, WebView2 on Windows, WebKitGTK on Linux: Clipboard API, `<dialog>`, WASM, CSS features).
- **Expected:** Every declared platform is built, has a code path, and uses only APIs its webview supports; no path or modifier logic assumes one OS.
- **Stop:** One pass over the platform-relevant files (path, shortcut, bundle, CI, font, and webview-API usage).
- **Severity:** Declared platform not built, or a code path that breaks a core flow on one OS = `major`; cosmetic or secondary-feature difference = `minor`.

## Recording Results

- Record per OS; a check passes only if it passed on every tested OS. Untested OSes: `not_checked`. A finding derived from source for an untested OS may be linked to that `not_checked` check; its title ends with "(from source)".
- Severity: `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3). Attach screenshots with OS and scale noted.
