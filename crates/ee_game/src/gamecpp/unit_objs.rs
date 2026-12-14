//! Pure-Rust ownership of `EEUnit` and `EEComplexUnit` lifecycle over `ee_sim::world::unit::Units`
//! (`Arena<UnitId, UnitEntry>`, replacing `UMemoryPool<EEComplexUnit>`, `UList<EEComplexUnit*>::sNodePool`,
//! `Empire Earth.cpp`, and `EEWorldLayout.cpp`).

#![allow(non_snake_case)]
#![cfg_attr(test, allow(unused_imports, dead_code))]

use core::mem::offset_of;
use core::ptr::null_mut;

use ee_sim::world::unit::Unit;

/// cbindgen:ignore
#[cfg(not(test))]
mod runtime {
    use super::*;

    use crate::screens::ae_direct::effect_dereference;
    use ee_sim::units::eu_more::game::ee_units_eu_more;
    use ee_sim::units::goals::clear_unit_goal_queues;
    use ee_sim::units::unit_calls::game::ee_units_unit_call;
    use ee_sim::units::us_fill::game::ee_units_store_remove_object;
    use ee_sim::world::heads::ee_world_record_bases_check;
    use ee_sim::world::unit_arrays::free as ee_units_cu_arrays_free;

    use ee_sim::units::eu_more::EE_UNITS_EUM_DO_DESTROY;
    use ee_sim::units::unit_calls::EE_UNITS_VC_FREE_NODE;

    /// In-place `EEUnit::~EEUnit`.
    fn drop_unit(u: &mut Unit) {
        let p = (u as *mut Unit).cast();
        ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, p, null_mut(), 0, 0);
        u.rts.mObjectKind.mValue = 0;
        if u.rts.mIsValid {
            ee_base::error::verify("Empire Earth.cpp", 62, "this->mIsValid == false");
        }
        ee_units_store_remove_object(p as usize as u64);
        u.rts.mTileNode = None;
        u.tile_node = None;
    }

    enum UoCmd<'a> {
        DropComplex(&'a mut Unit),
    }

    fn exec_uo(cmd: UoCmd<'_>) -> usize {
        match cmd {
            UoCmd::DropComplex(u) => {
                // This unit is being detached from the arena. Release its
                // references directly without looking up the dying unit.
                for effect in core::mem::take(&mut u.complex.mAffectingAreaEffects.items) {
                    effect_dereference(effect.raw());
                }
                for effect in core::mem::take(&mut u.complex.mAreaEffects.items) {
                    effect_dereference(effect.raw());
                }
                ee_units_cu_arrays_free(&mut u.complex);
                u.waypoints = None;
                ee_render::model_cache::set_placed_model(&mut u.physical_model.model, None);
                u.physical_model.collision_model = ee_sim::geom::collision::CollisionModelId::NULL;
                u.physical_model.built_volumes = None;
                0
            }
        }
    }

    /// In-place `EEComplexUnit::~EEComplexUnit`.
    fn drop_complex(u: &mut Unit) {
        let p = (u as *mut Unit).cast();
        ee_units_unit_call(EE_UNITS_VC_FREE_NODE, p, 0, 0, 0, 0);
        exec_uo(UoCmd::DropComplex(u));
        u.clear_contacts();
        clear_goal_queues(u);
        drop_unit(u);
    }

    fn clear_goal_queues(u: &mut Unit) {
        clear_unit_goal_queues(u);
    }

    pub(crate) fn release_pool() {
        let mut entries = crate::gamecpp::records::with_units_mut(|units| units.drain_all());
        // Release the arena borrow before destructors re-enter simulation code.
        for entry in entries.iter_mut().rev() {
            if entry.unit.is_complex_alloc() {
                drop_complex(&mut entry.unit);
            } else {
                drop_unit(&mut entry.unit);
            }
        }
    }

    /// Replaces `EEWorldLayout.cpp`'s `ee_world_layout_fill` record-base check.
    pub(crate) fn world_record_bases_check() {
        let bases = [ee_base::record_head::RecordBase {
            class: "EEServer",
            record: "EeServerFields",
            offset: offset_of!(ee_sim::world::heads::ServerHead, fields),
        }];
        assert!(
            ee_world_record_bases_check(&bases),
            "EE-WORLD-LAYOUT: a record base is not where its Rust head puts it"
        );
    }
}

#[cfg(not(test))]
pub(crate) use runtime::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_object_invariants() {
        let simple = Unit::new(false);
        assert_eq!(simple.reference_count, 1);
        assert!(!simple.is_complex_alloc());
        let complex = Unit::new(true);
        assert!(complex.is_complex_alloc());
        assert_eq!(complex.physical_model.scale, 1.0);
    }
}
