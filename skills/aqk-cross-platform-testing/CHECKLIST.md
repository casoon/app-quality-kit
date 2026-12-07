# aqk-cross-platform-testing Checklist

- [ ] `xplat-01` Keyboard shortcuts follow OS conventions (Cmd on macOS, Ctrl on Windows/Linux)
- [ ] `xplat-02` Native menus, title bars, and file dialogs behave consistently per platform
- [ ] `xplat-03` File paths and line endings work identically across platforms
- [ ] `xplat-04` High-DPI / fractional scaling renders crisp text and balanced layouts
- [ ] `xplat-05` Platform-specific differences are documented as findings or expected notes
- [ ] `xplat-06` Static platform review: path handling, `cfg(target_os)` code, modifier handling, bundle targets and CI matrix, font stacks, and webview engine differences fit every declared platform
