//! FFmpeg post-processing of the tutorial video, driven by the interaction trace: idle
//! speed-up, click highlight, zoom and a soft subtitle track. Everything here is pure (trace in,
//! filter graph / arguments / retimed captions out) so it can be tested without FFmpeg.
//!
//! Overlays only use geometry (recorded click positions); no caption, typed value or other text
//! is ever drawn into the picture.

use crate::models::{InteractionTrace, TraceEvent, VideoEffects, Viewport};

/// Idle segments keep this much of their edges at normal speed, so cuts do not feel abrupt.
const IDLE_PAD_MS: f64 = 250.0;
/// `wait` and `navigate` steps (network waits) keep only this much at normal speed.
const WAIT_KEEP_MS: f64 = 500.0;
const ZOOM_WINDOW_MS: f64 = 1500.0;
const RIPPLE_STAGE_MS: f64 = 200.0;
const RIPPLE_SIZES: [i64; 3] = [28, 52, 76];

/// A stretch of the source video played at a constant speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub start_ms: f64,
    pub end_ms: f64,
    pub speed: f64,
}

fn is_click(action: &str) -> bool {
    matches!(action, "click" | "double_click" | "right_click")
}

fn is_network_wait(action: &str) -> bool {
    matches!(action, "wait" | "navigate")
}

/// Splits the recording into action segments (1x) and idle segments (sped up).
pub fn plan_segments(trace: &InteractionTrace, effects: &VideoEffects) -> Vec<Segment> {
    let total = trace
        .duration_ms
        .or_else(|| trace.events.last().map(|e| e.timestamp_ms + e.duration_ms))
        .unwrap_or(0) as f64;
    let whole = vec![Segment {
        start_ms: 0.0,
        end_ms: total,
        speed: 1.0,
    }];
    if effects.idle_speedup <= 1.0 || total <= 0.0 {
        return whole;
    }
    let threshold = effects.idle_threshold_ms as f64;

    let mut windows: Vec<(f64, f64)> = trace
        .events
        .iter()
        .map(|e| {
            let start = e.timestamp_ms as f64;
            let mut dur = e.duration_ms as f64;
            if is_network_wait(&e.action) && dur > threshold {
                dur = WAIT_KEEP_MS;
            }
            (start, (start + dur).min(total))
        })
        .filter(|(s, e)| e > s)
        .collect();
    windows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in windows {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }

    let mut out: Vec<Segment> = Vec::new();
    let mut cursor = 0.0;
    for (s, e) in merged {
        push_gap(&mut out, cursor, s, threshold, effects.idle_speedup);
        push_segment(&mut out, s, e, 1.0);
        cursor = e;
    }
    push_gap(&mut out, cursor, total, threshold, effects.idle_speedup);
    if out.is_empty() { whole } else { out }
}

fn push_segment(out: &mut Vec<Segment>, start: f64, end: f64, speed: f64) {
    if end - start <= 0.5 {
        return;
    }
    match out.last_mut() {
        Some(last) if last.speed == speed && (last.end_ms - start).abs() < 0.5 => {
            last.end_ms = end;
        }
        _ => out.push(Segment {
            start_ms: start,
            end_ms: end,
            speed,
        }),
    }
}

fn push_gap(out: &mut Vec<Segment>, from: f64, to: f64, threshold: f64, speed: f64) {
    if to - from > threshold {
        push_segment(out, from, from + IDLE_PAD_MS, 1.0);
        push_segment(out, from + IDLE_PAD_MS, to - IDLE_PAD_MS, speed);
        push_segment(out, to - IDLE_PAD_MS, to, 1.0);
    } else {
        push_segment(out, from, to, 1.0);
    }
}

/// True when the plan is a single 1x segment (nothing to cut).
pub fn is_identity(segments: &[Segment]) -> bool {
    segments.len() <= 1 && segments.iter().all(|s| s.speed == 1.0)
}

/// Maps a time of the source video to the time in the sped-up video.
pub fn map_time(segments: &[Segment], t_ms: f64) -> f64 {
    let mut acc = 0.0;
    for seg in segments {
        if t_ms <= seg.end_ms {
            return acc + (t_ms - seg.start_ms).max(0.0) / seg.speed;
        }
        acc += (seg.end_ms - seg.start_ms) / seg.speed;
    }
    acc
}

/// The trace with all timestamps mapped onto the sped-up video, for captions that stay in sync.
pub fn retime_trace(trace: &InteractionTrace, segments: &[Segment]) -> InteractionTrace {
    let mut out = trace.clone();
    for ev in &mut out.events {
        let start = map_time(segments, ev.timestamp_ms as f64);
        let end = map_time(segments, (ev.timestamp_ms + ev.duration_ms) as f64);
        ev.timestamp_ms = start.round() as u64;
        ev.duration_ms = (end - start).round().max(1.0) as u64;
    }
    out.duration_ms = trace
        .duration_ms
        .map(|d| map_time(segments, d as f64).round() as u64);
    out
}

/// Subtitle codec for a container: `mov_text` for MP4, `webvtt` for WebM.
pub fn subtitle_codec(container: &str) -> &'static str {
    match container {
        "webm" => "webvtt",
        _ => "mov_text",
    }
}

fn secs(ms: f64) -> String {
    format!("{:.3}", ms / 1000.0)
}

fn even(v: f64) -> i64 {
    (v.round() as i64) & !1
}

/// Centre of the recorded element box of a click step.
fn click_point(ev: &TraceEvent) -> Option<(i64, i64)> {
    if !is_click(&ev.action) {
        return None;
    }
    ev.bbox.map(|b| (b.x + b.width / 2, b.y + b.height / 2))
}

fn highlight_filters(trace: &InteractionTrace, segments: &[Segment]) -> Vec<String> {
    let mut parts = Vec::new();
    for ev in &trace.events {
        let Some((cx, cy)) = click_point(ev) else {
            continue;
        };
        let t0 = map_time(segments, ev.timestamp_ms as f64);
        for (i, size) in RIPPLE_SIZES.iter().enumerate() {
            let a = t0 + i as f64 * RIPPLE_STAGE_MS;
            let b = a + RIPPLE_STAGE_MS;
            let x = (cx - size / 2).max(0);
            let y = (cy - size / 2).max(0);
            parts.push(format!(
                "drawbox=x={x}:y={y}:w={size}:h={size}:color=orange@0.9:t=4:enable='between(t,{},{})'",
                secs(a),
                secs(b)
            ));
        }
    }
    parts
}

/// Builds the `-filter_complex` graph (input `[0:v]`, output `[vout]`); `None` when the effects
/// change nothing (no idle segments, no clicks to mark or zoom to).
pub fn build_filter_graph(
    trace: &InteractionTrace,
    segments: &[Segment],
    effects: &VideoEffects,
    viewport: Option<Viewport>,
) -> Option<String> {
    let mut stages: Vec<String> = Vec::new();
    let mut label = "0:v".to_string();

    if !is_identity(segments) {
        let mut inputs = String::new();
        for (i, seg) in segments.iter().enumerate() {
            stages.push(format!(
                "[0:v]trim=start={}:end={},setpts=(PTS-STARTPTS)/{}[s{i}]",
                secs(seg.start_ms),
                secs(seg.end_ms),
                seg.speed
            ));
            inputs.push_str(&format!("[s{i}]"));
        }
        stages.push(format!("{inputs}concat=n={}:v=1:a=0[c0]", segments.len()));
        label = "c0".to_string();
    }

    if effects.click_highlight {
        let parts = highlight_filters(trace, segments);
        if !parts.is_empty() {
            stages.push(format!("[{label}]{}[hl]", parts.join(",")));
            label = "hl".to_string();
        }
    }

    if effects.zoom
        && let Some(vp) = viewport
    {
        let z = effects.zoom_factor.clamp(1.2, 4.0);
        let (w, h) = (vp.width as f64, vp.height as f64);
        let (cw, ch) = (even(w / z), even(h / z));
        let mut last_end = 0.0;
        let mut n = 0;
        for ev in &trace.events {
            let Some((cx, cy)) = click_point(ev) else {
                continue;
            };
            let a = map_time(segments, ev.timestamp_ms as f64);
            if a < last_end {
                continue;
            }
            let b = a + ZOOM_WINDOW_MS;
            last_end = b;
            let x = (cx - cw / 2).clamp(0, vp.width as i64 - cw);
            let y = (cy - ch / 2).clamp(0, vp.height as i64 - ch);
            stages.push(format!(
                "[{label}]split=2[za{n}][zb{n}];[zb{n}]crop={cw}:{ch}:{x}:{y},scale={}:{}[zc{n}];[za{n}][zc{n}]overlay=enable='between(t,{},{})'[z{n}]",
                vp.width,
                vp.height,
                secs(a),
                secs(b)
            ));
            label = format!("z{n}");
            n += 1;
        }
    }

    if stages.is_empty() {
        return None;
    }
    stages.push(format!("[{label}]format=yuv420p[vout]"));
    Some(stages.join(";"))
}

/// FFmpeg arguments for the tutorial render. `subtitles` is a caption file to mux as a soft
/// track; `container` decides its codec.
pub fn build_render_args(
    raw: &str,
    subtitles: Option<&str>,
    output: &str,
    graph: Option<&str>,
    container: &str,
) -> Vec<String> {
    let mut args: Vec<String> = vec!["-y".into(), "-i".into(), raw.into()];
    if let Some(sub) = subtitles {
        args.extend(["-i".into(), sub.into()]);
    }
    match graph {
        Some(g) => args.extend([
            "-filter_complex".into(),
            g.into(),
            "-map".into(),
            "[vout]".into(),
        ]),
        None => args.extend([
            "-map".into(),
            "0:v".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ]),
    }
    if subtitles.is_some() {
        args.extend([
            "-map".into(),
            "1:0".into(),
            "-c:s".into(),
            subtitle_codec(container).into(),
            "-metadata:s:s:0".into(),
            "language=eng".into(),
        ]);
    }
    args.extend(["-c:v".into(), "libx264".into()]);
    if container == "mp4" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    args.push(output.into());
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::BoundingBox;
    use chrono::Utc;

    fn ev(step: usize, action: &str, ts: u64, dur: u64, bbox: Option<BoundingBox>) -> TraceEvent {
        TraceEvent {
            step,
            timestamp_ms: ts,
            duration_ms: dur,
            action: action.into(),
            target: None,
            caption: Some(format!("Step {step}")),
            screenshot: None,
            bbox,
            state: "passed".into(),
        }
    }

    fn bb(x: i64, y: i64, w: i64, h: i64) -> Option<BoundingBox> {
        Some(BoundingBox {
            x,
            y,
            width: w,
            height: h,
        })
    }

    fn trace(events: Vec<TraceEvent>, total: u64) -> InteractionTrace {
        InteractionTrace {
            scenario_id: "s".into(),
            run_id: "r".into(),
            started_at: Utc::now(),
            video: None,
            viewport: Some(Viewport {
                width: 1280,
                height: 720,
            }),
            duration_ms: Some(total),
            events,
        }
    }

    fn sample() -> InteractionTrace {
        trace(
            vec![
                ev(1, "click", 1000, 700, bb(100, 100, 200, 40)),
                ev(2, "fill", 6000, 700, bb(100, 200, 300, 40)),
            ],
            7000,
        )
    }

    #[test]
    fn off_when_factor_is_one() {
        let e = VideoEffects {
            idle_speedup: 1.0,
            ..Default::default()
        };
        assert!(is_identity(&plan_segments(&sample(), &e)));
    }

    #[test]
    fn idle_gap_is_sped_up_and_actions_stay_1x() {
        let segs = plan_segments(&sample(), &VideoEffects::default());
        let fast: Vec<_> = segs.iter().filter(|s| s.speed > 1.0).collect();
        assert_eq!(fast.len(), 1);
        assert_eq!(fast[0].start_ms, 1950.0);
        assert_eq!(fast[0].end_ms, 5750.0);
        for w in segs.windows(2) {
            assert_eq!(w[0].end_ms, w[1].start_ms);
        }
        assert_eq!(segs.first().unwrap().start_ms, 0.0);
        assert_eq!(segs.last().unwrap().end_ms, 7000.0);
    }

    #[test]
    fn long_navigation_counts_as_network_wait() {
        let t = trace(vec![ev(1, "navigate", 0, 6000, None)], 6000);
        let segs = plan_segments(&t, &VideoEffects::default());
        assert!(segs.iter().any(|s| s.speed > 1.0));
        assert_eq!(segs[0].end_ms, 750.0);
    }

    #[test]
    fn time_mapping_shifts_later_captions() {
        let t = sample();
        let segs = plan_segments(&t, &VideoEffects::default());
        assert_eq!(map_time(&segs, 1000.0), 1000.0);
        // 3800 ms of idle at 4x take 950 ms: step 2 moves from 6000 to 3150
        assert_eq!(map_time(&segs, 6000.0), 3150.0);
        let r = retime_trace(&t, &segs);
        assert_eq!(r.events[0].timestamp_ms, 1000);
        assert_eq!(r.events[1].timestamp_ms, 3150);
        assert_eq!(r.events[1].duration_ms, 700);
        assert_eq!(r.duration_ms, Some(4150));
        let srt = crate::video::render_srt(&r);
        assert!(srt.contains("00:00:03,150 --> 00:00:03,850"));
    }

    #[test]
    fn graph_has_trim_concat_and_click_marker_for_clicks_only() {
        let t = sample();
        let segs = plan_segments(&t, &VideoEffects::default());
        let g = build_filter_graph(&t, &segs, &VideoEffects::default(), t.viewport).unwrap();
        assert!(g.contains("trim=start=1.950:end=5.750,setpts=(PTS-STARTPTS)/4"));
        assert!(g.contains("concat=n=3:v=1:a=0[c0]"));
        // click centre (200,120), first ripple stage 28px -> x=186,y=106 at t=1.000
        assert!(g.contains("drawbox=x=186:y=106:w=28:h=28"));
        assert!(g.contains("enable='between(t,1.000,1.200)'"));
        // the fill step (centre y=220) is not marked
        assert!(!g.contains("y=206"));
        assert!(g.ends_with("[hl]format=yuv420p[vout]"));
        assert!(!g.contains("crop="));
    }

    #[test]
    fn zoom_crops_around_click_and_clamps() {
        let t = trace(vec![ev(1, "click", 1000, 700, bb(0, 0, 20, 20))], 2000);
        let e = VideoEffects {
            idle_speedup: 1.0,
            click_highlight: false,
            zoom: true,
            ..Default::default()
        };
        let segs = plan_segments(&t, &e);
        let g = build_filter_graph(&t, &segs, &e, t.viewport).unwrap();
        assert!(g.contains("crop=800:450:0:0,scale=1280:720"));
        assert!(g.contains("overlay=enable='between(t,1.000,2.500)'"));
        assert!(!g.contains("trim="));
    }

    #[test]
    fn nothing_to_do_yields_no_graph() {
        let e = VideoEffects {
            idle_speedup: 1.0,
            click_highlight: false,
            ..Default::default()
        };
        let t = sample();
        assert!(build_filter_graph(&t, &plan_segments(&t, &e), &e, t.viewport).is_none());
    }

    #[test]
    fn overlays_never_contain_captions() {
        let t = sample();
        let segs = plan_segments(&t, &VideoEffects::default());
        let e = VideoEffects {
            zoom: true,
            ..Default::default()
        };
        let g = build_filter_graph(&t, &segs, &e, t.viewport).unwrap();
        assert!(!g.contains("Step 1") && !g.contains("drawtext"));
    }

    #[test]
    fn soft_subtitle_codec_per_container() {
        assert_eq!(subtitle_codec("mp4"), "mov_text");
        assert_eq!(subtitle_codec("webm"), "webvtt");
        let a = build_render_args("in.webm", Some("c.srt"), "out.mp4", Some("g"), "mp4");
        assert!(a.windows(2).any(|w| w == ["-c:s", "mov_text"]));
        assert!(a.windows(2).any(|w| w == ["-map", "[vout]"]));
        assert!(a.contains(&"+faststart".to_string()));
        let plain = build_render_args("in.webm", None, "out.mp4", None, "mp4");
        assert!(!plain.contains(&"-c:s".to_string()));
    }

    /// Runs the real filter graph on a synthetic video; skipped when FFmpeg is not installed.
    #[test]
    fn graph_renders_with_ffmpeg() {
        if !crate::video::command_exists("ffmpeg") {
            return;
        }
        let dir = std::env::temp_dir().join(format!("aqk-fx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("raw.mp4");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("testsrc=size=1280x720:rate=25:duration=7")
            .args(["-pix_fmt", "yuv420p"])
            .arg(&raw)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let t = sample();
        let e = VideoEffects {
            zoom: true,
            ..Default::default()
        };
        let segs = plan_segments(&t, &e);
        let srt = dir.join("c.srt");
        std::fs::write(&srt, crate::video::render_srt(&retime_trace(&t, &segs))).unwrap();
        let out = dir.join("out.mp4");
        let graph = build_filter_graph(&t, &segs, &e, t.viewport).unwrap();
        let args = build_render_args(
            raw.to_str().unwrap(),
            srt.to_str(),
            out.to_str().unwrap(),
            Some(&graph),
            "mp4",
        );
        let res = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(&args)
            .output()
            .unwrap();
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
        let probe = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
            ])
            .arg(&out)
            .output();
        if let Ok(p) = probe {
            let text = String::from_utf8_lossy(&p.stdout).to_string();
            assert!(text.contains("mov_text"), "{text}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
