//! Read-only projections of simulation records. Unit, player, class, map,
//! stats and tile views borrow their records directly. A unit's links are
//! resolved in its arena. Holding a session token alone does not extend
//! the lifetime of a record beyond its owner's read closure.
//!
//! The header is the game's own record of the session. The World owns it. An operation that edits the World
//! keeps a [`Header`] and reads the records again after each edit.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod class;
mod map;
mod player;
mod session;
mod unit;

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{
    ClassId, GoalId, GroupId, HandleKey, HerdHandle, MapHandle, PatrolGroupId, PlayerHandle, StatsHandle, TileHandle,
    TownHandle, UnitClassHandle, UnitHandle,
};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::world::game_hooks::{Access, GameWorld, Host, ScriptCommand, WorldStore};
use crate::world::unit::UnitKey;
use std::marker::PhantomData;

use crate::app::options_fields::EeAppOptionsFields;
use crate::records::{EeRtsWorldFields, EeWorldFields};
use crate::units::physics_save::EeUnitsPhysicsSaved;
use crate::units::player_lists::EeUnitsPlayerLists;
use crate::units::player_objects::EeUnitsPlayerObjects;
use crate::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};
use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

pub use class::{ClassView, StatsView};
pub use map::{MapView, TileView};
pub use player::{GroupView, PlayerView};
use session::ReadSession;
pub(crate) use session::WorldPublication;
pub use session::{PlayerSlots, PlayerUnitScan, RecordRead, WorldRead};
pub use unit::UnitView;

// `RTSUnit::mObjectKind`'s values: an `EEUnit`, an `EEComplexUnit` (0: an `RTSUnit`).
use crate::units::hidden::HiddenFlags;
use crate::units::kinds::ObjectKind;
/// The world's player slots (`RTSWorld::mPlayers`).
pub const EE_WORLD_PLAYER_SLOTS: usize = 17;

#[test]
fn a_header_shows_the_clock_of_its_world_while_a_worker_is_registered() {
    let header = super::view_tests::FakeWorld::default();
    let mut world = crate::World::new();
    world.publish(WorldView::fixture(&header).fixture_records());
    let header = world.published().unwrap();
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 35, ..world.saved_physics() });
    assert!(header.of(&world).physics().is_none());
    assert_eq!(header.of(&world).game_time(), 0);
    world.publish_clock();
    assert_eq!(header.of(&world).game_time(), 35);
    let frozen = header.of(&world).physics().unwrap();
    world.set_time_of_day_running(true);
    assert!(header.of(&world).physics().unwrap().time_of_day_runs);
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 89, tick_time_ms: 12, ..world.saved_physics() });
    assert_eq!(header.of(&world).tick_ms(), 12);
    assert_eq!((frozen.game_time, header.of(&world).game_time()), (35, 89));
    world.retire_clock();
    assert!(header.of(&world).physics().is_none());
}

/// One of the Rust records inside a viewed object (the record types of this module's siblings), read member by
/// member with [`Record::get`]; never a raw offset calculation.
pub struct Record<'t, T> {
    value: &'t T,
}

impl<T> Clone for Record<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Record<'_, T> {}

impl<'t, T> Record<'t, T> {
    pub(crate) fn from_ref(value: &'t T) -> Self {
        Self { value }
    }
    pub fn get(&self) -> &'t T {
        self.value
    }
}

// ============================================================================
// Shared / World (`WorldView`)
// ============================================================================

mod header;
use header::HeaderRef;
pub(crate) use header::Publication;
pub use header::{Header, HeaderValue, PublishedWorld};

/// Published fields and numeric identities. To follow live links, bind the
/// header to the borrowed world with [WorldView::in_arena].
///
/// ```compile_fail,E0599
/// fn player(header: ee_sim::world::WorldView<'_>) {
///     let _ = header.current_player();
/// }
/// ```
#[derive(Clone, Copy)]
pub struct WorldView<'t> {
    records: HeaderRef<'t>,
}

impl<'t> WorldView<'t> {
    fn over(world: &'t crate::World) -> Self {
        Self { records: HeaderRef::World(world) }
    }
    #[cfg(test)]
    pub(crate) fn fixture(world: &'t super::view_tests::FakeWorld) -> Self {
        Self { records: HeaderRef::Fixture(world) }
    }
    pub fn handle(&self) -> u64 {
        self.records.handle() as u64
    }
    #[cfg(test)]
    pub(crate) fn fixture_records(self) -> PublishedWorld {
        PublishedWorld::standalone(
            *self.records.rts(),
            *self.records.fields(),
            self.records.game_options(),
            self.records.lobby_options(),
        )
    }
    pub fn rts(&self) -> Record<'t, EeRtsWorldFields> {
        Record::from_ref(self.records.rts())
    }
    pub fn fields(&self) -> Record<'t, EeWorldFields> {
        Record::from_ref(self.records.fields())
    }
    /// `num_players`
    pub fn num_players(&self) -> u64 {
        self.records.rts().num_players as u64
    }
    /// `current_player` (the local player's index)
    pub fn current_player_index(&self) -> i64 {
        self.records.fields().current_player as i64
    }
    /// [`WorldView::current_player_index`] by type; none before a game has its local player.
    pub fn current_player_id(&self) -> Option<crate::ids::PlayerId> {
        crate::ids::PlayerId::from_index(usize::try_from(self.current_player_index()).ok()?)
    }
    /// Read an installed slot by index, even when a different player is published there.
    pub fn player_in(&self, world: &'t crate::World, index: usize) -> Option<PlayerView<'t>> {
        if index >= EE_WORLD_PLAYER_SLOTS {
            return None;
        }
        let pid = crate::ids::PlayerId::new(index as u8)?;
        PlayerView::from_world(world, pid)
    }
    /// Read the installed slot at the published local index.
    pub fn current_player_in(&self, world: &'t crate::World) -> Option<PlayerView<'t>> {
        usize::try_from(self.current_player_index()).ok().and_then(|i| self.player_in(world, i))
    }
    /// Bind the published identities to a borrowed arena for this operation.
    pub fn in_arena<'a>(self, world: &'a crate::World) -> ArenaView<'a>
    where
        't: 'a,
    {
        ArenaView { header: self, arena: world }
    }
    /// Published identity only. Reading a handle never follows a pointer.
    pub fn player_key(&self, index: usize) -> Option<PlayerHandle> {
        *self.records.rts().players.get(index)?
    }
    pub fn current_player_key(&self) -> Option<PlayerHandle> {
        self.player_key(usize::try_from(self.current_player_index()).ok()?)
    }
    pub fn map_handle(&self) -> Option<MapHandle> {
        self.records.rts().map
    }
    /// `game_speed`
    pub fn game_speed(&self) -> f32 {
        self.records.rts().game_speed
    }
    /// `population_limit`
    pub fn population_limit(&self) -> i64 {
        self.records.rts().population_limit as i64
    }
    /// `player_population_limit`
    pub fn player_population_limit(&self) -> i64 {
        self.records.rts().player_population_limit as i64
    }
    /// `number_of_wonders_to_win`
    pub fn wonders_to_win(&self) -> u64 {
        self.records.fields().number_of_wonders_to_win as u64
    }
    pub fn game_options(&self) -> HeaderValue<EeAppOptionsFields> {
        HeaderValue(self.records.game_options())
    }
    pub fn lobby_options(&self) -> HeaderValue<EeAppOptionsFields> {
        HeaderValue(self.records.lobby_options())
    }
    pub fn victory_enabled(&self) -> bool {
        self.records.fields().victory_enabled
    }
    pub fn game_screen_active(&self) -> bool {
        self.records.fields().game_screen_active
    }
    pub fn loading_saved_game(&self) -> bool {
        self.records.fields().loading_saved_game
    }
    pub fn cheats_enabled(&self) -> bool {
        self.records.fields().cheats_enabled
    }
    pub fn in_cinematic(&self) -> bool {
        self.records.fields().in_cinematic
    }
    pub fn user_paused(&self) -> bool {
        self.records.fields().user_paused
    }
    pub fn using_carbon(&self) -> bool {
        self.records.fields().using_carbon
    }
    pub fn teams_locked(&self) -> bool {
        self.records.fields().teams_locked
    }
    /// `clearing`
    pub fn clearing(&self) -> bool {
        self.records.fields().clearing
    }
    /// The clock's record, while a physics worker is registered.
    pub fn physics(&self) -> Option<EeUnitsPhysicsSaved> {
        match self.records {
            HeaderRef::World(world) => world.published_physics(),
            #[cfg(test)]
            HeaderRef::Fixture(_) => None,
        }
    }

    /// `gPhysics->mGameTime` (0 before the physics exists)
    pub fn game_time(&self) -> i64 {
        self.physics().map_or(0, |p| p.game_time as i64)
    }
    /// `gPhysics->mTickTimeMs` (0 before the physics exists)
    pub fn tick_ms(&self) -> i64 {
        self.physics().map_or(0, |p| p.tick_time_ms as i64)
    }
    /// Borrow the published header without following links.
    pub fn header_of(world: &'t crate::World) -> Option<Self> {
        world.published().map(|header| header.of(world))
    }

    /// Borrow the published header and its arena together.
    pub fn from_world(world: &'t crate::World) -> Option<ArenaView<'t>> {
        Some(Self::header_of(world)?.in_arena(world))
    }
}

/// A publication with a live arena borrow. Only this view resolves object links.
#[derive(Clone, Copy)]
pub struct ArenaView<'t> {
    header: WorldView<'t>,
    arena: &'t crate::World,
}

impl<'t> std::ops::Deref for ArenaView<'t> {
    type Target = WorldView<'t>;

    fn deref(&self) -> &Self::Target {
        &self.header
    }
}

impl<'t> ArenaView<'t> {
    pub fn header(self) -> WorldView<'t> {
        self.header
    }
    pub(crate) fn world(&self) -> &'t crate::World {
        self.arena
    }
    /// Nonempty published slots in RTS order. During setup this order can
    /// differ from the installed simulation roster. Read the header once.
    pub(crate) fn published_players(&self) -> impl Iterator<Item = PlayerView<'t>> + 't {
        let rts = self.rts();
        let arena = self.arena;
        rts.get()
            .players
            .into_iter()
            .take(rts.get().num_players as usize)
            .filter_map(move |player| PlayerView::from_world_handle(arena, player))
    }
    /// `players[index]` (None past the 17 slots or for an empty slot)
    pub fn player(&self, index: usize) -> Option<PlayerView<'t>> {
        if index >= EE_WORLD_PLAYER_SLOTS {
            return None;
        }
        PlayerView::from_world_handle(self.arena, self.player_key(index)?)
    }
    /// `GetCurrentPlayer()`: `players[current_player]`
    pub fn current_player(&self) -> Option<PlayerView<'t>> {
        usize::try_from(self.current_player_index()).ok().and_then(|i| self.player(i))
    }
    /// Resolve the published map, including a staged editor map.
    pub fn map(&self) -> Option<MapView<'t>> {
        self.arena.map_by_handle(self.map_handle()?).map(MapView::from_map)
    }
}

impl crate::World {
    /// Worker-owned timers can run before an RTS header is installed.
    /// Unlike game_time_ms, these follow the simulation's own running
    /// clock even when a different header is visible during a load.
    pub(crate) fn simulation_time_ms(&self) -> u32 {
        self.simulation_clock().map_or(0, |p| p.game_time as u32)
    }

    /// Installed maps and rosters may substitute for published records
    /// only in an explicit standalone match, never during staged loading.
    pub(crate) fn standalone_match(&self) -> bool {
        self.publication.is_none() && self.standalone_speed().is_some()
    }

    /// Live games always follow their published state, even during setup.
    /// A staged live clock is not an installed standalone simulation clock.
    pub(crate) fn unit_clock(&self) -> Option<EeUnitsPhysicsSaved> {
        match WorldView::from_world(self) {
            Some(view) => view.physics(),
            None => self.standalone_physics(),
        }
    }

    pub(crate) fn in_cinematic(&self) -> bool {
        match WorldView::from_world(self) {
            Some(view) => view.in_cinematic(),
            None => self.standalone_cinematic.is_some_and(|id| self.scenario().manager(id).is_some()),
        }
    }
}

/// Read the live option first, including a published selection of zero.
/// A standalone match has its own selection even when it shares the data.
pub fn game_variant_id(world: &crate::World) -> usize {
    WorldView::from_world(world).map_or_else(
        || world.standalone_options.as_ref().map_or(world.standalone_variant, |options| options.variant),
        |view| view.game_options().get().variant,
    ) as usize
}

/// Resolve a game's selected variant against its own installed data.
pub fn game_variant(world: &crate::World) -> Option<ee_data::tables::EeDataGameVariantFields> {
    world.data.game_variant(game_variant_id(world))
}
