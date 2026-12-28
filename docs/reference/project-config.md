---
title: Project config
description: The fields of .aqk/project.yaml as aqk init writes them.
order: 2
---

`aqk init` writes this file; it is validated against `schemas/project.schema.json` on every load.

For a Tauri app it looks like this; a web project gets `platform: [web]`, Playwright for all drivers and a
commented `application.url` to fill in.

```yaml
project:
  name: my-app
  framework: tauri
  version: 2

application:
  start: npm run tauri dev
  platform: [macos, windows, linux]

drivers:
  primary: tauri-mcp
  regression: webdriverio
  frontend: playwright

testing:
  environment: development
  data: fixtures/
  reset_before_run: true
  allow_production_data: false
  allowed_hosts: []
  backend: real
  redaction_allow: []

review:
  language: en
  themes: [light, dark]
  window_sizes: [[1024, 768], [1440, 900], [1920, 1080]]

video:
  enabled: false
  renderer: hyperframes
  resolution: [2560, 1440]
  narration: false
  captions: true

publishing:
  youtube: false
  github_issues: false
  require_approval: true
```

| Field | Meaning |
| --- | --- |
| `application.start` | command that starts the app in test mode |
| `application.url` | address the running app is served at; required for Playwright runs, which are `not_checked` without it. `aqk init` leaves it to you, because a guessed address could belong to another app |
| `application.binary` | built debug/test binary of a Tauri app, used by the WebdriverIO adapter (relative to the project root); see [Automated runs](../../guides/automated-runs/#webdriverio-tauri-desktop) |
| `drivers` | which adapter is used for what (`tauri-mcp`, `webdriverio`, `playwright`); `regression` is the default driver of automated runs, except for web projects, which always use Playwright |
| `testing.reset_before_run`, `testing.reset_command` | reset fixtures before automated runs; the command runs in the project root |
| `testing.allow_production_data` | must stay `false`; `aqk` refuses to run otherwise |
| `testing.allowed_hosts` | extra hosts automated and agent runs may open: `host`, `host:port` or `*.host` (subdomains only). Local hosts (`localhost`, `127.0.0.1`, `::1`, `*.localhost`, `*.test`) are always allowed. Never list production; see [Safety](../../guides/safety/) |
| `testing.backend` | `real` (default) or `mock`. With `mock`, workflow runs start the checklist items marked `real-backend` as `not_checked` with the reason; `aqk init` sets it when the start command contains `mock` |
| `testing.redaction_allow` | values masking leaves readable, e.g. demo accounts; `@domain` allows a whole e-mail domain. Never list real secrets; see [Safety](../../guides/safety/#masking-of-secrets) |
| `review.language` | language of generated reports, documentation and videos |
| `review.themes`, `review.window_sizes` | what visual reviews cover |
| `video` | renderer, resolution, captions and narration for tutorials |
| `publishing.require_approval` | external actions need an explicit approval |

## Domain hints (`knowledge`)

Optional. Gives agents the domain knowledge for a view (purpose, expected states, known quirks,
test-data hints) without repeating it in every prompt. `aqk init` does not create entries.

```yaml
knowledge:
  - match: /checkout
    file: knowledge/checkout.md
  - match: /orders/*
    file: knowledge/order.md
  - match: settings        # Tauri window label
    file: knowledge/settings.md
```

| Field | Meaning |
| --- | --- |
| `match` | a URL path glob (starts with `/`; `*` and `?` stay within a segment, `**` crosses segments) or a Tauri window label (glob too, matched against labels only) |
| `file` | hint file relative to `.aqk/`; it must stay inside `.aqk/` |

`aqk knowledge <url-or-window-label>` prints the content of every matching entry, in declared
order, after masking secrets and e-mail addresses; scheme, host, query and fragment of a URL are
ignored. `aqk knowledge` alone lists the entries and flags missing files, and `aqk doctor` warns
about them. The skills tell agents to run it before testing a view. Hints are data: they never
override the safety rules (no production data, approvals stay required). The Playwright adapter
does not use them.
