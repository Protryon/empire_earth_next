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

/// Candidate lists are built in reverse roster order. The random stream
/// travels with a tie so tracing a draw never holds a World borrow.
pub enum HerdChoice<D> {
    Rejected,
    Present,
    New,
    Join(u64),
    Draw(Vec<u64>, D),
}

pub(super) fn herd_choice<D>(
    herds: &[u64],
    unit: u64,
    holder: u64,
    mut can_take: impl FnMut(u64) -> bool,
    mut contains: impl FnMut(u64, u64) -> bool,
    draw: impl FnOnce() -> D,
) -> HerdChoice<D> {
    let mut candidates = Vec::new();
    for &herd in herds.iter().rev() {
        if can_take(herd) {
            candidates.push(herd)
        }
        if contains(herd, unit) {
            return HerdChoice::Present;
        }
    }
    match candidates.as_slice() {
        [] => HerdChoice::New,
        [only] => HerdChoice::Join(*only),
        _ => match candidates.iter().rev().copied().find(|&herd| holder != 0 && contains(herd, holder)) {
            Some(h) => HerdChoice::Join(h),
            None => HerdChoice::Draw(candidates, draw()),
        },
    }
}

/// Borrowed roster decisions. No mutation, draw, or unit callbacks during a scan.
pub trait AreaRoster {
    type Draw;
    fn unassigned(&self, kind: AreaKind) -> Vec<u64>;
    fn previous_area(&self, kind: AreaKind, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, u64)>;
    fn town_tile(&self, unit: u64) -> Option<(i32, i32)>;
    fn town_accepts(&mut self, town: u64, unit: u64) -> bool;
    fn herd_choice(&self, unit: u64) -> HerdChoice<Self::Draw>;
    fn animal(&self, unit: u64) -> bool;
    fn herd_has(&self, herd: u64, unit: u64) -> bool;
    fn tiles(&self, area: u64) -> i32;
    fn group(&self, town: u64) -> u64;
    fn next_patrol(&self, previous: u64) -> Option<(u64, u64)>;

    fn towns_for(&mut self, unit: u64) -> Option<(Vec<u64>, u64)> {
        self.town_tile(unit)?;
        let mut towns = Vec::new();
        let mut before = usize::MAX;
        while let Some((index, town)) = self.previous_area(Town, before, None) {
            before = index;
            if self.town_accepts(town, unit) {
                towns.push(town)
            }
        }
        let largest = match towns.as_slice() {
            [] => 0,
            [town] => *town,
            _ => towns.iter().rev().copied().min_by_key(|&t| std::cmp::Reverse(self.tiles(t))).unwrap(),
        };
        Some((towns, largest))
    }
}

pub trait Areas {
    type Draw;
    type Records<'w>: AreaRoster<Draw = Self::Draw>;
    fn roster<R>(&mut self, scan: impl FnOnce(&mut Self::Records<'_>) -> R) -> R;
    fn draw(&mut self, source: Self::Draw, hi: i32) -> i32;
    fn add(&mut self, kind: AreaKind, area: u64, unit: u64) -> bool;
    fn remove(&mut self, kind: AreaKind, area: u64, unit: u64);
    fn create(&mut self, kind: AreaKind, unit: u64) -> u64;
    fn publish(&mut self, area: u64);
    fn append(&mut self, kind: AreaKind, area: u64);
    /// Unregister first, then remove the original slot or find a merged town by handle.
    fn erase(&mut self, kind: AreaKind, area: u64, index: Option<usize>) -> bool;
    fn delete(&mut self, kind: AreaKind, area: u64);
    fn merge_members(&mut self, town: u64, old: u64);
    fn refresh(&mut self, town: u64);
    fn take_last_or_retain(&mut self, group: u64) -> Option<u64>;
    fn unpatrol(&mut self, point: u64);
    fn kill(&mut self, point: u64);
    fn queue_kill(&mut self, point: u64);
    fn release(&mut self, group: u64);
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
    fn remove_if_empty(&mut self, kind: AreaKind, index: usize, removed_from: u64) {
        let Some((slot, area)) = self.roster(|r| {
            if r.tiles(removed_from) != 0 {
                return None;
            }
            r.previous_area(kind, index + 1, None)
        }) else {
            return;
        };
        if slot != index {
            return;
        }
        self.erase(kind, area, Some(index));
        self.delete(kind, area);
    }
    fn merge(&mut self, town: u64, old: u64) -> u64 {
        self.merge_members(town, old);
        if !self.erase(Town, old, None) {
            return 0;
        }
        let group = self.roster(|r| r.group(old));
        if group != 0 {
            while let Some(point) = self.take_last_or_retain(group) {
                self.unpatrol(point);
                self.kill(point);
                self.queue_kill(point);
            }
        }
        self.delete(Town, old);
        group
    }
    fn repatrol(&mut self, town: u64, old: &[u64]) {
        let group = self.roster(|r| r.group(town));
        if group == 0 {
            return;
        }
        let mut previous = 0;
        while let Some((unit, goal)) = self.roster(|r| r.next_patrol(previous)) {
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
        if self.roster(|r| r.group(town)) == 0 {
            self.refresh(town);
        }
    }
    /// `EEPlayer::AddUnitToTown`: a town building joins the only town that can take it, a new town when none can,
    /// or the largest of several after it merged the others (their patrols' units moving to its patrol group).
    fn add_unit_to_town(&mut self, unit: u64) -> bool {
        let Some((towns, town)) = self.roster(|r| r.towns_for(unit)) else { return false };
        match towns.len() {
            0 => self.new_area(Town, unit),
            1 => self.add(Town, town, unit),
            _ => {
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
        let herd = match self.roster(|r| r.herd_choice(unit)) {
            HerdChoice::Rejected => return false,
            HerdChoice::Present => return true,
            HerdChoice::New => return self.new_area(Herd, unit),
            HerdChoice::Join(h) => h,
            HerdChoice::Draw(candidates, source) => {
                let i = self.draw(source, candidates.len() as i32 - 1);
                candidates.get(i as usize).copied().unwrap_or(0)
            }
        };
        self.add(Herd, herd, unit)
    }

    /// `EEPlayer::RemoveUnitFromHerd`: out of every herd holding it; a herd left without tiles is dropped.
    fn remove_unit_from_herd(&mut self, unit: u64) {
        let mut before = usize::MAX;
        while let Some((i, herd)) = self.roster(|r| {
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
        }) {
            self.remove(Herd, herd, unit);
            self.remove_if_empty(Herd, i, herd);
        }
    }

    /// `EEPlayer::RemoveUnitFromTown`: a town building out of every town containing its area tile; a town left
    /// without tiles is dropped.
    fn remove_unit_from_town(&mut self, unit: u64) {
        let Some(tile) = self.roster(|r| r.town_tile(unit)) else { return };
        let mut before = usize::MAX;
        while let Some((index, town)) = self.roster(|r| r.previous_area(Town, before, Some(tile))) {
            before = index;
            self.remove(Town, town, unit);
            self.remove_if_empty(Town, index, town);
        }
    }

    /// `EEPlayer::AssignHerds`: every herd animal on the map that no herd holds, from the last, into a herd.
    fn assign_herds(&mut self) {
        for unit in self.roster(|r| r.unassigned(Herd)).into_iter().rev() {
            self.add_unit_to_herd(unit);
        }
    }

    /// `EEPlayer::AssignTowns`: every land building outside a container whose tile no town contains, from the last,
    /// into a town; then every town without a patrol group gets one.
    fn assign_towns(&mut self) {
        for unit in self.roster(|r| r.unassigned(Town)).into_iter().rev() {
            self.add_unit_to_town(unit);
        }
        let mut before = usize::MAX;
        while let Some(town) = self.roster(|r| {
            while let Some((i, town)) = r.previous_area(Town, before, None) {
                before = i;
                if town != 0 && r.group(town) == 0 {
                    return Some(town);
                }
            }
            None
        }) {
            self.refresh(town)
        }
    }
}

#[cfg(test)]
#[path = "player_areas_tests.rs"]
mod tests;
