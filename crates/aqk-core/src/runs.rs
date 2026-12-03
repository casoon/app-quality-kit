//! Creating and editing runs from the command line: skeletons from a workflow,
//! check outcomes, findings and retest runs.

use crate::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, RunRecord, Scenario,
    Severity, StepRecord, Workflow, WorkflowReleaseGate,
};
use crate::project::{AQK_DIR, current_platform, git_commit_short, load_project, load_workflow};
use crate::redact::redact;
use crate::schema::{SchemaKind, validate_value};
use crate::skills::{parse_checklist, resolve_skill};
use anyhow::{Context, Result, bail};
use chrono::Utc;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Finding/check category for a skill. Checks take their category from the
/// checklist (that is, the skill) they come from, never from free text.
pub fn skill_category(skill_name: &str) -> &'static str {
    if skill_name.contains("usability") || skill_name.contains("first-time") {
        "usability"
    } else if skill_name.contains("visual") {
        "visual"
    } else if skill_name.contains("accessibility") {
        "accessibility"
    } else if skill_name.contains("keyboard") {
        "keyboard"
    } else if skill_name.contains("data-integrity") {
        "data_integrity"
    } else if skill_name.contains("error-handling") {
        "error_handling"
    } else if skill_name.contains("performance") {
        "performance"
    } else if skill_name.contains("cross-platform") {
        "cross_platform"
    } else {
        "functional"
    }
}

pub fn new_run_id() -> String {
    format!(
        "run-{}-{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        &Uuid::new_v4().to_string()[..6]
    )
}

/// Builds a run for a workflow: one `not_checked` check per checklist item of
/// every skill step. A check id that appears in several checklists is kept once.
pub fn build_workflow_run(
    kit_root: &Path,
    project_root: &Path,
    workflow: &Workflow,
    mode: Option<ExecutionMode>,
) -> Result<RunRecord> {
    let mut checks: Vec<CheckResult> = Vec::new();
    for step in workflow.steps.iter().filter(|s| s.kind == "skill") {
        let skill = resolve_skill(kit_root, &step.target)?;
        let category = skill_category(&skill.name);
        for item in parse_checklist(&skill.path.join("CHECKLIST.md"))? {
            if checks.iter().any(|c| c.id == item.id) {
                continue;
            }
            checks.push(CheckResult {
                id: item.id,
                category: category.to_string(),
                title: item.title,
                outcome: CheckOutcome::NotChecked,
                note: None,
                evidence: Vec::new(),
                step: None,
            });
        }
    }
    let project = load_project(project_root)
        .map(|p| p.project.name)
        .unwrap_or_else(|_| "unknown-project".to_string());
    Ok(RunRecord {
        run_id: new_run_id(),
        project,
        started_at: Utc::now(),
        finished_at: None,
        mode: mode.unwrap_or(workflow.default_mode),
        workflow: Some(workflow.id.clone()),
        retest_of: None,
        skill: None,
        scenario: None,
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(project_root),
        tool_versions: Default::default(),
        checks,
        findings: Vec::new(),
    })
}

fn run_file(project_root: &Path, run_id: &str) -> Result<PathBuf> {
    if run_id.is_empty() || run_id.contains(['/', '\\']) || run_id == "." || run_id == ".." {
        bail!("Invalid run id '{run_id}'.");
    }
    Ok(project_root
        .join(AQK_DIR)
        .join("runs")
        .join(run_id)
        .join("run.json"))
}

/// Loads one run by id and validates it against `run.schema.json`.
pub fn load_run(project_root: &Path, run_id: &str) -> Result<(PathBuf, RunRecord)> {
    let path = run_file(project_root, run_id)?;
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("Run '{run_id}' not found at {}.", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&raw)
        .with_context(|| format!("{} is not valid JSON.", path.display()))?;
    validate_value(SchemaKind::Run, &value)?;
    let run = serde_json::from_value(value)
        .with_context(|| format!("{} does not match the run model.", path.display()))?;
    Ok((path, run))
}

pub fn set_check(
    run: &mut RunRecord,
    check_id: &str,
    outcome: CheckOutcome,
    note: Option<String>,
    evidence: Option<String>,
) -> Result<()> {
    let check = run
        .checks
        .iter_mut()
        .find(|c| c.id == check_id)
        .with_context(|| format!("Check '{check_id}' not found in run '{}'.", run.run_id))?;
    check.outcome = outcome;
    if let Some(note) = note {
        check.note = Some(redact(&note).into_owned());
    }
    if let Some(evidence) = evidence
        && !check.evidence.contains(&evidence)
    {
        check.evidence.push(evidence);
    }
    Ok(())
}

/// Records the action a check performed (`aqk run check --action ...`). A check id that does not
/// exist yet is appended as a step check, so an agent can log the steps it verified.
/// Typed values are refused: they belong into a fixture (`fixture`), never into the run.
pub fn set_step_check(
    run: &mut RunRecord,
    check_id: &str,
    outcome: CheckOutcome,
    note: Option<String>,
    evidence: Option<String>,
    step: StepRecord,
) -> Result<()> {
    if crate::extract::is_typed_action(&step.action) && step.value.is_some() {
        bail!(
            "'{}' types a value: pass --fixture <name> instead of --value; typed values are never stored in a run.",
            step.action
        );
    }
    if !run.checks.iter().any(|c| c.id == check_id) {
        let described = step
            .target
            .as_ref()
            .map(|t| match t {
                serde_json::Value::String(s) => format!(" {s}"),
                other => format!(" {other}"),
            })
            .unwrap_or_default();
        run.checks.push(CheckResult {
            id: check_id.to_string(),
            category: "functional".to_string(),
            title: format!("Step: {}{described}", step.action),
            outcome: CheckOutcome::NotChecked,
            note: None,
            evidence: Vec::new(),
            step: None,
        });
    }
    set_check(run, check_id, outcome, note, evidence)?;
    if let Some(c) = run.checks.iter_mut().find(|c| c.id == check_id) {
        c.step = Some(step);
    }
    Ok(())
}

/// Sets the status of one finding, e.g. `retested_pass` after a successful retest.
pub fn set_finding_status(
    run: &mut RunRecord,
    finding_id: &str,
    status: FindingStatus,
    evidence: Option<String>,
) -> Result<()> {
    let finding = run
        .findings
        .iter_mut()
        .find(|f| f.id == finding_id)
        .with_context(|| format!("Finding '{finding_id}' not found in run '{}'.", run.run_id))?;
    finding.status = status;
    if let Some(evidence) = evidence
        && !finding.evidence.contains(&evidence)
    {
        finding.evidence.push(evidence);
    }
    Ok(())
}

pub fn next_finding_id(run: &RunRecord) -> String {
    let max = run
        .findings
        .iter()
        .filter_map(|f| f.id.strip_prefix("AQK-")?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("AQK-{:04}", max + 1)
}

pub struct NewFinding {
    pub severity: Severity,
    pub title: String,
    pub expected: String,
    pub observed: String,
    pub skill: Option<String>,
    pub check: Option<String>,
    pub evidence: Option<String>,
    pub recommendation: Option<String>,
}

/// Appends an open finding and returns its id. The category comes from the
/// referenced check, else from the skill, else `functional`.
pub fn add_finding(
    kit_root: Option<&Path>,
    run: &mut RunRecord,
    new: NewFinding,
) -> Result<String> {
    let check_category = match &new.check {
        Some(id) => Some(
            run.checks
                .iter()
                .find(|c| &c.id == id)
                .with_context(|| format!("Check '{id}' not found in run '{}'.", run.run_id))?
                .category
                .clone(),
        ),
        None => None,
    };
    let skill = match (&new.skill, kit_root) {
        (Some(q), Some(kr)) => Some(resolve_skill(kr, q)?.name),
        (Some(q), None) => Some(q.clone()),
        (None, _) => None,
    };
    let category = check_category.unwrap_or_else(|| {
        skill
            .as_deref()
            .map_or("functional", skill_category)
            .to_string()
    });
    let id = next_finding_id(run);
    run.findings.push(Finding {
        id: id.clone(),
        category,
        severity: new.severity,
        status: FindingStatus::Open,
        title: redact(&new.title).into_owned(),
        scenario: None,
        skill,
        check: new.check,
        step: None,
        platform: Some(current_platform().to_string()),
        source: Some(run.mode),
        expected: redact(&new.expected).into_owned(),
        observed: redact(&new.observed).into_owned(),
        reproducible: true,
        evidence: new.evidence.into_iter().collect(),
        recommendation: new.recommendation.map(|r| redact(&r).into_owned()),
        github_issue: None,
        created_at: Some(Utc::now()),
    });
    Ok(id)
}

/// Builds a `regression` run from a source run: failed checks (reset to
/// `not_checked`) and open findings are copied, the source run is referenced.
pub fn build_retest_run(source: &RunRecord) -> Result<RunRecord> {
    let findings: Vec<Finding> = source
        .findings
        .iter()
        .filter(|f| f.status.is_open())
        .cloned()
        .collect();
    let checks: Vec<CheckResult> = source
        .checks
        .iter()
        .filter(|c| c.outcome == CheckOutcome::Failed)
        .map(|c| CheckResult {
            outcome: CheckOutcome::NotChecked,
            note: Some(format!("Retest of {} in {}", c.id, source.run_id)),
            evidence: Vec::new(),
            ..c.clone()
        })
        .collect();
    if checks.is_empty() && findings.is_empty() {
        bail!(
            "Run '{}' has no failed checks or open findings to retest.",
            source.run_id
        );
    }
    Ok(RunRecord {
        run_id: new_run_id(),
        project: source.project.clone(),
        started_at: Utc::now(),
        finished_at: None,
        mode: source.mode,
        workflow: Some("regression".to_string()),
        retest_of: Some(source.run_id.clone()),
        skill: None,
        scenario: None,
        platform: source.platform.clone(),
        git_commit: None,
        tool_versions: Default::default(),
        checks,
        findings,
    })
}

/// The blocking rule of the run's workflow. Falls back to the default rule when
/// the run has no workflow, the workflow cannot be found, or it defines no gate.
pub fn release_gate_for(
    kit_root: Option<&Path>,
    project_root: &Path,
    run: &RunRecord,
) -> WorkflowReleaseGate {
    let (Some(kit_root), Some(workflow)) = (kit_root, run.workflow.as_deref()) else {
        return WorkflowReleaseGate::default();
    };
    load_workflow(kit_root, project_root, workflow)
        .ok()
        .and_then(|wf| wf.release_gate)
        .unwrap_or_default()
}

/// One check of a workflow run set from an automated run by [`import_automated`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedCheck {
    pub check: String,
    pub outcome: CheckOutcome,
    pub from: Vec<String>,
}

/// Transfers the results of an automated scenario run into a workflow run. Scenario
/// assertions name the checklist items they cover (`checks: [a11y-05]`); their adapter
/// result (`assert-<id>`) sets those checks. Only `passed` and `failed` are transferred,
/// and a failed assertion wins over a passed one for the same check.
pub fn import_automated(
    target: &mut RunRecord,
    source: &RunRecord,
    scenario: &Scenario,
) -> Result<Vec<ImportedCheck>> {
    let mut mapped = false;
    let mut imported: Vec<ImportedCheck> = Vec::new();
    for assertion in &scenario.assertions {
        let (Some(id), Some(checks)) = (
            assertion.get("id").and_then(|v| v.as_str()),
            assertion.get("checks").and_then(|v| v.as_array()),
        ) else {
            continue;
        };
        mapped = true;
        let source_id = format!("assert-{id}");
        let Some(result) = source.checks.iter().find(|c| c.id == source_id) else {
            continue;
        };
        if !matches!(result.outcome, CheckOutcome::Passed | CheckOutcome::Failed) {
            continue;
        }
        for check in checks.iter().filter_map(|c| c.as_str()) {
            if !target.checks.iter().any(|c| c.id == check) {
                bail!(
                    "Scenario '{}' maps assertion '{id}' to check '{check}', which run '{}' does not have.",
                    scenario.id,
                    target.run_id
                );
            }
            match imported.iter_mut().find(|i| i.check == check) {
                Some(entry) => {
                    if result.outcome == CheckOutcome::Failed {
                        entry.outcome = CheckOutcome::Failed;
                    }
                    entry.from.push(source_id.clone());
                }
                None => imported.push(ImportedCheck {
                    check: check.to_string(),
                    outcome: result.outcome,
                    from: vec![source_id.clone()],
                }),
            }
        }
    }
    if !mapped {
        bail!(
            "Scenario '{}' maps no assertion to a checklist item. Add `checks: [<check-id>]` to an assertion.",
            scenario.id
        );
    }
    for entry in &imported {
        let evidence: Vec<String> = source
            .checks
            .iter()
            .filter(|c| entry.from.contains(&c.id))
            .flat_map(|c| c.evidence.iter().cloned())
            .collect();
        let check = target
            .checks
            .iter_mut()
            .find(|c| c.id == entry.check)
            .expect("checked above");
        check.outcome = entry.outcome;
        check.note = Some(format!(
            "From automated run {}: {}",
            source.run_id,
            entry.from.join(", ")
        ));
        for e in evidence {
            if !check.evidence.contains(&e) {
                check.evidence.push(e);
            }
        }
    }
    Ok(imported)
}
