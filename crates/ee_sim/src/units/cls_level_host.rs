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
        Construction::Runway(chain.construction()).run(self.owner);
    }
}

/// A runway can release an old part. Resume linking only after that
/// callback. Gate tint clears are a single uninterrupted pass.
pub(super) enum Construction<'a> {
    Runway(super::cls_level::RunwayConstruction<'a>),
    Walls(&'a [u64], super::ucb_gate::WallFacing),
}
impl Construction<'_> {
    fn advance(&mut self, world: &mut crate::World) -> Option<super::cu_records::FinalRelease> {
        match self {
            Self::Runway(chain) => chain.advance(world),
            Self::Walls(walls, facing) => {
                for &unit in *walls {
                    facing.apply(super::step::UnitStep::for_tick(world, unit));
                }
                None
            }
        }
    }
    pub(super) fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld) {
        while let Some(last) = owner.update(|world| self.advance(world)) {
            last.finish(owner);
        }
    }
}
