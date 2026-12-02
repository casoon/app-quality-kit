---
title: Installation
description: Install the aqk CLI from a checkout and tell it where the kit lives.
order: 1
---

AQK has two parts: the `aqk` binary and the kit directory with `skills/`, `schemas/`,
`workflows/`, `scenarios/` and `adapters/`. The binary reads the kit at run time, so you keep a
checkout of the repository.

## Requirements

- Rust 1.88 or newer to build the CLI.
- Optional, reported by `aqk doctor` as `not_checked` when missing: Node.js and npm (adapters),
  FFmpeg and HyperFrames (video), `gh` (issue export), Codex or Claude Code (agent reviews).

## Install

```sh
git clone https://github.com/casoon/app-quality-kit
cd app-quality-kit
cargo install --path crates/aqk-cli
```

## Point aqk at the kit

```sh
export AQK_HOME=/path/to/app-quality-kit
```

Without `AQK_HOME`, `aqk` looks for a directory with `skills/` and `schemas/` above the current
directory and above the binary. Put the `export` into your shell profile so it works in every
project.

Check the setup in any project:

```sh
aqk doctor
```
