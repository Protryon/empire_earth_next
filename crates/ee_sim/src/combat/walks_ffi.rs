//! The C ABI of the decisions (`decide.rs`) and the walks (`walks.rs`): records in, results back by value; the walks'
//! world through host tables of C callbacks (`EeCombat*Host`, filled per call by the C++: `ctx` is its state,
//! every handle a C++ pointer). Nothing is kept after a call returns.

use crate::combat::walks::*;

// ---- the new target search

/// `EEFindNewTarget`'s calls that are not reads of the views (see `TargetHost`): the screen and the tests.
pub trait TargetCallbacks {
    #[cfg(not(test))]
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    fn screen(&mut self, unit: EeCombatHandle, hp: i32) -> bool;
    fn check_target(&mut self, unit: EeCombatHandle, skip_kind: bool) -> TargetCheck;
    fn attacked_by(&mut self, unit: EeCombatHandle) -> bool;
    fn visible_target(&mut self, unit: EeCombatHandle) -> bool;
    fn can_attack_class(&mut self, unit: EeCombatHandle) -> bool;
    fn ignored(&mut self, unit: EeCombatHandle) -> bool;
}

/// `EEFindNewTarget`'s world: the map's unit regions (`gWorld.mMap->mUnitRegions`, regions.rs, live for the walk)
/// and the callbacks (units/uu_search.rs).
pub struct TargetWorld<'r, 'c, C: TargetCallbacks + ?Sized> {
    pub unit_regions: &'r crate::combat::regions::EeCombatUnitRegions,
    pub calls: &'c mut C,
}

#[cfg(not(test))]
impl<C: TargetCallbacks + ?Sized> TargetWorld<'_, '_, C> {
    fn table(&self) -> &crate::combat::regions::EeCombatUnitRegions {
        self.unit_regions
    }
}

#[cfg(not(test))]
impl<C: TargetCallbacks + ?Sized> TargetHost for TargetWorld<'_, '_, C> {
    fn regions(&mut self, left: i32, top: i32, right: i32, bottom: i32) -> (i32, i32, i32, i32) {
        self.table().rect(left, top, right, bottom)
    }
    fn region_len(&mut self, x: i32, y: i32) -> i32 {
        self.table().region(x as u32, y as u32).map_or(-1, |r| r.len() as i32)
    }
    fn region_unit(&mut self, x: i32, y: i32, index: i32) -> EeCombatHandle {
        self.table().region(x as u32, y as u32).map_or(0, |r| r[index as usize])
    }
    fn candidate(&mut self, unit: EeCombatHandle) -> RegionCandidate {
        self.calls.world_owner().inspect(|w| {
            let (u, class) = crate::units::rec::unit_and_class_in(w, unit).expect("a candidate unit");
            RegionCandidate {
                tile: (u.rts.mTileX, u.rts.mTileY),
                id: u.rts.mUnitID,
                hp: u.unit.mHitPoints,
                multiple: class.is_some_and(|c| c.fields.mTileSize > 1),
            }
        })
    }
    fn screen(&mut self, unit: EeCombatHandle, hp: i32) -> bool {
        self.calls.screen(unit, hp)
    }
    fn check_target(&mut self, t: u64, skip_kind: bool) -> TargetCheck {
        self.calls.check_target(t, skip_kind)
    }
    fn attacked_by(&mut self, t: u64) -> bool {
        self.calls.attacked_by(t)
    }
    fn visible_target(&mut self, t: u64) -> bool {
        self.calls.visible_target(t)
    }
    fn can_attack_class(&mut self, t: u64) -> bool {
        self.calls.can_attack_class(t)
    }
    fn ignored(&mut self, t: u64) -> bool {
        self.calls.ignored(t)
    }
}
