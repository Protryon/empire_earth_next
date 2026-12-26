//! Random Map setup (form 26) and its two load screens (form 4). LobbyHost connects the
//! control model to the game’s slots, options, save headers and messages. The iced screen
//! draws from the slot state directly. Network staging belongs to the lobby.
//!
//! The state the original kept in its event objects and statics is a [`LobbyForm`] record: each slot's type menu
//! (`sPlayerTypeMenus`), each slot's colour button index (the colour events' `slot`: the left and right click events
//! of one button always held the same) and the load screen's previous load type (`EEUIELECancelLoad::mLoadType`). It is
//! locked only around its own reads and writes, never across a host call. (The multiplayer lobby's chat is gone: no
//! game opens this form in multiplayer; PORT_LEARNINGS, p3-2c.)

mod changes;
mod controls;
mod loads;
mod opening;
mod option_rows;
mod rows;

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::{Choice, Command};
use crate::lobby::setup_model::{ControlChange, Fire};
use crate::menu::menu_event::screen_events;
use ee_base::string_ids;
use ee_sim::ai::seat::ComputerEngine;
use ee_sim::app::options::GameOptions;
use ee_sim::ids::LobbySeat;
use std::cell::RefCell;

use crate::lobby::options::{
    self, EeScreensLobbyOptionState, EeScreensLobbyOptionsView, EeScreensLobbyStartSlot, GameSource,
};
use crate::lobby::players::{self, SlotText, TypeMenu};
use ee_sim::app::options_fields::{LobbyOption, PlayerKind, SlotField};

#[cfg(not(test))]
pub(crate) use changes::apply_rules;
pub(crate) use changes::apply_setup;
use changes::{
    boot_yes, cancel, change_citizens, change_colour, change_engine, change_flag, change_map_type, change_player_type,
    change_ready, change_selection, change_team, open_load, start,
};
pub use controls::Control;
use loads::{check_start, find_file, is_color_unique};
#[cfg(test)]
use opening::lobby_open;
pub use opening::update_form;
use opening::{activate, refresh, show_players, update_epoch_end};
pub use option_rows::show_game_options;
use rows::fill_engine_box;
pub use rows::{show_player, update_player};

screen_events! {
    /// The events of the lobby (form 26) and of its load screens (form 4).
    pub enum LobbyEvent {
        /// Of the load screen.
        CancelLoad = 0x1a01,
        LoadSavedGame = 0x1a02,
        OpenLoadSavedGame = 0x1a03,
        LoadScenario = 0x1a04,
        OpenLoadScenario = 0x1a05,
        Citizens = 0x1a06,
        Engine = 0x1a07,
        Cancel = 0x1a09,
        Start = 0x1a0a,
        ColourUp = 0x1a0b,
        ColourDown = 0x1a0c,
        Team = 0x1a0d,
        PlayerType = 0x1a0e,
        Ready = 0x1a0f,
        Victory = 0x1a10,
        GameType = 0x1a11,
        MapSize = 0x1a12,
        MapType = 0x1a13,
        Resources = 0x1a14,
        EpochStart = 0x1a15,
        EpochEnd = 0x1a16,
        UnitLimit = 0x1a17,
        Wonders = 0x1a18,
        Variant = 0x1a19,
        Difficulty = 0x1a1a,
        Speed = 0x1a1b,
        RecordGames = 0x1a1c,
        RevealMap = 0x1a1d,
        CustomCivs = 0x1a1e,
        LockTeams = 0x1a1f,
        LockSpeed = 0x1a20,
        CheatCodes = 0x1a21,
        /// Random Map is opened from the single-player menu. Multiplayer uses lobby staging.
        ActivateSingle = 0x1a25,
        /// The lobby has no form object, so the session posts this event to open it.
        OpenForm = 0x1a28,
    }
}

/// Where a slot or the options are read. The numbers are the recordings'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbySource {
    /// The lobby's options.
    Lobby = 0,
    /// The loaded header.
    Header = 2,
    /// The game type's copy of the options (random map: shown as the copy, which keeps a loaded game's map type).
    Copy = 3,
}

#[cfg(test)]
impl LobbySource {
    pub(crate) fn from_number(number: u32) -> Self {
        // (1 was the boot question's copy of a slot, whose options were the lobby's)
        [Self::Lobby, Self::Lobby, Self::Header, Self::Copy][number as usize]
    }
}

/// What the load screen loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Scenario,
    SavedGame,
}

impl FileKind {
    /// The options' load type.
    fn load_type(self) -> u32 {
        match self {
            Self::Scenario => 1,
            Self::SavedGame => 2,
        }
    }

    fn directory(self) -> &'static str {
        match self {
            Self::Scenario => "Scenarios\\",
            Self::SavedGame => "Saved Games\\",
        }
    }
}

/// Which file is checked, and against what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LobbyLoad {
    /// The load screen's: against the lobby options with this load type. The lobby keeps the header.
    Lobby(u32),
    /// The start's check: against the lobby options.
    Start,
}

/// What a load check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadOutcome {
    NotFound,
    ReadError,
    /// The file is not of the lobby's options: [`LobbyHost::missing_files`] says why.
    Mismatch,
    Loaded,
}

/// A value of the rules that the lobby shows or chooses from: how many there are, or one of them by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyRule {
    UnitLimits,
    UnitLimit(u32),
    WondersMaximum,
    MapSizes,
    MapSizeName(u32),
    Difficulties,
    DifficultyName(u32),
    Speeds,
    SpeedName(u32),
    Variants,
    VariantSelectable(u32),
    VariantName(u32),
    ResourceLevels,
    ResourceLevelName(u32),
    Generators,
    /// The colour a player's slot starts with.
    DefaultColour(u32),
    StartingCitizens,
}

/// One of the rules' values: gameoptions.yaml, db tables, generators, default colours, world constants.
#[cfg(not(test))]
pub(crate) fn le_rule(rule: LobbyRule) -> u32 {
    let data = crate::gamecpp::database::data();
    let rules = &data.rules.game_options;
    match rule {
        LobbyRule::UnitLimits => crate::mods::unit_limits().len() as u32,
        LobbyRule::UnitLimit(i) => crate::mods::unit_limits().get(i as usize).copied().unwrap_or(0),
        LobbyRule::WondersMaximum => crate::gamecpp::options::rule_long(&rules.wonders_maximum),
        LobbyRule::MapSizes => rules.map_sizes.len() as u32,
        LobbyRule::MapSizeName(i) => rules.map_sizes.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Difficulties => rules.difficulties.len() as u32,
        LobbyRule::DifficultyName(i) => rules.difficulties.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Speeds => rules.speeds.len() as u32,
        LobbyRule::SpeedName(i) => rules.speeds.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Variants => data.variants.len() as u32,
        LobbyRule::VariantSelectable(i) => data.game_variant(i as usize).map_or(0, |row| row.selectable as u32),
        LobbyRule::VariantName(i) => data.game_variant(i as usize).map_or(0, |row| row.name_id as u32),
        LobbyRule::ResourceLevels => data.starting_resources.len() as u32,
        LobbyRule::ResourceLevelName(i) => data.starting_resources(i as usize).map_or(0, |row| row.name_id as u32),
        LobbyRule::Generators => crate::ui_runtime::ui_objects::map_generators().count(),
        LobbyRule::DefaultColour(slot) => {
            crate::app::game_options::DEFAULT_PLAYER_COLORS.get(slot as usize).map_or(0, |&colour| colour as u32)
        }
        LobbyRule::StartingCitizens => {
            data.entry(ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32).long_value
                as u32
        }
    }
}

/// A lobby slot (`EEGameOptionsPlayer`) but its name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensLobbyPlayerRecord {
    pub kind: PlayerKind,
    pub loaded_type: i32,
    pub ping: f32,
    pub slot: u32,
    pub color: u32,
    pub team: u32,
    pub citizens: u32,
    pub is_local: bool,
    pub is_ready: bool,
    pub b36: bool,
    pub engine: ComputerEngine,
}

/// The lobby options' (`EEGameOptions`) values the lobby reads, but the map type.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensLobbyOptionsRecord {
    pub load_type: u32,
    pub map_size: u32,
    pub resources: u32,
    pub epoch_start: i32,
    pub epoch_end: i32,
    pub unit_limit: u32,
    pub wonders: u32,
    pub variant: u32,
    pub difficulty: u32,
    pub speed: u32,
    pub multiplayer: bool,
    pub record_games: bool,
    pub custom_civs: bool,
    pub reveal_map: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub cheat_codes: bool,
    pub victory: bool,
}

/// A slot with its name (UTF-8).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LobbyPlayer {
    pub r: EeScreensLobbyPlayerRecord,
    pub name: Vec<u8>,
}

/// The lobby's state (see the module).
pub struct LobbyForm {
    /// The menu each type box was filled with; `None`: none yet.
    pub menus: [Option<TypeMenu>; LobbySeat::COUNT],
    pub colours: [u32; LobbySeat::COUNT],
    pub cancel_load_type: u32,
    /// The header of the save chosen for the lobby, for its options and its slots.
    save: Option<Header>,
    /// The random map's copy of the game options, made on first use.
    random_map: Option<Box<GameOptions>>,
    /// What the last save or scenario checked against the lobby's options lacks, a line each.
    pub(crate) missing: Vec<u8>,
}

impl LobbyForm {
    pub const fn new() -> Self {
        LobbyForm {
            menus: [None; LobbySeat::COUNT],
            colours: [0; LobbySeat::COUNT],
            cancel_load_type: 0,
            save: None,
            random_map: None,
            missing: Vec::new(),
        }
    }

    /// Takes the chosen save's header, for the caller to drop the one before.
    pub(crate) fn keep_save(&mut self, header: Header) -> Option<Header> {
        self.save.replace(header)
    }

    /// Whether a save is chosen.
    pub(crate) fn has_save(&self) -> bool {
        self.save.is_some()
    }

    /// The options of `source`: the chosen save's, the random map's copy, or, without them, the lobby's.
    pub(crate) fn options<'a>(&'a self, source: LobbySource, lobby: &'a GameOptions) -> &'a GameOptions {
        match source {
            LobbySource::Header => self.save.as_ref().map_or(lobby, Header::options),
            LobbySource::Copy => self.random_map.as_deref().unwrap_or(lobby),
            LobbySource::Lobby => lobby,
        }
    }

    /// The lobby's options kept as the random map's copy, a new game's, and taken over from it.
    pub(crate) fn random_map_options(&mut self, lobby: &mut GameOptions, epochs: i32) {
        use crate::gamecpp::options;
        let copy = self.random_map.get_or_insert_with(|| Box::new(options::constructed(epochs)));
        options::assign(copy, lobby, epochs);
        copy.fields.load_type = 0;
        options::assign(lobby, copy, epochs);
    }

    /// The number of players in the chosen save; 0 without one.
    pub(crate) fn saved_players(&self) -> u32 {
        self.save.as_ref().map_or(0, |header| header.fields.num_players)
    }
}

impl Default for LobbyForm {
    fn default() -> Self {
        Self::new()
    }
}

/// What the lobby asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyCall {
    PlayerInfo {
        field: SlotField,
        slot: u32,
        value: u32,
    },
    SetOption {
        option: LobbyOption,
        value: u32,
    },
    SendOption {
        option: LobbyOption,
        value: u32,
    },
    /// The loaded header's options into the lobby's, sent (`LobbyApplySavedGameOptions`).
    ApplySaved,
    FullPlayer(LobbySeat),
    DifficultyLevels(u32),
    StartServer,
    StartLoading {
        humans: u32,
        seed: u32,
    },
    SaveLastOptions,
    Disconnect,
    RemoveHost,
    RandomMapOptions,
}

/// The files the load screen offers, and what its Load does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadScreen<'a> {
    pub directory: &'a [u8],
    pub extension: &'a [u8],
    /// The file to select.
    pub name: &'a [u8],
    pub load: LobbyEvent,
    pub title: Option<&'a [u8]>,
}

/// What the setup shows: the slots, the options, and the values there are to choose from. Texts are the game's
/// UTF-8 bytes.
pub trait SetupValues {
    /// Saved AI choices in display order, including Classic and Random.
    fn engine_choices(&self) -> &'static [ComputerEngine] {
        &crate::cp_engine::engine_menu().choices
    }
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles;
    fn rule(&mut self, rule: LobbyRule) -> u32;
    /// A resource string.
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// Classic, Random or an AI's name.
    fn engine_name(&mut self, choice: ComputerEngine) -> Vec<u8>;
    /// The name shown for a line of the map types.
    fn generator_display(&mut self, line: u32) -> Vec<u8>;
    /// The line of the options' map type.
    fn find_generator(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> Option<u32>;
    fn player(&mut self, source: LobbySource, seat: LobbySeat, sim_world: &ee_sim::World) -> LobbyPlayer;
    fn options(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord;
}

/// What the setup's events work on: its controls, its two screens and the game.
pub trait LobbyHost: SetupValues {
    fn change(&mut self, change: ControlChange<'_>);
    fn checked(&mut self, control: Control) -> bool;
    /// How many lines a box has.
    fn lines(&mut self, control: Control) -> usize;
    /// The line a box has selected.
    fn selection(&mut self, control: Control) -> Option<u32>;
    fn has_trigger(&mut self, control: Control, fire: Fire) -> bool;

    /// Whether the setup is shown.
    fn visible(&mut self) -> bool;
    /// Whether the setup is the screen on top.
    fn on_top(&mut self) -> bool;
    fn close_form(&mut self);
    fn message(&mut self, text: &[u8]);
    /// Ask whether to put the slot's player out. The answer brings `player` back ([`boot_answer`]).
    fn ask_to_boot(&mut self, question: &[u8], player: LobbyPlayer);

    /// The load screen opened; `event` fills it.
    fn open_load_screen(&mut self, event: LobbyEvent, sim_world: &mut ee_sim::World);
    fn fill_load_screen(&mut self, files: LoadScreen<'_>);
    /// The name of the file selected in the load screen.
    fn picked_file(&mut self) -> Option<Vec<u8>>;
    fn close_load_screen(&mut self, sim_world: &mut ee_sim::World);

    fn call(&mut self, request: LobbyCall, sim_world: &mut ee_sim::World);
    fn is_server(&mut self) -> bool;
    fn is_client(&mut self) -> bool;
    /// A seed of the time.
    fn random_seed(&mut self) -> u32;
    /// The client of a slot refused, `player` what the slot becomes.
    fn refuse(&mut self, player: &LobbyPlayer);
    /// The slot `player` names, with its values.
    fn put_player(&mut self, player: &LobbyPlayer, sim_world: &mut ee_sim::World);
    fn map_type(&mut self, sim_world: &ee_sim::World) -> Vec<u8>;
    fn set_map_type(&mut self, name: &[u8], sim_world: &mut ee_sim::World);
    fn send_map_type(&mut self, line: u32, name: &[u8]);
    /// The name of a line of the map types.
    fn generator_name(&mut self, line: u32) -> Vec<u8>;
    /// How many players the loaded header has.
    fn header_players(&mut self) -> u32;
    /// A saved game or a scenario checked: its header, then its options against the lobby's.
    fn check_file(
        &mut self,
        load: LobbyLoad,
        file: &[u8],
        directory: &[u8],
        sim_world: &mut ee_sim::World,
    ) -> LoadOutcome;
    /// What the last checked file lacks.
    fn missing_files(&mut self) -> Vec<u8>;
    fn extension(&mut self, kind: FileKind) -> Vec<u8>;
    /// The file last loaded.
    fn last_name(&mut self, kind: FileKind) -> Vec<u8>;
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]);
}

// ---- small helpers over the host

fn select<H: LobbyHost + ?Sized>(h: &mut H, control: Control, line: u32) {
    h.change(ControlChange::Pick(control, line));
}
fn append<H: LobbyHost + ?Sized>(h: &mut H, control: Control, text: &[u8]) {
    h.change(ControlChange::Append(control, text));
}
fn append_string<H: LobbyHost + ?Sized>(h: &mut H, control: Control, id: u32) {
    let text = h.string(id);
    append(h, control, &text);
}
fn append_number<H: LobbyHost + ?Sized>(h: &mut H, control: Control, number: u32) {
    append(h, control, number.to_string().as_bytes());
}
/// A control's event (`None`: none).
fn trigger<H: LobbyHost + ?Sized>(h: &mut H, control: Control, fire: Fire, event: impl Into<Option<LobbyEvent>>) {
    h.change(ControlChange::SetTrigger(control, fire, event.into()));
}
/// The unit limits there are to choose from, from the least to the most.
pub(crate) fn unit_limits<H: SetupValues + ?Sized>(h: &mut H) -> Vec<u32> {
    let count = h.rule(LobbyRule::UnitLimits);
    (0..count).map(|i| h.rule(LobbyRule::UnitLimit(i))).collect()
}
/// The game variants' selectable flags (the variant box's lines).
fn selectable_variants<H: SetupValues + ?Sized>(h: &mut H) -> Vec<bool> {
    let count = h.rule(LobbyRule::Variants);
    (0..count).map(|i| h.rule(LobbyRule::VariantSelectable(i)) != 0).collect()
}
fn message_string<H: LobbyHost + ?Sized>(h: &mut H, id: u32) {
    let text = h.string(id);
    h.message(&text);
}
fn player_info<H: LobbyHost + ?Sized>(
    h: &mut H,
    field: SlotField,
    slot: u32,
    value: u32,
    sim_world: &mut ee_sim::World,
) {
    h.call(LobbyCall::PlayerInfo { field, slot, value }, sim_world);
}
fn lobby_player<H: SetupValues + ?Sized>(h: &mut H, seat: LobbySeat, sim_world: &ee_sim::World) -> LobbyPlayer {
    h.player(LobbySource::Lobby, seat, sim_world)
}
/// An option of the lobby sent, then set.
fn send_option<H: LobbyHost + ?Sized>(h: &mut H, option: LobbyOption, value: u32, sim_world: &mut ee_sim::World) {
    h.call(LobbyCall::SendOption { option, value }, sim_world);
    h.call(LobbyCall::SetOption { option, value }, sim_world);
}

/// The lobby's events, of the setup and of its load screen. `seat`: the row of the control the event came from.
pub fn dispatch<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    event: LobbyEvent,
    seat: Option<LobbySeat>,
    sim_world: &mut ee_sim::World,
) {
    match event {
        LobbyEvent::CancelLoad => {
            h.close_load_screen(sim_world);
            let value = s.borrow().cancel_load_type;
            h.call(LobbyCall::SetOption { option: LobbyOption::LoadType, value }, sim_world);
            refresh(h, s, sim_world);
        }
        LobbyEvent::LoadSavedGame => find_file(h, s, FileKind::SavedGame, sim_world),
        LobbyEvent::LoadScenario => find_file(h, s, FileKind::Scenario, sim_world),
        LobbyEvent::OpenLoadSavedGame => open_load(h, FileKind::SavedGame),
        LobbyEvent::OpenLoadScenario => open_load(h, FileKind::Scenario),
        LobbyEvent::Cancel => cancel(h, sim_world),
        LobbyEvent::Start => start(h, sim_world),
        LobbyEvent::Citizens
        | LobbyEvent::Engine
        | LobbyEvent::ColourUp
        | LobbyEvent::ColourDown
        | LobbyEvent::Team
        | LobbyEvent::PlayerType
        | LobbyEvent::Ready => {
            let Some(seat) = seat else { return };
            match event {
                LobbyEvent::Citizens => change_citizens(h, seat, sim_world),
                LobbyEvent::Engine => change_engine(h, seat, sim_world),
                LobbyEvent::Team => change_team(h, seat, sim_world),
                LobbyEvent::PlayerType => change_player_type(h, s, seat, sim_world),
                LobbyEvent::Ready => change_ready(h, s, seat, sim_world),
                _ => change_colour(h, s, seat, event == LobbyEvent::ColourUp, sim_world),
            }
        }
        LobbyEvent::Victory => {
            let checked = h.checked(Control::Victory);
            if checked != h.options(LobbySource::Lobby, sim_world).victory {
                send_option(h, LobbyOption::Victory, checked.into(), sim_world);
            }
        }
        LobbyEvent::GameType => {
            let Some(line) = h.selection(Control::GameType) else { return };
            let load_type = h.options(LobbySource::Lobby, sim_world).load_type;
            let open = match options::game_type_action(line, load_type) {
                Some(GameSource::Scenario) => LobbyEvent::OpenLoadScenario,
                Some(GameSource::SavedGame) => LobbyEvent::OpenLoadSavedGame,
                Some(GameSource::RandomMap) => {
                    h.call(LobbyCall::SendOption { option: LobbyOption::LoadType, value: 0 }, sim_world);
                    h.call(LobbyCall::RandomMapOptions, sim_world);
                    show_game_options(h, LobbySource::Copy, sim_world);
                    return show_players(h, s, sim_world);
                }
                None => return,
            };
            h.open_load_screen(open, sim_world);
            s.borrow_mut().cancel_load_type = h.options(LobbySource::Lobby, sim_world).load_type;
        }
        LobbyEvent::MapType => {
            if let Some(line) = h.selection(Control::MapType) {
                change_map_type(h, line, sim_world);
            }
        }
        LobbyEvent::MapSize => change_selection(h, LobbyOption::MapSize, Control::MapSize, sim_world),
        LobbyEvent::Resources => change_selection(h, LobbyOption::Resources, Control::Resources, sim_world),
        LobbyEvent::EpochStart => change_selection(h, LobbyOption::EpochStart, Control::EpochStart, sim_world),
        LobbyEvent::EpochEnd => change_selection(h, LobbyOption::EpochEnd, Control::EpochEnd, sim_world),
        LobbyEvent::UnitLimit => change_selection(h, LobbyOption::UnitLimit, Control::UnitLimit, sim_world),
        LobbyEvent::Wonders => change_selection(h, LobbyOption::Wonders, Control::Wonders, sim_world),
        LobbyEvent::Variant => change_selection(h, LobbyOption::Variant, Control::Variant, sim_world),
        LobbyEvent::Difficulty => change_selection(h, LobbyOption::Difficulty, Control::Difficulty, sim_world),
        LobbyEvent::Speed => change_selection(h, LobbyOption::Speed, Control::Speed, sim_world),
        LobbyEvent::RecordGames => change_flag(h, LobbyOption::RecordGames, Control::RecordGames, sim_world),
        LobbyEvent::RevealMap => change_flag(h, LobbyOption::RevealMap, Control::RevealMap, sim_world),
        LobbyEvent::CustomCivs => change_flag(h, LobbyOption::CustomCivs, Control::CustomCivs, sim_world),
        LobbyEvent::LockTeams => change_flag(h, LobbyOption::LockTeams, Control::LockTeams, sim_world),
        LobbyEvent::LockSpeed => change_flag(h, LobbyOption::LockSpeed, Control::LockSpeed, sim_world),
        LobbyEvent::CheatCodes => change_flag(h, LobbyOption::CheatCodes, Control::CheatCodes, sim_world),
        LobbyEvent::ActivateSingle => activate(h, s, sim_world),
        // the host's, which has the screens
        LobbyEvent::OpenForm => {}
    }
}

/// The boot question answered: `player` is the slot as it becomes with a yes.
pub(crate) fn boot_answer<H: LobbyHost + ?Sized>(
    h: &mut H,
    player: LobbyPlayer,
    accepted: bool,
    sim_world: &mut ee_sim::World,
) {
    if accepted {
        boot_yes(h, player, sim_world);
    } else if let Some(seat) = LobbySeat::from_index(player.r.slot as usize) {
        // the type box back on its first line
        select(h, Control::PlayerType(seat), 0);
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::loads::name_eq;
    use super::*;

    #[test]
    fn the_lobby_keeps_its_last_save() {
        let mut lobby = LobbyForm::new();
        assert_eq!((lobby.has_save(), lobby.saved_players()), (false, 0));
        let world = &ee_sim::World::new();
        for (kept, players) in [(false, 5), (true, 3)] {
            let mut header = Header::new(world);
            header.options_mut().fields.unit_limit = 100 + players;
            header.fields.num_players = players;
            assert_eq!(lobby.keep_save(header).is_some(), kept);
            assert_eq!((lobby.has_save(), lobby.saved_players()), (true, players));
            let saved = lobby.options(LobbySource::Header, &world.lobby_options);
            assert_eq!(saved.fields.unit_limit, 100 + players);
        }
    }

    #[test]
    fn a_source_falls_back_to_the_lobbys_options() {
        let (form, mut lobby) = (LobbyForm::new(), GameOptions::default());
        lobby.fields.unit_limit = 7;
        for source in [LobbySource::Header, LobbySource::Copy, LobbySource::Lobby] {
            assert_eq!(form.options(source, &lobby).fields.unit_limit, 7, "{source:?}");
        }
    }

    #[test]
    fn the_random_map_keeps_a_copy_of_the_lobbys_options_as_a_new_game() {
        // (values that are copied as they are: without the rules every limit is 0, and no map type is known)
        let (mut form, mut lobby) = (LobbyForm::new(), GameOptions::default());
        lobby.fields.load_type = 2;
        lobby.fields.campaign_checksum = 7;
        lobby.map_name.assign_bytes(b"Islands");
        form.random_map_options(&mut lobby, 15);
        let kept = (lobby.fields.load_type, lobby.fields.campaign_checksum, lobby.map_name.bytes());
        assert_eq!(kept, (0, 7, &b"Islands"[..]));
        // the copy stays as the lobby goes on
        lobby.fields.campaign_checksum = 9;
        assert_eq!(form.options(LobbySource::Copy, &lobby).fields.campaign_checksum, 7);
        form.random_map_options(&mut lobby, 15);
        assert_eq!(form.options(LobbySource::Copy, &lobby).fields.campaign_checksum, 9);
    }

    #[test]
    fn the_events_keep_their_numbers() {
        for (number, event) in [
            (0x1a01, LobbyEvent::CancelLoad),
            (0x1a07, LobbyEvent::Engine),
            (0x1a09, LobbyEvent::Cancel),
            (0x1a21, LobbyEvent::CheatCodes),
            (0x1a25, LobbyEvent::ActivateSingle),
            (0x1a28, LobbyEvent::OpenForm),
        ] {
            assert_eq!((event.number(), LobbyEvent::from_number(number)), (number, Some(event)));
        }
        for retired in [0x1a00, 0x1a08, 0x1a22, 0x1a23, 0x1a24, 0x1a26, 0x1a27] {
            assert_eq!(LobbyEvent::from_number(retired), None);
        }
    }

    #[test]
    fn names() {
        assert!(name_eq(b"Max", b"Max"));
        assert!(name_eq(b"Max\0x", b"Max"));
        assert!(!name_eq(b"Max", b"max"));
        assert!(name_eq(b"", b""));
    }
}
