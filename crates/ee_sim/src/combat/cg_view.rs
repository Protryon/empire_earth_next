//! Combat world operations and model transforms.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::world::ShotClass;
use crate::combat::world_views::read_world;
use crate::world::view::UnitView;
use std::os::raw::c_void;

fn p(h: u64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(h as usize)
}

/// `unit->mPhysicalModel.GetLocation()`'s 4x4 matrix.
pub(crate) fn cg_location(unit: u64) -> [[f32; 4]; 4] {
    read_world(|w| UnitView::from_world_handle(w, unit).map_or([[0.0; 4]; 4], |u| u.transform_in(w)))
}

/// `unit->SetTransformation(*m, true)` (its x and y are its last column).
pub(crate) fn cg_set_transformation(unit: u64, m: &ee_base::math::types::GeTransformation) {
    crate::units::u12a_small::game::set_transformation_of(unit, &m.m, true);
}

/// `EEQueryShotClass(class)`: what FireShot's class has (a projectile class, ammunition, a muzzle flash, a shot
/// effect).
pub(super) fn shot_class(class: u64) -> ShotClass {
    crate::combat::world_views::read_class(class, |k| ShotClass {
        projectile: k.links.mProjectileClass.is_some(),
        ammunition: k.fields.mUsesAmmunition,
        muzzle_flash: !k.links.mMuzzleFlashEffect.is_null(),
        shot_effect: !k.links.mShotEffect.is_null(),
    })
    .unwrap_or_default()
}

pub(super) fn take_hit(victim: u64, source: u64, amount: i32) {
    let owner = crate::units::cu_fwd_view::owner(source);
    let id = crate::combat::world_views::read_player(owner, |pl| pl.rts.mPlayerID as u32).unwrap_or(0);
    crate::units::eu_hit::game::ee_units_eu_take_hit(p(victim), p(source), i64::from(amount), id, 1);
}
