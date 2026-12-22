//! Adapt the search walk to its region table and the live unit search.
//! Candidate reads stay on the caller's side of each gameplay callback.

use crate::combat::search::*;
use crate::ids::UnitHandle;

/// The calls of a search that are not reads of the views (see `SearchHost`).
pub trait SearchCallbacks {
    fn unit_tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> (i32, i32);
    fn target(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeCombatSearchTarget;
    fn list_links(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [Option<UnitHandle>; 2];
    fn dummy_head(&mut self, unit: Option<UnitHandle>) -> bool;
    fn region_position(
        &mut self,
        unit: Option<UnitHandle>,
        area: &EeCombatSearchIn,
        sim_world: &crate::World,
    ) -> Option<(f32, f32)>;
    fn region_target(
        &mut self,
        unit: Option<UnitHandle>,
        area: Option<&EeCombatSearchIn>,
        sim_world: &crate::World,
    ) -> Option<EeCombatSearchTarget>;
    fn visible_target(&mut self, unit: Option<UnitHandle>, list: bool, sim_world: &mut crate::World) -> bool;
    fn priest(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn can_priest_convert(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn can_attack_class(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn ignored(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn attacks_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn hit_distance_squared(&mut self, unit: Option<UnitHandle>, x: f32, y: f32, sim_world: &mut crate::World) -> f32;
    fn attack_factor(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32;
    fn line_blocked(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn reachable(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn ignore(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn trace(&mut self, unit: Option<UnitHandle>, code: i32, score: i32, sim_world: &crate::World);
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
    fn region_unit(&mut self, x: i32, y: i32, index: i32) -> Option<UnitHandle> {
        self.table().region(x as u32, y as u32).and_then(|r| r[index as usize])
    }
    fn unit_tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> (i32, i32) {
        self.calls.unit_tile(unit, sim_world)
    }
    fn region_position(
        &mut self,
        unit: Option<UnitHandle>,
        area: &EeCombatSearchIn,
        sim_world: &crate::World,
    ) -> Option<(f32, f32)> {
        self.calls.region_position(unit, area, sim_world)
    }
    fn region_target(
        &mut self,
        unit: Option<UnitHandle>,
        area: Option<&EeCombatSearchIn>,
        sim_world: &crate::World,
    ) -> Option<EeCombatSearchTarget> {
        self.calls.region_target(unit, area, sim_world)
    }
    fn list_links(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [Option<UnitHandle>; 2] {
        self.calls.list_links(unit, sim_world)
    }
    fn dummy_head(&mut self, unit: Option<UnitHandle>) -> bool {
        self.calls.dummy_head(unit)
    }
    fn visible_target(&mut self, t: Option<UnitHandle>, list: bool, sim_world: &mut crate::World) -> bool {
        self.calls.visible_target(t, list, sim_world)
    }
    fn priest(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.calls.priest(t, sim_world)
    }
    fn can_priest_convert(&mut self, t: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.calls.can_priest_convert(t, sim_world)
    }
    fn can_attack_class(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.calls.can_attack_class(t, sim_world)
    }
    fn ignored(&mut self, t: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.calls.ignored(t, sim_world)
    }
    fn attacks_unit(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.calls.attacks_unit(t, sim_world)
    }
    fn target(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeCombatSearchTarget {
        self.calls.target(unit, sim_world)
    }
    fn hit_distance_squared(&mut self, unit: Option<UnitHandle>, x: f32, y: f32, sim_world: &mut crate::World) -> f32 {
        self.calls.hit_distance_squared(unit, x, y, sim_world)
    }
    fn attack_factor(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        self.calls.attack_factor(unit, sim_world)
    }
    fn line_blocked(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.calls.line_blocked(unit, sim_world)
    }
    fn reachable(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.calls.reachable(unit, sim_world)
    }
    fn ignore(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.calls.ignore(unit, sim_world)
    }
    fn trace(&mut self, unit: Option<UnitHandle>, code: i32, score: i32, sim_world: &crate::World) {
        self.calls.trace(unit, code, score, sim_world)
    }
}
