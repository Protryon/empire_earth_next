//! Town and herd membership, lifecycle and patrol transfer. Scan candidate areas
//! from the back, applying changes in the original order, and draw from the
//! simulation RNG only when a holder does not settle a multiple-herd tie.

use super::player_rest::TownRefresh;
use crate::ids::{AreaRef, GoalId, HerdHandle, PatrolGroupId, PlayerHandle, TownHandle, UnitHandle};
use AreaKind::{Herd, Town};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaKind {
    Town,
    Herd,
}

/// A town or herd of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnedArea {
    Town(TownHandle),
    Herd(HerdHandle),
}

impl From<OwnedArea> for AreaRef {
    fn from(area: OwnedArea) -> Self {
        match area {
            OwnedArea::Town(town) => Self::Town(town),
            OwnedArea::Herd(herd) => Self::Herd(herd),
        }
    }
}

/// Sequences for the running game. Loading a file stages its counters on
/// the game state until StartGame publishes the new players.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AreaIds {
    pub town: i32,
    pub herd: u16,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Reservation {
    Town(TownHandle),
    Herd { animal: i32, id: u16 },
}

pub(super) fn reserve(
    world: &mut crate::World,
    kind: AreaKind,
    player: PlayerHandle,
    unit: UnitHandle,
) -> Option<Reservation> {
    match kind {
        Town => {
            use crate::astar::objects::PlayerArea;
            use crate::cp::town::EeTownFields;
            world.area_ids.town = world.area_ids.town.wrapping_add(1);
            let id = world.area_ids.town;
            let handle = EeTownFields::allocate(world, Some(player));
            // A fresh town has no patrol to release. Its counters and continent are already zero.
            let town = &mut world.towns_mut().get_mut(handle).expect("new town").town;
            town.town_id = id;
            town.reach = 0x100;
            Some(Reservation::Town(handle))
        }
        Herd => {
            let u = world.units().get_by_handle(unit)?;
            let animal = world.class(u.unit.unit_class?)?.fields.animal_id;
            world.area_ids.herd = world.area_ids.herd.wrapping_add(1);
            Some(Reservation::Herd { animal, id: world.area_ids.herd })
        }
    }
}

/// Where a building counts for its town: its tile, or the last place of one that was taken off the map.
pub(super) fn assignment_tile(
    tile: Option<[i32; 2]>,
    building_on_map: bool,
    last: ee_base::math::types::Ge3DPoint,
) -> Option<(i32, i32)> {
    let tile = if building_on_map {
        tile
    } else {
        let floor = |v| ee_base::math::um::floor(v) as i32;
        crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(floor(last.x), floor(last.y))
    };
    tile.map(Into::into)
}

pub enum Membership {
    Rejected,
    Present,
    NewHerd { animal: i32, id: u16 },
    NewTown(TownHandle),
    Merge { town: TownHandle, candidates: Vec<TownHandle> },
    Join(OwnedArea),
}

/// Keep only candidate IDs, in reverse roster order. Resolve a tie after
/// releasing the roster so a trace callback can change the current herds.
pub struct HerdTie(Vec<HerdHandle>);
pub type AreaChoice = std::ops::ControlFlow<Membership, HerdTie>;

impl HerdTie {
    pub(super) fn choose(self, draw: impl FnOnce(i32) -> i32) -> Membership {
        let index = draw(self.0.len() as i32 - 1);
        match self.0.get(index as usize) {
            Some(&herd) => Membership::Join(OwnedArea::Herd(herd)),
            None => Membership::Rejected,
        }
    }
}

pub(super) fn herd_choice(
    herds: &[Option<HerdHandle>],
    unit: UnitHandle,
    holder: Option<UnitHandle>,
    mut can_take: impl FnMut(HerdHandle) -> bool,
    mut contains: impl FnMut(HerdHandle, UnitHandle) -> bool,
) -> Option<AreaChoice> {
    use std::ops::ControlFlow::{Break, Continue};
    let mut candidates = Vec::new();
    for &herd in herds.iter().rev().flatten() {
        if can_take(herd) {
            candidates.push(herd)
        }
        if contains(herd, unit) {
            return Some(Break(Membership::Present));
        }
    }
    Some(match candidates.as_slice() {
        [] => return None,
        [only] => Break(Membership::Join(OwnedArea::Herd(*only))),
        _ => match candidates.iter().rev().copied().find(|&herd| holder.is_some_and(|holder| contains(herd, holder))) {
            Some(h) => Break(Membership::Join(OwnedArea::Herd(h))),
            None => Continue(HerdTie(candidates)),
        },
    })
}

/// Roster edits and decisions with no intervening draw or unit callback.
pub trait AreaRoster {
    type Patrol;
    fn unassigned(&self, kind: AreaKind) -> Vec<UnitHandle>;
    /// The last occupied town slot below `before`, of the towns that contain `tile`.
    fn previous_town(&self, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, TownHandle)>;
    /// The last occupied herd slot below `before`.
    fn previous_herd(&self, before: usize) -> Option<(usize, HerdHandle)>;
    fn previous_area(&self, kind: AreaKind, before: usize) -> Option<(usize, OwnedArea)> {
        match kind {
            Town => self.previous_town(before, None).map(|(index, town)| (index, OwnedArea::Town(town))),
            Herd => self.previous_herd(before).map(|(index, herd)| (index, OwnedArea::Herd(herd))),
        }
    }
    fn town_tile(&self, unit: UnitHandle) -> Option<(i32, i32)>;
    fn town_accepts(&mut self, town: TownHandle, unit: UnitHandle) -> bool;
    fn herd_choice(&mut self, unit: UnitHandle) -> AreaChoice;

    fn plan_member(&mut self, kind: AreaKind, unit: UnitHandle, pending: Option<OwnedArea>) -> AreaChoice {
        if let Some(area) = pending {
            self.append(area);
        }
        match kind {
            Town => std::ops::ControlFlow::Break(self.towns_for(unit)),
            Herd => self.herd_choice(unit),
        }
    }
    fn animal(&self, unit: UnitHandle) -> bool;
    fn herd_has(&self, herd: HerdHandle, unit: UnitHandle) -> bool;
    fn tiles(&self, area: OwnedArea) -> i32;
    fn group(&self, town: TownHandle) -> Option<PatrolGroupId>;
    fn missing_patrol(&mut self, mode: TownRefresh, scan: &mut super::player_rest::PatrolScan) -> Option<Self::Patrol>;
    fn next_patrol(&self, previous: Option<UnitHandle>) -> Option<(UnitHandle, GoalId)>;

    /// Unregister first, then remove the original slot or find a merged town by handle.
    fn erase(&mut self, area: OwnedArea, index: Option<usize>) -> bool;
    fn take_last_or_retain(&mut self, group: PatrolGroupId) -> Option<UnitHandle>;
    fn publish(&mut self, area: OwnedArea);
    fn new_town(&mut self, unit: UnitHandle) -> Option<TownHandle>;

    fn append(&mut self, area: OwnedArea);
    fn towns_for(&mut self, unit: UnitHandle) -> Membership {
        if self.town_tile(unit).is_none() {
            return Membership::Rejected;
        }
        let mut towns = Vec::new();
        let mut before = usize::MAX;
        while let Some((index, town)) = self.previous_town(before, None) {
            before = index;
            if self.town_accepts(town, unit) {
                towns.push(town)
            }
        }
        match towns.as_slice() {
            [] => {
                let Some(town) = self.new_town(unit) else { return Membership::Rejected };
                self.publish(OwnedArea::Town(town));
                Membership::NewTown(town)
            }
            [town] => Membership::Join(OwnedArea::Town(*town)),
            _ => {
                let size = |&town: &TownHandle| std::cmp::Reverse(self.tiles(OwnedArea::Town(town)));
                let town = towns.iter().rev().copied().min_by_key(size).unwrap();
                Membership::Merge { town, candidates: towns }
            }
        }
    }
}

pub trait Areas {
    type Patrol;
    type Records<'w>: AreaRoster<Patrol = Self::Patrol>;
    fn roster<R>(&mut self, scan: impl FnOnce(&mut Self::Records<'_>) -> R, sim_world: &mut crate::World) -> R;
    fn membership(
        &mut self,
        kind: AreaKind,
        unit: UnitHandle,
        pending: Option<OwnedArea>,
        sim_world: &mut crate::World,
    ) -> Membership;
    fn add(&mut self, area: OwnedArea, unit: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn remove(&mut self, area: OwnedArea, unit: UnitHandle, sim_world: &mut crate::World);
    fn create_herd(&mut self, animal: i32, id: u16, sim_world: &mut crate::World) -> HerdHandle;
    fn delete(&mut self, area: OwnedArea, sim_world: &mut crate::World);
    fn merge_members(&mut self, town: TownHandle, old: TownHandle, sim_world: &mut crate::World);
    fn refresh(&mut self, route: Self::Patrol, sim_world: &mut crate::World);
    fn unpatrol(&mut self, point: UnitHandle, sim_world: &mut crate::World);
    fn kill(&mut self, point: UnitHandle, sim_world: &mut crate::World);
    fn queue_kill(&mut self, point: UnitHandle, sim_world: &mut crate::World);
    fn release(&mut self, group: PatrolGroupId, sim_world: &mut crate::World);
    fn patrol_group(&self, goal: GoalId, sim_world: &mut crate::World) -> Option<PatrolGroupId>;
    fn set_patrol(&mut self, goal: GoalId, group: PatrolGroupId, sim_world: &mut crate::World);

    /// Rebuild serials from the end of the saved list. Registration
    /// changes the continent tables only, leaving roster order intact.
    fn register_areas(&mut self, kind: AreaKind, sim_world: &mut crate::World) {
        self.roster(
            |r| {
                let mut before = usize::MAX;
                while let Some((index, area)) = r.previous_area(kind, before) {
                    before = index;
                    r.publish(area)
                }
            },
            sim_world,
        )
    }

    fn remove_if_empty(&mut self, index: usize, removed_from: OwnedArea, sim_world: &mut crate::World) {
        let kind = match removed_from {
            OwnedArea::Town(_) => Town,
            OwnedArea::Herd(_) => Herd,
        };
        let Some(area) = self.roster(
            |r| {
                if r.tiles(removed_from) != 0 {
                    return None;
                }
                let (slot, area) = r.previous_area(kind, index + 1)?;
                if slot != index {
                    return None;
                }
                r.erase(area, Some(index));
                Some(area)
            },
            sim_world,
        ) else {
            return;
        };
        self.delete(area, sim_world);
    }
    fn merge(&mut self, town: TownHandle, old: TownHandle, sim_world: &mut crate::World) -> Option<PatrolGroupId> {
        self.merge_members(town, old, sim_world);
        let (group, mut next) = self.roster(
            |r| {
                if !r.erase(OwnedArea::Town(old), None) {
                    return None;
                }
                let group = r.group(old);
                let point = group.and_then(|group| r.take_last_or_retain(group));
                Some((group, point))
            },
            sim_world,
        )?;
        while let Some((route, point)) = group.zip(next) {
            self.unpatrol(point, sim_world);
            self.kill(point, sim_world);
            self.queue_kill(point, sim_world);
            next = self.roster(|r| r.take_last_or_retain(route), sim_world);
        }
        self.delete(OwnedArea::Town(old), sim_world);
        group
    }
    fn repatrol(&mut self, town: TownHandle, old: &[PatrolGroupId], sim_world: &mut crate::World) {
        let Some(group) = self.roster(|r| r.group(town), sim_world) else { return };
        let mut previous = None;
        while let Some((unit, goal)) = self.roster(|r| r.next_patrol(previous), sim_world) {
            previous = Some(unit);
            let current = self.patrol_group(goal, sim_world);
            if current.is_some_and(|current| old.contains(&current)) {
                self.set_patrol(goal, group, sim_world);
            }
        }
        for &g in old {
            self.release(g, sim_world);
        }
    }
    fn add_unit_to_town(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        self.assign_members(Town, &[unit], sim_world)
    }
    fn add_unit_to_herd(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        self.assign_members(Herd, &[unit], sim_world)
    }

    /// Traverse the snapshot in reverse. A new area is visible in the
    /// player's list only after its first AddUnit callback succeeds.
    /// Append it in the same borrow that chooses the next unit's destination.
    /// Single-unit callers use the return value of their AddUnit.
    fn assign_members(&mut self, kind: AreaKind, units: &[UnitHandle], sim_world: &mut crate::World) -> bool {
        let mut pending = None;
        let mut added = false;
        for &unit in units.iter().rev() {
            let choice = self.membership(kind, unit, pending.take(), sim_world);
            let area = match choice {
                Membership::Rejected => {
                    added = false;
                    continue;
                }
                Membership::Present => {
                    added = true;
                    continue;
                }
                Membership::NewTown(town) => OwnedArea::Town(town),
                Membership::NewHerd { animal, id } => {
                    // Birth and herd-size draws can reenter the simulation.
                    let herd = OwnedArea::Herd(self.create_herd(animal, id, sim_world));
                    self.roster(|r| r.publish(herd), sim_world);
                    herd
                }
                Membership::Join(area) => {
                    added = self.add(area, unit, sim_world);
                    continue;
                }
                Membership::Merge { town, candidates } => {
                    let mut old_groups = Vec::new();
                    for &other in candidates.iter().rev() {
                        if other == town {
                            continue;
                        }
                        old_groups.extend(self.merge(town, other, sim_world));
                    }
                    added = self.add(OwnedArea::Town(town), unit, sim_world);
                    if !old_groups.is_empty() {
                        self.repatrol(town, &old_groups, sim_world)
                    }
                    continue;
                }
            };
            added = self.add(area, unit, sim_world);
            if added {
                pending = Some(area)
            } else {
                self.delete(area, sim_world)
            }
        }
        if let Some(area) = pending {
            self.roster(|r| r.append(area), sim_world)
        }
        added
    }

    /// `EEPlayer::RemoveUnitFromHerd`: out of every herd holding it; a herd left without tiles is dropped.
    fn remove_unit_from_herd(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        let mut before = usize::MAX;
        while let Some((i, herd)) = self.roster(
            |r| {
                if before == usize::MAX && !r.animal(unit) {
                    return None;
                }
                while let Some((index, h)) = r.previous_herd(before) {
                    before = index;
                    if r.herd_has(h, unit) {
                        return Some((index, h));
                    }
                }
                None
            },
            sim_world,
        ) {
            let herd = OwnedArea::Herd(herd);
            self.remove(herd, unit, sim_world);
            self.remove_if_empty(i, herd, sim_world);
        }
    }

    /// `EEPlayer::RemoveUnitFromTown`: a town building out of every town containing its area tile; a town left
    /// without tiles is dropped.
    fn remove_unit_from_town(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        let Some(tile) = self.roster(|r| r.town_tile(unit), sim_world) else { return };
        let mut before = usize::MAX;
        while let Some((index, town)) = self.roster(|r| r.previous_town(before, Some(tile)), sim_world) {
            before = index;
            let town = OwnedArea::Town(town);
            self.remove(town, unit, sim_world);
            self.remove_if_empty(index, town, sim_world);
        }
    }

    /// `EEPlayer::AssignHerds`: every herd animal on the map that no herd holds, from the last, into a herd.
    fn assign_herds(&mut self, sim_world: &mut crate::World) {
        let units = self.roster(|r| r.unassigned(Herd), sim_world);
        self.assign_members(Herd, &units, sim_world);
    }

    /// `EEPlayer::AssignTowns`: every land building outside a container whose tile no town contains, from the last,
    /// into a town; then every town without a patrol group gets one.
    fn assign_towns(&mut self, sim_world: &mut crate::World) {
        let units = self.roster(|r| r.unassigned(Town), sim_world);
        self.assign_members(Town, &units, sim_world);
        self.refresh_towns(TownRefresh::Assigned, sim_world);
    }

    fn refresh_towns(&mut self, mode: TownRefresh, sim_world: &mut crate::World) {
        let mut scan = super::player_rest::PatrolScan::default();
        while let Some(route) = self.roster(|r| r.missing_patrol(mode, &mut scan), sim_world) {
            self.refresh(route, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "player_areas_tests.rs"]
mod tests;
