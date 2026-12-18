//! RL-002: boot do Bevy com cubo e chão iluminados. RL-003: medição de frame time (feature `bench`).
//! RL-004: sinais de pronto e de falha para o loader da página.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

#[cfg(feature = "bench")]
mod bench;
#[cfg(target_arch = "wasm32")]
mod web;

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
    }))
    .add_systems(Startup, setup);
    #[cfg(feature = "bench")]
    app.add_systems(Update, bench::record_frames);
    #[cfg(target_arch = "wasm32")]
    {
        web::report_failures(&mut app);
        app.add_systems(Update, web::report_ready);
    }
    app.run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(10.0, 10.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.35, 0.38))),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(materials.add(Color::srgb(0.85, 0.1, 0.1))),
        Transform::from_xyz(0.0, 0.5, 0.0),
    ));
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
        Transform::from_xyz(-3.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
