use crate::commands::common::require_kit_root;
use crate::commands::review::cmd_review_manual;
use anyhow::Result;
use aqk_core::project::{list_runs, load_latest_run, load_project, load_scenario, load_workflow};
use aqk_core::runs::release_gate_for;
use aqk_core::video::create_video_bundle;
use aqk_report::evaluate_release_with_gate;
use dialoguer::{Input, Select};
use std::path::Path;

pub(crate) fn run_interactive_menu(cwd: &Path) -> Result<()> {
    let project_label = load_project(cwd)
        .map(|p| format!("{} · {}", p.project.name, p.project.framework))
        .unwrap_or_else(|_| "Not initialized (run `aqk init`)".to_string());

    println!("APP QUALITY KIT");
    println!("Project: {project_label}\n");

    let items = [
        "01 Application discovery",
        "02 Functional testing",
        "03 Usability review",
        "04 Visual quality audit",
        "05 Accessibility testing",
        "06 Edge-case testing",
        "07 Cross-platform testing",
        "08 Tutorial video production",
        "09 Release validation",
        "10 Full quality review",
        "11 View previous reports",
    ];

    let selection = Select::new()
        .with_prompt("Select an operation (↑ ↓ Navigate · Enter Select)")
        .items(&items)
        .default(2)
        .interact()?;

    let kit_root = require_kit_root()?;
    match selection {
        0 => cmd_review_manual(&kit_root, cwd, "discovery"),
        1 => cmd_review_manual(&kit_root, cwd, "user-journey-testing"),
        2 => cmd_review_manual(&kit_root, cwd, "usability"),
        3 => cmd_review_manual(&kit_root, cwd, "visual"),
        4 => cmd_review_manual(&kit_root, cwd, "accessibility"),
        5 => cmd_review_manual(&kit_root, cwd, "edge-case"),
        6 => cmd_review_manual(&kit_root, cwd, "cross-platform"),
        7 => {
            let scenario: String = Input::new()
                .with_prompt("Scenario ID for tutorial video")
                .interact_text()?;
            let proj = load_project(cwd)?;
            let sc = load_scenario(cwd, Some(&kit_root), &scenario)?;
            let (_, latest) = load_latest_run(cwd)?;
            let bundle = create_video_bundle(cwd, &proj, &sc, &latest, None)?;
            println!("Video bundle created at {}", bundle.output_dir.display());
            Ok(())
        }
        8 => {
            let (_, latest) = load_latest_run(cwd)?;
            let gate = release_gate_for(Some(&kit_root), cwd, &latest);
            let eval = evaluate_release_with_gate(&latest, &gate, false);
            println!("Release Gate [{}]: {}", eval.status, eval.reason);
            Ok(())
        }
        9 => {
            let wf = load_workflow(&kit_root, cwd, "full-review")?;
            println!("Full Review Workflow ({} steps):", wf.steps.len());
            for (i, s) in wf.steps.iter().enumerate() {
                println!("  {:02}. {} ({})", i + 1, s.target, s.kind);
            }
            Ok(())
        }
        10 => {
            let runs = list_runs(cwd)?;
            if runs.is_empty() {
                println!("No previous runs found in .aqk/runs/.");
            } else {
                for (_, r) in runs.iter().take(10) {
                    println!(
                        "  {} | {} | passed={} failed={} not_checked={}",
                        r.run_id,
                        r.mode,
                        r.passed_checks(),
                        r.failed_checks(),
                        r.not_checked()
                    );
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
