---
name: aqk-regression-testing
description: Re-run established scenarios and baselines to catch unintended regressions.
---

# aqk-regression-testing

## Goal

Execute automated WebdriverIO/Playwright suites and compare outcomes and visual baselines against prior runs.

## Procedure & Checklist

- Detailed procedure: [PROCEDURE.md](PROCEDURE.md)
- Manual checklist: [CHECKLIST.md](CHECKLIST.md)

## Agent Instructions

1. Read `.aqk/project.yaml` and verify `testing.allow_production_data` is `false`. Only open `application.url` or hosts listed in `testing.allowed_hosts`.
2. Execute every item in [CHECKLIST.md](CHECKLIST.md) following [PROCEDURE.md](PROCEDURE.md).
3. Record each item as `passed`, `failed`, `not_checked`, or `na`. Missing tools: `not_checked` with `--reason tool_missing`. `passed` needs evidence (`--evidence`); agent runs store it as `not_checked` (`no_evidence`) otherwise. Other reasons for `not_checked`: `blocked_login`, `blocked_approval`, `blocked_by_failure`, `out_of_scope`.
4. Emit every defect as an `AQK-XXXX` finding conforming to `schemas/finding.schema.json`.
5. Save run results conforming to `schemas/run.schema.json`.
6. An automated run replays targets from the step cache (`resolution: cache` in the report). A step that is `not_checked` because its cached and its own target both failed needs you: resolve it in the running app and record it with `aqk run check <run-id> step-NN passed --action <action> --target '<json>' --evidence <path> --scenario <scenario-id>` in an `agent` or `hybrid` run. A verified, concrete target (`test_id`, `role`, a stable selector) replaces the cache entry; see [Scenarios](https://casoon.github.io/app-quality-kit/docs/guides/scenarios/#step-cache).
