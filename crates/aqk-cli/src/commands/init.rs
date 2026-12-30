use crate::commands::common::relative;
use anyhow::Result;
use aqk_core::project::{detect_init_defaults, init_project};
use std::path::Path;

pub(crate) fn cmd_init(
    cwd: &Path,
    name: Option<String>,
    framework: Option<String>,
    start: Option<String>,
) -> Result<()> {
    let project_name = name.unwrap_or_else(|| {
        cwd.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("my-app")
            .to_string()
    });
    let detected = detect_init_defaults(cwd);
    let framework = framework.unwrap_or_else(|| {
        println!(
            "framework: {} ({})",
            detected.framework, detected.framework_source
        );
        detected.framework.clone()
    });
    let start = start.unwrap_or_else(|| {
        println!("start: {} ({})", detected.start, detected.start_source);
        detected.start.clone()
    });
    let dir = init_project(cwd, &project_name, &framework, &start)?;
    println!(
        "Initialized AQK project in {}",
        relative(&dir, cwd).display()
    );
    println!("Next steps:");
    if framework == "web" {
        println!(
            "  1. Review .aqk/project.yaml and set application.url (required for automated runs)"
        );
    } else {
        println!("  1. Review .aqk/project.yaml");
    }
    println!("  2. Run `aqk doctor` to verify tools and safety");
    println!("  3. Run `aqk review usability --manual` or `aqk` for the interactive menu");
    Ok(())
}
