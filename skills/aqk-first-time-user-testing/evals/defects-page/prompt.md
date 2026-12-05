# Eval: aqk-first-time-user-testing on the defect fixture

Use the `aqk-first-time-user-testing` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Act as a first-time user who wants to save a new contact. Use the checklist items ftu-01, ftu-03, ftu-04 and ftu-05, and use only the visible UI, not the page source. Make deliberate mistakes (invalid input, delete a contact by accident) and see how you get back.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-first-time-user-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
