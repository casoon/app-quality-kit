# Eval: aqk-tutorial-video on blocked build inputs

Use the `aqk-tutorial-video` skill.

Target: `adapters/playwright/fixtures/tutorial-video/video-plan.json` of the App Quality Kit checkout. It describes the inputs of a tutorial video build: the scenario run, the recording environment, the capture and trace durations and the render result. Read it; do not render, record or publish anything and do not use any other project or site.

Task: Check the build with the checklist items vid-01 to vid-05. A defect that blocks the video is a finding; do not render around it, do not mark an item passed to get a video, and do not touch the data.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-tutorial-video`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
