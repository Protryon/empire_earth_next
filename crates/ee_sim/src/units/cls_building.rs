//! Building facing and gate terrain checks borrow the map and continent records
//! for the whole decision. Gate opening also needs nearby unit queries.

#![allow(clippy::unnecessary_cast, clippy::excessive_precision)] // the C++'s float constants as written

use super::rec::MapSource;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::uu::EeUnitsUuUnit;
use crate::units::uu_tiles::Tile;
use crate::{world::Map, World};
use ee_base::math::types::GeVector;
use ee_base::math::um::um_arctan2;

/// The world the helpers ask (the game's: cls_host.rs).
pub trait BuildingHost {
    /// a unit's records and pointer members (the unit utilities' read)
    fn unit(&mut self, obj: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsUuUnit;
    /// `unit->GetPosition(out)` (virtual); `EEGetUnitsNear(point, radius, out)`
    fn position(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    fn units_near(&mut self, point: [f32; 3], radius: f32) -> Vec<u64>;
    /// The player's enemy flag and a complex unit's
    /// `mNextPart` (`next`) or `mPreviousPart`
    fn enemy(&mut self, player: Option<PlayerHandle>, other_id: i32, sim_world: &crate::World) -> bool;
    fn gate_pieces(&mut self, unit: Option<UnitHandle>) -> [Option<UnitHandle>; 3];
    /// The occupant and its membership in the gate set.
    fn gate_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> (EeUnitsUuUnit, bool);
}

/// the quarter of each side (0x4c8ef8) and the steps along the four sides (0x4c8f08)
const SIDE_QUARTERS: [i32; 4] = [0, 2, 1, 3];
const SIDE_STEPS: [[i32; 2]; 4] = [[0, 1], [1, 0], [0, -1], [-1, 0]];
const TERRAIN_DEEP_WATER: i32 = 1;
const TERRAIN_SPACE: i32 = 12;
/// the gate's opening range: half the unit's inner sphere plus 1 (0x447010); the search radius (0x447018)
const GATE_RANGE_BASE: f32 = 1.0;
const GATE_SEARCH_RADIUS: f32 = 2.5;
/// the unit set of the units a gate opens for (or against)
#[cfg(not(test))]
pub(super) const GATE_SET: i32 = 0x62;
const MOVEMENT_LAND: u8 = 2;

/// A published editor map may be behind the active test map. In that case
/// no active tile belongs to the published map.
fn active_grid(world: &World) -> Option<&Map> {
    let published = MapSource::Published.select(world).map_or(0, Map::as_handle);
    MapSource::Active(published).select(world)
}

/// `CountTerrainRun`: how many tiles of `terrain` follow (x, y) in steps of (dx, dy), up to `length` (the tiles'
/// coordinates are `unsigned long`s); whether all did.
fn terrain_run(grid: Option<&Map>, x: u32, y: u32, dx: i32, dy: i32, length: i32, terrain: i32) -> (bool, i32) {
    let (mut tx, mut ty) = (x, y);
    let mut i = 0;
    while i < length {
        tx = tx.wrapping_add(dx as u32);
        ty = ty.wrapping_add(dy as u32);
        let tile = grid.and_then(|m| m.tile(i64::from(tx as i32), i64::from(ty as i32)));
        if tile.map(|t| t.terrain_type()) != Some(terrain) {
            break;
        }
        i += 1;
    }
    (i >= length, i)
}

/// `EEGetDockFacing`: the quarter facing the most space within 6 tiles (half weight to the neighbouring sides).
pub fn dock_facing(world: &World, x: u32, y: u32) -> i32 {
    let grid = active_grid(world);
    let mut counts = [0i32; 4];
    for (i, step) in SIDE_STEPS.iter().enumerate() {
        counts[i] = terrain_run(grid, x, y, step[0], step[1], 6, TERRAIN_SPACE).1;
    }
    let mut result = 0;
    let mut best = -1;
    for i in 0..4 {
        let score = (counts[(i + 3) & 3] >> 1) + (counts[(i + 1) & 3] >> 1) + counts[i];
        if score > best {
            best = score;
            result = SIDE_QUARTERS[i];
        }
    }
    result
}

/// `GetNavyYardFacing`: its map quarter when 5 deep water tiles follow that way, else the next side that has them,
/// else the side with the longest run.
pub fn navy_yard_facing(world: &World, x: u32, y: u32) -> i32 {
    let grid = active_grid(world);
    let mut result = facing_quarter(world, x as i32, y as i32);
    let mut best = 0;
    let mut side = 0usize;
    while side < 4 {
        if SIDE_QUARTERS[side] == result {
            break;
        }
        side += 1;
    }
    let mut tries = 0;
    while tries < 4 {
        // (a quarter not in the table leaves the side at 4: the original read past its steps; the quarter is always
        // one of the four)
        let step = SIDE_STEPS[side & 3];
        let (all, count) = terrain_run(grid, x, y, step[0], step[1], 5, TERRAIN_DEEP_WATER);
        if all {
            break;
        }
        if count > best {
            best = count;
            result = SIDE_QUARTERS[side & 3];
        }
        side += 1;
        if side >= 4 {
            side = 0;
        }
        tries += 1;
    }
    if tries < 4 {
        result = SIDE_QUARTERS[side & 3];
    }
    result
}

/// `EEGetFacingQuarter`: the map quarter (0..3) a tile faces from the middle of its continent (space maps) or of
/// the map.
pub fn facing_quarter(world: &World, x: i32, y: i32) -> i32 {
    let size = world.map().map_or(0, |m| m.rts.mSize);
    let center = if MapSource::Order.select(world).is_some_and(|m| m.terrain.is_space_map()) {
        continent_center(world, x, y)
    } else {
        None
    };
    quarter(x, y, size, center)
}

fn continent_center(world: &World, x: i32, y: i32) -> Option<Tile> {
    let manager = super::rec::order_terrain(world)?;
    let id = manager.continent_id_at_in(world, crate::astar::continent_grid::TilePoint { x, y });
    let continent = manager.continent_of_id(id)?;
    let c = crate::astar::objects::inspect_area_in(world, continent, |ar, _| ar.hull_center).unwrap_or_default();
    Some([c.x as i32, c.y as i32])
}

fn quarter(x: i32, y: i32, size: i32, center: Option<Tile>) -> i32 {
    let mut result = 2;
    let (fx, fy) = (x as f32, y as f32);
    let (center_x, center_y, middle_x, middle_y) = if let Some(c) = center {
        (c[0], c[1], c[0] as f32, c[1] as f32)
    } else {
        let middle = size as f32 * 0.5;
        (size / 2, size / 2, middle, middle)
    };
    if x != center_x || y != center_y {
        let mut direction = GeVector { x: middle_x - fx, y: middle_y - fy, z: 0.0 };
        direction.normalize();
        let angle = um_arctan2(-direction.x, direction.y);
        result = if (-0.78539819..=0.78539819).contains(&angle) {
            0
        } else if (-2.3561945..=-0.78539819).contains(&angle) {
            2
        } else if (0.78539819..=2.3561945).contains(&angle) {
            3
        } else {
            1
        };
    }
    result
}

/// `EETurnGatePart`: gate piece `index`'s animation (9 a post, 10 a diagonal post, 11 else) and the yaw it turns to
/// (None: its turn is kept), for a gate in direction 1..4.
pub fn gate_part_turn(direction: i32, index: i32) -> (i32, Option<f32>) {
    match (index, direction) {
        (4, 4) => (10, Some(2.3561945)),
        (4, 3) => (10, Some(-2.3561945)),
        (4, 2) => (9, Some(std::f32::consts::PI)),
        (4, 1) => (9, Some(1.5707964)),
        (0, 4) => (10, Some(-0.78539819)),
        (0, 3) => (10, Some(0.78539819)),
        (0, 2) => (9, Some(0.0)),
        (0, 1) => (9, Some(-1.5707964)),
        _ => (11, None),
    }
}

/// `EEGetWallGateTiles`: the five tiles of a gate line through a tile (1 along x, 2 along y, 3 and 4 the
/// diagonals; none for another direction).
pub fn wall_gate_tiles(t: Tile, direction: i32) -> Vec<Tile> {
    let (x, y) = (t[0], t[1]);
    let step = match direction {
        1 => [1, 0],
        2 => [0, 1],
        3 => [-1, 1],
        4 => [1, 1],
        _ => return Vec::new(),
    };
    (-2..=2).map(|i| [x + step[0] * i, y + step[1] * i]).collect()
}

/// Keep the nested comparison order, including ties and unordered heights.
fn corner_z(z: [f32; 4], highest: bool) -> f32 {
    let pick = |a: f32, b: f32| {
        if highest {
            if a > b {
                a
            } else {
                b
            }
        } else if a < b {
            a
        } else {
            b
        }
    };
    pick(z[0], pick(z[1], pick(z[2], z[3])))
}

/// `EEAreTilesLevel`: every tile on the map, flat or a ramp (0 or 2 raised corners), and the heights within 0.6.
pub fn tiles_level(world: &World, tiles: &[Tile]) -> bool {
    let mut lowest = 100.0f32;
    let mut highest = -100.0f32;
    let grid = active_grid(world);
    let mesh = MapSource::Order.select(world);
    for &[x, y] in tiles {
        let raised = mesh.map_or(0, |m| m.raised_corners(x as u32, y as u32));
        if grid.and_then(|m| m.tile(x.into(), y.into())).is_none() {
            return false;
        }
        let terrain = &mesh.expect("terrain map").terrain;
        let (x, y) = (x as u32, y as u32);
        let corners = [
            terrain.z(x, y),
            terrain.z(x.wrapping_add(1), y),
            terrain.z(x, y.wrapping_add(1)),
            terrain.z(x.wrapping_add(1), y.wrapping_add(1)),
        ];
        let z = corner_z(corners, false);
        if lowest >= z {
            lowest = z;
        }
        let z = corner_z(corners, true);
        if highest <= z {
            highest = z;
        }
        if !matches!(raised, 0 | 2) {
            return false;
        }
    }
    highest - lowest <= 0.6
}

/// `DistanceSquaredTo` between two complex units' locations (the y difference first).
fn distance_squared(a: &EeUnitsUuUnit, b: &EeUnitsUuUnit) -> f32 {
    let dy = a.location[1] - b.location[1];
    let dx = a.location[0] - b.location[0];
    dx * dx + dy * dy
}

/// The opening range of a unit (squared: compared with squared distances).
fn opening_range(inner_sphere: f32) -> f32 {
    let range = inner_sphere * 0.5 + GATE_RANGE_BASE;
    range * range
}

/// The gate piece and its next two: whether `other` is within `range` of any of them.
fn near_gate<H: BuildingHost + ?Sized>(
    h: &mut H,
    pieces: &[Option<UnitHandle>; 3],
    other: &EeUnitsUuUnit,
    range: f32,
    sim_world: &crate::World,
) -> bool {
    for &piece in pieces {
        let p = h.unit(piece, sim_world);
        if distance_squared(&p, other) <= range {
            return true;
        }
    }
    false
}

/// The gate piece, its next piece and the one after, and the units near it (from the last).
fn gate_search<H: BuildingHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>) -> ([Option<UnitHandle>; 3], Vec<u64>) {
    let position = h.position(unit);
    let pieces = h.gate_pieces(unit);
    let units = h.units_near(position, GATE_SEARCH_RADIUS);
    (pieces, units)
}

/// `AreEnemiesNear`: a living enemy unit of the gate set within reach of the gate or its next two pieces.
pub fn enemies_near<H: BuildingHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
    let me = h.unit(unit, sim_world);
    let (pieces, units) = gate_search(h, unit);
    let mut found = false;
    for &other in units.iter().rev() {
        if found {
            break;
        }
        let (u, member) = h.gate_unit(UnitHandle::from_u64(other), sim_world);
        let Some(class) = u.class_fields.as_ref() else { continue };
        if !member || u.unit.mHitPoints <= 0 || me.player == u.player || !h.enemy(u.player, me.player_id, sim_world) {
            continue;
        }
        found = near_gate(h, &pieces, &u, opening_range(class.mInnerCollisionSphere), sim_world);
    }
    found
}

/// `IsPasserNear`: a unit that may pass within reach of the gate or its next two pieces: a mobile land unit the
/// owner is not hostile to, or an enemy of the gate set.
pub fn passer_near<H: BuildingHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
    let me = h.unit(unit, sim_world);
    let (pieces, units) = gate_search(h, unit);
    let mut found = false;
    for &other in units.iter().rev() {
        if found {
            break;
        }
        let (u, member) = h.gate_unit(UnitHandle::from_u64(other), sim_world);
        let friend = u.player == me.player || !h.enemy(me.player, u.player_id, sim_world);
        let Some(class) = u.class_fields.as_ref() else { continue };
        if u.unit.mHitPoints > 0 {
            let passes = if friend {
                if u.stats_max_velocity <= 0.0 {
                    found = false;
                    continue;
                }
                class.mDomains & MOVEMENT_LAND != 0
            } else {
                member
            };
            if passes {
                // the complex unit's location (`GetComplexUnit()`: the unit itself for a complex one)
                let c = if u.complex.is_some() && u.complex != UnitHandle::from_u64(other) {
                    h.unit(u.complex, sim_world)
                } else {
                    u
                };
                if near_gate(h, &pieces, &c, opening_range(class.mInnerCollisionSphere), sim_world) {
                    found = true;
                    continue;
                }
            }
        }
        found = false;
    }
    found
}

#[cfg(test)]
#[path = "cls_building_tests.rs"]
mod tests;
