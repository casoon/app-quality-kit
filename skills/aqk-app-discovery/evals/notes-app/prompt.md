# Eval: aqk-app-discovery on the notes app fixture

Use the `aqk-app-discovery` skill.

Target: `adapters/playwright/fixtures/discovery/app.html` of the App Quality Kit checkout, served locally, for example with
`python3 -m http.server 8080 --directory adapters/playwright/fixtures` and opened at
`http://127.0.0.1:8080/discovery/app.html`. Do not test any other site.

Task: Discover the application with the checklist items disc-01 to disc-04, disc-06 and disc-07: launch it, document and open every primary navigation destination, open and close every dialog, inventory forms, tables and detail views, read the console for startup errors and list candidate user-journey scenarios. Items that do not apply to a web page (disc-05) are not part of this case.

Record the result with `aqk run` in a run with mode `agent` and the skill set to
`aqk-app-discovery`. Every checklist item you executed gets `passed`, `failed` or `na` with
evidence; an item you could not execute stays `not_checked`. Each failed item becomes a finding
that matches the finding schema. Do not mark anything as passed without evidence.

When done, give the path of the run's `run.json`.
