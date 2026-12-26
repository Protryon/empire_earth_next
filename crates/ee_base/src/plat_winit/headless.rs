//! The single-threaded simulation worker owns no display. The browser's
//! event loop, clipboard and canvas are owned by the separate Iced client.
use crate::plat_ui::event::Event;
use std::{cell::RefCell, collections::VecDeque, io};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameWindow {}
pub enum SurfaceWindow {}
pub type WindowError = &'static str;
const NO_WINDOW: WindowError = "simulation worker has no display";

pub use crate::plat_ui::window::WindowOptions;

thread_local! { static EVENTS:RefCell<VecDeque<Event>>=const {RefCell::new(VecDeque::new())}; }
pub fn dispatch_main<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    Some(f())
}
pub fn run(start: impl FnOnce() -> i32 + Send + 'static, _redraw: impl Fn() + 'static) -> i32 {
    start()
}
pub fn start_window_system() {}
pub fn stop_window_system() {
    EVENTS.with_borrow_mut(VecDeque::clear)
}
pub fn poll_event() -> Option<Event> {
    EVENTS.with_borrow_mut(VecDeque::pop_front)
}
pub fn queue_event(event: Event) {
    EVENTS.with_borrow_mut(|events| events.push_back(event))
}
pub fn start_text_input() {}
pub fn primary_display_size() -> Option<(i32, i32)> {
    None
}
pub fn primary_display_logical_size() -> Option<(i32, i32)> {
    None
}
impl GameWindow {
    pub fn create(
        _title: &str,
        _position: Option<(i32, i32)>,
        _size: (i32, i32),
        _options: WindowOptions,
    ) -> Result<Self, WindowError> {
        Err(NO_WINDOW)
    }
    pub fn current() -> Option<Self> {
        None
    }
    pub fn from_raw(_raw: usize) -> Option<Self> {
        None
    }
    pub fn to_raw(self) -> usize {
        match self {}
    }
    pub fn destroy(self) {
        match self {}
    }
    pub fn show(self, _visible: bool) {
        match self {}
    }
    pub fn reveal_if_deferred(self) {
        match self {}
    }
    pub fn set_fullscreen(self, _enabled: bool) -> bool {
        match self {}
    }
    pub fn set_fixed_size(self, _fixed: bool) {
        match self {}
    }
    pub fn set_size(self, _width: i32, _height: i32) {
        match self {}
    }
    pub fn position(self) -> (i32, i32) {
        match self {}
    }
    pub fn minimize(self) {
        match self {}
    }
    pub fn raise(self) {
        match self {}
    }
    pub fn client_size(self) -> (i32, i32) {
        match self {}
    }
    pub fn display_size(self) -> Option<(i32, i32)> {
        match self {}
    }
    pub fn surface_window(self) -> Option<SurfaceWindow> {
        match self {}
    }
    pub fn warp_mouse(self, _x: i32, _y: i32) -> Result<(), WindowError> {
        match self {}
    }
}
pub fn mouse_state() -> ([i32; 2], u32) {
    ([0; 2], 0)
}
pub fn mouse_desktop_state() -> ([i32; 2], u32) {
    mouse_state()
}
pub fn set_mouse_relative(_enable: bool) -> Result<(), WindowError> {
    Err(NO_WINDOW)
}
pub fn show_cursor(_show: bool) {}
pub fn reset_cursor() {}
pub fn set_app_name(_name: &'static str, _icon_resource: u32) {}
pub fn set_clipboard_text(_text: &str) -> bool {
    false
}
pub fn clipboard_text() -> Option<String> {
    None
}
pub fn open_url(_url: &str) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, NO_WINDOW))
}
