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
pub(crate) fn construct(class: super::ghost_body::Class, player: u64, no_media: bool) -> u64 {
    use super::{ghost_body::Placement, host_fwd, player_rest, upgrade_media};
    if class.handle == 0 {
        return 0;
    }
    let g = super::obj_fields::new_ghost(class.kind as u32 as usize, player);
    match Media::load(host_fwd::free_camera() != 0, no_media) {
        Media::Immediate => {
            player_rest::game::ee_units_player_rest(
                player as usize as *mut std::ffi::c_void,
                player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK,
                class.kind as u64,
                0,
                0,
            );
            if let Some(upgrade) = Placement::get(g).upgrade {
                upgrade_media::game::player_media(upgrade, player, upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD);
            }
        }
        Media::Queued => host_fwd::preload_post(crate::world::preload::MediaPost::LoadClass, player, class.kind as i32),
        Media::None => {}
    }
    super::obj_fields::with_ghost_mut(g, |o| o.fields.mNoMedia = no_media);
    g
}

#[cfg(not(test))]
pub(crate) fn destroy(g: u64) {
    use super::{ghost_body::Placement, upgrade_media};
    let p = Placement::get(g);
    let shutdown = !p.no_media && !p.free_camera && ee_base::util::system::ee_util_shutdown_in_progress();
    match Media::unload(p.free_camera, p.no_media, shutdown) {
        Media::Immediate => {
            if let Some(upgrade) = p.upgrade {
                upgrade_media::game::player_media(upgrade, p.player, upgrade_media::Request::Unload);
            }
        }
        Media::Queued => {
            crate::world::game_hooks::shared().preload.post_media(
                crate::world::preload::MediaPost::UnloadClass,
                p.player_id.unwrap_or(0) as i32,
                p.class.kind as i32,
            );
        }
        Media::None => {}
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

/// Compute the noted farm slot before reacquiring the ghost to move it.
#[cfg(not(test))]
pub fn move_to_farm_slot(g: u64, direction: i32) {
    let [x, y] = super::ghost_body::Placement::get(g).tile;
    let [tx, ty] = super::uu_ffi::slot_tile(x, y, direction);
    super::obj_fields::with_ghost_mut(g, |o| o.tile(tx, ty));
}

#[cfg(test)]
#[path = "ghost_more_tests.rs"]
mod tests;
