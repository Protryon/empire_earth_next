//! Combat world operations and model transforms.
#![cfg(not(test))]

use crate::combat::world::ShotClass;
use crate::world::game_hooks::GameWorld;
use crate::world::view::UnitView;

pub(crate) fn location_in(w: &crate::World, unit: u64) -> [[f32; 4]; 4] {
    UnitView::from_world_handle(w, unit).map_or([[0.0; 4]; 4], |u| u.transform_in(w))
}

/// `unit->SetTransformation(*m, true)` (its x and y are its last column).
pub(crate) fn cg_set_transformation(owner: &dyn GameWorld, unit: u64, m: &ee_base::math::types::GeTransformation) {
    crate::units::u12a_small::set_transformation(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        &m.m,
        true,
    );
}

/// `EEQueryShotClass(class)`: what FireShot's class has (a projectile class, ammunition, a muzzle flash, a shot
/// effect).
pub(super) fn shot_class(world: &crate::World, class: u64) -> ShotClass {
    world
        .unit_classes()
        .by_handle(class)
        .map(|k| ShotClass {
            projectile: k.links.mProjectileClass.is_some(),
            ammunition: k.fields.mUsesAmmunition,
            muzzle_flash: !k.links.mMuzzleFlashEffect.is_null(),
            shot_effect: !k.links.mShotEffect.is_null(),
        })
        .unwrap_or_default()
}

pub(super) fn take_hit(world_owner: &dyn GameWorld, victim: u64, source: u64, amount: i32) {
    let id = world_owner
        .inspect(|w| {
            let player = crate::units::rec::unit_in(w, source)?.rts.mPlayer?;
            Some(w.player(player)?.rts.mPlayerID)
        })
        .unwrap_or(0);
    crate::units::eu_hit::game::run_take_hit(world_owner, (victim, source), i64::from(amount), id, 1);
}
