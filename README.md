# App Quality Kit (AQK)

Reusable review procedures, agent skills and a Rust CLI for testing, usability, visual QA,
accessibility, documentation and tutorial videos of desktop apps (**Tauri v2**), web apps and
interactive, animation-heavy websites (GSAP, CSS scroll-driven animations, mobile and desktop
rendering budgets). Usable for any web or desktop application.

> Test it. Experience it. Document it.

**Documentation:** <https://casoon.github.io/app-quality-kit/>

## Why AQK?

Asking an AI agent directly to "test the app" works for a quick spot-check, but it rarely gives
you repeatable quality assurance. Every prompt checks slightly different things, skipped areas
disappear into a prose summary, and there is no consistent record you can compare across
releases.

AQK is built for workflows where AI helps with volume and automation, while testing stays on
**fixed, controlled rails**:

- **Fixed criteria instead of ad-hoc prompts:** Procedures, checklists and scenarios live in your
  repository as versioned files, so every run checks the same items with the same IDs.
- **Verifiable results instead of prose:** Runs are stored as schema-validated `run.json` files
  where skipped checks stay `not_checked` and the release gate decides on recorded evidence.
- **Human control by design:** Agents can execute reviews within these guardrails, or you can run
  the exact same checklists manually without any AI at all.

## What you get

- **20 `aqk-*` skills** for Codex, Claude Code, Cursor, Gemini CLI and other agents. Each skill defines its procedure
  once (`PROCEDURE.md`) and its manual checklist once (`CHECKLIST.md`), so humans and agents check
  against the same standard.
- **`aqk` CLI** for guided manual reviews, scenario runs, reports (`report.md`, `report.html` with
  visual evidence gallery, `report.json`, `report.sarif`, `pr-comment.md`), trend reports with
  flaky-check detection, a release gate, focused finding retests (`aqk run finding retest`),
  eval summaries (`aqk eval summary`) and approval-gated GitHub Issue export. Every run is stored
  as schema-validated JSON in `.aqk/runs/`.
- **Workflows, scenarios, checklists and templates** you can use without any AI at all.
- **Tutorial bundles** (captions, trace, documentation, YouTube metadata) generated only from
  scenario runs in which every step was verified.

Automated runs use the **Playwright** adapter: scenarios run live in Chromium against your app,
with axe-core scans, visual baselines (with ignore regions for clocks or cursors), fixtures and an
optional video recording. For animation-heavy
sites it also emulates reduced motion, CPU throttling and mobile viewports and checks rendering,
idle and compositor budgets (skill `aqk-motion-rendering-audit`, workflow `web-experience-review`).
Steps a browser cannot perform stay `not_checked`. The **WebdriverIO** adapter (Tauri desktop,
embedded WebDriver) runs the same scenarios live in a debug build of your app, including
`restart_app`/`persisted_after_restart` (the adapter restarts the app process itself), replays the
verified step cache and can record the app content for tutorial videos. It is verified against a
real Tauri v2 debug app on macOS, Linux and Windows.

## Quick start

Download the archive for your platform from the
[latest release](https://github.com/casoon/app-quality-kit/releases/latest) (macOS arm64 and
x86_64, Linux x86_64, Windows x86_64), unpack it and put `aqk` on your `PATH`. The binary carries
the skills, schemas, workflows and scenarios, so it needs no checkout.

Or build it from source:

```bash
git clone https://github.com/casoon/app-quality-kit
cd app-quality-kit
cargo install --path crates/aqk-cli
```

The Playwright and WebdriverIO adapter scripts are embedded too; only their npm dependencies are
installed once (`aqk doctor --fix` installs them for configured adapters, and `aqk doctor` names the
directory). Setting `AQK_HOME` to a checkout makes `aqk` use that kit instead of the embedded one
(for working on skills).

### Verify the download

Official binaries come only from the GitHub releases of `casoon/app-quality-kit`, built there by
the release workflow, never on a developer machine. To verify a download by hand, check the hash
and the signed build provenance:

```bash
shasum -a 256 -c aqk-vX.Y.Z-<target>.tar.gz.sha256
gh attestation verify aqk-vX.Y.Z-<target>.tar.gz --repo casoon/app-quality-kit
```

`SHA256SUMS` in the release lists all archives. Windows archives are `.zip`.

### First steps

In the project you want to review:

```bash
aqk init                          # creates .aqk/project.yaml and a sample scenario
aqk doctor                        # tools, safety guards, project config
aqk install --agent claude        # or: codex, cursor, gemini, agents; add --global for all projects
aqk review usability --manual     # guided checklist, saved as a run
aqk scenario run create-record --guided
aqk report latest                 # report.md, report.html, report.json, report.sarif
aqk report latest --format pr-comment  # compact Markdown summary for PR comments
aqk release check                 # exit code 1 unless the release gate is READY
```

Run `aqk` without arguments for the interactive menu.

## Principles

- Test environments and demo data only (`allow_production_data: false` is enforced).
- Tauri MCP and WebDriver bridges never ship in production builds; `aqk doctor` checks this.
- Missing tools and skipped checks are reported as `not_checked`, never as passed.
- A finding is fixed only after the check was run again, not after a code change alone.
- GitHub Issues and video publishing always need explicit approval.

## Repository layout

```text
crates/      aqk-core (models, schemas, runners), aqk-report (reports, release gate), aqk-cli (aqk)
skills/      aqk-* skills
checklists/  manual checklists without a skill (desktop, functional, security)
adapters/    tauri-mcp, webdriverio, playwright, hyperframes, manual, computer-use
workflows/   YAML workflow profiles
schemas/     JSON Schemas for project, scenario, finding, run, workflow
scenarios/   scenario templates
templates/   report, bug, documentation, video and YouTube templates
integrations/ setup notes for claude-code and codex, GitHub Action for the release gate
docs/        source of the documentation site
site/        documentation site (Astro, @casoon/pages-theme)
```

Contributor conventions and local checks: [AGENTS.md](AGENTS.md). Security: [SECURITY.md](SECURITY.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

`aqk` bundles [axe-core](https://github.com/dequelabs/axe-core) 4.14.1 (Mozilla Public License 2.0, unmodified, see [vendor/axe-core](vendor/axe-core/)).
