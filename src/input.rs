//! RL-006: keyboard to abstract driver intent. Focus loss is handled by Bevy (`KeyboardFocusLost`
//! releases every key, E18); whether the browser delivers it is verified in the browser (RL006-05).

use bevy::prelude::*;

/// Driver intent for the next physics ticks. `throttle` and `brake` in 0..=1, `steer` in -1..=1
/// (positive turns left).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
}

/// WASD or arrows. W/Up throttle, S/Down brake and reverse, A/Left and D/Right steer.
pub fn read_keyboard(keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<VehicleInput>) {
    let any = |a, b| keys.pressed(a) || keys.pressed(b);
    let axis = |on: bool| if on { 1.0 } else { 0.0 };
    input.throttle = axis(any(KeyCode::KeyW, KeyCode::ArrowUp));
    input.brake = axis(any(KeyCode::KeyS, KeyCode::ArrowDown));
    input.steer = axis(any(KeyCode::KeyA, KeyCode::ArrowLeft))
        - axis(any(KeyCode::KeyD, KeyCode::ArrowRight));
}
