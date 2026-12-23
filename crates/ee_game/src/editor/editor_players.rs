//! Scenario editor player rows, resources, AI, technology lists and game options.
//! The form model owns every player control. The host reads and updates the world.
//! Host calls can reenter the tab, so drop model locks before invoking them.

pub mod civs;
pub(crate) mod engine;
pub(crate) mod epochs;
pub mod options;
mod player_list;
pub mod tech;
use options::GameOptions;
pub(crate) use player_list::PlayerList;

// ---- the numbers the editor's world trace (`ui_host::sgvw`) writes for the tab's reads and changes

/// The rules' unit limit.
pub const EE_SCREENS_SEPL_OP_UNIT_LIMIT_RULES: u32 = 30;
pub const EE_SCREENS_SEPL_OP_NUM_PLAYERS: u32 = 31;
pub const EE_SCREENS_SEPL_OP_PLAYER_EXISTS: u32 = 32;
pub const EE_SCREENS_SEPL_OP_MAX_PLAYERS: u32 = 33;
pub const EE_SCREENS_SEPL_OP_IS_COMPUTER: u32 = 35;
/// The tech types sorted from the tech tree, and the two lists filled for a filter and a player.
pub const EE_SCREENS_SEPL_OP_TECH_TYPES: u32 = 36;
pub const EE_SCREENS_SEPL_OP_FILL_TECHS: u32 = 37;
/// One of a player's values (`EE_SCREENS_SEPL_PV_*`) read, or set and read back.
pub const EE_SCREENS_SEPL_OP_PLAYER_GET: u32 = 39;
pub const EE_SCREENS_SEPL_OP_PLAYER_SET: u32 = 40;
pub const EE_SCREENS_SEPL_OP_CIV_SELECT: u32 = 42;
pub const EE_SCREENS_SEPL_OP_CIV_APPLY: u32 = 43;
pub const EE_SCREENS_SEPL_OP_NAME_TO_EDIT: u32 = 45;
pub const EE_SCREENS_SEPL_OP_NAME_FROM_EDIT: u32 = 46;
pub const EE_SCREENS_SEPL_OP_DIPLOMACY_NAME: u32 = 47;
pub const EE_SCREENS_SEPL_OP_EPOCH_RANGE: u32 = 48;
pub const EE_SCREENS_SEPL_OP_APPLY_COLOR: u32 = 49;
pub const EE_SCREENS_SEPL_OP_ENEMY: u32 = 50;
pub const EE_SCREENS_SEPL_OP_SET_STANCE: u32 = 51;
/// One of the world's values (`EE_SCREENS_SEPL_WORLD_*`) read or set.
pub const EE_SCREENS_SEPL_OP_WORLD_GET: u32 = 52;
pub const EE_SCREENS_SEPL_OP_WORLD_SET: u32 = 53;
/// A [`PlayerJob`] posted to the load thread.
pub const EE_SCREENS_SEPL_OP_LOAD_THREAD: u32 = 54;

/// A player's values in the trace.
pub const EE_SCREENS_SEPL_PV_CAP: i32 = 1;
pub const EE_SCREENS_SEPL_PV_CURRENT_EPOCH: i32 = 2;
pub const EE_SCREENS_SEPL_PV_END_EPOCH: i32 = 3;
pub const EE_SCREENS_SEPL_PV_SHARED_LOS: i32 = 5;
pub const EE_SCREENS_SEPL_PV_OPTIONS_COLOR: i32 = 6;
pub const EE_SCREENS_SEPL_PV_OPTIONS_CPU: i32 = 7;
pub const EE_SCREENS_SEPL_PV_AI: i32 = 8;
pub const EE_SCREENS_SEPL_PV_CITIZENS: i32 = 9;
pub const EE_SCREENS_SEPL_PV_ID: i32 = 10;
pub const EE_SCREENS_SEPL_PV_OPTIONS_ENGINE: i32 = 11;

/// The world's values in the trace. The rules follow [`Rule::ALL`], and the game options' copies follow them.
pub const EE_SCREENS_SEPL_WORLD_POPULATION: i32 = 1;
pub const EE_SCREENS_SEPL_WORLD_WONDERS: i32 = 2;
pub const EE_SCREENS_SEPL_WORLD_VICTORY: i32 = 3;
pub const EE_SCREENS_SEPL_WORLD_OPT_UNIT_LIMIT: i32 = 8;
pub const EE_SCREENS_SEPL_WORLD_OPT_WONDERS: i32 = 9;
pub const EE_SCREENS_SEPL_WORLD_OPT_VICTORY: i32 = 10;

/// The computer player's flags, in the order of the AI page: active, cheating, attack, defend,
/// build, explore, ignore others, gather.
pub const EE_SCREENS_SEPL_AI_COUNT: usize = 8;

/// The pages (`kPlayerScreen*`).
pub const EE_SCREENS_SEPL_PAGE1: u32 = 0;
pub const EE_SCREENS_SEPL_PAGE2: u32 = 1;
pub const EE_SCREENS_SEPL_AI_SETTINGS: u32 = 2;
pub const EE_SCREENS_SEPL_TECH_TREE: u32 = 3;
pub const EE_SCREENS_SEPL_OPTIONS: u32 = 4;

/// The editing player is shared by the Units tab and the Players technology page.
/// Human is the default owner. A freshly populated list has no highlighted row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlayerSelector {
    count: usize,
    pub selected: Option<usize>,
    pub visible: bool,
    pub origin: [i32; 2],
}

impl PlayerSelector {
    pub(crate) fn reset(&mut self, count: u32) {
        self.count = count.min(16) as usize;
        self.selected = None;
    }

    pub(crate) fn select(&mut self, line: usize) -> bool {
        if line >= self.count {
            return false;
        }
        // Re-selecting Human before any other player keeps the initial list unhighlighted.
        if line != self.index() {
            self.selected = Some(line);
        }
        true
    }

    pub(crate) fn index(self) -> usize {
        self.selected.unwrap_or(0)
    }

    /// The player shown. The first line is player 1, Gaia has none.
    pub(crate) fn player(self) -> PlayerId {
        PlayerId::from_index(self.index() + 1).expect("the selector has 16 lines")
    }

    pub(crate) fn labels(self, mut string: impl FnMut(u32) -> String) -> Vec<String> {
        let prefix = string(EE_SCREENS_SEPL_IDS_SE_PLAYER);
        (1..=self.count)
            .map(|n| if n == 1 { string(EE_SCREENS_SEPL_IDS_SE_HUMAN) } else { format!("{prefix} {n}") })
            .collect()
    }
}

/// Player limits exclude Gaia. An untouched selector displays its first line without a highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCounts {
    limit: u32,
    selected: Option<usize>,
}

impl Default for PlayerCounts {
    fn default() -> Self {
        Self { limit: 16, selected: None }
    }
}

impl PlayerCounts {
    pub(crate) fn labels(self, players: &str) -> Vec<String> {
        (2..=self.limit).map(|n| format!("{n} {players}")).collect()
    }

    pub(crate) fn selection(self) -> Option<usize> {
        self.selected
    }

    pub(crate) fn count(self) -> u32 {
        2 + self.selected.unwrap_or(0) as u32
    }
}

/// Source and range for a transfer between the two technology lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechArrow {
    Right,
    Left,
    AllRight,
    AllLeft,
}

impl TechArrow {
    pub const ALL: [Self; 4] = [Self::Right, Self::Left, Self::AllRight, Self::AllLeft];

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x156)? as usize).copied()
    }

    pub(crate) fn caption(self) -> &'static str {
        [">", "<", ">>", "<<"][self as usize]
    }

    pub(crate) fn single(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }

    pub(crate) fn moves_from_enabled(self) -> bool {
        matches!(self, Self::Right | Self::AllRight)
    }

    /// The action's line range is inclusive. A stale selection must never move another entry.
    pub(crate) fn range(self, len: i32, selected: i32) -> Option<[i32; 2]> {
        if self.single() {
            (0..len).contains(&selected).then_some([selected, selected])
        } else if len > 0 {
            Some([0, len - 1])
        } else {
            None
        }
    }
}

/// Filter for both lists on the technology page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum TechFilter {
    #[default]
    Units,
    Buildings,
    Heroes,
    Technologies,
}

impl TechFilter {
    pub const ALL: [Self; 4] = [Self::Units, Self::Buildings, Self::Heroes, Self::Technologies];

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x14a)? as usize).copied()
    }

    pub(crate) fn string(self) -> u32 {
        EE_SCREENS_SEPL_IDS_SE_UNIT_GROUP_FIRST + self as u32
    }
}

/// The player pages in visual order, including the technology sub-screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PlayerPage {
    #[default]
    Resources = EE_SCREENS_SEPL_PAGE1,
    Players = EE_SCREENS_SEPL_PAGE2,
    Ai = EE_SCREENS_SEPL_AI_SETTINGS,
    Tech = EE_SCREENS_SEPL_TECH_TREE,
    Options = EE_SCREENS_SEPL_OPTIONS,
}

impl PlayerPage {
    pub const ALL: [Self; 5] = [Self::Resources, Self::Players, Self::Ai, Self::Tech, Self::Options];

    pub(crate) fn id(self) -> u32 {
        [0x12c, 0x15d, 0x170, 0x12d, 0x15a][self as usize]
    }

    pub(crate) fn string(self) -> u32 {
        [20519, 20520, 20565, 20521, 20546][self as usize]
    }

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.id() == id)
    }
}

/// The rules the game options page switches on and off, in the order of its check boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    Victory,
    TeamsLocked,
    Cheats,
    UnitImprovements,
    Carbon,
}

impl Rule {
    pub const ALL: [Self; 5] = [Self::Victory, Self::TeamsLocked, Self::Cheats, Self::UnitImprovements, Self::Carbon];

    /// Whether the scenario's game options carry the rule as well as the world.
    fn is_game_option(self) -> bool {
        matches!(self, Self::Victory | Self::TeamsLocked | Self::Cheats)
    }
}

/// What the editor's load thread does for a changed player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerJob {
    LoadEpochs,
    /// Reload the tech tree, all of it when `full`.
    ReloadTechTree {
        full: bool,
    },
    UnloadEpochs,
}

/// The game rules' bounds and default of the unit limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitLimits {
    pub min: i32,
    pub max: i32,
    pub default: i32,
}

/// The world's own player.
pub(crate) const GAIA: PlayerId = PlayerId::new(0).unwrap();

/// The resources a player row caps.
pub const CAPPED_RESOURCES: usize = 5;

/// The world and its players as the tab reads and changes them.
pub trait PlayersHost {
    fn civilizations(
        &mut self,
        #[cfg(not(test))] owner: &dyn ee_sim::world::game_hooks::GameWorld,
        sim_world: &mut ee_sim::World,
    ) -> civs::Catalog;
    fn civilization(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Vec<u8>;
    /// Whether the player's civilization changed. `None` leaves it alone.
    fn apply_civilization(&mut self, player: PlayerId, file: Option<&[u8]>, sim_world: &mut ee_sim::World) -> bool;

    /// The number of AI engines a player can be given.
    fn engine_count(&mut self) -> u32;
    /// The active player changed: the unit and technology tabs follow.
    fn player_changed(&mut self, sim_world: &mut ee_sim::World);

    /// Sort the tech tree into the four lists of the technology page.
    fn collect_technologies(&mut self, sim_world: &mut ee_sim::World);
    fn technology_lists(&mut self, request: tech::Request, sim_world: &mut ee_sim::World) -> tech::Lists;

    fn player_name(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Vec<u8>;
    fn set_player_name(&mut self, player: PlayerId, name: &[u8], sim_world: &mut ee_sim::World);
    fn diplomacy_name(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> String;

    /// The world's players, Gaia included.
    fn num_players(&mut self, sim_world: &ee_sim::World) -> u32;
    fn max_players(&mut self, sim_world: &ee_sim::World) -> u32;
    fn player_exists(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn is_computer(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn player_id(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Option<PlayerId>;
    /// Whether `player` holds `other` for an enemy. The other way round can differ.
    fn is_enemy(&mut self, player: PlayerId, other: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_enemy(&mut self, player: PlayerId, other: PlayerId, enemy: bool, sim_world: &mut ee_sim::World);
    /// Post the action that changes the world's player count (Gaia included).
    fn post_player_count(&mut self, count: u32, sim_world: &mut ee_sim::World);

    fn resource_caps(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> [i32; CAPPED_RESOURCES];
    fn set_resource_caps(&mut self, player: PlayerId, caps: [i32; CAPPED_RESOURCES], sim_world: &mut ee_sim::World);
    fn current_epoch(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn end_epoch(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn set_epochs(&mut self, player: PlayerId, epochs: std::ops::RangeInclusive<u32>, sim_world: &mut ee_sim::World);
    fn shared_los(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_shared_los(&mut self, player: PlayerId, shared: bool, sim_world: &mut ee_sim::World);
    /// Give the player a palette colour. Returns whether it had another one.
    fn apply_color(&mut self, player: PlayerId, color: u32, sim_world: &mut ee_sim::World) -> bool;

    /// The player's slot in the game options: palette colour, reserved for a computer, AI engine.
    fn option_color(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn set_option_color(&mut self, player: PlayerId, color: u32, sim_world: &mut ee_sim::World);
    fn option_cpu_only(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_option_cpu_only(&mut self, player: PlayerId, cpu_only: bool, sim_world: &mut ee_sim::World);
    fn option_engine(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn set_option_engine(&mut self, player: PlayerId, engine: u32, sim_world: &mut ee_sim::World);

    /// The computer player's flags, its citizen percentage (0 to 1, set in percent) and its AI engine.
    fn ai_flags(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> [bool; EE_SCREENS_SEPL_AI_COUNT];
    fn set_ai_flags(
        &mut self,
        player: PlayerId,
        flags: [bool; EE_SCREENS_SEPL_AI_COUNT],
        sim_world: &mut ee_sim::World,
    );
    fn citizens(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> f32;
    fn set_citizens(&mut self, player: PlayerId, percent: i32, sim_world: &mut ee_sim::World);
    fn apply_engine(&mut self, player: PlayerId, engine: u32, sim_world: &mut ee_sim::World);

    fn unit_limits(&mut self, sim_world: &ee_sim::World) -> UnitLimits;
    fn population_limit(&mut self, sim_world: &ee_sim::World) -> i32;
    fn set_population_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World);
    fn wonders_to_win(&mut self, sim_world: &ee_sim::World) -> i32;
    fn set_wonders_to_win(&mut self, wonders: i32, sim_world: &mut ee_sim::World);
    fn rule(&mut self, rule: Rule, sim_world: &ee_sim::World) -> bool;
    fn set_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World);
    /// The same settings in the scenario's game options.
    fn set_option_unit_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World);
    fn set_option_wonders(&mut self, wonders: i32, sim_world: &mut ee_sim::World);
    fn set_option_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World);

    fn post_job(&mut self, job: PlayerJob, player: PlayerId, sim_world: &mut ee_sim::World);
    fn redraw_minimap(&mut self, sim_world: &mut ee_sim::World);
    fn recolor_minimap(&mut self, sim_world: &mut ee_sim::World);
}

// ---- the language's strings (`ee/EEStringIDs.h`; the host `static_assert`s them)

pub const EE_SCREENS_SEPL_IDS_MAX_PLAYERS: u32 = 20512;
pub const EE_SCREENS_SEPL_IDS_START_EPOCH: u32 = 20515;
pub const EE_SCREENS_SEPL_IDS_ALL_PLAYERS: u32 = 20517;
pub const EE_SCREENS_SEPL_IDS_SE_PLAYERS: u32 = 20518;
pub const EE_SCREENS_SEPL_IDS_SE_PLAYER: u32 = 20523;
pub const EE_SCREENS_SEPL_IDS_SE_CIVILIZATION: u32 = 20524;
pub const EE_SCREENS_SEPL_IDS_ENABLE_TECHNOLOGIES: u32 = 20528;
pub const EE_SCREENS_SEPL_IDS_DISABLE_TECHNOLOGIES: u32 = 20529;
pub const EE_SCREENS_SEPL_IDS_UNIT_TYPES: u32 = 20530;
pub const EE_SCREENS_SEPL_IDS_SE_UNIT_GROUP_FIRST: u32 = 20531;
pub const EE_SCREENS_SEPL_IDS_DISPLAY_EPOCHS: u32 = 20547;
pub const EE_SCREENS_SEPL_IDS_END_EPOCH: u32 = 20548;
pub const EE_SCREENS_SEPL_IDS_SE_HUMAN: u32 = 20552;
/// Active, Cheat, Attack, Defend, Build/Repair, Explore, Ignore, Gather, Citizen Percentage: 20556..20564.
pub const EE_SCREENS_SEPL_IDS_SE_ACTIVE: u32 = 20556;
pub const EE_SCREENS_SEPL_IDS_RESOURCE_NAME_FIRST: u32 = 30116;
pub const EE_SCREENS_SEPL_IDS_GAME_OPTIONS: u32 = 30237;
pub const EE_SCREENS_SEPL_IDS_LOBBY_RESOURCES: u32 = 30252;
/// Game Unit Limit, Per Player, Wonders For Victory, Victory Allowed, Teams Locked, Cheat Codes, Unit Improvements,
/// CPU, Only, Shared, LOS: 30448..30458.
pub const EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT: u32 = 30448;
pub const EE_SCREENS_SEPL_IDS_MUTUAL_DIPLOMACY_SETTINGS: u32 = 30480;
pub const EE_SCREENS_SEPL_IDS_USE_CARBON_RESOURCE: u32 = 30493;

const IDS_PER_PLAYER: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 1;
const IDS_WONDERS_FOR_VICTORY: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 2;
const IDS_GAME_VICTORY_ALLOWED: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 3;
const IDS_TEAMS_LOCKED: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 4;
const IDS_GAME_CHEAT_CODES: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 5;
const IDS_UNIT_IMPROVEMENTS: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 6;
const IDS_CPU: u32 = EE_SCREENS_SEPL_IDS_GAME_GAME_UNIT_LIMIT + 7;

// ---- the object

use crate::editor::editor_form::SharedEditorModel;
use ee_sim::ids::PlayerId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowChecks {
    cpu_only: bool,
    shared_los: bool,
    ai: [bool; EE_SCREENS_SEPL_AI_COUNT],
    show_cpu: bool,
    show_los: bool,
    pub show_ai: bool,
    pub citizens: options::PlayerSlider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerFlag {
    CpuOnly,
    SharedLos,
    Ai(usize),
}

/// The final two logical slots of each row hold the citizen percentage and its label.
pub(crate) fn citizens_row(id: u32) -> Option<usize> {
    let offset = id.checked_sub(416)?;
    (offset <= 16 * 24 && offset.is_multiple_of(24)).then_some((offset / 24) as usize)
}

/// A player checkbox's logical address. Row zero supplies only the eight AI defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerCheck {
    row: usize,
    flag: PlayerFlag,
}

impl PlayerCheck {
    pub(crate) fn by_id(id: u32) -> Option<Self> {
        if (408..416).contains(&id) {
            return Some(Self { row: 0, flag: PlayerFlag::Ai((id - 408) as usize) });
        }
        let offset = id.checked_sub(418)?;
        if offset >= 16 * 24 {
            return None;
        }
        let flag = match offset % 24 {
            11 => PlayerFlag::CpuOnly,
            12 => PlayerFlag::SharedLos,
            k @ 14..=21 => PlayerFlag::Ai((k - 14) as usize),
            _ => return None,
        };
        Some(Self { row: 1 + (offset / 24) as usize, flag })
    }

    pub(crate) fn state(self, rows: &[RowChecks; 17]) -> (bool, bool) {
        let row = &rows[self.row];
        match self.flag {
            PlayerFlag::CpuOnly => (row.show_cpu, row.cpu_only),
            PlayerFlag::SharedLos => (row.show_los, row.shared_los),
            PlayerFlag::Ai(i) => (row.show_ai, row.ai[i]),
        }
    }

    pub(crate) fn value(self, rows: &mut [RowChecks; 17]) -> &mut bool {
        let row = &mut rows[self.row];
        match self.flag {
            PlayerFlag::CpuOnly => &mut row.cpu_only,
            PlayerFlag::SharedLos => &mut row.shared_los,
            PlayerFlag::Ai(i) => &mut row.ai[i],
        }
    }

    pub(crate) fn origin(self) -> (usize, usize) {
        let left = match self.flag {
            PlayerFlag::CpuOnly => 519,
            PlayerFlag::SharedLos => 574,
            PlayerFlag::Ai(k) => 182 + 50 * k,
        };
        (left, if self.row == 0 { 74 } else { 130 + (self.row - 1) * 26 })
    }
}

/// Cap edits stay as text until the page is applied, including empty and leading-zero drafts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowResources {
    caps: [std::sync::Arc<str>; 5],
    shown: bool,
}

impl Default for RowResources {
    fn default() -> Self {
        let initial = std::sync::Arc::<str>::from("1000");
        Self { caps: std::array::from_fn(|_| initial.clone()), shown: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerResource {
    row: usize,
    column: usize,
}

impl PlayerResource {
    // AddChar reads at most six input characters. Dropped non-digits still consume one position.
    fn text(input: &str) -> std::sync::Arc<str> {
        input.chars().take_while(|&c| c != '\0').take(6).filter(char::is_ascii_digit).collect::<String>().into()
    }

    pub(crate) fn by_id(id: u32) -> Option<Self> {
        if (400..405).contains(&id) {
            return Some(Self { row: 0, column: (id - 400) as usize });
        }
        let offset = id.checked_sub(419)?;
        (offset < 16 * 24 && offset % 24 < 5)
            .then_some(Self { row: 1 + (offset / 24) as usize, column: (offset % 24) as usize })
    }

    pub(crate) fn read(self, rows: &[RowResources; 17]) -> (bool, &str) {
        let row = &rows[self.row];
        (row.shown, &row.caps[self.column])
    }

    pub(crate) fn edit(self, rows: &mut [RowResources; 17], text: &str) {
        rows[self.row].caps[self.column] = Self::text(text);
    }

    pub(crate) fn origin(self) -> (usize, usize) {
        (145 + 55 * self.column, if self.row == 0 { 74 } else { 130 + (self.row - 1) * 26 })
    }
}

/// The title is localized independently from the editable name saved with the scenario.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerIdentity {
    pub title_shown: bool,
    pub name_shown: bool,
    pub color: u32,
    name: std::sync::Arc<[u8]>,
}

impl PlayerIdentity {
    pub(crate) fn color_row(id: u32) -> Option<usize> {
        let offset = id.checked_sub(428)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    fn set_color(&mut self, index: i32) {
        self.color = match index {
            -1 => 15,
            0..16 => index as u32,
            _ => 0,
        };
    }

    pub(crate) fn cycle_color(&mut self, back: bool) {
        self.set_color(self.color as i32 + if back { -1 } else { 1 });
    }

    pub(crate) fn rgb(&self) -> [f32; 3] {
        crate::gamecpp::database::data().player_color(self.color as usize, 0)
    }

    pub(crate) fn name_row(id: u32) -> Option<usize> {
        let offset = id.checked_sub(427)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    /// Each title occupies its own logical slot but shares the ID 0x13d. The last title wins by ID.
    pub(crate) fn title_row(logical_id: u32) -> Option<usize> {
        let offset = logical_id.checked_sub(418)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    pub(crate) fn title(player: usize, mut string: impl FnMut(u32) -> String) -> String {
        if player == 1 {
            string(EE_SCREENS_SEPL_IDS_SE_HUMAN)
        } else {
            format!("{} {player}", string(EE_SCREENS_SEPL_IDS_SE_PLAYER))
        }
    }

    pub(crate) fn text(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.name)
    }

    pub(crate) fn edit(&mut self, name: &[u8]) {
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        let n = ee_base::plat_core::utf8::bytes_of_chars(name, 50);
        self.name = name[..n].into();
    }
}

/// A player row (`EESEPlayerRow`): row 0 edits all players (no title, name, colour, CPU-only or shared LOS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    player: PlayerId,
}

/// The players in `slots`, up to the last a world can have.
fn players(slots: std::ops::Range<u32>) -> impl Iterator<Item = PlayerId> {
    slots.filter_map(|slot| PlayerId::from_index(slot as usize))
}

/// One shared stance per unordered pair. A cell stays blank until loaded or clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PairStance {
    pub allies: bool,
    pub drawn: bool,
}

impl PairStance {
    pub(crate) fn help(self) -> i32 {
        use crate::editor::editor_seplx::*;
        if self.allies {
            EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ALLIES
        } else {
            EE_SCREENS_SEPX_IDS_PLAYERS_CURRENTLY_ENEMIES
        }
    }
}

pub(crate) const DIPLOMACY_FIRST: u32 = 1245;
const PAIRS: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiplomacyGrid {
    pub(crate) first_slot: Option<u32>,
    pub(crate) names: std::sync::Arc<[String; 15]>,
    pairs: [PairStance; PAIRS],
    pub(crate) hovered: Option<u32>,
}

impl Default for DiplomacyGrid {
    fn default() -> Self {
        Self { first_slot: None, names: Default::default(), pairs: [PairStance::default(); PAIRS], hovered: None }
    }
}

impl DiplomacyGrid {
    pub(crate) fn label_at(&self, slot: u32) -> Option<u32> {
        let index = slot.checked_sub(self.first_slot?.checked_sub(45)?)?;
        (index < 45).then(|| 1200 + index)
    }

    pub(crate) fn label(&self, id: u32, count: u32) -> Option<(String, bool, [u32; 4])> {
        match id {
            1200..=1214 => {
                let column = id - 1200;
                let x = 299 + 25 * column;
                Some(((column + 2).to_string(), column + 1 < count, [x, 100, x + 22, 122]))
            }
            1215..=1244 => {
                let row = (id - 1215) / 2;
                let y = 125 + 25 * row;
                let shown = row + 1 < count;
                Some(if id % 2 == 1 {
                    ((row + 1).to_string(), shown, [249, y, 271, y + 22])
                } else {
                    (self.names[row as usize].clone(), shown, [7, y, 131, y + 22])
                })
            }
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn hide_sprites_for_test(&mut self) {
        for pair in &mut self.pairs {
            pair.drawn = false;
        }
    }

    pub(crate) fn control_at(&self, slot: u32) -> Option<u32> {
        let index = slot.checked_sub(self.first_slot?)?;
        (index < PAIRS as u32).then(|| DIPLOMACY_FIRST + index)
    }

    pub(crate) fn stance(&self, control: u32) -> Option<PairStance> {
        self.pairs.get(control.checked_sub(DIPLOMACY_FIRST)? as usize).copied()
    }

    pub(crate) fn toggle(&mut self, control: u32) -> Option<PairStance> {
        let pair = self.pairs.get_mut(control.checked_sub(DIPLOMACY_FIRST)? as usize)?;
        pair.allies = !pair.allies;
        pair.drawn = true;
        Some(*pair)
    }

    pub(crate) fn position(control: u32) -> Option<(u32, u32)> {
        let k = control.checked_sub(DIPLOMACY_FIRST)?;
        let row = (1..16).find(|&r| k < pair_index(r + 1))?;
        Some((row, row + 1 + k - pair_index(row)))
    }

    pub(crate) fn hit(x: i32, y: i32, count: u32) -> Option<u32> {
        let x = (x as u32).checked_sub(274)?;
        let y = (y as u32).checked_sub(125)?;
        let (row, col) = (1 + y / 25, 1 + x / 25);
        (x % 25 < 23 && y % 25 < 23 && row < col && col <= count.min(16))
            .then(|| DIPLOMACY_FIRST + pair_index(row) + col - row - 1)
    }
}

/// The player tab (`EESEPlayerScreen`).
#[derive(Debug)]
pub struct Players {
    #[cfg(not(test))]
    owner: &'static crate::sim_world::WorldCell,
    model: crate::editor::editor_form::SharedEditorModel,
    pub rows: [Row; 17],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerUpdates {
    // A change reloads epoch media. Some changes also require the entire tech tree.
    reloads: [Option<bool>; 17],
    redraw_minimap: bool,
}

/// Iced draws the player and technology headings. Preserve their logical form positions
/// for scripts that address controls by index. Group changes leave the last player page intact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerHeadings {
    players: Option<u32>,
    tech: Option<u32>,
    game: Option<u32>,
    page: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlayerHeading {
    pub id: u32,
    pub string: u32,
    pub group: i32,
    pub shown: bool,
    pub rect: [u32; 4],
    pub font_height: u32,
}

impl PlayerHeadings {
    const PLAYERS: u32 = 25;
    const ROW_SLOTS: u32 = 18 + 16 * 24;
    const TECH: u32 = 4;

    /// Row controls reserve an index for each ID, including the reused player title.
    pub(crate) fn player_row_id(self, slot: u32) -> Option<u32> {
        let offset = slot.checked_sub(self.players? + Self::PLAYERS + 2)?;
        (offset < Self::ROW_SLOTS).then(|| 400 + offset)
    }

    pub(crate) fn is_max_players(self, slot: u32) -> bool {
        self.players.is_some_and(|first| slot.checked_sub(first) == Some(Self::PLAYERS))
    }

    pub(crate) fn is_set_all(self, slot: u32) -> bool {
        self.players.is_some_and(|first| slot.checked_sub(first) == Some(Self::PLAYERS + 1))
    }

    pub(crate) fn is_display_epochs(self, slot: u32) -> bool {
        let offset = Self::TECH + TechFilter::ALL.len() as u32 + 2 + TechArrow::ALL.len() as u32;
        self.tech.is_some_and(|first| slot.checked_sub(first) == Some(offset))
    }

    pub(crate) fn tech_side_at(self, slot: u32) -> Option<tech::Side> {
        let first = self.tech? + Self::TECH + TechFilter::ALL.len() as u32;
        if first == slot {
            Some(tech::Side::Enabled)
        } else if first + 1 + TechArrow::ALL.len() as u32 == slot {
            Some(tech::Side::Disabled)
        } else {
            None
        }
    }

    pub(crate) fn tech_arrow_at(self, slot: u32) -> Option<TechArrow> {
        // The enabling list follows the four headings and four filters.
        let first = self.tech? + Self::TECH + TechFilter::ALL.len() as u32 + 1;
        TechArrow::ALL.get(slot.checked_sub(first)? as usize).copied()
    }

    pub(crate) fn tech_filter_at(self, slot: u32) -> Option<TechFilter> {
        let index = slot.checked_sub(self.tech?)?.checked_sub(Self::TECH)?;
        TechFilter::ALL.get(index as usize).copied()
    }

    pub(crate) fn tab_at(self, slot: u32) -> Option<PlayerPage> {
        let first = self.tech?.checked_sub(PlayerPage::ALL.len() as u32)?;
        PlayerPage::ALL.get(slot.checked_sub(first)? as usize).copied()
    }

    pub(crate) fn at(self, slot: u32) -> Option<PlayerHeading> {
        if let Some(offset @ 0..=1) = self.game.and_then(|first| slot.checked_sub(first)) {
            let (id, string, rect) = if offset == 0 {
                (0x17a, EE_SCREENS_SEPL_IDS_MUTUAL_DIPLOMACY_SETTINGS, [7, 50, 561, 74])
            } else {
                (0x17b, EE_SCREENS_SEPL_IDS_GAME_OPTIONS, [600, 50, 774, 74])
            };
            return Some(PlayerHeading { id, string, rect, group: 8, shown: true, font_height: 20 });
        }
        let (id, string, x, y, width, group, shown) = match slot.checked_sub(self.players?)? {
            0 => (0x12e, EE_SCREENS_SEPL_IDS_LOBBY_RESOURCES, 145, 25, 290, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            1 => (0x15b, EE_SCREENS_SEPL_IDS_MAX_PLAYERS, 5, 25, 125, 4, true),
            n @ 2..=6 => {
                let i = n - 2;
                (
                    0x12f + i,
                    EE_SCREENS_SEPL_IDS_RESOURCE_NAME_FIRST + i,
                    145 + i * 55,
                    50,
                    55,
                    4,
                    self.page == EE_SCREENS_SEPL_PAGE1,
                )
            }
            7 => (0x13b, EE_SCREENS_SEPL_IDS_START_EPOCH, 440, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            8 => (0x16b, EE_SCREENS_SEPL_IDS_END_EPOCH, 620, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE1),
            n @ 9..=12 => {
                let i = n - 9;
                (0x16c + i, IDS_CPU + i, 505 + i / 2 * 55, 25 + i % 2 * 25, 48, 4, self.page == EE_SCREENS_SEPL_PAGE2)
            }
            13 => (0x13e, EE_SCREENS_SEPL_IDS_SE_CIVILIZATION, 325, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE2),
            14 => (0x13f, EE_SCREENS_SEPL_IDS_SE_PLAYER, 145, 50, 175, 4, self.page == EE_SCREENS_SEPL_PAGE2),
            n @ 15..=23 => {
                let i = n - 15;
                let (x, y, width) = if i == 8 { (570, 50, 175) } else { (158 + 50 * i, 50 - i % 2 * 25, 75) };
                (0x171 + i, EE_SCREENS_SEPL_IDS_SE_ACTIVE + i, x, y, width, 4, self.page == EE_SCREENS_SEPL_AI_SETTINGS)
            }
            24 => (0x143, EE_SCREENS_SEPL_IDS_ALL_PLAYERS, 5, 74, 100, 4, true),
            _ => match slot.checked_sub(self.tech?)? {
                0 => (0x145, EE_SCREENS_SEPL_IDS_SE_PLAYER, 5, 50, 140, 5, true),
                1 => (0x146, EE_SCREENS_SEPL_IDS_UNIT_TYPES, 5, 200, 140, 5, true),
                2 => (0x147, EE_SCREENS_SEPL_IDS_ENABLE_TECHNOLOGIES, 245, 50, 250, 5, true),
                3 => (0x148, EE_SCREENS_SEPL_IDS_DISABLE_TECHNOLOGIES, 545, 50, 250, 5, true),
                _ => return None,
            },
        };
        // Build/Repair uses the small font inside the same 16px row.
        let font_height = if id == 0x175 { 11 } else { 16 };
        Some(PlayerHeading { id, string, group, shown, rect: [x, y, x + width - 1, y + 15], font_height })
    }

    pub(crate) fn by_id(self, id: u32) -> Option<PlayerHeading> {
        let first = self.players?;
        let tech = self.tech?;
        (first..first + Self::PLAYERS)
            .chain(tech..tech + Self::TECH)
            .chain(self.game.into_iter().flat_map(|i| i..i + 2))
            .filter_map(|slot| self.at(slot))
            .find(|h| h.id == id)
    }
}

/// The first diplomacy button of a player (the upper triangle packed row by row; `PairIndex`).
pub fn pair_index(player: u32) -> u32 {
    let remaining = 16u32.wrapping_sub(player);
    120u32.wrapping_sub((remaining.wrapping_add(1).wrapping_mul(remaining) as f32 * 0.5f32) as u32)
}

/// The diplomacy button of a player and one that comes after it.
fn pair_of(player: PlayerId, other: PlayerId) -> usize {
    pair_index(player.raw().into()) as usize + other.index() - player.index() - 1
}

impl Players {
    /// `EESEPlayerScreen`'s constructor on the form: the player pages' controls, the tech tree page's, the game
    /// options page's (ids from 1200); `index` is the form's next control index (advanced).
    pub(crate) fn new<H: PlayersHost + ?Sized>(
        h: &mut H,
        index: &mut u32,
        model: crate::editor::editor_form::SharedEditorModel,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> Players {
        let limits = h.unit_limits(sim_world);
        // Retain the loaded IDs with the controls so selecting a row never enters the world under the model lock.
        #[cfg(not(test))]
        let titles: std::sync::Arc<[u32]> = {
            let world = &*sim_world;
            let tech = world.tech();
            (0..tech.epoch_count()).map(|epoch| tech.epoch_title_id(epoch) as u32).collect()
        };
        #[cfg(test)]
        let titles: std::sync::Arc<[u32]> = (0..15).collect();
        {
            let mut state = model.lock();
            state.player_page = PlayerPage::Resources;
            state.player_epochs = [epochs::EpochRange::new(titles.len() as u32); 17];
            state.epoch_titles = titles;
            state.player_epochs[0].load(0, 14);
            for (player, identity) in state.player_identities.iter_mut().enumerate() {
                identity.color = player as u32;
            }
            for (player, row) in state.player_checks.iter_mut().enumerate() {
                row.citizens = options::PlayerSlider::citizens(player);
            }
            // Preserve logical slots for the replay protocol. No native controls are made.
            let players = *index;
            let tech = players + PlayerHeadings::PLAYERS + 2 + PlayerHeadings::ROW_SLOTS + PlayerPage::ALL.len() as u32;
            let grid =
                tech + PlayerHeadings::TECH + TechFilter::ALL.len() as u32 + 2 + TechArrow::ALL.len() as u32 + 1 + 45;
            let game = grid + PAIRS as u32;
            state.player_headings =
                PlayerHeadings { players: Some(players), tech: Some(tech), game: Some(game), ..Default::default() };
            state.diplomacy.first_slot = Some(grid);
            state.game_options = GameOptions::new(game + 2, limits);
            *index = game + 2 + GameOptions::SLOTS;
        }
        Players {
            #[cfg(not(test))]
            owner,
            model,
            rows: std::array::from_fn(|slot| Row { player: PlayerId::from_index(slot).expect("a row for each slot") }),
        }
    }
}

/// u32::MAX: a combo box with no selection (`UIsNone32`).
pub(crate) const NONE: u32 = u32::MAX;

impl Row {
    /// `Hide`: every control hidden.
    fn hide(&self, model: &SharedEditorModel) {
        {
            let mut state = model.lock();
            state.player_resources[self.player.index()].shown = false;
            state.player_epochs[self.player.index()].shown = false;
            state.player_engines[self.player.index()].shown = false;
            state.player_civs[self.player.index()].shown = false;
            state.player_identities[self.player.index()].title_shown = false;
            state.player_identities[self.player.index()].name_shown = false;
            let flags = &mut state.player_checks[self.player.index()];
            flags.show_cpu = false;
            flags.show_los = false;
            flags.show_ai = false;
        }
    }

    /// `Show`: the controls of a page (epochs, colour, resource caps; civilization, name, shared LOS and computer
    /// players' CPU-only; computer players' AI settings).
    fn show<H: PlayersHost + ?Sized>(
        &self,
        h: &mut H,
        page: u32,
        model: &SharedEditorModel,
        sim_world: &mut ee_sim::World,
    ) {
        let player = self.player;
        let one_player = player.index() > 0;
        let exists = one_player && h.player_exists(player, sim_world);
        self.hide(model);
        if one_player {
            let identity = &mut model.lock().player_identities[self.player.index()];
            identity.title_shown =
                matches!(page, EE_SCREENS_SEPL_PAGE1 | EE_SCREENS_SEPL_PAGE2 | EE_SCREENS_SEPL_AI_SETTINGS);
            identity.name_shown = page == EE_SCREENS_SEPL_PAGE2;
        }
        match page {
            EE_SCREENS_SEPL_PAGE1 => {
                let mut state = model.lock();
                state.player_resources[self.player.index()].shown = true;
                state.player_epochs[self.player.index()].shown = true;
            }
            EE_SCREENS_SEPL_PAGE2 => {
                model.lock().player_civs[self.player.index()].shown = true;
                if !exists {
                    return;
                }
                model.lock().player_checks[self.player.index()].show_los = true;
                if !h.is_computer(player, sim_world) {
                    return;
                }
                model.lock().player_checks[self.player.index()].show_cpu = true;
                model.lock().player_engines[self.player.index()].shown = true;
            }
            EE_SCREENS_SEPL_AI_SETTINGS => {
                if exists && !h.is_computer(player, sim_world) {
                    return;
                }
                model.lock().player_checks[self.player.index()].show_ai = true;
            }
            _ => {}
        }
    }

    /// `CopyFrom`: another row's settings into this row's shown controls.
    fn copy_from(&self, from: &Row, model: &SharedEditorModel) {
        {
            let mut state = model.lock();
            if state.player_civs[self.player.index()].shown {
                let source = &state.player_civs[from.player.index()];
                if source.to_save().is_some() {
                    let index = source.index() as u32;
                    state.player_civs[self.player.index()].select(index);
                }
            }
            if self.player.index() != 0 && from.player.index() != 0 {
                state.player_identities[self.player.index()].name =
                    state.player_identities[from.player.index()].name.clone();
                if state.player_identities[self.player.index()].title_shown {
                    state.player_identities[self.player.index()].color =
                        state.player_identities[from.player.index()].color;
                }
                if state.player_engines[self.player.index()].shown {
                    if let Some(choice) = state.player_engines[from.player.index()].to_save() {
                        state.player_engines[self.player.index()].select(choice);
                    }
                }
            }
            let source_epochs = state.player_epochs[from.player.index()];
            state.player_epochs[self.player.index()].copy_shown(source_epochs);
            if state.player_resources[self.player.index()].shown {
                state.player_resources[self.player.index()].caps =
                    state.player_resources[from.player.index()].caps.clone();
            }
            let rows = &mut state.player_checks;
            let source = rows[from.player.index()];
            let target = &mut rows[self.player.index()];
            if from.player.index() != 0 && target.show_cpu {
                target.cpu_only = source.cpu_only;
            }
            if from.player.index() != 0 && target.show_los {
                target.shared_los = source.shared_los;
            }
            if target.show_ai {
                target.ai = source.ai;
                target.citizens.set(source.citizens.value);
            }
        }
    }

    /// `Load`: the civilizations; for a player its caps, colour, flags, epochs, name, civilization and AI.
    fn load<H: PlayersHost + ?Sized>(&self, h: &mut H, model: &SharedEditorModel, sim_world: &mut ee_sim::World) {
        let player = self.player;
        if player.index() == 0 {
            return;
        }
        let caps = h.resource_caps(player, sim_world).map(|cap| PlayerResource::text(&(cap as u32).to_string()));
        model.lock().player_resources[self.player.index()].caps = caps;
        let color = h.option_color(player, sim_world);
        model.lock().player_identities[self.player.index()].set_color(color as i32);
        let cpu = h.option_cpu_only(player, sim_world);
        model.lock().player_checks[self.player.index()].cpu_only = cpu;
        let los = h.shared_los(player, sim_world);
        model.lock().player_checks[self.player.index()].shared_los = los;
        let start = h.current_epoch(player, sim_world);
        let end = h.end_epoch(player, sim_world);
        model.lock().player_epochs[self.player.index()].load(start, end);
        let name = h.player_name(player, sim_world);
        model.lock().player_identities[self.player.index()].edit(&name);
        let count = h.engine_count();
        let engine = h.option_engine(player, sim_world);
        model.lock().player_engines[self.player.index()].load(engine, count);
        if !h.is_computer(player, sim_world) {
            return;
        }
        let flags = h.ai_flags(player, sim_world);
        model.lock().player_checks[self.player.index()].ai = flags;
        let citizens = h.citizens(player, sim_world);
        // (long)(percentage * 100 + 0.0001): two f32 operations, truncated
        model.lock().player_checks[self.player.index()].citizens.set((citizens * 100.0f32 + 0.0001f32) as i32);
    }
}

impl Players {
    /// `Load`: the players' names and pairs' stances (enemies if either side is), the options.
    fn load_options<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let model = &self.model;
        let n = h.num_players(sim_world).min(17);
        let mut pairs = [PairStance::default(); PAIRS];
        let mut names = core::array::from_fn(|_| String::new());
        for player in players(1..n) {
            let i = u32::from(player.raw());
            if i + 1 < n {
                names[player.index() - 1] = h.diplomacy_name(player, sim_world);
            }
            for other in players(i + 1..n) {
                let enemies = h.is_enemy(player, other, sim_world) | h.is_enemy(other, player, sim_world);
                pairs[pair_of(player, other)] = PairStance { allies: !enemies, drawn: true };
            }
        }
        {
            let mut model = model.lock();
            model.diplomacy.pairs = pairs;
            model.diplomacy.names = std::sync::Arc::new(names);
        }
        let population = h.population_limit(sim_world);
        let wonders = h.wonders_to_win(sim_world);
        let checks = Rule::ALL.map(|rule| h.rule(rule, sim_world));
        let options = &mut model.lock().game_options;
        options.population.set(population);
        options.wonders.set(wonders);
        options.checks = checks;
    }

    /// `Save`: each existing pair's stance both ways; with a player 0, the options to the world (most also to its
    /// game options).
    fn save_options<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let (grid, options) = {
            let model = self.model.lock();
            (model.diplomacy.clone(), model.game_options)
        };
        for player in players(1..17) {
            if !h.player_exists(player, sim_world) {
                continue;
            }
            for other in players(u32::from(player.raw()) + 1..17) {
                if !h.player_exists(other, sim_world) {
                    continue;
                }
                let enemy = !grid.pairs[pair_of(player, other)].allies;
                h.set_enemy(player, other, enemy, sim_world);
                h.set_enemy(other, player, enemy, sim_world);
            }
        }
        if !h.player_exists(GAIA, sim_world) {
            return;
        }
        let limit = options.population.value;
        h.set_population_limit(limit, sim_world);
        h.set_option_unit_limit(limit, sim_world);
        let wonders = options.wonders.value;
        h.set_wonders_to_win(wonders, sim_world);
        h.set_option_wonders(wonders, sim_world);
        for (rule, on) in Rule::ALL.into_iter().zip(options.checks) {
            h.set_rule(rule, on, sim_world);
            if rule.is_game_option() {
                h.set_option_rule(rule, on, sim_world);
            }
        }
    }

    /// `SetPlayerCount`: rows 1..count shown on the page and the rest hidden, the player combo refilled (Human,
    /// Player 2, ...), the diplomacy grid, and the world's player count posted as count + 1.
    pub fn set_player_count<H: PlayersHost + ?Sized>(&self, h: &mut H, count: u32, sim_world: &mut ee_sim::World) {
        let page = self.model.lock().player_page as u32;
        for i in 1..=count.min(16) {
            self.rows[i as usize].show(h, page, &self.model, sim_world);
        }
        self.model.lock().player_selector.reset(count);
        h.player_changed(sim_world);
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(&self.model);
        }
        h.post_player_count(count.wrapping_add(1), sim_world);
    }

    /// The rows 0..=count shown on a page, the rest hidden.
    fn show_rows<H: PlayersHost + ?Sized>(&self, h: &mut H, page: u32, count: u32, sim_world: &mut ee_sim::World) {
        let mut i = 0u32;
        loop {
            self.rows[i as usize].show(h, page, &self.model, sim_world);
            i += 1;
            if i > count || i > 16 {
                break;
            }
        }
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(&self.model);
        }
    }

    /// Refresh the first page, the player limit and the current number of active
    /// players, the tech type lists.
    pub fn refresh<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model.lock().player_headings.page = EE_SCREENS_SEPL_PAGE1;
        let limit = h.num_players(sim_world).saturating_sub(1).clamp(2, 16);
        let max = h.max_players(sim_world);
        let count = max.saturating_sub(1).clamp(2, limit);
        self.model.lock().player_counts = PlayerCounts { limit, selected: (count > 2).then_some((count - 2) as usize) };
        self.show_rows(h, EE_SCREENS_SEPL_PAGE1, 2, sim_world);
        self.set_player_count(h, count, sim_world);
        self.build_tech_type_lists(h, sim_world);
    }

    /// `Load`: refreshed, every player's row and the game options page loaded from the world.
    pub fn load<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.refresh(h, sim_world);
        let n = h.num_players(sim_world);
        let catalog = h.civilizations(
            #[cfg(not(test))]
            self.owner,
            sim_world,
        );
        for player in players(0..n) {
            let file = if player == GAIA { Vec::new() } else { h.civilization(player, sim_world) };
            self.model.lock().player_civs[player.index()].load(catalog.clone(), &file);
            self.rows[player.index()].load(h, &self.model, sim_world);
        }
        self.load_options(h, sim_world);
    }

    /// Reenter on the resources page, even when the previous visit ended on another page.
    pub fn enter<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.select_page(h, PlayerPage::Resources, sim_world);
        self.model.lock().player_selector.origin = [5, 74];
    }

    /// Hide the player selector and store edits before leaving the tab.
    pub fn leave<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model.lock().player_selector.visible = false;
        self.store(h, sim_world);
    }

    pub(crate) fn choose_count<H: PlayersHost + ?Sized>(&self, h: &mut H, count: u32, sim_world: &mut ee_sim::World) {
        {
            let mut model = self.model.lock();
            if !(2..=model.player_counts.limit).contains(&count) {
                return;
            }
            model.player_counts.selected = Some((count - 2) as usize);
        }
        self.set_player_count(h, count, sim_world);
    }

    /// Current player count, excluding Gaia.
    pub fn player_count(&self) -> u32 {
        self.model.lock().player_counts.count()
    }

    /// `MarkPlayerChanged`: changed, and needing a full tech tree reload when `refresh`.
    pub fn mark_changed(&self, player: PlayerId, refresh: bool) {
        let pending = &mut self.model.lock().player_updates.reloads[player.index()];
        *pending = Some(refresh || pending.unwrap_or_default());
    }

    /// `Store`: the rows' epochs saved, all settings applied, each changed player's epoch media and tech tree
    /// reloaded by the load thread, the mini-map redrawn after a colour change.
    pub fn store<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let count = self.player_count() + 1;
        for player in players(1..count) {
            self.save_row(h, player, sim_world);
        }
        self.apply_player_settings(h, sim_world);
        // A callback can mark another change while the work is being posted.
        // Take only this batch and never keep the model lock while calling the host.
        let updates = std::mem::take(&mut self.model.lock().player_updates);
        let jobs: [fn(bool) -> PlayerJob; 3] =
            [|_| PlayerJob::LoadEpochs, |full| PlayerJob::ReloadTechTree { full }, |_| PlayerJob::UnloadEpochs];
        for job in jobs {
            for player in players(0..17) {
                if let Some(full) = updates.reloads[player.index()] {
                    h.post_job(job(full), player, sim_world);
                }
            }
        }
        if updates.redraw_minimap {
            h.redraw_minimap(sim_world);
        }
    }

    /// `EESEPlayerRow::Save`: row `player`'s epochs to its tech tree, the player marked changed if the start moved.
    fn save_row<H: PlayersHost + ?Sized>(&self, h: &mut H, player: PlayerId, sim_world: &mut ee_sim::World) {
        let range = self.model.lock().player_epochs[player.index()];
        let (start, end) = (range.start, range.end);
        if start != h.current_epoch(player, sim_world) {
            self.mark_changed(player, true);
        }
        h.set_epochs(player, start..=end, sim_world);
    }

    /// `EESEPlayerRow::ApplySettings`: row `player` to its player.
    fn apply_row<H: PlayersHost + ?Sized>(&self, h: &mut H, player: PlayerId, sim_world: &mut ee_sim::World) {
        let row = &self.rows[player.index()];
        let caps = self.model.lock().player_resources[row.player.index()]
            .caps
            .each_ref()
            .map(|text| crate::hud::hud_direct::atoi(text.as_bytes()));
        h.set_resource_caps(player, caps, sim_world);
        let color = self.model.lock().player_identities[row.player.index()].color;
        if h.apply_color(player, color, sim_world) {
            self.model.lock().player_updates.redraw_minimap = true;
        }
        h.set_option_color(player, color, sim_world);
        let flags = self.model.lock().player_checks[row.player.index()];
        h.set_option_cpu_only(player, flags.cpu_only, sim_world);
        let engine = self.model.lock().player_engines[row.player.index()].to_save();
        if let Some(engine) = engine {
            h.set_option_engine(player, engine, sim_world);
        }
        let name = self.model.lock().player_identities[row.player.index()].name.clone();
        h.set_player_name(player, &name, sim_world);
        h.set_shared_los(player, flags.shared_los, sim_world);
        let civ = self.model.lock().player_civs[row.player.index()].clone();
        let changed = h.apply_civilization(player, civ.to_save(), sim_world);
        if h.is_computer(player, sim_world) {
            h.set_ai_flags(player, flags.ai, sim_world);
            h.set_citizens(player, flags.citizens.value, sim_world);
            if let Some(engine) = engine {
                h.apply_engine(player, engine, sim_world);
            }
        }
        if changed {
            if let Some(id) = h.player_id(player, sim_world) {
                self.mark_changed(id, false);
            }
        }
    }

    /// `CopyFirstPlayerToAll`: the all-players row into every player's row.
    pub fn copy_first_to_all<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let n = h.num_players(sim_world);
        for i in 1..n.min(17) {
            self.rows[i as usize].copy_from(&self.rows[0], &self.model);
        }
    }

    /// `ApplyPlayerSettings`: every existing player's row and the game options page to the world, the mini-map
    /// recoloured.
    pub fn apply_player_settings<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let n = h.num_players(sim_world);
        for player in players(1..n) {
            if h.player_exists(player, sim_world) {
                self.apply_row(h, player, sim_world);
            }
        }
        self.save_options(h, sim_world);
        h.recolor_minimap(sim_world);
    }

    /// `BuildTechTypeLists`: the tech tree sorted into the four lists, the tech lists refilled.
    pub fn build_tech_type_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.collect_technologies(sim_world);
        self.fill_tech_lists(h, sim_world);
    }

    /// `FillTechLists`: both tech lists for the chosen player and the checked unit type (units, buildings, heroes,
    /// else technologies).
    pub fn fill_tech_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.update_lists(h, false, sim_world);
    }

    pub fn rebuild_tech_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.update_lists(h, true, sim_world);
    }

    fn update_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, rebuild: bool, sim_world: &mut ee_sim::World) {
        let request = {
            let model = self.model.lock();
            tech::Request {
                #[cfg(not(test))]
                owner: self.owner,
                filter: model.tech_filter,
                player: model.player_selector.player(),
                by_epoch: model.display_epochs,
                rebuild: rebuild.then(|| model.tech_lists.clone()),
            }
        };
        let lists = h.technology_lists(request, sim_world);
        self.model.lock().tech_lists = lists;
    }

    /// Keep the last player headings and rows while Tech or Options is visible.
    pub fn select_page<H: PlayersHost + ?Sized>(&self, h: &mut H, page: PlayerPage, sim_world: &mut ee_sim::World) {
        let count = {
            let mut model = self.model.lock();
            if model.player_page == page {
                return;
            }
            model.player_page = page;
            model.player_selector.visible = page == PlayerPage::Tech;
            if matches!(page, PlayerPage::Tech | PlayerPage::Options) {
                return;
            }
            model.player_headings.page = page as u32;
            model.player_counts.count()
        };
        self.show_rows(h, page as u32, count, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(slot: u8) -> PlayerId {
        PlayerId::new(slot).unwrap()
    }

    /// What the tab changed or asked for. Plain reads are answered and not recorded.
    #[derive(Clone, Debug, PartialEq)]
    enum Event {
        PostCount(u32),
        CollectTechs,
        FillTechs(TechFilter, PlayerId),
        Enemy(PlayerId, PlayerId, bool),
        Caps(PlayerId, [i32; CAPPED_RESOURCES]),
        Epochs(PlayerId, u32, u32),
        SharedLos(PlayerId, bool),
        Color(PlayerId, u32),
        OptionColor(PlayerId, u32),
        OptionCpuOnly(PlayerId, bool),
        AiFlags(PlayerId, [bool; EE_SCREENS_SEPL_AI_COUNT]),
        Citizens(PlayerId, i32),
        ApplyEngine(PlayerId, u32),
        Population(i32),
        Wonders(i32),
        Rule(Rule, bool),
        OptionUnitLimit(i32),
        OptionWonders(i32),
        OptionRule(Rule, bool),
        Job(PlayerJob, PlayerId),
        RedrawMinimap,
        RecolorMinimap,
    }

    #[derive(Default)]
    struct Rec {
        log: Vec<Event>,
        players: u32,
        computer: bool,
        current_epoch: u32,
        engines: [u32; 17],
        on_post: Option<std::sync::Arc<Players>>,
        names: std::collections::HashMap<PlayerId, Vec<u8>>,
    }

    impl PlayersHost for Rec {
        fn civilizations(&mut self, _: &mut ee_sim::World) -> civs::Catalog {
            Default::default()
        }
        fn civilization(&mut self, _: PlayerId, _: &ee_sim::World) -> Vec<u8> {
            Vec::new()
        }
        fn apply_civilization(&mut self, _: PlayerId, _: Option<&[u8]>, _: &mut ee_sim::World) -> bool {
            false
        }
        fn engine_count(&mut self) -> u32 {
            5
        }
        fn player_changed(&mut self, _: &mut ee_sim::World) {}
        fn collect_technologies(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::CollectTechs);
        }
        fn technology_lists(&mut self, request: tech::Request, _: &mut ee_sim::World) -> tech::Lists {
            self.log.push(Event::FillTechs(request.filter, request.player));
            Default::default()
        }
        fn player_name(&mut self, player: PlayerId, _: &ee_sim::World) -> Vec<u8> {
            self.names.get(&player).cloned().unwrap_or_default()
        }
        fn set_player_name(&mut self, player: PlayerId, name: &[u8], _: &mut ee_sim::World) {
            self.names.insert(player, name.to_vec());
        }
        fn diplomacy_name(&mut self, player: PlayerId, _: &ee_sim::World) -> String {
            format!("Player {}", player.raw())
        }
        fn num_players(&mut self, _: &ee_sim::World) -> u32 {
            self.players
        }
        fn max_players(&mut self, _: &ee_sim::World) -> u32 {
            4
        }
        fn player_exists(&mut self, player: PlayerId, _: &ee_sim::World) -> bool {
            u32::from(player.raw()) < self.players
        }
        fn is_computer(&mut self, _: PlayerId, _: &ee_sim::World) -> bool {
            self.computer
        }
        fn player_id(&mut self, player: PlayerId, _: &ee_sim::World) -> Option<PlayerId> {
            Some(player)
        }
        // Asymmetric on purpose, player 2 considers player 1 an enemy.
        fn is_enemy(&mut self, player: PlayerId, other: PlayerId, _: &ee_sim::World) -> bool {
            (player.raw(), other.raw()) == (2, 1)
        }
        fn set_enemy(&mut self, player: PlayerId, other: PlayerId, enemy: bool, _: &mut ee_sim::World) {
            self.log.push(Event::Enemy(player, other, enemy));
        }
        fn post_player_count(&mut self, count: u32, _: &mut ee_sim::World) {
            self.log.push(Event::PostCount(count));
        }
        fn resource_caps(&mut self, _: PlayerId, _: &ee_sim::World) -> [i32; CAPPED_RESOURCES] {
            [0; CAPPED_RESOURCES]
        }
        fn set_resource_caps(&mut self, player: PlayerId, caps: [i32; CAPPED_RESOURCES], _: &mut ee_sim::World) {
            self.log.push(Event::Caps(player, caps));
        }
        fn current_epoch(&mut self, _: PlayerId, _: &ee_sim::World) -> u32 {
            self.current_epoch
        }
        fn end_epoch(&mut self, _: PlayerId, _: &ee_sim::World) -> u32 {
            0
        }
        fn set_epochs(&mut self, player: PlayerId, epochs: std::ops::RangeInclusive<u32>, _: &mut ee_sim::World) {
            self.log.push(Event::Epochs(player, *epochs.start(), *epochs.end()));
        }
        fn shared_los(&mut self, _: PlayerId, _: &ee_sim::World) -> bool {
            false
        }
        fn set_shared_los(&mut self, player: PlayerId, shared: bool, _: &mut ee_sim::World) {
            self.log.push(Event::SharedLos(player, shared));
        }
        fn apply_color(&mut self, player: PlayerId, color: u32, _: &mut ee_sim::World) -> bool {
            self.log.push(Event::Color(player, color));
            false
        }
        fn option_color(&mut self, _: PlayerId, _: &ee_sim::World) -> u32 {
            0
        }
        fn set_option_color(&mut self, player: PlayerId, color: u32, _: &mut ee_sim::World) {
            self.log.push(Event::OptionColor(player, color));
        }
        fn option_cpu_only(&mut self, _: PlayerId, _: &ee_sim::World) -> bool {
            false
        }
        fn set_option_cpu_only(&mut self, player: PlayerId, cpu_only: bool, _: &mut ee_sim::World) {
            self.log.push(Event::OptionCpuOnly(player, cpu_only));
        }
        fn option_engine(&mut self, player: PlayerId, _: &ee_sim::World) -> u32 {
            self.engines[player.index()]
        }
        fn set_option_engine(&mut self, player: PlayerId, engine: u32, _: &mut ee_sim::World) {
            self.engines[player.index()] = engine;
        }
        fn ai_flags(&mut self, _: PlayerId, _: &ee_sim::World) -> [bool; EE_SCREENS_SEPL_AI_COUNT] {
            Default::default()
        }
        fn set_ai_flags(&mut self, player: PlayerId, flags: [bool; EE_SCREENS_SEPL_AI_COUNT], _: &mut ee_sim::World) {
            self.log.push(Event::AiFlags(player, flags));
        }
        fn citizens(&mut self, _: PlayerId, _: &ee_sim::World) -> f32 {
            0.0
        }
        fn set_citizens(&mut self, player: PlayerId, percent: i32, _: &mut ee_sim::World) {
            self.log.push(Event::Citizens(player, percent));
        }
        fn apply_engine(&mut self, player: PlayerId, engine: u32, _: &mut ee_sim::World) {
            self.log.push(Event::ApplyEngine(player, engine));
        }
        fn unit_limits(&mut self, _: &ee_sim::World) -> UnitLimits {
            UnitLimits { min: 100, max: 1200, default: 500 }
        }
        fn population_limit(&mut self, _: &ee_sim::World) -> i32 {
            0
        }
        fn set_population_limit(&mut self, limit: i32, _: &mut ee_sim::World) {
            self.log.push(Event::Population(limit));
        }
        fn wonders_to_win(&mut self, _: &ee_sim::World) -> i32 {
            0
        }
        fn set_wonders_to_win(&mut self, wonders: i32, _: &mut ee_sim::World) {
            self.log.push(Event::Wonders(wonders));
        }
        fn rule(&mut self, _: Rule, _: &ee_sim::World) -> bool {
            false
        }
        fn set_rule(&mut self, rule: Rule, on: bool, _: &mut ee_sim::World) {
            self.log.push(Event::Rule(rule, on));
        }
        fn set_option_unit_limit(&mut self, limit: i32, _: &mut ee_sim::World) {
            self.log.push(Event::OptionUnitLimit(limit));
        }
        fn set_option_wonders(&mut self, wonders: i32, _: &mut ee_sim::World) {
            self.log.push(Event::OptionWonders(wonders));
        }
        fn set_option_rule(&mut self, rule: Rule, on: bool, _: &mut ee_sim::World) {
            self.log.push(Event::OptionRule(rule, on));
        }
        fn post_job(&mut self, job: PlayerJob, player: PlayerId, _: &mut ee_sim::World) {
            if let Some(tab) = self.on_post.take() {
                tab.mark_changed(PlayerId::new(2).unwrap(), true);
            }
            self.log.push(Event::Job(job, player));
        }
        fn redraw_minimap(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::RedrawMinimap);
        }
        fn recolor_minimap(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::RecolorMinimap);
        }
    }

    impl Rec {
        fn jobs(&self) -> Vec<(PlayerJob, PlayerId)> {
            self.log
                .iter()
                .filter_map(|e| if let Event::Job(job, player) = e { Some((*job, *player)) } else { None })
                .collect()
        }
    }

    fn made(sim_world: &mut ee_sim::World) -> (Rec, Players, u32) {
        let mut h = Rec { players: 5, ..Default::default() };
        let mut index = 270;
        let p = Players::new(&mut h, &mut index, Default::default(), sim_world);
        (h, p, index)
    }

    #[test]
    fn pair_index_packs_the_upper_triangle() {
        assert_eq!(pair_index(1), 0);
        assert_eq!(pair_index(2), 15);
        assert_eq!(pair_index(3), 29);
        assert_eq!(pair_index(15), 119);
        assert_eq!(pair_index(16), 120);
    }

    #[test]
    fn the_tab_reserves_the_original_ids_without_allocating_controls() {
        let sim_world = &mut ee_sim::World::new();
        let (_, p, index) = made(sim_world);
        // 25 headers, the combo, Set All Players, row 0 (18), rows 1..16 (24 each), 5 tabs; 4 tech labels, 4 type
        // buttons, 2 lists, 4 arrows, the check box; 15 + 30 grid labels, 120 buttons, 2 titles, 6 labels, 2
        // sliders, 5 boxes
        let player_controls = 1 + 1 + 18 + 16 * 24 + 5;
        let count = 25 + player_controls + 4 + 4 + 2 + 4 + 1 + 45 + 120 + 2 + 6 + 2 + 5;
        assert_eq!(index, 270 + count as u32);
        let headings = p.model.lock().player_headings;
        let slots: Vec<_> = (270..index)
            .filter(|&slot| {
                if let Some(id) = headings.player_row_id(slot) {
                    return civs::Civilization::row(id).is_none()
                        && engine::EngineChoice::row(id).is_none()
                        && epochs::EpochField::by_id(id).is_none()
                        && PlayerCheck::by_id(id).is_none()
                        && PlayerResource::by_id(id).is_none()
                        && PlayerIdentity::title_row(id).is_none()
                        && PlayerIdentity::name_row(id).is_none()
                        && PlayerIdentity::color_row(id).is_none()
                        && citizens_row(id).is_none()
                        && citizens_row(id - 1).is_none();
                }
                false
            })
            .collect();
        assert!(slots.is_empty(), "unmapped player slots {slots:?}");
        // the rows' ids from 400: row 0 takes 18, the others 24 (the title keeps 0x13d but takes an id)
        assert_eq!(PlayerResource::by_id(400).unwrap().row, 0);
        assert_eq!(PlayerResource::by_id(419).unwrap().row, 1);
        assert_eq!(PlayerIdentity::title_row(418), Some(1));
        assert_eq!(PlayerIdentity::name_row(427), Some(1));
        assert_eq!(PlayerResource::by_id(443).unwrap().row, 2);
        assert_eq!(citizens_row(418 + 16 * 24 - 2), Some(16));
        assert_eq!(citizens_row(418 + 16 * 24 - 1), None);
        // the game page's ids from 1200: 15 columns, 15 rows with names, then the grid
        let grid = p.model.lock().diplomacy.clone();
        let first = grid.first_slot.unwrap();
        assert_eq!(grid.label_at(first - 45), Some(1200));
        assert_eq!(grid.label_at(first - 1), Some(1244));
        assert_eq!(grid.label_at(first), None);
        assert_eq!(grid.control_at(first), Some(1245));
        assert_eq!(grid.control_at(first + 15), Some(1260));
        assert_eq!(grid.control_at(first + 119), Some(1364));
        assert_eq!(grid.control_at(first + 120), None);
        // Build/Repair's header is the one in gU531930
        let headings = p.model.lock().player_headings;
        assert_eq!(headings.by_id(0x17a).unwrap().font_height, 20);
        assert_eq!(headings.at(first + 121).unwrap().id, 0x17b);
        assert_eq!(headings.at(270 + 19).unwrap().font_height, 11);
        assert_eq!(headings.by_id(0x145).unwrap(), headings.at(270 + 25 + player_controls as u32).unwrap());
        assert!(headings.at(270 + 25).is_none());
        for (i, page) in PlayerPage::ALL.into_iter().enumerate() {
            assert_eq!(headings.tab_at(270 + 25 + player_controls as u32 - 5 + i as u32), Some(page));
            assert_eq!(PlayerPage::from_id(page.id()), Some(page));
        }
        assert_eq!(PlayerPage::Options.string(), 20546);
        assert_eq!(p.model.lock().player_epochs[0].end, 14);
    }

    #[test]
    fn max_players_uses_world_limit_updates_rows_and_posts_the_count_including_gaia() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        assert!(tab.model.lock().player_headings.is_max_players(295));
        assert_eq!(tab.model.lock().player_counts.selection(), None);
        tab.refresh(&mut h, sim_world);
        assert_eq!(tab.model.lock().player_counts.labels("Players"), ["2 Players", "3 Players", "4 Players"]);
        assert_eq!(tab.player_count(), 3);
        h.log.clear();
        tab.choose_count(&mut h, 4, sim_world);
        tab.choose_count(&mut h, 5, sim_world);
        assert_eq!(tab.model.lock().player_counts.selection(), Some(2));
        assert_eq!(tab.player_count(), 4);
        let posts: Vec<_> =
            h.log.iter().filter_map(|e| if let Event::PostCount(n) = e { Some(*n) } else { None }).collect();
        assert_eq!(posts, [5]);
        tab.choose_count(&mut h, 2, sim_world);
        assert_eq!(tab.model.lock().player_counts.selection(), Some(0));
    }

    #[test]
    fn switching_owner_updates_tech_lists_and_changing_player_count_resets_to_human() {
        let sim_world = &mut ee_sim::World::new();
        let (mut host, tab, _) = made(sim_world);
        tab.refresh(&mut host, sim_world);
        let selector = tab.model.lock().player_selector;
        assert_eq!(
            selector.labels(|id| if id == EE_SCREENS_SEPL_IDS_SE_HUMAN { "Human".into() } else { "Player".into() }),
            ["Human", "Player 2", "Player 3"]
        );
        assert_eq!(selector.selected, None);
        assert!(tab.model.lock().player_selector.select(0));
        assert_eq!(tab.model.lock().player_selector.selected, None);
        assert!(tab.model.lock().player_selector.select(2));
        assert!(!tab.model.lock().player_selector.select(3));
        tab.fill_tech_lists(&mut host, sim_world);
        assert_eq!(host.log.last(), Some(&Event::FillTechs(TechFilter::Units, player(3))));
        tab.choose_count(&mut host, 2, sim_world);
        assert_eq!(tab.model.lock().player_selector.selected, None);
        tab.fill_tech_lists(&mut host, sim_world);
        assert_eq!(host.log.last(), Some(&Event::FillTechs(TechFilter::Units, player(1))));
    }

    #[test]
    fn transfer_arrows_use_inclusive_ranges_and_skip_empty_lists() {
        let sim_world = &mut ee_sim::World::new();
        let (_, tab, _) = made(sim_world);
        let headers = tab.model.lock().player_headings;
        let first = headers.tech.unwrap() + 9;
        assert!(headers.is_display_epochs(first + 5));
        assert!(!headers.is_display_epochs(first + 4));
        for (i, arrow) in TechArrow::ALL.into_iter().enumerate() {
            assert_eq!(headers.tech_arrow_at(first + i as u32), Some(arrow));
            assert_eq!(TechArrow::from_id(0x156 + i as u32), Some(arrow));
            assert_eq!(arrow.moves_from_enabled(), i % 2 == 0);
            assert_eq!(arrow.range(0, 0), None);
            if i < 2 {
                assert_eq!(arrow.range(8, 7), Some([7, 7]));
                assert_eq!(arrow.range(8, -1), None);
                assert_eq!(arrow.range(8, 8), None);
            } else {
                assert_eq!(arrow.range(5, -1), Some([0, 4]));
            }
        }
        assert_eq!(headers.tech_arrow_at(first + 4), None);
    }

    #[test]
    fn technology_filters_fill_both_lists_for_the_active_player() {
        let sim_world = &mut ee_sim::World::new();
        let (mut host, tab, _) = made(sim_world);
        let first = tab.model.lock().player_headings.tech.unwrap() + PlayerHeadings::TECH;
        for (index, filter) in TechFilter::ALL.into_iter().enumerate() {
            assert_eq!(TechFilter::from_id(0x14a + index as u32), Some(filter));
            assert_eq!(tab.model.lock().player_headings.tech_filter_at(first + index as u32), Some(filter));
            tab.model.lock().tech_filter = filter;
            host.log.clear();
            tab.fill_tech_lists(&mut host, sim_world);
            assert_eq!(host.log, [Event::FillTechs(filter, player(1))]);
        }
        assert_eq!(TechFilter::from_id(0x14e), None);
    }

    #[test]
    fn select_page_switches_models_without_host_group_calls() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        h.log.clear();
        p.select_page(&mut h, PlayerPage::Resources, sim_world);
        assert!(h.log.is_empty(), "already on page 1");
        p.select_page(&mut h, PlayerPage::Tech, sim_world);
        assert!(h.log.is_empty());
        assert!(p.model.lock().player_selector.visible);
        p.select_page(&mut h, PlayerPage::Options, sim_world);
        assert!(h.log.is_empty());
        assert!(!p.model.lock().player_selector.visible);
        p.select_page(&mut h, PlayerPage::Players, sim_world);
        let headings = p.model.lock().player_headings;
        assert!(headings.by_id(0x13e).unwrap().shown);
        assert!(!headings.by_id(0x12e).unwrap().shown);
        assert!(headings.by_id(0x143).unwrap().shown);
        p.select_page(&mut h, PlayerPage::Ai, sim_world);
        let headings = p.model.lock().player_headings;
        assert!(!headings.by_id(0x13e).unwrap().shown);
        assert!(headings.by_id(0x175).unwrap().shown);
        p.enter(&mut h, sim_world);
        assert_eq!(p.model.lock().player_page, PlayerPage::Resources);
        assert!(p.model.lock().player_headings.by_id(0x12e).unwrap().shown);
        assert!(!p.model.lock().player_selector.visible);
    }

    #[test]
    fn rows_show_their_page_controls_by_player_kind() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let r = p.rows[2];
        r.show(&mut h, EE_SCREENS_SEPL_PAGE2, &p.model, sim_world);
        assert!(p.model.lock().player_checks[2].show_los);
        assert!(!p.model.lock().player_checks[2].show_cpu, "a human player has no CPU-only box");
        r.show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model, sim_world);
        assert!(!p.model.lock().player_checks[2].show_ai);
        h.computer = true;
        r.show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model, sim_world);
        assert!(p.model.lock().player_checks[2].show_ai);
        assert_eq!(p.model.lock().player_checks[2].citizens.rect, [570, 156, 685, 175]);
        // a row past the players: the AI settings shown (no player to ask)
        h.computer = false;
        p.rows[9].show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &p.model, sim_world);
        assert!(p.model.lock().player_checks[9].show_ai);
    }

    #[test]
    fn engine_selection_round_trips_without_resetting_unknown_or_hidden_choices() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let row = tab.rows[2];
        h.computer = true;
        h.engines[2] = 1;
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE2, &tab.model, sim_world);
        assert!(tab.model.lock().player_engines[2].shown);
        tab.model.lock().player_engines[2].select(3);
        tab.copy_first_to_all(&mut h, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE1, &tab.model, sim_world);
        assert!(!tab.model.lock().player_engines[2].shown);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], 3);
        assert!(h.log.contains(&Event::ApplyEngine(player(2), 3)));
        row.load(&mut h, &tab.model, sim_world);
        assert_eq!(tab.model.lock().player_engines[2].to_save(), Some(3));

        h.log.clear();
        h.engines[2] = 99;
        row.load(&mut h, &tab.model, sim_world);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], 99);
        assert!(!h.log.iter().any(|e| matches!(e, Event::ApplyEngine(..))));
        tab.model.lock().player_engines[2].select(0);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], 0);

        h.log.clear();
        h.computer = false;
        h.engines[2] = 4;
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE2, &tab.model, sim_world);
        assert!(!tab.model.lock().player_engines[2].shown);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], 4);
        assert!(!h.log.iter().any(|e| matches!(e, Event::ApplyEngine(..))));
    }

    #[test]
    fn player_colors_wrap_both_ways_and_apply_the_selected_palette_index() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let row = tab.rows[2];
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE2, &tab.model, sim_world);
        {
            let identity = &mut tab.model.lock().player_identities[2];
            identity.set_color(15);
            identity.cycle_color(false);
            assert_eq!(identity.color, 0);
            identity.cycle_color(true);
            assert_eq!(identity.color, 15);
            identity.cycle_color(true);
        }
        tab.copy_first_to_all(&mut h, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_AI_SETTINGS, &tab.model, sim_world);
        tab.apply_row(&mut h, player(2), sim_world);
        assert!(h.log.contains(&Event::Color(player(2), 14)));
        assert!(h.log.contains(&Event::OptionColor(player(2), 14)));
        assert_eq!(PlayerIdentity::color_row(428), Some(1));
        assert_eq!(PlayerIdentity::color_row(788), Some(16));
        assert_eq!(PlayerIdentity::color_row(812), None);
    }

    #[test]
    fn player_names_survive_page_changes_and_set_all_without_replacing_row_titles() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let row = tab.rows[2];
        h.names.insert(player(2), vec![b'A', 0x81]);
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, EE_SCREENS_SEPL_PAGE2, &tab.model, sim_world);
        {
            let state = tab.model.lock();
            let identity = &state.player_identities[2];
            assert!(identity.title_shown && identity.name_shown);
            assert_eq!(&*identity.name, &[b'A', 0x81]);
        }
        tab.model.lock().player_identities[2].edit("é".repeat(51).as_bytes());
        row.show(&mut h, EE_SCREENS_SEPL_PAGE1, &tab.model, sim_world);
        tab.copy_first_to_all(&mut h, sim_world);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.names[&player(2)], "é".repeat(50).as_bytes());
        let state = tab.model.lock();
        assert!(state.player_identities[2].title_shown && !state.player_identities[2].name_shown);
        assert_eq!(PlayerIdentity::title(2, |_| "Player".into()), "Player 2");
        assert_eq!(PlayerIdentity::name_row(427 + 16 * 24), None);
    }

    #[test]
    fn all_players_copies_ai_only_to_visible_computer_rows() {
        let sim_world = &mut ee_sim::World::new();
        let (mut host, tab, _) = made(sim_world);
        let all = PlayerCheck::by_id(409).unwrap();
        let second = PlayerCheck::by_id(418 + 24 + 15).unwrap();
        let mut state = tab.model.lock();
        *all.value(&mut state.player_checks) = true;
        state.player_slider(416).unwrap().set(78);
        assert!(state.player_slider(417).is_none());
        assert_eq!(state.player_slider(464).unwrap().rect, [570, 156, 685, 175]);
        drop(state);
        host.computer = true;
        tab.rows[2].show(&mut host, EE_SCREENS_SEPL_AI_SETTINGS, &tab.model, sim_world);
        tab.copy_first_to_all(&mut host, sim_world);
        let state = tab.model.lock();
        assert_eq!(second.state(&state.player_checks), (true, true));
        assert!(!state.player_checks[1].ai[1]);
        assert_eq!(state.player_checks[1].citizens.value, 0);
        assert_eq!(state.player_checks[2].citizens.value, 78);
        assert_eq!(state.player_checks[2].citizens.thumb(), [645, 156, 664, 175]);
        assert_eq!(second.origin(), (232, 156));
        assert_eq!(PlayerCheck::by_id(418 + 24 + 13), None);
        assert_eq!(PlayerCheck::by_id(418 + 16 * 24 + 14), None);
    }

    #[test]
    fn set_all_players_copies_visible_resources_to_current_players_only() {
        let sim_world = &mut ee_sim::World::new();
        let (mut host, tab, _) = made(sim_world);
        let headings = tab.model.lock().player_headings;
        assert!(headings.is_set_all(270 + 26));
        assert!(!headings.is_set_all(270 + 25));
        let all = PlayerResource::by_id(400).unwrap();
        all.edit(&mut tab.model.lock().player_resources, "0034");
        for i in [1, 3, 4, 5] {
            tab.rows[i].show(&mut host, EE_SCREENS_SEPL_PAGE1, &tab.model, sim_world);
        }
        tab.copy_first_to_all(&mut host, sim_world);
        let state = tab.model.lock();
        let read = |id| PlayerResource::by_id(id).unwrap().read(&state.player_resources);
        assert_eq!(read(419), (true, "0034"));
        assert_eq!(read(443), (false, "1000"));
        assert_eq!(read(467), (true, "0034"));
        assert_eq!(read(491), (true, "0034"));
        assert_eq!(read(515), (true, "1000"));
        assert_eq!(&*PlayerResource::text("76d5c4a99"), "7654");
        assert_eq!(&*PlayerResource::text("12345678"), "123456");
        assert_eq!(PlayerResource::by_id(405), None);
        assert_eq!(PlayerResource::by_id(418), None);
        assert_eq!(PlayerResource::by_id(419 + 16 * 24), None);
    }

    #[test]
    fn copy_from_fills_only_shown_controls_and_shifts_the_end_epoch() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let (src, dst) = (p.rows[0], p.rows[3]);
        p.model.lock().player_epochs[0].load(4, 10);
        p.model.lock().player_epochs[3].load(1, 8);
        p.model.lock().player_epochs[3].shown = true;
        p.model.lock().player_checks[0].ai[1] = true;
        p.model.lock().player_checks[0].citizens.set(40);
        p.model.lock().player_resources[0].caps = ["0", "", "27", "045", "900000"].map(Into::into);
        p.model.lock().player_resources[3].shown = true;
        p.model.lock().player_checks[3].show_ai = false;
        h.log.clear();
        dst.copy_from(&src, &p.model);
        // End index 6 in the source list starts at epoch 4. The destination's rebuilt list also starts at 4.
        let range = p.model.lock().player_epochs[3];
        assert_eq!((range.start, range.end, range.end_index()), (4, 10, 6));
        assert!(!p.model.lock().player_checks[3].ai[1], "hidden: not copied");
        assert_eq!(p.model.lock().player_checks[3].citizens.value, 0);
        let state = p.model.lock();
        assert_eq!(state.player_resources[3].caps, state.player_resources[0].caps);
    }

    #[test]
    fn store_posts_the_changed_players_then_clears_them() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        p.mark_changed(player(2), false);
        p.mark_changed(player(5), true);
        p.mark_changed(player(5), false);
        // Every player starts in the same epoch as its unchanged row.
        h.current_epoch = 0;
        h.log.clear();
        p.store(&mut h, sim_world);
        assert_eq!(
            h.jobs(),
            [
                (PlayerJob::LoadEpochs, player(2)),
                (PlayerJob::LoadEpochs, player(5)),
                (PlayerJob::ReloadTechTree { full: false }, player(2)),
                (PlayerJob::ReloadTechTree { full: true }, player(5)),
                (PlayerJob::UnloadEpochs, player(2)),
                (PlayerJob::UnloadEpochs, player(5)),
            ]
        );
        assert_eq!(p.model.lock().player_updates, PlayerUpdates::default());
    }

    #[test]
    fn player_changes_posted_during_store_are_saved_for_the_next_batch() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let players = std::sync::Arc::new(p);
        players.mark_changed(player(2), false);
        h.on_post = Some(players.clone());
        players.store(&mut h, sim_world);
        assert_eq!(players.model.lock().player_updates.reloads[2], Some(true));
        h.log.clear();
        players.store(&mut h, sim_world);
        assert_eq!(
            h.jobs(),
            [
                (PlayerJob::LoadEpochs, player(2)),
                (PlayerJob::ReloadTechTree { full: true }, player(2)),
                (PlayerJob::UnloadEpochs, player(2)),
            ]
        );
        assert_eq!(players.model.lock().player_updates, PlayerUpdates::default());
    }

    #[test]
    fn a_moved_start_epoch_marks_the_player_for_a_reload() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        p.model.lock().player_epochs[1].load(2, 5);
        p.model.lock().player_epochs[2].load(0, 0);
        h.current_epoch = 0;
        h.log.clear();
        p.save_row(&mut h, player(1), sim_world);
        p.save_row(&mut h, player(2), sim_world);
        assert_eq!(p.model.lock().player_updates.reloads[1], Some(true));
        assert_eq!(p.model.lock().player_updates.reloads[2], None);
        assert_eq!(h.log, [Event::Epochs(player(1), 2, 5), Event::Epochs(player(2), 0, 0)]);
    }

    #[test]
    fn the_grid_shows_the_pairs_of_the_players_and_the_limit_per_player() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        h.log.clear();
        p.load_options(&mut h, sim_world);
        let grid = p.model.lock().diplomacy.clone();
        assert_eq!(grid.label(1201, 3), Some(("3".into(), true, [324, 100, 346, 122])));
        assert_eq!(grid.label(1218, 3), Some(("Player 2".into(), true, [7, 150, 131, 172])));
        assert!(!grid.label(1202, 3).unwrap().1);
        assert!(!grid.label(1219, 3).unwrap().1);
        assert_eq!(grid.stance(1245), Some(PairStance { allies: false, drawn: true }));
        assert_eq!(grid.stance(1246), Some(PairStance { allies: true, drawn: true }));
        // (1, 2), (1, 3), (2, 3) shown; (1, 4), (2, 4), (3, 4) hidden
        for (k, shown) in [(0, true), (1, true), (2, false), (15, true), (16, false), (29, false)] {
            let (row, col) = DiplomacyGrid::position(DIPLOMACY_FIRST + k).unwrap();
            let hit = DiplomacyGrid::hit(274 + (col as i32 - 1) * 25, 125 + (row as i32 - 1) * 25, 3);
            assert_eq!(hit.is_some(), shown, "button {k}");
        }
        let mut model = p.model.lock();
        model.game_options.population.set(1000);
        assert_eq!(model.game_options.per_player(3), 333);
    }

    #[test]
    fn diplomacy_pairs_toggle_save_both_ways_and_skip_gaps() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let mut grid = tab.model.lock().diplomacy.clone();
        assert!(!grid.stance(1245).unwrap().drawn);
        assert_eq!(grid.toggle(1245).unwrap().help(), 8600);
        assert_eq!(grid.toggle(1245).unwrap().help(), 8601);
        assert!(grid.stance(1245).unwrap().drawn);
        assert!(grid.toggle(1365).is_none());
        assert_eq!(DiplomacyGrid::hit(322, 125, 16), None);
        assert_eq!(DiplomacyGrid::hit(299, 148, 16), None);
        assert_eq!(DiplomacyGrid::hit(299, 150, 16), None);
        for id in 1245..=1364 {
            let (row, col) = DiplomacyGrid::position(id).unwrap();
            assert_eq!(DiplomacyGrid::hit(274 + (col as i32 - 1) * 25, 125 + (row as i32 - 1) * 25, 16), Some(id));
        }
        grid.toggle(1260);
        tab.model.lock().diplomacy = grid;
        tab.save_options(&mut h, sim_world);
        let pairs: Vec<_> = h
            .log
            .iter()
            .filter_map(|e| if let Event::Enemy(a, b, on) = e { Some((a.raw(), b.raw(), *on)) } else { None })
            .collect();
        assert_eq!(pairs.len(), 12);
        assert!(pairs.contains(&(2, 3, false)) && pairs.contains(&(3, 2, false)));
        assert!(pairs.contains(&(1, 2, true)) && pairs.contains(&(2, 1, true)));
    }

    #[test]
    fn game_options_save_the_world_and_mirrored_game_settings() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, index) = made(sim_world);
        {
            let options = &mut tab.model.lock().game_options;
            assert_eq!(options.control_at(index - 13), Some(0x15f));
            assert_eq!(options.control_at(index - 1), Some(0x17c));
            assert_eq!(options.control_at(index), None);
            options.population.set(301);
            assert_eq!(options.per_player(2), 150);
            assert_eq!(options.per_player(0), 0);
            options.wonders.set(9);
            options.checks = [true, false, true, false, true];
        }
        h.log.clear();
        tab.save_options(&mut h, sim_world);
        let writes = h.log.iter().position(|e| matches!(e, Event::Population(_))).unwrap();
        assert_eq!(
            h.log[writes..],
            [
                Event::Population(301),
                Event::OptionUnitLimit(301),
                Event::Wonders(6),
                Event::OptionWonders(6),
                Event::Rule(Rule::Victory, true),
                Event::OptionRule(Rule::Victory, true),
                Event::Rule(Rule::TeamsLocked, false),
                Event::OptionRule(Rule::TeamsLocked, false),
                Event::Rule(Rule::Cheats, true),
                Event::OptionRule(Rule::Cheats, true),
                Event::Rule(Rule::UnitImprovements, false),
                Event::Rule(Rule::Carbon, true),
            ]
        );
    }

    #[test]
    fn all_players_copies_civilization_only_to_visible_rows() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let catalog = civs::Catalog {
            entries: vec![("None".into(), vec![]), ("Greece".into(), b"greek".to_vec())].into(),
            unknown: "Unknown".into(),
        };
        {
            let mut state = p.model.lock();
            for row in &mut state.player_civs {
                row.load(catalog.clone(), b"");
            }
            state.player_civs[0].select(1);
        }
        p.rows[1].show(&mut h, EE_SCREENS_SEPL_PAGE2, &p.model, sim_world);
        p.copy_first_to_all(&mut h, sim_world);
        let state = p.model.lock();
        assert_eq!(state.player_civs[1].to_save(), Some(b"greek".as_slice()));
        assert_eq!(state.player_civs[2].to_save(), Some(b"".as_slice()));
    }
}
