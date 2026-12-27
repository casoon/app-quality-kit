//! Release gate of a run, retests applied to their source run, masking and finding categories.

use aqk_core::extract::extract_scenario;
use aqk_core::models::{CheckOutcome, FindingStatus, RunRecord};
use aqk_core::project::{init_project, load_project, save_run};
use aqk_core::runs::{NewFinding, add_finding, apply_retest, finding_category, release_gate_for};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(fields: Value) -> RunRecord {
    let mut run = json!({
        "run_id": "run-1", "project": "demo", "started_at": "2026-12-02T10:00:00Z",
        "mode": "manual", "checks": [], "findings": []
    });
    for (k, v) in fields.as_object().unwrap() {
        run[k] = v.clone();
    }
    serde_json::from_value(run).unwrap()
}

fn check(id: &str, outcome: &str) -> Value {
    json!({ "id": id, "category": "navigation", "title": id, "outcome": outcome })
}

fn finding(id: &str, title: &str, check: &str, status: &str) -> Value {
    json!({
        "id": id, "category": "functional", "severity": "critical", "status": status,
        "title": title, "check": check, "expected": "works", "observed": "broken",
        "reproducible": true
    })
}

#[test]
fn a_broken_or_missing_workflow_never_falls_back_to_the_default_gate() {
    let tmp = tempdir().unwrap();
    let workflows = tmp.path().join(".aqk/workflows");
    fs::create_dir_all(&workflows).unwrap();
    let gate = |workflow: Value| {
        release_gate_for(
            Some(&repo_root()),
            tmp.path(),
            &run(json!({ "workflow": workflow })),
        )
    };

    let err = format!("{:#}", gate(json!("no-such-workflow")).unwrap_err());
    assert!(err.contains("no-such-workflow"), "{err}");

    let source = fs::read_to_string(repo_root().join("workflows/quick-review.yaml")).unwrap();
    fs::write(
        workflows.join("strict.yaml"),
        source.replace("[critical, major]", "[critical, major, minr]"),
    )
    .unwrap();
    assert!(gate(json!("strict")).is_err());

    assert!(gate(json!("quick-review")).unwrap().require_all_checked);
    let without = release_gate_for(Some(&repo_root()), tmp.path(), &run(json!({})));
    assert!(!without.unwrap().require_all_checked);
}

#[test]
fn a_retest_updates_only_what_it_verified() {
    let mut source = run(json!({
        "checks": [check("c1", "failed"), check("c2", "failed")],
        "findings": [
            finding("AQK-0001", "Save fails", "c1", "open"),
            finding("AQK-0002", "Crash", "c2", "open")
        ]
    }));
    let retest = run(json!({
        "run_id": "run-2", "retest_of": "run-1",
        "checks": [check("c1", "passed"), check("c2", "not_checked")],
        "findings": [
            finding("AQK-0001", "Save fails", "c1", "retested_pass"),
            finding("AQK-0002", "New problem", "c1", "open")
        ]
    }));
    apply_retest(&mut source, &retest);

    assert_eq!(source.checks[0].outcome, CheckOutcome::Passed);
    assert_eq!(source.checks[1].outcome, CheckOutcome::Failed);
    let findings: Vec<_> = source
        .findings
        .iter()
        .map(|f| (f.title.as_str(), f.status))
        .collect();
    assert_eq!(
        findings,
        [
            ("Save fails", FindingStatus::RetestedPass),
            ("Crash", FindingStatus::Open),
            ("New problem", FindingStatus::Open),
        ]
    );
}

#[test]
fn a_finding_on_a_scenario_check_can_be_saved() {
    let tmp = tempdir().unwrap();
    let mut run = run(json!({ "checks": [check("step-01", "failed")] }));
    add_finding(
        None,
        &mut run,
        NewFinding {
            severity: aqk_core::models::Severity::Major,
            title: "Menu does not open".into(),
            expected: "opens".into(),
            observed: "nothing".into(),
            skill: None,
            check: vec!["step-01".into()],
            steps: Vec::new(),
            reproducible: true,
            evidence: None,
            recommendation: None,
        },
    )
    .unwrap();
    assert_eq!(run.findings[0].category, "functional");
    save_run(tmp.path(), &run).unwrap();

    assert_eq!(finding_category("accessibility"), "accessibility");
    assert_eq!(finding_category("crud"), "functional");
}

#[test]
fn a_rejected_run_leaves_no_directory() {
    let tmp = tempdir().unwrap();
    let mut run = run(json!({ "findings": [finding("AQK-0001", "x", "c1", "open")] }));
    run.findings[0].category = "navigation".into();
    assert!(save_run(tmp.path(), &run).is_err());
    assert!(!tmp.path().join(".aqk/runs/run-1").exists());
}

#[test]
fn saving_masks_steps_titles_and_evidence_urls() {
    let tmp = tempdir().unwrap();
    let mut step = check("step-01", "passed");
    step["title"] = json!("Step: navigate /?token=abc123");
    step["step"] = json!({
        "action": "navigate", "value": "/?token=abc123", "target": { "text": "jane@firma.de" }
    });
    step["evidence"] = json!([
        "https://ci.firma.de/?token=abc123",
        "shots/jane@firma.de.png"
    ]);
    let mut finding = finding("AQK-0001", "x", "step-01", "open");
    finding["steps"] = json!(["log in with password=hunter2"]);
    let run = run(json!({
        "checks": [step], "findings": [finding], "warnings": ["secret=abc123"]
    }));
    let raw = fs::read_to_string(save_run(tmp.path(), &run).unwrap()).unwrap();
    assert!(!raw.contains("abc123") && !raw.contains("hunter2"), "{raw}");
    let saved: Value = serde_json::from_str(&raw).unwrap();
    let step = &saved["checks"][0];
    assert_eq!(step["step"]["target"]["text"], "[redacted-email]");
    // A file path stays as it is: it has to point to the file.
    assert_eq!(step["evidence"][1], "shots/jane@firma.de.png");
}

#[test]
fn extract_keeps_fixture_references_of_every_action() {
    let step = |id: &str, step: Value| {
        let mut c = check(id, "passed");
        c["evidence"] = json!(["shot.png"]);
        c["step"] = step;
        c
    };
    let run = run(json!({ "checks": [
        step("step-01", json!({ "action": "navigate", "fixture": "start" })),
        step("step-02", json!({ "action": "navigate", "value": "/u/{{fixture.user}}" })),
        step("step-03", json!({ "action": "click", "target": { "text": "{{fixture.item}}" } })),
    ]}));
    let ex = extract_scenario(&run, None, Some("demo")).unwrap();
    assert_eq!(ex.fixtures, ["start", "user", "item"]);
    assert!(ex.yaml.contains("{{fixture.start}}"), "{}", ex.yaml);
}

#[test]
fn init_quotes_names_yaml_would_misread() {
    for name in [
        "@acme/app",
        "App: Beta",
        "2048",
        "# one",
        "yes",
        "Plain App",
    ] {
        let tmp = tempdir().unwrap();
        init_project(tmp.path(), name, "web", "npm run dev -- --title \"a: b\"").unwrap();
        let cfg = load_project(tmp.path()).unwrap();
        assert_eq!(cfg.project.name, name);
        assert_eq!(cfg.application.start, "npm run dev -- --title \"a: b\"");
    }
}
