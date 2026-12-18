//! RL-006: keyboard to abstract driver intent. Focus loss is handled by Bevy (`KeyboardFocusLost`
//! releases every key, E18); whether the browser delivers it is verified in the browser (RL006-05).
//! RL-008: gamepads too (D-13). Browsers may keep reporting them without focus, so it is checked here.

use bevy::prelude::*;

/// Driver intent for the next physics ticks. `throttle` and `brake` in 0..=1, `steer` in -1..=1
/// (positive turns left).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
}

/// Keyboard (WASD or arrows) and gamepads (RT throttle, LT brake and reverse, left stick steers).
/// The strongest command of each axis wins, so an idle device never cancels the other. A gamepad that
/// disconnects loses its `Gamepad` component, so its commands drop to zero.
pub fn read_devices(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    windows: Query<&Window>,
    mut input: ResMut<VehicleInput>,
) {
    let any = |a, b| keys.pressed(a) || keys.pressed(b);
    let axis = |on: bool| if on { 1.0 } else { 0.0 };
    let mut next = VehicleInput {
        throttle: axis(any(KeyCode::KeyW, KeyCode::ArrowUp)),
        brake: axis(any(KeyCode::KeyS, KeyCode::ArrowDown)),
        steer: axis(any(KeyCode::KeyA, KeyCode::ArrowLeft))
            - axis(any(KeyCode::KeyD, KeyCode::ArrowRight)),
    };
    let focused = windows.iter().any(|window| window.focused);
    for pad in pads.iter().filter(|_| focused) {
        let trigger = |button: GamepadButton| pad.get(button).unwrap_or(0.0);
        next.throttle = next.throttle.max(trigger(GamepadButton::RightTrigger2));
        next.brake = next.brake.max(trigger(GamepadButton::LeftTrigger2));
        // The stick is positive to the right, the vehicle to the left.
        let steer = -pad.left_stick().x;
        if steer.abs() > next.steer.abs() {
            next.steer = steer;
        }
    }
    *input = next;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::input::gamepad::*;

    #[test]
    fn gamepad_drives_and_releases_on_disconnect() {
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .init_resource::<VehicleInput>()
            .add_systems(Update, read_devices);
        let window = app.world_mut().spawn(Window::default()).id();
        let pad = app.world_mut().spawn_empty().id();
        let connect = |app: &mut App, connection| {
            app.world_mut()
                .write_message(GamepadConnectionEvent::new(pad, connection));
            app.update();
            app.update();
            *app.world().resource::<VehicleInput>()
        };
        let connected = || GamepadConnection::Connected {
            name: "test".into(),
            vendor_id: None,
            product_id: None,
        };
        assert_eq!(connect(&mut app, connected()), VehicleInput::default());

        let button = |b, v| RawGamepadEvent::from(RawGamepadButtonChangedEvent::new(pad, b, v));
        let stick = |v| {
            RawGamepadEvent::from(RawGamepadAxisChangedEvent::new(
                pad,
                GamepadAxis::LeftStickX,
                v,
            ))
        };
        for event in [
            button(GamepadButton::RightTrigger2, 0.5),
            button(GamepadButton::LeftTrigger2, 1.0),
            stick(1.0),
        ] {
            app.world_mut().write_message(event);
        }
        app.update();
        let input = *app.world().resource::<VehicleInput>();
        assert!((input.throttle - 0.5).abs() < 0.06, "{input:?}");
        assert_eq!((input.brake, input.steer), (1.0, -1.0));

        // Without focus the held commands stop; they come back with it.
        for (focused, expected) in [(false, VehicleInput::default()), (true, input)] {
            app.world_mut().get_mut::<Window>(window).unwrap().focused = focused;
            app.update();
            assert_eq!(*app.world().resource::<VehicleInput>(), expected);
        }

        // A released key does not cancel the stick, and a pressed one beats a partial command.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        let input = *app.world().resource::<VehicleInput>();
        assert_eq!((input.throttle, input.steer), (1.0, -1.0));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);

        assert_eq!(
            connect(&mut app, GamepadConnection::Disconnected),
            VehicleInput::default()
        );
        // Reconnecting starts from neutral, not from the last values.
        assert_eq!(connect(&mut app, connected()), VehicleInput::default());
    }
}
