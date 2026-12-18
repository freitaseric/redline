//! RL-005 physics spike: Rapier in `FixedUpdate` at 64 Hz and a minimal raycast vehicle.
//! All vehicle numbers below are provisional spike values, not REDLINE car specs (GDD: "a definir").

use bevy::prelude::*;
use bevy_rapier3d::prelude::*;

/// Fixed physics rate. `Time<Fixed>` and Rapier's `TimestepMode` both derive from it (D-06).
pub const PHYSICS_HZ: f64 = 64.0;

/// Half extents of the arena floor and the height of its boundary walls (m).
pub const ARENA_HALF: f32 = 30.0;
pub const WALL_HEIGHT: f32 = 1.0;

/// Chassis box half extents (m); forward is +X, up is +Y, left is -Z.
pub const CHASSIS_HALF: Vec3 = Vec3::new(2.0, 0.35, 0.9);
const CHASSIS_MASS: f32 = 1200.0;
/// Spawn height of the chassis center; it settles on the suspension from here.
pub const CHASSIS_SPAWN_Y: f32 = 1.0;

pub const WHEEL_RADIUS: f32 = 0.35;
const SUSPENSION_REST: f32 = 0.3;
/// Front-left, front-right, rear-left, rear-right connection points (chassis space).
const WHEEL_POINTS: [Vec3; 4] = [
    Vec3::new(1.4, -0.3, -0.85),
    Vec3::new(1.4, -0.3, 0.85),
    Vec3::new(-1.4, -0.3, -0.85),
    Vec3::new(-1.4, -0.3, 0.85),
];
const FRONT: [usize; 2] = [0, 1];
const REAR: [usize; 2] = [2, 3];

/// Forward force per driven (rear) wheel at full throttle (N).
const ENGINE_FORCE: f32 = 2000.0;
const REVERSE_FORCE: f32 = 1200.0;
/// Maximum braking impulse per wheel per step (N·s); Rapier's `brake` unit.
const BRAKE_IMPULSE: f32 = 40.0;
const MAX_STEER: f32 = 0.45;
/// Below this forward speed (m/s) the brake key engages reverse instead.
pub const REVERSE_BELOW: f32 = 0.5;

/// Suspension stiffness and damping are per unit of chassis mass in Rapier (force * mass):
/// 24.5 gives ~0.1 m static sag per wheel; damping close to half of critical.
fn wheel_tuning() -> WheelTuning {
    WheelTuning {
        suspension_stiffness: 24.5,
        suspension_compression: 2.5,
        suspension_damping: 3.5,
        max_suspension_travel: 0.2,
        side_friction_stiffness: 1.0,
        friction_slip: 1.5,
        max_suspension_force: 20000.0,
    }
}

/// Driver intent for the next physics ticks. `throttle` and `brake` in 0..=1, `steer` in -1..=1
/// (positive turns left).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
}

#[derive(Component)]
pub struct Chassis;

/// Per-wheel commands derived from the driver intent.
#[derive(Debug, PartialEq)]
pub struct WheelCommands {
    /// Force on each rear wheel (negative is reverse).
    pub engine: f32,
    /// Braking impulse on every wheel.
    pub brake: f32,
    /// Steering angle of the front wheels (rad).
    pub steering: f32,
}

/// The brake key brakes while moving forward and drives backwards once nearly stopped.
pub fn wheel_commands(input: VehicleInput, forward_speed: f32) -> WheelCommands {
    let throttle = input.throttle.clamp(0.0, 1.0);
    let brake = input.brake.clamp(0.0, 1.0);
    let (engine, brake_impulse) = if brake > 0.0 && forward_speed < REVERSE_BELOW {
        (-brake * REVERSE_FORCE, 0.0)
    } else {
        (throttle * ENGINE_FORCE, brake * BRAKE_IMPULSE)
    };
    WheelCommands {
        engine,
        brake: brake_impulse,
        steering: input.steer.clamp(-1.0, 1.0) * MAX_STEER,
    }
}

/// Physics configuration and the spike scene, without rendering: shared by the game and the tests.
pub fn add_simulation(app: &mut App) {
    let dt = (1.0 / PHYSICS_HZ) as f32;
    app.insert_resource(Time::<Fixed>::from_hz(PHYSICS_HZ))
        // Before the plugin, which only inits it and warns if it is not Fixed in FixedUpdate.
        .insert_resource(TimestepMode::Fixed { dt, substeps: 1 })
        .add_plugins(RapierPhysicsPlugin::<NoUserData>::default().in_fixed_schedule())
        .init_resource::<VehicleInput>()
        .add_systems(Startup, spawn_world)
        .add_systems(FixedUpdate, apply_input.before(PhysicsSet::SyncBackend));
}

fn spawn_world(mut commands: Commands) {
    commands.spawn((
        Name::new("floor"),
        RigidBody::Fixed,
        Collider::cuboid(ARENA_HALF, 0.1, ARENA_HALF),
        Transform::from_xyz(0.0, -0.1, 0.0),
    ));
    for (x, z, hx, hz) in [
        (ARENA_HALF, 0.0, 0.5, ARENA_HALF),
        (-ARENA_HALF, 0.0, 0.5, ARENA_HALF),
        (0.0, ARENA_HALF, ARENA_HALF, 0.5),
        (0.0, -ARENA_HALF, ARENA_HALF, 0.5),
    ] {
        commands.spawn((
            Name::new("wall"),
            RigidBody::Fixed,
            Collider::cuboid(hx, WALL_HEIGHT * 0.5, hz),
            Transform::from_xyz(x, WALL_HEIGHT * 0.5, z),
        ));
    }
    let wheels = WHEEL_POINTS
        .iter()
        .map(|&p| {
            VehicleWheel::new(
                p,
                -Vec3::Y,
                Vec3::Z,
                SUSPENSION_REST,
                WHEEL_RADIUS,
                wheel_tuning(),
            )
        })
        .collect();
    commands.spawn((
        Name::new("chassis"),
        Chassis,
        RigidBody::Dynamic,
        Collider::cuboid(CHASSIS_HALF.x, CHASSIS_HALF.y, CHASSIS_HALF.z),
        ColliderMassProperties::Mass(CHASSIS_MASS),
        // Rapier's vehicle only wakes the chassis for positive engine force, so reverse from
        // rest would do nothing on a sleeping body.
        Sleeping::disabled(),
        Ccd::enabled(),
        Velocity::default(),
        RayCastVehicleController::new(wheels),
        Transform::from_xyz(0.0, CHASSIS_SPAWN_Y, 0.0),
    ));
}

fn apply_input(input: Res<VehicleInput>, mut vehicles: Query<&mut RayCastVehicleController>) {
    for mut vehicle in &mut vehicles {
        let cmd = wheel_commands(*input, vehicle.current_vehicle_speed);
        for (i, wheel) in vehicle.wheels.iter_mut().enumerate() {
            wheel.engine_force = if REAR.contains(&i) { cmd.engine } else { 0.0 };
            wheel.brake = cmd.brake;
            wheel.steering = if FRONT.contains(&i) {
                cmd.steering
            } else {
                0.0
            };
        }
    }
}

/// Minimal keyboard mapping (WASD or arrows). Focus handling and page scrolling are RL-006.
pub fn read_keyboard(keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<VehicleInput>) {
    let any = |a, b| keys.pressed(a) || keys.pressed(b);
    let axis = |on: bool| if on { 1.0 } else { 0.0 };
    input.throttle = axis(any(KeyCode::KeyW, KeyCode::ArrowUp));
    input.brake = axis(any(KeyCode::KeyS, KeyCode::ArrowDown));
    input.steer = axis(any(KeyCode::KeyA, KeyCode::ArrowLeft))
        - axis(any(KeyCode::KeyD, KeyCode::ArrowRight));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn brake_key_brakes_forward_and_reverses_when_stopped() {
        let brake = VehicleInput {
            brake: 1.0,
            ..default()
        };
        let moving = wheel_commands(brake, 10.0);
        assert_eq!((moving.engine, moving.brake), (0.0, BRAKE_IMPULSE));
        let stopped = wheel_commands(brake, 0.2);
        assert_eq!((stopped.engine, stopped.brake), (-REVERSE_FORCE, 0.0));
        let throttle = wheel_commands(
            VehicleInput {
                throttle: 2.0,
                steer: -3.0,
                ..default()
            },
            0.0,
        );
        assert_eq!(throttle.engine, ENGINE_FORCE);
        assert_eq!(throttle.steering, -MAX_STEER);
    }

    /// Fixed ticks run so far; the scripted input below is indexed by it.
    #[derive(Resource, Default)]
    struct Tick(u32);

    #[derive(Resource)]
    struct Script(fn(u32) -> VehicleInput);

    /// Chassis pose and velocity after a given tick.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Sample {
        tick: u32,
        translation: Vec3,
        rotation: Quat,
        linvel: Vec3,
        angvel: Vec3,
        speed: f32,
        contacts: usize,
    }

    #[derive(Resource, Default)]
    struct Samples(Vec<Sample>);

    /// Most fixed ticks seen in one `Update`.
    #[derive(Resource, Default)]
    struct MaxTicksPerFrame {
        this_frame: u32,
        max: u32,
    }

    fn scripted_input(tick: Res<Tick>, script: Res<Script>, mut input: ResMut<VehicleInput>) {
        *input = (script.0)(tick.0);
    }

    fn record(
        mut tick: ResMut<Tick>,
        mut samples: ResMut<Samples>,
        mut per_frame: ResMut<MaxTicksPerFrame>,
        chassis: Query<(&Transform, &Velocity, &RayCastVehicleController), With<Chassis>>,
    ) {
        tick.0 += 1;
        per_frame.this_frame += 1;
        let (t, v, vehicle) = chassis.single().unwrap();
        samples.0.push(Sample {
            tick: tick.0,
            translation: t.translation,
            rotation: t.rotation,
            linvel: v.linear,
            angvel: v.angular,
            speed: vehicle.current_vehicle_speed,
            contacts: vehicle
                .wheels
                .iter()
                .filter(|w| w.state.is_in_contact)
                .count(),
        });
    }

    fn end_frame(mut per_frame: ResMut<MaxTicksPerFrame>) {
        per_frame.max = per_frame.max.max(per_frame.this_frame);
        per_frame.this_frame = 0;
    }

    /// Headless app: no window or renderer, time advanced by `frame` per update.
    fn sim_app(script: fn(u32) -> VehicleInput, frame: Duration) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
            .insert_resource(Script(script))
            .init_resource::<Tick>()
            .init_resource::<Samples>()
            .init_resource::<MaxTicksPerFrame>()
            .add_systems(
                FixedUpdate,
                (
                    scripted_input.before(apply_input),
                    record.after(PhysicsSet::Writeback),
                ),
            )
            .add_systems(Last, end_frame);
        add_simulation(&mut app);
        app
    }

    /// Runs whole frames until `ticks` fixed ticks were simulated; returns samples up to it.
    fn run(script: fn(u32) -> VehicleInput, frame: Duration, ticks: u32) -> (Vec<Sample>, u32) {
        let mut app = sim_app(script, frame);
        while app.world().resource::<Tick>().0 < ticks {
            app.update();
        }
        let mut samples = std::mem::take(&mut app.world_mut().resource_mut::<Samples>().0);
        samples.truncate(ticks as usize);
        (samples, app.world().resource::<MaxTicksPerFrame>().max)
    }

    const HZ: u32 = PHYSICS_HZ as u32;
    const FRAME_60: Duration = Duration::from_nanos(16_666_667);

    fn idle(_: u32) -> VehicleInput {
        VehicleInput::default()
    }

    /// 2 s settle, 2 s throttle, 2 s throttle + left, 3 s brake, 1 s idle, 3 s brake key (reverse).
    fn drive(tick: u32) -> VehicleInput {
        let s = tick / HZ;
        let mut input = VehicleInput::default();
        match s {
            2..=5 => input.throttle = 1.0,
            6..=8 | 10..=12 => input.brake = 1.0,
            _ => {}
        }
        if (4..=5).contains(&s) {
            input.steer = 1.0;
        }
        input
    }

    fn at(samples: &[Sample], seconds: f32) -> Sample {
        samples[(seconds * HZ as f32) as usize - 1]
    }

    #[test]
    fn chassis_rests_on_four_wheels() {
        // 3 s to settle, then a 10 s observation window (RL005-03).
        let (samples, _) = run(idle, FRAME_60, 13 * HZ);
        let window = &samples[(3 * HZ) as usize..];
        let start = window[0].translation;
        let hz = PHYSICS_HZ as f32;
        // Velocities from the pose change between ticks: what the body actually does.
        let max_v = window
            .windows(2)
            .map(|p| (p[1].translation - p[0].translation).length() * hz)
            .fold(0.0, f32::max);
        let max_w = window
            .windows(2)
            .map(|p| p[1].rotation.angle_between(p[0].rotation) * hz)
            .fold(0.0, f32::max);
        let drift = window
            .iter()
            .map(|s| (s.translation - start).length())
            .fold(0.0, f32::max);
        // Rapier's reported velocity, kept apart: at rest it carries a constant vertical offset.
        let reported_v = window.iter().map(|s| s.linvel.length()).fold(0.0, f32::max);
        let reported_h = window
            .iter()
            .map(|s| s.linvel.with_y(0.0).length())
            .fold(0.0, f32::max);
        let reported_w = window.iter().map(|s| s.angvel.length()).fold(0.0, f32::max);
        let last = window.last().unwrap();
        println!(
            "rest: pose-derived max |v| {max_v:.2e} m/s, max |w| {max_w:.2e} rad/s, drift \
             {drift:.2e} m; reported Velocity max |v| {reported_v:.2e} (horizontal \
             {reported_h:.2e}) m/s, |w| {reported_w:.2e} rad/s; speed {:.4} m/s; height {:.4} m",
            last.speed, last.translation.y
        );
        assert!(window.iter().all(|s| s.contacts == 4));
        assert!(max_v < 0.01 && max_w < 0.01 && drift < 0.01);
        assert!(reported_h < 0.01 && reported_w < 0.01);
        // Supported by the suspension, not by the chassis box on the floor.
        assert!(last.translation.y > CHASSIS_HALF.y + 0.1);
    }

    #[test]
    fn vehicle_accelerates_steers_brakes_and_reverses() {
        let (s, _) = run(drive, FRAME_60, 13 * HZ);
        let rest = at(&s, 2.0);
        let throttle_end = at(&s, 4.0);
        let turn_end = at(&s, 6.0);
        // Slowest point of the brake phase, before the held key switches to reverse.
        let braked = s[(6 * HZ) as usize..(9 * HZ) as usize]
            .iter()
            .min_by(|a, b| a.speed.abs().total_cmp(&b.speed.abs()))
            .copied()
            .unwrap();
        let reversed = at(&s, 13.0);
        let yaw = |q: Quat| q.to_euler(EulerRot::YXZ).0;
        println!(
            "speed m/s: rest {:.3}, after 2 s throttle {:.2}, after turn {:.2}, brake reaches \
             {:.2} after {:.2} s, after 3 s reverse {:.2}; yaw change in turn {:.1} deg",
            rest.speed,
            throttle_end.speed,
            turn_end.speed,
            braked.speed,
            braked.tick as f32 / HZ as f32 - 6.0,
            reversed.speed,
            (yaw(turn_end.rotation) - yaw(throttle_end.rotation)).to_degrees()
        );
        // Accelerates forward (+X) and the speed keeps growing under throttle.
        assert!(at(&s, 3.0).speed > 1.0 && throttle_end.speed > at(&s, 3.0).speed);
        assert!(throttle_end.translation.x > rest.translation.x + 3.0);
        // Positive steer turns left: yaw grows (counter-clockwise seen from above).
        assert!(yaw(turn_end.rotation) - yaw(throttle_end.rotation) > 0.2);
        // Brake stops it, then the same key drives backwards.
        assert!(braked.speed.abs() < REVERSE_BELOW);
        assert!(reversed.speed < -1.0);
        assert!(s.iter().all(|x| x.translation.is_finite()));
        // Wheels stay on the floor while driving on flat ground.
        assert!(s[(2 * HZ) as usize..].iter().all(|x| x.contacts == 4));
    }

    #[test]
    fn chassis_collides_with_the_wall() {
        // Full throttle straight at the +X wall from the arena center.
        fn ram(tick: u32) -> VehicleInput {
            VehicleInput {
                throttle: if tick > HZ { 1.0 } else { 0.0 },
                ..default()
            }
        }
        let (s, _) = run(ram, FRAME_60, 15 * HZ);
        let max_front = s
            .iter()
            .map(|x| x.translation.x + CHASSIS_HALF.x)
            .fold(f32::MIN, f32::max);
        let max_speed = s.iter().map(|x| x.speed).fold(f32::MIN, f32::max);
        let wall_face = ARENA_HALF - 0.5;
        println!(
            "wall: peak speed {max_speed:.2} m/s, max chassis front x {max_front:.3}, wall face x {wall_face}"
        );
        // Reached the wall at speed and never passed through it (small skin overlap allowed).
        assert!(max_speed > 8.0);
        assert!(max_front > wall_face - 0.2 && max_front < wall_face + 0.05);
        assert!(s.iter().all(|x| x.translation.is_finite()));
    }

    #[test]
    fn same_inputs_give_same_result_at_30_60_144_fps() {
        let ticks = 12 * HZ;
        let frames = [
            ("30", Duration::from_nanos(33_333_333)),
            ("60", FRAME_60),
            ("144", Duration::from_nanos(6_944_444)),
        ];
        let runs: Vec<_> = frames
            .iter()
            .map(|&(name, frame)| (name, run(drive, frame, ticks)))
            .collect();
        let (_, (reference, _)) = &runs[1];
        let ref_last = reference.last().unwrap();
        for (name, (samples, max_ticks)) in &runs {
            let last = samples.last().unwrap();
            let diff = (last.translation - ref_last.translation).length();
            let travelled = (ref_last.translation - reference[0].translation).length();
            println!(
                "{name} fps: {} ticks, max ticks/frame {max_ticks}, final {:?}, diff {diff:.3e} m \
                 of {travelled:.2} m travelled",
                last.tick, last.translation
            );
            assert_eq!(last.tick, ticks);
            assert!(diff <= 0.01 * travelled);
        }
    }

    #[test]
    fn repeated_runs_are_identical() {
        let (a, _) = run(drive, FRAME_60, 13 * HZ);
        let (b, _) = run(drive, FRAME_60, 13 * HZ);
        // Bit-for-bit on the same native build (RL005-05); not required across native and WASM.
        assert_eq!(a, b);
    }

    #[test]
    fn long_frames_are_clamped_by_max_delta() {
        // A 2 s frame (hidden tab, stall) advances at most max_delta (Bevy default 250 ms), so at
        // most 16 ticks run in that frame and the chassis stays at rest.
        fn stall(_: u32) -> VehicleInput {
            VehicleInput::default()
        }
        let mut app = sim_app(stall, FRAME_60);
        let max_delta = app.world().resource::<Time<Virtual>>().max_delta();
        while app.world().resource::<Tick>().0 < 3 * HZ {
            app.update();
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
        let before = app.world().resource::<Tick>().0;
        app.update();
        let after = app.world().resource::<Tick>().0;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(FRAME_60));
        for _ in 0..120 {
            app.update();
        }
        let samples = &app.world().resource::<Samples>().0;
        let last = samples.last().unwrap();
        println!(
            "stall: max_delta {max_delta:?}, ticks in the 2 s frame {}, |v| after {:.2e}",
            after - before,
            last.linvel.length()
        );
        assert_eq!(max_delta, Duration::from_millis(250));
        assert_eq!(after - before, 16);
        assert!(last.linvel.with_y(0.0).length() < 0.01 && last.contacts == 4);
    }
}
