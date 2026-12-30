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

/// Defaults for `aqk init`, each with a human-readable origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitDefaults {
    pub package_manager: String,
    pub package_manager_source: String,
    pub framework: String,
    pub framework_source: String,
    pub start: String,
    pub start_source: String,
}

/// Detect package manager, framework and start command from the project root.
pub fn detect_init_defaults(project_root: &Path) -> InitDefaults {
    let (pm, pm_source) = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lockb", "bun"),
        ("bun.lock", "bun"),
        ("package-lock.json", "npm"),
    ]
    .iter()
    .find(|(file, _)| project_root.join(file).is_file())
    .map(|(file, pm)| (*pm, (*file).to_string()))
    .unwrap_or(("npm", "default".to_string()));

    let package_json: Option<serde_json::Value> =
        fs::read_to_string(project_root.join("package.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    let has_dep = |name: &str| {
        package_json.as_ref().is_some_and(|pj| {
            ["dependencies", "devDependencies"]
                .iter()
                .any(|k| pj.get(k).and_then(|d| d.get(name)).is_some())
        })
    };

    let (framework, framework_source) = if project_root.join("src-tauri").is_dir() {
        ("tauri", "src-tauri/ directory")
    } else if has_dep("@tauri-apps/api") || has_dep("@tauri-apps/cli") {
        ("tauri", "package.json dependency")
    } else {
        ("web", "no Tauri markers found")
    };

    let has_script = |name: &str| {
        package_json
            .as_ref()
            .and_then(|pj| pj.get("scripts"))
            .and_then(|s| s.get(name))
            .is_some()
    };
    let (start, start_source) = if has_script("dev:mock") {
        (format!("{pm} run dev:mock"), "package.json script")
    } else if framework == "tauri" && has_script("tauri") {
        (format!("{pm} run tauri dev"), "package.json script")
    } else if has_script("dev") {
        (format!("{pm} run dev"), "package.json script")
    } else if framework == "tauri" {
        ("npm run tauri dev".to_string(), "default")
    } else {
        ("npm run dev".to_string(), "default")
    };
    let start_source = if start_source == "default" {
        start_source.to_string()
    } else {
        format!("{start_source}, {pm_source}")
    };

    InitDefaults {
        package_manager: pm.to_string(),
        package_manager_source: pm_source,
        framework: framework.to_string(),
        framework_source: framework_source.to_string(),
        start,
        start_source,
    }
}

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
        let backend = if start_cmd.contains("mock") {
            "backend: mock  # the start command uses a mock backend; persistence checks stay not_checked"
        } else {
            "# backend: mock  # app runs against a mock backend; persistence checks stay not_checked"
        };
        let quoted =
            |s: &str| -> Result<String> { Ok(serde_yaml_ng::to_string(s)?.trim_end().to_string()) };
        // A web app has no desktop driver; its address is not guessed, another app could be running there.
        let (url, platform, primary, regression) = if framework == "web" {
            (
                "  # url: http://localhost:5173  # required: the address `start` serves the app at\n",
                "web",
                "playwright",
                "playwright",
            )
        } else {
            ("", "macos, windows, linux", "tauri-mcp", "webdriverio")
        };
        let (name, framework, start_cmd) = (quoted(name)?, quoted(framework)?, quoted(start_cmd)?);
        let content = format!(
            r#"project:
  name: {name}
  framework: {framework}
  version: 2

application:
  start: {start_cmd}
{url}  platform: [{platform}]

drivers:
  primary: {primary}
  regression: {regression}
  frontend: playwright

testing:
  environment: development
  data: fixtures/
  reset_before_run: true
  allow_production_data: false
  # allowed_hosts: [staging.example.com]  # extra test hosts; local hosts are always allowed
  {backend}
  # redaction_allow: ["@demo-shop.de"]  # values that stay readable in runs and reports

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
    crate::redact::set_allowlist(&cfg.testing.redaction_allow);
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
    let mut run = run.clone();
    run.enforce_evidence();
    crate::redact::redact_run(&mut run);
    let json = serde_json::to_string_pretty(&run)?;
    let val: serde_json::Value = serde_json::from_str(&json)?;
    crate::schema::validate_value(SchemaKind::Run, &val)?;
    fs::create_dir_all(&run_dir)?;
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
            Ok(mut record) => {
                record.enforce_evidence();
                runs.push((run_file, record));
            }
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

#[cfg(test)]
mod init_defaults_tests {
    use super::*;

    fn touch(dir: &Path, rel: &str, content: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }

    #[test]
    fn drivers_of_a_new_project_fit_its_framework() {
        use crate::automated::AutomatedDriver;
        for (framework, regression, driver) in [
            ("web", "playwright", AutomatedDriver::Playwright),
            ("tauri", "webdriverio", AutomatedDriver::WebdriverIo),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            init_project(tmp.path(), "demo", framework, "npm run dev").unwrap();
            let mut cfg = load_project(tmp.path()).unwrap();
            assert_eq!(cfg.drivers.regression.as_deref(), Some(regression));
            assert_eq!(AutomatedDriver::for_project(&cfg), driver);
            assert_eq!(cfg.application.platform == ["web"], framework == "web");
            // Web projects set up by an older version still name WebdriverIO.
            cfg.drivers.regression = Some("webdriverio".to_string());
            assert_eq!(AutomatedDriver::for_project(&cfg), driver);
        }
    }

    #[test]
    fn empty_dir_keeps_old_tauri_free_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let d = detect_init_defaults(tmp.path());
        assert_eq!(d.package_manager, "npm");
        assert_eq!(d.framework, "web");
        assert_eq!(d.start, "npm run dev");
    }

    #[test]
    fn pnpm_mock_script_wins() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "pnpm-lock.yaml", "");
        touch(
            tmp.path(),
            "package.json",
            r#"{"scripts":{"dev":"vite","dev:mock":"vite --mode mock","tauri":"tauri"},"devDependencies":{"@tauri-apps/cli":"2"}}"#,
        );
        let d = detect_init_defaults(tmp.path());
        assert_eq!(d.framework, "tauri");
        assert_eq!(d.start, "pnpm run dev:mock");
        assert_eq!(d.start_source, "package.json script, pnpm-lock.yaml");
    }

    #[test]
    fn tauri_script_preferred_over_dev_and_src_tauri_detected() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "yarn.lock", "");
        touch(tmp.path(), "src-tauri/tauri.conf.json", "{}");
        touch(
            tmp.path(),
            "package.json",
            r#"{"scripts":{"dev":"vite","tauri":"tauri"}}"#,
        );
        let d = detect_init_defaults(tmp.path());
        assert_eq!(d.framework, "tauri");
        assert_eq!(d.start, "yarn run tauri dev");
    }

    #[test]
    fn web_app_uses_dev_script_and_bun_lock() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "bun.lock", "");
        touch(tmp.path(), "package.json", r#"{"scripts":{"dev":"vite"}}"#);
        let d = detect_init_defaults(tmp.path());
        assert_eq!(d.package_manager, "bun");
        assert_eq!(d.framework, "web");
        assert_eq!(d.start, "bun run dev");
    }

    #[test]
    fn tauri_without_scripts_keeps_old_default() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "package-lock.json", "");
        touch(tmp.path(), "src-tauri/Cargo.toml", "");
        let d = detect_init_defaults(tmp.path());
        assert_eq!(d.start, "npm run tauri dev");
        assert_eq!(d.start_source, "default");
    }
}
