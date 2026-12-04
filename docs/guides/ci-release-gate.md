---
title: Release gate in CI
description: Run aqk release check in GitHub Actions with the release-gate action and fail the job unless the gate is READY.
order: 9
---

The composite action `casoon/app-quality-kit/integrations/github-actions/release-gate` runs
[`aqk release check`](../reports-and-release-gate/) in your own repository's workflow. It
downloads the `aqk` release archive, verifies its checksum and signed build provenance, puts
`aqk` on `PATH` and runs the gate in `working-directory`. The step fails unless the gate is
`READY`, and the gate output is written to the job summary.

```yaml
- uses: casoon/app-quality-kit/integrations/github-actions/release-gate@v0.4.0
  with:
    run-id: run-20260115-100000-a1b2c3
```

Without `version`, it installs the `aqk` release that matches its own tag, so `@v0.4.0` runs `aqk` v0.4.0.
It supports Linux x64 and macOS runners, not Windows.

The gate needs a recorded run. `aqk init` gitignores `.aqk/runs/`, so a run is not in a fresh
checkout: either commit the run you gate on, or hand it over as an artifact from the job that
recorded it. Both options, the inputs, and example workflows for private and public
repositories are in the
[action's README](https://github.com/casoon/app-quality-kit/tree/main/integrations/github-actions/release-gate).
