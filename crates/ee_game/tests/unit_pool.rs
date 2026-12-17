//! The real game hooks must be able to resolve units until teardown finishes.
use ee_game::{gamecpp::sim_calls, sim_world};
use ee_sim::ids::{AreaEffectHandle, AreaOwnerHandle};
use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields};
use ee_sim::units::cu_fwd_view::{release_unit_ref_in, unit_reference_in};
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::world::heads::AreaEffectHead;

fn create_complex(cell: &sim_world::WorldCell) -> u64 {
    let unit = ee_sim::units::u12a_small::game::create_unit(cell);
    sim_world::with_world(|world| {
        let record = world.units().get_by_handle(unit).unwrap();
        assert_eq!(record.rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
        assert!(record.waypoints.is_some());
    });
    unit
}

#[test]
fn shutdown_releases_retained_pool_entries() {
    let (cell, _session) = ee_game::init_with_owner(|_| {});
    sim_world::write_lock();
    assert!(sim_world::with_world_mut(|world| world.units_mut().set_pool_size(2, 1)));
    let released = create_complex(cell);
    release_unit_ref_in(cell, released);
    let areas = sim_world::with_world_mut(|world| {
        assert!(world.units().is_empty());
        ee_sim::units::eu_more::publish_simple(world);
        world.shared.areas.clone()
    });
    // The retained unit has two references to one effect. Its destructor
    // releases the earlier unit before the pool reaches that slot.
    let owner = create_complex(cell);
    unit_reference_in(cell, owner);
    let retained = create_complex(cell);
    let template = areas.template_from_parts(Default::default(), Default::default());

    sim_world::with_world_mut(|world| {
        let effect = world.area_effects.effects.insert(AreaEffectHead {
            template: Some(template.clone().into()),
            count: EeAreaEffectCount { mReferenceCount: 2 },
            fields: EeAreaEffectFields { mUnit: AreaOwnerHandle::from_raw(owner as usize), ..Default::default() },
        });
        let effect = AreaEffectHandle::from_raw(effect).unwrap();
        let units = world.units_mut();
        let cx = &mut units.get_by_handle_mut(retained).unwrap().complex;
        cx.mAffectingAreaEffects.items.push(effect);
        cx.mAreaEffects.items.push(effect);
        units.clear_pooled_holders();
    });
    sim_calls::cu_release_pool(cell);
    assert!(sim_world::with_world(|world| world.units().is_empty()));
    assert_eq!(std::sync::Arc::strong_count(&template), 1);
    drop(template);
    sim_world::write_unlock();
}
