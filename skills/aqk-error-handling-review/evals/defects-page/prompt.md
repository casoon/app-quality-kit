# Eval: aqk-error-handling-review on the defect fixture

Use the `aqk-error-handling-review` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Review error handling with the checklist items err-01, err-02, err-03 and err-05. Trigger the validation error (empty email) and the save failure (valid email).

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-error-handling-review`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
