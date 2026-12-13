//! The game's mini map object's own bodies in Rust (game core lane, round 9; was EEMiniMap.cpp): the dots of a
//! building image and of a unit, the Rust half's host (the local player's sight of the tiles, a tile's items, the
//! terrain colours: `EEMiniMapHostOp` whole), the constructor, the map's transformations, the unit layer, the redraws,
//! the recolour and the view trapezoid. The cells, their dots and pixels are ee_app minimap.rs (`crate::app`). Each
//! C++ call or member is a case of EEEffectHost.cpp's `EECore9OpB` chain (EEMiniMap.cpp's `EECore9OpB3`); the methods
//! forward here (`ee_gamecpp_minimap_*`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::GeVector;
use ee_render::gfx::ffi::ee_gfx_minimap_view;
use ee_sim::units::uu_ffi::ee_units_uu_cloaked_enemy;

use crate::app::minimap::{EeAppMiniMapItem, MiniMapHost, TileSight};
#[cfg(not(test))]
use crate::app::world_capture::ee_app_capture_minimap_pixels;
use crate::rts::minimap::{with_map, with_map_mut};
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
    let cx = crate::gamecpp::records::with_units(|units| {
        let u = units.get_by_handle(unit as u64).expect("live unit");
        units.handle_of_opt(u.unit.mComplexUnit) as P
    });
    let (color_index, tile_size, hides) = super::records::try_with_unit_class(unit, |class| {
        let c = &class.fields;
        (c.mMiniMapColor, c.mTileSize, hides_units(c.mCategory, c.mUnitType, c.mResourceType))
    })
    .expect("live building class");
    let mut item = EeAppMiniMapItem { shown: color_index != MM_NO_COLOR, ..Default::default() };
    if item.shown {
        let pl = crate::gamecpp::records::dop::player(d);
        let id = player_id(pl);
        let color = if id == 0 { pack_table_color(color_index, 2) } else { pack_player_shade(pl) };
        item.player = id as u16;
        item.color = color;
        item.flag = i32::from(hides);
    }
    item.tile_size = tile_size;
    item.wall = wall;
    if wall {
        item.facing = crate::gamecpp::records::with_unit(cx, |u| u.complex.mFacing as i32);
    }
    item
}

/// A unit's dot (none for a class without a mini map colour or another player's foundation): gaia's in its class
/// colour, others' in the owner's.
fn unit_item(u: P) -> EeAppMiniMapItem {
    let (resource, cx, tile_x, tile_y) = crate::gamecpp::records::with_units(|units| {
        let unit = units.get_by_handle(u as u64).expect("live unit");
        (
            unit.unit.mResourceType as i32,
            units.handle_of_opt(unit.unit.mComplexUnit) as P,
            unit.rts.mTileX,
            unit.rts.mTileY,
        )
    });
    let (color_index, tile_size, hides) = super::records::try_with_unit_class(u, |class| {
        let c = &class.fields;
        (c.mMiniMapColor, c.mTileSize, hides_units(c.mCategory, c.mUnitType, resource))
    })
    .expect("live unit class");
    let pl = crate::gamecpp::gameops_direct::un_player(u, &[], &[]) as usize;
    let mut item = EeAppMiniMapItem {
        shown: color_index != MM_NO_COLOR
            && !(cx != 0
                && super::records::with_unit(cx, |u| u.complex.mIsFoundation)
                && pl != crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize),
        ..Default::default()
    };
    if item.shown {
        let id = player_id(pl);
        let color = if id == 0 { pack_table_color(color_index, 1) } else { pack_player_color(pl) };
        item.player = id as u16;
        item.color = color;
        item.flag = i32::from(hides);
    }
    item.tile_size = tile_size;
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

    fn terrain(&self) -> &TerrainField {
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
                let airport =
                    super::records::try_with_unit_class(unit, |class| class.fields.mUnitType == MM_TYPE_AIRPORT)
                        .unwrap_or(false);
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

pub fn ee_gamecpp_minimap_doppelganger(d: ee_sim::ids::DoppelgangerId, x: i32, y: i32, wall: bool, add: bool) {
    let item = building_item(d, wall);
    with_map_mut(|map| map.layers.building(&mut MiniMapIoHost::new(), &item, x, y, add));
}

/// Move a unit dot between cells (-10000 marks an off-map coordinate).
pub fn ee_gamecpp_minimap_move_unit(unit: u64, ox: i32, oy: i32, x: i32, y: i32) {
    let item = unit_item(unit as P);
    with_map_mut(|map| map.layers.move_unit(&mut MiniMapIoHost::new(), &item, ox, oy, x, y));
}

pub fn count_cell(x: i32, y: i32, on: bool) {
    with_map_mut(|map| map.layers.count_cell(&mut MiniMapIoHost::new(), x, y, on));
}

/// Publish all coordinate transforms together before the screen recomputes its bounds.
pub fn ee_gamecpp_minimap_set_map(map: P) {
    let r = *super::map::rts(map);
    let t = ee_render::gfx::minimap::transforms(r.mL195610 as i32, r.mL195614 as i32, r.mSize as i32);
    with_map_mut(|map| {
        map.has_map = true;
        let layers = &mut map.layers;
        layers.map_to_pixel = t.map_to_pixel;
        layers.pixel_to_map = t.pixel_to_map;
        layers.map_to_cell = t.map_to_cell;
        layers.pixel_width = t.pixel_width as i32;
        layers.pixel_height = t.pixel_height as i32;
    });
    #[cfg(not(test))]
    crate::screens::mini_map_calls::ffi::ee_screens_mm_update();
}

pub fn ee_gamecpp_minimap_redraw() {
    let map = super::map::world_map();
    if map == 0 {
        return;
    }
    let r = *super::map::rts(map);
    with_map_mut(|map| {
        map.layers.width = r.mL195614;
        map.layers.height = r.mL195610;
        map.layers.redraw(&mut MiniMapIoHost::new());
    });
}

/// Recolor: every player's dots in their current colours (units in the player colour, buildings in the shade).
pub fn ee_gamecpp_minimap_recolor() {
    let mut units = [0u16; 17];
    let mut colors = [0u16; 17];
    let players = super::map::num_players() as u32;
    for i in 0..players as usize {
        units[i] = pack_player_color(crate::gamecpp::records::g_player(i));
        colors[i] = pack_player_shade(crate::gamecpp::records::g_player(i));
    }
    with_map_mut(|map| map.layers.recolor(&units, &colors));
}

/// Refresh the camera trapezoid from one viewport and transform.
pub fn ee_gamecpp_minimap_refresh() {
    let orthographic = super::global_objects::with_pref(|p| p.mB5D6);
    with_map_mut(|map| {
        let view = ee_gfx_minimap_view(super::rast::game_viewport_ref(), orthographic, &map.layers.map_to_pixel);
        [map.mCorner0, map.mCorner1, map.mCorner2, map.mCorner3] = view.corners;
    });
}

pub fn refresh_view() {
    if with_map(|map| map.has_map).unwrap_or(false) {
        ee_gamecpp_minimap_refresh();
    }
}

pub fn ee_gamecpp_minimap_redraw_all() {
    redraw_pixels([0, 128, 0, 128]);
}

pub fn ee_gamecpp_minimap_redraw_rect(left: i32, right: i32, bottom: i32, top: i32) {
    if let Some(rect) = with_map(|map| map.layers.pixel_rect(left, right, bottom, top)) {
        redraw_pixels(rect);
    }
}

fn redraw_pixels(rect: [i32; 4]) {
    #[cfg(not(test))]
    with_map(|map| {
        map.layers.redraw_pixels(&mut MiniMapIoHost::new(), *LIGHT, rect, |bits, pitch| {
            let [left, right, bottom, top] = rect;
            ee_app_capture_minimap_pixels(left, right, bottom, top, bits, pitch);
        });
    });
    #[cfg(test)]
    let _ = rect;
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
