# aqk-cross-platform-testing Procedure

## Objective

Compare window chrome, shortcuts, file paths, DPI scaling, and font rendering across target OSes.

## Execution Steps

1. Verify `xplat-01`: Keyboard shortcuts follow OS conventions (Cmd on macOS, Ctrl on Windows/Linux)
2. Verify `xplat-02`: Native menus, title bars, and file dialogs behave consistently per platform
3. Verify `xplat-03`: File paths and line endings work identically across platforms
4. Verify `xplat-04`: High-DPI / fractional scaling renders crisp text and balanced layouts
5. Verify `xplat-05`: Platform-specific differences are documented as findings or expected notes

## Evidence & Findings

- Capture screenshots or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
