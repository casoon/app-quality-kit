use crate::models::{CheckOutcome, CheckResult, ExecutionMode, ProjectConfig, RunRecord, Scenario};
use crate::network::{allowed_hosts_env, host_allowed};
use crate::project::{AQK_DIR, current_platform, git_commit_short};
use crate::video::command_exists;
use anyhow::Result;
use chrono::Utc;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use uuid::Uuid;

/// What an adapter writes to stdout: the checks as a bare array, or, when it has warnings about
/// the run itself, `{"checks": [...], "warnings": ["..."]}`.
#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum AdapterOutputWire {
    Checks(Vec<CheckResult>),
    WithWarnings {
        checks: Vec<CheckResult>,
        #[serde(default)]
        warnings: Vec<String>,
    },
}

#[derive(Debug)]
struct AdapterOutput {
    checks: Vec<CheckResult>,
    warnings: Vec<String>,
}

fn parse_adapter_output(stdout: &str) -> Option<AdapterOutput> {
    Some(match serde_json::from_str(stdout).ok()? {
        AdapterOutputWire::Checks(checks) => AdapterOutput {
            checks,
            warnings: Vec::new(),
        },
        AdapterOutputWire::WithWarnings { checks, warnings } => AdapterOutput {
            checks,
            warnings: warnings
                .into_iter()
                .filter(|w| !w.trim().is_empty())
                .collect(),
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomatedDriver {
    WebdriverIo,
    Playwright,
}

impl AutomatedDriver {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WebdriverIo => "webdriverio",
            Self::Playwright => "playwright",
        }
    }

    /// The driver of a run without `--driver`. The WebdriverIO adapter only starts Tauri apps, so a
    /// web project always gets Playwright, whatever `drivers.regression` says.
    pub fn for_project(project: &ProjectConfig) -> Self {
        match project.drivers.regression.as_deref() {
            _ if project.project.framework == "web" => Self::Playwright,
            Some("playwright") => Self::Playwright,
            _ => Self::WebdriverIo,
        }
    }
}

pub fn run_fixture_reset(project_root: &Path, project: &ProjectConfig) -> Result<Option<String>> {
    if !project.testing.reset_before_run {
        return Ok(None);
    }
    let Some(cmd_str) = &project.testing.reset_command else {
        return Ok(Some(
            "reset_before_run=true (no custom reset_command configured)".to_string(),
        ));
    };
    let (shell, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };
    let status = Command::new(shell)
        .arg(flag)
        .arg(cmd_str)
        .current_dir(project_root)
        .status()?;
    if !status.success() {
        anyhow::bail!("Fixture reset command failed with exit status: {status}");
    }
    Ok(Some(format!("Fixture reset executed: {cmd_str}")))
}

/// Dependency that must be installed in `adapters/<driver>/node_modules` for live execution.
fn adapter_dependency(driver: AutomatedDriver) -> [&'static str; 2] {
    match driver {
        AutomatedDriver::Playwright => ["@playwright", "test"],
        AutomatedDriver::WebdriverIo => ["@wdio", "cli"],
    }
}

/// Masks secrets in the JSON evidence an adapter wrote (axe results quote the page's HTML).
fn redact_json_evidence(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let original: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let mut masked = original.clone();
        crate::redact::redact_json(&mut masked);
        if masked != original {
            std::fs::write(&path, serde_json::to_string_pretty(&masked)?)?;
        }
    }
    Ok(())
}

/// Runs an automated scenario via the configured TypeScript adapter (WebdriverIO or Playwright).
/// Live unless `AQK_DRY_RUN=1` is set in the environment; see [`run_automated_scenario_with`].
pub fn run_automated_scenario(
    kit_root: &Path,
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
    driver: AutomatedDriver,
) -> Result<RunRecord> {
    let dry_run = std::env::var("AQK_DRY_RUN").is_ok_and(|v| v == "1");
    run_automated_scenario_with(kit_root, project_root, project, scenario, driver, dry_run)
}

/// Runs an automated scenario via the configured TypeScript adapter.
/// With `dry_run`, or when the adapter's dependencies are not installed, the adapter does not
/// start a session and every check is `not_checked`; the same holds if Node is missing.
/// A pass is never simulated.
pub fn run_automated_scenario_with(
    kit_root: &Path,
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
    driver: AutomatedDriver,
    dry_run: bool,
) -> Result<RunRecord> {
    run_automated_scenario_recorded(
        kit_root,
        project_root,
        project,
        scenario,
        driver,
        dry_run,
        false,
    )
}

/// Like [`run_automated_scenario_with`]; with `record` the adapter also writes a screen recording
/// and an interaction trace to `.aqk/runs/<run-id>/recording/` (`interaction-trace.json` and
/// `recording.webm` for Playwright, `recording.mp4` for WebdriverIO, which captures the app
/// window with ffmpeg and skips the video with a run warning if that is not possible). The
/// `CheckResult` contract is unchanged; trace and video are plain files.
pub fn run_automated_scenario_recorded(
    kit_root: &Path,
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
    driver: AutomatedDriver,
    dry_run: bool,
    record: bool,
) -> Result<RunRecord> {
    let run_id = format!(
        "run-{}-{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        &Uuid::new_v4().to_string()[..6]
    );
    let started_at = Utc::now();
    let mut tool_versions = BTreeMap::new();
    tool_versions.insert("aqk".to_string(), env!("CARGO_PKG_VERSION").to_string());
    tool_versions.insert("driver".to_string(), driver.as_str().to_string());

    let mut checks = Vec::new();
    let mut warnings = Vec::new();

    let blocked = if !command_exists("node") {
        Some("Node.js not installed; automated driver could not execute.".to_string())
    } else if driver == AutomatedDriver::Playwright && !dry_run && project.application.url.is_none()
    {
        Some(
            "application.url is not set in .aqk/project.yaml; the adapter was not started. Set it to the address the app under test is served at."
                .to_string(),
        )
    } else {
        project
            .application
            .url
            .as_deref()
            .filter(|url| !host_allowed(url, &project.testing.allowed_hosts))
            .map(|url| {
                format!(
                    "application.url '{url}' is neither local nor listed in testing.allowed_hosts; the adapter was not started. Automated runs only target local or listed test hosts."
                )
            })
    };
    if let Some(note) = blocked {
        for (idx, step) in scenario.steps.iter().enumerate() {
            checks.push(CheckResult {
                reason: None,
                id: format!("step-{:02}", idx + 1),
                category: scenario
                    .category
                    .clone()
                    .unwrap_or_else(|| "functional".to_string()),
                title: format!("Step {}: {}", idx + 1, step.action),
                outcome: CheckOutcome::NotChecked,
                note: Some(note.clone()),
                evidence: Vec::new(),
                step: None,
                resolution: None,
            });
        }
        return Ok(RunRecord {
            warnings: Vec::new(),
            run_id,
            project: project.project.name.clone(),
            started_at,
            finished_at: Some(Utc::now()),
            mode: ExecutionMode::Automated,
            workflow: None,
            retest_of: None,
            skill: Some("aqk-regression-testing".to_string()),
            scenario: Some(scenario.id.clone()),
            platform: Some(current_platform().to_string()),
            git_commit: git_commit_short(project_root),
            tool_versions,
            checks,
            findings: Vec::new(),
        });
    }

    let (adapter_dir, adapter_source) =
        crate::kit::resolve_adapter_dir(Some(kit_root), driver.as_str())?;
    let runner_script = adapter_dir.join("run-scenario.mjs");
    if !runner_script.is_file() {
        checks.push(CheckResult {
            reason: None,
            id: "adapter-check".to_string(),
            category: "functional".to_string(),
            title: format!("Invoke {} adapter", driver.as_str()),
            outcome: CheckOutcome::NotChecked,
            note: Some(format!(
                "Adapter runner script not found at {}",
                runner_script.display()
            )),
            evidence: Vec::new(),
            step: None,
            resolution: None,
        });
    } else {
        let scenario_json = serde_json::to_string(scenario)?;
        let deps_installed = adapter_dependency(driver)
            .iter()
            .fold(adapter_dir.join("node_modules"), |p, part| p.join(part))
            .is_dir();
        // The reset changes the project's test data, so it runs only when the adapter really
        // drives the app: never for a dry run or when the adapter cannot start.
        if deps_installed && !dry_run {
            run_fixture_reset(project_root, project)?;
        }
        if !deps_installed && !dry_run {
            eprintln!(
                "aqk: {} dependencies are not installed ({}); every check will be not_checked. Run `npm install` in {} (see `aqk doctor`).",
                driver.as_str(),
                adapter_source.describe(),
                adapter_dir.display()
            );
        }
        let mut cmd = Command::new("node");
        cmd.arg(&runner_script)
            .env("AQK_SCENARIO_JSON", scenario_json)
            .env("AQK_PROJECT_ROOT", project_root)
            .env(
                "AQK_DRY_RUN",
                if dry_run || !deps_installed { "1" } else { "0" },
            )
            .env("AQK_RUN_ID", &run_id)
            .env(
                "AQK_ALLOWED_HOSTS",
                allowed_hosts_env(&project.testing.allowed_hosts),
            )
            .current_dir(&adapter_dir);
        if record {
            cmd.env("AQK_RECORD", "1");
        }
        if let Some(cached) = crate::step_cache::replay_json(project_root, project, scenario)? {
            cmd.env("AQK_STEP_CACHE_JSON", cached);
        }
        if let Some(url) = &project.application.url {
            cmd.env("AQK_APP_URL", url);
        }
        if let Some(binary) = &project.application.binary {
            cmd.env("AQK_APP_BINARY", binary);
        }
        let output = cmd.output()?;
        redact_json_evidence(
            &project_root
                .join(AQK_DIR)
                .join("runs")
                .join(&run_id)
                .join("evidence"),
        )?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(parsed) = parse_adapter_output(&stdout) {
                checks = parsed.checks;
                warnings = parsed.warnings;
                crate::visual::apply_baselines(
                    project_root,
                    &scenario.id,
                    &scenario.assertions,
                    &mut checks,
                );
            } else {
                checks.push(CheckResult {
                    reason: None,
                    id: "adapter-output".to_string(),
                    category: "functional".to_string(),
                    title: format!("Execute {} adapter", driver.as_str()),
                    outcome: CheckOutcome::NotChecked,
                    note: Some(format!(
                        "Adapter exited 0 without structured CheckResult JSON: {}",
                        stdout.trim()
                    )),
                    evidence: Vec::new(),
                    step: None,
                    resolution: None,
                });
            }
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            checks.push(CheckResult {
                reason: None,
                id: "adapter-execution".to_string(),
                category: "functional".to_string(),
                title: format!("Execute {} adapter", driver.as_str()),
                outcome: CheckOutcome::NotChecked,
                note: Some(format!(
                    "Adapter exited with {}; the app was not tested. {}",
                    output.status,
                    stderr.trim()
                )),
                evidence: Vec::new(),
                step: None,
                resolution: None,
            });
        }
    }

    // Adapter output and stderr can echo secrets from the app under test.
    for check in &mut checks {
        crate::redact::redact_opt(&mut check.note);
    }
    for w in &mut warnings {
        *w = crate::redact::redact(w).into_owned();
    }
    Ok(RunRecord {
        warnings,
        run_id,
        project: project.project.name.clone(),
        started_at,
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Automated,
        workflow: None,
        retest_of: None,
        skill: Some("aqk-regression-testing".to_string()),
        scenario: Some(scenario.id.clone()),
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(project_root),
        tool_versions,
        checks,
        findings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECK: &str =
        r#"{"id":"step-01","category":"functional","title":"Step 1: click","outcome":"passed"}"#;

    #[test]
    fn adapter_output_as_bare_array_has_no_warnings() {
        let out = parse_adapter_output(&format!("[{CHECK}]")).unwrap();
        assert_eq!(out.checks.len(), 1);
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn adapter_output_with_warnings_keeps_them_and_drops_blank_ones() {
        let out = parse_adapter_output(&format!(
            r#"{{"checks":[{CHECK}],"warnings":["App window not visible"," "]}}"#
        ))
        .unwrap();
        assert_eq!(out.checks.len(), 1);
        assert_eq!(out.warnings, vec!["App window not visible".to_string()]);
    }

    #[test]
    fn adapter_output_that_is_neither_shape_is_rejected() {
        assert!(parse_adapter_output(r#"{"warnings":["x"]}"#).is_none());
        assert!(parse_adapter_output("not json").is_none());
    }
}
