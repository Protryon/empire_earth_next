//! The real game hooks must be able to resolve units until teardown finishes.
use ee_game::{gamecpp::sim_calls, sim_world};
use ee_sim::ids::{AreaEffectHandle, AreaOwnerHandle, AreaTemplateHandle};
use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields};
use ee_sim::units::cu_fwd_view::{unit_dereference, unit_reference};
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::units::u12a_small::{game::ee_units_cu_tiny, EE_UNITS_CU_T_DO_CREATE};
use ee_sim::world::heads::{AreaEffectHead, AreaEffectTemplateHead};

fn create_complex() -> u64 {
    let unit =
        ee_units_cu_tiny(EE_UNITS_CU_T_DO_CREATE, std::ptr::null_mut(), std::ptr::null(), 0, 0, 0.0, 0.0, 0.0) as u64;
    sim_world::with_world(|world| {
        let record = world.units().get_by_handle(unit).unwrap();
        assert_eq!(record.rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
        assert!(record.waypoints.is_some());
    });
    unit
}

#[test]
fn shutdown_releases_retained_pool_entries() {
    let _session = ee_game::ee_rust_init(|_| {});
    sim_world::write_lock();
    sim_calls::cu_set_pool_size(2, 1);
    let released = create_complex();
    unit_dereference(released);
    assert!(sim_world::with_world(|world| world.units().is_empty()));
    // The retained unit has two references to one effect. Its destructor
    // releases the earlier unit before the pool reaches that slot.
    ee_sim::units::eu_more::game::new_unit();
    let owner = create_complex();
    unit_reference(owner);
    let retained = create_complex();
    let areas = ee_sim::world::game_hooks::area_records();
    let template = areas.templates.insert(AreaEffectTemplateHead {
        count: EeAreaEffectCount { mReferenceCount: 2 },
        fields: Default::default(),
        links: Default::default(),
    });
    let template = AreaTemplateHandle::from_raw(template).unwrap();
    let effect = areas.effects.insert(AreaEffectHead {
        count: EeAreaEffectCount { mReferenceCount: 2 },
        fields: EeAreaEffectFields {
            mTemplate: Some(template),
            mUnit: AreaOwnerHandle::from_raw(owner as usize),
            ..Default::default()
        },
    });
    let effect = AreaEffectHandle::from_raw(effect).unwrap();
    sim_world::with_world_mut(|world| {
        let units = world.units_mut();
        let cx = &mut units.get_by_handle_mut(retained).unwrap().complex;
        cx.mAffectingAreaEffects.items.push(effect);
        cx.mAreaEffects.items.push(effect);
        units.clear_pooled_holders();
    });
    sim_calls::cu_release_pool();
    assert!(sim_world::with_world(|world| world.units().is_empty()));
    assert_eq!(areas.templates.read(template.raw(), |t| t.count.mReferenceCount), 1);
    areas.release_template(template);
    sim_world::write_unlock();
}
