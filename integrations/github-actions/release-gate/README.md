# AQK release gate (GitHub Action)

Runs `aqk release check` in CI and fails the job unless the gate is `READY`. The action downloads
the `aqk` binary from the GitHub release of `casoon/app-quality-kit`, verifies its SHA-256 hash
and signed build provenance, and puts it on `PATH`. The gate output is also written to the job
summary.

```yaml
- uses: casoon/app-quality-kit/integrations/github-actions/release-gate@v0.4.0
```

## Inputs

| Input | Default | Meaning |
|---|---|---|
| `version` | the action's tag | `aqk` release to use, e.g. `v0.4.0` (the `v` is optional). Left empty, `…/release-gate@v0.4.0` installs `aqk` v0.4.0; used from a branch or commit, it falls back to the latest release and says so in a notice. |
| `run-id` | most recently started run | Run to gate on, passed as `--run`. |
| `working-directory` | `.` | Directory that contains `.aqk/`. |
| `require-all-checked` | `false` | `true` passes `--require-all-checked`: any `not_checked` check makes the gate `INCOMPLETE`. |
| `verify-attestation` | `true` | Run `gh attestation verify` on the archive. The checksum is always verified. |

## Outputs

| Output | Meaning |
|---|---|
| `verdict` | Gate status from `aqk release check`: `READY`, `BLOCKED` or `INCOMPLETE`. Empty when the gate did not run, for example because `aqk` could not be installed or no run was found. |

GitHub does not pass on the outputs of a failed composite action, so `verdict` is only set when the
gate is `READY`. The action also exports the status as the environment variable `AQK_GATE_VERDICT`
for the following steps of the job. To react to a blocked gate without failing the job, use
`continue-on-error: true` and read `env.AQK_GATE_VERDICT`.

## Runners

Linux x64 and macOS (arm64, x64) with bash and the `gh` CLI, both preinstalled on `ubuntu-latest`
and `macos-latest`. Windows runners are not supported. The action uses `github.token` for
`gh`; the job needs no extra permissions beyond reading your repository.

## How the run gets into CI

`aqk release check` reads `.aqk/runs/<run-id>/run.json` and the run's workflow (bundled in the
binary, or your own in `.aqk/workflows/`). It does not create runs.

`aqk init` writes `.aqk/.gitignore` with `runs/`, so run directories (reports, screenshots,
recordings, `run.json`) are **not committed by default**. Pick one:

- **Commit the run you gate on.** Add it explicitly, for example
  `git add -f .aqk/runs/<run-id>/run.json`, and pass `run-id: <run-id>`. Without `run-id` the
  gate takes the most recently started run in the checkout. Do not commit evidence that
  contains secrets or personal data.
- **Pass it as an artifact.** Upload `.aqk/runs/<run-id>/` from the job that recorded the run
  (`actions/upload-artifact`), download it into `.aqk/runs/` in the gate job
  (`actions/download-artifact` with `path: .aqk/runs`) and pass `run-id`.

If there is no run, the step fails with `No runs found in .aqk/runs/`.

## Example: private repository

Private repositories keep CI minutes small: gate only when a release tag is pushed, or on demand.

```yaml
name: release-gate
on:
  push:
    tags: ["v*"]
  workflow_dispatch:
    inputs:
      run-id:
        description: AQK run to gate on
        required: false

jobs:
  gate:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v4
      - uses: casoon/app-quality-kit/integrations/github-actions/release-gate@v0.4.0
        with:
          run-id: ${{ inputs.run-id }}
```

## Example: public repository

```yaml
name: release-gate
on:
  pull_request:
  push:
    branches: [main]

concurrency:
  group: release-gate-${{ github.ref }}
  cancel-in-progress: true

jobs:
  gate:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v4
      - uses: casoon/app-quality-kit/integrations/github-actions/release-gate@v0.4.0
        with:
          require-all-checked: "true"
```

## Example: run recorded in an earlier job

```yaml
jobs:
  gate:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v4
      - uses: actions/download-artifact@v4
        with:
          name: aqk-run
          path: .aqk/runs
      - uses: casoon/app-quality-kit/integrations/github-actions/release-gate@v0.4.0
        with:
          run-id: run-20260115-100000-a1b2c3
```

## Smoke test in this repository

`.github/workflows/release-gate-smoke.yml` runs this action on two fixture runs under
`fixtures/`: `ready` must pass with verdict `READY`, `blocked` (an open major finding) must fail
with `AQK_GATE_VERDICT` set to `BLOCKED`, so an install failure does not count as a blocked gate. It runs on pull requests and pushes to `main` that touch the action, and
on demand. It installs the latest published `aqk` release, so it checks the action together with
that binary.
