//! The loading splash screen (Empire Earth.cpp's EEStartScreen, game core round 10): in full screen, a thread
//! ("StartScreenMainThread") shows the splash bitmap (resource 0x70) in a popup window centred on the desktop, pumps
//! its messages until told to quit, and the start-up waits until the window has painted once. Win32 only: elsewhere
//! there is no splash window (PORT.md step 4).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ee_base::random::float_to_long;

/// The window's top-left corner: the desktop's centre less half the bitmap, each half `UMFloatToLong`'d (as the
/// C++'s `int * 0.5f`).
pub fn start_screen_origin(desktop_width: i32, desktop_height: i32, width: i32, height: i32) -> (i32, i32) {
    (
        float_to_long(desktop_width as f32 * 0.5) - float_to_long(width as f32 * 0.5),
        float_to_long(desktop_height as f32 * 0.5) - float_to_long(height as f32 * 0.5),
    )
}

/// The splash screen: the quit flag its thread polls, the thread.
pub(crate) struct StartScreen {
    quit: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl StartScreen {
    pub fn new() -> StartScreen {
        StartScreen { quit: Arc::new(AtomicBool::new(false)), thread: None }
    }

    /// In full screen only: starts the splash thread and waits until it has painted (or ended: no bitmap, no
    /// window; the original waited forever then).
    pub fn start(&mut self) {
        if !cfg!(windows) || !super::global_objects::with_settings(|p| p.mFullScreen) {
            return;
        }
        #[cfg(windows)]
        {
            use ee_game_platform::splash;
            splash::reset();
            let quit = self.quit.clone();
            let thread = std::thread::spawn(move || {
                splash::thread_main(&quit, start_screen_origin, super::startup::configure_thread_precision)
            });
            while !splash::painted() && !thread.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            self.thread = Some(thread);
        }
    }

    /// In full screen only: tells the thread to quit and waits for it to end.
    pub fn stop(&mut self) {
        if !cfg!(windows) || !super::global_objects::with_settings(|p| p.mFullScreen) {
            return;
        }
        self.quit.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_centred_with_each_half_rounded_to_even() {
        assert_eq!(start_screen_origin(1920, 1080, 640, 480), (640, 300));
        // 1.5 -> 2 and 2.5 -> 2 (lrintf's ties to even)
        assert_eq!(start_screen_origin(3, 5, 0, 0), (2, 2));
        assert_eq!(start_screen_origin(100, 100, 5, 3), (48, 48));
    }
}
