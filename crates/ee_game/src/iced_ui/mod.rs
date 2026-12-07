//! The iced screens (docs/progress/iced-migration-plan.md): which form iced shows, its events and its frame.
//!
//! - `config.yaml`'s `ui_iced:` block turns a screen on (`main_menu: true`); the toolkit then stops drawing that
//!   form (`ee_ui::iced_forms`), and iced draws it while it is the top form. The toolkit's form stays: its open
//!   event runs as before, and the fixture's `click` still fires its (undrawn) controls.
//! - The UI thread ([`pump_begin`], [`offer`], from `gamecpp::window_pump`): sets the active form, reads the screen's
//!   texts when it opens, takes the mouse buttons and the wheel while a screen is up (the pointer's moves still go
//!   to the game: the pointer is the game's), and runs the screen events the screen sent, under the UI's lock as
//!   the toolkit runs its own events.
//! - The graphics thread ([`draw_frame`], from `rts::graphics::render`): owns the screen and its iced runtime (the
//!   renderer is not `Send`), loads the pictures and fonts once, and draws the screen into the frame (GX's
//!   `draw_overlay`) at the game's pointer.
//! - The fixture ([`fixture_lines`], [`fixture_click`]): the screen's probed widgets in `ui-state.txt` and a click
//!   on one of them.
//!
//! The threads meet in [`Mailbox`], one lock held only around its own reads and writes (never across a screen event
//! or a frame).

pub mod main_menu;

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

use ee_iced::Probed;
#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};
#[cfg(not(test))]
use ee_ui::formobj::EeUiFormCall;
#[cfg(not(test))]
use ee_ui::managerobj::EeUiManagerCall;
use iced_core::{Event, Point};

/// The main menu's form (`dbuiforms.csv`, `main_menu_screen`).
pub const FORM_MAIN_MENU: u32 = 12;

/// The form iced shows now (0: none): the UI thread sets it, the graphics thread reads it.
static ACTIVE: AtomicU32 = AtomicU32::new(0);
/// The screen's pictures did not load: the toolkit draws the form again.
static FAILED: AtomicBool = AtomicBool::new(false);

/// What the threads hand each other.
#[derive(Default)]
struct Mailbox {
    /// to the screen: input events, each at the pointer (`None`) or at a point of its own (the fixture's clicks)
    events: Vec<(Event, Option<Point>)>,
    /// to the screen: its texts, when it (re)opened (it starts over)
    opened: Option<main_menu::Texts>,
    /// from the screen: screen events for the UI thread
    outbox: Vec<u32>,
    /// from the screen: its probed widgets, as of its last frame
    probed: Vec<Probed>,
}

static MAILBOX: Mutex<Option<Mailbox>> = Mutex::new(None);

fn mailbox<R>(f: impl FnOnce(&mut Mailbox) -> R) -> R {
    let mut guard = MAILBOX.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Mailbox::default))
}

/// The graphics thread's: the screen and its iced runtime.
struct Screen {
    overlay: ee_iced::Overlay<main_menu::Message>,
    texts: main_menu::Texts,
    menu: Option<main_menu::MainMenu>,
}

thread_local! {
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

#[cfg(not(test))]
fn ui_manager() -> Cpp {
    crate::gamecpp::globals::get!(gUIManager) as Cpp
}

#[cfg(not(test))]
/// The top form and its id (0 when there is none).
fn top_form() -> (Cpp, u32) {
    let manager = ui_manager();
    if manager.is_null() {
        return (std::ptr::null_mut(), 0);
    }
    let form = direct::manager_call(manager, EeUiManagerCall::CurrentForm, 0, 0, 0) as Cpp;
    if form.is_null() {
        return (form, 0);
    }
    (form, direct::form_call(form, EeUiFormCall::FormId, 0, 0) as u32)
}

/// The UI thread, before each window event: the active form, and the screen events the screen sent.
#[cfg(not(test))]
pub fn pump_begin() {
    let enabled = crate::gamecpp::records::settings().mIcedMainMenu && !FAILED.load(Ordering::SeqCst);
    ee_ui::iced_forms::set(FORM_MAIN_MENU, enabled);
    let (form, id) = top_form();
    let active = if enabled && id == FORM_MAIN_MENU { id } else { 0 };
    let was = ACTIVE.swap(active, Ordering::SeqCst);
    if active == 0 {
        return;
    }
    if was != active {
        let texts = main_menu::Texts::read(&mut crate::screens::menus_ffi::Form(form, std::ptr::null_mut()));
        mailbox(|m| {
            m.events.clear();
            m.outbox.clear();
            m.probed.clear();
            m.opened = Some(texts);
        });
    }
    let events = mailbox(|m| std::mem::take(&mut m.outbox));
    let manager = ui_manager();
    for event in events {
        // under the UI's lock, as the toolkit runs its own events (`UpdateUI`)
        direct::manager_call(manager, EeUiManagerCall::LockForCopy, 0, 0, 0);
        // the menus' own dispatch (of `ee_screens_event`'s dispatchers, the only one that takes the menus' codes)
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        crate::screens::menus::dispatch(&mut host, &crate::screens::menus_ffi::MENUS, event);
        direct::manager_call(manager, EeUiManagerCall::LockForCopy, 1, 0, 0);
    }
}

/// The UI thread: a window event for the screen; true when the screen took it (the game does not see it).
pub fn offer(event_type: u32, button: u32, wheel: f32) -> bool {
    if ACTIVE.load(Ordering::SeqCst) == 0 {
        return false;
    }
    let Some(event) = ee_iced::events::mouse_event(event_type, button, wheel) else { return false };
    mailbox(|m| m.events.push((event, None)));
    true
}

/// A line to the debugger (`!`: past the debug filters).
fn debug_out(text: &str) {
    ee_base::error::debug_out_str(&format!("!{text}"));
}

/// The graphics thread, after the game's frame and before its pointer: the screen drawn into the frame.
pub fn draw_frame() {
    if ACTIVE.load(Ordering::SeqCst) == 0 {
        return;
    }
    let pointer = crate::gamecpp::msg_direct::mouse_position();
    let (events, opened) = mailbox(|m| (std::mem::take(&mut m.events), m.opened.take()));
    SCREEN.with_borrow_mut(|screen| {
        let s = screen.get_or_insert_with(|| Screen {
            overlay: ee_iced::Overlay::new(iced_core::Font::DEFAULT, 16.0),
            texts: main_menu::Texts::default(),
            menu: None,
        });
        if let Some(texts) = opened {
            s.overlay.reset();
            if let Some(menu) = s.menu.as_mut() {
                menu.set_texts(texts.clone());
            }
            s.texts = texts;
        }
        if s.menu.is_none() {
            for face in ee_base::plat_ui::font::builtin_sans() {
                ee_iced::load_font(face);
            }
            match main_menu::Assets::load() {
                Ok(assets) => s.menu = Some(main_menu::MainMenu::new(assets, s.texts.clone())),
                Err(problem) => {
                    debug_out(&format!(
                        "iced: the main menu's pictures did not load ({problem}); the toolkit draws it\n"
                    ));
                    FAILED.store(true, Ordering::SeqCst);
                    return;
                }
            }
        }
        let Screen { overlay, menu, .. } = s;
        let menu = menu.as_mut().expect("loaded above");
        for (event, at) in events {
            match at {
                Some(point) => overlay.push_at([event], point),
                None => overlay.push(event),
            }
        }
        let mut messages = Vec::new();
        ee_render::gx::ffi::draw_overlay(&mut |t| {
            let target = ee_iced::Target {
                adapter: t.adapter,
                device: t.device,
                queue: t.queue,
                view: t.view,
                format: t.format,
                physical: t.physical,
                logical: t.logical,
            };
            messages =
                overlay.frame(&target, Point::new(pointer.x, pointer.y), |size| menu.view::<ee_iced::Renderer>(size));
        });
        let sent: Vec<u32> = messages.into_iter().filter_map(|m| menu.update(m)).collect();
        let probed = overlay.probed().to_vec();
        mailbox(|m| {
            m.outbox.extend(sent);
            m.probed = probed;
        });
    });
}

/// The fixture's `ui-state.txt` lines for the screen: `iced <n> <key> <x> <y> <width> <height>` (the game's pixels).
pub fn fixture_lines() -> String {
    if ACTIVE.load(Ordering::SeqCst) == 0 {
        return String::new();
    }
    mailbox(|m| {
        m.probed
            .iter()
            .enumerate()
            .map(|(n, p)| {
                let b = p.bounds;
                format!("iced {n} {} {} {} {} {}\n", p.key, b.x.round(), b.y.round(), b.width.round(), b.height.round())
            })
            .collect()
    })
}

/// The fixture's `iclick <form> <n>`: a left click at the centre of the screen's probed widget `n`.
pub fn fixture_click(form: u32, n: usize) -> bool {
    if form == 0 || ACTIVE.load(Ordering::SeqCst) != form {
        return false;
    }
    mailbox(|m| {
        let Some(centre) = m.probed.get(n).map(|p| p.bounds.center()) else { return false };
        m.events.extend(ee_iced::events::click_at(centre).into_iter().map(|e| (e, Some(centre))));
        true
    })
}
