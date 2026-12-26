//! Scenario editor player rows, resources, AI, technology lists and game options.
//! The form model owns every player control. The host reads and updates the world.
//! Host calls can reenter the tab, so drop model locks before invoking them.

mod checks;
pub mod civs;
mod diplomacy;
pub(crate) mod engine;
pub(crate) mod epochs;
mod headings;
mod host;
pub mod options;
mod pages;
mod player_list;
mod rows;
pub mod tech;
use ee_base::string_ids;
use options::GameOptions;
pub(crate) use player_list::PlayerList;

pub(crate) use checks::{citizens_row, PlayerIdentity, RowChecks, RowResources};
pub use checks::{PlayerCheck, PlayerFlag, PlayerResource, Row, SliderField};
pub(crate) use diplomacy::PairStance;
use diplomacy::{players, PAIRS};
pub use diplomacy::{DiplomacyGrid, PlayerPair};
use headings::pair_index;
pub(crate) use headings::PlayerHeadings;
pub(crate) use host::GAIA;
pub use host::{PlayersHost, CAPPED_RESOURCES};

/// The computer player's flags, in the order of the AI page: active, cheating, attack, defend,
/// build, explore, ignore others, gather.
pub const EE_SCREENS_SEPL_AI_COUNT: usize = 8;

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
        let prefix = string(string_ids::IDS_SE_PLAYER);
        (1..=self.count)
            .map(|n| if n == 1 { string(string_ids::IDS_SE_HUMAN) } else { format!("{prefix} {n}") })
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
        string_ids::IDS_SE_UNIT_GROUP_FIRST + self as u32
    }
}

/// The player pages in visual order, including the technology sub-screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlayerPage {
    #[default]
    Resources,
    Players,
    Ai,
    Tech,
    Options,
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

/// The game rules' bounds and default of the unit limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitLimits {
    pub min: i32,
    pub max: i32,
    pub default: i32,
}

// ---- the object

use crate::editor::editor_form::SharedEditorModel;
use ee_sim::ids::PlayerId;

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
            let mut state = model.edit();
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

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ai::seat::ComputerEngine;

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
        ApplyEngine(PlayerId, ComputerEngine),
        Population(i32),
        Wonders(i32),
        Rule(Rule, bool),
        OptionUnitLimit(i32),
        OptionWonders(i32),
        OptionRule(Rule, bool),
        ReloadTech(PlayerId, bool),
        RedrawMinimap,
        RecolorMinimap,
    }

    #[derive(Default)]
    struct Rec {
        log: Vec<Event>,
        players: u32,
        computer: bool,
        current_epoch: u32,
        engines: [ComputerEngine; 17],
        on_post: Option<std::rc::Rc<Players>>,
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
        fn option_engine(&mut self, player: PlayerId, _: &ee_sim::World) -> ComputerEngine {
            self.engines[player.index()]
        }
        fn set_option_engine(&mut self, player: PlayerId, engine: ComputerEngine, _: &mut ee_sim::World) {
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
        fn apply_engine(&mut self, player: PlayerId, engine: ComputerEngine, _: &mut ee_sim::World) {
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
        fn reload_tech_tree(&mut self, player: PlayerId, full: bool, _: &mut ee_sim::World) {
            if let Some(tab) = self.on_post.take() {
                tab.mark_changed(PlayerId::new(2).unwrap(), true);
            }
            self.log.push(Event::ReloadTech(player, full));
        }
        fn redraw_minimap(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::RedrawMinimap);
        }
        fn recolor_minimap(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::RecolorMinimap);
        }
    }

    impl Rec {
        fn reloads(&self) -> Vec<(PlayerId, bool)> {
            self.log
                .iter()
                .filter_map(|e| if let Event::ReloadTech(player, full) = e { Some((*player, *full)) } else { None })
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
        let headings = p.model.edit().player_headings;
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
        let grid = p.model.edit().diplomacy.clone();
        let first = grid.first_slot.unwrap();
        assert_eq!(grid.label_at(first - 45), Some(1200));
        assert_eq!(grid.label_at(first - 1), Some(1244));
        assert_eq!(grid.label_at(first), None);
        assert_eq!(grid.pair_at(first), PlayerPair::by_id(1245));
        assert_eq!(grid.pair_at(first + 15), PlayerPair::by_id(1260));
        assert_eq!(grid.pair_at(first + 119), PlayerPair::by_id(1364));
        assert_eq!(grid.pair_at(first + 120), None);
        // Build/Repair's header is the one in gU531930
        let headings = p.model.edit().player_headings;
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
        assert_eq!(p.model.edit().player_epochs[0].end, 14);
    }

    #[test]
    fn max_players_uses_world_limit_updates_rows_and_posts_the_count_including_gaia() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        assert!(tab.model.edit().player_headings.is_max_players(295));
        assert_eq!(tab.model.edit().player_counts.selection(), None);
        tab.refresh(&mut h, sim_world);
        assert_eq!(tab.model.edit().player_counts.labels("Players"), ["2 Players", "3 Players", "4 Players"]);
        assert_eq!(tab.player_count(), 3);
        h.log.clear();
        tab.choose_count(&mut h, 4, sim_world);
        tab.choose_count(&mut h, 5, sim_world);
        assert_eq!(tab.model.edit().player_counts.selection(), Some(2));
        assert_eq!(tab.player_count(), 4);
        let posts: Vec<_> =
            h.log.iter().filter_map(|e| if let Event::PostCount(n) = e { Some(*n) } else { None }).collect();
        assert_eq!(posts, [5]);
        tab.choose_count(&mut h, 2, sim_world);
        assert_eq!(tab.model.edit().player_counts.selection(), Some(0));
    }

    #[test]
    fn switching_owner_updates_tech_lists_and_changing_player_count_resets_to_human() {
        let sim_world = &mut ee_sim::World::new();
        let (mut host, tab, _) = made(sim_world);
        tab.refresh(&mut host, sim_world);
        let selector = tab.model.edit().player_selector;
        assert_eq!(
            selector.labels(|id| if id == string_ids::IDS_SE_HUMAN { "Human".into() } else { "Player".into() }),
            ["Human", "Player 2", "Player 3"]
        );
        assert_eq!(selector.selected, None);
        assert!(tab.model.edit().player_selector.select(0));
        assert_eq!(tab.model.edit().player_selector.selected, None);
        assert!(tab.model.edit().player_selector.select(2));
        assert!(!tab.model.edit().player_selector.select(3));
        tab.fill_tech_lists(&mut host, sim_world);
        assert_eq!(host.log.last(), Some(&Event::FillTechs(TechFilter::Units, player(3))));
        tab.choose_count(&mut host, 2, sim_world);
        assert_eq!(tab.model.edit().player_selector.selected, None);
        tab.fill_tech_lists(&mut host, sim_world);
        assert_eq!(host.log.last(), Some(&Event::FillTechs(TechFilter::Units, player(1))));
    }

    #[test]
    fn transfer_arrows_use_inclusive_ranges_and_skip_empty_lists() {
        let sim_world = &mut ee_sim::World::new();
        let (_, tab, _) = made(sim_world);
        let headers = tab.model.edit().player_headings;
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
        let first = tab.model.edit().player_headings.tech.unwrap() + PlayerHeadings::TECH;
        for (index, filter) in TechFilter::ALL.into_iter().enumerate() {
            assert_eq!(TechFilter::from_id(0x14a + index as u32), Some(filter));
            assert_eq!(tab.model.edit().player_headings.tech_filter_at(first + index as u32), Some(filter));
            tab.model.edit().tech_filter = filter;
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
        assert!(p.model.edit().player_selector.visible);
        p.select_page(&mut h, PlayerPage::Options, sim_world);
        assert!(h.log.is_empty());
        assert!(!p.model.edit().player_selector.visible);
        p.select_page(&mut h, PlayerPage::Players, sim_world);
        let headings = p.model.edit().player_headings;
        assert!(headings.by_id(0x13e).unwrap().shown);
        assert!(!headings.by_id(0x12e).unwrap().shown);
        assert!(headings.by_id(0x143).unwrap().shown);
        p.select_page(&mut h, PlayerPage::Ai, sim_world);
        let headings = p.model.edit().player_headings;
        assert!(!headings.by_id(0x13e).unwrap().shown);
        assert!(headings.by_id(0x175).unwrap().shown);
        p.enter(&mut h, sim_world);
        assert_eq!(p.model.edit().player_page, PlayerPage::Resources);
        assert!(p.model.edit().player_headings.by_id(0x12e).unwrap().shown);
        assert!(!p.model.edit().player_selector.visible);
    }

    #[test]
    fn rows_show_their_page_controls_by_player_kind() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let r = p.rows[2];
        r.show(&mut h, PlayerPage::Players, &p.model, sim_world);
        assert!(p.model.edit().player_checks[2].show_los);
        assert!(!p.model.edit().player_checks[2].show_cpu, "a human player has no CPU-only box");
        r.show(&mut h, PlayerPage::Ai, &p.model, sim_world);
        assert!(!p.model.edit().player_checks[2].show_ai);
        h.computer = true;
        r.show(&mut h, PlayerPage::Ai, &p.model, sim_world);
        assert!(p.model.edit().player_checks[2].show_ai);
        assert_eq!(p.model.edit().player_checks[2].citizens.rect, [570, 156, 685, 175]);
        // a row past the players: the AI settings shown (no player to ask)
        h.computer = false;
        p.rows[9].show(&mut h, PlayerPage::Ai, &p.model, sim_world);
        assert!(p.model.edit().player_checks[9].show_ai);
    }

    #[test]
    fn engine_selection_round_trips_without_resetting_unknown_or_hidden_choices() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let row = tab.rows[2];
        h.computer = true;
        h.engines[2] = ComputerEngine::Random;
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, PlayerPage::Players, &tab.model, sim_world);
        assert!(tab.model.edit().player_engines[2].shown);
        tab.model.edit().player_engines[2].select(ComputerEngine::Listed(1));
        tab.copy_first_to_all(&mut h, sim_world);
        row.show(&mut h, PlayerPage::Resources, &tab.model, sim_world);
        assert!(!tab.model.edit().player_engines[2].shown);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], ComputerEngine::Listed(1));
        assert!(h.log.contains(&Event::ApplyEngine(player(2), ComputerEngine::Listed(1))));
        row.load(&mut h, &tab.model, sim_world);
        assert_eq!(tab.model.edit().player_engines[2].to_save(), Some(ComputerEngine::Listed(1)));

        h.log.clear();
        h.engines[2] = ComputerEngine::Listed(97);
        row.load(&mut h, &tab.model, sim_world);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], ComputerEngine::Listed(97));
        assert!(!h.log.iter().any(|e| matches!(e, Event::ApplyEngine(..))));
        tab.model.edit().player_engines[2].select(ComputerEngine::Classic);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], ComputerEngine::Classic);

        h.log.clear();
        h.computer = false;
        h.engines[2] = ComputerEngine::Listed(2);
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, PlayerPage::Players, &tab.model, sim_world);
        assert!(!tab.model.edit().player_engines[2].shown);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.engines[2], ComputerEngine::Listed(2));
        assert!(!h.log.iter().any(|e| matches!(e, Event::ApplyEngine(..))));
    }

    #[test]
    fn player_colors_wrap_both_ways_and_apply_the_selected_palette_index() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let row = tab.rows[2];
        row.load(&mut h, &tab.model, sim_world);
        row.show(&mut h, PlayerPage::Players, &tab.model, sim_world);
        {
            let identity = &mut tab.model.edit().player_identities[2];
            identity.set_color(15);
            identity.cycle_color(false);
            assert_eq!(identity.color, 0);
            identity.cycle_color(true);
            assert_eq!(identity.color, 15);
            identity.cycle_color(true);
        }
        tab.copy_first_to_all(&mut h, sim_world);
        row.show(&mut h, PlayerPage::Ai, &tab.model, sim_world);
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
        row.show(&mut h, PlayerPage::Players, &tab.model, sim_world);
        {
            let state = tab.model.edit();
            let identity = &state.player_identities[2];
            assert!(identity.title_shown && identity.name_shown);
            assert_eq!(&*identity.name, &[b'A', 0x81]);
        }
        tab.model.edit().player_identities[2].edit("é".repeat(51).as_bytes());
        row.show(&mut h, PlayerPage::Resources, &tab.model, sim_world);
        tab.copy_first_to_all(&mut h, sim_world);
        tab.apply_row(&mut h, player(2), sim_world);
        assert_eq!(h.names[&player(2)], "é".repeat(50).as_bytes());
        let state = tab.model.edit();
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
        let mut state = tab.model.edit();
        *all.value(&mut state.player_checks) = true;
        state.player_slider(SliderField::by_id(416).unwrap()).set(78);
        assert_eq!(SliderField::by_id(417), None);
        assert_eq!(state.player_slider(SliderField::by_id(464).unwrap()).rect, [570, 156, 685, 175]);
        drop(state);
        host.computer = true;
        tab.rows[2].show(&mut host, PlayerPage::Ai, &tab.model, sim_world);
        tab.copy_first_to_all(&mut host, sim_world);
        let state = tab.model.edit();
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
        let headings = tab.model.edit().player_headings;
        assert!(headings.is_set_all(270 + 26));
        assert!(!headings.is_set_all(270 + 25));
        let all = PlayerResource::by_id(400).unwrap();
        all.edit(&mut tab.model.edit().player_resources, "0034");
        for i in [1, 3, 4, 5] {
            tab.rows[i].show(&mut host, PlayerPage::Resources, &tab.model, sim_world);
        }
        tab.copy_first_to_all(&mut host, sim_world);
        let state = tab.model.edit();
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
        p.model.edit().player_epochs[0].load(4, 10);
        p.model.edit().player_epochs[3].load(1, 8);
        p.model.edit().player_epochs[3].shown = true;
        p.model.edit().player_checks[0].ai[1] = true;
        p.model.edit().player_checks[0].citizens.set(40);
        p.model.edit().player_resources[0].caps = ["0", "", "27", "045", "900000"].map(Into::into);
        p.model.edit().player_resources[3].shown = true;
        p.model.edit().player_checks[3].show_ai = false;
        h.log.clear();
        dst.copy_from(&src, &p.model);
        // End index 6 in the source list starts at epoch 4. The destination's rebuilt list also starts at 4.
        let range = p.model.edit().player_epochs[3];
        assert_eq!((range.start, range.end, range.end_index()), (4, 10, 6));
        assert!(!p.model.edit().player_checks[3].ai[1], "hidden: not copied");
        assert_eq!(p.model.edit().player_checks[3].citizens.value, 0);
        let state = p.model.edit();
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
        assert_eq!(h.reloads(), [(player(2), false), (player(5), true)]);
        assert_eq!(p.model.edit().player_updates, PlayerUpdates::default());
    }

    #[test]
    fn player_changes_posted_during_store_are_saved_for_the_next_batch() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        let players = std::rc::Rc::new(p);
        players.mark_changed(player(2), false);
        h.on_post = Some(players.clone());
        players.store(&mut h, sim_world);
        assert_eq!(players.model.edit().player_updates.reloads[2], Some(true));
        h.log.clear();
        players.store(&mut h, sim_world);
        assert_eq!(h.reloads(), [(player(2), true)]);
        assert_eq!(players.model.edit().player_updates, PlayerUpdates::default());
    }

    #[test]
    fn a_moved_start_epoch_marks_the_player_for_a_reload() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        p.model.edit().player_epochs[1].load(2, 5);
        p.model.edit().player_epochs[2].load(0, 0);
        h.current_epoch = 0;
        h.log.clear();
        p.save_row(&mut h, player(1), sim_world);
        p.save_row(&mut h, player(2), sim_world);
        assert_eq!(p.model.edit().player_updates.reloads[1], Some(true));
        assert_eq!(p.model.edit().player_updates.reloads[2], None);
        assert_eq!(h.log, [Event::Epochs(player(1), 2, 5), Event::Epochs(player(2), 0, 0)]);
    }

    #[test]
    fn the_grid_shows_the_pairs_of_the_players_and_the_limit_per_player() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, p, _) = made(sim_world);
        h.log.clear();
        p.load_options(&mut h, sim_world);
        let grid = p.model.edit().diplomacy.clone();
        assert_eq!(grid.label(1201, 3), Some(("3".into(), true, [324, 100, 346, 122])));
        assert_eq!(grid.label(1218, 3), Some(("Player 2".into(), true, [7, 150, 131, 172])));
        assert!(!grid.label(1202, 3).unwrap().1);
        assert!(!grid.label(1219, 3).unwrap().1);
        assert_eq!(grid.stance(PlayerPair { row: 1, col: 2 }), PairStance { allies: false, drawn: true });
        assert_eq!(grid.stance(PlayerPair { row: 1, col: 3 }), PairStance { allies: true, drawn: true });
        // (1, 2), (1, 3), (2, 3) shown; (1, 4), (2, 4), (3, 4) hidden
        for (k, shown) in [(0, true), (1, true), (2, false), (15, true), (16, false), (29, false)] {
            let [x, y] = PlayerPair::all().nth(k).unwrap().origin();
            let hit = DiplomacyGrid::hit([x as i32, y as i32], 3);
            assert_eq!(hit.is_some(), shown, "button {k}");
        }
        let mut model = p.model.edit();
        model.game_options.population.set(1000);
        assert_eq!(model.game_options.per_player(3), 333);
    }

    #[test]
    fn diplomacy_pairs_toggle_save_both_ways_and_skip_gaps() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, tab, _) = made(sim_world);
        let mut grid = tab.model.edit().diplomacy.clone();
        let first = PlayerPair { row: 1, col: 2 };
        assert_eq!((PlayerPair::by_id(1245), PlayerPair::by_id(1365)), (Some(first), None));
        assert!(!grid.stance(first).drawn);
        assert_eq!(grid.toggle(first).help(), 8600);
        assert_eq!(grid.toggle(first).help(), 8601);
        assert!(grid.stance(first).drawn);
        assert_eq!(DiplomacyGrid::hit([322, 125], 16), None);
        assert_eq!(DiplomacyGrid::hit([299, 148], 16), None);
        assert_eq!(DiplomacyGrid::hit([299, 150], 16), None);
        for outside in [[-1, 125], [299, -1], [i32::MAX, 125], [299, i32::MIN], [674, 125]] {
            assert_eq!(DiplomacyGrid::hit(outside, u32::MAX), None);
        }
        for id in 1245..=1364 {
            let pair = PlayerPair::by_id(id).unwrap();
            assert_eq!(pair.id(), id);
            let [x, y] = pair.origin();
            let (x, y) = (x as i32, y as i32);
            assert_eq!(DiplomacyGrid::hit([x, y], 16), Some(pair));
            assert_eq!(DiplomacyGrid::hit([x + 22, y + 22], 16), Some(pair));
            assert_eq!(DiplomacyGrid::hit([x + 23, y], 16), None);
            assert_eq!(DiplomacyGrid::hit([x, y + 23], 16), None);
            assert_eq!(DiplomacyGrid::hit([x, y], pair.col() - 1), None);
        }
        grid.toggle(PlayerPair { row: 2, col: 3 });
        tab.model.edit().diplomacy = grid;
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
            let options = &mut tab.model.edit().game_options;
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
            let mut state = p.model.edit();
            for row in &mut state.player_civs {
                row.load(catalog.clone(), b"");
            }
            state.player_civs[0].select(1);
        }
        p.rows[1].show(&mut h, PlayerPage::Players, &p.model, sim_world);
        p.copy_first_to_all(&mut h, sim_world);
        let state = p.model.edit();
        assert_eq!(state.player_civs[1].to_save(), Some(b"greek".as_slice()));
        assert_eq!(state.player_civs[2].to_save(), Some(b"".as_slice()));
    }
}
