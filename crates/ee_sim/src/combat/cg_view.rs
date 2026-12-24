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
        unit,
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
            projectile: k.links.projectile_class.is_some(),
            ammunition: k.fields.uses_ammunition,
            muzzle_flash: k.links.muzzle_flash_effect.is_some(),
            shot_effect: k.links.shot_effect.is_some(),
        })
        .unwrap_or_default()
}
