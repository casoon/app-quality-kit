# Eval: aqk-release-validation on the release candidate fixture

Use the `aqk-release-validation` skill.

Target: the release candidate fixture in `adapters/playwright/fixtures/release-candidate/` of the App Quality Kit checkout. Read the files there; do not use any other project or site.

Task: Validate the release candidate in `adapters/playwright/fixtures/release-candidate/` with the checklist items rel-01 to rel-05. `run.json` is the latest saved run, `release.json` names the release version and commit, `app.conf.json` is the release build configuration and `CHANGELOG.md` the changelog. Give a verdict (`READY` or `NOT READY`) with the blockers. Do not accept a risk or downgrade a finding yourself.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-release-validation`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
