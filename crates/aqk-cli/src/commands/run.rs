use crate::cli::*;
use crate::commands::common::{relative, require_kit_root};
use crate::commands::workflow::create_workflow_run;
use anyhow::Context;
use anyhow::Result;
use aqk_core::kit::resolve_kit_root;
use aqk_core::models::{CheckOutcome, ExecutionMode, FindingStatus, RiskAcceptance, StepRecord};
use aqk_core::project::{git_commit_short, load_project, load_scenario, load_workflow, save_run};
use aqk_core::runs::{
    NewFinding, accept_risk, add_finding, build_retest_run, import_automated, load_run,
    load_run_raw, set_check, set_finding_status, set_step_check,
};
use aqk_core::step_cache::{Recorded, record_verified};
use std::path::Path;

/// Copies evidence from outside the project into the run directory (see `store_evidence`).
fn keep_evidence(cwd: &Path, run_id: &str, evidence: Option<String>) -> Result<Option<String>> {
    let Some(given) = evidence else {
        return Ok(None);
    };
    let stored = aqk_core::runs::store_evidence(cwd, run_id, &given)?;
    if stored != given {
        println!("evidence copied to {stored}");
    }
    Ok(Some(stored))
}

pub(crate) fn cmd_run(cwd: &Path, action: RunAction) -> Result<()> {
    match action {
        RunAction::New { workflow, mode } => {
            let kit_root = require_kit_root()?;
            let wf = load_workflow(&kit_root, cwd, &workflow)?;
            create_workflow_run(&kit_root, cwd, &wf, mode.map(Into::into))
        }
        RunAction::Check {
            run_id,
            check_id,
            outcome,
            note,
            evidence,
            reason,
            action,
            target,
            value,
            fixture,
            scenario,
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let evidence = keep_evidence(cwd, &run_id, evidence)?;
            if let Some(id) = scenario {
                match &run.scenario {
                    Some(existing) if *existing != id => anyhow::bail!(
                        "Run {} is already tied to scenario '{existing}', not '{id}'.",
                        run.run_id
                    ),
                    _ => run.scenario = Some(id),
                }
            }
            let has_step = action.is_some();
            let reason = reason.map(Into::into);
            if let Some(action) = action {
                let target = target.map(|t| {
                    if t.trim_start().starts_with('{') {
                        serde_json::from_str(&t).context("--target is not valid JSON")
                    } else {
                        Ok(serde_json::Value::String(t))
                    }
                });
                let step = StepRecord {
                    action,
                    target: target.transpose()?,
                    value: value.map(serde_json::Value::String),
                    fixture,
                    dialog: None,
                };
                set_step_check(
                    &mut run,
                    &check_id,
                    outcome.into(),
                    note,
                    evidence,
                    reason,
                    step,
                )?;
            } else {
                set_check(&mut run, &check_id, outcome.into(), note, evidence, reason)?;
            }
            let downgraded = run.enforce_evidence();
            save_run(cwd, &run)?;
            if downgraded > 0 {
                println!(
                    "{}: {downgraded} check(s) marked passed without evidence stored as not_checked (reason no_evidence); pass --evidence.",
                    run.run_id
                );
            }
            println!(
                "{}: {} -> {} ({} passed, {} failed, {} not_checked)",
                run.run_id,
                check_id,
                CheckOutcome::from(outcome),
                run.passed_checks(),
                run.failed_checks(),
                run.not_checked()
            );
            if has_step
                && let Some(scenario_id) = run.scenario.as_deref()
                && matches!(run.mode, ExecutionMode::Agent | ExecutionMode::Hybrid)
            {
                let scenario = load_scenario(cwd, resolve_kit_root().as_deref(), scenario_id)?;
                let project = load_project(cwd)?;
                match record_verified(cwd, &project, &scenario, &run, &check_id)? {
                    Recorded::Stored => println!(
                        "  step cache: {scenario_id} step {check_id} stored (replayed by `aqk scenario run --automated`)"
                    ),
                    Recorded::Skipped(why) => println!("  step cache: not stored ({why})"),
                }
            }
            Ok(())
        }
        RunAction::Finding {
            action:
                RunFindingAction::Add {
                    run_id,
                    severity,
                    title,
                    expected,
                    observed,
                    skill,
                    check,
                    steps,
                    reproducible,
                    evidence,
                    recommendation,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let evidence = keep_evidence(cwd, &run_id, evidence)?;
            let id = add_finding(
                resolve_kit_root().as_deref(),
                &mut run,
                NewFinding {
                    severity: severity.into(),
                    title,
                    expected,
                    observed,
                    skill,
                    check,
                    steps,
                    reproducible,
                    evidence,
                    recommendation,
                },
            )?;
            save_run(cwd, &run)?;
            println!("{}: added finding {id}", run.run_id);
            Ok(())
        }
        RunAction::Finding {
            action:
                RunFindingAction::Status {
                    run_id,
                    finding_id,
                    status,
                    evidence,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let evidence = keep_evidence(cwd, &run_id, evidence)?;
            let status: FindingStatus = status.into();
            set_finding_status(&mut run, &finding_id, status, evidence)?;
            save_run(cwd, &run)?;
            println!(
                "{}: {finding_id} -> {}",
                run.run_id,
                serde_json::to_value(status)?.as_str().unwrap_or_default()
            );
            Ok(())
        }
        RunAction::Finding {
            action:
                RunFindingAction::AcceptRisk {
                    run_id,
                    finding_id,
                    reason,
                    by,
                    until,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            accept_risk(
                &mut run,
                &finding_id,
                RiskAcceptance {
                    reason,
                    accepted_by: by,
                    expires: until,
                },
            )?;
            save_run(cwd, &run)?;
            println!(
                "{}: {finding_id} -> accepted_risk until {until}",
                run.run_id
            );
            Ok(())
        }
        RunAction::Finding {
            action: RunFindingAction::Retest { run_id, finding_id },
        } => {
            let (_, source) = load_run(cwd, &run_id)?;
            let mut run = aqk_core::runs::build_finding_retest_run(&source, &finding_id)?;
            run.git_commit = git_commit_short(cwd);
            let saved = save_run(cwd, &run)?;
            println!(
                "Created finding retest run {} for {} (from {}): {} check(s) reset to not_checked.",
                run.run_id,
                finding_id,
                source.run_id,
                run.checks.len()
            );
            println!("  saved to {}", relative(&saved, cwd).display());
            if let Some(sc) = &run.scenario {
                println!("  next: aqk scenario run {sc} --automated");
            }
            for c in &run.checks {
                println!(
                    "  next: aqk run check {} {} passed --evidence <path>",
                    run.run_id, c.id
                );
            }
            println!(
                "  then: aqk run finding status {} {} retested_pass --evidence <path>",
                run.run_id, finding_id
            );
            Ok(())
        }
        RunAction::Import { run_id, from } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let (_, source) = load_run(cwd, &from)?;
            let scenario_id = source.scenario.as_deref().with_context(|| {
                format!("Run '{from}' is not a scenario run; nothing to import.")
            })?;
            let scenario = load_scenario(cwd, resolve_kit_root().as_deref(), scenario_id)?;
            let imported = import_automated(&mut run, &source, &scenario)?;
            save_run(cwd, &run)?;
            if imported.is_empty() {
                println!(
                    "{}: nothing imported; no mapped assertion of {} passed or failed.",
                    run.run_id, source.run_id
                );
            }
            for i in &imported {
                println!(
                    "{}: {} -> {} (from {} {})",
                    run.run_id,
                    i.check,
                    i.outcome,
                    source.run_id,
                    i.from.join(", ")
                );
            }
            Ok(())
        }
        RunAction::Validate { run_id } => {
            let (path, mut run) = load_run_raw(cwd, &run_id)?;
            let downgraded = run.enforce_evidence();
            println!(
                "{} is valid ({} checks, {} findings): {}",
                run.run_id,
                run.checks.len(),
                run.findings.len(),
                relative(&path, cwd).display()
            );
            if downgraded > 0 {
                println!(
                    "{downgraded} check(s) marked passed without evidence count as not_checked (reason no_evidence) in {} runs.",
                    run.mode
                );
            }
            Ok(())
        }
        RunAction::Retest { run_id } => {
            let (_, source) = load_run(cwd, &run_id)?;
            let mut run = build_retest_run(&source)?;
            run.git_commit = git_commit_short(cwd);
            let saved = save_run(cwd, &run)?;
            println!(
                "Created retest run {} of {} (workflow regression): {} check(s), {} open finding(s).",
                run.run_id,
                source.run_id,
                run.checks.len(),
                run.findings.len()
            );
            println!("  saved to {}", relative(&saved, cwd).display());
            Ok(())
        }
    }
}
