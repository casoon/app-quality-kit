use crate::i18n::Lang;
use crate::summary::{RunComparison, not_checked_by_reason, summarize_run_lang};
use aqk_core::models::{FindingStatus, RunRecord, WorkflowReleaseGate};

/// Renders a compact Markdown summary designed for GitHub Pull Request comments.
///
/// Includes the release gate verdict, executed-only pass rate, delta against
/// `comparison` (when available), blocking findings, and `not_checked` reasons.
pub fn render_pr_comment(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    comparison: Option<&RunComparison>,
    lang: Lang,
) -> String {
    let summary = summarize_run_lang(run, gate, require_all_checked, lang);
    let badge = match summary.release.status {
        crate::gate::ReleaseStatus::Ready => "READY",
        crate::gate::ReleaseStatus::Blocked => "BLOCKED",
        crate::gate::ReleaseStatus::Incomplete => "INCOMPLETE",
    };

    let rate = summary
        .overall_pass_rate_percent
        .map(|p| format!("{p:.1}%"))
        .unwrap_or_else(|| lang.rate_na().to_string());

    let delta_str = comparison
        .and_then(|c| c.pass_rate_delta)
        .map(|d| format!(" ({d:+.1}%)"))
        .unwrap_or_default();

    let mut md = format!(
        "### AQK {badge} — `{}`\n\n{}\n\n",
        summary.run_id, summary.release.reason
    );

    md.push_str("| Metric | Value |\n| --- | --- |\n");
    md.push_str(&format!("| Pass rate (executed) | {rate}{delta_str} |\n"));
    md.push_str(&format!(
        "| Checks | {} passed · {} failed · {} not checked · {} N/A |\n",
        summary.total_passed, summary.total_failed, summary.total_not_checked, summary.total_na
    ));
    md.push_str(&format!(
        "| Open findings | {} P0 · {} P1 · {} P2 · {} P3 |\n",
        summary.release.open_critical,
        summary.release.open_major,
        summary.release.open_minor,
        summary.release.open_improvement
    ));

    if let Some(cmp) = comparison {
        md.push_str(&format!(
            "| Compared to | `{}` (new: {}, resolved: {}, newly failing: {}, newly passing: {}) |\n",
            cmp.previous_run_id,
            cmp.new_findings.len(),
            cmp.resolved_findings.len(),
            cmp.newly_failing_checks.len(),
            cmp.newly_passing_checks.len()
        ));
    }

    let today = chrono::Utc::now().date_naive();
    let active_findings: Vec<_> = run
        .findings
        .iter()
        .filter(|f| f.status != FindingStatus::RetestedPass && f.active_acceptance(today).is_none())
        .collect();

    if !active_findings.is_empty() {
        md.push_str("\n#### Active Findings\n\n");
        for f in active_findings.iter().take(15) {
            md.push_str(&format!(
                "- **{}** `{}` — {} (`{}`)\n",
                f.severity.priority_code(),
                f.id,
                f.title,
                f.category
            ));
        }
        if active_findings.len() > 15 {
            md.push_str(&format!("- … and {} more\n", active_findings.len() - 15));
        }
    }

    let groups = not_checked_by_reason(run);
    if !groups.is_empty() {
        md.push_str("\n#### Not Checked\n\n");
        for (reason, ids) in &groups {
            md.push_str(&format!(
                "- **{}** ({}): {}\n",
                lang.not_checked_reason(*reason),
                ids.len(),
                ids.join(", ")
            ));
        }
    }

    if !run.warnings.is_empty() {
        md.push_str("\n#### Warnings\n\n");
        for w in &run.warnings {
            md.push_str(&format!("- {w}\n"));
        }
    }

    md
}
