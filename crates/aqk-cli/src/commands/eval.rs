use crate::commands::common::require_kit_root;
use anyhow::{Context, Result, bail};
use aqk_core::eval::{find_case, grade_run, list_cases, load_case};
use std::path::Path;

pub(crate) fn cmd_list() -> Result<()> {
    let cases = list_cases(&require_kit_root()?)?;
    if cases.is_empty() {
        println!("No eval cases found (evals are part of a kit checkout; set AQK_HOME).");
        return Ok(());
    }
    println!("Eval cases ({}):\n", cases.len());
    for case in cases {
        let description = load_case(&case).map(|c| c.description).unwrap_or_default();
        println!("  {:<48} {description}", case.id());
    }
    Ok(())
}

pub(crate) fn cmd_grade(case_id: &str, run_json: &Path) -> Result<()> {
    let case_ref = find_case(&require_kit_root()?, case_id)?;
    let case = load_case(&case_ref)?;
    let raw = std::fs::read_to_string(run_json)
        .with_context(|| format!("reading {}", run_json.display()))?;
    let run = serde_json::from_str(&raw)
        .with_context(|| format!("{} is not valid JSON", run_json.display()))?;

    println!("Grading {} ({})", case_ref.id(), run_json.display());
    let grades = grade_run(&case, &run);
    for g in &grades {
        let mark = if g.passed { "PASS" } else { "FAIL" };
        println!("  {mark}  {:<20} {}", g.name, g.detail);
    }
    let failed = grades.iter().filter(|g| !g.passed).count();
    if failed > 0 {
        bail!("{failed} of {} graders failed", grades.len());
    }
    println!("All {} graders passed.", grades.len());
    Ok(())
}
