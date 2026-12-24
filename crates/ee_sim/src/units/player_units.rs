//! Player unit bookkeeping and wonders in simulation order over [`PlayerHost`].
//!
//! - `AddUnit`, `UnitPlaced`, `UnitTaken`, `UnitCompleted`: the population, the end-of-game count (the vital
//!   units), the vital buildings (the camouflage power on the first, off at the last), the capitols (the capitol
//!   technologies' allowed flags on the first and the last), the heroes, the teleporters, the wonders, and the
//!   world's parts (towns, herds, walls, the exploration power's sight pulse, the statistics) as host calls;
//! - `RecountPopulation`, `RecountHeroesAndTeleporters`, `GetTotalPopulation`, `GetNumHeroes`;
//! - the wonders: `AddWonder`, `RemoveWonder` (the count per wonder type, [`EeUnitsPlayerWonders`]), the wonder
//!   powers (`AddWonderPower`, `RemoveWonderPower`: the powers a player holds, the Rust list that was the C++
//!   `mWonderPowers`), and `EEWorld::ApplyShareBonus` / `RemoveShareBonus` over every player's powers and
//!   stances ([`share_balance`]).
//!
//! Each unit read is the host's [`EeUnitsPlayerUnit`] of the unit at the statement that reads it (taken again after
//! every host call that may change a unit), so the reads are the original's at their places. The virtuals the
//! computer player overrides (`UnitPlaced`, `SuggestRecomputeAllAreaEffects`, `WonderStarted`) are host calls.
//!
//! Defined where the original was not (no game reached them): a wonder removed without a complex unit, a wall
//! without one, a missing unit set (none of its classes), a missing tech node (no flag set), a wonder power
//! removed that the list does not hold (nothing erased; `std::vector::erase(end())` before).
//!
//! Determinism: the original's integer arithmetic (wrapping `long`s) and its float products in order
//! (`(factor + 1.0f) * amount`, `bonus * (float)limit` truncated as `cvttss2si`); the type counts in a `BTreeMap`
//! (`std::map`'s order; nothing walks it). The free-unit power draws once per attempted producer.

#![allow(clippy::unnecessary_cast)]

#[path = "player_wonders.rs"]
pub(crate) mod wonders;

use crate::ids::{ClassId, MapHandle, PlayerHandle, TechnologyId, UnitHandle};
#[cfg(test)]
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::{AiKind, EEUnitCategory};
use crate::units::player::PlayerMutation;
pub use crate::world::player_fields::EeUnitsPlayerWonders;
use ee_data::known;
#[cfg(not(test))]
use ee_data::mod_events::SimEvent;

use crate::units::player::{trunc_long, EeUnitsPlayerFields, Player, PlayerHost};
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::units::player_tick::EE_UNITS_PLAYER_HEAL_INTERVAL;

/// One unit as the bookkeeping reads it: its class's members, its own, and its
/// complex unit's (zeros without one).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerUnit {
    /// `GetComplexUnit()`
    pub complex: Option<UnitHandle>,
    /// the class (`unit_class`): `unit_type`, `technology`, `GetPopulationCost()`, `category`, `ai_kind`,
    /// `wonder_bonus`, `wonder_unit_set`
    pub unit_type: ClassId,
    pub technology: Option<TechnologyId>,
    pub population: i32,
    pub category: Option<EEUnitCategory>,
    pub ai_kind: AiKind,
    pub wonder_bonus: i32,
    pub wonder_unit_set: i32,
    /// the class's `IsLandBuilding()`, `is_vital`, `is_inactive`, `blocks_tile`, `is_wall`, `is_tree`
    pub land_building: bool,
    pub vital: bool,
    pub inactive: bool,
    pub blocks_tile: bool,
    pub wall: bool,
    pub tree: bool,
    /// the unit's `tile_node != NULL`
    pub on_tile: bool,
    /// the complex unit's `is_built` and `previous_part == NULL`
    pub built: bool,
    pub first_part: bool,
    /// the unit's `hit_points`, whether it has a tile, its `resource_amount`
    pub hit_points: i32,
    pub on_map: bool,
    pub resource_amount: i32,
    /// the complex unit's container (`container`, not followed: a unit being loaded holds its saved id there),
    /// `current_research`, `GetBuildQueueSize()`
    pub container: Option<UnitHandle>,
    pub current_research: Option<TechnologyId>,
    pub build_queue: i32,
}

#[derive(Clone, Copy, Debug)]
pub enum Capacity {
    Flight(i32),
    Power(i32),
}

impl Capacity {
    pub(super) fn from_stats([base, flight, power, _]: [i32; 4]) -> Self {
        if base > 0 {
            Self::Flight(flight)
        } else {
            Self::Power(power)
        }
    }

    /// Updating flight time and power never triggers callbacks. The saved
    /// class and all matching complex units change under the same borrow.
    pub(super) fn rescale(self, world: &mut crate::World, player: PlayerHandle, matching: ImprovedUnits, old: i32) {
        use super::player::PlayerQuery;
        if old == 0 {
            return;
        }
        for (_, info) in matching.read(world, Some(player)) {
            let Some(unit) = super::rec::unit_mut_in(world, info.complex) else { continue };
            let field = match self {
                Self::Flight(_) => &mut unit.complex.flight_time,
                Self::Power(_) => &mut unit.complex.power,
            };
            *field = self.scale(*field, old);
        }
    }
    pub(super) fn scale(self, value: i32, old: i32) -> i32 {
        let (Self::Flight(new) | Self::Power(new)) = self;
        trunc_long(value as f32 / old as f32 * new as f32)
    }
}
impl EeUnitsPlayerUnit {
    pub(super) fn rescaled_health(&self, old: i32, new: i32) -> Option<i32> {
        if self.hit_points <= 0 || (self.complex.is_some() && !self.built) || old == 0 {
            return None;
        }
        let scaled = self.hit_points as f32 / old as f32 * new as f32;
        Some(trunc_long(crate::units::load::um_ceil(scaled) as f32))
    }

    pub(super) fn starts_active(&self) -> bool {
        (!self.inactive || self.hit_points <= 0) && self.first_part && self.on_map
    }
}

/// Side effects performed at the original points in the unit bookkeeping walks.
pub trait UnitChanges {
    #[cfg(test)]
    fn register(&mut self, unit: UnitHandle, keep: bool);
    #[cfg(test)]
    fn activate(&mut self, unit: UnitHandle);
    fn placed(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn reset_deaths(&mut self, unit: UnitHandle);
    fn join_town(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    );
    fn join_herd(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    );
    fn leave_town(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    );
    fn leave_herd(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn remove_site(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle);
    #[cfg(test)]
    fn lost(&mut self, unit: UnitHandle);
    fn pulse(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    fn wall(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        remove: bool,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn recompute(&mut self);
    #[cfg(test)]
    fn remove_tree(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle);
    fn camouflage(&mut self, on: bool, sim_world: &mut crate::World);
    #[cfg(test)]
    fn clear_footprint(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle);
    #[cfg(test)]
    fn register_wonder(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle);
    #[cfg(test)]
    fn wonder(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle, add: bool);
    #[cfg(test)]
    fn heal_set(&mut self, index: Option<u32>);
    #[cfg(test)]
    fn hit_points(&mut self, unit: UnitHandle, value: i32);
}

#[cfg(not(test))]
impl UnitChanges for crate::units::player::EeUnitsPlayerRefs<'_> {
    fn placed(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        super::player_kind::unit_placed(owner, self.handle(), unit, sim_world);
    }
    fn join_town(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player_areas::Areas;
        super::player_native::OwnedPlayerAreas { owner, player: self.handle() }.add_unit_to_town(unit, sim_world);
    }
    fn join_herd(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player_areas::Areas;
        super::player_native::OwnedPlayerAreas { owner, player: self.handle() }.add_unit_to_herd(unit, sim_world);
    }
    fn leave_town(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player_areas::Areas;
        super::player_native::OwnedPlayerAreas { owner, player: self.handle() }.remove_unit_from_town(unit, sim_world);
    }
    fn leave_herd(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player_areas::Areas;
        super::player_native::OwnedPlayerAreas { owner, player: self.handle() }.remove_unit_from_herd(unit, sim_world);
    }
    fn pulse(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        super::player_body::PulseTargets::Exploration { player: self.handle(), unit }
            .run(&super::group_host::GameGroups::for_owner(self.owner), sim_world);
    }
    fn wall(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        remove: bool,
        sim_world: &mut crate::World,
    ) {
        crate::astar::cm_unit::update_wall_unit(owner, Some(unit), remove, sim_world);
    }
    fn camouflage(&mut self, on: bool, sim_world: &mut crate::World) {
        super::player_body::camouflage(
            &mut super::group_host::GameGroups::for_owner(self.owner),
            self.handle(),
            on,
            sim_world,
        );
    }
}
/// `kCivPowerExploration`, `kCivPowerSlavery`
pub(super) const POWER_EXPLORATION: i32 = 0x2c;
pub(super) const POWER_SLAVERY: i32 = 0x27;

/// Resolve just one link of the player's unit list in the caller's arena.
/// Do not retain a cursor across host calls that can remove the next unit.
pub(crate) fn next_unit_in(
    world: &crate::World,
    player: PlayerHandle,
    previous: Option<UnitHandle>,
) -> Option<UnitHandle> {
    let units = world.units();
    let next = if previous.is_none() {
        let head = world.player_by_handle(player)?.objects.first_unit;
        units.id_of_handle(head)
    } else {
        units.get_by_handle(previous)?.rts.next
    };
    units.key_of(next?)
}

fn units_of<'a>(world: &'a crate::World, players: &'a [PlayerHandle]) -> impl Iterator<Item = UnitHandle> + 'a {
    players.iter().flat_map(move |&player| {
        std::iter::successors(next_unit_in(world, player, None), move |&unit| next_unit_in(world, player, Some(unit)))
    })
}

/// Whether each unit of the loaded `players` is somewhere: on the map or beside it, not farther than any map is wide. A
/// walk along the tiles between two units then ends.
pub fn loaded_places_fit(world: &crate::World, players: &[PlayerHandle]) -> bool {
    const FAR: f32 = 32768.;
    units_of(world, players).filter_map(|unit| world.units().get_by_handle(unit)).all(|unit| {
        let at = &unit.physical_model.location;
        [at.x(), at.y(), at.z()].iter().all(|v| v.abs() <= FAR)
    })
}

/// Whether each unit of the loaded `players` (in the order of their numbers) has a number of its own, and none that its
/// player's counter has yet to give. No game gives half of the numbers there are, and the rest must last to its end.
pub fn loaded_numbers_fit(world: &crate::World, players: &[PlayerHandle]) -> bool {
    const COUNTER_END: u32 = 1 << 23;
    let counters: Vec<u32> = players
        .iter()
        .map(|&player| world.player_by_handle(player).map_or(0, |player| player.rts.next_unique_id))
        .collect();
    let mut units = units_of(world, players);
    let mut taken = std::collections::BTreeSet::new();
    counters.iter().all(|&counter| counter < COUNTER_END)
        && units.all(|unit| {
            let id = world.units().get_by_handle(unit).map_or(0, |unit| unit.rts.unit_id);
            let number = crate::ids::SavedUnitId::new(id);
            let counter = counters.get(usize::from(number.player_slot()));
            taken.insert(id) && counter.is_none_or(|&counter| number.sequence() < counter)
        })
}

use crate::units::player_objects::EeRtsUnitBucket;

/// Resolve the head once, then follow generational links with no additional
/// world accesses. The following bucket can be linked directly to this one.
pub fn find_bucket_unit(units: &crate::world::unit::Units, bucket: EeRtsUnitBucket, wanted: u32) -> Option<UnitHandle> {
    let mut current = units.get_by_handle(bucket.first);
    for _ in 0..bucket.count {
        let Some(unit) = current else { break };
        if unit.rts.unit_id == wanted {
            return unit.key();
        }
        current = unit.rts.next.and_then(|id| units.get(id));
    }
    None
}

/// Resolve the requested link and any bookkeeping fields in one borrowed arena.
/// No reference to a player or unit survives the next virtual call.
pub(crate) enum UnitQuery {
    /// A saved ID may have no live bucket entry. Let the caller check
    /// alternate owners (such as the ghost list) in the same World.
    WorldId(u32),
    /// Require the bucket entry itself to be complex without following its complex_unit link.
    WorldComplex(u32),
    Pending {
        player: Option<PlayerHandle>,
        index: usize,
    },
    Previous(UnitHandle),
    ById {
        player: Option<PlayerHandle>,
        id: u32,
    },
}

impl UnitQuery {
    pub(crate) fn resolve(&self, world: &crate::World) -> Option<UnitHandle> {
        let units = world.units();
        match *self {
            Self::WorldId(id) => super::uu_cases::world_unit_in(world, id),
            Self::WorldComplex(id) => {
                let handle = super::uu_cases::world_unit_in(world, id)?;
                let kind = units.get_by_handle(handle)?.rts.object_kind;
                kind.is_complex().then_some(handle)
            }
            Self::Pending { player, index } => pending_at(world.player_by_handle(player)?, index),
            Self::Previous(handle) => units.key_of(units.get_by_handle(handle)?.rts.previous?),
            Self::ById { player, id } => {
                let slot = world.player_by_handle(player)?.buckets[id as usize & 0x7f];
                find_bucket_unit(units, slot, id)
            }
        }
    }

    pub(crate) fn read_in<R>(
        self,
        world: &crate::World,
        project: impl FnOnce(&crate::World, UnitHandle) -> R,
    ) -> Option<R> {
        self.resolve(world).map(|handle| project(world, handle))
    }
}

/// The icon bar's refresh when the local player's active group holds the unit or its passenger.
pub(crate) fn selected_panel_in(
    world: &crate::World,
    unit: UnitHandle,
    passenger: Option<UnitHandle>,
) -> Option<crate::world::ui_posts::IconRefresh> {
    let owner = world.units().get_by_handle(unit)?.rts.player?;
    let local = crate::world::WorldView::from_world(world)?.current_player()?.key();
    if world.player_key(owner) != Some(local) {
        return None;
    }
    let group = world.player_by_handle(local)?.objects.active_group;
    let members = &world.groups().get(group)?.units;
    [Some(unit), passenger]
        .into_iter()
        .flatten()
        .any(|unit| members.contains(&unit))
        .then(crate::world::ui_posts::IconRefresh::new)
}

pub(super) fn counts_death(world: &crate::World, unit: UnitHandle) -> bool {
    crate::world::UnitView::from_world_handle(world, unit)
        .and_then(|u| u.complex_unit_in(world))
        .is_some_and(|complex| crate::app::active::swap_kind(world, complex.key()) != 3)
}

#[cfg(test)]
pub(super) fn unit_record(world: &crate::World, unit: UnitHandle) -> Option<(UnitHandle, EeUnitsPlayerUnit)> {
    Some((unit, crate::units::player_views::unit_info(world, unit)))
}

/// Look up the player's unit in an existing simulation snapshot.
pub fn player_unit_in(world: &crate::World, player: PlayerHandle, id: u32) -> Option<&crate::world::unit::Unit> {
    let handle = UnitQuery::ById { player: Some(player), id }.resolve(world)?;
    world.units().get_by_handle(handle)
}

fn pending_at(player: &crate::world::Player, index: usize) -> Option<UnitHandle> {
    player.lists.as_deref()?.pending.get(index).copied()
}

/// The pending unit at `index`, which moves behind it.
pub(super) fn next_pending(player: &crate::world::Player, index: &mut usize) -> Option<UnitHandle> {
    let unit = pending_at(player, *index)?;
    *index += 1;
    Some(unit)
}

pub fn pending_unit(world: &crate::World, player: PlayerHandle, index: usize) -> Option<UnitHandle> {
    UnitQuery::Pending { player: Some(player), index }.resolve(world)
}

/// Loading a unit's media may have replaced or removed it. Queue the
/// entry currently at that index, without holding a borrow over the load.
pub struct EditorPending {
    pub player: PlayerHandle,
    pub index: usize,
}

impl EditorPending {
    pub fn queue_in(self, w: &mut crate::World) {
        if let Some(unit) = pending_unit(w, self.player, self.index) {
            super::placement::Change::Queue(None).apply_in(w, Some(unit));
        }
    }
}

/// Resume after the previous slot owner has been released. New players
/// inherit the scenario epochs unless their tree came from a save.
/// Replacements keep their existing range and pass no scenario epochs.
pub struct PlayerStartup {
    tree: crate::tech::nodes::BoundTree,
    epochs: Option<(i32, i32)>,
    pending: PendingPlacements,
    after_effects: Option<UnitHandle>,
}

impl PlayerStartup {
    pub fn new(player: PlayerHandle, tree: crate::tech::nodes::BoundTree, epochs: Option<(i32, i32)>) -> Self {
        Self { tree, epochs, pending: PendingPlacements::new(player), after_effects: None }
    }

    /// Run area effects for the returned unit before resuming. Those
    /// callbacks can append pending units or change the player's epoch.
    pub fn resume_in(&mut self, world: &mut crate::World, map: Option<MapHandle>, effects: bool) -> Option<UnitHandle> {
        if let Some((start, end)) = self.epochs.take() {
            self.tree.initialize_range(world, start, end);
        }
        if let Some(unit) = self.after_effects.take() {
            super::placement::queue_in(world, Some(unit), None);
        }
        self.after_effects = self.pending.queue_in(world, map, effects);
        self.after_effects
    }

    /// Replay research after pending units, map restrictions and fog.
    pub fn apply_saved(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        loading_saved_game: bool,
        sim_world: &mut crate::World,
    ) {
        self.tree.walk_in(owner).apply_saved_state(loading_saved_game, true, sim_world);
    }
}

/// Each placement can append to the player's list. Keep only its owner
/// and position between callbacks, never the list or a world borrow.
pub struct PendingPlacements {
    player: PlayerHandle,
    index: usize,
}

#[derive(Debug, PartialEq)]
struct PendingPlacement {
    unit: UnitHandle,
    linked: bool,
}

impl PendingPlacements {
    pub fn new(player: PlayerHandle) -> Self {
        Self { player, index: 0 }
    }

    /// Update tiles on the supplied map and retain each queued unit. Stop
    /// before queuing any linked unit that needs area effects. The caller
    /// runs those effects and queues that unit before resuming the walk.
    pub fn queue_in(&mut self, w: &mut crate::World, map: Option<MapHandle>, effects: bool) -> Option<UnitHandle> {
        while let Some(next) = self.next_in(w, map) {
            if effects && next.linked {
                return Some(next.unit);
            }
            super::placement::Change::Queue(None).apply_in(w, Some(next.unit));
        }
        None
    }

    fn next_in(&mut self, w: &mut crate::World, map: Option<MapHandle>) -> Option<PendingPlacement> {
        let player = w.player_by_handle(self.player).filter(|p| p.lists.is_some()).expect("live player for mLists");
        let unit = next_pending(player, &mut self.index)?;
        let linked = update_tile_in(w, unit, map);
        Some(PendingPlacement { unit, linked })
    }
}

/// Terrain projection, tile coordinates, and the tile link belong to the
/// same map. The camera object never needs the editor's scratch registers.
struct CameraPlacement {
    unit: UnitHandle,
    map: Option<MapHandle>,
    point: ee_base::math::types::Ge3DPoint,
}

impl CameraPlacement {
    fn place(self, w: &mut crate::World) {
        let tile = w.map_by_handle(self.map).expect("editor map").terrain.closest_tile_to_point(self.point);
        let fields = &mut w.units_mut().get_by_handle_mut(self.unit).expect("editor camera").rts;
        fields.tile_xy = Some(tile.into());
        update_tile_in(w, self.unit, self.map);
    }
}

#[cfg(not(test))]
pub fn place_editor_camera(
    world: &mut crate::World,
    unit: UnitHandle,
    map: Option<MapHandle>,
    point: ee_base::math::types::Ge3DPoint,
) {
    CameraPlacement { unit, map, point }.place(world);
}

pub(super) fn update_tile_in(w: &mut crate::World, unit: UnitHandle, map: Option<MapHandle>) -> bool {
    let map = w.map_by_handle(map);
    let at = w.units().get_by_handle(unit).expect("live unit").rts.tile_xy;
    // A unit beside the map is off it.
    let found = at.filter(|&[x, y]| map.and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))).is_some());
    let fields = &mut w.units_mut().get_by_handle_mut(unit).expect("live unit").rts;
    fields.tile = found.map(|[x, y]| crate::ids::TilePos::new(x as u16, y as u16));
    fields.tile_xy = found;
    fields.tile_node.is_some()
}

/// KillUnit records every forced kill and queues an ordinary kill once. Resolve
/// both records in one world so deletion cannot leave an orphan queue entry.
#[cfg(not(test))]
pub fn kill_unit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: impl Into<Roster>,
    unit: UnitHandle,
    force: bool,
    sim_world: &mut crate::World,
) {
    RosterEdit::Kill(force).run(owner, player, unit, sim_world);
}

pub(crate) fn queue_kill_in(
    world: &mut crate::World,
    player: impl Into<Roster>,
    unit: UnitHandle,
    force: bool,
) -> Option<()> {
    let key = world.units().id_of_handle(unit)?;
    queue_kill_key(world, player, key, force)
}

pub(super) fn queue_kill_key(
    world: &mut crate::World,
    player: impl Into<Roster>,
    key: crate::ids::UnitId,
    force: bool,
) -> Option<()> {
    let player = player.into().resolve_key(world);
    world.player_by_handle(player)?.lists.as_deref()?;
    let unit = world.units_mut().get_mut(key)?;
    if !unit.rts.is_queued_for_delete || force {
        unit.rts.is_queued_for_delete = true;
        let handle = unit.key()?;
        world.player_by_handle_mut(player)?.lists.as_deref_mut()?.killed.push(handle);
    }
    Some(())
}

/// Kill callbacks may change the live list. The reverse walk keeps its
/// original upper bound and only releases a unit after queueing deletion.
pub(super) struct StrandedCleanup {
    player: PlayerHandle,
    walk: super::player_body::ListWalk,
    killed: Option<UnitHandle>,
}

pub(super) enum StrandedAction {
    Kill(super::unit_calls::LifecycleUnit),
    Release(super::cu_records::FinalRelease),
}

impl StrandedCleanup {
    pub(super) fn new(player: PlayerHandle) -> Self {
        Self { player, walk: super::player_body::ListWalk::Backward(None), killed: None }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<StrandedAction> {
        if let Some(unit) = self.killed.take() {
            queue_kill_in(world, self.player, unit, false);
            if let Some(last) = super::cu_records::FinalRelease::take(world, Some(unit)) {
                return Some(StrandedAction::Release(last));
            }
        }
        let lists = world
            .player_by_handle_mut(self.player)
            .and_then(|p| p.lists.as_deref_mut())
            .expect("live player for mLists");
        if let Some(unit) = self.walk.next(&lists.stranded) {
            self.killed = Some(unit);
            let unit = super::unit_calls::LifecycleUnit::read(unit, world.units().get_by_handle(unit));
            return Some(StrandedAction::Kill(unit));
        }
        // The individual releases above already consumed the list's holders.
        lists.stranded.clear();
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PendingPass {
    Add { release: bool },
    Release,
}

/// No list borrow crosses a sight, placement, or final-release callback.
/// Additions made during either pass participate in that pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PendingCursor {
    pass: PendingPass,
    index: usize,
    pub(super) keep_id: bool,
    paid_site: Option<UnitHandle>,
}
impl PendingCursor {
    pub(super) fn new(pass: PendingPass, keep_id: bool) -> Self {
        Self { pass, index: 0, keep_id, paid_site: None }
    }
    pub(super) fn construction(paid_site: Option<UnitHandle>) -> Self {
        Self { paid_site, ..Self::new(PendingPass::Add { release: true }, false) }
    }
    pub(super) fn next(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<(PendingPass, UnitHandle)> {
        // Payment may move or replace the complex unit. Resolve it after
        // payment, once, before any registration or sight callback.
        if let Some(unit) = self.paid_site.take() {
            super::step::UnitStep::for_tick(world, unit).pay_placed_site();
        }
        let pl = world.player_by_handle_mut(player)?;
        loop {
            if self.index == 0 {
                if let Some(groups) = pl.group_lists.as_mut() {
                    match self.pass {
                        PendingPass::Add { .. } => groups.start_pending(),
                        PendingPass::Release => groups.pending.clear(),
                    }
                }
            }
            if let Some(unit) = next_pending(pl, &mut self.index) {
                return Some((self.pass, unit));
            }
            match self.pass {
                PendingPass::Add { release: true } => {
                    self.pass = PendingPass::Release;
                    self.index = 0;
                }
                PendingPass::Add { release: false } => return None,
                PendingPass::Release => {
                    if let Some(lists) = pl.lists.as_deref_mut() {
                        lists.pending.clear();
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub fn add_pending_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    keep_id: bool,
    release: bool,
    sim_world: &mut crate::World,
) {
    super::player_roster::pending_units(
        owner,
        player,
        PendingCursor::new(PendingPass::Add { release }, keep_id),
        sim_world,
    );
}

#[cfg(not(test))]
pub fn release_pending_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    super::player_roster::pending_units(owner, player, PendingCursor::new(PendingPass::Release, false), sim_world);
}

/// RTSPlayer::GetChecksum writes the name before the two fixed tags.
pub(super) fn checksum(pl: &crate::world::Player, out: &mut ee_base::error::checksum::ErrorChecksum) {
    let fields = &pl.rts;
    let value = fields.player_id.wrapping_mul(10).wrapping_add(fields.unit_count).wrapping_add(fields.next_unique_id);
    let name = &pl.names.name;
    out.add_wide((!name.is_null()).then(|| name.bytes()), name.checksum());
    out.add(b"RTSPlayer-HashChecksum", 0);
    out.add(b"RTSPlayer", value);
}

/// Resolve the header slot or staged player, then follow generational links
/// in the same world. No borrowed unit escapes into the next callback.
#[derive(Clone, Copy)]
pub enum Roster {
    Current,
    /// Follow the unit's player slot at the point of the query or edit.
    OwnerOf(Option<UnitHandle>),
    Player(Option<PlayerHandle>),
    Slot(usize),
}

struct UnitList {
    source: Roster,
    complex: bool,
}

impl super::player::PlayerQuery for UnitList {
    type Output = Vec<UnitHandle>;
    fn read(self, w: &crate::World, _: Option<PlayerHandle>) -> Self::Output {
        let player = match self.source {
            Roster::Current => crate::world::WorldView::from_world(w).and_then(|w| w.current_player()),
            Roster::Player(_) | Roster::OwnerOf(_) => {
                w.player_by_handle(self.source.resolve_key(w)).map(crate::world::PlayerView::from_player)
            }
            Roster::Slot(slot) => super::rec::order_player(w, slot),
        };
        let Some(player) = player else { return Vec::new() };
        player
            .units_in(w)
            .filter_map(|u| if self.complex { u.complex_unit_in(w).map(|u| u.key()) } else { Some(u.key()) })
            .collect()
    }
}

impl From<Option<PlayerHandle>> for Roster {
    fn from(player: Option<PlayerHandle>) -> Self {
        Self::Player(player)
    }
}

impl From<PlayerHandle> for Roster {
    fn from(player: PlayerHandle) -> Self {
        Self::Player(Some(player))
    }
}

impl Roster {
    /// Resolve the published header first. A staged player can occupy the
    /// header slot while the installed arena still refers to another player.
    pub(crate) fn resolve_key(self, world: &crate::World) -> Option<PlayerHandle> {
        match self {
            Self::Current => {
                crate::world::WorldView::from_world(world).and_then(|w| w.current_player()).map(|p| p.key())
            }
            Self::Player(handle) => handle,
            Self::OwnerOf(unit) => {
                world.units().get_by_handle(unit).and_then(|u| u.rts.player).and_then(|id| world.player_key(id))
            }
            Self::Slot(index) => super::rec::order_player(world, index).map(|p| p.key()),
        }
    }

    pub fn handles_in(self, world: &crate::World, complex: bool) -> Vec<UnitHandle> {
        use super::player::PlayerQuery;
        UnitList { source: self, complex }.read(world, None)
    }
}

/// Split the limit before recounting. The RTS roster excludes player zero
/// and can contain staged players that do not yet own an installed slot.
pub fn update_population_limit(
    world: &mut crate::World,
    players: &[PlayerHandle],
    total: i32,
    limit: &mut i32,
    recount: bool,
) {
    let active =
        players.iter().filter_map(|&handle| world.player_by_handle(handle)).filter(|p| p.is_active()).count() as u32;
    *limit = (total as u32).checked_div(active).map_or(0, |v| v as i32);
    if recount {
        RecountRoster(players).apply_in(world);
    }
}

#[derive(Default)]
struct Population {
    units: i32,
    end_of_game: i32,
    vital_buildings: i32,
}
impl Population {
    fn count(&mut self, u: &EeUnitsPlayerUnit, fortress: bool) {
        if u.hit_points <= 0 {
            return;
        }
        if !fortress {
            self.units = self.units.wrapping_add(u.population);
        }
        if u.vital && u.first_part && (!u.land_building || u.built) {
            self.end_of_game = self.end_of_game.wrapping_add(1);
        }
        if u.land_building && u.vital {
            self.vital_buildings = self.vital_buildings.wrapping_add(1);
        }
    }
    fn save(self, s: &mut EeUnitsPlayerSaved) {
        s.population_count = self.units;
        s.end_of_game_count = self.end_of_game;
        s.num_vital_buildings = self.vital_buildings;
    }
}

/// Each step starts after a callback, so it must read the current unit.
/// Steps that need no callback run through to the next decision in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Removal {
    Population { swapped: bool },
    Vital,
    Town,
    Herd,
    Counts,
    AreaEffects,
    Wall,
    Forest,
}

#[derive(Debug, PartialEq, Eq)]
enum RosterCall {
    Admit {
        complex: Option<UnitHandle>,
        foundation: bool,
    },
    Wonder(UnitHandle),
    Camouflage,
    Town(UnitHandle),
    Herd(UnitHandle),
    Account {
        site: Option<UnitHandle>,
    },
    #[cfg(test)]
    Recompute,
    Wall,
    Forest,
}

struct RemovalFacts {
    unit: EeUnitsPlayerUnit,
    wonder: bool,
    hero: bool,
    clearing: bool,
    update_forest: bool,
}

impl Removal {
    #[cfg(test)]
    fn advance(self, world: &mut crate::World, player: PlayerHandle, unit: UnitHandle) -> Option<RosterCall> {
        let u = super::player_views::unit_info(world, unit);
        self.prepare(world, Some(player), unit, u)
    }

    fn prepare(
        self,
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        unit: UnitHandle,
        u: EeUnitsPlayerUnit,
    ) -> Option<RosterCall> {
        use super::player::PlayerQuery;
        if matches!(self, Self::Population { swapped: false }) {
            world.shared.log.unit_lost(world, player, unit);
        }
        let state = crate::world::WorldView::from_world(world);
        let info = RemovalFacts {
            unit: u,
            wonder: matches!(self, Self::Population { .. })
                && u.complex.is_some()
                && super::player::RemovedWonder(unit).read(world, player),
            hero: self == Self::Counts
                && u.complex.is_some()
                && super::player_views::unit_info(world, u.complex).ai_kind == AiKind::HERO,
            clearing: state.as_ref().is_some_and(|v| v.clearing()),
            update_forest: state.map_or_else(
                || u.tree && super::rec::standalone_orders(world) && super::rec::order_terrain(world).is_some(),
                |v| v.game_screen_active(),
            ),
        };
        let step = if self == Self::AreaEffects {
            if u.unit_type == known::unit::B_HOUSE {
                super::uu_body::mark_generated(world, player);
            }
            Self::Wall
        } else {
            self
        };
        let pl = world.player_by_handle_mut(player)?;
        let call = step.decide(info, &mut pl.saved, &mut pl.fields);
        #[cfg(not(test))]
        if call == Some(RosterCall::Forest) {
            // The wall callback can replace the tree. Clear its stock before
            // checking for another source of wood on the same tile.
            if let Some(tree) = super::rec::unit_mut_in(world, unit) {
                tree.unit.resource_amount = 0;
            }
            crate::astar::cm_passes::remove_player_forest_tile(world, Some(unit));
            return None;
        }
        call
    }

    fn decide(
        mut self,
        facts: RemovalFacts,
        saved: &mut EeUnitsPlayerSaved,
        fields: &mut EeUnitsPlayerFields,
    ) -> Option<RosterCall> {
        let u = facts.unit;
        loop {
            self = match self {
                Self::Population { .. } => {
                    saved.population_count = saved.population_count.wrapping_sub(u.population);
                    if u.land_building && u.complex.is_some() && !u.built {
                        // Unfinished buildings have no wonder or vital count.
                        Self::Town
                    } else {
                        if u.vital && (u.complex.is_none() || u.first_part) {
                            saved.end_of_game_count = saved.end_of_game_count.wrapping_sub(1);
                        }
                        if let Some(complex) = u.complex.filter(|_| facts.wonder) {
                            return Some(RosterCall::Wonder(complex));
                        }
                        Self::Vital
                    }
                }
                Self::Vital => {
                    if u.land_building && u.vital {
                        saved.num_vital_buildings = saved.num_vital_buildings.wrapping_sub(1);
                        if saved.num_vital_buildings == 0 {
                            return Some(RosterCall::Camouflage);
                        }
                    }
                    Self::Town
                }
                Self::Town => {
                    if let Some(complex) = u.complex.filter(|_| !facts.clearing) {
                        return Some(RosterCall::Town(complex));
                    }
                    Self::Herd
                }
                Self::Herd => {
                    if let Some(complex) = u.complex {
                        return Some(RosterCall::Herd(complex));
                    }
                    Self::Counts
                }
                Self::Counts => {
                    // Complex units always cross the herd boundary before this step.
                    if facts.hero && fields.num_heroes > 0 {
                        fields.num_heroes -= 1;
                    }
                    if u.unit_type == known::unit::B_TELEPORTER {
                        fields.num_teleporters = fields.num_teleporters.wrapping_sub(1);
                    }
                    let site = u.complex.filter(|_| u.wall && u.on_tile && !u.built);
                    return Some(RosterCall::Account { site });
                }
                Self::AreaEffects => {
                    #[cfg(test)]
                    if u.unit_type == known::unit::B_HOUSE {
                        return Some(RosterCall::Recompute);
                    }
                    Self::Wall
                }
                Self::Wall => {
                    return (!facts.clearing
                        && (u.blocks_tile || u.category == Some(EEUnitCategory::kUnitCategoryGate)))
                    .then_some(RosterCall::Wall)
                }
                Self::Forest => return (u.tree && facts.update_forest).then_some(RosterCall::Forest),
            };
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct HeroCounts {
    living: i32,
    in_production: i32,
    teleporters: i32,
}

impl HeroCounts {
    fn add(&mut self, unit_type: ClassId, ai_kind: AiKind, orders: impl Iterator<Item = bool>) {
        self.living = self.living.wrapping_add(i32::from(ai_kind == AiKind::HERO));
        self.teleporters = self.teleporters.wrapping_add(i32::from(unit_type == known::unit::B_TELEPORTER));
        for hero in orders {
            self.in_production = self.in_production.wrapping_add(i32::from(hero));
        }
    }
}

pub(super) struct HeroTotal {
    pub(super) living: bool,
    pub(super) orders: bool,
}
impl HeroTotal {
    fn count(self, f: &EeUnitsPlayerFields) -> i32 {
        let mut count = if self.living { f.num_heroes } else { 0 };
        if self.orders {
            count = count.wrapping_add(f.num_heroes_in_production);
        }
        count
    }
}
impl super::player::PlayerQuery for HeroTotal {
    type Output = i32;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> i32 {
        self.count(&world.player_by_handle(player).expect("hero owner").fields)
    }
}

pub(super) struct RecountHeroes(pub(super) PlayerHandle);
impl PlayerMutation for RecountHeroes {
    type Output = ();
    fn apply_in(self, w: &mut crate::World) {
        let counts = HeroCounts::scan(w, self.0);
        counts.save(&mut w.player_by_handle_mut(self.0).expect("roster player").fields);
    }
}

impl HeroCounts {
    fn save(self, f: &mut EeUnitsPlayerFields) {
        f.num_heroes = self.living;
        f.num_heroes_in_production = self.in_production;
        f.num_teleporters = self.teleporters;
    }

    fn scan(w: &crate::World, player: PlayerHandle) -> Self {
        use super::player::PlayerQuery;
        let mut counts = HeroCounts::default();
        let Some(owner) = w.player_by_handle(player) else {
            return counts;
        };
        let tree = owner.objects.technologies;
        let store = w.tech();
        let makes_hero = |tech: TechnologyId| {
            let Some(node) = tree.and_then(|id| store.tree_get(id, tech)).and_then(|id| store.node_data(id)) else {
                return false;
            };
            ClassId::from_record(node.fields.unit_class)
                .filter(|&class| class != ClassId::new(0))
                .and_then(|class| super::player_upgrades::ClassAt(class).read(w, Some(player)))
                .is_some_and(|c| c.hero)
        };
        for source in crate::world::PlayerView::from_player(owner).units_in(w) {
            let Some(unit) = source.complex_unit_in(w) else {
                continue;
            };
            if unit.hit_points() <= 0 {
                continue;
            }
            let fields = unit.complex_fields();
            let orders = fields
                .current_research
                .into_iter()
                .chain(fields.build_queue.iter().rev().map(|entry| entry.technology));
            counts.add(
                source.class_in(w).map(|c| c.unit_type()).unwrap_or_default(),
                unit.class_in(w).map_or(AiKind::NONE, |c| c.ai_kind()),
                orders.map(makes_hero),
            );
        }
        counts
    }
}

/// The limit has already been published. Population reads no host data
/// and calls no player methods, so the whole roster can be recounted in
/// slot order without releasing the world between a scan and its writes.
pub(super) struct RecountRoster<'a>(pub(super) &'a [PlayerHandle]);

impl PlayerMutation for RecountRoster<'_> {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        for &handle in self.0 {
            let count = Population::scan(world, handle);
            let player = world.player_by_handle_mut(handle).expect("roster player");
            count.save(&mut player.saved);
        }
    }
}

impl Population {
    fn scan(w: &crate::World, player: PlayerHandle) -> Self {
        let mut result = Population::default();
        let Some(p) = w.player_by_handle(player) else {
            return result;
        };
        if p.objects.last_unit.is_none() {
            return result;
        }
        let units = w.units();
        let mut link = units.id_of_handle(p.objects.first_unit);
        // As in NextComplexUnit, skip non-complex units and continue from
        // the resolved complex unit, which can differ from the source.
        while let Some(unit) = link.and_then(|id| units.get(id)) {
            let Some(complex) = unit.unit.complex_unit.and_then(|id| units.get(id)) else {
                link = unit.rts.next;
                continue;
            };
            link = complex.rts.next;
            let info = crate::units::player_views::unit_info(w, complex.key());
            let fortress = units
                .get_by_handle(info.container)
                .and_then(|u| w.class(u.unit.unit_class?))
                .is_some_and(|class| class.fields.category == EEUnitCategory::kUnitCategoryFortress);
            result.count(&info, fortress);
        }
        result
    }
}

/// The producer may change the roster. Walk the current chain only until
/// the next draw, then resume from the attempted producer after its callback.
#[derive(Clone, Copy)]
struct NextProducer {
    pub previous: Option<UnitHandle>,
    pub producer: ClassId,
}
impl super::player::PlayerQuery for NextProducer {
    type Output = Option<UnitHandle>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let mut next = next_unit_in(world, player?, self.previous)?;
        while let Some(unit) = world.units().get_by_handle(next) {
            if unit
                .unit
                .unit_class
                .and_then(|id| world.class(id))
                .is_some_and(|class| class.fields.unit_type == self.producer)
            {
                return Some(next);
            }
            next = world.units().key_of(unit.rts.next?)?;
        }
        None
    }
}

pub(super) struct ImprovedUnits(pub ClassId);
impl super::player::PlayerQuery for ImprovedUnits {
    type Output = Vec<(UnitHandle, EeUnitsPlayerUnit)>;
    fn read(self, w: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let Some(p) = w.player_by_handle(player) else { return Vec::new() };
        crate::world::PlayerView::from_player(p)
            .units_in(w)
            .map(|u| (u.key(), crate::units::player_views::unit_info(w, u.key())))
            .filter(|(_, info)| info.unit_type == self.0)
            .collect()
    }
}

impl EeUnitsPlayerWonders {
    fn remove_power(&mut self, power: i32) {
        if let Some(i) = self.powers.iter().position(|&p| p == power) {
            self.powers.remove(i);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CapitolChange {
    Placed,
    Taken,
}

impl CapitolChange {
    fn count(self, saved: &mut EeUnitsPlayerSaved) -> bool {
        let count = &mut saved.num_capitols;
        match self {
            Self::Placed => {
                *count = count.wrapping_add(1);
                *count == 1
            }
            Self::Taken => {
                *count = count.wrapping_sub(1);
                *count == 0
            }
        }
    }

    fn permissions(self, obsolete: bool, mut allow: impl FnMut(TechnologyId, bool)) {
        match self {
            Self::Placed => {
                if !obsolete {
                    allow(known::tech::B_SETTLEMENT, true);
                }
                allow(known::tech::B_TOWN_CENTER, obsolete);
                allow(known::tech::B_CAPITOL, false);
            }
            Self::Taken => {
                allow(known::tech::B_CAPITOL, true);
                allow(if obsolete { known::tech::B_TOWN_CENTER } else { known::tech::B_SETTLEMENT }, false);
            }
        }
    }

    fn apply_permissions(self, world: &mut crate::World, player: Option<PlayerHandle>) {
        let Some(tree) = world.player_by_handle(player).and_then(|p| p.objects.technologies) else { return };
        let obsolete =
            world.tech().tree_get(tree, known::tech::B_SETTLEMENT).is_some_and(|n| world.tech().is_obsolete(n));
        self.permissions(obsolete, |id, allowed| {
            if let Some(node) = world.tech().tree_get(tree, id) {
                world.tech_mut().fields_mut(node).is_allowed = allowed;
            }
        });
    }

    fn needs_permissions(self, world: &mut crate::World, player: Option<PlayerHandle>, u: EeUnitsPlayerUnit) -> bool {
        use super::player::{CitizenContains, PlayerQuery};
        if self == Self::Placed && !u.land_building && u.vital && (u.complex.is_none() || u.first_part) {
            let saved = &mut world.player_by_handle_mut(player).expect("placed unit owner").saved;
            saved.end_of_game_count = saved.end_of_game_count.wrapping_add(1);
        }
        if !CitizenContains(u.unit_type).read(world, player) {
            return false;
        }
        let saved = &mut world.player_by_handle_mut(player).expect("capitol owner").saved;
        self.count(saved) && (self == Self::Taken || !world.shared.shutting_down())
    }
}

/// The last membership edit also accounts for the capitol when no site
/// needs removing. Keep its unit facts live through the area-effect check.
#[derive(Clone, Copy)]
enum RosterEdit {
    Kill(bool),
    Place,
    #[cfg(not(test))]
    Register,
    #[cfg(not(test))]
    Clear,
    #[cfg(not(test))]
    Released,
    Remove(Removal),
    Account(CapitolChange),
}

enum RosterResult {
    #[cfg(not(test))]
    Pulse {
        player: Option<PlayerHandle>,
        camouflage: bool,
    },
    #[cfg(not(test))]
    Move(super::player_rest::game::Displacement),
    #[cfg(not(test))]
    Release(super::cu_records::FinalRelease),
    Wonder(wonders::Pause),
    Site(super::cu_records::FinalRelease),
    Next(Option<RosterCall>),
}
impl super::step::UnitStep<'_> {
    fn roster_info(&self) -> EeUnitsPlayerUnit {
        self.key
            .and_then(|key| crate::world::UnitView::from_world_id(self.world, key))
            .map(|view| super::player_views::unit_info_from(self.world, view))
            .unwrap_or_default()
    }
}

fn count_placed(f: &mut EeUnitsPlayerFields, u: EeUnitsPlayerUnit) {
    if u.ai_kind == AiKind::HERO {
        f.num_heroes = f.num_heroes.wrapping_add(1);
    }
    if u.unit_type == known::unit::B_TELEPORTER {
        f.num_teleporters = f.num_teleporters.wrapping_add(1);
    }
}

/// Foundation placement defers town membership until completion. Both
/// callbacks must admit the same running roster so that completing the
/// building updates the town hull and its patrol points in standalone play.
#[derive(Debug, PartialEq, Eq)]
enum PlacementWork {
    Skip,
    WallsOnly,
    Roster,
}

fn placement_work(world: &crate::World, player: Option<PlayerHandle>) -> PlacementWork {
    use super::player::PlayerQuery;
    let state = super::player::CurrentPlay.read(world, player);
    if state.loading {
        PlacementWork::Skip
    } else if state.game_screen
        || (super::rec::standalone_orders(world) && world.player_by_handle(player).is_some_and(|p| p.lists.is_some()))
    {
        PlacementWork::Roster
    } else if crate::astar::cm_unit::installed_sectors(world) {
        PlacementWork::WallsOnly
    } else {
        PlacementWork::Skip
    }
}

fn note_placement(step: super::step::UnitStep<'_>, player: Option<PlayerHandle>) -> Option<(Option<UnitHandle>, bool)> {
    match placement_work(step.world, player) {
        PlacementWork::Skip => return None,
        PlacementWork::WallsOnly => return Some((None, false)),
        PlacementWork::Roster => {}
    }
    let u = step.roster_info();
    let foundation = step
        .key
        .and_then(|key| step.world.units().get(key))
        .and_then(|row| step.world.units().get(row.unit.complex_unit?))
        .is_some_and(|part| part.complex.is_foundation);
    if u.complex.is_some() && (u.ai_kind == AiKind::HERO || u.unit_type == known::unit::B_TELEPORTER) {
        count_placed(&mut step.world.player_by_handle_mut(player).expect("placement owner").fields, u);
    }
    Some((u.complex, foundation))
}

/// Placement skips a foundation. Completion updates gates immediately.
/// Decide before opening a CNTQ record, on the same view as the footprint.
pub(crate) enum WallUpdate {
    Placed,
    Completed,
    Explicit(bool),
}
impl WallUpdate {
    pub(crate) fn timing(self, world: &crate::World, unit: UnitHandle) -> Option<bool> {
        if let Self::Explicit(now) = self {
            return Some(now);
        }
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        if matches!(self, Self::Placed)
            && view.complex_unit_in(world).is_some_and(|part| part.complex_fields().is_foundation)
        {
            return None;
        }
        let class = view.class_in(world)?;
        let gate = class.category() == EEUnitCategory::kUnitCategoryGate;
        (class.blocks_tile() || gate).then_some(matches!(self, Self::Completed) && gate)
    }
}

fn completed_vital(saved: &mut EeUnitsPlayerSaved, u: EeUnitsPlayerUnit) -> bool {
    if !u.land_building || !u.vital {
        return false;
    }
    if u.first_part {
        saved.end_of_game_count = saved.end_of_game_count.wrapping_add(1);
    }
    saved.num_vital_buildings = saved.num_vital_buildings.wrapping_add(1);
    saved.num_vital_buildings == 1
}

/// Complete wonder callbacks before counting a vital building. The last
/// callback may have changed its owner or class.
fn register_completion(
    step: &mut super::step::UnitStep<'_>,
    player: Option<PlayerHandle>,
    pending: Option<wonders::Pending>,
) -> std::ops::ControlFlow<(ClassId, bool), wonders::Pause> {
    use super::player::PlayerQuery;
    use std::ops::ControlFlow::{Break, Continue};
    let power = pending.or_else(|| {
        let recipient = super::player::CompletedWonder(step.handle).read(step.world, player)?;
        Some(wonders::Pending::added(recipient, step.handle?, false))
    });
    if let Some(call) = power.and_then(|power| power.advance(step.world)) {
        return Continue(call);
    }
    let u = step.roster_info();
    let first = u.land_building
        && u.vital
        && completed_vital(&mut step.world.player_by_handle_mut(player).expect("completion owner").saved, u);
    Break((u.unit_type, first))
}

/// Registration, clearance and demolition may each suspend for a callback.
/// No unit or player reference survives the callback.
struct RosterWalk {
    edit: RosterEdit,
    pending: Option<wonders::Pending>,
    #[cfg(not(test))]
    clearance: super::player_rest::game::BuildingClearance,
}
impl RosterWalk {
    fn advance(&mut self, world: &mut crate::World, roster: Roster, unit: UnitHandle) -> RosterResult {
        use RosterEdit::*;
        let player = roster.resolve_key(world);
        if let Kill(force) = self.edit {
            queue_kill_in(world, player, unit, force);
            return RosterResult::Next(None);
        }
        let step = super::step::UnitStep::for_tick(world, unit);
        if matches!(self.edit, Place) {
            return RosterResult::Next(
                note_placement(step, player).map(|(complex, foundation)| RosterCall::Admit { complex, foundation }),
            );
        }
        #[cfg(not(test))]
        if matches!(self.edit, Register | Clear | Released) {
            return self.complete(step, player);
        }
        if let Some(call) = self.pending.take().and_then(|power| power.advance(step.world)) {
            return RosterResult::Wonder(call);
        }
        self.edit.apply(step, player)
    }

    #[cfg(not(test))]
    fn complete(&mut self, mut step: super::step::UnitStep<'_>, player: Option<PlayerHandle>) -> RosterResult {
        use std::ops::ControlFlow::{Break, Continue};
        use RosterEdit::*;
        if matches!(self.edit, Register) {
            let (kind, first) = match register_completion(&mut step, player, self.pending.take()) {
                Continue(call) => return RosterResult::Wonder(call),
                Break(result) => result,
            };
            self.edit = Clear;
            if first || matches!(kind, known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL) {
                return RosterResult::Pulse { player, camouflage: first };
            }
        }
        if matches!(self.edit, Clear) {
            if let Some(movement) = self.clearance.advance(&mut step) {
                return RosterResult::Move(movement);
            }
            // A movement callback may have replaced the building.
            let unit = step.roster_info();
            if unit.unit_type == known::unit::B_HOUSE {
                super::uu_body::mark_generated(step.world, player);
            }
            if unit.wall {
                if let Some(last) = player
                    .zip(step.handle)
                    .and_then(|(player, unit)| super::player_lists::remove_site(step.world, player, unit))
                {
                    self.edit = Released;
                    return RosterResult::Release(last);
                }
            }
        }
        let complex = match placement_work(step.world, player) {
            PlacementWork::Skip => return RosterResult::Next(None),
            PlacementWork::WallsOnly => None,
            PlacementWork::Roster => step.handle,
        };
        RosterResult::Next(Some(RosterCall::Admit { complex, foundation: false }))
    }
}

impl RosterEdit {
    fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: impl Into<Roster>,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<RosterCall> {
        let player = player.into();
        let mut walk = RosterWalk {
            edit: self,
            pending: None,
            #[cfg(not(test))]
            clearance: Default::default(),
        };
        loop {
            match owner.update_in(sim_world, |world| walk.advance(world, player, unit)) {
                #[cfg(not(test))]
                RosterResult::Pulse { player, camouflage } => {
                    let mut changes = super::player::refs_of(owner, player).expect("completion owner");
                    if camouflage {
                        changes.camouflage(true, sim_world);
                    }
                    changes.pulse(unit, sim_world);
                }
                #[cfg(not(test))]
                RosterResult::Move(movement) => movement.run(owner, sim_world),
                #[cfg(not(test))]
                RosterResult::Release(last) => last.finish(owner, sim_world),
                RosterResult::Next(next) => return next,
                RosterResult::Wonder(call) => {
                    walk.pending = Some(call.resume(owner, sim_world));
                    if matches!(walk.edit, Self::Remove(_)) {
                        walk.edit = Self::Remove(Removal::Vital);
                    }
                }
                RosterResult::Site(release) => {
                    #[cfg(test)]
                    panic!("site release for {:?} needs a game host", release.unit);
                    #[cfg(not(test))]
                    {
                        release.finish(owner, sim_world);
                        walk.edit = Self::Account(CapitolChange::Taken);
                    }
                }
            }
        }
    }

    fn apply(self, step: super::step::UnitStep<'_>, player: Option<PlayerHandle>) -> RosterResult {
        let info = step.roster_info();
        let world = &mut *step.world;
        let unit = step.handle.expect("a roster edit names its unit");
        let change = match self {
            Self::Remove(removal) => match removal.prepare(world, player, unit, info) {
                Some(RosterCall::Wonder(complex)) => {
                    if let Some(call) =
                        player.and_then(|player| wonders::Pending::removed(player, complex).advance(world))
                    {
                        return RosterResult::Wonder(call);
                    }
                    return Self::Remove(Removal::Vital).apply(step, player);
                }
                Some(RosterCall::Account { site }) => {
                    if let Some(release) = site
                        .zip(player)
                        .and_then(|(unit, player)| super::player_lists::remove_site(world, player, unit))
                    {
                        return RosterResult::Site(release);
                    }
                    CapitolChange::Taken
                }
                next => return RosterResult::Next(next),
            },
            Self::Account(change) => change,
            _ => unreachable!("non-accounting roster edit"),
        };
        if change.needs_permissions(world, player, info) {
            crate::world::ui_posts::UiPost::RefreshGroup.queue(world);
            change.apply_permissions(world, player);
        }
        if change == CapitolChange::Taken {
            return RosterResult::Next(Removal::AreaEffects.prepare(world, player, unit, info));
        }
        if counts_death(world, unit) {
            let series = super::player_rest::death_series(world, unit);
            if series != 0 {
                super::player_stats::series(player, series).raise_in(world, 1);
            }
        }
        RosterResult::Next(None)
    }
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    /// unit `unit`'s record now
    #[cfg(test)]
    fn unit(&mut self, unit: UnitHandle) -> EeUnitsPlayerUnit {
        self.h.unit_info(unit)
    }
    #[cfg(test)]
    pub(crate) fn saved_ref<R>(&mut self, f: impl FnOnce(&EeUnitsPlayerSaved) -> R) -> R {
        match &self.backing {
            crate::units::player::PlayerBacking::World(handle) => self
                .h
                .live()
                .owner
                .inspect(|w| crate::units::player::with_player_in(w, *handle, |pl| f(&pl.saved)))
                .expect("player_units: player handle not in World"),
            #[cfg(test)]
            crate::units::player::PlayerBacking::Test { saved, .. } => f(&saved.borrow()),
            #[cfg(not(test))]
            crate::units::player::PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    #[cfg(test)]
    pub(crate) fn saved_mut<R>(&mut self, f: impl FnOnce(&mut EeUnitsPlayerSaved) -> R) -> R {
        match &self.backing {
            crate::units::player::PlayerBacking::World(handle) => self
                .h
                .live()
                .owner
                .update(|w| crate::units::player::with_player_mut_in(w, *handle, |pl| f(&mut pl.saved)))
                .expect("player_units: player handle not in World"),
            #[cfg(test)]
            crate::units::player::PlayerBacking::Test { saved, .. } => f(&mut saved.borrow_mut()),
            #[cfg(not(test))]
            crate::units::player::PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    #[cfg(test)]
    pub(crate) fn fields_mut<R>(&mut self, f: impl FnOnce(&mut EeUnitsPlayerFields) -> R) -> R {
        match &self.backing {
            crate::units::player::PlayerBacking::World(handle) => self
                .h
                .live()
                .owner
                .update(|w| crate::units::player::with_player_mut_in(w, *handle, |pl| f(&mut pl.fields)))
                .expect("player_units: player handle not in World"),
            #[cfg(test)]
            crate::units::player::PlayerBacking::Test { fields, .. } => f(&mut fields.borrow_mut()),
            #[cfg(not(test))]
            crate::units::player::PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    #[cfg(test)]
    pub(crate) fn wonders<R>(&mut self, f: impl FnOnce(&mut EeUnitsPlayerWonders) -> R) -> R {
        self.fields_mut(|fl| f(&mut fl.wonder_state))
    }
    /// the exploration power's pulse at a new town center or capitol
    #[cfg(test)]
    fn exploration_pulse(&mut self, unit: UnitHandle, unit_type: ClassId, sim_world: &mut crate::World) {
        if unit_type != known::unit::B_TOWN_CENTER && unit_type != known::unit::B_CAPITOL {
            return;
        }
        #[cfg(test)]
        if !self.h.civ_power(POWER_EXPLORATION) {
            return;
        }
        self.h.changes().pulse(unit, sim_world);
    }
    #[cfg(test)]
    fn is_wonder_node(&mut self, node: Option<crate::ids::TechNodeId>) -> bool {
        node.is_some() && self.h.node_info(node).kind == Some(EETechKind::kTechKindWonder)
    }

    fn account_unit(&mut self, unit: UnitHandle, change: CapitolChange, sim_world: &mut crate::World) {
        use super::player::PlayerBacking;
        match &self.backing {
            PlayerBacking::World(player) => {
                // The live removal pass handles its own accounting after site release.
                debug_assert!(change == CapitolChange::Placed);
                let _ = RosterEdit::Account(change).run(self.h.live().owner, *player, unit, sim_world);
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                let u = self.unit(unit);
                if change == CapitolChange::Placed
                    && !u.land_building
                    && u.vital
                    && (u.complex.is_none() || u.first_part)
                {
                    self.saved_mut(|s| s.end_of_game_count = s.end_of_game_count.wrapping_add(1));
                }
                if !self.h.citizen_contains(u.unit_type) || !self.saved_mut(|s| change.count(s)) {
                    return;
                }
                let state = self.h.play_state();
                if change == CapitolChange::Placed && state.shutdown {
                    return;
                }
                self.h.refresh_group();
                let obsolete = self.h.obsolete(known::tech::B_SETTLEMENT);
                change.permissions(obsolete, |id, allowed| self.h.allow(id, allowed));
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    /// `EEPlayer::AddUnit`: the population, `RTSPlayer::AddUnit`, the activation, the unit's technology made
    /// available for a moment (researched when the unit is built), `UnitPlaced`, the vital units, the capitols (the
    /// first one allows the settlement or town center and no further capitol) and the dead units' statistic.
    pub fn add_unit(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        x: UnitHandle,
        keep_id: bool,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        {
            let super::player::PlayerBacking::World(player) = &self.backing else { unreachable!() };
            super::player_roster::add_unit(owner, *player, x, keep_id, sim_world);
        }
        #[cfg(test)]
        let complex = {
            let u = self.unit(x);
            self.saved_mut(|s| s.population_count = s.population_count.wrapping_add(u.population));
            self.h.changes().register(x, keep_id);
            u.complex
        };
        #[cfg(test)]
        if let Some(complex) = complex.filter(|&complex| self.unit(complex).starts_active()) {
            self.h.changes().activate(complex);
        }
        self.finish_registration(owner, x, sim_world);
    }

    /// Registration, activation and the temporary technology grant are
    /// complete before placement accounting begins.
    pub(super) fn finish_registration(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        x: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        #[cfg(test)]
        self.h.unit_technology(owner, x);
        self.h.changes().placed(owner, x, sim_world);
        self.account_unit(x, CapitolChange::Placed, sim_world);
        #[cfg(test)]
        if self.h.counts_death(x) {
            self.h.changes().reset_deaths(x);
        }
    }

    /// `EEPlayer::UnitPlaced` (outside a load, on the game screen): the heroes and teleporters, the town and the
    /// herd, the exploration pulse, the walls.
    pub fn unit_placed(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        x: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        use super::player::PlayerBacking;
        let (complex, foundation) = match &self.backing {
            PlayerBacking::World(player) => {
                let Some(RosterCall::Admit { complex, foundation }) =
                    RosterEdit::Place.run(self.h.live().owner, *player, x, sim_world)
                else {
                    return;
                };
                (complex, foundation)
            }
            #[cfg(test)]
            PlayerBacking::Test { fields, .. } => {
                let state = self.h.play_state();
                if state.loading || !state.game_screen {
                    return;
                }
                let u = self.h.unit_info(x);
                if u.complex.is_some() {
                    count_placed(&mut fields.borrow_mut(), u);
                }
                (u.complex, u.complex.is_some() && self.h.foundation(x))
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        };
        if let Some(complex) = complex {
            if !foundation {
                self.h.changes().join_town(owner, complex, sim_world);
            }
            self.h.changes().join_herd(owner, complex, sim_world);
            #[cfg(not(test))]
            self.h.changes().pulse(x, sim_world);
            #[cfg(test)]
            {
                let unit_type = self.unit(x).unit_type;
                self.exploration_pulse(x, unit_type, sim_world);
            }
        }
        #[cfg(not(test))]
        {
            let unit = Some(x);
            crate::astar::cm_unit::update_wall(owner, unit, WallUpdate::Placed, sim_world);
            sim_world.unit_arrives(unit);
        }
        #[cfg(test)]
        if !self.h.foundation(x) {
            let u = self.unit(x);
            if u.blocks_tile || u.category == Some(EEUnitCategory::kUnitCategoryGate) {
                self.h.changes().wall(owner, x, false, sim_world);
            }
        }
    }

    /// `EEPlayer::UnitTaken`: the game log (unless swapped), the population, the vital units, the wonder, the vital
    /// buildings, the town, the herd, the heroes and teleporters, the construction site, the capitols (the last one
    /// allows a capitol again), the houses' area effects, the walls and the forest.
    pub fn unit_taken(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        x: UnitHandle,
        swapped: bool,
        sim_world: &mut crate::World,
    ) {
        use super::player::PlayerBacking;
        #[cfg(not(test))]
        sim_world.unit_leaves(x);
        let mut edit = RosterEdit::Remove(Removal::Population { swapped });
        loop {
            let call = match &self.backing {
                PlayerBacking::World(player) => edit.run(owner, *player, x, sim_world),
                #[cfg(test)]
                PlayerBacking::Test { saved, fields, .. } => {
                    let RosterEdit::Remove(step) = edit else { unreachable!() };
                    if matches!(step, Removal::Population { swapped: false }) {
                        self.h.changes().lost(x);
                    }
                    let unit = self.h.unit_info(x);
                    let state = self.h.play_state();
                    let wonder = matches!(step, Removal::Population { .. }) && unit.complex.is_some() && {
                        let node = self.h.unit_node(x);
                        node.is_some() && self.h.node_info(node).kind == Some(EETechKind::kTechKindWonder)
                    };
                    let hero = step == Removal::Counts
                        && unit.complex.is_some_and(|complex| self.h.unit_info(complex).ai_kind == AiKind::HERO);
                    let info =
                        RemovalFacts { unit, wonder, hero, clearing: state.clearing, update_forest: state.game_screen };
                    step.decide(info, &mut saved.borrow_mut(), &mut fields.borrow_mut())
                }
                #[cfg(not(test))]
                PlayerBacking::_Marker(_) => unreachable!(),
            };
            let Some(call) = call else { break };
            edit = RosterEdit::Remove(match call {
                RosterCall::Admit { .. } => unreachable!("placement while removing a unit"),
                #[cfg(test)]
                RosterCall::Wonder(complex) => {
                    self.remove_wonder(owner, complex, sim_world);
                    Removal::Vital
                }
                #[cfg(not(test))]
                RosterCall::Wonder(_) => unreachable!("wonder transitions are handled by the roster"),
                RosterCall::Camouflage => {
                    self.h.changes().camouflage(false, sim_world);
                    Removal::Town
                }
                RosterCall::Town(complex) => {
                    self.h.changes().leave_town(owner, complex, sim_world);
                    Removal::Herd
                }
                RosterCall::Herd(complex) => {
                    self.h.changes().leave_herd(owner, complex, sim_world);
                    Removal::Counts
                }
                #[cfg(not(test))]
                RosterCall::Account { .. } => unreachable!("site release is handled by the roster"),
                #[cfg(test)]
                RosterCall::Account { site } => {
                    if let Some(site) = site {
                        self.h.changes().remove_site(owner, site);
                    }
                    self.account_unit(x, CapitolChange::Taken, sim_world);
                    Removal::AreaEffects
                }
                #[cfg(test)]
                RosterCall::Recompute => {
                    self.h.changes().recompute();
                    Removal::Wall
                }
                RosterCall::Wall => {
                    self.h.changes().wall(owner, x, true, sim_world);
                    Removal::Forest
                }
                RosterCall::Forest => {
                    #[cfg(test)]
                    self.h.changes().remove_tree(owner, x);
                    break;
                }
            });
        }
    }

    /// `EEPlayer::UnitCompleted`: the owner's wonder, the vital
    /// units and buildings, the exploration pulse, the footprint, the houses' area effects, a wall's construction
    /// site, then (outside a load, on the game screen) the town and the walls.
    pub fn unit_completed(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        c: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        #[cfg(test)]
        let work = {
            let tech = self.unit(c).technology;
            let node = tech.and_then(|tech| self.h.node(tech));
            if self.is_wonder_node(node) {
                self.h.changes().register_wonder(owner, c);
            }
            let u = self.unit(c);
            let current = if self.saved_mut(|saved| completed_vital(saved, u)) {
                self.h.changes().camouflage(true, sim_world);
                self.unit(c).unit_type
            } else {
                u.unit_type
            };
            self.exploration_pulse(c, current, sim_world);
            self.h.changes().clear_footprint(owner, c);
            if self.unit(c).unit_type == known::unit::B_HOUSE {
                self.h.changes().recompute();
            }
            if self.unit(c).wall {
                self.h.changes().remove_site(owner, c);
            }
            let state = self.h.play_state();
            if state.loading || !state.game_screen {
                PlacementWork::Skip
            } else {
                PlacementWork::Roster
            }
        };
        #[cfg(not(test))]
        let work = {
            let super::player::PlayerBacking::World(player) = &self.backing else { unreachable!() };
            match RosterEdit::Register.run(owner, *player, c, sim_world) {
                Some(RosterCall::Admit { complex: None, .. }) => PlacementWork::WallsOnly,
                Some(RosterCall::Admit { .. }) => PlacementWork::Roster,
                _ => PlacementWork::Skip,
            }
        };
        #[cfg(not(test))]
        sim_world.announce_unit(SimEvent::UnitCompleted, c, &[]);
        match work {
            PlacementWork::Skip => return,
            PlacementWork::Roster => self.h.changes().join_town(owner, c, sim_world),
            PlacementWork::WallsOnly => {}
        }
        #[cfg(not(test))]
        crate::astar::cm_unit::update_wall(owner, Some(c), WallUpdate::Completed, sim_world);
        #[cfg(test)]
        {
            let u = self.unit(c);
            if u.blocks_tile || u.category == Some(EEUnitCategory::kUnitCategoryGate) {
                self.h.changes().wall(owner, c, u.category == Some(EEUnitCategory::kUnitCategoryGate), sim_world);
            }
        }
    }

    /// `EEPlayer::GetTotalPopulation`: the population, with `pending` the pending units', with `garrisoned` the
    /// units in a fortress.
    #[cfg(test)]
    pub fn total_population(&mut self, pending: bool, garrisoned: bool) -> i32 {
        use super::player::PlayerBacking;
        match &self.backing {
            PlayerBacking::World(_) => self.h.live().read(super::player_views::TotalPopulation { pending, garrisoned }),
            #[cfg(test)]
            PlayerBacking::Test { saved, .. } => {
                let mut result = saved.borrow().population_count;
                if pending {
                    result = result.wrapping_add(self.h.pending_population());
                }
                if garrisoned {
                    let mut previous = None;
                    while let Some((x, u)) = self.h.next_unit_info(previous) {
                        previous = Some(x);
                        if u.complex.is_some()
                            && u.container.is_some_and(|unit| {
                                self.h.container_category(unit) == Some(EEUnitCategory::kUnitCategoryFortress)
                            })
                        {
                            result = result.wrapping_add(u.population);
                        }
                    }
                }
                result
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    /// `EEPlayer::GetNumHeroes`: the living heroes and/or those in production.
    #[cfg(test)]
    pub fn num_heroes(&mut self, living: bool, in_production: bool) -> i32 {
        let total = HeroTotal { living, orders: in_production };
        #[cfg(test)]
        if let super::player::PlayerBacking::Test { fields, .. } = &self.backing {
            return total.count(&fields.borrow());
        }
        self.h.live().read(total)
    }
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    /// the player's units of unit type `unit_type`, in list order (taken before the walk's calls: none of them adds
    /// or removes a unit)
    #[cfg(test)]
    fn units_of(&mut self, unit_type: ClassId) -> Vec<(UnitHandle, EeUnitsPlayerUnit)> {
        self.h.improved_units(unit_type)
    }
    #[cfg(test)]
    fn complex_sight(
        &mut self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit_type: ClassId,
        on: bool,
        sim_world: &mut crate::World,
    ) {
        for (_, u) in self.units_of(unit_type) {
            if let Some(complex) = u.complex {
                self.h.complex_sight(session, complex, on, sim_world);
            }
        }
    }
    /// `EEPlayer::ApplyImprovement`: the order's unit type one level up (`lower`: down) in the order's improvement,
    /// its units rescaled to the new values: 8 the flight time (a class that flies) or the power, 9 the built units'
    /// hit points (rounded up), 11 the sight (off before the change, on after).
    pub fn apply_improvement(
        &mut self,
        session: &dyn crate::world::game_hooks::GameWorld,
        order: super::player::ImprovementOrder,
        lower: bool,
        sim_world: &mut crate::World,
    ) {
        match &self.backing {
            super::player::PlayerBacking::World(player) => self.apply_level(session, *player, order, lower, sim_world),
            #[cfg(not(test))]
            super::player::PlayerBacking::_Marker(_) => unreachable!(),
            #[cfg(test)]
            super::player::PlayerBacking::Test { .. } => {
                let ty = order.unit_type;
                let raises_sight = order.kind == crate::game_ids::EEImprovementKind::kImprovementRange;
                if raises_sight {
                    if self.h.upgrade_values(ty).is_none() {
                        return;
                    }
                    self.complex_sight(session, ty, false, sim_world);
                }
                if let Some((old, hit_points)) = self.h.change_level(order, if lower { -1 } else { 1 }) {
                    for (x, _) in self.units_of(ty) {
                        if let Some(value) = self.unit(x).rescaled_health(old, hit_points) {
                            self.h.changes().hit_points(x, value);
                        }
                    }
                }
                if raises_sight {
                    self.complex_sight(session, ty, true, sim_world);
                }
            }
        }
    }
}

/// The draw observer, production and audio may all reenter. Only carry the
/// attempted producer's handle between callbacks, never a borrowed class.
enum FreeUnitPower {
    Tick,
    Search(NextProducer),
    Drawn(NextProducer, f32),
    Created,
    Extend,
}

enum FreeUnitAction {
    Produce(NextProducer, super::player_upgrades::Production),
    Announce(std::sync::Arc<super::audio::Sounds>),
}

impl FreeUnitPower {
    fn advance(
        mut self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Option<std::ops::ControlFlow<FreeUnitAction, NextProducer>> {
        use super::player::{CurrentPlayer, PlayerQuery, PlayerSounds};
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            self = match self {
                Self::Tick => {
                    if !super::player_civ::has_power_in(world, player, POWER_SLAVERY) {
                        return None;
                    }
                    let saved = &mut world.player_by_handle_mut(player).expect("free unit owner").saved;
                    saved.free_unit_counter = saved.free_unit_counter.wrapping_add(1);
                    if saved.free_unit_counter < saved.free_unit_interval {
                        return None;
                    }
                    Self::Search(NextProducer { previous: None, producer: known::unit::B_CAPITOL })
                }
                Self::Search(mut cursor) => {
                    if let Some(unit) = cursor.read(world, Some(player)) {
                        cursor.previous = Some(unit);
                        return Some(Continue(cursor));
                    }
                    if cursor.producer == known::unit::B_TOWN_CENTER {
                        return None;
                    }
                    Self::Search(NextProducer { previous: None, producer: known::unit::B_TOWN_CENTER })
                }
                Self::Drawn(cursor, draw) => {
                    let made = if draw >= 0.5 { known::unit::CITIZEN } else { known::unit::FEMALE_CITIZEN };
                    let source = super::unit_queries::UnitQueries { unit: cursor.previous, class: None };
                    if let Some(order) = source.resolve(world).production(made.index()) {
                        return Some(Break(FreeUnitAction::Produce(cursor, order)));
                    }
                    Self::Search(cursor)
                }
                Self::Created => {
                    world.player_by_handle_mut(player).expect("free unit owner").saved.free_unit_counter = 0;
                    if CurrentPlayer.read(world, Some(player)) == Some(player) {
                        return Some(Break(FreeUnitAction::Announce(PlayerSounds.read(world, Some(player)))));
                    }
                    Self::Extend
                }
                Self::Extend => {
                    let saved = &mut world.player_by_handle_mut(player).expect("free unit owner").saved;
                    saved.free_unit_interval = saved.free_unit_interval.wrapping_add(1);
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn update_free_unit_power(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    let mut phase = FreeUnitPower::Tick;
    use std::ops::ControlFlow::{Break, Continue};
    while let Some(action) = super::player::PlayerEdit::run(
        owner,
        player,
        |edit| {
            let mut current = phase;
            loop {
                let cursor = match current.advance(edit.world, edit.player)? {
                    Break(action) => return Some(Break(action)),
                    Continue(cursor) => cursor,
                };
                match edit.world.try_gameplay_draw() {
                    Ok(draw) => current = FreeUnitPower::Drawn(cursor, draw),
                    Err(wait) => return Some(Continue((cursor, wait))),
                }
            }
        },
        sim_world,
    ) {
        phase = match action {
            Continue((cursor, wait)) => {
                let Some(draw) = wait.finish(owner, sim_world) else { return };
                FreeUnitPower::Drawn(cursor, draw)
            }
            Break(FreeUnitAction::Produce(cursor, order)) => {
                if super::uc_produce::produce_unit(
                    &mut super::uc_body::game::Game::for_owner(owner),
                    Some(order.producer_class),
                    order.producer,
                    order.product_class,
                    false,
                    sim_world,
                ) {
                    FreeUnitPower::Created
                } else {
                    FreeUnitPower::Search(cursor)
                }
            }
            Break(FreeUnitAction::Announce(sounds)) => {
                if let Some(sound) = sounds.handle(crate::game_ids::EESoundID::kSoundSlavery as u32) {
                    sounds.play(owner, sound, super::audio::Playback::Once([1., 0., 1.]), sim_world);
                }
                FreeUnitPower::Extend
            }
        };
    }
}

/// One player as the share bonus sees it: whether it holds power 4 and its stances.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShareView {
    pub holds: bool,
    pub enemies: [u32; 17],
}

/// Apply or withdraw the current wonder bonus in one player roster edit.
pub fn share_bonus_in(world: &mut crate::World, remove: bool) {
    let Some((players, limit)) = super::player_econ::population_settings(world) else { return };
    if players == 0 {
        return;
    }
    let bonus = world.data.entry(ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32);
    apply_share_bonus(world, players, remove, bonus.float_value, bonus.float_value2, limit);
}

/// `EEWorld::ApplyShareBonus`'s balance for player `i` of `players` (indexed by player id; `None`: no player): 1
/// when it holds power 4 and no enemy (stance 1) holds it, or it holds none and only allies (stance 0) hold it; -1
/// when it holds none and only enemies hold it; else 0.
pub fn share_balance(players: &[Option<ShareView>], i: usize) -> i32 {
    let Some(me) = players[i] else { return 0 };
    let stance = |j: usize| me.enemies.get(j).copied().unwrap_or(0);
    if me.holds {
        let found = (1..players.len()).any(|j| j != i && players[j].is_some_and(|o| stance(j) == 1 && o.holds));
        return if found { 0 } else { 1 };
    }
    let mut balance = 0;
    for (j, other) in players.iter().enumerate().skip(1) {
        let Some(other) = other else { continue };
        if j == i || !other.holds {
            continue;
        }
        match stance(j) {
            0 => {
                if balance < 0 {
                    return 0;
                }
                balance = 1;
            }
            1 => {
                if balance > 0 {
                    return 0;
                }
                balance = -1;
            }
            _ => {}
        }
    }
    balance
}

/// The share bonus's change for a balance: `bonus * limit` given (balance 1) or `bonus2 * limit` taken (-1), each
/// truncated; reversed to remove it.
pub fn share_change(balance: i32, remove: bool, bonus: f32, bonus2: f32, limit: i32) -> i32 {
    let amount = match balance {
        1 => trunc_long(bonus * limit as f32),
        -1 => trunc_long(bonus2 * limit as f32).wrapping_neg(),
        _ => 0,
    };
    if remove {
        amount.wrapping_neg()
    } else {
        amount
    }
}

/// `EEWorld::ApplyShareBonus` (`remove` false) and `RemoveShareBonus` over `World`'s owned players `0..num_players`.
pub fn apply_share_bonus(
    world: &mut crate::world::World,
    num_players: usize,
    remove: bool,
    bonus: f32,
    bonus2: f32,
    limit: i32,
) {
    let views: Vec<Option<ShareView>> = (0..num_players)
        .map(|i| {
            let id = crate::ids::PlayerId::from_index(i)?;
            let pl = world.player(id)?;
            Some(ShareView { holds: pl.fields.wonder_state.powers.contains(&4), enemies: pl.saved.enemies })
        })
        .collect();
    for i in 1..num_players {
        if views[i].is_none() {
            continue;
        }
        let change = share_change(share_balance(&views, i), remove, bonus, bonus2, limit);
        if let Some(pl) = crate::ids::PlayerId::from_index(i).and_then(|id| world.player_mut(id)) {
            pl.fields.share_bonus = pl.fields.share_bonus.wrapping_add(change);
        }
    }
}

/// Applies or removes the share bonus across a slice of player record pairs (used by unit tests).
pub fn share_bonus_records(
    players: &mut [Option<(&EeUnitsPlayerSaved, &mut EeUnitsPlayerFields)>],
    remove: bool,
    bonus: f32,
    bonus2: f32,
    limit: i32,
) {
    let views: Vec<Option<ShareView>> = players
        .iter()
        .map(|p| {
            p.as_ref().map(|(saved, fields)| ShareView {
                holds: fields.wonder_state.powers.contains(&4),
                enemies: saved.enemies,
            })
        })
        .collect();
    for (i, slot) in players.iter_mut().enumerate().skip(1) {
        let Some((_, fields)) = slot else { continue };
        let change = share_change(share_balance(&views, i), remove, bonus, bonus2, limit);
        fields.share_bonus = fields.share_bonus.wrapping_add(change);
    }
}

/// Whether the player holds wonder power `power` (`std::find` over `mWonderPowers`; SetDiplomaticStance's test).
pub fn wonders_count(wonders: &EeUnitsPlayerWonders, power: i32) -> u32 {
    wonders.powers.iter().filter(|&&p| p == power).count() as u32
}

#[cfg(test)]
#[path = "player_units_tests.rs"]
mod tests;
