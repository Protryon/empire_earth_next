//! Direct game calls into simulation services and unit lifecycle operations.

use std::ffi::c_void;

use super::P;

pub fn cu_set_pool_size(chunk_size: u32, max_chunks: u32) {
    super::records::with_units_mut(|units| units.set_pool_size(chunk_size, max_chunks));
}

pub fn cu_release_pool() {
    #[cfg(not(test))]
    ee_sim::units::cu_small::game::release_pool();
}

/// `EEUnitClass::CreateUnitClasses()`
pub fn create_unit_classes() {
    let objects = super::unit_class_host::load_objects();
    ee_sim::units::uc_class::game::load_classes(objects, &mut super::unit_ai_host::UnitScript::default());
}

/// `EEUnitClass::ReleaseUnitClasses()`
pub fn release_unit_classes() {
    ee_sim::units::uc_rest::game::release_classes();
}

pub fn cu_set_scaled_model(complex: P, model: P) {
    ee_sim::units::u12a_small::set_scaled_model(
        &mut ee_sim::units::cu_body::game::Game::default(),
        complex as u64,
        model as u64,
    );
}

/// `Fn23CEE2(complex, own, opacity)` (the unit's translucency)
pub fn ck_translucent(complex: P, opacity: &mut f32, own: bool) -> bool {
    ee_sim::units::uu_cloak::game::translucent_of(complex as u64, own, opacity)
}

/// `ee_units_group_len(group)`
pub fn group_len(group: P) -> u64 {
    // SAFETY: a live group (an EEGroup is its record)
    ee_sim::units::group_host::ee_units_group_len(group as *mut _) as u64
}

/// `ee_units_group_contains(player->mSelectedGroup, complex)`
pub fn selected_contains(player: P, complex: P) -> bool {
    // SAFETY: a live player's objects
    let group = super::pobj(player).mSelectedGroup;
    // SAFETY: the player's live group
    ee_sim::units::group_host::ee_units_group_contains(group.cast(), complex as *mut c_void)
}

/// `ee_gamecpp_picker_reset(&gUnitPicker)`
pub fn picker_reset() {
    super::picker::reset();
}

/// `ee_screens_aem_clear(&gAEManager)` (`effects` false) or `ee_screens_aem_clear_effects(&gAEManager)` (true)
pub fn ae_clear(effects: bool) {
    #[cfg(not(test))]
    let m = crate::screens::ae_direct::aem_manager();
    #[cfg(not(test))]
    if effects {
        crate::screens::area_effect_ffi::ee_screens_aem_clear_effects(m)
    } else {
        crate::screens::area_effect_ffi::ee_screens_aem_clear(m)
    }
    #[cfg(test)]
    panic!("no area effects in the tests ({effects})")
}

/// `ee_gamecpp_state_clear(&gGameState)`
pub fn game_state_clear() {
    super::state::ee_gamecpp_state_clear(super::global_objects::gGameState.as_mut_ptr().cast::<c_void>());
}
