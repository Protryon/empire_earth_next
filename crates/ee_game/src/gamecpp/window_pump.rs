//! Drain one ordered input event on the game thread. The active lobby gets
//! first refusal while it drives the game window. The winit thread owns Win32 messages.

#[cfg(not(test))]
use std::sync::OnceLock;

use ee_base::plat_ui::event::Event;

#[cfg(not(test))]
use ee_base::plat_winit::poll_event;

/// The log line of an event (`EE_WINDOW_EVENT_LOG`): the event as `Debug` prints it, whether the UI is up and
/// the window's client size.
pub fn log_line(event: &Event, ui: bool, width: u64, height: u64) -> String {
    format!("EE-WINDOW-EVENT {event:?} ui {} window {width}x{height}\n", i32::from(ui))
}

/// A HUD shortcut can open an iced dialog between key down and key up. Release
/// the original device key even when the dialog owns the release. The device
/// ignores key ups for keys it never received.
fn device_event(event: &Event, consumed: bool) -> Option<ee_base::input::DeviceEvent> {
    if consumed && !matches!(event, Event::KeyUp(_)) {
        return None;
    }
    ee_base::input::DeviceEvent::from_window_event(event)
}

/// The pump: one window event handled (true), or none waiting (false).
#[cfg(not(test))]
fn pump(world_cell: &'static crate::sim_world::WorldCell) -> bool {
    // Window creation can dispatch synchronously inside a world edit. Do not
    // consume the event until the outer command has released its borrow.
    if !world_cell.can_pump_events() {
        return false;
    }
    struct Relock<'a>(Option<&'a ee_base::ts::ReentrantMutex>, u32);
    impl Drop for Relock<'_> {
        fn drop(&mut self) {
            let Some(section) = self.0.filter(|_| self.1 != 0) else { return };
            // A shutdown callback can unregister the thread while its object is kept: relock only the
            // registered thread's message lock.
            let Some(current) = ee_base::ts::SCHEDULER.current() else { return };
            if std::ptr::eq(section, current.message_lock()) {
                section.reenter(self.1);
            }
        }
    }
    // Keep the registered thread alive across callbacks. Temporarily release
    // its message lock so the pump can acquire the world outside that lock.
    let thread = ee_base::ts::SCHEDULER.current();
    let section = thread.as_ref().map(|t| t.message_lock());
    let depth = section.map_or(0, ee_base::ts::ReentrantMutex::leave_all);
    let _relock = Relock(section, depth);
    // A lobby event can start the local host. Deliver its input after command
    // drops the world writer, before reacquiring the thread message lock.
    super::net::before_local_delivery(|| {
        world_cell.command(|sim_world| {
            let handled = pump_one(sim_world, world_cell);
            crate::fixture::lobby::publish_services();
            handled
        })
    })
}

#[cfg(not(test))]
fn pump_one(sim_world: &mut ee_sim::World, world_cell: &'static crate::sim_world::WorldCell) -> bool {
    {
        if crate::lobby::shell::driving() {
            crate::fixture::lobby::pump();
            // The lobby handles its inputs and returns unclaimed game-window events.
            let Some(event) = poll_event() else {
                crate::iced_ui::drive_lobby(None, sim_world, world_cell);
                return false;
            };
            if crate::iced_ui::drive_lobby(Some(&event), sim_world, world_cell) {
                crate::ui_runtime::ui_thread_ffi::window_event(&world_cell.ui.window, &event);
            }
            return true;
        }
        crate::iced_ui::pump_begin(sim_world);
    }
    let Some(event) = poll_event() else { return false };
    static LOG: OnceLock<bool> = OnceLock::new();
    if *LOG.get_or_init(|| std::env::var_os("EE_WINDOW_EVENT_LOG").is_some()) {
        let ui = crate::ui_runtime::ui_objects::ui().is_some();
        let window = crate::ui_host::obj_direct::game_window();
        let (width, height) = ee_render::ge::smallobj::window_client_size(window).unwrap_or_default();
        let line = log_line(&event, ui, u64::from(width), u64::from(height));
        ee_base::error::debug_out(line.as_bytes());
    }
    let consumed = crate::iced_ui::offer(&event);
    if let Some(input) = device_event(&event, consumed) {
        ee_base::input::system::handle_event(input);
    }
    if consumed {
        return true;
    }
    crate::ui_runtime::ui_thread_ffi::window_event(&world_cell.ui.window, &event);
    true
}

/// Install the game thread's input pump after startup.
#[cfg(not(test))]
pub fn install(world_cell: &'static crate::sim_world::WorldCell) {
    ee_base::ts::set_event_pump(Some(std::sync::Arc::new(move || pump(world_cell))));
}

/// The tests' set-up: no window.
#[cfg(test)]
pub fn install(_: &'static crate::sim_world::WorldCell) {}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::plat_ui::event::{KeyEvent, Modifiers};

    #[test]
    fn chat_releases_the_hud_shortcut_without_forwarding_typing() {
        use ee_base::input::DeviceEvent;
        let enter = KeyEvent { scan_code: 28, virtual_key: 13, modifiers: Modifiers::empty(), repeat: false };
        assert_eq!(device_event(&Event::KeyDown(enter), false), Some(DeviceEvent::Key { scan_code: 28, down: true }));
        assert_eq!(device_event(&Event::KeyUp(enter), true), Some(DeviceEvent::Key { scan_code: 28, down: false }));
        assert_eq!(device_event(&Event::KeyDown(enter), true), None);
    }

    #[test]
    fn the_log_line_reads_the_event() {
        let key = KeyEvent { scan_code: 30, virtual_key: 65, modifiers: Modifiers::empty(), repeat: false };
        assert_eq!(
            log_line(&Event::KeyDown(key), true, 1024, 768),
            "EE-WINDOW-EVENT KeyDown(KeyEvent { scan_code: 30, virtual_key: 65, modifiers: Modifiers(), repeat: false }) \
             ui 1 window 1024x768\n"
        );
        assert_eq!(
            log_line(&Event::Text("hi\0".into()), false, 0, 0),
            "EE-WINDOW-EVENT Text(\"hi\\0\") ui 0 window 0x0\n"
        );
    }
}
