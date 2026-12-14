//! Physics model operations provided by the game for collision settings and effects.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;

use ee_base::math::types::Ge3DPoint;
use ee_render::gfx::ffi_manager::EeGfxEffectManager;
use ee_render::gfx::geffect_table::ee_gfx_geffect_get;
use ee_sim::world::view::UnitView;

use super::records as rec;

/// `EEUnitClass::GetEffects()` indexes: the death and splash effects (ee_sim pm_host.rs' too)
const CLASS_EFFECT_DEATH: usize = 1;
const CLASS_EFFECT_SPLASH: usize = 8;
/// `kGraphicEffectLandRipple`
const GRAPHIC_EFFECT_LAND_RIPPLE: u32 = 13;

/// `f` over the view of the live unit `obj` (the physics model's caller holds the world).
fn with_unit<R: Default>(obj: u64, f: impl FnOnce(&UnitView<'_>) -> R) -> R {
    // SAFETY: the physics' call runs on the simulation thread inside the C++ caller's hold of the world
    let t = crate::gamecpp::records::world_read();
    match UnitView::of(&t, obj) {
        Some(u) => f(&u),
        None => R::default(),
    }
}

/// `gWorld.mEffectManager->mRust`.
fn effects() -> *mut EeGfxEffectManager {
    // SAFETY: the world's live effect manager (`EEEffectManager`'s only member, `mRust`)
    *rec::at_head_mut::<*mut EeGfxEffectManager>(rec::g_fields().mEffectManager as usize, 0)
}

/// The collision period (`gCollisionPeriod`, flags 0) or the world's collision detection flags (the tick's).
pub fn ee_units_pm_host_collision(flags: u8) -> u32 {
    if flags != 0 {
        rec::g_fields().mCollisionDetectionFlags as u32
    } else {
        super::globals::get!(gCollisionPeriod) as u32
    }
}

/// The effects (`which`): 0 the class's splash placed at the point, 1 its death effect on the unit, 2 the impact
/// decal, 3 the land ripple at the point.
pub fn ee_units_pm_host_effect(which: i32, obj: u64, point: &[f32; 3]) {
    let at = point.as_ptr() as *const Ge3DPoint;
    let class_effect =
        |i: usize| with_unit(obj, |u| u.class().map_or(0, |c| c.effect_handle(i))) as usize as *mut c_void;
    match which {
        0 => {
            super::fx_world::ee_gamecpp_fw_placed(
                effects(),
                at,
                class_effect(CLASS_EFFECT_SPLASH),
                std::ptr::null_mut(),
            );
        }
        1 => {
            let effect = class_effect(CLASS_EFFECT_DEATH);
            let unit = core::ptr::with_exposed_provenance_mut::<c_void>(obj as usize);
            super::fx_world::ee_gamecpp_fw_unit_effect(effects(), unit, effect, std::ptr::null_mut(), false, 0, 0);
        }
        2 => super::effect_host::ee_gamecpp_fx_place_impact_decal(
            core::ptr::with_exposed_provenance_mut::<c_void>(obj as usize),
            at,
        ),
        _ => {
            let effect = ee_gfx_geffect_get(GRAPHIC_EFFECT_LAND_RIPPLE);
            super::fx_world::ee_gamecpp_fw_placed(effects(), at, effect, std::ptr::null_mut());
        }
    }
}
