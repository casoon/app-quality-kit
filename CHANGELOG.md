# Changelog

All notable changes to App Quality Kit (AQK) are listed here. AQK follows
[Semantic Versioning](https://semver.org/): while the version is 0.x, a minor release may change
schemas and CLI behaviour.

## [Unreleased]

## [0.1.1] - 2026-12-02

### Changed

- **Checklists:** each skill's `CHECKLIST.md` is the only copy; the duplicated usability, visual, accessibility and release checklists in `checklists/` are gone, and `aqk-release-validation` gained `rel-06` (fixed findings re-verified). Item IDs are now unique across the kit.
- **Contributors:** smoke tests cover `aqk` argument parsing and exit codes; CI type-checks and builds the documentation site on every pull request.

### Fixed

- **CLI:** tool detection (`node`, `ffmpeg`) and the fixture reset command work on Windows; they no longer depend on `which` and `sh`.

## [0.1.0] - 2026-12-02

### Added

- **Skills:** 19 `aqk-*` skills (accessibility against WCAG 2.2 AA), each with `SKILL.md`, `CHECKLIST.md` and `PROCEDURE.md`, plus standalone manual checklists under `checklists/`.
- **Schemas:** JSON Schemas for `project`, `scenario`, `finding`, `run` and `workflow`; every file the CLI reads or writes is validated against them.
- **Workflows:** 10 YAML workflow profiles, from `quick-review` to `release-review` and `tutorial-production`.
- **Scenarios:** templates for navigation, forms, CRUD and desktop window behaviour.
- **CLI:** `aqk` with an interactive menu and the commands `init`, `doctor`, `install`, `skills`, `review`, `scenario`, `workflow`, `video`, `report`, `release check` and `issues export`.
- **CLI:** `aqk install --agent codex|claude [--global]` copies the skills into `.agents/skills/` or `.claude/skills/`.
- **Doctor:** detects missing tools as `not_checked` and blocks when a Tauri MCP bridge is a regular production dependency.
- **Reports:** Markdown, HTML and JSON reports with pass rates over executed checks only, run comparison and a release gate that blocks on open P0/P1 findings.
- **Issues:** export of confirmed findings to GitHub Issues via `gh`, only with `--approve`.
- **Video:** tutorial bundle (interaction trace, VTT/SRT captions, documentation, YouTube metadata, schema.org `VideoObject`) generated only from a fully verified scenario run; FFmpeg encodes a supplied recording, `adapters/hyperframes/render-tutorial.mjs` composes it with HyperFrames.
- **Adapters:** `tauri-mcp`, `manual` and `computer-use` guides; WebdriverIO and Playwright bridges for automated runs (preview: they record every step as `not_checked` until live execution lands).
