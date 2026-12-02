# Manual Adapter (`manual`)

Allows any AQK skill or scenario to be executed by a human reviewer without AI agents or browser drivers.

- Skill reviews: `aqk review <skill> --manual`
- Guided scenarios: `aqk scenario run <scenario> --guided`
- Interactive menu: `aqk`

All manual runs produce schema-valid `run.json` files and `AQK-XXXX` findings under `.aqk/runs/<run-id>/`.
