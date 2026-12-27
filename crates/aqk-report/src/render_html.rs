use crate::gate::ReleaseStatus;
use crate::i18n::Lang;
use crate::summary::{not_checked_by_reason, resolution_counts, summarize_run_lang};
use aqk_core::models::{FindingStatus, RunRecord, WorkflowReleaseGate};
use std::path::Path;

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
        let class = if f.status == FindingStatus::RetestedPass {
            "finding resolved"
        } else {
            "finding"
        };
        finding_cards.push_str(&format!(
            "<div class=\"{class}\"><h3>{} <span class=\"badge\">{}</span> {}</h3>",
            escape_html(&f.id),
            escape_html(lang.severity(f.severity)),
            escape_html(&f.title)
        ));
        let mut line = |label: &str, text: &str| {
            finding_cards.push_str(&format!(
                "<p><strong>{label}:</strong> {}</p>",
                escape_html(text)
            ));
        };
        line(lang.category(), &f.category);
        line(lang.status(), &lang.finding_status(f.status));
        line(lang.expected(), &f.expected);
        line(lang.observed(), &f.observed);
        line(lang.reproducible(), lang.yes_no(f.reproducible));
        if let Some(rec) = &f.recommendation {
            line(lang.recommendation(), rec);
        }
        if let Some(a) = &f.acceptance {
            let accepted = lang.accepted_by_until(&a.accepted_by, a.expires);
            line(lang.accepted_risk(), &format!("{} ({accepted})", a.reason));
        }
        if !f.steps.is_empty() {
            finding_cards.push_str(&format!(
                "<p><strong>{}:</strong></p><ol>",
                lang.steps_to_reproduce()
            ));
            for step in &f.steps {
                finding_cards.push_str(&format!("<li>{}</li>", escape_html(step)));
            }
            finding_cards.push_str("</ol>");
        }
        if !f.evidence.is_empty() {
            finding_cards.push_str(&format!(
                "<p><strong>{}:</strong> {}</p>",
                lang.evidence(),
                escape_html(&f.evidence.join(", "))
            ));
        }
        finding_cards.push_str("</div>");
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

    let mut visual_gallery = String::new();
    let visual_checks: Vec<_> = run
        .checks
        .iter()
        .filter(|c| {
            c.evidence.iter().any(|e| {
                let lower = e.to_ascii_lowercase();
                (lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".webp"))
                    && lower.contains("visual")
            })
        })
        .collect();
    if !visual_checks.is_empty() {
        visual_gallery.push_str(&format!(
            "<h2>{}</h2>\n  <div class=\"gallery\">",
            lang.visual_evidence()
        ));
        for c in visual_checks {
            let images: Vec<_> = c
                .evidence
                .iter()
                .filter(|e| {
                    let lower = e.to_ascii_lowercase();
                    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".webp")
                })
                .collect();
            visual_gallery.push_str(&format!(
                "<figure class=\"gallery-item\"><figcaption><strong>{}</strong> — {}</figcaption><div class=\"gallery-row\">",
                escape_html(&c.id),
                escape_html(&c.title)
            ));
            for img in images {
                let src = escape_html(&evidence_href(img, &run.run_id));
                visual_gallery.push_str(&format!(
                    "<a href=\"{src}\"><img src=\"{src}\" alt=\"{}\" loading=\"lazy\"></a>",
                    escape_html(img)
                ));
            }
            visual_gallery.push_str("</div></figure>");
        }
        visual_gallery.push_str("</div>");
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
  .finding.resolved {{ border-left-color: #16a34a; background: #f0fdf4; }}
  .badge {{ font-size: 0.8rem; background: #1f2937; color: #fff; padding: 0.15rem 0.5rem; border-radius: 4px; }}
  .gallery {{ display: grid; gap: 1rem; margin: 1.5rem 0; }}
  .gallery-item {{ border: 1px solid #e5e7eb; border-radius: 8px; padding: 0.75rem; margin: 0; background: #f9fafb; }}
  .gallery-row {{ display: flex; flex-wrap: wrap; gap: 0.75rem; margin-top: 0.5rem; }}
  .gallery-row img {{ max-width: 280px; border: 1px solid #d1d5db; border-radius: 4px; }}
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
  {visual_gallery}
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
        visual_gallery = visual_gallery,
        finding_cards = finding_cards,
    )
}

/// Link from `.aqk/runs/<run-id>/report.html` to an evidence path, which is relative to the
/// project root.
fn evidence_href(evidence: &str, run_id: &str) -> String {
    if evidence.contains("://") || Path::new(evidence).is_absolute() {
        return evidence.to_string();
    }
    match evidence.strip_prefix(&format!(".aqk/runs/{run_id}/")) {
        Some(in_run_dir) => in_run_dir.to_string(),
        None => format!("../../../{evidence}"),
    }
}

pub(crate) fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
