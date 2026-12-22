//! Winit owns the process main thread. The engine coordinator retains its thread-local
//! runtime and drains ordered input while physics and presentation run independently.
use crate::plat_ui::event::Event;
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

mod keyboard;
mod mouse;
#[cfg(windows)]
mod native;
mod services;
mod window;

pub use mouse::{mouse_desktop_state, mouse_state, reset_cursor, set_mouse_relative, show_cursor};
pub use services::{clipboard_text, open_url, set_app_name, set_clipboard_text};
pub use window::{
    primary_display_logical_size, primary_display_size, GameWindow, SurfaceWindow, WindowError, WindowOptions,
};

#[derive(Default)]
struct State {
    window: Option<Arc<Window>>,
    clipboard: Option<arboard::Clipboard>,
    keyboard: keyboard::Keyboard,
    mouse: mouse::Mouse,
    #[cfg(windows)]
    minimized: bool,
}

type Command = Box<dyn FnOnce(&ActiveEventLoop, &mut State) + Send>;
enum UserEvent {
    Command(Command),
    Finished(i32),
}

static OWNER: Mutex<Option<(std::thread::ThreadId, EventLoopProxy<UserEvent>)>> = Mutex::new(None);

fn on_main<R: Send + 'static>(f: impl FnOnce(&ActiveEventLoop, &mut State) -> R + Send + 'static) -> Option<R> {
    let (owner, proxy) = OWNER.lock().unwrap().as_ref()?.clone();
    // Native callbacks must never block the thread that consumes this queue.
    if std::thread::current().id() == owner {
        return None;
    }
    let (send, recv) = mpsc::sync_channel(1);
    proxy
        .send_event(UserEvent::Command(Box::new(move |el, state| {
            let _ = send.send(f(el, state));
        })))
        .ok()?;
    recv.recv().ok()
}

/// Some surface APIs require creation on the window's thread.
pub fn dispatch_main<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    on_main(move |_, _| f())
}

// The window thread queues input in delivery order. The game thread drains it.
#[derive(Default)]
struct InputQueue(VecDeque<Event>);
impl InputQueue {
    /// A pointer move right after a waiting one replaces it, as Win32 keeps a single WM_MOUSEMOVE: the newest
    /// position and keys, with the relative movements added up. Winit reports every move (a gaming mouse sends
    /// a thousand a second on Windows), and the UI thread takes one window event per pass, so they would queue up.
    fn push(&mut self, event: Event) {
        if let Event::MouseMove { x, y, dx, dy, modifiers } = event {
            if let Some(Event::MouseMove { dx: waiting_dx, dy: waiting_dy, .. }) = self.0.back() {
                let (dx, dy) = (dx.saturating_add(*waiting_dx), dy.saturating_add(*waiting_dy));
                *self.0.back_mut().expect("a waiting move") = Event::MouseMove { x, y, dx, dy, modifiers };
                return;
            }
        }
        self.0.push_back(event);
    }
    #[cfg(any(windows, test))]
    fn push_minimize_change(&mut self, previous: &mut bool, current: Option<bool>) {
        let Some(minimized) = current else { return };
        if *previous == minimized {
            return;
        }
        *previous = minimized;
        self.push(if minimized { Event::Minimized } else { Event::Restored });
    }
    fn poll(&mut self) -> Option<Event> {
        self.0.pop_front()
    }
}
static INPUT: Mutex<InputQueue> = Mutex::new(InputQueue(VecDeque::new()));

struct App {
    state: State,
    start: Option<Box<dyn FnOnce() -> i32 + Send>>,
    worker: Option<std::thread::JoinHandle<()>>,
    code: i32,
    redraw: fn(),
    next_frame: Instant,
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Some(start) = self.start.take() else { return };
        let proxy = OWNER.lock().unwrap().as_ref().unwrap().1.clone();
        el.listen_device_events(winit::event_loop::DeviceEvents::WhenFocused);
        match std::thread::Builder::new().name("game".into()).stack_size(16 * 1024 * 1024).spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(start));
            let _ = proxy.send_event(UserEvent::Finished(result.unwrap_or(1)));
        }) {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                eprintln!("Cannot start game thread: {error}");
                el.exit();
            }
        }
    }
    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Command(cmd) => cmd(el, &mut self.state),
            UserEvent::Finished(code) => {
                self.code = code;
                el.exit();
            }
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.state.window.as_ref().is_none_or(|w| w.id() != id) {
            return;
        }
        if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
            if let Some(window) = &self.state.window {
                window::moved(window);
            }
        }
        let out = match event {
            WindowEvent::RedrawRequested => {
                (self.redraw)();
                return;
            }
            WindowEvent::CloseRequested => Some(Event::Close),
            WindowEvent::Focused(true) => Some(Event::FocusGained),
            WindowEvent::Focused(false) => Some(Event::FocusLost),
            #[cfg(not(windows))]
            WindowEvent::Occluded(true) => Some(Event::Minimized),
            #[cfg(not(windows))]
            WindowEvent::Occluded(false) => Some(Event::Restored),
            WindowEvent::Resized(size) => {
                window::resized(size);
                Some(Event::Resized { width: size.width, height: size.height })
            }
            _ => None,
        };
        // Win32 delivers WM_SIZE as Resized, including minimize and restore.
        // Query IsIconic on the window thread before locking the input queue.
        #[cfg(windows)]
        let minimized = if matches!(out, Some(Event::Resized { .. })) {
            self.state.window.as_ref().and_then(|w| w.is_minimized())
        } else {
            None
        };
        let keys = self.state.keyboard.event(&event);
        let mouse = self.state.mouse.event(&event, self.state.keyboard.modifiers());
        let mut q = INPUT.lock().unwrap();
        if let Some(out) = out {
            q.push(out)
        }
        #[cfg(windows)]
        q.push_minimize_change(&mut self.state.minimized, minimized);
        for e in keys.into_iter().chain(mouse) {
            q.push(e)
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if self.state.window.is_none() {
            return;
        }
        if let Some(e) = self.state.mouse.device(&event, self.state.keyboard.modifiers()) {
            INPUT.lock().unwrap().push(e);
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(w) = &self.state.window {
            let now = Instant::now();
            if now >= self.next_frame {
                w.request_redraw();
                self.next_frame = now + Duration::from_millis(4);
            }
            el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        } else {
            el.set_control_flow(ControlFlow::Wait)
        }
    }
}

/// Enter once for a desktop game. Headless simulations bypass the event loop.
pub fn run(start: impl FnOnce() -> i32 + Send + 'static, redraw: fn()) -> i32 {
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(windows)]
    native::configure(&mut builder);
    let el = match builder.build() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("Window system unavailable: {e}");
            return 1;
        }
    };
    *OWNER.lock().unwrap() = Some((std::thread::current().id(), el.create_proxy()));
    let mut app = App {
        state: State::default(),
        start: Some(Box::new(start)),
        worker: None,
        code: 1,
        redraw,
        next_frame: Instant::now(),
    };
    let result = el.run_app(&mut app);
    OWNER.lock().unwrap().take();
    window::reset();
    if let Err(error) = result {
        eprintln!("Window loop failed: {error}");
        return 1;
    }
    if let Some(worker) = app.worker {
        let _ = worker.join();
    }
    app.code
}

/// Installs the desktop message box. Call once before creating the window.
pub fn start_window_system() {
    crate::plat_core::message::set_message_handler(Some(services::show_message));
}

/// Removes the message box and drops pending input.
pub fn stop_window_system() {
    crate::plat_core::message::set_message_handler(None);
    INPUT.lock().unwrap().0.clear();
}

/// The next queued input event, if any.
pub fn poll_event() -> Option<Event> {
    INPUT.lock().unwrap().poll()
}

/// Whether a lock key (a Win32 virtual key) is toggled on. False without a window loop.
pub fn key_toggled(key: u32) -> bool {
    on_main(move |_, s| s.keyboard.toggled(key)).unwrap_or_default()
}

/// Allows IME composition in the game window.
pub fn start_text_input() {
    on_main(|_, s| {
        if let Some(w) = &s.window {
            w.set_ime_allowed(true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat_ui::event::{Modifiers, MouseButton, MouseButtonEvent};

    #[test]
    fn input_order_survives_ime_fragments_focus_and_close() {
        let mut queue = InputQueue::default();
        let mut keyboard = keyboard::Keyboard::default();
        let commit = WindowEvent::Ime(winit::event::Ime::Commit("界".repeat(22)));
        for event in keyboard.event(&commit) {
            queue.push(event);
        }
        for event in [Event::FocusLost, Event::Close] {
            queue.push(event);
        }
        for expected in [Event::Text("界".repeat(22)), Event::FocusLost, Event::Close] {
            assert_eq!(queue.poll().unwrap(), expected);
        }
        assert!(queue.poll().is_none());
    }

    #[test]
    fn windows_resize_preserves_size_events_and_emits_each_minimize_and_restore_once() {
        const RESIZED: Event = Event::Resized { width: 640, height: 480 };
        let mut queue = InputQueue::default();
        let mut minimized = false;
        for state in [Some(false), Some(true), Some(true), None, Some(false), Some(false)] {
            queue.push(RESIZED);
            queue.push_minimize_change(&mut minimized, state);
        }
        for expected in [RESIZED, RESIZED, Event::Minimized, RESIZED, RESIZED, RESIZED, Event::Restored, RESIZED] {
            assert_eq!(queue.poll().unwrap(), expected);
        }
        assert!(queue.poll().is_none());
        assert!(!minimized);
    }

    fn moved(x: i32, (dx, dy): (i32, i32)) -> Event {
        Event::MouseMove { x, y: 0, dx, dy, modifiers: Modifiers::default() }
    }

    #[test]
    fn waiting_pointer_moves_merge_into_the_newest_with_their_deltas_added() {
        let mut queue = InputQueue::default();
        queue.push(moved(10, (1, 0)));
        queue.push(moved(12, (2, -1)));
        queue.push(moved(15, (3, 0)));
        assert_eq!(queue.poll().unwrap(), moved(15, (6, -1)));
        assert!(queue.poll().is_none());
    }

    #[test]
    fn pointer_moves_do_not_merge_across_other_input() {
        let mut queue = InputQueue::default();
        let down = Event::MouseDown(MouseButtonEvent {
            x: 1,
            y: 0,
            button: MouseButton::Left,
            clicks: 1,
            modifiers: Modifiers::default(),
        });
        queue.push(moved(1, (1, 1)));
        queue.push(down.clone());
        queue.push(moved(2, (1, 1)));
        queue.push(moved(4, (2, 0)));
        for expected in [moved(1, (1, 1)), down, moved(4, (3, 1))] {
            assert_eq!(queue.poll().unwrap(), expected);
        }
        assert!(queue.poll().is_none());
    }

    #[test]
    fn headless_dispatch_has_no_window_owner() {
        assert_eq!(dispatch_main(|| 42), None);
        assert!(!key_toggled(0));
    }
}
