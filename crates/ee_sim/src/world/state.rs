//! The simulation's owned world state (`ee_sim::World`; Phase 3 object model).
//!
//! `World` is owned by `ee_game` (`ee_game::sim_world`) and passed `&mut World` into the simulation tick and command
//! entry points (and `&World` to read-only observers such as render, HUD and editor).
//!
//! In WP0 (Foundation), `World` is a skeleton that holds no live family storage yet; each Wave 2/3 package populates
//! its dedicated section below:
//! - **WP-A (Unit classes & stats):** `Vec<UnitClass>` indexed by [`ClassId`](crate::ids::ClassId).
//! - **WP-B (Players & computer players):** `[Option<Player>; PlayerId::MAX_SLOTS]` indexed by
//!   [`PlayerId`](crate::ids::PlayerId).
//! - **WP-C (Map, tiles & areas):** map grid indexed by [`TilePos`](crate::ids::TilePos), `Arena<AreaId, Area>`.
//! - **WP-D (Goals & groups):** `Arena<GoalId, Goal>`, `Arena<GroupId, Group>`.
//! - **WP-E (Units & effects):** `Arena<UnitId, Unit>`, `BTreeMap<SavedUnitId, UnitId>`, `Arena<EffectId, Effect>`.

/// A game that is being made or loaded, until the World starts with it.
#[derive(Debug)]
pub struct StagedGame {
    pub fields: crate::records::EeGameStateFields,
    /// What it is made from. They outlast the game: the next one starts from them.
    pub options: crate::app::options::GameOptions,
    /// What a loaded game's save holds; a new game's has no entries.
    pub checksum: ee_base::error::checksum::ErrorChecksum,
    /// The players by slot.
    pub players: Vec<Option<PlayerHandle>>,
    /// A loaded game's players past its slots. The start deletes them.
    pub closed: Vec<PlayerHandle>,
}

impl Default for StagedGame {
    fn default() -> Self {
        Self {
            fields: Default::default(),
            options: Default::default(),
            checksum: ee_base::error::checksum::ErrorChecksum::new(true),
            players: Vec::new(),
            closed: Vec::new(),
        }
    }
}

use crate::ai::units_state::{UnitsState, UnitsStateId};
use crate::arena::Arena;
use crate::astar::objects::{Area, AreaTable, TownTable};
use crate::geom::graphic_store::GraphicTable;
use crate::ids::{
    AreaId, AtcId, ClassId, DoppelgangerId, GhostId, GoalId, GroupId, HandleKey, MapHandle, PlayerHandle, PlayerId,
    PlayerKey, SavedUnitId, StatsHandle, TileHandle, UnitHandleKey, UnitId,
};
use crate::scenario::store::ScenarioStore;
use crate::unit_ids::EEUnitCategory;
use crate::units::atc::EeUnitsAtc;
use crate::units::obj_fields::{DoppelgangerObj, GhostObj};
use crate::units::patrol_group::PatrolGroups;
use crate::world::goal::Goals;
use crate::world::group::Groups;
use crate::world::handle_map::HandleMap;
use crate::world::keyed::Keyed;
use crate::world::map::Map;
use crate::world::player::{ComputerPlayer, Player};
use crate::world::unit::{UnitLife, Units};
use crate::world::unit_class::{UnitClass, UnitClassTable};
use crate::world::unit_class_upgrade::UnitClassUpgrade;
/// The simulation world owned by `ee_game` and passed `&mut World` into simulation entry points.
#[derive(Debug)]
pub struct World {
    /// The original's `RTSWorld` record.
    pub rts_record: crate::records::EeRtsWorldFields,
    /// The original's `EEWorld` record.
    pub world_record: crate::records::EeWorldFields,
    /// The options of the running game.
    pub game_options: crate::app::options::GameOptions,
    /// The options of the lobby: what the next game is made from. A running game reads a few of them too.
    pub lobby_options: crate::app::options::GameOptions,
    /// Set when a game publishes the two records above. Standalone worlds can run without them.
    pub(super) publication: Option<super::view::Publication>,
    /// The live game's region totals. Standalone maps keep their lazy placement cache separately.
    pub(crate) live_influence: Option<crate::cp::influence::EeCpInfluence>,
    // ---- WP-A: Unit classes and stats (ClassId -> UnitClass) ----
    unit_classes: UnitClassTable,
    /// Whether the current selection message may update the local UI and play sounds.
    pub executing_local_selection: bool,
    pub(super) outputs: Vec<super::outputs::Output>,
    /// What the game has still to draw on the minimap.
    pub minimap: crate::app::minimap::Changes,
    #[cfg(not(test))]
    pub(super) queued_endpoints: Vec<super::effect_store::offline::QueuedEndpoints>,
    #[cfg(not(test))]
    pub(super) offline_projectiles: Option<Box<super::effect_store::offline::Projectiles>>,
    /// A player may be constructed before receiving a slot. Keep identities
    /// unique across game resets for the lifetime of this session.
    pub(super) last_alert_channel: u64,
    pub(crate) voices: crate::units::audio::Voices,
    pub(crate) sound_turns: crate::units::upgrade_media::SoundTurns,
    /// Owned per-player unit-class upgrades (`stats`), keyed by the handle each got when it was registered.
    /// Freed individually via [`World::remove_upgrade`] when their owning player/class tears down.
    upgrades: HandleMap<StatsHandle, Box<UnitClassUpgrade>>,
    upgrade_keys: crate::ids::KeyIssuer<crate::ids::StatsHandle>,

    // ---- WP-B: Players and computer players (PlayerId -> Option<Player>) ----
    players: [Option<Box<Player>>; PlayerId::MAX_SLOTS],
    /// Live players allocated by `player_alloc::new` before `set_player` moves them into `players[id]`.
    #[allow(clippy::vec_box)] // a player keeps its allocation on its way into `players`
    unplaced_players: Vec<Box<Player>>,
    /// Handles of the players staged in `EEGameState` during map generation or save loading,
    /// before `set_player` transfers ownership into `players`.
    staging_players: [Option<PlayerHandle>; PlayerId::MAX_SLOTS],
    /// Kept by [`World::clear`]: a load stages the new game while the game before it is still here.
    pub staged_game: StagedGame,
    /// Kept by [`World::clear`] too: one is the staged game's.
    pub calamity_helpers: Keyed<crate::ids::CalamityHelperHandle, crate::tech::calamity_helper::CalamityHelper>,
    /// The environment managers' records. Kept by [`World::clear`] too.
    pub environments: Keyed<crate::ids::EnvironmentHandle, crate::records::EeEnvironmentFields>,
    /// The managers of the drawn effects. Their type is the renderer's, and nothing here looks into them. Kept by
    /// [`World::clear`] too.
    pub effect_managers: Keyed<crate::ids::EffectManagerHandle, std::sync::Arc<dyn std::any::Any + Send + Sync>>,
    /// Kept by [`World::clear`], so no player or map gets the handle of an earlier one.
    player_keys: crate::ids::KeyIssuer<crate::ids::PlayerHandle>,
    map_keys: crate::ids::KeyIssuer<crate::ids::MapHandle>,
    /// Its seed is the World's until a save, a start message or a checkpoint installs another.
    pub(super) random: super::random::GameplayRandom,
    /// The capture's open scopes. They span games with the recording.
    pub(crate) capture_scopes: crate::app::capture::Scopes,
    /// Computer-player experiment timers and resource-claim state (moved from `cp::timers::STATE`).
    pub cp_timers: crate::cp::timers::State,

    // ---- WP-C: Map, tiles and areas (TilePos -> Tile, Arena<AreaId, _>) ----
    /// Every live map, in install order (the game's `EEMap*`s: a world's and a game state's can live at once, e.g.
    /// the scenario editor's and its Test game's); the last is the active one.
    #[allow(clippy::vec_box)] // a map is large and the list hands it back whole
    maps: Vec<Box<Map>>,
    /// The loaded game's maps while the game it replaces is torn down.
    #[allow(clippy::vec_box)] // split off `maps` and put back whole
    incoming_maps: Vec<Box<Map>>,
    areas: AreaTable,

    // ---- WP-D: Goals and groups (Arena<GoalId, _>, Arena<GroupId, _>, Arena<PatrolGroupId, _>) ----
    goals: Goals,
    groups: Groups,
    patrol_groups: PatrolGroups,

    // ---- WP-E: Units and effects (Arena<UnitId, _>, BTreeMap<SavedUnitId, UnitId>, Arena<EffectId, _>) ----
    units: Units,
    /// Effects held by generated, affecting and active lists.
    pub area_effects: crate::tech::area_records::AreaEffects,
    /// Indexed templates persist across matches until database teardown.
    pub area_templates: crate::tech::area_effect::EeAreaEffectTemplateList,
    /// Ordered holders from the last area pass. Released before unit arena teardown.
    pub active_area_effects: crate::tech::area_effect::EeAreaEffectList,

    // ---- the tech trees' nodes, epochs and node data (Arena<TechNodeId, _>, Arena<TechDataId, _>) ----
    /// Outlives a game ([`World::clear`] keeps it): the database's tree is loaded once.
    tech: crate::tech::store::TechStore,

    // ---- Wave 4 Lane 1: owned stores folded from legacy module globals ----
    /// Owned `EEDoppelganger` / `EEComplexDoppelganger` objects, addressed by [`DoppelgangerId`].
    /// Freed individually via [`World::remove_doppelganger`] on destroy.
    doppelgangers: Arena<DoppelgangerId, DoppelgangerObj>,
    /// Staged managers and images in saved chunk order. Keep through handoff.
    pub restorables: super::restore::Restorables,
    /// Owned `EEGhostUnit` objects, addressed by [`GhostId`].
    /// Freed individually via [`World::remove_ghost`] on destroy.
    ghosts: Arena<GhostId, GhostObj>,
    /// Owned air traffic controllers (`EEAirTrafficControl`), addressed by generational [`AtcId`].
    atcs: Arena<AtcId, EeUnitsAtc>,
    /// Owned per-player AI Lua unit states (`EEComputerPlayer::mUnitsState`), addressed by [`UnitsStateId`].
    ai_units_states: Arena<UnitsStateId, UnitsState>,
    /// Immutable inputs for this session. Replace only through [`World::install_data`].
    pub(crate) data: std::sync::Arc<ee_data::tables::SimulationData>,
    /// The running mods' handlers and what they keep in this game.
    pub mods: crate::mods::ModState,
    /// The graphic table every tick reads. Replace only through [`World::install_graphics`].
    graphics: std::sync::Arc<GraphicTable>,
    /// Game options for an installed match without published records.
    /// Lobby difficulty and per-seat population remain separate lobby inputs.
    pub standalone_options: Option<crate::app::options_fields::EeAppOptionsFields>,
    /// Variant-only installations may not know the rest of the match options.
    pub(super) standalone_variant: u32,
    /// Only true during native save replay without a published game header.
    pub(crate) native_restore: bool,
    /// The active standalone round owns the cinematic flag. Keep only its
    /// generational manager ID here so nested gameplay sees transitions too.
    pub(crate) standalone_cinematic: Option<crate::ids::ScenarioManagerId>,
    /// Gameplay time is owned exclusively by this match.
    pub(crate) timing: crate::units::physics_save::ClockState,
    /// Results outlive player teardown. A game start resets this archive,
    /// while an open summary can retain its snapshot across a new match.
    pub stats_history: std::sync::Arc<crate::app::statistics::StatsHistory>,
    pub shared: std::sync::Arc<super::game_hooks::SharedWorld>,
    /// The pending model request and per-player answers belong to this match.
    pub(crate) llm: crate::ai::llm::Client,
    /// Original map seed for opening AI scripts, independent of the running physics RNG.
    pub(crate) ai_game_seed: u32,
    pub(crate) ai_inbox: crate::ai::chat::Inbox,
    /// The AI database follows the world. Chat resets per game.
    pub(crate) ai_session: std::sync::Arc<crate::ai::Session>,
    pub(crate) ai_traces: crate::ai::trace_line::Traces,
    /// When the game log takes its next sample. A new game restarts it.
    pub game_log: super::game_log::Schedule,
    /// Each player's selection as last written to the game log.
    pub(crate) logged_selections: Vec<String>,
    /// Owned CP towns (`EeCpTownObj`), folded from `astar::objects::TOWN_STORE`.
    towns: TownTable,
    /// Running town and herd sequences. Reset at game start, not during staged loads.
    pub area_ids: crate::units::player_areas::AreaIds,
    /// Owned scenario managers, elements, trigger wrappers, and dialog messages.
    scenario: ScenarioStore,
    /// Test-run policy survives map clear until the driver begins its next game.
    pub defeat_guard: crate::units::player_rest::DefeatGuard,
    /// TEST ONLY: the seed every game starts with, in place of its own (EE-SIM's and the harness's).
    pub start_seed: Option<u32>,
    pub active_casts: crate::tech::calamity_record::ActiveCasts,
    /// The loaded calamity classes. Clearing the world for another game keeps them.
    pub calamity_classes: crate::tech::calamity_record::CalamityClasses,
    /// The game's record of each, by the class's handle.
    pub calamity_class_records:
        Keyed<crate::ids::CalamityClassHandle, crate::tech::calamity_class::CalamityClassRecord>,
    /// Not part of a match: a cleared World keeps it.
    pub editor: super::ui_posts::EditorInput,
    /// Where the player looks from, for placing sounds. A cleared World keeps it too.
    pub camera: super::camera_targets::CameraView,
    /// Installed contagions. A staged load has a separate manager until the world switches.
    pub contagions: crate::tech::contagion_store::EeContagionManager,

    /// Number of simulation ticks processed through this `World` (WP0 placeholder state).
    tick_count: u64,

    // ---- Wave 4 Lane 2: migrated sim registries ----
    /// Active unit lists (`mActivateQueue`, `mDeactivateQueue`, `mActiveUnits`; moved from `app::active::LISTS`).
    pub(crate) active_lists: crate::app::active::ActiveLists,
    /// Placement ghost units (`EEWorld::mGhostUnits`; moved from `app::ghosts::GHOSTS`).
    pub(crate) app_ghosts: Vec<GhostId>,
    /// Paused during load and when entering the scenario editor.
    pub(crate) sight_updates_enabled: bool,
    /// World teams (`EEWorld::mTeams`; moved from `app::teams_ffi::TEAMS`).
    pub(crate) teams: std::sync::Arc<crate::app::teams::Teams>,
    /// Group formations registry (`EEFormation`; moved from `formations::units::FORMATIONS`).
    pub(crate) formations: crate::formations::units::FormationStore,
    pub(crate) rmap_space_terrain: i32,
    /// Stepped unit update order (`EEWorld::mUpdateUnits`; moved from `units::order::ORDER`).
    pub(crate) update_order: crate::units::order::UpdateOrder,
    /// Per-match inputs for sessions without published population and lobby records.
    /// Set after loading the roster. Published records always take priority.
    pub population_rules: Option<crate::units::player_econ::PopulationRules>,
    /// Debug collision commands affect only this simulation session.
    pub collision_settings: crate::units::tick::CollisionSettings,
    /// Collision interval sampled from the update order before players run.
    pub(crate) collision_period: u32,
    /// Installed and staged weather share the arena owning their route requests.
    /// Manager teardown retires them explicitly, including across a staged load.
    pub storms: super::environment::Storms,
    pub fixups: super::game_hooks::LoadQueue,
    /// Replay the saved multiplayer seed once after all load-time draws.
    pub(crate) loaded_seed: Option<u32>,
    /// Pathfinding auto-path requests (`EEAutoPathRequest`; moved from `astar::request::REQUESTS`).
    pub(crate) path_requests: Arena<crate::ids::PathRequestId, crate::astar::request::PathRequest>,
    pub(crate) path_waits: crate::astar::request::Waits,
    /// Graph machines keyed by path manager request handles.
    pub(crate) graph_searches: crate::astar::graph_search::Searches,
    /// Tile searches and their shared bounded machine.
    pub(crate) tile_searches: crate::astar::path_search::Searches,
    pub(crate) reported_missing_path_unit: bool,
    pub(crate) path_manager: Option<crate::astar::pm::Installed>,
    /// Live continent tables belong to this world, including during map changes.
    pub(crate) continent_record: Option<std::sync::Arc<crate::astar::cm::EeAStarCmRecord>>,
    /// Loaded continent-region save block pending restore (moved from `astar::cm_file::LOADED`).
    pub(crate) cm_loaded_regions: Vec<u8>,
    /// Player diplomacy tables (moved from `units::players::PLAYERS`).
    pub(crate) unit_players: crate::units::players::Players,
    /// Mock combat records belong to the specific fixture passed to a query.
    #[cfg(test)]
    pub(crate) combat_records: crate::combat::store::tests::Records,
    /// The units in the players' lists, by saved id.
    pub(crate) unit_store: crate::units::store::Store,
    pub(crate) unit_diagnostics: crate::units::notes::Diagnostics,
    /// Live and deferred unit IDs, including overlapping generations during reload.
    pub(crate) unit_ids: crate::units::ffi::UnitIds,
    /// Pending saved towns awaiting player `RepairPointers` (moved from `units::town_save::PENDING`).
    pub(crate) pending_towns: Option<std::sync::Arc<crate::units::town_save::PendingTowns>>,
    /// Loaded unit contact lists awaiting first-tick restore (moved from `units::dop_contacts::LOADED`).
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) dop_contacts_loaded: Vec<(crate::ids::UnitHandle, u32, Vec<u32>)>,
    /// Loaded ghost unit records and made handles (moved from `units::world_save::GHOSTS`).
    pub(crate) world_save_ghosts: crate::units::world_save::Ghosts,
    /// Fanaticism pulsing color cache (moved from `units::cu_life::FANATICISM`).
    pub(crate) fanaticism_colors: crate::units::cu_life::FanaticismColors,
    /// Cached world-table reload time random range (outlives a game; moved from `units::cu_world::RELOAD_RANGE`).
    pub(crate) reload_range: Option<(f32, f32)>,

    // ---- Wave 5 Lane 1: remaining sim/AI/netmsg/scenario state ----
    /// Computer-player update schedule (`EEArtificialIntelligence`; moved from `ai::next_schedule::SCHEDULE`).
    #[cfg(not(test))]
    pub(crate) ai_schedule: crate::ai::next_game::schedule::Schedule,
    /// Scenario event name text buffer (`sEvText`; moved from `scenario::event_native::EV_TEXT`).
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) scenario_ev_text: Vec<u8>,

    // ---- Wave 5 Lane 2: loaded DB/script lookup tables (outlive a game; preserved across `World::clear`) ----
    /// Loaded unit AI scripts and action lookup cache (`EEUnitAction`; moved from `units::script::SCRIPTS`).
    pub(crate) scripts: crate::units::script::Scripts,
    /// Per-unit-type tech media info built by `EETechTree::BuildUnitClassInfo` (moved from `world::unit_class::TECH_CLASS_INFO`).
    pub(crate) tech_class_info: std::collections::BTreeMap<i32, crate::tech::nodes::UnitClassInfo>,
}

impl Default for World {
    fn default() -> Self {
        Self::with_resources(Default::default())
    }
}

impl World {
    /// Stable database input for the current phase. Clone the Arc for work
    /// that continues after releasing the World borrow.
    pub fn data(&self) -> &std::sync::Arc<ee_data::tables::SimulationData> {
        &self.data
    }

    /// Install between database phases, before any tick consumes these rows.
    /// World retains the tables across match resets. Work already admitted
    /// can finish on its own snapshot. The UI needs only its display interval.
    pub fn install_data(&mut self, data: std::sync::Arc<ee_data::tables::SimulationData>) {
        self.data = data;
        self.reload_range = None;
    }

    /// The graphics with their models. The table does not change while a match is in the World.
    pub fn graphics(&self) -> &std::sync::Arc<GraphicTable> {
        &self.graphics
    }

    /// Install a loaded graphic table, or an empty one at teardown. A unit names its model by its place in the table,
    /// and a tick must not see two, so this needs a World without a match: a tick runs only on a map.
    pub fn install_graphics(&mut self, table: GraphicTable) {
        assert!(self.maps.is_empty() && self.units.is_empty(), "a match reads the graphic table");
        self.graphics = self.shared.graphics.append(table);
    }

    /// Set the game variant for a standalone match. Like the RTS option,
    /// this is a row index, resolved against the data installed at use time.
    /// Published options take precedence. Clearing the match resets it to zero.
    pub fn set_game_variant(&mut self, index: u32) {
        if let Some(options) = &mut self.standalone_options {
            options.variant = index;
        }
        self.standalone_variant = index;
    }

    /// The renderer supplies its camera. Keep the environment,
    /// graphics, effects and audio catalogs together as constructed by SharedWorld.
    pub fn with_render_resources(camera: std::sync::Arc<super::camera_targets::CameraTargets>) -> Self {
        Self::with_resources(super::game_hooks::SharedWorld { camera, ..Default::default() })
    }

    fn with_resources(resources: super::game_hooks::SharedWorld) -> Self {
        let shared = std::sync::Arc::new(resources);
        let ai_session =
            std::sync::Arc::new(crate::ai::Session::with_outputs(shared.recording.clone(), shared.log.clone()));
        Self {
            unit_classes: Default::default(),
            mods: Default::default(),
            executing_local_selection: false,
            outputs: Vec::new(),
            minimap: Default::default(),
            #[cfg(not(test))]
            queued_endpoints: Vec::new(),
            #[cfg(not(test))]
            offline_projectiles: None,
            last_alert_channel: 0,
            voices: Default::default(),
            sound_turns: Default::default(),
            upgrades: HandleMap::default(),
            upgrade_keys: Default::default(),
            players: std::array::from_fn(|_| None),
            unplaced_players: Vec::new(),
            staging_players: [None; PlayerId::MAX_SLOTS],
            staged_game: Default::default(),
            calamity_helpers: Default::default(),
            environments: Default::default(),
            effect_managers: Default::default(),
            player_keys: Default::default(),
            map_keys: Default::default(),
            cp_timers: crate::cp::timers::State::new(),
            maps: Vec::new(),
            incoming_maps: Vec::new(),
            areas: AreaTable::default(),
            goals: Goals::new(),
            groups: Groups::new(),
            patrol_groups: PatrolGroups::new(),
            units: Units::new(),
            active_area_effects: Default::default(),
            area_effects: Default::default(),
            area_templates: Default::default(),
            tech: crate::tech::store::TechStore::default(),
            doppelgangers: Arena::new(),
            random: Default::default(),
            capture_scopes: Default::default(),
            restorables: Default::default(),
            ghosts: Arena::new(),
            atcs: Arena::new(),
            ai_units_states: Arena::new(),
            data: Default::default(),
            graphics: shared.graphics.active().clone(),
            standalone_options: None,
            standalone_variant: 0,
            native_restore: false,
            standalone_cinematic: None,
            timing: Default::default(),
            stats_history: Default::default(),
            shared,
            rts_record: Default::default(),
            world_record: Default::default(),
            game_options: Default::default(),
            lobby_options: Default::default(),
            publication: None,
            live_influence: None,
            ai_session,
            ai_traces: Default::default(),
            game_log: Default::default(),
            logged_selections: Vec::new(),
            llm: Default::default(),
            ai_inbox: Default::default(),
            ai_game_seed: 0,
            towns: TownTable::default(),
            area_ids: Default::default(),
            scenario: ScenarioStore::new(),
            defeat_guard: Default::default(),
            start_seed: None,
            active_casts: Default::default(),
            calamity_classes: Default::default(),
            calamity_class_records: Default::default(),
            editor: Default::default(),
            camera: Default::default(),
            contagions: Default::default(),
            tick_count: 0,
            active_lists: crate::app::active::ActiveLists::new(),
            app_ghosts: Vec::new(),
            sight_updates_enabled: true,
            teams: Default::default(),
            formations: crate::formations::units::FormationStore::new(),
            rmap_space_terrain: 0,
            update_order: crate::units::order::UpdateOrder::new(),
            population_rules: None,
            collision_settings: Default::default(),
            collision_period: 1,
            storms: Default::default(),
            fixups: Default::default(),
            loaded_seed: None,
            path_requests: Arena::new(),
            path_waits: Default::default(),
            graph_searches: Default::default(),
            tile_searches: Default::default(),
            reported_missing_path_unit: false,
            path_manager: None,
            continent_record: Default::default(),
            cm_loaded_regions: Vec::new(),
            unit_players: crate::units::players::Players::new(),
            #[cfg(test)]
            combat_records: Default::default(),
            unit_store: crate::units::store::Store::new(),
            unit_diagnostics: Default::default(),
            unit_ids: Default::default(),
            pending_towns: None,
            dop_contacts_loaded: Vec::new(),
            world_save_ghosts: crate::units::world_save::Ghosts::default(),
            fanaticism_colors: crate::units::cu_life::FanaticismColors::START,
            reload_range: None,
            #[cfg(not(test))]
            ai_schedule: crate::ai::next_game::schedule::Schedule::new(),
            scenario_ev_text: Vec::new(),
            scripts: crate::units::script::Scripts::default(),
            tech_class_info: std::collections::BTreeMap::new(),
        }
    }
}

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<World>();
};

impl World {
    /// Creates a fresh empty simulation world.
    pub fn new() -> Self {
        Self::default()
    }

    /// Leave out the serials up to `serial` in the handles of units, players, maps, classes, upgrades, scripts, area
    /// effects, casts and areas issued from here on. Two worlds number their records alike, so a caller that holds
    /// handles of both cannot tell them apart unless one starts higher.
    pub fn skip_handles(&mut self, serial: u32) {
        self.player_keys.skip_to(serial);
        self.map_keys.skip_to(serial);
        self.upgrade_keys.skip_to(serial);
        self.units.keys.skip_to(serial);
        self.unit_classes.keys.skip_to(serial);
        self.scripts.keys.skip_to(serial);
        self.scripts.action_keys.skip_to(serial);
        self.area_effects.effects.keys.skip_to(serial);
        self.active_casts.keys.skip_to(serial);
        self.areas.keys.skip_to(serial);
        self.areas.herd_keys.skip_to(serial);
        self.towns.keys.skip_to(serial);
    }

    /// Resets all world state between games.
    pub fn clear(&mut self) {
        self.abandon_load();
        self.clear_influence_table();
        self.outputs.clear();
        for id in self.voices.drain() {
            use crate::units::audio::{Audio, VoiceAction};
            self.request_audio(Audio::Voice { id, action: VoiceAction::Release });
        }
        for index in 0..self.players.len() {
            if let Some(mut player) = self.players[index].take() {
                player.events.shutdown(self);
                self.unit_players.drop_player(player.handle());
            }
        }
        self.staging_players = [None; PlayerId::MAX_SLOTS];
        self.cp_timers = crate::cp::timers::State::new();
        self.ai_inbox = Default::default();
        self.ai_game_seed = 0;
        #[cfg(not(test))]
        {
            self.ai_schedule = crate::ai::next_game::schedule::Schedule::new();
        }
        self.mods.clear();
        self.standalone_options = None;
        self.standalone_variant = 0;
        self.native_restore = false;
        self.standalone_cinematic = None;
        self.llm.clear();
        self.goals.clear();
        #[cfg(test)]
        self.combat_records.clear();
        self.groups.clear();
        self.patrol_groups.clear();
        self.formations.clear();
        self.executing_local_selection = false;
        self.sight_updates_enabled = true;
        // These links refer to the retired unit arena. A later load can
        // assign the same saved IDs to unrelated units.
        self.dop_contacts_loaded.clear();
        self.world_save_ghosts = Default::default();
        self.pending_towns = None;
        // Whole-match teardown drops both staged and active storms together
        // with their route requests. No callbacks into the retired manager.
        self.storms = Default::default();
        self.path_manager = None;
        self.continent_record = None;
        self.path_waits = Default::default();
        self.graph_searches = Default::default();
        self.tile_searches = Default::default();
        self.path_requests.clear();
        self.reported_missing_path_unit = false;
        self.cm_loaded_regions.clear();
        self.contagions = Default::default();
        self.active_casts.discard_orders();
        #[cfg(not(test))]
        {
            self.queued_endpoints.clear();
            self.offline_projectiles = None;
        }
        // A wholesale reset discards all area holders together with the unit
        // arena. Normal retirement delivers callbacks before this point.
        self.active_area_effects.clear();
        self.area_effects.effects.clear();
        // Queues retain both live handles and saved IDs. Discard them before
        // a replacement unit can acquire the ID.
        self.active_lists = Default::default();
        self.update_order.clear();
        self.unit_store.clear();
        let _ = self.units.drain_all();
        self.unit_ids = Default::default();
        self.unit_diagnostics = Default::default();
        self.logged_selections.clear();
        self.tick_count = 0;
        self.population_rules = None;
        self.collision_settings = Default::default();
        self.collision_period = 1;
    }

    /// The tech trees' nodes, epochs, node data and event tables.
    pub fn tech(&self) -> &crate::tech::store::TechStore {
        &self.tech
    }

    /// The tech trees' nodes, epochs, node data and event tables, mutably.
    pub fn tech_mut(&mut self) -> &mut crate::tech::store::TechStore {
        &mut self.tech
    }

    /// Returns whether this world currently has at least one team (`!mTeams.is_empty()`).
    pub fn has_teams(&self) -> bool {
        !self.teams.is_empty()
    }

    /// Registers an owned [`UnitClassUpgrade`] in this world and returns its handle.
    pub fn register_upgrade(&mut self, mut obj: Box<UnitClassUpgrade>) -> StatsHandle {
        let key = self.upgrade_keys.issue();
        obj.key = Some(key);
        self.upgrades.insert(key, obj);
        key
    }

    /// Returns `true` if `handle` names a live [`UnitClassUpgrade`] owned by this world.
    pub fn is_live_upgrade(&self, handle: impl HandleKey<StatsHandle>) -> bool {
        handle.key().is_some_and(|handle| self.upgrades.contains(handle))
    }

    /// Shared checked access to a live [`UnitClassUpgrade`] by handle.
    pub fn upgrade(&self, handle: impl HandleKey<StatsHandle>) -> Option<&UnitClassUpgrade> {
        self.upgrades.get(handle.key()?).map(Box::as_ref)
    }

    /// Mutable checked access to a live [`UnitClassUpgrade`] by handle.
    pub fn upgrade_mut(&mut self, handle: impl HandleKey<StatsHandle>) -> Option<&mut UnitClassUpgrade> {
        self.upgrades.get_mut(handle.key()?).map(Box::as_mut)
    }

    /// Borrow the disjoint parts used during an upgrade without resolving class pointers.
    pub fn upgrade_and_class_table_mut(
        &mut self,
        handle: impl HandleKey<StatsHandle>,
    ) -> Option<(&mut UnitClassUpgrade, &UnitClassTable)> {
        self.upgrade_with_data_mut(handle).map(|(upgrade, classes, _)| (upgrade, classes))
    }

    /// A level change reads both class links and upgrade factors from this world.
    pub fn upgrade_with_data_mut(
        &mut self,
        handle: impl HandleKey<StatsHandle>,
    ) -> Option<(&mut UnitClassUpgrade, &UnitClassTable, &ee_data::tables::SimulationData)> {
        let upgrade = self.upgrades.get_mut(handle.key()?)?;
        Some((upgrade.as_mut(), &self.unit_classes, &self.data))
    }

    /// Removes a live [`UnitClassUpgrade`] from this world and returns ownership to the caller.
    pub fn remove_upgrade(&mut self, handle: impl HandleKey<StatsHandle>) -> Option<Box<UnitClassUpgrade>> {
        self.upgrades.remove(handle.key()?)
    }

    // ---- WP-B: Players and computer players ----

    /// Returns a shared reference to the player in slot `id`, if present.
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players[id.index()].as_deref()
    }

    /// Returns a mutable reference to the player in slot `id`, if present.
    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players[id.index()].as_deref_mut()
    }

    /// Returns a shared reference to the computer-player state for slot `id`, if present.
    pub fn computer_player(&self, id: PlayerId) -> Option<&ComputerPlayer> {
        self.player(id)?.computer()
    }

    /// Returns a mutable reference to the computer-player state for slot `id`, if present.
    pub fn computer_player_mut(&mut self, id: PlayerId) -> Option<&mut ComputerPlayer> {
        self.player_mut(id)?.computer_mut()
    }

    /// Give `player` the handle it will have in this world, for a header that names it before it is registered.
    pub fn name_player(&mut self, player: &mut Player) -> PlayerHandle {
        let held = |key| {
            let mut owned = self.players.iter().flatten().chain(&self.unplaced_players);
            owned.any(|p| p.key == Some(key))
        };
        let handle = self.player_keys.admit(player.key, held);
        player.key = Some(handle);
        handle
    }

    /// Installs an owned [`Player`] into slot `id`, returning any previously stored player in that slot.
    pub fn set_player(&mut self, id: PlayerId, mut player: Box<Player>) -> Option<Box<Player>> {
        player.ai_session = Some(self.ai_session.clone());
        player.publication = self.publication.clone();
        self.name_player(&mut player);
        self.staging_players[id.index()] = None;
        self.players[id.index()].replace(player)
    }

    /// The same session serves staged and installed players across map setup.
    /// Clone its handle before invoking game callbacks outside this borrow.
    pub fn ai_session(&self) -> &std::sync::Arc<crate::ai::Session> {
        &self.ai_session
    }

    /// Registers a newly constructed [`Player`] in `World` before it is assigned to a player slot, returning its
    /// handle.
    pub fn register_unplaced_player(&mut self, mut player: Box<Player>) -> PlayerHandle {
        player.ai_session = Some(self.ai_session.clone());
        player.publication = self.publication.clone();
        let handle = self.name_player(&mut player);
        self.unplaced_players.push(player);
        handle
    }

    // A staged handle is valid only while its unplaced player belongs to this world.
    // Installation can select a different slot from the one reserved during setup.
    fn remove_unplaced(&mut self, index: usize) -> Box<Player> {
        let player = self.unplaced_players.swap_remove(index);
        for staged in &mut self.staging_players {
            if *staged == player.key {
                *staged = None;
            }
        }
        player
    }

    /// Moves a registered unplaced [`Player`] (matching `handle`) into slot `id`, returning any previously stored
    /// player in that slot. If `handle` is already in slot `id`, returns `None`.
    pub fn install_player_from_handle(&mut self, id: PlayerId, handle: PlayerHandle) -> Option<Box<Player>> {
        if self.players[id.index()].as_deref().is_some_and(|p| p.key == Some(handle)) {
            self.staging_players[id.index()] = None;
            return None;
        }
        if let Some(pos) = self.unplaced_players.iter().position(|p| p.key == Some(handle)) {
            let player = self.remove_unplaced(pos);
            return self.set_player(id, player);
        }
        None
    }

    /// Shared access to a live [`Player`] by its handle (placed in `players` or `unplaced_players`).
    pub fn player_by_handle(&self, handle: impl PlayerKey) -> Option<&Player> {
        let handle = handle.key()?;
        self.players
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.unplaced_players.iter().map(|p| &**p))
            .find(|p| p.key == Some(handle))
    }

    /// Mutable access to a live [`Player`] by its handle (placed in `players` or `unplaced_players`).
    pub fn player_by_handle_mut(&mut self, handle: impl PlayerKey) -> Option<&mut Player> {
        let handle = handle.key()?;
        self.players
            .iter_mut()
            .filter_map(|slot| slot.as_deref_mut())
            .chain(self.unplaced_players.iter_mut().map(|p| &mut **p))
            .find(|p| p.key == Some(handle))
    }

    /// Records the handle of a player staged in `EEGameState` before ownership moves to [`World`].
    pub fn stage_player(&mut self, id: PlayerId, player: impl PlayerKey) {
        if self.players[id.index()].is_none() {
            self.staging_players[id.index()] = player.key();
        }
    }

    /// Returns the transitional `u64` handle for player slot `id` (`0` if neither owned nor staged).
    pub fn player_handle(&self, id: PlayerId) -> u64 {
        PlayerHandle::opt_u64(self.player_key(id))
    }

    /// The handle of the player in slot `id`, or of the one staged for it.
    pub fn player_key(&self, id: PlayerId) -> Option<PlayerHandle> {
        let idx = id.index();
        self.players[idx].as_deref().map_or(self.staging_players[idx], |p| p.key)
    }

    /// Removes and returns the [`Player`] in slot `id`, if present.
    pub fn take_player(&mut self, id: PlayerId) -> Option<Box<Player>> {
        self.staging_players[id.index()] = None;
        self.players[id.index()].take()
    }

    /// Removes and returns the [`Player`] whose handle is `addr`, if stored in this `World`.
    pub fn take_player_by_addr(&mut self, addr: impl PlayerKey) -> Option<Box<Player>> {
        let handle = addr.key()?;
        for (i, slot) in self.players.iter_mut().enumerate() {
            if slot.as_deref().is_some_and(|p| p.key == Some(handle)) {
                self.staging_players[i] = None;
                return slot.take();
            }
        }
        if let Some(pos) = self.unplaced_players.iter().position(|p| p.key == Some(handle)) {
            return Some(self.remove_unplaced(pos));
        }
        None
    }

    /// Returns the [`PlayerId`] of the stored or staged player whose handle is `addr`, if any.
    pub fn player_id_of_addr(&self, addr: impl PlayerKey) -> Option<PlayerId> {
        let handle = addr.key()?;
        let placed = self.players.iter().position(|slot| slot.as_deref().is_some_and(|p| p.key == Some(handle)));
        let slot = placed.or_else(|| self.staging_players.iter().position(|&staged| staged == Some(handle)));
        PlayerId::from_index(slot?)
    }

    /// Iterates over all occupied `(PlayerId, &Player)` slots in slot order (`0..17`).
    pub fn players(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.players.iter().enumerate().filter_map(|(i, slot)| Some((PlayerId::from_index(i)?, slot.as_deref()?)))
    }

    /// Iterates mutably over all occupied `(PlayerId, &mut Player)` slots in slot order (`0..17`).
    pub fn players_mut(&mut self) -> impl Iterator<Item = (PlayerId, &mut Player)> {
        self.players
            .iter_mut()
            .enumerate()
            .filter_map(|(i, slot)| Some((PlayerId::from_index(i)?, slot.as_deref_mut()?)))
    }

    /// Time used by gameplay records. A live header owns its clock even
    /// while another world is staged. Only an explicitly configured
    /// standalone session may read an unpublished physics record.
    pub(crate) fn game_time_ms(&self) -> u32 {
        match crate::world::WorldView::from_world(self) {
            Some(view) => view.game_time() as u32,
            None => self.standalone_time_and_speed().map_or(0, |(time, _)| time),
        }
    }

    /// Returns the number of simulation ticks processed on this `World`.
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// The AI reply cursor uses the unit tick, which is distinct from the
    /// physics clock and is not restored by the physics save block.
    #[cfg(not(test))]
    pub(crate) fn restore_replay_tick(&mut self, tick: u64) {
        self.tick_count = tick;
    }

    /// Advances the world's tick counter (called by the simulation tick entry point).
    pub fn note_tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    // ---- WP-A: Unit classes ----

    /// Shared access to the owned unit-class table.
    pub fn unit_classes(&self) -> &UnitClassTable {
        &self.unit_classes
    }

    /// Mutable access to the owned unit-class table.
    pub fn unit_classes_mut(&mut self) -> &mut UnitClassTable {
        &mut self.unit_classes
    }

    /// Whether units of the type have the role.
    pub fn type_has_role(&self, role: ee_data::unit_roles::Role, unit_type: i32) -> bool {
        let category = u16::try_from(unit_type)
            .ok()
            .and_then(|id| self.class(ClassId::new(id)))
            .map_or(EEUnitCategory::default(), |c| c.fields.category);
        role.is_of(self.data.set_roles.get(&unit_type).copied(), unit_type, category as u32)
    }

    /// Looks up a unit class by [`ClassId`].
    pub fn class(&self, id: ClassId) -> Option<&UnitClass> {
        self.unit_classes.get(id)
    }

    /// Mutably looks up a unit class by [`ClassId`].
    pub fn class_mut(&mut self, id: ClassId) -> Option<&mut UnitClass> {
        self.unit_classes.get_mut(id)
    }

    /// Number of slots in the unit-class table (`EEUnitClassCount()`).
    pub fn class_count(&self) -> usize {
        self.unit_classes.len()
    }

    /// Iterates over every occupied `(ClassId, &UnitClass)` slot in index order.
    pub fn classes(&self) -> impl Iterator<Item = (ClassId, &UnitClass)> {
        self.unit_classes.iter()
    }

    /// Releases every unit class and clears the unit-class table (process shutdown).
    pub fn clear_unit_classes(&mut self) {
        self.unit_classes.clear();
    }

    // ---- WP-C: Map and tiles ----

    /// Shared access to the active map (the last installed), if one exists.
    pub fn map(&self) -> Option<&Map> {
        self.maps.last().map(|m| &**m)
    }

    /// Mutable access to the active map, if one exists.
    pub fn map_mut(&mut self) -> Option<&mut Map> {
        self.maps.last_mut().map(|m| &mut **m)
    }

    /// Shared access to the installed [`Map`] whose handle is `handle`, if present.
    pub fn map_by_handle(&self, handle: impl HandleKey<MapHandle>) -> Option<&Map> {
        let key = handle.key()?;
        self.maps.iter().find(|m| m.key() == Some(key)).map(|m| &**m)
    }

    /// Locate an editor or live tile without dereferencing the incoming handle.
    pub(crate) fn map_for_tile(&self, tile: impl HandleKey<TileHandle>) -> Option<&Map> {
        self.maps.iter().find(|m| m.array_index_of_handle(tile).is_some()).map(Box::as_ref)
    }

    /// Resolve a tile against every installed map, including a staged replacement.
    pub fn tile_by_handle(&self, key: impl HandleKey<TileHandle>) -> Option<&super::Tile> {
        self.maps.iter().find_map(|m| m.tile_by_array_index(m.array_index_of_handle(key)? as usize))
    }
    pub fn tile_by_handle_mut(&mut self, key: impl HandleKey<TileHandle>) -> Option<&mut super::Tile> {
        self.maps.iter_mut().find_map(|m| {
            let i = m.array_index_of_handle(key)?;
            m.tile_by_array_index_mut(i as usize)
        })
    }

    /// Mutable access to the installed [`Map`] whose handle is `handle`, if present.
    pub fn map_by_handle_mut(&mut self, handle: impl HandleKey<MapHandle>) -> Option<&mut Map> {
        let key = handle.key()?;
        self.maps.iter_mut().find(|m| m.key() == Some(key)).map(|m| &mut **m)
    }

    /// Give `map` and its tiles the handles they will have in this world, for a header that names the map before it is
    /// installed.
    pub fn name_map(&mut self, map: &mut Map) -> MapHandle {
        let key = self.map_keys.admit(map.key(), |key| self.maps.iter().any(|m| m.key() == Some(key)));
        map.set_key(key);
        key
    }

    /// Installs an owned [`Map`] in this world, returning its handle. The maps installed before
    /// it stay alive (their owners still hold their handles) until each is removed.
    pub fn install_map(&mut self, mut map: Box<Map>) -> MapHandle {
        // Only the active map receives unit movement deltas.
        if let Some(previous) = self.maps.last_mut() {
            previous.standalone_influence = None;
        }
        map.standalone_influence = None;
        map.recording = Some(self.shared.recording.clone());
        let handle = self.name_map(&mut map);
        self.maps.push(map);
        handle
    }

    /// While the current game is torn down (`on`), the maps installed after its own are out of reach: its players find
    /// their images and units by tile on the newest map, which a load has already installed. Without a current map
    /// there is nothing to tear down and every map stays.
    pub(crate) fn set_aside_incoming_maps(&mut self, on: bool) {
        if !on {
            self.maps.append(&mut self.incoming_maps);
        } else if let Some(current) = self.maps.iter().position(|m| m.key() == self.rts_record.map) {
            self.incoming_maps = self.maps.split_off(current + 1);
        }
    }

    /// Removes and returns the map whose handle is `handle`, if it is one of this world's.
    pub fn remove_map(&mut self, handle: impl HandleKey<MapHandle>) -> Option<Box<Map>> {
        let key = handle.key()?;
        let index = self.maps.iter().position(|m| m.key() == Some(key))?;
        Some(self.maps.remove(index))
    }

    /// Removes and returns the active [`Map`], if any.
    pub fn take_map(&mut self) -> Option<Box<Map>> {
        self.maps.pop()
    }

    /// Shared access to the owned continent-manager area table.
    pub fn areas(&self) -> &AreaTable {
        &self.areas
    }

    /// Mutable access to the owned continent-manager area table.
    pub fn areas_mut(&mut self) -> &mut AreaTable {
        &mut self.areas
    }

    /// Looks up an area by [`AreaId`].
    pub fn area(&self, id: AreaId) -> Option<&Area> {
        self.areas.get(id)
    }

    // ---- WP-D: Goals and groups ----

    /// Shared access to the owned [`Goals`] arena.
    pub fn goals(&self) -> &Goals {
        &self.goals
    }

    /// Mutable access to the owned [`Goals`] arena.
    pub fn goals_mut(&mut self) -> &mut Goals {
        &mut self.goals
    }

    /// Returns the kind tag of a live goal, if present.
    pub fn goal_kind(&self, id: GoalId) -> Option<u8> {
        self.goals.get(id).map(|goal| goal.kind)
    }

    /// Returns the monotonic `sGoalCounter` value.
    pub fn goal_counter(&self) -> u32 {
        self.goals.counter()
    }

    /// Shared access to the owned [`Groups`] arena.
    pub fn groups(&self) -> &Groups {
        &self.groups
    }

    /// Mutable access to the owned [`Groups`] arena.
    pub fn groups_mut(&mut self) -> &mut Groups {
        &mut self.groups
    }

    /// Returns the number of units in a live group, if present.
    pub fn group_len(&self, id: GroupId) -> Option<usize> {
        self.groups.get(id).map(|gr| gr.units.len())
    }

    /// Shared access to the owned [`PatrolGroups`] arena.
    pub fn patrol_groups(&self) -> &PatrolGroups {
        &self.patrol_groups
    }

    /// Mutable access to the owned [`PatrolGroups`] arena.
    pub fn patrol_groups_mut(&mut self) -> &mut PatrolGroups {
        &mut self.patrol_groups
    }

    // ---- WP-E: Units ----

    /// Queue edits can inspect the registry and arena without re-entering
    /// the World or allowing a callback to remove a unit mid-snapshot.
    pub(crate) fn with_active_lists<R>(
        &mut self,
        f: impl FnOnce(
            &mut crate::app::active::ActiveLists,
            &mut crate::units::order::UpdateOrder,
            Option<crate::app::active::Roster<'_>>,
        ) -> R,
    ) -> R {
        let roster = crate::app::active::Roster { units: &mut self.units, classes: &self.unit_classes };
        f(&mut self.active_lists, &mut self.update_order, Some(roster))
    }

    #[cfg(not(test))]
    pub(super) fn swap_projectiles(&mut self, pair: super::outputs::UnitSwap) {
        if let Some(session) = self.offline_projectiles.as_mut() {
            session.swap(&mut self.units, pair);
        }
    }

    pub(super) fn swap_contagions(&mut self, pair: super::outputs::UnitSwap) {
        self.contagions.swap_unit(&mut self.units, pair);
    }

    /// Shared access to the owned [`Units`] arena.
    pub fn units(&self) -> &Units {
        &self.units
    }

    /// Restore walker references, machines and queue nodes in saved order.
    pub(crate) fn land_restore_parts(
        &mut self,
    ) -> (&mut Units, &mut crate::astar::path_search::Searches, &mut crate::astar::pm::Installed) {
        (&mut self.units, &mut self.tile_searches, self.path_manager.as_mut().expect("validated land manager"))
    }

    /// Apply area coverage without borrowing unrelated world state.
    pub(crate) fn effects_and_units(&mut self) -> (&mut crate::tech::area_records::AreaEffects, &mut Units) {
        (&mut self.area_effects, &mut self.units)
    }

    /// Mutable access to the owned [`Units`] arena.
    pub fn units_mut(&mut self) -> &mut Units {
        &mut self.units
    }

    /// Number of unit entries currently in the units arena (both `Live` and `Dying`).
    pub fn unit_count(&self) -> usize {
        self.units.len()
    }

    /// Looks up the in-memory [`UnitId`] for a serialized/network [`SavedUnitId`].
    pub fn unit_id_by_saved(&self, saved: SavedUnitId) -> Option<UnitId> {
        self.units.id_by_saved(saved)
    }

    /// Looks up the [`UnitId`] of a unit handle.
    pub fn unit_id_of_handle(&self, handle: impl UnitHandleKey) -> Option<UnitId> {
        self.units.id_of_handle(handle)
    }

    /// Returns the H6 lifecycle state (`Live` or `Dying`) of a unit, if present.
    pub fn unit_life(&self, id: UnitId) -> Option<UnitLife> {
        self.units.life(id)
    }

    /// Returns the current holder count of a unit, if present.
    pub fn unit_holders(&self, id: UnitId) -> Option<u32> {
        self.units.holders(id)
    }

    /// Marks `id` as [`UnitLife::Dying`] (H6: stays readable while `holders > 0`).
    pub fn unit_mark_dying(&mut self, id: UnitId) -> bool {
        self.units.mark_dying(id)
    }

    /// Registers `saved -> id` in the deterministic `BTreeMap<SavedUnitId, UnitId>` index.
    pub fn register_unit_saved_id(&mut self, saved: SavedUnitId, id: UnitId) {
        self.units.register_saved_id(saved, id);
    }

    /// Unregisters `saved` from `BTreeMap<SavedUnitId, UnitId>` if it still maps to `id`.
    pub fn unregister_unit_saved_id(&mut self, saved: SavedUnitId, id: UnitId) {
        self.units.unregister_saved_id(saved, id);
    }

    // ---- Wave 4 Lane 1: owned stores folded from legacy module globals ----

    /// One entry per image, regardless of the number of tiles it occupies.
    #[cfg(not(test))]
    pub(crate) fn images(&self) -> impl Iterator<Item = &DoppelgangerObj> {
        self.doppelgangers.iter().map(|(_, image)| image)
    }

    /// Registers an owned [`DoppelgangerObj`] in this world and returns its id.
    pub fn register_doppelganger(&mut self, obj: DoppelgangerObj) -> DoppelgangerId {
        self.doppelgangers.insert(obj)
    }

    /// Shared checked access to a live [`DoppelgangerObj`].
    pub fn doppelganger(&self, id: DoppelgangerId) -> Option<&DoppelgangerObj> {
        self.doppelgangers.get(id)
    }

    /// Mutable checked access to a live [`DoppelgangerObj`].
    pub fn doppelganger_mut(&mut self, id: DoppelgangerId) -> Option<&mut DoppelgangerObj> {
        self.doppelgangers.get_mut(id)
    }

    /// Removes a live [`DoppelgangerObj`] from this world and returns it.
    pub fn remove_doppelganger(&mut self, id: DoppelgangerId) -> Option<DoppelgangerObj> {
        let image = self.doppelgangers.remove(id)?;
        if let Some(map) = self.map_mut() {
            map.unlink_restored_image(id);
        }
        Some(image)
    }

    /// Registers an owned [`GhostObj`] in this world and returns its id.
    pub fn register_ghost(&mut self, obj: GhostObj) -> GhostId {
        self.ghosts.insert(obj)
    }

    /// Shared checked access to a live [`GhostObj`].
    pub fn ghost(&self, id: GhostId) -> Option<&GhostObj> {
        self.ghosts.get(id)
    }

    /// Mutable checked access to a live [`GhostObj`].
    pub fn ghost_mut(&mut self, id: GhostId) -> Option<&mut GhostObj> {
        self.ghosts.get_mut(id)
    }

    /// Removes a live [`GhostObj`] from this world and returns it.
    pub fn remove_ghost(&mut self, id: GhostId) -> Option<GhostObj> {
        self.ghosts.remove(id)
    }

    /// Shared access to the owned air-traffic-control arena.
    pub fn atcs(&self) -> &Arena<AtcId, EeUnitsAtc> {
        &self.atcs
    }

    /// Mutable access to the owned air-traffic-control arena.
    pub fn atcs_mut(&mut self) -> &mut Arena<AtcId, EeUnitsAtc> {
        &mut self.atcs
    }

    /// Shared access to the owned AI per-unit state arena.
    pub fn ai_units_states(&self) -> &Arena<UnitsStateId, UnitsState> {
        &self.ai_units_states
    }

    /// Mutable access to the owned AI per-unit state arena.
    pub fn ai_units_states_mut(&mut self) -> &mut Arena<UnitsStateId, UnitsState> {
        &mut self.ai_units_states
    }

    /// Shared access to the owned CP town table.
    pub fn towns(&self) -> &TownTable {
        &self.towns
    }

    /// Mutable access to the owned CP town table.
    pub fn towns_mut(&mut self) -> &mut TownTable {
        &mut self.towns
    }

    /// Shared access to the owned scenario store.
    pub fn scenario(&self) -> &ScenarioStore {
        &self.scenario
    }

    /// Mutable access to the owned scenario store.
    pub fn scenario_mut(&mut self) -> &mut ScenarioStore {
        &mut self.scenario
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[test]
    fn a_clear_sets_only_the_later_maps_aside_and_keeps_their_order() {
        let mut world = World::new();
        let [editor, test, loaded] = [0; 3].map(|_| world.install_map(Box::new(Map::new(1.0))));
        let maps = |world: &World| world.maps.iter().filter_map(|m| m.key()).collect::<Vec<_>>();
        world.rts_record.map = Some(test);
        world.set_aside_incoming_maps(true);
        assert_eq!(maps(&world), [editor, test]);
        // The current map can outlive the clear: the newest map is active again, as before.
        world.set_aside_incoming_maps(false);
        assert_eq!(maps(&world), [editor, test, loaded]);
        world.set_aside_incoming_maps(true);
        assert!(world.remove_map(test).is_some());
        world.set_aside_incoming_maps(false);
        assert_eq!(maps(&world), [editor, loaded]);
    }

    #[test]
    fn a_clear_without_a_current_map_leaves_every_map_in_reach() {
        let mut world = World::new();
        let map = world.install_map(Box::new(Map::new(1.0)));
        let other = world.install_map(Box::new(Map::new(1.0)));
        assert!(world.remove_map(other).is_some());
        for current in [None, Some(other)] {
            world.rts_record.map = current;
            world.set_aside_incoming_maps(true);
            assert_eq!(world.map().and_then(Map::key), Some(map));
            world.set_aside_incoming_maps(false);
            assert_eq!(world.maps.len(), 1);
        }
    }

    #[test]
    fn a_retained_ai_session_shares_diagnostics_but_releases_the_world() {
        use std::sync::Arc;
        let mut world = World::new();
        let ai = world.ai_session().clone();
        let session = Arc::downgrade(&world.shared);
        let recording = Arc::downgrade(&world.shared.recording);
        let log = Arc::downgrade(&world.shared.log);
        world.clear();
        drop(world);
        assert!(session.upgrade().is_none());
        assert!(Arc::ptr_eq(&recording.upgrade().unwrap(), &ai.recording));
        assert!(Arc::ptr_eq(&log.upgrade().unwrap(), &ai.log));
    }

    #[test]
    fn a_new_map_keeps_the_ones_installed_before_until_each_is_removed() {
        let mut w = World::new();
        let a = w.install_map(Box::new(Map::new(1.0)));
        let b = w.install_map(Box::new(Map::new(2.0)));
        assert_eq!(w.map().and_then(Map::key), Some(b), "the last installed is the active one");
        // the older map is still alive: removing it by its handle leaves the active one
        assert_eq!(w.remove_map(a).and_then(|m| m.key()), Some(a));
        assert_eq!(w.map().and_then(Map::key), Some(b));
        assert!(w.remove_map(a).is_none(), "not twice");
        assert_eq!(w.remove_map(b).and_then(|m| m.key()), Some(b));
        assert!(w.map().is_none());
    }

    #[test]
    fn replacement_updates_one_session_and_preserves_held_rules() {
        use ee_data::rules::RuleNumber;
        use ee_data::tables::{EeDataWorldEntry, SimulationData};
        use std::sync::Arc;
        let rows = |value| {
            Arc::new(SimulationData {
                world_entries: vec![EeDataWorldEntry { float_value: value, ..Default::default() }],
                ..Default::default()
            })
        };
        let mut first = World::new();
        let mut second = World::new();
        first.install_data(rows(1.25));
        second.install_data(rows(7.0));
        let retained = first.data().clone();
        let rule = RuleNumber::world(0, 0);
        first.clear();
        assert!(Arc::ptr_eq(&retained, first.data()));
        first.reload_range = Some((1.0, 2.0));
        first.install_data(rows(3.0));
        assert!(first.reload_range.is_none());
        assert_eq!(retained.rule_float(&rule), 1.25);
        assert_eq!(first.data().rule_float(&rule), 3.0);
        assert_eq!(second.data().rule_float(&rule), 7.0);
    }

    #[test]
    fn world_starts_empty_and_resets() {
        let mut w = World::new();
        assert_eq!(w.tick_count(), 0);
        w.note_tick();
        w.note_tick();
        assert_eq!(w.tick_count(), 2);
        w.clear();
        assert_eq!(w.tick_count(), 0);
    }

    #[test]
    fn reset_drops_diplomacy_only_for_players_it_destroys() {
        let mut world = World::new();
        let slot = PlayerId::new(1).unwrap();
        world.set_player(slot, Box::default());
        let placed = world.player_key(slot).unwrap();
        let unplaced = world.register_unplaced_player(Box::default());
        for player in [placed, unplaced] {
            world.unit_players.set(player, Default::default());
        }
        world.clear();
        assert!(world.unit_players.get(placed).is_none());
        assert!(world.unit_players.get(unplaced).is_some());
    }

    #[test]
    fn detached_players_do_not_leave_staged_aliases_on_address_reuse() {
        let mut w = World::new();
        let slot = PlayerId::new(1).unwrap();
        let other = PlayerId::new(2).unwrap();
        let first = w.register_unplaced_player(Box::new(Player::new_computer()));
        let second = w.register_unplaced_player(Box::new(Player::new_computer()));
        w.stage_player(slot, first);
        w.stage_player(other, second);
        let detached = w.take_player_by_addr(first).unwrap();
        assert_eq!(w.player_handle(slot), 0);
        assert_eq!(w.player_id_of_addr(first), None);
        assert_eq!(w.register_unplaced_player(detached), first);
        assert_eq!(w.player_id_of_addr(first), None);
        assert_eq!(w.player_key(other), Some(second));

        w.install_player_from_handle(slot, second);
        assert_eq!(w.player_handle(other), 0);
        assert_eq!(w.player_key(slot), Some(second));
        assert_eq!(w.player_id_of_addr(second), Some(slot));
    }

    #[test]
    fn registered_players_follow_their_world_session() {
        let mut first = World::new();
        let mut second = World::new();
        let slot = PlayerId::new(1).unwrap();
        let setup = first.ai_session().clone();
        first.clear();
        let handle = first.register_unplaced_player(Box::new(Player::new_computer()));
        assert!(std::sync::Arc::ptr_eq(first.player_by_handle(handle).unwrap().ai_session(), &setup));
        first.install_player_from_handle(slot, handle);
        let player = first.take_player(slot).unwrap();
        second.set_player(slot, player);
        let session = second.player(slot).unwrap().ai_session();
        assert!(std::sync::Arc::ptr_eq(session, &second.ai_session));
        assert!(!std::sync::Arc::ptr_eq(session, &first.ai_session));
    }

    #[test]
    fn world_stores_players_by_player_id() {
        let mut w = World::new();
        let p0 = PlayerId::new(0).unwrap();
        let p2 = PlayerId::new(2).unwrap();
        assert!(w.player(p0).is_none());

        let mut human = Box::new(Player::new());
        human.rts.player_id = 0;
        assert!(w.set_player(p0, human).is_none());

        let mut ai = Box::new(Player::new_computer());
        ai.rts.player_id = 2;
        assert!(w.set_player(p2, ai).is_none());

        assert_eq!(w.player(p0).unwrap().raw_id(), 0);
        assert!(w.computer_player(p0).is_none());
        assert!(w.computer_player(p2).is_some());
        assert_eq!(w.players().count(), 2);

        assert!(w.take_player(p2).is_some());
        assert!(w.player(p2).is_none());
        w.clear();
        assert!(w.player(p0).is_none());
    }

    #[test]
    fn world_owns_goals_groups_and_patrol_groups() {
        let mut w = World::new();
        let gid = w.goals_mut().alloc(4, true, 123);
        assert_eq!(w.goal_kind(gid), Some(4));
        assert_eq!(w.goal_counter(), 1);

        let group_id = w.groups_mut().alloc(crate::world::Group {
            units: vec![UnitHandle::fixture(1), UnitHandle::fixture(2), UnitHandle::fixture(3)],
            ..Default::default()
        });
        assert_eq!(w.group_len(group_id), Some(3));

        let pg_id = w.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::default());
        assert_eq!(w.patrol_groups().len(), 1);
        assert!(w.patrol_groups().get(pg_id).is_some());

        w.clear();
        assert!(w.goals().is_empty());
        assert_eq!(w.goal_counter(), 0);
        assert!(w.groups().is_empty());
        assert!(w.patrol_groups().is_empty());
    }
}
