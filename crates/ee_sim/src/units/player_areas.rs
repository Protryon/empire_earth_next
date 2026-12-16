//! Town and herd membership, lifecycle and patrol transfer. Scan candidate areas
//! from the back, applying changes in the original order, and draw from the
//! simulation RNG only when a holder does not settle a multiple-herd tie.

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

pub(super) fn reserve(world: &mut crate::World, kind: AreaKind, player: u64, unit: u64) -> Option<Reservation> {
    match kind {
        Town => {
            use crate::astar::objects::PlayerArea;
            use crate::cp::town::EeTownFields;
            world.area_ids.town = world.area_ids.town.wrapping_add(1);
            let id = world.area_ids.town;
            let handle = EeTownFields::allocate(world, player);
            // A fresh town has no patrol to release. Its counters and continent are already zero.
            let town = &mut world.towns_mut().get_mut(handle).expect("new town").town;
            town.mTownID = id;
            town.mReach = 0x100;
            Some(Reservation::Town(handle))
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

/// Candidates are collected back to front. Search in roster order for the
/// holder's herd, drawing only if no herd contains the holder.
pub(super) fn holders_herd(candidates: &[u64], holder: u64, mut contains: impl FnMut(u64, u64) -> bool) -> Option<u64> {
    candidates.iter().rev().copied().find(|&herd| holder != 0 && contains(herd, holder))
}

/// Drawing may invoke a trace observer. Leave the membership scan first.
pub(super) fn choose_herd(candidates: &[u64], preferred: Option<u64>, draw: impl FnOnce(i32) -> i32) -> u64 {
    preferred.unwrap_or_else(|| {
        let i = draw(candidates.len() as i32 - 1);
        candidates.get(i as usize).copied().unwrap_or(0)
    })
}

/// Actions that can mutate the set of towns, herds or units must finish before
/// a new list link is resolved. The host keeps only handles between calls.
pub trait Areas {
    /// Finish the read-only assignment pass before adding any units.
    fn unassigned(&self, kind: AreaKind) -> Vec<u64>;
    /// Search the current roster again after each operation that can change it.
    fn previous_area(&self, kind: AreaKind, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, u64)>;
    fn town_unit(&self, unit: u64) -> bool;
    fn animal(&self, unit: u64) -> bool;
    fn can_take(&self, kind: AreaKind, area: u64, unit: u64) -> bool;
    fn herd_has(&self, herd: u64, unit: u64) -> bool;
    fn add(&mut self, kind: AreaKind, area: u64, unit: u64) -> bool;
    fn remove(&mut self, kind: AreaKind, area: u64, unit: u64);
    fn choose_herd(&mut self, unit: u64, candidates: &[u64]) -> u64;
    fn tiles(&self, area: u64) -> i32;
    fn area_tile(&mut self, unit: u64) -> (i32, i32);
    fn create(&mut self, kind: AreaKind, unit: u64) -> u64;
    fn publish(&mut self, area: u64);
    fn append(&mut self, kind: AreaKind, area: u64);
    fn unregister(&mut self, area: u64);
    /// Removal uses the original slot. A merge looks up the old town by handle.
    fn erase(&mut self, kind: AreaKind, area: u64, index: Option<usize>) -> bool;
    fn delete(&mut self, kind: AreaKind, area: u64);
    fn merge_members(&mut self, town: u64, old: u64);
    fn group(&self, town: u64) -> u64;
    fn refresh(&mut self, town: u64);
    fn last_point(&self, group: u64) -> u64;
    fn remove_point(&mut self, group: u64, point: u64);
    fn unpatrol(&mut self, point: u64);
    fn kill(&mut self, point: u64);
    fn queue_kill(&mut self, point: u64);
    fn retain(&mut self, group: u64);
    fn release(&mut self, group: u64);
    fn next_patrol(&self, previous: u64) -> Option<(u64, u64)>;
    fn patrol_group(&self, goal: u64) -> u64;
    fn set_patrol(&mut self, goal: u64, group: u64);

    fn new_area(&mut self, kind: AreaKind, unit: u64) -> bool {
        let area = self.create(kind, unit);
        if area == 0 {
            return false;
        }
        self.publish(area);
        let added = self.add(kind, area, unit);
        if added {
            self.append(kind, area);
        } else {
            self.delete(kind, area);
        }
        added
    }
    fn remove_area(&mut self, kind: AreaKind, index: usize) {
        let Some((slot, area)) = self.previous_area(kind, index + 1, None) else { return };
        if slot != index {
            return;
        }
        self.unregister(area);
        self.erase(kind, area, Some(index));
        self.delete(kind, area);
    }
    fn merge(&mut self, town: u64, old: u64) -> u64 {
        self.merge_members(town, old);
        self.unregister(old);
        if !self.erase(Town, old, None) {
            return 0;
        }
        let group = self.group(old);
        if group != 0 {
            loop {
                let point = self.last_point(group);
                if point == 0 {
                    break;
                }
                self.remove_point(group, point);
                self.unpatrol(point);
                self.kill(point);
                self.queue_kill(point);
            }
            self.retain(group);
        }
        self.delete(Town, old);
        group
    }
    fn repatrol(&mut self, town: u64, old: &[u64]) {
        let group = self.group(town);
        if group == 0 {
            return;
        }
        let mut previous = 0;
        while let Some((unit, goal)) = self.next_patrol(previous) {
            previous = unit;
            let current = self.patrol_group(goal);
            if current != 0 && old.contains(&current) {
                self.set_patrol(goal, group);
            }
        }
        for &g in old {
            self.release(g);
        }
    }
    fn ensure_patrol(&mut self, town: u64) {
        if self.group(town) == 0 {
            self.refresh(town);
        }
    }
    /// `EEPlayer::AddUnitToTown`: a town building joins the only town that can take it, a new town when none can,
    /// or the largest of several after it merged the others (their patrols' units moving to its patrol group).
    fn add_unit_to_town(&mut self, unit: u64) -> bool {
        if !self.town_unit(unit) {
            return false;
        }
        self.area_tile(unit);
        let mut towns = Vec::new();
        let mut before = usize::MAX;
        while let Some((i, town)) = self.previous_area(Town, before, None) {
            before = i;
            if self.can_take(Town, town, unit) {
                towns.push(town);
            }
        }
        match towns.len() {
            0 => self.new_area(Town, unit),
            1 => self.add(Town, towns[0], unit),
            n => {
                let mut town = towns[n - 1];
                let mut size = self.tiles(town);
                for &other in towns[..n - 1].iter().rev() {
                    let other_size = self.tiles(other);
                    if size < other_size {
                        town = other;
                        size = other_size;
                    }
                }
                let mut old_groups = Vec::new();
                for &other in towns.iter().rev() {
                    if other == town {
                        continue;
                    }
                    let group = self.merge(town, other);
                    if group != 0 {
                        old_groups.push(group);
                    }
                }
                let result = self.add(Town, town, unit);
                if !old_groups.is_empty() {
                    self.repatrol(town, &old_groups);
                }
                result
            }
        }
    }

    /// `EEPlayer::AddUnitToHerd`: a herd animal on the map joins (unless a herd holds it already) a new herd when
    /// none can take it, the only one that can, or of several the one holding its holder, else one at random.
    fn add_unit_to_herd(&mut self, unit: u64) -> bool {
        if !self.animal(unit) {
            return false;
        }
        let mut herds = Vec::new();
        let mut before = usize::MAX;
        while let Some((i, herd)) = self.previous_area(Herd, before, None) {
            before = i;
            if self.can_take(Herd, herd, unit) {
                herds.push(herd);
            }
            if self.herd_has(herd, unit) {
                return true;
            }
        }
        match herds.len() {
            0 => self.new_area(Herd, unit),
            1 => self.add(Herd, herds[0], unit),
            _ => {
                let herd = self.choose_herd(unit, &herds);
                self.add(Herd, herd, unit)
            }
        }
    }

    /// `EEPlayer::RemoveUnitFromHerd`: out of every herd holding it; a herd left without tiles is dropped.
    fn remove_unit_from_herd(&mut self, unit: u64) {
        if !self.animal(unit) {
            return;
        }
        let mut before = usize::MAX;
        while let Some((i, herd)) = self.previous_area(Herd, before, None) {
            before = i;
            if self.herd_has(herd, unit) {
                self.remove(Herd, herd, unit);
                if self.tiles(herd) == 0 {
                    self.remove_area(Herd, i);
                }
            }
        }
    }

    /// `EEPlayer::RemoveUnitFromTown`: a town building out of every town containing its area tile; a town left
    /// without tiles is dropped.
    fn remove_unit_from_town(&mut self, unit: u64) {
        if !self.town_unit(unit) {
            return;
        }
        let tile = self.area_tile(unit);
        let mut before = usize::MAX;
        while let Some((index, town)) = self.previous_area(Town, before, Some(tile)) {
            before = index;
            self.remove(Town, town, unit);
            if self.tiles(town) == 0 {
                self.remove_area(Town, index);
            }
        }
    }

    /// `EEPlayer::AssignHerds`: every herd animal on the map that no herd holds, from the last, into a herd.
    fn assign_herds(&mut self) {
        for unit in self.unassigned(Herd).into_iter().rev() {
            self.add_unit_to_herd(unit);
        }
    }

    /// `EEPlayer::AssignTowns`: every land building outside a container whose tile no town contains, from the last,
    /// into a town; then every town without a patrol group gets one.
    fn assign_towns(&mut self) {
        for unit in self.unassigned(Town).into_iter().rev() {
            self.add_unit_to_town(unit);
        }
        let mut before = usize::MAX;
        while let Some((i, town)) = self.previous_area(Town, before, None) {
            before = i;
            if town != 0 {
                self.ensure_patrol(town);
            }
        }
    }
}

#[cfg(test)]
#[path = "player_areas_tests.rs"]
mod tests;
