# AGENTS.md

Instructions for AI coding and QA agents working in `app-quality-kit` (AQK).

## Naming & Conventions

- Project name: **App Quality Kit (AQK)**, CLI: `aqk`, crates: `aqk-core`, `aqk-report`, `aqk-cli`, project directory: `.aqk/`, finding IDs: `AQK-0001`.
- All skills use the `aqk-` prefix (e.g., `aqk-usability-review`) to avoid collisions when installed into `.agents/skills/` or `.claude/skills/`.
- Code, documentation, and CLI text are in **English**. Generated reports, documentation, and videos follow `review.language` from `.aqk/project.yaml`.

## Architecture Rules

- **Separation of concerns**: Skills define *what* and *how* to evaluate; Adapters interact with the app; Scenarios define concrete user workflows; Reporter formats findings and metrics.
- **No duplicate procedures**: Each skill defines its procedure once in `PROCEDURE.md` and manual steps in `CHECKLIST.md`; `SKILL.md` references them instead of duplicating content.
- **Keep JS/TS ecosystems native**: Playwright and WebdriverIO adapters stay in TypeScript/JavaScript; do not reimplement them in Rust.
- **Severity scale**: Use `critical`, `major`, `minor`, `improvement` in data/schemas; map to `P0`–`P3` only in human-facing display.

## Quality & Safety Rules

1. **Never fabricate pass results**: Missing tools or skipped checks must be recorded as `not_checked`.
2. **Never mark a finding fixed without re-verification**: Re-run the check after a code change and record the new run.
3. **Never weaken assertions** to make a failing app pass.
4. **Never use production data** (`allow_production_data: false` default) or record secrets/PII.
5. **Never publish externally** (GitHub Issues, YouTube) without explicit user approval.

## Local Checks

Before committing changes:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The project page lives in `site/` (Astro, `@casoon/pages-theme`) and reads its documentation from `docs/`. After changing either:

```bash
cd site && pnpm build && pnpm astro check
```
