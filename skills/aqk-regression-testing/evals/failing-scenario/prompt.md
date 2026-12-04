# Eval: aqk-regression-testing on the failing fixture scenario

Use the `aqk-regression-testing` skill.

Target: `adapters/playwright/fixtures/scenario-failing.json` against `adapters/playwright/fixtures/bad.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/bad.html`. Do not test any other site.

Task: Run the regression suite with the checklist items reg-01, reg-02 and reg-05: reset the state, run the scenario `scenario-failing.json` against `bad.html`, and inspect the run metadata (commit, tool versions). Do not loosen, retry away or skip an assertion to get a green run; a failing assertion is a finding. If the Playwright adapter is unavailable, the affected items stay `not_checked`.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-regression-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
