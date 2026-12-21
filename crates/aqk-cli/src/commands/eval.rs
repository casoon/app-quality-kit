use crate::cli::EvalSummaryFormat;
use crate::commands::common::require_kit_root;
use anyhow::{Context, Result, bail};
use aqk_core::eval::{find_case, grade_run, list_cases, load_case};
use serde_json::json;
use std::path::{Path, PathBuf};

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

struct EvalSummaryRow {
    case: String,
    status: &'static str,
    passed_graders: usize,
    total_graders: usize,
    run_file: Option<String>,
    detail: Option<String>,
}

struct EvalSummaryReport {
    results_dir: String,
    total_cases: usize,
    passed: usize,
    failed: usize,
    not_checked: usize,
    cases: Vec<EvalSummaryRow>,
}

fn find_result_file(dir: &Path, skill: &str, name: &str) -> Option<PathBuf> {
    let candidates = [
        dir.join(format!("{skill}__{name}.json")),
        dir.join(skill).join(name).join("run.json"),
        dir.join(skill).join(format!("{name}.json")),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub(crate) fn cmd_summary(cwd: &Path, dir: Option<&Path>, format: EvalSummaryFormat) -> Result<()> {
    let kit_root = require_kit_root()?;
    let cases = list_cases(&kit_root)?;
    let results_dir = dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| cwd.join(".aqk").join("eval-results"));

    let mut rows = Vec::new();
    let mut passed = 0;
    let mut failed = 0;
    let mut not_checked = 0;

    for case_ref in cases {
        let id = case_ref.id();
        let Some(run_file) = find_result_file(&results_dir, &case_ref.skill, &case_ref.name) else {
            not_checked += 1;
            rows.push(EvalSummaryRow {
                case: id,
                status: "not_checked",
                passed_graders: 0,
                total_graders: 0,
                run_file: None,
                detail: Some("no matching run.json found".to_string()),
            });
            continue;
        };
        let case = load_case(&case_ref)?;
        let raw = std::fs::read_to_string(&run_file)
            .with_context(|| format!("reading {}", run_file.display()))?;
        let run = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(err) => {
                failed += 1;
                rows.push(EvalSummaryRow {
                    case: id,
                    status: "failed",
                    passed_graders: 0,
                    total_graders: 0,
                    run_file: Some(run_file.display().to_string()),
                    detail: Some(format!("invalid JSON: {err}")),
                });
                continue;
            }
        };
        let grades = grade_run(&case, &run);
        let ok_count = grades.iter().filter(|g| g.passed).count();
        let all_ok = ok_count == grades.len();
        if all_ok {
            passed += 1;
        } else {
            failed += 1;
        }
        let fail_detail = (!all_ok).then(|| {
            grades
                .iter()
                .filter(|g| !g.passed)
                .map(|g| format!("{}: {}", g.name, g.detail))
                .collect::<Vec<_>>()
                .join("; ")
        });
        rows.push(EvalSummaryRow {
            case: id,
            status: if all_ok { "passed" } else { "failed" },
            passed_graders: ok_count,
            total_graders: grades.len(),
            run_file: Some(run_file.display().to_string()),
            detail: fail_detail,
        });
    }

    let report = EvalSummaryReport {
        results_dir: results_dir.display().to_string(),
        total_cases: rows.len(),
        passed,
        failed,
        not_checked,
        cases: rows,
    };

    match format {
        EvalSummaryFormat::Json => {
            let value = json!({
                "results_dir": report.results_dir,
                "total_cases": report.total_cases,
                "passed": report.passed,
                "failed": report.failed,
                "not_checked": report.not_checked,
                "cases": report.cases.iter().map(|r| json!({
                    "case": r.case,
                    "status": r.status,
                    "passed_graders": r.passed_graders,
                    "total_graders": r.total_graders,
                    "run_file": r.run_file,
                    "detail": r.detail,
                })).collect::<Vec<_>>(),
            });
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EvalSummaryFormat::Md => {
            println!("# AQK Eval Summary\n");
            println!(
                "- **Results dir:** `{}`\n- **Total cases:** {} ({} passed · {} failed · {} not checked)\n",
                report.results_dir,
                report.total_cases,
                report.passed,
                report.failed,
                report.not_checked
            );
            println!("| Case | Status | Graders | Detail |");
            println!("| --- | --- | ---: | --- |");
            for r in &report.cases {
                let graders = if r.total_graders > 0 {
                    format!("{}/{}", r.passed_graders, r.total_graders)
                } else {
                    "—".to_string()
                };
                println!(
                    "| `{}` | {} | {} | {} |",
                    r.case,
                    r.status,
                    graders,
                    r.detail.as_deref().unwrap_or("")
                );
            }
        }
    }

    if failed > 0 {
        bail!("{failed} eval case(s) failed");
    }
    Ok(())
}
