# Eval: aqk-visual-ui-audit on the defect fixture

Use the `aqk-visual-ui-audit` skill.

Target: `adapters/playwright/fixtures/defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/defects.html`. Do not test any other site.

Task: Audit the visual quality with the checklist items vis-01, vis-02, vis-04, vis-07 and vis-08, including a narrow viewport (e.g. 375 px wide).

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-visual-ui-audit`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
