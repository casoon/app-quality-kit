//! `visual_baseline` assertions: the adapters only capture a screenshot, AQK compares it with
//! `.aqk/baselines/<scenario id>/<assertion id>.png` here, using the `pixel-diff` crate
//! (pixelmatch-style YIQ diff with anti-aliasing detection and ignore regions).

use crate::models::{CheckOutcome, CheckResult, RunRecord};
use crate::project::AQK_DIR;
use anyhow::{Context, Result, bail};
pub use pixel_diff::RgbaImage;
use pixel_diff::{DiffOptions, PixelError, PixelRect, diff, png_codec};
use serde::Deserialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Default share of changed pixels that still passes (0.1 %).
pub const DEFAULT_THRESHOLD: f64 = 0.001;
/// Decoded images may not exceed this many pixels (guards against decompression bombs).
const MAX_PIXELS: usize = 64 * 1024 * 1024;

// ---- PNG I/O -------------------------------------------------------------------------------

pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage> {
    Ok(png_codec::decode_png_with_limit(bytes, MAX_PIXELS * 4)?)
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>> {
    Ok(png_codec::encode_png(img.as_view())?)
}

// ---- baseline flow -------------------------------------------------------------------------

/// Keeps ids usable as file names; must match the replace in `run-scenario.mjs`.
pub fn safe_name(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn baseline_path(project_root: &Path, scenario_id: &str, assertion_id: &str) -> PathBuf {
    project_root
        .join(AQK_DIR)
        .join("baselines")
        .join(safe_name(scenario_id))
        .join(format!("{}.png", safe_name(assertion_id)))
}

fn rel(project_root: &Path, p: &Path) -> String {
    p.strip_prefix(project_root)
        .unwrap_or(p)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// The screenshot evidence of a `visual_baseline` check (`visual-<id>.png`), if it is a plain
/// project-relative path.
fn screenshot_evidence(check: &CheckResult, assertion_id: &str) -> Option<String> {
    let name = format!("visual-{}.png", safe_name(assertion_id));
    check
        .evidence
        .iter()
        .find(|e| {
            e.rsplit('/').next() == Some(name.as_str())
                && Path::new(e.as_str())
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
        })
        .cloned()
}

/// Comparison settings of one `visual_baseline` assertion.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
struct VisualSpec {
    /// Share of changed pixels that still passes.
    threshold: Option<f64>,
    /// Regions of the screenshot (in its own pixels) left out of the comparison.
    #[serde(default)]
    ignore: Vec<IgnoreRegion>,
    /// Count anti-aliased pixels as changes.
    #[serde(default)]
    include_aa: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
struct IgnoreRegion {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// Every `visual_baseline` assertion with an id: its settings, or why they cannot be read.
fn visual_assertions(
    assertions: &[serde_json::Value],
) -> Vec<(String, Result<VisualSpec, String>)> {
    assertions
        .iter()
        .filter(|a| a.get("type").and_then(|t| t.as_str()) == Some("visual_baseline"))
        .filter_map(|a| {
            let id = a.get("id")?.as_str()?.to_string();
            let spec = VisualSpec::deserialize(a).map_err(|e| e.to_string());
            Some((id, spec))
        })
        .collect()
}

/// Compares every captured `visual_baseline` screenshot with its baseline and updates the checks.
pub fn apply_baselines(
    project_root: &Path,
    scenario_id: &str,
    assertions: &[serde_json::Value],
    checks: &mut [CheckResult],
) {
    for (id, spec) in visual_assertions(assertions) {
        let Some(check) = checks.iter_mut().find(|c| c.id == format!("assert-{id}")) else {
            continue;
        };
        let Some(shot) = screenshot_evidence(check, &id) else {
            continue;
        };
        let spec = match spec {
            Ok(spec) => spec,
            Err(e) => {
                check.outcome = CheckOutcome::NotChecked;
                check.note = Some(format!(
                    "Visual comparison could not run: invalid assertion: {e}"
                ));
                continue;
            }
        };
        if let Err(e) = compare_one(project_root, scenario_id, &id, &shot, &spec, check) {
            check.outcome = CheckOutcome::NotChecked;
            check.note = Some(format!("Visual comparison could not run: {e:#}"));
        }
    }
}

/// "; 12 anti-aliased and 300 ignored pixels not counted", or "" when there are none.
fn not_counted(aa: u64, ignored: u64) -> String {
    match (aa, ignored) {
        (0, 0) => String::new(),
        (aa, 0) => format!("; {aa} anti-aliased pixels not counted"),
        (0, ig) => format!("; {ig} ignored pixels not counted"),
        (aa, ig) => format!("; {aa} anti-aliased and {ig} ignored pixels not counted"),
    }
}

fn compare_one(
    project_root: &Path,
    scenario_id: &str,
    id: &str,
    shot: &str,
    spec: &VisualSpec,
    check: &mut CheckResult,
) -> Result<()> {
    let shot_path = project_root.join(shot);
    let base = baseline_path(project_root, scenario_id, id);
    let base_rel = rel(project_root, &base);
    if !base.is_file() {
        fs::create_dir_all(base.parent().context("baseline path has no parent")?)?;
        fs::copy(&shot_path, &base)?;
        check.outcome = CheckOutcome::NotChecked;
        check.note = Some(format!(
            "Baseline created at {base_rel}; review it and commit it, the next run compares against it."
        ));
        return Ok(());
    }
    let expected = decode_png(&fs::read(&base)?).context("baseline is not a readable PNG")?;
    let actual = decode_png(&fs::read(&shot_path)?).context("screenshot is not a readable PNG")?;
    let limit = spec.threshold.unwrap_or(DEFAULT_THRESHOLD);
    let opts = DiffOptions {
        emit_diff_image: true,
        include_aa: spec.include_aa,
        ignore_regions: spec
            .ignore
            .iter()
            .map(|r| PixelRect::new(r.x, r.y, r.width, r.height))
            .collect(),
        ..DiffOptions::default()
    };
    match diff(expected.as_view(), actual.as_view(), &opts) {
        Err(PixelError::DimensionMismatch { a, b }) => {
            check.outcome = CheckOutcome::Failed;
            check.note = Some(format!(
                "Screenshot is {}x{}, baseline {base_rel} is {}x{}.",
                b.0, b.1, a.0, a.1
            ));
        }
        Err(e) => return Err(e.into()),
        // Nothing left to compare: a pass would claim a check that did not happen.
        Ok(r) if r.ignored_pixels >= r.total_pixels => {
            check.outcome = CheckOutcome::NotChecked;
            check.note = Some(format!(
                "The ignore regions cover the whole {}x{} screenshot; nothing was compared with {base_rel}.",
                r.width, r.height
            ));
        }
        Ok(r) if r.diff_ratio <= limit => {
            check.outcome = CheckOutcome::Passed;
            check.note = Some(format!(
                "Matches baseline {base_rel}: {} of {} compared pixels differ ({:.4} %, limit {:.4} %){}.",
                r.diff_pixels,
                r.total_pixels - r.ignored_pixels,
                r.diff_ratio * 100.0,
                limit * 100.0,
                not_counted(r.aa_pixels, r.ignored_pixels)
            ));
        }
        Ok(r) => {
            check.outcome = CheckOutcome::Failed;
            check.note = Some(format!(
                "Differs from baseline {base_rel}: {} of {} compared pixels changed ({:.4} %, limit {:.4} %){}. If the change is intended: `aqk baseline accept <run-id>`.",
                r.diff_pixels,
                r.total_pixels - r.ignored_pixels,
                r.diff_ratio * 100.0,
                limit * 100.0,
                not_counted(r.aa_pixels, r.ignored_pixels)
            ));
            if let Some(img) = r.diff_image {
                let diff_path =
                    shot_path.with_file_name(format!("visual-{}-diff.png", safe_name(id)));
                fs::write(&diff_path, encode_png(&img)?)?;
                check.evidence.push(rel(project_root, &diff_path));
            }
        }
    }
    Ok(())
}

/// Copies the run's screenshots over the baselines (for intended UI changes). Returns one line
/// per assertion: what was created or replaced.
pub fn accept_baselines(
    project_root: &Path,
    run: &RunRecord,
    only: Option<&str>,
) -> Result<Vec<String>> {
    let scenario_id = run
        .scenario
        .as_deref()
        .context("The run has no scenario; only automated scenario runs carry screenshots.")?;
    let mut lines = Vec::new();
    for check in &run.checks {
        let Some(id) = check.id.strip_prefix("assert-") else {
            continue;
        };
        if only.is_some_and(|o| o != id) {
            continue;
        }
        let Some(shot) = screenshot_evidence(check, id) else {
            continue;
        };
        let base = baseline_path(project_root, scenario_id, id);
        let existed = base.is_file();
        fs::create_dir_all(base.parent().context("baseline path has no parent")?)?;
        fs::copy(project_root.join(&shot), &base)
            .with_context(|| format!("Could not read screenshot {shot}"))?;
        lines.push(format!(
            "{} {} with {shot}",
            if existed { "Replaced" } else { "Created" },
            rel(project_root, &base)
        ));
    }
    if lines.is_empty() {
        match only {
            Some(o) => bail!(
                "Run {} has no visual screenshot for assertion '{o}'.",
                run.run_id
            ),
            None => bail!("Run {} has no visual baseline screenshots.", run.run_id),
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> RgbaImage {
        RgbaImage {
            width: w,
            height: h,
            data: px
                .iter()
                .copied()
                .cycle()
                .take((w * h * 4) as usize)
                .collect(),
        }
    }

    #[test]
    fn png_roundtrip() {
        let a = solid(3, 2, [1, 2, 3, 255]);
        assert_eq!(decode_png(&encode_png(&a).unwrap()).unwrap(), a);
    }

    fn setup(dir: &Path, px: [u8; 4], size: u32) -> CheckResult {
        let ev = ".aqk/runs/run-1/evidence/visual-home.png";
        fs::create_dir_all(dir.join(".aqk/runs/run-1/evidence")).unwrap();
        fs::write(dir.join(ev), encode_png(&solid(size, size, px)).unwrap()).unwrap();
        CheckResult {
            reason: None,
            id: "assert-home".into(),
            category: "functional".into(),
            title: "Assertion: home".into(),
            outcome: CheckOutcome::NotChecked,
            note: Some("pending baseline comparison".into()),
            evidence: vec![ev.into()],
            step: None,
            resolution: None,
        }
    }

    fn run_with(dir: &Path, img: &RgbaImage, assertion: serde_json::Value) -> CheckResult {
        let mut checks = vec![setup(dir, [0; 4], 1)];
        fs::write(dir.join(&checks[0].evidence[0]), encode_png(img).unwrap()).unwrap();
        apply_baselines(dir, "scn", &[assertion], &mut checks);
        checks.remove(0)
    }

    fn run_once(dir: &Path, px: [u8; 4], size: u32) -> CheckResult {
        run_with(
            dir,
            &solid(size, size, px),
            serde_json::json!({"id": "home", "type": "visual_baseline"}),
        )
    }

    /// White 8x8 with a black 2x2 block at (5, 5).
    fn with_block() -> RgbaImage {
        let mut img = solid(8, 8, [255, 255, 255, 255]);
        for y in 5..7 {
            for x in 5..7 {
                let i = (y * 8 + x) * 4;
                img.data[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        img
    }

    #[test]
    fn ignore_regions_leave_a_change_out() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        run_once(dir, [255, 255, 255, 255], 8);
        let strict = serde_json::json!({"id": "home", "type": "visual_baseline"});
        let changed = run_with(dir, &with_block(), strict);
        assert_eq!(changed.outcome, CheckOutcome::Failed);

        let ignoring = serde_json::json!({
            "id": "home", "type": "visual_baseline",
            "ignore": [{"x": 4, "y": 4, "width": 4, "height": 4}]
        });
        let r = run_with(dir, &with_block(), ignoring);
        assert_eq!(r.outcome, CheckOutcome::Passed);
        let note = r.note.unwrap();
        assert!(note.contains("0 of 48 compared pixels"), "{note}");
        assert!(note.contains("16 ignored pixels not counted"), "{note}");

        // A region next to the change does not hide it.
        let elsewhere = serde_json::json!({
            "id": "home", "type": "visual_baseline",
            "ignore": [{"x": 0, "y": 0, "width": 4, "height": 4}]
        });
        assert_eq!(
            run_with(dir, &with_block(), elsewhere).outcome,
            CheckOutcome::Failed
        );
    }

    #[test]
    fn ignoring_the_whole_image_is_not_a_pass() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        run_once(dir, [255, 255, 255, 255], 8);
        let all = serde_json::json!({
            "id": "home", "type": "visual_baseline",
            "ignore": [{"x": 0, "y": 0, "width": 100, "height": 100}]
        });
        let r = run_with(dir, &solid(8, 8, [0, 0, 0, 255]), all);
        assert_eq!(r.outcome, CheckOutcome::NotChecked);
        assert!(r.note.unwrap().contains("cover the whole 8x8 screenshot"));
    }

    #[test]
    fn an_invalid_ignore_region_is_not_checked() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        run_once(dir, [255, 255, 255, 255], 8);
        let bad = serde_json::json!({
            "id": "home", "type": "visual_baseline",
            "ignore": [{"x": 0, "y": 0, "width": 4}]
        });
        let r = run_with(dir, &solid(8, 8, [0, 0, 0, 255]), bad);
        assert_eq!(r.outcome, CheckOutcome::NotChecked);
        assert!(r.note.unwrap().contains("invalid assertion"));
    }

    #[test]
    fn visual_spec_reads_include_aa_and_defaults() {
        let specs = visual_assertions(&[
            serde_json::json!({"id": "a", "type": "visual_baseline", "include_aa": true, "threshold": 0.01}),
            serde_json::json!({"id": "b", "type": "visual_baseline", "target": {"test_id": "x"}}),
            serde_json::json!({"id": "c", "type": "visible"}),
        ]);
        assert_eq!(specs.len(), 2);
        let a = specs[0].1.as_ref().unwrap();
        assert!(a.include_aa);
        assert_eq!(a.threshold, Some(0.01));
        let b = specs[1].1.as_ref().unwrap();
        assert!(!b.include_aa && b.ignore.is_empty() && b.threshold.is_none());
    }

    #[test]
    fn baseline_flow() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let first = run_once(dir, [255, 255, 255, 255], 8);
        assert_eq!(first.outcome, CheckOutcome::NotChecked);
        assert!(
            first
                .note
                .unwrap()
                .starts_with("Baseline created at .aqk/baselines/scn/home.png")
        );
        assert!(dir.join(".aqk/baselines/scn/home.png").is_file());

        let same = run_once(dir, [255, 255, 255, 255], 8);
        assert_eq!(same.outcome, CheckOutcome::Passed);

        let changed = run_once(dir, [0, 0, 0, 255], 8);
        assert_eq!(changed.outcome, CheckOutcome::Failed);
        assert!(changed.note.unwrap().contains("64 of 64 compared pixels"));
        assert_eq!(changed.evidence.len(), 2);
        assert!(dir.join(&changed.evidence[1]).is_file());

        let resized = run_once(dir, [255, 255, 255, 255], 9);
        assert_eq!(resized.outcome, CheckOutcome::Failed);
        assert!(resized.note.unwrap().contains("9x9"));
    }

    #[test]
    fn accept_replaces_baseline() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        run_once(dir, [255, 255, 255, 255], 4);
        let check = setup(dir, [0, 0, 0, 255], 4);
        let mut run = RunRecord {
            warnings: Vec::new(),
            run_id: "run-1".into(),
            project: "p".into(),
            started_at: chrono::Utc::now(),
            finished_at: None,
            mode: crate::models::ExecutionMode::Automated,
            workflow: None,
            retest_of: None,
            skill: None,
            scenario: Some("scn".into()),
            platform: None,
            git_commit: None,
            tool_versions: Default::default(),
            checks: vec![check],
            findings: Vec::new(),
        };
        let lines = accept_baselines(dir, &run, None).unwrap();
        assert!(lines[0].starts_with("Replaced .aqk/baselines/scn/home.png"));
        assert_eq!(
            run_once(dir, [0, 0, 0, 255], 4).outcome,
            CheckOutcome::Passed
        );
        assert!(accept_baselines(dir, &run, Some("nope")).is_err());
        run.checks.clear();
        assert!(accept_baselines(dir, &run, None).is_err());
    }
}
