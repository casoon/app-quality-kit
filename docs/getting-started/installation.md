---
title: Installation
description: Install the aqk binary from a release, or build it from source.
order: 1
---

`aqk` is one binary. It carries the skills, schemas, workflows and scenarios, so a downloaded
binary works without a checkout of the repository.

## Requirements

- None for the release binary.
- Rust 1.88 or newer if you build from source.
- Optional, reported by `aqk doctor` as `not_checked` when missing: Node.js and npm (adapters),
  FFmpeg and HyperFrames (video), `gh` (issue export), Codex or Claude Code (agent reviews).

## Install from a release

Download the archive for your platform from the
[latest release](https://github.com/casoon/app-quality-kit/releases/latest):

| Platform | Archive |
|---|---|
| macOS, Apple silicon | `aqk-vX.Y.Z-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `aqk-vX.Y.Z-x86_64-apple-darwin.tar.gz` |
| Linux x86_64 (static) | `aqk-vX.Y.Z-x86_64-unknown-linux-musl.tar.gz` |
| Windows x86_64 | `aqk-vX.Y.Z-x86_64-pc-windows-msvc.zip` |

Unpack it and put `aqk` on your `PATH`.

### Verify the download

Official binaries come only from the GitHub releases of `casoon/app-quality-kit`, built there by
the release workflow, never on a developer machine. To verify a download by hand, check the hash
and the signed build provenance:

```sh
shasum -a 256 -c aqk-vX.Y.Z-<target>.tar.gz.sha256
gh attestation verify aqk-vX.Y.Z-<target>.tar.gz --repo casoon/app-quality-kit
```

`SHA256SUMS` in the release lists all archives.

## Build from source

```sh
git clone https://github.com/casoon/app-quality-kit
cd app-quality-kit
cargo install --path crates/aqk-cli
```

The skills, schemas, workflows and scenarios are embedded at build time.

## Install the skills

In the project you want to review, or with `--global` for all projects:

```sh
aqk install --agent claude   # .claude/skills/aqk-*
aqk install --agent codex    # .agents/skills/aqk-*
aqk install --agent cursor   # .cursor/skills/aqk-*
aqk install --agent gemini   # .gemini/skills/aqk-*
aqk install --agent agents   # .agents/skills/aqk-* (same as codex)
```

## Kit directory and adapters

The embedded kit is written once to a cache directory (`$XDG_CACHE_HOME/aqk`, else
`~/.cache/aqk`, on Windows `%LOCALAPPDATA%\aqk`) when a command needs files on disk.

A kit directory on disk takes precedence, so edits to skills take effect without rebuilding:

```sh
export AQK_HOME=/path/to/app-quality-kit
```

Without `AQK_HOME`, `aqk` also looks for a directory with `skills/` and `schemas/` above the
current directory and above the binary. Set `AQK_EMBEDDED_ONLY=1` to ignore all of these and use
the embedded kit only.

The Playwright and WebdriverIO adapter scripts (`adapters/playwright/`, `adapters/webdriverio/`) are
embedded too and extracted to the same cache directory, so `aqk scenario run --automated` works
with the standalone binary. Their npm dependencies are not bundled: install them once in the
extracted adapter directory, which `aqk doctor` prints (set the driver in `drivers` of
`.aqk/project.yaml` first), for example:

```sh
cd ~/.cache/aqk/kit-<version>-<hash>/adapters/playwright
npm install && npx playwright install chromium
```

With `AQK_HOME` (or a checkout above the current directory) the adapters come from that
directory instead, and the dependencies are installed there (`cd $AQK_HOME/adapters/playwright`).
The extracted directory is per aqk version; after an upgrade `aqk doctor` points to the new one.
Until the dependencies are installed, automated runs record every check as `not_checked`.

Check the setup in any project:

```sh
aqk doctor
```
