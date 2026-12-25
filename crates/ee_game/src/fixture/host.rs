//! The fixture's switches, streams and input events, and the state of the game it may rely on.

use std::sync::atomic::{AtomicBool, Ordering};

static CONFIGURED: AtomicBool = AtomicBool::new(false);

/// Marks the fixture host configured (EETestFixtureConfigure calls this, first).
pub fn mark_configured() {
    CONFIGURED.store(true, Ordering::Release);
}

/// A text line to stderr through the C library's stream (the C++ fixture's `fputs(.., stderr)` and `fflush`).
pub fn stderr(text: &str) {
    #[cfg(not(test))]
    crate::sim_driver::stdio::write(crate::sim_driver::stdio::Output::Stderr, text.as_bytes());
    #[cfg(test)]
    eprint!("{text}");
}

/// The process's `exit(code)` (its handlers and the streams' flush run, as the C++ fixture's call).
pub fn exit(code: i32) -> ! {
    crate::game_log::finish();
    std::process::exit(code)
}

/// Fixtures are inactive before configuration and between worlds.
pub(super) fn world_ready() -> bool {
    CONFIGURED.load(Ordering::Acquire) && crate::sim_world::is_lock_ready()
}

pub const EE_FIXTURE_STATE_PHYSICS: i64 = 1;
pub const EE_FIXTURE_STATE_MAP: i64 = 2;
pub const EE_FIXTURE_STATE_LOCK: i64 = 4;
pub const EE_FIXTURE_STATE_MOUSE: i64 = 8;
pub const EE_FIXTURE_STATE_KEYBOARD: i64 = 16;
pub const EE_FIXTURE_STATE_UI: i64 = 32;
pub const EE_FIXTURE_STATE_LOBBY: i64 = 64;
pub const EE_FIXTURE_STATE_UI_MANAGER: i64 = 128;

/// The state bits: 1 session physics, 2 the map, 4 the world's lock, 8 gMouse, 16 gISKeyboard, 32 gUserInterface, 64 the
/// lobby open, 128 registered UI manager (0 in a unit test).
pub fn state(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> i64 {
    #[cfg(not(test))]
    {
        let bit = |on: bool, b: i64| if on { b } else { 0 };
        let (map, lock_ready) = crate::sim_driver::sim_host::world_map_and_lock(sim_world);
        let keyboard = crate::input::input_direct::ui_has_keyboard();
        bit(fixture_owner.try_physics().is_some(), EE_FIXTURE_STATE_PHYSICS)
            | bit(map.is_some(), EE_FIXTURE_STATE_MAP)
            | bit(lock_ready, EE_FIXTURE_STATE_LOCK)
            | bit(fixture_owner.mouse.present(), EE_FIXTURE_STATE_MOUSE)
            | bit(keyboard, EE_FIXTURE_STATE_KEYBOARD)
            | bit(crate::ui_runtime::ui_objects::ui().is_some(), EE_FIXTURE_STATE_UI)
            | bit(crate::lobby::shell::is_open(), EE_FIXTURE_STATE_LOBBY)
            | bit(crate::ui_runtime::ui_objects::manager().is_some(), EE_FIXTURE_STATE_UI_MANAGER)
    }
    #[cfg(test)]
    {
        let _ = (fixture_owner, sim_world);
        0
    }
}

/// The fixture's input event kinds: a key's press and release, a mouse button's, the wheel.
pub const EE_FIXTURE_KEY_DOWN: i64 = 0;
pub const EE_FIXTURE_KEY_UP: i64 = 1;
pub const EE_FIXTURE_MOUSE_DOWN: i64 = 2;
pub const EE_FIXTURE_MOUSE_UP: i64 = 3;
pub const EE_FIXTURE_MOUSE_WHEEL: i64 = 4;

/// A platform event: a key's (its scan code) or a mouse button's (1 left, 3 right).
pub fn input(kind: i64, code: i64) {
    input_event(kind, code, 0.0);
}

/// A mouse button (1 left, 3 right) pressed or released where the pointer is, routed as the window pump does: the top
/// screen first (a button of the HUD), else the game. An event given straight to the game would clear the selection
/// under a command button.
pub fn mouse_button(button: i64, down: bool) {
    use iced_core::mouse::{Button, Event};
    let of = if button == 3 { Button::Right } else { Button::Left };
    let event = if down { Event::ButtonPressed(of) } else { Event::ButtonReleased(of) };
    if !crate::iced_ui::offer_mouse(iced_core::Event::Mouse(event)) {
        input(if down { EE_FIXTURE_MOUSE_DOWN } else { EE_FIXTURE_MOUSE_UP }, button);
    }
}

/// `ISHandleEvent` of a platform event of `kind` (`EE_FIXTURE_KEY_DOWN` ..): a key's scan code, a button, or the
/// wheel's notches (was the C++ host's Input).
pub fn input_event(kind: i64, code: i64, wheel: f32) {
    use ee_base::input::DeviceEvent;
    let event = match kind {
        EE_FIXTURE_KEY_DOWN | EE_FIXTURE_KEY_UP => {
            DeviceEvent::Key { scan_code: code as u32, down: kind == EE_FIXTURE_KEY_DOWN }
        }
        EE_FIXTURE_MOUSE_DOWN | EE_FIXTURE_MOUSE_UP => DeviceEvent::MouseButton {
            button: code as u32,
            down: kind == EE_FIXTURE_MOUSE_DOWN,
            shift: ee_base::input::system::keyboard_modifiers() & 1 != 0,
        },
        EE_FIXTURE_MOUSE_WHEEL => DeviceEvent::MouseWheel(wheel),
        _ => panic!("fixture input event {kind}"),
    };
    ee_base::input::system::handle_event(event);
}

pub fn ui_update() {
    crate::ui_runtime::ui_objects::request_input_update();
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}
