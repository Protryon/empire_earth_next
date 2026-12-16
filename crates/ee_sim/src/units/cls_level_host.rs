//! Terrain levelling and runway construction.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cls_host::ClsGame;
use crate::units::cls_level::{self as lv, RunwayHost};

impl RunwayHost for ClsGame<'_> {
    fn create_unit(&mut self, class: u64, x: i64, y: i64, player: i64, foundation: bool, creator: u64) -> u64 {
        let unit = crate::units::uck_dispatch::game::create_unit(
            self.owner,
            class,
            creator,
            [x as i32, y as i32],
            player as i32,
            foundation,
        );
        self.owner.inspect(|w| crate::units::rec::complex_handle_in(w, unit as u64))
    }
    fn link_part(&mut self, unit: u64, other: u64) {
        crate::units::cu_misc::link_part(&mut crate::units::cu_body::game::Game::for_owner(self.owner), unit, other);
    }
    fn set_facing(&mut self, unit: u64, facing: u64) {
        use crate::units::uc_body::{UcHost, UnitEdit};
        crate::units::uc_body::game::Game::for_owner(self.owner).edit_unit(unit, UnitEdit::Facing(facing as u32));
    }
}

/// `EEUnitClass::LevelGround(mesh, x, y, z)`.
pub fn ee_units_lv_level_ground(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    mesh: u64,
    x: u64,
    y: u64,
    z: &mut f32,
) {
    owner.update(|world| lv::level_ground(world, class, mesh, x, y, z));
}

/// `EEUnitClass::CreateRunways(airport, player, foundation)`.
pub fn ee_units_lv_create_runways(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    player: i64,
    foundation: u8,
) {
    let plan = owner.update(|world| lv::prepare_runways(world, class, unit));
    plan.create(&mut ClsGame::new(owner), player, foundation != 0);
}
