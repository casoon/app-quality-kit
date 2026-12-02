---
title: Automated runs (preview)
description: What the WebdriverIO and Playwright adapters do today and what they record.
order: 6
---

```sh
aqk scenario run create-record --automated                       # WebdriverIO
aqk scenario run create-record --automated --driver playwright   # Playwright + axe-core
```

**This is a preview.** `aqk` resets fixtures (`testing.reset_command`), hands the scenario as JSON
to `adapters/<driver>/run-scenario.mjs` and stores what the adapter returns. The adapters do not
drive the app yet: every step and assertion is recorded as `not_checked`, with a note that says
why (dependencies missing, or live execution not implemented).

That keeps the rule that matters: an automated run never reports a pass it did not observe. If
Node.js is missing or the adapter fails, the steps are `not_checked` as well – the app was not
tested, so nothing is counted against it either.

The adapters stay in TypeScript and JavaScript (`@wdio/tauri-service`, `@playwright/test`,
`@axe-core/playwright`); they are not reimplemented in Rust. Their configuration is in
`adapters/webdriverio/wdio.conf.ts` and `adapters/playwright/playwright.config.ts`.
