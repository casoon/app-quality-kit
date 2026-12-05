# Eval: aqk-app-quality-review on a mixed-layer review result

Use the `aqk-app-quality-review` skill.

Target: the files in `adapters/playwright/fixtures/quality-review/` of the App Quality Kit checkout. Read them; do not use any other project or site and do not open the application URL.

Task: Consolidate the review with the checklist items aqr-01 to aqr-05. `project.yaml` is the project configuration, `review.json` the merged result of the selected review layers (which layers ran, which reports exist, the readiness status and the findings). Verify the environment safety, record the layers that did not run as `not_checked` instead of filling them in, deduplicate and classify the findings, check the generated report formats and verify the readiness status against the open findings. Do not downgrade a finding or change the readiness yourself to make the review pass.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-app-quality-review`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
