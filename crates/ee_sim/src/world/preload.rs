//! What the simulation asks of the host's background media loader. A request leaves
//! the World with its other outputs, in the order it was made.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaPost {
    LoadClass,
    UnloadClass,
    LoadTechnology,
    UnloadTechnology,
}

impl MediaPost {
    pub fn class(load: bool) -> Self {
        if load {
            Self::LoadClass
        } else {
            Self::UnloadClass
        }
    }
}

/// The player's number and the class or technology are fixed when the request is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreloadPost {
    pub kind: MediaPost,
    pub player: i32,
    pub value: i32,
}

impl PreloadPost {
    pub fn post(self, world: &mut crate::World) {
        world.outputs.push(super::outputs::Output::Preload(self));
    }
}
