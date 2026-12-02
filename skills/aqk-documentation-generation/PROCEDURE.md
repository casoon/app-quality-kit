# aqk-documentation-generation Procedure

## Prerequisites

- A scenario with a passing run, its interaction trace, and screenshots/recording from that run.
- `review.language` from `.aqk/project.yaml`.
- If no passing run exists, run `aqk-user-journey-testing` first; do not write docs from assumptions.

## Checks

### doc-01 Derived from a passing run
- **How:** Open the run record for the scenario. Confirm status passed on the current build and that the trace belongs to that run (commit, timestamp).
- **Expected:** Run passed with no blocking findings; trace and screenshots come from the same run.
- **Stop:** On any failed, stale, or missing run, stop and record `not_checked` for the rest.
- **Severity:** Docs written from an unverified or failing run = `major` (process finding).

### doc-02 Steps match the UI
- **How:** For each documented step compare label, button text, menu path, and screenshot with the trace (agent: compare against the accessibility names in the trace). Replay two random steps live if the UI changed since.
- **Expected:** Quoted UI strings match the actual labels character for character; step order equals trace order; each screenshot shows the state the text describes.
- **Stop:** All steps once; stop and flag if more than a quarter of the steps differ (rerun the scenario instead).
- **Severity:** Wrong label or missing step that blocks the task = `major`; wording drift = `minor`.

### doc-03 Language
- **How:** Check headings, step text, captions, and alt text against `review.language`. UI strings stay as displayed; if the UI is in another language, quote it and translate around it.
- **Expected:** One language consistently; no machine-translation leftovers or mixed headings.
- **Stop:** One read-through.
- **Severity:** Wrong language overall = `major`; isolated mixed terms = `minor`.

### doc-04 Prerequisites, outcomes, troubleshooting
- **How:** Check the doc has: prerequisites (version, account/role, data), the expected result after each key step and at the end, and at least the failure modes seen during the run (use the error-handling findings) with a fix.
- **Expected:** A new reader can follow it without knowing the app; troubleshooting entries are based on real observed errors.
- **Stop:** When each section exists; do not invent troubleshooting you did not observe.
- **Severity:** Missing prerequisites that make the steps fail = `major`; missing troubleshooting = `minor`.

### doc-05 No debug artifacts, secrets, PII
- **How:** Inspect every screenshot at full size: dev tools, console, test bridge banners, file paths with usernames, emails, tokens, real names, notification previews. Search the text for keys/tokens/emails (`grep -E '@|token|secret|key'`).
- **Expected:** Only demo data visible; nothing identifying or secret.
- **Stop:** Every image and the full text once; re-capture offending screenshots instead of blurring if possible.
- **Severity:** Secret or real personal data = `critical`; debug UI visible = `minor`.

## Recording Results

- Mark items `passed`, `failed`, `not_checked`, or `na`. Findings: location in doc, expected vs. actual, evidence, severity `critical` (P0), `major` (P1), `minor` (P2), `improvement` (P3).
- Fixes are re-verified by re-reading against a fresh run, not by editing alone.
