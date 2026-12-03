# aqk-release-validation Procedure

## Objective

Decide whether the exact release commit is ready: no open P0/P1 findings, a clean artifact, fresh verification, and matching metadata.

## Prerequisites

- The release candidate commit/tag and its built artifacts (the same ones users will get).
- Latest run(s) saved under `.aqk/runs/`. Use `aqk release check` (`--require-all-checked` for a strict gate) as the machine check; it exits non-zero unless `READY`. Do the manual checks below as well; the gate does not inspect artifacts.

## Checks

### rel-01 No open critical findings
- **How:** Read the latest run JSON (`report.json`) and filter severity `critical` and every status except `retested_pass` and `accepted_risk` with an `acceptance.expires` not in the past (`open`, `confirmed`, `wont_fix`, `duplicate` all count; the gate enforces retest).
- **Expected:** Zero. A `wont_fix` finding stays blocking until retested. Accepting the risk is the user's decision: only after their sign-off, record it with `aqk run finding accept-risk` (reason, owner, expiry date); never set it on your own.
- **Stop:** One query; any hit means release is blocked, no further judgement needed.
- **Severity:** Open critical = release blocker.

### rel-02 No open major findings
- **How:** Same query for `major` (every status except `retested_pass` and a valid `accepted_risk`).
- **Expected:** Zero. Triage by the user may downgrade a finding or defer it with `aqk run finding accept-risk` (reason, owner, expiry date); the agent never downgrades or accepts on its own to pass the gate.
- **Stop:** One query.
- **Severity:** Open major = release blocker unless the user explicitly accepts it in writing.

### rel-03 No test bridges in release builds
- **How:** Inspect the release artifact, not the dev build. Search built config and binaries for bridge markers: `tauri-plugin-mcp`, `webdriver`, `tauri-driver`, `remote-debugging-port`, `--inspect`, `devtools` enabled, debug features in `Cargo.toml`/`tauri.conf.json` (`grep -ril`/`strings` on the binary, check capabilities and feature flags). Launch the release build and confirm no bridge port/socket is listening (`lsof -i -P | grep <app>`).
- **Expected:** No bridge plugin, no open debug/automation port, devtools disabled, no test hooks or demo credentials.
- **Stop:** After checking config, binary strings, and listening ports once.
- **Severity:** Bridge or debug port in production build = `critical`; devtools enabled only = `major`.

### rel-04 Regression checks on the release commit
- **How:** Read run metadata (git commit, dirty flag). Compare the commit with the release commit. Confirm every required skill/scenario was run and passed; list items still `not_checked`.
- **Expected:** Runs refer to the exact release commit (not an earlier one, not dirty); all required checks passed; `not_checked` items are explicitly accepted by the user.
- **Stop:** Commit mismatch means re-run, do not argue. One pass otherwise.
- **Severity:** Required check missing/failed or run on a different commit = `major` (blocks release).

### rel-05 Metadata matches the tested state
- **How:** Compare version in `Cargo.toml`/`package.json`/`tauri.conf.json`, git tag, `CHANGELOG.md` (entry for this version, dated, user-visible changes listed), in-app "About" version, and docs/README that name versions or features.
- **Expected:** One version everywhere; changelog describes what was tested; docs refer to existing features only.
- **Stop:** One comparison per location.
- **Severity:** Version mismatch in shipped artifact = `major`; stale docs or changelog gap = `minor`.

### rel-06 Fixes re-verified
- **How:** For each finding with status fixed, find a later run in which the original check passed on the release commit (`aqk report latest --compare`).
- **Expected:** Every fixed finding has a fresh passing run after the fix commit; none is closed by code review alone.
- **Stop:** Each fixed finding once; re-run the check if evidence is missing.
- **Severity:** Fixed without re-verification = `major` (reopen to unverified).

## Evidence & Findings

- Capture screenshots, command output, or traces for every failed check.
- Classify severity using `critical` (P0), `major` (P1), `minor` (P2), or `improvement` (P3).
- Never mark a finding fixed without re-executing the check in a new run.
- Output: a clear verdict (`READY` / `NOT READY`) listing blockers and accepted `not_checked` items.
