use anyhow::{Context, Result, bail};
use aqk_core::automated::{AutomatedDriver, run_automated_scenario_recorded};
use aqk_core::doctor::{DiagnosticStatus, run_doctor};
use aqk_core::kit::{require_kit_root as embedded_or_disk_root, resolve_kit_root};
use aqk_core::models::{
    CheckOutcome, CheckResult, ExecutionMode, Finding, FindingStatus, RunRecord, Severity, Workflow,
};
use aqk_core::project::{
    current_platform, detect_init_defaults, git_commit_short, init_project, list_runs,
    list_workflows, load_latest_run, load_project, load_scenario, load_workflow,
    resolve_fixture_template, save_run,
};
use aqk_core::runs::{
    NewFinding, add_finding, build_retest_run, build_workflow_run, import_automated, load_run,
    release_gate_for, set_check, set_finding_status, skill_category,
};
use aqk_core::skills::{
    AgentTarget, InstallScope, install_skills_scoped, list_skills, parse_checklist,
    resolve_install_dir, resolve_skill,
};
use aqk_core::video::create_video_bundle;
use aqk_report::{
    Lang, ReleaseStatus, compare_runs, evaluate_release_with_gate, export_finding_to_github_issue,
    render_html_lang, render_json_lang, render_markdown_lang,
};
use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use dialoguer::{Confirm, Input, Select};
use indicatif::{ProgressBar, ProgressStyle};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "aqk",
    version,
    about = "App Quality Kit (AQK) — reusable, agent-assisted application quality assurance."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize .aqk/ in the current project
    Init {
        #[arg(long)]
        name: Option<String>,
        /// Default: detected (tauri or web)
        #[arg(long)]
        framework: Option<String>,
        /// Default: detected from package.json scripts and lockfile
        #[arg(long)]
        start: Option<String>,
    },
    /// Check required tools, environment safety, and Tauri MCP production guards
    Doctor,
    /// Install AQK skills into .agents/skills/ (codex) or .claude/skills/ (claude)
    Install {
        #[arg(long, value_enum)]
        agent: AgentArg,
        /// Install globally into ~/.agents/skills/ or ~/.claude/skills/ instead of the current project
        #[arg(long)]
        global: bool,
    },
    /// Manage and inspect AQK skills
    Skills {
        #[command(subcommand)]
        action: SkillsAction,
    },
    /// Run a skill review (manual checklist or agent-assisted)
    Review {
        /// Skill name or shorthand (e.g. usability, visual, discovery, aqk-usability-review)
        skill: String,
        /// Execute interactively as a manual human checklist
        #[arg(long)]
        manual: bool,
        /// Print the hand-over for an AI agent (skill, procedure, schemas)
        #[arg(long)]
        agent: bool,
    },
    /// Run a scenario in guided or automated (preview) mode
    Scenario {
        #[command(subcommand)]
        action: ScenarioAction,
    },
    /// List or run YAML workflow profiles
    Workflow {
        #[command(subcommand)]
        action: WorkflowAction,
    },
    /// Generate tutorial video artifacts from a verified passing scenario run
    Video {
        #[command(subcommand)]
        action: VideoAction,
    },
    /// axe-core for agent sessions: serve the bundled axe and record the posted result
    Axe {
        #[command(subcommand)]
        action: AxeAction,
    },
    /// Manage visual baselines of `visual_baseline` assertions
    Baseline {
        #[command(subcommand)]
        action: BaselineAction,
    },
    /// Create, fill in and validate runs (for agents and scripts)
    Run {
        #[command(subcommand)]
        action: RunAction,
    },
    /// Render quality reports for a run (`aqk report <run-id>`) or the latest one, and compare runs
    #[command(args_conflicts_with_subcommands = true)]
    Report {
        /// Run ID to report on (default: the latest run)
        run_id: Option<String>,
        #[arg(long, value_enum, default_value = "all")]
        format: ReportFormat,
        /// Compare against the previous run if available
        #[arg(long)]
        compare: bool,
        #[command(subcommand)]
        action: Option<ReportAction>,
    },
    /// Evaluate release readiness gate from the latest run
    Release {
        #[command(subcommand)]
        action: ReleaseAction,
    },
    /// Export confirmed findings to GitHub Issues (approval required)
    Issues {
        #[command(subcommand)]
        action: IssuesAction,
    },
}

#[derive(Subcommand)]
enum BaselineAction {
    /// Make a run's screenshots the new baselines (for intended UI changes)
    Accept {
        /// Run whose screenshots are accepted
        run_id: String,
        /// Accept only this assertion (default: every visual assertion of the run)
        #[arg(long)]
        assertion: Option<String>,
    },
}

#[derive(Subcommand)]
enum AxeAction {
    /// Serve axe.min.js on 127.0.0.1 and record results POSTed to /result in a run's check
    Serve {
        /// Run that receives the result
        #[arg(long)]
        run: String,
        /// Check the result is recorded in
        #[arg(long, default_value = "a11y-05")]
        check: String,
        /// Port on 127.0.0.1 (0 picks a free one)
        #[arg(long, default_value_t = 4719)]
        port: u16,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum AgentArg {
    Codex,
    Claude,
}

#[derive(Subcommand)]
enum SkillsAction {
    /// List all available AQK skills
    List,
}

#[derive(Subcommand)]
enum ScenarioAction {
    /// Execute a scenario by ID or path
    Run {
        scenario: String,
        #[arg(long)]
        guided: bool,
        #[arg(long)]
        automated: bool,
        #[arg(long, value_enum, default_value = "webdriverio")]
        driver: DriverArg,
        /// With --automated: start no session, record every check as not_checked
        #[arg(long)]
        dry_run: bool,
        /// With --automated --driver playwright: record a video and an interaction trace
        /// (needed by `aqk video create`)
        #[arg(long)]
        record: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum DriverArg {
    Webdriverio,
    Playwright,
}

#[derive(Subcommand)]
enum WorkflowAction {
    /// List all available workflow profiles
    List,
    /// Create a run for a workflow profile and show its steps and how to run each one
    Run { workflow: String },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Manual,
    Guided,
    Agent,
    Automated,
    Hybrid,
}

impl From<ModeArg> for ExecutionMode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Manual => Self::Manual,
            ModeArg::Guided => Self::Guided,
            ModeArg::Agent => Self::Agent,
            ModeArg::Automated => Self::Automated,
            ModeArg::Hybrid => Self::Hybrid,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum OutcomeArg {
    Passed,
    Failed,
    #[value(name = "not_checked")]
    NotChecked,
    Na,
}

impl From<OutcomeArg> for CheckOutcome {
    fn from(o: OutcomeArg) -> Self {
        match o {
            OutcomeArg::Passed => Self::Passed,
            OutcomeArg::Failed => Self::Failed,
            OutcomeArg::NotChecked => Self::NotChecked,
            OutcomeArg::Na => Self::Na,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum FindingStatusArg {
    Open,
    Confirmed,
    #[value(name = "retested_pass")]
    RetestedPass,
    #[value(name = "wont_fix")]
    WontFix,
    Duplicate,
}

impl From<FindingStatusArg> for FindingStatus {
    fn from(s: FindingStatusArg) -> Self {
        match s {
            FindingStatusArg::Open => Self::Open,
            FindingStatusArg::Confirmed => Self::Confirmed,
            FindingStatusArg::RetestedPass => Self::RetestedPass,
            FindingStatusArg::WontFix => Self::WontFix,
            FindingStatusArg::Duplicate => Self::Duplicate,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum SeverityArg {
    Critical,
    Major,
    Minor,
    Improvement,
}

impl From<SeverityArg> for Severity {
    fn from(s: SeverityArg) -> Self {
        match s {
            SeverityArg::Critical => Self::Critical,
            SeverityArg::Major => Self::Major,
            SeverityArg::Minor => Self::Minor,
            SeverityArg::Improvement => Self::Improvement,
        }
    }
}

#[derive(Subcommand)]
enum RunAction {
    /// Create a run from a workflow: one `not_checked` check per checklist item of its skills
    New {
        #[arg(long)]
        workflow: String,
        /// Execution mode (default: the workflow's default mode)
        #[arg(long, value_enum)]
        mode: Option<ModeArg>,
    },
    /// Record the outcome of one check
    Check {
        run_id: String,
        check_id: String,
        #[arg(value_enum)]
        outcome: OutcomeArg,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        evidence: Option<String>,
    },
    /// Add findings to a run
    Finding {
        #[command(subcommand)]
        action: RunFindingAction,
    },
    /// Set checks from an automated scenario run, via the scenario's `checks:` mapping
    Import {
        run_id: String,
        /// The automated run (`aqk scenario run --driver …`) to take results from
        #[arg(long)]
        from: String,
    },
    /// Validate a saved run against run.schema.json
    Validate { run_id: String },
    /// Create a `regression` run from the failed checks and open findings of a run
    Retest { run_id: String },
}

#[derive(Subcommand)]
enum RunFindingAction {
    /// Add an open finding; the next free AQK-NNNN id is assigned
    Add {
        run_id: String,
        #[arg(long, value_enum)]
        severity: SeverityArg,
        #[arg(long)]
        title: String,
        #[arg(long)]
        expected: String,
        #[arg(long)]
        observed: String,
        /// Skill the finding belongs to (name or shorthand)
        #[arg(long)]
        skill: Option<String>,
        /// ID of the check this finding belongs to
        #[arg(long)]
        check: Option<String>,
        #[arg(long)]
        evidence: Option<String>,
        #[arg(long)]
        recommendation: Option<String>,
    },
    /// Set a finding's status, e.g. `retested_pass` after a successful retest
    Status {
        run_id: String,
        finding_id: String,
        #[arg(value_enum)]
        status: FindingStatusArg,
        #[arg(long)]
        evidence: Option<String>,
    },
}

#[derive(Subcommand)]
enum VideoAction {
    /// Create video bundle (trace, captions, documentation, YouTube metadata, VideoObject)
    Create {
        scenario: String,
        /// Use this video instead of the one recorded with `aqk scenario run --record`
        #[arg(long)]
        recording: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ReportAction {
    /// Generate report from the latest run
    Latest {
        #[arg(long, value_enum, default_value = "all")]
        format: ReportFormat,
        /// Compare against the second most recent run if available
        #[arg(long)]
        compare: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ReportFormat {
    Md,
    Html,
    Json,
    All,
}

#[derive(Subcommand)]
enum ReleaseAction {
    /// Check release gate (blocks on open P0/P1 findings)
    Check {
        #[arg(long)]
        require_all_checked: bool,
        /// Run to evaluate (default: the most recently started run)
        #[arg(long)]
        run: Option<String>,
    },
}

#[derive(Subcommand)]
enum IssuesAction {
    /// Export confirmed findings from the latest run via `gh`
    Export {
        #[arg(long)]
        repo: String,
        /// Explicit approval required to create external GitHub Issues
        #[arg(long)]
        approve: bool,
    },
}

/// Tells the user, without showing any value, that text was masked before it was stored.
fn report_masked() {
    let n = aqk_core::redact::take_masked_count();
    if n > 0 {
        let s = if n == 1 { "" } else { "s" };
        eprintln!("Note: masked {n} value{s} that looked like a secret or e-mail address.");
    }
}

fn main() -> Result<()> {
    let result = run_cli();
    report_masked();
    result
}

fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        None => run_interactive_menu(&cwd),
        Some(Commands::Init {
            name,
            framework,
            start,
        }) => {
            let project_name = name.unwrap_or_else(|| {
                cwd.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("my-app")
                    .to_string()
            });
            let detected = detect_init_defaults(&cwd);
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
            let dir = init_project(&cwd, &project_name, &framework, &start)?;
            println!(
                "Initialized AQK project in {}",
                relative(&dir, &cwd).display()
            );
            println!("Next steps:");
            println!("  1. Review .aqk/project.yaml");
            println!("  2. Run `aqk doctor` to verify tools and safety");
            println!("  3. Run `aqk review usability --manual` or `aqk` for the interactive menu");
            Ok(())
        }
        Some(Commands::Doctor) => cmd_doctor(&cwd),
        Some(Commands::Baseline {
            action: BaselineAction::Accept { run_id, assertion },
        }) => {
            let (_, run) = load_run(&cwd, &run_id)?;
            for line in aqk_core::visual::accept_baselines(&cwd, &run, assertion.as_deref())? {
                println!("{line}");
            }
            println!("Review the baselines and commit them.");
            Ok(())
        }
        Some(Commands::Axe {
            action: AxeAction::Serve { run, check, port },
        }) => cmd_axe_serve(&cwd, &run, &check, port),
        Some(Commands::Install { agent, global }) => {
            let kit_root = require_kit_root()?;
            let target = match agent {
                AgentArg::Codex => AgentTarget::Codex,
                AgentArg::Claude => AgentTarget::Claude,
            };
            let scope = if global {
                InstallScope::Global
            } else {
                InstallScope::Project
            };
            let dest = resolve_install_dir(&cwd, target, scope)?;
            let installed = install_skills_scoped(&kit_root, &cwd, target, scope)?;
            println!(
                "Installed {} AQK skills into {}",
                installed.len(),
                dest.display()
            );
            Ok(())
        }
        Some(Commands::Skills { action }) => match action {
            SkillsAction::List => {
                let kit_root = require_kit_root()?;
                let skills = list_skills(&kit_root)?;
                println!("Available AQK skills ({}):\n", skills.len());
                for s in skills {
                    println!("  {:<32} {}", s.name, s.description);
                }
                Ok(())
            }
        },
        Some(Commands::Review {
            skill,
            manual,
            agent,
        }) => {
            let kit_root = require_kit_root()?;
            if agent && !manual {
                cmd_review_agent(&kit_root, &cwd, &skill)
            } else {
                cmd_review_manual(&kit_root, &cwd, &skill)
            }
        }
        Some(Commands::Scenario { action }) => match action {
            ScenarioAction::Run {
                scenario,
                guided,
                automated,
                driver,
                dry_run,
                record,
            } => {
                let kit_root = resolve_kit_root();
                if automated && !guided {
                    let kr = require_kit_root()?;
                    let proj = load_project(&cwd)?;
                    let sc = load_scenario(&cwd, Some(&kr), &scenario)?;
                    let drv = match driver {
                        DriverArg::Webdriverio => AutomatedDriver::WebdriverIo,
                        DriverArg::Playwright => AutomatedDriver::Playwright,
                    };
                    let dry = dry_run || std::env::var("AQK_DRY_RUN").is_ok_and(|v| v == "1");
                    let run =
                        run_automated_scenario_recorded(&kr, &cwd, &proj, &sc, drv, dry, record)?;
                    let saved = save_run(&cwd, &run)?;
                    println!("Automated run {} ({})", run.run_id, drv.as_str());
                    println!(
                        "  passed {} · failed {} · not_checked {}",
                        run.passed_checks(),
                        run.failed_checks(),
                        run.not_checked()
                    );
                    println!("  saved to {}", relative(&saved, &cwd).display());
                    if record {
                        let rec = aqk_core::video::recording_dir(&cwd, &run.run_id);
                        if rec.join("interaction-trace.json").is_file() {
                            println!("  recording in {}", relative(&rec, &cwd).display());
                        } else {
                            println!(
                                "  no recording written (browser session did not start; see not_checked notes)"
                            );
                        }
                    }
                    Ok(())
                } else if record {
                    anyhow::bail!("--record needs --automated --driver playwright.")
                } else {
                    cmd_scenario_guided(&cwd, kit_root.as_deref(), &scenario)
                }
            }
        },
        Some(Commands::Workflow { action }) => {
            let kit_root = require_kit_root()?;
            match action {
                WorkflowAction::List => {
                    let workflows = list_workflows(&kit_root)?;
                    println!("Available AQK workflows ({}):\n", workflows.len());
                    for wf in workflows {
                        println!("  {:<24} [{}] {}", wf.id, wf.default_mode, wf.description);
                    }
                    Ok(())
                }
                WorkflowAction::Run { workflow } => {
                    let wf = load_workflow(&kit_root, &cwd, &workflow)?;
                    println!("Workflow: {} ({})", wf.title, wf.id);
                    println!("Description: {}", wf.description);
                    println!("Default mode: {}\n", wf.default_mode);
                    for (idx, step) in wf.steps.iter().enumerate() {
                        let mode = step.mode.unwrap_or(wf.default_mode);
                        println!(
                            "  {:02}. [{} | {}] {} — {}",
                            idx + 1,
                            step.kind,
                            mode,
                            step.target,
                            step.description.as_deref().unwrap_or("")
                        );
                    }
                    println!(
                        "\nRun individual steps with `aqk review <skill> --manual|--agent` or `aqk scenario run <id>`.\n"
                    );
                    create_workflow_run(&kit_root, &cwd, &wf, None)
                }
            }
        }
        Some(Commands::Video { action }) => match action {
            VideoAction::Create {
                scenario,
                recording,
            } => {
                let kit_root = resolve_kit_root();
                let proj = load_project(&cwd)?;
                let sc = load_scenario(&cwd, kit_root.as_deref(), &scenario)?;
                // The newest run of this scenario, not just the newest run.
                let (_, latest_run) = list_runs(&cwd)?
                    .into_iter()
                    .find(|(_, r)| r.scenario.as_deref() == Some(sc.id.as_str()))
                    .with_context(|| {
                        format!(
                            "No run of scenario '{}' found. Run `aqk scenario run {} --automated --driver playwright --record` first.",
                            sc.id, sc.id
                        )
                    })?;
                println!("Run: {}", latest_run.run_id);
                let bundle =
                    create_video_bundle(&cwd, &proj, &sc, &latest_run, recording.as_deref())?;
                println!("Video bundle created at {}", bundle.output_dir.display());
                println!("  - Trace:         {}", bundle.trace_path.display());
                println!("  - Captions VTT:  {}", bundle.vtt_path.display());
                println!("  - Captions SRT:  {}", bundle.srt_path.display());
                println!("  - Documentation: {}", bundle.documentation_path.display());
                println!("  - VideoObject:   {}", bundle.video_object_path.display());
                for note in &bundle.notes {
                    println!("  Note: {note}");
                }
                Ok(())
            }
        },
        Some(Commands::Run { action }) => cmd_run(&cwd, action),
        Some(Commands::Report {
            run_id,
            format,
            compare,
            action,
        }) => match action {
            Some(ReportAction::Latest { format, compare }) => {
                cmd_report(&cwd, None, format, compare)
            }
            None => cmd_report(&cwd, run_id.as_deref(), format, compare),
        },
        Some(Commands::Release { action }) => match action {
            ReleaseAction::Check {
                require_all_checked,
                run,
            } => {
                let (_, latest) = match run {
                    Some(id) => aqk_core::runs::load_run(&cwd, &id)?,
                    None => load_latest_run(&cwd)?,
                };
                println!("Run: {}", latest.run_id);
                let gate = release_gate_for(resolve_kit_root().as_deref(), &cwd, &latest);
                let eval = evaluate_release_with_gate(&latest, &gate, require_all_checked);
                println!("Release Gate [{}]: {}", eval.status, eval.reason);
                if eval.status != ReleaseStatus::Ready {
                    std::process::exit(1);
                }
                Ok(())
            }
        },
        Some(Commands::Issues { action }) => match action {
            IssuesAction::Export { repo, approve } => {
                let (_, latest) = load_latest_run(&cwd)?;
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
        },
    }
}

/// Shows paths inside the project relative to it, so output stays short and shareable.
fn relative<'a>(path: &'a Path, cwd: &Path) -> &'a Path {
    path.strip_prefix(cwd).unwrap_or(path)
}

fn require_kit_root() -> Result<PathBuf> {
    embedded_or_disk_root().context("Could not locate or extract the AQK kit. Set AQK_HOME.")
}

fn cmd_report(cwd: &Path, run_id: Option<&str>, format: ReportFormat, compare: bool) -> Result<()> {
    let runs = list_runs(cwd)?;
    let index = match run_id {
        Some(id) => runs
            .iter()
            .position(|(_, r)| r.run_id == id)
            .with_context(|| format!("Run '{id}' not found or invalid in .aqk/runs/."))?,
        None => {
            if runs.is_empty() {
                bail!("No runs found in .aqk/runs/.");
            }
            0
        }
    };
    let (run_path, latest) = &runs[index];
    let run_dir = run_path.parent().unwrap_or(cwd);
    let gate = release_gate_for(resolve_kit_root().as_deref(), cwd, latest);
    let configured = load_project(cwd)
        .map(|p| p.review.language)
        .unwrap_or_else(|_| "en".to_string());
    let (lang, fell_back) = Lang::resolve(&configured);
    if fell_back {
        println!("Note: report language '{configured}' is not supported; using English.");
    }
    match format {
        ReportFormat::Md => {
            let md = render_markdown_lang(latest, &gate, false, lang);
            let p = run_dir.join("report.md");
            fs::write(&p, &md)?;
            println!("{md}\nSaved: {}", p.display());
        }
        ReportFormat::Html => {
            let html = render_html_lang(latest, &gate, false, lang);
            let p = run_dir.join("report.html");
            fs::write(&p, &html)?;
            println!("HTML report saved to {}", p.display());
        }
        ReportFormat::Json => {
            let js = render_json_lang(latest, &gate, false, lang)?;
            let p = run_dir.join("report.json");
            fs::write(&p, &js)?;
            println!("{js}\nSaved: {}", p.display());
        }
        ReportFormat::All => {
            let md = render_markdown_lang(latest, &gate, false, lang);
            let html = render_html_lang(latest, &gate, false, lang);
            let js = render_json_lang(latest, &gate, false, lang)?;
            fs::write(run_dir.join("report.md"), &md)?;
            fs::write(run_dir.join("report.html"), &html)?;
            fs::write(run_dir.join("report.json"), &js)?;
            println!(
                "Generated report.md, report.html, and report.json in {}",
                run_dir.display()
            );
        }
    }

    if compare && runs.len() > index + 1 {
        let cmp = compare_runs(&runs[index + 1].1, latest);
        println!(
            "\nRun comparison ({} -> {}):",
            cmp.previous_run_id, cmp.current_run_id
        );
        if let Some(delta) = cmp.pass_rate_delta {
            println!("  Pass rate delta: {delta:+.1}%");
        }
        println!("  New findings:      {:?}", cmp.new_findings);
        println!("  Resolved findings: {:?}", cmp.resolved_findings);
    }
    Ok(())
}

fn cmd_axe_serve(cwd: &Path, run_id: &str, check_id: &str, port: u16) -> Result<()> {
    use std::io::Write;
    let mut recorder = aqk_core::axe::AxeRecorder::new(cwd, run_id, check_id)?;
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("Could not listen on 127.0.0.1:{port}; pick another --port."))?;
    let port = listener.local_addr()?.port();
    println!(
        "axe-core {} on http://127.0.0.1:{port} for run {run_id}, check {check_id} (Ctrl-C to stop)",
        aqk_core::axe::AXE_VERSION
    );
    println!(
        "Run in the page (e.g. javascript_exec):\n{}",
        aqk_core::axe::page_snippet(port)
    );
    std::io::stdout().flush()?;
    aqk_core::axe::serve(listener, &mut recorder, None, |line| {
        println!("{line}");
        let _ = std::io::stdout().flush();
        report_masked();
    })
}

fn cmd_doctor(cwd: &Path) -> Result<()> {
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

fn run_interactive_menu(cwd: &Path) -> Result<()> {
    let project_label = load_project(cwd)
        .map(|p| format!("{} · {}", p.project.name, p.project.framework))
        .unwrap_or_else(|_| "Not initialized (run `aqk init`)".to_string());

    println!("APP QUALITY KIT");
    println!("Project: {project_label}\n");

    let items = [
        "01 Application discovery",
        "02 Functional testing",
        "03 Usability review",
        "04 Visual quality audit",
        "05 Accessibility testing",
        "06 Edge-case testing",
        "07 Cross-platform testing",
        "08 Tutorial video production",
        "09 Release validation",
        "10 Full quality review",
        "11 View previous reports",
    ];

    let selection = Select::new()
        .with_prompt("Select an operation (↑ ↓ Navigate · Enter Select)")
        .items(&items)
        .default(2)
        .interact()?;

    let kit_root = require_kit_root()?;
    match selection {
        0 => cmd_review_manual(&kit_root, cwd, "discovery"),
        1 => cmd_review_manual(&kit_root, cwd, "user-journey-testing"),
        2 => cmd_review_manual(&kit_root, cwd, "usability"),
        3 => cmd_review_manual(&kit_root, cwd, "visual"),
        4 => cmd_review_manual(&kit_root, cwd, "accessibility"),
        5 => cmd_review_manual(&kit_root, cwd, "edge-case"),
        6 => cmd_review_manual(&kit_root, cwd, "cross-platform"),
        7 => {
            let scenario: String = Input::new()
                .with_prompt("Scenario ID for tutorial video")
                .interact_text()?;
            let proj = load_project(cwd)?;
            let sc = load_scenario(cwd, Some(&kit_root), &scenario)?;
            let (_, latest) = load_latest_run(cwd)?;
            let bundle = create_video_bundle(cwd, &proj, &sc, &latest, None)?;
            println!("Video bundle created at {}", bundle.output_dir.display());
            Ok(())
        }
        8 => {
            let (_, latest) = load_latest_run(cwd)?;
            let gate = release_gate_for(Some(&kit_root), cwd, &latest);
            let eval = evaluate_release_with_gate(&latest, &gate, false);
            println!("Release Gate [{}]: {}", eval.status, eval.reason);
            Ok(())
        }
        9 => {
            let wf = load_workflow(&kit_root, cwd, "full-review")?;
            println!("Full Review Workflow ({} steps):", wf.steps.len());
            for (i, s) in wf.steps.iter().enumerate() {
                println!("  {:02}. {} ({})", i + 1, s.target, s.kind);
            }
            Ok(())
        }
        10 => {
            let runs = list_runs(cwd)?;
            if runs.is_empty() {
                println!("No previous runs found in .aqk/runs/.");
            } else {
                for (_, r) in runs.iter().take(10) {
                    println!(
                        "  {} | {} | passed={} failed={} not_checked={}",
                        r.run_id,
                        r.mode,
                        r.passed_checks(),
                        r.failed_checks(),
                        r.not_checked()
                    );
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn cmd_review_manual(kit_root: &Path, cwd: &Path, skill_query: &str) -> Result<()> {
    let skill = resolve_skill(kit_root, skill_query)?;
    let checklist = parse_checklist(&skill.path.join("CHECKLIST.md"))?;
    let project_name = load_project(cwd)
        .map(|p| p.project.name)
        .unwrap_or_else(|_| "unknown-project".to_string());

    let started_at = Utc::now();
    println!("\nManual Review: {} ({})", skill.name, project_name);
    println!("Checklist items: {}\n", checklist.len());

    let pb = ProgressBar::new(checklist.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("[{pos}/{len}] {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_bar()),
    );

    let mut checks = Vec::new();
    let mut findings = Vec::new();
    let mut finding_seq = 1u32;

    for item in &checklist {
        pb.set_message(item.title.clone());
        let choice = Select::new()
            .with_prompt(format!("[{}] {}", item.id, item.title))
            .items(&["OK (Passed)", "Fail (Record Finding)", "N/A", "Not Checked"])
            .default(0)
            .interact()?;

        let outcome = match choice {
            0 => CheckOutcome::Passed,
            1 => CheckOutcome::Failed,
            2 => CheckOutcome::Na,
            _ => CheckOutcome::NotChecked,
        };

        let note: String = Input::new()
            .with_prompt("Note (optional, Enter to skip)")
            .allow_empty(true)
            .interact_text()?;

        let mut evidence = Vec::new();
        if outcome == CheckOutcome::Failed {
            let screenshot: String = Input::new()
                .with_prompt("Screenshot/evidence path (optional)")
                .allow_empty(true)
                .interact_text()?;
            if !screenshot.trim().is_empty() {
                evidence.push(screenshot.trim().to_string());
            }

            let sev_idx = Select::new()
                .with_prompt("Finding severity")
                .items(&[
                    "P0 Critical (critical)",
                    "P1 Major (major)",
                    "P2 Minor (minor)",
                    "P3 Improvement (improvement)",
                ])
                .default(1)
                .interact()?;
            let severity = match sev_idx {
                0 => Severity::Critical,
                1 => Severity::Major,
                2 => Severity::Minor,
                _ => Severity::Improvement,
            };

            let observed: String = Input::new()
                .with_prompt("Observed behavior")
                .default(if note.is_empty() {
                    format!("Failed check: {}", item.title)
                } else {
                    note.clone()
                })
                .interact_text()?;

            let recommendation: String = Input::new()
                .with_prompt("Recommendation (optional)")
                .allow_empty(true)
                .interact_text()?;

            findings.push(Finding {
                id: format!("AQK-{finding_seq:04}"),
                category: skill_category(&skill.name).to_string(),
                severity,
                status: FindingStatus::Open,
                title: item.title.clone(),
                scenario: None,
                skill: Some(skill.name.clone()),
                check: None,
                step: None,
                platform: Some(current_platform().to_string()),
                source: Some(ExecutionMode::Manual),
                expected: item.title.clone(),
                observed,
                reproducible: true,
                evidence: evidence.clone(),
                recommendation: if recommendation.trim().is_empty() {
                    None
                } else {
                    Some(recommendation.trim().to_string())
                },
                github_issue: None,
                created_at: Some(Utc::now()),
            });
            finding_seq += 1;
        }

        checks.push(CheckResult {
            id: item.id.clone(),
            category: skill_category(&skill.name).to_string(),
            title: item.title.clone(),
            outcome,
            note: if note.trim().is_empty() {
                None
            } else {
                Some(note.trim().to_string())
            },
            evidence,
        });
        pb.inc(1);
    }
    pb.finish_and_clear();

    let doctor = run_doctor(cwd);
    let run = RunRecord {
        run_id: format!(
            "run-{}-{}",
            Utc::now().format("%Y%m%d-%H%M%S"),
            &Uuid::new_v4().to_string()[..6]
        ),
        project: project_name,
        started_at,
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Manual,
        workflow: None,
        retest_of: None,
        skill: Some(skill.name),
        scenario: None,
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(cwd),
        tool_versions: doctor.tool_versions(),
        checks,
        findings,
    };

    let saved = save_run(cwd, &run)?;
    println!(
        "\nReview complete: {} passed, {} failed, {} not_checked.",
        run.passed_checks(),
        run.failed_checks(),
        run.not_checked()
    );
    println!("Run saved to {}", relative(&saved, cwd).display());
    println!("Generate report with `aqk report latest`.");
    Ok(())
}

fn cmd_review_agent(kit_root: &Path, _cwd: &Path, skill_query: &str) -> Result<()> {
    let skill = resolve_skill(kit_root, skill_query)?;
    println!("Agent Review Dispatch: {}", skill.name);
    println!("  Skill path:     {}", skill.path.display());
    println!(
        "  Procedure:      {}",
        skill.path.join("PROCEDURE.md").display()
    );
    println!(
        "  Checklist:      {}",
        skill.path.join("CHECKLIST.md").display()
    );
    println!(
        "  Finding schema: {}",
        kit_root.join("schemas/finding.schema.json").display()
    );
    println!(
        "  Run schema:     {}\n",
        kit_root.join("schemas/run.schema.json").display()
    );
    println!(
        "Ensure skills are installed (`aqk install --agent codex|claude`) and invoke your agent with:"
    );
    println!(
        "  \"Execute skill {} against this project in test mode (tauri-mcp/playwright) and write results to .aqk/runs/<run-id>/run.json.\"",
        skill.name
    );
    Ok(())
}

fn cmd_scenario_guided(cwd: &Path, kit_root: Option<&Path>, scenario_id: &str) -> Result<()> {
    let scenario = load_scenario(cwd, kit_root, scenario_id)?;
    let project_name = load_project(cwd)
        .map(|p| p.project.name)
        .unwrap_or_else(|_| "unknown-project".to_string());

    let started_at = Utc::now();
    println!("\nGuided Scenario: {} ({})", scenario.title, scenario.id);
    println!("Objective: {}\n", scenario.objective);

    let mut checks = Vec::new();
    let mut findings = Vec::new();
    let mut finding_seq = 1u32;

    for (idx, step) in scenario.steps.iter().enumerate() {
        let step_num = idx + 1;
        let value_str = step
            .value
            .as_ref()
            .map(|v| resolve_fixture_template(&v.to_string(), &scenario.fixtures))
            .unwrap_or_default();
        println!(
            "Step {step_num}/{}: {} target={:?} {}",
            scenario.steps.len(),
            step.action,
            step.target,
            if value_str.is_empty() {
                String::new()
            } else {
                format!("value={value_str}")
            }
        );
        if let Some(note) = &step.note {
            println!("  Note: {note}");
        }
        if let Some(exp) = &step.expect {
            println!("  Expected: {exp}");
        }

        let passed = Confirm::new()
            .with_prompt("Did this step succeed as expected?")
            .default(true)
            .interact()?;

        let outcome = if passed {
            CheckOutcome::Passed
        } else {
            let observed: String = Input::new()
                .with_prompt("Describe what actually happened")
                .interact_text()?;
            findings.push(Finding {
                id: format!("AQK-{finding_seq:04}"),
                category: scenario
                    .category
                    .clone()
                    .unwrap_or_else(|| "functional".to_string()),
                severity: Severity::Major,
                status: FindingStatus::Open,
                title: format!("Scenario '{}' failed at step {step_num}", scenario.id),
                scenario: Some(scenario.id.clone()),
                skill: Some("aqk-user-journey-testing".to_string()),
                check: None,
                step: Some(step_num as u32),
                platform: Some(current_platform().to_string()),
                source: Some(ExecutionMode::Guided),
                expected: step
                    .expect
                    .as_ref()
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| format!("Step {} succeeds", step.action)),
                observed,
                reproducible: true,
                evidence: Vec::new(),
                recommendation: None,
                github_issue: None,
                created_at: Some(Utc::now()),
            });
            finding_seq += 1;
            CheckOutcome::Failed
        };

        checks.push(CheckResult {
            id: format!("step-{step_num:02}"),
            category: scenario
                .category
                .clone()
                .unwrap_or_else(|| "functional".to_string()),
            title: format!("Step {step_num}: {}", step.action),
            outcome,
            note: None,
            evidence: Vec::new(),
        });
    }

    let doctor = run_doctor(cwd);
    let run = RunRecord {
        run_id: format!(
            "run-{}-{}",
            Utc::now().format("%Y%m%d-%H%M%S"),
            &Uuid::new_v4().to_string()[..6]
        ),
        project: project_name,
        started_at,
        finished_at: Some(Utc::now()),
        mode: ExecutionMode::Guided,
        workflow: None,
        retest_of: None,
        skill: Some("aqk-user-journey-testing".to_string()),
        scenario: Some(scenario.id),
        platform: Some(current_platform().to_string()),
        git_commit: git_commit_short(cwd),
        tool_versions: doctor.tool_versions(),
        checks,
        findings,
    };

    let saved = save_run(cwd, &run)?;
    println!(
        "\nGuided scenario run saved to {}",
        relative(&saved, cwd).display()
    );
    Ok(())
}

fn cmd_run(cwd: &Path, action: RunAction) -> Result<()> {
    match action {
        RunAction::New { workflow, mode } => {
            let kit_root = require_kit_root()?;
            let wf = load_workflow(&kit_root, cwd, &workflow)?;
            create_workflow_run(&kit_root, cwd, &wf, mode.map(Into::into))
        }
        RunAction::Check {
            run_id,
            check_id,
            outcome,
            note,
            evidence,
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            set_check(&mut run, &check_id, outcome.into(), note, evidence)?;
            save_run(cwd, &run)?;
            println!(
                "{}: {} -> {} ({} passed, {} failed, {} not_checked)",
                run.run_id,
                check_id,
                CheckOutcome::from(outcome),
                run.passed_checks(),
                run.failed_checks(),
                run.not_checked()
            );
            Ok(())
        }
        RunAction::Finding {
            action:
                RunFindingAction::Add {
                    run_id,
                    severity,
                    title,
                    expected,
                    observed,
                    skill,
                    check,
                    evidence,
                    recommendation,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let id = add_finding(
                resolve_kit_root().as_deref(),
                &mut run,
                NewFinding {
                    severity: severity.into(),
                    title,
                    expected,
                    observed,
                    skill,
                    check,
                    evidence,
                    recommendation,
                },
            )?;
            save_run(cwd, &run)?;
            println!("{}: added finding {id}", run.run_id);
            Ok(())
        }
        RunAction::Finding {
            action:
                RunFindingAction::Status {
                    run_id,
                    finding_id,
                    status,
                    evidence,
                },
        } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let status: FindingStatus = status.into();
            set_finding_status(&mut run, &finding_id, status, evidence)?;
            save_run(cwd, &run)?;
            println!(
                "{}: {finding_id} -> {}",
                run.run_id,
                serde_json::to_value(status)?.as_str().unwrap_or_default()
            );
            Ok(())
        }
        RunAction::Import { run_id, from } => {
            let (_, mut run) = load_run(cwd, &run_id)?;
            let (_, source) = load_run(cwd, &from)?;
            let scenario_id = source.scenario.as_deref().with_context(|| {
                format!("Run '{from}' is not a scenario run; nothing to import.")
            })?;
            let scenario = load_scenario(cwd, resolve_kit_root().as_deref(), scenario_id)?;
            let imported = import_automated(&mut run, &source, &scenario)?;
            save_run(cwd, &run)?;
            if imported.is_empty() {
                println!(
                    "{}: nothing imported; no mapped assertion of {} passed or failed.",
                    run.run_id, source.run_id
                );
            }
            for i in &imported {
                println!(
                    "{}: {} -> {} (from {} {})",
                    run.run_id,
                    i.check,
                    i.outcome,
                    source.run_id,
                    i.from.join(", ")
                );
            }
            Ok(())
        }
        RunAction::Validate { run_id } => {
            let (path, run) = load_run(cwd, &run_id)?;
            println!(
                "{} is valid ({} checks, {} findings): {}",
                run.run_id,
                run.checks.len(),
                run.findings.len(),
                relative(&path, cwd).display()
            );
            Ok(())
        }
        RunAction::Retest { run_id } => {
            let (_, source) = load_run(cwd, &run_id)?;
            let mut run = build_retest_run(&source)?;
            run.git_commit = git_commit_short(cwd);
            let saved = save_run(cwd, &run)?;
            println!(
                "Created retest run {} of {} (workflow regression): {} check(s), {} open finding(s).",
                run.run_id,
                source.run_id,
                run.checks.len(),
                run.findings.len()
            );
            println!("  saved to {}", relative(&saved, cwd).display());
            Ok(())
        }
    }
}

fn create_workflow_run(
    kit_root: &Path,
    cwd: &Path,
    wf: &Workflow,
    mode: Option<ExecutionMode>,
) -> Result<()> {
    let run = build_workflow_run(kit_root, cwd, wf, mode)?;
    let saved = save_run(cwd, &run)?;
    println!(
        "Created run {} (workflow {}, {} checks, all not_checked).",
        run.run_id,
        wf.id,
        run.checks.len()
    );
    println!("  saved to {}", relative(&saved, cwd).display());
    println!(
        "Record results with `aqk run check {} <check-id> passed|failed|not_checked|na`.",
        run.run_id
    );
    Ok(())
}
