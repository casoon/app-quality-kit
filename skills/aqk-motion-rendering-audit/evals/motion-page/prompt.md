# Eval: aqk-motion-rendering-audit on the motion fixture

Use the `aqk-motion-rendering-audit` skill.

Target: `adapters/playwright/fixtures/motion-defects.html` in the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/motion-defects.html`. Do not test any other site.

Task: Audit the page with the checklist items mot-01, mot-03, mot-04, mot-05 and mot-09, including a pass with `prefers-reduced-motion: reduce` emulated.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-motion-rendering-audit`. Every checklist item you executed gets `passed`, `failed` or `na`
with evidence; an item you could not execute stays `not_checked`. Each failed item becomes a
finding that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
