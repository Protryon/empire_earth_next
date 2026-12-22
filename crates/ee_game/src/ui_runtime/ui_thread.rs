//! The UI thread's message switch (`EEUserInterface::HandleMessage`, the 0x401..0x443 thread messages;
//! `User Interface Thread/EEUserInterface.cpp`). The window's events are in `window_events.rs`.
//!
//! It is decisions over host calls: every call into the UI manager, the forms, the graphics thread, the world's
//! lock and the thread object is one host op ([`UiHost`], `EE_SCREENS_UI_OP_*`), asked in the original's order, as
//! often as the original asked it. Plain reads with no side effect (a global's NULL test, the current form, a form by
//! id) are ops too, asked where the original read them.

use crate::menu::chat_log::ChatLogEntry;

/// The host: one op with up to three arguments (pointers and values as `i64`) and its answer.
pub trait UiHost {
    /// Leaving a match with only Gaia recorded skips the post-game summary.
    fn only_gaia_recorded(&mut self, world: &mut ee_sim::World) -> bool {
        world.stats_history.records.len() == 1
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, sim_world: &mut ee_sim::World) -> i64;

    /// A payload is consumed even if the receiving HUD has closed. Only the
    /// message host owns chat deliveries, other event hosts have none.
    fn take_chat(&mut self, _entry: usize) -> Option<ChatLogEntry> {
        None
    }
    fn show_chat(&mut self, _line: &ChatLogEntry, _sim_world: &mut ee_sim::World) {}
    fn log_chat(&mut self, _line: ChatLogEntry) {}
}

// ---- the thread messages' ops (`ee_screenscpp_ui_message`)
/// `this->PauseGraphics()`.
pub const EE_SCREENS_UI_OP_PAUSE: u32 = 1;
/// `this->ResumeGraphics()`.
pub const EE_SCREENS_UI_OP_RESUME: u32 = 2;
/// A lock: a = 0 `gUIManager->LockUIForCopyData()`, 1 the world's read lock, 2 its write lock.
pub const EE_SCREENS_UI_OP_LOCK: u32 = 3;
/// The matching unlock (a as for `LOCK`).
pub const EE_SCREENS_UI_OP_UNLOCK: u32 = 4;
/// `gUIManager != NULL`.
pub const EE_SCREENS_UI_OP_HAS_MANAGER: u32 = 5;
/// `gUIManager->mMainGameForm` (a pointer, 0 when none).
pub const EE_SCREENS_UI_OP_MAIN_FORM: u32 = 6;
/// `gUIManager->mScenarioEditorForm` (a pointer, 0 when none).
pub const EE_SCREENS_UI_OP_EDITOR_FORM: u32 = 7;
/// `gUIManager->GetCurrentForm()`.
pub const EE_SCREENS_UI_OP_CURRENT_FORM: u32 = 8;
/// `gUIManager->GetFormByID(a)`.
pub const EE_SCREENS_UI_OP_FORM_BY_ID: u32 = 9;
/// `gUIManager->SwapForm(a)`.
pub const EE_SCREENS_UI_OP_SWAP: u32 = 10;
/// `gUIManager->Push(a)`.
pub const EE_SCREENS_UI_OP_PUSH: u32 = 11;
/// `gUIManager->Pop()`.
pub const EE_SCREENS_UI_OP_POP: u32 = 12;
/// `gUIManager->PopTo(a)`.
pub const EE_SCREENS_UI_OP_POP_TO: u32 = 13;
/// `gUIManager->IsFormOnStack(a)`.
pub const EE_SCREENS_UI_OP_ON_STACK: u32 = 14;
/// `gUIManager->IsFormVisible(a)`.
pub const EE_SCREENS_UI_OP_VISIBLE: u32 = 15;
/// `gUIManager->RedrawAll()`.
pub const EE_SCREENS_UI_OP_REDRAW: u32 = 16;
/// Operation 17 in the original loading-screen trace, now translated to a screen ID.
#[cfg(test)]
pub const EE_SCREENS_UI_OP_STATUS_VALUE: u32 = 17;
/// `this->ResizeGameScreen(gGameWindowWidth, gGameWindowHeight, true, true)`.
pub const EE_SCREENS_UI_OP_RESIZE_GAME: u32 = 18;
/// `this->ResizeGameScreen(EEMenuWidth(), EEMenuHeight(), true, false)`.
pub const EE_SCREENS_UI_OP_RESIZE_MENU: u32 = 19;
/// `gGameScreenActive = true` (under the write lock).
pub const EE_SCREENS_UI_OP_SCREEN_ACTIVE: u32 = 20;
/// `gDataPreLoading->PostLoadGame(false, false)`.
pub const EE_SCREENS_UI_OP_POST_LOAD_GAME: u32 = 21;
/// `this->ShowEpochName()`.
pub const EE_SCREENS_UI_OP_SHOW_EPOCH_NAME: u32 = 22;
/// The main game form's `UpdateBackgroundMedia(true)`.
pub const EE_SCREENS_UI_OP_BACKGROUND_MEDIA: u32 = 23;
/// `this->mIsUpdating = a`.
pub const EE_SCREENS_UI_OP_SET_UPDATING: u32 = 24;
/// `this->mIsQuitting = true`.
pub const EE_SCREENS_UI_OP_SET_QUITTING: u32 = 25;
/// `this->LoadSavedGame(a)`.
pub const EE_SCREENS_UI_OP_LOAD_SAVED_GAME: u32 = 26;
/// Consume the posted event identified by queue key a and dispatch it with entity b.
pub const EE_SCREENS_UI_OP_PROCESS_EVENT: u32 = 27;
/// `gGraphics->PostPause() == kErrorOK`.
pub const EE_SCREENS_UI_OP_GFX_POST_PAUSE: u32 = 28;
/// `gGraphics->mIsPaused`.
pub const EE_SCREENS_UI_OP_GFX_PAUSED: u32 = 29;
/// `PlatSleep(1)`.
pub const EE_SCREENS_UI_OP_SLEEP: u32 = 30;
/// `gGraphics->PostResume()`.
pub const EE_SCREENS_UI_OP_GFX_POST_RESUME: u32 = 31;
/// The quick load action a: `mIsLoad = true`, `mGameState = &gGameState`, `gUserInterface->PostAction`, its
/// `Dereference`.
pub const EE_SCREENS_UI_OP_QUICK_LOAD: u32 = 32;
/// `this->ShowLoadingText(a)`.
pub const EE_SCREENS_UI_OP_LOADING_TEXT: u32 = 33;
/// `this->SaveAndTestScenario()`.
pub const EE_SCREENS_UI_OP_SAVE_AND_TEST: u32 = 34;
/// `EEResetGraphicsValues()`.
pub const EE_SCREENS_UI_OP_RESET_GFX_VALUES: u32 = 35;
/// The screen capture a: its event made, `gGraphics->PostScreenShot`, the wait, the event destroyed, its surface
/// released when it has a width, the capture deleted.
pub const EE_SCREENS_UI_OP_SCREEN_CAPTURE: u32 = 36;
/// `EEPostGraphicsAll()`.
pub const EE_SCREENS_UI_OP_POST_GFX_ALL: u32 = 37;
/// `this->CloseScenarioEditor()`.
pub const EE_SCREENS_UI_OP_CLOSE_EDITOR: u32 = 38;
/// `this->EnterScenarioEditor(a != 0)`.
pub const EE_SCREENS_UI_OP_ENTER_EDITOR: u32 = 39;
/// `this->CancelGame()`.
pub const EE_SCREENS_UI_OP_CANCEL_GAME: u32 = 40;
/// `this->StartLoadingFromEditor()`.
pub const EE_SCREENS_UI_OP_LOAD_FROM_EDITOR: u32 = 41;
/// `this->TestScenario()`.
pub const EE_SCREENS_UI_OP_TEST_SCENARIO: u32 = 42;
/// The main game form's `mRefreshGroup = true`.
pub const EE_SCREENS_UI_OP_REFRESH_GROUP: u32 = 43;
/// The error dialog's callback data a: whether its `mCallback` is set.
pub const EE_SCREENS_UI_OP_ERROR_HAS_CALLBACK: u32 = 44;
/// The error dialog's callback data a: `mCallback(mData)`.
pub const EE_SCREENS_UI_OP_ERROR_CALLBACK: u32 = 45;
/// `delete` the form a.
pub const EE_SCREENS_UI_OP_DELETE_FORM: u32 = 46;
/// `delete` the error dialog's callback data a.
pub const EE_SCREENS_UI_OP_DELETE_ERROR_DATA: u32 = 47;
// (52..58: the play-movie (0x41c) and movie-done (0x41d) messages' ops, gone with the movies)
/// The main game form's `ShowInformation` of the dialog message a.
pub const EE_SCREENS_UI_OP_SHOW_INFORMATION: u32 = 59;
/// The dialog message a's text into the chat log (a new entry of type 1, `AddEntry`, deleted).
pub const EE_SCREENS_UI_OP_DIALOG_LOG: u32 = 60;
/// `delete` the dialog message a.
pub const EE_SCREENS_UI_OP_DELETE_DIALOG: u32 = 61;
/// The host has gone: `EESetQuitFlag`, the boot action posted, the client disconnected, deleted and made anew.
pub const EE_SCREENS_UI_OP_HOST_GONE: u32 = 62;
/// The main game form's `UpdateIconBar()`, then `this->mIconBarUpdatePosted = false`.
pub const EE_SCREENS_UI_OP_UPDATE_ICON_BAR: u32 = 63;
/// `this->ChangeRasterizer(a, b)`.
pub const EE_SCREENS_UI_OP_CHANGE_RASTERIZER: u32 = 64;
/// The main game form's `PauseInformation()` (a != 0) or `ResumeInformation()`.
pub const EE_SCREENS_UI_OP_INFORMATION: u32 = 65;
/// `this->ShowCivilizationBuilder(a, the low byte of b as a bool, false)` (message 0x420), or with c != 0
/// `ShowCivilizationBuilder(0, false, true)` (0x41f).
pub const EE_SCREENS_UI_OP_CIV_BUILDER: u32 = 66;
/// `gUserInterface->PostEvent(a, NULL)`.
pub const EE_SCREENS_UI_OP_POST_EVENT: u32 = 67;
/// The main game form's `HideMessages()`.
pub const EE_SCREENS_UI_OP_HIDE_MESSAGES: u32 = 68;
/// The scenario editor form's `SelectTab((unsigned char)a, b)`.
pub const EE_SCREENS_UI_OP_SELECT_TAB: u32 = 69;
/// `this->RestartGame()`.
pub const EE_SCREENS_UI_OP_RESTART: u32 = 70;
/// The main game form's control a (an `EEUIBSavedGroup`): `Refresh()`.
pub const EE_SCREENS_UI_OP_SAVED_GROUP: u32 = 71;
/// `this->OpenSelectServer()`.
pub const EE_SCREENS_UI_OP_SELECT_SERVER: u32 = 72;
/// `this->ShowMessageOfTheDay(*a, *b)`.
pub const EE_SCREENS_UI_OP_MOTD: u32 = 73;
/// `delete` the wide string a.
pub const EE_SCREENS_UI_OP_DELETE_WSTRING: u32 = 74;
/// The lobby's updates: a = 0 `ee_screens_lobby_update_player(b, c)`, 1 `..._update_game_options()`,
/// 2 `..._show_transfer_progress(b, c)`, 3 `..._update_form()`.
pub const EE_SCREENS_UI_OP_LOBBY: u32 = 75;
/// `this->ShowLagStatus(a, b != 0)`.
pub const EE_SCREENS_UI_OP_LAG: u32 = 76;
/// `this->mMessageQueueDone->Set()`.
pub const EE_SCREENS_UI_OP_QUEUE_DONE: u32 = 77;
/// The screen stack's oldest queued request run (`iced_ui::take_screen_request`: a model-backed screen pushed or
/// swapped in).
pub const EE_SCREENS_UI_OP_SCREEN_REQUEST: u32 = 78;
/// `gUIManager->GetCurrentForm() == GetFormByID(a)`: the top screen of all is form a's (a model-backed screen by its
/// form id, the screen stack's top).
pub const EE_SCREENS_UI_OP_CURRENT_FORM_IS: u32 = 79;
/// The screens' `SwapForm` / `Push` of form a by its id (a model-backed screen goes on the screen stack).
pub const EE_SCREENS_UI_OP_SWAP_ID: u32 = 80;
pub const EE_SCREENS_UI_OP_PUSH_ID: u32 = 81;
/// `gUIManager->IsFormVisible(GetFormByID(a))`: form a's screen is drawn.
pub const EE_SCREENS_UI_OP_VISIBLE_ID: u32 = 82;
/// Form a's status bar b `SetCurrentRangeValue(c)` (the loading screen's: its model's).
pub const EE_SCREENS_UI_OP_STATUS_VALUE_ID: u32 = 83;

/// `SwitchToForm` or `OpenForm` of a model-backed screen (`iced_ui::nav`): it has no form for the message to carry,
/// so the request waits on the screen stack's queue and the message has no parameter; the UI thread runs it as 0x414
/// and 0x40d ran theirs.
pub const EE_SCREENS_UI_MSG_SCREEN_REQUEST: u32 = 0x450;

const SCREENS_UI_LOCK_UI: i64 = 0;
const SCREENS_UI_LOCK_READ: i64 = 1;
const SCREENS_UI_LOCK_WRITE: i64 = 2;

// the forms by id (`ee/EEUIManager.h`)
const SCREENS_UI_FORM_SINGLE_PLAYER_LOAD: i64 = 13;
const SCREENS_UI_FORM_SCENARIO_INTRO: i64 = 19;
const SCREENS_UI_FORM_SPLASH: i64 = 23;
const SCREENS_UI_FORM_LOBBY: i64 = 26;
/// The splash form's load status bar (`kSplashLoadStatus`).
const SCREENS_UI_SPLASH_LOAD_STATUS: i64 = 2;

struct Ops<'a, H: UiHost>(&'a mut H);

impl<H: UiHost> Ops<'_, H> {
    fn o(&mut self, op: u32, sim_world: &mut ee_sim::World) -> i64 {
        self.0.op(op, 0, 0, 0, sim_world)
    }
    fn a(&mut self, op: u32, a: i64, sim_world: &mut ee_sim::World) -> i64 {
        self.0.op(op, a, 0, 0, sim_world)
    }
    fn ab(&mut self, op: u32, a: i64, b: i64, sim_world: &mut ee_sim::World) -> i64 {
        self.0.op(op, a, b, 0, sim_world)
    }
    fn lock(&mut self, kind: i64, sim_world: &mut ee_sim::World) {
        self.a(EE_SCREENS_UI_OP_LOCK, kind, sim_world);
    }
    fn unlock(&mut self, kind: i64, sim_world: &mut ee_sim::World) {
        self.a(EE_SCREENS_UI_OP_UNLOCK, kind, sim_world);
    }
    /// `gUIManager != NULL && gUIManager->mMainGameForm != NULL`.
    fn has_main(&mut self, sim_world: &mut ee_sim::World) -> bool {
        self.o(EE_SCREENS_UI_OP_HAS_MANAGER, sim_world) != 0 && self.o(EE_SCREENS_UI_OP_MAIN_FORM, sim_world) != 0
    }
    /// The graphics thread paused: false when `PostPause` fails, else after waiting for its flag.
    fn pause_graphics_thread(&mut self, sim_world: &mut ee_sim::World) -> bool {
        if self.o(EE_SCREENS_UI_OP_GFX_POST_PAUSE, sim_world) == 0 {
            return false;
        }
        while self.o(EE_SCREENS_UI_OP_GFX_PAUSED, sim_world) == 0 {
            self.o(EE_SCREENS_UI_OP_SLEEP, sim_world);
        }
        true
    }
    /// Paused graphics, the UI's copy lock and the world's read lock around `f`.
    fn paused_ui_read(&mut self, f: impl FnOnce(&mut Self, &mut ee_sim::World), sim_world: &mut ee_sim::World) {
        self.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
        self.lock(SCREENS_UI_LOCK_UI, sim_world);
        self.lock(SCREENS_UI_LOCK_READ, sim_world);
        f(self, sim_world);
        self.unlock(SCREENS_UI_LOCK_READ, sim_world);
        self.unlock(SCREENS_UI_LOCK_UI, sim_world);
        self.o(EE_SCREENS_UI_OP_RESUME, sim_world);
    }
    /// The splash form's status bar `control` set to `value` when the splash form is visible (0x443), by its id (the
    /// loading screen is model-backed: no form).
    fn splash_status(&mut self, control: i64, value: i64, sim_world: &mut ee_sim::World) {
        self.lock(SCREENS_UI_LOCK_UI, sim_world);
        if self.a(EE_SCREENS_UI_OP_VISIBLE_ID, SCREENS_UI_FORM_SPLASH, sim_world) != 0 {
            self.0.op(EE_SCREENS_UI_OP_STATUS_VALUE_ID, SCREENS_UI_FORM_SPLASH, control, value, sim_world);
        }
        self.unlock(SCREENS_UI_LOCK_UI, sim_world);
    }
}

/// `EEUserInterface::HandleMessage(message, p1, p2)`: one UI thread message.
pub fn handle_message(host: &mut impl UiHost, message: u32, p1: i64, p2: i64, sim_world: &mut ee_sim::World) {
    let mut h = Ops(host);
    match message {
        0x407 => {
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.o(EE_SCREENS_UI_OP_RESIZE_GAME, sim_world);
            // (by form id: the scenario intro is a screen of the screen stack, no form)
            let swap = h.a(EE_SCREENS_UI_OP_CURRENT_FORM_IS, SCREENS_UI_FORM_LOBBY, sim_world) != 0
                || h.a(EE_SCREENS_UI_OP_CURRENT_FORM_IS, SCREENS_UI_FORM_SINGLE_PLAYER_LOAD, sim_world) != 0
                || h.a(EE_SCREENS_UI_OP_CURRENT_FORM_IS, SCREENS_UI_FORM_SCENARIO_INTRO, sim_world) != 0;
            // (the loading screen by its id too)
            h.a(
                if swap { EE_SCREENS_UI_OP_SWAP_ID } else { EE_SCREENS_UI_OP_PUSH_ID },
                SCREENS_UI_FORM_SPLASH,
                sim_world,
            );
            h.lock(SCREENS_UI_LOCK_WRITE, sim_world);
            h.o(EE_SCREENS_UI_OP_SCREEN_ACTIVE, sim_world);
            h.unlock(SCREENS_UI_LOCK_WRITE, sim_world);
            h.o(EE_SCREENS_UI_OP_POST_LOAD_GAME, sim_world);
            // gUIManager->FnE123D(): an empty body
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x404 => {
            h.o(EE_SCREENS_UI_OP_SHOW_EPOCH_NAME, sim_world);
        }
        0x403 => {
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            h.lock(SCREENS_UI_LOCK_READ, sim_world);
            h.o(EE_SCREENS_UI_OP_BACKGROUND_MEDIA, sim_world);
            h.unlock(SCREENS_UI_LOCK_READ, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x402 => {
            h.a(EE_SCREENS_UI_OP_SET_UPDATING, p1, sim_world);
        }
        // WM_QUIT, kThreadMessageQuit
        0x12 | 0x401 => {
            h.o(EE_SCREENS_UI_OP_SET_QUITTING, sim_world);
        }
        0x408 => {
            h.a(EE_SCREENS_UI_OP_LOAD_SAVED_GAME, p1, sim_world);
        }
        0x40e => {
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.lock(SCREENS_UI_LOCK_READ, sim_world);
            h.ab(EE_SCREENS_UI_OP_PROCESS_EVENT, p1, p2, sim_world);
            h.unlock(SCREENS_UI_LOCK_READ, sim_world);
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x40d => h.paused_ui_read(
            |h, sim_world| {
                h.a(EE_SCREENS_UI_OP_SWAP, p1, sim_world);
            },
            sim_world,
        ),
        0x40c => {
            if h.pause_graphics_thread(sim_world) {
                h.a(EE_SCREENS_UI_OP_QUICK_LOAD, p1, sim_world);
            }
        }
        0x40b => {
            h.a(EE_SCREENS_UI_OP_LOADING_TEXT, p1, sim_world);
        }
        0x40a => {
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            if h.o(EE_SCREENS_UI_OP_HAS_MANAGER, sim_world) != 0
                && h.a(EE_SCREENS_UI_OP_CURRENT_FORM_IS, SCREENS_UI_FORM_SPLASH, sim_world) != 0
            {
                h.0.op(
                    EE_SCREENS_UI_OP_STATUS_VALUE_ID,
                    SCREENS_UI_FORM_SPLASH,
                    SCREENS_UI_SPLASH_LOAD_STATUS,
                    p1,
                    sim_world,
                );
            }
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x40f => {
            h.o(EE_SCREENS_UI_OP_SAVE_AND_TEST, sim_world);
        }
        0x41b => {
            let keep_cursor = p2 > 0;
            if !keep_cursor {
                h.o(EE_SCREENS_UI_OP_RESET_GFX_VALUES, sim_world);
            }
            h.a(EE_SCREENS_UI_OP_SCREEN_CAPTURE, p1, sim_world);
            if !keep_cursor {
                h.o(EE_SCREENS_UI_OP_POST_GFX_ALL, sim_world);
            }
            h.o(EE_SCREENS_UI_OP_REDRAW, sim_world);
        }
        0x410 => {
            h.o(EE_SCREENS_UI_OP_CLOSE_EDITOR, sim_world);
        }
        0x411 => {
            h.a(EE_SCREENS_UI_OP_ENTER_EDITOR, (p1 > 0) as i64, sim_world);
        }
        0x412 => {
            h.o(EE_SCREENS_UI_OP_CANCEL_GAME, sim_world);
        }
        0x413 => {
            h.o(EE_SCREENS_UI_OP_LOAD_FROM_EDITOR, sim_world);
        }
        0x415 => {
            h.o(EE_SCREENS_UI_OP_TEST_SCENARIO, sim_world);
        }
        0x416 => {
            if h.o(EE_SCREENS_UI_OP_MAIN_FORM, sim_world) != 0 {
                h.o(EE_SCREENS_UI_OP_REFRESH_GROUP, sim_world);
            }
        }
        0x419 => h.paused_ui_read(
            |h, sim_world| {
                if p1 == 0 {
                    h.o(EE_SCREENS_UI_OP_POP, sim_world);
                } else {
                    h.a(EE_SCREENS_UI_OP_POP_TO, p1, sim_world);
                }
            },
            sim_world,
        ),
        0x414 => h.paused_ui_read(
            |h, sim_world| {
                h.a(EE_SCREENS_UI_OP_PUSH, p1, sim_world);
            },
            sim_world,
        ),
        EE_SCREENS_UI_MSG_SCREEN_REQUEST => h.paused_ui_read(
            |h, sim_world| {
                h.o(EE_SCREENS_UI_OP_SCREEN_REQUEST, sim_world);
            },
            sim_world,
        ),
        0x417 => {
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            if h.a(EE_SCREENS_UI_OP_ON_STACK, p1, sim_world) == 0 {
                if h.a(EE_SCREENS_UI_OP_ERROR_HAS_CALLBACK, p2, sim_world) != 0 {
                    h.lock(SCREENS_UI_LOCK_READ, sim_world);
                    h.a(EE_SCREENS_UI_OP_ERROR_CALLBACK, p2, sim_world);
                    h.unlock(SCREENS_UI_LOCK_READ, sim_world);
                }
                if p1 != 0 {
                    h.a(EE_SCREENS_UI_OP_DELETE_FORM, p1, sim_world);
                }
                h.a(EE_SCREENS_UI_OP_DELETE_ERROR_DATA, p2, sim_world);
            }
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x418 => {
            let visible = h.has_main(sim_world);
            let Some(line) = h.0.take_chat(p1 as usize) else { return };
            if visible {
                h.lock(SCREENS_UI_LOCK_UI, sim_world);
                h.0.show_chat(&line, sim_world);
                h.unlock(SCREENS_UI_LOCK_UI, sim_world);
                if line.kind != 2 {
                    h.0.log_chat(line);
                }
            }
        }
        0x422 => {
            if h.has_main(sim_world) {
                h.lock(SCREENS_UI_LOCK_UI, sim_world);
                h.a(EE_SCREENS_UI_OP_SHOW_INFORMATION, p1, sim_world);
                h.unlock(SCREENS_UI_LOCK_UI, sim_world);
            }
            h.a(EE_SCREENS_UI_OP_DIALOG_LOG, p1, sim_world);
            if p1 != 0 {
                h.a(EE_SCREENS_UI_OP_DELETE_DIALOG, p1, sim_world);
            }
        }
        0x429 => {
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.o(EE_SCREENS_UI_OP_RESIZE_GAME, sim_world);
            h.lock(SCREENS_UI_LOCK_READ, sim_world);
            h.o(EE_SCREENS_UI_OP_POP, sim_world);
            h.unlock(SCREENS_UI_LOCK_READ, sim_world);
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x430 => {
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.o(EE_SCREENS_UI_OP_RESIZE_MENU, sim_world);
            if p2 <= 0 {
                h.o(EE_SCREENS_UI_OP_POP, sim_world);
            } else {
                h.o(EE_SCREENS_UI_OP_HOST_GONE, sim_world);
            }
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x424 => {
            if !h.has_main(sim_world) {
                return;
            }
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            h.lock(SCREENS_UI_LOCK_READ, sim_world);
            h.o(EE_SCREENS_UI_OP_UPDATE_ICON_BAR, sim_world);
            h.unlock(SCREENS_UI_LOCK_READ, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x41e => {
            if !h.pause_graphics_thread(sim_world) {
                return;
            }
            h.ab(EE_SCREENS_UI_OP_CHANGE_RASTERIZER, p1, p2, sim_world);
            h.o(EE_SCREENS_UI_OP_GFX_POST_RESUME, sim_world);
            while h.o(EE_SCREENS_UI_OP_GFX_PAUSED, sim_world) != 0 {
                h.o(EE_SCREENS_UI_OP_SLEEP, sim_world);
            }
            h.o(EE_SCREENS_UI_OP_REDRAW, sim_world);
        }
        0x427 => {
            if !h.has_main(sim_world) {
                return;
            }
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            // `(unsigned long)inParameter1 > 0`: the low 32 bits
            h.a(EE_SCREENS_UI_OP_INFORMATION, (p1 as u32 != 0) as i64, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x420 => {
            h.0.op(EE_SCREENS_UI_OP_CIV_BUILDER, p1, p2, 0, sim_world);
        }
        0x432 => {
            if h.o(EE_SCREENS_UI_OP_MAIN_FORM, sim_world) != 0 {
                h.o(EE_SCREENS_UI_OP_HIDE_MESSAGES, sim_world);
            }
        }
        0x421 => {
            if h.o(EE_SCREENS_UI_OP_EDITOR_FORM, sim_world) == 0 {
                return;
            }
            h.o(EE_SCREENS_UI_OP_PAUSE, sim_world);
            h.lock(SCREENS_UI_LOCK_WRITE, sim_world);
            h.ab(EE_SCREENS_UI_OP_SELECT_TAB, p1, p2, sim_world);
            h.unlock(SCREENS_UI_LOCK_WRITE, sim_world);
            h.o(EE_SCREENS_UI_OP_RESUME, sim_world);
        }
        0x426 => {
            // the main game form's FnE123D (an empty body) when it is the current form
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x428 => {
            h.o(EE_SCREENS_UI_OP_RESTART, sim_world);
        }
        0x435 => {
            if !h.has_main(sim_world) {
                return;
            }
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            h.lock(SCREENS_UI_LOCK_READ, sim_world);
            let main = h.o(EE_SCREENS_UI_OP_MAIN_FORM, sim_world);
            if h.a(EE_SCREENS_UI_OP_VISIBLE, main, sim_world) != 0 {
                h.a(EE_SCREENS_UI_OP_SAVED_GROUP, p1.wrapping_add(0xd3), sim_world);
            }
            h.unlock(SCREENS_UI_LOCK_READ, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        0x441 => {
            h.o(EE_SCREENS_UI_OP_SELECT_SERVER, sim_world);
        }
        0x440 => {
            h.ab(EE_SCREENS_UI_OP_MOTD, p1, p2, sim_world);
            if p1 != 0 {
                h.a(EE_SCREENS_UI_OP_DELETE_WSTRING, p1, sim_world);
            }
            if p2 != 0 {
                h.a(EE_SCREENS_UI_OP_DELETE_WSTRING, p2, sim_world);
            }
        }
        0x41f => {
            h.0.op(EE_SCREENS_UI_OP_CIV_BUILDER, 0, 0, 1, sim_world);
        }
        0x436..=0x439 => {
            let (kind, a, b) = match message {
                0x436 => (0, p1, p2),
                0x437 => (1, 0, 0),
                0x439 => (2, p1 as u8 as i64, p2 as u8 as i64),
                _ => (3, 0, 0),
            };
            h.lock(SCREENS_UI_LOCK_UI, sim_world);
            h.0.op(EE_SCREENS_UI_OP_LOBBY, kind, a, b, sim_world);
            h.unlock(SCREENS_UI_LOCK_UI, sim_world);
        }
        // 0x442 falls into 0x443, which falls into 0x431
        0x442 => {
            h.ab(EE_SCREENS_UI_OP_LAG, p1 as u16 as i64, (p2 as u32 != 0) as i64, sim_world);
            h.splash_status(p1.wrapping_add(0x14), p2, sim_world);
            h.o(EE_SCREENS_UI_OP_QUEUE_DONE, sim_world);
        }
        0x443 => {
            h.splash_status(p1.wrapping_add(0x14), p2, sim_world);
            h.o(EE_SCREENS_UI_OP_QUEUE_DONE, sim_world);
        }
        0x431 => {
            h.o(EE_SCREENS_UI_OP_QUEUE_DONE, sim_world);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
