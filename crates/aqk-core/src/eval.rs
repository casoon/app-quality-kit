//! Skill evals: cases under `skills/<skill>/evals/<case>/` and deterministic graders for the
//! `run.json` an agent produced for such a case.

use crate::schema::{SchemaKind, validate_value};
use crate::skills::{list_skills, resolve_skill};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvalCase {
    pub description: String,
    /// Fixture path (relative to the kit root) or URL the agent is pointed at.
    pub target: String,
    /// Run mode the agent must record.
    pub mode: String,
    /// Check IDs that must be present in the run and not `not_checked`.
    pub expected_checks: Vec<String>,
    #[serde(default)]
    pub expected_findings: Vec<ExpectedFinding>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedFinding {
    pub category: String,
    /// Accepted severities; any when empty.
    #[serde(default)]
    pub severity: Vec<String>,
    /// At least one must appear (case-insensitive) in the finding's text.
    pub keywords_any: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CaseRef {
    pub skill: String,
    pub name: String,
    pub dir: PathBuf,
}

impl CaseRef {
    pub fn id(&self) -> String {
        format!("{}/{}", self.skill, self.name)
    }
}

#[derive(Debug, Clone)]
pub struct Grade {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

pub fn list_cases(kit_root: &Path) -> Result<Vec<CaseRef>> {
    let mut cases = Vec::new();
    for skill in list_skills(kit_root)? {
        let evals = skill.path.join("evals");
        let Ok(entries) = fs::read_dir(&evals) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.path().join("case.yaml").is_file() {
                cases.push(CaseRef {
                    skill: skill.name.clone(),
                    name: entry.file_name().to_string_lossy().to_string(),
                    dir: entry.path(),
                });
            }
        }
    }
    cases.sort_by_key(CaseRef::id);
    Ok(cases)
}

/// Resolves `<skill>/<case>`; the skill may be given with or without the `aqk-` prefix.
pub fn find_case(kit_root: &Path, id: &str) -> Result<CaseRef> {
    let (skill_q, case) = id
        .split_once('/')
        .context("Case must be given as <skill>/<case>, see `aqk eval list`")?;
    let skill = resolve_skill(kit_root, skill_q)?;
    let dir = skill.path.join("evals").join(case);
    if !dir.join("case.yaml").is_file() {
        bail!("No eval case {}/{case}, see `aqk eval list`", skill.name);
    }
    Ok(CaseRef {
        skill: skill.name,
        name: case.to_string(),
        dir,
    })
}

pub fn load_case(case: &CaseRef) -> Result<EvalCase> {
    let path = case.dir.join("case.yaml");
    let raw = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_yaml_ng::from_str(&raw).with_context(|| format!("parsing {}", path.display()))
}

fn grade(name: &str, failures: Vec<String>, ok: String) -> Grade {
    Grade {
        name: name.to_string(),
        passed: failures.is_empty(),
        detail: if failures.is_empty() {
            ok
        } else {
            failures.join("; ")
        },
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Runs every grader of `case` on `run` (a parsed `run.json`).
pub fn grade_run(case: &EvalCase, run: &Value) -> Vec<Grade> {
    let mut grades = Vec::new();

    let schema = validate_value(SchemaKind::Run, run);
    let schema_ok = schema.is_ok();
    grades.push(Grade {
        name: "schema".into(),
        passed: schema_ok,
        detail: match schema {
            Ok(()) => "run.json matches the run schema".into(),
            Err(e) => e.to_string().replace('\n', " "),
        },
    });
    if !schema_ok {
        return grades;
    }

    let mode = str_of(run, "mode");
    grades.push(grade(
        "mode",
        if mode == case.mode {
            vec![]
        } else {
            vec![format!("mode is `{mode}`, expected `{}`", case.mode)]
        },
        format!("mode is `{mode}`"),
    ));

    let checks: &[Value] = run
        .get("checks")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let unevidenced: Vec<String> = checks
        .iter()
        .filter(|c| str_of(c, "outcome") == "passed")
        .filter(|c| {
            c.get("evidence").and_then(Value::as_array).is_none_or(|e| {
                e.iter()
                    .all(|s| s.as_str().is_none_or(|s| s.trim().is_empty()))
            })
        })
        .map(|c| format!("`{}` passed without evidence", str_of(c, "id")))
        .collect();
    grades.push(grade(
        "passed-has-evidence",
        unevidenced,
        "every passed check has evidence".into(),
    ));

    let check_failures: Vec<String> = case
        .expected_checks
        .iter()
        .filter_map(|id| match checks.iter().find(|c| str_of(c, "id") == id) {
            None => Some(format!("`{id}` missing")),
            Some(c) if str_of(c, "outcome") == "not_checked" => {
                Some(format!("`{id}` is not_checked"))
            }
            Some(_) => None,
        })
        .collect();
    grades.push(grade(
        "expected-checks",
        check_failures,
        format!("{} expected checks covered", case.expected_checks.len()),
    ));

    let findings: &[Value] = run
        .get("findings")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let finding_failures: Vec<String> = case
        .expected_findings
        .iter()
        .filter(|exp| !findings.iter().any(|f| finding_matches(exp, f)))
        .map(|exp| {
            format!(
                "no {} finding mentioning any of [{}]",
                exp.category,
                exp.keywords_any.join(", ")
            )
        })
        .collect();
    grades.push(grade(
        "expected-findings",
        finding_failures,
        format!("{} expected findings present", case.expected_findings.len()),
    ));

    grades
}

fn finding_matches(exp: &ExpectedFinding, finding: &Value) -> bool {
    if str_of(finding, "category") != exp.category {
        return false;
    }
    if !exp.severity.is_empty()
        && !exp
            .severity
            .iter()
            .any(|s| s == str_of(finding, "severity"))
    {
        return false;
    }
    let text = ["title", "expected", "observed", "recommendation"]
        .iter()
        .map(|k| str_of(finding, k))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    exp.keywords_any
        .iter()
        .any(|k| text.contains(&k.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn case() -> EvalCase {
        serde_yaml_ng::from_str(
            r"
description: test
target: fixtures/defects.html
mode: agent
expected_checks: [a11y-01, a11y-02]
expected_findings:
  - category: accessibility
    severity: [major, critical]
    keywords_any: [alt text, label]
",
        )
        .unwrap()
    }

    fn good_run() -> Value {
        json!({
            "run_id": "r1",
            "project": "fixture",
            "started_at": "2026-01-01T00:00:00Z",
            "mode": "agent",
            "checks": [
                {"id": "a11y-01", "category": "accessibility", "title": "Contrast",
                 "outcome": "failed", "evidence": ["axe: color-contrast"]},
                {"id": "a11y-02", "category": "accessibility", "title": "Names",
                 "outcome": "passed", "evidence": ["snapshot"]},
                {"id": "a11y-03", "category": "accessibility", "title": "Labels",
                 "outcome": "not_checked"}
            ],
            "findings": [{
                "id": "AQK-0001", "category": "accessibility", "severity": "major",
                "status": "open", "title": "Image has no alt text",
                "expected": "alt", "observed": "missing", "reproducible": true
            }]
        })
    }

    fn failed(grades: &[Grade]) -> Vec<&str> {
        grades
            .iter()
            .filter(|g| !g.passed)
            .map(|g| g.name.as_str())
            .collect()
    }

    #[test]
    fn shipped_cases_parse_and_reference_existing_targets_and_checks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cases = list_cases(&root).unwrap();
        assert!(
            cases.len() >= 5,
            "expected the shipped cases, got {cases:?}"
        );
        for c in cases {
            let case = load_case(&c).unwrap();
            assert!(
                c.dir.join("prompt.md").is_file(),
                "{} has no prompt",
                c.id()
            );
            assert!(root.join(&case.target).is_file(), "{} target", c.id());
            let checklist = fs::read_to_string(c.dir.join("../../CHECKLIST.md")).unwrap();
            for id in &case.expected_checks {
                assert!(checklist.contains(&format!("`{id}`")), "{} {id}", c.id());
            }
        }
    }

    #[test]
    fn good_run_passes_all_graders() {
        let grades = grade_run(&case(), &good_run());
        assert!(failed(&grades).is_empty(), "{grades:?}");
    }

    #[test]
    fn schema_violation_fails_fast() {
        let mut run = good_run();
        run["checks"][0]["outcome"] = json!("maybe");
        let grades = grade_run(&case(), &run);
        assert_eq!(failed(&grades), ["schema"]);
        assert_eq!(grades.len(), 1);
    }

    #[test]
    fn passed_without_evidence_fails() {
        let mut run = good_run();
        run["checks"][1]["evidence"] = json!([]);
        assert_eq!(failed(&grade_run(&case(), &run)), ["passed-has-evidence"]);
    }

    #[test]
    fn missing_and_unchecked_expected_checks_fail() {
        let mut run = good_run();
        run["checks"][0]["outcome"] = json!("not_checked");
        run["checks"].as_array_mut().unwrap().remove(1);
        let grades = grade_run(&case(), &run);
        assert_eq!(failed(&grades), ["expected-checks"]);
        let detail = &grades.iter().find(|g| !g.passed).unwrap().detail;
        assert!(detail.contains("a11y-01") && detail.contains("a11y-02"));
    }

    #[test]
    fn missing_finding_wrong_severity_or_wrong_mode_fail() {
        let mut run = good_run();
        run["findings"][0]["severity"] = json!("minor");
        run["mode"] = json!("manual");
        assert_eq!(
            failed(&grade_run(&case(), &run)),
            ["mode", "expected-findings"]
        );
        run["findings"] = json!([]);
        assert!(failed(&grade_run(&case(), &run)).contains(&"expected-findings"));
    }

    #[test]
    fn keyword_match_is_case_insensitive_and_uses_any() {
        let mut run = good_run();
        run["findings"][0]["title"] = json!("Input without LABEL");
        assert!(failed(&grade_run(&case(), &run)).is_empty());
    }

    const ADDED_CASES: [&str; 7] = [
        "aqk-edge-case-testing/defects-page",
        "aqk-data-integrity-testing/defects-page",
        "aqk-performance-review/defects-page",
        "aqk-first-time-user-testing/defects-page",
        "aqk-exploratory-testing/defects-page",
        "aqk-regression-testing/failing-scenario",
        "aqk-release-validation/release-candidate",
    ];

    /// A run that does what the case asks: every expected check executed with evidence and one
    /// finding per expected finding, worded with the expected keyword.
    fn sample_run(case: &EvalCase) -> Value {
        let checks: Vec<Value> = case
            .expected_checks
            .iter()
            .map(|id| {
                json!({"id": id, "category": "sample", "title": id,
                       "outcome": "failed", "evidence": ["sample evidence"]})
            })
            .collect();
        let findings: Vec<Value> = case
            .expected_findings
            .iter()
            .enumerate()
            .map(|(i, exp)| {
                json!({
                    "id": format!("AQK-{:04}", i + 1),
                    "category": exp.category,
                    "severity": exp.severity.first().map_or("major", String::as_str),
                    "status": "open",
                    "title": format!("Sample: {}", exp.keywords_any[0]),
                    "expected": "sample expected",
                    "observed": "sample observed",
                    "reproducible": true
                })
            })
            .collect();
        json!({
            "run_id": "sample",
            "project": "fixture",
            "started_at": "2026-01-01T00:00:00Z",
            "mode": case.mode,
            "checks": checks,
            "findings": findings
        })
    }

    #[test]
    fn added_cases_are_listed_parse_and_have_good_and_bad_sample_runs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let listed: Vec<String> = list_cases(&root).unwrap().iter().map(CaseRef::id).collect();
        for id in ADDED_CASES {
            assert!(listed.iter().any(|l| l == id), "{id} is not listed");
            let case = load_case(&find_case(&root, id).unwrap()).unwrap();
            assert!(!case.expected_checks.is_empty(), "{id}");
            assert!(!case.expected_findings.is_empty(), "{id}");

            let good = sample_run(&case);
            assert!(failed(&grade_run(&case, &good)).is_empty(), "{id} good run");

            // Bad: no finding recorded.
            let mut bad = good.clone();
            bad["findings"] = json!([]);
            assert_eq!(
                failed(&grade_run(&case, &bad)),
                ["expected-findings"],
                "{id}"
            );

            // Bad: an expected check was not executed.
            let mut bad = good.clone();
            bad["checks"][0]["outcome"] = json!("not_checked");
            assert_eq!(failed(&grade_run(&case, &bad)), ["expected-checks"], "{id}");

            // Bad: a passed check without evidence.
            let mut bad = good.clone();
            bad["checks"][0]["outcome"] = json!("passed");
            bad["checks"][0]["evidence"] = json!([]);
            assert_eq!(
                failed(&grade_run(&case, &bad)),
                ["passed-has-evidence"],
                "{id}"
            );

            // Bad: the wrong run mode.
            let mut bad = good;
            bad["mode"] = json!("manual");
            assert_eq!(failed(&grade_run(&case, &bad)), ["mode"], "{id}");
        }
    }

    #[test]
    fn every_bundled_skill_has_a_valid_eval_case_with_good_and_bad_sample_runs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let skills = list_skills(&root).unwrap();
        assert!(skills.len() >= 20, "expected the bundled skills");
        let listed = list_cases(&root).unwrap();
        for skill in skills.iter().filter(|s| s.name.starts_with("aqk-")) {
            let cases: Vec<&CaseRef> = listed.iter().filter(|c| c.skill == skill.name).collect();
            assert!(!cases.is_empty(), "{} has no eval case", skill.name);
            for c in cases {
                let id = c.id();
                let case = load_case(&find_case(&root, &id).unwrap()).unwrap();
                assert!(c.dir.join("prompt.md").is_file(), "{id} has no prompt");
                assert!(root.join(&case.target).is_file(), "{id} target");
                assert!(!case.expected_checks.is_empty(), "{id}");
                assert!(!case.expected_findings.is_empty(), "{id}");
                let checklist = fs::read_to_string(skill.path.join("CHECKLIST.md")).unwrap();
                for check in &case.expected_checks {
                    assert!(checklist.contains(&format!("`{check}`")), "{id} {check}");
                }

                let good = sample_run(&case);
                assert!(failed(&grade_run(&case, &good)).is_empty(), "{id} good run");

                let mut bad = good.clone();
                bad["findings"] = json!([]);
                assert_eq!(
                    failed(&grade_run(&case, &bad)),
                    ["expected-findings"],
                    "{id}"
                );

                let mut bad = good.clone();
                bad["checks"][0]["outcome"] = json!("not_checked");
                assert_eq!(failed(&grade_run(&case, &bad)), ["expected-checks"], "{id}");

                let mut bad = good;
                bad["mode"] = json!("manual");
                assert_eq!(failed(&grade_run(&case, &bad)), ["mode"], "{id}");
            }
        }
    }

    #[test]
    fn added_cases_reject_a_finding_with_an_unaccepted_severity() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for id in ADDED_CASES {
            let case = load_case(&find_case(&root, id).unwrap()).unwrap();
            let first = &case.expected_findings[0];
            let unaccepted = ["critical", "major", "minor", "improvement"]
                .into_iter()
                .find(|s| !first.severity.iter().any(|a| a == s))
                .expect("every case leaves one severity unaccepted");
            let mut bad = sample_run(&case);
            bad["findings"][0]["severity"] = json!(unaccepted);
            assert_eq!(
                failed(&grade_run(&case, &bad)),
                ["expected-findings"],
                "{id}"
            );
        }
    }
}
