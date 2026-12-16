//! Drain one ordered input event on the game thread. The active WON lobby gets
//! first refusal while it drives the game window. Outside the lobby a wake
//! event only interrupts the wait. The winit thread owns Win32 messages.

#[cfg(not(test))]
use std::sync::OnceLock;

#[cfg(not(test))]
use ee_base::plat_ui::event::PLAT_EVENT_WAKE;
use ee_base::plat_ui::event::{PlatInputEvent, PLAT_EVENT_TEXT};

#[cfg(not(test))]
use ee_base::plat_winit::exports::PlatWindowPollEvent;

/// The log line of an event (the C++'s `"EE-WINDOW-EVENT %u (key %u/%u, text '%s') ui %d window %lux%lu\n"`).
pub fn log_line(event: &PlatInputEvent, ui: bool, width: u64, height: u64) -> String {
    let key = event.data.key();
    let text = if event.event_type == PLAT_EVENT_TEXT {
        let payload = event.data.text();
        let bytes = &payload.text;
        let n = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..n]).into_owned()
    } else {
        String::new()
    };
    format!(
        "EE-WINDOW-EVENT {} (key {}/{}, text '{}') ui {} window {}x{}\n",
        event.event_type,
        key.scan_code,
        key.virtual_key,
        text,
        i32::from(ui),
        width,
        height
    )
}

/// The pump: one window event handled (true), or none waiting (false).
#[cfg(not(test))]
pub fn pump() -> bool {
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
    let mut event = PlatInputEvent::zeroed();
    // Keep the registered thread alive across callbacks. Temporarily release
    // its message lock so the pump can acquire the world outside that lock.
    let thread = ee_base::ts::SCHEDULER.current();
    let section = thread.as_ref().map(|t| t.message_lock());
    let depth = section.map_or(0, ee_base::ts::ReentrantMutex::leave_all);
    {
        let _relock = Relock(section, depth);
        if ee_won_lobby::lobbyrun::driving() {
            crate::fixture::lobby::pump();
            // The lobby handles its inputs and returns unclaimed game-window events.
            if PlatWindowPollEvent(&mut event) == 0 {
                crate::iced_ui::drive_lobby(None);
                return false;
            }
            let (key, mouse, text) = (event.data.key(), event.data.mouse(), event.data.text());
            if crate::iced_ui::drive_lobby(Some(crate::iced_ui::PumpedEvent {
                input: &event,
                key: &key,
                mouse: &mouse,
                text: &text,
            })) {
                crate::screens::ui_thread_ffi::ee_screens_ui_event(event.event_type);
            }
            return true;
        }
        crate::iced_ui::pump_begin();
    }
    if PlatWindowPollEvent(&mut event) == 0 {
        return false;
    }
    if event.event_type == PLAT_EVENT_WAKE {
        return true;
    }
    static LOG: OnceLock<bool> = OnceLock::new();
    if *LOG.get_or_init(|| std::env::var_os("EE_WINDOW_EVENT_LOG").is_some()) {
        let ui = super::globals::have!(gUserInterface);
        let window = super::globals::get!(gGameWindow) as usize;
        let (width, height) = ee_render::ge::smallobj::window_client_size(window).unwrap_or_default();
        let line = log_line(&event, ui, u64::from(width), u64::from(height)).replace('\0', "");
        ee_base::error::debug_out(line.as_bytes());
    }
    let (key, mouse, text) = (event.data.key(), event.data.mouse(), event.data.text());
    if crate::iced_ui::offer(event.event_type, &key, &mouse, &text) {
        // an iced screen's (its buttons and wheel, and keys while one of its text inputs has the focus; the
        // pointer's moves stay the game's)
        return true;
    }
    ee_base::input::ffi::ee_input_handle_event(
        event.event_type,
        key.scan_code,
        mouse.delta_x,
        mouse.delta_y,
        mouse.button,
        mouse.wheel,
    );
    crate::screens::ui_thread_ffi::ee_screens_ui_event(event.event_type);
    true
}

/// Install the game thread's input pump after startup.
#[cfg(not(test))]
pub fn install() {
    ee_base::ts::set_event_pump(Some(pump));
}

/// The tests' set-up: no window.
#[cfg(test)]
pub fn install() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_line_is_the_cs_format() {
        let mut e = PlatInputEvent::zeroed();
        e.event_type = 3;
        e.data =
            ee_base::plat_ui::event::PlatKeyData { scan_code: 30, virtual_key: 65, modifiers: 0, repeat: 0 }.into();
        assert_eq!(log_line(&e, true, 1024, 768), "EE-WINDOW-EVENT 3 (key 30/65, text '') ui 1 window 1024x768\n");
        let mut t = PlatInputEvent::zeroed();
        t.event_type = PLAT_EVENT_TEXT;
        let mut text = [0u8; 64];
        text[..2].copy_from_slice(b"hi");
        t.data = ee_base::plat_ui::event::PlatTextData { text, cursor: 0, length: 2 }.into();
        assert!(log_line(&t, false, 0, 0).contains("text 'hi') ui 0 window 0x0"));
    }
}
