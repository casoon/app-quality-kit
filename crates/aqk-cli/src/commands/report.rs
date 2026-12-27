use crate::cli::*;
use anyhow::{Context, Result, bail};
use aqk_core::kit::resolve_kit_root;
use aqk_core::models::RunRecord;
use aqk_core::project::{RunEntry, list_runs, load_project};
use aqk_core::runs::release_gate_for;
use aqk_report::{
    Lang, build_trend, compare_runs, render_html_lang, render_json_lang, render_markdown_lang,
    render_pr_comment, render_sarif_with_gate, render_trend_html, render_trend_json,
    render_trend_markdown,
};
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
    let gate = release_gate_for(resolve_kit_root().as_deref(), cwd, latest)?;
    let previous = previous_run(&runs, index);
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
        ReportFormat::Sarif => {
            let sarif = render_sarif_with_gate(latest, &gate, false)?;
            let p = run_dir.join("report.sarif");
            fs::write(&p, &sarif)?;
            println!("{sarif}\nSaved: {}", p.display());
        }
        ReportFormat::PrComment => {
            let cmp = previous.map(|p| compare_runs(p, latest));
            let md = render_pr_comment(latest, &gate, false, cmp.as_ref(), lang);
            let p = run_dir.join("pr-comment.md");
            fs::write(&p, &md)?;
            println!("{md}\nSaved: {}", p.display());
        }
        ReportFormat::All => {
            let md = render_markdown_lang(latest, &gate, false, lang);
            let html = render_html_lang(latest, &gate, false, lang);
            let js = render_json_lang(latest, &gate, false, lang)?;
            let sarif = render_sarif_with_gate(latest, &gate, false)?;
            fs::write(run_dir.join("report.md"), &md)?;
            fs::write(run_dir.join("report.html"), &html)?;
            fs::write(run_dir.join("report.json"), &js)?;
            fs::write(run_dir.join("report.sarif"), &sarif)?;
            println!(
                "Generated report.md, report.html, report.json, and report.sarif in {}",
                run_dir.display()
            );
        }
    }

    if compare {
        let Some(previous) = previous else {
            println!("\nRun comparison: no earlier run of the same workflow, scenario and skill.");
            return Ok(());
        };
        let cmp = compare_runs(previous, latest);
        println!(
            "\nRun comparison ({} -> {}):",
            cmp.previous_run_id, cmp.current_run_id
        );
        if let Some(delta) = cmp.pass_rate_delta {
            println!("  Pass rate delta: {delta:+.1}%");
        }
        println!("  New findings:      {:?}", cmp.new_findings);
        println!(
            "  Resolved findings: {:?} (IDs of {})",
            cmp.resolved_findings, cmp.previous_run_id
        );
    }
    Ok(())
}

/// The run to compare `runs[index]` (newest first) with: the run it retests, else the next older
/// run of the same workflow, scenario and skill.
fn previous_run(runs: &[RunEntry], index: usize) -> Option<&RunRecord> {
    let current = &runs[index].1;
    let mut older = runs[index + 1..].iter().map(|(_, r)| r);
    match &current.retest_of {
        Some(source) => older.find(|r| r.run_id == *source),
        None => older.find(|r| {
            r.workflow == current.workflow
                && r.scenario == current.scenario
                && r.skill == current.skill
                && r.retest_of.is_none()
        }),
    }
}

/// `aqk report --trend`: Markdown, HTML and JSON trend over the last `last` runs matching the
/// filters, written to `.aqk/trend/`.
pub(crate) fn cmd_trend(
    cwd: &Path,
    format: ReportFormat,
    last: usize,
    workflow: Option<&str>,
    scenario: Option<&str>,
) -> Result<()> {
    let mut matching: Vec<_> = list_runs(cwd)?
        .into_iter()
        .map(|(_, r)| r)
        .filter(|r| workflow.is_none_or(|w| r.workflow.as_deref() == Some(w)))
        .filter(|r| scenario.is_none_or(|s| r.scenario.as_deref() == Some(s)))
        .collect();
    matching.sort_by(|a, b| {
        a.started_at
            .cmp(&b.started_at)
            .then_with(|| a.run_id.cmp(&b.run_id))
    });
    let skip = matching.len().saturating_sub(last);
    let kit_root = resolve_kit_root();
    let window: Vec<_> = matching
        .into_iter()
        .skip(skip)
        .filter_map(|r| match release_gate_for(kit_root.as_deref(), cwd, &r) {
            Ok(gate) => Some((r, gate)),
            Err(err) => {
                eprintln!("warning: Skipping run: {err:#}");
                None
            }
        })
        .collect();

    let configured = load_project(cwd)
        .map(|p| p.review.language)
        .unwrap_or_else(|_| "en".to_string());
    let (lang, fell_back) = Lang::resolve(&configured);
    if fell_back {
        println!("Note: report language '{configured}' is not supported; using English.");
    }
    let trend = build_trend(&window, lang);
    if trend.runs.is_empty() {
        println!("{}", render_trend_markdown(&trend, lang).trim_end());
        return Ok(());
    }

    let dir = cwd.join(".aqk").join("trend");
    fs::create_dir_all(&dir)?;
    let md = render_trend_markdown(&trend, lang);
    match format {
        ReportFormat::Md => {
            let p = dir.join("trend.md");
            fs::write(&p, &md)?;
            println!("{md}\nSaved: {}", p.display());
        }
        ReportFormat::Html => {
            let p = dir.join("trend.html");
            fs::write(&p, render_trend_html(&trend, lang))?;
            println!("HTML trend report saved to {}", p.display());
        }
        ReportFormat::Json => {
            let js = render_trend_json(&trend, lang)?;
            let p = dir.join("trend.json");
            fs::write(&p, &js)?;
            println!("{js}\nSaved: {}", p.display());
        }
        ReportFormat::Sarif => {
            bail!("SARIF format is only supported for single-run reports, not --trend.");
        }
        ReportFormat::PrComment => {
            bail!("pr-comment format is only supported for single-run reports, not --trend.");
        }
        ReportFormat::All => {
            fs::write(dir.join("trend.md"), &md)?;
            fs::write(dir.join("trend.html"), render_trend_html(&trend, lang))?;
            fs::write(dir.join("trend.json"), render_trend_json(&trend, lang)?)?;
            println!(
                "Generated trend.md, trend.html, and trend.json in {}",
                dir.display()
            );
        }
    }
    if trend.runs.len() < 2 {
        println!("{}", lang.trend_one_run());
    }
    Ok(())
}
