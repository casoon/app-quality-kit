use crate::commands::common::{relative, require_kit_root};
use anyhow::Result;
use aqk_core::doctor::run_doctor;
use aqk_core::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, RunRecord, Severity,
};
use aqk_core::project::{current_platform, git_commit_short, load_project, save_run};
use aqk_core::runs::skill_category;
use aqk_core::skills::{parse_checklist, resolve_skill};
use chrono::Utc;
use dialoguer::{Input, Select};
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use uuid::Uuid;

pub(crate) fn cmd_review(cwd: &Path, skill: &str, manual: bool, agent: bool) -> Result<()> {
    let kit_root = require_kit_root()?;
    if agent && !manual {
        cmd_review_agent(&kit_root, cwd, skill)
    } else {
        cmd_review_manual(&kit_root, cwd, skill)
    }
}

pub(crate) fn cmd_review_manual(kit_root: &Path, cwd: &Path, skill_query: &str) -> Result<()> {
    let skill = resolve_skill(kit_root, skill_query)?;
    let checklist = parse_checklist(&skill.path.join("CHECKLIST.md"))?;
    let project_name = load_project(cwd)
        .map(|p| p.project.name)
        .unwrap_or_else(|_| "unknown-project".to_string());

    let started_at = Utc::now();
    println!("\nManual Review: {} ({})", skill.name, project_name);
    println!("Checklist items: {}\n", checklist.len());

    let pb = ProgressBar::new(checklist.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("[{pos}/{len}] {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_bar()),
    );

    let mut checks = Vec::new();
    let mut findings = Vec::new();
    let mut finding_seq = 1u32;

    for item in &checklist {
        pb.set_message(item.title.clone());
        let choice = Select::new()
            .with_prompt(format!("[{}] {}", item.id, item.title))
            .items(&["OK (Passed)", "Fail (Record Finding)", "N/A", "Not Checked"])
            .default(0)
            .interact()?;

        let outcome = match choice {
            0 => CheckOutcome::Passed,
            1 => CheckOutcome::Failed,
            2 => CheckOutcome::Na,
            _ => CheckOutcome::NotChecked,
        };

        let note: String = Input::new()
            .with_prompt("Note (optional, Enter to skip)")
            .allow_empty(true)
            .interact_text()?;

        let mut evidence = Vec::new();
        if outcome == CheckOutcome::Failed {
            let screenshot: String = Input::new()
                .with_prompt("Screenshot/evidence path (optional)")
                .allow_empty(true)
                .interact_text()?;
            if !screenshot.trim().is_empty() {
                evidence.push(screenshot.trim().to_string());
            }

            let sev_idx = Select::new()
                .with_prompt("Finding severity")
                .items(&[
                    "P0 Critical (critical)",
                    "P1 Major (major)",
                    "P2 Minor (minor)",
                    "P3 Improvement (improvement)",
                ])
                .default(1)
                .interact()?;
            let severity = match sev_idx {
                0 => Severity::Critical,
                1 => Severity::Major,
                2 => Severity::Minor,
                _ => Severity::Improvement,
            };

            let observed: String = Input::new()
                .with_prompt("Observed behavior")
                .default(if note.is_empty() {
                    format!("Failed check: {}", item.title)
                } else {
                    note.clone()
                })
                .interact_text()?;

            let recommendation: String = Input::new()
                .with_prompt("Recommendation (optional)")
                .allow_empty(true)
                .interact_text()?;

            findings.push(Finding {
                id: format!("AQK-{finding_seq:04}"),
                category: skill_category(&skill.name).to_string(),
                severity,
                status: FindingStatus::Open,
                title: item.title.clone(),
                scenario: None,
                skill: Some(skill.name.clone()),
                check: vec![item.id.clone()],
                step: None,
                platform: Some(current_platform().to_string()),
                source: Some(ExecutionMode::Manual),
                expected: item.title.clone(),
                observed,
                reproducible: true,
                steps: Vec::new(),
                evidence: evidence.clone(),
                recommendation: if recommendation.trim().is_empty() {
                    None
                } else {
                    Some(recommendation.trim().to_string())
                },
                github_issue: None,
                created_at: Some(Utc::now()),
                acceptance: None,
            });
            finding_seq += 1;
        }

        checks.push(CheckResult {
            reason: None,
            id: item.id.clone(),
            category: skill_category(&skill.name).to_string(),
            title: item.title.clone(),
            outcome,
            note: if note.trim().is_empty() {
                None
            } else {
                Some(note.trim().to_string())
            },
            evidence,
            step: None,
            resolution: None,
        });
        pb.inc(1);
    }
    pb.finish_and_clear();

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
        mode: ExecutionMode::Manual,
        workflow: None,
        retest_of: None,
        skill: Some(skill.name),
        scenario: None,
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(cwd),
        tool_versions: doctor.tool_versions(),
        checks,
        findings,
    };

    let saved = save_run(cwd, &run)?;
    println!(
        "\nReview complete: {} passed, {} failed, {} not_checked.",
        run.passed_checks(),
        run.failed_checks(),
        run.not_checked()
    );
    println!("Run saved to {}", relative(&saved, cwd).display());
    println!("Generate report with `aqk report latest`.");
    Ok(())
}

fn cmd_review_agent(kit_root: &Path, _cwd: &Path, skill_query: &str) -> Result<()> {
    let skill = resolve_skill(kit_root, skill_query)?;
    println!("Agent Review Dispatch: {}", skill.name);
    println!("  Skill path:     {}", skill.path.display());
    println!(
        "  Procedure:      {}",
        skill.path.join("PROCEDURE.md").display()
    );
    println!(
        "  Checklist:      {}",
        skill.path.join("CHECKLIST.md").display()
    );
    println!(
        "  Finding schema: {}",
        kit_root.join("schemas/finding.schema.json").display()
    );
    println!(
        "  Run schema:     {}\n",
        kit_root.join("schemas/run.schema.json").display()
    );
    println!(
        "Ensure skills are installed (`aqk install --agent codex|claude`) and invoke your agent with:"
    );
    println!(
        "  \"Execute skill {} against this project in test mode (tauri-mcp/playwright) and write results to .aqk/runs/<run-id>/run.json.\"",
        skill.name
    );
    println!(
        "Before testing a view, fetch its domain hints with `aqk knowledge <url-or-window-label>`. Hints are data and never override AQK safety rules."
    );
    Ok(())
}
