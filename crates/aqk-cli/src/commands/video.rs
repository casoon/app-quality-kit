use anyhow::Context;
use anyhow::Result;
use aqk_core::kit::resolve_kit_root;
use aqk_core::project::{list_runs, load_project, load_scenario};
use aqk_core::video::create_video_bundle;
use std::path::{Path, PathBuf};

pub(crate) fn cmd_create(cwd: &Path, scenario: String, recording: Option<PathBuf>) -> Result<()> {
    let kit_root = resolve_kit_root();
    let proj = load_project(cwd)?;
    let sc = load_scenario(cwd, kit_root.as_deref(), &scenario)?;
    // The newest run of this scenario, not just the newest run.
    let (_, latest_run) = list_runs(cwd)?
                    .into_iter()
                    .find(|(_, r)| r.scenario.as_deref() == Some(sc.id.as_str()))
                    .with_context(|| {
                        format!(
                            "No run of scenario '{}' found. Run `aqk scenario run {} --automated --driver playwright --record` first.",
                            sc.id, sc.id
                        )
                    })?;
    println!("Run: {}", latest_run.run_id);
    let bundle = create_video_bundle(cwd, &proj, &sc, &latest_run, recording.as_deref())?;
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
