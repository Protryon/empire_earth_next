//! Town and herd membership, lifecycle and patrol transfer. Scan candidate areas
//! from the back, applying changes in the original order, and draw from the
//! simulation RNG only when a holder does not settle a multiple-herd tie.

use super::player_rest::TownRefresh;
use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use AreaKind::{Herd, Town};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaKind {
    Town,
    Herd,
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
    Town(u64),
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
            town.mTownID = id;
            town.mReach = 0x100;
            Some(Reservation::Town(handle.raw_u64()))
        }
        Herd => {
            let u = world.units().get_by_handle(unit)?;
            let animal = world.class(u.unit.mUnitClass?)?.fields.mAnimalID;
            world.area_ids.herd = world.area_ids.herd.wrapping_add(1);
            Some(Reservation::Herd { animal, id: world.area_ids.herd })
        }
    }
}

pub(super) const OFF_MAP: i32 = -10000;
pub(super) fn assignment_tile(tile: (i32, i32), building_x: i32, last: ee_base::math::types::Ge3DPoint) -> (i32, i32) {
    if building_x != OFF_MAP {
        return tile;
    }
    let floor = |v| ee_base::math::um::floor(v) as i32;
    (floor(last.x), floor(last.y))
}

pub enum Membership {
    Rejected,
    Present,
    NewHerd { animal: i32, id: u16 },
    NewTown(u64),
    Merge { town: u64, candidates: Vec<u64> },
    Join(u64),
}

/// Keep only candidate IDs, in reverse roster order. Resolve a tie after
/// releasing the roster so a trace callback can change the current herds.
pub struct HerdTie(Vec<u64>);
pub type AreaChoice = std::ops::ControlFlow<Membership, HerdTie>;

impl HerdTie {
    pub(super) fn choose(self, draw: impl FnOnce(i32) -> i32) -> Membership {
        let index = draw(self.0.len() as i32 - 1);
        Membership::Join(self.0.get(index as usize).copied().unwrap_or(0))
    }
}

pub(super) fn herd_choice(
    herds: &[u64],
    unit: UnitHandle,
    holder: Option<UnitHandle>,
    mut can_take: impl FnMut(u64) -> bool,
    mut contains: impl FnMut(u64, UnitHandle) -> bool,
) -> Option<AreaChoice> {
    use std::ops::ControlFlow::{Break, Continue};
    let mut candidates = Vec::new();
    for &herd in herds.iter().rev() {
        if can_take(herd) {
            candidates.push(herd)
        }
        if contains(herd, unit) {
            return Some(Break(Membership::Present));
        }
    }
    Some(match candidates.as_slice() {
        [] => return None,
        [only] => Break(Membership::Join(*only)),
        _ => match candidates.iter().rev().copied().find(|&herd| holder.is_some_and(|holder| contains(herd, holder))) {
            Some(h) => Break(Membership::Join(h)),
            None => Continue(HerdTie(candidates)),
        },
    })
}

/// Roster edits and decisions with no intervening draw or unit callback.
pub trait AreaRoster {
    type Patrol;
    fn unassigned(&self, kind: AreaKind) -> Vec<UnitHandle>;
    fn previous_area(&self, kind: AreaKind, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, u64)>;
    fn town_tile(&self, unit: UnitHandle) -> Option<(i32, i32)>;
    fn town_accepts(&mut self, town: u64, unit: UnitHandle) -> bool;
    fn herd_choice(&mut self, unit: UnitHandle) -> AreaChoice;

    fn plan_member(&mut self, kind: AreaKind, unit: UnitHandle, pending: Option<u64>) -> AreaChoice {
        if let Some(area) = pending {
            self.append(kind, area);
        }
        match kind {
            Town => std::ops::ControlFlow::Break(self.towns_for(unit)),
            Herd => self.herd_choice(unit),
        }
    }
    fn animal(&self, unit: UnitHandle) -> bool;
    fn herd_has(&self, herd: u64, unit: UnitHandle) -> bool;
    fn tiles(&self, area: u64) -> i32;
    fn group(&self, town: u64) -> Option<PatrolGroupId>;
    fn missing_patrol(&mut self, mode: TownRefresh, scan: &mut super::player_rest::PatrolScan) -> Option<Self::Patrol>;
    fn next_patrol(&self, previous: Option<UnitHandle>) -> Option<(UnitHandle, GoalId)>;

    /// Unregister first, then remove the original slot or find a merged town by handle.
    fn erase(&mut self, kind: AreaKind, area: u64, index: Option<usize>) -> bool;
    fn take_last_or_retain(&mut self, group: PatrolGroupId) -> Option<UnitHandle>;
    fn publish(&mut self, area: u64);
    fn new_town(&mut self, unit: UnitHandle) -> u64;

    fn append(&mut self, kind: AreaKind, area: u64);
    fn towns_for(&mut self, unit: UnitHandle) -> Membership {
        if self.town_tile(unit).is_none() {
            return Membership::Rejected;
        }
        let mut towns = Vec::new();
        let mut before = usize::MAX;
        while let Some((index, town)) = self.previous_area(Town, before, None) {
            before = index;
            if self.town_accepts(town, unit) {
                towns.push(town)
            }
        }
        match towns.as_slice() {
            [] => {
                let town = self.new_town(unit);
                if town == 0 {
                    return Membership::Rejected;
                }
                self.publish(town);
                Membership::NewTown(town)
            }
            [town] => Membership::Join(*town),
            _ => {
                let town = towns.iter().rev().copied().min_by_key(|&t| std::cmp::Reverse(self.tiles(t))).unwrap();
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
        pending: Option<u64>,
        sim_world: &mut crate::World,
    ) -> Membership;
    fn add(&mut self, kind: AreaKind, area: u64, unit: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn remove(&mut self, kind: AreaKind, area: u64, unit: UnitHandle, sim_world: &mut crate::World);
    fn create_herd(&mut self, animal: i32, id: u16, sim_world: &mut crate::World) -> u64;
    fn delete(&mut self, kind: AreaKind, area: u64, sim_world: &mut crate::World);
    fn merge_members(&mut self, town: u64, old: u64, sim_world: &mut crate::World);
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
                while let Some((index, area)) = r.previous_area(kind, before, None) {
                    before = index;
                    if area != 0 {
                        r.publish(area)
                    }
                }
            },
            sim_world,
        )
    }

    fn remove_if_empty(&mut self, kind: AreaKind, index: usize, removed_from: u64, sim_world: &mut crate::World) {
        let Some(area) = self.roster(
            |r| {
                if r.tiles(removed_from) != 0 {
                    return None;
                }
                let (slot, area) = r.previous_area(kind, index + 1, None)?;
                if slot != index {
                    return None;
                }
                r.erase(kind, area, Some(index));
                Some(area)
            },
            sim_world,
        ) else {
            return;
        };
        self.delete(kind, area, sim_world);
    }
    fn merge(&mut self, town: u64, old: u64, sim_world: &mut crate::World) -> Option<PatrolGroupId> {
        self.merge_members(town, old, sim_world);
        let (group, mut next) = self.roster(
            |r| {
                if !r.erase(Town, old, None) {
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
        self.delete(Town, old, sim_world);
        group
    }
    fn repatrol(&mut self, town: u64, old: &[PatrolGroupId], sim_world: &mut crate::World) {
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
                Membership::NewTown(town) => town,
                Membership::NewHerd { animal, id } => {
                    // Birth and herd-size draws can reenter the simulation.
                    let herd = self.create_herd(animal, id, sim_world);
                    if herd == 0 {
                        added = false;
                        continue;
                    }
                    self.roster(|r| r.publish(herd), sim_world);
                    herd
                }
                Membership::Join(area) => {
                    added = self.add(kind, area, unit, sim_world);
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
                    added = self.add(Town, town, unit, sim_world);
                    if !old_groups.is_empty() {
                        self.repatrol(town, &old_groups, sim_world)
                    }
                    continue;
                }
            };
            added = self.add(kind, area, unit, sim_world);
            if added {
                pending = Some(area)
            } else {
                self.delete(kind, area, sim_world)
            }
        }
        if let Some(area) = pending {
            self.roster(|r| r.append(kind, area), sim_world)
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
                while let Some((index, h)) = r.previous_area(Herd, before, None) {
                    before = index;
                    if r.herd_has(h, unit) {
                        return Some((index, h));
                    }
                }
                None
            },
            sim_world,
        ) {
            self.remove(Herd, herd, unit, sim_world);
            self.remove_if_empty(Herd, i, herd, sim_world);
        }
    }

    /// `EEPlayer::RemoveUnitFromTown`: a town building out of every town containing its area tile; a town left
    /// without tiles is dropped.
    fn remove_unit_from_town(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        let Some(tile) = self.roster(|r| r.town_tile(unit), sim_world) else { return };
        let mut before = usize::MAX;
        while let Some((index, town)) = self.roster(|r| r.previous_area(Town, before, Some(tile)), sim_world) {
            before = index;
            self.remove(Town, town, unit, sim_world);
            self.remove_if_empty(Town, index, town, sim_world);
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
