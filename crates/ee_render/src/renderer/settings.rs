//! What the display shares with the game's other threads, without the graphics system's lock: the settings the frame
//! reads, the requests left for the graphics thread, and the screen's description.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::PoisonError;

use ee_base::math::types::GeRectangle;

use crate::renderer::modes::{self, DisplayInfo};

/// The refresh rate the modes are listed with.
const REFRESH_RATE: u32 = 60;

/// A display mode as the settings list it. No mode is ever switched to: a full screen frame of the mode's size is
/// stretched over the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub bit_count: u32,
}

/// How many frames a second are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameLimit {
    /// as many as the display shows
    #[default]
    VSync,
    /// as many as can be drawn
    Unlimited,
    AtMost(NonZeroU32),
}

impl FrameLimit {
    /// The settings' number (0: v-sync, below 0: unlimited).
    pub fn from_setting(frames_per_second: i32) -> Self {
        match u32::try_from(frames_per_second) {
            Ok(frames) => NonZeroU32::new(frames).map_or(FrameLimit::VSync, FrameLimit::AtMost),
            Err(_) => FrameLimit::Unlimited,
        }
    }

    fn to_setting(self) -> i32 {
        match self {
            FrameLimit::VSync => 0,
            FrameLimit::Unlimited => -1,
            FrameLimit::AtMost(frames) => frames.get() as i32,
        }
    }
}

impl VideoMode {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// The listed modes: every size in 16 bits, then in 32.
pub fn video_modes(info: &DisplayInfo) -> Vec<VideoMode> {
    let sizes = modes::display_mode_sizes(info);
    [16, 32]
        .into_iter()
        .flat_map(|bit_count| {
            sizes.iter().map(move |&(width, height)| VideoMode { width, height, refresh_rate: REFRESH_RATE, bit_count })
        })
        .collect()
}

/// The open screen: its modes and what the game draws on it.
#[derive(Clone, Debug)]
pub struct Screen {
    pub modes: Vec<VideoMode>,
    /// the current mode's index: the desktop's until a full screen game sets another
    pub mode: usize,
    pub full_screen: bool,
    /// the frame's size in the game's pixels (None before it is made)
    pub frame: Option<(u32, u32)>,
    /// the scene's view rectangle
    pub view: GeRectangle,
    /// over the last frames shown
    pub frames_per_second: f32,
}

impl Screen {
    /// The screen at the desktop's size in 32 bits.
    pub fn new(info: &DisplayInfo) -> Screen {
        let modes = video_modes(info);
        let desktop = modes::desktop_size(info);
        let mode = modes.iter().position(|m| m.size() == desktop && m.bit_count == 32).unwrap_or(0);
        let view = ee_sim::geom::viewport::GeViewport::default().view_rectangle;
        Screen { modes, mode, full_screen: false, frame: None, view, frames_per_second: 0.0 }
    }

    pub fn current_mode(&self) -> VideoMode {
        self.modes.get(self.mode).copied().unwrap_or_default()
    }
}

/// The display settings and the requests the game's other threads leave for the graphics thread: the settings code
/// and the map's teardown write them without the graphics system's lock; the frame reads them.
#[derive(Debug)]
pub struct DisplaySettings {
    render_percent: AtomicU32,
    frame_limit: AtomicI32,
    brightness_bits: AtomicU32,
    wait_for_vsync: AtomicBool,
    stats_every: AtomicU64,
    map_released: AtomicBool,
    /// None while the display is closed. Held only for a read or a write of its fields.
    screen: std::sync::Mutex<Option<Screen>>,
    /// TEST ONLY: the capture hook, run before every presented frame (the fixture's `frame.bmp`).
    capture_hook: std::sync::Mutex<Option<PresentHook>>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        DisplaySettings {
            render_percent: AtomicU32::new(100),
            frame_limit: AtomicI32::new(0),
            brightness_bits: AtomicU32::new(1.0f32.to_bits()),
            wait_for_vsync: AtomicBool::new(true),
            stats_every: AtomicU64::new(0),
            map_released: AtomicBool::new(false),
            screen: std::sync::Mutex::new(None),
            capture_hook: std::sync::Mutex::new(None),
        }
    }
}

impl DisplaySettings {
    pub fn set_render_percent(&self, percent: u32) {
        self.render_percent.store(percent.clamp(50, 100), Ordering::Relaxed);
    }

    pub fn render_percent(&self) -> u32 {
        self.render_percent.load(Ordering::Relaxed)
    }

    pub fn set_frame_limit(&self, limit: FrameLimit) {
        self.frame_limit.store(limit.to_setting(), Ordering::Relaxed);
    }

    pub fn frame_limit(&self) -> FrameLimit {
        FrameLimit::from_setting(self.frame_limit.load(Ordering::Relaxed))
    }

    pub fn set_brightness(&self, gamma: f32) {
        let gamma = if gamma > 0.25 && gamma < 4.0 { gamma } else { 1.0 };
        self.brightness_bits.store(gamma.to_bits(), Ordering::Relaxed);
    }

    pub fn brightness(&self) -> f32 {
        f32::from_bits(self.brightness_bits.load(Ordering::Relaxed))
    }

    /// Whether a full screen present waits for the vertical sync (a windowed one always does).
    pub fn set_wait_for_vsync(&self, wait: bool) {
        self.wait_for_vsync.store(wait, Ordering::Relaxed);
    }

    pub fn wait_for_vsync(&self) -> bool {
        self.wait_for_vsync.load(Ordering::Relaxed)
    }

    /// The renderer's stats line every `frames` frames (0: none; `EE_RENDER_STATS`).
    pub fn set_stats_every(&self, frames: u64) {
        self.stats_every.store(frames, Ordering::Relaxed);
    }

    pub fn stats_every(&self) -> u64 {
        self.stats_every.load(Ordering::Relaxed)
    }

    /// The active map was destroyed: the next frame drops the dynamic meshes it made.
    pub fn release_map(&self) {
        self.map_released.store(true, Ordering::Release);
    }

    /// Whether a map was destroyed since the last call (the request taken).
    pub fn take_map_released(&self) -> bool {
        self.map_released.swap(false, Ordering::Acquire)
    }

    fn screen(&self) -> std::sync::MutexGuard<'_, Option<Screen>> {
        self.screen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the open screen (None while the display is closed). `read` takes no other lock.
    pub fn with_screen<R>(&self, read: impl FnOnce(&Screen) -> R) -> Option<R> {
        self.screen().as_ref().map(read)
    }

    pub(crate) fn edit_screen(&self, edit: impl FnOnce(&mut Screen)) {
        if let Some(screen) = self.screen().as_mut() {
            edit(screen);
        }
    }

    pub(crate) fn open_screen(&self, screen: Screen) {
        *self.screen() = Some(screen);
        self.set_wait_for_vsync(true);
    }

    pub(crate) fn close_screen(&self) {
        *self.screen() = None;
    }

    /// The mode at `index` made the current one, if the screen is full screen (the next frame has its size).
    pub fn set_mode(&self, index: usize) {
        self.edit_screen(|s| {
            if s.full_screen && index < s.modes.len() {
                s.mode = index;
            }
        });
    }

    /// TEST ONLY: the capture hook, set from the fixture's thread.
    pub fn set_capture_hook(&self, hook: Option<PresentHook>) {
        *self.capture_hook.lock().unwrap_or_else(PoisonError::into_inner) = hook;
    }

    /// The capture hook, if one is set.
    pub fn capture_hook(&self) -> Option<PresentHook> {
        *self.capture_hook.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A frame read back from the GPU: opaque 32-bit BGRA rows, top down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl FrameImage {
    /// A picture of zeros.
    pub fn black(width: u32, height: u32) -> FrameImage {
        FrameImage { width, height, bgra: vec![0; width as usize * height as usize * 4] }
    }

    /// `source`'s pixels in `from` stretched over `to` (both left, top, right, bottom), each taken from the nearest
    /// one up and left; what lies outside either picture is skipped.
    pub fn stretch_from(&mut self, source: &FrameImage, from: [i32; 4], to: [i32; 4]) {
        let along = |from: (i32, i32), to: (i32, i32), sizes: (u32, u32)| -> Vec<(usize, usize)> {
            let (length, target) = (i64::from(from.1 - from.0), i64::from(to.1 - to.0));
            if length <= 0 || target <= 0 {
                return Vec::new();
            }
            (0..target)
                .map(|i| (i64::from(from.0) + i * length / target, i64::from(to.0) + i))
                .filter(|(s, t)| (0..i64::from(sizes.0)).contains(s) && (0..i64::from(sizes.1)).contains(t))
                .map(|(s, t)| (s as usize, t as usize))
                .collect()
        };
        let columns = along((from[0], from[2]), (to[0], to[2]), (source.width, self.width));
        let rows = along((from[1], from[3]), (to[1], to[3]), (source.height, self.height));
        let pixels = source.bgra.as_chunks::<4>().0;
        let target = self.bgra.as_chunks_mut::<4>().0;
        for (from_row, to_row) in rows {
            for &(from_column, to_column) in &columns {
                target[to_row * self.width as usize + to_column] =
                    pixels[from_row * source.width as usize + from_column];
            }
        }
    }
}

/// A frame about to be presented, as the test present hook sees it: it can read itself back (with the display the
/// present holds: the hook calls nothing that locks it).
pub struct PresentedFrame<'a> {
    read: &'a mut dyn FnMut() -> Option<FrameImage>,
}

impl<'a> PresentedFrame<'a> {
    pub fn new(read: &'a mut dyn FnMut() -> Option<FrameImage>) -> Self {
        PresentedFrame { read }
    }

    /// The frame read back from the GPU; None for a failed read-back.
    pub fn read(self) -> Option<FrameImage> {
        (self.read)()
    }
}

/// The test hook run before every presented frame (ee_game's fixture).
pub type PresentHook = fn(PresentedFrame<'_>);

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop() -> DisplayInfo {
        DisplayInfo { logical: Some((1920, 1080)), pixels: Some((1920, 1080)) }
    }

    #[test]
    fn a_frame_limit_comes_from_its_setting_and_goes_back() {
        assert_eq!(
            [0, -1, -5].map(FrameLimit::from_setting),
            [FrameLimit::VSync, FrameLimit::Unlimited, FrameLimit::Unlimited]
        );
        assert_eq!(FrameLimit::from_setting(60), FrameLimit::AtMost(NonZeroU32::new(60).unwrap()));
        for setting in [-1, 0, 1, 1000] {
            assert_eq!(FrameLimit::from_setting(setting).to_setting(), setting);
        }
    }

    #[test]
    fn the_modes_are_every_size_in_16_bits_then_in_32() {
        let sizes = modes::display_mode_sizes(&desktop());
        let modes = video_modes(&desktop());
        assert_eq!(modes.len(), sizes.len() * 2);
        for (i, mode) in modes.iter().enumerate() {
            assert_eq!(mode.size(), sizes[i % sizes.len()]);
            assert_eq!((mode.refresh_rate, mode.bit_count), (60, if i < sizes.len() { 16 } else { 32 }));
        }
    }

    #[test]
    fn a_new_screen_is_at_the_desktops_size_in_32_bits() {
        let screen = Screen::new(&desktop());
        assert_eq!(screen.current_mode(), VideoMode { width: 1920, height: 1080, refresh_rate: 60, bit_count: 32 });
        assert!(!screen.full_screen && screen.frame.is_none());
        assert_eq!(Screen::new(&DisplayInfo::default()).current_mode().size(), (1024, 768));
    }

    #[test]
    fn only_a_full_screen_game_sets_a_listed_mode() {
        let settings = DisplaySettings::default();
        assert_eq!(settings.with_screen(|s| s.mode), None);
        settings.set_mode(0); // closed: nothing to set
        settings.open_screen(Screen::new(&desktop()));
        let current = || settings.with_screen(|s| s.mode).unwrap();
        let first = current();
        settings.set_mode(0);
        assert_eq!(current(), first, "windowed");
        settings.edit_screen(|s| s.full_screen = true);
        settings.set_mode(0);
        assert_eq!(current(), 0);
        settings.set_mode(usize::MAX);
        assert_eq!(current(), 0, "no such mode");
        settings.close_screen();
        assert!(settings.with_screen(|_| ()).is_none());
    }

    #[test]
    fn an_opened_screen_waits_for_the_vertical_sync() {
        let settings = DisplaySettings::default();
        settings.set_wait_for_vsync(false);
        settings.open_screen(Screen::new(&desktop()));
        assert!(settings.wait_for_vsync());
    }

    /// The copies of the original's `CPUBlt` between two 32-bit surfaces (recorded from the C++): the target's side,
    /// the source's, the target rectangle, the source rectangle, the target's bytes, 0x5a where nothing was written.
    #[test]
    fn golden_stretches() {
        for line in include_str!("golden_stretch.txt").lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let (bytes, numbers) = fields.split_last().unwrap();
            let n: Vec<i32> = numbers.iter().map(|n| n.parse().unwrap()).collect();
            let mut target = FrameImage::black(n[0] as u32, n[1] as u32);
            target.bgra.fill(0x5a);
            let (width, height) = (n[2] as u32, n[3] as u32);
            let source =
                (0..height).flat_map(|y| (0..width).map(move |x| (x * 37 + y * 101 + 11u32).wrapping_mul(0x0101_0101)));
            let source = FrameImage { width, height, bgra: source.flat_map(u32::to_le_bytes).collect() };
            target.stretch_from(&source, n[8..12].try_into().unwrap(), n[4..8].try_into().unwrap());
            let expected: Vec<u8> = bytes
                .as_bytes()
                .chunks(2)
                .map(|hex| u8::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap())
                .collect();
            assert!(target.bgra == expected, "{line}");
        }
    }

    #[test]
    fn settings_are_clamped() {
        let settings = DisplaySettings::default();
        settings.set_render_percent(10);
        assert_eq!(settings.render_percent(), 50);
        settings.set_render_percent(400);
        assert_eq!(settings.render_percent(), 100);
        settings.set_brightness(9.0);
        assert_eq!(settings.brightness(), 1.0);
        settings.set_brightness(1.5);
        assert_eq!(settings.brightness(), 1.5);
    }
}
