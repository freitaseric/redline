//! RL-002: boot do Bevy com chão iluminado. RL-003: medição de frame time (feature `bench`).
//! RL-004: sinais de pronto e de falha para o loader da página.
//! RL-005: física (Rapier). RL-006: veículo, entrada, pista de testes.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy_rapier3d::prelude::RayCastVehicleController;

#[cfg(feature = "bench")]
mod bench;
#[cfg(test)]
mod experiments;
mod input;
mod physics;
#[cfg(test)]
mod testkit;
mod track;
mod vehicle;
#[cfg(target_arch = "wasm32")]
mod web;

use physics::Chassis;
use vehicle::VehicleParams;

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "REDLINE".into(),
            canvas: Some("#game".into()),
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }));
    physics::add_simulation(&mut app, VehicleParams::prototype());
    app.add_systems(PostStartup, setup)
        .add_systems(Update, (input::read_keyboard, place_wheels, follow_camera));
    #[cfg(feature = "bench")]
    bench::add(&mut app);
    #[cfg(target_arch = "wasm32")]
    {
        web::report_failures(&mut app);
        app.add_systems(Update, web::report_ready);
    }
    app.run();
}

/// Index of the wheel a visual follows.
#[derive(Component)]
struct WheelVisual(usize);

/// Provisional visuals for the track and the vehicle (PostStartup: the bodies exist by then).
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    params: Res<VehicleParams>,
    chassis: Single<(Entity, &RayCastVehicleController), With<Chassis>>,
) {
    let colors = |kind| match kind {
        track::Kind::Floor => Color::srgb(0.35, 0.35, 0.38),
        track::Kind::Barrier => Color::srgb(0.75, 0.6, 0.15),
        track::Kind::Obstacle => Color::srgb(0.9, 0.4, 0.1),
        track::Kind::Marking => Color::srgb(0.9, 0.9, 0.9),
    };
    for piece in track::pieces() {
        let mesh = match piece.shape {
            track::Shape::Cuboid(h) => meshes.add(Cuboid::from_size(h * 2.0)),
            track::Shape::Cylinder {
                radius,
                half_height,
            } => meshes.add(Cylinder::new(radius, half_height * 2.0)),
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(colors(piece.kind))),
            piece.transform,
        ));
    }
    let (entity, vehicle) = *chassis;
    let [hx, hy, hz] = params.chassis.half_extents;
    let tire = meshes.add(Cylinder::new(params.wheels.radius, 0.25));
    let tire_color = materials.add(Color::srgb(0.08, 0.08, 0.08));
    commands.entity(entity).insert((
        Mesh3d(meshes.add(Cuboid::new(hx * 2.0, hy * 2.0, hz * 2.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.85, 0.1, 0.1))),
    ));
    for i in 0..vehicle.wheels.len() {
        commands.entity(entity).with_child((
            WheelVisual(i),
            Transform::default(),
            Visibility::default(),
            // The cylinder's axis is Y; the axle is Z.
            children![(
                Mesh3d(tire.clone()),
                MeshMaterial3d(tire_color.clone()),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            )],
        ));
    }
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        // The default tonemapper needs the LUT textures (tonemapping_luts + ktx2 + zstd).
        Tonemapping::Reinhard,
        Transform::from_xyz(-12.0, 14.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn place_wheels(
    vehicle: Single<&RayCastVehicleController, With<Chassis>>,
    mut wheels: Query<(&WheelVisual, &mut Transform)>,
) {
    for (visual, mut transform) in &mut wheels {
        *transform = vehicle.wheels[visual.0].local_transform();
    }
}

/// Phase 1 stopgap, not the chase camera (phase 2): a fixed world offset that keeps the car in
/// view over the whole track. No smoothing, so it carries every physics step as-is.
fn follow_camera(
    chassis: Single<&Transform, (With<Chassis>, Without<Camera3d>)>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    camera.translation = chassis.translation + Vec3::new(-12.0, 14.0, 22.0);
    camera.look_at(chassis.translation, Vec3::Y);
}
