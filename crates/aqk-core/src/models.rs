use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Manual,
    Guided,
    Agent,
    Automated,
    Hybrid,
}

impl std::fmt::Display for ExecutionMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Manual => "manual",
            Self::Guided => "guided",
            Self::Agent => "agent",
            Self::Automated => "automated",
            Self::Hybrid => "hybrid",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Critical,
    Major,
    Minor,
    Improvement,
}

impl Severity {
    pub fn priority_code(&self) -> &'static str {
        match self {
            Self::Critical => "P0",
            Self::Major => "P1",
            Self::Minor => "P2",
            Self::Improvement => "P3",
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            Self::Critical => "P0 Critical",
            Self::Major => "P1 Major",
            Self::Minor => "P2 Minor",
            Self::Improvement => "P3 Improvement",
        }
    }

    pub fn blocks_release(&self) -> bool {
        matches!(self, Self::Critical | Self::Major)
    }
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.display_label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    Open,
    Confirmed,
    RetestedPass,
    WontFix,
    Duplicate,
    /// Not fixed, risk accepted with a reason, an owner and an expiry date
    /// ([`Finding::acceptance`]); the release gate lets it pass until it expires.
    AcceptedRisk,
}

impl FindingStatus {
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Open | Self::Confirmed)
    }
}

/// Why and until when a finding's risk is accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskAcceptance {
    pub reason: String,
    pub accepted_by: String,
    /// Last day the acceptance holds; from the next day the finding blocks again.
    pub expires: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub category: String,
    pub severity: Severity,
    pub status: FindingStatus,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// IDs of the run checks this finding belongs to; stored as a string when
    /// there is one, as a list when there are several.
    #[serde(default, with = "one_or_many", skip_serializing_if = "Vec::is_empty")]
    pub check: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ExecutionMode>,
    pub expected: String,
    pub observed: String,
    pub reproducible: bool,
    /// Steps to reproduce, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommendation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime<Utc>>,
    /// Set together with status `accepted_risk`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceptance: Option<RiskAcceptance>,
}

impl Finding {
    /// The acceptance, when the status is `accepted_risk` and it has not expired by `today`.
    pub fn active_acceptance(&self, today: NaiveDate) -> Option<&RiskAcceptance> {
        self.acceptance
            .as_ref()
            .filter(|a| self.status == FindingStatus::AcceptedRisk && a.expires >= today)
    }

    /// Identifies the same problem in different runs by scenario, checks and title. The `id`
    /// does not: every run numbers its findings from `AQK-0001`.
    pub fn fingerprint(&self) -> String {
        let mut checks = self.check.clone();
        checks.sort();
        let title = self.title.trim().to_lowercase();
        crate::step_cache::fnv1a(&serde_json::json!([self.scenario, checks, title]).to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckOutcome {
    Passed,
    Failed,
    NotChecked,
    Na,
}

impl std::fmt::Display for CheckOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::NotChecked => "not_checked",
            Self::Na => "na",
        };
        f.write_str(s)
    }
}

/// Why a check stayed `not_checked`. Only meaningful with that outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotCheckedReason {
    NoEvidence,
    BlockedLogin,
    BlockedApproval,
    BlockedByFailure,
    ToolMissing,
    OutOfScope,
    Other,
}

impl NotCheckedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoEvidence => "no_evidence",
            Self::BlockedLogin => "blocked_login",
            Self::BlockedApproval => "blocked_approval",
            Self::BlockedByFailure => "blocked_by_failure",
            Self::ToolMissing => "tool_missing",
            Self::OutOfScope => "out_of_scope",
            Self::Other => "other",
        }
    }
}

impl std::fmt::Display for NotCheckedReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub id: String,
    pub category: String,
    pub title: String,
    pub outcome: CheckOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<NotCheckedReason>,
    /// The action this check performed; lets `aqk scenario extract` rebuild a scenario step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StepRecord>,
    /// Where the concrete resolution of a scenario step came from (see [`Resolution`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<Resolution>,
}

/// Where a step check got its concrete target from: the step cache, an agent that resolved it,
/// or the scenario's own target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Cache,
    Agent,
    Scenario,
}

impl Resolution {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cache => "cache",
            Self::Agent => "agent",
            Self::Scenario => "scenario",
        }
    }
}

/// Action recorded with a check. Typed input is never stored: `fixture` names the scenario
/// fixture that holds it, and `value` is only used by actions that type nothing (navigate, press, ...).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepRecord {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub run_id: String,
    pub project: String,
    pub started_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    pub mode: ExecutionMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retest_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_commit: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_versions: BTreeMap<String, String>,
    /// Conditions of the run itself that can affect its checks, reported by the adapter (for
    /// example an app window that was not visible). They never change a check's outcome.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    pub checks: Vec<CheckResult>,
    pub findings: Vec<Finding>,
}

impl RunRecord {
    pub fn passed_checks(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.outcome == CheckOutcome::Passed)
            .count()
    }

    pub fn failed_checks(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.outcome == CheckOutcome::Failed)
            .count()
    }

    /// In `agent` and `hybrid` runs a `passed` check needs at least one evidence
    /// item. Others are stored as `not_checked` with reason `no_evidence`.
    /// Returns how many checks were downgraded.
    pub fn enforce_evidence(&mut self) -> usize {
        if !matches!(self.mode, ExecutionMode::Agent | ExecutionMode::Hybrid) {
            return 0;
        }
        let mut downgraded = 0;
        for c in &mut self.checks {
            if c.outcome == CheckOutcome::Passed && c.evidence.iter().all(|e| e.trim().is_empty()) {
                c.outcome = CheckOutcome::NotChecked;
                c.reason = Some(NotCheckedReason::NoEvidence);
                downgraded += 1;
            }
        }
        downgraded
    }

    pub fn not_checked(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.outcome == CheckOutcome::NotChecked)
            .count()
    }

    pub fn is_passing(&self) -> bool {
        let has_blocking_finding = self
            .findings
            .iter()
            .any(|f| f.status.is_open() && f.severity.blocks_release());
        self.failed_checks() == 0 && self.passed_checks() > 0 && !has_blocking_finding
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub project: ProjectMeta,
    pub application: ApplicationConfig,
    #[serde(default)]
    pub drivers: DriversConfig,
    #[serde(default)]
    pub testing: TestingConfig,
    #[serde(default)]
    pub review: ReviewConfig,
    #[serde(default)]
    pub video: VideoConfig,
    #[serde(default)]
    pub publishing: PublishingConfig,
    #[serde(default)]
    pub knowledge: Vec<KnowledgeEntry>,
}

/// Domain hints for a view: `file` (relative to `.aqk/`) applies where `match` (URL path glob or
/// Tauri window label) fits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    #[serde(rename = "match")]
    pub pattern: String,
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub name: String,
    pub framework: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationConfig {
    pub start: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    #[serde(default)]
    pub platform: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DriversConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regression: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frontend: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingConfig {
    #[serde(default = "default_env")]
    pub environment: String,
    #[serde(default = "default_fixtures_dir")]
    pub data: String,
    #[serde(default = "default_true")]
    pub reset_before_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset_command: Option<String>,
    #[serde(default)]
    pub allow_production_data: bool,
    /// Extra hosts (`host`, `host:port`, `*.host`) that automated and agent runs may open;
    /// local hosts are always allowed.
    #[serde(default)]
    pub allowed_hosts: Vec<String>,
    /// Values that redaction leaves readable, e.g. a demo account's address; an entry starting
    /// with `@` allows a whole domain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redaction_allow: Vec<String>,
    /// `mock` when the app under test talks to a mock backend: checks that need a real one
    /// start as `not_checked` with a reason.
    #[serde(default)]
    pub backend: Backend,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    #[default]
    Real,
    Mock,
}

impl Default for TestingConfig {
    fn default() -> Self {
        Self {
            environment: default_env(),
            data: default_fixtures_dir(),
            reset_before_run: true,
            reset_command: None,
            allow_production_data: false,
            allowed_hosts: Vec::new(),
            redaction_allow: Vec::new(),
            backend: Backend::Real,
        }
    }
}

fn default_env() -> String {
    "development".to_string()
}

fn default_fixtures_dir() -> String {
    "fixtures/".to_string()
}

fn default_true() -> bool {
    true
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_renderer() -> String {
    "hyperframes".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewConfig {
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default)]
    pub themes: Vec<String>,
    #[serde(default)]
    pub window_sizes: Vec<[u32; 2]>,
}

impl Default for ReviewConfig {
    fn default() -> Self {
        Self {
            language: default_lang(),
            themes: vec!["light".to_string(), "dark".to_string()],
            window_sizes: vec![[1024, 768], [1440, 900]],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_renderer")]
    pub renderer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<[u32; 2]>,
    #[serde(default)]
    pub narration: bool,
    #[serde(default = "default_true")]
    pub captions: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branding: Option<String>,
    /// Post-processing of `tutorial.mp4`, driven by the interaction trace.
    #[serde(default)]
    pub effects: VideoEffects,
}

/// FFmpeg post-processing of the tutorial video (`video.effects` in `project.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoEffects {
    /// Playback factor for idle segments (gaps between steps, waits, navigation); `1` turns the
    /// speed-up off. Steps themselves always play at normal speed.
    #[serde(default = "default_idle_speedup")]
    pub idle_speedup: f64,
    /// Gaps longer than this many milliseconds count as idle.
    #[serde(default = "default_idle_threshold_ms")]
    pub idle_threshold_ms: u64,
    /// Marker at the recorded position of click steps.
    #[serde(default = "default_true")]
    pub click_highlight: bool,
    /// Briefly zoom in on the target of click steps.
    #[serde(default)]
    pub zoom: bool,
    #[serde(default = "default_zoom_factor")]
    pub zoom_factor: f64,
    /// Mux the captions into the video as a switchable subtitle track.
    #[serde(default = "default_true")]
    pub soft_subtitles: bool,
}

fn default_idle_speedup() -> f64 {
    4.0
}

fn default_idle_threshold_ms() -> u64 {
    1500
}

fn default_zoom_factor() -> f64 {
    1.6
}

impl Default for VideoEffects {
    fn default() -> Self {
        Self {
            idle_speedup: default_idle_speedup(),
            idle_threshold_ms: default_idle_threshold_ms(),
            click_highlight: true,
            zoom: false,
            zoom_factor: default_zoom_factor(),
            soft_subtitles: true,
        }
    }
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            renderer: default_renderer(),
            recorder: None,
            resolution: Some([2560, 1440]),
            narration: false,
            captions: true,
            branding: None,
            effects: VideoEffects::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishingConfig {
    #[serde(default)]
    pub youtube: bool,
    #[serde(default)]
    pub github_issues: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_repo: Option<String>,
    #[serde(default = "default_true")]
    pub require_approval: bool,
}

impl Default for PublishingConfig {
    fn default() -> Self {
        Self {
            youtube: false,
            github_issues: false,
            github_repo: None,
            require_approval: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub objective: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default)]
    pub preconditions: Vec<serde_json::Value>,
    #[serde(default)]
    pub fixtures: BTreeMap<String, serde_json::Value>,
    pub steps: Vec<ScenarioStep>,
    #[serde(default)]
    pub assertions: Vec<serde_json::Value>,
    #[serde(default)]
    pub review: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video: Option<ScenarioVideo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioStep {
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    /// Answer to a native dialog the step opens: `accept` or `dismiss`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialog: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expect: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioVideo {
    #[serde(default)]
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_target: Option<u32>,
    #[serde(default)]
    pub chapters: Vec<VideoChapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoChapter {
    pub step: u32,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub title: String,
    pub description: String,
    #[serde(default = "default_hybrid")]
    pub default_mode: ExecutionMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_gate: Option<WorkflowReleaseGate>,
    pub steps: Vec<WorkflowStep>,
}

fn default_hybrid() -> ExecutionMode {
    ExecutionMode::Hybrid
}

/// Blocking rule of a workflow. Without a `release_gate` in the workflow the
/// default applies: block on open critical and major findings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowReleaseGate {
    #[serde(default = "default_block_on")]
    pub block_on: Vec<Severity>,
    #[serde(default)]
    pub require_all_checked: bool,
    /// Minimum share (0–1) of checks that must be evaluated (not `not_checked`).
    /// Ignored when `require_all_checked` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_checked: Option<f64>,
}

impl Default for WorkflowReleaseGate {
    fn default() -> Self {
        Self {
            block_on: default_block_on(),
            require_all_checked: false,
            min_checked: None,
        }
    }
}

fn default_block_on() -> Vec<Severity> {
    vec![Severity::Critical, Severity::Major]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub kind: String,
    pub target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<ExecutionMode>,
    #[serde(default = "default_true")]
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionTrace {
    pub scenario_id: String,
    pub run_id: String,
    pub started_at: DateTime<Utc>,
    /// File name of the recorded video inside the run's recording directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    /// Video/viewport size in pixels; `bbox` values are in this coordinate space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<Viewport>,
    /// Total length of the recording in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    pub events: Vec<TraceEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub step: usize,
    pub timestamp_ms: u64,
    pub duration_ms: u64,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
    /// Element box (video pixels) for click markers; only for actions that target an element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<BoundingBox>,
    pub state: String,
}

/// Serde for a field written as a single string or a list of strings.
mod one_or_many {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }

    pub fn serialize<S: Serializer>(v: &[String], s: S) -> Result<S::Ok, S::Error> {
        match v {
            [one] => one.serialize(s),
            many => many.serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
        Ok(match OneOrMany::deserialize(d)? {
            OneOrMany::One(one) => vec![one],
            OneOrMany::Many(many) => many,
        })
    }
}
