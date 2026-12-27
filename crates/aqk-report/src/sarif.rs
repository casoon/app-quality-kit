use crate::gate::evaluate_release_with_gate;
use anyhow::Result;
use aqk_core::models::{FindingStatus, RunRecord, Severity, WorkflowReleaseGate};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// File every result is located in: committed and the same for all runs.
const RESULT_URI: &str = ".aqk/project.yaml";

fn sarif_level(severity: Severity, accepted: bool) -> &'static str {
    if accepted {
        return "note";
    }
    match severity {
        Severity::Critical | Severity::Major => "error",
        Severity::Minor => "warning",
        Severity::Improvement => "note",
    }
}

/// Renders a single run as a SARIF 2.1.0 document for GitHub Code Scanning and IDEs.
///
/// Only non-`retested_pass` findings are emitted as results. Active `accepted_risk`
/// findings are downgraded to `note` and tagged with `acceptedRisk: true`.
pub fn render_sarif(run: &RunRecord, require_all_checked: bool) -> Result<String> {
    render_sarif_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

/// Like [`render_sarif`], evaluating the release gate with `gate`.
pub fn render_sarif_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> Result<String> {
    let evaluation = evaluate_release_with_gate(run, gate, require_all_checked);
    let today = chrono::Utc::now().date_naive();

    let mut categories: BTreeSet<&str> = BTreeSet::new();
    let mut results: Vec<Value> = Vec::new();
    let run_uri = format!(".aqk/runs/{}/run.json", run.run_id);

    for f in &run.findings {
        if f.status == FindingStatus::RetestedPass {
            continue;
        }
        let accepted = f.active_acceptance(today).is_some();
        let rule_id = format!("aqk/{}", f.category);
        categories.insert(f.category.as_str());

        let mut message = format!("{} — {}", f.title, f.observed);
        if !f.expected.is_empty() {
            message.push_str(&format!(" (expected: {})", f.expected));
        }
        if let Some(rec) = &f.recommendation {
            message.push_str(&format!(" Recommendation: {rec}"));
        }

        // The run's files have a different path in every run, which would make every upload a new
        // alert. They are related locations; the result itself sits on the project file.
        let related: Vec<Value> = f
            .evidence
            .iter()
            .map(String::as_str)
            .chain([run_uri.as_str()])
            .map(|uri| json!({ "physicalLocation": { "artifactLocation": { "uri": uri } } }))
            .collect();
        let fingerprint = f.fingerprint();

        results.push(json!({
            "ruleId": rule_id,
            "level": sarif_level(f.severity, accepted),
            "message": { "text": message },
            "locations": [{
                "physicalLocation": {
                    "artifactLocation": { "uri": RESULT_URI }
                }
            }],
            "relatedLocations": related,
            // GitHub Code Scanning tracks alerts by `primaryLocationLineHash` only.
            "partialFingerprints": {
                "primaryLocationLineHash": fingerprint,
                "aqkFinding/v1": fingerprint
            },
            "properties": {
                "findingId": f.id,
                "category": f.category,
                "severity": f.severity,
                "priority": f.severity.priority_code(),
                "status": f.status,
                "acceptedRisk": accepted,
                "reproducible": f.reproducible,
                "checks": f.check,
                "runId": run.run_id,
                "expected": f.expected,
                "observed": f.observed
            }
        }));
    }

    let rules: Vec<Value> = categories
        .into_iter()
        .map(|cat| {
            json!({
                "id": format!("aqk/{cat}"),
                "name": format!("AQK {cat}"),
                "shortDescription": { "text": format!("App Quality Kit {cat} finding") },
                "properties": { "category": cat }
            })
        })
        .collect();

    let sarif = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "aqk",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://casoon.github.io/app-quality-kit/",
                    "rules": rules
                }
            },
            "invocations": [{
                "executionSuccessful": true,
                "properties": {
                    "runId": run.run_id,
                    "project": run.project,
                    "mode": run.mode.to_string(),
                    "releaseStatus": evaluation.status.to_string(),
                    "releaseReason": evaluation.reason
                }
            }],
            "results": results
        }]
    });

    Ok(serde_json::to_string_pretty(&sarif)?)
}
