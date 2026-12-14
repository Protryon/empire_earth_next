//! `EEGhostUnit`'s remaining bodies (the units' lane, round 9; were EEGhostUnit.cpp): the constructor's and the
//! destructor's media, `Reset`, `Load`, `Save`, `SetFarmSlotTile` and `SetAnimation`. Every C++ statement of the
//! originals is one operation of the ghost host ([`GhostHost::ghost`], its
//! `EE_UNITS_GHOST_*` and the `EE_UNITS_GHOST_M_*` below), asked in the original's order.

use crate::units::ghost_body::{
    GhostHost, GhostUpdate, EE_UNITS_GHOST_SET_CAN_PLACE, EE_UNITS_GHOST_SET_TILE_X, EE_UNITS_GHOST_SET_TILE_Y,
    EE_UNITS_GHOST_TILE_X, EE_UNITS_GHOST_TILE_Y,
};
use crate::units::ghost_make::{
    EE_UNITS_GHOST_CLASS_AT, EE_UNITS_GHOST_SET_X, EE_UNITS_GHOST_SET_Y, EE_UNITS_GHOST_SET_Z,
};

// ---- the statements (`op`; the answer)
/// the ghost's `mPlayer = (EEPlayer*)b`
pub const EE_UNITS_GHOST_M_SET_PLAYER: i32 = 4000;
/// the ghost's `mUnitClass = (EEUnitClass*)b`
pub const EE_UNITS_GHOST_M_SET_CLASS: i32 = 4001;
/// `gFreeCamera`
pub const EE_UNITS_GHOST_M_FREE_CAMERA: i32 = 4002;
/// player `a`'s `LoadUnitClassMedia(b)`
pub const EE_UNITS_GHOST_M_LOAD_CLASS_MEDIA: i32 = 4003;
/// the ghost's `mPlayer->SetUnitClassMedia(b, 0x7f)`
pub const EE_UNITS_GHOST_M_SET_CLASS_MEDIA: i32 = 4004;
/// `gDataPreLoading->PostLoadUnitClass(player a's mPlayerID, b)`
pub const EE_UNITS_GHOST_M_POST_LOAD: i32 = 4005;
/// the ghost's `mNoMedia = b != 0`
pub const EE_UNITS_GHOST_M_SET_NO_MEDIA: i32 = 4006;
/// the ghost's `mNoMedia`
pub const EE_UNITS_GHOST_M_NO_MEDIA: i32 = 4007;
/// `UShutdownInProgress()`
pub const EE_UNITS_GHOST_M_SHUTTING_DOWN: i32 = 4008;
/// `gDataPreLoading->PostUnloadUnitClass(the ghost's mPlayer->mPlayerID, its mUnitClass->GetUnitType())`
pub const EE_UNITS_GHOST_M_POST_UNLOAD: i32 = 4009;
/// the ghost's `mPlayer->UnloadUnitClassMedia(mUnitClass->GetUnitType())`
pub const EE_UNITS_GHOST_M_UNLOAD_CLASS_MEDIA: i32 = 4010;
/// the ghost's `mFrame = b`
pub const EE_UNITS_GHOST_M_SET_FRAME: i32 = 4011;
/// the ghost's `mAnimation = b`
pub const EE_UNITS_GHOST_M_SET_ANIMATION_INDEX: i32 = 4012;
/// `memset(the ghost's mFootprint, 0, ...)`
pub const EE_UNITS_GHOST_M_CLEAR_FOOTPRINT: i32 = 4013;
/// `memset(the ghost's mHeights, 0, ...)`
pub const EE_UNITS_GHOST_M_CLEAR_HEIGHTS: i32 = 4014;
/// the ghost's `GetModel()->mStartFrames[b]`
pub const EE_UNITS_GHOST_M_START_FRAME: i32 = 4020;

/// `Reset`'s animation
pub(crate) const RESET_ANIMATION: i64 = 7;

fn q<H: GhostHost + ?Sized>(h: &mut H, op: i32, g: u64) -> i64 {
    h.ghost(op, g, 0, 0, 0)
}

fn qb<H: GhostHost + ?Sized>(h: &mut H, op: i32, g: u64, b: i64) -> i64 {
    h.ghost(op, g, 0, b, 0)
}

fn qab<H: GhostHost + ?Sized>(h: &mut H, op: i32, g: u64, a: u64, b: i64) -> i64 {
    h.ghost(op, g, a, b, 0)
}

/// `Reset()`: an empty, unplaceable ghost at the origin with animation 7.
pub fn reset<H: GhostHost + ?Sized>(h: &mut H, g: u64) {
    h.update(g, GhostUpdate::Reset);
}

pub(crate) fn reset_steps<H: GhostHost + ?Sized>(h: &mut H, g: u64) {
    let zero = i64::from(0.0f32.to_bits());
    qb(h, EE_UNITS_GHOST_SET_X, g, zero);
    qb(h, EE_UNITS_GHOST_SET_Y, g, zero);
    qb(h, EE_UNITS_GHOST_SET_Z, g, zero);
    qb(h, EE_UNITS_GHOST_SET_CAN_PLACE, g, 0);
    qb(h, EE_UNITS_GHOST_M_SET_PLAYER, g, 0);
    qb(h, EE_UNITS_GHOST_SET_TILE_X, g, 0);
    qb(h, EE_UNITS_GHOST_SET_TILE_Y, g, 0);
    qb(h, EE_UNITS_GHOST_M_SET_CLASS, g, 0);
    qb(h, EE_UNITS_GHOST_M_SET_FRAME, g, 0);
    qb(h, EE_UNITS_GHOST_M_SET_ANIMATION_INDEX, g, RESET_ANIMATION);
    qb(h, EE_UNITS_GHOST_M_SET_NO_MEDIA, g, 0);
    q(h, EE_UNITS_GHOST_M_CLEAR_FOOTPRINT, g);
    q(h, EE_UNITS_GHOST_M_CLEAR_HEIGHTS, g);
}

/// The constructor `EEGhostUnit(class, player, no media)`: `Reset`, the class and player, the class media loaded
/// (free camera) or queued (unless no media).
pub fn construct<H: GhostHost + ?Sized>(h: &mut H, g: u64, class: i64, player: u64, no_media: bool) {
    reset(h, g);
    let c = qb(h, EE_UNITS_GHOST_CLASS_AT, 0, class);
    qb(h, EE_UNITS_GHOST_M_SET_CLASS, g, c);
    qb(h, EE_UNITS_GHOST_M_SET_PLAYER, g, player as i64);
    if q(h, EE_UNITS_GHOST_M_FREE_CAMERA, 0) != 0 {
        qab(h, EE_UNITS_GHOST_M_LOAD_CLASS_MEDIA, g, player, class);
        qb(h, EE_UNITS_GHOST_M_SET_CLASS_MEDIA, g, class);
    } else if !no_media {
        qab(h, EE_UNITS_GHOST_M_POST_LOAD, g, player, class);
    }
    qb(h, EE_UNITS_GHOST_M_SET_NO_MEDIA, g, i64::from(no_media));
}

/// The destructor: the class media unloaded (queued unless free camera or shutting down).
pub fn destroy<H: GhostHost + ?Sized>(h: &mut H, g: u64) {
    if q(h, EE_UNITS_GHOST_M_NO_MEDIA, g) == 0 {
        if q(h, EE_UNITS_GHOST_M_FREE_CAMERA, 0) == 0 && q(h, EE_UNITS_GHOST_M_SHUTTING_DOWN, 0) == 0 {
            q(h, EE_UNITS_GHOST_M_POST_UNLOAD, g);
            return;
        }
        q(h, EE_UNITS_GHOST_M_UNLOAD_CLASS_MEDIA, g);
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

/// `SetFarmSlotTile(ghost, direction)`: the ghost moved to the slot tile in `direction` from its tile.
pub fn set_farm_slot_tile<H: GhostHost + ?Sized>(h: &mut H, g: u64, direction: i64) {
    let x = q(h, EE_UNITS_GHOST_TILE_X, g);
    let y = q(h, EE_UNITS_GHOST_TILE_Y, g);
    let next = slot_tile(x, y, direction);
    h.update(g, GhostUpdate::Tile(next[0], next[1]));
}

/// `EEGetSlotTile`'s (noted: its UUTL kind 45, as the original's call wrote)
#[cfg(not(test))]
fn slot_tile(x: i64, y: i64, direction: i64) -> [i32; 2] {
    crate::units::uu_ffi::slot_tile(x as i32, y as i32, direction as i32)
}

#[cfg(test)]
fn slot_tile(x: i64, y: i64, direction: i64) -> [i32; 2] {
    crate::units::uu_tiles::slot_tile([x as i32, y as i32], direction as i32)
}

/// `SetAnimation(index)`: the animation and its first frame.
pub fn set_animation<H: GhostHost + ?Sized>(h: &mut H, g: u64, index: i64) {
    let frame = qb(h, EE_UNITS_GHOST_M_START_FRAME, g, index);
    h.update(g, GhostUpdate::Animation { frame: frame as i32, index: index as i32 });
}

#[cfg(not(test))]
pub fn move_to_farm_slot(ghost: u64, direction: i32) {
    set_farm_slot_tile(&mut super::ghost_body::game::Game::default(), ghost, direction.into());
}

#[cfg(test)]
#[path = "ghost_more_tests.rs"]
mod tests;
