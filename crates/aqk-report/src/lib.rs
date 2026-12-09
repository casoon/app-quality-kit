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
/// (one of `finding.check`) to a finding that is still tracked (not `retested_pass`);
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
            !run.findings
                .iter()
                .any(|f| f.check.contains(&c.id) && f.status != FindingStatus::RetestedPass)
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
            if !f.steps.is_empty() {
                md.push_str(&format!("- **{}:**\n", lang.steps_to_reproduce()));
                for (n, step) in f.steps.iter().enumerate() {
                    md.push_str(&format!("  {}. {step}\n", n + 1));
                }
            }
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

/// A metric of the trend report that can regress between the oldest and the newest run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendMetric {
    PassRate,
    Failed,
    NotChecked,
    OpenCritical,
    OpenMajor,
    OpenMinor,
    OpenImprovement,
    Warnings,
    MotionFailed,
    Gate,
}

/// One run in the trend timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendEntry {
    pub run_id: String,
    /// `started_at` of the run (RFC 3339, UTC).
    pub timestamp: String,
    pub mode: String,
    pub workflow: Option<String>,
    pub scenario: Option<String>,
    pub passed: usize,
    pub failed: usize,
    pub not_checked: usize,
    pub na: usize,
    /// Percentage over executed checks only (`passed + failed`); `None` if none were executed.
    pub pass_rate_percent: Option<f64>,
    pub open_critical: usize,
    pub open_major: usize,
    pub open_minor: usize,
    pub open_improvement: usize,
    pub gate: ReleaseStatus,
    /// Number of run warnings. Informational: never part of the pass rate.
    pub warnings: usize,
    /// Checks that carry motion or rendering evidence (LoAF, CLS, animation, compositor ...).
    /// Informational: they are counted in the pass rate like any other check, never extra.
    pub motion_checks: usize,
    pub motion_failed: usize,
}

/// Difference between the newest and the oldest run of the window (`newest - oldest`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendDelta {
    pub oldest_run_id: String,
    pub newest_run_id: String,
    pub pass_rate_delta: Option<f64>,
    pub failed_delta: i64,
    pub not_checked_delta: i64,
    pub open_critical_delta: i64,
    pub open_major_delta: i64,
    pub open_minor_delta: i64,
    pub open_improvement_delta: i64,
    pub warnings_delta: i64,
    pub motion_failed_delta: i64,
    pub gate_from: ReleaseStatus,
    pub gate_to: ReleaseStatus,
    /// Metrics that got worse.
    pub regressions: Vec<TrendMetric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendReport {
    /// Runs in chronological order (oldest first).
    pub runs: Vec<TrendEntry>,
    /// `None` when fewer than two runs are in the window.
    pub delta: Option<TrendDelta>,
}

fn gate_rank(status: ReleaseStatus) -> u8 {
    match status {
        ReleaseStatus::Ready => 0,
        ReleaseStatus::Incomplete => 1,
        ReleaseStatus::Blocked => 2,
    }
}

fn is_motion_rendering_check(check: &aqk_core::models::CheckResult) -> bool {
    const TOKENS: [&str; 7] = [
        "motion",
        "rendering",
        "loaf",
        "cls",
        "animation",
        "compositor",
        "jank",
    ];
    [&check.id, &check.category, &check.title]
        .iter()
        .flat_map(|s| s.split(|c: char| !c.is_ascii_alphanumeric()))
        .any(|t| TOKENS.iter().any(|k| t.eq_ignore_ascii_case(k)))
}

fn trend_entry(run: &RunRecord, gate: &WorkflowReleaseGate, lang: Lang) -> TrendEntry {
    let summary = summarize_run_lang(run, gate, false, lang);
    let open = |sev: Severity| {
        run.findings
            .iter()
            .filter(|f| f.status.is_open() && f.severity == sev)
            .count()
    };
    let motion: Vec<_> = run
        .checks
        .iter()
        .filter(|c| is_motion_rendering_check(c))
        .collect();
    TrendEntry {
        run_id: run.run_id.clone(),
        timestamp: run
            .started_at
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        mode: run.mode.to_string(),
        workflow: run.workflow.clone(),
        scenario: run.scenario.clone(),
        passed: summary.total_passed,
        failed: summary.total_failed,
        not_checked: summary.total_not_checked,
        na: summary.total_na,
        pass_rate_percent: summary.overall_pass_rate_percent,
        open_critical: open(Severity::Critical),
        open_major: open(Severity::Major),
        open_minor: open(Severity::Minor),
        open_improvement: open(Severity::Improvement),
        gate: summary.release.status,
        warnings: run.warnings.len(),
        motion_checks: motion.len(),
        motion_failed: motion
            .iter()
            .filter(|c| c.outcome == CheckOutcome::Failed)
            .count(),
    }
}

/// Builds the trend over `runs` (each with the release gate of its workflow). The runs are
/// ordered chronologically here; the caller decides which runs are in the window. With fewer
/// than two runs there is no delta.
pub fn build_trend(runs: &[(RunRecord, WorkflowReleaseGate)], lang: Lang) -> TrendReport {
    let mut entries: Vec<TrendEntry> = runs
        .iter()
        .map(|(run, gate)| trend_entry(run, gate, lang))
        .collect();
    entries.sort_by(|a, b| {
        a.timestamp
            .cmp(&b.timestamp)
            .then_with(|| a.run_id.cmp(&b.run_id))
    });
    let delta = match (entries.first(), entries.last()) {
        (Some(old), Some(new)) if entries.len() >= 2 => Some(trend_delta(old, new)),
        _ => None,
    };
    TrendReport {
        runs: entries,
        delta,
    }
}

fn trend_delta(old: &TrendEntry, new: &TrendEntry) -> TrendDelta {
    let d = |n: usize, o: usize| n as i64 - o as i64;
    let pass_rate_delta = match (old.pass_rate_percent, new.pass_rate_percent) {
        (Some(o), Some(n)) => Some(((n - o) * 10.0).round() / 10.0),
        _ => None,
    };
    let mut delta = TrendDelta {
        oldest_run_id: old.run_id.clone(),
        newest_run_id: new.run_id.clone(),
        pass_rate_delta,
        failed_delta: d(new.failed, old.failed),
        not_checked_delta: d(new.not_checked, old.not_checked),
        open_critical_delta: d(new.open_critical, old.open_critical),
        open_major_delta: d(new.open_major, old.open_major),
        open_minor_delta: d(new.open_minor, old.open_minor),
        open_improvement_delta: d(new.open_improvement, old.open_improvement),
        warnings_delta: d(new.warnings, old.warnings),
        motion_failed_delta: d(new.motion_failed, old.motion_failed),
        gate_from: old.gate,
        gate_to: new.gate,
        regressions: Vec::new(),
    };
    let mut reg = Vec::new();
    if delta.pass_rate_delta.is_some_and(|p| p < 0.0) {
        reg.push(TrendMetric::PassRate);
    }
    for (metric, value) in [
        (TrendMetric::Failed, delta.failed_delta),
        (TrendMetric::NotChecked, delta.not_checked_delta),
        (TrendMetric::OpenCritical, delta.open_critical_delta),
        (TrendMetric::OpenMajor, delta.open_major_delta),
        (TrendMetric::OpenMinor, delta.open_minor_delta),
        (TrendMetric::OpenImprovement, delta.open_improvement_delta),
        (TrendMetric::Warnings, delta.warnings_delta),
        (TrendMetric::MotionFailed, delta.motion_failed_delta),
    ] {
        if value > 0 {
            reg.push(metric);
        }
    }
    if gate_rank(new.gate) > gate_rank(old.gate) {
        reg.push(TrendMetric::Gate);
    }
    delta.regressions = reg;
    delta
}

fn trend_rate(entry: &TrendEntry, lang: Lang) -> String {
    entry
        .pass_rate_percent
        .map(|p| format!("{p:.1}%"))
        .unwrap_or_else(|| lang.rate_na().to_string())
}

fn signed(v: i64) -> String {
    format!("{v:+}")
}

/// Rows of the delta table: label, oldest, newest, change, regression flag.
fn trend_delta_rows(
    old: &TrendEntry,
    new: &TrendEntry,
    delta: &TrendDelta,
    lang: Lang,
) -> Vec<(String, String, String, String, bool)> {
    let reg = |m: TrendMetric| delta.regressions.contains(&m);
    let num = |m: TrendMetric, o: usize, n: usize, d: i64| {
        (
            lang.trend_metric(m).to_string(),
            o.to_string(),
            n.to_string(),
            signed(d),
            reg(m),
        )
    };
    vec![
        (
            lang.trend_metric(TrendMetric::PassRate).to_string(),
            trend_rate(old, lang),
            trend_rate(new, lang),
            delta
                .pass_rate_delta
                .map(|p| format!("{p:+.1}"))
                .unwrap_or_else(|| lang.rate_na().to_string()),
            reg(TrendMetric::PassRate),
        ),
        num(
            TrendMetric::Failed,
            old.failed,
            new.failed,
            delta.failed_delta,
        ),
        num(
            TrendMetric::NotChecked,
            old.not_checked,
            new.not_checked,
            delta.not_checked_delta,
        ),
        num(
            TrendMetric::OpenCritical,
            old.open_critical,
            new.open_critical,
            delta.open_critical_delta,
        ),
        num(
            TrendMetric::OpenMajor,
            old.open_major,
            new.open_major,
            delta.open_major_delta,
        ),
        num(
            TrendMetric::OpenMinor,
            old.open_minor,
            new.open_minor,
            delta.open_minor_delta,
        ),
        num(
            TrendMetric::OpenImprovement,
            old.open_improvement,
            new.open_improvement,
            delta.open_improvement_delta,
        ),
        num(
            TrendMetric::Warnings,
            old.warnings,
            new.warnings,
            delta.warnings_delta,
        ),
        num(
            TrendMetric::MotionFailed,
            old.motion_failed,
            new.motion_failed,
            delta.motion_failed_delta,
        ),
        (
            lang.trend_metric(TrendMetric::Gate).to_string(),
            lang.release_status_name(delta.gate_from).to_string(),
            lang.release_status_name(delta.gate_to).to_string(),
            String::new(),
            reg(TrendMetric::Gate),
        ),
    ]
}

fn trend_message(trend: &TrendReport, lang: Lang) -> Option<&'static str> {
    match trend.runs.len() {
        0 => Some(lang.trend_no_runs()),
        1 => Some(lang.trend_one_run()),
        _ => None,
    }
}

pub fn render_trend_markdown(trend: &TrendReport, lang: Lang) -> String {
    let mut md = format!("# {}\n\n", lang.trend_title());
    if let Some(msg) = trend_message(trend, lang) {
        md.push_str(&format!("> {msg}\n\n"));
    }
    if trend.runs.is_empty() {
        return md;
    }
    md.push_str(&format!(
        "{}\n\n## {}\n\n",
        lang.trend_window(trend.runs.len()),
        lang.trend_timeline()
    ));
    md.push_str(&format!(
        "| {} | {} | {} | {} | {} | {} | {} | P0 | P1 | P2 | P3 | {} |\n",
        lang.run_id(),
        lang.timestamp(),
        lang.mode(),
        lang.pass_rate_executed_only(),
        lang.failed(),
        lang.not_checked(),
        lang.open_findings(),
        lang.gate(),
    ));
    md.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for e in &trend.runs {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            e.run_id,
            e.timestamp,
            e.mode,
            trend_rate(e, lang),
            e.failed,
            e.not_checked,
            e.open_critical + e.open_major + e.open_minor + e.open_improvement,
            e.open_critical,
            e.open_major,
            e.open_minor,
            e.open_improvement,
            lang.release_status_name(e.gate),
        ));
    }
    md.push('\n');

    if let Some(delta) = &trend.delta {
        let (old, new) = (&trend.runs[0], &trend.runs[trend.runs.len() - 1]);
        md.push_str(&format!(
            "## {}\n\n{}\n\n",
            lang.trend_delta(),
            lang.trend_from_to(&old.run_id, &new.run_id)
        ));
        md.push_str(&format!(
            "| {} | {} | {} | {} |  |\n|---|---|---|---|---|\n",
            lang.metric(),
            lang.oldest(),
            lang.newest(),
            lang.change()
        ));
        for (label, o, n, d, regressed) in trend_delta_rows(old, new, delta, lang) {
            let flag = if regressed {
                format!("**{}**", lang.trend_regression_flag())
            } else {
                String::new()
            };
            md.push_str(&format!("| {label} | {o} | {n} | {d} | {flag} |\n"));
        }
        md.push_str(&format!("\n### {}\n\n", lang.trend_regressions()));
        if delta.regressions.is_empty() {
            md.push_str(&format!("{}\n\n", lang.trend_no_regressions()));
        } else {
            for m in &delta.regressions {
                md.push_str(&format!("- **{}**\n", lang.trend_metric(*m)));
            }
            md.push('\n');
        }
    }

    md.push_str(&format!(
        "## {}\n\n{}\n\n| {} | {} | {} | {} |\n|---|---|---|---|\n",
        lang.trend_evidence(),
        lang.trend_evidence_note(),
        lang.run_id(),
        lang.run_warnings_count(),
        lang.motion_checks(),
        lang.motion_failed()
    ));
    for e in &trend.runs {
        md.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            e.run_id, e.warnings, e.motion_checks, e.motion_failed
        ));
    }
    md
}

pub fn render_trend_html(trend: &TrendReport, lang: Lang) -> String {
    let mut body = String::new();
    if let Some(msg) = trend_message(trend, lang) {
        body.push_str(&format!("<p><strong>{}</strong></p>\n", escape_html(msg)));
    }
    if !trend.runs.is_empty() {
        body.push_str(&format!(
            "<p>{}</p>\n<h2>{}</h2>\n<table>\n<thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>P0</th><th>P1</th><th>P2</th><th>P3</th><th>{}</th></tr></thead>\n<tbody>\n",
            escape_html(&lang.trend_window(trend.runs.len())),
            lang.trend_timeline(),
            lang.run_id(),
            lang.timestamp(),
            lang.mode(),
            lang.pass_rate_executed_only(),
            lang.failed(),
            lang.not_checked(),
            lang.gate(),
        ));
        for e in &trend.runs {
            body.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                escape_html(&e.run_id),
                escape_html(&e.timestamp),
                escape_html(&e.mode),
                trend_rate(e, lang),
                e.failed,
                e.not_checked,
                e.open_critical,
                e.open_major,
                e.open_minor,
                e.open_improvement,
                lang.release_status_name(e.gate),
            ));
        }
        body.push_str("</tbody></table>\n");
    }
    if let Some(delta) = &trend.delta {
        let (old, new) = (&trend.runs[0], &trend.runs[trend.runs.len() - 1]);
        body.push_str(&format!(
            "<h2>{}</h2>\n<p><code>{}</code> &rarr; <code>{}</code></p>\n<table>\n<thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th></th></tr></thead>\n<tbody>\n",
            lang.trend_delta(),
            escape_html(&old.run_id),
            escape_html(&new.run_id),
            lang.metric(),
            lang.oldest(),
            lang.newest(),
            lang.change(),
        ));
        for (label, o, n, d, regressed) in trend_delta_rows(old, new, delta, lang) {
            let (class, flag) = if regressed {
                (" class=\"regression\"", lang.trend_regression_flag())
            } else {
                ("", "")
            };
            body.push_str(&format!(
                "<tr{class}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{flag}</td></tr>\n",
                escape_html(&label),
                escape_html(&o),
                escape_html(&n),
                escape_html(&d),
            ));
        }
        body.push_str("</tbody></table>\n");
        if delta.regressions.is_empty() {
            body.push_str(&format!("<p>{}</p>\n", lang.trend_no_regressions()));
        } else {
            body.push_str(&format!("<h3>{}</h3>\n<ul>", lang.trend_regressions()));
            for m in &delta.regressions {
                body.push_str(&format!("<li>{}</li>", lang.trend_metric(*m)));
            }
            body.push_str("</ul>\n");
        }
    }
    if !trend.runs.is_empty() {
        body.push_str(&format!(
            "<h2>{}</h2>\n<p>{}</p>\n<table>\n<thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead>\n<tbody>\n",
            lang.trend_evidence(),
            lang.trend_evidence_note(),
            lang.run_id(),
            lang.run_warnings_count(),
            lang.motion_checks(),
            lang.motion_failed()
        ));
        for e in &trend.runs {
            body.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                escape_html(&e.run_id),
                e.warnings,
                e.motion_checks,
                e.motion_failed
            ));
        }
        body.push_str("</tbody></table>\n");
    }
    format!(
        r#"<!doctype html>
<html lang="{lang_code}">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style>
  body {{ font-family: system-ui, -apple-system, sans-serif; max-width: 1100px; margin: 2rem auto; padding: 0 1rem; color: #111827; line-height: 1.5; }}
  table {{ width: 100%; border-collapse: collapse; margin: 1.5rem 0; }}
  th, td {{ border-bottom: 1px solid #e5e7eb; padding: 0.6rem; text-align: left; }}
  tr.regression td {{ background: #fef2f2; color: #991b1b; font-weight: 600; }}
</style>
</head>
<body>
  <h1>{title}</h1>
{body}</body>
</html>
"#,
        lang_code = lang.code(),
        title = lang.trend_title(),
        body = body,
    )
}

/// JSON field names stay English; a `language` field names the report language.
pub fn render_trend_json(trend: &TrendReport, lang: Lang) -> Result<String> {
    let mut value = serde_json::to_value(trend)?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("language".to_string(), lang.code().into());
        obj.insert("run_count".to_string(), trend.runs.len().into());
        if let Some(msg) = trend_message(trend, lang) {
            obj.insert("message".to_string(), msg.into());
        }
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
    let steps = if finding.steps.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = finding
            .steps
            .iter()
            .enumerate()
            .map(|(n, s)| format!("{}. {s}", n + 1))
            .collect();
        format!("### Steps to reproduce\n{}\n\n", list.join("\n"))
    };
    let body = format!(
        "**Finding ID:** `{}`\n**Severity:** {}\n**Category:** `{}`\n**Reproducible:** {}\n\n{steps}### Expected\n{}\n\n### Observed\n{}\n\n### Recommendation\n{}\n",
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
