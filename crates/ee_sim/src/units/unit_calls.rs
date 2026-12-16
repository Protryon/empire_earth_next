//! Direct calls on the RTSUnit hierarchy. The live kind is checked at each
//! virtual boundary because destruction changes it before calling base methods.

use crate::game_ids::EEResourceType;
use crate::unit_ids::EEUnitCategory;
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
#[cfg(not(test))]
use crate::units::rec;

/// `EEUnit::IsPassableBy(other)`: a unit that doesn't block its tile, a dead one that is no resource, or wood for a
/// unit whose terrain mask has bit 14 (it crosses forests).
pub(crate) fn unit_is_passable_by(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
    other: u64,
) -> bool {
    if unit.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT {
        return super::cu_world::is_passable_by(world, unit, class, other);
    }
    let Some(class) = class else { return false };
    let class = &class.fields;
    !class.mBlocksTile
        || (unit.unit.mHitPoints == 0 && class.mCategory != EEUnitCategory::kUnitCategoryResource as _)
        || (class.mResourceType == EEResourceType::kResourceWood as i32
            && crate::world::UnitView::from_world_handle(world, other)
                .and_then(|o| o.stats())
                .is_some_and(|s| (s.upgrade().fields.mTerrainMask >> 14) & 1 != 0))
}

/// The receiver of the next lifecycle callback. Never carry this choice
/// across another callback, since a destructor can change the object kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LifecycleUnit {
    pub handle: u64,
    complex: bool,
}
impl LifecycleUnit {
    pub(super) fn read(handle: u64, row: Option<&crate::world::Unit>) -> Self {
        Self { handle, complex: row.is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT) }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{
        cu_body, cu_body::game::Game as Complex, cu_life, cu_misc, cu_small, dop_more, dop_repair, eu_more,
    };

    use crate::world::game_hooks::GameWorld;

    fn is_complex(owner: &dyn GameWorld, unit: u64) -> bool {
        rec::with_unit_in(owner, unit, |u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT).unwrap_or(false)
    }

    /// Copying a transport can recursively convert its passengers. Resolve
    /// object kinds first, then compare the players only at the transfer step.
    pub(crate) fn copy_from(
        owner: &dyn GameWorld,
        unit: u64,
        source: u64,
        transfer: impl FnOnce(u64, cu_life::PassengerTransfer),
    ) {
        if !is_complex(owner, unit)
            || !cu_life::copy_from(&mut Complex::for_owner(owner), unit, source, |_, other, owners| {
                transfer(other, owners)
            })
        {
            eu_more::copy_from(&mut eu_more::Game::for_owner(owner), unit, source);
        }
    }

    impl LifecycleUnit {
        pub(crate) fn invalidate(self, owner: &dyn GameWorld) {
            if self.complex {
                cu_body::invalidate(&mut Complex::for_owner(owner), self.handle)
            } else {
                eu_more::remove(&mut eu_more::Game::for_owner(owner), self.handle, false)
            }
        }

        pub(crate) fn kill(self, owner: &dyn GameWorld, killed: bool, keep_research: bool, other: bool) {
            if self.complex {
                cu_body::kill(&mut Complex::for_owner(owner), self.handle, killed, keep_research, other)
            } else {
                crate::units::eu_body::game::kill_in(owner, self.handle, killed, keep_research, other)
            }
        }
    }
    pub fn sight_here_in(owner: &dyn GameWorld, unit: u64, on: bool) {
        crate::units::sight_host::complex_sight(owner, unit, None, on);
    }
    pub fn repair_pointers(owner: &dyn GameWorld, unit: u64, major: u32, minor: u32) {
        if is_complex(owner, unit) {
            dop_repair::game::repair_pointers(owner, unit, major, minor);
        }
    }
    pub fn clear(owner: &dyn GameWorld, unit: u64) {
        if is_complex(owner, unit) {
            cu_small::clear(&mut Complex::for_owner(owner), unit)
        } else {
            eu_more::clear(&mut eu_more::Game::for_owner(owner), unit)
        }
    }
    pub(crate) fn free_node(owner: &dyn GameWorld, unit: u64) {
        if is_complex(owner, unit) {
            cu_life::free_node(&mut Complex::for_owner(owner), unit)
        } else {
            crate::units::eu_more::rts_free_node(&mut eu_more::Game::for_owner(owner), unit)
        }
    }
    pub(crate) fn is_passable_by(owner: &dyn GameWorld, unit: u64, other: u64) -> bool {
        rec::with_unit_and_class_in(owner, unit, |w, u, c| unit_is_passable_by(w, u, c, other)).unwrap_or(false)
    }
    pub(crate) fn is_passable_by_in(world: &crate::World, unit: u64, other: u64) -> bool {
        rec::unit_and_class_in(world, unit).is_some_and(|(unit, class)| unit_is_passable_by(world, unit, class, other))
    }
    pub fn checksum(owner: &dyn GameWorld, unit: u64, flags: u32) -> i64 {
        if is_complex(owner, unit) {
            cu_life::get_checksum(&mut Complex::for_owner(owner), unit, flags)
        } else {
            0
        }
    }
    pub fn kill_for(owner: &dyn GameWorld, unit: u64, killed: bool, keep_research: bool, other: bool) {
        LifecycleUnit { handle: unit, complex: is_complex(owner, unit) }.kill(owner, killed, keep_research, other);
    }
    pub fn load_media(owner: &dyn GameWorld, unit: u64, foundation: bool) {
        if is_complex(owner, unit) {
            cu_misc::load_media(&mut Complex::for_owner(owner), unit, foundation)
        } else {
            eu_more::load_media(&mut eu_more::Game::for_owner(owner), unit, foundation)
        }
    }
    pub(crate) fn finish_load(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, major: i32, minor: i32) {
        if rec::with_unit_in(owner, unit, |u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT).unwrap_or(false) {
            dop_more::game::finish_load_in(owner, unit, (major as u32, minor as u32));
        }
        crate::units::step::UnitStep::for_owner(owner, unit, |step| step.finish_load());
    }
}
