# aqk-user-journey-testing Checklist

- [ ] `uj-01` All scenario preconditions and demo fixtures are established before execution
- [ ] `uj-02` Every scenario step completes without unexpected errors or blocking dialogs; a rejected/invalid step leaves a clear message and intact state
- [ ] `uj-03` All post-condition assertions pass and are verified against actual UI/data state
- [ ] `uj-04` `real-backend` Data created or modified persists cleanly across view navigation and restart
- [ ] `uj-05` Console and backend logs remain free of unhandled exceptions during the journey
