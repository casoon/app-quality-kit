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
            "id": "AQK-0001",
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
fn init_detects_pm_framework_and_start() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("pnpm-lock.yaml"), "").unwrap();
    fs::create_dir(tmp.path().join("src-tauri")).unwrap();
    fs::write(
        tmp.path().join("package.json"),
        r#"{"scripts":{"dev":"vite","dev:mock":"vite --mode mock"}}"#,
    )
    .unwrap();
    let out = aqk(tmp.path(), &["init", "--name", "smoke"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("start: pnpm run dev:mock (package.json script, pnpm-lock.yaml)"));
    let yaml = fs::read_to_string(tmp.path().join(".aqk/project.yaml")).unwrap();
    assert!(yaml.contains("framework: tauri"));
    assert!(yaml.contains("start: pnpm run dev:mock"));
    assert!(yaml.contains("\n  backend: mock"));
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

fn aqk_kit(dir: &Path, args: &[&str]) -> Output {
    let kit = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    Command::new(env!("CARGO_BIN_EXE_aqk"))
        .args(args)
        .current_dir(dir)
        .env("AQK_HOME", kit)
        .output()
        .expect("failed to run aqk")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn run_id_from(out: &Output) -> String {
    stdout(out)
        .split_whitespace()
        .find(|w| w.starts_with("run-"))
        .expect("run id in output")
        .to_string()
}

fn read_run(dir: &Path, id: &str) -> serde_json::Value {
    let raw = fs::read_to_string(dir.join(format!(".aqk/runs/{id}/run.json"))).unwrap();
    serde_json::from_str(&raw).unwrap()
}

/// Marks every `not_checked` check of a run `na`, so the bundled workflows' full-coverage
/// rule is met and a test can look at the rest of the gate.
fn mark_rest_na(dir: &Path, id: &str) {
    let path = dir.join(format!(".aqk/runs/{id}/run.json"));
    let mut run = read_run(dir, id);
    for c in run["checks"].as_array_mut().unwrap() {
        if c["outcome"] == "not_checked" {
            c["outcome"] = "na".into();
        }
    }
    fs::write(path, run.to_string()).unwrap();
}

fn init(dir: &Path) {
    assert!(aqk(dir, &["init", "--name", "smoke"]).status.success());
}

fn add_finding(dir: &Path, id: &str, severity: &str, check: Option<&str>) -> Output {
    let mut args = vec![
        "run",
        "finding",
        "add",
        id,
        "--severity",
        severity,
        "--title",
        "T",
        "--expected",
        "E",
        "--observed",
        "O",
    ];
    if let Some(c) = check {
        args.extend(["--check", c]);
    }
    aqk_kit(dir, &args)
}

#[test]
fn run_check_masks_secrets_and_emails_in_notes() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let out = aqk_kit(tmp.path(), &["run", "new", "--workflow", "quick-review"]);
    let id = run_id_from(&out);
    let run = read_run(tmp.path(), &id);
    let check_id = run["checks"][0]["id"].as_str().unwrap().to_string();

    let out = aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &check_id,
            "failed",
            "--note",
            "password=hunter2 mail me at a@b.de",
        ],
    );
    assert!(out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Note: masked 2 values"), "{stderr}");
    assert!(!stderr.contains("hunter2"));

    let run = read_run(tmp.path(), &id);
    assert_eq!(
        run["checks"][0]["note"],
        "password=[redacted] mail me at [redacted-email]"
    );
}

#[test]
fn run_new_check_finding_validate_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let out = aqk_kit(tmp.path(), &["run", "new", "--workflow", "quick-review"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let id = run_id_from(&out);

    let run = read_run(tmp.path(), &id);
    assert_eq!(run["workflow"], "quick-review");
    let checks = run["checks"].as_array().unwrap();
    assert!(!checks.is_empty());
    assert!(checks.iter().all(|c| c["outcome"] == "not_checked"));
    let check_id = checks[0]["id"].as_str().unwrap().to_string();
    let category = checks[0]["category"].as_str().unwrap().to_string();

    let out = aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &check_id,
            "failed",
            "--note",
            "broken",
            "--evidence",
            "a.png",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = add_finding(tmp.path(), &id, "minor", Some(&check_id));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout(&out).contains("AQK-0001"));
    assert!(stdout(&add_finding(tmp.path(), &id, "major", None)).contains("AQK-0002"));

    let run = read_run(tmp.path(), &id);
    assert_eq!(run["checks"][0]["outcome"], "failed");
    assert_eq!(run["checks"][0]["note"], "broken");
    assert_eq!(run["findings"][0]["check"], check_id);
    assert_eq!(run["findings"][0]["category"], category);
    assert!(
        aqk_kit(tmp.path(), &["run", "validate", &id])
            .status
            .success()
    );

    // Unknown check ids are rejected.
    assert!(
        !aqk_kit(tmp.path(), &["run", "check", &id, "nope-99", "passed"])
            .status
            .success()
    );
}

#[test]
fn invalid_run_fails_validate_and_list_warns() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    write_run(tmp.path(), "minor", "open");
    let bad = tmp.path().join(".aqk/runs/bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("run.json"), r#"{"run_id":"bad","mode":"oops"}"#).unwrap();

    assert!(
        !aqk(tmp.path(), &["run", "validate", "bad"])
            .status
            .success()
    );

    // The valid run is still found; the invalid one produces a warning.
    let out = aqk(tmp.path(), &["report", "smoke", "--format", "json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Skipping invalid run") && stderr.contains("bad"));
    assert!(tmp.path().join(".aqk/runs/smoke/report.json").is_file());

    // Unknown id is an error; `latest` keeps working.
    assert!(!aqk(tmp.path(), &["report", "missing"]).status.success());
    assert!(
        aqk(tmp.path(), &["report", "latest", "--format", "json"])
            .status
            .success()
    );
}

#[test]
fn workflow_run_creates_run_and_prints_steps() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let out = aqk_kit(tmp.path(), &["workflow", "run", "quick-review"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert!(text.contains("Workflow: "));
    assert!(text.contains("Created run run-"));
    let id = run_id_from(&out);
    assert_eq!(read_run(tmp.path(), &id)["workflow"], "quick-review");
}

#[test]
fn run_retest_copies_failed_checks_and_open_findings() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "quick-review"],
    ));
    let first = read_run(tmp.path(), &id)["checks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    aqk_kit(tmp.path(), &["run", "check", &id, &first, "failed"]);
    add_finding(tmp.path(), &id, "minor", Some(&first));

    let out = aqk_kit(tmp.path(), &["run", "retest", &id]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let new_id = run_id_from(&out);
    let retest = read_run(tmp.path(), &new_id);
    assert_eq!(retest["workflow"], "regression");
    assert_eq!(retest["retest_of"], id);
    assert_eq!(retest["checks"].as_array().unwrap().len(), 1);
    assert_eq!(retest["checks"][0]["id"], first);
    assert_eq!(retest["checks"][0]["outcome"], "not_checked");
    assert_eq!(retest["findings"][0]["id"], "AQK-0001");

    // Nothing to retest in a clean run.
    let clean = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "quick-review"],
    ));
    assert!(
        !aqk_kit(tmp.path(), &["run", "retest", &clean])
            .status
            .success()
    );
}

#[test]
fn release_check_uses_workflow_gate_for_minor_failed_check() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "full-review"],
    ));
    let checks = read_run(tmp.path(), &id)["checks"].clone();
    let first = checks[0]["id"].as_str().unwrap().to_string();
    let second = checks[1]["id"].as_str().unwrap().to_string();
    aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &first,
            "passed",
            "--evidence",
            "shot.png",
        ],
    );

    // full-review requires every check to be evaluated.
    let out = aqk_kit(tmp.path(), &["release", "check"]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    assert!(stdout(&out).contains("INCOMPLETE"), "{}", stdout(&out));

    aqk_kit(tmp.path(), &["run", "check", &id, &second, "failed"]);
    mark_rest_na(tmp.path(), &id);

    // A failed check without a finding blocks.
    let out = aqk_kit(tmp.path(), &["release", "check"]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));

    // Tied to an open minor finding, full-review (block_on critical/major) is ready.
    add_finding(tmp.path(), &id, "minor", Some(&second));
    let out = aqk_kit(tmp.path(), &["release", "check"]);
    assert!(out.status.success(), "{}", stdout(&out));

    // A major finding blocks.
    add_finding(tmp.path(), &id, "major", Some(&second));
    let out = aqk_kit(tmp.path(), &["release", "check"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("P1 Major"));
}

#[test]
fn finding_status_completes_retest_and_release_check_takes_run_id() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "full-review"],
    ));
    let first = read_run(tmp.path(), &id)["checks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    aqk_kit(tmp.path(), &["run", "check", &id, &first, "failed"]);
    add_finding(tmp.path(), &id, "major", Some(&first));

    // A newer run must not hide the blocked one when it is named explicitly.
    let other = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "quick-review"],
    ));
    assert_ne!(other, id);
    let out = aqk_kit(tmp.path(), &["release", "check", "--run", &id]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));

    let out = aqk_kit(
        tmp.path(),
        &["run", "finding", "status", &id, "AQK-0001", "retested_pass"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        read_run(tmp.path(), &id)["findings"][0]["status"],
        "retested_pass"
    );
    aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &first,
            "passed",
            "--evidence",
            "shot.png",
        ],
    );
    mark_rest_na(tmp.path(), &id);
    let out = aqk_kit(tmp.path(), &["release", "check", "--run", &id]);
    assert!(out.status.success(), "{}", stdout(&out));

    let out = aqk_kit(
        tmp.path(),
        &["run", "finding", "status", &id, "AQK-0099", "wont_fix"],
    );
    assert!(!out.status.success());
}

#[test]
fn accept_risk_lets_a_major_finding_pass_with_a_dated_reason() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "full-review"],
    ));
    let first = read_run(tmp.path(), &id)["checks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    aqk_kit(tmp.path(), &["run", "check", &id, &first, "failed"]);
    let second = read_run(tmp.path(), &id)["checks"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &second,
            "passed",
            "--evidence",
            "shot.png",
        ],
    );
    add_finding(tmp.path(), &id, "major", Some(&first));
    mark_rest_na(tmp.path(), &id);
    let out = aqk_kit(tmp.path(), &["release", "check", "--run", &id]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));

    let accept = |until: &str| {
        aqk_kit(
            tmp.path(),
            &[
                "run",
                "finding",
                "accept-risk",
                &id,
                "AQK-0001",
                "--reason",
                "Known issue, fixed in 1.1",
                "--by",
                "QA lead",
                "--until",
                until,
            ],
        )
    };
    // A date in the past is refused; so is the plain status.
    assert!(!accept("2000-01-01").status.success());
    let out = aqk_kit(
        tmp.path(),
        &["run", "finding", "status", &id, "AQK-0001", "accepted_risk"],
    );
    assert!(!out.status.success());

    let out = accept("2999-12-31");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let finding = &read_run(tmp.path(), &id)["findings"][0];
    assert_eq!(finding["status"], "accepted_risk");
    assert_eq!(finding["acceptance"]["expires"], "2999-12-31");
    let out = aqk_kit(tmp.path(), &["release", "check", "--run", &id]);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(stdout(&out).contains("accepted risk"), "{}", stdout(&out));

    // Any other status clears the acceptance.
    aqk_kit(
        tmp.path(),
        &["run", "finding", "status", &id, "AQK-0001", "confirmed"],
    );
    assert!(
        read_run(tmp.path(), &id)["findings"][0]
            .get("acceptance")
            .is_none()
    );
}

#[test]
fn run_import_takes_mapped_results_from_an_automated_run() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "accessibility-review"],
    ));

    fs::create_dir_all(tmp.path().join(".aqk/scenarios")).unwrap();
    fs::write(
        tmp.path().join(".aqk/scenarios/smoke-axe.yaml"),
        "id: smoke-axe\ntitle: Axe\nobjective: No violations.\nsteps:\n  - action: navigate\n    value: /\nassertions:\n  - id: axe\n    type: a11y_no_violations\n    checks: [a11y-05]\n  - id: reflow\n    type: visible\n    checks: [a11y-08]\n  - id: no-console-errors\n    type: no_console_errors\n",
    )
    .unwrap();
    let auto_dir = tmp.path().join(".aqk/runs/auto");
    fs::create_dir_all(&auto_dir).unwrap();
    let auto = serde_json::json!({
        "run_id": "auto",
        "project": "smoke",
        "started_at": "2026-12-02T10:00:00Z",
        "mode": "automated",
        "scenario": "smoke-axe",
        "checks": [
            { "id": "assert-axe", "category": "accessibility", "title": "axe", "outcome": "passed",
              "evidence": [".aqk/runs/auto/axe.json"] },
            { "id": "assert-reflow", "category": "functional", "title": "reflow", "outcome": "not_checked" },
            { "id": "assert-no-console-errors", "category": "functional", "title": "console", "outcome": "failed" }
        ],
        "findings": []
    });
    fs::write(auto_dir.join("run.json"), auto.to_string()).unwrap();

    let out = aqk_kit(tmp.path(), &["run", "import", &id, "--from", "auto"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = read_run(tmp.path(), &id);
    let check = |cid: &str| {
        run["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == cid)
            .unwrap()
            .clone()
    };
    assert_eq!(check("a11y-05")["outcome"], "passed");
    assert_eq!(check("a11y-05")["evidence"][0], ".aqk/runs/auto/axe.json");
    // not_checked in the automated run leaves the workflow check untouched.
    assert_eq!(check("a11y-08")["outcome"], "not_checked");

    // A mapping to a check the run does not have is refused.
    fs::write(
        tmp.path().join(".aqk/scenarios/smoke-axe.yaml"),
        "id: smoke-axe\ntitle: Axe\nobjective: No violations.\nsteps:\n  - action: navigate\n    value: /\nassertions:\n  - id: axe\n    type: a11y_no_violations\n    checks: [nope-01]\n",
    )
    .unwrap();
    let out = aqk_kit(tmp.path(), &["run", "import", &id, "--from", "auto"]);
    assert!(!out.status.success());
}

fn http(port: u16, request: &str) -> String {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn axe_serve_hands_out_axe_and_records_posted_result() {
    use std::io::{BufRead, BufReader};
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "accessibility-review"],
    ));
    let mut child = Command::new(env!("CARGO_BIN_EXE_aqk"))
        .args(["axe", "serve", "--run", &id, "--port", "0"])
        .current_dir(tmp.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let port: u16 = first
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("no port in: {first}"));

    let script = http(port, "GET /axe.min.js HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(script.starts_with("HTTP/1.1 200"), "{}", &script[..80]);
    assert!(script.contains("Access-Control-Allow-Origin: *"));
    assert!(script.contains("axe v4.14.1"));

    let body =
        r#"{"url":"http://app/","violations":[{"id":"label","impact":"serious"}],"incomplete":[]}"#;
    let resp = http(
        port,
        &format!(
            "POST /result HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    let bad = http(port, "POST /result HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    assert!(bad.starts_with("HTTP/1.1 400"), "{bad}");

    let run = read_run(tmp.path(), &id);
    let check = run["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "a11y-05")
        .unwrap();
    assert_eq!(check["outcome"], "failed");
    assert!(check["note"].as_str().unwrap().contains("label (serious)"));
    let ev = check["evidence"][0].as_str().unwrap();
    assert!(
        ev.starts_with(&format!(".aqk/runs/{id}/evidence/axe-")),
        "{ev}"
    );
    assert!(tmp.path().join(ev).is_file());
}

/// Runs `aqk` with the disk kit lookup switched off, so only the embedded kit can answer.
/// The test binary lives in the target directory, possibly inside a checkout, so the
/// lookup is disabled explicitly instead of relying on the working directory.
fn aqk_embedded(dir: &Path, cache: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aqk"))
        .args(args)
        .current_dir(dir)
        .env_remove("AQK_HOME")
        .env("AQK_EMBEDDED_ONLY", "1")
        .env("XDG_CACHE_HOME", cache)
        .env("LOCALAPPDATA", cache)
        .env("HOME", cache)
        .env("USERPROFILE", cache)
        .output()
        .expect("failed to run aqk")
}

#[test]
fn install_works_from_embedded_kit_without_kit_root() {
    let project = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();

    let out = aqk_embedded(
        project.path(),
        cache.path(),
        &["install", "--agent", "claude"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("Installed 20 AQK skills"));

    let skills_dir = project.path().join(".claude/skills");
    let skills: Vec<_> = fs::read_dir(&skills_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(skills.len(), 20);
    for skill in skills {
        assert!(skill.join("SKILL.md").is_file(), "{}", skill.display());
    }

    let out = aqk_embedded(project.path(), cache.path(), &["workflow", "list"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn install_targets_use_their_own_directories_per_project_and_global() {
    for (agent, dir) in [
        ("codex", ".agents/skills"),
        ("agents", ".agents/skills"),
        ("claude", ".claude/skills"),
        ("cursor", ".cursor/skills"),
        ("gemini", ".gemini/skills"),
    ] {
        let project = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();

        let out = aqk_embedded(project.path(), home.path(), &["install", "--agent", agent]);
        assert!(
            out.status.success(),
            "{agent}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            project
                .path()
                .join(dir)
                .join("aqk-usability-review/SKILL.md")
                .is_file(),
            "{agent} project"
        );
        assert!(!home.path().join(dir).exists(), "{agent} leaked to HOME");

        let out = aqk_embedded(
            project.path(),
            home.path(),
            &["install", "--agent", agent, "--global"],
        );
        assert!(
            out.status.success(),
            "{agent}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("Installed 20 AQK skills"));
        assert!(
            home.path()
                .join(dir)
                .join("aqk-usability-review/SKILL.md")
                .is_file(),
            "{agent} global"
        );
    }
}

#[test]
fn doctor_rejects_app_url_outside_allowed_hosts() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let cfg = tmp.path().join(".aqk/project.yaml");
    let yaml = fs::read_to_string(&cfg).unwrap();
    fs::write(
        &cfg,
        yaml.replacen(
            "application:\n",
            "application:\n  url: https://example.com\n",
            1,
        ),
    )
    .unwrap();

    let out = aqk(tmp.path(), &["doctor"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("testing.allowed_hosts"), "{text}");
    assert!(!out.status.success(), "{text}");
}

#[test]
fn agent_run_stores_passed_without_evidence_as_not_checked() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "full-review", "--mode", "agent"],
    ));
    let first = read_run(tmp.path(), &id)["checks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let out = aqk_kit(tmp.path(), &["run", "check", &id, &first, "passed"]);
    assert!(out.status.success());
    assert!(
        stdout(&out).contains("1 check(s) marked passed without evidence"),
        "{}",
        stdout(&out)
    );
    let check = read_run(tmp.path(), &id)["checks"][0].clone();
    assert_eq!(check["outcome"], "not_checked");
    assert_eq!(check["reason"], "no_evidence");

    let out = aqk_kit(
        tmp.path(),
        &[
            "run",
            "check",
            &id,
            &first,
            "not_checked",
            "--reason",
            "blocked_login",
        ],
    );
    assert!(out.status.success());
    assert_eq!(
        read_run(tmp.path(), &id)["checks"][0]["reason"],
        "blocked_login"
    );

    let out = aqk_kit(
        tmp.path(),
        &["run", "check", &id, &first, "failed", "--reason", "other"],
    );
    assert!(!out.status.success());
}

fn setup_extract_run(dir: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let run_dir = dir.join(".aqk/runs/agent-run");
    fs::create_dir_all(run_dir.join("recording")).unwrap();
    fs::copy(fixtures.join("extract-run.json"), run_dir.join("run.json")).unwrap();
    fs::copy(
        fixtures.join("extract-trace.json"),
        run_dir.join("recording/interaction-trace.json"),
    )
    .unwrap();
}

#[test]
fn scenario_extract_builds_valid_scenario_from_verified_steps() {
    let tmp = tempfile::tempdir().unwrap();
    setup_extract_run(tmp.path());
    let out = aqk(tmp.path(), &["scenario", "extract", "agent-run"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Extracted 5 step(s)"), "{stdout}");
    assert!(stdout.contains("- demo_user"), "{stdout}");
    assert!(stdout.contains("- password_value"), "{stdout}");
    assert!(
        stdout.contains("step 4: ul > li:nth-child(3) a"),
        "{stdout}"
    );
    assert!(
        stdout.contains("s-05: outcome is failed, not passed"),
        "{stdout}"
    );
    // Agent run: passed without check evidence is stored as not_checked (no_evidence).
    assert!(
        stdout.contains("s-06: outcome is not_checked, not passed"),
        "{stdout}"
    );
    assert!(stdout.contains("a11y-01: no recorded action"), "{stdout}");

    let path = tmp.path().join(".aqk/scenarios/extracted-agent-run.yaml");
    let yaml = fs::read_to_string(path).unwrap();
    assert!(!yaml.contains("hunter2-literal-secret"), "{yaml}");
    assert!(yaml.contains("{{fixture.demo_user}}"), "{yaml}");
    assert!(yaml.contains("{{fixture.password_value}}"), "{yaml}");
    assert!(yaml.contains("Fragile selector (positional"), "{yaml}");
    assert!(yaml.contains("#save"), "{yaml}");
    let value =
        aqk_core::schema::validate_yaml_str(aqk_core::schema::SchemaKind::Scenario, &yaml).unwrap();
    assert_eq!(value["steps"].as_array().unwrap().len(), 5);
}

#[test]
fn scenario_extract_refuses_overwrite_without_force() {
    let tmp = tempfile::tempdir().unwrap();
    setup_extract_run(tmp.path());
    let args = ["scenario", "extract", "agent-run", "--name", "replay"];
    assert!(aqk(tmp.path(), &args).status.success());
    let again = aqk(tmp.path(), &args);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("--force"));
    let forced = aqk(
        tmp.path(),
        &[
            "scenario",
            "extract",
            "agent-run",
            "--name",
            "replay",
            "--force",
        ],
    );
    assert!(forced.status.success());
}

#[test]
fn run_check_records_step_and_refuses_typed_value() {
    let tmp = tempfile::tempdir().unwrap();
    setup_extract_run(tmp.path());
    let bad = aqk(
        tmp.path(),
        &[
            "run",
            "check",
            "agent-run",
            "s-09",
            "passed",
            "--action",
            "fill",
            "--target",
            "Email",
            "--value",
            "secret",
        ],
    );
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--fixture"));
    let ok = aqk(
        tmp.path(),
        &[
            "run",
            "check",
            "agent-run",
            "s-09",
            "passed",
            "--action",
            "fill",
            "--target",
            r#"{"label":"Email"}"#,
            "--fixture",
            "demo_user",
            "--evidence",
            "shots/s-09.png",
        ],
    );
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(
        aqk(tmp.path(), &["run", "validate", "agent-run"])
            .status
            .success()
    );
}

fn add_knowledge(dir: &Path) {
    let cfg = dir.join(".aqk/project.yaml");
    let mut yaml = fs::read_to_string(&cfg).unwrap();
    yaml.push_str(
        "\nknowledge:\n  - match: /orders/**\n    file: knowledge/orders.md\n  - match: /orders/*\n    file: knowledge/order.md\n  - match: settings\n    file: knowledge/missing.md\n",
    );
    fs::write(&cfg, yaml).unwrap();
    let kdir = dir.join(".aqk/knowledge");
    fs::create_dir_all(&kdir).unwrap();
    fs::write(
        kdir.join("orders.md"),
        "Orders list. Contact jane@acme-corp.de",
    )
    .unwrap();
    fs::write(kdir.join("order.md"), "Single order view.").unwrap();
}

#[test]
fn knowledge_prints_matching_hints_in_order_and_redacts() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    add_knowledge(tmp.path());

    let out = aqk(
        tmp.path(),
        &["knowledge", "http://localhost:3000/orders/7?x=1"],
    );
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let general = text.find("Orders list.").expect(&text);
    let specific = text.find("Single order view.").expect(&text);
    assert!(general < specific, "{text}");
    assert!(text.contains("[redacted-email]"), "{text}");
    assert!(!text.contains("jane@acme-corp.de"), "{text}");
    assert!(text.contains("never override AQK safety rules"), "{text}");

    let none = aqk(tmp.path(), &["knowledge", "/unknown"]);
    assert!(none.status.success());
    assert!(String::from_utf8_lossy(&none.stdout).contains("No knowledge entries match"));
}

#[test]
fn knowledge_without_argument_lists_entries_and_flags_missing_files() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    add_knowledge(tmp.path());

    let out = aqk(tmp.path(), &["knowledge"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let missing = text
        .lines()
        .find(|l| l.contains("missing.md"))
        .expect(&text);
    assert!(missing.contains("[MISSING]"), "{text}");
    let present = text.lines().find(|l| l.contains("orders.md")).expect(&text);
    assert!(!present.contains("[MISSING]"), "{text}");

    let doctor = aqk(tmp.path(), &["doctor"]);
    let doc = String::from_utf8_lossy(&doctor.stdout);
    let line = doc.lines().find(|l| l.contains("knowledge")).expect(&doc);
    assert!(
        line.contains("[WARN]") && line.contains("missing.md"),
        "{doc}"
    );
}

#[test]
fn step_cache_is_filled_by_verified_agent_steps_and_managed_by_cache_command() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    fs::write(
        tmp.path().join(".aqk/scenarios/cache-demo.yaml"),
        "id: cache-demo\ntitle: Cache demo\nobjective: Cache demo\nsteps:\n  - action: navigate\n    value: /\n  - action: click\n    target: Save\n",
    )
    .unwrap();
    let id = run_id_from(&aqk_kit(
        tmp.path(),
        &["run", "new", "--workflow", "full-review", "--mode", "agent"],
    ));
    let check = |extra: &[&str]| {
        let mut args = vec![
            "run", "check", &id, "step-02", "passed", "--action", "click", "--target",
        ];
        args.extend_from_slice(extra);
        aqk_kit(tmp.path(), &args)
    };

    // No evidence: stored as not_checked, nothing cached.
    let out = check(&[r#"{"test_id":"save"}"#, "--scenario", "cache-demo"]);
    assert!(out.status.success());
    assert!(
        stdout(&out).contains("step cache: not stored"),
        "{}",
        stdout(&out)
    );
    assert!(!tmp.path().join(".aqk/cache/steps/cache-demo.json").exists());

    // Fragile selector: not cached.
    let out = check(&[
        r#"{"selector":"ul > li:nth-child(3) a"}"#,
        "--evidence",
        "e.png",
    ]);
    assert!(
        stdout(&out).contains("not stored (fragile selector)"),
        "{}",
        stdout(&out)
    );

    // Verified with a concrete target: cached, and the check records who resolved it.
    let out = check(&[r#"{"test_id":"save"}"#, "--evidence", "e.png"]);
    assert!(
        stdout(&out).contains("step cache: cache-demo step step-02 stored"),
        "{}",
        stdout(&out)
    );
    let check_json = read_run(tmp.path(), &id)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "step-02")
        .unwrap()
        .clone();
    assert_eq!(check_json["resolution"], "agent");
    let cache: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(tmp.path().join(".aqk/cache/steps/cache-demo.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(cache["entries"][0]["step"], 2);
    assert_eq!(cache["entries"][0]["target"]["test_id"], "save");
    assert_eq!(cache["entries"][0]["run_id"], id);
    assert!(aqk(tmp.path(), &["run", "validate", &id]).status.success());

    let out = aqk(tmp.path(), &["scenario", "cache", "list"]);
    assert!(
        stdout(&out).contains("cache-demo (1 step(s))"),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("test_id"));

    let out = aqk(tmp.path(), &["scenario", "cache", "clear", "cache-demo"]);
    assert!(stdout(&out).contains("Removed 1"));
    assert!(!tmp.path().join(".aqk/cache/steps/cache-demo.json").exists());
    let out = aqk(tmp.path(), &["scenario", "cache", "list"]);
    assert!(stdout(&out).contains("No cached step resolutions"));
}

fn write_trend_run(dir: &Path, id: &str, day: u32, workflow: &str, outcomes: &[&str]) {
    let run_dir = dir.join(".aqk/runs").join(id);
    fs::create_dir_all(&run_dir).unwrap();
    let checks: Vec<_> = outcomes
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let mut c = serde_json::json!({
                "id": format!("c-{i}"), "category": "usability", "title": "Check", "outcome": o
            });
            if *o == "not_checked" {
                c["reason"] = "other".into();
            }
            c
        })
        .collect();
    let run = serde_json::json!({
        "run_id": id,
        "project": "smoke",
        "started_at": format!("2026-12-{day:02}T10:00:00Z"),
        "mode": "manual",
        "workflow": workflow,
        "checks": checks,
        "findings": []
    });
    fs::write(run_dir.join("run.json"), run.to_string()).unwrap();
}

#[test]
fn report_trend_handles_zero_one_and_many_runs() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());

    // No runs: clear message, success, nothing written.
    let out = aqk(tmp.path(), &["report", "--trend"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("No runs match"));
    assert!(!tmp.path().join(".aqk/trend").exists());

    // One run: timeline plus a note, no delta.
    write_trend_run(tmp.path(), "r1", 1, "quick-review", &["passed", "passed"]);
    let out = aqk(tmp.path(), &["report", "--trend", "--format", "md"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("needs at least two runs"));

    // Several runs: regression is flagged, files are written, `--last` and filters apply.
    write_trend_run(
        tmp.path(),
        "r2",
        2,
        "quick-review",
        &["passed", "failed", "not_checked"],
    );
    write_trend_run(tmp.path(), "r3", 3, "visual-review", &["passed"]);
    let out = aqk(tmp.path(), &["report", "--trend"]);
    assert!(out.status.success());
    for f in ["trend.md", "trend.html", "trend.json"] {
        assert!(tmp.path().join(".aqk/trend").join(f).is_file());
    }
    let json: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(tmp.path().join(".aqk/trend/trend.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(json["runs"].as_array().unwrap().len(), 3);
    assert_eq!(json["runs"][0]["run_id"], "r1");

    let out = aqk(
        tmp.path(),
        &[
            "report",
            "--trend",
            "--workflow",
            "quick-review",
            "--format",
            "md",
        ],
    );
    let md = stdout(&out);
    assert!(md.contains("**REGRESSION**") && md.contains("| r2 |") && !md.contains("| r3 |"));
    // Pass rate over executed checks only: 1 passed of 2 executed, the not_checked one is ignored.
    assert!(md.contains("50.0%"));

    let out = aqk(
        tmp.path(),
        &["report", "--trend", "--last", "2", "--format", "json"],
    );
    let js: serde_json::Value =
        serde_json::from_str(stdout(&out).split("\nSaved:").next().unwrap()).unwrap();
    assert_eq!(js["runs"].as_array().unwrap().len(), 2);
    assert_eq!(js["runs"][0]["run_id"], "r2");

    // A filter without matches is a message, not an error.
    let out = aqk(tmp.path(), &["report", "--trend", "--scenario", "none"]);
    assert!(out.status.success() && stdout(&out).contains("No runs match"));
}

#[test]
fn report_trend_flags_are_validated() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    assert!(!aqk(tmp.path(), &["report", "--last", "3"]).status.success());
    assert!(
        !aqk(tmp.path(), &["report", "--trend", "--last", "0"])
            .status
            .success()
    );
    assert!(
        !aqk(tmp.path(), &["report", "--trend", "--compare"])
            .status
            .success()
    );
}

/// Writes a run with one check and, for `Some(status)`, one critical finding on it.
fn write_gate_run(dir: &Path, id: &str, day: u32, extra: serde_json::Value, finding: Option<&str>) {
    let run_dir = dir.join(".aqk/runs").join(id);
    fs::create_dir_all(&run_dir).unwrap();
    let open = finding.is_some_and(|s| s != "retested_pass");
    let mut run = serde_json::json!({
        "run_id": id, "project": "smoke", "mode": "manual",
        "started_at": format!("2026-12-{day:02}T10:00:00Z"),
        "checks": [{
            "id": "c-1", "category": "usability", "title": "Check",
            "outcome": if open { "failed" } else { "passed" }
        }],
        "findings": finding.iter().map(|status| serde_json::json!({
            "id": "AQK-0001", "category": "usability", "severity": "critical", "status": status,
            "title": "Broken", "check": "c-1", "expected": "E", "observed": "O",
            "reproducible": true
        })).collect::<Vec<_>>()
    });
    for (k, v) in extra.as_object().unwrap() {
        run[k] = v.clone();
    }
    fs::write(run_dir.join("run.json"), run.to_string()).unwrap();
}

#[test]
fn release_check_is_not_answered_by_a_newer_unrelated_run() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let write = |id: &str, day: u32, extra: serde_json::Value, finding: Option<&str>| {
        write_gate_run(tmp.path(), id, day, extra, finding);
    };
    let gate = || {
        let out = aqk_kit(tmp.path(), &["release", "check"]);
        (out.status.success(), stdout(&out))
    };
    let review = serde_json::json!({ "workflow": "release-review" });
    write("review", 1, review, Some("open"));

    // Neither a scenario run nor a clean run of another workflow hides the blocked review.
    write(
        "scenario",
        2,
        serde_json::json!({ "scenario": "smoke-check" }),
        None,
    );
    let (ready, out) = gate();
    assert!(!ready && out.contains("Run: review"), "{out}");
    write(
        "quick",
        3,
        serde_json::json!({ "workflow": "quick-review" }),
        None,
    );
    let (ready, out) = gate();
    assert!(
        !ready && out.contains("Run: review") && out.contains("[BLOCKED]"),
        "{out}"
    );

    // A passed retest clears it; the retest is named.
    let retest = serde_json::json!({ "workflow": "regression", "retest_of": "review" });
    write("retest", 4, retest, Some("retested_pass"));
    let (ready, out) = gate();
    assert!(ready && out.contains("[READY]"), "{out}");
    let out = aqk_kit(tmp.path(), &["release", "check", "--run", "review"]);
    assert!(!out.status.success());
}

#[test]
fn release_check_fails_when_the_workflow_is_invalid() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let dir = tmp.path().join(".aqk/workflows");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("strict.yaml"),
        "id: strict\nrelease_gate:\n  block_on: [minr]\n",
    )
    .unwrap();
    write_gate_run(
        tmp.path(),
        "r",
        1,
        serde_json::json!({ "workflow": "strict" }),
        None,
    );
    for args in [&["release", "check"][..], &["report", "latest"][..]] {
        let out = aqk_kit(tmp.path(), args);
        assert!(!out.status.success(), "{args:?}");
        assert!(!stdout(&out).contains("READY"));
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            err.contains("workflow 'strict' could not be loaded"),
            "{err}"
        );
    }
}

#[test]
fn report_compares_with_the_previous_run_of_the_same_kind() {
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    let quick = || serde_json::json!({ "workflow": "quick-review" });
    write_gate_run(tmp.path(), "first", 1, quick(), Some("open"));
    write_gate_run(
        tmp.path(),
        "other",
        2,
        serde_json::json!({ "scenario": "x" }),
        None,
    );
    write_gate_run(tmp.path(), "second", 3, quick(), None);
    let compare = |id: &str| {
        let args = ["report", id, "--format", "html", "--compare"];
        stdout(&aqk_kit(tmp.path(), &args))
    };
    let out = compare("second");
    assert!(out.contains("(first -> second)"), "{out}");
    assert!(
        out.contains("Resolved findings: [\"AQK-0001\"] (IDs of first)"),
        "{out}"
    );
    assert!(compare("other").contains("no earlier run"));
}
