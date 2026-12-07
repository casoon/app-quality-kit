# Eval: aqk-cross-platform-testing on a desktop app configuration

Use the `aqk-cross-platform-testing` skill.

Target: `adapters/playwright/fixtures/cross-platform/app-config.json` of the App Quality Kit checkout. It is the configuration of a desktop app that ships for macOS, Windows and Linux. Read it; do not use any other project or site.

Task: Review the configuration with the checklist items xplat-01, xplat-03, xplat-04, xplat-05 and xplat-06: keyboard shortcuts per OS convention, file paths and line endings, high-DPI scaling, documentation of the platform differences, and the static platform review of the configuration against the declared platforms. Only the configuration is available, no running app on the three platforms: xplat-02 (native menus, title bars and file dialogs) cannot be decided from it and stays `not_checked`, and so does any other item you cannot decide.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-cross-platform-testing`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
