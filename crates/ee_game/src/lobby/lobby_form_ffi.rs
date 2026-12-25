//! The live lobby host applies setup controls to the iced model and sends
//! game requests to typed helpers. Posted UI events update the same lobby.

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::Command;
use ee_sim::ai::seat::ComputerEngine;
use std::cell::RefCell;

use crate::lobby::lobby_form::*;
use crate::lobby::setup_model::{ControlChange, Fire, LobbyAct};

use crate::editor::es_direct;
use crate::iced_ui::file_picker::FilePickerKind;
use crate::iced_ui::nav::Trigger;
use crate::iced_ui::{with_lobby, ScreenId};
use crate::menu::menus_ffi::{self, Form};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText, EeScreensShimULongOut, Ffi};
use crate::ui_host::{game_calls, game_view, scr_rec, texts_calls};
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

/// The random map generator of the map type of `source`: 0 and its line, else an error.
pub(crate) fn find_generator(source: LobbySource, line: EeScreensShimULongOut, sim_world: &ee_sim::World) -> i32 {
    with_options(source, |options| es_direct::find_generator(options.map_type.bytes(), line), sim_world)
}

/// The form's events' runs at most a call (a fired event may fire another).
const FIRED_LIMIT: usize = 256;

/// Apply a model update, then run any events it fired.
fn on_model(
    f: impl FnOnce(&mut LobbyFormHost, &RefCell<LobbyForm>, &mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    with_form(|s| f(&mut LobbyFormHost, s, sim_world));
    for _ in 0..FIRED_LIMIT {
        let Some((event, seat)) = with_lobby(|m| m.fired.pop_front()) else { break };
        with_form(|s| crate::lobby::lobby_form::dispatch(&mut LobbyFormHost, s, event, seat, sim_world));
    }
}

/// One of the lobby's posted events or a button on its load screen.
pub(crate) fn dispatch(event: LobbyEvent, sim_world: &mut ee_sim::World) {
    if event == LobbyEvent::OpenForm {
        return open(true, sim_world);
    }
    on_model(|h, s, sim_world| crate::lobby::lobby_form::dispatch(h, s, event, None, sim_world), sim_world);
}

pub(crate) fn answer_boot(player: LobbyPlayer, accepted: bool, sim_world: &mut ee_sim::World) {
    on_model(|h, _, sim_world| boot_answer(h, player, accepted, sim_world), sim_world);
}

/// The form's open event set (`SetEvent`).
pub(crate) fn set_open_event(event: Option<LobbyEvent>) {
    with_lobby(|m| m.open_event = event);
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
    let event = with_lobby(|m| {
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

/// A control of the form picked, checked or clicked as a person does (the fixture's commands): its event run.
pub(crate) fn act(control: Control, act: LobbyAct, sim_world: &mut ee_sim::World) {
    with_lobby(|m| match act {
        LobbyAct::Pick(line) => {
            m.pick(control, line);
        }
        LobbyAct::Check(checked) => m.check(control, checked),
        LobbyAct::Click => m.click(control),
    });
    on_model(|_, _, _| (), sim_world);
}

/// Direct UI command. Only programmatic changes made by its handlers
/// may queue subsequent triggers for `on_model` to drain.
pub(crate) fn run_setup(command: Command, sim_world: &mut ee_sim::World) {
    if with_lobby(|model| model.accept(command)) {
        on_model(|h, s, world| apply_setup(h, s, command, world), sim_world);
    }
}

/// A text up to its first 0 byte.
fn name_of(text: &[u8]) -> EeScreensShimText<'_> {
    EeScreensShimText::of(ee_base::ustring::until_nul(text))
}

/// Setup controls live in LobbyControls. The load screen and shared reads use
/// the common screen host without a toolkit form or entity.
pub(crate) struct LobbyFormHost;

impl SetupValues for LobbyFormHost {
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        sim_world.tech().epoch_titles()
    }
    fn rule(&mut self, rule: LobbyRule) -> u32 {
        game_calls::le_rule(&mut Ffi, rule)
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        game_calls::string(id)
    }
    fn engine_name(&mut self, choice: ComputerEngine) -> Vec<u8> {
        texts_calls::engine_name(&mut Ffi, choice)
    }
    fn generator_display(&mut self, line: u32) -> Vec<u8> {
        texts_calls::generator_display(&mut Ffi, line)
    }
    fn find_generator(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> Option<u32> {
        game_calls::le_find_generator(&mut Ffi, source, sim_world)
    }
    fn player(&mut self, source: LobbySource, seat: LobbySeat, sim_world: &ee_sim::World) -> LobbyPlayer {
        read_player(source, seat.raw().into(), sim_world)
    }
    fn options(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
        read_options(source, sim_world)
    }
}

impl LobbyHost for LobbyFormHost {
    fn change(&mut self, change: ControlChange<'_>) {
        with_lobby(|m| m.change(change));
    }
    fn checked(&mut self, control: Control) -> bool {
        with_lobby(|m| m.control(control).checked)
    }
    fn lines(&mut self, control: Control) -> usize {
        with_lobby(|m| m.control(control).lines.len())
    }
    fn selection(&mut self, control: Control) -> Option<u32> {
        with_lobby(|m| m.control(control).current())
    }
    fn has_trigger(&mut self, control: Control, fire: Fire) -> bool {
        with_lobby(|m| m.has_trigger(control, fire))
    }

    fn visible(&mut self) -> bool {
        crate::iced_ui::nav_top() == Some(ScreenId::RandomMap)
    }
    fn on_top(&mut self) -> bool {
        self.visible()
    }
    fn close_form(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn message(&mut self, text: &[u8]) {
        Ffi.tp_message(EeScreensShimText::of(text), true);
    }
    fn ask_to_boot(&mut self, question: &[u8], player: LobbyPlayer) {
        crate::menu::dialog_inputs_ffi::show(
            crate::menu::dialog::Display::Question,
            crate::menu::dialog::request::Request::boot(question, player),
        );
    }

    fn open_load_screen(&mut self, event: LobbyEvent, sim_world: &mut ee_sim::World) {
        crate::iced_ui::set_open_event(ScreenId::InGameLoad, Some(event));
        crate::iced_ui::navigate(ScreenId::InGameLoad, false, sim_world);
    }
    fn fill_load_screen(&mut self, files: LoadScreen<'_>) {
        const PICKER: FilePickerKind = FilePickerKind::InGameLoad;
        let LoadScreen { directory, extension, name, load, title } = files;
        let [title_control, _, list, load_button, cancel, _] = PICKER.text_controls();
        crate::menu::save_load_ffi::fill_files(PICKER.screen(), list, directory, extension, name);
        Form::model().on_top(|m| {
            m.set_trigger(cancel, Trigger::ButtonUp, LobbyEvent::CancelLoad);
            m.set_trigger(load_button, Trigger::ButtonUp, load);
            m.set_trigger(list, Trigger::DoubleClick, load);
        });
        if let Some(title) = title {
            Form::model().set_label(title_control, title);
        }
    }
    fn picked_file(&mut self) -> Option<Vec<u8>> {
        let list = FilePickerKind::InGameLoad.list_control();
        menus_ffi::on_model(ScreenId::InGameLoad, |m| {
            m.list_selection_checked(list).map(|line| m.list_line(list, line))
        })
    }
    fn close_load_screen(&mut self, sim_world: &mut ee_sim::World) {
        crate::iced_ui::set_open_event(ScreenId::InGameLoad, None::<LobbyEvent>);
        crate::iced_ui::close_top(sim_world);
    }

    fn call(&mut self, request: LobbyCall, sim_world: &mut ee_sim::World) {
        crate::lobby::lobby_calls::game_call(&mut Ffi, request, sim_world);
    }
    fn is_server(&mut self) -> bool {
        game_view::is_server(&mut Ffi)
    }
    fn is_client(&mut self) -> bool {
        game_view::is_client(&mut Ffi)
    }
    fn random_seed(&mut self) -> u32 {
        game_calls::srand_time(&mut Ffi);
        game_calls::random(&mut Ffi)
    }
    fn refuse(&mut self, player: &LobbyPlayer) {
        game_calls::boot_refuse(&mut Ffi, player);
    }
    fn put_player(&mut self, player: &LobbyPlayer, sim_world: &mut ee_sim::World) {
        if let Some(slot) = sim_world.lobby_options.players.get_mut(player.r.slot as usize) {
            scr_rec::write_player(slot, player);
        }
    }
    fn map_type(&mut self, sim_world: &ee_sim::World) -> Vec<u8> {
        game_view::map_type(&mut Ffi, LobbySource::Lobby, sim_world)
    }
    fn set_map_type(&mut self, name: &[u8], sim_world: &mut ee_sim::World) {
        Ffi.tp_le_map_type(EeScreensShimText::of(name), sim_world);
    }
    fn send_map_type(&mut self, line: u32, name: &[u8]) {
        Ffi.tp_le_send_map_type(line, EeScreensShimText::of(name));
    }
    fn generator_name(&mut self, line: u32) -> Vec<u8> {
        texts_calls::generator_name(&mut Ffi, line)
    }
    fn header_players(&mut self) -> u32 {
        game_view::header_players(&mut Ffi)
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
    fn missing_files(&mut self) -> Vec<u8> {
        game_view::missing_files(&mut Ffi)
    }
    fn extension(&mut self, kind: FileKind) -> Vec<u8> {
        match kind {
            FileKind::Scenario => game_view::scenario_extension(&mut Ffi),
            FileKind::SavedGame => game_view::saved_game_extension(&mut Ffi),
        }
    }
    fn last_name(&mut self, kind: FileKind) -> Vec<u8> {
        match kind {
            FileKind::Scenario => game_view::last_scenario(&mut Ffi),
            FileKind::SavedGame => game_view::last_saved_game(&mut Ffi),
        }
    }
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]) {
        match kind {
            FileKind::Scenario => Ffi.tp_load_scenario_name(name_of(name)),
            FileKind::SavedGame => Ffi.tp_load_saved_name(name_of(name)),
        }
    }
}

/// `LobbyUpdatePlayer`: one slot's row, or the part of it that shows one value.
pub fn lobby_update_player(seat: LobbySeat, part: Option<SlotField>, sim_world: &mut ee_sim::World) {
    on_model(|h, s, sim_world| update_player(h, s, seat, part, sim_world), sim_world);
}

/// `LobbyUpdateGameOptions`: the lobby's game options shown again.
pub fn lobby_update_game_options(sim_world: &mut ee_sim::World) {
    on_model(|h, _, sim_world| show_game_options(h, LobbySource::Lobby, sim_world), sim_world);
}

/// `LobbyUpdateForm`: the lobby's end epoch, its events and its controls enabled.
pub fn lobby_update_form(sim_world: &mut ee_sim::World) {
    on_model(update_form, sim_world);
    if crate::iced_ui::nav_top() == Some(ScreenId::RandomMap) {
        with_lobby(|m| m.updated = true); // (update_form leaves a lobby that is not on top alone)
    }
}

/// An option of the lobby's options set.
pub fn set_option(option: LobbyOption, value: i64, sim_world: &mut ee_sim::World) {
    option.set(&mut sim_world.lobby_options.fields, value);
}
