//! The lobby's host over the C++ calls (`lobby_form.rs`; `UI Events/EEScreens.cpp`), its state and the functions the
//! user interface thread calls (`EEUserInterface.cpp`'s posted lobby updates). The lobby's form (26) is model-backed
//! (`setup_model.rs`): its controls are the iced runtime's model, its screen on the screen stack.
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use crate::lobby::setup::Command;
use std::sync::Mutex;

use crate::lobby::lobby_form::*;
use crate::lobby::setup_model::{check_label, ControlOp, LobbyAct, LobbyPage};

use crate::menu::menus_ffi::Form;
use crate::menu::save_load::EE_SCREENS_OP_POST_EVENT;

use crate::ui_host::{game_calls, game_cpp::Ffi};

/// The lobby's state (the UI thread's; locked only around its own reads and writes).
static LOBBY: Mutex<LobbyForm> = Mutex::new(LobbyForm::new());

/// The posted event that opens the lobby's form (the session's `OpenForm(kFormLobby)`: the top form swapped for it;
/// the form is model-backed, so it has no form object to post).
pub(crate) const EE_SCREENS_LE_OPEN_FORM: u32 = 0x1a28;

/// The form's events' runs at most a call (a fired event may fire another).
const FIRED_LIMIT: usize = 256;

/// Apply a model update, then run any triggers it fired with their own control ids.
fn on_model<R>(
    mut host: LobbyFormHost,
    f: impl FnOnce(&mut dyn LobbyHost, &mut ee_sim::World) -> R,
    sim_world: &mut ee_sim::World,
) -> R {
    let r = f(&mut host, sim_world);
    for _ in 0..FIRED_LIMIT {
        let Some((event, control)) = crate::iced_ui::with_lobby(|m| m.fired.pop_front()) else { break };
        let mut h = LobbyFormHost::new(control);
        crate::lobby::lobby_form::dispatch(&mut h, &LOBBY, event, sim_world);
    }
    r
}

/// One of the lobby's posted events or a button on its load screen.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> bool {
    dispatch_on(event, 0, sim_world)
}

pub(crate) fn answer_boot(player: LobbyPlayer, accepted: bool, sim_world: &mut ee_sim::World) {
    let event = if accepted { EE_SCREENS_LE_BOOT_YES } else { EE_SCREENS_LE_BOOT_NO };
    let mut host = LobbyFormHost::new(0);
    host.boot = Some(player);
    host.page = LobbyPage::for_event(event);
    on_model(host, |h, sim_world| crate::lobby::lobby_form::dispatch(h, &LOBBY, event, sim_world), sim_world);
}

/// A control event names its screen by event type and the control by index.
fn dispatch_on(event: u32, entity: u32, sim_world: &mut ee_sim::World) -> bool {
    if event == EE_SCREENS_LE_OPEN_FORM {
        open(true, sim_world);
        return true;
    }
    if !is_lobby_event(event) || matches!(event, EE_SCREENS_LE_BOOT_YES | EE_SCREENS_LE_BOOT_NO) {
        return false;
    }
    let mut host = LobbyFormHost::new(entity);
    host.page = LobbyPage::for_event(event);
    on_model(host, |h, sim_world| crate::lobby::lobby_form::dispatch(h, &LOBBY, event, sim_world), sim_world)
}

/// The form's open event set (`SetEvent`).
pub(crate) fn set_open_event(event: u32) {
    crate::iced_ui::with_lobby(|m| m.open_event = event);
}

/// The session's `OpenForm(kFormLobby)`, posted to the UI thread (the form has no object to post).
pub(crate) fn post_open(sim_world: &mut ee_sim::World) {
    game_calls::call(
        &mut Ffi,
        0,
        EE_SCREENS_OP_POST_EVENT,
        EE_SCREENS_LE_OPEN_FORM,
        0,
        0,
        0,
        sim_world,
        crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner,
    );
}

/// The single player server's `Push(kFormLobby)`: at once, as the manager's push was (the server's lobby updates
/// that follow find the form current).
pub(crate) fn push(sim_world: &mut ee_sim::World) {
    open(false, sim_world);
}

/// The form opened (`OpenForm`: the toolkit's top form swapped for it; `Push`: pushed on it): its controls as their
/// table rows have them, the screen pushed on the screen stack, its open event.
fn open(swap: bool, sim_world: &mut ee_sim::World) {
    let event = crate::iced_ui::with_lobby(|m| {
        m.reset();
        m.open_event
    });
    if crate::iced_ui::nav_top_form() != Some(LE_FORM_LOBBY) {
        if swap && !crate::iced_ui::nav_pop(sim_world) {
            // The previous screen may still be a toolkit screen.
            crate::ui_host::scr_direct::manager_pop(sim_world);
        }
        crate::iced_ui::nav_push(LE_FORM_LOBBY, sim_world);
    }
    if event != 0 {
        dispatch(event, sim_world);
    }
}

/// A control of the form picked, checked or clicked as a person does (the fixture's commands): the control's
/// trigger event run.
pub(crate) fn act(control: u32, act: LobbyAct, sim_world: &mut ee_sim::World) {
    crate::iced_ui::with_lobby(|m| match act {
        LobbyAct::Pick(line) => {
            m.pick(control, line);
        }
        LobbyAct::Check(checked) => m.check(control, checked),
        LobbyAct::Click => m.click(control),
    });
    on_model(LobbyFormHost::new(0), |_, _sim_world| (), sim_world);
}

/// Direct UI command. Only programmatic changes made by its handlers
/// may queue subsequent triggers for `on_model` to drain.
pub(crate) fn run_setup(command: Command, sim_world: &mut ee_sim::World) {
    if crate::iced_ui::with_lobby(|model| model.accept(command)) {
        on_model(LobbyFormHost::new(0), |h, world| apply_setup(h, &LOBBY, command, world), sim_world);
    }
}

/// Setup controls live in LobbyControls. The load screen and shared game operations use
/// the common screen host without a toolkit form or entity.
pub(crate) struct LobbyFormHost {
    game: Form,
    entity: u32,
    page: LobbyPage,
    boot: Option<LobbyPlayer>,
}

impl LobbyFormHost {
    pub(crate) fn new(entity: u32) -> Self {
        Self { game: Form(core::ptr::null_mut(), core::ptr::null_mut()), entity, boot: None, page: LobbyPage::Setup }
    }
}

impl LobbyHost for LobbyFormHost {
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        {
            let world = &*sim_world;
            world.tech().epoch_titles()
        }
    }

    fn call(&mut self, form: u32, request: crate::lobby::lobby_form::LobbyCall, sim_world: &mut ee_sim::World) -> u32 {
        if request == LobbyCall::BootFree {
            self.boot = None;
            return 0;
        }
        if matches!(request, LobbyCall::BootRefuse(_)) {
            if let Some(player) = self.boot.as_ref() {
                game_calls::boot_refuse(&mut Ffi, player);
            }
            return 0;
        }
        if let LobbyCall::FormVisible(a) | LobbyCall::CurrentFormIs(a) = request {
            return (crate::iced_ui::nav_top_form() == Some(a)) as u32;
        }
        if self.page.on_lobby(form) {
            if request == LobbyCall::EntityIndex {
                return self.entity;
            }
            if let Ok(control_op) = ControlOp::try_from(request) {
                return crate::iced_ui::with_lobby(|m| m.apply(control_op));
            }
        }
        let (op, [a, b, c, d]) = request.host_fields();
        self.game.op(op, a, b, c, d, sim_world)
    }
    fn close_form(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn text_checked(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        if let LobbyText::CheckLabel(control) = field {
            if self.page.on_lobby(form) {
                return check_label(control).map(|id| self.string(id));
            }
        }
        let (which, arg) = field.host_fields();
        self.game.get_checked(which, arg, sim_world)
    }
    fn put_text(&mut self, form: u32, target: TextTarget, text: &[u8], sim_world: &mut ee_sim::World) -> u32 {
        match target {
            TextTarget::BootQuestion => {
                if let Some(player) = self.boot.take() {
                    crate::menu::dialog_inputs_ffi::show(
                        crate::menu::dialog::EE_SCREENS_DIALOG_QUESTION,
                        crate::menu::dialog::request::Request::boot(text, player),
                        false,
                    );
                }
            }
            TextTarget::Label(control) if self.page.on_lobby(form) => {
                crate::iced_ui::with_lobby(|m| m.control(control).text = text.to_vec())
            }
            TextTarget::Append(control) if self.page.on_lobby(form) => {
                crate::iced_ui::with_lobby(|m| m.control(control).append(text))
            }
            TextTarget::Insert { control, line } if self.page.on_lobby(form) => {
                crate::iced_ui::with_lobby(|m| m.control(control).insert(line, text))
            }
            _ => {
                let (which, arg) = target.host_fields();
                return self.game.put(which, arg, text, sim_world);
            }
        }
        0
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        game_calls::string(id)
    }
    fn selection(&mut self, form: u32, control: u32) -> (bool, u32) {
        if self.page.on_lobby(form) {
            return crate::iced_ui::with_lobby(|m| m.control(control).current());
        }
        // The file picker has a file list but no combo boxes.
        (false, 0)
    }
    fn player(&mut self, source: u32, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
        if source == EE_SCREENS_LE_SOURCE_BOOT {
            return self.boot.clone().unwrap_or_default();
        }
        crate::lobby::lobby_calls::player(&mut Ffi, source, index, sim_world)
    }
    fn put_player(&mut self, source: u32, index: u32, player: &LobbyPlayer, sim_world: &ee_sim::World) {
        if source == EE_SCREENS_LE_SOURCE_BOOT {
            self.boot = Some(player.clone());
            return;
        }
        crate::lobby::lobby_calls::put_player(&mut Ffi, source, index, player, sim_world)
    }
    fn options(&mut self, source: u32, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
        crate::lobby::lobby_calls::options(&mut Ffi, source, sim_world)
    }
}

/// `LobbyUpdatePlayer`: the given parts (`LobbyShowPlayer`'s flags) of one slot's row.
pub fn ee_screens_lobby_update_player(slot: i32, flags: i32, sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| update_player(h, &LOBBY, slot, flags, sim_world), sim_world);
}

/// `LobbyUpdateGameOptions`: the lobby's game options redrawn.
pub fn ee_screens_lobby_update_game_options(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| update_game_options(h, sim_world), sim_world);
}

/// `LobbyUpdateForm`: the lobby's end epoch, its events and its controls enabled.
pub fn ee_screens_lobby_update_form(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| update_form(h, &LOBBY, sim_world), sim_world);
}

/// `LobbyShowTransferProgress`: a client's file transfer on its row.
pub fn ee_screens_lobby_show_transfer_progress(slot: u8, progress: u8, sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| show_transfer_progress(h, slot, progress, sim_world), sim_world);
}

/// An option of the lobby's options (`EEMGameOptions`' numbers, `EE_SCREENS_OPTION_*`; 0 the load type, 17 the
/// victory flag) set to `value` (the C++ `long`'s: truncated to `c_long`; a flag is set when non-zero).
pub fn ee_screens_lobby_set_option(option: u32, value: i64, sim_world: &ee_sim::World) {
    use crate::lobby::options::*;
    let v = value as i32;
    let on = v != 0;
    crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |o| match option as i32 {
        0 => o.mLoadType = v as u32,
        EE_SCREENS_OPTION_MAP_SIZE => o.mMapSize = v as u32,
        EE_SCREENS_OPTION_RESOURCES => o.mResources = v as u32,
        EE_SCREENS_OPTION_EPOCH_START => o.mEpochStart = v,
        EE_SCREENS_OPTION_EPOCH_END => o.mEpochEnd = v,
        EE_SCREENS_OPTION_UNIT_LIMIT => o.mUnitLimit = v as u32,
        EE_SCREENS_OPTION_WONDERS => o.mWondersForVictory = v as u32,
        EE_SCREENS_OPTION_VARIANT => o.mVariant = v as u32,
        EE_SCREENS_OPTION_DIFFICULTY => o.mDifficulty = v as u32,
        EE_SCREENS_OPTION_SPEED => o.mGameSpeed = v as u32,
        EE_SCREENS_OPTION_RECORD_GAMES => o.mRecordGames = on,
        EE_SCREENS_OPTION_CUSTOM_CIVS => o.mAllowCustomCivs = on,
        EE_SCREENS_OPTION_REVEAL_MAP => o.mRevealMap = on,
        EE_SCREENS_OPTION_LOCK_TEAMS => o.mLockTeams = on,
        EE_SCREENS_OPTION_LOCK_SPEED => o.mLockSpeed = on,
        EE_SCREENS_OPTION_CHEAT_CODES => o.mCheatCodes = on,
        17 => o.mVictory = on,
        _ => {}
    });
}
