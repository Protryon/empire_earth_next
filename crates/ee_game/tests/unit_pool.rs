//! The real game hooks must be able to resolve units until teardown finishes.
use ee_game::{gamecpp::sim_calls, sim_world};
use ee_sim::ids::{AreaEffectHandle, AreaOwnerHandle};
use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields};
use ee_sim::units::cu_fwd_view::{release_unit_ref_in, unit_reference_in};
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::world::heads::AreaEffectHead;

fn create_complex(cell: &sim_world::WorldCell, sim_world: &mut ee_sim::World) -> u64 {
    let unit = ee_sim::units::u12a_small::game::create_unit(cell, sim_world);
    {
        let record = sim_world.units().get_by_handle(unit).unwrap();
        assert_eq!(record.rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
        assert!(record.waypoints.is_some());
    };
    unit
}

#[test]
fn shutdown_releases_retained_pool_entries() {
    let (cell, _session) = ee_game::init_with_owner(|_| {});
    cell.command(|sim_world| {
        assert!(sim_world.units_mut().set_pool_size(2, 1));
        let released = create_complex(cell, sim_world);
        release_unit_ref_in(cell, released, sim_world);
        let areas = {
            assert!(sim_world.units().is_empty());
            ee_sim::units::eu_more::publish_simple(sim_world);
            sim_world.shared.areas.clone()
        };
        // The retained unit has two references to one effect. Its destructor
        // releases the earlier unit before the pool reaches that slot.
        let owner = create_complex(cell, sim_world);
        unit_reference_in(cell, owner, sim_world);
        let retained = create_complex(cell, sim_world);
        let template = areas.template_from_parts(Default::default(), Default::default());

        {
            let effect = sim_world.area_effects.effects.insert(AreaEffectHead {
                template: Some(template.clone().into()),
                count: EeAreaEffectCount { mReferenceCount: 2 },
                fields: EeAreaEffectFields { mUnit: AreaOwnerHandle::from_raw(owner as usize), ..Default::default() },
            });
            let effect = AreaEffectHandle::from_raw(effect).unwrap();
            let units = sim_world.units_mut();
            let cx = &mut units.get_by_handle_mut(retained).unwrap().complex;
            cx.mAffectingAreaEffects.items.push(effect);
            cx.mAreaEffects.items.push(effect);
            units.clear_pooled_holders();
        };
        sim_calls::cu_release_pool(cell, sim_world);
        assert!(sim_world.units().is_empty());
        assert_eq!(std::sync::Arc::strong_count(&template), 1);
        drop(template);
    });
}
