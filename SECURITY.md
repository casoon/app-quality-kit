# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in App Quality Kit (AQK), please report it privately via [GitHub Security Advisories](https://github.com/casoon/app-quality-kit/security/advisories/new) rather than opening a public issue.

We will acknowledge receipt within 72 hours and provide a timeline for remediation.

## Operational Security Guidelines

App Quality Kit interacts with running applications, test fixtures, and screen recordings. Users must follow these safeguards:

1. **Test Environments Only**: Never run AQK against production environments or customer data. `testing.allow_production_data` defaults to `false`.
2. **No Test Bridges in Production**: Ensure Tauri MCP bridges and WebDriver endpoints are strictly gated behind development/test feature flags and excluded from production releases.
3. **No Secrets or PII in Artifacts**: Never include credentials, API tokens, or personal data in fixtures, screenshots, recordings, or quality reports.
4. **Approval Gates**: External actions (creating GitHub Issues, publishing videos) require explicit approval (`publishing.require_approval: true`).
