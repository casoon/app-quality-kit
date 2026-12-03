use crate::cli::*;
use crate::commands::common::{relative, require_kit_root};
use anyhow::Result;
use aqk_core::models::{ExecutionMode, Workflow};
use aqk_core::project::{list_workflows, load_workflow, save_run};
use aqk_core::runs::build_workflow_run;
use std::path::Path;

pub(crate) fn cmd_workflow(cwd: &Path, action: WorkflowAction) -> Result<()> {
    let kit_root = require_kit_root()?;
    match action {
        WorkflowAction::List => {
            let workflows = list_workflows(&kit_root)?;
            println!("Available AQK workflows ({}):\n", workflows.len());
            for wf in workflows {
                println!("  {:<24} [{}] {}", wf.id, wf.default_mode, wf.description);
            }
            Ok(())
        }
        WorkflowAction::Run { workflow } => {
            let wf = load_workflow(&kit_root, cwd, &workflow)?;
            println!("Workflow: {} ({})", wf.title, wf.id);
            println!("Description: {}", wf.description);
            println!("Default mode: {}\n", wf.default_mode);
            for (idx, step) in wf.steps.iter().enumerate() {
                let mode = step.mode.unwrap_or(wf.default_mode);
                println!(
                    "  {:02}. [{} | {}] {} — {}",
                    idx + 1,
                    step.kind,
                    mode,
                    step.target,
                    step.description.as_deref().unwrap_or("")
                );
            }
            println!(
                "\nRun individual steps with `aqk review <skill> --manual|--agent` or `aqk scenario run <id>`.\n"
            );
            create_workflow_run(&kit_root, cwd, &wf, None)
        }
    }
}

pub(crate) fn create_workflow_run(
    kit_root: &Path,
    cwd: &Path,
    wf: &Workflow,
    mode: Option<ExecutionMode>,
) -> Result<()> {
    let run = build_workflow_run(kit_root, cwd, wf, mode)?;
    let saved = save_run(cwd, &run)?;
    println!(
        "Created run {} (workflow {}, {} checks, all not_checked).",
        run.run_id,
        wf.id,
        run.checks.len()
    );
    println!("  saved to {}", relative(&saved, cwd).display());
    println!(
        "Record results with `aqk run check {} <check-id> passed|failed|not_checked|na`.",
        run.run_id
    );
    Ok(())
}
