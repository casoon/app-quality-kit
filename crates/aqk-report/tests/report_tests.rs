use aqk_core::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, NotCheckedReason, RunRecord,
    Severity, WorkflowReleaseGate,
};
use aqk_report::{
    Lang, ReleaseStatus, TrendMetric, build_trend, compare_runs, evaluate_release,
    evaluate_release_with_gate, export_finding_to_github_issue, render_html, render_html_lang,
    render_json, render_json_lang, render_markdown, render_markdown_lang, render_trend_html,
    render_trend_json, render_trend_markdown, summarize_run,
};
use chrono::Utc;
use std::collections::BTreeMap;

fn sample_run(id: &str, checks: Vec<CheckResult>, findings: Vec<Finding>) -> RunRecord {
    RunRecord {
        warnings: Vec::new(),
        run_id: id.to_string(),
        project: "DemoApp".to_string(),
        started_at: Utc::now(),
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Manual,
        workflow: None,
        retest_of: None,
        skill: Some("aqk-usability-review".to_string()),
        scenario: None,
        platform: Some("macos".to_string()),
        git_commit: Some("1234567".to_string()),
        tool_versions: BTreeMap::new(),
        checks,
        findings,
    }
}

#[test]
fn metrics_exclude_not_checked_and_na_from_pass_rate() {
    let run = sample_run(
        "run-1",
        vec![
            CheckResult {
                reason: None,
                id: "c1".into(),
                category: "usability".into(),
                title: "Nav clear".into(),
                outcome: CheckOutcome::Passed,
                note: None,
                evidence: vec![],
                step: None,
                resolution: None,
            },
            CheckResult {
                reason: None,
                id: "c2".into(),
                category: "usability".into(),
                title: "Save feedback".into(),
                outcome: CheckOutcome::Failed,
                note: None,
                evidence: vec![],
                step: None,
                resolution: None,
            },
            CheckResult {
                reason: None,
                id: "c3".into(),
                category: "usability".into(),
                title: "Screen reader".into(),
                outcome: CheckOutcome::NotChecked,
                note: None,
                evidence: vec![],
                step: None,
                resolution: None,
            },
            CheckResult {
                reason: None,
                id: "c4".into(),
                category: "usability".into(),
                title: "Mobile layout".into(),
                outcome: CheckOutcome::Na,
                note: None,
                evidence: vec![],
                step: None,
                resolution: None,
            },
        ],
        vec![],
    );

    let summary = summarize_run(&run, false);
    assert_eq!(summary.total_passed, 1);
    assert_eq!(summary.total_failed, 1);
    assert_eq!(summary.total_not_checked, 1);
    assert_eq!(summary.total_na, 1);
    // 1 passed out of 2 executed = 50.0% (not 25% and not 75%)
    assert_eq!(summary.overall_pass_rate_percent, Some(50.0));
}

#[test]
fn release_gate_blocks_on_open_critical_or_major_and_allows_minor() {
    let minor_finding = Finding {
        id: "AQK-0002".into(),
        category: "visual".into(),
        severity: Severity::Minor,
        status: FindingStatus::Open,
        title: "Slight alignment offset".into(),
        scenario: None,
        skill: None,
        check: Vec::new(),
        step: None,
        platform: None,
        source: None,
        expected: "Aligned".into(),
        observed: "2px off".into(),
        reproducible: true,
        steps: Vec::new(),
        evidence: vec![],
        recommendation: None,
        github_issue: None,
        created_at: None,
        acceptance: None,
    };

    let pass_check = CheckResult {
        reason: None,
        id: "c1".into(),
        category: "usability".into(),
        title: "Check 1".into(),
        outcome: CheckOutcome::Passed,
        note: None,
        evidence: vec![],
        step: None,
        resolution: None,
    };

    let run_minor = sample_run(
        "run-minor",
        vec![pass_check.clone()],
        vec![minor_finding.clone()],
    );
    assert_eq!(
        evaluate_release(&run_minor, false).status,
        ReleaseStatus::Ready
    );

    let mut major_finding = minor_finding;
    major_finding.severity = Severity::Major;
    let run_major = sample_run("run-major", vec![pass_check], vec![major_finding]);
    assert_eq!(
        evaluate_release(&run_major, false).status,
        ReleaseStatus::Blocked
    );
}

#[test]
fn renders_markdown_html_json_and_compares_runs() {
    let run1 = sample_run(
        "run-001",
        vec![CheckResult {
            reason: None,
            id: "c1".into(),
            category: "usability".into(),
            title: "Check 1".into(),
            outcome: CheckOutcome::Failed,
            note: None,
            evidence: vec![],
            step: None,
            resolution: None,
        }],
        vec![Finding {
            id: "AQK-0001".into(),
            category: "usability".into(),
            severity: Severity::Major,
            status: FindingStatus::Open,
            title: "Missing toast".into(),
            scenario: None,
            skill: None,
            check: Vec::new(),
            step: None,
            platform: None,
            source: None,
            expected: "Toast".into(),
            observed: "None".into(),
            reproducible: true,
            steps: Vec::new(),
            evidence: vec![],
            recommendation: None,
            github_issue: None,
            created_at: None,
            acceptance: None,
        }],
    );

    let run2 = sample_run(
        "run-002",
        vec![CheckResult {
            reason: None,
            id: "c1".into(),
            category: "usability".into(),
            title: "Check 1".into(),
            outcome: CheckOutcome::Passed,
            note: None,
            evidence: vec![],
            step: None,
            resolution: None,
        }],
        vec![],
    );

    let md = render_markdown(&run1, false);
    assert!(md.contains("P1 Major"));
    assert!(md.contains("BLOCKED"));

    let html = render_html(&run2, false);
    assert!(html.contains("READY"));

    let js = render_json(&run2, false).unwrap();
    assert!(js.contains("\"overall_pass_rate_percent\": 100.0"));

    let cmp = compare_runs(&run1, &run2);
    assert_eq!(cmp.pass_rate_delta, Some(100.0));
    assert_eq!(cmp.resolved_findings, vec!["AQK-0001"]);
    assert_eq!(cmp.newly_passing_checks, vec!["c1"]);
}

#[test]
fn github_issue_export_requires_approval_and_confirmed_status() {
    let finding = Finding {
        id: "AQK-0009".into(),
        category: "usability".into(),
        severity: Severity::Major,
        status: FindingStatus::Open,
        title: "Unconfirmed".into(),
        scenario: None,
        skill: None,
        check: Vec::new(),
        step: None,
        platform: None,
        source: None,
        expected: "A".into(),
        observed: "B".into(),
        reproducible: true,
        steps: Vec::new(),
        evidence: vec![],
        recommendation: None,
        github_issue: None,
        created_at: None,
        acceptance: None,
    };

    assert!(export_finding_to_github_issue(&finding, "casoon/example", false).is_err());
    assert!(export_finding_to_github_issue(&finding, "casoon/example", true).is_err());
}

fn check(id: &str, outcome: CheckOutcome) -> CheckResult {
    CheckResult {
        reason: None,
        id: id.into(),
        category: "keyboard".into(),
        title: format!("Check {id}"),
        outcome,
        note: None,
        evidence: vec![],
        step: None,
        resolution: None,
    }
}

fn finding_for(check: Option<&str>, severity: Severity, status: FindingStatus) -> Finding {
    Finding {
        id: "AQK-0001".into(),
        category: "keyboard".into(),
        severity,
        status,
        title: "Finding".into(),
        scenario: None,
        skill: None,
        check: check.into_iter().map(String::from).collect(),
        step: None,
        platform: None,
        source: None,
        expected: "works".into(),
        observed: "broken".into(),
        reproducible: true,
        steps: Vec::new(),
        evidence: vec![],
        recommendation: None,
        github_issue: None,
        created_at: None,
        acceptance: None,
    }
}

#[test]
fn failed_check_tied_to_open_minor_finding_does_not_block() {
    let gate = WorkflowReleaseGate::default();
    let checks = vec![
        check("kbd-01", CheckOutcome::Passed),
        check("kbd-02", CheckOutcome::Failed),
    ];
    let tied = sample_run(
        "r1",
        checks.clone(),
        vec![finding_for(
            Some("kbd-02"),
            Severity::Minor,
            FindingStatus::Open,
        )],
    );
    assert_eq!(
        evaluate_release_with_gate(&tied, &gate, false).status,
        ReleaseStatus::Ready
    );
    // Without a link (or with an already retested finding) the failed check still blocks.
    let untied = sample_run(
        "r2",
        checks.clone(),
        vec![finding_for(None, Severity::Minor, FindingStatus::Open)],
    );
    assert_eq!(
        evaluate_release(&untied, false).status,
        ReleaseStatus::Blocked
    );
    let stale = sample_run(
        "r3",
        checks,
        vec![finding_for(
            Some("kbd-02"),
            Severity::Minor,
            FindingStatus::RetestedPass,
        )],
    );
    assert_eq!(
        evaluate_release(&stale, false).status,
        ReleaseStatus::Blocked
    );
}

#[test]
fn gate_block_on_decides_which_findings_block() {
    let run = sample_run(
        "r1",
        vec![
            check("kbd-01", CheckOutcome::Passed),
            check("kbd-02", CheckOutcome::Failed),
        ],
        vec![finding_for(
            Some("kbd-02"),
            Severity::Minor,
            FindingStatus::Open,
        )],
    );
    let strict = WorkflowReleaseGate {
        block_on: vec![Severity::Critical, Severity::Major, Severity::Minor],
        require_all_checked: false,
        min_checked: None,
    };
    let eval = evaluate_release_with_gate(&run, &strict, false);
    assert_eq!(eval.status, ReleaseStatus::Blocked);
    assert!(eval.reason.contains("P2 Minor"));

    let major = sample_run(
        "r2",
        vec![check("kbd-01", CheckOutcome::Passed)],
        vec![finding_for(None, Severity::Major, FindingStatus::Open)],
    );
    assert_eq!(
        evaluate_release(&major, false).status,
        ReleaseStatus::Blocked
    );
    let lenient = WorkflowReleaseGate {
        block_on: vec![Severity::Critical],
        require_all_checked: false,
        min_checked: None,
    };
    assert_eq!(
        evaluate_release_with_gate(&major, &lenient, false).status,
        ReleaseStatus::Ready
    );
}

#[test]
fn accepted_risk_passes_until_it_expires() {
    use aqk_core::models::RiskAcceptance;
    let pass = vec![check("kbd-01", CheckOutcome::Passed)];
    let accepted = |expires: &str| {
        let mut f = finding_for(None, Severity::Critical, FindingStatus::AcceptedRisk);
        f.acceptance = Some(RiskAcceptance {
            reason: "Fix ships with the next release".into(),
            accepted_by: "QA lead".into(),
            expires: expires.parse().unwrap(),
        });
        sample_run("r1", pass.clone(), vec![f])
    };

    let valid = evaluate_release(&accepted("2999-12-31"), false);
    assert_eq!(valid.status, ReleaseStatus::Ready, "{}", valid.reason);
    assert_eq!(valid.accepted_risks, 1);
    assert_eq!(valid.open_critical, 0);
    assert!(valid.reason.contains("1 finding(s) pass as accepted risk"));

    let expired = evaluate_release(&accepted("2000-01-01"), false);
    assert_eq!(expired.status, ReleaseStatus::Blocked);
    assert!(
        expired.reason.contains("(accepted_risk expired)"),
        "{}",
        expired.reason
    );

    // Without an acceptance record the status alone never passes.
    let bare = sample_run(
        "r2",
        pass.clone(),
        vec![finding_for(
            None,
            Severity::Major,
            FindingStatus::AcceptedRisk,
        )],
    );
    assert_eq!(
        evaluate_release(&bare, false).status,
        ReleaseStatus::Blocked
    );

    let md = render_markdown(&accepted("2999-12-31"), false);
    assert!(md.contains("Accepted risk:** Fix ships with the next release (accepted by QA lead, valid until 2999-12-31)"), "{md}");
}

#[test]
fn gate_enforces_retest_for_all_non_retested_pass_findings() {
    let pass = vec![check("kbd-01", CheckOutcome::Passed)];
    for status in [
        FindingStatus::Open,
        FindingStatus::Confirmed,
        FindingStatus::WontFix,
        FindingStatus::Duplicate,
    ] {
        let run = sample_run(
            "r1",
            pass.clone(),
            vec![finding_for(None, Severity::Major, status)],
        );
        let eval = evaluate_release(&run, false);
        assert_eq!(eval.status, ReleaseStatus::Blocked, "{status:?}");
        assert!(eval.reason.contains("1 P1 Major finding(s) not retested"));
    }
    let wont_fix = sample_run(
        "r2",
        pass.clone(),
        vec![finding_for(None, Severity::Major, FindingStatus::WontFix)],
    );
    assert!(
        evaluate_release(&wont_fix, false)
            .reason
            .contains("(wont_fix)")
    );
    let retested = sample_run(
        "r3",
        pass.clone(),
        vec![finding_for(
            None,
            Severity::Major,
            FindingStatus::RetestedPass,
        )],
    );
    assert_eq!(
        evaluate_release(&retested, false).status,
        ReleaseStatus::Ready
    );
    // An accepted minor only blocks when the workflow blocks on minor.
    let minor = sample_run(
        "r4",
        pass,
        vec![finding_for(None, Severity::Minor, FindingStatus::WontFix)],
    );
    assert_eq!(evaluate_release(&minor, false).status, ReleaseStatus::Ready);
    let strict = WorkflowReleaseGate {
        block_on: vec![Severity::Critical, Severity::Major, Severity::Minor],
        require_all_checked: false,
        min_checked: None,
    };
    assert_eq!(
        evaluate_release_with_gate(&minor, &strict, false).status,
        ReleaseStatus::Blocked
    );
}

#[test]
fn workflow_gate_requires_coverage() {
    let run = sample_run(
        "cov",
        vec![
            check("c-01", CheckOutcome::Passed),
            check("c-02", CheckOutcome::Na),
            check("c-03", CheckOutcome::Passed),
            check("c-04", CheckOutcome::NotChecked),
        ],
        vec![],
    );
    let all = WorkflowReleaseGate {
        require_all_checked: true,
        ..WorkflowReleaseGate::default()
    };
    assert_eq!(
        evaluate_release_with_gate(&run, &all, false).status,
        ReleaseStatus::Incomplete
    );

    let share = |min| WorkflowReleaseGate {
        min_checked: Some(min),
        ..WorkflowReleaseGate::default()
    };
    let eval = evaluate_release_with_gate(&run, &share(0.8), false);
    assert_eq!(eval.status, ReleaseStatus::Incomplete);
    assert!(eval.reason.contains("3 of 4"), "{}", eval.reason);
    assert_eq!(
        evaluate_release_with_gate(&run, &share(0.75), false).status,
        ReleaseStatus::Ready
    );
}

fn one_failed_check_run() -> RunRecord {
    sample_run(
        "run-lang",
        vec![CheckResult {
            reason: None,
            id: "c1".into(),
            category: "usability".into(),
            title: "Check 1".into(),
            outcome: CheckOutcome::Failed,
            note: None,
            evidence: vec![],
            step: None,
            resolution: None,
        }],
        vec![],
    )
}

#[test]
fn german_report_uses_german_text_and_lang_attribute() {
    let run = one_failed_check_run();
    let gate = WorkflowReleaseGate::default();
    let (lang, fell_back) = Lang::resolve("de-AT");
    assert_eq!(lang, Lang::De);
    assert!(!fell_back);

    let md = render_markdown_lang(&run, &gate, false, lang);
    assert!(md.contains("# Qualitätsbericht — DemoApp"));
    assert!(md.contains("## Zusammenfassung"));
    assert!(md.contains("## Befunde"));
    assert!(md.contains("BLOCKIERT"));
    assert!(md.contains("Release blockiert:"));
    assert!(!md.contains("Quality Report"));

    let html = render_html_lang(&run, &gate, false, lang);
    assert!(html.contains("<html lang=\"de\">"));
    assert!(html.contains("<h2>Befunde</h2>"));
    assert!(html.contains("Nicht geprüft"));

    let js = render_json_lang(&run, &gate, false, lang).unwrap();
    assert!(js.contains("\"language\": \"de\""));
    assert!(js.contains("\"total_failed\": 1"));
}

#[test]
fn unsupported_language_falls_back_to_english() {
    let (lang, fell_back) = Lang::resolve("fr");
    assert_eq!(lang, Lang::En);
    assert!(fell_back);
    assert_eq!(Lang::resolve("en-GB"), (Lang::En, false));

    let run = one_failed_check_run();
    let gate = WorkflowReleaseGate::default();
    let md = render_markdown_lang(&run, &gate, false, lang);
    assert!(md.contains("# Quality Report — DemoApp"));
    let html = render_html_lang(&run, &gate, false, lang);
    assert!(html.contains("<html lang=\"en\">"));
}

#[test]
fn reports_group_not_checked_by_reason() {
    let mut blocked = check("a11y-01", CheckOutcome::NotChecked);
    blocked.reason = Some(NotCheckedReason::BlockedLogin);
    let mut no_ev = check("a11y-02", CheckOutcome::NotChecked);
    no_ev.reason = Some(NotCheckedReason::NoEvidence);
    let plain = check("a11y-03", CheckOutcome::NotChecked);
    let run = sample_run(
        "run-reasons",
        vec![
            blocked,
            no_ev,
            plain,
            check("a11y-04", CheckOutcome::Passed),
        ],
        vec![],
    );

    let en = render_markdown(&run, false);
    assert!(en.contains("## Not Checked by Reason"));
    assert!(en.contains("- **Blocked by login** (1): a11y-01"));
    assert!(en.contains("- **No evidence** (1): a11y-02"));
    assert!(en.contains("- **No reason given** (1): a11y-03"));

    let de = render_markdown_lang(&run, &WorkflowReleaseGate::default(), false, Lang::De);
    assert!(de.contains("## Nicht geprüft nach Grund"));
    assert!(de.contains("- **Durch Login blockiert** (1): a11y-01"));
    assert!(de.contains("- **Kein Nachweis** (1): a11y-02"));

    let html = render_html(&run, false);
    assert!(html.contains("<strong>Blocked by login</strong> (1): a11y-01"));

    let none = sample_run("run-none", vec![check("x", CheckOutcome::Passed)], vec![]);
    assert!(!render_markdown(&none, false).contains("Not Checked by Reason"));
}

#[test]
fn reports_count_step_resolutions() {
    use aqk_core::models::Resolution;
    let mut a = check("step-01", CheckOutcome::Passed);
    a.resolution = Some(Resolution::Cache);
    let mut b = check("step-02", CheckOutcome::Passed);
    b.resolution = Some(Resolution::Cache);
    let mut c = check("step-03", CheckOutcome::Passed);
    c.resolution = Some(Resolution::Agent);
    let run = sample_run(
        "run-res",
        vec![a, b, c, check("x", CheckOutcome::Passed)],
        vec![],
    );

    let en = render_markdown(&run, false);
    assert!(en.contains("## Step Resolution"));
    assert!(en.contains("- **From cache**: 2"));
    assert!(en.contains("- **Resolved by agent**: 1"));
    let de = render_markdown_lang(&run, &WorkflowReleaseGate::default(), false, Lang::De);
    assert!(de.contains("## Auflösung der Schritte"));
    assert!(de.contains("- **Aus dem Cache**: 2"));
    assert!(render_html(&run, false).contains("<strong>From cache</strong>: 2"));

    let none = sample_run("run-none", vec![check("x", CheckOutcome::Passed)], vec![]);
    assert!(!render_markdown(&none, false).contains("Step Resolution"));
}

#[test]
fn run_warnings_are_listed_in_markdown_and_html_without_changing_the_counts() {
    let mut run = sample_run(
        "run-w",
        vec![check("step-01", CheckOutcome::Passed)],
        vec![],
    );
    run.warnings = vec!["App window not visible <at start>".to_string()];
    let md = render_markdown(&run, false);
    assert!(md.contains("## Run Warnings\n\n- App window not visible <at start>\n"));
    let de = render_markdown_lang(&run, &WorkflowReleaseGate::default(), false, Lang::De);
    assert!(de.contains("## Hinweise zum Lauf"));
    let html = render_html(&run, false);
    assert!(html.contains("<li>App window not visible &lt;at start&gt;</li>"));
    assert_eq!(summarize_run(&run, false).total_passed, 1);

    run.warnings.clear();
    assert!(!render_markdown(&run, false).contains("Run Warnings"));
}

fn trend_run(
    id: &str,
    day: i64,
    checks: Vec<CheckResult>,
    findings: Vec<Finding>,
) -> (RunRecord, WorkflowReleaseGate) {
    let mut run = sample_run(id, checks, findings);
    run.started_at = chrono::DateTime::parse_from_rfc3339("2026-12-01T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
        + chrono::Duration::days(day);
    (run, WorkflowReleaseGate::default())
}

#[test]
fn trend_with_zero_or_one_run_has_no_delta_and_a_clear_message() {
    let empty = build_trend(&[], Lang::En);
    assert!(empty.runs.is_empty() && empty.delta.is_none());
    assert!(render_trend_markdown(&empty, Lang::En).contains("No runs match"));
    assert!(render_trend_html(&empty, Lang::En).contains("No runs match"));
    assert!(
        render_trend_json(&empty, Lang::En)
            .unwrap()
            .contains("\"delta\": null")
    );

    let one = build_trend(
        &[trend_run(
            "a",
            0,
            vec![check("c1", CheckOutcome::Passed)],
            vec![],
        )],
        Lang::En,
    );
    assert_eq!(one.runs.len(), 1);
    assert!(one.delta.is_none());
    let md = render_trend_markdown(&one, Lang::En);
    assert!(md.contains("needs at least two runs") && md.contains("| a |"));
    assert!(!md.contains("Change, oldest to newest"));
    assert!(render_trend_markdown(&one, Lang::De).contains("mindestens zwei"));
}

#[test]
fn trend_pass_rate_excludes_not_checked_and_na_and_orders_chronologically() {
    // The newer run is passed first: input order must not matter.
    let newer = trend_run(
        "new",
        2,
        vec![
            check("c1", CheckOutcome::Passed),
            check("c2", CheckOutcome::Failed),
            check("c3", CheckOutcome::NotChecked),
            check("c4", CheckOutcome::Na),
        ],
        vec![finding_for(None, Severity::Major, FindingStatus::Open)],
    );
    let older = trend_run(
        "old",
        0,
        vec![
            check("c1", CheckOutcome::Passed),
            check("c3", CheckOutcome::Na),
        ],
        vec![],
    );
    let trend = build_trend(&[newer, older], Lang::En);
    assert_eq!(trend.runs[0].run_id, "old");
    assert_eq!(trend.runs[0].pass_rate_percent, Some(100.0));
    assert_eq!(trend.runs[1].pass_rate_percent, Some(50.0));
    assert_eq!(trend.runs[1].not_checked, 1);
    assert_eq!(trend.runs[1].open_major, 1);

    let delta = trend.delta.clone().unwrap();
    assert_eq!(delta.pass_rate_delta, Some(-50.0));
    assert_eq!(delta.failed_delta, 1);
    assert_eq!(delta.open_major_delta, 1);
    assert_eq!(delta.gate_from, ReleaseStatus::Ready);
    assert_eq!(delta.gate_to, ReleaseStatus::Blocked);
    for m in [
        TrendMetric::PassRate,
        TrendMetric::Failed,
        TrendMetric::NotChecked,
        TrendMetric::OpenMajor,
        TrendMetric::Gate,
    ] {
        assert!(delta.regressions.contains(&m), "{m:?}");
    }
    assert!(!delta.regressions.contains(&TrendMetric::OpenCritical));

    let md = render_trend_markdown(&trend, Lang::En);
    assert!(md.contains("**REGRESSION**") && md.contains("BLOCKED"));
    let de = render_trend_markdown(&trend, Lang::De);
    assert!(de.contains("VERSCHLECHTERUNG") && de.contains("Qualitätsverlauf"));
    let html = render_trend_html(&trend, Lang::De);
    assert!(html.contains("lang=\"de\"") && html.contains("class=\"regression\""));
}

#[test]
fn trend_improvement_is_not_a_regression_and_evidence_does_not_change_pass_rate() {
    let mut motion_failed = check("loaf-budget", CheckOutcome::Failed);
    motion_failed.category = "performance".into();
    let mut old = trend_run(
        "old",
        0,
        vec![motion_failed, check("c1", CheckOutcome::Passed)],
        vec![],
    );
    old.0.warnings = vec!["window hidden".into(), "slow start".into()];
    let mut motion_ok = check("rendering-budget", CheckOutcome::Passed);
    motion_ok.category = "performance".into();
    let new = trend_run(
        "new",
        1,
        vec![motion_ok, check("c1", CheckOutcome::Passed)],
        vec![],
    );
    let trend = build_trend(&[old, new], Lang::En);
    assert_eq!(trend.runs[0].motion_checks, 1);
    assert_eq!(trend.runs[0].motion_failed, 1);
    assert_eq!(trend.runs[0].warnings, 2);
    // Warnings and motion checks leave the pass rate at passed / (passed + failed).
    assert_eq!(trend.runs[0].pass_rate_percent, Some(50.0));
    assert_eq!(trend.runs[1].pass_rate_percent, Some(100.0));
    let delta = trend.delta.clone().unwrap();
    assert!(delta.regressions.is_empty());
    assert_eq!(delta.warnings_delta, -2);
    assert!(render_trend_markdown(&trend, Lang::En).contains("No regressions"));
    let json = render_trend_json(&trend, Lang::En).unwrap();
    assert!(json.contains("\"motion_failed\": 1") && json.contains("\"language\": \"en\""));
}

#[test]
fn one_finding_can_cover_several_failed_checks() {
    let gate = WorkflowReleaseGate::default();
    let checks = vec![
        check("kbd-01", CheckOutcome::Failed),
        check("kbd-02", CheckOutcome::Failed),
        check("kbd-03", CheckOutcome::Passed),
    ];
    let mut f = finding_for(Some("kbd-01"), Severity::Minor, FindingStatus::Open);
    let partly = sample_run("r1", checks.clone(), vec![f.clone()]);
    assert_eq!(
        evaluate_release_with_gate(&partly, &gate, false).status,
        ReleaseStatus::Blocked
    );
    f.check.push("kbd-02".into());
    let both = sample_run("r1", checks, vec![f]);
    assert_eq!(
        evaluate_release_with_gate(&both, &gate, false).status,
        ReleaseStatus::Ready
    );
}

#[test]
fn sarif_maps_severities_skips_retested_and_marks_accepted_risk() {
    use aqk_core::models::RiskAcceptance;

    let mut crit = finding_for(Some("c1"), Severity::Critical, FindingStatus::Open);
    crit.id = "AQK-0001".into();
    crit.category = "accessibility".into();
    crit.evidence = vec!["evidence/a11y.json".into()];

    let mut minor = finding_for(Some("c2"), Severity::Minor, FindingStatus::Confirmed);
    minor.id = "AQK-0002".into();
    minor.category = "visual".into();

    let mut retested = finding_for(Some("c3"), Severity::Major, FindingStatus::RetestedPass);
    retested.id = "AQK-0003".into();

    let mut accepted = finding_for(Some("c4"), Severity::Major, FindingStatus::AcceptedRisk);
    accepted.id = "AQK-0004".into();
    accepted.category = "performance".into();
    accepted.acceptance = Some(RiskAcceptance {
        reason: "Deferred".into(),
        accepted_by: "qa".into(),
        expires: Utc::now().date_naive() + chrono::Duration::days(7),
    });

    let run = sample_run(
        "run-sarif",
        vec![check("c1", CheckOutcome::Passed)],
        vec![crit, minor, retested, accepted],
    );
    let raw = aqk_report::render_sarif(&run, false).unwrap();
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap();

    assert_eq!(v["version"], "2.1.0");
    let results = v["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);

    assert_eq!(results[0]["ruleId"], "aqk/accessibility");
    assert_eq!(results[0]["level"], "error");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        ".aqk/project.yaml"
    );
    let related = |r: &serde_json::Value, i: usize| {
        r["relatedLocations"][i]["physicalLocation"]["artifactLocation"]["uri"].clone()
    };
    assert_eq!(related(&results[0], 0), "evidence/a11y.json");
    assert_eq!(results[0]["properties"]["findingId"], "AQK-0001");

    assert_eq!(results[1]["ruleId"], "aqk/visual");
    assert_eq!(results[1]["level"], "warning");
    assert_eq!(related(&results[1], 0), ".aqk/runs/run-sarif/run.json");

    assert_eq!(results[2]["ruleId"], "aqk/performance");
    assert_eq!(results[2]["level"], "note");
    assert_eq!(results[2]["properties"]["acceptedRisk"], true);

    let rules = v["runs"][0]["tool"]["driver"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 3);
}

#[test]
fn pr_comment_includes_gate_delta_and_active_findings() {
    let prev = sample_run(
        "run-prev",
        vec![
            check("c1", CheckOutcome::Passed),
            check("c2", CheckOutcome::Failed),
        ],
        vec![],
    );
    let mut active = finding_for(Some("c2"), Severity::Major, FindingStatus::Open);
    active.id = "AQK-0010".into();
    active.title = "Broken save".into();
    let mut done = finding_for(Some("c1"), Severity::Minor, FindingStatus::RetestedPass);
    done.id = "AQK-0011".into();
    done.title = "Already fixed".into();

    let mut curr = sample_run(
        "run-curr",
        vec![
            check("c1", CheckOutcome::Passed),
            check("c2", CheckOutcome::Passed),
            check("c3", CheckOutcome::NotChecked),
        ],
        vec![active, done],
    );
    curr.warnings = vec!["Window minimized".into()];

    let cmp = compare_runs(&prev, &curr);
    let md = aqk_report::render_pr_comment(
        &curr,
        &WorkflowReleaseGate::default(),
        false,
        Some(&cmp),
        Lang::En,
    );

    assert!(md.contains("### AQK BLOCKED — `run-curr`"));
    assert!(md.contains("100.0% (+50.0%)"));
    assert!(md.contains("AQK-0010"));
    assert!(md.contains("Broken save"));
    assert!(!md.contains("AQK-0011"));
    assert!(md.contains("#### Not Checked"));
    assert!(md.contains("#### Warnings"));
    assert!(md.contains("Window minimized"));
}

#[test]
fn html_report_renders_visual_evidence_gallery() {
    let mut visual = check("vis-01", CheckOutcome::Failed);
    visual.title = "Header layout".into();
    // Evidence paths are relative to the project root, report.html lies in the run directory.
    visual.evidence = vec![
        ".aqk/runs/run-vis/evidence/visual-header.png".into(),
        "shots/visual-header-diff.png".into(),
    ];
    let run = sample_run("run-vis", vec![visual], vec![]);
    let html = render_html(&run, false);
    assert!(html.contains("<h2>Visual Evidence</h2>"));
    assert!(html.contains("src=\"evidence/visual-header.png\""));
    assert!(html.contains("src=\"../../../shots/visual-header-diff.png\""));
    let german = render_html_lang(&run, &WorkflowReleaseGate::default(), false, Lang::De);
    assert!(german.contains("<h2>Visuelle Belege</h2>"));
}

#[test]
fn html_finding_card_shows_status_recommendation_steps_and_evidence() {
    let mut f = finding_for(Some("c1"), Severity::Major, FindingStatus::RetestedPass);
    f.recommendation = Some("Use <button>".into());
    f.steps = vec!["Open settings".into()];
    f.evidence = vec!["shots/a.png".into()];
    let run = sample_run("run-card", vec![check("c1", CheckOutcome::Passed)], vec![f]);
    let html = render_html(&run, false);
    for part in [
        "class=\"finding resolved\"",
        "<strong>Status:</strong> retested_pass",
        "Use &lt;button&gt;",
        "<li>Open settings</li>",
        "<strong>Evidence:</strong> shots/a.png",
    ] {
        assert!(html.contains(part), "missing {part}");
    }
}

#[test]
fn findings_are_matched_by_content_not_by_their_id_in_the_run() {
    let titled = |id: &str, title: &str| {
        let mut f = finding_for(Some("c1"), Severity::Major, FindingStatus::Open);
        f.id = id.into();
        f.title = title.into();
        f
    };
    let checks = || vec![check("c1", CheckOutcome::Failed)];
    let prev = sample_run(
        "run-a",
        checks(),
        vec![
            titled("AQK-0001", "Save fails"),
            titled("AQK-0002", "Crash"),
        ],
    );
    let curr = sample_run(
        "run-b",
        checks(),
        vec![titled("AQK-0001", "Typo"), titled("AQK-0002", "Save fails")],
    );
    let cmp = compare_runs(&prev, &curr);
    assert_eq!(cmp.new_findings, ["AQK-0001"]);
    assert_eq!(cmp.resolved_findings, ["AQK-0002"]);

    let fingerprints = |run: &RunRecord| -> Vec<String> {
        let raw = aqk_report::render_sarif(run, false).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let results = v["runs"][0]["results"].as_array().unwrap().clone();
        results
            .iter()
            .map(|r| r["partialFingerprints"]["primaryLocationLineHash"].to_string())
            .collect()
    };
    let (prev, curr) = (fingerprints(&prev), fingerprints(&curr));
    assert_eq!(prev[0], curr[1]);
    assert_ne!(prev[0], curr[0]);
}

#[test]
fn trend_detects_flaky_checks() {
    let r1 = trend_run(
        "r1",
        0,
        vec![
            check("stable-ok", CheckOutcome::Passed),
            check("flip", CheckOutcome::Passed),
        ],
        vec![],
    );
    let r2 = trend_run(
        "r2",
        1,
        vec![
            check("stable-ok", CheckOutcome::Passed),
            check("flip", CheckOutcome::Failed),
        ],
        vec![],
    );
    let trend = build_trend(&[r1, r2], Lang::En);
    assert_eq!(trend.flaky_checks, vec!["flip"]);
    assert!(render_trend_markdown(&trend, Lang::En).contains("## Flaky Checks"));
    assert!(render_trend_html(&trend, Lang::En).contains("<h2>Flaky Checks</h2>"));
    let json = render_trend_json(&trend, Lang::En).unwrap();
    assert!(json.contains("\"flaky_checks\""));
}

#[test]
fn trend_flaky_needs_the_same_scenario_and_commit_and_a_fail_after_a_pass() {
    use CheckOutcome::{Failed, Passed};
    let run = |day: i64, scenario: &str, commit: &str, outcome: CheckOutcome| {
        let (mut run, gate) = trend_run("r", day, vec![check("step-01", outcome)], vec![]);
        run.run_id = format!("r{day}");
        run.scenario = Some(scenario.into());
        run.git_commit = Some(commit.into());
        (run, gate)
    };
    let flaky =
        |runs: &[(RunRecord, WorkflowReleaseGate)]| build_trend(runs, Lang::En).flaky_checks;

    assert!(flaky(&[run(0, "login", "a", Passed), run(1, "export", "a", Failed)]).is_empty());
    assert!(flaky(&[run(0, "login", "a", Failed), run(1, "login", "a", Passed)]).is_empty());
    assert!(flaky(&[run(0, "login", "a", Passed), run(1, "login", "b", Failed)]).is_empty());
    assert_eq!(
        flaky(&[run(1, "login", "a", Failed), run(0, "login", "a", Passed)]),
        ["login/step-01"]
    );
}
