//! RL-006 phase 2 (D-24): driving telemetry, compiled only with the `telemetry` feature. Every 16th
//! fixed tick (4 Hz at 64 Hz) it snapshots values derived from the simulated state and hands them to
//! the page as JSON. Never uses `current_vehicle_speed` (it includes the vertical component).

use crate::physics::{Chassis, PHYSICS_HZ};
use crate::vehicle::{DriveState, Gear, VehicleParams};
use bevy::prelude::*;
use bevy_rapier3d::prelude::*;

/// Fixed ticks between snapshots: 64 / 16 = 4 Hz.
pub const TICKS_PER_SNAPSHOT: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelSnapshot {
    pub contact: bool,
    pub suspension_length: f32,
    pub suspension_force: f32,
    /// Lateral impulse over the friction limit of the wheel (1.0 = saturated).
    pub lateral_saturation: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub tick: u32,
    pub v_h: f32,
    pub v_long: f32,
    pub v_lat: f32,
    /// Change of `v_long` since the previous snapshot, per second.
    pub a_long: f32,
    pub yaw_rate: f32,
    pub gear: Gear,
    /// Effective inputs: signed motor command, brake as a share of the pedal limit, steering angle (rad).
    pub motor: f32,
    pub brake: f32,
    pub steer: f32,
    /// Front-left, front-right, rear-left, rear-right.
    pub wheels: [WheelSnapshot; 4],
}

impl Snapshot {
    pub fn capture(
        tick: u32,
        previous: Option<&Snapshot>,
        transform: &Transform,
        velocity: &Velocity,
        vehicle: &RayCastVehicleController,
        drive: &DriveState,
        params: &VehicleParams,
    ) -> Self {
        let dt = (1.0 / PHYSICS_HZ) as f32;
        let v_long = velocity.linear.dot(transform.rotation * Vec3::X);
        let a_long = previous.map_or(0.0, |p| (v_long - p.v_long) / ((tick - p.tick) as f32 * dt));
        let mut wheels = [WheelSnapshot::default(); 4];
        for (out, w) in wheels.iter_mut().zip(&vehicle.wheels) {
            let limit = w.state.suspension_force * dt * w.tuning.friction_slip;
            *out = WheelSnapshot {
                contact: w.state.is_in_contact,
                suspension_length: w.state.suspension_length,
                suspension_force: w.state.suspension_force,
                lateral_saturation: if limit > 1e-6 {
                    w.state.side_impulse.abs() / limit
                } else {
                    0.0
                },
            };
        }
        Self {
            tick,
            v_h: velocity.linear.with_y(0.0).length(),
            v_long,
            v_lat: velocity.linear.dot(transform.rotation * Vec3::Z),
            a_long,
            yaw_rate: velocity.angular.dot(transform.rotation * Vec3::Y),
            gear: drive.gear,
            motor: drive.motor,
            brake: vehicle
                .wheels
                .first()
                .map_or(0.0, |w| w.brake / (params.brakes.force_per_wheel * dt)),
            steer: drive.steer,
            wheels,
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub fn to_json(self) -> String {
        // A NaN or infinity would make the page's JSON.parse throw; show 0 instead.
        let fin = |v: f32| if v.is_finite() { v } else { 0.0 };
        let gear = match self.gear {
            Gear::Forward => "D",
            Gear::Reverse => "R",
        };
        let wheels: Vec<String> = self
            .wheels
            .iter()
            .map(|w| {
                format!(
                    r#"{{"contact":{},"susp_len":{:.3},"susp_force":{:.0},"lat_sat":{:.2}}}"#,
                    w.contact,
                    fin(w.suspension_length),
                    fin(w.suspension_force),
                    fin(w.lateral_saturation)
                )
            })
            .collect();
        format!(
            r#"{{"tick":{},"v_h":{:.2},"v_long":{:.2},"v_lat":{:.2},"a_long":{:.2},"yaw_rate":{:.3},"gear":"{}","motor":{:.2},"brake":{:.2},"steer":{:.3},"wheels":[{}]}}"#,
            self.tick,
            fin(self.v_h),
            fin(self.v_long),
            fin(self.v_lat),
            fin(self.a_long),
            fin(self.yaw_rate),
            gear,
            fin(self.motor),
            fin(self.brake),
            fin(self.steer),
            wheels.join(",")
        )
    }
}

#[derive(Resource, Default)]
pub struct Telemetry {
    pub tick: u32,
    pub latest: Option<Snapshot>,
    /// Snapshots handed out so far (the browser check counts them over a window).
    pub emitted: u32,
}

pub fn add(app: &mut App) {
    app.init_resource::<Telemetry>()
        .add_systems(FixedUpdate, emit.after(PhysicsSet::Writeback));
}

fn emit(
    mut telemetry: ResMut<Telemetry>,
    params: Res<VehicleParams>,
    chassis: Single<
        (
            &Transform,
            &Velocity,
            &RayCastVehicleController,
            &DriveState,
        ),
        With<Chassis>,
    >,
) {
    telemetry.tick += 1;
    if !telemetry.tick.is_multiple_of(TICKS_PER_SNAPSHOT) {
        return;
    }
    let (t, v, vehicle, drive) = *chassis;
    let snapshot = Snapshot::capture(
        telemetry.tick,
        telemetry.latest.as_ref(),
        t,
        v,
        vehicle,
        drive,
        &params,
    );
    #[cfg(target_arch = "wasm32")]
    crate::web::report_telemetry(&snapshot.to_json());
    telemetry.latest = Some(snapshot);
    telemetry.emitted += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::*;

    #[test]
    fn snapshot_equals_the_direct_state_of_the_same_tick() {
        let sim = Sim::new().at_speed(8.0);
        let mut app = run_app(&sim, |s| crate::input::VehicleInput {
            throttle: (s.tick % 200 < 100) as u8 as f32,
            steer: 0.5,
            ..default()
        });
        while last_tick(&app) < 7 * HZ {
            app.update();
        }
        let t = app.world().resource::<Telemetry>();
        let snap = t.latest.expect("no snapshot");
        assert_eq!(snap.tick % TICKS_PER_SNAPSHOT, 0);
        let s = samples(&app)[snap.tick as usize - 1];
        println!("telemetry tick {}: {}", snap.tick, snap.to_json());
        let close = |a: f32, b: f32| (a - b).abs() <= 1e-4 * (1.0 + b.abs());
        assert!(
            close(snap.v_h, s.v_h) && close(snap.v_long, s.v_long) && close(snap.v_lat, s.v_lat)
        );
        assert!(
            close(snap.yaw_rate, s.yaw_rate)
                && close(snap.motor, s.motor)
                && close(snap.steer, s.steer)
        );
        assert_eq!(snap.gear, s.gear);
        for i in 0..4 {
            assert!(close(snap.wheels[i].suspension_force, s.susp_force[i]));
            assert!(close(snap.wheels[i].suspension_length, s.susp_len[i]));
            assert_eq!(snap.wheels[i].contact, s.contact[i]);
        }
        // The speed shown is the horizontal one, not Rapier's `current_vehicle_speed`.
        assert!(snap.v_h <= s.linvel.length() + 1e-3);
        let broken = Snapshot {
            v_h: f32::NAN,
            a_long: f32::INFINITY,
            ..snap
        };
        assert!(!broken.to_json().contains("NaN") && !broken.to_json().contains("inf"));
        assert!(snap.to_json().starts_with('{') && snap.to_json().contains(r#""gear":"D""#));
    }

    #[test]
    fn four_snapshots_per_simulated_second() {
        let mut app = run_app(&Sim::new(), idle);
        while last_tick(&app) < 30 * HZ {
            app.update();
        }
        let emitted = app.world().resource::<Telemetry>().emitted;
        let rate = emitted as f32 / (last_tick(&app) as f32 / HZ as f32);
        println!(
            "telemetry: {emitted} snapshots in {} ticks = {rate:.3} Hz",
            last_tick(&app)
        );
        assert!((rate - 4.0).abs() <= 0.4);
    }
}
