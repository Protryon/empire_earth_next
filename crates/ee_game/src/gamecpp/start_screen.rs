//! The loading splash screen (Empire Earth.cpp's EEStartScreen, game core round 10): in full screen, a thread
//! ("StartScreenMainThread") shows the splash bitmap (resource 0x70) in a popup window centred on the desktop, pumps
//! its messages until told to quit, and the start-up waits until the window has painted once. Win32 only: elsewhere
//! there is no splash window (PORT.md step 4).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ee_base::random::float_to_long;

/// The window's top-left corner: the desktop's centre less half the bitmap, each half `UMFloatToLong`'d (as the
/// C++'s `int * 0.5f`).
pub fn start_screen_origin(desktop: [i32; 2], bitmap: [i32; 2]) -> (i32, i32) {
    let half = |length: i32| float_to_long(length as f32 * 0.5);
    let [cx, cy] = desktop.map(half);
    let [x, y] = bitmap.map(half);
    (cx - x, cy - y)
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
        #[cfg(windows)]
        if super::global_objects::with_settings(|p| p.full_screen) {
            use ee_game_platform::splash;
            splash::reset();
            let quit = self.quit.clone();
            let paint = move || splash::thread_main(&quit, start_screen_origin, ee_base::util::fp::round_to_nearest);
            let thread = std::thread::Builder::new().name("splash".into());
            let thread = thread.spawn(paint).expect("the splash's thread");
            while !splash::painted() && !thread.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            self.thread = Some(thread);
        }
    }

    /// Join the thread we actually started, even if initialization changed the display settings.
    pub fn stop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.quit.store(true, Ordering::SeqCst);
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_depends_only_on_whether_a_splash_was_started() {
        let mut screen = StartScreen::new();
        screen.stop();
        assert!(!screen.quit.load(Ordering::SeqCst));

        screen.thread = Some(std::thread::spawn(|| {}));
        screen.stop();
        assert!(screen.quit.load(Ordering::SeqCst));
        assert!(screen.thread.is_none());
    }

    #[test]
    fn the_window_is_centred_with_each_half_rounded_to_even() {
        assert_eq!(start_screen_origin([1920, 1080], [640, 480]), (640, 300));
        // 1.5 -> 2 and 2.5 -> 2 (lrintf's ties to even)
        assert_eq!(start_screen_origin([3, 5], [0, 0]), (2, 2));
        assert_eq!(start_screen_origin([100, 100], [5, 3]), (48, 48));
        // Each half is rounded separately, even for an oversized bitmap.
        assert_eq!(start_screen_origin([3, 3], [5, 7]), (0, -2));
    }
}
