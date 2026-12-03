---
name: aqk-release-validation
description: Validate release readiness gates, security hygiene, and re-verification.
---

# aqk-release-validation

## Goal

Confirm zero open P0/P1 findings, clean release artifacts without test bridges, and verified fixes.

## Procedure & Checklist

- Detailed procedure: [PROCEDURE.md](PROCEDURE.md)
- Manual checklist: [CHECKLIST.md](CHECKLIST.md)

## Agent Instructions

1. Read `.aqk/project.yaml` and verify `testing.allow_production_data` is `false`. Only open `application.url` or hosts listed in `testing.allowed_hosts`.
2. Execute every item in [CHECKLIST.md](CHECKLIST.md) following [PROCEDURE.md](PROCEDURE.md).
3. Record each item as `passed`, `failed`, `not_checked`, or `na`. Missing tools must be recorded as `not_checked`.
4. Emit every defect as an `AQK-XXXX` finding conforming to `schemas/finding.schema.json`.
5. Save run results conforming to `schemas/run.schema.json`.
