//! The UI thread's message switch (`EEUserInterface::HandleMessage`, the 0x401..0x450 thread messages;
//! `User Interface Thread/EEUserInterface.cpp`). The window's events are in `window_events.rs`.
//!
//! It is decisions over host calls ([`MessageHost`]): the forms, the graphics thread, the locks and the thread object
//! are asked in the original's order, as often as the original asked them. The message codes and the two words of a
//! message are the queue's; each arm reads its words into what its call takes. The live host is in
//! `ui_message_calls.rs`.

use crate::menu::chat_log::ChatLogEntry;
use crate::ui_runtime::ui_game::BuilderRequest;
use crate::ui_runtime::world_form::FormKey;
use ee_sim::World;

/// The locks a message is handled under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiLock {
    /// The UI's copy lock.
    Frame,
    WorldRead,
    WorldWrite,
}

/// What changed in the lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LobbyUpdate {
    Player { slot: i32, flags: i32 },
    Options,
    TransferProgress { slot: u8, progress: u8 },
    Form,
}

/// What the message switch asks of the UI thread's object, its forms and the game.
pub(crate) trait MessageHost {
    // ---- the locks and the graphics thread

    fn lock(&mut self, lock: UiLock);
    fn unlock(&mut self, lock: UiLock);
    /// Pause the graphics thread for a message.
    fn pause_graphics(&mut self);
    fn resume_graphics(&mut self);
    /// Ask the graphics thread to pause: whether it was asked.
    fn post_graphics_pause(&mut self) -> bool;
    fn post_graphics_resume(&mut self);
    fn graphics_paused(&mut self) -> bool;
    /// A millisecond's sleep.
    fn sleep(&mut self);
    /// `ChangeRasterizer(rasterizer, screen)`.
    fn change_rasterizer(&mut self, rasterizer: i32, screen: i32, world: &mut World);

    // ---- the screens

    /// The UI manager lives.
    fn has_manager(&mut self) -> bool;
    fn has_main_form(&mut self) -> bool;
    fn has_editor_form(&mut self) -> bool;
    fn main_form_visible(&mut self) -> bool;
    /// The top screen of all is the form `id`'s.
    fn current_form_is(&mut self, id: u32) -> bool;
    /// The screen of the form `id` is drawn.
    fn screen_visible(&mut self, id: u32) -> bool;
    fn swap_screen(&mut self, id: u32, world: &mut World);
    fn push_screen(&mut self, id: u32, world: &mut World);
    /// The screen stack's oldest queued request run.
    fn run_screen_request(&mut self, world: &mut World);
    fn swap_form(&mut self, form: Option<FormKey>, world: &mut World);
    fn push_form(&mut self, form: Option<FormKey>, world: &mut World);
    /// Close the top screen.
    fn pop(&mut self, world: &mut World);
    fn pop_to(&mut self, form: FormKey, world: &mut World);
    fn on_stack(&mut self, form: Option<FormKey>) -> bool;
    fn delete_form(&mut self, form: FormKey, world: &mut World);
    fn redraw(&mut self);
    /// The game screen at the game window's size.
    fn resize_to_game(&mut self, world: &mut World);
    /// The game screen at the menus' size.
    fn resize_to_menu(&mut self, world: &mut World);
    /// `gGameScreenActive = true` (under the write lock).
    fn activate_game_screen(&mut self, world: &mut World);
    /// The status bar `bar` of the form `id`'s screen.
    fn set_bar(&mut self, id: u32, bar: u32, value: i32);
    /// The string `text` on the loading screen while it is the current one.
    fn show_loading_text(&mut self, text: i64);
    fn select_editor_tab(&mut self, tab: u8, page: i64, world: &mut World);

    // ---- the main game form

    /// The local player's epoch name in the title.
    fn show_epoch_name(&mut self, world: &mut World);
    fn update_background_media(&mut self, world: &mut World);
    fn refresh_group(&mut self);
    /// The icon bar updated, its post acknowledged.
    fn update_icon_bar(&mut self, world: &mut World);
    fn hide_messages(&mut self, world: &mut World);
    /// The information shown paused, or resumed.
    fn pause_information(&mut self, paused: bool, world: &mut World);
    /// The saved group's button, by its control.
    fn refresh_saved_group(&mut self, control: u32, world: &mut World);

    // ---- the dialogs and the chat

    /// The queued dialog `key` as the main form's information.
    fn show_information(&mut self, key: usize, world: &mut World);
    /// The queued dialog's text into the chat log.
    fn log_dialog(&mut self, key: usize);
    fn delete_dialog(&mut self, key: usize);
    /// The error box's answer `key` has a callback.
    fn has_error_callback(&mut self, key: usize) -> bool;
    fn call_error_callback(&mut self, key: usize, world: &mut World);
    fn delete_error_data(&mut self, key: usize);
    /// A payload is consumed even if the receiving HUD has closed.
    fn take_chat(&mut self, key: usize) -> Option<ChatLogEntry>;
    fn show_chat(&mut self, line: &ChatLogEntry);
    fn log_chat(&mut self, line: ChatLogEntry);

    // ---- the thread and its queue

    /// The posted event `key` taken from the queue and run.
    fn process_event(&mut self, key: usize, world: &mut World);
    /// A quick load action posted for the queued save `key`, which is released.
    fn quick_load(&mut self, key: usize, world: &mut World);
    fn quit(&mut self);
    /// Release the poster that waits for the queue's end.
    fn queue_done(&mut self);

    // ---- the game

    /// The load of the game set up in the lobby, posted.
    fn post_load(&mut self);
    fn save_and_test_scenario(&mut self, world: &mut World);
    fn test_scenario(&mut self, world: &mut World);
    fn load_from_editor(&mut self, world: &mut World);
    /// The host has gone: the client booted, disconnected and made anew.
    fn host_gone(&mut self, world: &mut World);
    fn show_civilization_builder(&mut self, request: BuilderRequest, world: &mut World);
    fn update_lobby(&mut self, update: LobbyUpdate, world: &mut World);
    fn show_lag_status(&mut self, player: u32, lagging: bool, world: &mut World);
}

/// `SwitchToForm` or `OpenForm` of a model-backed screen (`iced_ui::nav`): it has no form for the message to carry,
/// so the request waits on the screen stack's queue and the message has no parameter; the UI thread runs it as 0x414
/// and 0x40d ran theirs.
pub const EE_SCREENS_UI_MSG_SCREEN_REQUEST: u32 = 0x450;

// the forms by id (`ee/EEUIManager.h`)
const FORM_SINGLE_PLAYER_LOAD: u32 = 13;
const FORM_SCENARIO_INTRO: u32 = 19;
const FORM_SPLASH: u32 = 23;
const FORM_LOBBY: u32 = 26;
/// The splash form's load status bar (`kSplashLoadStatus`), and the bar of the first loading player.
const SPLASH_LOAD_STATUS: u32 = 2;
const SPLASH_PLAYER_STATUS: i64 = 0x14;
/// The main game form's first saved group button.
const SAVED_GROUP_FIRST: i64 = 0xd3;

/// `gUIManager != NULL && gUIManager->mMainGameForm != NULL`.
fn has_main(h: &mut impl MessageHost) -> bool {
    h.has_manager() && h.has_main_form()
}

/// The graphics thread paused: false when `PostPause` fails, else after waiting for its flag.
fn pause_graphics_thread(h: &mut impl MessageHost) -> bool {
    if !h.post_graphics_pause() {
        return false;
    }
    while !h.graphics_paused() {
        h.sleep();
    }
    true
}

/// `run` under the locks, taken in their order and released in the other.
fn locked<H: MessageHost>(h: &mut H, locks: &[UiLock], run: impl FnOnce(&mut H)) {
    for &lock in locks {
        h.lock(lock);
    }
    run(h);
    for &lock in locks.iter().rev() {
        h.unlock(lock);
    }
}

/// Paused graphics, the UI's copy lock and the world's read lock around `run`.
fn paused_ui_read<H: MessageHost>(h: &mut H, run: impl FnOnce(&mut H)) {
    h.pause_graphics();
    locked(h, &[UiLock::Frame, UiLock::WorldRead], run);
    h.resume_graphics();
}

/// The bar of the loading player `player` set to `value` when the splash form is visible (0x443).
fn splash_status(h: &mut impl MessageHost, player: i64, value: i64) {
    locked(h, &[UiLock::Frame], |h| {
        if h.screen_visible(FORM_SPLASH) {
            h.set_bar(FORM_SPLASH, player.wrapping_add(SPLASH_PLAYER_STATUS) as u32, value as i32);
        }
    });
}

/// `EEUserInterface::HandleMessage(message, p1, p2)`: one UI thread message, inside a World edit. The messages that stop
/// the running game (0x408, 0x410, 0x411, 0x412, 0x428) and the screen capture (0x41b) never come here: the loop takes
/// them with the World released (`ui_game::run`).
pub(crate) fn handle_message(h: &mut impl MessageHost, message: u32, p1: i64, p2: i64, world: &mut World) {
    let form = FormKey::from_word(p1 as usize);
    match message {
        0x407 => {
            h.pause_graphics();
            h.resize_to_game(world);
            let swap = h.current_form_is(FORM_LOBBY)
                || h.current_form_is(FORM_SINGLE_PLAYER_LOAD)
                || h.current_form_is(FORM_SCENARIO_INTRO);
            if swap {
                h.swap_screen(FORM_SPLASH, world);
            } else {
                h.push_screen(FORM_SPLASH, world);
            }
            locked(h, &[UiLock::WorldWrite], |h| h.activate_game_screen(world));
            h.post_load();
            // gUIManager->FnE123D(): an empty body
            h.resume_graphics();
        }
        0x404 => h.show_epoch_name(world),
        0x403 => locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| h.update_background_media(world)),
        // WM_QUIT, kThreadMessageQuit
        0x12 | 0x401 => h.quit(),
        0x40e => {
            h.pause_graphics();
            locked(h, &[UiLock::WorldRead], |h| h.process_event(p1 as usize, world));
            h.resume_graphics();
        }
        0x40d => paused_ui_read(h, |h| h.swap_form(form, world)),
        0x40c => {
            if pause_graphics_thread(h) {
                h.quick_load(p1 as usize, world);
            }
        }
        0x40b => h.show_loading_text(p1),
        0x40a => locked(h, &[UiLock::Frame], |h| {
            if h.has_manager() && h.current_form_is(FORM_SPLASH) {
                h.set_bar(FORM_SPLASH, SPLASH_LOAD_STATUS, p1 as i32);
            }
        }),
        0x40f => h.save_and_test_scenario(world),
        0x413 => h.load_from_editor(world),
        0x415 => h.test_scenario(world),
        0x416 => {
            if h.has_main_form() {
                h.refresh_group();
            }
        }
        0x419 => paused_ui_read(h, |h| match form {
            None => h.pop(world),
            Some(form) => h.pop_to(form, world),
        }),
        0x414 => paused_ui_read(h, |h| h.push_form(form, world)),
        EE_SCREENS_UI_MSG_SCREEN_REQUEST => paused_ui_read(h, |h| h.run_screen_request(world)),
        0x417 => {
            let error = p2 as usize;
            h.pause_graphics();
            locked(h, &[UiLock::Frame], |h| {
                if h.on_stack(form) {
                    return;
                }
                if h.has_error_callback(error) {
                    locked(h, &[UiLock::WorldRead], |h| h.call_error_callback(error, world));
                }
                if let Some(form) = form {
                    h.delete_form(form, world);
                }
                h.delete_error_data(error);
            });
            h.resume_graphics();
        }
        0x418 => {
            let visible = has_main(h);
            let Some(line) = h.take_chat(p1 as usize) else { return };
            if visible {
                locked(h, &[UiLock::Frame], |h| h.show_chat(&line));
                if line.kind != 2 {
                    h.log_chat(line);
                }
            }
        }
        0x422 => {
            let dialog = p1 as usize;
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.show_information(dialog, world));
            }
            h.log_dialog(dialog);
            if dialog != 0 {
                h.delete_dialog(dialog);
            }
        }
        0x429 => {
            h.pause_graphics();
            h.resize_to_game(world);
            locked(h, &[UiLock::WorldRead], |h| h.pop(world));
            h.resume_graphics();
        }
        0x430 => {
            h.pause_graphics();
            h.resize_to_menu(world);
            if p2 <= 0 {
                h.pop(world);
            } else {
                h.host_gone(world);
            }
            h.resume_graphics();
        }
        0x424 => {
            if has_main(h) {
                locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| h.update_icon_bar(world));
            }
        }
        0x41e => {
            if !pause_graphics_thread(h) {
                return;
            }
            h.change_rasterizer(p1 as i32, p2 as i32, world);
            h.post_graphics_resume();
            while h.graphics_paused() {
                h.sleep();
            }
            h.redraw();
        }
        0x427 => {
            if has_main(h) {
                // `(unsigned long)inParameter1 > 0`: the low 32 bits
                locked(h, &[UiLock::Frame], |h| h.pause_information(p1 as u32 != 0, world));
            }
        }
        0x420 => {
            let request = BuilderRequest::Civilization { civ: p1 as usize, editor: p2 as u8 != 0 };
            h.show_civilization_builder(request, world);
        }
        0x432 => {
            if h.has_main_form() {
                h.hide_messages(world);
            }
        }
        0x421 => {
            if !h.has_editor_form() {
                return;
            }
            h.pause_graphics();
            locked(h, &[UiLock::WorldWrite], |h| h.select_editor_tab(p1 as u8, p2, world));
            h.resume_graphics();
        }
        // the main game form's FnE123D (an empty body) when it is the current form
        0x426 => locked(h, &[UiLock::Frame], |_| {}),
        0x435 => {
            if !has_main(h) {
                return;
            }
            locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| {
                if h.main_form_visible() {
                    h.refresh_saved_group(p1.wrapping_add(SAVED_GROUP_FIRST) as u32, world);
                }
            });
        }
        0x41f => h.show_civilization_builder(BuilderRequest::Player, world),
        0x436..=0x439 => {
            let update = match message {
                0x436 => LobbyUpdate::Player { slot: p1 as i32, flags: p2 as i32 },
                0x437 => LobbyUpdate::Options,
                0x439 => LobbyUpdate::TransferProgress { slot: p1 as u8, progress: p2 as u8 },
                _ => LobbyUpdate::Form,
            };
            locked(h, &[UiLock::Frame], |h| h.update_lobby(update, world));
        }
        // 0x442 falls into 0x443, which falls into 0x431
        0x442 => {
            h.show_lag_status(u32::from(p1 as u16), p2 as u32 != 0, world);
            splash_status(h, p1, p2);
            h.queue_done();
        }
        0x443 => {
            splash_status(h, p1, p2);
            h.queue_done();
        }
        // `UiSignal::QueueDone`: EE-SIM's driver waits for it
        0x431 => h.queue_done(),
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests;
