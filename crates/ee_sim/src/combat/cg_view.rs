//! Combat world operations and model transforms.
#![cfg(not(test))]

use crate::combat::world::ShotClass;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::world::game_hooks::GameWorld;
/// `unit->SetTransformation(*m, true)` (its x and y are its last column).
pub(crate) fn cg_set_transformation(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    m: &ee_base::math::types::GeTransformation,
    sim_world: &mut crate::World,
) {
    crate::units::u12a_small::set_transformation(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        UnitHandle::opt_u64(unit),
        &m.m,
        true,
        sim_world,
    );
}

/// `EEQueryShotClass(class)`: what FireShot's class has (a projectile class, ammunition, a muzzle flash, a shot
/// effect).
pub(super) fn shot_class(world: &crate::World, class: Option<UnitClassHandle>) -> ShotClass {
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
