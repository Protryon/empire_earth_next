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
use ee_sim::app::minimap::{pack_a4r4g4b4, CellVisibility, Dot, Snapshot};
use ee_sim::terrain::TerrainField;

use super::P;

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

fn item(handle: P, dot: Dot) -> EeAppMiniMapItem {
    super::records::read_unit(super::records::UnitKey::Handle(handle), |world, unit| Snapshot::read(world, unit, dot))
        .expect("live mini map item")
        .finish()
}

fn tile_sight(visibility: u32, all: bool) -> TileSight {
    let seen = all || visibility > 1;
    TileSight { seen, visible: !seen && visibility > 0, all, visibility }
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

impl CellVisibility for MiniMapIoHost {
    fn unit_shown(&mut self, x: i32, y: i32) -> bool {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
        tile == 0 || super::map::tile_seen_by(tile, player) || crate::sim_world::shared().camera.free()
    }
}
impl MiniMapHost for MiniMapIoHost {
    fn tile_sight(&mut self, x: i32, y: i32) -> Option<TileSight> {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
        if tile == 0 {
            return None;
        }
        let (visibility, sees_all) = super::map::player_tile_sight(tile, player);
        Some(tile_sight(visibility, sees_all || crate::sim_world::shared().camera.free()))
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
                out.push(item(unit, Dot::Building(None)));
            }
        }
        for unit in super::map::tile_units(tile) {
            let (hit_points, tx, ty) =
                crate::gamecpp::records::with_unit(unit, |u| (u.unit.mHitPoints, u.rts.mTileX, u.rts.mTileY));
            if hit_points != 0 && tx == x && ty == y && ee_units_uu_cloaked_enemy(unit as u64, player as u64) == 0 {
                out.push(item(unit, Dot::Unit));
            }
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
    if let Some(rect) = with_map(|map| map.layers.pixel_rect([left, right, bottom, top])) {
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
    fn visibility_thresholds_and_camera_override_keep_the_original_word() {
        for (word, all, seen, visible) in [
            (0, false, false, false),
            (1, false, false, true),
            (2, false, true, false),
            (0, true, true, false),
            (1, true, true, false),
            (7, true, true, false),
        ] {
            assert_eq!(tile_sight(word, all), TileSight { seen, visible, all, visibility: word });
        }
    }
}
