use anyhow::Result;
use aqk_core::kit::resolve_kit_root;
use aqk_core::project::load_latest_run;
use aqk_core::runs::release_gate_for;
use aqk_report::{ReleaseStatus, evaluate_release_with_gate};
use std::path::Path;

pub(crate) fn cmd_check(cwd: &Path, require_all_checked: bool, run: Option<String>) -> Result<()> {
    let (_, latest) = match run {
        Some(id) => aqk_core::runs::load_run(cwd, &id)?,
        None => load_latest_run(cwd)?,
    };
    println!("Run: {}", latest.run_id);
    let gate = release_gate_for(resolve_kit_root().as_deref(), cwd, &latest);
    let eval = evaluate_release_with_gate(&latest, &gate, require_all_checked);
    println!("Release Gate [{}]: {}", eval.status, eval.reason);
    if eval.status != ReleaseStatus::Ready {
        std::process::exit(1);
    }
    Ok(())
}
