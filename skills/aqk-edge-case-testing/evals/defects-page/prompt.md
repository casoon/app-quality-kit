# Eval: aqk-edge-case-testing on the defect fixture

Use the `aqk-edge-case-testing` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Test the email input with the checklist items edge-01, edge-04 and edge-06: whitespace-only and blank input, the zero-contact state (delete every contact, then delete once more) and the equivalence classes of the email field (valid address, no `@`, only `@`).

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-edge-case-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
