//! Direct calls on the RTSUnit hierarchy. The live kind is checked at each
//! virtual boundary because destruction changes it before calling base methods.

#![cfg(not(test))]

use crate::game_ids::EEResourceType;
use crate::unit_ids::EEUnitCategory;
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use crate::units::rec;

/// `EEUnit::IsPassableBy(other)`: a unit that doesn't block its tile, a dead one that is no resource, or wood for a
/// unit whose terrain mask has bit 14 (it crosses forests).
fn unit_is_passable_by(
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

pub mod game {
    use super::*;
    use crate::units::{
        cu_body, cu_body::game::Game as Complex, cu_life, cu_misc, cu_small, cu_world, dop_more, dop_repair, eu_more,
    };

    use crate::world::game_hooks::GameWorld;

    // Resolve the virtual call's target and retain its owner across callbacks.
    // Legacy entry points still pass None until their callers supply a session.
    fn dispatch(owner: Option<&dyn GameWorld>, unit: u64) -> (&dyn GameWorld, bool) {
        let owner = owner.unwrap_or(&crate::astar::world_view::RegisteredWorld);
        let complex = owner.inspect(|w| crate::units::cu_fwd_view::is_complex_in(w, unit));
        (owner, complex)
    }

    /// Copying a transport can recursively convert its passengers. Resolve
    /// object kinds first, then compare the players only at the transfer step.
    pub(crate) fn copy_from(
        owner: Option<&dyn GameWorld>,
        unit: u64,
        source: u64,
        transfer: impl FnOnce(u64, cu_life::PassengerTransfer),
    ) {
        let (owner, complex) = dispatch(owner, unit);
        if !complex
            || !cu_life::copy_from(&mut Complex::for_owner(owner), unit, source, |_, other, owners| {
                transfer(other, owners)
            })
        {
            eu_more::copy_from(&mut eu_more::Game::for_owner(owner), unit, source);
        }
    }

    pub fn invalidate(unit: u64) {
        invalidate_for(None, unit)
    }
    pub fn invalidate_for(source: Option<&dyn GameWorld>, unit: u64) {
        let (owner, complex) = dispatch(source, unit);
        if complex {
            cu_body::invalidate(&mut Complex::for_owner(owner), unit)
        } else {
            eu_more::remove(&mut eu_more::Game::for_owner(owner), unit, false)
        }
    }
    pub fn sight_here(unit: u64, on: bool) {
        sight_here_in(&crate::astar::world_view::RegisteredWorld, unit, on);
    }
    pub fn sight_here_in(owner: &dyn GameWorld, unit: u64, on: bool) {
        if let Some((true, x, y)) = rec::with_unit_in(owner, unit, |u| {
            (u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT, u.rts.mTileX, u.rts.mTileY)
        }) {
            crate::units::sight_host::ee_units_sight(owner, unit, x as u32, y as u32, on);
        }
    }
    pub fn repair_pointers(owner: &dyn GameWorld, unit: u64, major: u32, minor: u32) {
        if owner.inspect(|w| crate::units::cu_fwd_view::is_complex_in(w, unit)) {
            dop_repair::game::repair_pointers(owner, unit, major, minor);
        }
    }
    pub fn clear(owner: &dyn GameWorld, unit: u64) {
        let (owner, complex) = dispatch(Some(owner), unit);
        if complex {
            cu_small::clear(&mut Complex::for_owner(owner), unit)
        } else {
            eu_more::clear(&mut eu_more::Game::for_owner(owner), unit)
        }
    }
    pub(crate) fn free_node(owner: &dyn GameWorld, unit: u64) {
        let (owner, complex) = dispatch(Some(owner), unit);
        if complex {
            cu_life::free_node(&mut Complex::for_owner(owner), unit)
        } else {
            crate::units::eu_more::rts_free_node(&mut eu_more::Game::for_owner(owner), unit)
        }
    }
    pub(crate) fn is_passable_by(owner: &dyn GameWorld, unit: u64, other: u64) -> bool {
        owner.inspect(|world| is_passable_by_in(world, unit, other))
    }
    pub(crate) fn is_passable_by_in(world: &crate::World, unit: u64, other: u64) -> bool {
        rec::unit_and_class_in(world, unit).is_some_and(|(unit, class)| unit_is_passable_by(world, unit, class, other))
    }
    pub fn checksum(owner: &dyn GameWorld, unit: u64, flags: u32) -> i64 {
        let (owner, complex) = dispatch(Some(owner), unit);
        if complex {
            cu_life::get_checksum(&mut Complex::for_owner(owner), unit, flags)
        } else {
            0
        }
    }
    pub(crate) fn area_tile(owner: &dyn GameWorld, unit: u64, land: bool, range: i64) -> (i64, i64) {
        let (owner, complex) = dispatch(Some(owner), unit);
        if complex {
            cu_world::find_area_tile(&mut Complex::for_owner(owner), unit, land, range)
        } else {
            crate::units::eu_body::game::area_tile(unit, land, range)
        }
    }
    pub fn kill(unit: u64, killed: bool, keep_research: bool, other: bool) {
        kill_for(None, unit, killed, keep_research, other)
    }
    pub fn kill_for(source: Option<&dyn GameWorld>, unit: u64, killed: bool, keep_research: bool, other: bool) {
        let (owner, complex) = dispatch(source, unit);
        if complex {
            cu_body::kill(&mut Complex::for_owner(owner), unit, killed, keep_research, other)
        } else {
            crate::units::eu_body::game::kill_in(owner, unit, killed, keep_research, other)
        }
    }
    pub fn load_media(owner: Option<&dyn GameWorld>, unit: u64, foundation: bool) {
        let (owner, complex) = dispatch(owner, unit);
        if complex {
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

/// The calls ee_game's RTS bodies make on a unit (rts units.rs and world.rs `cpp_shims!`: were C++ shims), by
/// address.
pub mod shims {
    use super::*;

    /// `unit->SightOnHere()`
    pub fn sight_on_here(unit: usize) {
        game::sight_here(unit as u64, true)
    }

    /// `unit->SightOffHere()`
    pub fn sight_off_here(unit: usize) {
        game::sight_here(unit as u64, false)
    }

    /// `unit->Invalidate()`
    pub fn invalidate(unit: usize) {
        game::invalidate(unit as u64)
    }

    /// `unit->RepairPointers(first, second)`
    pub fn repair_pointers(owner: &dyn crate::world::game_hooks::GameWorld, unit: usize, first: u32, second: u32) {
        game::repair_pointers(owner, unit as u64, first, second)
    }

    fn ref_op(unit: usize, add: bool) {
        if add {
            crate::units::cu_fwd_view::add_unit_ref(unit as u64);
        } else {
            crate::units::cu_fwd_view::release_unit_ref(unit as u64);
        }
    }

    /// `unit->Reference()`
    pub fn reference(unit: usize) {
        ref_op(unit, true)
    }

    /// `unit->Dereference()`
    pub fn dereference(unit: usize) {
        ref_op(unit, false)
    }
}
