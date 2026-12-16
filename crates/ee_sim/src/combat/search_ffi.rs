//! The target searches' world (`search.rs`) over the world views: the unit regions, the unit store's tiles, the
//! candidates' own values and the plain tests; the other tests and the searching unit's calls through
//! [`SearchCallbacks`] (the unit utilities' search bodies, units/uu_search.rs, over the C++'s statements). Every handle
//! a C++ pointer; nothing is kept after a search returns. Tiles come directly from each candidate's RTS record.

#[cfg(not(test))]
use crate::combat::search::*;
use crate::combat::walks::{EeCombatHandle, TargetCheck};
#[cfg(not(test))]
use crate::units::rec;

/// The calls of a search that are not reads of the views (see `SearchHost`).
pub trait SearchCallbacks {
    #[cfg(not(test))]
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    fn list_links(&mut self, unit: EeCombatHandle) -> [EeCombatHandle; 2];
    fn dummy_head(&mut self, unit: EeCombatHandle) -> bool;
    fn candidate(&mut self, unit: EeCombatHandle) -> bool;
    fn attacked_by(&mut self, unit: EeCombatHandle) -> bool;
    fn visible_target(&mut self, unit: EeCombatHandle, list: bool) -> bool;
    fn priest(&mut self, unit: EeCombatHandle) -> bool;
    fn can_priest_convert(&mut self, unit: EeCombatHandle) -> bool;
    fn can_attack_class(&mut self, unit: EeCombatHandle) -> bool;
    fn ignored(&mut self, unit: EeCombatHandle) -> bool;
    fn attacks_unit(&mut self, unit: EeCombatHandle) -> bool;
    fn list_target(&mut self, unit: EeCombatHandle) -> TargetCheck;
    fn pursues(&mut self, unit: EeCombatHandle) -> bool;
    fn hit_distance_squared(&mut self, unit: EeCombatHandle, x: f32, y: f32) -> f32;
    fn attack_factor(&mut self, unit: EeCombatHandle) -> f32;
    fn line_blocked(&mut self, unit: EeCombatHandle) -> bool;
    fn reachable(&mut self, unit: EeCombatHandle) -> bool;
    fn ignore(&mut self, unit: EeCombatHandle);
    fn footprint_tile(&mut self, unit: EeCombatHandle) -> (i32, i32);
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
        rec::with_unit_in(self.calls.world_owner(), unit, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or_default()
    }
    fn unit_position(&mut self, unit: EeCombatHandle) -> (f32, f32) {
        rec::with_unit_in(self.calls.world_owner(), rec::UnitKey::ComplexOf(unit), |u| {
            let p = &u.physical_model.location;
            (p.x(), p.y())
        })
        .expect("a candidate with a complex unit")
    }
    fn list_links(&mut self, unit: EeCombatHandle) -> [EeCombatHandle; 2] {
        self.calls.list_links(unit)
    }
    fn dummy_head(&mut self, unit: EeCombatHandle) -> bool {
        self.calls.dummy_head(unit)
    }
    fn candidate(&mut self, t: u64) -> bool {
        self.calls.candidate(t)
    }
    fn nature(&mut self, t: u64) -> bool {
        rec::with_world_unit_in(self.calls.world_owner(), t, |w, id, _| {
            crate::world::UnitView::from_world_id(w, id).and_then(|u| u.player_in(w)).expect("an owner").id() == 0
        })
        .expect("a candidate")
    }
    fn attacked_by(&mut self, t: u64) -> bool {
        self.calls.attacked_by(t)
    }
    fn wall(&mut self, t: u64) -> bool {
        rec::with_unit_class_in(self.calls.world_owner(), t, |_, c| c.fields.mIsWall && !c.fields.mIsTower)
            .expect("a candidate's class")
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
    fn list_target(&mut self, t: u64) -> TargetCheck {
        self.calls.list_target(t)
    }
    fn pursues(&mut self, t: u64) -> bool {
        self.calls.pursues(t)
    }
    fn target(&mut self, unit: EeCombatHandle) -> EeCombatSearchTarget {
        // its class's size and type, its stats' attack and maximum velocity
        rec::with_unit_and_class_in(self.calls.world_owner(), unit, |w, u, class| {
            let class = &class.expect("a candidate's class").fields;
            let stats =
                &w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).expect("a candidate's stats").fields;
            EeCombatSearchTarget {
                multiple: i32::from(class.mTileSize > 1),
                unit_type: class.mUnitType as i32,
                attack: stats.mAttack,
                max_velocity: stats.mMaxVelocity,
            }
        })
        .expect("a candidate")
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
    fn footprint_tile(&mut self, unit: EeCombatHandle) -> (i32, i32) {
        self.calls.footprint_tile(unit)
    }
    fn trace(&mut self, unit: EeCombatHandle, code: i32, score: i32) {
        self.calls.trace(unit, code, score)
    }
}
