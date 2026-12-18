//! RL-003: frame-time benchmark, reported once after a warm-up and a fixed window.
//! RL-005: physics time per fixed step and per frame in the same window.
//! Compiled only with the `bench` feature (RL-004).

use crate::physics::{Chassis, PHYSICS_HZ};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy_rapier3d::prelude::{PhysicsSet, RayCastVehicleController};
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

pub fn add(app: &mut App) {
    app.init_resource::<PhysicsClock>()
        .add_systems(
            FixedUpdate,
            (
                physics_begin.before(PhysicsSet::SyncBackend),
                physics_end.after(PhysicsSet::Writeback),
            ),
        )
        .add_systems(Update, (log_vehicle, record_frames).chain());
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

/// Records `Time<Real>` deltas of frames that start after WARMUP and end before WARMUP + WINDOW,
/// counted from the first frame.
fn record_frames(
    time: Res<Time<Real>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut clock: ResMut<PhysicsClock>,
    rec: Local<Recorder>,
) {
    // The fixed steps of this frame ran before Update; their times belong to this frame.
    record(&time, adapter, &clock.steps_ms, rec);
    clock.steps_ms.clear();
}

/// RL-005 browser check: once per second, the chassis state and the fixed steps per frame.
fn log_vehicle(
    time: Res<Time<Real>>,
    clock: Res<PhysicsClock>,
    chassis: Single<(&Transform, &RayCastVehicleController), With<Chassis>>,
    mut last: Local<(Duration, usize, usize)>,
) {
    let (since, steps, max_steps) = &mut *last;
    *steps += clock.steps_ms.len();
    *max_steps = (*max_steps).max(clock.steps_ms.len());
    let now = time.elapsed();
    if now < *since + Duration::from_secs(1) {
        return;
    }
    let (t, vehicle) = *chassis;
    let contacts = vehicle
        .wheels
        .iter()
        .filter(|w| w.state.is_in_contact)
        .count();
    let yaw = t.rotation.to_euler(EulerRot::YXZ).0.to_degrees();
    info!(
        "redline vehicle: t={:.1}s speed={:.2}m/s x={:.2} y={:.3} z={:.2} yaw={:.1}deg contacts={} steps={} max_steps_per_frame={}",
        now.as_secs_f32(),
        vehicle.current_vehicle_speed,
        t.translation.x,
        t.translation.y,
        t.translation.z,
        yaw,
        contacts,
        steps,
        max_steps
    );
    *last = (now, 0, 0);
}

fn record(
    time: &Time<Real>,
    adapter: Option<Res<RenderAdapterInfo>>,
    steps: &[f32],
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
    fn summarize_handles_one_and_none() {
        assert_eq!(summarize(&mut []), None);
        let s = summarize(&mut [16.0]).unwrap();
        assert_eq!((s.p50_ms, s.p99_ms), (16.0, 16.0));
    }
}
