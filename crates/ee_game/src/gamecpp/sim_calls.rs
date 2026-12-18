//! Direct game calls into simulation services and unit lifecycle operations.

use std::ffi::c_void;

pub fn cu_release_pool(_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    ee_sim::units::cu_small::game::release_pool(_owner, sim_world);
}

/// `EEUnitClass::CreateUnitClasses()`
pub fn create_unit_classes(_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let rows = super::unit_class_host::load_objects(sim_world).unwrap_or_else(|line| {
        // Ignoring verification still rebuilds the technology media index.
        ee_base::error::verify("EEUnitClass.cpp", line, "verify");
        Default::default()
    });
    let mut load = rows.begin();
    let mut source = super::unit_ai_host::UnitScript::default();
    while let Some(pending) = {
        let world = &mut *sim_world;
        load.apply_in(world)
    } {
        let script = ee_sim::units::script::prepare_script(pending.script_name(), &mut source);
        load.resume(pending, script);
    }
}

/// `ee_gamecpp_picker_reset(&gUnitPicker)`
pub fn picker_reset(owner: &crate::sim_world::WorldCell) {
    super::picker::reset(owner);
}

/// Database teardown releases template slots first. Effects retain their
/// templates independently, and can release units during their destruction.
pub fn ae_clear(owner: &crate::sim_world::WorldCell, effects_only: bool, sim_world: &mut ee_sim::World) {
    use ee_sim::tech::area_records::AreaLinks;
    let pending = {
        let world = &mut *sim_world;
        if !effects_only {
            world.release_area_templates();
        }
        AreaLinks::release_active(world)
    };
    if let Some(links) = pending {
        links.release(owner, sim_world);
        ({
            let world = &mut *sim_world;
            world.active_area_effects.clear()
        });
    }
}

/// `ee_gamecpp_state_clear(&gGameState)`
pub fn game_state_clear(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    super::state::ee_gamecpp_state_clear(
        owner,
        super::global_objects::gGameState.as_mut_ptr().cast::<c_void>(),
        sim_world,
    );
}

#[test]
fn game_clear_keeps_the_catalog_until_database_teardown() {
    let sim_world = &mut ee_sim::World::new();
    use ee_sim::ids::AreaEffectHandle;
    use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectData, EeAreaEffectFields, EE_AREA_EFFECT_HEALING};
    use ee_sim::world::heads::AreaEffectHead;

    let owner = crate::sim_world::WorldCell::isolated();
    let areas = &owner.shared().areas;
    let template = areas
        .make_template(&EeAreaEffectData { mID: 1, mKind: EE_AREA_EFFECT_HEALING, ..Default::default() }, None)
        .unwrap();
    ({
        let w = &mut *sim_world;
        w.area_templates.extend([None, Some(template.clone())])
    });
    for effects_only in [true, false] {
        ({
            let w = &mut *sim_world;
            let effect = w.area_effects.effects.insert(AreaEffectHead {
                template: Some(template.clone().into()),
                count: EeAreaEffectCount { mReferenceCount: 1 },
                fields: EeAreaEffectFields::default(),
            });
            w.active_area_effects.items.push(AreaEffectHandle::from_raw(effect).unwrap())
        });
        ae_clear(&owner, effects_only, sim_world);
        ({
            let w = &*sim_world;
            assert!(w.active_area_effects.is_empty());
            if effects_only {
                assert_eq!(w.area_templates.len(), 2);
                assert!(std::sync::Arc::ptr_eq(w.area_template(1).unwrap(), &template));
                assert_eq!(std::sync::Arc::strong_count(&template), 2);
            } else {
                assert!(w.area_templates.is_empty());
                assert_eq!(std::sync::Arc::strong_count(&template), 1);
            }
        });
    }
}
