use crate::models::{ProjectConfig, RunRecord, Scenario, Workflow};
use crate::schema::{SchemaKind, validate_yaml_str};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const AQK_DIR: &str = ".aqk";

/// Path of a `run.json` and its parsed record.
pub type RunEntry = (PathBuf, RunRecord);

pub fn init_project(
    project_root: &Path,
    name: &str,
    framework: &str,
    start_cmd: &str,
) -> Result<PathBuf> {
    let aqk_dir = project_root.join(AQK_DIR);
    for sub in ["scenarios", "fixtures", "baselines", "tests", "runs"] {
        fs::create_dir_all(aqk_dir.join(sub))?;
    }

    let gitignore = aqk_dir.join(".gitignore");
    if !gitignore.exists() {
        fs::write(
            &gitignore,
            "# Local AQK run artifacts (reports, screenshots, recordings)\nruns/\n",
        )?;
    }

    let project_yaml = aqk_dir.join("project.yaml");
    if !project_yaml.exists() {
        let content = format!(
            r#"project:
  name: {name}
  framework: {framework}
  version: 2

application:
  start: {start_cmd}
  platform: [macos, windows, linux]

drivers:
  primary: tauri-mcp
  regression: webdriverio
  frontend: playwright

testing:
  environment: development
  data: fixtures/
  reset_before_run: true
  allow_production_data: false
  # allowed_hosts: [staging.example.com]  # extra test hosts; local hosts are always allowed

review:
  language: en
  themes: [light, dark]
  window_sizes: [[1024, 768], [1440, 900], [1920, 1080]]

video:
  enabled: false
  renderer: hyperframes
  resolution: [2560, 1440]
  narration: false
  captions: true

publishing:
  youtube: false
  github_issues: false
  require_approval: true
"#
        );
        validate_yaml_str(SchemaKind::Project, &content)?;
        fs::write(&project_yaml, content)?;
    }

    let sample_scenario = aqk_dir.join("scenarios").join("smoke-check.yaml");
    if !sample_scenario.exists() {
        let content = r#"id: smoke-check
title: Application smoke check
objective: Verify the application starts in test mode and renders its primary view without errors.
category: navigation
preconditions:
  - demo_data_loaded
steps:
  - action: open_navigation
    target:
      role: navigation
    expect:
      type: visible
      target:
        role: main
      description: Main application view is visible.
assertions:
  - id: no_console_errors
    type: no_console_errors
    description: Zero unhandled console errors during startup.
review: [navigation, usability]
"#;
        validate_yaml_str(SchemaKind::Scenario, content)?;
        fs::write(&sample_scenario, content)?;
    }

    Ok(aqk_dir)
}

pub fn load_project(project_root: &Path) -> Result<ProjectConfig> {
    let path = project_root.join(AQK_DIR).join("project.yaml");
    let raw = fs::read_to_string(&path).with_context(|| {
        format!(
            "Project config not found at {}. Run `aqk init` first.",
            path.display()
        )
    })?;
    validate_yaml_str(SchemaKind::Project, &raw)?;
    let cfg: ProjectConfig = serde_yaml_ng::from_str(&raw)?;
    if cfg.testing.allow_production_data {
        bail!("Safety violation: testing.allow_production_data must be false for AQK runs.");
    }
    Ok(cfg)
}

pub fn load_scenario(
    project_root: &Path,
    kit_root: Option<&Path>,
    scenario_id: &str,
) -> Result<Scenario> {
    let mut candidates = vec![
        project_root
            .join(AQK_DIR)
            .join("scenarios")
            .join(format!("{scenario_id}.yaml")),
        project_root
            .join(AQK_DIR)
            .join("scenarios")
            .join(format!("{scenario_id}.yml")),
        PathBuf::from(scenario_id),
    ];
    if let Some(kr) = kit_root {
        let scenarios_dir = kr.join("scenarios");
        if scenarios_dir.is_dir() {
            for entry in walkdir::WalkDir::new(scenarios_dir).into_iter().flatten() {
                if entry.file_type().is_file() {
                    let stem = entry
                        .path()
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if stem == scenario_id {
                        candidates.push(entry.path().to_path_buf());
                    }
                }
            }
        }
    }

    for path in candidates {
        if path.is_file() {
            let raw = fs::read_to_string(&path)?;
            validate_yaml_str(SchemaKind::Scenario, &raw)?;
            let scenario: Scenario = serde_yaml_ng::from_str(&raw)?;
            return Ok(scenario);
        }
    }

    bail!(
        "Scenario '{}' not found in .aqk/scenarios/ or kit scenarios/.",
        scenario_id
    )
}

pub fn load_workflow(kit_root: &Path, project_root: &Path, workflow_id: &str) -> Result<Workflow> {
    let candidates = [
        project_root
            .join(AQK_DIR)
            .join("workflows")
            .join(format!("{workflow_id}.yaml")),
        kit_root
            .join("workflows")
            .join(format!("{workflow_id}.yaml")),
        PathBuf::from(workflow_id),
    ];
    for path in candidates {
        if path.is_file() {
            let raw = fs::read_to_string(&path)?;
            validate_yaml_str(SchemaKind::Workflow, &raw)?;
            let wf: Workflow = serde_yaml_ng::from_str(&raw)?;
            return Ok(wf);
        }
    }
    bail!("Workflow '{}' not found.", workflow_id)
}

pub fn list_workflows(kit_root: &Path) -> Result<Vec<Workflow>> {
    let dir = kit_root.join("workflows");
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
            let raw = fs::read_to_string(&path)?;
            validate_yaml_str(SchemaKind::Workflow, &raw)?;
            out.push(serde_yaml_ng::from_str(&raw)?);
        }
    }
    out.sort_by(|a: &Workflow, b: &Workflow| a.id.cmp(&b.id));
    Ok(out)
}

pub fn save_run(project_root: &Path, run: &RunRecord) -> Result<PathBuf> {
    let run_dir = project_root.join(AQK_DIR).join("runs").join(&run.run_id);
    fs::create_dir_all(&run_dir)?;
    let json = serde_json::to_string_pretty(run)?;
    let val: serde_json::Value = serde_json::from_str(&json)?;
    crate::schema::validate_value(SchemaKind::Run, &val)?;
    let run_file = run_dir.join("run.json");
    fs::write(&run_file, json)?;
    Ok(run_file)
}

/// Loads all runs, newest first. Run files that are not valid JSON, fail
/// `run.schema.json` or do not match the run model are skipped and reported as
/// one warning per file instead of disappearing silently.
pub fn list_runs_with_warnings(project_root: &Path) -> Result<(Vec<RunEntry>, Vec<String>)> {
    let runs_dir = project_root.join(AQK_DIR).join("runs");
    let mut runs = Vec::new();
    let mut warnings = Vec::new();
    if !runs_dir.is_dir() {
        return Ok((runs, warnings));
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(runs_dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    dirs.sort();
    for dir in dirs {
        let run_file = dir.join("run.json");
        if !run_file.is_file() {
            continue;
        }
        let loaded = fs::read_to_string(&run_file)
            .map_err(anyhow::Error::from)
            .and_then(|raw| Ok(serde_json::from_str::<serde_json::Value>(&raw)?))
            .and_then(|value| {
                crate::schema::validate_value(SchemaKind::Run, &value)?;
                Ok(serde_json::from_value::<RunRecord>(value)?)
            });
        match loaded {
            Ok(record) => runs.push((run_file, record)),
            Err(err) => warnings.push(format!(
                "Skipping invalid run {}: {}",
                run_file.display(),
                err.to_string().replace('\n', " ")
            )),
        }
    }
    runs.sort_by_key(|a| std::cmp::Reverse(a.1.started_at));
    Ok((runs, warnings))
}

/// Like [`list_runs_with_warnings`], printing the warnings to stderr.
pub fn list_runs(project_root: &Path) -> Result<Vec<RunEntry>> {
    let (runs, warnings) = list_runs_with_warnings(project_root)?;
    for w in warnings {
        eprintln!("warning: {w}");
    }
    Ok(runs)
}

pub fn load_latest_run(project_root: &Path) -> Result<(PathBuf, RunRecord)> {
    let runs = list_runs(project_root)?;
    runs.into_iter()
        .next()
        .context("No runs found in .aqk/runs/. Run a review or scenario first.")
}

pub fn resolve_fixture_template(
    input: &str,
    fixtures: &BTreeMap<String, serde_json::Value>,
) -> String {
    let mut out = input.to_string();
    for (k, v) in fixtures {
        let placeholder = format!("{{{{fixture.{k}}}}}");
        let replacement = match v {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        out = out.replace(&placeholder, &replacement);
    }
    out
}

pub fn git_commit_short(project_root: &Path) -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(project_root)
        .output()
        .ok()?;
    if output.status.success() {
        let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}
