//! Ghost construction, media lifetime, persistence and farm positions.
use super::obj_fields::{EeUnitsGhostFields, GhostObj};

impl GhostObj {
    /// Reset leaves orientation, the overlap set and the spare word intact.
    pub(crate) fn reset(&mut self) {
        let f = &mut self.fields;
        *f = EeUnitsGhostFields { mUnitSet: f.mUnitSet, mU332: f.mU332, mAnimation: 7, ..Default::default() };
        self.position([0.; 3]);
    }
}

#[derive(Debug, PartialEq)]
enum Media {
    Immediate,
    Queued,
    None,
}
impl Media {
    fn load(free: bool, no_media: bool) -> Self {
        if free {
            Self::Immediate
        } else if no_media {
            Self::None
        } else {
            Self::Queued
        }
    }
    fn unload(free: bool, no_media: bool, shutdown: bool) -> Self {
        if no_media {
            Self::None
        } else if free || shutdown {
            Self::Immediate
        } else {
            Self::Queued
        }
    }
}

#[cfg(not(test))]
impl crate::app::ghosts::GhostMedia {
    pub fn load(
        self,
        world: &dyn crate::world::game_hooks::GameWorld,
        class: super::ghost_body::Class,
        player: u64,
        no_media: bool,
        sim_world: &mut crate::World,
    ) -> u64 {
        use super::upgrade_media;
        use crate::world::preload::{MediaPost, PreloadPost};
        let Self { id, placement: initial, .. } = self;
        let g = id.to_raw();
        match Media::load(initial.free_camera, no_media) {
            Media::Immediate => {
                if let Some(upgrade) = initial.upgrade {
                    upgrade_media::game::player_media(
                        world,
                        crate::ids::StatsHandle::from_u64(upgrade),
                        crate::ids::PlayerHandle::from_u64(player),
                        upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                        sim_world,
                    );
                }
            }
            Media::Queued => PreloadPost {
                kind: MediaPost::LoadClass,
                player: initial.player_id.unwrap_or(0) as i32,
                value: class.kind as i32,
            }
            .post(sim_world),
            Media::None => {}
        }
        g
    }

    pub fn unload(self, world: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use super::upgrade_media;
        use crate::world::preload::{MediaPost, PreloadPost};
        let Self { placement: p, shutdown, .. } = self;
        match Media::unload(p.free_camera, p.no_media, shutdown.started()) {
            Media::Immediate => {
                if let Some(upgrade) = p.upgrade {
                    upgrade_media::game::player_media(
                        world,
                        crate::ids::StatsHandle::from_u64(upgrade),
                        crate::ids::PlayerHandle::from_u64(p.player),
                        upgrade_media::Request::Unload,
                        sim_world,
                    );
                }
            }
            Media::Queued => {
                PreloadPost {
                    kind: MediaPost::UnloadClass,
                    player: p.player_id.unwrap_or(0) as i32,
                    value: p.class.kind as i32,
                }
                .post(sim_world);
            }
            Media::None => {}
        }
    }
}

/// The two wire words saved before player/class repair. A successful first
/// read is retained even if the second word fails.
#[derive(Default, Debug, PartialEq)]
pub struct SavedGhost {
    pub class: u32,
    pub player: u32,
}

impl SavedGhost {
    pub fn load<E>(&mut self, mut read: impl FnMut(&mut u32) -> Result<(), E>) -> Result<(), E> {
        read(&mut self.class)?;
        read(&mut self.player)
    }

    pub fn save<E>(&self, mut write: impl FnMut(u32) -> Result<(), E>) -> Result<(), E> {
        write(self.class)?;
        write(self.player)
    }

    pub fn checksum_lines(&self, class_name: &str) -> [String; 2] {
        [
            format!("The Ghost Unit Player Number was: {}", self.player as i32),
            format!("The Object Type was {class_name}"),
        ]
    }
}

#[cfg(test)]
#[path = "ghost_more_tests.rs"]
mod tests;
