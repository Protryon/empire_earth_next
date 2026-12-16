//! The unit utilities for the other Rust modules' game hosts (round 4): the goals' and the AI's hosts call the noted
//! entry points (uu_ffi.rs) here instead of a C++ host case that called a C++ forwarder that called them, so each
//! call is noted (UUTL) as before. The game's only: a unit test's fake hosts never reach these (they panic there).

#![allow(clippy::missing_panics_doc)]
#![cfg_attr(test, allow(unused_variables, unused_mut, unreachable_code))]

use crate::units::uu_tiles::Tile;
use crate::world::game_hooks::GameWorld;

#[cfg(not(test))]
use crate::units::uu_ffi as ffi;

/// Runs `game` in the game; a unit test never calls it.
macro_rules! game {
    ($e:expr) => {{
        #[cfg(not(test))]
        {
            $e
        }
        #[cfg(test)]
        {
            unreachable!("the unit utilities' game entry points")
        }
    }};
}

/// Run the utility with the goal's session, borrowing the world only for each read.
pub fn with_game<R>(owner: &dyn GameWorld, f: impl FnOnce(&mut dyn crate::units::uu::UuHost) -> R) -> R {
    game!(f(&mut crate::units::uu_host::Session(owner)))
}

/// `EECanStandOn`.
pub fn can_stand_on(owner: &dyn GameWorld, x: i32, y: i32, unit: u64) -> bool {
    game!(ffi::can_stand_on_in(owner, [x, y], unit))
}

/// `EEIsLineBlocked` with its outputs dropped.
pub fn line_blocked(owner: &dyn GameWorld, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    game!(ffi::line_blocked_in(owner, [x1, y1], [x2, y2]).0)
}

/// `EEGetAttackPart`.
pub fn attack_part(owner: &dyn GameWorld, unit: u64, target: u64) -> u64 {
    game!(ffi::ee_units_uu_attack_part(owner, unit, target))
}

/// `EEDepositLoad`.
pub fn deposit_load(owner: &dyn GameWorld, unit: u64, container: u64) {
    game!(ffi::deposit_load_in(owner, unit, container))
}

pub fn find_resource_spot(owner: &dyn GameWorld, unit: u64, target: u64, io: &mut [f32; 3]) -> bool {
    game!(ffi::find_resource_spot_in(owner, unit, target, io))
}

pub fn find_next_free_tile(owner: &dyn GameWorld, unit: u64, target: u64, io: &mut [f32; 3]) -> bool {
    game!(ffi::find_next_free_tile_in(owner, unit, target, io))
}

/// `EEIsWithinReachOf`.
pub fn within_reach_of(owner: &dyn GameWorld, point: [f32; 3], unit: u64, target: u64) -> bool {
    game!(ffi::within_reach(owner, unit, target, Some(point)))
}

/// `EEIsWithinReach(unit, target)` (from the unit's own position).
pub fn within_reach(owner: &dyn GameWorld, unit: u64, target: u64) -> bool {
    game!(ffi::within_reach(owner, unit, target, None))
}

/// `EEGetPathLengthTo(unit, tile, limit, walls)` (the tile's update dropped).
pub fn path_length_to(owner: &dyn GameWorld, unit: u64, tile: Tile, limit: u32, walls: bool) -> f32 {
    game!({
        let mut t = tile;
        ffi::path_length_to_in(owner, unit, &mut t, limit, walls)
    })
}

/// `EEGetTileUnitStanding`.
pub fn tile_unit_standing(owner: &dyn GameWorld, unit: u64, player: u64, unit_type: i32, ignore_owner: bool) -> i32 {
    game!(ffi::tile_unit_standing_in(owner, (unit, player), unit_type, ignore_owner))
}

/// `EEGetBlockingUnits` (2) and `EEGetMovableTileUnits` (1) at published map coordinates.
pub fn tile_units_standing(
    owner: &dyn GameWorld,
    player: u64,
    unit_type: i32,
    [x, y]: Tile,
    standing: i32,
) -> Vec<u64> {
    game!({
        let tile = super::rec::TileSource::Published(x.into(), y.into());
        ffi::tile_units_standing_in(owner, (player, tile), (unit_type, standing), false).1
    })
}

/// `EEGetTilesAroundUnit`.
pub fn tiles_around(
    owner: &dyn GameWorld,
    unit: u64,
    target: u64,
    range: i32,
    corners: i32,
    virtual_call: bool,
) -> Vec<Tile> {
    game!(ffi::tiles_around_in(owner, (unit, target), (range, corners), virtual_call))
}

/// `EEPickTileNear`.
pub fn pick_tile_near(
    owner: &dyn GameWorld,
    tiles: &[Tile],
    unit: u64,
    container: u64,
    ignore_blocked_line: bool,
    io: &mut [f32; 3],
) -> bool {
    game!(ffi::pick_tile_near_in(owner, tiles, (unit, container), ignore_blocked_line, io))
}

/// `EEGetFootprintTiles` (into an empty list).
pub fn footprint_tiles(owner: &dyn GameWorld, unit: u64) -> Vec<Tile> {
    game!({
        let mut tiles = Vec::new();
        ffi::footprint_tiles_in(owner, unit, &mut tiles);
        tiles
    })
}

/// `EEGetUnitsOn` (into an empty list).
pub fn units_on(owner: &dyn GameWorld, tiles: &[Tile]) -> Vec<u64> {
    game!({
        let mut units = Vec::new();
        ffi::units_on_in(owner, tiles, &mut units);
        units
    })
}

/// `EEGetPlayerUnitsOfType` (into an empty list).
pub fn player_units_of_type(owner: &dyn GameWorld, unit_type: i32, index: i32) -> Vec<u64> {
    game!({
        let mut units = Vec::new();
        ffi::player_units_of_type_in(owner, unit_type, index, &mut units);
        units
    })
}

/// `EEGetSquareRing` (19; `square`: `EEGetSideTiles`, 20).
pub(crate) fn square_ring(
    recording: &crate::app::capture::Recording,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    square: bool,
) -> Vec<Tile> {
    use super::uu_note::{Note, Session};
    let n = Note::for_session(if square { 20 } else { 19 }, Some(Session::borrowed(recording)));
    n.i(x.into()).i(y.into()).i(width.into());
    if !square {
        n.i(height.into());
    }
    let tiles = super::uu_tiles::square_ring(x, y, width, height);
    n.t(&tiles);
    tiles
}

pub(super) fn corners_in(
    world: &crate::World,
    corners: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    square: bool,
) -> Vec<Tile> {
    use super::uu_note::{Note, Session};
    let n = Note::for_session(if square { 25 } else { 24 }, Some(Session::borrowed(&world.shared.recording)));
    n.i(corners.into()).i(x.into()).i(y.into()).i(width.into());
    if !square {
        n.i(height.into());
    }
    let tiles = super::uu::ring_corners_in(&mut super::uu_cases::View(world), corners, [x, y], [width, height]);
    n.t(&tiles);
    tiles
}

/// `EEGetRingCorners` (`square` false) and `EEGetCornerTiles` (true, a square of `width`).
pub fn ring_corners(
    owner: &dyn GameWorld,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    square: bool,
) -> Vec<Tile> {
    game!(ffi::ring_corners(owner, corners, x, y, width, height, square))
}

/// `EEGetSquareRingTiles`.
pub fn square_ring_tiles(recording: &crate::app::capture::Recording, x: i32, y: i32, radius: i32) -> Vec<Tile> {
    game!(ffi::square_ring_tiles(recording, x, y, radius))
}

/// `EEGetFarmDropSites(farm, sites)` into an empty list: whether any, the sites.
pub fn farm_drop_sites(owner: &dyn GameWorld, farm: u64) -> (bool, Vec<u64>) {
    game!(ffi::farm_drop_sites_in(owner, farm))
}

/// `EEFindFreeFarm(unit, free_only, ring)`: the farm's complex unit (0: none), the ring reached in `ring`.
pub fn find_free_farm(owner: &dyn GameWorld, unit: u64, free_only: bool, ring: &mut i32) -> u64 {
    game!(ffi::find_free_farm_in(owner, unit, free_only, ring))
}

/// `EEAIRandomShuffle(first, last)`: Dinkum's `random_shuffle` with the AI's generator (`GetRandom(0, count - 1)`
/// for the counts 2, 3, ... up to the length), its draws and swaps in order.
pub fn ai_random_shuffle<T>(items: &mut [T], mut random: impl FnMut(i32, i32) -> i32) {
    for at in 1..items.len() {
        let count = at as i32 + 1;
        let j = random(0, (count - 1).max(0));
        items.swap(at, j as usize);
    }
}

/// `EEGetResourceSpots(resource, tiles)` (into an empty list).
pub fn resource_spots(owner: &dyn GameWorld, resource: u64) -> Vec<Tile> {
    game!({
        let mut tiles = Vec::new();
        ffi::resource_spots_in(owner, resource, &mut tiles);
        tiles
    })
}

/// Test one square at the proposed resource tile and discard the adjusted position.
pub fn place_on_tile(owner: &dyn GameWorld, unit: u64, class: u64, [x, y]: Tile) -> bool {
    game!({
        let mut at = [0.; 3];
        ffi::find_place_on_tile_in(owner, (unit, class), [x, y], 1, [x, y], 1, &mut at)
    })
}

/// `EEStepAsideFromSite(unit, its class, its player, its tile, false)`: the units on a unit's site make way.
pub fn clear_site(owner: &dyn GameWorld, unit: u64) {
    game!(ffi::clear_site(owner, unit))
}
