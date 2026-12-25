//! The game window's events on the game thread (`EEUserInterface::HandleEvent`): closing, minimising and the focus.
//! The keyboard and the committed text go to iced in the window pump.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use ee_base::plat_ui::event::Event;

/// What a window event reads and changes, asked in the original's order.
pub trait WindowHost {
    fn lobby_shown(&mut self) -> bool;
    fn lobby_open(&mut self) -> bool;
    fn shut_lobby_down(&mut self);

    /// `gUserInterface != NULL`.
    fn has_interface(&mut self) -> bool;
    /// `gUserInterface->mIsQuitting`.
    fn quitting(&mut self) -> bool;
    /// The quit message to the UI thread.
    fn post_quit(&mut self);

    fn has_conductor(&mut self) -> bool;
    /// 0 without a conductor.
    fn music_volume(&mut self) -> f32;
    fn set_music_volume(&mut self, volume: f32);
    fn has_sound(&mut self) -> bool;
    /// 0 without a sound manager.
    fn master_volume(&mut self) -> f32;
    fn set_master_volume(&mut self, volume: f32);
    fn set_muted(&mut self, muted: bool);
    /// The "Mute in Background" setting.
    fn mutes_in_background(&mut self) -> bool;

    fn has_keyboard(&mut self) -> bool;
    fn resume_keyboard(&mut self);
    fn suspend_keyboard(&mut self);
    fn has_mouse(&mut self) -> bool;
    fn resume_mouse(&mut self);
    fn suspend_mouse(&mut self);

    fn has_window(&mut self) -> bool;
    fn has_window_and_mouse(&mut self) -> bool;
    /// The pointer to a place in the window: false, and no move, for one outside it.
    fn place_mouse(&mut self, at: [i32; 2]) -> bool;
    /// The pointer to the window's centre.
    fn center_mouse(&mut self);
    fn full_screen(&mut self) -> bool;
    /// This player is in a game with other people, or in its room.
    fn others_play(&mut self) -> bool;
    fn post_goodbye(&mut self);
    fn minimize(&mut self);
}

/// The volumes to put back when the window is shown again. A host call may come back here, so no lock is held across
/// one.
#[derive(Debug, Default)]
pub struct WindowState {
    /// The volumes were read (the function statics' initialisation at the first event).
    started: AtomicBool,
    /// The volumes from before the window was minimised (f32 bits).
    master_volume: AtomicU32,
    music_volume: AtomicU32,
    minimized: AtomicBool,
}

/// `EEUserInterface::HandleEvent`: one game window event.
pub fn handle_event(h: &mut impl WindowHost, state: &WindowState, event: &Event) {
    if !state.started.load(Relaxed) {
        state.master_volume.store(h.master_volume().to_bits(), Relaxed);
        state.music_volume.store(h.music_volume().to_bits(), Relaxed);
        state.started.store(true, Relaxed);
    }
    // while the lobby is shown it owns the event loop and passes these on (EELobbyForwardEvent)
    if h.lobby_shown() && !matches!(event, Event::Minimized | Event::Restored | Event::Resized { .. } | Event::Close) {
        return;
    }
    match event {
        Event::Close if h.others_play() && h.has_interface() => h.post_goodbye(),
        Event::Close => {
            // a shown lobby closes its own window (the event came through it); shut a hidden one down here
            if h.lobby_open() && !h.lobby_shown() {
                h.shut_lobby_down();
            }
            if h.has_interface() {
                h.post_quit();
            }
        }
        Event::Minimized => {
            if !state.minimized.load(Relaxed) {
                if h.has_conductor() {
                    state.music_volume.store(h.music_volume().to_bits(), Relaxed);
                    h.set_music_volume(0.0);
                }
                if h.has_sound() {
                    state.master_volume.store(h.master_volume().to_bits(), Relaxed);
                    h.set_master_volume(0.0);
                }
                state.minimized.store(true, Relaxed);
            }
        }
        Event::Restored => {
            if state.minimized.load(Relaxed) {
                if h.has_conductor() {
                    h.set_music_volume(f32::from_bits(state.music_volume.load(Relaxed)));
                }
                if h.has_sound() {
                    h.set_master_volume(f32::from_bits(state.master_volume.load(Relaxed)));
                }
                state.minimized.store(false, Relaxed);
            }
        }
        Event::FocusGained { pointer } => {
            h.set_muted(false);
            if h.has_keyboard() {
                h.resume_keyboard();
            }
            if h.has_mouse() {
                h.resume_mouse();
            }
            // the pointer goes on from the system's, which the player sees: the click that gives the focus acts there
            if h.has_window_and_mouse() && !pointer.is_some_and(|at| h.place_mouse(at)) {
                h.center_mouse();
            }
        }
        Event::PointerPlaced(at) => {
            if h.has_window_and_mouse() {
                h.place_mouse(*at);
            }
        }
        Event::FocusLost => {
            if h.mutes_in_background() {
                h.set_muted(true);
            }
            // a windowed game stays on screen in the background (the original's full screen minimised)
            if h.has_interface() && !h.quitting() && h.has_window() && h.full_screen() {
                h.minimize();
            }
            if h.has_keyboard() {
                h.suspend_keyboard();
            }
            if h.has_mouse() {
                h.suspend_mouse();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
