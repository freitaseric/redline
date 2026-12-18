//! Headless simulation harness shared by the tests: no window or renderer, time advanced by a
//! fixed duration per update, driver input from a closure that sees the previous tick's sample.

use crate::camera::{ChaseCamera, follow_chassis};
use crate::input::VehicleInput;
use crate::physics::{Chassis, PHYSICS_HZ, add_simulation};
use crate::vehicle::{DriveState, Gear, VehicleParams, apply_input};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_rapier3d::prelude::*;
use std::time::Duration;

pub const HZ: u32 = PHYSICS_HZ as u32;
pub const DT: f32 = 1.0 / PHYSICS_HZ as f32;
pub const FRAME_60: Duration = Duration::from_nanos(16_666_667);
/// Settled chassis center height with the prototype parameters (measured in the rest test).
pub const REST_Y: f32 = 0.856;

/// Chassis state after a fixed tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub tick: u32,
    pub pos: Vec3,
    pub rot: Quat,
    pub linvel: Vec3,
    pub angvel: Vec3,
    /// Signed speed along the chassis forward axis (+ forward).
    pub v_long: f32,
    /// Speed along the chassis right axis (+Z).
    pub v_lat: f32,
    /// Horizontal speed.
    pub v_h: f32,
    /// Angular velocity around the chassis up axis (+ turns left).
    pub yaw_rate: f32,
    pub gear: Gear,
    pub motor: f32,
    pub steer: f32,
    /// Body roll: asin of the up axis along the horizontal right axis (+ leans right).
    pub roll: f32,
    /// Body pitch: asin of the up axis along the forward axis (+ nose down).
    pub pitch: f32,
    pub camera: Vec3,
    pub contacts: usize,
    pub contact: [bool; 4],
    pub susp_force: [f32; 4],
    pub susp_len: [f32; 4],
    pub fwd_impulse: [f32; 4],
    pub side_impulse: [f32; 4],
    pub engine: [f32; 4],
    pub brake: [f32; 4],
    pub friction_slip: [f32; 4],
}

impl Sample {
    /// Per-wheel tire load use: combined impulse over the friction limit (1.0 = saturated).
    pub fn saturation(&self, wheel: usize) -> f32 {
        let limit = self.susp_force[wheel] * DT * self.friction_slip[wheel];
        if limit <= 1e-6 {
            return 0.0;
        }
        let x = 0.5 * self.fwd_impulse[wheel];
        (x * x + self.side_impulse[wheel].powi(2)).sqrt() / limit
    }

    /// Lateral (right minus left) and longitudinal (front minus rear) share of the suspension load.
    pub fn load_transfer(&self) -> (f32, f32) {
        let f = self.susp_force;
        let total: f32 = f.iter().sum::<f32>().max(1.0);
        (
            (f[1] + f[3] - f[0] - f[2]) / total,
            (f[0] + f[1] - f[2] - f[3]) / total,
        )
    }

    pub fn lateral_accel(&self) -> f32 {
        self.v_h * self.yaw_rate
    }

    pub fn slip_angle(&self) -> f32 {
        self.v_lat.atan2(self.v_long.abs().max(0.1))
    }
}

/// Where to put the chassis on the first fixed tick.
#[derive(Clone, Copy, Debug)]
pub struct Init {
    pub pos: Vec3,
    pub yaw: f32,
    /// Initial speed along the heading.
    pub speed: f32,
}

#[derive(Clone)]
pub struct Sim {
    pub params: VehicleParams,
    pub frame: Duration,
    pub init: Option<Init>,
}

impl Sim {
    pub fn new() -> Self {
        Self {
            params: VehicleParams::prototype(),
            frame: FRAME_60,
            init: None,
        }
    }
    pub fn at(mut self, pos: Vec3, yaw: f32, speed: f32) -> Self {
        self.init = Some(Init { pos, yaw, speed });
        self
    }
    pub fn at_speed(self, speed: f32) -> Self {
        self.at(Vec3::new(0.0, REST_Y, 0.0), 0.0, speed)
    }
    pub fn frame(mut self, frame: Duration) -> Self {
        self.frame = frame;
        self
    }
    pub fn params(mut self, f: impl FnOnce(&mut VehicleParams)) -> Self {
        f(&mut self.params);
        self
    }
}

pub struct Run {
    pub samples: Vec<Sample>,
    /// One entry per rendered frame (camera runs in `Update`).
    pub frames: Vec<FrameSample>,
    pub max_ticks_per_frame: u32,
}

/// Chassis and camera as a frame would draw them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameSample {
    pub time: f32,
    pub chassis: Vec3,
    pub chassis_rot: Quat,
    pub camera: Vec3,
    pub camera_rot: Quat,
}

#[derive(Resource, Default)]
struct Frames(Vec<FrameSample>);

#[derive(Resource)]
struct Script(Box<dyn Fn(&Sample) -> VehicleInput + Send + Sync>);

#[derive(Resource, Default)]
struct LastSample(Sample);

#[derive(Resource, Default)]
struct Samples(Vec<Sample>);

#[derive(Resource, Default)]
struct PerFrame {
    this_frame: u32,
    max: u32,
}

#[derive(Resource)]
struct InitRes(Option<Init>);

fn init_pose(
    mut init: ResMut<InitRes>,
    mut chassis: Query<(&mut Transform, &mut Velocity), With<Chassis>>,
) {
    let Some(i) = init.0.take() else { return };
    for (mut t, mut v) in &mut chassis {
        t.translation = i.pos;
        t.rotation = Quat::from_rotation_y(i.yaw);
        v.linear = t.rotation * Vec3::X * i.speed;
    }
}

fn scripted_input(last: Res<LastSample>, script: Res<Script>, mut input: ResMut<VehicleInput>) {
    *input = (script.0)(&last.0);
}

#[allow(clippy::type_complexity)]
fn record(
    mut samples: ResMut<Samples>,
    mut last: ResMut<LastSample>,
    mut per_frame: ResMut<PerFrame>,
    chassis: Query<
        (
            &Transform,
            &Velocity,
            &RayCastVehicleController,
            &DriveState,
        ),
        With<Chassis>,
    >,
    camera: Single<&Transform, (With<ChaseCamera>, Without<Chassis>)>,
) {
    per_frame.this_frame += 1;
    let (t, v, vehicle, drive) = chassis.single().unwrap();
    let forward = t.rotation * Vec3::X;
    let up = t.rotation * Vec3::Y;
    let flat = forward.with_y(0.0).normalize_or_zero();
    let right_h = flat.cross(Vec3::Y);
    let mut s = Sample {
        tick: last.0.tick + 1,
        pos: t.translation,
        rot: t.rotation,
        linvel: v.linear,
        angvel: v.angular,
        v_long: v.linear.dot(forward),
        v_lat: v.linear.dot(t.rotation * Vec3::Z),
        v_h: v.linear.with_y(0.0).length(),
        yaw_rate: v.angular.dot(up),
        gear: drive.gear,
        motor: drive.motor,
        steer: drive.steer,
        camera: camera.translation,
        roll: up.dot(right_h).clamp(-1.0, 1.0).asin(),
        pitch: up.dot(flat).clamp(-1.0, 1.0).asin(),
        ..default()
    };
    for (i, w) in vehicle.wheels.iter().enumerate().take(4) {
        s.contacts += w.state.is_in_contact as usize;
        s.contact[i] = w.state.is_in_contact;
        s.susp_force[i] = w.state.suspension_force;
        s.susp_len[i] = w.state.suspension_length;
        s.fwd_impulse[i] = w.state.forward_impulse;
        s.side_impulse[i] = w.state.side_impulse;
        s.engine[i] = w.engine_force;
        s.brake[i] = w.brake;
        s.friction_slip[i] = w.tuning.friction_slip;
    }
    samples.0.push(s);
    last.0 = s;
}

fn log_frame(
    time: Res<Time>,
    mut frames: ResMut<Frames>,
    chassis: Single<&Transform, (With<Chassis>, Without<ChaseCamera>)>,
    camera: Single<&Transform, With<ChaseCamera>>,
) {
    frames.0.push(FrameSample {
        time: time.elapsed_secs(),
        chassis: chassis.translation,
        chassis_rot: chassis.rotation,
        camera: camera.translation,
        camera_rot: camera.rotation,
    });
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((ChaseCamera::default(), Transform::default()));
}

fn end_frame(mut per_frame: ResMut<PerFrame>) {
    per_frame.max = per_frame.max.max(per_frame.this_frame);
    per_frame.this_frame = 0;
}

fn app(sim: &Sim, script: impl Fn(&Sample) -> VehicleInput + Send + Sync + 'static) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(sim.frame))
        .insert_resource(Script(Box::new(script)))
        .insert_resource(InitRes(sim.init))
        .init_resource::<LastSample>()
        .init_resource::<Samples>()
        .init_resource::<PerFrame>()
        .init_resource::<Frames>()
        .add_systems(Startup, spawn_camera)
        .add_systems(Update, log_frame)
        .add_systems(
            FixedUpdate,
            (
                (init_pose, scripted_input).chain().before(apply_input),
                follow_chassis.after(PhysicsSet::Writeback),
                record.after(follow_chassis),
            ),
        )
        .add_systems(Last, end_frame);
    add_simulation(&mut app, sim.params.clone());
    #[cfg(feature = "telemetry")]
    crate::telemetry::add(&mut app);
    app
}

/// Runs whole frames until `ticks` fixed ticks were simulated; returns the samples up to it.
pub fn run(
    sim: &Sim,
    ticks: u32,
    script: impl Fn(&Sample) -> VehicleInput + Send + Sync + 'static,
) -> Run {
    let mut app = app(sim, script);
    while app.world().resource::<LastSample>().0.tick < ticks {
        app.update();
    }
    let mut samples = std::mem::take(&mut app.world_mut().resource_mut::<Samples>().0);
    samples.truncate(ticks as usize);
    let frames = std::mem::take(&mut app.world_mut().resource_mut::<Frames>().0);
    Run {
        samples,
        frames,
        max_ticks_per_frame: app.world().resource::<PerFrame>().max,
    }
}

/// Like `run` but exposes the app, for tests that change time mid-run.
pub fn run_app(sim: &Sim, script: impl Fn(&Sample) -> VehicleInput + Send + Sync + 'static) -> App {
    app(sim, script)
}

pub fn last_tick(app: &App) -> u32 {
    app.world().resource::<LastSample>().0.tick
}

pub fn samples(app: &App) -> &[Sample] {
    &app.world().resource::<Samples>().0
}

pub fn idle(_: &Sample) -> VehicleInput {
    VehicleInput::default()
}

pub fn secs(seconds: f32) -> u32 {
    (seconds * HZ as f32) as u32
}

pub fn at(samples: &[Sample], seconds: f32) -> Sample {
    samples[secs(seconds) as usize - 1]
}
