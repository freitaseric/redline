//! RL-006 phase 2: chase camera. Exponential smoothing of the focus point and of the heading,
//! stepped once per fixed physics tick, so the path is the same at any frame rate (it depends only on
//! the tick sequence) and the camera moves in lockstep with the car. It follows the chassis heading,
//! which does not change with the gear: reversing never flips the view. No physics interpolation (D-06).

use crate::physics::{Chassis, PHYSICS_HZ};
use bevy::prelude::*;

/// Distance behind the focus along the heading, height above it, and where the camera looks.
pub const BACK: f32 = 9.0;
pub const HEIGHT: f32 = 3.5;
pub const LOOK_UP: f32 = 1.0;
/// Smoothing rates (1/s): the focus catches up faster than the heading.
pub const POS_RATE: f32 = 6.0;
pub const YAW_RATE: f32 = 3.5;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ChaseCamera {
    pub focus: Vec3,
    /// Heading about +Y (0 faces +X; positive turns toward -Z).
    pub yaw: f32,
    pub ready: bool,
}

/// Fraction of the gap closed in `dt` at `rate`: exact for a constant target at any frame length.
fn blend(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Heading of a rotation's forward axis (+X) on the ground plane; `None` when it points up or down.
pub fn heading(rotation: Quat) -> Option<f32> {
    let f = rotation * Vec3::X;
    (f.x * f.x + f.z * f.z > 1e-4).then(|| (-f.z).atan2(f.x))
}

impl ChaseCamera {
    pub fn step(&mut self, target: Vec3, target_yaw: Option<f32>, dt: f32) {
        if !self.ready {
            *self = Self {
                focus: target,
                yaw: target_yaw.unwrap_or(0.0),
                ready: true,
            };
            return;
        }
        self.focus += (target - self.focus) * blend(POS_RATE, dt);
        if let Some(yaw) = target_yaw {
            self.yaw = wrap(self.yaw + wrap(yaw - self.yaw) * blend(YAW_RATE, dt));
        }
    }

    pub fn transform(&self) -> Transform {
        let back = Quat::from_rotation_y(self.yaw) * Vec3::NEG_X * BACK;
        Transform::from_translation(self.focus + back + Vec3::Y * HEIGHT)
            .looking_at(self.focus + Vec3::Y * LOOK_UP, Vec3::Y)
    }
}

/// `FixedUpdate`, after Rapier writes the pose back: steps the rig and places the camera.
pub fn follow_chassis(
    chassis: Single<&Transform, (With<Chassis>, Without<ChaseCamera>)>,
    mut camera: Single<(&mut ChaseCamera, &mut Transform), Without<Chassis>>,
) {
    let (rig, transform) = &mut *camera;
    rig.step(
        chassis.translation,
        heading(chassis.rotation),
        (1.0 / PHYSICS_HZ) as f32,
    );
    **transform = rig.transform();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_wraps_the_short_way_and_ignores_vertical() {
        let mut rig = ChaseCamera {
            yaw: 3.0,
            focus: Vec3::ZERO,
            ready: true,
        };
        rig.step(Vec3::ZERO, Some(-3.0), 10.0);
        // From +3.0 to -3.0 rad the short way crosses pi, so yaw stays near +/-pi, not near 0.
        assert!(rig.yaw.abs() > 2.9, "{}", rig.yaw);
        assert_eq!(
            heading(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            None
        );
        let yaw = heading(Quat::from_rotation_y(0.7)).unwrap();
        assert!((yaw - 0.7).abs() < 1e-5);
    }
}
