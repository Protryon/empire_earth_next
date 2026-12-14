//! Town and herd membership, lifecycle and patrol transfer. Scan candidate areas
//! from the back, applying changes in the original order, and draw from the
//! simulation RNG only when a holder does not settle a multiple-herd tie.

use crate::units::player::{with_ref, EeUnitsPlayerRefs, Player, PlayerHost};
use AreaKind::{Herd, Town};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaKind {
    Town,
    Herd,
}

const OFF_MAP: i64 = -10000;
pub(super) fn assignment_tile(tile: (i64, i64), building_x: i64, last: ee_base::math::types::Ge3DPoint) -> (i64, i64) {
    if building_x != OFF_MAP {
        return tile;
    }
    let floor = |v| i64::from(ee_base::math::um::floor(v) as i32);
    (floor(last.x), floor(last.y))
}

/// Actions that can mutate the set of towns, herds or units must finish before
/// a new list link is resolved. The host keeps only handles between calls.
pub trait Areas {
    fn count(&self, kind: AreaKind) -> i64;
    fn at(&self, kind: AreaKind, index: i64) -> i64;
    fn town_unit(&self, unit: i64) -> bool;
    fn animal(&self, unit: i64) -> bool;
    fn can_take(&self, kind: AreaKind, area: i64, unit: i64) -> bool;
    fn herd_has(&self, herd: i64, unit: i64) -> bool;
    fn add(&mut self, kind: AreaKind, area: i64, unit: i64) -> bool;
    fn remove(&mut self, kind: AreaKind, area: i64, unit: i64);
    fn holder(&self, unit: i64) -> i64;
    fn random(&mut self, hi: i64) -> i64;
    fn tiles(&self, area: i64) -> i64;
    fn town_contains(&self, town: i64, tile: (i64, i64)) -> bool;
    fn area_tile(&mut self, unit: i64) -> (i64, i64);
    fn assignment_tile(&self, unit: i64) -> (i64, i64);
    fn create(&mut self, kind: AreaKind, unit: i64) -> i64;
    fn publish(&mut self, area: i64);
    fn append(&mut self, kind: AreaKind, area: i64);
    fn unregister(&mut self, area: i64);
    fn erase(&mut self, kind: AreaKind, index: i64);
    fn delete(&mut self, kind: AreaKind, area: i64);
    fn merge_members(&mut self, town: i64, old: i64);
    fn group(&self, town: i64) -> i64;
    fn refresh(&mut self, town: i64);
    fn last_point(&self, group: i64) -> u64;
    fn remove_point(&mut self, group: i64, point: u64);
    fn unpatrol(&mut self, point: u64);
    fn kill(&mut self, point: u64);
    fn queue_kill(&mut self, point: u64);
    fn retain(&mut self, group: i64);
    fn release(&mut self, group: i64);
    fn next_patrol(&self, previous: i64) -> Option<(i64, u64)>;
    fn patrol_group(&self, goal: u64) -> i64;
    fn set_patrol(&mut self, goal: u64, group: i64);

    fn new_area(&mut self, kind: AreaKind, unit: i64) -> bool {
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
    fn remove_area(&mut self, kind: AreaKind, index: i64) {
        let area = self.at(kind, index);
        self.unregister(area);
        self.erase(kind, index);
        self.delete(kind, area);
    }
    fn merge(&mut self, town: i64, old: i64) -> i64 {
        self.merge_members(town, old);
        self.unregister(old);
        let Some(index) = (0..self.count(Town)).find(|&i| self.at(Town, i) == old) else { return 0 };
        self.erase(Town, index);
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
    fn repatrol(&mut self, town: i64, old: &[i64]) {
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
    fn ensure_patrol(&mut self, town: i64) {
        if self.group(town) == 0 {
            self.refresh(town);
        }
    }
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    /// unit `x`'s complex unit (0: none)
    fn complex_of(&mut self, x: i64) -> crate::units::player_units::EeUnitsPlayerUnit {
        self.h.unit_info(x as u64)
    }

    /// `EEPlayer::AddUnitToTown`: a town building joins the only town that can take it, a new town when none can,
    /// or the largest of several after it merged the others (their patrols' units moving to its patrol group).
    pub fn add_unit_to_town(&mut self, unit: i64) -> bool {
        if !self.h.areas().town_unit(unit) {
            return false;
        }
        self.h.areas().area_tile(unit);
        let mut towns = Vec::new();
        let mut i = self.h.areas().count(Town) - 1;
        while i >= 0 {
            let town = self.h.areas().at(Town, i);
            if self.h.areas().can_take(Town, town, unit) {
                towns.push(town);
            }
            i -= 1;
        }
        match towns.len() {
            0 => self.h.areas().new_area(Town, unit),
            1 => self.h.areas().add(Town, towns[0], unit),
            n => {
                let mut town = towns[n - 1];
                let mut size = self.h.areas().tiles(town);
                for &other in towns[..n - 1].iter().rev() {
                    let other_size = self.h.areas().tiles(other);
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
                    let group = self.h.areas().merge(town, other);
                    if group != 0 {
                        old_groups.push(group);
                    }
                }
                let result = self.h.areas().add(Town, town, unit);
                if !old_groups.is_empty() {
                    self.h.areas().repatrol(town, &old_groups);
                }
                result
            }
        }
    }

    /// `EEPlayer::AddUnitToHerd`: a herd animal on the map joins (unless a herd holds it already) a new herd when
    /// none can take it, the only one that can, or of several the one holding its holder, else one at random.
    pub fn add_unit_to_herd(&mut self, unit: i64) -> bool {
        if !self.h.areas().animal(unit) {
            return false;
        }
        let mut herds = Vec::new();
        let mut i = self.h.areas().count(Herd) - 1;
        while i >= 0 {
            let herd = self.h.areas().at(Herd, i);
            if self.h.areas().can_take(Herd, herd, unit) {
                herds.push(herd);
            }
            if self.h.areas().herd_has(herd, unit) {
                return true;
            }
            i -= 1;
        }
        match herds.len() {
            0 => self.h.areas().new_area(Herd, unit),
            1 => self.h.areas().add(Herd, herds[0], unit),
            n => {
                let mut index: i64 = -1;
                let holder = self.h.areas().holder(unit);
                if holder != 0 {
                    index = n as i64 - 1;
                    while index >= 0 && !self.h.areas().herd_has(herds[index as usize], holder) {
                        index -= 1;
                    }
                }
                if index == -1 {
                    index = self.h.areas().random(n as i64 - 1);
                }
                let herd = herds.get(index as usize).copied().unwrap_or(0);
                self.h.areas().add(Herd, herd, unit)
            }
        }
    }

    /// `EEPlayer::RemoveUnitFromHerd`: out of every herd holding it; a herd left without tiles is dropped.
    pub fn remove_unit_from_herd(&mut self, unit: i64) {
        if !self.h.areas().animal(unit) {
            return;
        }
        let mut i = self.h.areas().count(Herd) - 1;
        while i >= 0 {
            let herd = self.h.areas().at(Herd, i);
            if self.h.areas().herd_has(herd, unit) {
                self.h.areas().remove(Herd, herd, unit);
                if self.h.areas().tiles(herd) == 0 {
                    self.h.areas().remove_area(Herd, i);
                }
            }
            i -= 1;
        }
    }

    /// `EEPlayer::RemoveUnitFromTown`: a town building out of every town containing its area tile; a town left
    /// without tiles is dropped.
    pub fn remove_unit_from_town(&mut self, unit: i64) {
        if !self.h.areas().town_unit(unit) {
            return;
        }
        let tile = self.h.areas().area_tile(unit);
        let mut i = self.h.areas().count(Town) - 1;
        while i >= 0 {
            let town = self.h.areas().at(Town, i);
            if self.h.areas().town_contains(town, tile) {
                self.h.areas().remove(Town, town, unit);
                if self.h.areas().tiles(town) == 0 {
                    self.h.areas().remove_area(Town, i);
                }
            }
            i -= 1;
        }
    }

    /// `EEPlayer::AssignHerds`: every herd animal on the map that no herd holds, from the last, into a herd.
    pub fn assign_herds(&mut self) {
        let mut units = Vec::new();
        let mut previous = 0;
        while let Some((x, unit)) = self.h.next_unit_info(previous) {
            previous = x;
            let c = unit.complex as i64;
            if c != 0 && self.h.areas().animal(c) {
                let mut found = false;
                let mut i = self.h.areas().count(Herd) - 1;
                while i >= 0 && !found {
                    let herd = self.h.areas().at(Herd, i);
                    found = self.h.areas().herd_has(herd, c);
                    i -= 1;
                }
                if !found {
                    units.push(c);
                }
            }
        }
        for &c in units.iter().rev() {
            self.add_unit_to_herd(c);
        }
    }

    /// `EEPlayer::AssignTowns`: every land building outside a container whose tile no town contains, from the last,
    /// into a town; then every town without a patrol group gets one.
    pub fn assign_towns(&mut self) {
        let mut units = Vec::new();
        let mut previous = 0;
        while let Some((x, u)) = self.h.next_unit_info(previous) {
            previous = x;
            let c = u.complex as i64;
            if c != 0 {
                let cu = self.complex_of(c);
                if cu.land_building && cu.container == 0 {
                    let tile = self.h.areas().assignment_tile(x);
                    if tile.0 != OFF_MAP {
                        let mut found = false;
                        let mut i = self.h.areas().count(Town) - 1;
                        while i >= 0 && !found {
                            let town = self.h.areas().at(Town, i);
                            found = self.h.areas().town_contains(town, tile);
                            i -= 1;
                        }
                        if !found {
                            units.push(c);
                        }
                    }
                }
            }
        }
        for &c in units.iter().rev() {
            self.add_unit_to_town(c);
        }
        let mut k = self.h.areas().count(Town) - 1;
        while k >= 0 {
            let town = self.h.areas().at(Town, k);
            if town != 0 {
                self.h.areas().ensure_patrol(town);
            }
            k -= 1;
        }
    }
}

impl EeUnitsPlayerRefs {
    pub fn assign_herds(&self) {
        with_ref(self, |p| p.assign_herds());
    }
    pub fn assign_towns(&self) {
        with_ref(self, |p| p.assign_towns());
    }
}

#[cfg(test)]
#[path = "player_areas_tests.rs"]
mod tests;
