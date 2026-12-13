//! The game's mini map object's own bodies in Rust (game core lane, round 9; was EEMiniMap.cpp): the dots of a
//! building image and of a unit, the Rust half's host (the local player's sight of the tiles, a tile's items, the
//! terrain colours: `EEMiniMapHostOp` whole), the constructor, the map's transformations, the unit layer, the redraws,
//! the recolour and the view trapezoid. The cells, their dots and pixels are ee_app minimap.rs (`crate::app`). Each
//! C++ call or member is a case of EEEffectHost.cpp's `EECore9OpB` chain (EEMiniMap.cpp's `EECore9OpB3`); the methods
//! forward here (`ee_gamecpp_minimap_*`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::GeVector;
use ee_render::ge::viewport::GeViewport;
use ee_render::gfx::ffi::ee_gfx_minimap_view;
use ee_sim::units::uu_ffi::ee_units_uu_cloaked_enemy;
use ee_sim::world::unit_class_fields::EeUnitsUnitClassFields;
use std::ffi::c_void;

use crate::app::minimap::{EeAppMiniMapItem, MiniMapHost, TileSight};
#[cfg(not(test))]
use crate::app::world_capture::ee_app_capture_minimap_pixels;
use crate::rts::minimap::EeRtsMiniMapFields;
use ee_render::ge::texture_ffi::ee_ge_pack_color_float;
use ee_sim::terrain::TerrainField;

use super::P;

// the constants (static_assert'd in EEMiniMap.cpp)
/// A class without a mini map colour.
const MM_NO_COLOR: i32 = 0x44;
/// `kUnitCategoryResource`, `kUnitTypeResForageBush`, `kUnitTypeAirport`.
const MM_CATEGORY_RESOURCE: u32 = 1;
const MM_TYPE_FORAGE_BUSH: u32 = 0x37;
const MM_TYPE_AIRPORT: u32 = 0x42;
/// `kResourceStone`, `kResourceGold`, `kResourceIron`.
const MM_RESOURCE_STONE: i32 = 4;
const MM_RESOURCE_GOLD: i32 = 5;
const MM_RESOURCE_IRON: i32 = 6;

/// The live minimap allocated by the world.
fn mini<'a>(mm: P) -> &'a mut EeRtsMiniMapFields {
    // SAFETY: a live mini map
    super::records::at_head_mut(mm, 0)
}

fn class_fields<'a>(uc: P) -> &'a EeUnitsUnitClassFields {
    // SAFETY: a live unit class's record
    crate::gamecpp::records::uc(uc)
}

fn player_id(pl: P) -> u32 {
    // SAFETY: a live player's record
    crate::gamecpp::records::pl_rts_mut(pl).mPlayerID
}

fn pack_a4r4g4b4(c: ee_base::records::GeColor) -> u16 {
    ee_ge_pack_color_float(2, c.red, c.green, c.blue, 1.0) as u16
}

fn pack_table_color(idx: i32, table_col: u32) -> u16 {
    let mut c = [0.0f32; 3];
    ee_data::tables::ee_data_player_color(idx as u32 as usize, table_col, &mut c);
    ee_ge_pack_color_float(2, c[0], c[1], c[2], 1.0) as u16
}

fn pack_player_color_kind(pl: P, shade: bool) -> u16 {
    let o = super::pobj(pl);
    let c = if shade { o.mShadeColor } else { o.mColor };
    pack_a4r4g4b4(c)
}

fn pack_player_shade(pl: P) -> u16 {
    pack_player_color_kind(pl, true)
}

fn pack_player_color(pl: P) -> u16 {
    pack_player_color_kind(pl, false)
}

/// A resource whose dot hides the units' dots after it: a forage bush, iron, gold or stone.
fn hides_units(category: u32, unit_type: u32, resource: i32) -> bool {
    category == MM_CATEGORY_RESOURCE
        && (unit_type == MM_TYPE_FORAGE_BUSH
            || resource == MM_RESOURCE_IRON
            || resource == MM_RESOURCE_GOLD
            || resource == MM_RESOURCE_STONE)
}

/// A building image's dot: gaia's in its class colour, others' in the owner's shade; a resource heading the cell keeps
/// the units' dots after it (a wall's facing for its next three segments).
fn building_item(d: ee_sim::ids::DoppelgangerId, wall: bool) -> EeAppMiniMapItem {
    let unit = crate::gamecpp::records::dop::unit(d);
    let (cid, cx) = crate::gamecpp::records::with_units(|units| {
        let u = units.get_by_handle(unit as u64).expect("live unit");
        (u.unit.mUnitClass, units.handle_of_opt(u.unit.mComplexUnit) as P)
    });
    let class = crate::gamecpp::records::class_handle(cid);
    let c = *class_fields(class);
    let mut item = EeAppMiniMapItem { shown: c.mMiniMapColor != MM_NO_COLOR, ..Default::default() };
    if item.shown {
        let pl = crate::gamecpp::records::dop::player(d);
        let id = player_id(pl);
        let color = if id == 0 { pack_table_color(c.mMiniMapColor, 2) } else { pack_player_shade(pl) };
        item.player = id as u16;
        item.color = color;
        item.flag = hides_units(c.mCategory, c.mUnitType, c.mResourceType) as i32;
    }
    item.tile_size = c.mTileSize;
    item.wall = wall;
    if wall {
        item.facing = crate::gamecpp::records::with_unit(cx, |u| u.complex.mFacing as i32);
    }
    item
}

/// A unit's dot (none for a class without a mini map colour or another player's foundation): gaia's in its class
/// colour, others' in the owner's.
fn unit_item(u: P) -> EeAppMiniMapItem {
    let (cid, resource, cx, tile_x, tile_y) = crate::gamecpp::records::with_units(|units| {
        let unit = units.get_by_handle(u as u64).expect("live unit");
        (
            unit.unit.mUnitClass,
            unit.unit.mResourceType as i32,
            units.handle_of_opt(unit.unit.mComplexUnit) as P,
            unit.rts.mTileX,
            unit.rts.mTileY,
        )
    });
    let cls = crate::gamecpp::records::class_handle(cid);
    let c = *class_fields(cls);
    let pl = crate::gamecpp::gameops_direct::un_player(u, &[], &[]) as usize;
    let mut item = EeAppMiniMapItem {
        shown: c.mMiniMapColor != MM_NO_COLOR
            && !(cx != 0
                && super::records::with_unit(cx, |u| u.complex.mIsFoundation)
                && pl != crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize),
        ..Default::default()
    };
    if item.shown {
        let id = player_id(pl);
        let color = if id == 0 { pack_table_color(c.mMiniMapColor, 1) } else { pack_player_color(pl) };
        item.player = id as u16;
        item.color = color;
        item.flag = hides_units(c.mCategory, c.mUnitType, resource) as i32;
    }
    item.tile_size = c.mTileSize;
    item.unit = true;
    item.x = tile_x;
    item.y = tile_y;
    item
}

/// Direct Rust [`MiniMapHost`] implementation for `EEMiniMap`.
struct MiniMapIoHost {
    /// the world's map (its terrain, and its terrain render state's colour table); 0 outside a game
    map: usize,
}

impl MiniMapIoHost {
    fn new() -> Self {
        let map = super::map::world_map();
        Self { map }
    }

    fn terrain(&self) -> &'static TerrainField {
        super::rast::terrain_of(self.map)
    }
}

impl MiniMapHost for MiniMapIoHost {
    fn unit_shown(&mut self, x: i32, y: i32) -> bool {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
        tile == 0 || super::map::tile_seen_by(tile, player) || super::globals::get!(gFreeCamera)
    }
    fn tile_sight(&mut self, x: i32, y: i32) -> Option<TileSight> {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
        if tile == 0 {
            return None;
        }
        let seen = super::map::tile_seen_by(tile, player) || super::globals::get!(gFreeCamera);
        let visible = !seen && super::map::tile_visible_to(tile, player);
        // SAFETY: the player's record
        let sees_all = crate::gamecpp::records::pl_rts_mut(player).mSeesAll;
        let all = sees_all || super::globals::get!(gFreeCamera);
        let visibility = super::map::tile_visibility(tile, player_id(player) as usize);
        Some(TileSight { seen, visible, all, visibility })
    }
    fn tile_items(&mut self, x: i32, y: i32, out: &mut Vec<EeAppMiniMapItem>) {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
        if tile == 0 {
            return;
        }
        for d in super::map::tile_doppelgangers(tile) {
            if player == crate::gamecpp::records::dop::viewer(d)
                && (!crate::gamecpp::records::dop::is_complex(d) || crate::gamecpp::records::dop::tile(d) == tile)
            {
                let unit = crate::gamecpp::records::dop::unit(d);
                let cls = crate::gamecpp::records::unit_class(unit);
                let airport = class_fields(cls).mUnitType == MM_TYPE_AIRPORT;
                out.push(building_item(d, airport));
            }
        }
        let mut node = crate::gamecpp::gameops_direct::tile_units(tile, &[], &[]) as usize;
        while node != 0 {
            let unit = super::map::node_unit(node);
            let (hit_points, tx, ty) =
                crate::gamecpp::records::with_unit(unit, |u| (u.unit.mHitPoints, u.rts.mTileX, u.rts.mTileY));
            if hit_points != 0 && tx == x && ty == y && ee_units_uu_cloaked_enemy(unit as u64, player as u64) == 0 {
                out.push(unit_item(unit));
            }
            node = super::map::node_next(node);
        }
    }
    fn terrain_color(&mut self, id: u32) -> [f32; 3] {
        let c = super::db_media::terrain_color(id as i32);
        [c.red, c.green, c.blue]
    }
    fn valid_point(&mut self, x: u32, y: u32) -> bool {
        self.terrain().is_valid_point(x, y)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.terrain().is_valid_tile(x, y)
    }
    fn texture_set(&mut self, x: u32, y: u32) -> u32 {
        self.terrain().tile(x, y).texture_set_id as u32
    }
    fn vertex_color(&mut self, x: u32, y: u32) -> [f32; 3] {
        super::rast::render_terrain_of(self.map).vertex_color(self.terrain(), x, y)
    }
    fn normal(&mut self, x: u32, y: u32) -> GeVector {
        *self.terrain().point(x, y).normal.expect("a quantized normal")
    }
}

/// Every map uses the same normalized terrain light.
#[cfg(not(test))]
static LIGHT: std::sync::LazyLock<GeVector> = std::sync::LazyLock::new(|| {
    let mut light = GeVector { x: 0.0, y: 1.5, z: 1.0 };
    light.normalize();
    light
});

/// One of the Rust half's bodies (0 CountCellOff, 1 CountCellOn, 2 RedrawCell, 3 Redraw, 4 AddDoppelganger,
/// 5 RemoveDoppelganger, 6 MoveUnit).
fn call(mm: P, what: u32, item: Option<&EeAppMiniMapItem>, x: i32, y: i32, x2: i32, y2: i32) {
    let mut h = MiniMapIoHost::new();
    let m = &mut mini(mm).layers;
    match what {
        0 | 1 => m.count_cell(&mut h, x, y, what == 1),
        2 => m.redraw_cell(&mut h, x, y),
        3 => {
            m.width = x;
            m.height = y;
            m.redraw(&mut h);
        }
        4 | 5 => m.building(&mut h, item.expect("building item"), x, y, what == 4),
        _ => m.move_unit(&mut h, item.expect("unit item"), x, y, x2, y2),
    }
}

// ---- the methods

pub fn ee_gamecpp_minimap_doppelganger(
    mm: *mut c_void,
    d: ee_sim::ids::DoppelgangerId,
    x: i32,
    y: i32,
    wall: bool,
    add: bool,
) {
    let item = building_item(d, wall);
    call(mm as P, if add { 4 } else { 5 }, Some(&item), x, y, 0, 0);
}

/// MoveUnit: a unit's dot between cells (-10000: off the map).
pub fn ee_gamecpp_minimap_move_unit(mm: *mut c_void, unit: *mut c_void, ox: i32, oy: i32, x: i32, y: i32) {
    let item = unit_item(unit as P);
    call(mm as P, 6, Some(&item), ox, oy, x, y);
}

/// CountCellOff (0) and CountCellOn (1).
pub fn ee_gamecpp_minimap_count_cell(mm: *mut c_void, x: i32, y: i32, on: bool) {
    call(mm as P, on as u32, None, x, y, 0, 0);
}

/// SetMap: the map/pixel and map/cell transformations (rotated 45 degrees, centred), the map size of one pixel, the
/// mini map redrawn (ee_gfx minimap.rs).
pub fn ee_gamecpp_minimap_set_map(mm: *mut c_void, map: *mut c_void) {
    let m = mm as P;
    let mm_ = mini(m);
    mm_.mL12174 = map.cast();
    let r = *super::map::rts(map as P);
    let t = ee_render::gfx::minimap::transforms(r.mL195610 as i32, r.mL195614 as i32, r.mSize as i32);
    let layers = &mut mm_.layers;
    layers.map_to_pixel = t.map_to_pixel;
    layers.pixel_to_map = t.pixel_to_map;
    layers.map_to_cell = t.map_to_cell;
    layers.pixel_width = t.pixel_width as i32;
    layers.pixel_height = t.pixel_height as i32;
    #[cfg(not(test))]
    crate::screens::mini_map_calls::ffi::ee_screens_mm_update(m);
}

/// Redraw: the unit layer and every dot cleared, every tile's sight and contents read again (ee_app minimap.rs).
pub fn ee_gamecpp_minimap_redraw(mm: *mut c_void) {
    let m = mm as P;
    let map = super::map::world_map();
    if map == 0 {
        return;
    }
    let r = *super::map::rts(map);
    call(m, 3, None, r.mL195614, r.mL195610, 0, 0);
}

/// Recolor: every player's dots in their current colours (units in the player colour, buildings in the shade).
pub fn ee_gamecpp_minimap_recolor(mm: *mut c_void) {
    let mut units = [0u16; 17];
    let mut colors = [0u16; 17];
    let players = super::map::num_players() as u32;
    for i in 0..players as usize {
        units[i] = pack_player_color(crate::gamecpp::records::g_player(i));
        colors[i] = pack_player_shade(crate::gamecpp::records::g_player(i));
    }
    mini(mm as P).layers.recolor(&units, &colors);
}

/// Refresh: the camera's view trapezoid on the mini map (ee_gfx minimap.rs).
pub fn ee_gamecpp_minimap_refresh(mm: *mut c_void) {
    let m = mm as P;
    let viewport = super::rast::game_viewport() as *const GeViewport;
    let orthographic = super::global_objects::with_pref(|p| p.mB5D6);
    let mm_ = mini(m);
    // SAFETY: the viewport and the mini map's map/pixel transformation
    let view =
        ee_gfx_minimap_view(super::records::at_head_mut(viewport as usize, 0), orthographic, &mm_.layers.map_to_pixel);
    [mm_.mCorner0, mm_.mCorner1, mm_.mCorner2, mm_.mCorner3] = view.corners;
}

/// `RefreshView`: Refresh when a map is attached (were EEMiniMap.cpp's body and the camera host's case).
pub fn refresh_view(mm: *mut c_void) {
    if !mini(mm as P).mL12174.is_null() {
        ee_gamecpp_minimap_refresh(mm);
    }
}

/// `gMiniMap->mViewingPlayer = player`.
pub(crate) fn set_viewer(player: P) {
    mini(world() as P).mViewingPlayer = player as *mut _;
}

/// `gMiniMap`.
fn world() -> *mut c_void {
    super::globals::get!(gMiniMap) as *mut c_void
}

// ---- the screens' mini map calls (were EEScreens.cpp's and EEUserInterface.cpp's shims)

/// `gMiniMap`.
pub fn ee_screenscpp_mini_map() -> usize {
    world() as usize
}

/// `gMiniMap->Refresh()`.
pub fn ee_screenscpp_mini_map_refresh() {
    ee_gamecpp_minimap_refresh(world());
}

/// `gMiniMap->RedrawAll()`.
pub fn ee_screenscpp_mini_map_redraw_all() {
    ee_gamecpp_minimap_redraw_all(world());
}

/// `gMiniMap->Redraw()`.
pub fn ee_screenscpp_mini_map_redraw() {
    ee_gamecpp_minimap_redraw(world());
}

/// `gMiniMap->CountCellOn` / `CountCellOff` (the map host's COUNT_CELL).
pub fn count_cell(x: i32, y: i32, on: bool) {
    ee_gamecpp_minimap_count_cell(world(), x, y, on);
}

/// RedrawAll: every terrain pixel recomputed, the terrain texture flagged changed.
pub fn ee_gamecpp_minimap_redraw_all(mm: *mut c_void) {
    let m = mm as P;
    let _terrain = mini(m).mTerrainCriticalSection.lock();
    ee_gamecpp_minimap_redraw_pixels(mm, 0, 0x80, 0, 0x80);
}

/// RedrawRect: the terrain pixels covering a map rectangle recomputed, the texture flagged changed.
pub fn ee_gamecpp_minimap_redraw_rect(mm: *mut c_void, left: i32, right: i32, bottom: i32, top: i32) {
    let m = mm as P;
    let _terrain = mini(m).mTerrainCriticalSection.lock();
    let r = mini(m).layers.pixel_rect(left, right, bottom, top);
    ee_gamecpp_minimap_redraw_pixels(mm, r[0], r[1], r[2], r[3]);
}

/// RedrawPixels: each pixel's terrain colour in a texture rectangle (ee_app minimap.rs), MMPX's record.
pub fn ee_gamecpp_minimap_redraw_pixels(mm: *mut c_void, left: i32, right: i32, bottom: i32, top: i32) {
    #[cfg(not(test))]
    {
        let m = mm as P;
        mini(m).layers.redraw_pixels(&mut MiniMapIoHost::new(), *LIGHT, [left, right, bottom, top], |bits, pitch| {
            ee_app_capture_minimap_pixels(left, right, bottom, top, bits, pitch);
        });
    }
    #[cfg(test)]
    let _ = (mm, left, right, bottom, top);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resources_that_hide_the_units() {
        assert!(hides_units(1, 0x37, 0));
        assert!(hides_units(1, 0, 6));
        assert!(hides_units(1, 0, 4));
        assert!(!hides_units(1, 0, 2));
        assert!(!hides_units(2, 0x37, 6));
    }
}
