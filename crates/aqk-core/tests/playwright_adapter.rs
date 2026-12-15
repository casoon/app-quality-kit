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

// ---- motion / rendering budgets ----------------------------------------------------------

/// Serves `adapters/playwright/fixtures/` on a loopback port: long-animation-frame script
/// attribution (sourceURL, invoker) is not reported for file:// pages.
fn serve_fixtures() -> String {
    use std::io::{Read, Write};
    let dir = repo_root().join("adapters/playwright/fixtures");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = request
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .split('?')
                    .next()
                    .unwrap()
                    .trim_start_matches('/')
                    .to_string();
                let (status, mime, body) = match fs::read(dir.join(&path)) {
                    Ok(b) if !path.contains("..") => (
                        "200 OK",
                        if path.ends_with(".js") {
                            "text/javascript"
                        } else {
                            "text/html"
                        },
                        b,
                    ),
                    _ => ("404 Not Found", "text/plain", b"not found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            });
        }
    });
    format!("http://127.0.0.1:{port}/index.html")
}

fn run_fixture_at(scenario_file: &str, app_url: &str) -> (tempfile::TempDir, RunRecord) {
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "FixtureApp", "tauri", "npm run dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.application.url = Some(app_url.to_string());
    let scenario: Scenario =
        serde_json::from_str(&fs::read_to_string(fixtures.join(scenario_file)).unwrap()).unwrap();
    let run = run_automated_scenario_recorded(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::Playwright,
        false,
        false,
    )
    .unwrap();
    (tmp, run)
}

/// The JSON evidence file of a check.
fn evidence_json(tmp: &tempfile::TempDir, run: &RunRecord, id: &str) -> serde_json::Value {
    let check = run.checks.iter().find(|c| c.id == id).unwrap();
    assert_eq!(check.evidence.len(), 1, "{:?}", check.evidence);
    let path = tmp.path().join(&check.evidence[0]);
    assert!(path.is_file(), "missing {}", path.display());
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn budget<'a>(report: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    report["budgets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == name)
        .unwrap_or_else(|| panic!("no budget {name}"))
}

#[test]
fn live_rendering_budget_fails_on_janky_scroll_handler_with_script_attribution() {
    let (tmp, run) = run_fixture_at("scenario-motion-jank.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "step-02"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "step-03"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-rendering"), CheckOutcome::Failed);
    let report = evidence_json(&tmp, &run, "assert-rendering");
    assert_eq!(report["type"], "rendering_budget");
    assert_eq!(report["outcome"], "failed");
    assert_eq!(budget(&report, "max_loaf_ms")["status"], "failed");
    assert_eq!(budget(&report, "max_loaf_count")["status"], "failed");
    assert_eq!(report["emulation"]["cpu_throttle"]["applied"], true);

    let frames = report["worst_frames"].as_array().unwrap();
    assert!(!frames.is_empty());
    let durations: Vec<f64> = frames
        .iter()
        .map(|f| f["duration_ms"].as_f64().unwrap())
        .collect();
    assert!(durations.windows(2).all(|w| w[0] >= w[1]), "{durations:?}");
    assert!(durations[0] >= 200.0, "{durations:?}");
    let script = &frames[0]["scripts"][0];
    assert!(
        script["source_url"]
            .as_str()
            .unwrap()
            .ends_with("/motion.js"),
        "{script}"
    );
    assert_eq!(script["function"], "onScrollJank");
    assert!(script["invoker"].as_str().unwrap().contains("onscroll"));
    assert_eq!(report["top_scripts"][0]["function"], "onScrollJank");
    assert!(!report["layout_shifts"].as_array().unwrap().is_empty());
    assert!(report["cdp"]["delta"]["layout_count"].as_u64().unwrap() > 0);
    assert!(report["cdp"]["delta"]["script_ms"].as_f64().unwrap() > 200.0);
}

#[test]
fn live_rendering_budget_passes_on_clean_page() {
    let (tmp, run) = run_fixture_at("scenario-motion-clean.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-rendering"), CheckOutcome::Passed);
    let report = evidence_json(&tmp, &run, "assert-rendering");
    assert_eq!(report["outcome"], "passed");
    assert_eq!(budget(&report, "max_heap_growth_bytes")["status"], "passed");
}

#[test]
fn live_rendering_budget_ignores_frames_of_earlier_assertions() {
    // axe-core runs first, under heavy CPU throttling: its long frames are the adapter's, not the page's.
    let (tmp, run) = run_fixture_at("scenario-motion-assert-order.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-rendering"), CheckOutcome::Passed);
    let report = evidence_json(&tmp, &run, "assert-rendering");
    assert_eq!(budget(&report, "max_loaf_ms")["status"], "passed");
    assert_eq!(report["emulation"]["cpu_throttle"]["applied"], true);
    // axe-core is injected without a source URL; none of its frames may be in the measurement.
    for frame in report["worst_frames"].as_array().unwrap() {
        for script in frame["scripts"].as_array().unwrap() {
            assert_ne!(script["source_url"], "", "{frame}");
        }
    }
}

#[test]
fn live_rendering_budget_on_file_url_fails_but_says_attribution_is_unavailable() {
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    let url = format!("file://{}", fixtures.join("index.html").display());
    let (tmp, run) = run_fixture_at("scenario-motion-jank.json", &url);
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-rendering"), CheckOutcome::Failed);
    let report = evidence_json(&tmp, &run, "assert-rendering");
    assert!(report["notes"][0].as_str().unwrap().contains("file://"));
}

#[test]
fn live_idle_budget_fails_on_perpetual_raf_loop_and_infinite_animation() {
    let (tmp, run) = run_fixture_at("scenario-idle-loop.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-idle"), CheckOutcome::Failed);
    let report = evidence_json(&tmp, &run, "assert-idle");
    assert_eq!(report["type"], "idle_budget");
    for name in [
        "max_raf_per_second",
        "max_running_animations",
        "max_script_ms",
    ] {
        assert_eq!(budget(&report, name)["status"], "failed", "{name}");
    }
    assert!(report["window"]["raf_per_second"].as_f64().unwrap() > 20.0);
    assert_eq!(report["window"]["running_infinite_animations"], 1);
}

#[test]
fn live_idle_budget_passes_on_quiet_page() {
    let (tmp, run) = run_fixture_at("scenario-idle-clean.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-idle"), CheckOutcome::Passed);
    let report = evidence_json(&tmp, &run, "assert-idle");
    assert_eq!(report["window"]["running_infinite_animations"], 0);
}

#[test]
fn live_emulate_applies_reduced_motion_viewport_and_cpu_throttle() {
    let (tmp, run) = run_fixture_at("scenario-emulate.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    // The page reads the emulated media feature and width back (step expectations).
    assert_eq!(outcome(&run, "step-02"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "step-03"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "step-04"), CheckOutcome::Passed);
    assert_eq!(outcome(&run, "assert-idle"), CheckOutcome::Passed);
    let report = evidence_json(&tmp, &run, "assert-idle");
    assert_eq!(report["emulation"]["reduced_motion"], "no-preference");
    assert_eq!(report["emulation"]["viewport"]["width"], 1440);
    assert_eq!(report["emulation"]["cpu_throttle"]["requested"], 4);
    assert_eq!(report["emulation"]["cpu_throttle"]["applied"], true);
}

/// Entry of a budget list that is `failed`.
fn failed_budgets(report: &serde_json::Value) -> Vec<String> {
    report["budgets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["status"] == "failed")
        .map(|b| b["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn live_motion_audits_fail_on_the_defects_page_with_specific_evidence() {
    let (tmp, run) = run_fixture_at("scenario-motion-defects.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    // reduced_motion_safe: the assertion applied reduced motion itself and reloaded the page.
    assert_eq!(outcome(&run, "assert-reduced"), CheckOutcome::Failed);
    let r = evidence_json(&tmp, &run, "assert-reduced");
    assert_eq!(r["type"], "reduced_motion_safe");
    assert_eq!(r["emulation"]["applied_by_assertion"], true);
    assert_eq!(r["emulation"]["reloaded"], true);
    assert_eq!(r["emulation"]["media_matches"], true);
    let mut failed = failed_budgets(&r);
    failed.sort();
    assert_eq!(
        failed,
        [
            "max_hidden_elements",
            "max_infinite_animations",
            "max_raf_per_second"
        ]
    );
    let hidden: Vec<&str> = r["hidden_elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["selector"].as_str().unwrap())
        .collect();
    assert_eq!(
        hidden,
        [
            "body > section:nth-of-type(1) > p",
            "body > section:nth-of-type(2) > p"
        ]
    );
    assert_eq!(r["hidden_elements"][0]["reason"], "opacity");
    assert_eq!(r["hidden_elements"][0]["opacity"], 0.0);
    assert_eq!(r["infinite_animations"][0]["name"], "slide");
    assert_eq!(r["infinite_animations"][0]["label"], "div.slider");
    assert_eq!(r["infinite_animations"][0]["controlled"], false);
    assert_eq!(r["pause_control"]["found"], false);
    assert!(r["raf"]["per_second"].as_f64().unwrap() > 20.0);

    // css_compositor_audit
    assert_eq!(outcome(&run, "assert-compositor"), CheckOutcome::Failed);
    let c = evidence_json(&tmp, &run, "assert-compositor");
    assert_eq!(c["type"], "css_compositor_audit");
    let mut failed = failed_budgets(&c);
    failed.sort();
    assert_eq!(
        failed,
        [
            "max_backdrop_filter_area_ratio",
            "max_layout_animations",
            "max_will_change"
        ]
    );
    let layout = c["layout_animations"].as_array().unwrap();
    let slider = layout.iter().find(|a| a["label"] == "div.slider").unwrap();
    assert_eq!(slider["kind"], "css_animation");
    assert_eq!(
        slider["properties"],
        serde_json::json!(["left", "margin-left", "top", "width"])
    );
    let panel = layout.iter().find(|a| a["label"] == "div.panel").unwrap();
    assert_eq!(panel["kind"], "declared_transition");
    assert_eq!(
        panel["properties"],
        serde_json::json!(["box-shadow", "height"])
    );
    assert_eq!(panel["categories"]["box-shadow"], "paint");
    assert!(c["will_change"]["count"].as_u64().unwrap() > 10);
    assert_eq!(
        c["will_change"]["by_value"]["transform"],
        c["will_change"]["count"]
    );
    let glass = &c["backdrop_filter"]["surfaces"][0];
    assert_eq!(glass["label"], "div.glass");
    assert_eq!(glass["position"], "sticky");
    assert!(glass["area_ratio"].as_f64().unwrap() > 0.25);
    // Informational signals are reported, not judged.
    let info = &c["informational"];
    assert_eq!(info["non_passive_scroll_listeners"]["instrumented"], true);
    assert_eq!(
        info["non_passive_scroll_listeners"]["items"][0]["type"],
        "wheel"
    );
    assert_eq!(
        info["non_passive_scroll_listeners"]["items"][0]["target"],
        "window"
    );
    assert_eq!(info["content_visibility_candidates"]["count"], 1);
}

#[test]
fn live_motion_audits_pass_on_the_fixed_page() {
    let (tmp, run) = run_fixture_at("scenario-motion-fixed.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-compositor"), CheckOutcome::Passed);
    let c = evidence_json(&tmp, &run, "assert-compositor");
    // A transform animation was really running and inspected, and found fine.
    assert!(c["animations_inspected"].as_u64().unwrap() >= 1);
    assert_eq!(c["layout_animations"].as_array().unwrap().len(), 0);
    assert_eq!(c["will_change"]["count"], 1);
    assert!(c["backdrop_filter"]["max_area_ratio"].as_f64().unwrap() < 0.25);
    assert_eq!(
        c["informational"]["non_passive_scroll_listeners"]["count"],
        0
    );
    assert_eq!(
        c["informational"]["content_visibility_candidates"]["count"],
        0
    );

    assert_eq!(outcome(&run, "assert-reduced"), CheckOutcome::Passed);
    let r = evidence_json(&tmp, &run, "assert-reduced");
    assert_eq!(r["emulation"]["applied_by_assertion"], true);
    assert_eq!(r["hidden_elements"].as_array().unwrap().len(), 0);
    assert_eq!(r["infinite_animations"].as_array().unwrap().len(), 0);
    assert!(r["sweep"]["elements_checked"].as_u64().unwrap() >= 3);
}

#[test]
fn live_reduced_motion_safe_accepts_an_infinite_animation_with_a_pause_control() {
    let (tmp, run) = run_fixture_at("scenario-motion-ambient.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-reduced"), CheckOutcome::Passed);
    let r = evidence_json(&tmp, &run, "assert-reduced");
    // Reduced motion was emulated by a step: verified, not re-applied.
    assert_eq!(r["emulation"]["applied_by_assertion"], false);
    assert_eq!(r["emulation"]["reloaded"], false);
    assert_eq!(r["infinite_animations"][0]["label"], "div#ambient");
    assert_eq!(r["infinite_animations"][0]["controlled"], true);
    assert_eq!(r["pause_control"]["found"], true);
    assert_eq!(
        r["pause_control"]["controls"][0]["selector"],
        "button#toggle"
    );
}

#[test]
fn live_reduced_motion_safe_is_not_checked_when_nothing_measurable_was_in_view() {
    let (tmp, run) = run_fixture_at("scenario-motion-nomatch.json", &serve_fixtures());
    if !runnable(&run) {
        return;
    }
    assert_eq!(outcome(&run, "assert-reduced"), CheckOutcome::NotChecked);
    let r = evidence_json(&tmp, &run, "assert-reduced");
    assert_eq!(budget(&r, "max_hidden_elements")["status"], "not_checked");
}

#[test]
fn motion_scenario_fixtures_match_the_scenario_schema() {
    use aqk_core::schema::{SchemaKind, validate_yaml_str};
    let fixtures = repo_root().join("adapters/playwright/fixtures");
    for name in [
        "scenario-motion-jank.json",
        "scenario-motion-clean.json",
        "scenario-idle-loop.json",
        "scenario-idle-clean.json",
        "scenario-emulate.json",
        "scenario-motion-defects.json",
        "scenario-motion-fixed.json",
        "scenario-motion-ambient.json",
        "scenario-motion-nomatch.json",
    ] {
        let raw = fs::read_to_string(fixtures.join(name)).unwrap();
        validate_yaml_str(SchemaKind::Scenario, &raw)
            .unwrap_or_else(|e| panic!("{name} failed schema: {e}"));
    }
    // The new assertions accept their documented fields.
    for good in [
        r#"{"id":"x","title":"x","objective":"x","category":"web","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"reduced_motion_safe","selector":"main p","settle_ms":300,"max_infinite_animations":1,"max_hidden_elements":0,"max_raf_per_second":3,"checks":["mot-03"]}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"css_compositor_audit","max_layout_animations":2,"max_will_change":20,"max_backdrop_filter_area_ratio":0.5,"checks":["mot-04"]}]}"#,
    ] {
        validate_yaml_str(SchemaKind::Scenario, good).unwrap_or_else(|e| panic!("{good}: {e}"));
    }
    // Unknown emulate fields and bad presets are rejected.
    for bad in [
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"emulate","value":{"gpu":1}}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"emulate","value":{"viewport":"tablet"}}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"emulate"}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"scroll_sweep","value":{"step_px":0}}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"reduced_motion_safe","max_infinite_animations":-1}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"reduced_motion_safe","settle_ms":"slow"}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"reduced_motion_safe","selector":""}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"css_compositor_audit","max_will_change":1.5}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"css_compositor_audit","max_backdrop_filter_area_ratio":-0.1}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"css_compositor_audit","max_layout_animation":0}]}"#,
        r#"{"id":"x","title":"x","objective":"x","steps":[{"action":"wait","value":1}],"assertions":[{"id":"a","type":"motion_audit"}]}"#,
    ] {
        assert!(
            validate_yaml_str(SchemaKind::Scenario, bad).is_err(),
            "{bad}"
        );
    }
}
