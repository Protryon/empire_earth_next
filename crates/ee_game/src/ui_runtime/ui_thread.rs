//! What the UI thread does for each signal of its queue (`EEUserInterface::HandleMessage`; `User Interface
//! Thread/EEUserInterface.cpp`). The window's events are in `window_events.rs`.
//!
//! It is decisions over host calls ([`MessageHost`]): the forms, the graphics thread, the locks and the thread object
//! are asked in the original's order, as often as the original asked them. The live host is in `ui_message_calls.rs`.

use crate::input::mouse_modes::MouseMode;
use crate::menu::chat_log::ChatLogEntry;
use crate::menu::dialog::request::Answer;
use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::ui_game::BuilderRequest;
use crate::ui_runtime::ui_objects::{QueuedDialog, UiSignal};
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
    /// The start of loading waits until a joining player's lobby is hidden: whether it does.
    fn defer_join_loading(&mut self) -> bool {
        false
    }
    /// Ask the graphics thread to pause: whether it was asked.
    fn post_graphics_pause(&mut self) -> bool;
    fn post_graphics_resume(&mut self);
    fn graphics_paused(&mut self) -> bool;
    /// A millisecond's sleep.
    fn sleep(&mut self);
    fn change_rasterizer(&mut self, world: &mut World);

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
    /// The HUD (`game`) or the editor in the loading screen's place.
    fn show_main_screen(&mut self, game: bool, world: &mut World);
    fn set_hud_mode(&mut self, mode: MouseMode, cursor_locked: Option<bool>, world: &mut World);
    fn show_backgrounds(&mut self, show: bool, world: &mut World);
    fn show_selection(&mut self, world: &mut World);
    fn bind_dock(&mut self, dock: Option<i32>);
    /// Close the top screen.
    fn pop(&mut self, world: &mut World);
    fn pop_to(&mut self, form: FormKey, world: &mut World);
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
    fn show_loading_text(&mut self, text: i32);
    fn select_editor_tab(&mut self, tab: u8, page: i32, world: &mut World);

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

    /// The dialog `key` as the main form's information.
    fn show_information(&mut self, key: usize, dialog: &QueuedDialog, world: &mut World);
    /// The dialog's text into the chat log.
    fn log_dialog(&mut self, dialog: &QueuedDialog);
    /// What the closed message box's answer asks for.
    fn run_answer(&mut self, answer: Answer, world: &mut World);
    fn show_chat(&mut self, line: &ChatLogEntry);
    fn log_chat(&mut self, line: ChatLogEntry);

    // ---- the thread and its queue

    fn process_event(&mut self, event: &UiEvent, world: &mut World);
    /// A quick load action posted.
    fn quick_load(&mut self, world: &mut World);
    fn quit(&mut self);
    /// Release the poster that waits for the queue's end.
    fn queue_done(&mut self);

    // ---- the game

    /// The load of the game set up in the lobby, posted.
    fn post_load(&mut self);
    fn save_and_test_scenario(&mut self, world: &mut World);
    fn test_scenario(&mut self, world: &mut World);
    fn load_from_editor(&mut self, world: &mut World);
    fn show_civilization_builder(&mut self, request: BuilderRequest, world: &mut World);
    fn update_lobby(&mut self, update: LobbyUpdate, world: &mut World);
    fn show_lag_status(&mut self, player: u32, lagging: bool, world: &mut World);
}

// the forms by id (`ee/EEUIManager.h`)
const FORM_SINGLE_PLAYER_LOAD: u32 = 13;
const FORM_SCENARIO_INTRO: u32 = 19;
const FORM_SPLASH: u32 = 23;
const FORM_LOBBY: u32 = 26;
/// The splash form's load status bar (`kSplashLoadStatus`), and the bar of the first loading player.
const SPLASH_LOAD_STATUS: u32 = 2;
const SPLASH_PLAYER_STATUS: i32 = 0x14;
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

/// The bar of the loading player `player` set to `value` when the splash form is visible.
fn splash_status(h: &mut impl MessageHost, player: i32, value: i32) {
    locked(h, &[UiLock::Frame], |h| {
        if h.screen_visible(FORM_SPLASH) {
            h.set_bar(FORM_SPLASH, player.wrapping_add(SPLASH_PLAYER_STATUS) as u32, value);
        }
    });
}

/// One signal handled inside a World edit. The signals that stop the running game and the screen capture never come
/// here: the loop takes them with the World released (`ui_game::run`).
pub(crate) fn handle_signal(h: &mut impl MessageHost, signal: UiSignal, world: &mut World) {
    match signal {
        UiSignal::Quit => h.quit(),
        // (a joining player's lobby is still shown: hiding it posts the signal again)
        UiSignal::StartLoading if h.defer_join_loading() => {}
        UiSignal::StartLoading => {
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
            h.resume_graphics();
        }
        UiSignal::LoadFromEditor => h.load_from_editor(world),
        UiSignal::ShowEpochName => h.show_epoch_name(world),
        UiSignal::BackgroundMedia => {
            locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| h.update_background_media(world))
        }
        UiSignal::Event(event) => {
            h.pause_graphics();
            locked(h, &[UiLock::WorldRead], |h| h.process_event(&event, world));
            h.resume_graphics();
        }
        UiSignal::OpenForm(form) => paused_ui_read(h, |h| h.swap_form(form, world)),
        UiSignal::PushForm(form) => paused_ui_read(h, |h| h.push_form(form, world)),
        // The graphics thread is paused already, and stays so until every player has loaded.
        UiSignal::ShowMainScreen { game } => locked(h, &[UiLock::Frame], |h| h.show_main_screen(game, world)),
        UiSignal::HudMode { mode, cursor_locked } => {
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.set_hud_mode(mode, cursor_locked, world));
            }
        }
        UiSignal::HudBackgrounds(show) => locked(h, &[UiLock::Frame], |h| h.show_backgrounds(show, world)),
        UiSignal::SelectionRecalled => {
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.show_selection(world));
            }
        }
        UiSignal::DockShortcut(dock) => h.bind_dock(dock),
        UiSignal::CloseForm(form) => paused_ui_read(h, |h| match form {
            None => h.pop(world),
            Some(form) => h.pop_to(form, world),
        }),
        UiSignal::ScreenRequest => paused_ui_read(h, |h| h.run_screen_request(world)),
        // the save is released with the signal
        UiSignal::QuickLoad(_save) => {
            if pause_graphics_thread(h) {
                h.quick_load(world);
            }
        }
        UiSignal::LoadingText(text) => h.show_loading_text(text),
        UiSignal::LoadPercent(percent) => locked(h, &[UiLock::Frame], |h| {
            if h.has_manager() && h.current_form_is(FORM_SPLASH) {
                h.set_bar(FORM_SPLASH, SPLASH_LOAD_STATUS, percent as i32);
            }
        }),
        UiSignal::SaveAndTest => h.save_and_test_scenario(world),
        UiSignal::TestScenario => h.test_scenario(world),
        UiSignal::RefreshGroup => {
            if h.has_main_form() {
                h.refresh_group();
            }
        }
        UiSignal::Answer(answer) => {
            h.pause_graphics();
            locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| h.run_answer(answer, world));
            h.resume_graphics();
        }
        UiSignal::Chat(line) => {
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.show_chat(&line));
                if line.kind != 2 {
                    h.log_chat(line);
                }
            }
        }
        UiSignal::Dialog { key, dialog } => {
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.show_information(key, &dialog, world));
            }
            h.log_dialog(&dialog);
        }
        UiSignal::DisplayChanged => {
            h.pause_graphics();
            h.resize_to_game(world);
            locked(h, &[UiLock::WorldRead], |h| h.pop(world));
            h.resume_graphics();
        }
        UiSignal::LoadErrorDismissed => {
            h.pause_graphics();
            h.resize_to_menu(world);
            h.pop(world);
            h.resume_graphics();
        }
        UiSignal::IconBar => {
            if has_main(h) {
                locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| h.update_icon_bar(world));
            }
        }
        UiSignal::ChangeRasterizer => {
            if !pause_graphics_thread(h) {
                return;
            }
            h.change_rasterizer(world);
            h.post_graphics_resume();
            while h.graphics_paused() {
                h.sleep();
            }
            h.redraw();
        }
        UiSignal::PauseInformation(paused) => {
            if has_main(h) {
                locked(h, &[UiLock::Frame], |h| h.pause_information(paused, world));
            }
        }
        UiSignal::CivilizationBuilder(request) => h.show_civilization_builder(request, world),
        UiSignal::HideMessages => {
            if h.has_main_form() {
                h.hide_messages(world);
            }
        }
        UiSignal::SelectTab { tab, page } => {
            if !h.has_editor_form() {
                return;
            }
            h.pause_graphics();
            locked(h, &[UiLock::WorldWrite], |h| h.select_editor_tab(tab, page, world));
            h.resume_graphics();
        }
        // the main game form's FnE123D (an empty body) when it is the current form
        UiSignal::HostMigrated => locked(h, &[UiLock::Frame], |_| {}),
        UiSignal::SavedGroup(group) => {
            if !has_main(h) {
                return;
            }
            locked(h, &[UiLock::Frame, UiLock::WorldRead], |h| {
                if h.main_form_visible() {
                    h.refresh_saved_group(group.wrapping_add(SAVED_GROUP_FIRST) as u32, world);
                }
            });
        }
        UiSignal::Lobby(update) => locked(h, &[UiLock::Frame], |h| h.update_lobby(update, world)),
        // The lag, the percentage and the queue's end: each did the next one's work too.
        UiSignal::LagStatus { lag, active } => {
            h.show_lag_status(u32::from(lag), active, world);
            splash_status(h, i32::from(lag), i32::from(active));
            h.queue_done();
        }
        UiSignal::PlayerLoadPercent { player, percent } => {
            splash_status(h, player, percent as i32);
            h.queue_done();
        }
        UiSignal::QueueDone => h.queue_done(),
        // the loop's own
        UiSignal::LoadSavedGame(_)
        | UiSignal::CloseEditor
        | UiSignal::EnterEditor { .. }
        | UiSignal::CancelGame
        | UiSignal::Capture { .. }
        | UiSignal::Restart => {}
    }
}

#[cfg(test)]
pub(crate) mod tests;
