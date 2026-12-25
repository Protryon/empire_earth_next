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

mod free_units;
mod pending;
mod roster;
mod share;
#[path = "player_wonders.rs"]
pub(crate) mod wonders;

use crate::ids::{ClassId, MapHandle, PlayerHandle, PlayerId, TechnologyId, UnitHandle};
#[cfg(test)]
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::{AiKind, EEUnitCategory, WonderPower};
use crate::units::player::PlayerMutation;
pub use crate::world::player_fields::EeUnitsPlayerWonders;
use ee_data::known;
#[cfg(not(test))]
use ee_data::mod_events::SimEvent;

use crate::units::player::{trunc_long, EeUnitsPlayerFields, Player, PlayerHost};
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::units::player_tick::EE_UNITS_PLAYER_HEAL_INTERVAL;

#[cfg(not(test))]
pub(super) use free_units::update_free_unit_power;
#[cfg(test)]
use free_units::{FreeUnitAction, FreeUnitPower};
use pending::pending_at;
pub(crate) use pending::queue_kill_in;
#[cfg(not(test))]
pub(super) use pending::update_tile_in;
#[cfg(not(test))]
pub use pending::{add_pending_units, kill_unit, place_editor_camera, release_pending_units};
pub(super) use pending::{
    checksum, next_pending, queue_kill_key, PendingCursor, PendingPass, StrandedAction, StrandedCleanup,
};
pub use pending::{pending_unit, EditorPending, PendingPlacements, PlayerStartup};
#[cfg(test)]
use pending::{CameraPlacement, PendingPlacement};
pub(crate) use roster::WallUpdate;
#[cfg(test)]
use roster::{completed_vital, count_placed, RemovalFacts};
#[cfg(test)]
use roster::{note_placement, placement_work, register_completion};
use roster::{CapitolChange, NextProducer, PlacementWork, Removal, RosterCall, RosterEdit};
pub(super) use roster::{HeroTotal, ImprovedUnits, RecountHeroes, RecountRoster};
pub use share::{apply_share_bonus, share_balance, share_bonus_in, share_bonus_records, share_change, ShareView};

/// One unit as the bookkeeping reads it: its class's members, its own, and its
/// complex unit's (zeros without one).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerUnit {
    /// `GetComplexUnit()`
    pub complex: Option<UnitHandle>,
    /// the class (`unit_class`): `unit_type`, `technology`, `GetPopulationCost()`, `category`, `ai_kind`,
    /// `wonder_power`, `wonder_unit_set`
    pub unit_type: ClassId,
    pub technology: Option<TechnologyId>,
    pub population: i32,
    pub category: Option<EEUnitCategory>,
    pub ai_kind: AiKind,
    pub wonder_power: Option<WonderPower>,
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

/// Resolve the header slot or staged player, then follow generational links
/// in the same world. No borrowed unit escapes into the next callback.
#[derive(Clone, Copy)]
pub enum Roster {
    Current,
    /// Follow the unit's player slot at the point of the query or edit.
    OwnerOf(Option<UnitHandle>),
    Player(Option<PlayerHandle>),
    Slot(PlayerId),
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
        if !self.h.civ_power(known::civ_power::EXPLORATION) {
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

#[cfg(test)]
#[path = "player_units_tests.rs"]
mod tests;
