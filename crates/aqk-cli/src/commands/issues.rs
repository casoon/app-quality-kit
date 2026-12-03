use anyhow::Result;
use aqk_core::models::{Finding, FindingStatus};
use aqk_core::project::load_latest_run;
use aqk_report::export_finding_to_github_issue;
use std::path::Path;

pub(crate) fn cmd_export(cwd: &Path, repo: String, approve: bool) -> Result<()> {
    let (_, latest) = load_latest_run(cwd)?;
    let confirmed: Vec<&Finding> = latest
        .findings
        .iter()
        .filter(|f| f.status == FindingStatus::Confirmed)
        .collect();
    if confirmed.is_empty() {
        println!(
            "No confirmed findings to export in run '{}'.",
            latest.run_id
        );
        return Ok(());
    }
    for finding in confirmed {
        let url = export_finding_to_github_issue(finding, &repo, approve)?;
        println!("Created issue for {}: {}", finding.id, url);
    }
    Ok(())
}
