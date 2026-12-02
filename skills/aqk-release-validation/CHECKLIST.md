# aqk-release-validation Checklist

- [ ] `rel-01` Zero open critical (P0) findings exist in the latest run
- [ ] `rel-02` Zero open major (P1) findings exist in the latest run
- [ ] `rel-03` No Tauri MCP or WebDriver test bridges are bundled in production release builds
- [ ] `rel-04` All required regression checks ran and passed on the exact release commit
- [ ] `rel-05` Changelog, version metadata, and documentation match the tested state
- [ ] `rel-06` Every finding marked fixed was re-verified by a fresh run
