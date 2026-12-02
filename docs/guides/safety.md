---
title: Safety
description: The rules AQK enforces so reviews never touch production data or ship test bridges.
order: 7
---

| Rule | How it is enforced |
| --- | --- |
| Test environments and demo data only | `aqk` refuses to load a project with `testing.allow_production_data: true` |
| No test bridges in production | `aqk doctor` fails when `tauri-plugin-mcp` or an MCP bridge is a regular dependency in `src-tauri/Cargo.toml`; it passes when the entry is `optional = true` or under `[dev-dependencies]` |
| Missing tools are not passes | tools that are not installed are `NOT CHECKED` in `aqk doctor` and `not_checked` in runs |
| No external action without approval | issue export needs `--approve`; videos are never uploaded |
| Fixed means re-checked | skills require a new run before a finding counts as fixed |

Keep credentials, tokens and personal data out of fixtures, screenshots, recordings and reports.
How to report a vulnerability in AQK itself: [SECURITY.md](https://github.com/casoon/app-quality-kit/blob/main/SECURITY.md).
