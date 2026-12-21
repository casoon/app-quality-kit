use anyhow::{Result, bail};
use aqk_core::doctor::{DiagnosticStatus, fix_missing_adapters, run_doctor};
use aqk_core::kit::resolve_kit_root;
use std::path::Path;

pub(crate) fn cmd_doctor(cwd: &Path, fix: bool) -> Result<()> {
    if fix {
        println!("APP QUALITY KIT — Doctor --fix\n");
        let fixes = fix_missing_adapters(resolve_kit_root().as_deref(), cwd);
        for f in &fixes {
            let tag = if f.fixed { "[FIXED]" } else { "[INFO] " };
            let loc = f
                .path
                .as_deref()
                .map(|p| format!(" ({p})"))
                .unwrap_or_default();
            println!("  {tag} {:<14}{loc} — {}", f.adapter, f.detail);
        }
        println!();
    }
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
