use crate::gate::ReleaseStatus;
use crate::i18n::Lang;
use crate::render_html::escape_html;
use crate::summary::summarize_run_lang;
use anyhow::Result;
use aqk_core::models::{CheckOutcome, RunRecord, Severity, WorkflowReleaseGate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
    /// Checks that failed after they had passed on the same commit, as
    /// `<scenario or workflow>/<check id>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaky_checks: Vec<String>,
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
    let flaky_checks = detect_flaky_checks(runs);
    TrendReport {
        runs: entries,
        delta,
        flaky_checks,
    }
}

/// Returns the checks that failed after they had passed on the same commit, sorted, as
/// `<scenario or workflow>/<check id>`. A check that only went from `failed` to `passed` was
/// fixed, and one that fails on a later commit regressed; neither is flaky. Runs are compared
/// within the same workflow, scenario and skill: `step-01` is another check in every scenario.
fn detect_flaky_checks(runs: &[(RunRecord, WorkflowReleaseGate)]) -> Vec<String> {
    let mut ordered: Vec<&RunRecord> = runs.iter().map(|(run, _)| run).collect();
    ordered.sort_by_key(|run| run.started_at);
    let mut passed = BTreeSet::new();
    let mut flaky = BTreeSet::new();
    for run in ordered {
        for c in &run.checks {
            let key = (
                &run.workflow,
                &run.scenario,
                &run.skill,
                &run.git_commit,
                &c.id,
            );
            match c.outcome {
                CheckOutcome::Passed => {
                    passed.insert(key);
                }
                CheckOutcome::Failed if passed.contains(&key) => {
                    flaky.insert(match run.scenario.as_ref().or(run.workflow.as_ref()) {
                        Some(series) => format!("{series}/{}", c.id),
                        None => c.id.clone(),
                    });
                }
                _ => {}
            }
        }
    }
    flaky.into_iter().collect()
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
    if !trend.flaky_checks.is_empty() {
        md.push_str("\n## Flaky Checks\n\n");
        md.push_str(&format!(
            "Checks that flipped between `passed` and `failed` in this window: {}\n",
            trend
                .flaky_checks
                .iter()
                .map(|id| format!("`{id}`"))
                .collect::<Vec<_>>()
                .join(", ")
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
    if !trend.flaky_checks.is_empty() {
        body.push_str("<h2>Flaky Checks</h2>\n<p>");
        body.push_str(
            &trend
                .flaky_checks
                .iter()
                .map(|id| format!("<code>{}</code>", escape_html(id)))
                .collect::<Vec<_>>()
                .join(", "),
        );
        body.push_str("</p>\n");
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
