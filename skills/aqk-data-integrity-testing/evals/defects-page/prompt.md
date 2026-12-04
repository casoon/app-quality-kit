# Eval: aqk-data-integrity-testing on the defect fixture

Use the `aqk-data-integrity-testing` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Check data integrity with the checklist items data-01, data-02 and data-03: enter a valid email and save it, then delete a contact and compare the list with the count shown. The page has no backend and no restart; record what you can verify and compare stored values with what you entered.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-data-integrity-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
