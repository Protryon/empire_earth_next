//! Terrain levelling and runway construction.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cls_host::ClsGame;
use crate::units::cls_level::RunwayHost;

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
        crate::units::rec::with_unit_in(
            self.owner,
            crate::units::rec::UnitKey::ComplexOf(unit as u64),
            crate::world::Unit::as_handle,
        )
        .unwrap_or_default()
    }
    fn finish(&mut self, chain: super::cls_level::RunwayChain) {
        use super::step::UnitStep;
        if UnitStep::for_owner(self.owner, chain.airport, |step| chain.attach_new(step.world)) {
            return;
        }
        let mut game = super::cu_body::game::Game::for_owner(self.owner);
        for (part, previous) in chain.links() {
            super::cu_misc::link_part(&mut game, part, previous);
        }
        UnitStep::for_owner(self.owner, chain.airport, |step| chain.face(step.world));
    }
}
