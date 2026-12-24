//! The live lobby host applies setup controls to the iced model and sends
//! game requests to typed helpers. Posted UI events update the same lobby.
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::Command;
use std::cell::RefCell;

use crate::lobby::lobby_form::*;
use crate::lobby::setup_model::{check_label, ControlOp, Fire, LobbyAct, LobbyPage};

use crate::editor::es_direct;
use crate::iced_ui::nav::Trigger;
use crate::iced_ui::{nav::model_backed, ScreenId};
use crate::menu::menus_ffi::{self, Form};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText, EeScreensShimULongOut, Ffi};
use crate::ui_host::{game_calls, game_texts, game_view, scr_rec, texts_calls};
use ee_sim::app::options::GameOptions;
use ee_sim::app::options_fields::{LobbyOption, SlotField};
use ee_sim::ids::LobbySeat;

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

/// Whether a save is chosen for the lobby.
pub(crate) fn has_save() -> bool {
    with_form(|s| s.borrow().has_save())
}

/// Keeps what a checked save or scenario lacks, each problem ended by a line break, for [`missing`].
pub(crate) fn set_missing(problems: &[Vec<u8>]) {
    let text = problems.iter().flat_map(|problem| [problem.as_slice(), b"\n"]).collect::<Vec<_>>().concat();
    with_form(|s| s.borrow_mut().missing = text);
}

pub(crate) fn missing(out: EeScreensShimOut) {
    with_form(|s| out.0.extend_from_slice(&s.borrow().missing));
}

pub(crate) fn saved_players() -> u32 {
    with_form(|s| s.borrow().saved_players())
}

/// The lobby's options kept as the random map's copy, a new game's, and taken over from it.
pub(crate) fn random_map_options(sim_world: &mut ee_sim::World) {
    let epochs = sim_world.tech().epoch_count();
    with_form(|s| s.borrow_mut().random_map_options(&mut sim_world.lobby_options, epochs));
}

/// The options of `source`, over `read`.
fn with_options<R>(source: LobbySource, read: impl FnOnce(&GameOptions) -> R, sim_world: &ee_sim::World) -> R {
    with_form(|s| read(s.borrow().options(source, &sim_world.lobby_options)))
}

/// The options' values of `source`.
pub(crate) fn read_options(source: LobbySource, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
    with_options(source, scr_rec::read_options, sim_world)
}

/// A slot of `source` and its name; the default for a number past the slots.
pub(crate) fn read_player(source: LobbySource, slot: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
    let read = |options: &GameOptions| options.players.get(slot as usize).map(scr_rec::read_player);
    with_options(source, read, sim_world).unwrap_or_default()
}

/// The name of the map type of `source`.
pub(crate) fn map_type(source: LobbySource, out: EeScreensShimOut, sim_world: &ee_sim::World) {
    with_options(source, |options| out.0.extend_from_slice(options.map_type.bytes()), sim_world);
}

/// The name shown for the map type of `source`.
pub(crate) fn map_display(source: LobbySource, out: EeScreensShimOut, sim_world: &ee_sim::World) {
    with_options(source, |options| es_direct::le_map_display(options.map_type.bytes(), out), sim_world);
}

/// The random map generator of the map type of `source`: 0 and its line, else an error.
pub(crate) fn find_generator(source: LobbySource, line: EeScreensShimULongOut, sim_world: &ee_sim::World) -> i32 {
    with_options(source, |options| es_direct::find_generator(options.map_type.bytes(), line), sim_world)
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
pub(crate) fn dispatch(event: LobbyEvent, sim_world: &mut ee_sim::World) {
    if event == LobbyEvent::OpenForm {
        return open(true, sim_world);
    }
    let mut host = LobbyFormHost::new(0);
    host.page = LobbyPage::for_event(event);
    on_model(host, |h, sim_world| with_form(|s| crate::lobby::lobby_form::dispatch(h, s, event, sim_world)), sim_world);
}

pub(crate) fn answer_boot(player: LobbyPlayer, accepted: bool, sim_world: &mut ee_sim::World) {
    let mut host = LobbyFormHost::new(0);
    host.boot = Some(player);
    on_model(host, |h, sim_world| boot_answer(h, accepted, sim_world), sim_world);
}

/// The form's open event set (`SetEvent`).
pub(crate) fn set_open_event(event: Option<LobbyEvent>) {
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
    if let Some(event) = event {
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
        LobbyCall::Show { control, shown } => Form::model().on_top(|m| m.set_display_mode(control, shown.into())),
        LobbyCall::TriggerHere { control, trigger, event } => {
            // (the load screen's: a button or its list, always with an event)
            let trigger = match trigger {
                Fire::Checked => Trigger::Checked,
                Fire::Unchecked => Trigger::Unchecked,
                Fire::ButtonUp => Trigger::ButtonUp,
                Fire::DoubleClick => Trigger::DoubleClick,
                Fire::RightUp => Trigger::RightButtonUp,
                Fire::Selection => return 0,
            };
            if let Some(event) = event {
                Form::model().on_top(|m| m.set_trigger(control, trigger, event));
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
            LobbyText::MapType => game_view::map_type(&mut Ffi, LobbySource::Lobby, sim_world),
            LobbyText::MissingFiles => game_view::missing_files(&mut Ffi),
            LobbyText::SelectedFile(line) => crate::iced_ui::nav_event_screen()
                .map_or_else(Vec::new, |screen| menus_ffi::on_model(screen, |m| m.list_line(LE_LOAD_LIST, line))),
            LobbyText::SavedExtension => game_view::saved_game_extension(&mut Ffi),
            LobbyText::ScenarioExtension => game_view::scenario_extension(&mut Ffi),
            LobbyText::SavedName => game_view::last_saved_game(&mut Ffi),
            LobbyText::ScenarioName => game_view::last_scenario(&mut Ffi),
        })
    }
    fn put_text(&mut self, form: u32, target: TextTarget, text: &[u8], sim_world: &mut ee_sim::World) {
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
    }
    fn check_file(
        &mut self,
        load: LobbyLoad,
        file: &[u8],
        directory: &[u8],
        sim_world: &mut ee_sim::World,
    ) -> LoadOutcome {
        crate::lobby::lobby_calls::lobby_load(&mut Ffi, file, directory, load, sim_world)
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
    fn player(&mut self, source: LobbySource, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
        if source == LobbySource::Boot {
            return self.boot.clone().unwrap_or_default();
        }
        read_player(source, index, sim_world)
    }
    fn put_player(&mut self, source: LobbySource, index: u32, player: &LobbyPlayer, sim_world: &mut ee_sim::World) {
        if source == LobbySource::Boot {
            self.boot = Some(player.clone());
            return;
        }
        if let Some(slot) = sim_world.lobby_options.players.get_mut(index as usize) {
            scr_rec::write_player(slot, player);
        }
    }
    fn options(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
        read_options(source, sim_world)
    }
}

/// `LobbyUpdatePlayer`: one slot's row, or the part of it that shows one value.
pub fn lobby_update_player(seat: LobbySeat, part: Option<SlotField>, sim_world: &mut ee_sim::World) {
    on_model(
        LobbyFormHost::new(0),
        |h, sim_world| with_form(|s| update_player(h, s, seat.raw().into(), part, sim_world)),
        sim_world,
    );
}

/// `LobbyUpdateGameOptions`: the lobby's game options redrawn.
pub fn lobby_update_game_options(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| update_game_options(h, sim_world), sim_world);
}

/// `LobbyUpdateForm`: the lobby's end epoch, its events and its controls enabled.
pub fn lobby_update_form(sim_world: &mut ee_sim::World) {
    on_model(LobbyFormHost::new(0), |h, sim_world| with_form(|s| update_form(h, s, sim_world)), sim_world);
    if crate::iced_ui::nav_top() == Some(ScreenId::RandomMap) {
        crate::iced_ui::with_lobby(|m| m.updated = true); // (update_form leaves a lobby that is not on top alone)
    }
}

/// An option of the lobby's options set.
pub fn set_option(option: LobbyOption, value: i64, sim_world: &mut ee_sim::World) {
    option.set(&mut sim_world.lobby_options.fields, value);
}
