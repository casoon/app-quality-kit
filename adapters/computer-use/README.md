# Computer Use Adapter (`computer-use`)

Visual desktop interaction adapter for native OS dialogs and surfaces that cannot be driven via WebDriver or DOM bridges (e.g., native file pickers, system tray menus).

## Safety Rules

- Run strictly in isolated test sessions with demo data only.
- Never allow access to password managers, personal accounts, or production data.
- Capture screenshots before and after each action for reproducibility.
