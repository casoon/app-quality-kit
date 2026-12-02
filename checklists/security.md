# Security & QA Hygiene Checklist

- [ ] `sec-01` Testing runs strictly against test/development data (`allow_production_data: false`)
- [ ] `sec-02` Tauri MCP and WebDriver bridges are excluded from production release builds
- [ ] `sec-03` No passwords, tokens, or personal data appear in logs, screenshots, or recordings
- [ ] `sec-04` Tauri capabilities/permissions follow least privilege
- [ ] `sec-05` Network access during test runs is scoped to approved local/test endpoints
- [ ] `sec-06` External issue creation and video publishing require explicit user approval
