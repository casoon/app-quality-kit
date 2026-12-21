use crate::network::{host_allowed, host_port};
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

/// Outcome of attempting to install missing dependencies for a single adapter.
#[derive(Debug, Clone)]
pub struct AdapterFixResult {
    pub adapter: String,
    pub path: Option<String>,
    pub fixed: bool,
    pub detail: String,
}

/// Installs npm dependencies for any configured Node adapter whose required package
/// is not yet installed. Skips safely when `npm` is unavailable or when an adapter
/// directory cannot be resolved; never reports `fixed: true` unless `npm install` exits 0.
pub fn fix_missing_adapters(kit_root: Option<&Path>, project_root: &Path) -> Vec<AdapterFixResult> {
    let mut results = Vec::new();
    let npm_available = Command::new("npm")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !npm_available {
        results.push(AdapterFixResult {
            adapter: "npm".to_string(),
            path: None,
            fixed: false,
            detail: "npm is not available on PATH; cannot install adapter dependencies."
                .to_string(),
        });
        return results;
    }

    let project = crate::project::load_project(project_root).ok();
    let mut targets: Vec<(&str, &[&str])> = Vec::new();
    if let Some(proj) = &project {
        let configured: Vec<&str> = [
            &proj.drivers.primary,
            &proj.drivers.regression,
            &proj.drivers.frontend,
        ]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
        if configured.contains(&"playwright") {
            targets.push(("playwright", &["@playwright", "test"]));
        }
        if configured.contains(&"webdriverio") {
            targets.push(("webdriverio", &["@wdio", "cli"]));
        }
        if proj.video.renderer == "hyperframes" {
            targets.push(("hyperframes", &["hyperframes"]));
        }
    } else {
        targets.push(("playwright", &["@playwright", "test"]));
    }

    for (adapter, pkg) in targets {
        let (adapter_dir, _) = match crate::kit::resolve_adapter_dir(kit_root, adapter) {
            Ok(found) => found,
            Err(err) => {
                results.push(AdapterFixResult {
                    adapter: adapter.to_string(),
                    path: None,
                    fixed: false,
                    detail: format!("could not resolve adapter directory: {err:#}"),
                });
                continue;
            }
        };
        let pkg_json = pkg
            .iter()
            .fold(adapter_dir.join("node_modules"), |p, part| p.join(part))
            .join("package.json");
        if pkg_json.is_file() {
            results.push(AdapterFixResult {
                adapter: adapter.to_string(),
                path: Some(adapter_dir.display().to_string()),
                fixed: false,
                detail: "already installed.".to_string(),
            });
            continue;
        }
        if !adapter_dir.join("package.json").is_file() {
            results.push(AdapterFixResult {
                adapter: adapter.to_string(),
                path: Some(adapter_dir.display().to_string()),
                fixed: false,
                detail: "no package.json found; skipped.".to_string(),
            });
            continue;
        }
        let status = Command::new("npm")
            .args(["install", "--no-audit", "--no-fund"])
            .current_dir(&adapter_dir)
            .status();
        match status {
            Ok(s) if s.success() => results.push(AdapterFixResult {
                adapter: adapter.to_string(),
                path: Some(adapter_dir.display().to_string()),
                fixed: true,
                detail: "installed dependencies via npm install.".to_string(),
            }),
            Ok(s) => results.push(AdapterFixResult {
                adapter: adapter.to_string(),
                path: Some(adapter_dir.display().to_string()),
                fixed: false,
                detail: format!("npm install exited with {s}."),
            }),
            Err(err) => results.push(AdapterFixResult {
                adapter: adapter.to_string(),
                path: Some(adapter_dir.display().to_string()),
                fixed: false,
                detail: format!("failed to run npm install: {err}."),
            }),
        }
    }
    results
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
            "Required for tutorial video rendering (or installed in the hyperframes adapter, see hyperframes-adapter)",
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

    if let Ok(cfg) = crate::project::load_project(project_root) {
        items.push(check_app_url(
            cfg.application.url.as_deref(),
            &cfg.testing.allowed_hosts,
        ));
        items.extend(check_knowledge(project_root, &cfg.knowledge));
        let kit_root = crate::skills::find_kit_root();
        items.extend(check_drivers(&cfg.drivers, kit_root.as_deref()));
        items.extend(check_video_renderer(&cfg.video, kit_root.as_deref()));
    }

    DoctorReport { items }
}

fn item(name: &str, category: &str, status: DiagnosticStatus, detail: String) -> DiagnosticItem {
    DiagnosticItem {
        name: name.to_string(),
        category: category.to_string(),
        status,
        version: None,
        detail,
    }
}

/// Warns about `knowledge` entries whose hint file is missing or lies outside `.aqk/`.
/// Returns nothing when no entries are configured.
pub fn check_knowledge(
    project_root: &Path,
    entries: &[crate::models::KnowledgeEntry],
) -> Option<DiagnosticItem> {
    if entries.is_empty() {
        return None;
    }
    let broken: Vec<&str> = entries
        .iter()
        .filter(|e| !crate::knowledge::entry_file_exists(project_root, e))
        .map(|e| e.file.as_str())
        .collect();
    Some(if broken.is_empty() {
        item(
            "knowledge",
            "config",
            DiagnosticStatus::Ok,
            format!("{} hint file(s) found.", entries.len()),
        )
    } else {
        item(
            "knowledge",
            "config",
            DiagnosticStatus::Warning,
            format!(
                "knowledge entries point to missing files (or outside .aqk/): {}.",
                broken.join(", ")
            ),
        )
    })
}

/// `application.url` must be set for browser scenarios; if it is, the host must accept a TCP
/// connection and be local or listed in `testing.allowed_hosts`. An unreachable app is a warning: it may simply not be started yet.
pub fn check_app_url(url: Option<&str>, allowed_hosts: &[String]) -> DiagnosticItem {
    let Some(url) = url else {
        return item(
            "app-url",
            "config",
            DiagnosticStatus::Warning,
            "application.url is not set; Playwright scenarios have no page to open.".to_string(),
        );
    };
    let Some((host, port)) = host_port(url) else {
        return item(
            "app-url",
            "config",
            DiagnosticStatus::Error,
            format!("application.url '{url}' is not an http(s) URL."),
        );
    };
    if !host_allowed(url, allowed_hosts) {
        return item(
            "app-url",
            "config",
            DiagnosticStatus::Error,
            format!(
                "application.url host '{host}' is neither local nor listed in testing.allowed_hosts. Automated and agent runs only target local hosts or listed test hosts. If this is a test or staging host, add it under `testing.allowed_hosts` in .aqk/project.yaml; never list a production host."
            ),
        );
    }
    let reachable = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port))
        .map(|addrs| {
            addrs.into_iter().any(|a| {
                std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(500))
                    .is_ok()
            })
        })
        .unwrap_or(false);
    if reachable {
        item(
            "app-url",
            "config",
            DiagnosticStatus::Ok,
            format!("{url} accepts connections."),
        )
    } else {
        item(
            "app-url",
            "config",
            DiagnosticStatus::Warning,
            format!("{url} is not reachable; start the app (`application.start`) before a run."),
        )
    }
}

/// One item per configured driver. Node adapters are checked for installed dependencies; drivers
/// that live in the agent session (`tauri-mcp`, `computer-use`) cannot be verified from here and
/// are reported as `not_checked`, never as available.
pub fn check_drivers(
    drivers: &crate::models::DriversConfig,
    kit_root: Option<&Path>,
) -> Vec<DiagnosticItem> {
    let mut configured: Vec<&str> = [&drivers.primary, &drivers.regression, &drivers.frontend]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .filter(|d| *d != "manual")
        .collect();
    configured.sort_unstable();
    configured.dedup();
    let mut items = Vec::new();
    for driver in configured {
        let name = format!("driver-{driver}");
        match driver {
            "playwright" => {
                items.push(check_adapter(kit_root, "playwright", &["@playwright", "test"], &name, DRIVER));
                items.push(check_adapter(
                    kit_root,
                    "playwright",
                    &["@axe-core", "playwright"],
                    "axe-core",
                    DRIVER,
                ));
            }
            "webdriverio" => {
                items.push(check_adapter(kit_root, "webdriverio", &["@wdio", "cli"], &name, DRIVER));
                items.push(check_adapter(
                    kit_root,
                    "webdriverio",
                    &["@wdio", "tauri-service"],
                    "wdio-tauri-service",
                    DRIVER,
                ));
            }
            _ => items.push(item(
                &name,
                "driver",
                DiagnosticStatus::NotChecked,
                format!(
                    "`{driver}` runs inside the agent session; doctor cannot verify it. Check that the agent has it connected before an agent run."
                ),
            )),
        }
    }
    items
}

/// Category and consequence of a missing adapter package, for the doctor item.
struct AdapterUse {
    category: &'static str,
    until: &'static str,
}

const DRIVER: AdapterUse = AdapterUse {
    category: "driver",
    until: "automated runs are not_checked",
};

const RENDERER: AdapterUse = AdapterUse {
    category: "video",
    until: "the HyperFrames CLI must be on PATH (or set AQK_HYPERFRAMES_CMD), otherwise `render-tutorial.mjs` writes the composition without rendering",
};

/// The HyperFrames adapter (`render-tutorial.mjs`), checked when the project renders with it.
pub fn check_video_renderer(
    video: &crate::models::VideoConfig,
    kit_root: Option<&Path>,
) -> Option<DiagnosticItem> {
    (video.renderer == "hyperframes").then(|| {
        check_adapter(
            kit_root,
            "hyperframes",
            &["hyperframes"],
            "hyperframes-adapter",
            RENDERER,
        )
    })
}

fn check_adapter(
    kit_root: Option<&Path>,
    adapter: &str,
    package: &[&str],
    name: &str,
    usage: AdapterUse,
) -> DiagnosticItem {
    let (adapter_dir, source) = match crate::kit::resolve_adapter_dir(kit_root, adapter) {
        Ok(found) => found,
        Err(err) => {
            return item(
                name,
                usage.category,
                DiagnosticStatus::NotChecked,
                format!(
                    "adapters/{adapter} could not be resolved: {err:#}. Set AQK_HOME to a checkout, or check that the cache directory is writable."
                ),
            );
        }
    };
    let package_dir = package
        .iter()
        .fold(adapter_dir.join("node_modules"), |p, part| p.join(part));
    let package_name = package.join("/");
    let version = fs::read_to_string(package_dir.join("package.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v["version"].as_str().map(str::to_string));
    match version {
        Some(version) => DiagnosticItem {
            version: Some(version),
            ..item(
                name,
                usage.category,
                DiagnosticStatus::Ok,
                format!(
                    "{package_name} installed in {} ({})",
                    adapter_dir.display(),
                    source.describe()
                ),
            )
        },
        None => item(
            name,
            usage.category,
            DiagnosticStatus::Warning,
            format!(
                "{package_name} is not installed; adapters resolve from the {}. Run `npm install` in {}{}. Until then {}.",
                source.describe(),
                adapter_dir.display(),
                if adapter == "playwright" {
                    " and then `npx playwright install chromium`"
                } else {
                    ""
                },
                usage.until
            ),
        ),
    }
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
                "Tauri MCP/WebDriver bridge appears in {rel_display} without `optional = true` or `[dev-dependencies]`. Gate it behind a dev/test feature so it never ships in production!"
            ),
        }
    } else if mentions_mcp {
        DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::Ok,
            version: None,
            detail: format!(
                "Tauri MCP/WebDriver bridge in {rel_display} is gated behind optional/dev configuration."
            ),
        }
    } else {
        DiagnosticItem {
            name: "tauri-mcp-safety".to_string(),
            category: "security".to_string(),
            status: DiagnosticStatus::Ok,
            version: None,
            detail: format!(
                "No Tauri MCP/WebDriver bridge found in production dependencies ({rel_display})."
            ),
        }
    }
}

/// Crates that open the app to remote control: Tauri MCP bridges and WebDriver plugins
/// (`tauri-plugin-wdio`, `tauri-plugin-wdio-webdriver`, `tauri-plugin-webdriver`).
fn is_bridge_name(name: &str) -> bool {
    name.contains("tauri-plugin-mcp")
        || name.contains("mcp-bridge")
        || name.contains("tauri-plugin-wdio")
        || name.contains("tauri-plugin-webdriver")
}

/// Returns `(mentions_bridge, unguarded)`. A bridge dependency counts as guarded only when it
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
            if is_bridge_name(table) {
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
        if is_bridge_name(key) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{DriversConfig, KnowledgeEntry};

    #[test]
    fn knowledge_warns_about_missing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let entry = |file: &str| KnowledgeEntry {
            pattern: "/a".into(),
            file: file.into(),
        };
        assert!(check_knowledge(tmp.path(), &[]).is_none());
        fs::create_dir_all(tmp.path().join(".aqk/knowledge")).unwrap();
        fs::write(tmp.path().join(".aqk/knowledge/a.md"), "x").unwrap();
        let ok = check_knowledge(tmp.path(), &[entry("knowledge/a.md")]).unwrap();
        assert_eq!(ok.status, DiagnosticStatus::Ok);
        let warn = check_knowledge(
            tmp.path(),
            &[entry("knowledge/a.md"), entry("knowledge/b.md")],
        )
        .unwrap();
        assert_eq!(warn.status, DiagnosticStatus::Warning);
        assert!(warn.detail.contains("knowledge/b.md"));
    }

    #[test]
    fn app_url_missing_or_closed_is_a_warning() {
        assert_eq!(check_app_url(None, &[]).status, DiagnosticStatus::Warning);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}");
        assert_eq!(check_app_url(Some(&url), &[]).status, DiagnosticStatus::Ok);
        drop(listener);
        assert_eq!(
            check_app_url(Some(&url), &[]).status,
            DiagnosticStatus::Warning
        );
        assert_eq!(
            check_app_url(Some("localhost:1"), &[]).status,
            DiagnosticStatus::Error
        );
    }

    #[test]
    fn app_url_outside_allowed_hosts_is_an_error() {
        let item = check_app_url(Some("https://example.com"), &[]);
        assert_eq!(item.status, DiagnosticStatus::Error);
        assert!(item.detail.contains("testing.allowed_hosts"));
        assert!(item.detail.contains("never list a production host"));
        let listed = check_app_url(Some("https://example.com"), &["example.com".to_string()]);
        assert_ne!(listed.status, DiagnosticStatus::Error);
    }

    #[test]
    fn drivers_are_never_reported_available_without_evidence() {
        let kit = tempfile::tempdir().unwrap();
        let adapter = kit.path().join("adapters/playwright");
        fs::create_dir_all(&adapter).unwrap();
        fs::write(adapter.join("package.json"), "{}").unwrap();
        let drivers = DriversConfig {
            primary: Some("tauri-mcp".into()),
            regression: Some("manual".into()),
            frontend: Some("playwright".into()),
        };
        let items = check_drivers(&drivers, Some(kit.path()));
        let status = |n: &str| items.iter().find(|i| i.name == n).unwrap().status;
        assert_eq!(status("driver-tauri-mcp"), DiagnosticStatus::NotChecked);
        assert_eq!(status("driver-playwright"), DiagnosticStatus::Warning);
        assert_eq!(status("axe-core"), DiagnosticStatus::Warning);
        assert_eq!(items.len(), 3);

        let pkg = adapter.join("node_modules/@playwright/test");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("package.json"), r#"{"version":"1.65.2"}"#).unwrap();
        let items = check_drivers(&drivers, Some(kit.path()));
        let pw = items
            .iter()
            .find(|i| i.name == "driver-playwright")
            .unwrap();
        assert_eq!(pw.status, DiagnosticStatus::Ok);
        assert_eq!(pw.version.as_deref(), Some("1.65.2"));
    }

    #[test]
    fn hyperframes_adapter_is_checked_only_for_the_hyperframes_renderer() {
        let kit = tempfile::tempdir().unwrap();
        let adapter = kit.path().join("adapters/hyperframes");
        fs::create_dir_all(&adapter).unwrap();
        fs::write(adapter.join("package.json"), "{}").unwrap();
        let mut video = crate::models::VideoConfig::default();
        let item = check_video_renderer(&video, Some(kit.path())).unwrap();
        assert_eq!(item.status, DiagnosticStatus::Warning);
        assert_eq!(item.category, "video");
        assert!(item.detail.contains("AQK_HYPERFRAMES_CMD"));

        let cli = adapter.join("node_modules/hyperframes");
        fs::create_dir_all(&cli).unwrap();
        fs::write(cli.join("package.json"), r#"{"version":"0.10.15"}"#).unwrap();
        let item = check_video_renderer(&video, Some(kit.path())).unwrap();
        assert_eq!(item.status, DiagnosticStatus::Ok);

        video.renderer = "ffmpeg".into();
        assert!(check_video_renderer(&video, Some(kit.path())).is_none());
    }
}
