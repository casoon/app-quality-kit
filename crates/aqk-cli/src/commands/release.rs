use anyhow::{Context, Result};
use aqk_core::kit::resolve_kit_root;
use aqk_core::models::RunRecord;
use aqk_core::project::list_runs;
use aqk_core::runs::{apply_retest, load_run, release_gate_for};
use aqk_report::{ReleaseEvaluation, ReleaseStatus, evaluate_release_with_gate};
use std::collections::HashSet;
use std::path::Path;

/// The run a release decision is based on, with the retest runs applied to it.
pub(crate) struct GateVerdict {
    pub run_id: String,
    pub retests: Vec<String>,
    pub evaluation: ReleaseEvaluation,
}

pub(crate) fn cmd_check(cwd: &Path, require_all_checked: bool, run: Option<String>) -> Result<()> {
    let verdict = match run {
        Some(id) => {
            let (_, run) = load_run(cwd, &id)?;
            evaluate(cwd, run, Vec::new(), require_all_checked)?
        }
        None => evaluate_project(cwd, require_all_checked)?,
    };
    print_verdict(&verdict);
    if verdict.evaluation.status != ReleaseStatus::Ready {
        std::process::exit(1);
    }
    Ok(())
}

pub(crate) fn print_verdict(verdict: &GateVerdict) {
    println!("Run: {}", verdict.run_id);
    if !verdict.retests.is_empty() {
        println!("Retests applied: {}", verdict.retests.join(", "));
    }
    let eval = &verdict.evaluation;
    println!("Release Gate [{}]: {}", eval.status, eval.reason);
}

/// The verdict without `--run`: the newest workflow run, unless the newest run of another
/// workflow is blocked. Single scenario and review runs only count when the project has no
/// workflow run; retest runs count through the run they retest.
pub(crate) fn evaluate_project(cwd: &Path, require_all_checked: bool) -> Result<GateVerdict> {
    let runs: Vec<RunRecord> = list_runs(cwd)?.into_iter().map(|(_, r)| r).collect();
    let newest = runs
        .first()
        .context("No runs found in .aqk/runs/. Run a review or scenario first.")?;
    let sources: Vec<&RunRecord> = runs.iter().filter(|r| r.retest_of.is_none()).collect();
    let mut seen = HashSet::new();
    let mut candidates: Vec<&RunRecord> = sources
        .iter()
        .copied()
        .filter(|r| r.workflow.as_deref().is_some_and(|w| seen.insert(w)))
        .collect();
    if candidates.is_empty() {
        candidates.push(sources.first().copied().unwrap_or(newest));
    }

    let mut verdict: Option<GateVerdict> = None;
    for source in candidates {
        let mut run = source.clone();
        let mut retests = Vec::new();
        for retest in runs.iter().rev() {
            if retest.run_id != source.run_id && retest_source(&runs, retest) == source.run_id {
                apply_retest(&mut run, retest);
                retests.push(retest.run_id.clone());
            }
        }
        let current = evaluate(cwd, run, retests, require_all_checked)
            .context("Pass --run to evaluate one specific run")?;
        let blocks = current.evaluation.status == ReleaseStatus::Blocked;
        match &verdict {
            None => verdict = Some(current),
            Some(v) if blocks && v.evaluation.status != ReleaseStatus::Blocked => {
                verdict = Some(current);
            }
            Some(_) => {}
        }
    }
    Ok(verdict.expect("there is at least one candidate"))
}

/// The id of the run a chain of retests started from.
fn retest_source<'a>(runs: &'a [RunRecord], run: &'a RunRecord) -> &'a str {
    let mut id = run.run_id.as_str();
    let mut source = run.retest_of.as_deref();
    while let Some(next) = source {
        id = next;
        source = runs
            .iter()
            .find(|r| r.run_id == next)
            .and_then(|r| r.retest_of.as_deref());
    }
    id
}

fn evaluate(
    cwd: &Path,
    run: RunRecord,
    retests: Vec<String>,
    require_all_checked: bool,
) -> Result<GateVerdict> {
    let gate = release_gate_for(resolve_kit_root().as_deref(), cwd, &run)?;
    Ok(GateVerdict {
        evaluation: evaluate_release_with_gate(&run, &gate, require_all_checked),
        run_id: run.run_id,
        retests,
    })
}
