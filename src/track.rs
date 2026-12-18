//! RL-006 test track: primitive shapes only, used for both colliders and provisional visuals.
//! Layout (m): floor x -20..120, z -40..40. Acceleration straight along +X from the origin
//! (marks every 10 m up to 100 m), skidpad ring of radius 15 centred at (60, -22), five slalom
//! cones at z = 15, a 0.1 m step plate and an 8 degree ramp hump on the lane z = 30, barriers around.

use bevy::prelude::*;
use bevy_rapier3d::prelude::*;

pub const X_MIN: f32 = -20.0;
pub const X_MAX: f32 = 120.0;
pub const Z_MAX: f32 = 40.0;
pub const BARRIER_HEIGHT: f32 = 1.2;
pub const SKIDPAD_CENTER: Vec3 = Vec3::new(60.0, 0.0, -22.0);
pub const SKIDPAD_RADIUS: f32 = 15.0;
pub const RAMP_ANGLE_DEG: f32 = 8.0;
/// Start of the 8 degree hump on the lane z = 30 (low end of the up slope).
pub const RAMP_START_X: f32 = 64.0;
pub const RAMP_LANE_Z: f32 = 30.0;
pub const STEP_CENTER: Vec3 = Vec3::new(30.0, 0.05, 30.0);

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Half extents.
    Cuboid(Vec3),
    Cylinder {
        radius: f32,
        half_height: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Floor,
    Barrier,
    Obstacle,
    /// Visual only, no collider.
    Marking,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub shape: Shape,
    pub transform: Transform,
}

fn cuboid(kind: Kind, half: Vec3, transform: Transform) -> Piece {
    Piece {
        kind,
        shape: Shape::Cuboid(half),
        transform,
    }
}

pub fn pieces() -> Vec<Piece> {
    let mut out = vec![cuboid(
        Kind::Floor,
        Vec3::new((X_MAX - X_MIN) / 2.0, 0.1, Z_MAX),
        Transform::from_xyz((X_MAX + X_MIN) / 2.0, -0.1, 0.0),
    )];
    // Barriers: 1 m thick, inner faces exactly on the floor edge (x = X_MAX is the +X face).
    let (cx, hx) = ((X_MAX + X_MIN) / 2.0, (X_MAX - X_MIN) / 2.0 + 1.0);
    let h = BARRIER_HEIGHT / 2.0;
    for (x, z, hx, hz) in [
        (X_MAX + 0.5, 0.0, 0.5, Z_MAX + 1.0),
        (X_MIN - 0.5, 0.0, 0.5, Z_MAX + 1.0),
        (cx, Z_MAX + 0.5, hx, 0.5),
        (cx, -Z_MAX - 0.5, hx, 0.5),
    ] {
        out.push(cuboid(
            Kind::Barrier,
            Vec3::new(hx, h, hz),
            Transform::from_xyz(x, h, z),
        ));
    }
    for i in 0..=10 {
        out.push(cuboid(
            Kind::Marking,
            Vec3::new(0.15, 0.005, 3.0),
            Transform::from_xyz(10.0 * i as f32, 0.005, 0.0),
        ));
    }
    for i in 0..16 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU;
        let at = SKIDPAD_CENTER + Vec3::new(a.cos(), 0.0, a.sin()) * SKIDPAD_RADIUS;
        out.push(cuboid(
            Kind::Marking,
            Vec3::new(2.8, 0.005, 0.15),
            Transform::from_translation(at + Vec3::Y * 0.005)
                .with_rotation(Quat::from_rotation_y(-a)),
        ));
    }
    for i in 0..5 {
        out.push(Piece {
            kind: Kind::Obstacle,
            shape: Shape::Cylinder {
                radius: 0.3,
                half_height: 0.4,
            },
            transform: Transform::from_xyz(10.0 + 12.0 * i as f32, 0.4, 15.0),
        });
    }
    out.push(cuboid(
        Kind::Obstacle,
        Vec3::new(4.0, 0.05, 3.0),
        Transform::from_translation(STEP_CENTER),
    ));
    // Hump: two slabs of half length 3 and half thickness 0.15 meeting at the peak.
    let (theta, half_len, half_thick) = (RAMP_ANGLE_DEG.to_radians(), 3.0_f32, 0.15_f32);
    let yc = half_len * theta.sin() - half_thick * theta.cos();
    let up_x = RAMP_START_X + half_len * theta.cos();
    let down_x = up_x + 2.0 * half_len * theta.cos() - 2.0 * half_thick * theta.sin();
    for (x, angle) in [(up_x, theta), (down_x, -theta)] {
        out.push(cuboid(
            Kind::Obstacle,
            Vec3::new(half_len, half_thick, 3.0),
            Transform::from_xyz(x, yc, RAMP_LANE_Z).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }
    out
}

pub fn spawn_colliders(mut commands: Commands) {
    for piece in pieces().into_iter().filter(|p| p.kind != Kind::Marking) {
        let collider = match piece.shape {
            Shape::Cuboid(h) => Collider::cuboid(h.x, h.y, h.z),
            Shape::Cylinder {
                radius,
                half_height,
            } => Collider::cylinder(half_height, radius),
        };
        commands.spawn((
            Name::new("track"),
            RigidBody::Fixed,
            collider,
            piece.transform,
        ));
    }
}
