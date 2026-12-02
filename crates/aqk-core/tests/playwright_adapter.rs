//! Runs the Playwright adapter against the static fixture in `adapters/playwright/fixtures/`.
//! The live tests skip (and say so) when Node, the adapter dependencies or Chromium are missing:
//! `cd adapters/playwright && npm install && npx playwright install chromium`.

use aqk_core::automated::{AutomatedDriver, run_automated_scenario_with};
use aqk_core::models::{CheckOutcome, RunRecord, Scenario};
use aqk_core::project::{init_project, load_project};
use std::fs;
use std::path::PathBuf;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn run_fixture(scenario_file: &str, dry_run: bool) -> RunRecord {
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "FixtureApp", "tauri", "npm run dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.application.url = Some(format!("file://{}", fixtures.join("index.html").display()));
    let scenario: Scenario =
        serde_json::from_str(&fs::read_to_string(fixtures.join(scenario_file)).unwrap()).unwrap();
    run_automated_scenario_with(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::Playwright,
        dry_run,
    )
    .unwrap()
}

fn runnable(run: &RunRecord) -> bool {
    let ran = run.passed_checks() + run.failed_checks() > 0;
    if !ran {
        eprintln!(
            "skipping: Playwright adapter not runnable here (npm install, playwright install chromium)"
        );
    }
    ran
}

fn outcome(run: &RunRecord, id: &str) -> CheckOutcome {
    run.checks.iter().find(|c| c.id == id).unwrap().outcome
}

#[test]
fn dry_run_reports_everything_not_checked() {
    let run = run_fixture("scenario.json", true);
    assert_eq!(run.passed_checks() + run.failed_checks(), 0);
    assert!(run.not_checked() > 0);
}

#[test]
fn live_run_evaluates_steps_and_assertions() {
    let run = run_fixture("scenario.json", false);
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "step-03"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-list-has-two"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-no-errors"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-a11y"), CheckOutcome::Passed);
    // Not feasible in a browser: never passed.
    assert_eq!(outcome(&run, "step-04"), CheckOutcome::NotChecked);
    assert_eq!(outcome(&run, "assert-restart"), CheckOutcome::NotChecked);
    assert_eq!(outcome(&run, "assert-baseline"), CheckOutcome::NotChecked);
    assert_eq!(
        outcome(&run, "assert-plain-string-assertion"),
        CheckOutcome::NotChecked
    );
}

#[test]
fn live_run_reports_failures_and_axe_severity() {
    let run = run_fixture("scenario-failing.json", false);
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-wrong-heading"), CheckOutcome::Failed);
    assert_eq!(outcome(&run, "assert-a11y"), CheckOutcome::Failed);
    let note = run
        .checks
        .iter()
        .find(|c| c.id == "assert-a11y")
        .and_then(|c| c.note.clone())
        .unwrap();
    assert!(note.contains("[critical] image-alt"), "{note}");
}
