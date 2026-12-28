use aqk_core::models::{CheckOutcome, ExecutionMode, FindingStatus, NotCheckedReason, Severity};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "aqk",
    version,
    about = "App Quality Kit (AQK) — reusable, agent-assisted application quality assurance."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Option<Commands>,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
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
    Doctor {
        /// Install missing npm dependencies for configured Node adapters
        #[arg(long)]
        fix: bool,
    },
    /// Install AQK skills into .agents/skills/ (codex, agents), .claude/skills/ (claude), .cursor/skills/ (cursor) or .gemini/skills/ (gemini)
    Install {
        #[arg(long, value_enum)]
        agent: AgentArg,
        /// Install globally into the same directory under your home folder (for example ~/.claude/skills/) instead of the current project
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
    /// Run a scenario guided, or automated (Playwright for web apps, WebdriverIO for Tauri desktop apps)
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
    /// Skill evals: list cases and grade an agent's run.json against one
    Eval {
        #[command(subcommand)]
        action: EvalAction,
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
    /// Print the domain hints for a URL or window label (`knowledge` in project.yaml); without an argument, list the entries
    Knowledge {
        /// URL, URL path (starting with `/`) or Tauri window label of the view
        target: Option<String>,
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
        /// Trend report across recent runs instead of a single-run report
        #[arg(long, conflicts_with_all = ["run_id", "compare"])]
        trend: bool,
        /// Number of most recent matching runs in the trend (default: 10)
        #[arg(long, requires = "trend", value_parser = clap::value_parser!(u32).range(1..))]
        last: Option<u32>,
        /// Only runs of this workflow id
        #[arg(long, requires = "trend")]
        workflow: Option<String>,
        /// Only runs of this scenario id
        #[arg(long, requires = "trend")]
        scenario: Option<String>,
        #[command(subcommand)]
        action: Option<ReportAction>,
    },
    /// Evaluate the release gate of the newest workflow run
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
pub(crate) enum EvalAction {
    /// List the eval cases of all skills
    List,
    /// Grade a run.json against a case (exit code 1 if a grader fails)
    Grade {
        /// Case as `<skill>/<case>`, e.g. `accessibility-audit/defects-page`
        case: String,
        /// run.json the agent produced
        run_json: std::path::PathBuf,
    },
    /// Grade a directory of eval run JSON files and print a benchmark summary table
    Summary {
        /// Directory containing `<skill>__<case>.json` or `<skill>/<case>/run.json` (default: .aqk/eval-results)
        #[arg(long)]
        dir: Option<std::path::PathBuf>,
        /// Output format: md or json
        #[arg(long, value_enum, default_value = "md")]
        format: EvalSummaryFormat,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum EvalSummaryFormat {
    Md,
    Json,
}

#[derive(Subcommand)]
pub(crate) enum BaselineAction {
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
pub(crate) enum AxeAction {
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
pub(crate) enum AgentArg {
    Codex,
    Claude,
    Cursor,
    Gemini,
    Agents,
}

#[derive(Subcommand)]
pub(crate) enum SkillsAction {
    /// List all available AQK skills
    List,
}

#[derive(Subcommand)]
pub(crate) enum ScenarioAction {
    /// Execute a scenario by ID or path
    Run {
        scenario: String,
        #[arg(long)]
        guided: bool,
        #[arg(long)]
        automated: bool,
        /// Default: playwright for web projects, else `drivers.regression` of project.yaml if it is one of these, else webdriverio
        #[arg(long, value_enum)]
        driver: Option<DriverArg>,
        /// With --automated: start no session, record every check as not_checked
        #[arg(long)]
        dry_run: bool,
        /// With --automated (playwright or webdriverio): record a video and an interaction trace
        /// (needed by `aqk video create`)
        #[arg(long)]
        record: bool,
    },
    /// Build a scenario from the verified steps (passed, with evidence) of a recorded run
    Extract {
        run_id: String,
        /// Scenario id (default: `<scenario>-extracted`, or `extracted-<run id>`)
        #[arg(long)]
        name: Option<String>,
        /// Output file (default: `.aqk/scenarios/<name>.yaml`)
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// Overwrite an existing file
        #[arg(long)]
        force: bool,
    },
    /// List or clear the step cache: concrete targets of steps an agent verified, replayed by automated runs
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}

#[derive(Subcommand)]
pub(crate) enum CacheAction {
    /// List the cached step resolutions
    List,
    /// Delete the cache of a scenario, or of all scenarios
    Clear { scenario: Option<String> },
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum DriverArg {
    Webdriverio,
    Playwright,
}

#[derive(Subcommand)]
pub(crate) enum WorkflowAction {
    /// List all available workflow profiles
    List,
    /// Create a run for a workflow profile and show its steps and how to run each one
    Run { workflow: String },
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ModeArg {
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
pub(crate) enum OutcomeArg {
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
pub(crate) enum ReasonArg {
    #[value(name = "no_evidence")]
    NoEvidence,
    #[value(name = "blocked_login")]
    BlockedLogin,
    #[value(name = "blocked_approval")]
    BlockedApproval,
    #[value(name = "blocked_by_failure")]
    BlockedByFailure,
    #[value(name = "tool_missing")]
    ToolMissing,
    #[value(name = "out_of_scope")]
    OutOfScope,
    Other,
}

impl From<ReasonArg> for NotCheckedReason {
    fn from(r: ReasonArg) -> Self {
        match r {
            ReasonArg::NoEvidence => Self::NoEvidence,
            ReasonArg::BlockedLogin => Self::BlockedLogin,
            ReasonArg::BlockedApproval => Self::BlockedApproval,
            ReasonArg::BlockedByFailure => Self::BlockedByFailure,
            ReasonArg::ToolMissing => Self::ToolMissing,
            ReasonArg::OutOfScope => Self::OutOfScope,
            ReasonArg::Other => Self::Other,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum FindingStatusArg {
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
pub(crate) enum SeverityArg {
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
pub(crate) enum RunAction {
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
        /// Why the check stays not_checked (only with outcome not_checked)
        #[arg(long, value_enum)]
        reason: Option<ReasonArg>,
        /// Action this check performed (e.g. click, fill); makes the check extractable with
        /// `aqk scenario extract`. An unknown check id is added as a step check.
        #[arg(long)]
        action: Option<String>,
        /// Target of the action: a label/text, or a JSON object such as '{"role":"button","label":"Save"}'
        #[arg(long, requires = "action")]
        target: Option<String>,
        /// Value of an action that types nothing (navigate URL, key for press)
        #[arg(long, requires = "action")]
        value: Option<String>,
        /// Fixture that holds the typed value of fill/select/upload (the value itself is never stored)
        #[arg(long, requires = "action")]
        fixture: Option<String>,
        /// Scenario this run executes (stored in the run); a verified step check (`step-NN`
        /// with --action, --target and --evidence) of an agent or hybrid run then updates the step cache
        #[arg(long)]
        scenario: Option<String>,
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
pub(crate) enum RunFindingAction {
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
        /// ID of a check this finding belongs to; repeat for a finding that covers several checks
        #[arg(long)]
        check: Vec<String>,
        /// One step to reproduce; repeat in order
        #[arg(long)]
        steps: Vec<String>,
        /// Whether the finding reproduces reliably
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        reproducible: bool,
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
    /// Accept a finding's risk until a date; the release gate lets it pass until then
    AcceptRisk {
        run_id: String,
        finding_id: String,
        /// Why the finding is not fixed for this release
        #[arg(long)]
        reason: String,
        /// Who accepted the risk
        #[arg(long)]
        by: String,
        /// Last day the acceptance holds (YYYY-MM-DD); from the next day the finding blocks again
        #[arg(long)]
        until: chrono::NaiveDate,
    },
    /// Create a focused regression run to re-verify a single finding
    Retest { run_id: String, finding_id: String },
}

#[derive(Subcommand)]
pub(crate) enum VideoAction {
    /// Create video bundle (trace, captions, documentation, YouTube metadata, VideoObject)
    Create {
        scenario: String,
        /// Use this video instead of the one recorded with `aqk scenario run --record`
        #[arg(long)]
        recording: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
pub(crate) enum ReportAction {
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
pub(crate) enum ReportFormat {
    Md,
    Html,
    Json,
    Sarif,
    PrComment,
    All,
}

#[derive(Subcommand)]
pub(crate) enum ReleaseAction {
    /// Check release gate (blocks on open P0/P1 findings)
    Check {
        #[arg(long)]
        require_all_checked: bool,
        /// Run to evaluate (default: the newest workflow run with its retests applied; a blocked run of another workflow comes first)
        #[arg(long)]
        run: Option<String>,
    },
}

#[derive(Subcommand)]
pub(crate) enum IssuesAction {
    /// Export confirmed findings from the latest run via `gh`
    Export {
        #[arg(long)]
        repo: String,
        /// Explicit approval required to create external GitHub Issues
        #[arg(long)]
        approve: bool,
    },
}
