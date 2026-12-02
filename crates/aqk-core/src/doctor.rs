use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticStatus {
    Ok,
    NotChecked,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticItem {
    pub name: String,
    pub category: String,
    pub status: DiagnosticStatus,
    pub version: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub items: Vec<DiagnosticItem>,
}

impl DoctorReport {
    pub fn tool_versions(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("aqk".to_string(), env!("CARGO_PKG_VERSION").to_string());
        for item in &self.items {
            if let Some(v) = &item.version {
                map.insert(item.name.clone(), v.clone());
            }
        }
        map
    }

    pub fn has_errors(&self) -> bool {
        self.items
            .iter()
            .any(|i| i.status == DiagnosticStatus::Error)
    }
}

pub fn run_doctor(project_root: &Path) -> DoctorReport {
    let mut items = Vec::new();

    // External tool checks: missing tools are explicitly reported as NotChecked (never fake pass)
    let tools: &[(&str, &str, &[&str], &str)] = &[
        (
            "node",
            "runtime",
            &["--version"],
            "Required for Playwright, WebdriverIO, and Tauri MCP",
        ),
        (
            "npm",
            "runtime",
            &["--version"],
            "Package runner for JS/TS adapters",
        ),
        (
            "ffmpeg",
            "video",
            &["-version"],
            "Required for video processing and thumbnail extraction",
        ),
        (
            "hyperframes",
            "video",
            &["--version"],
            "Required for tutorial video composition",
        ),
        (
            "gh",
            "publishing",
            &["--version"],
            "Optional: GitHub CLI for approval-gated issue export",
        ),
        (
            "codex",
            "agent",
            &["--version"],
            "Optional: Codex CLI for agent-mode reviews",
        ),
        (
            "claude",
            "agent",
            &["--version"],
            "Optional: Claude Code CLI for agent-mode reviews",
        ),
    ];

    for (cmd, category, args, hint) in tools {
        items.push(probe_command(cmd, category, args, hint));
    }

    if cfg!(target_os = "macos") {
        items.push(probe_command(
            "screencapture",
            "video",
            &["-h"],
            "macOS built-in screen/video recorder",
        ));
    }

    // Security check: Tauri MCP / WebDriver bridge must not be enabled unconditionally in production
    items.push(check_tauri_mcp_production_safety(project_root));

    // Security check: project.yaml allow_production_data
    items.push(check_project_safety(project_root));

    DoctorReport { items }
}

fn probe_command(cmd: &str, category: &str, args: &[&str], hint: &str) -> DiagnosticItem {
    match Command::new(cmd).args(args).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let first_line = stdout
                .lines()
                .next()
                .or_else(|| stderr.lines().next())
                .unwrap_or("available")
                .trim()
                .to_string();
            // `screencapture -h` exits non-zero on macOS even when installed
            if out.status.success() || cmd == "screencapture" {
                DiagnosticItem {
                    name: cmd.to_string(),
                    category: category.to_string(),
                    status: DiagnosticStatus::Ok,
                    // `screencapture` has no version flag; its usage text is not a version
                    version: (cmd != "screencapture").then_some(first_line),
                    detail: "Available".to_string(),
                }
            } else {
                DiagnosticItem {
                    name: cmd.to_string(),
                    category: category.to_string(),
                    status: DiagnosticStatus::NotChecked,
                    version: None,
                    detail: format!("Command returned non-zero status. {hint}"),
                }
            }
        }
        Err(_) => DiagnosticItem {
            name: cmd.to_string(),
            category: category.to_string(),
            status: DiagnosticStatus::NotChecked,
            version: None,
            detail: format!(
                "Not installed (checks requiring `{cmd}` will be marked `not_checked`). {hint}"
            ),
        },
    }
}

pub fn check_tauri_mcp_production_safety(project_root: &Path) -> DiagnosticItem {
    let Some(tauri_cargo) = find_tauri_cargo_toml(project_root) else {
        return DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::NotChecked,
            version: None,
            detail: "No src-tauri/Cargo.toml detected in project.".to_string(),
        };
    };

    let rel_display = tauri_cargo
        .strip_prefix(project_root)
        .unwrap_or(&tauri_cargo)
        .display()
        .to_string();
    let content = fs::read_to_string(&tauri_cargo).unwrap_or_default();
    let (mentions_mcp, unguarded) = scan_mcp_dependencies(&content);

    if unguarded {
        DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::Error,
            version: None,
            detail: format!(
                "Tauri MCP bridge appears in {rel_display} without `optional = true` or `[dev-dependencies]`. Gate it behind a dev/test feature so it never ships in production!"
            ),
        }
    } else if mentions_mcp {
        DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::Ok,
            version: None,
            detail: format!(
                "Tauri MCP bridge in {rel_display} is gated behind optional/dev configuration."
            ),
        }
    } else {
        DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::Ok,
            version: None,
            detail: format!(
                "No Tauri MCP bridge found in production dependencies ({rel_display})."
            ),
        }
    }
}

/// Returns `(mentions_mcp, unguarded)`. An MCP bridge dependency counts as guarded only when it
/// is declared under a `dev-dependencies` table or carries `optional = true` in its own entry.
fn scan_mcp_dependencies(content: &str) -> (bool, bool) {
    let mut mentions = false;
    let mut unguarded = false;
    let mut in_dev_table = false;
    let mut lines = content.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            let table = trimmed.trim_matches(|c| c == '[' || c == ']');
            in_dev_table = table.ends_with("dev-dependencies");
            if table.contains("tauri-plugin-mcp") || table.contains("mcp-bridge") {
                // `[dependencies.tauri-plugin-mcp]` style: scan the table body for `optional`.
                mentions = true;
                let mut optional = false;
                while let Some(next) = lines.peek() {
                    if next.trim().starts_with('[') {
                        break;
                    }
                    let next = lines.next().unwrap_or_default().replace(' ', "");
                    optional |= next.starts_with("optional=true");
                }
                if !optional && !in_dev_table {
                    unguarded = true;
                }
            }
            continue;
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        if key.starts_with("tauri-plugin-mcp") || key.contains("mcp-bridge") {
            mentions = true;
            let optional = trimmed.replace(' ', "").contains("optional=true");
            if !optional && !in_dev_table {
                unguarded = true;
            }
        }
    }
    (mentions, unguarded)
}

fn find_tauri_cargo_toml(project_root: &Path) -> Option<std::path::PathBuf> {
    let direct = project_root.join("src-tauri").join("Cargo.toml");
    if direct.is_file() {
        return Some(direct);
    }
    for entry in walkdir::WalkDir::new(project_root)
        .max_depth(3)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(name.as_ref(), "target" | "node_modules" | ".git" | ".aqk")
        })
        .flatten()
    {
        if entry.file_type().is_file()
            && entry.file_name() == "Cargo.toml"
            && entry
                .path()
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                == Some("src-tauri")
        {
            return Some(entry.into_path());
        }
    }
    None
}

fn check_project_safety(project_root: &Path) -> DiagnosticItem {
    let project_yaml = project_root.join(".aqk").join("project.yaml");
    if !project_yaml.is_file() {
        return DiagnosticItem {
            name: "project-config".to_string(),
            category: "config".to_string(),
            status: DiagnosticStatus::Warning,
            version: None,
            detail: "No .aqk/project.yaml found. Run `aqk init` to initialize this project."
                .to_string(),
        };
    }
    match crate::project::load_project(project_root) {
        Ok(cfg) => DiagnosticItem {
            name: "project-config".to_string(),
            category: "config".to_string(),
            status: DiagnosticStatus::Ok,
            version: None,
            detail: format!(
                "Loaded '{}' ({}), allow_production_data={}, require_approval={}",
                cfg.project.name,
                cfg.project.framework,
                cfg.testing.allow_production_data,
                cfg.publishing.require_approval
            ),
        },
        Err(err) => DiagnosticItem {
            name: "project-config".to_string(),
            category: "config".to_string(),
            status: DiagnosticStatus::Error,
            version: None,
            detail: err.to_string(),
        },
    }
}
