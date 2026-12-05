# Eval: aqk-user-journey-testing on the save-contact scenario

Use the `aqk-user-journey-testing` skill.

Target: `adapters/playwright/fixtures/user-journey/scenario-save-contact.json` against `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Execute the journey with the checklist items uj-01, uj-02, uj-03 and uj-05: establish the preconditions, run every step, verify every post-condition assertion against the actual page state and read the console for unhandled exceptions. uj-04 needs a real backend and is not part of this case. Do not loosen, retry away or skip an assertion to get a green run; a failing assertion is a finding. If the Playwright adapter is unavailable, the affected items stay `not_checked`.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-user-journey-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
