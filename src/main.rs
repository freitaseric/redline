//! RL-002: boot do Bevy com chão iluminado. RL-003: medição de frame time (feature `bench`).
//! RL-004: sinais de pronto e de falha para o loader da página.
//! RL-005: spike de física (Rapier, veículo raycast) em `physics`.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy_rapier3d::prelude::RayCastVehicleController;

#[cfg(feature = "bench")]
mod bench;
mod physics;
#[cfg(target_arch = "wasm32")]
mod web;

use physics::{ARENA_HALF, CHASSIS_HALF, Chassis, WALL_HEIGHT, WHEEL_RADIUS};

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
    physics::add_simulation(&mut app);
    app.add_systems(PostStartup, setup)
        .add_systems(Update, (physics::read_keyboard, place_wheels, aim_camera));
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

/// Provisional visuals for the bodies spawned by `physics` (PostStartup: they exist by then).
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    chassis: Single<(Entity, &RayCastVehicleController), With<Chassis>>,
) {
    let size = ARENA_HALF * 2.0;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.35, 0.38))),
    ));
    let wall = materials.add(Color::srgb(0.55, 0.55, 0.6));
    for (x, z, sx, sz) in [
        (ARENA_HALF, 0.0, 1.0, size),
        (-ARENA_HALF, 0.0, 1.0, size),
        (0.0, ARENA_HALF, size, 1.0),
        (0.0, -ARENA_HALF, size, 1.0),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(sx, WALL_HEIGHT, sz))),
            MeshMaterial3d(wall.clone()),
            Transform::from_xyz(x, WALL_HEIGHT * 0.5, z),
        ));
    }
    let (entity, vehicle) = *chassis;
    let tire = meshes.add(Cylinder::new(WHEEL_RADIUS, 0.25));
    let tire_color = materials.add(Color::srgb(0.08, 0.08, 0.08));
    commands.entity(entity).insert((
        Mesh3d(meshes.add(Cuboid::from_size(CHASSIS_HALF * 2.0))),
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

/// Fixed camera position that only turns to keep the car in view (no chase camera: RL-006).
fn aim_camera(
    chassis: Single<&Transform, (With<Chassis>, Without<Camera3d>)>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    camera.look_at(chassis.translation, Vec3::Y);
}
