use crate::cli::*;
use crate::commands::common::{relative, require_kit_root};
use crate::commands::workflow::create_workflow_run;
use anyhow::Context;
use anyhow::Result;
use aqk_core::kit::resolve_kit_root;
use aqk_core::models::{CheckOutcome, FindingStatus, RiskAcceptance, StepRecord};
use aqk_core::project::{git_commit_short, load_scenario, load_workflow, save_run};
use aqk_core::runs::{
    NewFinding, accept_risk, add_finding, build_retest_run, import_automated, load_run,
    load_run_raw, set_check, set_finding_status, set_step_check,
};
use std::path::Path;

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
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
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
                    evidence,
                    recommendation,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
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
