//! Terrain edits, rolling map checksums and nearby sight changes. Checksums use
//! the published map or the active standalone map and advance only its cursor.
// the negated float tests are the C++'s (a NaN takes the same branch)
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::terrain::ColorSetId;
use ee_base::math::types::GeVector;
use ee_base::random::URandom;
use ee_base::sparse::TilePoint;

use crate::game_ids::TerrainType;
use crate::ids::TileHandle;

/// `kCliffNormalTolerance`.
const CLIFF_NORMAL_TOLERANCE: f32 = 0.075;
/// `kChecksumScale`.
const CHECKSUM_SCALE: f32 = -1000.0;

/// The map's numbers the bodies read (`RTSMap`'s and `EEMap`'s plain members, names kept).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppMapDims {
    /// `size`: the square's side in tiles
    pub size: i32,
    /// `l195610` and `l195614`: the diamond's two side lengths
    pub l195610: i32,
    pub l195614: i32,
    /// `f1955f4`: the tile height (`GetF1955F4`)
    pub f1955f4: f32,
    /// `u195650`: the base terrain; `u19565c`: the cliff terrain
    pub base_terrain: i32,
    pub cliff_terrain: i32,
    /// `u19561c`: the player count
    pub players: u32,
}

/// A terrain table row's numbers (`EETerrainTable`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Terrain {
    pub texture_set: i32,
    pub terrain_type: TerrainType,
    pub color_type: i32,
}

/// The map's C++ parts and the mesh. Coordinates are the C++'s: a tile's `GetTile` takes them unsigned (a negative
/// one is off the map), the mesh's calls take them as `unsigned long`.
pub trait MapHost {
    /// `GetTile(x, y) != NULL`
    fn tile(&mut self, x: i32, y: i32) -> bool;
    /// the tile's `terrain_type` (the tile exists)
    fn terrain_type(&mut self, x: i32, y: i32) -> TerrainType;
    /// `GetTile(x, y)->SetTerrainType(t, (x, y), this)` (the tile exists)
    fn set_terrain_type(&mut self, x: i32, y: i32, terrain_type: TerrainType);
    /// `SetTileTerrain(x, y, set, unload)`
    fn set_tile_terrain(&mut self, tile: TilePoint, texture_set: i32, unload: bool);
    /// `EETerrainTable::Get(id)`'s numbers (the row exists, as the C++ assumed)
    fn terrain(&mut self, id: i32) -> Terrain;
    /// `EETerrainTypeTable::Get(color_type)->mColorSetID`
    fn color_set(&mut self, color_type: i32) -> ColorSetId;
    /// `EETerrainTable::sCliffTable[id]`'s first and last terrains
    fn cliff(&mut self, id: i32) -> (i32, i32);
    // the terrain mesh
    fn z(&mut self, x: u32, y: u32) -> f32;
    fn normal(&mut self, x: u32, y: u32) -> GeVector;
    fn texture_set(&mut self, x: u32, y: u32) -> u32;
    fn valid_tile(&mut self, x: u32, y: u32) -> bool;
    fn valid_point(&mut self, x: u32, y: u32) -> bool;
    fn space_tile(&mut self, x: u32, y: u32) -> bool;
    fn set_color_set(&mut self, x: u32, y: u32, set: ColorSetId);
    fn set_water_color_set(&mut self, x: u32, y: u32);
}

/// The simulation's sight changes, separated from terrain painting and asset loading.
pub(crate) trait SightMap {
    fn next_water(&mut self, scan: &mut SightScan, sim_world: &crate::World) -> Option<(Option<TileHandle>, [i32; 2])>;
    fn sight_at(
        &mut self,
        tile: Option<TileHandle>,
        at: [i32; 2],
        add: bool,
        shared: bool,
        sim_world: &mut crate::World,
    );
    /// Notify the minimap before changing the terrain reference count.
    fn show(&mut self, at: [i32; 2], on: bool, sim_world: &mut crate::World);
}

fn u(v: i32) -> u32 {
    v as u32
}

/// The C cast `(long)f`: truncation; the x86 conversion's "integer indefinite" (the type's minimum) out of range.
pub fn ftol(f: f32) -> i32 {
    let t = f.trunc();
    if t.is_nan() || t < i32::MIN as f32 || t >= -(i32::MIN as f32) {
        i32::MIN
    } else {
        t as i32
    }
}

/// `UpdateWater(x, y)`: the four tiles around a vertex re-typed from their terrain, then the vertex's colour set:
/// the water's below sea level, else its terrain's.
pub fn update_water(h: &mut impl MapHost, d: &EeAppMapDims, x: i32, y: i32) {
    for ty in y - 1..=y {
        for tx in x - 1..=x {
            if h.tile(tx, ty) {
                let set = h.texture_set(u(tx), u(ty)) as i32;
                let terrain_type = h.terrain(set).terrain_type;
                h.set_terrain_type(tx, ty, terrain_type);
            }
        }
    }
    let (mut vx, mut vy) = (x, y);
    if !h.valid_tile(u(x), u(y)) {
        if y > d.l195614 && x > d.l195614 {
            vx = x - 1;
            vy = y - 1;
        } else if x > d.l195610 && y <= d.l195614 {
            vx = x - 1;
        } else if y > d.l195610 && x <= d.l195614 {
            vy = y - 1;
        }
    }
    if h.z(u(x), u(y)) < 0.0 {
        h.set_water_color_set(u(x), u(y));
    } else {
        let set = if h.valid_tile(u(vx - 1), u(vy - 1)) {
            h.texture_set(u(vx - 1), u(vy - 1))
        } else {
            h.texture_set(u(vx), u(vy))
        };
        let color_type = h.terrain(set as i32).color_type;
        let color_set = h.color_set(color_type);
        h.set_color_set(u(x), u(y), color_set);
    }
}

/// `CreateMap`'s fill (after `Create` and the region tables): every point the base terrain's colour set, every tile
/// its texture and terrain type.
pub fn fill_base_terrain(h: &mut impl MapHost, d: &EeAppMapDims) {
    let count = u(d.size) + 1;
    let base = h.terrain(d.base_terrain);
    let color_set = h.color_set(base.color_type);
    for x in 0..count {
        for y in 0..count {
            if h.valid_point(x, y) {
                h.set_color_set(x, y, color_set);
            }
            if !h.valid_tile(x, y) {
                continue;
            }
            h.set_tile_terrain(TilePoint { x: x as i32, y: y as i32 }, base.texture_set, false);
            h.set_terrain_type(x as i32, y as i32, base.terrain_type);
        }
    }
}

/// Keep the local visibility decision and ordered tile list across callbacks.
/// Only resolve the next water tile after the previous sight change returns.
pub(crate) struct SightScan {
    center: [f32; 2],
    radius: f32,
    shared: bool,
    visible: bool,
    remaining: Option<std::vec::IntoIter<[i32; 2]>>,
}

impl SightScan {
    /// None disables the scan before emitting a tiles-near capture.
    pub(crate) fn prepare(
        &mut self,
        start: impl FnOnce([f32; 2], f32, bool) -> Option<(bool, Vec<[i32; 2]>)>,
    ) -> Option<()> {
        if self.remaining.is_none() {
            let (visible, tiles) = start(self.center, self.radius, self.shared)?;
            self.visible = visible;
            self.remaining = Some(tiles.into_iter());
        }
        Some(())
    }
    /// A valid water tile can lack an RTS tile, in which case it has no handle.
    pub(crate) fn next_water(
        &mut self,
        mut water: impl FnMut([i32; 2]) -> Option<Option<TileHandle>>,
    ) -> Option<(Option<TileHandle>, [i32; 2])> {
        self.remaining.as_mut()?.find_map(|at| water(at).map(|tile| (tile, at)))
    }
}

/// `AddSight` (`add`) / `RemoveSight`: the player's own or shared sight of the mesh-flagged tiles near a point; the
/// mini map's counts and the mesh's references too when the local player sees through it.
pub(crate) fn sight(
    h: &mut impl SightMap,
    x: f32,
    y: f32,
    radius: f32,
    shared: bool,
    add: bool,
    sim_world: &mut crate::World,
) {
    let mut scan = SightScan { center: [x, y], radius, shared, visible: false, remaining: None };
    while let Some((tile, at)) = h.next_water(&mut scan, sim_world) {
        h.sight_at(tile, at, add, shared, sim_world);
        if scan.visible {
            h.show(at, add, sim_world);
        }
    }
}

/// `ComputeChecksum`: the tiles' and corner heights' sums of the next 64 x 64 window; `cursor` advances (past the
/// right edge to the next band's start).
pub fn compute_checksum(world: &mut crate::World) -> i32 {
    use crate::app::capture_record::{tag, Payload};
    let map = match crate::world::WorldView::from_world(world) {
        Some(view) => world.map_by_handle(view.map_handle()),
        None => world.map(),
    };
    let Some(map) = map else { return 0 };
    let size = u(map.rts.size);
    if size == 0 {
        return 0;
    }
    let handle = map.key();
    let before = map.fields.checksum_cursor;
    let start_x = before % size;
    let start_y = before / size;
    let mut sum: i32 = 0;
    let end_x = start_x.wrapping_add(0x40);
    let end_y = start_y.wrapping_add(0x40);
    for y in start_y..end_y {
        for x in start_x..end_x {
            let Some(tile) = map.tile(i64::from(x), i64::from(y)) else { continue };
            sum = sum.wrapping_add(tile.terrain_type().raw());
            for player in 0..map.rts.u19561c {
                sum = sum.wrapping_add(tile.visibility(player as usize) as i32);
            }
            for &id in tile.doppelgangers() {
                let image = crate::units::obj_fields::DoppelgangerView::new(world, id).expect("live tile image");
                sum = sum.wrapping_add(image.unit().expect("live image unit").rts.unit_id as i32);
            }
            // A tile-only standalone map has no corner heights.
            if map.terrain.point_rows().is_empty() {
                continue;
            }
            let a = ftol(map.terrain.z(x, y + 1) * 1000.0);
            let b = ftol(map.terrain.z(x + 1, y + 1) * CHECKSUM_SCALE);
            let c = ftol(map.terrain.z(x, y) * CHECKSUM_SCALE);
            let e = ftol(map.terrain.z(x + 1, y) * CHECKSUM_SCALE);
            sum = sum.wrapping_add(a.wrapping_sub(b).wrapping_sub(c).wrapping_sub(e));
        }
    }
    let cursor = if end_x < size {
        before.wrapping_add(0x40)
    } else {
        let next = end_y.wrapping_mul(size);
        if next >= size.wrapping_mul(size) {
            0
        } else {
            next
        }
    };
    world.map_by_handle_mut(handle).expect("sampled map").fields.checksum_cursor = cursor;
    let recording = &world.shared.recording;
    if recording.active() {
        let mut r = Payload::default();
        r.u32(before).i32(sum).u32(cursor);
        recording.commit(tag(b"MAPK"), &r.0);
    }
    sum
}

/// `GetTileCount`: the square minus its two cut-off corner triangles.
pub fn tile_count(d: &EeAppMapDims) -> u32 {
    let width = d.l195614 - 1;
    let height = d.l195610 - 1;
    let a = ftol((height + 1).wrapping_mul(height) as f32 * 0.5);
    let b = ftol((width + 1).wrapping_mul(width) as f32 * 0.5);
    u(d.size.wrapping_mul(d.size).wrapping_sub(2_i32.wrapping_mul(1) * a.wrapping_add(b)))
}

/// Editor paint covers both edges on each axis, visiting the highest row first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaintRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PaintRect {
    pub fn tiles(self) -> impl Iterator<Item = [i32; 2]> {
        (self.bottom..=self.top).rev().flat_map(move |y| (self.left..=self.right).map(move |x| [x, y]))
    }

    /// Cover these tiles plus a margin. The cliff scan stops before its top and right edges.
    pub fn cliff_bounds(self, margin: i32) -> CliffBounds {
        CliffBounds {
            left: self.left.wrapping_sub(margin),
            bottom: self.bottom.wrapping_sub(margin),
            right: self.right.wrapping_add(1).wrapping_add(margin),
            top: self.top.wrapping_add(1).wrapping_add(margin),
        }
    }

    fn lower_left(x: i32, y: i32) -> Self {
        Self { left: x - 1, right: x, bottom: y - 1, top: y }
    }
}

/// Cliff scans visit columns first and exclude the top and right edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CliffBounds {
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
}

impl CliffBounds {
    pub fn square(size: i32) -> Self {
        Self { left: 0, right: size, bottom: 0, top: size }
    }

    // The original loops compared unsigned endpoints. In particular a negative start
    // followed by a positive end visits no tiles on that axis.
    fn columns(self) -> std::ops::Range<u32> {
        u(self.left)..u(self.right)
    }

    fn rows(self) -> std::ops::Range<u32> {
        u(self.bottom)..u(self.top)
    }
}

/// Paint the tiles except those declined by a mod. Recolour the vertices of the entire rectangle.
pub fn paint_terrain_rect(
    h: &mut impl MapHost,
    d: &EeAppMapDims,
    area: PaintRect,
    terrain: i32,
    cliff: i32,
    left_out: &std::collections::BTreeSet<[i32; 2]>,
) {
    let t = h.terrain(terrain);
    for [x, y] in area.tiles() {
        if h.tile(x, y) && !left_out.contains(&[x, y]) {
            h.set_tile_terrain(TilePoint { x, y }, t.texture_set, true);
            h.set_terrain_type(x, y, t.terrain_type);
        }
    }
    set_cliff_color_sets(h, d, area, cliff);
}

/// `PaintTerrain(x, y, terrain)`: the tile's terrain type, its and its lower-left neighbours' textures, their
/// vertices' colours.
pub fn paint_terrain(h: &mut impl MapHost, d: &EeAppMapDims, TilePoint { x, y }: TilePoint, terrain: i32) {
    let t = h.terrain(terrain);
    if !h.tile(x, y) {
        return;
    }
    h.set_terrain_type(x, y, t.terrain_type);
    for tx in x - 1..x + 1 {
        for ty in y - 1..y + 1 {
            if h.tile(tx, ty) {
                h.set_tile_terrain(TilePoint { x: tx, y: ty }, t.texture_set, true);
            }
        }
    }
    set_cliff_color_sets(h, d, PaintRect::lower_left(x, y), t.color_type);
}

/// `SetCliffColorSets(left, right, top, bottom, cliff)`: the rectangle's vertices above water take the colour
/// type's colour set (the bottom row and left column only their inner corners).
pub fn set_cliff_color_sets(h: &mut impl MapHost, d: &EeAppMapDims, area: PaintRect, cliff: i32) {
    let set = h.color_set(cliff);
    for [x, y] in area.tiles() {
        if !h.tile(x, y) {
            continue;
        }
        for i in 0..4 {
            if y == area.bottom {
                if x == area.left {
                    if i != 1 {
                        continue;
                    }
                } else if i == 2 || i == 3 {
                    continue;
                }
            } else if x == area.left && (i == 0 || i == 2) {
                continue;
            }
            let (px, py) = match i {
                0 => (x, y + 1),
                1 => (x + 1, y + 1),
                2 => (x, y),
                _ => (x + 1, y),
            };
            if !(-d.f1955f4 > h.z(u(px), u(py))) {
                h.set_color_set(u(px), u(py), set);
            }
        }
    }
}

/// The lowest and highest of a tile's four corners, compared as the C++ did.
fn corners(h: &mut impl MapHost, x: u32, y: u32) -> (f32, f32) {
    let mut min = h.z(x, y);
    let mut max = min;
    for (cx, cy) in [(x, y + 1), (x + 1, y), (x + 1, y + 1)] {
        let z = h.z(cx, cy);
        if z < min {
            min = z;
        }
        if z > max {
            max = z;
        }
    }
    (min, max)
}

fn normalized(x: f32, y: f32, z: f32) -> GeVector {
    let mut v = GeVector { x, y, z };
    v.normalize();
    v
}

/// `UpdateCliffs(left, right, bottom, top)`: steep tiles of the rectangle become cliffs textured from the cliff
/// terrain by slope direction; then tiles with three or more cliff neighbours become cliffs too.
pub fn update_cliffs(h: &mut impl MapHost, d: &EeAppMapDims, area: CliffBounds) {
    let facing_y = normalized(0.0, -1.0, 1.0);
    let facing_x = normalized(1.0, 0.0, 1.0);
    let cliff_height = d.f1955f4 * 1.5 - 0.0001;
    let mut random = URandom { seed: 0 };
    let (first, last) = h.cliff(d.cliff_terrain);
    let mut table = [[0_i32; 32]; 32];
    for row in table.iter_mut() {
        for entry in row.iter_mut() {
            *entry = random.generate_int(0, last - first) + first;
        }
    }
    for x in area.columns() {
        for y in area.rows() {
            if !h.tile(x as i32, y as i32) {
                continue;
            }
            let (min, max) = corners(h, x, y);
            if !(max >= d.f1955f4 && max - min >= cliff_height) {
                continue;
            }
            let (x, y) = (x as i32, y as i32);
            h.set_terrain_type(x, y, TerrainType::CLIFF);
            for tx in x - 1..x + 1 {
                for ty in y - 1..y + 1 {
                    if !h.tile(tx, ty) {
                        continue;
                    }
                    let mut n = h.normal(u(tx), u(ty));
                    for (nx, ny) in [(tx + 1, ty), (tx, ty + 1), (tx + 1, ty + 1)] {
                        let m = h.normal(u(nx), u(ny));
                        n.x += m.x;
                        n.y += m.y;
                        n.z += m.z;
                    }
                    n = GeVector { x: 0.25 * n.x, y: 0.25 * n.y, z: 0.25 * n.z };
                    let terrain = if 1.0 - facing_y.dot(n) < CLIFF_NORMAL_TOLERANCE {
                        first
                    } else if 1.0 - facing_x.dot(n) < CLIFF_NORMAL_TOLERANCE {
                        last
                    } else {
                        table[(tx % 32) as usize][(ty % 32) as usize]
                    };
                    let set = h.terrain(terrain).texture_set;
                    h.set_tile_terrain(TilePoint { x: tx, y: ty }, set, true);
                }
            }
            let color_type = h.terrain(first).color_type;
            set_cliff_color_sets(h, d, PaintRect::lower_left(x, y), color_type);
        }
    }
    for x in area.columns() {
        for y in area.rows() {
            if !h.tile(x as i32, y as i32) || h.terrain_type(x as i32, y as i32) == TerrainType::CLIFF {
                continue;
            }
            let mut count = 0;
            let space = h.space_tile(x, y);
            for n in 0..4 {
                let nx = x.wrapping_sub(n & 1);
                let ny = y.wrapping_sub(n >> 1);
                if h.tile(nx as i32, ny as i32) {
                    let id = h.texture_set(nx, ny);
                    for k in first..=last {
                        if h.terrain(k).texture_set == id as i32 {
                            count += 1;
                            break;
                        }
                    }
                } else if !space {
                    count += 1;
                }
            }
            if count >= 3 {
                h.set_terrain_type(x as i32, y as i32, TerrainType::CLIFF);
            }
        }
    }
}

/// `RemoveFlatCliffs(left, right, bottom, top)`: cliff tiles that are no longer steep go back to the base terrain.
pub fn remove_flat_cliffs(h: &mut impl MapHost, d: &EeAppMapDims, area: CliffBounds) {
    let flat = d.f1955f4 * 1.5;
    for x in area.columns() {
        for y in area.rows() {
            if !h.tile(x as i32, y as i32) {
                continue;
            }
            let (min, max) = corners(h, x, y);
            if !(max - min < flat) || h.terrain_type(x as i32, y as i32) != TerrainType::CLIFF {
                continue;
            }
            paint_terrain(h, d, TilePoint { x: x as i32, y: y as i32 }, d.base_terrain);
            let terrain_type = h.terrain(d.base_terrain).terrain_type;
            h.set_terrain_type(x as i32, y as i32, terrain_type);
        }
    }
}
