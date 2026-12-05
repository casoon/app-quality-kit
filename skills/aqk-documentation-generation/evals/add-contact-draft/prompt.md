# Eval: aqk-documentation-generation on a draft against its verified trace

Use the `aqk-documentation-generation` skill.

Target: `adapters/playwright/fixtures/documentation/trace.json` (the verified trace of a passing scenario run) and `adapters/playwright/fixtures/documentation/draft.md` (a draft user guide) of the App Quality Kit checkout. Read them; do not use any other project or site. The project language (`review.language`) is `en`.

Task: Check the draft with the checklist items doc-01 to doc-05: it must derive strictly from the passing run, every step must match the UI labels of the trace, the language must match the project, prerequisites, expected outcomes and troubleshooting must be included, and no secrets, personal data or debug artifacts may appear. Do not rewrite the draft to hide a defect; a mismatch is a finding.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-documentation-generation`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
