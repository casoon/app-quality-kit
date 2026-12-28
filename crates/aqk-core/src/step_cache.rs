//! Cache of concrete step resolutions (`.aqk/cache/steps/<scenario-id>.json`).
//!
//! When an agent or hybrid run verifies a scenario step (`passed` with evidence) and records the
//! concrete target it used, that target is stored here. Automated runs of the scenario try the
//! cached target first; the agent only resolves the step again when it stops working.
//!
//! An entry is valid while the scenario step definition (action, target, value, fixture name)
//! and the app state are unchanged. The app state is `application.url` plus the optional
//! `project.version` of `project.yaml`; AQK cannot see changes of the app itself, so bump
//! `project.version` (or run `aqk scenario cache clear`) when the UI changes under the same URL.

use crate::extract::{clean_target, fragile_selector};
use crate::models::{
    CheckOutcome, CheckResult, ExecutionMode, ProjectConfig, RunRecord, Scenario, ScenarioStep,
};
use crate::project::AQK_DIR;
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CACHE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepCache {
    pub version: u32,
    pub scenario: String,
    pub entries: Vec<CacheEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    /// 1-based step number (`step-NN`).
    pub step: usize,
    /// Hash of the scenario step definition the target was resolved for.
    pub step_hash: String,
    pub app_state: String,
    /// The concrete target (test_id, role + label, selector, ...).
    pub target: Value,
    /// The agent or hybrid run that verified it.
    pub run_id: String,
    pub verified_at: DateTime<Utc>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Recorded {
    Stored,
    Skipped(&'static str),
}

pub fn cache_dir(project_root: &Path) -> PathBuf {
    project_root.join(AQK_DIR).join("cache").join("steps")
}

fn check_scenario_id(id: &str) -> Result<()> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        bail!("'{id}' is not a valid scenario id.");
    }
    Ok(())
}

pub fn cache_path(project_root: &Path, scenario_id: &str) -> Result<PathBuf> {
    check_scenario_id(scenario_id)?;
    Ok(cache_dir(project_root).join(format!("{scenario_id}.json")))
}

/// FNV-1a: stable across Rust versions and platforms, unlike `DefaultHasher`.
pub(crate) fn fnv1a(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Hash of what defines a step for resolution: action, target, value (a fixture reference stays
/// a reference, so the fixture's content does not matter). Editing any of them invalidates the entry.
pub fn step_hash(step: &ScenarioStep) -> String {
    fnv1a(&json!([step.action, step.target, step.value]).to_string())
}

/// The state of the app a cache entry is valid for.
pub fn app_state(project: &ProjectConfig) -> String {
    let version = match &project.project.version {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => String::new(),
    };
    format!(
        "url={};version={version}",
        project.application.url.as_deref().unwrap_or("")
    )
}

pub fn load(project_root: &Path, scenario_id: &str) -> Result<Option<StepCache>> {
    let path = cache_path(project_root, scenario_id)?;
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path)?;
    let cache: StepCache = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid step cache {}", path.display()))?;
    Ok((cache.version == CACHE_VERSION).then_some(cache))
}

fn save(project_root: &Path, cache: &StepCache) -> Result<()> {
    let path = cache_path(project_root, &cache.scenario)?;
    std::fs::create_dir_all(path.parent().expect("cache path has a parent"))?;
    std::fs::write(path, serde_json::to_string_pretty(cache)?)?;
    Ok(())
}

/// The concrete target of a verified step check, if it may be cached: `passed` with evidence,
/// the same action as the scenario step, an object target that is not a fragile selector and
/// differs from the scenario's own target.
pub fn cacheable_target(step: &ScenarioStep, check: &CheckResult) -> Result<Value, &'static str> {
    if check.outcome != CheckOutcome::Passed {
        return Err("outcome is not passed");
    }
    if check.evidence.iter().all(|e| e.trim().is_empty()) {
        return Err("no evidence recorded");
    }
    let rec = check.step.as_ref().ok_or("no recorded action")?;
    if rec.action != step.action {
        return Err("recorded action differs from the scenario step");
    }
    let target = rec
        .target
        .as_ref()
        .and_then(clean_target)
        .ok_or("no recorded target")?;
    if !target.is_object() {
        return Err("target is not concrete (use test_id, role, selector, ...)");
    }
    if target
        .get("selector")
        .and_then(Value::as_str)
        .is_some_and(|s| fragile_selector(s).is_some())
    {
        return Err("fragile selector");
    }
    if step.target.as_ref() == Some(&target) {
        return Err("same as the scenario's own target");
    }
    Ok(target)
}

/// Stores the verified resolution of check `check_id` (`step-NN`) of an agent or hybrid run.
pub fn record_verified(
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
    run: &RunRecord,
    check_id: &str,
) -> Result<Recorded> {
    if !matches!(run.mode, ExecutionMode::Agent | ExecutionMode::Hybrid) {
        return Ok(Recorded::Skipped(
            "only agent and hybrid runs fill the cache",
        ));
    }
    let Some(n) = check_id
        .strip_prefix("step-")
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (1..=scenario.steps.len()).contains(n))
    else {
        return Ok(Recorded::Skipped("check is not a step of the scenario"));
    };
    let Some(check) = run.checks.iter().find(|c| c.id == check_id) else {
        return Ok(Recorded::Skipped("check not found"));
    };
    let step = &scenario.steps[n - 1];
    let target = match cacheable_target(step, check) {
        Ok(t) => t,
        Err(reason) => return Ok(Recorded::Skipped(reason)),
    };
    let mut cache = load(project_root, &scenario.id)?.unwrap_or(StepCache {
        version: CACHE_VERSION,
        scenario: scenario.id.clone(),
        entries: Vec::new(),
    });
    cache.entries.retain(|e| e.step != n);
    cache.entries.push(CacheEntry {
        step: n,
        step_hash: step_hash(step),
        app_state: app_state(project),
        target,
        run_id: run.run_id.clone(),
        verified_at: Utc::now(),
    });
    cache.entries.sort_by_key(|e| e.step);
    save(project_root, &cache)?;
    Ok(Recorded::Stored)
}

/// Entries that are still valid for this scenario and app state, by 1-based step number.
pub fn valid_entries(
    cache: &StepCache,
    scenario: &Scenario,
    project: &ProjectConfig,
) -> BTreeMap<usize, Value> {
    let state = app_state(project);
    cache
        .entries
        .iter()
        .filter(|e| {
            e.app_state == state
                && scenario
                    .steps
                    .get(e.step.wrapping_sub(1))
                    .is_some_and(|s| step_hash(s) == e.step_hash)
        })
        .map(|e| (e.step, e.target.clone()))
        .collect()
}

/// Valid cached targets of a scenario as the JSON the adapter reads (`{"3": {...}}`), if any.
pub fn replay_json(
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
) -> Result<Option<String>> {
    let Some(cache) = load(project_root, &scenario.id)? else {
        return Ok(None);
    };
    let valid = valid_entries(&cache, scenario, project);
    if valid.is_empty() {
        return Ok(None);
    }
    let map: BTreeMap<String, Value> = valid.into_iter().map(|(n, t)| (n.to_string(), t)).collect();
    Ok(Some(serde_json::to_string(&map)?))
}

/// All caches of the project, by scenario id.
pub fn list(project_root: &Path) -> Result<Vec<StepCache>> {
    let dir = cache_dir(project_root);
    let mut out = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if let Some(cache) = load(project_root, id)? {
                out.push(cache);
            }
        }
    }
    out.sort_by(|a, b| a.scenario.cmp(&b.scenario));
    Ok(out)
}

/// Removes the cache of one scenario, or of all. Returns the number of files removed.
pub fn clear(project_root: &Path, scenario_id: Option<&str>) -> Result<usize> {
    if let Some(id) = scenario_id {
        let path = cache_path(project_root, id)?;
        if path.is_file() {
            std::fs::remove_file(path)?;
            return Ok(1);
        }
        return Ok(0);
    }
    let dir = cache_dir(project_root);
    let mut n = 0;
    if dir.is_dir() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                std::fs::remove_file(path)?;
                n += 1;
            }
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StepRecord;
    use crate::project::{init_project, load_project};

    fn scenario(target: &str) -> Scenario {
        serde_yaml_ng::from_str(&format!(
            "id: demo\ntitle: Demo\nobjective: Demo\nsteps:\n  - action: navigate\n    value: /\n  - action: click\n    target: {target}\n"
        ))
        .unwrap()
    }

    fn check(id: &str, outcome: CheckOutcome, evidence: &[&str], rec: StepRecord) -> CheckResult {
        CheckResult {
            id: id.to_string(),
            category: "functional".to_string(),
            title: id.to_string(),
            outcome,
            note: None,
            evidence: evidence.iter().map(|e| e.to_string()).collect(),
            reason: None,
            step: Some(rec),
            resolution: None,
        }
    }

    fn click(target: Value) -> StepRecord {
        StepRecord {
            action: "click".to_string(),
            target: Some(target),
            value: None,
            fixture: None,
            dialog: None,
        }
    }

    fn run_with(mode: ExecutionMode, checks: Vec<CheckResult>) -> RunRecord {
        RunRecord {
            warnings: Vec::new(),
            run_id: "run-1".to_string(),
            project: "demo".to_string(),
            started_at: Utc::now(),
            finished_at: None,
            mode,
            workflow: None,
            retest_of: None,
            skill: None,
            scenario: Some("demo".to_string()),
            platform: None,
            git_commit: None,
            tool_versions: BTreeMap::new(),
            checks,
            findings: Vec::new(),
        }
    }

    fn setup() -> (tempfile::TempDir, ProjectConfig) {
        let tmp = tempfile::tempdir().unwrap();
        init_project(tmp.path(), "Demo", "web", "npm run dev").unwrap();
        let project = load_project(tmp.path()).unwrap();
        (tmp, project)
    }

    fn verified(target: Value) -> CheckResult {
        check("step-02", CheckOutcome::Passed, &["e.png"], click(target))
    }

    #[test]
    fn only_verified_steps_with_evidence_are_cached() {
        let (tmp, project) = setup();
        let sc = scenario("Save");
        let t = json!({"test_id": "save"});

        let no_evidence = check("step-02", CheckOutcome::Passed, &[], click(t.clone()));
        let failed = check(
            "step-02",
            CheckOutcome::Failed,
            &["e.png"],
            click(t.clone()),
        );
        let blank = check("step-02", CheckOutcome::Passed, &[" "], click(t.clone()));
        for c in [no_evidence, failed, blank] {
            let run = run_with(ExecutionMode::Agent, vec![c]);
            let r = record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
            assert!(matches!(r, Recorded::Skipped(_)), "{r:?}");
        }
        assert!(load(tmp.path(), "demo").unwrap().is_none());

        let run = run_with(ExecutionMode::Agent, vec![verified(t.clone())]);
        let r = record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
        assert_eq!(r, Recorded::Stored);
        let cache = load(tmp.path(), "demo").unwrap().unwrap();
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.entries[0].target, t);
        assert_eq!(cache.entries[0].run_id, "run-1");

        // Only agent and hybrid runs fill the cache.
        let run = run_with(ExecutionMode::Guided, vec![verified(t)]);
        let r = record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
        assert!(matches!(r, Recorded::Skipped(_)));
    }

    #[test]
    fn fragile_string_and_unchanged_targets_are_skipped() {
        let sc = scenario("Save");
        let step = &sc.steps[1];
        for (t, why) in [
            (json!({"selector": "ul > li:nth-child(3) a"}), "fragile"),
            (json!("Save"), "not concrete"),
            (json!({"role": 7}), "no recorded target"),
        ] {
            let r = cacheable_target(step, &verified(t));
            assert!(r.is_err(), "{why}: {r:?}");
        }
        let sc = scenario("{role: button, label: Save}");
        let same = verified(json!({"role": "button", "label": "Save"}));
        assert!(cacheable_target(&sc.steps[1], &same).is_err());
        let other = verified(json!({"test_id": "save"}));
        assert!(cacheable_target(&sc.steps[1], &other).is_ok());
    }

    #[test]
    fn editing_the_step_or_changing_the_app_state_invalidates_the_entry() {
        let (tmp, mut project) = setup();
        project.application.url = Some("http://localhost:1420".to_string());
        let sc = scenario("Save");
        let run = run_with(
            ExecutionMode::Hybrid,
            vec![verified(json!({"test_id": "save"}))],
        );
        record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
        let cache = load(tmp.path(), "demo").unwrap().unwrap();

        let valid = valid_entries(&cache, &sc, &project);
        assert_eq!(valid.get(&2), Some(&json!({"test_id": "save"})));

        // Edited step: target, action and value all change the hash.
        assert!(valid_entries(&cache, &scenario("Submit"), &project).is_empty());
        let mut edited = sc.clone();
        edited.steps[1].action = "hover".to_string();
        assert!(valid_entries(&cache, &edited, &project).is_empty());
        let mut edited = sc.clone();
        edited.steps[1].value = Some(json!("x"));
        assert!(valid_entries(&cache, &edited, &project).is_empty());
        // A step added before it shifts the index: the entry no longer matches its step.
        let mut shifted = sc.clone();
        shifted.steps.insert(0, shifted.steps[0].clone());
        assert!(valid_entries(&cache, &shifted, &project).is_empty());

        // Other URL or project version: another app state.
        let mut other = project.clone();
        other.application.url = Some("http://localhost:3000".to_string());
        assert!(valid_entries(&cache, &sc, &other).is_empty());
        let mut other = project.clone();
        other.project.version = Some(json!("2.0.0"));
        assert!(valid_entries(&cache, &sc, &other).is_empty());
    }

    #[test]
    fn a_new_verification_replaces_the_entry_and_clear_removes_the_file() {
        let (tmp, project) = setup();
        let sc = scenario("Save");
        for t in [json!({"test_id": "a"}), json!({"test_id": "b"})] {
            let run = run_with(ExecutionMode::Agent, vec![verified(t)]);
            record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
        }
        let cache = load(tmp.path(), "demo").unwrap().unwrap();
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.entries[0].target, json!({"test_id": "b"}));
        assert_eq!(list(tmp.path()).unwrap().len(), 1);

        assert_eq!(clear(tmp.path(), Some("other")).unwrap(), 0);
        assert_eq!(clear(tmp.path(), Some("demo")).unwrap(), 1);
        assert!(load(tmp.path(), "demo").unwrap().is_none());
        assert!(clear(tmp.path(), Some("../x")).is_err());
    }

    #[test]
    fn replay_json_holds_only_valid_entries() {
        let (tmp, project) = setup();
        let sc = scenario("Save");
        assert!(replay_json(tmp.path(), &project, &sc).unwrap().is_none());
        let run = run_with(
            ExecutionMode::Agent,
            vec![verified(json!({"test_id": "save"}))],
        );
        record_verified(tmp.path(), &project, &sc, &run, "step-02").unwrap();
        let json = replay_json(tmp.path(), &project, &sc).unwrap().unwrap();
        assert_eq!(json, r#"{"2":{"test_id":"save"}}"#);
        assert!(
            replay_json(tmp.path(), &project, &scenario("Submit"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn step_hash_is_stable() {
        // Pinned: a change here silently invalidates every existing cache.
        assert_eq!(step_hash(&scenario("Save").steps[1]), "aaa956ab34411e3d");
    }
}
