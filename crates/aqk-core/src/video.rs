use crate::models::{InteractionTrace, ProjectConfig, RunRecord, Scenario, TraceEvent};
use anyhow::{Context, Result, bail};
use chrono::Utc;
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

pub fn build_interaction_trace(scenario: &Scenario, run: &RunRecord) -> InteractionTrace {
    let mut events = Vec::new();
    let step_duration_ms: u64 = scenario
        .video
        .as_ref()
        .and_then(|v| v.duration_target)
        .map(|secs| (secs as u64 * 1000) / scenario.steps.len().max(1) as u64)
        .unwrap_or(4000);

    for (idx, step) in scenario.steps.iter().enumerate() {
        let target = step.target.as_ref().map(|t| match t {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Object(map) => map
                .get("label")
                .or_else(|| map.get("text"))
                .or_else(|| map.get("selector"))
                .and_then(|v| v.as_str())
                .unwrap_or("element")
                .to_string(),
            other => other.to_string(),
        });
        let caption = step.caption.clone().unwrap_or_else(|| match &target {
            Some(t) => format!("{}: {}", step.action.replace('_', " "), t),
            None => step.action.replace('_', " "),
        });
        events.push(TraceEvent {
            step: idx + 1,
            timestamp_ms: idx as u64 * step_duration_ms,
            duration_ms: step_duration_ms,
            action: step.action.clone(),
            target,
            caption: Some(caption),
            screenshot: Some(format!("screenshots/step-{:03}.png", idx + 1)),
            state: "passed".to_string(),
        });
    }

    InteractionTrace {
        scenario_id: scenario.id.clone(),
        run_id: run.run_id.clone(),
        started_at: Utc::now(),
        events,
    }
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

    // Interaction trace
    let trace = build_interaction_trace(scenario, run);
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
        .events
        .last()
        .map(|e| (e.timestamp_ms + e.duration_ms) / 1000)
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

    if let Some(raw_src) = raw_recording
        && raw_src.is_file()
    {
        let raw_dst = out_dir.join("recording-raw.mp4");
        fs::copy(raw_src, &raw_dst)?;

        // Attempt FFmpeg thumbnail extraction + normalized tutorial.mp4
        if command_exists("ffmpeg") {
            let thumb = out_dir.join("thumbnail.png");
            let status = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-i",
                    raw_dst.to_str().unwrap_or_default(),
                    "-ss",
                    "00:00:01",
                    "-vframes",
                    "1",
                    thumb.to_str().unwrap_or_default(),
                ])
                .status();
            if let Ok(s) = status
                && s.success()
            {
                thumbnail_path = Some(thumb);
            }

            let tutorial_mp4 = out_dir.join("tutorial.mp4");
            let render_status = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-i",
                    raw_dst.to_str().unwrap_or_default(),
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    "-movflags",
                    "+faststart",
                    tutorial_mp4.to_str().unwrap_or_default(),
                ])
                .status();
            if let Ok(s) = render_status
                && s.success()
            {
                rendered_video = Some(tutorial_mp4);
            }
        } else {
            notes.push(
                "FFmpeg not installed: tutorial.mp4 and thumbnail.png marked not_checked."
                    .to_string(),
            );
        }
    } else {
        notes.push(
            "No raw recording supplied: metadata, captions, trace, and documentation generated. Provide `--recording <file.mp4>` or capture via macOS `screencapture -v` to render tutorial.mp4."
                .to_string(),
        );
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
