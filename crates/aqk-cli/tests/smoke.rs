//! Smoke tests against the built `aqk` binary: argument parsing and exit codes.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn aqk(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aqk"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to run aqk")
}

fn write_run(dir: &Path, severity: &str, status: &str) {
    let run_dir = dir.join(".aqk/runs/smoke");
    fs::create_dir_all(&run_dir).unwrap();
    let run = serde_json::json!({
        "run_id": "smoke",
        "project": "smoke",
        "started_at": "2026-12-02T10:00:00Z",
        "mode": "manual",
        "checks": [
            { "id": "c-01", "category": "usability", "title": "Check", "outcome": "passed" }
        ],
        "findings": [{
            "id": "F-001",
            "category": "usability",
            "severity": severity,
            "status": status,
            "title": "Finding",
            "expected": "works",
            "observed": "broken",
            "reproducible": true
        }]
    });
    fs::write(run_dir.join("run.json"), run.to_string()).unwrap();
}

#[test]
fn init_creates_project_and_doctor_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let out = aqk(tmp.path(), &["init", "--name", "smoke"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(tmp.path().join(".aqk/project.yaml").is_file());

    let out = aqk(tmp.path(), &["doctor"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("Doctor"));
}

#[test]
fn unknown_subcommand_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let out = aqk(tmp.path(), &["no-such-command"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn release_check_exit_codes() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(
        aqk(tmp.path(), &["init", "--name", "smoke"])
            .status
            .success()
    );

    // No run yet: error, non-zero.
    assert!(!aqk(tmp.path(), &["release", "check"]).status.success());

    write_run(tmp.path(), "critical", "open");
    let out = aqk(tmp.path(), &["release", "check"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("Release blocked"));

    write_run(tmp.path(), "critical", "retested_pass");
    let out = aqk(tmp.path(), &["release", "check"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
