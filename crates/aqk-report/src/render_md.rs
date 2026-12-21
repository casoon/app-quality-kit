use crate::i18n::Lang;
use crate::summary::{not_checked_by_reason, resolution_counts, summarize_run_lang};
use aqk_core::models::{RunRecord, WorkflowReleaseGate};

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
