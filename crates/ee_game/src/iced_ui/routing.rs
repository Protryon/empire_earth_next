//! Where the mouse's and the keys' events go: to the top screen or to the game.

use super::*;

/// Reuse the HUD's panel bounds. A drag stays with the world across the edge of a panel.
#[cfg(not(test))]
pub(crate) fn cursor_on_map(owner: &crate::sim_world::WorldCell) -> bool {
    let p = owner.mouse.position();
    mailbox(|m| map_cursor(m, Point::new(p.x, p.y)))
}

pub(super) fn map_cursor(m: &mailbox::Mailbox, point: Point) -> bool {
    m.stack.last() == Some(&ScreenId::Hud)
        && m.top_form == Some(ScreenId::Hud)
        && !m.hud_mouse_captured
        && (m.hud.world_capture() || !hud::is_point_in_rects(point, &m.hud_hit_rects))
}

/// Whether the top screen takes a mouse `event` (the game then does not see it). A screen over the whole of the
/// game takes them all; one that passes through (the HUD, the editors) takes those over its panels (`over_panel`),
/// and the release of a press it took (`captured`, kept across events).
pub(super) fn takes_mouse(passes_through: bool, event: &Event, over_panel: bool, captured: &mut bool) -> bool {
    if !passes_through {
        return true;
    }
    match event {
        Event::Mouse(iced_core::mouse::Event::ButtonPressed(_)) => {
            *captured = over_panel;
            over_panel
        }
        Event::Mouse(iced_core::mouse::Event::ButtonReleased(_)) => {
            let took = *captured || over_panel;
            *captured = false;
            took
        }
        _ => over_panel,
    }
}

/// Where a keyboard, text or window event goes while an iced screen is up: the top screen gets it (`deliver`), and
/// the game does not (`consume`) only while a text input of the screen holds the focus. Escape always goes on as
/// well: the toolkit's form under the screen closes the dialog as its cancel button would, as it did when the
/// toolkit drew it (Enter in a text input is the input's: its submit sends the form's default event). A
/// model-backed screen on top (`owns_keys`) has no toolkit form under it: every key is the screen's (the form below
/// it is another screen's, whose hotkeys must not fire), Escape included; the window's events still go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeyRoute {
    pub(super) deliver: bool,
    pub(super) consume: bool,
}

pub(super) fn key_route(screen_up: bool, text_focused: bool, owns_keys: bool, event: &Event) -> KeyRoute {
    let keyboard = matches!(event, Event::Keyboard(_) | Event::InputMethod(_));
    KeyRoute {
        deliver: screen_up,
        consume: screen_up && keyboard && (owns_keys || text_focused && !ee_iced::events::is_escape(event)),
    }
}

/// An OK notice can cover a cinematic and suspend the HUD's keyboard update.
/// Only offer its two skip keys to the host. Prompts keep their keys.
pub(super) fn skip_in_notice(
    stack: &[ScreenId],
    mode: Option<modal_dialog::DialogMode>,
    focused: bool,
    event: &Event,
) -> bool {
    use iced_core::keyboard::{key::Named, Event as Key, Key as K};
    !focused
        && stack.ends_with(&[ScreenId::Hud, ScreenId::ModalDialog])
        && mode == Some(modal_dialog::DialogMode::Message { show_ok: true })
        && matches!(
            event,
            Event::Keyboard(Key::KeyPressed { key: K::Named(Named::Escape | Named::F1), repeat: false, .. })
        )
}

/// The UI thread: a window event for the top screen; true when the screen took it (the game does not see it).
/// Mouse buttons and the wheel by [`takes_mouse`]; keys, text (and the IME's composition) and the window's focus by
/// [`key_route`]. The pointer's moves stay the game's (the pointer is the game's).
pub fn offer(event: &ee_base::plat_ui::event::Event, try_skip_cinematic: impl FnOnce() -> bool) -> bool {
    use ee_base::plat_ui::event::Event as Platform;
    use ee_iced::events;
    // A modifier key alone need not map to an iced key. Also refresh the HUD from each mouse
    // button's own modifier snapshot when the key was pressed before the HUD opened.
    let modifiers = match event {
        Platform::KeyDown(key) | Platform::KeyUp(key) => Some(key.modifiers),
        Platform::MouseDown(mouse) | Platform::MouseUp(mouse) => Some(mouse.modifiers),
        _ => None,
    };
    if let Some(modifiers) = modifiers {
        mailbox(|m| {
            if m.stack.last() == Some(&ScreenId::Hud) {
                let changed = iced_core::keyboard::Event::ModifiersChanged(events::modifiers(modifiers));
                m.events.push((Event::Keyboard(changed), None));
            }
        });
    }
    let Some(event) = events::to_iced(event) else { return false };
    if let Event::Mouse(_) = event {
        return offer_mouse(event);
    }
    let (top, focused, skip) = mailbox(|m| {
        let skip = skip_in_notice(&m.stack, m.nav.modal().map(|d| d.snapshot.mode), m.text_focused, &event);
        (m.stack.last().copied(), m.text_focused, skip)
    });
    if skip && try_skip_cinematic() {
        return true;
    }
    let screen_up = top.is_some();
    let owns_keys = top.is_some_and(|s| s.is_model_backed());
    let route = key_route(screen_up, focused, owns_keys, &event);
    if !route.deliver {
        return false;
    }
    if owns_keys {
        if let Some(action) = top.and_then(|top| hot_key_action(top, &event, focused)) {
            // a hot key of its form's: its event in the key's slot (press or release), as the toolkit's hot keys
            mailbox(|m| m.outbox.push(action));
            return true;
        }
    }
    deliver_key(event, focused);
    route.consume
}

/// The action of a hot key of the model-backed screen `screen` (what its form's hot keys did) for a key event, with
/// a text input of the screen focused or not (`focused`: the main menu's keys and Enter are the input's then).
pub(super) fn hot_key_action(screen: ScreenId, event: &Event, focused: bool) -> Option<actions::ScreenAction> {
    use actions::{InGameAction, ScreenAction};
    use iced_core::keyboard::{key::Named, Event as Key, Key as K};
    match (screen, event) {
        (ScreenId::MainMenu, Event::Keyboard(Key::KeyReleased { key, modifiers, .. })) if !focused => {
            main_menu::hot_key_event(key, *modifiers)
                .map(|event| ScreenAction::Menu(actions::MenuAction::MainGameEvent(event)))
        }
        (ScreenId::ModForm, Event::Keyboard(Key::KeyPressed { key: K::Named(Named::Escape), repeat: false, .. })) => {
            Some(ScreenAction::InGame(InGameAction::ModForm(mod_form::Action::CloseFront)))
        }
        // the hot keys its open added on the screen's model, which fire on the key's press: the pause menu's Escape
        // (Return to Game), the chat input's Escape, Tab and Shift+Tab (the recipients) and Enter (sent)
        (
            ScreenId::PauseMenu | ScreenId::ChatInput,
            Event::Keyboard(Key::KeyPressed { key: K::Named(named), modifiers, repeat: false, .. }),
        ) => {
            let key = match (named, modifiers.shift()) {
                (Named::Escape, false) => nav::HotKey::Escape,
                (Named::Tab, false) => nav::HotKey::Tab,
                (Named::Tab, true) => nav::HotKey::ShiftTab,
                // a focused input's Enter is its submit (the line it holds sent with it)
                (Named::Enter, false) if !focused => nav::HotKey::Enter,
                _ => return None,
            };
            match nav_hot_key(screen, key)? {
                MenuEvent::Options(event) => Some(ScreenAction::InGame(InGameAction::PauseMenuEvent(event))),
                MenuEvent::Chat(event) => {
                    Some(ScreenAction::InGame(InGameAction::ChatInput(chat_input::Action::Event(event))))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// The event of model-backed `screen`'s hot key on `key`, if the screen is up and has one.
pub(super) fn nav_hot_key(screen: ScreenId, key: nav::HotKey) -> Option<MenuEvent> {
    mailbox(|m| m.nav.model_of(screen).and_then(|model| model.hot_key(key)))
}

/// A keyboard, text or window event to the top screen; for a paste into its focused input (`focused`), the
/// platform's clipboard is read here, on the window's thread.
pub(super) fn deliver_key(event: Event, focused: bool) {
    let pasted = (focused && ee_iced::events::is_paste(&event)).then(ee_base::plat_winit::clipboard_text).flatten();
    mailbox(|m| {
        if pasted.is_some() {
            m.clipboard_in = pasted;
        }
        m.events.push((event, None));
    });
}

/// Updates `text_focused` synchronously when a left mouse press is delivered to the top iced screen,
/// so the very first keystroke after clicking into a text input in the same frame is consumed by iced
/// instead of leaking to a game hotkey.
pub(super) fn update_focus_on_mouse(
    event: &Event,
    point: Point,
    focusable_bounds: &[Rectangle],
    text_focused: &mut bool,
) {
    if matches!(event, Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left))) {
        *text_focused = focusable_bounds.iter().any(|r| r.contains(point));
    }
}

pub(crate) fn offer_mouse(event: Event) -> bool {
    let pointer = crate::ui_runtime::ui_objects::mouse().map_or_else(Default::default, |mouse| mouse.position());
    let point = Point::new(pointer.x, pointer.y);
    mailbox(|m| {
        let Some(top) = m.stack.last().copied() else { return false };
        // A drag that starts on the map keeps its release even if the pointer crosses a panel.
        if top == ScreenId::Hud && m.hud.world_capture() {
            return false;
        }
        let over_panel = hud::is_point_in_rects(point, &m.hud_hit_rects);
        let took = takes_mouse(top.passes_through(), &event, over_panel, &mut m.hud_mouse_captured);
        if took {
            update_focus_on_mouse(&event, point, &m.focusable_bounds, &mut m.text_focused);
            // The game pointer can already be back on the map when the next frame
            // draws. Deliver each HUD click where it passed the panel hit test.
            m.events.push((event, (top == ScreenId::Hud).then_some(point)));
        }
        took
    })
}
