//! Physics world: Rapier in `FixedUpdate` at 64 Hz (D-06), vehicle and track systems wired in.
//! The vehicle itself lives in `vehicle`, its parameters in `data/vehicle_prototype.ron` (D-23).

use crate::input::VehicleInput;
use crate::track;
use crate::vehicle::{self, VehicleParams};
use bevy::prelude::*;
use bevy_rapier3d::prelude::*;

/// Fixed physics rate. `Time<Fixed>` and Rapier's `TimestepMode` both derive from it (D-06).
pub const PHYSICS_HZ: f64 = 64.0;

#[derive(Component)]
pub struct Chassis;

/// Physics configuration, vehicle and test track, without rendering: shared by the game and tests.
pub fn add_simulation(app: &mut App, params: VehicleParams) {
    let dt = (1.0 / PHYSICS_HZ) as f32;
    app.insert_resource(Time::<Fixed>::from_hz(PHYSICS_HZ))
        // Before the plugin, which only inits it and warns if it is not Fixed in FixedUpdate.
        .insert_resource(TimestepMode::Fixed { dt, substeps: 1 })
        .add_plugins(RapierPhysicsPlugin::<NoUserData>::default().in_fixed_schedule())
        .insert_resource(params)
        .init_resource::<VehicleInput>()
        .add_systems(Startup, (track::spawn_colliders, vehicle::spawn_vehicle))
        .add_systems(
            FixedUpdate,
            vehicle::apply_input.before(PhysicsSet::SyncBackend),
        );
}
