use anyhow::{Result, bail};
use aqk_core::doctor::{DiagnosticStatus, run_doctor};
use std::path::Path;

pub(crate) fn cmd_doctor(cwd: &Path) -> Result<()> {
    let report = run_doctor(cwd);
    println!("APP QUALITY KIT — Doctor\n");
    for item in &report.items {
        let badge = match item.status {
            DiagnosticStatus::Ok => "[OK]         ",
            DiagnosticStatus::NotChecked => "[NOT CHECKED]",
            DiagnosticStatus::Warning => "[WARN]       ",
            DiagnosticStatus::Error => "[ERROR]      ",
        };
        let ver = item
            .version
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default();
        println!("  {} {:<20}{} — {}", badge, item.name, ver, item.detail);
    }
    if report.has_errors() {
        bail!("Doctor found blocking safety or configuration errors.");
    }
    Ok(())
}
