//! The player's own lists as a Rust object (`EEPlayer`'s private containers, EEPlayer.cpp; the game core lane, round
//! 5): the stranded units, the units waiting to repatrol, the stand-in units' loaded ids, the saved construction sites'
//! and wonders' ids (until `RepairPointers`), the unit classes whose media `LoadAllClassMedia` loaded, the player's
//! loaded media, and the units taken off the map with their records (`EEWUnitsOffMapInfo`, now
//! [`EeUnitsOffMapInfo`], with its Load, Save and RepairPointers). The player/tech lane, round 2: the player's other
//! containers too (the towns, the herds, the allies, the sight sharers, the patrol groups, the construction sites, the
//! wonders and the media warnings; were `std::vector`s and `UReferenceContainer<EEComplexUnit*>`s on EEPlayer). Round 6:
//! the pending and the killed units.
//!
//! Unit and patrol handles are retained by the lists that own references.
//! The stranded and repatrol lists add a unit once (a
//! reference each); the id lists push without a test; the media list skips 0; a removal takes the first match; the
//! off-map lookups and removals walk from the last record; a record's load stores the id it read (the original's
//! `reinterpret_cast`) whatever the read returned; a record's save writes -1 for no unit.

#![allow(non_snake_case)]

use crate::ids::{HerdHandle, PatrolGroupId, PlayerHandle, TownHandle, UnitHandle};
use crate::units::player_objects::RtsUnitHandle;
use crate::units::save_prim::SaveIo;

/// `EEWUnitsOffMapInfo`: a unit taken off the map (the callers set `mReason`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsOffMapInfo {
    /// the tile it left (`EETileLocation`: x, y; saved)
    pub mLocation: [i32; 2],
    /// the unit (`RTSUnit*`, referenced; its id while loading)
    pub mUnit: RtsUnitHandle,
    /// the game time it left (saved)
    pub mTime: u32,
    /// why (1..7: the transports, the calamities, the scenario's effect; saved)
    pub mReason: i32,
}

impl Default for EeUnitsOffMapInfo {
    fn default() -> Self {
        EeUnitsOffMapInfo { mLocation: [0; 2], mUnit: RtsUnitHandle::NONE, mTime: 0, mReason: 0 }
    }
}

/// The lists that hold a reference to each of their units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldUnits {
    Stranded,
    Repatrol,
    Sites,
    Wonders,
}

/// Retains and releases are replayed in order when an operation finishes
/// mutating a player's lists. Both variants carry the live object handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListReference {
    Unit(UnitHandle),
    Patrol(PatrolGroupId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefChange {
    Retain(ListReference),
    Release(ListReference),
}

pub trait ListReferences {
    fn change(&mut self, change: RefChange);
}

/// Saved IDs may only be resolved outside the World borrow used for edits.
pub trait UnitLookup: ListReferences {
    fn unit_id(&mut self, unit: UnitHandle) -> u32;
    fn unit_by_id(&mut self, id: u32) -> Option<UnitHandle>;
}

impl ListReferences for Vec<RefChange> {
    fn change(&mut self, change: RefChange) {
        self.push(change)
    }
}

/// The player's lists. The pending and killed units are managed by the update bodies, which take no reference.
#[derive(Debug, Default)]
pub struct EeUnitsPlayerLists {
    pub stranded: Vec<UnitHandle>,
    pub repatrol: Vec<UnitHandle>,
    pub sites: Vec<UnitHandle>,
    pub wonders: Vec<UnitHandle>,
    pub pending: Vec<UnitHandle>,
    pub killed: Vec<UnitHandle>,
    /// Each holds a reference to its route.
    pub patrols: Vec<PatrolGroupId>,
    /// The towns and herds keep their empty slots.
    pub towns: Vec<Option<TownHandle>>,
    pub herds: Vec<Option<HerdHandle>>,
    pub allies: Vec<PlayerHandle>,
    pub sight_sharers: Vec<PlayerHandle>,
    /// The saved units that stood in for others while the game loaded.
    pub loaded_ids: Vec<u32>,
    /// The saved sites and wonders, until their units exist.
    pub site_ids: Vec<u32>,
    pub wonder_ids: Vec<u32>,
    /// The unit classes whose sounds are loaded.
    pub sound_classes: Vec<u64>,
    /// The graphic effects loaded for the player.
    pub media: Vec<u64>,
    pub off_map: Vec<EeUnitsOffMapInfo>,
    /// `mMediaWarnings` (`DumpMedia`'s lines)
    pub warnings: Vec<std::ffi::CString>,
}

/// An edit of one of the [`HeldUnits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListOp {
    /// One more entry, referenced. The stranded and repatrol lists take a unit once.
    Add(UnitHandle),
    /// The first entry of the unit out, its reference released.
    Remove(UnitHandle),
    /// The first slot of the old unit gets the new one, its reference moved.
    #[cfg(test)]
    Replace(UnitHandle, UnitHandle),
    /// Emptied, each entry's reference released.
    Clear,
}

/// The first `value` out of a plain list: whether it was there.
pub fn remove_first<T: PartialEq>(list: &mut Vec<T>, value: T) -> bool {
    let Some(index) = list.iter().position(|v| *v == value) else { return false };
    list.remove(index);
    true
}

impl EeUnitsPlayerLists {
    pub fn units(&self, list: HeldUnits) -> &Vec<UnitHandle> {
        match list {
            HeldUnits::Stranded => &self.stranded,
            HeldUnits::Repatrol => &self.repatrol,
            HeldUnits::Sites => &self.sites,
            HeldUnits::Wonders => &self.wonders,
        }
    }
    fn units_mut(&mut self, list: HeldUnits) -> &mut Vec<UnitHandle> {
        match list {
            HeldUnits::Stranded => &mut self.stranded,
            HeldUnits::Repatrol => &mut self.repatrol,
            HeldUnits::Sites => &mut self.sites,
            HeldUnits::Wonders => &mut self.wonders,
        }
    }
    /// One [`ListOp`] on list `list`: whether it changed an entry.
    pub fn apply(&mut self, h: &mut dyn ListReferences, list: HeldUnits, op: ListOp) -> bool {
        let retain = |unit| RefChange::Retain(ListReference::Unit(unit));
        let release = |unit| RefChange::Release(ListReference::Unit(unit));
        let units = self.units_mut(list);
        match op {
            ListOp::Add(unit) => {
                if matches!(list, HeldUnits::Stranded | HeldUnits::Repatrol) && units.contains(&unit) {
                    return false;
                }
                h.change(retain(unit));
                units.push(unit);
                true
            }
            ListOp::Remove(unit) => {
                let found = remove_first(units, unit);
                if found {
                    h.change(release(unit));
                }
                found
            }
            #[cfg(test)]
            ListOp::Replace(old, new) => {
                let Some(slot) = units.iter_mut().find(|u| **u == old) else { return false };
                *slot = new;
                h.change(release(old));
                h.change(retain(new));
                true
            }
            ListOp::Clear => {
                // `ClearUnitsToRepatrol` dereferences its units from the last.
                let mut taken = std::mem::take(units);
                if list == HeldUnits::Repatrol {
                    taken.reverse();
                }
                taken.into_iter().for_each(|unit| h.change(release(unit)));
                false
            }
        }
    }
    /// The routes dropped from the first, each reference released.
    pub fn clear_patrols(&mut self, h: &mut dyn ListReferences) {
        for group in std::mem::take(&mut self.patrols) {
            h.change(RefChange::Release(ListReference::Patrol(group)));
        }
    }

    /// `AddOffMapUnit`: a record of `unit` (referenced) at its tile and the game time.
    pub fn off_map_add(&mut self, h: &mut dyn ListReferences, unit: UnitHandle, x: i32, y: i32, time: u32) {
        h.change(RefChange::Retain(ListReference::Unit(unit)));
        self.off_map.push(EeUnitsOffMapInfo {
            mLocation: [x, y],
            mUnit: RtsUnitHandle::from_raw(unit.raw()),
            mTime: time,
            mReason: 0,
        });
    }
    /// `GetOffMapInfo`: the last record of `unit`.
    pub fn off_map_find(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsOffMapInfo> {
        self.off_map.iter_mut().rev().find(|r| r.mUnit.raw() == unit.raw())
    }
    /// `RemoveOffMapUnit`: the last record of `unit` deleted (its reference released).
    pub fn off_map_remove(&mut self, h: &mut dyn ListReferences, unit: UnitHandle) {
        if let Some(i) = self.off_map.iter().rposition(|r| r.mUnit.raw() == unit.raw()) {
            let r = self.off_map.remove(i);
            release(h, &r);
        }
    }
    /// The records deleted (the destructor's and `Clear`'s `EEDeletePointers`: in order, each releasing its unit).
    pub fn off_map_clear(&mut self, h: &mut dyn ListReferences) {
        for r in std::mem::take(&mut self.off_map) {
            release(h, &r);
        }
    }
    /// `RepairPointers`' walk from the last record: each saved id back to its unit (referenced), the records whose
    /// unit is gone deleted.
    pub fn off_map_repair(&mut self, h: &mut dyn UnitLookup) {
        for i in (0..self.off_map.len()).rev() {
            let id = self.off_map[i].mUnit.raw() as u32;
            if let Some(unit) = h.unit_by_id(id) {
                h.change(RefChange::Retain(ListReference::Unit(unit)));
                self.off_map[i].mUnit = RtsUnitHandle::from_raw(unit.raw());
            } else {
                self.off_map.remove(i);
            }
        }
    }
}

/// `EEWUnitsOffMapInfo::ReleaseUnit`
fn release(h: &mut dyn ListReferences, r: &EeUnitsOffMapInfo) {
    if let Some(unit) = UnitHandle::from_raw(r.mUnit.raw()) {
        h.change(RefChange::Release(ListReference::Unit(unit)));
    }
}

/// `EEWUnitsOffMapInfo::Load`: the unit's id (stored whatever the read returned), the tile, the time, the reason;
/// the first error.
pub fn off_map_load(r: &mut EeUnitsOffMapInfo, f: &mut dyn SaveIo) -> i32 {
    let mut id: u32 = u32::MAX;
    let mut result = f.read_ulong(&mut id);
    r.mUnit = RtsUnitHandle::from_raw(id as usize);
    if result != 0 {
        return result;
    }
    result = f.read_long(&mut r.mLocation[0]);
    if result == 0 {
        result = f.read_long(&mut r.mLocation[1]);
    }
    if result != 0 {
        return result;
    }
    result = f.read_ulong(&mut r.mTime);
    if result == 0 {
        result = f.read_long(&mut r.mReason);
    }
    result
}

/// `EEWUnitsOffMapInfo::Save`: the unit's id (-1 none), the tile, the time, the reason; the first error.
pub fn off_map_save(r: &EeUnitsOffMapInfo, h: &mut dyn UnitLookup, f: &mut dyn SaveIo) -> i32 {
    let id = UnitHandle::from_raw(r.mUnit.raw()).map_or(u32::MAX, |unit| h.unit_id(unit));
    off_map_save_id(r, id, f)
}

/// Write a previously resolved ID without looking up a unit during file I/O.
pub(super) fn off_map_save_id(r: &EeUnitsOffMapInfo, id: u32, f: &mut dyn SaveIo) -> i32 {
    let mut result = f.write_ulong(id);
    if result != 0 {
        return result;
    }
    result = f.write_long(r.mLocation[0]);
    if result == 0 {
        result = f.write_long(r.mLocation[1]);
    }
    if result != 0 {
        return result;
    }
    result = f.write_ulong(r.mTime);
    if result == 0 {
        result = f.write_long(r.mReason);
    }
    result
}

/// A single replacement in the player's construction and wonder lists.
#[derive(Clone, Copy)]
pub struct PlayerListSwap {
    pub player: PlayerHandle,
    pub old: crate::ids::UnitHandle,
    pub new: crate::ids::UnitHandle,
}

/// A list insertion and its reference belong to the same generation.
/// A replacement releases first, so the incoming reference must be taken
/// after the old object's destructor has finished.
pub(super) enum ListEdit {
    Swap(PlayerListSwap),
    Units(PlayerHandle, HeldUnits, ListOp),
    ClearPatrols(PlayerHandle),
    OffMap(PlayerHandle, OffMapOp),
    RegisterSite(UnitHandle),
}

impl ListEdit {
    fn apply(self, world: &mut crate::World, changes: &mut Vec<RefChange>) {
        use super::player::with_player_mut_in;
        match self {
            Self::Swap(swap) => {
                if super::player_body::swap_player_lists(world, swap) {
                    changes.push(RefChange::Release(ListReference::Unit(swap.old)));
                    changes.push(RefChange::Retain(ListReference::Unit(swap.new)));
                }
            }
            Self::Units(player, list, op) => {
                with_player_mut_in(world, player, |player| {
                    player.lists.as_deref_mut().expect("live player lists").apply(changes, list, op);
                })
                .expect("live player for mLists");
            }
            Self::ClearPatrols(player) => {
                with_player_mut_in(world, player, |player| {
                    player.lists.as_deref_mut().expect("live player lists").clear_patrols(changes);
                })
                .expect("live player for mLists");
            }
            Self::OffMap(player, op) => {
                with_player_mut_in(world, player, |pl| {
                    let Some(lists) = pl.lists.as_deref_mut() else { return };
                    match op {
                        OffMapOp::Add { unit, x, y, time } => lists.off_map_add(changes, unit, x, y, time),
                        OffMapOp::Remove { unit } => lists.off_map_remove(changes, unit),
                        OffMapOp::Clear => lists.off_map_clear(changes),
                    }
                });
            }
            Self::RegisterSite(unit) => {
                let owner = super::player_units::Roster::OwnerOf(Some(unit));
                with_player_mut_in(world, owner, |pl| {
                    let lists = pl.lists.as_deref_mut().expect("live player lists");
                    if !lists.sites.contains(&unit) {
                        lists.apply(changes, HeldUnits::Sites, ListOp::Add(unit));
                    }
                })
                .expect("live player for mLists");
            }
        }
    }
}

/// Do not detach a later list before an earlier destructor has run.
/// A release may append to either list. Only the original entries of the
/// current list are detached, while the following edit sees all additions.
pub(super) struct ListDrain<const N: usize> {
    edits: std::array::IntoIter<ListEdit, N>,
    changes: std::vec::IntoIter<RefChange>,
}

impl<const N: usize> ListDrain<N> {
    pub(super) fn new(edits: [ListEdit; N]) -> Self {
        Self { edits: edits.into_iter(), changes: Vec::new().into_iter() }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<ListRelease> {
        loop {
            if let Some(release) = advance_references(world, &mut self.changes) {
                return Some(release);
            }
            let edit = self.edits.next()?;
            let mut changes = Vec::new();
            edit.apply(world, &mut changes);
            self.changes = changes.into_iter();
        }
    }

    pub(super) fn done(&self) -> bool {
        self.edits.len() == 0 && self.changes.len() == 0
    }
}

pub(super) enum ListRelease {
    Unit(super::cu_records::FinalRelease),
    Patrol(PatrolGroupId),
}

#[cfg(not(test))]
impl ListRelease {
    pub(super) fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Unit(release) => release.finish(owner, sim_world),
            Self::Patrol(group) => super::patrol_group::game_dereference(owner, group, sim_world),
        }
    }
}

/// Nonfinal unit releases cannot call back. Continue through them and any
/// subsequent retains, stopping before a destructor or patrol teardown.
fn advance_references(world: &mut crate::World, changes: &mut std::vec::IntoIter<RefChange>) -> Option<ListRelease> {
    loop {
        retain_prefix(world, changes);
        match changes.next()? {
            RefChange::Release(ListReference::Unit(unit)) => {
                if let Some(release) = super::cu_records::FinalRelease::take(world, Some(unit)) {
                    return Some(ListRelease::Unit(release));
                }
            }
            RefChange::Release(ListReference::Patrol(group)) => return Some(ListRelease::Patrol(group)),
            RefChange::Retain(_) => unreachable!(),
        }
    }
}

/// The legacy loader detaches the old wonders in list order. Only final
/// releases need a destructor outside the current archive section.
#[derive(Default)]
pub struct WonderReleases {
    units: std::vec::IntoIter<UnitHandle>,
    pending: Option<super::cu_records::FinalRelease>,
}

impl WonderReleases {
    pub(super) fn take(world: &mut crate::World, player: PlayerHandle) -> Self {
        let lists =
            world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()).expect("live player lists");
        let units = std::mem::take(&mut lists.wonders).into_iter();
        let mut releases = Self { units, pending: None };
        releases.advance(world);
        releases
    }

    pub fn advance(&mut self, world: &mut crate::World) {
        self.pending = self.units.by_ref().find_map(|unit| super::cu_records::FinalRelease::take(world, Some(unit)));
    }

    #[cfg(not(test))]
    pub fn run(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> bool {
        let Some(release) = self.pending.take() else { return false };
        release.finish(owner, sim_world);
        !self.units.as_slice().is_empty()
    }
}

/// The power walk resumes after the list drops its last unit reference.
pub(super) fn change_wonder(
    world: &mut crate::World,
    player: PlayerHandle,
    unit: UnitHandle,
    add: bool,
) -> Option<super::cu_records::FinalRelease> {
    let op = if add { ListOp::Add(unit) } else { ListOp::Remove(unit) };
    unit_entry(world, player, HeldUnits::Wonders, op)
}

pub(super) fn remove_site(
    world: &mut crate::World,
    player: PlayerHandle,
    unit: UnitHandle,
) -> Option<super::cu_records::FinalRelease> {
    unit_entry(world, player, HeldUnits::Sites, ListOp::Remove(unit))
}

fn unit_entry(
    world: &mut crate::World,
    player: PlayerHandle,
    list: HeldUnits,
    op: ListOp,
) -> Option<super::cu_records::FinalRelease> {
    let mut references = Vec::new();
    ListEdit::Units(player, list, op).apply(world, &mut references);
    match advance_references(world, &mut references.into_iter())? {
        ListRelease::Unit(release) => Some(release),
        ListRelease::Patrol(_) => unreachable!(),
    }
}

/// Stranded additions never release an existing entry. Keep the duplicate
/// check and every successful retain in the same edit as the roster walk.
pub(crate) fn append_stranded(world: &mut crate::World, player: PlayerHandle, units: Vec<UnitHandle>) {
    let mut changes = Vec::new();
    for unit in units {
        ListEdit::Units(player, HeldUnits::Stranded, ListOp::Add(unit)).apply(world, &mut changes);
    }
    let mut changes = changes.into_iter();
    retain_prefix(world, &mut changes);
    debug_assert!(changes.as_slice().is_empty());
}

fn retain_prefix(world: &mut crate::World, changes: &mut std::vec::IntoIter<RefChange>) {
    while let Some(RefChange::Retain(object)) = changes.as_slice().first().copied() {
        changes.next();
        match object {
            ListReference::Unit(unit) => {
                if let Some(key) = world.units().id_of_handle(unit) {
                    world.units_mut().add_holder(key);
                }
            }
            ListReference::Patrol(group) => {
                let route = world.patrol_groups_mut().get_mut(group);
                route.expect("live patrol group handle").retain();
            }
        }
    }
}

/// Runs `f` on player `p`'s owned lists in `world` (`None` if `p` has no live lists).
pub fn with_player_lists_in<R>(
    world: &crate::World,
    p: impl Into<super::player::PlayerLookup>,
    f: impl FnOnce(&EeUnitsPlayerLists) -> R,
) -> Option<R> {
    super::player::with_player_in(world, p, |pl| pl.lists.as_deref().map(f)).flatten()
}

/// GetHerdsOfType appends matches starting at the end of the player's list.
pub(crate) fn matching_herds(world: &crate::World, player: &crate::world::Player, animal: u32) -> Vec<HerdHandle> {
    let Some(lists) = player.lists.as_deref() else { return Vec::new() };
    let areas = world.areas();
    lists
        .herds
        .iter()
        .rev()
        .filter_map(|&herd| herd)
        .filter(|&herd| areas.herd_fields(herd).is_some_and(|h| h.mAnimalID == animal))
        .collect()
}

/// The player's town slots, including holes, and their owning tables.
struct TownSlots<'a> {
    handles: &'a [Option<TownHandle>],
    world: &'a crate::World,
}

impl<'a> TownSlots<'a> {
    fn get(&self, index: usize) -> Option<&'a crate::cp::town::EeCpTownObj> {
        self.world.towns().get((*self.handles.get(index)?)?)
    }

    fn live(&self) -> impl DoubleEndedIterator<Item = &crate::cp::town::EeCpTownObj> {
        self.handles.iter().filter_map(|&handle| self.world.towns().get(handle?))
    }

    fn first_patrol(&self) -> Option<crate::ids::PatrolGroupId> {
        self.live().find_map(|town| {
            let id = town.town.mPatrolGroup?;
            let points = self.world.patrol_groups().get(id)?.points();
            (!points.is_empty()).then_some(id)
        })
    }
}

use super::player::PlayerQuery;

fn town_slots(world: &crate::World, owner: PlayerHandle) -> Option<TownSlots<'_>> {
    let pl = world.player_by_handle(owner)?;
    Some(TownSlots { handles: &pl.lists.as_deref()?.towns, world })
}

/// Air-raid detection visits the last town first and stops at the first
/// containing hull. Keep those geometry records in the owning session.
pub fn town_contains_in(world: &crate::World, player: PlayerHandle, point: crate::astar::hull::EeHullPoint) -> bool {
    town_slots(world, player).is_some_and(|slots| {
        slots
            .live()
            .rev()
            .any(|town| crate::astar::area_ops::hull_contains(&world.shared.recording, &town.area.area, point))
    })
}

/// Read a town only while the exact player's list entry and town are live.
pub(crate) fn town_area_in(
    world: &crate::World,
    player: PlayerHandle,
    index: usize,
) -> Option<&crate::astar::area::EeAStarAreaRecord> {
    Some(&town_slots(world, player)?.get(index)?.area.area)
}

pub struct TownSnapshot {
    pub id: i32,
    pub units: i32,
    pub patrol: Option<u32>,
    pub hull: Vec<crate::astar::hull::EeHullPoint>,
}

#[derive(Default)]
pub struct PatrolSnapshot {
    pub id: u32,
    pub town: bool,
    pub is_loop: bool,
    pub points: Vec<(u32, i32, i32)>,
}

#[derive(Default)]
pub struct AreaSnapshot {
    pub towns: Vec<TownSnapshot>,
    pub patrols: Vec<PatrolSnapshot>,
}

struct Areas;
impl PlayerQuery for Areas {
    type Output = AreaSnapshot;
    fn read(self, world: &crate::World, owner: Option<PlayerHandle>) -> AreaSnapshot {
        let Some(lists) = world.player_by_handle(owner).and_then(|pl| pl.lists.as_deref()) else {
            return AreaSnapshot::default();
        };
        let slots = TownSlots { world, handles: &lists.towns };
        let groups = world.patrol_groups();
        let towns = slots
            .live()
            .map(|town| TownSnapshot {
                id: town.town.mTownID,
                units: town.town.mNumUnits,
                patrol: town.town.mPatrolGroup.map(|id| groups.get(id).map_or(0, |group| group.id())),
                hull: town.area.area.hull_points().to_vec(),
            })
            .collect();
        let patrols = lists
            .patrols
            .iter()
            .map(|&handle| {
                let Some(group) = groups.get(handle) else { return PatrolSnapshot::default() };
                let points = group
                    .points()
                    .iter()
                    .map(|&point| {
                        let rts = &world.units().get_by_handle(point).expect("live patrol point").rts;
                        (rts.mUnitID, rts.mTileX, rts.mTileY)
                    })
                    .collect();
                PatrolSnapshot { id: group.id(), town: group.is_town_patrol(), is_loop: group.is_loop(), points }
            })
            .collect();
        AreaSnapshot { towns, patrols }
    }
}

/// Capture towns, patrols and point units in list order from one generation.
pub fn player_area_snapshot(world: &crate::World, player: PlayerHandle) -> AreaSnapshot {
    Areas.read(world, Some(player))
}

pub(super) fn first_town_patrol(world: &crate::World, player: PlayerHandle) -> Option<crate::ids::PatrolGroupId> {
    town_slots(world, player)?.first_patrol()
}

/// Resolve a published group through the player table, including staged players.
pub fn active_group(world: &crate::World, player: PlayerHandle) -> Option<crate::ids::GroupId> {
    super::player::with_player_in(world, player, |pl| pl.objects.mActiveGroup).unwrap_or(None)
}

/// The owner can be staged during reload. Resolve the unit and the most
/// recent matching record using the same generation of the player table.
pub fn set_reason_in(world: &mut crate::World, unit: UnitHandle, reason: i32) -> Option<()> {
    let id = super::rec::unit_in(world, unit)?.rts.mPlayer?;
    let player = world.player_key(id);
    let lists = world.player_by_handle_mut(player)?.lists.as_deref_mut()?;
    lists.off_map_find(unit)?.mReason = reason;
    Some(())
}

/// One exclusive borrow covers the saved ID walk, arena retains and list
/// repair. Retaining a unit only increments its holder count. Releases, which
/// can run game callbacks, belong to the separate remove/clear paths.
pub(super) fn repair_off_map(world: &mut crate::World, player: PlayerHandle) -> Option<()> {
    let records = &world.player_by_handle(player)?.lists.as_deref()?.off_map;
    let mut repaired = Vec::with_capacity(records.len());
    for record in records.iter().rev() {
        let unit = super::uu_cases::world_unit_in(world, record.mUnit.raw() as u32);
        if let Some(id) = world.units().id_of_handle(unit) {
            let mut record = *record;
            record.mUnit = RtsUnitHandle::from_raw(UnitHandle::opt_raw(unit));
            repaired.push((id, record));
        }
    }
    for &(id, _) in &repaired {
        world.units_mut().add_holder(id);
    }
    let records = &mut world.player_by_handle_mut(player)?.lists.as_deref_mut()?.off_map;
    records.clear();
    records.extend(repaired.into_iter().rev().map(|(_, record)| record));
    Some(())
}

/// A move affects at most one reference. Finish any final release before
/// looking up the unit again for collision and visibility.
pub(super) fn move_off_map(
    world: &mut crate::World,
    player: PlayerHandle,
    op: OffMapOp,
) -> Option<super::cu_records::FinalRelease> {
    assert!(!matches!(op, OffMapOp::Clear));
    let mut drain = ListDrain::new([ListEdit::OffMap(player, op)]);
    let release = drain.advance(world);
    debug_assert!(drain.done());
    match release? {
        ListRelease::Unit(release) => Some(release),
        ListRelease::Patrol(_) => unreachable!(),
    }
}

pub(super) fn register_site(world: &mut crate::World, unit: UnitHandle) {
    let mut drain = ListDrain::new([ListEdit::RegisterSite(unit)]);
    let release = drain.advance(world);
    debug_assert!(release.is_none());
}

/// ReplacePlayer appends the new handle after removing the first matching
/// ally. Advancing the index even after erasure matters for duplicate entries.
pub fn transfer_allies(world: &mut crate::World, players: &[PlayerHandle], old: PlayerHandle, new: PlayerHandle) {
    fn allies(world: &mut crate::World, player: PlayerHandle) -> &mut Vec<PlayerHandle> {
        &mut world
            .player_by_handle_mut(player)
            .expect("live player")
            .lists
            .as_deref_mut()
            .expect("live player for mLists")
            .allies
    }
    for &handle in players {
        if handle == old {
            let copy = allies(world, old).clone();
            allies(world, new).extend(copy);
        } else {
            let entries = allies(world, handle);
            for index in 0..entries.len() {
                if entries[index] == old {
                    let first = entries.iter().position(|&ally| ally == old).unwrap();
                    entries.remove(first);
                    entries.push(new);
                }
            }
        }
    }
}

/// The ordered town slots at storm setup. Release the player before the
/// random observer runs, then query the selected area's current terrain.
pub struct StormTowns(Vec<Option<TownHandle>>);

impl StormTowns {
    pub fn read(world: &crate::World, player: PlayerHandle) -> Option<Self> {
        with_player_lists_in(world, player, |lists| {
            let towns = &lists.towns;
            (!towns.is_empty()).then(|| Self(towns.clone()))
        })
        .expect("live player for mLists")
    }

    pub fn draw(self, world: &mut crate::World) -> Option<TownHandle> {
        let slot = world.draw_int(0, self.0.len() as i32 - 1) as u32 as usize;
        self.0.get(slot).copied().flatten()
    }
}

/// The unit ID written by the player archive in `world`.
pub fn unit_id_in(world: &crate::World, unit: UnitHandle) -> u32 {
    super::rec::unit_in(world, unit).map_or(0, |u| u.rts.mUnitID)
}

/// New games start in ally chat when at least one live ally is human.
/// The list and the corresponding player kinds come from one roster.
pub fn has_human_ally(world: &crate::World, player: PlayerHandle) -> bool {
    use super::player_kind::{kind_of, EeUnitsPlayerKindTag};
    with_player_lists_in(world, player, |lists| {
        lists.allies.iter().any(|&ally| kind_of(world, ally) == EeUnitsPlayerKindTag::Human)
    })
    .unwrap_or(false)
}

/// An off-map records' operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffMapOp {
    /// `AddOffMapUnit(unit)` at (`x`, `y`) and `time`
    Add { unit: UnitHandle, x: i32, y: i32, time: u32 },
    /// `RemoveOffMapUnit(unit)`
    Remove { unit: UnitHandle },
    /// the records deleted
    Clear,
}

#[cfg(test)]
#[path = "player_lists_tests.rs"]
mod tests;
