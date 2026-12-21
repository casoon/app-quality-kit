use crate::i18n::Lang;
use aqk_core::models::{CheckOutcome, FindingStatus, RunRecord, Severity, WorkflowReleaseGate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
