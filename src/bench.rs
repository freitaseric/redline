//! RL-003: frame-time benchmark, reported once after a warm-up and a fixed window.
//! RL-005: physics time per fixed step and per frame in the same window.
//! RL-010: once a second, the stats of the last second for the page's benchmark panel (web/bench.html).
//! Compiled only with the `bench` feature (RL-004). Performance only: the vehicle-state log that lived
//! here moved to the `telemetry` feature (RL-006 phase 2), which can change comparisons with the
//! frame times of RL-003, RL-004 and RL-005.

use crate::physics::PHYSICS_HZ;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy_rapier3d::prelude::PhysicsSet;
use std::time::Duration;

const WARMUP: Duration = Duration::from_secs(5);
const WINDOW: Duration = Duration::from_secs(30);
const PROGRESS: Duration = Duration::from_secs(1);
/// Frames kept per progress second (over 1000 FPS would be needed to fill it).
const PROGRESS_CAPACITY: usize = 1024;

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

pub fn add(app: &mut App) {
    app.init_resource::<PhysicsClock>()
        .add_systems(
            FixedUpdate,
            (
                physics_begin.before(PhysicsSet::SyncBackend),
                physics_end.after(PhysicsSet::Writeback),
            ),
        )
        .add_systems(Update, record_frames);
}

/// Wall-clock time of Rapier's three sets (sync, step, writeback) in the fixed steps of one frame.
#[derive(Resource)]
pub struct PhysicsClock {
    begin: Option<Instant>,
    /// Step durations of the current frame, handed to the recorder in `Update`.
    steps_ms: Vec<f32>,
}

impl Default for PhysicsClock {
    fn default() -> Self {
        Self {
            begin: None,
            // max_delta (250 ms) allows 16 steps per frame at 64 Hz.
            steps_ms: Vec::with_capacity(32),
        }
    }
}

fn physics_begin(mut clock: ResMut<PhysicsClock>) {
    clock.begin = Some(Instant::now());
}

fn physics_end(mut clock: ResMut<PhysicsClock>) {
    if let Some(begin) = clock.begin.take() {
        clock.steps_ms.push(begin.elapsed().as_secs_f32() * 1000.0);
    }
}

#[derive(Default)]
pub struct Recorder {
    start: Option<Duration>,
    frame_ms: Vec<f32>,
    /// Physics time of each recorded frame (sum of its steps; 0 for frames without a step).
    physics_frame_ms: Vec<f32>,
    physics_step_ms: Vec<f32>,
    done: bool,
}

/// Frame and physics times of the current second, for the live panel. Runs for the whole session,
/// independent of the measurement window.
pub struct Progress {
    last: Option<Duration>,
    frame_ms: Vec<f32>,
    physics_ms: Vec<f32>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            last: None,
            frame_ms: Vec::with_capacity(PROGRESS_CAPACITY),
            physics_ms: Vec::with_capacity(PROGRESS_CAPACITY),
        }
    }
}

impl Progress {
    /// Adds one frame; once PROGRESS has passed since the last report, returns the summaries of the
    /// frame times and of the physics time per frame, and starts a new second.
    pub fn push(
        &mut self,
        now: Duration,
        frame_ms: f32,
        physics_ms: f32,
    ) -> Option<(Summary, Summary)> {
        let last = *self.last.get_or_insert(now);
        // shortcut: frames past PROGRESS_CAPACITY in one second are dropped (no allocation), raise it if a display passes 1000 FPS.
        if self.frame_ms.len() < PROGRESS_CAPACITY {
            self.frame_ms.push(frame_ms);
            self.physics_ms.push(physics_ms);
        }
        if now - last < PROGRESS {
            return None;
        }
        self.last = Some(now);
        let summaries = summarize(&mut self.frame_ms).zip(summarize(&mut self.physics_ms));
        self.frame_ms.clear();
        self.physics_ms.clear();
        summaries
    }
}

/// One progress line for the page. `cost_ms` is the time the previous report took (summaries,
/// JSON and the page's panel update).
pub fn progress_json(
    t_s: u64,
    frames: &Summary,
    physics: &Summary,
    wasm_memory_bytes: usize,
    cost_ms: f32,
) -> String {
    format!(
        concat!(
            r#"{{"t_s":{},"frames":{},"avg_fps":{:.2},"p50_ms":{:.3},"p95_ms":{:.3},"p99_ms":{:.3},"max_ms":{:.3},"#,
            r#""physics_frame_p95_ms":{:.3},"physics_frame_max_ms":{:.3},"wasm_memory_bytes":{},"cost_ms":{:.3}}}"#
        ),
        t_s,
        frames.frames,
        frames.avg_fps,
        frames.p50_ms,
        frames.p95_ms,
        frames.p99_ms,
        frames.max_ms,
        physics.p95_ms,
        physics.max_ms,
        wasm_memory_bytes,
        cost_ms,
    )
}

/// Records `Time<Real>` deltas of frames that start after WARMUP and end before WARMUP + WINDOW,
/// counted from the first frame, and reports the progress of every second.
fn record_frames(
    time: Res<Time<Real>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut clock: ResMut<PhysicsClock>,
    mut rec: Local<Recorder>,
    mut progress: Local<Progress>,
    mut cost_ms: Local<f32>,
) {
    let begin = Instant::now();
    // The fixed steps of this frame ran before Update; their times belong to this frame.
    let physics_ms = clock.steps_ms.iter().sum();
    if let Some((frames, physics)) =
        progress.push(time.elapsed(), time.delta_secs() * 1000.0, physics_ms)
    {
        #[cfg(target_arch = "wasm32")]
        let memory = crate::web::linear_memory_bytes();
        #[cfg(not(target_arch = "wasm32"))]
        let memory = 0;
        let json = progress_json(
            time.elapsed().as_secs(),
            &frames,
            &physics,
            memory,
            *cost_ms,
        );
        #[cfg(target_arch = "wasm32")]
        crate::web::report_bench_progress(&json);
        #[cfg(not(target_arch = "wasm32"))]
        debug!("redline bench progress: {json}");
        *cost_ms = begin.elapsed().as_secs_f32() * 1000.0;
    }
    record(&time, adapter, &clock.steps_ms, &mut rec);
    clock.steps_ms.clear();
}

fn record(
    time: &Time<Real>,
    adapter: Option<Res<RenderAdapterInfo>>,
    steps: &[f32],
    rec: &mut Recorder,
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
            rec.physics_frame_ms.reserve(8192);
            // 30 s at 64 Hz plus catch-up steps.
            rec.physics_step_ms.reserve(4096);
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
        rec.physics_frame_ms.push(steps.iter().sum());
        rec.physics_step_ms.extend_from_slice(steps);
        return;
    }
    rec.done = true;
    let Some(s) = summarize(&mut rec.frame_ms) else {
        return;
    };
    let none = Summary {
        frames: 0,
        avg_fps: 0.0,
        p50_ms: 0.0,
        p95_ms: 0.0,
        p99_ms: 0.0,
        max_ms: 0.0,
    };
    let pf = summarize(&mut rec.physics_frame_ms).unwrap_or(none);
    let ps = summarize(&mut rec.physics_step_ms).unwrap_or(Summary { ..pf });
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
            r#""warmup_s":{},"window_s":{},"frames":{},"avg_fps":{:.2},"p50_ms":{:.3},"p95_ms":{:.3},"p99_ms":{:.3},"max_ms":{:.3},"#,
            r#""physics_hz":{},"physics_steps":{},"physics_step_p50_ms":{:.3},"physics_step_p95_ms":{:.3},"physics_step_max_ms":{:.3},"#,
            r#""physics_frame_p50_ms":{:.3},"physics_frame_p95_ms":{:.3},"physics_frame_p99_ms":{:.3},"physics_frame_max_ms":{:.3}}}"#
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
        PHYSICS_HZ,
        ps.frames,
        ps.p50_ms,
        ps.p95_ms,
        ps.max_ms,
        pf.p50_ms,
        pf.p95_ms,
        pf.p99_ms,
        pf.max_ms,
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
    fn progress_reports_each_second_without_allocating() {
        let mut progress = Progress::default();
        let mut reports = Vec::new();
        // 2.5 s at 62.5 FPS; every 4th frame ran one physics step of 0.5 ms.
        for i in 0..=156u64 {
            let now = Duration::from_millis(i * 16);
            let physics = if i % 4 == 0 { 0.5 } else { 0.0 };
            if let Some(r) = progress.push(now, 16.0, physics) {
                reports.push(r);
            }
        }
        assert_eq!(reports.len(), 2);
        let (frames, physics) = &reports[0];
        // First report at t = 1008 ms: frames 0..=63.
        assert_eq!((frames.frames, frames.p95_ms), (64, 16.0));
        assert!((frames.avg_fps - 62.5).abs() < 1e-3);
        assert_eq!((physics.p50_ms, physics.max_ms), (0.0, 0.5));
        assert_eq!(reports[1].0.frames, 63);
        assert_eq!(progress.frame_ms.capacity(), PROGRESS_CAPACITY);
        let json = progress_json(2, frames, physics, 65536, 0.1);
        assert!(json.starts_with(r#"{"t_s":2,"frames":64,"#));
        assert!(json.ends_with(r#""wasm_memory_bytes":65536,"cost_ms":0.100}"#));
    }

    #[test]
    fn progress_drops_frames_past_its_capacity() {
        let mut progress = Progress::default();
        for _ in 0..PROGRESS_CAPACITY + 10 {
            assert!(progress.push(Duration::ZERO, 0.5, 0.0).is_none());
        }
        let (frames, _) = progress.push(PROGRESS, 0.5, 0.0).unwrap();
        assert_eq!(frames.frames, PROGRESS_CAPACITY);
        assert_eq!(progress.frame_ms.capacity(), PROGRESS_CAPACITY);
    }

    #[test]
    fn summarize_handles_one_and_none() {
        assert_eq!(summarize(&mut []), None);
        let s = summarize(&mut [16.0]).unwrap();
        assert_eq!((s.p50_ms, s.p99_ms), (16.0, 16.0));
    }
}
