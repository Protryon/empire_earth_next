//! Adapt the search walk to its region table and the live unit search.
//! Candidate reads stay on the caller's side of each gameplay callback.

use crate::combat::search::*;
use crate::combat::walks::EeCombatHandle;

/// The calls of a search that are not reads of the views (see `SearchHost`).
pub trait SearchCallbacks {
    fn unit_tile(&mut self, unit: EeCombatHandle) -> (i32, i32);
    fn target(&mut self, unit: EeCombatHandle) -> EeCombatSearchTarget;
    fn list_links(&mut self, unit: EeCombatHandle) -> [EeCombatHandle; 2];
    fn dummy_head(&mut self, unit: EeCombatHandle) -> bool;
    fn region_position(&mut self, unit: EeCombatHandle, area: &EeCombatSearchIn) -> Option<(f32, f32)>;
    fn region_target(&mut self, unit: EeCombatHandle, area: Option<&EeCombatSearchIn>) -> Option<EeCombatSearchTarget>;
    fn visible_target(&mut self, unit: EeCombatHandle, list: bool) -> bool;
    fn priest(&mut self, unit: EeCombatHandle) -> bool;
    fn can_priest_convert(&mut self, unit: EeCombatHandle) -> bool;
    fn can_attack_class(&mut self, unit: EeCombatHandle) -> bool;
    fn ignored(&mut self, unit: EeCombatHandle) -> bool;
    fn attacks_unit(&mut self, unit: EeCombatHandle) -> bool;
    fn hit_distance_squared(&mut self, unit: EeCombatHandle, x: f32, y: f32) -> f32;
    fn attack_factor(&mut self, unit: EeCombatHandle) -> f32;
    fn line_blocked(&mut self, unit: EeCombatHandle) -> bool;
    fn reachable(&mut self, unit: EeCombatHandle) -> bool;
    fn ignore(&mut self, unit: EeCombatHandle);
    fn trace(&mut self, unit: EeCombatHandle, code: i32, score: i32);
}

/// The searches' world: the map's unit regions (`gWorld.mMap->mUnitRegions`, regions.rs, live for the search) and
/// the callbacks.
pub struct SearchWorld<'r, 'c, C: SearchCallbacks + ?Sized> {
    pub unit_regions: Option<&'r crate::combat::regions::EeCombatUnitRegions>,
    pub calls: &'c mut C,
}

#[cfg(not(test))]
impl<C: SearchCallbacks + ?Sized> SearchWorld<'_, '_, C> {
    fn table(&self) -> &crate::combat::regions::EeCombatUnitRegions {
        self.unit_regions.expect("unit_regions required for region search")
    }
}

#[cfg(not(test))]
impl<C: SearchCallbacks + ?Sized> SearchHost for SearchWorld<'_, '_, C> {
    fn regions(&mut self, left: i32, top: i32, right: i32, bottom: i32) -> (i32, i32, i32, i32) {
        self.table().rect(left, top, right, bottom)
    }
    fn region_len(&mut self, x: i32, y: i32) -> i32 {
        self.table().region(x as u32, y as u32).map_or(-1, |r| r.len() as i32)
    }
    fn region_unit(&mut self, x: i32, y: i32, index: i32) -> EeCombatHandle {
        self.table().region(x as u32, y as u32).map_or(0, |r| r[index as usize])
    }
    fn unit_tile(&mut self, unit: EeCombatHandle) -> (i32, i32) {
        self.calls.unit_tile(unit)
    }
    fn region_position(&mut self, unit: EeCombatHandle, area: &EeCombatSearchIn) -> Option<(f32, f32)> {
        self.calls.region_position(unit, area)
    }
    fn region_target(&mut self, unit: EeCombatHandle, area: Option<&EeCombatSearchIn>) -> Option<EeCombatSearchTarget> {
        self.calls.region_target(unit, area)
    }
    fn list_links(&mut self, unit: EeCombatHandle) -> [EeCombatHandle; 2] {
        self.calls.list_links(unit)
    }
    fn dummy_head(&mut self, unit: EeCombatHandle) -> bool {
        self.calls.dummy_head(unit)
    }
    fn visible_target(&mut self, t: u64, list: bool) -> bool {
        self.calls.visible_target(t, list)
    }
    fn priest(&mut self, t: u64) -> bool {
        self.calls.priest(t)
    }
    fn can_priest_convert(&mut self, t: u64) -> bool {
        self.calls.can_priest_convert(t)
    }
    fn can_attack_class(&mut self, t: u64) -> bool {
        self.calls.can_attack_class(t)
    }
    fn ignored(&mut self, t: u64) -> bool {
        self.calls.ignored(t)
    }
    fn attacks_unit(&mut self, t: u64) -> bool {
        self.calls.attacks_unit(t)
    }
    fn target(&mut self, unit: EeCombatHandle) -> EeCombatSearchTarget {
        self.calls.target(unit)
    }
    fn hit_distance_squared(&mut self, unit: EeCombatHandle, x: f32, y: f32) -> f32 {
        self.calls.hit_distance_squared(unit, x, y)
    }
    fn attack_factor(&mut self, unit: EeCombatHandle) -> f32 {
        self.calls.attack_factor(unit)
    }
    fn line_blocked(&mut self, unit: EeCombatHandle) -> bool {
        self.calls.line_blocked(unit)
    }
    fn reachable(&mut self, unit: EeCombatHandle) -> bool {
        self.calls.reachable(unit)
    }
    fn ignore(&mut self, unit: EeCombatHandle) {
        self.calls.ignore(unit)
    }
    fn trace(&mut self, unit: EeCombatHandle, code: i32, score: i32) {
        self.calls.trace(unit, code, score)
    }
}
