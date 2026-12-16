//! Direct game calls into simulation services and unit lifecycle operations.

use std::ffi::c_void;

use super::P;

pub fn cu_release_pool(_owner: &crate::sim_world::WorldCell) {
    #[cfg(not(test))]
    ee_sim::units::cu_small::game::release_pool(_owner);
}

/// `EEUnitClass::CreateUnitClasses()`
pub fn create_unit_classes(owner: &crate::sim_world::WorldCell) {
    let rows = super::unit_class_host::load_objects().unwrap_or_else(|line| {
        // Ignoring verification still rebuilds the technology media index.
        ee_base::error::verify("EEUnitClass.cpp", line, "verify");
        Default::default()
    });
    let mut load = rows.begin();
    let mut source = super::unit_ai_host::UnitScript::default();
    while let Some(pending) = owner.update(std::panic::Location::caller(), |world| load.apply_in(world)) {
        let script = ee_sim::units::script::prepare_script(pending.script_name(), &mut source);
        load.resume(pending, script);
    }
}

pub fn cu_set_scaled_model(owner: &dyn ee_sim::world::game_hooks::GameWorld, complex: P, model: P) {
    ee_sim::units::u12a_small::set_scaled_model(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        complex as u64,
        model as u64,
    );
}

/// `ee_units_group_len(group)`
pub fn group_len(group: P) -> u64 {
    // SAFETY: a live group (an EEGroup is its record)
    ee_sim::units::group_host::ee_units_group_len(crate::sim_world::cell(), group as *mut _) as u64
}

/// `ee_gamecpp_picker_reset(&gUnitPicker)`
pub fn picker_reset() {
    super::picker::reset();
}

/// `ee_screens_aem_clear(&gAEManager)` (`effects` false) or `ee_screens_aem_clear_effects(&gAEManager)` (true)
pub fn ae_clear(owner: &crate::sim_world::WorldCell, areas: &ee_sim::tech::area_records::AreaRecords, effects: bool) {
    #[cfg(not(test))]
    let m = crate::screens::ae_direct::aem_manager(areas);
    #[cfg(not(test))]
    if effects {
        crate::screens::area_effect_ffi::ee_screens_aem_clear_effects(owner, areas, m)
    } else {
        crate::screens::area_effect_ffi::ee_screens_aem_clear(owner, areas, m)
    }
    #[cfg(test)]
    {
        let _ = (owner, areas);
        panic!("no area effects in the tests ({effects})")
    }
}

/// `ee_gamecpp_state_clear(&gGameState)`
pub fn game_state_clear(owner: &crate::sim_world::WorldCell) {
    super::state::ee_gamecpp_state_clear(owner, super::global_objects::gGameState.as_mut_ptr().cast::<c_void>());
}
