use crate::gate::{ReleaseEvaluation, evaluate_release_lang};
use crate::i18n::Lang;
use aqk_core::models::{
    CheckOutcome, Finding, NotCheckedReason, Resolution, RunRecord, WorkflowReleaseGate,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
    /// IDs in the current run.
    pub new_findings: Vec<String>,
    /// IDs in the previous run.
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

/// IDs of the open findings of `run` that are not among the open findings of `other`. Findings
/// are matched by [`Finding::fingerprint`]: every run numbers its findings from `AQK-0001`.
fn open_only_in(run: &RunRecord, other: &RunRecord) -> Vec<String> {
    let known: BTreeSet<String> = other
        .findings
        .iter()
        .filter(|f| f.status.is_open())
        .map(Finding::fingerprint)
        .collect();
    run.findings
        .iter()
        .filter(|f| f.status.is_open() && !known.contains(&f.fingerprint()))
        .map(|f| f.id.clone())
        .collect()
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
        new_findings: open_only_in(current, previous),
        resolved_findings: open_only_in(previous, current),
        newly_failing_checks,
        newly_passing_checks,
    }
}
