//! What the simulation tells the host's background media loader.

use crate::ids::TechnologyId;

/// A player started to research a technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreloadPost {
    pub player: i32,
    pub technology: TechnologyId,
}

impl PreloadPost {
    pub fn post(self, world: &mut crate::World) {
        world.outputs.push(super::outputs::Output::Preload(self));
    }
}
