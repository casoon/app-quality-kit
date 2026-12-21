use anyhow::{Result, bail};
use aqk_core::models::{Finding, FindingStatus};
use std::process::Command;

/// Export a confirmed finding to a GitHub Issue using `gh issue create`.
/// Strictly enforces that the finding is confirmed and explicit user approval was granted.
pub fn export_finding_to_github_issue(
    finding: &Finding,
    repo: &str,
    approved: bool,
) -> Result<String> {
    if !approved {
        bail!("GitHub Issue creation blocked: explicit approval is required (pass `--approve`).");
    }
    if finding.status != FindingStatus::Confirmed {
        bail!(
            "Only confirmed findings can be exported to GitHub Issues (finding {} has status {:?}).",
            finding.id,
            finding.status
        );
    }

    let title = format!(
        "[{}] {}: {}",
        finding.severity.priority_code(),
        finding.id,
        finding.title
    );
    let steps = if finding.steps.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = finding
            .steps
            .iter()
            .enumerate()
            .map(|(n, s)| format!("{}. {s}", n + 1))
            .collect();
        format!("### Steps to reproduce\n{}\n\n", list.join("\n"))
    };
    let body = format!(
        "**Finding ID:** `{}`\n**Severity:** {}\n**Category:** `{}`\n**Reproducible:** {}\n\n{steps}### Expected\n{}\n\n### Observed\n{}\n\n### Recommendation\n{}\n",
        finding.id,
        finding.severity.display_label(),
        finding.category,
        finding.reproducible,
        finding.expected,
        finding.observed,
        finding.recommendation.as_deref().unwrap_or("—")
    );

    let output = Command::new("gh")
        .args([
            "issue", "create", "--repo", repo, "--title", &title, "--body", &body,
        ])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("`gh issue create` failed: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
