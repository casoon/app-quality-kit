use crate::cli::*;
use crate::commands::common::{relative, require_kit_root};
use anyhow::Result;
use aqk_core::automated::{AutomatedDriver, run_automated_scenario_recorded};
use aqk_core::doctor::run_doctor;
use aqk_core::extract::{extract_scenario, load_trace_if_recorded};
use aqk_core::kit::resolve_kit_root;
use aqk_core::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, RunRecord, Severity,
};
use aqk_core::project::{
    current_platform, git_commit_short, load_project, load_scenario, resolve_fixture_template,
    save_run,
};
use aqk_core::runs::{finding_category, load_run};
use aqk_core::step_cache;
use chrono::Utc;
use dialoguer::{Confirm, Input};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(crate) fn cmd_run(
    cwd: &Path,
    scenario: String,
    guided: bool,
    automated: bool,
    driver: Option<DriverArg>,
    dry_run: bool,
    record: bool,
) -> Result<()> {
    let kit_root = resolve_kit_root();
    if automated && !guided {
        let kr = require_kit_root()?;
        let proj = load_project(cwd)?;
        let sc = load_scenario(cwd, Some(&kr), &scenario)?;
        let drv = match driver {
            Some(DriverArg::Webdriverio) => AutomatedDriver::WebdriverIo,
            Some(DriverArg::Playwright) => AutomatedDriver::Playwright,
            None => AutomatedDriver::for_project(&proj),
        };
        let dry = dry_run || std::env::var("AQK_DRY_RUN").is_ok_and(|v| v == "1");
        let run = run_automated_scenario_recorded(&kr, cwd, &proj, &sc, drv, dry, record)?;
        let saved = save_run(cwd, &run)?;
        println!("Automated run {} ({})", run.run_id, drv.as_str());
        println!(
            "  passed {} · failed {} · not_checked {}",
            run.passed_checks(),
            run.failed_checks(),
            run.not_checked()
        );
        for w in &run.warnings {
            println!("  warning: {w}");
        }
        println!("  saved to {}", relative(&saved, cwd).display());
        if record {
            let rec = aqk_core::video::recording_dir(cwd, &run.run_id);
            if rec.join("interaction-trace.json").is_file() {
                println!("  recording in {}", relative(&rec, cwd).display());
            } else {
                println!(
                    "  no recording written (browser session did not start; see not_checked notes)"
                );
            }
        }
        Ok(())
    } else if record {
        anyhow::bail!("--record needs --automated --driver playwright.")
    } else {
        cmd_scenario_guided(cwd, kit_root.as_deref(), &scenario)
    }
}

pub(crate) fn cmd_extract(
    cwd: &Path,
    run_id: &str,
    name: Option<&str>,
    out: Option<PathBuf>,
    force: bool,
) -> Result<()> {
    let (_, run) = load_run(cwd, run_id)?;
    let trace = load_trace_if_recorded(cwd, run_id)?;
    let ex = extract_scenario(&run, trace.as_ref(), name)?;
    let path = out.unwrap_or_else(|| {
        cwd.join(".aqk")
            .join("scenarios")
            .join(format!("{}.yaml", ex.scenario_id))
    });
    if path.exists() && !force {
        anyhow::bail!(
            "{} already exists; use --force to overwrite it.",
            relative(&path, cwd).display()
        );
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &ex.yaml)?;
    println!(
        "Extracted {} step(s) of run {} into {} (scenario {})",
        ex.steps,
        run.run_id,
        relative(&path, cwd).display(),
        ex.scenario_id
    );
    if !ex.fixtures.is_empty() {
        println!("  Provide demo values (never real credentials) for these fixtures:");
        for f in &ex.fixtures {
            println!("    - {f}");
        }
    }
    if !ex.fragile.is_empty() {
        println!("  Fragile selectors, review before relying on them:");
        for f in &ex.fragile {
            println!("    - step {}: {} ({})", f.step, f.selector, f.reason);
        }
    }
    if !ex.skipped.is_empty() {
        println!("  Skipped (replay may be incomplete):");
        for s in &ex.skipped {
            println!("    - {}: {}", s.check_id, s.reason);
        }
    }
    Ok(())
}

pub(crate) fn cmd_cache(cwd: &Path, action: CacheAction) -> Result<()> {
    match action {
        CacheAction::List => {
            let caches = step_cache::list(cwd)?;
            if caches.is_empty() {
                println!("No cached step resolutions in .aqk/cache/steps/.");
            }
            for cache in caches {
                println!("{} ({} step(s))", cache.scenario, cache.entries.len());
                for e in &cache.entries {
                    println!(
                        "  step {:02}  {}  verified by {} at {}  [{}]",
                        e.step,
                        e.target,
                        e.run_id,
                        e.verified_at.format("%Y-%m-%d %H:%M"),
                        e.app_state
                    );
                }
            }
            Ok(())
        }
        CacheAction::Clear { scenario } => {
            let n = step_cache::clear(cwd, scenario.as_deref())?;
            println!("Removed {n} step cache file(s).");
            Ok(())
        }
    }
}

fn cmd_scenario_guided(cwd: &Path, kit_root: Option<&Path>, scenario_id: &str) -> Result<()> {
    let scenario = load_scenario(cwd, kit_root, scenario_id)?;
    let project_name = load_project(cwd)
        .map(|p| p.project.name)
        .unwrap_or_else(|_| "unknown-project".to_string());

    let started_at = Utc::now();
    println!("\nGuided Scenario: {} ({})", scenario.title, scenario.id);
    println!("Objective: {}\n", scenario.objective);

    let mut checks = Vec::new();
    let mut findings = Vec::new();
    let mut finding_seq = 1u32;

    for (idx, step) in scenario.steps.iter().enumerate() {
        let step_num = idx + 1;
        let value_str = step
            .value
            .as_ref()
            .map(|v| resolve_fixture_template(&v.to_string(), &scenario.fixtures))
            .unwrap_or_default();
        println!(
            "Step {step_num}/{}: {} target={:?} {}",
            scenario.steps.len(),
            step.action,
            step.target,
            if value_str.is_empty() {
                String::new()
            } else {
                format!("value={value_str}")
            }
        );
        if let Some(note) = &step.note {
            println!("  Note: {note}");
        }
        if let Some(answer) = &step.dialog {
            println!("  Dialog: {answer}");
        }
        if let Some(exp) = &step.expect {
            println!("  Expected: {exp}");
        }

        let passed = Confirm::new()
            .with_prompt("Did this step succeed as expected?")
            .default(true)
            .interact()?;

        let outcome = if passed {
            CheckOutcome::Passed
        } else {
            let observed: String = Input::new()
                .with_prompt("Describe what actually happened")
                .interact_text()?;
            findings.push(Finding {
                id: format!("AQK-{finding_seq:04}"),
                category: finding_category(scenario.category.as_deref().unwrap_or("functional"))
                    .to_string(),
                severity: Severity::Major,
                status: FindingStatus::Open,
                title: format!("Scenario '{}' failed at step {step_num}", scenario.id),
                scenario: Some(scenario.id.clone()),
                skill: Some("aqk-user-journey-testing".to_string()),
                check: vec![format!("step-{step_num:02}")],
                step: Some(step_num as u32),
                platform: Some(current_platform().to_string()),
                source: Some(ExecutionMode::Guided),
                expected: step
                    .expect
                    .as_ref()
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| format!("Step {} succeeds", step.action)),
                observed,
                reproducible: true,
                steps: Vec::new(),
                evidence: Vec::new(),
                recommendation: None,
                github_issue: None,
                created_at: Some(Utc::now()),
                acceptance: None,
            });
            finding_seq += 1;
            CheckOutcome::Failed
        };

        checks.push(CheckResult {
            reason: None,
            id: format!("step-{step_num:02}"),
            category: scenario
                .category
                .clone()
                .unwrap_or_else(|| "functional".to_string()),
            title: format!("Step {step_num}: {}", step.action),
            outcome,
            note: None,
            evidence: Vec::new(),
            step: None,
            resolution: None,
        });
    }

    let doctor = run_doctor(cwd);
    let run = RunRecord {
        warnings: Vec::new(),
        run_id: format!(
            "run-{}-{}",
            Utc::now().format("%Y%m%d-%H%M%S"),
            &Uuid::new_v4().to_string()[..6]
        ),
        project: project_name,
        started_at,
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Guided,
        workflow: None,
        retest_of: None,
        skill: Some("aqk-user-journey-testing".to_string()),
        scenario: Some(scenario.id),
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(cwd),
        tool_versions: doctor.tool_versions(),
        checks,
        findings,
    };

    let saved = save_run(cwd, &run)?;
    println!(
        "\nGuided scenario run saved to {}",
        relative(&saved, cwd).display()
    );
    Ok(())
}
