//! Creating and editing runs from the command line: skeletons from a workflow,
//! check outcomes, findings and retest runs.

use crate::models::{
    Backend, CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, NotCheckedReason,
    RiskAcceptance, RunRecord, Scenario, Severity, StepRecord, Workflow, WorkflowReleaseGate,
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
    } else if skill_name.contains("performance") || skill_name.contains("motion-rendering") {
        "performance"
    } else if skill_name.contains("cross-platform") {
        "cross_platform"
    } else {
        "functional"
    }
}

/// Categories `finding.schema.json` allows.
const FINDING_CATEGORIES: [&str; 11] = [
    "functional",
    "usability",
    "visual",
    "accessibility",
    "keyboard",
    "data_integrity",
    "error_handling",
    "performance",
    "cross_platform",
    "security",
    "documentation",
];

/// Finding category for a check category. Scenario checks carry the scenario's topic
/// (`navigation`, `crud`, ...), which is no finding category: such findings are `functional`.
pub fn finding_category(check_category: &str) -> &str {
    if FINDING_CATEGORIES.contains(&check_category) {
        check_category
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

/// Note on checks a mock backend cannot prove (`testing.backend: mock`).
pub const MOCK_BACKEND_NOTE: &str = "Not checkable here: the project runs against a mock backend (testing.backend: mock). Check it against the real backend.";

/// Builds a run for a workflow: one `not_checked` check per checklist item of
/// every skill step. A check id that appears in several checklists is kept once.
/// With `testing.backend: mock`, items marked `real-backend` carry [`MOCK_BACKEND_NOTE`].
pub fn build_workflow_run(
    kit_root: &Path,
    project_root: &Path,
    workflow: &Workflow,
    mode: Option<ExecutionMode>,
) -> Result<RunRecord> {
    let config = load_project(project_root).ok();
    let mock_backend = config
        .as_ref()
        .is_some_and(|c| c.testing.backend == Backend::Mock);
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
                note: (mock_backend && item.needs_real_backend)
                    .then(|| MOCK_BACKEND_NOTE.to_string()),
                evidence: Vec::new(),
                reason: None,
                step: None,
                resolution: None,
            });
        }
    }
    let project = config
        .map(|p| p.project.name)
        .unwrap_or_else(|| "unknown-project".to_string());
    Ok(RunRecord {
        warnings: Vec::new(),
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

/// Keeps evidence with the run: a file outside the project (a temp or scratch directory) is copied
/// to `.aqk/runs/<run-id>/evidence/` and that path, relative to the project root, is returned.
/// Files inside the project and values that are not a file (URLs, notes) are returned unchanged.
pub fn store_evidence(project_root: &Path, run_id: &str, evidence: &str) -> Result<String> {
    let given = Path::new(evidence);
    let source = if given.is_absolute() {
        given.to_path_buf()
    } else {
        project_root.join(given)
    };
    if !source.is_file() {
        return Ok(evidence.to_string());
    }
    let source = source.canonicalize()?;
    if source.starts_with(project_root.canonicalize()?) {
        return Ok(evidence.to_string());
    }
    let dir = run_file(project_root, run_id)?
        .parent()
        .context("run file without directory")?
        .join("evidence");
    std::fs::create_dir_all(&dir)?;
    let name = source
        .file_name()
        .context("evidence file without name")?
        .to_string_lossy()
        .into_owned();
    let content = std::fs::read(&source)?;
    let mut target_name = name.clone();
    for n in 2.. {
        let target = dir.join(&target_name);
        if !target.exists() || std::fs::read(&target)? == content {
            std::fs::write(&target, &content)?;
            break;
        }
        target_name = format!("{n}-{name}");
    }
    Ok(format!("{AQK_DIR}/runs/{run_id}/evidence/{target_name}"))
}

/// Loads one run by id and validates it against `run.schema.json`. A `passed`
/// check without evidence in an `agent`/`hybrid` run is read as `not_checked`
/// (`no_evidence`), so reports and the release gate never count it as passed.
pub fn load_run(project_root: &Path, run_id: &str) -> Result<(PathBuf, RunRecord)> {
    let (path, mut run) = load_run_raw(project_root, run_id)?;
    run.enforce_evidence();
    Ok((path, run))
}

/// Like [`load_run`], without the evidence rule applied.
pub fn load_run_raw(project_root: &Path, run_id: &str) -> Result<(PathBuf, RunRecord)> {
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
    reason: Option<NotCheckedReason>,
) -> Result<()> {
    if reason.is_some() && outcome != CheckOutcome::NotChecked {
        bail!("A reason only applies to outcome not_checked.");
    }
    let check = run
        .checks
        .iter_mut()
        .find(|c| c.id == check_id)
        .with_context(|| format!("Check '{check_id}' not found in run '{}'.", run.run_id))?;
    check.outcome = outcome;
    check.reason = reason;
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

fn finding_mut<'a>(run: &'a mut RunRecord, finding_id: &str) -> Result<&'a mut Finding> {
    let run_id = run.run_id.clone();
    run.findings
        .iter_mut()
        .find(|f| f.id == finding_id)
        .with_context(|| format!("Finding '{finding_id}' not found in run '{run_id}'."))
}

/// Sets the status of one finding, e.g. `retested_pass` after a successful retest. An accepted
/// risk needs a reason, an owner and an expiry date: use [`accept_risk`].
/// Records the action a check performed (`aqk run check --action ...`). A check id that does not
/// exist yet is appended as a step check, so an agent can log the steps it verified.
/// Typed values are refused: they belong into a fixture (`fixture`), never into the run.
pub fn set_step_check(
    run: &mut RunRecord,
    check_id: &str,
    outcome: CheckOutcome,
    note: Option<String>,
    evidence: Option<String>,
    reason: Option<NotCheckedReason>,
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
            reason: None,
            step: None,
            resolution: None,
        });
    }
    set_check(run, check_id, outcome, note, evidence, reason)?;
    if let Some(c) = run.checks.iter_mut().find(|c| c.id == check_id) {
        c.step = Some(step);
        c.resolution = Some(crate::models::Resolution::Agent);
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
    if status == FindingStatus::AcceptedRisk {
        bail!(
            "Accepting a risk needs a reason, an owner and an expiry date: use `aqk run finding accept-risk`."
        );
    }
    let finding = finding_mut(run, finding_id)?;
    finding.status = status;
    finding.acceptance = None;
    if let Some(evidence) = evidence
        && !finding.evidence.contains(&evidence)
    {
        finding.evidence.push(evidence);
    }
    Ok(())
}

/// Marks a finding `accepted_risk`. The reason and owner must not be empty and the expiry date
/// must lie in the future, so an acceptance is always a dated decision.
pub fn accept_risk(
    run: &mut RunRecord,
    finding_id: &str,
    acceptance: RiskAcceptance,
) -> Result<()> {
    if acceptance.reason.trim().is_empty() || acceptance.accepted_by.trim().is_empty() {
        bail!("Accepting a risk needs a non-empty --reason and --by.");
    }
    let today = Utc::now().date_naive();
    if acceptance.expires <= today {
        bail!(
            "The expiry date {} is not in the future; an accepted risk must expire after today ({today}).",
            acceptance.expires
        );
    }
    let finding = finding_mut(run, finding_id)?;
    finding.status = FindingStatus::AcceptedRisk;
    finding.acceptance = Some(RiskAcceptance {
        reason: redact(&acceptance.reason).into_owned(),
        accepted_by: redact(&acceptance.accepted_by).into_owned(),
        expires: acceptance.expires,
    });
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
    pub check: Vec<String>,
    pub steps: Vec<String>,
    pub reproducible: bool,
    pub evidence: Option<String>,
    pub recommendation: Option<String>,
}

/// Appends an open finding and returns its id. The category comes from the
/// first referenced check, else from the skill, else `functional`.
pub fn add_finding(
    kit_root: Option<&Path>,
    run: &mut RunRecord,
    mut new: NewFinding,
) -> Result<String> {
    let mut check_category = None;
    for id in &new.check {
        let category = &run
            .checks
            .iter()
            .find(|c| &c.id == id)
            .with_context(|| format!("Check '{id}' not found in run '{}'.", run.run_id))?
            .category;
        check_category.get_or_insert_with(|| finding_category(category).to_string());
    }
    let mut seen = std::collections::HashSet::new();
    new.check.retain(|id| seen.insert(id.clone()));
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
        reproducible: new.reproducible,
        steps: new.steps.iter().map(|s| redact(s).into_owned()).collect(),
        evidence: new.evidence.into_iter().collect(),
        recommendation: new.recommendation.map(|r| redact(&r).into_owned()),
        github_issue: None,
        created_at: Some(Utc::now()),
        acceptance: None,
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
            reason: None,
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
        warnings: Vec::new(),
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

/// Builds a focused regression run to re-verify a single finding.
///
/// The referenced checks (from `finding.check`) are copied as `not_checked` so they must be
/// re-verified with evidence before the finding can be marked `retested_pass`.
pub fn build_finding_retest_run(source: &RunRecord, finding_id: &str) -> Result<RunRecord> {
    let finding = source
        .findings
        .iter()
        .find(|f| f.id == finding_id)
        .with_context(|| {
            format!(
                "Finding '{finding_id}' not found in run '{}'.",
                source.run_id
            )
        })?
        .clone();
    let checks: Vec<CheckResult> = source
        .checks
        .iter()
        .filter(|c| finding.check.contains(&c.id))
        .map(|c| CheckResult {
            outcome: CheckOutcome::NotChecked,
            note: Some(format!(
                "Retest of {} for finding {} in {}",
                c.id, finding.id, source.run_id
            )),
            evidence: Vec::new(),
            reason: None,
            ..c.clone()
        })
        .collect();
    Ok(RunRecord {
        warnings: Vec::new(),
        run_id: new_run_id(),
        project: source.project.clone(),
        started_at: Utc::now(),
        finished_at: None,
        mode: source.mode,
        workflow: Some("regression".to_string()),
        retest_of: Some(source.run_id.clone()),
        skill: finding.skill.clone(),
        scenario: finding.scenario.clone().or_else(|| source.scenario.clone()),
        platform: source.platform.clone(),
        git_commit: None,
        tool_versions: Default::default(),
        checks,
        findings: vec![finding],
    })
}

/// Applies the results of a retest run to its source run, so the gate sees the source run as it
/// stands after the retest. Checks the retest did not evaluate and findings it left open keep
/// the state of the source run; findings the retest added are appended.
pub fn apply_retest(source: &mut RunRecord, retest: &RunRecord) {
    for check in &retest.checks {
        if check.outcome == CheckOutcome::NotChecked {
            continue;
        }
        if let Some(c) = source.checks.iter_mut().find(|c| c.id == check.id) {
            *c = check.clone();
        }
    }
    for finding in &retest.findings {
        let same = finding.fingerprint();
        match source.findings.iter_mut().find(|f| f.fingerprint() == same) {
            Some(f) if !finding.status.is_open() => *f = finding.clone(),
            Some(_) => {}
            None => source.findings.push(finding.clone()),
        }
    }
}

/// The blocking rule of the run's workflow. A run without a workflow and a workflow without a
/// gate use the default rule. A workflow that is missing or invalid is an error: the default
/// rule could be weaker than the one the run was made for.
pub fn release_gate_for(
    kit_root: Option<&Path>,
    project_root: &Path,
    run: &RunRecord,
) -> Result<WorkflowReleaseGate> {
    let Some(workflow) = run.workflow.as_deref() else {
        return Ok(WorkflowReleaseGate::default());
    };
    let gate = kit_root
        .context("AQK kit files not found.")
        .and_then(|kit_root| load_workflow(kit_root, project_root, workflow))
        .with_context(|| {
            format!(
                "Cannot determine the release gate of run '{}': its workflow '{workflow}' could not be loaded",
                run.run_id
            )
        })?
        .release_gate;
    Ok(gate.unwrap_or_default())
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
        check.reason = None;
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

#[cfg(test)]
mod tests {
    use super::skill_category;

    #[test]
    fn skill_category_maps_motion_rendering_to_performance() {
        assert_eq!(skill_category("aqk-motion-rendering-audit"), "performance");
        assert_eq!(skill_category("aqk-performance-review"), "performance");
        assert_eq!(skill_category("aqk-usability-review"), "usability");
        assert_eq!(skill_category("aqk-visual-ui-audit"), "visual");
        assert_eq!(skill_category("aqk-accessibility-audit"), "accessibility");
        assert_eq!(skill_category("aqk-keyboard-navigation"), "keyboard");
        assert_eq!(
            skill_category("aqk-data-integrity-testing"),
            "data_integrity"
        );
        assert_eq!(
            skill_category("aqk-error-handling-review"),
            "error_handling"
        );
        assert_eq!(
            skill_category("aqk-cross-platform-testing"),
            "cross_platform"
        );
        assert_eq!(skill_category("aqk-exploratory-testing"), "functional");
    }

    #[test]
    fn finding_retest_run_copies_only_linked_checks_as_not_checked() {
        use super::build_finding_retest_run;
        use crate::models::{
            CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, RunRecord, Severity,
        };
        use chrono::Utc;

        let source = RunRecord {
            warnings: vec![],
            run_id: "run-orig".into(),
            project: "demo".into(),
            started_at: Utc::now(),
            finished_at: None,
            mode: ExecutionMode::Agent,
            workflow: Some("quick-review".into()),
            retest_of: None,
            skill: None,
            scenario: Some("login".into()),
            platform: Some("macos".into()),
            git_commit: Some("abc".into()),
            tool_versions: Default::default(),
            checks: vec![
                CheckResult {
                    id: "c1".into(),
                    category: "functional".into(),
                    title: "One".into(),
                    outcome: CheckOutcome::Failed,
                    note: None,
                    evidence: vec!["ev.png".into()],
                    reason: None,
                    step: None,
                    resolution: None,
                },
                CheckResult {
                    id: "c2".into(),
                    category: "functional".into(),
                    title: "Two".into(),
                    outcome: CheckOutcome::Passed,
                    note: None,
                    evidence: vec![],
                    reason: None,
                    step: None,
                    resolution: None,
                },
            ],
            findings: vec![Finding {
                id: "AQK-0001".into(),
                category: "functional".into(),
                severity: Severity::Major,
                status: FindingStatus::Open,
                title: "Save fails".into(),
                scenario: None,
                skill: Some("aqk-user-journey-testing".into()),
                check: vec!["c1".into()],
                step: None,
                platform: None,
                source: None,
                expected: "Saved".into(),
                observed: "Error".into(),
                reproducible: true,
                steps: vec![],
                evidence: vec![],
                recommendation: None,
                github_issue: None,
                created_at: None,
                acceptance: None,
            }],
        };

        let retest = build_finding_retest_run(&source, "AQK-0001").unwrap();
        assert_eq!(retest.retest_of.as_deref(), Some("run-orig"));
        assert_eq!(retest.scenario.as_deref(), Some("login"));
        assert_eq!(retest.findings.len(), 1);
        assert_eq!(retest.findings[0].id, "AQK-0001");
        assert_eq!(retest.checks.len(), 1);
        assert_eq!(retest.checks[0].id, "c1");
        assert_eq!(retest.checks[0].outcome, CheckOutcome::NotChecked);
        assert!(retest.checks[0].evidence.is_empty());
        assert!(build_finding_retest_run(&source, "AQK-9999").is_err());
    }
}
