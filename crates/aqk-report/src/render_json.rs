use crate::i18n::Lang;
use crate::summary::{summarize_run_lang, summarize_run_with_gate};
use anyhow::Result;
use aqk_core::models::{RunRecord, WorkflowReleaseGate};

pub fn render_json(run: &RunRecord, require_all_checked: bool) -> Result<String> {
    render_json_with_gate(run, &WorkflowReleaseGate::default(), require_all_checked)
}

pub fn render_json_with_gate(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
) -> Result<String> {
    let summary = summarize_run_with_gate(run, gate, require_all_checked);
    Ok(serde_json::to_string_pretty(&summary)?)
}

/// JSON field names stay English; the release reason follows `lang` and a
/// `language` field names it.
pub fn render_json_lang(
    run: &RunRecord,
    gate: &WorkflowReleaseGate,
    require_all_checked: bool,
    lang: Lang,
) -> Result<String> {
    let summary = summarize_run_lang(run, gate, require_all_checked, lang);
    let mut value = serde_json::to_value(&summary)?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("language".to_string(), lang.code().into());
    }
    Ok(serde_json::to_string_pretty(&value)?)
}
