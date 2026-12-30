use aqk_core::automated::{AutomatedDriver, run_automated_scenario, run_automated_scenario_with};
use aqk_core::doctor::{DiagnosticStatus, check_tauri_mcp_production_safety};
use aqk_core::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, NotCheckedReason, RunRecord,
    Severity,
};
use aqk_core::project::{
    init_project, list_workflows, load_project, load_scenario, resolve_fixture_template, save_run,
};
use aqk_core::runs::{load_run, load_run_raw, set_check};
use aqk_core::schema::{SchemaKind, validate_yaml_str};
use aqk_core::skills::{
    AgentTarget, InstallScope, install_skills, list_skills, parse_checklist, resolve_install_dir,
    resolve_skill,
};
use aqk_core::video::{command_in_path, create_video_bundle};
use chrono::Utc;
use std::collections::BTreeMap;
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

#[test]
fn validates_all_workflows_against_schema() {
    let workflows = list_workflows(&repo_root()).expect("all 11 workflows should validate");
    assert_eq!(workflows.len(), 11);

    let web = workflows
        .iter()
        .find(|w| w.id == "web-experience-review")
        .expect("web-experience-review workflow");
    assert!(
        web.steps
            .iter()
            .any(|s| s.target == "aqk-motion-rendering-audit"),
        "web-experience-review must include the motion rendering audit"
    );
}

#[test]
fn validates_all_bundled_scenarios_against_schema() {
    let scenarios_dir = repo_root().join("scenarios");
    let mut count = 0;
    for entry in walkdir::WalkDir::new(scenarios_dir).into_iter().flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) == Some("yaml") {
            let raw = fs::read_to_string(entry.path()).unwrap();
            validate_yaml_str(SchemaKind::Scenario, &raw)
                .unwrap_or_else(|e| panic!("Scenario {:?} failed schema: {e}", entry.path()));
            count += 1;
        }
    }
    assert!(count >= 15);
    for id in [
        "scroll-and-motion",
        "reduced-motion-and-idle",
        "mobile-throttled-scroll",
    ] {
        assert!(
            scenarios_dir_has(&repo_root().join("scenarios/web"), id),
            "missing web scenario {id}"
        );
    }
}

fn scenarios_dir_has(dir: &std::path::Path, id: &str) -> bool {
    dir.join(format!("{id}.yaml")).is_file()
}

#[test]
fn motion_rendering_audit_has_mot_01_to_12_and_an_eval() {
    let root = repo_root();
    let skill = root.join("skills/aqk-motion-rendering-audit");
    let ids: Vec<String> = parse_checklist(&skill.join("CHECKLIST.md"))
        .unwrap()
        .into_iter()
        .map(|i| i.id)
        .collect();
    let expected: Vec<String> = (1..=12).map(|n| format!("mot-{n:02}")).collect();
    assert_eq!(ids, expected);
    assert!(skill.join("evals/motion-page/case.yaml").is_file());
    assert!(skill.join("references/thresholds.md").is_file());
}

#[test]
fn validates_finding_template_and_rejects_legacy_id() {
    let raw = fs::read_to_string(repo_root().join("templates/bug-report/finding.yaml")).unwrap();
    validate_yaml_str(SchemaKind::Finding, &raw).expect("finding template must validate");

    let bad = raw.replace("AQK-0001", "OLD-0001");
    assert!(validate_yaml_str(SchemaKind::Finding, &bad).is_err());
}

#[test]
fn discovers_all_20_skills_and_installs_for_codex_and_claude() {
    let root = repo_root();
    let skills = list_skills(&root).unwrap();
    assert_eq!(skills.len(), 20);
    for s in &skills {
        assert!(s.name.starts_with("aqk-"));
        let items = parse_checklist(&s.path.join("CHECKLIST.md")).unwrap();
        assert!(!items.is_empty(), "skill {} has empty checklist", s.name);
    }

    let resolved = resolve_skill(&root, "usability").unwrap();
    assert_eq!(resolved.name, "aqk-usability-review");

    let tmp = tempdir().unwrap();
    let codex = install_skills(&root, tmp.path(), AgentTarget::Codex).unwrap();
    assert_eq!(codex.len(), 20);
    assert!(
        tmp.path()
            .join(".agents/skills/aqk-usability-review/SKILL.md")
            .is_file()
    );

    let claude = install_skills(&root, tmp.path(), AgentTarget::Claude).unwrap();
    assert_eq!(claude.len(), 20);
    assert!(
        tmp.path()
            .join(".claude/skills/aqk-usability-review/SKILL.md")
            .is_file()
    );
    for dir in [".cursor/skills", ".gemini/skills"] {
        let target = if dir.starts_with(".cursor") {
            AgentTarget::Cursor
        } else {
            AgentTarget::Gemini
        };
        let installed = install_skills(&root, tmp.path(), target).unwrap();
        assert_eq!(installed.len(), 20);
        assert!(
            tmp.path()
                .join(dir)
                .join("aqk-usability-review/SKILL.md")
                .is_file()
        );
    }
    assert!(
        root.join("skills/aqk-usability-review/evals").is_dir(),
        "the kit has evals for this skill"
    );
    assert!(
        !tmp.path()
            .join(".claude/skills/aqk-usability-review/evals")
            .exists(),
        "evals are not installed"
    );
}

#[test]
fn init_project_and_tauri_mcp_safety_guard() {
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "DemoApp", "tauri", "npm run tauri dev").unwrap();
    let cfg = load_project(tmp.path()).unwrap();
    assert_eq!(cfg.project.name, "DemoApp");
    assert!(!cfg.testing.allow_production_data);
    let aqk_gitignore = fs::read_to_string(tmp.path().join(".aqk/.gitignore")).unwrap();
    assert!(aqk_gitignore.contains("runs/"));

    let global_claude =
        resolve_install_dir(tmp.path(), AgentTarget::Claude, InstallScope::Global).unwrap();
    assert!(global_claude.ends_with(".claude/skills"));
    let global_codex =
        resolve_install_dir(tmp.path(), AgentTarget::Codex, InstallScope::Global).unwrap();
    assert!(global_codex.ends_with(".agents/skills"));
    for (target, dir) in [
        (AgentTarget::Agents, ".agents/skills"),
        (AgentTarget::Cursor, ".cursor/skills"),
        (AgentTarget::Gemini, ".gemini/skills"),
    ] {
        let project = resolve_install_dir(tmp.path(), target, InstallScope::Project).unwrap();
        assert_eq!(project, tmp.path().join(dir));
        let global = resolve_install_dir(tmp.path(), target, InstallScope::Global).unwrap();
        assert!(global.ends_with(dir), "{}", global.display());
    }

    // Unguarded tauri-plugin-mcp in src-tauri/Cargo.toml must trigger Error
    let src_tauri = tmp.path().join("src-tauri");
    fs::create_dir_all(&src_tauri).unwrap();
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dependencies]\ntauri-plugin-mcp = \"0.1\"\n",
    )
    .unwrap();
    let diag = check_tauri_mcp_production_safety(tmp.path());
    assert_eq!(diag.status, DiagnosticStatus::Error);

    // Optional feature-gated tauri-plugin-mcp must pass
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dependencies]\ntauri-plugin-mcp = { version = \"0.1\", optional = true }\n",
    )
    .unwrap();
    let diag_ok = check_tauri_mcp_production_safety(tmp.path());
    assert_eq!(diag_ok.status, DiagnosticStatus::Ok);

    // `optional = true` on another dependency must not hide an unguarded bridge
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dependencies]\nserde = { version = \"1\", optional = true }\ntauri-plugin-mcp = \"0.1\"\n\n[dev-dependencies]\ntempfile = \"3\"\n",
    )
    .unwrap();
    let diag = check_tauri_mcp_production_safety(tmp.path());
    assert_eq!(diag.status, DiagnosticStatus::Error);

    // Dev-only bridge passes, also in the `[dependencies.<name>]` table form
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dev-dependencies]\ntauri-plugin-mcp = \"0.1\"\n",
    )
    .unwrap();
    assert_eq!(
        check_tauri_mcp_production_safety(tmp.path()).status,
        DiagnosticStatus::Ok
    );
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dependencies.tauri-plugin-mcp]\nversion = \"0.1\"\n",
    )
    .unwrap();
    assert_eq!(
        check_tauri_mcp_production_safety(tmp.path()).status,
        DiagnosticStatus::Error
    );
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[dependencies.tauri-plugin-mcp]\nversion = \"0.1\"\noptional = true\n",
    )
    .unwrap();
    assert_eq!(
        check_tauri_mcp_production_safety(tmp.path()).status,
        DiagnosticStatus::Ok
    );
}

#[test]
fn webdriver_plugins_must_not_ship_in_release_builds() {
    let tmp = tempdir().unwrap();
    let src_tauri = tmp.path().join("src-tauri");
    fs::create_dir_all(&src_tauri).unwrap();
    let status = |cargo: &str| {
        fs::write(src_tauri.join("Cargo.toml"), cargo).unwrap();
        check_tauri_mcp_production_safety(tmp.path()).status
    };
    for name in [
        "tauri-plugin-wdio",
        "tauri-plugin-wdio-webdriver",
        "tauri-plugin-webdriver",
    ] {
        assert_eq!(
            status(&format!("[dependencies]\n{name} = \"1\"\n")),
            DiagnosticStatus::Error,
            "{name} unconditional"
        );
        assert_eq!(
            status(&format!(
                "[dependencies]\n{name} = {{ version = \"1\", optional = true }}\n"
            )),
            DiagnosticStatus::Ok,
            "{name} optional"
        );
        assert_eq!(
            status(&format!("[dev-dependencies]\n{name} = \"1\"\n")),
            DiagnosticStatus::Ok,
            "{name} dev"
        );
    }
    // Cargo does not evaluate `cfg(debug_assertions)` in target tables reliably: not a guard.
    assert_eq!(
        status(
            "[target.'cfg(debug_assertions)'.dependencies]\ntauri-plugin-wdio-webdriver = \"1\"\n"
        ),
        DiagnosticStatus::Error
    );
}

#[test]
fn video_pipeline_blocks_failing_run_and_generates_bundle_for_passing_run() {
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "DemoApp", "tauri", "npm run tauri dev").unwrap();
    let cfg = load_project(tmp.path()).unwrap();
    let scenario = load_scenario(tmp.path(), Some(&repo_root()), "create-record").unwrap();

    let failing_run = RunRecord {
        warnings: Vec::new(),
        run_id: "run-fail-01".to_string(),
        project: "DemoApp".to_string(),
        started_at: Utc::now(),
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Guided,
        workflow: None,
        retest_of: None,
        skill: None,
        scenario: Some(scenario.id.clone()),
        platform: Some("macos".to_string()),
        git_commit: None,
        tool_versions: BTreeMap::new(),
        checks: vec![CheckResult {
            reason: None,
            id: "step-01".to_string(),
            category: "crud".to_string(),
            title: "Step 1".to_string(),
            outcome: CheckOutcome::Failed,
            note: None,
            evidence: Vec::new(),
            step: None,
            resolution: None,
        }],
        findings: vec![Finding {
            id: "AQK-0001".to_string(),
            category: "functional".to_string(),
            severity: Severity::Major,
            status: FindingStatus::Open,
            title: "Broken save".to_string(),
            scenario: Some(scenario.id.clone()),
            skill: None,
            check: Vec::new(),
            step: Some(5),
            platform: Some("macos".to_string()),
            source: Some(ExecutionMode::Guided),
            expected: "Saved".to_string(),
            observed: "Error".to_string(),
            reproducible: true,
            steps: Vec::new(),
            evidence: Vec::new(),
            recommendation: None,
            github_issue: None,
            created_at: Some(Utc::now()),
            acceptance: None,
        }],
    };
    assert!(create_video_bundle(tmp.path(), &cfg, &scenario, &failing_run, None).is_err());

    let passing_run = RunRecord {
        warnings: Vec::new(),
        run_id: "run-pass-01".to_string(),
        project: "DemoApp".to_string(),
        started_at: Utc::now(),
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Guided,
        workflow: None,
        retest_of: None,
        skill: None,
        scenario: Some(scenario.id.clone()),
        platform: Some("macos".to_string()),
        git_commit: Some("abc1234".to_string()),
        tool_versions: BTreeMap::new(),
        checks: vec![CheckResult {
            reason: None,
            id: "step-01".to_string(),
            category: "crud".to_string(),
            title: "Step 1".to_string(),
            outcome: CheckOutcome::Passed,
            note: None,
            evidence: Vec::new(),
            step: None,
            resolution: None,
        }],
        findings: Vec::new(),
    };
    save_run(tmp.path(), &passing_run).unwrap();

    // A run of another kind or with unverified steps must not produce a tutorial
    let mut review_run = passing_run.clone();
    review_run.scenario = None;
    assert!(create_video_bundle(tmp.path(), &cfg, &scenario, &review_run, None).is_err());
    let mut partial_run = passing_run.clone();
    partial_run.checks.push(CheckResult {
        reason: None,
        id: "step-02".to_string(),
        category: "crud".to_string(),
        title: "Step 2".to_string(),
        outcome: CheckOutcome::NotChecked,
        note: None,
        evidence: Vec::new(),
        step: None,
        resolution: None,
    });
    assert!(create_video_bundle(tmp.path(), &cfg, &scenario, &partial_run, None).is_err());

    // No recorded run: clear error, no synthetic fallback
    let err = create_video_bundle(tmp.path(), &cfg, &scenario, &passing_run, None).unwrap_err();
    assert!(err.to_string().contains("--record"), "{err}");

    // A recorded run supplies the real trace and the video
    let rec = aqk_core::video::recording_dir(tmp.path(), &passing_run.run_id);
    fs::create_dir_all(&rec).unwrap();
    fs::write(rec.join("recording.webm"), b"not a real video").unwrap();
    let events: Vec<_> = scenario
        .steps
        .iter()
        .enumerate()
        .map(|(i, st)| {
            serde_json::json!({
                "step": i + 1, "action": st.action,
                "start_ms": 1000 + i * 2000, "end_ms": 2800 + i * 2000,
                "outcome": "passed",
            })
        })
        .collect();
    fs::write(
        rec.join("interaction-trace.json"),
        serde_json::json!({
            "scenario_id": scenario.id, "video": "recording.webm",
            "started_at": "2026-12-02T10:00:00Z", "duration_ms": 20000, "events": events,
        })
        .to_string(),
    )
    .unwrap();
    let bundle = create_video_bundle(tmp.path(), &cfg, &scenario, &passing_run, None).unwrap();
    let trace: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&bundle.trace_path).unwrap()).unwrap();
    assert_eq!(trace["events"][0]["timestamp_ms"], 1000);
    assert_eq!(trace["video"], "recording-raw.webm");
    assert!(bundle.output_dir.join("recording-raw.webm").is_file());
    assert!(bundle.trace_path.is_file());
    assert!(bundle.vtt_path.is_file());
    assert!(bundle.srt_path.is_file());
    assert!(bundle.documentation_path.is_file());
    assert!(bundle.youtube_title_path.is_file());
    assert!(bundle.youtube_description_path.is_file());
    assert!(bundle.youtube_chapters_path.is_file());
    assert!(bundle.video_object_path.is_file());
}

/// The trace written by the WebdriverIO adapter (`adapters/webdriverio/record.mjs`, fixture kept in
/// sync by `record.test.mjs`) builds a video bundle like the Playwright one does.
#[test]
fn video_bundle_accepts_trace_written_by_the_webdriverio_adapter() {
    use aqk_core::models::ScenarioStep;
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "DemoApp", "tauri", "npm run tauri dev").unwrap();
    let cfg = load_project(tmp.path()).unwrap();
    let mut scenario = load_scenario(tmp.path(), Some(&repo_root()), "create-record").unwrap();
    scenario.id = "wdio-demo".to_string();
    let step = |action: &str, target: Option<&str>| ScenarioStep {
        action: action.to_string(),
        target: target.map(|t| serde_json::json!({ "label": t })),
        value: None,
        dialog: None,
        expect: None,
        note: None,
        caption: None,
    };
    scenario.steps = vec![
        step("navigate", None),
        step("click", Some("Add")),
        step("fill", Some("Name")),
        step("press", None),
    ];
    let run = RunRecord {
        warnings: Vec::new(),
        run_id: "run-wdio-01".to_string(),
        project: "DemoApp".to_string(),
        started_at: Utc::now(),
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Automated,
        workflow: None,
        retest_of: None,
        skill: None,
        scenario: Some(scenario.id.clone()),
        platform: Some("macos".to_string()),
        git_commit: None,
        tool_versions: BTreeMap::new(),
        checks: (1..=4)
            .map(|n| CheckResult {
                reason: None,
                id: format!("step-{n:02}"),
                category: "crud".to_string(),
                title: format!("Step {n}"),
                outcome: CheckOutcome::Passed,
                note: None,
                evidence: Vec::new(),
                step: None,
                resolution: None,
            })
            .collect(),
        findings: Vec::new(),
    };
    save_run(tmp.path(), &run).unwrap();

    let rec = aqk_core::video::recording_dir(tmp.path(), &run.run_id);
    fs::create_dir_all(&rec).unwrap();
    fs::write(rec.join("recording.mp4"), b"not a real video").unwrap();
    fs::copy(
        repo_root().join("crates/aqk-core/tests/fixtures/wdio-interaction-trace.json"),
        rec.join("interaction-trace.json"),
    )
    .unwrap();

    let bundle = create_video_bundle(tmp.path(), &cfg, &scenario, &run, None).unwrap();
    let trace: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&bundle.trace_path).unwrap()).unwrap();
    assert_eq!(trace["video"], "recording-raw.mp4");
    assert_eq!(trace["viewport"]["width"], 1000);
    assert_eq!(trace["events"][1]["timestamp_ms"], 1900);
    assert_eq!(trace["events"][1]["bbox"]["width"], 96);
    // the adapter keeps steps monotonic: step 3 was clamped to start after step 2 ended
    assert_eq!(trace["events"][2]["timestamp_ms"], 2600);
    assert!(bundle.output_dir.join("recording-raw.mp4").is_file());
    let vtt = fs::read_to_string(&bundle.vtt_path).unwrap();
    assert!(vtt.contains("00:00:01.900 --> 00:00:02.600"), "{vtt}");
    let chapters = fs::read_to_string(&bundle.youtube_chapters_path).unwrap();
    assert!(chapters.starts_with("00:00 "), "{chapters}");
    assert!(bundle.documentation_path.is_file());
}

#[test]
fn automated_adapter_marks_missing_runtime_as_not_checked() {
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "DemoApp", "tauri", "npm run tauri dev").unwrap();
    let cfg = load_project(tmp.path()).unwrap();
    let scenario = load_scenario(tmp.path(), Some(&repo_root()), "create-record").unwrap();

    let run = run_automated_scenario(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::WebdriverIo,
    )
    .unwrap();
    assert_eq!(run.passed_checks(), 0);
    assert!(run.not_checked() > 0);
}

#[test]
fn dry_run_never_runs_the_reset_command() {
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "DemoApp", "tauri", "npm run tauri dev").unwrap();
    let mut cfg = load_project(tmp.path()).unwrap();
    cfg.testing.reset_before_run = true;
    cfg.testing.reset_command = Some("echo reset > reset-ran.txt".to_string());
    let scenario = load_scenario(tmp.path(), Some(&repo_root()), "create-record").unwrap();

    run_automated_scenario_with(
        &repo_root(),
        tmp.path(),
        &cfg,
        &scenario,
        AutomatedDriver::Playwright,
        true,
    )
    .unwrap();
    assert!(!tmp.path().join("reset-ran.txt").exists());
}

#[test]
fn evidence_outside_the_project_is_copied_into_the_run() {
    let project = tempdir().unwrap();
    let scratch = tempdir().unwrap();
    let shot = scratch.path().join("shot.png");
    fs::write(&shot, b"one").unwrap();

    let stored =
        aqk_core::runs::store_evidence(project.path(), "run-1", shot.to_str().unwrap()).unwrap();
    assert_eq!(stored, ".aqk/runs/run-1/evidence/shot.png");
    assert_eq!(fs::read(project.path().join(&stored)).unwrap(), b"one");

    // Same name, other content: kept apart. Same content again: the same file.
    fs::write(&shot, b"two").unwrap();
    let second =
        aqk_core::runs::store_evidence(project.path(), "run-1", shot.to_str().unwrap()).unwrap();
    assert_eq!(second, ".aqk/runs/run-1/evidence/2-shot.png");
    let again =
        aqk_core::runs::store_evidence(project.path(), "run-1", shot.to_str().unwrap()).unwrap();
    assert_eq!(again, second);

    // Inside the project, or not a file: unchanged.
    fs::write(project.path().join("in-repo.png"), b"x").unwrap();
    assert_eq!(
        aqk_core::runs::store_evidence(project.path(), "run-1", "in-repo.png").unwrap(),
        "in-repo.png"
    );
    assert_eq!(
        aqk_core::runs::store_evidence(project.path(), "run-1", "https://example.test/a").unwrap(),
        "https://example.test/a"
    );
}

#[test]
fn resolves_fixture_placeholders() {
    let mut fixtures = BTreeMap::new();
    fixtures.insert(
        "maintenance_date".to_string(),
        serde_json::Value::String("2026-12-01".to_string()),
    );
    assert_eq!(
        resolve_fixture_template("Date: {{fixture.maintenance_date}}", &fixtures),
        "Date: 2026-12-01"
    );
}

#[test]
fn command_lookup_searches_path_and_windows_extensions() {
    let bin = tempdir().unwrap();
    let other = tempdir().unwrap();
    fs::write(bin.path().join("aqk-probe"), "").unwrap();
    fs::write(bin.path().join("aqk-win.EXE"), "").unwrap();
    let path = std::env::join_paths([other.path(), bin.path()]).unwrap();

    assert!(command_in_path("aqk-probe", &path, ""));
    assert!(!command_in_path("aqk-missing", &path, ""));
    assert!(!command_in_path("aqk-win", &path, ""));
    assert!(command_in_path("aqk-win", &path, ".COM;.EXE"));
}

#[test]
fn checklist_item_ids_are_unique_across_the_kit() {
    let root = repo_root();
    let mut files: Vec<PathBuf> = fs::read_dir(root.join("checklists"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md") && !p.ends_with("README.md"))
        .collect();
    files.extend(
        fs::read_dir(root.join("skills"))
            .unwrap()
            .map(|e| e.unwrap().path().join("CHECKLIST.md")),
    );
    let mut seen = BTreeMap::new();
    for file in files {
        for item in parse_checklist(&file).unwrap() {
            assert!(
                !item.id.starts_with("item-"),
                "{} has an item without an ID: {}",
                file.display(),
                item.title
            );
            if let Some(first) = seen.insert(item.id.clone(), file.clone()) {
                panic!(
                    "checklist ID {} is used in {} and {}",
                    item.id,
                    first.display(),
                    file.display()
                );
            }
        }
    }
}

#[test]
fn mock_backend_prefills_checks_that_need_a_real_backend() {
    use aqk_core::project::load_workflow;
    use aqk_core::runs::{MOCK_BACKEND_NOTE, build_workflow_run};

    let kit = repo_root();
    let note = |start: &str, id: &str| {
        let tmp = tempdir().unwrap();
        init_project(tmp.path(), "demo", "tauri", start).unwrap();
        let wf = load_workflow(&kit, tmp.path(), "full-review").unwrap();
        let run = build_workflow_run(&kit, tmp.path(), &wf, None).unwrap();
        let check = run.checks.iter().find(|c| c.id == id).unwrap();
        assert_eq!(check.outcome, CheckOutcome::NotChecked);
        check.note.clone()
    };
    assert_eq!(
        note("pnpm run dev:mock", "data-01").as_deref(),
        Some(MOCK_BACKEND_NOTE)
    );
    assert_eq!(note("pnpm run dev:mock", "data-02"), None);
    assert_eq!(note("npm run dev", "data-01"), None);
}

#[test]
fn workflow_run_skeleton_finding_ids_and_retest() {
    use aqk_core::project::{list_runs_with_warnings, load_workflow};
    use aqk_core::runs::{
        NewFinding, add_finding, build_retest_run, build_workflow_run, load_run, set_check,
    };

    let kit = repo_root();
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "demo", "tauri", "npm run dev").unwrap();
    let wf = load_workflow(&kit, tmp.path(), "quick-review").unwrap();
    let mut run = build_workflow_run(&kit, tmp.path(), &wf, None).unwrap();
    assert_eq!(run.workflow.as_deref(), Some("quick-review"));
    assert!(!run.checks.is_empty());
    assert!(
        run.checks
            .iter()
            .all(|c| c.outcome == CheckOutcome::NotChecked)
    );
    let mut ids: Vec<_> = run.checks.iter().map(|c| c.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), run.checks.len(), "check ids are unique");

    let check_id = run.checks[0].id.clone();
    set_check(&mut run, &check_id, CheckOutcome::Failed, None, None, None).unwrap();
    assert!(set_check(&mut run, "missing", CheckOutcome::Passed, None, None, None).is_err());
    let new = |check: &[&str]| NewFinding {
        severity: Severity::Minor,
        title: "t".into(),
        expected: "e".into(),
        observed: "o".into(),
        skill: None,
        check: check.iter().map(|c| c.to_string()).collect(),
        steps: Vec::new(),
        reproducible: true,
        evidence: None,
        recommendation: None,
    };
    assert_eq!(
        add_finding(None, &mut run, new(&[&check_id])).unwrap(),
        "AQK-0001"
    );
    assert_eq!(add_finding(None, &mut run, new(&[])).unwrap(), "AQK-0002");
    assert!(add_finding(None, &mut run, new(&["missing"])).is_err());
    assert!(add_finding(None, &mut run, new(&[&check_id, "missing"])).is_err());
    assert_eq!(run.findings[0].category, run.checks[0].category);
    assert_eq!(run.findings.len(), 2, "a rejected finding is not added");

    save_run(tmp.path(), &run).unwrap();
    assert_eq!(
        load_run(tmp.path(), &run.run_id).unwrap().1.findings.len(),
        2
    );

    let retest = build_retest_run(&run).unwrap();
    assert_eq!(retest.workflow.as_deref(), Some("regression"));
    assert_eq!(retest.retest_of.as_deref(), Some(run.run_id.as_str()));
    assert_eq!(retest.checks.len(), 1);
    assert_eq!(retest.findings.len(), 2);

    // An invalid run.json is reported, not dropped silently.
    let bad = tmp.path().join(".aqk/runs/bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("run.json"), "{ not json").unwrap();
    let (runs, warnings) = list_runs_with_warnings(tmp.path()).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("bad"));
}

fn evidence_run(mode: ExecutionMode) -> RunRecord {
    let check = |id: &str, outcome, evidence: Vec<String>| CheckResult {
        id: id.to_string(),
        category: "functional".to_string(),
        title: id.to_string(),
        outcome,
        note: None,
        evidence,
        reason: None,
        step: None,
        resolution: None,
    };
    RunRecord {
        warnings: Vec::new(),
        run_id: "run-evidence-01".to_string(),
        project: "DemoApp".to_string(),
        started_at: Utc::now(),
        finished_at: None,
        mode,
        workflow: None,
        retest_of: None,
        skill: None,
        scenario: None,
        platform: None,
        git_commit: None,
        tool_versions: BTreeMap::new(),
        checks: vec![
            check("a", CheckOutcome::Passed, vec![]),
            check("b", CheckOutcome::Passed, vec!["shot.png".to_string()]),
            check("c", CheckOutcome::Failed, vec![]),
        ],
        findings: vec![],
    }
}

#[test]
fn passed_without_evidence_is_downgraded_in_agent_and_hybrid_runs() {
    for mode in [ExecutionMode::Agent, ExecutionMode::Hybrid] {
        let mut run = evidence_run(mode);
        assert_eq!(run.enforce_evidence(), 1);
        assert_eq!(run.checks[0].outcome, CheckOutcome::NotChecked);
        assert_eq!(run.checks[0].reason, Some(NotCheckedReason::NoEvidence));
        assert_eq!(run.checks[1].outcome, CheckOutcome::Passed);
        assert_eq!(run.checks[2].outcome, CheckOutcome::Failed);
        assert_eq!(run.passed_checks(), 1);
    }
}

#[test]
fn passed_without_evidence_stays_passed_in_manual_runs() {
    let mut run = evidence_run(ExecutionMode::Manual);
    assert_eq!(run.enforce_evidence(), 0);
    assert_eq!(run.checks[0].outcome, CheckOutcome::Passed);
}

#[test]
fn save_and_load_apply_the_evidence_rule_and_keep_reason() {
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "demo", "tauri", "npm run dev").unwrap();
    let run = evidence_run(ExecutionMode::Agent);
    let path = save_run(tmp.path(), &run).unwrap();
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(json["checks"][0]["outcome"], "not_checked");
    assert_eq!(json["checks"][0]["reason"], "no_evidence");
    assert!(json["checks"][1].get("reason").is_none());

    // A legacy file with passed-without-evidence is read as not_checked.
    let mut legacy = json.clone();
    legacy["checks"][0]["outcome"] = "passed".into();
    legacy["checks"][0]
        .as_object_mut()
        .unwrap()
        .remove("reason");
    fs::write(
        tmp.path().join(".aqk/runs/run-evidence-01/run.json"),
        serde_json::to_string(&legacy).unwrap(),
    )
    .unwrap();
    let (_, loaded) = load_run(tmp.path(), "run-evidence-01").unwrap();
    assert_eq!(loaded.checks[0].outcome, CheckOutcome::NotChecked);
    let (_, raw) = load_run_raw(tmp.path(), "run-evidence-01").unwrap();
    assert_eq!(raw.checks[0].outcome, CheckOutcome::Passed);
}

#[test]
fn set_check_records_reason_only_for_not_checked() {
    let mut run = evidence_run(ExecutionMode::Agent);
    set_check(
        &mut run,
        "c",
        CheckOutcome::NotChecked,
        None,
        None,
        Some(NotCheckedReason::BlockedLogin),
    )
    .unwrap();
    assert_eq!(run.checks[2].reason, Some(NotCheckedReason::BlockedLogin));
    assert!(
        set_check(
            &mut run,
            "c",
            CheckOutcome::Passed,
            None,
            None,
            Some(NotCheckedReason::Other)
        )
        .is_err()
    );
    set_check(&mut run, "c", CheckOutcome::Failed, None, None, None).unwrap();
    assert_eq!(run.checks[2].reason, None);
}

#[test]
fn finding_with_several_checks_steps_and_reproducible() {
    use aqk_core::project::load_workflow;
    use aqk_core::runs::{NewFinding, add_finding, build_workflow_run};

    let kit = repo_root();
    let tmp = tempdir().unwrap();
    init_project(tmp.path(), "demo", "tauri", "npm run dev").unwrap();
    let wf = load_workflow(&kit, tmp.path(), "quick-review").unwrap();
    let mut run = build_workflow_run(&kit, tmp.path(), &wf, None).unwrap();
    let a = run.checks[0].id.clone();
    let b = run.checks[1].id.clone();
    let id = add_finding(
        None,
        &mut run,
        NewFinding {
            severity: Severity::Major,
            title: "Input lost".into(),
            expected: "Kept".into(),
            observed: "Gone".into(),
            skill: None,
            check: vec![a.clone(), b.clone(), a.clone()],
            steps: vec!["Open the form".into(), "Type a name".into(), "Close".into()],
            reproducible: false,
            evidence: None,
            recommendation: None,
        },
    )
    .unwrap();
    let f = run.findings.iter().find(|f| f.id == id).unwrap();
    assert_eq!(
        f.check,
        vec![a.clone(), b.clone()],
        "duplicates are dropped"
    );
    assert_eq!(f.steps.len(), 3);
    assert!(!f.reproducible);
    assert_eq!(f.category, run.checks[0].category);

    // Several checks are stored as a list, one as a plain string; both validate and load.
    let json = serde_json::to_value(f).unwrap();
    assert_eq!(json["check"], serde_json::json!([a, b]));
    let mut one = f.clone();
    one.check.truncate(1);
    assert_eq!(
        serde_json::to_value(&one).unwrap()["check"],
        serde_json::json!(a)
    );
    let back: Finding = serde_json::from_value(serde_json::to_value(&one).unwrap()).unwrap();
    assert_eq!(back.check, vec![a]);
    save_run(tmp.path(), &run).unwrap();
    assert_eq!(
        load_run(tmp.path(), &run.run_id).unwrap().1.findings[0]
            .check
            .len(),
        2
    );
}
