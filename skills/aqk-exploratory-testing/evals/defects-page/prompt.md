# Eval: aqk-exploratory-testing on the defect fixture

Use the `aqk-exploratory-testing` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Run one 30-minute charter on the contact list and the form with the checklist items exp-01, exp-03, exp-04 and exp-05: click Save repeatedly, open and close the settings dialog in every way (Escape, close button), compare the count label with the list after each delete, and keep the console open. The page has no filters or sorting; combinations that do not exist are `na`.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-exploratory-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
