use crate::cli::*;
use anyhow::{Context, Result, bail};
use aqk_core::kit::resolve_kit_root;
use aqk_core::project::{list_runs, load_project};
use aqk_core::runs::release_gate_for;
use aqk_report::{Lang, compare_runs, render_html_lang, render_json_lang, render_markdown_lang};
use std::fs;
use std::path::Path;

pub(crate) fn cmd_report(
    cwd: &Path,
    run_id: Option<&str>,
    format: ReportFormat,
    compare: bool,
) -> Result<()> {
    let runs = list_runs(cwd)?;
    let index = match run_id {
        Some(id) => runs
            .iter()
            .position(|(_, r)| r.run_id == id)
            .with_context(|| format!("Run '{id}' not found or invalid in .aqk/runs/."))?,
        None => {
            if runs.is_empty() {
                bail!("No runs found in .aqk/runs/.");
            }
            0
        }
    };
    let (run_path, latest) = &runs[index];
    let run_dir = run_path.parent().unwrap_or(cwd);
    let gate = release_gate_for(resolve_kit_root().as_deref(), cwd, latest);
    let configured = load_project(cwd)
        .map(|p| p.review.language)
        .unwrap_or_else(|_| "en".to_string());
    let (lang, fell_back) = Lang::resolve(&configured);
    if fell_back {
        println!("Note: report language '{configured}' is not supported; using English.");
    }
    match format {
        ReportFormat::Md => {
            let md = render_markdown_lang(latest, &gate, false, lang);
            let p = run_dir.join("report.md");
            fs::write(&p, &md)?;
            println!("{md}\nSaved: {}", p.display());
        }
        ReportFormat::Html => {
            let html = render_html_lang(latest, &gate, false, lang);
            let p = run_dir.join("report.html");
            fs::write(&p, &html)?;
            println!("HTML report saved to {}", p.display());
        }
        ReportFormat::Json => {
            let js = render_json_lang(latest, &gate, false, lang)?;
            let p = run_dir.join("report.json");
            fs::write(&p, &js)?;
            println!("{js}\nSaved: {}", p.display());
        }
        ReportFormat::All => {
            let md = render_markdown_lang(latest, &gate, false, lang);
            let html = render_html_lang(latest, &gate, false, lang);
            let js = render_json_lang(latest, &gate, false, lang)?;
            fs::write(run_dir.join("report.md"), &md)?;
            fs::write(run_dir.join("report.html"), &html)?;
            fs::write(run_dir.join("report.json"), &js)?;
            println!(
                "Generated report.md, report.html, and report.json in {}",
                run_dir.display()
            );
        }
    }

    if compare && runs.len() > index + 1 {
        let cmp = compare_runs(&runs[index + 1].1, latest);
        println!(
            "\nRun comparison ({} -> {}):",
            cmp.previous_run_id, cmp.current_run_id
        );
        if let Some(delta) = cmp.pass_rate_delta {
            println!("  Pass rate delta: {delta:+.1}%");
        }
        println!("  New findings:      {:?}", cmp.new_findings);
        println!("  Resolved findings: {:?}", cmp.resolved_findings);
    }
    Ok(())
}
