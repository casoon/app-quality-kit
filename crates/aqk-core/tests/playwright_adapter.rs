//! Runs the Playwright adapter against the static fixture in `adapters/playwright/fixtures/`.
//! The live tests skip (and say so) when Node, the adapter dependencies or Chromium are missing:
//! `cd adapters/playwright && npm install && npx playwright install chromium`.

use aqk_core::automated::{AutomatedDriver, run_automated_scenario_recorded};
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
    run_fixture_in(scenario_file, dry_run, false).1
}

/// Returns the project directory (kept alive by the caller) and the run.
fn run_fixture_in(
    scenario_file: &str,
    dry_run: bool,
    record: bool,
) -> (tempfile::TempDir, RunRecord) {
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "FixtureApp", "tauri", "npm run dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.application.url = Some(format!("file://{}", fixtures.join("index.html").display()));
    let scenario: Scenario =
        serde_json::from_str(&fs::read_to_string(fixtures.join(scenario_file)).unwrap()).unwrap();
    let run = run_automated_scenario_recorded(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::Playwright,
        dry_run,
        record,
    )
    .unwrap();
    (tmp, run)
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
    // No restart_app step ran, so persistence was not exercised: never passed.
    assert_eq!(outcome(&run, "assert-restart"), CheckOutcome::NotChecked);
    // First run: the screenshot becomes the baseline, never a pass.
    assert_eq!(outcome(&run, "assert-baseline"), CheckOutcome::NotChecked);
    assert_eq!(
        outcome(&run, "assert-plain-string-assertion"),
        CheckOutcome::NotChecked
    );
}

#[test]
fn live_run_resolves_fixtures_and_restarts_with_storage_kept() {
    let run = run_fixture("scenario-fixtures.json", false);
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "step-03"), CheckOutcome::Passed);
    // Restart: the stored record survives, the in-memory status text does not.
    assert_eq!(outcome(&run, "step-04"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "step-05"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "step-06"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-listed"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-persisted"), CheckOutcome::Passed);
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

#[test]
fn recorded_run_writes_video_and_monotonic_trace() {
    let (tmp, run) = run_fixture_in("scenario.json", false, true);
    if !runnable(&run) {
        return;
    }
    let rec = aqk_core::video::recording_dir(tmp.path(), &run.run_id);
    let video = rec.join("recording.webm");
    assert!(video.is_file(), "missing {}", video.display());
    assert!(fs::metadata(&video).unwrap().len() > 0);

    let trace: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(rec.join("interaction-trace.json")).unwrap())
            .unwrap();
    assert_eq!(trace["video"], "recording.webm");
    let events = trace["events"].as_array().unwrap();
    assert_eq!(events.len(), 3);
    let mut last_end = 0;
    for (i, ev) in events.iter().enumerate() {
        let (start, end) = (
            ev["start_ms"].as_u64().unwrap(),
            ev["end_ms"].as_u64().unwrap(),
        );
        assert!(start <= end, "step {} ends before it starts", i + 1);
        assert!(
            start >= last_end,
            "step {} starts before the previous ended",
            i + 1
        );
        last_end = end;
    }
    assert!(last_end <= trace["duration_ms"].as_u64().unwrap());
    assert_eq!(events[2]["action"], "click");
    assert_eq!(events[2]["outcome"], "passed");
    assert!(events[2]["bbox"]["width"].as_u64().unwrap() > 0);
}

#[test]
fn run_without_record_writes_no_recording() {
    let (tmp, run) = run_fixture_in("scenario.json", false, false);
    if !runnable(&run) {
        return;
    }
    assert!(!aqk_core::video::recording_dir(tmp.path(), &run.run_id).exists());
}

#[test]
fn live_visual_baseline_is_captured_then_compared() {
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "FixtureApp", "tauri", "npm run dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.application.url = Some(format!("file://{}", fixtures.join("index.html").display()));
    let scenario: Scenario =
        serde_json::from_str(&fs::read_to_string(fixtures.join("scenario.json")).unwrap()).unwrap();
    let run_it = || {
        run_automated_scenario_recorded(
            &repo_root(),
            tmp.path(),
            &cfg,
            &scenario,
            AutomatedDriver::Playwright,
            false,
            false,
        )
        .unwrap()
    };
    let first = run_it();
    if !runnable(&first) {
        return;
    }
    let check = first
        .checks
        .iter()
        .find(|c| c.id == "assert-baseline")
        .unwrap();
    assert_eq!(check.outcome, CheckOutcome::NotChecked);
    assert!(
        check
            .note
            .as_deref()
            .unwrap()
            .starts_with("Baseline created at")
    );
    assert_eq!(check.evidence.len(), 1);
    assert!(check.evidence[0].ends_with("/evidence/visual-baseline.png"));
    assert!(tmp.path().join(&check.evidence[0]).is_file());
    let baseline = tmp
        .path()
        .join(".aqk/baselines/fixture-add-record/baseline.png");
    assert!(baseline.is_file());

    // Same page again: compared against the baseline.
    let second = run_it();
    assert_eq!(outcome(&second, "assert-baseline"), CheckOutcome::Passed);

    // A different baseline makes the next run fail with a diff image.
    let other = aqk_core::visual::RgbaImage {
        width: 1280,
        height: 720,
        data: vec![0; 1280 * 720 * 4],
    };
    fs::write(&baseline, aqk_core::visual::encode_png(&other).unwrap()).unwrap();
    let third = run_it();
    let failed = third
        .checks
        .iter()
        .find(|c| c.id == "assert-baseline")
        .unwrap();
    assert_eq!(failed.outcome, CheckOutcome::Failed);
    assert!(
        failed
            .evidence
            .iter()
            .any(|e| e.ends_with("visual-baseline-diff.png"))
    );
}

/// Runs a scenario whose step 2 clicks `own_target` against the fixture page, with a step cache
/// entry `cached` for that step (valid for this scenario and app state).
fn run_with_cached_step(own_target: &str, cached: serde_json::Value) -> RunRecord {
    use aqk_core::step_cache::{CacheEntry, StepCache, app_state, cache_path, step_hash};
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "FixtureApp", "tauri", "npm run dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.application.url = Some(format!("file://{}", fixtures.join("index.html").display()));
    let scenario: Scenario = serde_json::from_value(serde_json::json!({
        "id": "cache-replay",
        "title": "Cache replay",
        "objective": "Replay a cached step",
        "steps": [
            { "action": "navigate", "value": "index.html" },
            { "action": "click", "target": own_target }
        ]
    }))
    .unwrap();
    let path = cache_path(tmp.path(), &scenario.id).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let cache = StepCache {
        version: 1,
        scenario: scenario.id.clone(),
        entries: vec![CacheEntry {
            step: 2,
            step_hash: step_hash(&scenario.steps[1]),
            app_state: app_state(&cfg),
            target: cached,
            run_id: "run-agent".to_string(),
            verified_at: chrono::Utc::now(),
        }],
    };
    fs::write(&path, serde_json::to_string(&cache).unwrap()).unwrap();
    run_automated_scenario_recorded(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::Playwright,
        false,
        false,
    )
    .unwrap()
}

#[test]
fn live_run_replays_cached_target_and_falls_back_without_ever_passing_a_stale_step() {
    // The scenario's own target does not exist: only the cached one can pass.
    let run = run_with_cached_step(
        "Nonexistent",
        serde_json::json!({"role": "button", "text": "Add"}),
    );
    if !runnable(&run) {
        return;
    }
    let step = run.checks.iter().find(|c| c.id == "step-02").unwrap();
    assert_eq!(step.outcome, CheckOutcome::Passed);
    assert_eq!(step.resolution, Some(aqk_core::models::Resolution::Cache));
    let recorded = step.step.as_ref().unwrap().target.as_ref().unwrap();
    assert_eq!(
        recorded,
        &serde_json::json!({"role": "button", "text": "Add"})
    );

    // Stale cache entry, working own target: falls back to the scenario's target.
    let run = run_with_cached_step("Add", serde_json::json!({"test_id": "gone"}));
    let step = run.checks.iter().find(|c| c.id == "step-02").unwrap();
    assert_eq!(step.outcome, CheckOutcome::Passed);
    assert_eq!(
        step.resolution,
        Some(aqk_core::models::Resolution::Scenario)
    );
    assert!(
        step.note
            .as_deref()
            .unwrap()
            .contains("cached target no longer worked")
    );

    // Both fail: not_checked (the agent must resolve the step again), never passed.
    let run = run_with_cached_step("Nonexistent", serde_json::json!({"test_id": "gone"}));
    let step = run.checks.iter().find(|c| c.id == "step-02").unwrap();
    assert_eq!(step.outcome, CheckOutcome::NotChecked);
    assert!(
        step.note
            .as_deref()
            .unwrap()
            .contains("An agent must resolve this step again")
    );
}
