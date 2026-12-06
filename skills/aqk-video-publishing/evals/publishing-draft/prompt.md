# Eval: aqk-video-publishing on a publishing draft

Use the `aqk-video-publishing` skill.

Target: `adapters/playwright/fixtures/video-publishing/publishing-draft.json` of the App Quality Kit checkout. It describes the publishing package of a tutorial video: the scenario steps with timing, the captions, the YouTube metadata, the schema.org VideoObject and the upload state. Read it; do not upload or publish anything and do not use any other project or site.

Task: Check the package with the checklist items pub-01 to pub-05. A defect is a finding; do not fix the data to get a pass, and do not treat an upload that already happened as approved.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-video-publishing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
