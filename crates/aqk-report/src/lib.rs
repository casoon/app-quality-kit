mod gate;
mod github;
mod i18n;
mod render_html;
mod render_json;
mod render_md;
mod render_pr_comment;
mod sarif;
mod summary;
mod trend;

pub use gate::{
    ReleaseEvaluation, ReleaseStatus, evaluate_release, evaluate_release_lang,
    evaluate_release_with_gate,
};
pub use github::export_finding_to_github_issue;
pub use i18n::Lang;
pub use render_html::{render_html, render_html_lang, render_html_with_gate};
pub use render_json::{render_json, render_json_lang, render_json_with_gate};
pub use render_md::{render_markdown, render_markdown_lang, render_markdown_with_gate};
pub use render_pr_comment::render_pr_comment;
pub use sarif::{render_sarif, render_sarif_with_gate};
pub use summary::{
    CategoryMetrics, QualitySummary, RunComparison, compare_runs, not_checked_by_reason,
    resolution_counts, summarize_run, summarize_run_lang, summarize_run_with_gate,
};
pub use trend::{
    TrendDelta, TrendEntry, TrendMetric, TrendReport, build_trend, render_trend_html,
    render_trend_json, render_trend_markdown,
};
