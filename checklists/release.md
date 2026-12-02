# Release Validation Checklist

- [ ] `rel-01` Zero open critical (`P0`) findings in the latest quality run
- [ ] `rel-02` Zero open major (`P1`) findings in the latest quality run
- [ ] `rel-03` All required regression scenarios pass on the target release commit
- [ ] `rel-04` No debug, Tauri MCP, or WebDriver test bridges are bundled in release artifacts
- [ ] `rel-05` Release version, changelog, and documentation reflect the tested state
- [ ] `rel-06` All previously fixed findings have been re-verified by a fresh run
