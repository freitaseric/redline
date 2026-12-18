//! RL-003: frame-time benchmark, reported once after a warm-up and a fixed window.
//! Compiled only with the `bench` feature (RL-004).

use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use std::time::Duration;

const WARMUP: Duration = Duration::from_secs(5);
const WINDOW: Duration = Duration::from_secs(30);

/// Backend chosen at compile time (bevy_render picks WebGPU when both features are on).
pub const BACKEND: &str = if cfg!(feature = "webgpu") {
    "webgpu"
} else {
    "webgl2"
};

#[derive(Debug, PartialEq)]
pub struct Summary {
    pub frames: usize,
    pub avg_fps: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
}

/// Nearest-rank percentiles; sorts `frame_ms` in place. `None` when empty.
pub fn summarize(frame_ms: &mut [f32]) -> Option<Summary> {
    if frame_ms.is_empty() {
        return None;
    }
    frame_ms.sort_by(f32::total_cmp);
    let n = frame_ms.len();
    let rank = |p: f32| frame_ms[((p * n as f32).ceil() as usize).clamp(1, n) - 1];
    let total: f32 = frame_ms.iter().sum();
    Some(Summary {
        frames: n,
        avg_fps: n as f32 * 1000.0 / total,
        p50_ms: rank(0.50),
        p95_ms: rank(0.95),
        p99_ms: rank(0.99),
        max_ms: frame_ms[n - 1],
    })
}

#[derive(Default)]
pub struct Recorder {
    start: Option<Duration>,
    frame_ms: Vec<f32>,
    done: bool,
}

/// Records `Time<Real>` deltas of frames that start after WARMUP and end before WARMUP + WINDOW,
/// counted from the first frame.
pub fn record_frames(
    time: Res<Time<Real>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut rec: Local<Recorder>,
) {
    if rec.done {
        return;
    }
    let now = time.elapsed();
    let start = match rec.start {
        Some(start) => start,
        None => {
            // Room for 30 s at 240 Hz, so the hot path never allocates.
            rec.frame_ms.reserve(8192);
            rec.start = Some(now);
            now
        }
    };
    let since = now - start;
    // Frames that started before the window (a boot stall) stay out of it.
    if since.saturating_sub(time.delta()) < WARMUP {
        return;
    }
    if since < WARMUP + WINDOW {
        rec.frame_ms.push(time.delta_secs() * 1000.0);
        return;
    }
    rec.done = true;
    let Some(s) = summarize(&mut rec.frame_ms) else {
        return;
    };
    // `{:?}` escapes quotes and backslashes; enough for JSON with ASCII adapter strings.
    let (name, driver, driver_info, device, api) = adapter.map_or_else(Default::default, |a| {
        (
            a.name.clone(),
            a.driver.clone(),
            a.driver_info.clone(),
            format!("{:?}", a.device_type),
            format!("{:?}", a.backend),
        )
    });
    let json = format!(
        concat!(
            r#"{{"backend":"{}","api":{:?},"adapter":{:?},"driver":{:?},"driver_info":{:?},"device_type":{:?},"#,
            r#""warmup_s":{},"window_s":{},"frames":{},"avg_fps":{:.2},"p50_ms":{:.3},"p95_ms":{:.3},"p99_ms":{:.3},"max_ms":{:.3}}}"#
        ),
        BACKEND,
        api,
        name,
        driver,
        driver_info,
        device,
        WARMUP.as_secs(),
        WINDOW.as_secs(),
        s.frames,
        s.avg_fps,
        s.p50_ms,
        s.p95_ms,
        s.p99_ms,
        s.max_ms,
    );
    info!("redline bench: {json}");
    #[cfg(target_arch = "wasm32")]
    crate::web::report_bench(&json);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_uses_nearest_rank() {
        let mut ms: Vec<f32> = (1..=100).rev().map(|v| v as f32).collect();
        let s = summarize(&mut ms).unwrap();
        assert_eq!(s.frames, 100);
        assert_eq!(
            (s.p50_ms, s.p95_ms, s.p99_ms, s.max_ms),
            (50.0, 95.0, 99.0, 100.0)
        );
        assert!((s.avg_fps - 100.0 * 1000.0 / 5050.0).abs() < 1e-3);
    }

    #[test]
    fn summarize_handles_one_and_none() {
        assert_eq!(summarize(&mut []), None);
        let s = summarize(&mut [16.0]).unwrap();
        assert_eq!((s.p50_ms, s.p99_ms), (16.0, 16.0));
    }
}
