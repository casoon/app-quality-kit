//! Rebuilding a scenario from the verified steps of a recorded run (`aqk scenario extract`).
//!
//! Step data comes from `CheckResult.step`, or, for older recorded runs, from the interaction
//! trace (`recording/interaction-trace.json`). Typed values are never written: they become
//! `{{fixture.<key>}}` references with placeholder fixtures the user has to fill in.

use crate::models::{CheckOutcome, RunRecord, Scenario, ScenarioStep, StepRecord};
use crate::schema::{SchemaKind, validate_yaml_str};
use crate::video::{RecordedTrace, recording_dir};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// Actions the scenario schema knows.
const ACTIONS: &[&str] = &[
    "open_navigation",
    "navigate",
    "click",
    "double_click",
    "right_click",
    "fill",
    "clear",
    "select",
    "check",
    "uncheck",
    "press",
    "hover",
    "scroll",
    "wait",
    "upload",
    "resize_window",
    "emulate",
    "scroll_sweep",
    "idle_wait",
    "restart_app",
    "screenshot",
    "assert",
];
/// Actions whose value is typed by the user: always a fixture reference, never literal.
const TYPED_ACTIONS: &[&str] = &["fill", "select", "upload"];
const TARGET_KEYS: &[&str] = &["label", "role", "test_id", "selector", "text"];
pub const FIXTURE_PLACEHOLDER: &str = "REPLACE-WITH-DEMO-VALUE";

pub fn is_typed_action(action: &str) -> bool {
    TYPED_ACTIONS.contains(&action)
}

#[derive(Debug)]
pub struct SkippedStep {
    pub check_id: String,
    pub reason: String,
}

#[derive(Debug)]
pub struct FragileSelector {
    pub step: usize,
    pub selector: String,
    pub reason: &'static str,
}

#[derive(Debug)]
pub struct Extraction {
    pub scenario_id: String,
    pub yaml: String,
    pub steps: usize,
    pub skipped: Vec<SkippedStep>,
    /// Fixtures the user has to provide (keys, in order of first use).
    pub fixtures: Vec<String>,
    pub fragile: Vec<FragileSelector>,
}

/// Why a CSS/XPath selector is likely to break, if it is.
pub fn fragile_selector(sel: &str) -> Option<&'static str> {
    let s = sel.trim();
    if s.contains(":nth-") {
        return Some("positional (nth-child / nth-of-type)");
    }
    let xpath = s.starts_with('/') || s.starts_with("xpath=");
    if xpath {
        let chars: Vec<char> = s.chars().collect();
        if chars
            .windows(3)
            .any(|w| w[0] == '[' && w[1].is_ascii_digit() && (w[2] == ']' || w[2].is_ascii_digit()))
        {
            return Some("positional (XPath index)");
        }
        return None;
    }
    let segments = s
        .split(|c: char| c.is_whitespace() || c == '>')
        .filter(|p| !p.is_empty() && *p != "+" && *p != "~")
        .count();
    if segments >= 4 {
        return Some("long CSS path");
    }
    for class in s.split('.').skip(1) {
        let class: String = class
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if generated_class(&class) {
            return Some("generated class name");
        }
    }
    None
}

fn generated_class(class: &str) -> bool {
    if ["css-", "sc-", "jss", "emotion-", "svelte-", "astro-"]
        .iter()
        .any(|p| class.starts_with(p) && class.len() > p.len() + 3)
    {
        return true;
    }
    let tail = class.rsplit(['-', '_']).next().unwrap_or("");
    (5..=10).contains(&tail.len())
        && tail.len() < class.len()
        && tail.chars().all(|c| c.is_ascii_alphanumeric())
        && tail.chars().any(|c| c.is_ascii_digit())
        && tail.chars().any(|c| c.is_ascii_alphabetic())
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_end_matches('_').chars().take(40).collect()
}

fn target_description(t: &Value) -> Option<String> {
    match t {
        Value::String(s) => Some(s.clone()),
        Value::Object(m) => ["label", "test_id", "text", "role", "selector"]
            .iter()
            .find_map(|k| m.get(*k).and_then(Value::as_str).map(str::to_string)),
        _ => None,
    }
}

/// Keeps only the target keys the scenario schema knows; `None` when nothing usable is left.
pub(crate) fn clean_target(t: &Value) -> Option<Value> {
    match t {
        Value::String(s) if !s.trim().is_empty() => Some(t.clone()),
        Value::Object(m) => {
            let kept: Map<String, Value> = m
                .iter()
                .filter(|(k, v)| TARGET_KEYS.contains(&k.as_str()) && v.is_string())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            (!kept.is_empty()).then_some(Value::Object(kept))
        }
        _ => None,
    }
}

/// Step data of a check: its own `step`, else the matching event of the trace (`step-NN`).
/// The flag tells whether the trace event carries a screenshot (counts as evidence).
fn step_of(
    check_id: &str,
    step: Option<&StepRecord>,
    trace: Option<&RecordedTrace>,
) -> Option<(StepRecord, bool)> {
    if let Some(s) = step {
        return Some((s.clone(), false));
    }
    let n: usize = check_id.strip_prefix("step-")?.parse().ok()?;
    let ev = trace?.events.iter().find(|e| e.step == n)?;
    let target = match (&ev.selector, &ev.target) {
        (Some(sel), _) => Some(json!({ "selector": sel })),
        (None, Some(t)) => Some(Value::String(t.clone())),
        _ => None,
    };
    Some((
        StepRecord {
            action: ev.action.clone(),
            target,
            value: None,
            fixture: None,
            dialog: None,
        },
        ev.screenshot.is_some(),
    ))
}

fn default_name(run: &RunRecord) -> String {
    let base = match &run.scenario {
        Some(s) => format!("{s}-extracted"),
        None => format!("extracted-{}", run.run_id),
    };
    let s = slug(&base).replace('_', "-");
    if s.is_empty() {
        "extracted".to_string()
    } else {
        s
    }
}

/// Names of the fixtures a step's target or value refers to (`{{fixture.<key>}}`).
fn fixture_refs(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => s
            .split("{{fixture.")
            .skip(1)
            .filter_map(|rest| rest.split_once("}}"))
            .map(|(key, _)| key.to_string())
            .collect(),
        Value::Array(items) => items.iter().flat_map(fixture_refs).collect(),
        Value::Object(map) => map.values().flat_map(fixture_refs).collect(),
        _ => Vec::new(),
    }
}

pub fn load_trace_if_recorded(project_root: &Path, run_id: &str) -> Result<Option<RecordedTrace>> {
    let path = recording_dir(project_root, run_id).join("interaction-trace.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path)?;
    serde_json::from_str(&raw)
        .map(Some)
        .with_context(|| format!("Invalid interaction trace {}", path.display()))
}

pub fn extract_scenario(
    run: &RunRecord,
    trace: Option<&RecordedTrace>,
    name: Option<&str>,
) -> Result<Extraction> {
    let id = name
        .map(str::to_string)
        .unwrap_or_else(|| default_name(run));
    let mut steps: Vec<ScenarioStep> = Vec::new();
    let mut skipped = Vec::new();
    let mut fixtures: BTreeMap<String, Value> = BTreeMap::new();
    let mut fixture_order: Vec<String> = Vec::new();
    let mut fragile = Vec::new();

    for check in &run.checks {
        let skip = |reason: String| SkippedStep {
            check_id: check.id.clone(),
            reason,
        };
        if check.outcome != CheckOutcome::Passed {
            skipped.push(skip(format!("outcome is {}, not passed", check.outcome)));
            continue;
        }
        let Some((rec, trace_evidence)) = step_of(&check.id, check.step.as_ref(), trace) else {
            skipped.push(skip("no recorded action".to_string()));
            continue;
        };
        if check.evidence.iter().all(|e| e.trim().is_empty()) && !trace_evidence {
            skipped.push(skip("no evidence recorded".to_string()));
            continue;
        }
        if !ACTIONS.contains(&rec.action.as_str()) {
            skipped.push(skip(format!("unsupported action '{}'", rec.action)));
            continue;
        }
        let target = rec.target.as_ref().and_then(clean_target);
        if rec.target.is_some() && target.is_none() {
            skipped.push(skip(
                "target has no usable label, role, test_id, selector or text".to_string(),
            ));
            continue;
        }

        let n = steps.len() + 1;
        let mut note = None;
        let mut value = None;
        for key in [&target, &rec.value]
            .into_iter()
            .flatten()
            .flat_map(fixture_refs)
        {
            if !fixtures.contains_key(&key) {
                fixtures.insert(key.clone(), Value::String(FIXTURE_PLACEHOLDER.to_string()));
                fixture_order.push(key);
            }
        }
        if is_typed_action(&rec.action) || rec.fixture.is_some() {
            let key = rec.fixture.clone().unwrap_or_else(|| {
                let base = target
                    .as_ref()
                    .and_then(target_description)
                    .map(|d| slug(&d))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("step_{n}"));
                format!("{base}_value")
            });
            if !fixtures.contains_key(&key) {
                fixtures.insert(key.clone(), Value::String(FIXTURE_PLACEHOLDER.to_string()));
                fixture_order.push(key.clone());
            }
            value = Some(Value::String(format!("{{{{fixture.{key}}}}}")));
        } else if let Some(v) = &rec.value {
            value = Some(v.clone());
        }

        if let Some(sel) = target
            .as_ref()
            .and_then(|t| t.get("selector"))
            .and_then(Value::as_str)
            && let Some(reason) = fragile_selector(sel)
        {
            note = Some(format!(
                "Fragile selector ({reason}); prefer a label, role or test_id."
            ));
            fragile.push(FragileSelector {
                step: n,
                selector: sel.to_string(),
                reason,
            });
        }

        steps.push(ScenarioStep {
            action: rec.action,
            target,
            value,
            dialog: rec.dialog,
            expect: None,
            note,
            caption: None,
        });
    }

    if steps.is_empty() {
        bail!(
            "Run '{}' has no passed step with evidence and a recorded action; nothing to extract.",
            run.run_id
        );
    }

    let scenario = Scenario {
        id: id.clone(),
        title: format!("Extracted from run {}", run.run_id),
        objective: format!(
            "Replay the verified steps of run {}. Review the steps and fill in the fixtures before use.",
            run.run_id
        ),
        category: Some("other".to_string()),
        preconditions: Vec::new(),
        fixtures,
        steps,
        assertions: Vec::new(),
        review: Vec::new(),
        video: None,
    };

    let mut header = format!(
        "# Extracted by `aqk scenario extract` from run {}. Review before use.\n",
        run.run_id
    );
    if !fixture_order.is_empty() {
        header.push_str(&format!(
            "# Provide demo values (never real credentials) for the fixtures: {}\n",
            fixture_order.join(", ")
        ));
    }
    for f in &fragile {
        header.push_str(&format!(
            "# Step {}: fragile selector `{}` ({})\n",
            f.step, f.selector, f.reason
        ));
    }
    let yaml = format!("{header}{}", serde_yaml_ng::to_string(&scenario)?);
    validate_yaml_str(SchemaKind::Scenario, &yaml).context(
        "The extracted scenario does not match the scenario schema (is --name a valid id?)",
    )?;

    Ok(Extraction {
        scenario_id: id,
        yaml,
        steps: scenario.steps.len(),
        skipped,
        fixtures: fixture_order,
        fragile,
    })
}

#[cfg(test)]
mod tests {
    use super::fragile_selector;

    #[test]
    fn flags_fragile_selectors() {
        for s in [
            "ul > li:nth-child(3) a",
            "div.a > div.b > div.c > span",
            ".css-1x2y3z",
            ".Button-3fa9c1",
            "/html/body/div[2]/button",
        ] {
            assert!(fragile_selector(s).is_some(), "{s}");
        }
        for s in [
            "#save",
            "[data-testid=save]",
            "form .btn-primary",
            "button.col-md-6",
        ] {
            assert!(fragile_selector(s).is_none(), "{s}");
        }
    }
}
