//! RL-006 vehicle: provisional parameters (D-23), gearbox state machine, driver commands and
//! resistance. The chassis, wheels and `RayCastVehicleController` come from Rapier (D-05, D-06).
//! Every number in `data/vehicle_prototype.ron` is provisional until calibrated.

use crate::input::VehicleInput;
use crate::physics::{Chassis, PHYSICS_HZ};
use bevy::prelude::*;
use bevy_rapier3d::prelude::*;
use serde::Deserialize;

const PROTOTYPE_RON: &str = include_str!("data/vehicle_prototype.ron");

/// Spawn height of the chassis center; it settles on the suspension from here.
pub const CHASSIS_SPAWN_Y: f32 = 1.0;

#[derive(Resource, Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VehicleParams {
    pub chassis: ChassisParams,
    pub wheels: WheelParams,
    pub engine: EngineParams,
    pub steering: SteeringParams,
    pub suspension: SuspensionParams,
    pub tires: TireParams,
    pub brakes: BrakeParams,
    pub gearbox: GearboxParams,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChassisParams {
    pub mass: f32,
    pub half_extents: [f32; 3],
    pub com_offset_y: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WheelParams {
    pub radius: f32,
    pub wheelbase_half: f32,
    pub track_half: f32,
    pub connection_y: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineParams {
    pub force_per_rear_wheel: f32,
    pub reverse_force_per_rear_wheel: f32,
    pub v_max: f32,
    pub throttle_rise: f32,
    pub throttle_fall: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SteeringParams {
    pub max_angle: f32,
    pub v_ref: f32,
    pub rate: f32,
    pub return_rate: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SuspensionParams {
    pub rest_length: f32,
    pub max_travel: f32,
    pub stiffness_front: f32,
    pub stiffness_rear: f32,
    pub compression: f32,
    pub damping: f32,
    pub max_force: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TireParams {
    pub friction_slip_front: f32,
    pub friction_slip_rear: f32,
    pub side_friction_stiffness: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BrakeParams {
    pub force_per_wheel: f32,
    pub rolling_resistance: f32,
    pub drag_coeff: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GearboxParams {
    pub reverse_engage_speed: f32,
    pub reverse_hold_speed: f32,
    pub forward_engage_speed: f32,
    pub forward_hold_speed: f32,
}

impl VehicleParams {
    /// The embedded prototype. Invalid data is a build mistake: it fails at boot (and in a test).
    pub fn prototype() -> Self {
        Self::parse(PROTOTYPE_RON).expect("src/data/vehicle_prototype.ron is invalid")
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let params: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        params.validate()?;
        Ok(params)
    }

    fn validate(&self) -> Result<(), String> {
        let g = &self.gearbox;
        let speeds = [
            g.reverse_engage_speed,
            g.reverse_hold_speed,
            g.forward_engage_speed,
            g.forward_hold_speed,
        ];
        if speeds.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("gearbox speeds must be finite and >= 0".into());
        }
        if g.reverse_hold_speed < g.reverse_engage_speed
            || g.forward_hold_speed < g.forward_engage_speed
        {
            return Err("gearbox hold speed must be >= engage speed".into());
        }
        let positive = [
            self.chassis.mass,
            self.wheels.radius,
            self.engine.force_per_rear_wheel,
            self.engine.reverse_force_per_rear_wheel,
            self.brakes.force_per_wheel,
            self.steering.max_angle,
            self.engine.v_max,
            self.engine.throttle_rise,
            self.engine.throttle_fall,
            self.steering.v_ref,
            self.steering.rate,
            self.steering.return_rate,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(
                "mass, radius, forces, max_angle, v_max, v_ref and rates must be finite and > 0"
                    .into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gear {
    #[default]
    Forward,
    Reverse,
}

/// What the pedals ask of the wheels this tick. The amount is the pedal value in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Drive(f32),
    Brake(f32),
    Coast,
}

/// Gearbox state machine (TDD, "Máquina de marcha"). `v_long` is signed (positive forward). The
/// gear changes only when a driving pedal asks for the other direction and the motion does not
/// oppose it; speed alone never changes it. No timers.
pub fn decide(
    gear: Gear,
    v_long: f32,
    throttle: f32,
    brake: f32,
    g: &GearboxParams,
) -> (Gear, Action) {
    let (w, s) = (throttle > 0.0, brake > 0.0);
    match (w, s) {
        (false, false) => (gear, Action::Coast),
        (true, true) => (gear, Action::Brake(brake)),
        (false, true) => match gear {
            Gear::Forward if v_long < g.reverse_engage_speed => {
                (Gear::Reverse, Action::Drive(brake))
            }
            Gear::Reverse if v_long < g.reverse_hold_speed => (Gear::Reverse, Action::Drive(brake)),
            _ => (gear, Action::Brake(brake)),
        },
        (true, false) => match gear {
            Gear::Reverse if v_long > -g.forward_engage_speed => {
                (Gear::Forward, Action::Drive(throttle))
            }
            Gear::Forward if v_long > -g.forward_hold_speed => {
                (Gear::Forward, Action::Drive(throttle))
            }
            _ => (gear, Action::Brake(throttle)),
        },
    }
}

/// Moves `cur` toward `target`: `rise` per second while growing, `fall` while shrinking or when
/// the sign flips (it passes through zero first, never jumps).
pub fn ramp(cur: f32, target: f32, rise: f32, fall: f32, dt: f32) -> f32 {
    let flip = cur * target < 0.0;
    let rate = if flip || target.abs() < cur.abs() {
        fall
    } else {
        rise
    };
    let goal = if flip { 0.0 } else { target };
    let step = rate * dt;
    cur + (goal - cur).clamp(-step, step)
}

/// Largest steering angle at this speed: shrinks with speed, `max_angle` at standstill.
pub fn steer_limit(v_long: f32, s: &SteeringParams) -> f32 {
    let r = v_long / s.v_ref;
    s.max_angle / (1.0 + r * r)
}

/// Engine force per rear wheel for a signed motor command in -1..=1. It tapers to zero at `v_max`.
pub fn motor_force(motor: f32, v_long: f32, e: &EngineParams) -> f32 {
    let taper = (1.0 - v_long.abs() / e.v_max).clamp(0.0, 1.0);
    let force = if motor >= 0.0 {
        e.force_per_rear_wheel
    } else {
        e.reverse_force_per_rear_wheel
    };
    motor * force * taper
}

/// Rolling resistance plus quadratic drag on the horizontal velocity, as a force on the chassis.
/// Capped so one step can stop the car but never reverse it.
pub fn resistance_force(v_horizontal: Vec3, mass: f32, b: &BrakeParams, dt: f32) -> Vec3 {
    let speed = v_horizontal.length();
    if speed < 1e-4 {
        return Vec3::ZERO;
    }
    let magnitude = (b.rolling_resistance + b.drag_coeff * speed * speed).min(mass * speed / dt);
    -v_horizontal / speed * magnitude
}

/// Gearbox, motor ramp and steering angle of one vehicle.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveState {
    pub gear: Gear,
    /// Signed motor command in -1..=1 (negative is reverse).
    pub motor: f32,
    /// Current steering angle of the front wheels (rad).
    pub steer: f32,
}

/// Per-wheel commands. Engine force goes to each rear wheel, the brake impulse to every wheel.
/// Never both are non-zero (Rapier would ignore the brake anyway).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelCommands {
    pub engine: f32,
    pub brake_impulse: f32,
    pub steering: f32,
}

/// One physics tick of driver commands.
pub fn drive_step(
    state: &mut DriveState,
    input: VehicleInput,
    v_long: f32,
    p: &VehicleParams,
    dt: f32,
) -> WheelCommands {
    let (gear, action) = decide(
        state.gear,
        v_long,
        input.throttle.clamp(0.0, 1.0),
        input.brake.clamp(0.0, 1.0),
        &p.gearbox,
    );
    state.gear = gear;
    let e = &p.engine;
    state.motor = match action {
        Action::Brake(_) => 0.0,
        Action::Drive(a) => {
            let target = if gear == Gear::Forward { a } else { -a };
            ramp(state.motor, target, e.throttle_rise, e.throttle_fall, dt)
        }
        Action::Coast => ramp(state.motor, 0.0, e.throttle_rise, e.throttle_fall, dt),
    };
    let target = input.steer.clamp(-1.0, 1.0) * steer_limit(v_long, &p.steering);
    let s = &p.steering;
    let rate = if target.abs() < state.steer.abs() || target * state.steer < 0.0 {
        s.return_rate
    } else {
        s.rate
    };
    state.steer += (target - state.steer).clamp(-rate * dt, rate * dt);
    let brake_impulse = match action {
        Action::Brake(a) => a * p.brakes.force_per_wheel * dt,
        _ => 0.0,
    };
    WheelCommands {
        engine: motor_force(state.motor, v_long, e),
        brake_impulse,
        steering: state.steer,
    }
}

/// Wheel index: front-left, front-right, rear-left, rear-right (left is -Z).
const FRONT: [usize; 2] = [0, 1];
const REAR: [usize; 2] = [2, 3];

pub fn spawn_vehicle(mut commands: Commands, p: Res<VehicleParams>) {
    let w = &p.wheels;
    let points = [
        Vec3::new(w.wheelbase_half, w.connection_y, -w.track_half),
        Vec3::new(w.wheelbase_half, w.connection_y, w.track_half),
        Vec3::new(-w.wheelbase_half, w.connection_y, -w.track_half),
        Vec3::new(-w.wheelbase_half, w.connection_y, w.track_half),
    ];
    let s = &p.suspension;
    let wheels = points
        .iter()
        .enumerate()
        .map(|(i, &point)| {
            let front = FRONT.contains(&i);
            let tuning = WheelTuning {
                suspension_stiffness: if front {
                    s.stiffness_front
                } else {
                    s.stiffness_rear
                },
                suspension_compression: s.compression,
                suspension_damping: s.damping,
                max_suspension_travel: s.max_travel,
                side_friction_stiffness: p.tires.side_friction_stiffness,
                friction_slip: if front {
                    p.tires.friction_slip_front
                } else {
                    p.tires.friction_slip_rear
                },
                max_suspension_force: s.max_force,
            };
            VehicleWheel::new(point, -Vec3::Y, Vec3::Z, s.rest_length, w.radius, tuning)
        })
        .collect();
    let [hx, hy, hz] = p.chassis.half_extents;
    let m = p.chassis.mass;
    let (lx, ly, lz) = (2.0 * hx, 2.0 * hy, 2.0 * hz);
    commands.spawn((
        Name::new("chassis"),
        Chassis,
        DriveState::default(),
        RigidBody::Dynamic,
        Collider::cuboid(hx, hy, hz),
        ColliderMassProperties::MassProperties(MassProperties {
            local_center_of_mass: Vec3::new(0.0, p.chassis.com_offset_y, 0.0),
            mass: m,
            principal_inertia_local_frame: Quat::IDENTITY,
            principal_inertia: Vec3::new(
                m / 12.0 * (ly * ly + lz * lz),
                m / 12.0 * (lx * lx + lz * lz),
                m / 12.0 * (lx * lx + ly * ly),
            ),
        }),
        // Rapier's vehicle only wakes the chassis for positive engine force, so reverse from
        // rest would do nothing on a sleeping body. Reassess before several cars (M3).
        Sleeping::disabled(),
        Ccd::enabled(),
        // Predictive contacts: at 10 m/s the barrier test left 8 cm of penetration with CCD alone.
        SoftCcd { prediction: 0.3 },
        Velocity::default(),
        ExternalForce::default(),
        RayCastVehicleController::new(wheels),
        Transform::from_xyz(0.0, CHASSIS_SPAWN_Y, 0.0),
    ));
}

/// Runs in `FixedUpdate` before Rapier syncs, so commands use the current fixed step.
pub fn apply_input(
    input: Res<VehicleInput>,
    params: Res<VehicleParams>,
    mut vehicles: Query<
        (
            &mut RayCastVehicleController,
            &mut DriveState,
            &Transform,
            &Velocity,
            &mut ExternalForce,
        ),
        With<Chassis>,
    >,
) {
    let dt = (1.0 / PHYSICS_HZ) as f32;
    for (mut vehicle, mut state, transform, velocity, mut external) in &mut vehicles {
        let v_long = velocity.linear.dot(transform.rotation * Vec3::X);
        let cmd = drive_step(&mut state, *input, v_long, &params, dt);
        for (i, wheel) in vehicle.wheels.iter_mut().enumerate() {
            wheel.engine_force = if REAR.contains(&i) { cmd.engine } else { 0.0 };
            wheel.brake = cmd.brake_impulse;
            wheel.steering = if FRONT.contains(&i) {
                cmd.steering
            } else {
                0.0
            };
        }
        external.force = resistance_force(
            velocity.linear.with_y(0.0),
            params.chassis.mass,
            &params.brakes,
            dt,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::{Brake, Coast, Drive};
    use Gear::{Forward, Reverse};

    fn g() -> GearboxParams {
        VehicleParams::prototype().gearbox
    }

    fn d(gear: Gear, v: f32, throttle: f32, brake: f32) -> (Gear, Action) {
        decide(gear, v, throttle, brake, &g())
    }

    #[test]
    fn embedded_ron_parses_and_bad_data_is_rejected() {
        let p = VehicleParams::prototype();
        assert_eq!(p.chassis.mass, 1200.0);
        let text = PROTOTYPE_RON;
        // I5: hold below engage is rejected.
        let bad = text.replace("reverse_hold_speed: 0.6", "reverse_hold_speed: 0.4");
        assert!(VehicleParams::parse(&bad).unwrap_err().contains("hold"));
        // Unknown fields and malformed RON are errors, not silently ignored.
        let unknown = text.replace("mass: 1200.0,", "mass: 1200.0, typo: 1.0,");
        assert!(VehicleParams::parse(&unknown).is_err());
        assert!(VehicleParams::parse("(").is_err());
        for (from, to) in [
            (
                "reverse_force_per_rear_wheel: 1200.0",
                "reverse_force_per_rear_wheel: -1.0",
            ),
            ("force_per_wheel: 2560.0", "force_per_wheel: 0.0"),
            ("max_angle: 0.45", "max_angle: -0.45"),
        ] {
            assert!(text.contains(from), "{from} missing from the prototype");
            assert!(
                VehicleParams::parse(&text.replace(from, to)).is_err(),
                "{to} accepted"
            );
        }
    }

    #[test]
    fn t1_forward_with_s_at_positive_speed_brakes() {
        assert_eq!(d(Forward, 3.0, 0.0, 1.0), (Forward, Brake(1.0)));
    }

    #[test]
    fn t2_forward_near_zero_with_s_held_engages_reverse() {
        assert_eq!(d(Forward, 0.2, 0.0, 1.0), (Reverse, Drive(1.0)));
        assert_eq!(d(Forward, 0.0, 0.0, 1.0), (Reverse, Drive(1.0)));
        // At the threshold itself it still brakes.
        assert_eq!(d(Forward, 0.5, 0.0, 1.0), (Forward, Brake(1.0)));
    }

    #[test]
    fn t3_reverse_accelerating_with_s_drives() {
        assert_eq!(d(Reverse, -3.0, 0.0, 1.0), (Reverse, Drive(1.0)));
    }

    #[test]
    fn t4_reverse_with_w_while_moving_back_brakes() {
        assert_eq!(d(Reverse, -3.0, 1.0, 0.0), (Reverse, Brake(1.0)));
        assert_eq!(d(Reverse, -0.5, 1.0, 0.0), (Reverse, Brake(1.0)));
    }

    #[test]
    fn t5_reverse_near_zero_with_w_held_engages_forward() {
        assert_eq!(d(Reverse, -0.2, 1.0, 0.0), (Forward, Drive(1.0)));
        assert_eq!(d(Reverse, 0.3, 1.0, 0.0), (Forward, Drive(1.0)));
    }

    #[test]
    fn t6_reverse_gear_rolling_forward() {
        assert_eq!(d(Reverse, 3.0, 0.0, 1.0), (Reverse, Brake(1.0)));
        // W agrees with the motion: the gear follows it, nothing is reversed.
        assert_eq!(d(Reverse, 3.0, 1.0, 0.0), (Forward, Drive(1.0)));
    }

    #[test]
    fn t7_forward_gear_rolling_backward() {
        assert_eq!(d(Forward, -3.0, 1.0, 0.0), (Forward, Brake(1.0)));
        assert_eq!(d(Forward, -3.0, 0.0, 1.0), (Reverse, Drive(1.0)));
    }

    #[test]
    fn t8_both_pedals_only_brake_and_keep_the_gear() {
        for gear in [Forward, Reverse] {
            for v in [-10.0, -0.3, 0.0, 0.3, 10.0] {
                assert_eq!(d(gear, v, 1.0, 1.0), (gear, Brake(1.0)));
            }
        }
    }

    #[test]
    fn t9_no_pedal_coasts_and_keeps_the_gear() {
        for gear in [Forward, Reverse] {
            for v in [-10.0, -0.3, 0.0, 0.3, 10.0] {
                assert_eq!(d(gear, v, 0.0, 0.0), (gear, Coast));
            }
        }
    }

    /// Counts gear changes while `v` oscillates and the pedals never change.
    fn gear_changes(
        start: Gear,
        speeds: &[f32],
        throttle: f32,
        brake: f32,
        g: &GearboxParams,
    ) -> usize {
        let mut gear = start;
        let mut changes = 0;
        for &v in speeds {
            let (next, _) = decide(gear, v, throttle, brake, g);
            changes += (next != gear) as usize;
            gear = next;
        }
        changes
    }

    #[test]
    fn t10_oscillation_near_the_thresholds_never_toggles_the_gear() {
        let tight = g();
        let mut flat = g();
        flat.reverse_hold_speed = flat.reverse_engage_speed;
        flat.forward_hold_speed = flat.forward_engage_speed;
        for params in [&tight, &flat] {
            let around = |c: f32| {
                (0..200)
                    .map(|i| c + if i % 2 == 0 { 0.07 } else { -0.07 })
                    .collect::<Vec<_>>()
            };
            // S held around the reverse thresholds, from Forward and from Reverse.
            for c in [0.5, 0.55, 0.6] {
                assert!(gear_changes(Forward, &around(c), 0.0, 1.0, params) <= 1);
                assert!(gear_changes(Reverse, &around(c), 0.0, 1.0, params) <= 1);
            }
            // W held around the forward thresholds (v negative side).
            for c in [-0.5, -0.55, -0.6] {
                assert!(gear_changes(Reverse, &around(c), 1.0, 0.0, params) <= 1);
                assert!(gear_changes(Forward, &around(c), 1.0, 0.0, params) <= 1);
            }
        }
        // With hold > engage, a reverse already engaged keeps driving between the two limits.
        let (_, a) = decide(Reverse, 0.55, 0.0, 1.0, &tight);
        assert_eq!(a, Drive(1.0));
        let (_, a) = decide(Forward, 0.55, 0.0, 1.0, &tight);
        assert_eq!(a, Brake(1.0));
    }

    #[test]
    fn t11_changing_intent_above_the_threshold_never_flips_against_the_motion() {
        // Forward at 5 m/s: S brakes, W drives. Reverse at -5 m/s: W brakes, S drives.
        assert_eq!(d(Forward, 5.0, 0.0, 1.0).0, Forward);
        assert_eq!(d(Forward, 5.0, 1.0, 0.0), (Forward, Drive(1.0)));
        assert_eq!(d(Reverse, -5.0, 1.0, 0.0).0, Reverse);
        assert_eq!(d(Reverse, -5.0, 0.0, 1.0), (Reverse, Drive(1.0)));
    }

    #[test]
    fn t12_asymmetric_thresholds_use_their_own_pair() {
        let mut p = g();
        p.reverse_engage_speed = 0.2;
        p.reverse_hold_speed = 0.4;
        p.forward_engage_speed = 0.8;
        p.forward_hold_speed = 1.0;
        assert_eq!(decide(Forward, 0.3, 0.0, 1.0, &p), (Forward, Brake(1.0)));
        assert_eq!(decide(Forward, 0.1, 0.0, 1.0, &p), (Reverse, Drive(1.0)));
        assert_eq!(decide(Reverse, 0.3, 0.0, 1.0, &p), (Reverse, Drive(1.0)));
        assert_eq!(decide(Reverse, -0.9, 1.0, 0.0, &p), (Reverse, Brake(1.0)));
        assert_eq!(decide(Reverse, -0.7, 1.0, 0.0, &p), (Forward, Drive(1.0)));
        // In Forward the hold pair applies: still driving at -0.9, braking beyond -1.0.
        assert_eq!(decide(Forward, -0.9, 1.0, 0.0, &p), (Forward, Drive(1.0)));
        assert_eq!(decide(Forward, -1.1, 1.0, 0.0, &p), (Forward, Brake(1.0)));
    }

    #[test]
    fn invariants_hold_over_the_whole_grid() {
        let p = g();
        for gear in [Forward, Reverse] {
            for i in -400..=400 {
                let v = i as f32 * 0.05;
                for (w, s) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let (next, action) = decide(gear, v, w, s, &p);
                    // I2: the gear only changes through a driving pedal.
                    if next != gear {
                        assert!(matches!(action, Drive(_)), "{gear:?} v={v} w={w} s={s}");
                    }
                    // I3: never drive against the motion at or beyond the engage threshold.
                    if let Drive(_) = action {
                        match next {
                            Reverse => assert!(v < p.reverse_hold_speed),
                            Forward => assert!(v > -p.forward_hold_speed),
                        }
                        if next != gear {
                            match next {
                                Reverse => assert!(v < p.reverse_engage_speed),
                                Forward => assert!(v > -p.forward_engage_speed),
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn i1_motor_and_brake_never_share_a_wheel_in_any_tick() {
        let p = VehicleParams::prototype();
        let mut state = DriveState::default();
        let mut seed = 12345_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 65535.0
        };
        let mut v = 0.0_f32;
        for _ in 0..20_000 {
            let input = VehicleInput {
                throttle: if next() < 0.5 { 1.0 } else { 0.0 },
                brake: if next() < 0.5 { 1.0 } else { 0.0 },
                steer: next() * 2.0 - 1.0,
            };
            v = (v + (next() - 0.5) * 2.0).clamp(-20.0, 20.0);
            let cmd = drive_step(&mut state, input, v, &p, 1.0 / 64.0);
            assert!(
                cmd.engine == 0.0 || cmd.brake_impulse == 0.0,
                "{cmd:?} {input:?} v={v}"
            );
        }
    }

    #[test]
    fn releasing_both_pedals_lets_the_motor_decay_through_the_ramp() {
        // TDD: "coast" is the target (no motor); the applied motor follows it down at throttle_fall.
        let p = VehicleParams::prototype();
        let dt = 1.0 / 64.0;
        let mut state = DriveState::default();
        for _ in 0..64 {
            drive_step(
                &mut state,
                VehicleInput {
                    throttle: 1.0,
                    ..default()
                },
                5.0,
                &p,
                dt,
            );
        }
        assert_eq!(state.motor, 1.0);
        let mut ticks = 0;
        while state.motor > 0.0 {
            let cmd = drive_step(&mut state, VehicleInput::default(), 5.0, &p, dt);
            assert_eq!(cmd.brake_impulse, 0.0);
            ticks += 1;
            assert!(ticks <= 9, "motor still on after {ticks} ticks");
        }
        // 1 / (8 per s) = 0.125 s = 8 ticks.
        assert_eq!(ticks, 8);
    }

    #[test]
    fn ramps_pass_through_zero_and_steering_is_rate_limited() {
        let p = VehicleParams::prototype();
        let dt = 1.0 / 64.0;
        // A flip from +1 to -1 falls to zero first.
        let mut m = 1.0;
        let mut crossed_zero = false;
        for _ in 0..200 {
            let before = m;
            m = ramp(m, -1.0, p.engine.throttle_rise, p.engine.throttle_fall, dt);
            assert!((m - before).abs() <= p.engine.throttle_fall * dt + 1e-6);
            crossed_zero |= m == 0.0;
        }
        assert!(crossed_zero && (m + 1.0).abs() < 1e-6);
        // Steering never moves more than rate * dt per tick, and the limit shrinks with speed.
        let mut state = DriveState::default();
        let mut previous = 0.0_f32;
        for tick in 0..400 {
            let input = VehicleInput {
                steer: if tick < 200 { 1.0 } else { -1.0 },
                ..default()
            };
            drive_step(&mut state, input, 8.0, &p, dt);
            let max_rate = p.steering.rate.max(p.steering.return_rate) * dt + 1e-6;
            assert!((state.steer - previous).abs() <= max_rate);
            previous = state.steer;
        }
        assert!(steer_limit(0.0, &p.steering) > steer_limit(12.0, &p.steering));
        assert!(steer_limit(12.0, &p.steering) > steer_limit(30.0, &p.steering));
        assert_eq!(steer_limit(0.0, &p.steering), p.steering.max_angle);
    }

    #[test]
    fn resistance_never_reverses_the_motion_and_motor_tapers_to_zero() {
        let p = VehicleParams::prototype();
        let dt = 1.0 / 64.0;
        for speed in [0.0001_f32, 0.01, 0.1, 1.0, 10.0, 40.0] {
            let v = Vec3::new(speed, 0.0, 0.0);
            let f = resistance_force(v, p.chassis.mass, &p.brakes, dt);
            assert!(f.x <= 0.0);
            // One step of this force cannot take the speed past zero.
            assert!(speed + f.x / p.chassis.mass * dt >= -1e-6);
        }
        assert_eq!(
            resistance_force(Vec3::ZERO, 1200.0, &p.brakes, dt),
            Vec3::ZERO
        );
        assert_eq!(motor_force(1.0, p.engine.v_max, &p.engine), 0.0);
        assert!(motor_force(-1.0, 3.0, &p.engine) < 0.0);
    }
}
