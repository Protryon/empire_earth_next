//! The live lobby host applies setup controls to the iced model and sends
//! game requests to typed helpers. Posted UI events update the same lobby.
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::Command;
use std::cell::RefCell;

use crate::lobby::lobby_form::*;
use crate::lobby::setup_model::{check_label, ControlOp, Fire, LobbyAct, LobbyPage};

use crate::iced_ui::nav::Trigger;
use crate::iced_ui::{nav::model_backed, ScreenId};
use crate::menu::menus_ffi::{self, Form};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, game_texts, game_view, texts_calls};

// The lobby's state, the UI thread's: a handler borrows it only around its own reads and writes, because the calls it
// makes may run another handler.
thread_local! {
    static LOBBY: RefCell<LobbyForm> = const { RefCell::new(LobbyForm::new()) };
}

fn with_form<R>(f: impl FnOnce(&RefCell<LobbyForm>) -> R) -> R {
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby form's state");
    LOBBY.with(f)
}

/// Keeps `header` as the lobby's save, for its options and its slots.
pub(crate) fn keep_save(header: Header) {
    let replaced = with_form(|s| s.borrow_mut().keep_save(header));
    drop(replaced);
}

pub(crate) fn saved_options() -> Option<usize> {
    with_form(|s| s.borrow().saved_options())
}

pub(crate) fn saved_players() -> u32 {
    with_form(|s| s.borrow().saved_players())
}

/// The random map's copy of the game options.
pub(crate) fn random_map_options() -> Option<usize> {
    with_form(|s| s.borrow().random_map)
}

pub(crate) fn keep_random_map_options(options: usize) {
    with_form(|s| s.borrow_mut().random_map = Some(options));
}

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
        with_form(|s| crate::lobby::lobby_form::dispatch(&mut h, s, event, sim_world));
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
    on_model(host, |h, sim_world| with_form(|s| crate::lobby::lobby_form::dispatch(h, s, event, sim_world)), sim_world);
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
    on_model(host, |h, sim_world| with_form(|s| crate::lobby::lobby_form::dispatch(h, s, event, sim_world)), sim_world)
}

/// The form's open event set (`SetEvent`).
pub(crate) fn set_open_event(event: u32) {
    crate::iced_ui::with_lobby(|m| m.open_event = event);
}

/// The session's `OpenForm(kFormLobby)`, posted to the UI thread (the form has no object to post).
pub(crate) fn post_open() {
    crate::lobby::lobby_calls::post_open(&mut Ffi);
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
    if crate::iced_ui::nav_top() != Some(ScreenId::RandomMap) {
        if swap && !crate::iced_ui::nav_pop(sim_world) {
            // The previous screen may still be a toolkit screen.
            crate::ui_host::scr_direct::manager_pop(sim_world);
        }
        crate::iced_ui::nav_push(ScreenId::RandomMap, sim_world);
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
        on_model(LobbyFormHost::new(0), |h, world| with_form(|s| apply_setup(h, s, command, world)), sim_world);
    }
}

/// Setup controls live in LobbyControls. The load screen and shared reads use
/// the common screen host without a toolkit form or entity.
pub(crate) struct LobbyFormHost {
    entity: u32,
    page: LobbyPage,
    boot: Option<LobbyPlayer>,
}

impl LobbyFormHost {
    pub(crate) fn new(entity: u32) -> Self {
        Self { entity, boot: None, page: LobbyPage::Setup }
    }
}

/// A text up to its first 0 byte.
fn name_of(text: &[u8]) -> &[u8] {
    ee_base::ustring::until_nul(text)
}

/// A request that is neither the setup screen's nor the game's: the file picker's lists and labels, the screens and
/// the session. The setup's control requests do nothing on another screen.
fn screen_call(request: LobbyCall, sim_world: &mut ee_sim::World) -> u32 {
    match request {
        LobbyCall::IsServer => return game_view::is_server(&mut Ffi).into(),
        LobbyCall::IsClient => return game_view::is_client(&mut Ffi).into(),
        LobbyCall::HeaderPlayers => return game_view::header_players(&mut Ffi),
        LobbyCall::FormListSelected { list_form, control } => {
            // (the form + 1, or 0: the screen pushed last)
            let screen = list_form.checked_sub(1).map_or_else(crate::iced_ui::nav_event_screen, model_backed);
            return screen.map_or(0, |screen| {
                menus_ffi::on_model(screen, |m| m.list_selection_checked(control).unwrap_or(u32::MAX))
            });
        }
        LobbyCall::Show { control, mode } => Form::model().on_top(|m| m.set_display_mode(control, mode)),
        LobbyCall::TriggerHere { control, trigger, event } => {
            if let Some(trigger) = Trigger::of(trigger.trigger()) {
                Form::model().on_top(|m| m.set_trigger(control, trigger, event));
            }
        }
        // (a button's press is the iced screen's)
        LobbyCall::Trigger { form, control, trigger: Fire::Selection, event } => {
            if let Some(screen) = model_backed(form) {
                menus_ffi::on_model(screen, |m| m.set_selection_event(control, event));
            }
        }
        LobbyCall::OpenEvent { form, event } => {
            if let Some(screen) = model_backed(form) {
                crate::iced_ui::set_open_event(screen, event);
            }
        }
        LobbyCall::Pop => crate::iced_ui::close_top(sim_world),
        LobbyCall::Push(form) => {
            if let Some(screen) = model_backed(form) {
                crate::iced_ui::navigate(screen, false, sim_world);
            }
        }
        _ => {}
    }
    0
}

impl LobbyHost for LobbyFormHost {
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        {
            let world = sim_world;
            world.tech().epoch_titles()
        }
    }

    fn call(&mut self, form: u32, request: LobbyCall, sim_world: &mut ee_sim::World) -> u32 {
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
        if let Some(result) = crate::lobby::lobby_calls::game_call(&mut Ffi, request, sim_world) {
            return result;
        }
        screen_call(request, sim_world)
    }
    fn close_form(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn text_checked(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        Some(match field {
            LobbyText::CheckLabel(control) if self.page.on_lobby(form) => {
                return check_label(control).map(|id| self.string(id));
            }
            LobbyText::CheckLabel(_) => Vec::new(),
            LobbyText::Engine(engine) => texts_calls::engine_name(&mut Ffi, engine),
            LobbyText::GeneratorDisplay(index) => texts_calls::generator_display(&mut Ffi, index),
            LobbyText::GeneratorName(index) => texts_calls::generator_name(&mut Ffi, index),
            LobbyText::MapDisplay(source) => game_texts::map_display(&mut Ffi, source, sim_world),
            LobbyText::MapType => game_view::map_type(&mut Ffi, EE_SCREENS_LE_SOURCE_LOBBY, sim_world),
            LobbyText::MissingFiles => game_view::missing_files(&mut Ffi),
            LobbyText::SelectedFile(line) => crate::iced_ui::nav_event_screen()
                .map_or_else(Vec::new, |screen| menus_ffi::on_model(screen, |m| m.list_line(LE_LOAD_LIST, line))),
            LobbyText::SavedExtension => game_view::saved_game_extension(&mut Ffi),
            LobbyText::ScenarioExtension => game_view::scenario_extension(&mut Ffi),
            LobbyText::SavedName => game_view::last_saved_game(&mut Ffi),
            LobbyText::ScenarioName => game_view::last_scenario(&mut Ffi),
        })
    }
    fn put_text(&mut self, form: u32, target: TextTarget, text: &[u8], sim_world: &mut ee_sim::World) -> u32 {
        match target {
            TextTarget::BootQuestion => {
                if let Some(player) = self.boot.take() {
                    crate::menu::dialog_inputs_ffi::show(
                        crate::menu::dialog::Display::Question,
                        crate::menu::dialog::request::Request::boot(text, player),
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
            TextTarget::Label(control) => Form::model().set_label(control, text),
            TextTarget::Append(_) | TextTarget::Insert { .. } => {}
            TextTarget::Message => Ffi.tp_message(EeScreensShimText::of(text), true),
            TextTarget::MapType => Ffi.tp_le_map_type(EeScreensShimText::of(text), sim_world),
            TextTarget::SendMapType(line) => Ffi.tp_le_send_map_type(line, EeScreensShimText::of(text)),
            TextTarget::CheckLoad => return game_texts::check_load(&mut Ffi, text, sim_world),
            TextTarget::OpenHeader(load_type) => {
                return game_texts::open_lobby_header(&mut Ffi, load_type, text, sim_world);
            }
            TextTarget::SavedName => Ffi.tp_load_saved_name(EeScreensShimText::of(name_of(text))),
            TextTarget::ScenarioName => Ffi.tp_load_scenario_name(EeScreensShimText::of(name_of(text))),
            TextTarget::FileList => {
                // (extension\0directory\0name: the files listed, the name chosen)
                let mut parts = text.split(|&b| b == 0);
                let mut part = || parts.next().unwrap_or_default();
                let (extension, directory, name) = (part(), part(), part());
                crate::menu::save_load_ffi::fill_files(ScreenId::InGameLoad, LE_LOAD_LIST, directory, extension, name);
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
    on_model(
        LobbyFormHost::new(0),
        |h, sim_world| with_form(|s| update_player(h, s, slot, flags, sim_world)),
        sim_world,
    );
}

/// `LobbyUpdateGameOptions`: the lobby's game options redrawn.
pub fn ee_screens_lobby_update_game_options(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| update_game_options(h, sim_world), sim_world);
}

/// `LobbyUpdateForm`: the lobby's end epoch, its events and its controls enabled.
pub fn ee_screens_lobby_update_form(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| with_form(|s| update_form(h, s, sim_world)), sim_world);
    if crate::iced_ui::nav_top() == Some(ScreenId::RandomMap) {
        crate::iced_ui::with_lobby(|m| m.updated = true); // (update_form leaves a lobby that is not on top alone)
    }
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
