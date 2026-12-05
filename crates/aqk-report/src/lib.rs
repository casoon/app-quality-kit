mod i18n;

pub use i18n::Lang;

use anyhow::{Result, bail};
use aqk_core::models::{
    CheckOutcome, Finding, FindingStatus, NotCheckedReason, Resolution, RunRecord, Severity,
    WorkflowReleaseGate,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryMetrics {
    pub category: String,
    pub passed: usize,
    pub failed: usize,
    pub not_checked: usize,
    pub na: usize,
    /// Percentage strictly computed over executed checks (`passed + failed`).
    /// `None` if zero checks were executed in this category.
    pub pass_rate_percent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    Ready,
    Blocked,
    Incomplete,
}

impl std::fmt::Display for ReleaseStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready => f.write_str("READY"),
            Self::Blocked => f.write_str("BLOCKED"),
            Self::Incomplete => f.write_str("INCOMPLETE"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseEvaluation {
    pub status: ReleaseStatus,
    pub reason: String,
    pub open_critical: usize,
    pub open_major: usize,
    pub open_minor: usize,
    pub open_improvement: usize,
    pub not_checked_count: usize,
    /// Findings whose accepted risk is still valid; they do not block.
    #[serde(default)]
    pub accepted_risks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualitySummary {
    pub run_id: String,
    pub project: String,
    pub mode: String,
    pub git_commit: Option<String>,
    pub total_passed: usize,
    pub total_failed: usize,
    pub total_not_checked: usize,
    pub total_na: usize,
    pub overall_pass_rate_percent: Option<f64>,
    pub categories: Vec<CategoryMetrics>,
    pub release: ReleaseEvaluation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunComparison {
    pub previous_run_id: String,
    pub current_run_id: String,
    pub pass_rate_delta: Option<f64>,
    pub new_findings: Vec<String>,
    pub resolved_findings: Vec<String>,
    pub newly_failing_checks: Vec<String>,
    pub newly_passing_checks: Vec<String>,
}

/// `not_checked` checks grouped by reason (checks without one come first), with
/// the check ids of each group.
pub fn not_checked_by_reason(run: &RunRecord) -> Vec<(Option<NotCheckedReason>, Vec<&str>)> {
    let mut groups: BTreeMap<Option<NotCheckedReason>, Vec<&str>> = BTreeMap::new();
    for c in run
        .checks
        .iter()
        .filter(|c| c.outcome == CheckOutcome::NotChecked)
    {
        groups.entry(c.reason).or_default().push(c.id.as_str());
    }
    groups.into_iter().collect()
}

/// How many step checks got their concrete target from the cache, an agent or the scenario.
pub fn resolution_counts(run: &RunRecord) -> Vec<(Resolution, usize)> {
    let mut counts: BTreeMap<Resolution, usize> = BTreeMap::new();
    for r in run.checks.iter().filter_map(|c| c.resolution) {
        *counts.entry(r).or_default() += 1;
    }
    counts.into_iter().collect()
}

pub fn evaluate_release(run: &RunRecord, require_all_checked: bool) -> ReleaseEvaluation {
    evaluate_release_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

/// Evaluates a run against the blocking rule of its workflow. The gate enforces
/// retest for all findings: every finding whose status is not `retested_pass`
/// (including `wont_fix` and `duplicate`) counts as not retested, and one with a
/// severity in `block_on` blocks. A failed check blocks unless it is tied
/// (`finding.check`) to a finding that is still tracked (not `retested_pass`);
/// such a finding already carries the decision under the gate's rule. An `accepted_risk`
/// finding does not block until its acceptance expires; the reason names how many there are.
pub fn evaluate_release_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> ReleaseEvaluation {
    evaluate_release_lang(run, gate, require_all_checked, Lang::En)
}

/// Like [`evaluate_release_with_gate`], with the reason text in `lang`.
pub fn evaluate_release_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> ReleaseEvaluation {
    let require_all_checked = require_all_checked || gate.require_all_checked;
    let mut open_critical = 0;
    let mut open_major = 0;
    let mut open_minor = 0;
    let mut open_improvement = 0;
    let mut statuses: BTreeMap<&'static str, BTreeSet<&'static str>> = BTreeMap::new();
    let today = chrono::Utc::now().date_naive();
    let mut accepted_risks = 0;

    for f in &run.findings {
        if f.status == FindingStatus::RetestedPass {
            continue;
        }
        if f.active_acceptance(today).is_some() {
            accepted_risks += 1;
            continue;
        }
        let label = if f.status == FindingStatus::AcceptedRisk {
            "accepted_risk expired"
        } else {
            status_label(f.status)
        };
        statuses
            .entry(f.severity.priority_code())
            .or_default()
            .insert(label);
        match f.severity {
            Severity::Critical => open_critical += 1,
            Severity::Major => open_major += 1,
            Severity::Minor => open_minor += 1,
            Severity::Improvement => open_improvement += 1,
        }
    }

    let not_checked_count = run.not_checked();
    let uncovered_failed_checks = run
        .checks
        .iter()
        .filter(|c| c.outcome == CheckOutcome::Failed)
        .filter(|c| {
            !run.findings.iter().any(|f| {
                f.check.as_deref() == Some(c.id.as_str()) && f.status != FindingStatus::RetestedPass
            })
        })
        .count();

    let blocking = [
        (Severity::Critical, open_critical),
        (Severity::Major, open_major),
        (Severity::Minor, open_minor),
        (Severity::Improvement, open_improvement),
    ];
    let reasons: Vec<String> = blocking
        .iter()
        .filter(|(sev, n)| *n > 0 && gate.block_on.contains(sev))
        .map(|(sev, n)| {
            let st: Vec<&str> = statuses[sev.priority_code()].iter().copied().collect();
            lang.reason_finding_part(*n, *sev, &st)
        })
        .collect();
    let mut labels: Vec<&str> = gate.block_on.iter().map(|s| s.priority_code()).collect();
    labels.sort_unstable();
    let labels = labels.join("/");

    let make = |status, reason: String| ReleaseEvaluation {
        status,
        reason,
        open_critical,
        open_major,
        open_minor,
        open_improvement,
        not_checked_count,
        accepted_risks,
    };

    if !reasons.is_empty() {
        make(
            ReleaseStatus::Blocked,
            lang.reason_blocked_findings(&reasons),
        )
    } else if uncovered_failed_checks > 0 {
        make(
            ReleaseStatus::Blocked,
            lang.reason_failed_checks(uncovered_failed_checks),
        )
    } else if require_all_checked && not_checked_count > 0 {
        make(
            ReleaseStatus::Incomplete,
            lang.reason_not_checked(not_checked_count),
        )
    } else if let Some(min) = gate.min_checked.filter(|_| !require_all_checked)
        && !run.checks.is_empty()
        && ((run.checks.len() - not_checked_count) as f64) < min * run.checks.len() as f64
    {
        make(
            ReleaseStatus::Incomplete,
            lang.reason_min_checked(
                run.checks.len() - not_checked_count,
                run.checks.len(),
                min * 100.0,
            ),
        )
    } else if run.passed_checks() == 0 {
        make(ReleaseStatus::Incomplete, lang.reason_zero_executed())
    } else if run.failed_checks() > 0 {
        make(
            ReleaseStatus::Ready,
            lang.reason_ready_with_failed(&labels, run.failed_checks())
                + &lang.reason_accepted_risks(accepted_risks),
        )
    } else {
        make(
            ReleaseStatus::Ready,
            lang.reason_ready(&labels) + &lang.reason_accepted_risks(accepted_risks),
        )
    }
}

fn status_label(status: FindingStatus) -> &'static str {
    match status {
        FindingStatus::Open => "open",
        FindingStatus::Confirmed => "confirmed",
        FindingStatus::RetestedPass => "retested_pass",
        FindingStatus::WontFix => "wont_fix",
        FindingStatus::Duplicate => "duplicate",
        FindingStatus::AcceptedRisk => "accepted_risk",
    }
}

pub fn summarize_run(run: &RunRecord, require_all_checked: bool) -> QualitySummary {
    summarize_run_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

pub fn summarize_run_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> QualitySummary {
    summarize_run_lang(run, gate, require_all_checked, Lang::En)
}

/// Like [`summarize_run_with_gate`], with the release reason in `lang`.
pub fn summarize_run_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> QualitySummary {
    let mut by_cat: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();
    let mut total_passed = 0;
    let mut total_failed = 0;
    let mut total_not_checked = 0;
    let mut total_na = 0;

    for check in &run.checks {
        let entry = by_cat.entry(check.category.clone()).or_default();
        match check.outcome {
            CheckOutcome::Passed => {
                entry.0 += 1;
                total_passed += 1;
            }
            CheckOutcome::Failed => {
                entry.1 += 1;
                total_failed += 1;
            }
            CheckOutcome::NotChecked => {
                entry.2 += 1;
                total_not_checked += 1;
            }
            CheckOutcome::Na => {
                entry.3 += 1;
                total_na += 1;
            }
        }
    }

    let categories = by_cat
        .into_iter()
        .map(|(category, (passed, failed, not_checked, na))| {
            let executed = passed + failed;
            let pass_rate_percent = if executed > 0 {
                Some(((passed as f64 / executed as f64) * 1000.0).round() / 10.0)
            } else {
                None
            };
            CategoryMetrics {
                category,
                passed,
                failed,
                not_checked,
                na,
                pass_rate_percent,
            }
        })
        .collect();

    let total_executed = total_passed + total_failed;
    let overall_pass_rate_percent = if total_executed > 0 {
        Some(((total_passed as f64 / total_executed as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let release = evaluate_release_lang(run, gate, require_all_checked, lang);

    QualitySummary {
        run_id: run.run_id.clone(),
        project: run.project.clone(),
        mode: run.mode.to_string(),
        git_commit: run.git_commit.clone(),
        total_passed,
        total_failed,
        total_not_checked,
        total_na,
        overall_pass_rate_percent,
        categories,
        release,
    }
}

pub fn compare_runs(previous: &RunRecord, current: &RunRecord) -> RunComparison {
    let prev_summary = summarize_run(previous, false);
    let curr_summary = summarize_run(current, false);

    let pass_rate_delta = match (
        prev_summary.overall_pass_rate_percent,
        curr_summary.overall_pass_rate_percent,
    ) {
        (Some(p), Some(c)) => Some(((c - p) * 10.0).round() / 10.0),
        _ => None,
    };

    let prev_open: BTreeSet<String> = previous
        .findings
        .iter()
        .filter(|f| f.status.is_open())
        .map(|f| f.id.clone())
        .collect();
    let curr_open: BTreeSet<String> = current
        .findings
        .iter()
        .filter(|f| f.status.is_open())
        .map(|f| f.id.clone())
        .collect();

    let new_findings = curr_open.difference(&prev_open).cloned().collect();
    let resolved_findings = prev_open.difference(&curr_open).cloned().collect();

    let prev_checks: BTreeMap<&str, CheckOutcome> = previous
        .checks
        .iter()
        .map(|c| (c.id.as_str(), c.outcome))
        .collect();

    let mut newly_failing_checks = Vec::new();
    let mut newly_passing_checks = Vec::new();
    for check in &current.checks {
        if let Some(prev_out) = prev_checks.get(check.id.as_str()) {
            if *prev_out != CheckOutcome::Failed && check.outcome == CheckOutcome::Failed {
                newly_failing_checks.push(check.id.clone());
            } else if *prev_out == CheckOutcome::Failed && check.outcome == CheckOutcome::Passed {
                newly_passing_checks.push(check.id.clone());
            }
        }
    }

    RunComparison {
        previous_run_id: previous.run_id.clone(),
        current_run_id: current.run_id.clone(),
        pass_rate_delta,
        new_findings,
        resolved_findings,
        newly_failing_checks,
        newly_passing_checks,
    }
}

pub fn render_markdown(run: &RunRecord, require_all_checked: bool) -> String {
    render_markdown_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

pub fn render_markdown_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> String {
    render_markdown_lang(run, gate, require_all_checked, Lang::En)
}

pub fn render_markdown_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> String {
    let summary = summarize_run_lang(run, gate, require_all_checked, lang);
    let mut md = String::new();
    md.push_str(&format!(
        "# {} — {}\n\n",
        lang.report_title(),
        summary.project
    ));
    md.push_str(&format!(
        "- **{}:** `{}`\n- **{}:** `{}`\n- **{}:** `{}`\n- **{}:** **{}** — {}\n\n",
        lang.run_id(),
        summary.run_id,
        lang.mode(),
        summary.mode,
        lang.commit(),
        summary.git_commit.as_deref().unwrap_or(lang.unknown()),
        lang.release_status(),
        lang.release_status_name(summary.release.status),
        summary.release.reason
    ));

    let overall_rate = summary
        .overall_pass_rate_percent
        .map(|p| format!("{p:.1}%"))
        .unwrap_or_else(|| lang.no_executed_checks().to_string());

    md.push_str(&format!("## {}\n\n", lang.summary()));
    md.push_str(&format!(
        "| {} | {} |\n|---|---|\n",
        lang.metric(),
        lang.value()
    ));
    md.push_str(&format!(
        "| {} | {} |\n",
        lang.passed(),
        summary.total_passed
    ));
    md.push_str(&format!(
        "| {} | {} |\n",
        lang.failed(),
        summary.total_failed
    ));
    md.push_str(&format!(
        "| {} | {} |\n",
        lang.not_checked(),
        summary.total_not_checked
    ));
    md.push_str(&format!("| {} | {} |\n", lang.na(), summary.total_na));
    md.push_str(&format!(
        "| {} | {overall_rate} |\n\n",
        lang.pass_rate_executed_only()
    ));

    if !summary.categories.is_empty() {
        md.push_str(&format!("## {}\n\n", lang.categories()));
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            lang.category(),
            lang.passed(),
            lang.failed(),
            lang.not_checked(),
            lang.na(),
            lang.pass_rate()
        ));
        md.push_str("|---|---:|---:|---:|---:|---:|\n");
        for cat in &summary.categories {
            let rate = cat
                .pass_rate_percent
                .map(|p| format!("{p:.1}%"))
                .unwrap_or_else(|| lang.rate_not_checked().to_string());
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                cat.category, cat.passed, cat.failed, cat.not_checked, cat.na, rate
            ));
        }
        md.push('\n');
    }

    if !run.warnings.is_empty() {
        md.push_str(&format!("## {}\n\n", lang.warnings()));
        for w in &run.warnings {
            md.push_str(&format!("- {w}\n"));
        }
        md.push('\n');
    }

    let groups = not_checked_by_reason(run);
    if !groups.is_empty() {
        md.push_str(&format!("## {}\n\n", lang.not_checked_by_reason()));
        for (reason, ids) in &groups {
            md.push_str(&format!(
                "- **{}** ({}): {}\n",
                lang.not_checked_reason(*reason),
                ids.len(),
                ids.join(", ")
            ));
        }
        md.push('\n');
    }

    let resolutions = resolution_counts(run);
    if !resolutions.is_empty() {
        md.push_str(&format!("## {}\n\n", lang.step_resolution()));
        for (r, n) in &resolutions {
            md.push_str(&format!("- **{}**: {n}\n", lang.resolution_label(*r)));
        }
        md.push('\n');
    }

    md.push_str(&format!("## {}\n\n", lang.findings()));
    if run.findings.is_empty() {
        md.push_str(&format!("{}\n", lang.no_findings()));
    } else {
        for f in &run.findings {
            md.push_str(&format!(
                "### {} [{}] {}\n\n- **{}:** `{}`\n- **{}:** `{}`\n- **{}:** {}\n- **{}:** {}\n- **{}:** {}\n",
                f.id,
                lang.severity(f.severity),
                f.title,
                lang.category(),
                f.category,
                lang.status(),
                lang.finding_status(f.status),
                lang.expected(),
                f.expected,
                lang.observed(),
                f.observed,
                lang.reproducible(),
                lang.yes_no(f.reproducible)
            ));
            if let Some(rec) = &f.recommendation {
                md.push_str(&format!("- **{}:** {rec}\n", lang.recommendation()));
            }
            if let Some(a) = &f.acceptance {
                md.push_str(&format!(
                    "- **{}:** {} ({})\n",
                    lang.accepted_risk(),
                    a.reason,
                    lang.accepted_by_until(&a.accepted_by, a.expires)
                ));
            }
            if !f.evidence.is_empty() {
                md.push_str(&format!(
                    "- **{}:** {}\n",
                    lang.evidence(),
                    f.evidence.join(", ")
                ));
            }
            md.push('\n');
        }
    }

    md
}

pub fn render_html(run: &RunRecord, require_all_checked: bool) -> String {
    render_html_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

pub fn render_html_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> String {
    render_html_lang(run, gate, require_all_checked, Lang::En)
}

pub fn render_html_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> String {
    let summary = summarize_run_lang(run, gate, require_all_checked, lang);
    let status_color = match summary.release.status {
        ReleaseStatus::Ready => "#16a34a",
        ReleaseStatus::Blocked => "#dc2626",
        ReleaseStatus::Incomplete => "#d97706",
    };

    let mut cat_rows = String::new();
    for cat in &summary.categories {
        let rate = cat
            .pass_rate_percent
            .map(|p| format!("{p:.1}%"))
            .unwrap_or_else(|| lang.rate_not_checked().to_string());
        cat_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape_html(&cat.category),
            cat.passed,
            cat.failed,
            cat.not_checked,
            cat.na,
            rate
        ));
    }

    let mut finding_cards = String::new();
    for f in &run.findings {
        finding_cards.push_str(&format!(
            "<div class=\"finding\"><h3>{} <span class=\"badge\">{}</span> {}</h3><p><strong>{}:</strong> {}</p><p><strong>{}:</strong> {}</p></div>",
            escape_html(&f.id),
            escape_html(lang.severity(f.severity)),
            escape_html(&f.title),
            lang.expected(),
            escape_html(&f.expected),
            lang.observed(),
            escape_html(&f.observed)
        ));
    }
    if finding_cards.is_empty() {
        finding_cards.push_str(&format!("<p>{}</p>", lang.no_findings()));
    }

    let overall_rate = summary
        .overall_pass_rate_percent
        .map(|p| format!("{p:.1}%"))
        .unwrap_or_else(|| lang.rate_na().to_string());

    let groups = not_checked_by_reason(run);
    let mut reason_section = String::new();
    if !run.warnings.is_empty() {
        reason_section.push_str(&format!("<h2>{}</h2>\n  <ul>", lang.warnings()));
        for w in &run.warnings {
            reason_section.push_str(&format!("<li>{}</li>", escape_html(w)));
        }
        reason_section.push_str("</ul>");
    }
    if !groups.is_empty() {
        reason_section.push_str(&format!(
            "<h2>{}</h2>\n  <ul>",
            lang.not_checked_by_reason()
        ));
        for (reason, ids) in &groups {
            reason_section.push_str(&format!(
                "<li><strong>{}</strong> ({}): {}</li>",
                escape_html(lang.not_checked_reason(*reason)),
                ids.len(),
                escape_html(&ids.join(", "))
            ));
        }
        reason_section.push_str("</ul>");
    }
    let resolutions = resolution_counts(run);
    if !resolutions.is_empty() {
        reason_section.push_str(&format!("<h2>{}</h2>\n  <ul>", lang.step_resolution()));
        for (r, n) in &resolutions {
            reason_section.push_str(&format!(
                "<li><strong>{}</strong>: {n}</li>",
                escape_html(lang.resolution_label(*r))
            ));
        }
        reason_section.push_str("</ul>");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang_code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html_title} — {project}</title>
<style>
  body {{ font-family: system-ui, -apple-system, sans-serif; max-width: 960px; margin: 2rem auto; padding: 0 1rem; color: #111827; line-height: 1.5; }}
  .status {{ display: inline-block; padding: 0.25rem 0.75rem; border-radius: 999px; color: white; font-weight: 600; background: {status_color}; }}
  .grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 1rem; margin: 1.5rem 0; }}
  .card {{ border: 1px solid #e5e7eb; border-radius: 8px; padding: 1rem; background: #f9fafb; }}
  .card strong {{ display: block; font-size: 1.5rem; }}
  table {{ width: 100%; border-collapse: collapse; margin: 1.5rem 0; }}
  th, td {{ border-bottom: 1px solid #e5e7eb; padding: 0.6rem; text-align: left; }}
  .finding {{ border-left: 4px solid #dc2626; padding: 0.75rem 1rem; margin: 1rem 0; background: #fef2f2; border-radius: 4px; }}
  .badge {{ font-size: 0.8rem; background: #1f2937; color: #fff; padding: 0.15rem 0.5rem; border-radius: 4px; }}
</style>
</head>
<body>
  <h1>{report_title} — {project}</h1>
  <p>{run_label} <code>{run_id}</code> · {mode_label} <code>{mode}</code> · {commit_label} <code>{commit}</code></p>
  <p><span class="status">{status}</span> {reason}</p>
  <div class="grid">
    <div class="card"><span>{l_passed}</span><strong>{passed}</strong></div>
    <div class="card"><span>{l_failed}</span><strong>{failed}</strong></div>
    <div class="card"><span>{l_not_checked}</span><strong>{not_checked}</strong></div>
    <div class="card"><span>{l_rate_exec}</span><strong>{overall_rate}</strong></div>
  </div>
  <h2>{l_categories}</h2>
  <table>
    <thead><tr><th>{l_category}</th><th>{l_passed}</th><th>{l_failed}</th><th>{l_not_checked}</th><th>{l_na}</th><th>{l_rate}</th></tr></thead>
    <tbody>{cat_rows}</tbody>
  </table>
  {reason_section}
  <h2>{l_findings}</h2>
  {finding_cards}
</body>
</html>
"#,
        project = escape_html(&summary.project),
        run_id = escape_html(&summary.run_id),
        mode = escape_html(&summary.mode),
        commit = escape_html(summary.git_commit.as_deref().unwrap_or(lang.unknown())),
        status_color = status_color,
        status = lang.release_status_name(summary.release.status),
        lang_code = lang.code(),
        html_title = lang.html_title(),
        report_title = lang.report_title(),
        run_label = lang.run(),
        mode_label = lang.mode(),
        commit_label = lang.commit(),
        l_passed = lang.passed(),
        l_failed = lang.failed(),
        l_not_checked = lang.not_checked(),
        l_na = lang.na(),
        l_rate = lang.pass_rate(),
        l_rate_exec = lang.pass_rate_executed(),
        l_categories = lang.categories(),
        l_category = lang.category(),
        l_findings = lang.findings(),
        reason = escape_html(&summary.release.reason),
        passed = summary.total_passed,
        failed = summary.total_failed,
        not_checked = summary.total_not_checked,
        overall_rate = overall_rate,
        cat_rows = cat_rows,
        reason_section = reason_section,
        finding_cards = finding_cards,
    )
}

pub fn render_json(run: &RunRecord, require_all_checked: bool) -> Result<String> {
    render_json_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

pub fn render_json_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> Result<String> {
    let summary = summarize_run_with_gate(run, gate, require_all_checked);
    Ok(serde_json::to_string_pretty(&summary)?)
}

/// JSON field names stay English; the release reason follows `lang` and a
/// `language` field names it.
pub fn render_json_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> Result<String> {
    let summary = summarize_run_lang(run, gate, require_all_checked, lang);
    let mut value = serde_json::to_value(&summary)?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("language".to_string(), lang.code().into());
    }
    Ok(serde_json::to_string_pretty(&value)?)
}

/// Export a confirmed finding to a GitHub Issue using `gh issue create`.
/// Strictly enforces that the finding is confirmed and explicit user approval was granted.
pub fn export_finding_to_github_issue(
    finding: &Finding,
    repo: &str,
    approved: bool,
) -> Result<String> {
    if !approved {
        bail!("GitHub Issue creation blocked: explicit approval is required (pass `--approve`).");
    }
    if finding.status != FindingStatus::Confirmed {
        bail!(
            "Only confirmed findings can be exported to GitHub Issues (finding {} has status {:?}).",
            finding.id,
            finding.status
        );
    }

    let title = format!(
        "[{}] {}: {}",
        finding.severity.priority_code(),
        finding.id,
        finding.title
    );
    let body = format!(
        "**Finding ID:** `{}`\n**Severity:** {}\n**Category:** `{}`\n**Reproducible:** {}\n\n### Expected\n{}\n\n### Observed\n{}\n\n### Recommendation\n{}\n",
        finding.id,
        finding.severity.display_label(),
        finding.category,
        finding.reproducible,
        finding.expected,
        finding.observed,
        finding.recommendation.as_deref().unwrap_or("—")
    );

    let output = Command::new("gh")
        .args([
            "issue", "create", "--repo", repo, "--title", &title, "--body", &body,
        ])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("`gh issue create` failed: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
