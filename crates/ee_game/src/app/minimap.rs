//! The minimap's layers: the sight, buildings and units of each cell, their pixels and the terrain's.
//! Changes mark cells; [`EeAppMiniMap::settle`] then picks the pixel of each marked cell once. A full redraw
//! also samples the game's terrain and its per-tile list of units.
//!
//! The pixels are shared with the snapshots the game publishes ([`crate::rts::minimap`]): a change copies them
//! only when a snapshot still holds them.

// the C++'s literals, kept
#![allow(clippy::excessive_precision)]

use std::sync::Arc;

use ee_base::math::types::GeTransformation;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeVector};
use ee_base::math::um::lrintf;
use ee_data::pixel::PixelFormatId::R5G6B5;
pub use ee_sim::app::minimap::{EeAppMiniMapItem, OFF_MAP};

/// The cells per side and in all.
pub(crate) const SIDE: i32 = 0x40;
pub(crate) const CELLS: usize = 0x1000;
/// The terrain texture's side in pixels (`kMiniMapSize`).
const PIXELS: f32 = 128.0;
/// `gMiniMapAmbient`: the terrain colours' ambient term.
const AMBIENT: [f32; 3] = [0.102745101, 0.132549018, 0.188235298];

/// A building's dot (`MMPlayerUnit`: compared by player and colour).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAppMiniMapDot {
    pub player: u16,
    pub color: u16,
    /// 1: a resource the units' dots go after
    pub flag: i32,
}

/// A unit's dot (`MMMapUnit`: compared by player, colour and tile).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAppMiniMapUnitDot {
    pub player: u16,
    pub color: u16,
    pub flag: i32,
    pub x: i32,
    pub y: i32,
}

/// A tile's sight as `TellTileVisibility` reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileSight {
    /// `IsSeenBy(local)`, or the free camera
    pub seen: bool,
    /// `IsVisibleTo(local)`
    pub visible: bool,
    /// the local player sees all, or the free camera
    pub all: bool,
    /// `GetVisibility(local)`
    pub visibility: u32,
}

/// The C++ parts and the mesh.
pub trait CellVisibility {
    /// whether a unit dot on the tile is drawn: no tile, the local player sees it, or the free camera
    fn unit_shown(&mut self, x: i32, y: i32) -> bool;
}

pub trait MiniMapHost: CellVisibility {
    /// the tile's sight (None: no tile)
    fn tile_sight(&mut self, x: i32, y: i32) -> Option<TileSight>;
    /// `TellTile`: the tile's own doppelgangers of the local player and its living visible units, in its order
    fn tile_items(&mut self, x: i32, y: i32, out: &mut Vec<EeAppMiniMapItem>, sim_world: &ee_sim::World);
    /// `EETerrainTable::Get(id)->mColor`
    fn terrain_color(&mut self, id: u32) -> [f32; 3];
    // the terrain mesh
    fn valid_point(&mut self, x: u32, y: u32) -> bool;
    fn valid_tile(&mut self, x: u32, y: u32) -> bool;
    fn texture_set(&mut self, x: u32, y: u32) -> u32;
    fn vertex_color(&mut self, x: u32, y: u32) -> [f32; 3];
    fn normal(&mut self, x: u32, y: u32) -> GeVector;
}

/// The mini map's Rust half.
pub struct EeAppMiniMap {
    /// `mU1015C`: each cell's sight count (0 unexplored)
    pub counts: [u16; CELLS],
    /// `mPlayerUnits`: the buildings' dots per cell, head first
    pub dots: Vec<Vec<EeAppMiniMapDot>>,
    /// `mMapUnits`: the units' dots per cell
    pub units: Vec<Vec<EeAppMiniMapUnitDot>>,
    pub map_to_pixel: GeTransformation,
    pub pixel_to_map: GeTransformation,
    pub map_to_cell: GeTransformation,
    /// `mL12178`, `mL1217C`: the map points one pixel spans
    pub pixel_width: i32,
    pub pixel_height: i32,
    /// the world map's two side lengths (`mL195614`, `mL195610`) at the last redraw's walk
    pub width: i32,
    pub height: i32,
    pub pixels: Pixels,
    /// The cells whose pixel may be out of date, each once.
    marked: Vec<u16>,
    is_marked: [bool; CELLS],
}

/// The two images the display is made of.
#[derive(Clone)]
pub struct Pixels {
    /// R5G6B5 terrain pixels, in row order.
    terrain: Arc<[u16; 128 * 128]>,
    /// A4R4G4B4 unit/fog pixels in the same column order as counts and dots.
    pub cells: Arc<[u16; CELLS]>,
    /// The shorter side of the world's map, 0 before the first redraw.
    min_side: i32,
}

impl Default for Pixels {
    fn default() -> Self {
        Self { terrain: Arc::new([0; 128 * 128]), cells: Arc::new([0xf000; CELLS]), min_side: 0 }
    }
}

impl Default for EeAppMiniMap {
    fn default() -> Self {
        EeAppMiniMap {
            counts: [0; CELLS],
            dots: vec![Vec::new(); CELLS],
            units: vec![Vec::new(); CELLS],
            map_to_pixel: GeTransformation::default(),
            pixel_to_map: GeTransformation::default(),
            map_to_cell: GeTransformation::default(),
            pixel_width: 0,
            pixel_height: 0,
            width: 0,
            height: 0,
            pixels: Pixels::default(),
            marked: Vec::new(),
            is_marked: [false; CELLS],
        }
    }
}

impl Pixels {
    /// Composite terrain and unit/fog cells into the RGBA image the HUD shows. The map changes at nearly every tick, so
    /// this works a row at a time, channel by channel, in numbers of 16 bits (255 * 255 + 127 fits).
    pub fn composite_rgba(&self) -> Vec<u8> {
        const WIDTH: usize = 128;
        let cell_extent = if self.min_side > 0 && self.min_side < SIDE { self.min_side as f32 } else { SIDE as f32 };
        let cell_at: [usize; WIDTH] = std::array::from_fn(|x| {
            (((x as f32 + 0.5) * (1.0 / 128.0)) * cell_extent).floor().clamp(0.0, (SIDE - 1) as f32) as usize
        });
        let mut out = vec![255u8; WIDTH * WIDTH * 4];
        // the row's cells: each channel times the alpha (and the rounding), and what they leave of the terrain
        let (mut over, mut left) = ([[0u16; WIDTH]; 3], [0u16; WIDTH]);
        let mut row_of_cells = None;
        let rows = self.terrain.as_chunks::<WIDTH>().0;
        for (y, (out, terrain)) in out.as_chunks_mut::<{ WIDTH * 4 }>().0.iter_mut().zip(rows).enumerate() {
            let cy = cell_at[y];
            if row_of_cells.replace(cy) != Some(cy) {
                let cells = cell_at.map(|cx| self.cells[cx * SIDE as usize + cy]);
                over = [8, 4, 0].map(|shift| cells.map(|c| ((c >> shift) & 0xf) * 17 * ((c >> 12) * 17) + 127));
                left = cells.map(|c| 255 - (c >> 12) * 17);
            }
            let red = blend_channel::<11, 0x1f>(&over[0], &left, terrain);
            let green = blend_channel::<5, 0x3f>(&over[1], &left, terrain);
            let blue = blend_channel::<0, 0x1f>(&over[2], &left, terrain);
            for (((out, red), green), blue) in out.as_chunks_mut().0.iter_mut().zip(red).zip(green).zip(blue) {
                *out = (0xff00_0000 | blue << 16 | green << 8 | red).to_le_bytes();
            }
        }
        out
    }
}

/// One channel of a row of [`Pixels::composite_rgba`]: the cells (`over`) and what they leave (`left`) of the terrain's
/// channel, whose bits are `TOP` above `SHIFT`.
fn blend_channel<const SHIFT: u16, const TOP: u16>(
    over: &[u16; 128],
    left: &[u16; 128],
    terrain: &[u16; 128],
) -> [u32; 128] {
    std::array::from_fn(|x| {
        let below = ((terrain[x] >> SHIFT) & TOP) * 255 / TOP;
        u32::from((over[x] + below * left[x]) / 255)
    })
}

/// `GETransformation::Apply(GE2DPoint)`.
fn apply2(t: &GeTransformation, x: f32, y: f32) -> Ge2DPoint {
    let m = &t.m;
    Ge2DPoint { x: y * m[0][1] + x * m[0][0] + m[0][3], y: x * m[1][0] + y * m[1][1] + m[1][3] }
}

/// `UMCeil`: the rounded value, one up when below.
fn ceil(v: f32) -> i32 {
    let r = lrintf(v) as i32;
    if (r as f32) < v {
        r + 1
    } else {
        r
    }
}

/// `UMFloor`: the rounded value, one down when above.
fn floor(v: f32) -> i32 {
    let r = lrintf(v) as i32;
    if (r as f32) > v {
        r - 1
    } else {
        r
    }
}

#[allow(clippy::unnecessary_cast)]
fn u(v: i32) -> u32 {
    v as u32
}

fn index(x: i32, y: i32) -> usize {
    (x * SIDE + y) as usize
}

impl EeAppMiniMap {
    /// The cell of a map point (`mMapToCell` applied, each coordinate rounded).
    fn cell(&self, x: f32, y: f32) -> (i32, i32) {
        let p = self.map_to_cell.apply_point(Ge3DPoint { x, y, z: 0.0 });
        (lrintf(p.x) as i32, lrintf(p.y) as i32)
    }

    /// The cell of an item's tile (its footprint's centre).
    fn item_cell(&self, tile_size: i32, [x, y]: [i32; 2]) -> (i32, i32) {
        let half = tile_size as f32 * 0.5;
        self.cell(half + x as f32, half + y as f32)
    }

    /// The pixel of a cell will be picked again.
    fn mark(&mut self, x: i32, y: i32) {
        // A flattened index alone cannot reject a coordinate that wraps
        // into an adjacent column or beyond the last row.
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
            return;
        }
        let i = index(x, y);
        if !std::mem::replace(&mut self.is_marked[i], true) {
            self.marked.push(i as u16);
        }
    }

    /// `RedrawCell`: the first shown unit's colour, else the first building's, else black, dark or grey by the count.
    fn cell_pixel(&self, h: &mut impl CellVisibility, i: usize) -> u16 {
        if let Some(d) = self.units[i].iter().find(|d| h.unit_shown(d.x, d.y)) {
            return d.color;
        }
        match self.dots[i].first() {
            Some(d) => d.color,
            None => match self.counts[i] {
                0 => 0xf000,
                1 => 0x7000,
                _ => 0x777,
            },
        }
    }

    /// Pick the pixels of the marked cells. Whether any of them is another one than before.
    pub fn settle(&mut self, h: &mut impl CellVisibility) -> bool {
        let mut changed = false;
        let mut marked = std::mem::take(&mut self.marked);
        for i in marked.drain(..).map(usize::from) {
            self.is_marked[i] = false;
            let pixel = self.cell_pixel(h, i);
            if self.pixels.cells[i] != pixel {
                Arc::make_mut(&mut self.pixels.cells)[i] = pixel;
                changed = true;
            }
        }
        self.marked = marked;
        changed
    }

    /// `CountCellOn` (`on`) / `CountCellOff`: one sight source more or less in the cell of a tile (an unexplored
    /// cell starts at 2), the cell marked.
    pub fn count_cell(&mut self, x: i32, y: i32, on: bool) {
        let (cx, cy) = self.cell(x as f32 + 0.5, y as f32 + 0.5);
        let count = &mut self.counts[index(cx, cy)];
        *count = if !on {
            count.wrapping_sub(1)
        } else if *count != 0 {
            count.wrapping_add(1)
        } else {
            2
        };
        self.mark(cx, cy);
    }

    /// The wall's three further segments of an item at (x, y).
    fn wall_segments(item: &EeAppMiniMapItem, x: i32, y: i32) -> [(i32, i32); 3] {
        let s = item.tile_size;
        match item.facing {
            0 => [(x, y + s), (x, y + s * 2), (x, y + s * 3)],
            1 => [(x, y - s), (x, y - s * 2), (x, y - s * 3)],
            2 => [(x + s, y), (x + s * 2, y), (x + s * 3, y)],
            _ => [(x - s, y), (x - s * 2, y), (x - s * 3, y)],
        }
    }

    /// `AddDoppelganger` (`add`) / `RemoveDoppelganger`: a building image's dot into (or out of) its cell, a wall's
    /// next three segments too.
    pub fn building(&mut self, item: &EeAppMiniMapItem, x: i32, y: i32, add: bool) {
        if item.shown {
            let (cx, cy) = self.item_cell(item.tile_size, [x, y]);
            let dot = EeAppMiniMapDot { player: item.player, color: item.color, flag: item.flag };
            let list = &mut self.dots[index(cx, cy)];
            if add {
                if list.first().is_some_and(|d| d.flag != 0) {
                    list.insert(1, dot);
                } else {
                    list.insert(0, dot);
                }
            } else if let Some(at) = list.iter().position(|d| d.player == dot.player && d.color == dot.color) {
                list.remove(at);
            }
            self.mark(cx, cy);
        }
        if !item.wall {
            return;
        }
        let one = EeAppMiniMapItem { wall: false, ..*item };
        for (sx, sy) in Self::wall_segments(item, x, y) {
            self.building(&one, sx, sy, add);
        }
    }

    /// `MoveUnit(unit, old x, old y, x, y)`: the unit's dot between cells (or its tile within one); -10000 is off
    /// the map.
    pub fn move_unit(&mut self, item: &EeAppMiniMapItem, [old_x, old_y]: [i32; 2], [x, y]: [i32; 2]) {
        if !item.shown || (old_x == x && old_y == y) {
            return;
        }
        let mut dot = EeAppMiniMapUnitDot { player: item.player, color: item.color, flag: item.flag, x: 0, y: 0 };
        let (mut ocx, mut ocy) = (OFF_MAP, OFF_MAP);
        let (mut cx, mut cy) = (OFF_MAP, OFF_MAP);
        if old_x != OFF_MAP {
            (ocx, ocy) = self.item_cell(item.tile_size, [old_x, old_y]);
        }
        if x != OFF_MAP {
            (cx, cy) = self.item_cell(item.tile_size, [x, y]);
        }
        let same = |a: &EeAppMiniMapUnitDot, b: &EeAppMiniMapUnitDot| {
            a.player == b.player && a.color == b.color && a.x == b.x && a.y == b.y
        };
        if cx == ocx && cy == ocy {
            dot.x = old_x;
            dot.y = old_y;
            if let Some(d) = self.units[index(ocx, ocy)].iter_mut().find(|d| same(d, &dot)) {
                d.x = x;
                d.y = y;
            }
            return;
        }
        if old_x != OFF_MAP {
            dot.x = old_x;
            dot.y = old_y;
            let list = &mut self.units[index(ocx, ocy)];
            if let Some(at) = list.iter().position(|d| same(d, &dot)) {
                list.remove(at);
            }
            self.mark(ocx, ocy);
        }
        if x != OFF_MAP {
            dot.x = x;
            dot.y = y;
            let list = &mut self.units[index(cx, cy)];
            if list.first().is_some_and(|d| d.flag != 0) {
                list.insert(1, dot);
            } else {
                list.insert(0, dot);
            }
            self.mark(cx, cy);
        }
    }

    /// `Recolor`: every other player's dots take its current colours (buildings `colors`, units `unit_colors`).
    pub fn recolor(&mut self, unit_colors: &[u16; 17], colors: &[u16; 17]) {
        for list in &mut self.dots {
            for d in list.iter_mut().filter(|d| d.player != 0) {
                d.color = colors[d.player as usize];
            }
        }
        for list in &mut self.units {
            for d in list.iter_mut().filter(|d| d.player != 0) {
                d.color = unit_colors[d.player as usize];
            }
        }
    }

    /// `TellTileVisibility`: a tile's sight into its cell, explored-only tiles once, seen ones once per viewer.
    fn tell_visibility(&mut self, h: &mut impl MiniMapHost, x: i32, y: i32) {
        let Some(s) = h.tile_sight(x, y) else { return };
        if !s.seen {
            if s.visible {
                self.count_cell(x, y, true);
                self.count_cell(x, y, false);
            }
        } else {
            if s.all {
                self.count_cell(x, y, true);
            }
            let mut i = s.visibility as i32 - 1;
            while i > 0 {
                self.count_cell(x, y, true);
                i -= 1;
            }
        }
    }

    /// `Redraw` clears the unit layer, lists and counts, then visits each tile's sight,
    /// then each tile's buildings and units, diagonal by diagonal. Every cell is marked.
    pub fn redraw(&mut self, h: &mut impl MiniMapHost, sim_world: &ee_sim::World) {
        for i in 0..CELLS {
            self.dots[i].clear();
            self.units[i].clear();
            self.counts[i] = 0;
            self.mark(i as i32 / SIDE, i as i32 % SIDE);
        }
        self.pixels.min_side = self.width.min(self.height);
        let order = diagonal_order(self.width, self.height);
        for &(x, y) in &order {
            self.tell_visibility(h, x, y);
        }
        let mut items = Vec::new();
        for &(x, y) in &order {
            items.clear();
            h.tile_items(x, y, &mut items, sim_world);
            for item in &items {
                if item.unit {
                    self.move_unit(item, [OFF_MAP; 2], [item.x, item.y]);
                } else {
                    self.building(item, x, y, true);
                }
            }
        }
    }

    /// `GetPixelColor(x, y)`: the lit average of the map vertices under a terrain pixel plus the ambient, or the
    /// nearest vertex's when none falls inside; clamped (black when the nearest is off the map or unlit).
    pub fn pixel_color(&self, h: &mut impl MiniMapHost, light: GeVector, x: i32, y: i32) -> [f32; 3] {
        let (fx, fy) = (x as f32, y as f32);
        let mut out = [0.0f32; 3];
        let mut count = 0.0f32;
        let (left, top, right, bottom) = (fx - 0.5, fy - 0.5, fx + 0.5, fy + 0.5);
        let start_x = ceil(apply2(&self.pixel_to_map, fx - 0.5, fy - 0.5).x);
        let mut ty = ceil(apply2(&self.pixel_to_map, fx - 0.5, fy + 0.5).y);
        let end_x = self.pixel_width + start_x;
        let end_y = self.pixel_height + ty;
        while ty < end_y {
            for tx in start_x..end_x {
                if !h.valid_point(u(tx), u(ty)) {
                    continue;
                }
                let p = apply2(&self.map_to_pixel, tx as f32, ty as f32);
                if !(p.x >= left && p.x <= right && p.y >= top && p.y <= bottom) {
                    continue;
                }
                let (vc, t, n) = vertex(h, tx, ty);
                let lit = light.x * n.x + light.y * n.y + light.z * n.z;
                if lit > 0.0 {
                    out[0] += t[0] * vc[0] * lit;
                    out[1] += vc[1] * t[1] * lit;
                    out[2] += vc[2] * t[2] * lit;
                }
                count += 1.0;
            }
            ty += 1;
        }
        if count != 0.0 {
            let scale = 1.0 / count;
            out[0] = out[0] * scale + AMBIENT[0];
            out[1] = AMBIENT[1] + out[1] * scale;
            out[2] = AMBIENT[2] + out[2] * scale;
        } else {
            let p = apply2(&self.pixel_to_map, fx, fy);
            let tx = lrintf(p.x) as i32;
            let ty = lrintf(p.y) as i32;
            if !h.valid_point(u(tx), u(ty)) {
                return out;
            }
            let (vc, t, n) = vertex(h, tx, ty);
            let lit = light.x * n.x + light.y * n.y + light.z * n.z;
            if lit <= 0.0 {
                return out;
            }
            out[0] = t[0] * vc[0] * lit + AMBIENT[0];
            out[1] = AMBIENT[1] + vc[1] * t[1] * lit;
            out[2] = AMBIENT[2] + vc[2] * t[2] * lit;
        }
        // GEColor::Normalize (f32::clamp tests below then above, as it: a NaN or -0 kept)
        out.map(|c| c.clamp(0.0, 1.0))
    }

    /// Update one rectangle and expose exactly this revision to the capture writer.
    /// Empty rectangles still produce a record. Reject invalid bounds before any write.
    pub fn redraw_pixels(
        &mut self,
        h: &mut impl MiniMapHost,
        light: GeVector,
        [left, right, bottom, top]: [i32; 4],
        capture: impl FnOnce(&[u16], usize),
    ) {
        if ![left, right, bottom, top].into_iter().all(|edge| (0..=128).contains(&edge)) {
            return;
        }
        let mut row = Vec::new();
        for y in bottom..top {
            row.clear();
            row.extend((left..right).map(|x| {
                let c = self.pixel_color(h, light, x, y);
                ee_data::pixel::pack_float(R5G6B5, c[0], c[1], c[2], 1.0) as u16
            }));
            let start = 128 * y as usize + left as usize;
            Arc::make_mut(&mut self.pixels.terrain)[start..start + row.len()].copy_from_slice(&row);
        }
        capture(self.pixels.terrain.as_slice(), 128);
    }

    /// `RedrawRect`'s pixel rectangle of a map rectangle: (left, right, bottom, top) clamped to the texture.
    pub fn pixel_rect(&self, [left, right, bottom, top]: [i32; 4]) -> [i32; 4] {
        let clamp = |v: f32, low_first: bool| {
            if low_first {
                if v < 0.0 {
                    0
                } else if v > PIXELS {
                    0x80
                } else {
                    floor(v)
                }
            } else if v > PIXELS {
                0x80
            } else if v < 0.0 {
                0
            } else {
                floor(v)
            }
        };
        let min_x = clamp(apply2(&self.map_to_pixel, left as f32, top as f32).x, true);
        let min_y = clamp(apply2(&self.map_to_pixel, left as f32, bottom as f32).y, true);
        let max_x = clamp(apply2(&self.map_to_pixel, right as f32, bottom as f32).x, false);
        let max_y = clamp(apply2(&self.map_to_pixel, right as f32, top as f32).y, false);
        [min_x, max_x, min_y, max_y]
    }
}

/// A vertex's colour, its terrain's colour and its normal.
fn vertex(h: &mut impl MiniMapHost, x: i32, y: i32) -> ([f32; 3], [f32; 3], GeVector) {
    let vc = h.vertex_color(u(x), u(y));
    let id = terrain_at(h, u(x), u(y));
    let t = h.terrain_color(id);
    let n = h.normal(u(x), u(y));
    (vc, t, n)
}

/// The tile's terrain at a vertex: the tile above and right of it, else the one to its left, below, below left.
fn terrain_at(h: &mut impl MiniMapHost, x: u32, y: u32) -> u32 {
    if h.valid_tile(x, y) {
        return h.texture_set(x, y);
    }
    if h.valid_tile(x.wrapping_sub(1), y) {
        return h.texture_set(x.wrapping_sub(1), y);
    }
    if h.valid_tile(x, y.wrapping_sub(1)) {
        return h.texture_set(x, y.wrapping_sub(1));
    }
    h.texture_set(x.wrapping_sub(1), y.wrapping_sub(1))
}

/// `Redraw`'s tile order on a map of the two side lengths: the diagonals' pairs, then the two edges.
pub fn diagonal_order(width: i32, height: i32) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for i in 0..width {
        let (mut x, mut y) = (i, height + i);
        for _ in 0..height.max(0) {
            out.push((x, y));
            x += 1;
            out.push((x, y));
            y -= 1;
        }
    }
    let (mut x, mut y) = (0, height - 1);
    while x < height {
        out.push((x, y));
        x += 1;
        y -= 1;
    }
    for i in 0..width {
        out.push((height + i, i));
    }
    out
}

#[cfg(test)]
#[path = "minimap_tests.rs"]
mod tests;
