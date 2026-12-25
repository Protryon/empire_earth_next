//! The fixture's switches, streams and input events, and the state of the game it may rely on.

use ee_base::input::{system, DeviceEvent};
use ee_base::plat_ui::event::MouseButton;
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

/// Facilities that are present when a command arrives. A menu can have
/// a mouse and a keyboard before any map or physics thread exists.
#[derive(Default)]
pub(super) struct State {
    physics: bool,
    map: bool,
    lock_ready: bool,
    pub mouse: bool,
    keyboard: bool,
    pub ui: bool,
    pub ui_manager: bool,
}

impl State {
    pub(super) fn can_order(&self) -> bool {
        self.mouse && self.physics && self.lock_ready
    }

    pub(super) fn can_drag(&self) -> bool {
        self.mouse && self.keyboard
    }

    pub(super) fn can_select(&self) -> bool {
        self.physics && self.map && self.lock_ready
    }
}

pub(super) fn state(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> State {
    #[cfg(not(test))]
    {
        let (map, lock_ready) = crate::sim_driver::sim_host::world_map_and_lock(sim_world);
        let keyboard = crate::input::input_direct::ui_has_keyboard();
        State {
            physics: fixture_owner.try_physics().is_some(),
            map: map.is_some(),
            lock_ready,
            mouse: fixture_owner.mouse.present(),
            keyboard,
            ui: crate::ui_runtime::ui_objects::ui().is_some(),
            ui_manager: crate::ui_runtime::ui_objects::manager().is_some(),
        }
    }
    #[cfg(test)]
    {
        let _ = (fixture_owner, sim_world);
        State::default()
    }
}

pub(super) fn left_shift(down: bool) {
    system::handle_event(DeviceEvent::Key { scan_code: 0x2a, down }); // DIK_LSHIFT
}

/// A drag goes straight to the game. Read Shift on each transition,
/// including releases after a queued order.
pub(super) fn game_button(button: MouseButton, down: bool) {
    system::handle_event(DeviceEvent::MouseButton {
        button: button.number(),
        down,
        shift: system::keyboard_modifiers() & 1 != 0,
    });
}

/// Give the HUD first refusal, as the window does. Sending a command
/// button press straight to the game would clear the unit selection.
pub(super) fn mouse_button(button: MouseButton, down: bool) {
    use iced_core::mouse::Event;
    let of = ee_iced::events::button(button);
    let event = if down { Event::ButtonPressed(of) } else { Event::ButtonReleased(of) };
    if !crate::iced_ui::offer_mouse(iced_core::Event::Mouse(event)) {
        game_button(button, down);
    }
}

pub fn ui_update() {
    crate::ui_runtime::ui_objects::request_input_update();
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_keep_their_requirements_when_switching_screens() {
        // Include the former lobby bit. Opening a lobby never enables a drag or an order.
        for bits in 0_u8..=255 {
            let s = State {
                physics: bits & 1 != 0,
                map: bits & 2 != 0,
                lock_ready: bits & 4 != 0,
                mouse: bits & 8 != 0,
                keyboard: bits & 16 != 0,
                ui: bits & 32 != 0,
                ui_manager: bits & 128 != 0,
            };
            assert_eq!(s.can_order(), bits & 13 == 13);
            assert_eq!(s.can_drag(), bits & 24 == 24);
            assert_eq!(s.can_select(), bits & 7 == 7);
        }
    }

    #[test]
    fn the_hud_and_window_agree_on_both_physical_buttons() {
        for (button, number, iced) in [
            (MouseButton::Left, 1, iced_core::mouse::Button::Left),
            (MouseButton::Right, 3, iced_core::mouse::Button::Right),
        ] {
            assert_eq!(ee_iced::events::button(button), iced);
            assert_eq!(button.number(), number);
        }
    }
}
