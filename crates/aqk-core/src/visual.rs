//! `visual_baseline` assertions: the Playwright adapter only captures a screenshot, AQK compares
//! it with `.aqk/baselines/<scenario id>/<assertion id>.png` here.
//!
//! The comparison sits behind [`diff`], whose shape mirrors the planned `pixel-diff` crate
//! (pixelmatch-style YIQ diff with anti-aliasing detection, SSIM, ignore masks). That crate will
//! replace [`RgbaImage`]/[`diff`]/[`DiffOptions`] below; this simple version has no anti-aliasing
//! detection and no ignore regions.

use crate::models::{CheckOutcome, CheckResult, RunRecord};
use crate::project::AQK_DIR;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Default share of changed pixels that still passes (0.1 %).
pub const DEFAULT_THRESHOLD: f64 = 0.001;
/// Default per-pixel YIQ colour threshold (pixelmatch's default).
pub const DEFAULT_PIXEL_THRESHOLD: f64 = 0.1;
/// Decoded images may not exceed this many pixels (guards against decompression bombs).
const MAX_PIXELS: u64 = 64 * 1024 * 1024;
/// pixelmatch's maximum possible YIQ delta.
const MAX_YIQ_DELTA: f64 = 35215.0;

// ---- pixel comparison (to be replaced by the `pixel-diff` crate) ---------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes, RGBA8, row-major, straight (non-premultiplied) alpha.
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub struct RgbaView<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

impl RgbaImage {
    pub fn view(&self) -> RgbaView<'_> {
        RgbaView {
            width: self.width,
            height: self.height,
            data: &self.data,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiffOptions {
    /// Per-pixel YIQ colour threshold, 0.0 (strict) to 1.0.
    pub threshold: f64,
    pub emit_diff_image: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            threshold: DEFAULT_PIXEL_THRESHOLD,
            emit_diff_image: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiffResult {
    pub diff_pixels: u64,
    pub total_pixels: u64,
    pub diff_ratio: f64,
    pub diff_image: Option<RgbaImage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PixelError {
    DimensionMismatch { a: (u32, u32), b: (u32, u32) },
    BadBuffer,
}

impl std::fmt::Display for PixelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DimensionMismatch { a, b } => {
                write!(f, "image sizes differ: {}x{} vs {}x{}", a.0, a.1, b.0, b.1)
            }
            Self::BadBuffer => write!(f, "pixel buffer does not match the image size"),
        }
    }
}

impl std::error::Error for PixelError {}

fn blend(c: u8, a: f64) -> f64 {
    255.0 + (f64::from(c) - 255.0) * a
}

fn yiq_delta(p: &[u8], q: &[u8]) -> f64 {
    let (a1, a2) = (f64::from(p[3]) / 255.0, f64::from(q[3]) / 255.0);
    let (r1, g1, b1) = (blend(p[0], a1), blend(p[1], a1), blend(p[2], a1));
    let (r2, g2, b2) = (blend(q[0], a2), blend(q[1], a2), blend(q[2], a2));
    let (dr, dg, db) = (r1 - r2, g1 - g2, b1 - b2);
    let y = dr * 0.298_95 + dg * 0.586_70 + db * 0.114_35;
    let i = dr * 0.595_91 - dg * 0.274_53 - db * 0.321_38;
    let q = dr * 0.211_47 - dg * 0.522_61 + db * 0.311_14;
    0.5053 * y * y + 0.299 * i * i + 0.1957 * q * q
}

/// Counts pixels whose YIQ delta exceeds `35215 * threshold^2`.
pub fn diff(a: RgbaView, b: RgbaView, opts: &DiffOptions) -> Result<DiffResult, PixelError> {
    if (a.width, a.height) != (b.width, b.height) {
        return Err(PixelError::DimensionMismatch {
            a: (a.width, a.height),
            b: (b.width, b.height),
        });
    }
    let total = u64::from(a.width) * u64::from(a.height);
    let len = usize::try_from(total * 4).map_err(|_| PixelError::BadBuffer)?;
    if a.data.len() != len || b.data.len() != len {
        return Err(PixelError::BadBuffer);
    }
    let max_delta = MAX_YIQ_DELTA * opts.threshold * opts.threshold;
    let mut out = opts.emit_diff_image.then(|| Vec::with_capacity(len));
    let mut diff_pixels = 0u64;
    for (p, q) in a
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.data.as_chunks::<4>().0)
    {
        let changed = p != q && yiq_delta(p, q) > max_delta;
        if changed {
            diff_pixels += 1;
        }
        if let Some(out) = out.as_mut() {
            if changed {
                out.extend_from_slice(&[255, 0, 0, 255]);
            } else {
                // Dimmed original: blend over white, then fade towards white.
                let al = f64::from(p[3]) / 255.0;
                for &c in &p[..3] {
                    let v = blend(c, al);
                    out.push((255.0 + (v - 255.0) * 0.1).round() as u8);
                }
                out.push(255);
            }
        }
    }
    Ok(DiffResult {
        diff_pixels,
        total_pixels: total,
        diff_ratio: if total == 0 {
            0.0
        } else {
            diff_pixels as f64 / total as f64
        },
        diff_image: out.map(|data| RgbaImage {
            width: a.width,
            height: a.height,
            data,
        }),
    })
}

// ---- PNG I/O -------------------------------------------------------------------------------

pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits {
            bytes: (MAX_PIXELS * 4) as usize,
        },
    );
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        bail!("image {w}x{h} is too large to compare");
    }
    let mut buf = vec![0; reader.output_buffer_size().context("image too large")?];
    let frame = reader.next_frame(&mut buf)?;
    buf.truncate(frame.buffer_size());
    let data = match frame.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => bail!("indexed PNG was not expanded"),
    };
    Ok(RgbaImage {
        width: frame.width,
        height: frame.height,
        data,
    })
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&img.data)?;
    Ok(out)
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

fn visual_assertions(assertions: &[serde_json::Value]) -> Vec<(String, Option<f64>)> {
    assertions
        .iter()
        .filter(|a| a.get("type").and_then(|t| t.as_str()) == Some("visual_baseline"))
        .filter_map(|a| {
            let id = a.get("id")?.as_str()?.to_string();
            Some((id, a.get("threshold").and_then(|t| t.as_f64())))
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
    for (id, threshold) in visual_assertions(assertions) {
        let Some(check) = checks.iter_mut().find(|c| c.id == format!("assert-{id}")) else {
            continue;
        };
        let Some(shot) = screenshot_evidence(check, &id) else {
            continue;
        };
        if let Err(e) = compare_one(project_root, scenario_id, &id, &shot, threshold, check) {
            check.outcome = CheckOutcome::NotChecked;
            check.note = Some(format!("Visual comparison could not run: {e:#}"));
        }
    }
}

fn compare_one(
    project_root: &Path,
    scenario_id: &str,
    id: &str,
    shot: &str,
    threshold: Option<f64>,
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
    let limit = threshold.unwrap_or(DEFAULT_THRESHOLD);
    let opts = DiffOptions {
        emit_diff_image: true,
        ..DiffOptions::default()
    };
    match diff(expected.view(), actual.view(), &opts) {
        Err(PixelError::DimensionMismatch { a, b }) => {
            check.outcome = CheckOutcome::Failed;
            check.note = Some(format!(
                "Screenshot is {}x{}, baseline {base_rel} is {}x{}.",
                b.0, b.1, a.0, a.1
            ));
        }
        Err(e) => return Err(e.into()),
        Ok(r) if r.diff_ratio <= limit => {
            check.outcome = CheckOutcome::Passed;
            check.note = Some(format!(
                "Matches baseline {base_rel}: {} of {} pixels differ ({:.4} %, limit {:.4} %).",
                r.diff_pixels,
                r.total_pixels,
                r.diff_ratio * 100.0,
                limit * 100.0
            ));
        }
        Ok(r) => {
            check.outcome = CheckOutcome::Failed;
            check.note = Some(format!(
                "Differs from baseline {base_rel}: {} of {} pixels changed ({:.4} %, limit {:.4} %). If the change is intended: `aqk baseline accept <run-id>`.",
                r.diff_pixels,
                r.total_pixels,
                r.diff_ratio * 100.0,
                limit * 100.0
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

    fn d(a: &RgbaImage, b: &RgbaImage) -> Result<DiffResult, PixelError> {
        diff(a.view(), b.view(), &DiffOptions::default())
    }

    #[test]
    fn identical_images_have_no_diff() {
        let a = solid(4, 4, [10, 20, 30, 255]);
        assert_eq!(d(&a, &a).unwrap().diff_pixels, 0);
    }

    #[test]
    fn black_vs_white_is_everything() {
        let r = d(
            &solid(3, 3, [0, 0, 0, 255]),
            &solid(3, 3, [255, 255, 255, 255]),
        )
        .unwrap();
        assert_eq!((r.diff_pixels, r.total_pixels), (9, 9));
        assert!((r.diff_ratio - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn one_changed_pixel_counts_once() {
        let a = solid(4, 4, [255, 255, 255, 255]);
        let mut b = a.clone();
        b.data[..4].copy_from_slice(&[0, 0, 0, 255]);
        assert_eq!(d(&a, &b).unwrap().diff_pixels, 1);
    }

    #[test]
    fn transparent_pixels_ignore_rgb() {
        let a = solid(2, 2, [255, 0, 0, 0]);
        let b = solid(2, 2, [0, 0, 255, 0]);
        assert_eq!(d(&a, &b).unwrap().diff_pixels, 0);
    }

    #[test]
    fn dimension_mismatch_is_an_error() {
        let e = d(&solid(2, 2, [0; 4]), &solid(3, 2, [0; 4])).unwrap_err();
        assert_eq!(
            e,
            PixelError::DimensionMismatch {
                a: (2, 2),
                b: (3, 2)
            }
        );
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

    fn run_once(dir: &Path, px: [u8; 4], size: u32) -> CheckResult {
        let mut checks = vec![setup(dir, px, size)];
        let a = vec![serde_json::json!({"id": "home", "type": "visual_baseline"})];
        apply_baselines(dir, "scn", &a, &mut checks);
        checks.remove(0)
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
        assert!(changed.note.unwrap().contains("64 of 64 pixels"));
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
