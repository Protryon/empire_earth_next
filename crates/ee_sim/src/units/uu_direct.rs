//! The unit utilities for the other Rust modules' game hosts (round 4): the goals' and the AI's hosts call the noted
//! entry points (uu_ffi.rs) here instead of a C++ host case that called a C++ forwarder that called them, so each
//! call is noted (UUTL) as before. The game's only: a unit test's fake hosts never reach these (they panic there).

#![allow(clippy::missing_panics_doc)]
#![cfg_attr(test, allow(unused_variables, unused_mut, unreachable_code))]

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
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
pub fn with_game<R>(owner: &dyn GameWorld, f: impl FnOnce(&mut dyn crate::units::uu::UnitEdits) -> R) -> R {
    game!(f(&mut crate::units::uu_host::Session(owner)))
}

/// `EECanStandOn`.
pub(super) fn can_stand_on(world: &crate::World, tile: Tile, unit: Option<UnitHandle>) -> bool {
    use super::uu::PlacementReader;
    let mut reader = super::uu_cases::View(world);
    let map = reader.map_handle();
    let handle = reader.tile_handle(map, tile);
    super::uu_note::stand_check(&mut reader, tile, unit, handle, world)
}

/// `EEIsLineBlocked` with its outputs dropped.
pub fn line_blocked(owner: &dyn GameWorld, x1: i32, y1: i32, x2: i32, y2: i32, sim_world: &crate::World) -> bool {
    game!(super::uu_adapt::line_blocked_in(owner, super::uu_adapt::LineOrigin::Tile([x1, y1]), [x2, y2], sim_world))
}

/// `EEDepositLoad`.
pub fn deposit_load(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    container: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    game!(ffi::deposit_load_in(owner, unit, container, sim_world))
}

pub fn find_resource_spot(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    game!(ffi::find_resource_spot_in(owner, unit, target, io, sim_world))
}

pub fn find_next_free_tile(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    game!(ffi::find_next_free_tile_in(owner, unit, target, io, sim_world))
}

/// `EEIsWithinReachOf` from a waypoint or `EEIsWithinReach` from the worker.
pub(super) fn within_reach_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    at: Option<[f32; 3]>,
) -> bool {
    game!(ffi::within_reach_in(world, unit, target, at))
}

/// `EEGetPathLengthTo(unit, tile, limit, walls)` (the tile's update dropped).
pub fn path_length_to(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    tile: Tile,
    limit: u32,
    walls: bool,
    sim_world: &mut crate::World,
) -> f32 {
    game!({
        let mut t = tile;
        ffi::path_length_to_in(owner, unit, &mut t, limit, walls, sim_world)
    })
}

/// Geometry and occupants for construction decisions. Each utility note
/// closes before the next one starts, including skipped and empty tiles.
pub(crate) fn footprint_in(world: &crate::World, unit: Option<UnitHandle>) -> Vec<Tile> {
    #[cfg(not(test))]
    {
        let mut tiles = Vec::new();
        drop(ffi::footprint_note(world, unit, &mut tiles));
        tiles
    }
    #[cfg(test)]
    footprint_unrecorded(world, unit)
}

/// Read the same footprint without emitting a utility record during scenario validation.
pub(crate) fn footprint_unrecorded(world: &crate::World, unit: Option<UnitHandle>) -> Vec<Tile> {
    let mut tiles = Vec::new();
    super::uu::footprint_from(
        &mut super::uu_cases::View(world),
        super::uu::UuView(super::uu::unit_record(world, unit)),
        &mut tiles,
    );
    tiles
}

impl super::world::SiteRecords for super::uu_cases::View<'_> {
    fn site_unit(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> super::rust_goal::EeUnitsBuildUnit {
        let Some(unit) = unit else { return Default::default() };
        let view = crate::world::UnitView::from_world_handle(self.0, unit).expect("a unit handle");
        super::rust_goal::build_unit_in(self.0, &view, false)
    }
    fn footprint_tiles(&mut self, unit: Option<UnitHandle>) -> Vec<(i32, i32)> {
        footprint_in(self.0, unit).into_iter().map(|[x, y]| (x, y)).collect()
    }
    fn footprint_units(&mut self, unit: Option<UnitHandle>) -> Vec<UnitHandle> {
        game!({
            let tiles = footprint_in(self.0, unit);
            let mut units = Vec::new();
            ffi::units_on_tiles(self, &tiles, &mut units, self.0);
            units.into_iter().filter_map(UnitHandle::from_u64).collect()
        })
    }
    fn blocking_units(&mut self, player: Option<PlayerHandle>, unit_type: i32, x: i32, y: i32) -> Vec<UnitHandle> {
        game!({
            let tile = super::rec::TileSource::Order(x.into(), y.into());
            ffi::standing_units(self, (player, tile), (unit_type, 2), false, self.0)
                .finish(self.0)
                .1
                .into_iter()
                .filter_map(UnitHandle::from_u64)
                .collect()
        })
    }
    fn movable_units(&mut self, player: Option<PlayerHandle>, unit_type: i32, x: i32, y: i32) -> Vec<UnitHandle> {
        game!({
            let tile = super::rec::TileSource::Order(x.into(), y.into());
            ffi::standing_units(self, (player, tile), (unit_type, 1), false, self.0)
                .finish(self.0)
                .1
                .into_iter()
                .filter_map(UnitHandle::from_u64)
                .collect()
        })
    }
    fn tile_standing(
        &mut self,
        unit: UnitHandle,
        player: Option<PlayerHandle>,
        unit_type: i32,
        sim_world: &crate::World,
    ) -> i32 {
        game!(ffi::tile_unit_standing_in(self, (Some(unit), player), unit_type, sim_world))
    }
}

/// EEGetTilesAroundUnit followed by EEPickTileNear for boarding.
pub(crate) fn pick_adjacent(
    owner: &dyn GameWorld,
    actors: (Option<UnitHandle>, Option<UnitHandle>),
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    game!(ffi::pick_tile_near_in(owner, actors, ffi::Approach::Adjacent, io, sim_world))
}

/// `EEGetPlayerUnitsOfType` (into an empty list).
pub fn player_units_of_type(owner: &dyn GameWorld, unit_type: i32, index: i32, sim_world: &crate::World) -> Vec<u64> {
    game!({
        let mut units = Vec::new();
        ffi::player_units_of_type_in(owner, unit_type, index, &mut units, sim_world);
        units
    })
}

/// `EEGetSquareRing` (19; `square`: `EEGetSideTiles`, 20).
pub(crate) fn square_ring(world: &crate::World, x: i32, y: i32, width: i32, height: i32, square: bool) -> Vec<Tile> {
    let n = super::uu_note::Note::begin(world, if square { 20 } else { 19 });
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
    let n = super::uu_note::Note::begin(world, if square { 25 } else { 24 });
    n.i(corners.into()).i(x.into()).i(y.into()).i(width.into());
    if !square {
        n.i(height.into());
    }
    let tiles = super::uu::ring_corners_in(&mut super::uu_cases::View(world), corners, [x, y], [width, height]);
    n.t(&tiles);
    tiles
}

/// `EEGetRingCorners` (`square` false) and `EEGetCornerTiles` (true, a square of `width`).
#[allow(clippy::too_many_arguments)]
pub fn ring_corners(
    owner: &dyn GameWorld,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    square: bool,
    sim_world: &crate::World,
) -> Vec<Tile> {
    game!(ffi::ring_corners(owner, corners, x, y, width, height, square, sim_world))
}

/// `EEGetSquareRingTiles`.
pub fn square_ring_tiles(world: &crate::World, x: i32, y: i32, radius: i32) -> Vec<Tile> {
    game!(ffi::square_ring_tiles(world, x, y, radius))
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
pub fn resource_spots(world: &crate::World, resource: Option<UnitHandle>) -> Vec<Tile> {
    game!({
        let mut tiles = Vec::new();
        ffi::resource_spots_in(world, resource, &mut tiles);
        tiles
    })
}

/// Test one square at the proposed resource tile and discard the adjusted position.
pub fn place_on_tile(
    world: &crate::World,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    [x, y]: Tile,
) -> bool {
    game!({
        let mut at = [0.; 3];
        ffi::find_place_on_tile_in(world, (unit, class), [x, y], 1, [x, y], 1, &mut at)
    })
}

/// `EEStepAsideFromSite(unit, its class, its player, its tile, false)`: the units on a unit's site make way.
pub fn clear_site(owner: &dyn GameWorld, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    game!(ffi::step_aside_in(owner, super::uu_world::ClearanceSite::Current { unit }, sim_world))
}
