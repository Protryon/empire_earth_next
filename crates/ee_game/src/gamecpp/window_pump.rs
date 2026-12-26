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
    // A lobby event can start the local host. Deliver its input after command
    // drops the world writer.
    super::net::before_local_delivery(|| {
        world_cell.command(|sim_world| {
            let handled = pump_one(sim_world, world_cell);
            #[cfg(not(target_arch = "wasm32"))]
            crate::fixture::lobby::publish_services(sim_world);
            handled
        })
    })
}

#[cfg(not(test))]
fn pump_one(sim_world: &mut ee_sim::World, world_cell: &'static crate::sim_world::WorldCell) -> bool {
    {
        #[cfg(not(target_os = "emscripten"))]
        if crate::lobby::shell::driving() {
            crate::fixture::lobby::pump();
            // The lobby handles its inputs and returns unclaimed game-window events.
            let Some(event) = poll_event() else {
                crate::iced_ui::drive_lobby(None, sim_world, world_cell);
                return false;
            };
            if crate::iced_ui::drive_lobby(Some(&event), sim_world, world_cell) {
                crate::ui_runtime::ui_thread_ffi::window_event(world_cell, &event);
            }
            return true;
        }
        #[cfg(not(target_os = "emscripten"))]
        crate::iced_ui::pump_begin(sim_world);
    }
    let Some(event) = poll_event() else { return false };
    static LOG: OnceLock<bool> = OnceLock::new();
    if *LOG.get_or_init(|| std::env::var_os("EE_WINDOW_EVENT_LOG").is_some()) {
        let ui = crate::ui_runtime::ui_objects::ui().is_some();
        let (width, height) = world_cell.window.client_size().unwrap_or_default();
        let line = log_line(&event, ui, u64::from(width), u64::from(height));
        ee_base::error::debug_out(line.as_bytes());
    }
    let consumed = crate::iced_ui::offer(&event, || {
        let session = super::net::global();
        if !sim_world.world_record.in_cinematic
            || !session.is_multiplayer()
            || !session.is_server()
            || session.is_paused()
        {
            return false;
        }
        // The covered form does not update its keyboard. Send its usual
        // order through the network and let the common tick end the scene.
        crate::ui_host::hud_controls::ev_end_cinematic(sim_world);
        true
    });
    if let Some(input) = device_event(&event, consumed) {
        ee_base::input::system::handle_event(input);
    }
    if consumed {
        return true;
    }
    crate::ui_runtime::ui_thread_ffi::window_event(world_cell, &event);
    true
}

/// Install the game thread's input pump after startup.
#[cfg(not(test))]
pub fn install(world_cell: &'static crate::sim_world::WorldCell) {
    ee_base::ts::set_event_pump(Some(std::rc::Rc::new(move || pump(world_cell))));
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
