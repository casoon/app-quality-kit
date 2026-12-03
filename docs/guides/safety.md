---
title: Safety
description: The rules AQK enforces so reviews never touch production data or ship test bridges.
order: 7
---

| Rule | How it is enforced |
| --- | --- |
| Test environments and demo data only | `aqk` refuses to load a project with `testing.allow_production_data: true` |
| Network bounds | automated and agent runs only open local hosts and hosts in `testing.allowed_hosts`; see below |
| No test bridges in production | `aqk doctor` fails when `tauri-plugin-mcp` or an MCP bridge is a regular dependency in `src-tauri/Cargo.toml`; it passes when the entry is `optional = true` or under `[dev-dependencies]` |
| Missing tools are not passes | tools that are not installed are `NOT CHECKED` in `aqk doctor` and `not_checked` in runs |
| No external action without approval | issue export needs `--approve`; videos are never uploaded |
| Fixed means re-checked | skills require a new run before a finding counts as fixed |

## Network bounds

Local hosts (`localhost`, `127.0.0.1`, `::1`, `*.localhost`, `*.test`) are always allowed. Every other host the app under test lives on must be listed in `.aqk/project.yaml`:

```yaml
testing:
  allowed_hosts: [staging.example.com, "*.qa.example.com", "preview.example.com:8443"]
```

Entries are `host`, `host:port` or `*.host`; a wildcard matches subdomains only, an entry without a port matches any port. List test and staging hosts only, never production.

- `aqk doctor` reports an error when `application.url` points to a host that is neither local nor listed.
- `aqk scenario run --automated` does not start the adapter for such a URL; every check is `not_checked` with the reason.
- The Playwright adapter receives the effective list as `AQK_ALLOWED_HOSTS` and fails a `navigate` step to an absolute URL outside it. Relative paths resolve against `application.url`. Sub-resource requests (scripts, images, API calls) are not blocked.
- Agent skills open only `application.url` or listed hosts.

Keep credentials, tokens and personal data out of fixtures, screenshots, recordings and reports.

## Masking of secrets

Before text is stored, `aqk` masks e-mail addresses (`[redacted-email]`) and values that look like secrets (`[redacted]`): `Bearer` tokens, `key=value` or `key: value` pairs for `password`, `passwd`, `pwd`, `secret`, `token`, `api_key`, `apikey`, `access_key`, `client_secret` and `private_key`, JWTs, GitHub tokens, AWS access key IDs, `sk-` and `sk-ant-` API keys, Slack tokens and PEM private key blocks. The CLI prints one `Note: masked N value(s)…` line on stderr and never shows the value.

Left readable: addresses at reserved example domains (`example.com`, `example.org`, `example.net` and their subdomains, `*.example`, `*.test`, `*.invalid`, `*.localhost`), placeholder values (`<token>`, `***`, `xxx`, `${VAR}`, `$VAR`, `{{fixture.x}}`) and the values a project lists in `testing.redaction_allow`:

```yaml
testing:
  redaction_allow: ["@demo-shop.de", demo-token-123]
```

Entries are compared case-insensitively; one starting with `@` allows every address at that domain. List demo accounts and test values only, never a real secret.

Masking applies to check notes and finding text (title, expected, observed, recommendation) in every run, to notes from automated adapters, to axe notes and the string values of axe evidence JSON (`html`, `failureSummary`), and to video captions and documentation. It is pattern based and a safety net: it does not replace keeping real credentials and personal data out of the reviewed app. Screenshots, recordings and scenario files are not scanned.
How to report a vulnerability in AQK itself: [SECURITY.md](https://github.com/casoon/app-quality-kit/blob/main/SECURITY.md).
