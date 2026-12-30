use crate::models::{
    BoundingBox, InteractionTrace, ProjectConfig, RunRecord, Scenario, TraceEvent, Viewport,
};
use crate::video_effects::{
    build_filter_graph, build_render_args, is_identity, plan_segments, retime_trace,
};
use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct VideoBundle {
    pub output_dir: PathBuf,
    pub trace_path: PathBuf,
    pub vtt_path: PathBuf,
    pub srt_path: PathBuf,
    pub documentation_path: PathBuf,
    pub youtube_title_path: PathBuf,
    pub youtube_description_path: PathBuf,
    pub youtube_chapters_path: PathBuf,
    pub video_object_path: PathBuf,
    pub rendered_video: Option<PathBuf>,
    pub thumbnail_path: Option<PathBuf>,
    pub notes: Vec<String>,
}

/// Ensures video production only runs for a scenario that has a verified passing run.
pub fn assert_passing_run(run: &RunRecord, scenario_id: &str) -> Result<()> {
    match &run.scenario {
        Some(s) if s == scenario_id => {}
        Some(s) => bail!(
            "Latest run '{}' belongs to scenario '{}', not '{}'. Run the scenario first.",
            run.run_id,
            s,
            scenario_id
        ),
        None => bail!(
            "Latest run '{}' is not a scenario run. Run `aqk scenario run {}` first.",
            run.run_id,
            scenario_id
        ),
    }
    if run.not_checked() > 0 {
        bail!(
            "Video creation blocked: run '{}' has {} not_checked check(s). Every step must be verified before it is shown in a tutorial.",
            run.run_id,
            run.not_checked()
        );
    }
    if !run.is_passing() {
        bail!(
            "Video creation blocked: run '{}' is not passing ({} failed checks, {} open blocking findings). Fix issues and re-run before generating video.",
            run.run_id,
            run.failed_checks(),
            run.findings
                .iter()
                .filter(|f| f.status.is_open() && f.severity.blocks_release())
                .count()
        );
    }
    Ok(())
}

/// Interaction trace as written by the Playwright and WebdriverIO adapters during a recorded run
/// (`.aqk/runs/<run-id>/recording/interaction-trace.json`). Times are milliseconds since the
/// start of the video.
#[derive(Debug, Clone, Deserialize)]
pub struct RecordedTrace {
    pub scenario_id: String,
    #[serde(default)]
    pub video: Option<String>,
    #[serde(default)]
    pub viewport: Option<Viewport>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    pub started_at: chrono::DateTime<Utc>,
    pub events: Vec<RecordedEvent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecordedEvent {
    pub step: usize,
    pub action: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub selector: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub outcome: String,
    #[serde(default)]
    pub screenshot: Option<String>,
    #[serde(default)]
    pub bbox: Option<BoundingBox>,
}

/// Captions are never shorter than this, so a very fast step stays readable.
const MIN_CAPTION_MS: u64 = 500;

/// Directory the recorded run wrote its video and trace to.
pub fn recording_dir(project_root: &Path, run_id: &str) -> PathBuf {
    project_root
        .join(".aqk")
        .join("runs")
        .join(run_id)
        .join("recording")
}

/// Loads the trace of the recorded run. There is deliberately no synthetic fallback: a tutorial
/// is only built from what a real, recorded run did.
pub fn load_recorded_trace(
    project_root: &Path,
    run: &RunRecord,
    scenario_id: &str,
) -> Result<RecordedTrace> {
    let path = recording_dir(project_root, &run.run_id).join("interaction-trace.json");
    if !path.is_file() {
        bail!(
            "Run '{}' has no recording ({} missing). Record it first: `aqk scenario run {} --automated --driver playwright --record` (or `--driver webdriverio --record` for a Tauri app), then run `aqk video create` again.",
            run.run_id,
            path.display(),
            scenario_id
        );
    }
    let raw = fs::read_to_string(&path)?;
    serde_json::from_str(&raw)
        .with_context(|| format!("Invalid interaction trace {}", path.display()))
}

fn describe_target(step_target: Option<&serde_json::Value>) -> Option<String> {
    step_target.map(|t| match t {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(map) => map
            .get("label")
            .or_else(|| map.get("text"))
            .or_else(|| map.get("test_id"))
            .or_else(|| map.get("selector"))
            .or_else(|| map.get("role"))
            .and_then(|v| v.as_str())
            .unwrap_or("element")
            .to_string(),
        other => other.to_string(),
    })
}

/// A readable caption for a step without `caption`: a short sentence for the action, followed by
/// the expected result (`expect.description`) when the step has one. Typed values are never
/// shown (no secrets in captions); only key names and navigation paths are.
fn derive_caption(step: &crate::models::ScenarioStep, target: Option<&str>) -> String {
    let value = step.value.as_ref().and_then(|v| v.as_str());
    let on = |verb: &str| match target {
        Some(t) => format!("{verb} {t}"),
        None => verb.to_string(),
    };
    let action = match step.action.as_str() {
        "navigate" => match value {
            Some("/") | None => "Open the app".to_string(),
            Some(path) => format!("Open {path}"),
        },
        "open_navigation" => "Open the navigation".to_string(),
        "click" => on("Click"),
        "double_click" => on("Double-click"),
        "right_click" => on("Right-click"),
        "fill" => match target {
            Some(t) => format!("Enter text in {t}"),
            None => "Enter text".to_string(),
        },
        "clear" => on("Clear"),
        "select" => match target {
            Some(t) => format!("Choose an option in {t}"),
            None => "Choose an option".to_string(),
        },
        "check" => on("Check"),
        "uncheck" => on("Uncheck"),
        "press" => match value {
            Some(key) => format!("Press {key}"),
            None => "Press a key".to_string(),
        },
        "hover" => on("Point at"),
        "scroll" => match target {
            Some(t) => format!("Scroll to {t}"),
            None => "Scroll".to_string(),
        },
        "wait" => "Wait".to_string(),
        "upload" => match target {
            Some(t) => format!("Upload a file to {t}"),
            None => "Upload a file".to_string(),
        },
        "resize_window" => "Resize the window".to_string(),
        "emulate" => "Change the environment".to_string(),
        "scroll_sweep" => "Scroll through the page".to_string(),
        "idle_wait" => "Wait without interacting".to_string(),
        "restart_app" => "Restart the app".to_string(),
        "screenshot" => "Take a screenshot".to_string(),
        "assert" => "Check the result".to_string(),
        other => on(&other.replace('_', " ")),
    };
    let expected = step
        .expect
        .as_ref()
        .and_then(|e| e.get("description").and_then(|d| d.as_str()).or(e.as_str()));
    match expected {
        Some(desc) => format!("{action}. {}", desc.trim()),
        None => format!("{action}."),
    }
}

/// Builds the bundle's trace from a recorded one: real timestamps, outcomes, bounding boxes.
/// Captions come from the scenario step (`caption`) or are derived from action, target and
/// expected result.
/// Fails when the recording does not match the scenario or a step is not `passed`.
pub fn build_interaction_trace(
    scenario: &Scenario,
    run: &RunRecord,
    recorded: &RecordedTrace,
) -> Result<InteractionTrace> {
    if recorded.scenario_id != scenario.id {
        bail!(
            "Recording belongs to scenario '{}', not '{}'.",
            recorded.scenario_id,
            scenario.id
        );
    }
    if recorded.events.len() != scenario.steps.len() {
        bail!(
            "Recording has {} step(s) but scenario '{}' has {}; the scenario changed since the recorded run. Record it again.",
            recorded.events.len(),
            scenario.id,
            scenario.steps.len()
        );
    }
    let mut events = Vec::new();
    let mut last_start = 0;
    for (idx, (step, ev)) in scenario.steps.iter().zip(&recorded.events).enumerate() {
        if ev.step != idx + 1 || ev.action != step.action {
            bail!(
                "Recorded step {} ('{}') does not match scenario step {} ('{}').",
                ev.step,
                ev.action,
                idx + 1,
                step.action
            );
        }
        if ev.outcome != "passed" {
            bail!(
                "Recorded step {} has outcome '{}'; a tutorial shows only passed steps.",
                ev.step,
                ev.outcome
            );
        }
        if ev.end_ms < ev.start_ms || ev.start_ms < last_start {
            bail!("Recorded timestamps of step {} are not monotonic.", ev.step);
        }
        last_start = ev.start_ms;
        let target = ev
            .target
            .clone()
            .or_else(|| describe_target(step.target.as_ref()));
        let caption = step
            .caption
            .clone()
            .unwrap_or_else(|| derive_caption(step, target.as_deref()));
        events.push(TraceEvent {
            step: idx + 1,
            timestamp_ms: ev.start_ms,
            duration_ms: (ev.end_ms - ev.start_ms).max(MIN_CAPTION_MS),
            action: step.action.clone(),
            target,
            caption: Some(caption),
            screenshot: ev.screenshot.clone(),
            bbox: ev.bbox,
            state: ev.outcome.clone(),
        });
    }

    Ok(InteractionTrace {
        scenario_id: scenario.id.clone(),
        run_id: run.run_id.clone(),
        started_at: recorded.started_at,
        video: recorded.video.clone(),
        viewport: recorded.viewport,
        duration_ms: recorded.duration_ms,
        events,
    })
}

pub fn create_video_bundle(
    project_root: &Path,
    project: &ProjectConfig,
    scenario: &Scenario,
    run: &RunRecord,
    raw_recording: Option<&Path>,
) -> Result<VideoBundle> {
    assert_passing_run(run, &scenario.id)?;

    let out_dir = project_root
        .join(".aqk")
        .join("runs")
        .join(&run.run_id)
        .join("video")
        .join(&scenario.id);
    fs::create_dir_all(out_dir.join("screenshots"))?;

    // Copy scenario and test result snapshot
    let scenario_yaml = serde_yaml_ng::to_string(scenario)?;
    fs::write(out_dir.join("scenario.yaml"), scenario_yaml)?;
    fs::write(
        out_dir.join("test-result.json"),
        serde_json::to_string_pretty(run)?,
    )?;

    // Interaction trace and video of the recorded run (never synthesized)
    let recorded = load_recorded_trace(project_root, run, &scenario.id)?;
    let mut trace = build_interaction_trace(scenario, run, &recorded)?;
    for ev in &mut trace.events {
        crate::redact::redact_opt(&mut ev.caption);
    }
    let rec_dir = recording_dir(project_root, &run.run_id);
    let video_source: PathBuf = match raw_recording {
        Some(p) => p.to_path_buf(),
        None => match &recorded.video {
            Some(name) => rec_dir.join(name),
            None => bail!(
                "The recorded run '{}' produced no video file. Record it again with `--record`.",
                run.run_id
            ),
        },
    };
    if !video_source.is_file() {
        bail!("Recording video not found: {}", video_source.display());
    }
    let video_ext = video_source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("webm");
    let raw_name = format!("recording-raw.{video_ext}");
    trace.video = Some(raw_name.clone());
    let trace_path = out_dir.join("interaction-trace.json");
    fs::write(&trace_path, serde_json::to_string_pretty(&trace)?)?;

    // Captions (VTT + SRT)
    let vtt_path = out_dir.join("captions.vtt");
    let srt_path = out_dir.join("captions.srt");
    fs::write(&vtt_path, render_vtt(&trace))?;
    fs::write(&srt_path, render_srt(&trace))?;

    // Documentation
    let documentation_path = out_dir.join("documentation.md");
    fs::write(
        &documentation_path,
        render_documentation(project, scenario, &trace),
    )?;

    // YouTube metadata (never auto-uploaded; approval required)
    let title = scenario
        .video
        .as_ref()
        .and_then(|v| v.title.clone())
        .unwrap_or_else(|| format!("{} — {}", project.project.name, scenario.title));
    let youtube_title_path = out_dir.join("youtube-title.txt");
    fs::write(&youtube_title_path, format!("{title}\n"))?;

    let chapters_text = render_youtube_chapters(scenario, &trace);
    let youtube_chapters_path = out_dir.join("youtube-chapters.txt");
    fs::write(&youtube_chapters_path, &chapters_text)?;

    let youtube_description_path = out_dir.join("youtube-description.md");
    let description = format!(
        "{}\n\n## Chapters\n\n{}\n\n---\nGenerated from verified AQK run `{}` (approval required before publishing).\n",
        scenario.objective, chapters_text, run.run_id
    );
    fs::write(&youtube_description_path, &description)?;

    // schema.org VideoObject JSON-LD
    let total_secs: u64 = trace
        .duration_ms
        .or_else(|| trace.events.last().map(|e| e.timestamp_ms + e.duration_ms))
        .map(|ms| ms.div_ceil(1000))
        .unwrap_or(30);
    let video_object = json!({
        "@context": "https://schema.org",
        "@type": "VideoObject",
        "name": title,
        "description": scenario.objective,
        "inLanguage": project.review.language,
        "duration": format!("PT{total_secs}S"),
        "uploadDate": Utc::now().format("%Y-%m-%d").to_string(),
        "thumbnailUrl": "thumbnail.png",
        "contentUrl": "tutorial.mp4"
    });
    let video_object_path = out_dir.join("video-object.json");
    fs::write(
        &video_object_path,
        serde_json::to_string_pretty(&video_object)?,
    )?;

    let mut notes = Vec::new();
    let mut rendered_video = None;
    let mut thumbnail_path = None;

    {
        let raw_dst = out_dir.join(&raw_name);
        fs::copy(&video_source, &raw_dst)?;
        let render_script = crate::kit::resolve_adapter_dir(
            crate::skills::find_kit_root().as_deref(),
            "hyperframes",
        )
        .map(|(dir, _)| dir.join("render-tutorial.mjs"))
        .unwrap_or_else(|_| PathBuf::from("adapters/hyperframes/render-tutorial.mjs"));
        notes.push(format!(
            "Video and trace come from recorded run '{}'. Compose with title and click markers: `node {} {}`.",
            run.run_id,
            render_script.display(),
            out_dir.display()
        ));
        // Attempt FFmpeg thumbnail extraction + normalized tutorial.mp4
        if command_exists("ffmpeg") {
            let thumb = out_dir.join("thumbnail.png");
            let status = run_ffmpeg(
                &[
                    "-y",
                    "-i",
                    raw_dst.to_str().unwrap_or_default(),
                    "-ss",
                    "00:00:01",
                    "-vframes",
                    "1",
                    thumb.to_str().unwrap_or_default(),
                ],
                "thumbnail.png",
                &mut notes,
            );
            if status {
                thumbnail_path = Some(thumb);
            }

            let tutorial_mp4 = out_dir.join("tutorial.mp4");
            let effects = &project.video.effects;
            let segments = plan_segments(&trace, effects);
            // Captions of the sped-up video are retimed; captions.* keep matching the raw recording.
            let (srt_for_video, retimed) = if is_identity(&segments) {
                (srt_path.clone(), false)
            } else {
                let retimed_trace = retime_trace(&trace, &segments);
                let srt = out_dir.join("tutorial.srt");
                fs::write(&srt, render_srt(&retimed_trace))?;
                fs::write(out_dir.join("tutorial.vtt"), render_vtt(&retimed_trace))?;
                (srt, true)
            };
            let subtitles = (project.video.captions && effects.soft_subtitles)
                .then(|| srt_for_video.to_string_lossy().into_owned());
            let graph = build_filter_graph(&trace, &segments, effects, trace.viewport);
            let raw_str = raw_dst.to_string_lossy().into_owned();
            let out_str = tutorial_mp4.to_string_lossy().into_owned();
            let args = build_render_args(
                &raw_str,
                subtitles.as_deref(),
                &out_str,
                graph.as_deref(),
                "mp4",
            );
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut render_status = run_ffmpeg(&args, "tutorial.mp4", &mut notes);
            if !render_status && graph.is_some() {
                notes.push(
                    "Rendering with effects failed; falling back to a plain transcode (no speed-up, markers or zoom)."
                        .to_string(),
                );
                let plain =
                    build_render_args(&raw_str, subtitles.as_deref(), &out_str, None, "mp4");
                let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
                render_status = run_ffmpeg(&plain, "tutorial.mp4", &mut notes);
                if render_status && retimed {
                    notes.push("tutorial.srt/tutorial.vtt are retimed for the sped-up video and do not match this plain tutorial.mp4; use captions.srt/captions.vtt.".to_string());
                }
            }
            if render_status {
                rendered_video = Some(tutorial_mp4);
            }
        } else {
            notes.push(
                "FFmpeg not installed: tutorial.mp4 and thumbnail.png marked not_checked."
                    .to_string(),
            );
        }
    }

    if project.publishing.require_approval {
        notes.push("Publishing approval gate active (`require_approval: true`): no external upload performed.".to_string());
    }

    Ok(VideoBundle {
        output_dir: out_dir,
        trace_path,
        vtt_path,
        srt_path,
        documentation_path,
        youtube_title_path,
        youtube_description_path,
        youtube_chapters_path,
        video_object_path,
        rendered_video,
        thumbnail_path,
        notes,
    })
}

pub fn render_vtt(trace: &InteractionTrace) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for ev in &trace.events {
        let start = format_vtt_ts(ev.timestamp_ms);
        let end = format_vtt_ts(ev.timestamp_ms + ev.duration_ms);
        let text = ev.caption.as_deref().unwrap_or(&ev.action);
        out.push_str(&format!("{start} --> {end}\n{text}\n\n"));
    }
    out
}

pub fn render_srt(trace: &InteractionTrace) -> String {
    let mut out = String::new();
    for (idx, ev) in trace.events.iter().enumerate() {
        let start = format_srt_ts(ev.timestamp_ms);
        let end = format_srt_ts(ev.timestamp_ms + ev.duration_ms);
        let text = ev.caption.as_deref().unwrap_or(&ev.action);
        out.push_str(&format!("{}\n{start} --> {end}\n{text}\n\n", idx + 1));
    }
    out
}

fn format_vtt_ts(ms: u64) -> String {
    let total_secs = ms / 1000;
    let rem_ms = ms % 1000;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}.{rem_ms:03}")
}

fn format_srt_ts(ms: u64) -> String {
    format_vtt_ts(ms).replace('.', ",")
}

fn format_chapter_ts(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

fn render_youtube_chapters(scenario: &Scenario, trace: &InteractionTrace) -> String {
    if let Some(video) = &scenario.video
        && !video.chapters.is_empty()
    {
        let mut lines = Vec::new();
        for ch in &video.chapters {
            let ms = trace
                .events
                .get(ch.step.saturating_sub(1) as usize)
                .map(|e| e.timestamp_ms)
                .unwrap_or(0);
            lines.push(format!("{} {}", format_chapter_ts(ms), ch.label));
        }
        return lines.join("\n");
    }

    trace
        .events
        .iter()
        .map(|ev| {
            format!(
                "{} Step {}: {}",
                format_chapter_ts(ev.timestamp_ms),
                ev.step,
                ev.caption.as_deref().unwrap_or(&ev.action)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_documentation(
    project: &ProjectConfig,
    scenario: &Scenario,
    trace: &InteractionTrace,
) -> String {
    let mut md = format!(
        "# {}\n\n**Application:** {}  \n**Scenario:** `{}`  \n**Verified Run:** `{}`\n\n## Objective\n\n{}\n\n## Steps\n\n",
        scenario.title, project.project.name, scenario.id, trace.run_id, scenario.objective
    );
    for ev in &trace.events {
        let desc = ev.caption.as_deref().unwrap_or(&ev.action);
        md.push_str(&format!("{}. {}\n", ev.step, desc));
    }
    md
}

/// Looks `cmd` up in `PATH` without spawning a helper, so it works the same on macOS, Linux and
/// Windows (where `PATHEXT` supplies the extensions such as `.exe` or `.cmd`).
pub fn command_exists(cmd: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    let extensions = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
    } else {
        String::new()
    };
    command_in_path(cmd, &path, &extensions)
}

/// `command_exists` for a given `PATH` value and `;`-separated extension list.
pub fn command_in_path(cmd: &str, path: &std::ffi::OsStr, extensions: &str) -> bool {
    std::env::split_paths(path).any(|dir| {
        dir.join(cmd).is_file()
            || extensions
                .split(';')
                .filter(|ext| !ext.is_empty())
                .any(|ext| dir.join(format!("{cmd}{ext}")).is_file())
    })
}

/// Starts a macOS screen recording command helper (returns the command string for manual/scripted invocation).
pub fn macos_recorder_command(output_path: &Path) -> Result<String> {
    let path_str = output_path
        .to_str()
        .context("Invalid UTF-8 in output path")?;
    Ok(format!("screencapture -v -k \"{path_str}\""))
}

/// Runs FFmpeg quietly. On failure the note names the output file and the last lines of FFmpeg's
/// error output; on success nothing is printed.
fn run_ffmpeg(args: &[&str], output: &str, notes: &mut Vec<String>) -> bool {
    match Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error"])
        .args(args)
        .output()
    {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = stderr.lines().rev().take(5).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            notes.push(format!(
                "FFmpeg could not write {output} ({}): {}",
                out.status,
                tail.join(" | ")
            ));
            false
        }
        Err(e) => {
            notes.push(format!("FFmpeg could not be started for {output}: {e}"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ExecutionMode, ScenarioStep};
    use std::collections::BTreeMap;

    fn step(action: &str, target: Option<&str>, caption: Option<&str>) -> ScenarioStep {
        ScenarioStep {
            action: action.to_string(),
            target: target.map(|t| serde_json::json!(t)),
            value: None,
            dialog: None,
            expect: None,
            note: None,
            caption: caption.map(str::to_string),
        }
    }

    fn scenario() -> Scenario {
        Scenario {
            id: "demo".to_string(),
            title: "Demo".to_string(),
            objective: "Demo".to_string(),
            category: None,
            preconditions: Vec::new(),
            fixtures: BTreeMap::new(),
            steps: vec![
                step("navigate", None, Some("Open the app")),
                step("click", Some("Add"), None),
                step("resize_window", None, None),
                ScenarioStep {
                    value: Some(serde_json::json!("Escape")),
                    expect: Some(
                        serde_json::json!({"type": "hidden", "description": "The dialog closes."}),
                    ),
                    ..step("press", None, None)
                },
            ],
            assertions: Vec::new(),
            review: Vec::new(),
            video: None,
        }
    }

    fn run() -> RunRecord {
        RunRecord {
            warnings: Vec::new(),
            run_id: "run-1".to_string(),
            project: "P".to_string(),
            started_at: Utc::now(),
            finished_at: None,
            mode: ExecutionMode::Automated,
            workflow: None,
            retest_of: None,
            skill: None,
            scenario: Some("demo".to_string()),
            platform: None,
            git_commit: None,
            tool_versions: BTreeMap::new(),
            checks: Vec::new(),
            findings: Vec::new(),
        }
    }

    fn recorded(json: serde_json::Value) -> RecordedTrace {
        serde_json::from_value(json).unwrap()
    }

    fn good() -> serde_json::Value {
        serde_json::json!({
            "scenario_id": "demo", "video": "recording.webm",
            "started_at": "2026-12-02T10:00:00Z", "duration_ms": 9000,
            "events": [
                {"step": 1, "action": "navigate", "start_ms": 200, "end_ms": 1500, "outcome": "passed"},
                {"step": 2, "action": "click", "target": "Add", "start_ms": 1500, "end_ms": 4250,
                 "outcome": "passed", "bbox": {"x": 10, "y": 20, "width": 40, "height": 30}},
                {"step": 3, "action": "resize_window", "start_ms": 4250, "end_ms": 4300, "outcome": "passed"},
                {"step": 4, "action": "press", "start_ms": 4300, "end_ms": 5000, "outcome": "passed"},
            ]
        })
    }

    #[test]
    fn captions_use_real_timestamps_and_scenario_captions() {
        let trace = build_interaction_trace(&scenario(), &run(), &recorded(good())).unwrap();
        assert_eq!(trace.events[1].timestamp_ms, 1500);
        assert_eq!(trace.events[1].duration_ms, 2750);
        assert_eq!(trace.events[1].caption.as_deref(), Some("Click Add."));
        assert_eq!(trace.events[1].bbox.unwrap().width, 40);
        assert_eq!(
            trace.events[2].caption.as_deref(),
            Some("Resize the window.")
        );
        assert_eq!(
            trace.events[3].caption.as_deref(),
            Some("Press Escape. The dialog closes.")
        );
        // very short steps still get a readable caption window
        assert_eq!(trace.events[2].duration_ms, MIN_CAPTION_MS);

        let vtt = render_vtt(&trace);
        assert!(vtt.contains("00:00:00.200 --> 00:00:01.500\nOpen the app"));
        assert!(vtt.contains("00:00:01.500 --> 00:00:04.250\nClick Add."));
        let srt = render_srt(&trace);
        assert!(srt.contains("2\n00:00:01,500 --> 00:00:04,250\nClick Add."));
        let chapters = render_youtube_chapters(&scenario(), &trace);
        assert!(chapters.contains("00:01 Step 2: Click Add."));
    }

    #[test]
    fn rejects_mismatched_or_non_monotonic_recordings() {
        let mut bad = good();
        bad["events"][1]["start_ms"] = serde_json::json!(100);
        let err = build_interaction_trace(&scenario(), &run(), &recorded(bad)).unwrap_err();
        assert!(err.to_string().contains("monotonic"), "{err}");

        let mut bad = good();
        bad["events"][0]["outcome"] = serde_json::json!("not_checked");
        assert!(build_interaction_trace(&scenario(), &run(), &recorded(bad)).is_err());

        let mut bad = good();
        bad["events"].as_array_mut().unwrap().pop();
        let err = build_interaction_trace(&scenario(), &run(), &recorded(bad)).unwrap_err();
        assert!(err.to_string().contains("Record it again"), "{err}");

        let mut bad = good();
        bad["scenario_id"] = serde_json::json!("other");
        assert!(build_interaction_trace(&scenario(), &run(), &recorded(bad)).is_err());
    }
}
