//! The game's mini map object's own bodies in Rust (game core lane, round 9; was EEMiniMap.cpp): the dots of a
//! building image and of a unit, the Rust half's host (the local player's sight of the tiles, a tile's items, the
//! terrain colours: `EEMiniMapHostOp` whole), the constructor, the map's transformations, the unit layer, the redraws,
//! the recolour and the view trapezoid. The cells, their dots and pixels are ee_app minimap.rs (`crate::app`). Each
//! C++ call or member is a case of EEEffectHost.cpp's `EECore9OpB` chain (EEMiniMap.cpp's `EECore9OpB3`); the methods
//! forward here (`ee_gamecpp_minimap_*`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::GeVector;

use crate::app::minimap::{EeAppMiniMapItem, MiniMapHost, TileSight};
#[cfg(not(test))]
use crate::app::world_capture::ee_app_capture_minimap_pixels;

use ee_sim::app::minimap::{pack_a4r4g4b4, CellVisibility, Dot};
use ee_sim::app::minimap_state::MiniMap;
use ee_sim::units::obj_fields::DoppelgangerView;
use ee_sim::world::camera_targets::CameraTargets;

use super::P;

use super::records::PublishedWorld;

fn item(world: &ee_sim::World, handle: P, dot: Dot, player: P, cell: [i32; 2]) -> Option<EeAppMiniMapItem> {
    let unit = world.units().get_by_handle(handle as u64).expect("live mini map item");
    if matches!(dot, Dot::Unit)
        && (unit.unit.mHitPoints == 0
            || [unit.rts.mTileX, unit.rts.mTileY] != cell
            || ee_sim::units::uu_reads::cloaked_enemy_in(world, unit, player as u64))
    {
        return None;
    }
    Some(EeAppMiniMapItem::read(world, unit, dot).expect("live mini map item"))
}

fn tile_sight(visibility: u32, sees_all: bool, camera: &CameraTargets) -> TileSight {
    let all = sees_all || camera.free();
    let seen = all || visibility > 1;
    TileSight { seen, visible: !seen && visibility > 0, all, visibility }
}

/// Direct Rust [`MiniMapHost`] implementation for `EEMiniMap`.
struct MiniMapIoHost<'a> {
    world: &'a ee_sim::World,
    camera: &'a CameraTargets,
    /// the world's map (its terrain and vertex colours); 0 outside a game
    map: P,
    player: P,
    sight: Option<super::map::Sight>,
}

impl<'a> MiniMapIoHost<'a> {
    fn new(world: &PublishedWorld, camera: &'a CameraTargets, sim_world: &'a ee_sim::World) -> Self {
        // The tile walk cannot replace the world. Reacquire both handles on
        // each pass so a player change or a map reload takes effect together.
        let player = world.current();
        let sight = (player != 0).then(|| super::map::Sight::capture(player, sim_world));
        Self { world: sim_world, map: world.map, player, camera, sight }
    }
}

impl CellVisibility for MiniMapIoHost<'_> {
    fn unit_shown(&mut self, x: i32, y: i32) -> bool {
        let tile = super::map::map_tile(self.map, i64::from(x), i64::from(y), self.world);
        tile == 0 || self.sight.is_some_and(|s| s.seen(tile, self.world)) || self.camera.free()
    }
}
impl MiniMapHost for MiniMapIoHost<'_> {
    fn tile_sight(&mut self, x: i32, y: i32) -> Option<TileSight> {
        let tile = super::map::map_tile(self.map, i64::from(x), i64::from(y), self.world);
        if tile == 0 {
            return None;
        }
        let (visibility, sees_all) = self.sight?.word(tile, self.world);
        Some(tile_sight(visibility, sees_all, self.camera))
    }
    fn tile_items(&mut self, x: i32, y: i32, out: &mut Vec<EeAppMiniMapItem>, sim_world: &ee_sim::World) {
        let player = self.player;
        let tile = super::map::map_tile(self.map, i64::from(x), i64::from(y), self.world);
        if tile == 0 {
            return;
        }
        let images = super::map::tile_doppelgangers(tile, self.world);
        let mut units = super::map::tile_units(tile, self.world).peekable();
        if images.is_empty() && units.peek().is_none() {
            return;
        }
        // Resolve palette colours with each dot, keeping remembered buildings first.
        {
            let world: &ee_sim::World = sim_world;
            let buildings = images.into_iter().filter_map(|id| {
                let unit = DoppelgangerView::new(world, id)?.minimap_unit(tile as u64, player)?;
                item(world, unit, Dot::Building(None), player, [x, y])
            });
            let live = units.filter_map(|unit| item(world, unit, Dot::Unit, player, [x, y]));
            out.extend(buildings.chain(live));
        };
    }
    fn terrain_color(&mut self, id: u32) -> [f32; 3] {
        let c = super::db_media::terrain_color(id as i32);
        [c.red, c.green, c.blue]
    }
    fn valid_point(&mut self, x: u32, y: u32) -> bool {
        crate::rts::map::read_terrain(self.map, |t| t.is_valid_point(x, y), self.world)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        crate::rts::map::read_terrain(self.map, |t| t.is_valid_tile(x, y), self.world)
    }
    fn texture_set(&mut self, x: u32, y: u32) -> u32 {
        crate::rts::map::read_terrain(self.map, |t| t.tile(x, y).texture_set_id as u32, self.world)
    }
    fn vertex_color(&mut self, x: u32, y: u32) -> [f32; 3] {
        crate::rts::map::read_terrain(self.map, |t| t.vertex_color(x, y), self.world)
    }
    fn normal(&mut self, x: u32, y: u32) -> GeVector {
        crate::rts::map::read_terrain(self.map, |t| *t.point(x, y).normal.expect("a quantized normal"), self.world)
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
pub fn ee_gamecpp_minimap_set_map(map: P, sim_world: &ee_sim::World) {
    let r = super::map::rts(map, sim_world);
    let t = ee_render::gfx::minimap::transforms(ee_render::gfx::minimap::MapExtent {
        height: r.mL195610 as i32,
        width: r.mL195614 as i32,
        size: r.mSize as i32,
    });
    sim_world.shared.minimap.visit(|map| {
        map.has_map = true;
        let layers = &mut map.layers;
        layers.map_to_pixel = t.map_to_pixel;
        layers.pixel_to_map = t.pixel_to_map;
        layers.map_to_cell = t.map_to_cell;
        layers.pixel_width = t.pixel_width as i32;
        layers.pixel_height = t.pixel_height as i32;
    });
    #[cfg(not(test))]
    crate::hud::mini_map_calls::ffi::ee_screens_mm_update(sim_world);
}

#[cfg(not(test))]
pub(crate) fn flush_redraw(minimap: &MiniMap, camera: &CameraTargets, sim_world: &ee_sim::World) {
    if minimap.take_redraw_request() {
        redraw(PublishedWorld::from_world(sim_world), minimap, camera, sim_world);
    }
}

pub fn ee_gamecpp_minimap_redraw(sim_world: &ee_sim::World) {
    let world = PublishedWorld::from_world(sim_world);
    redraw(world, &sim_world.shared.minimap, &sim_world.shared.camera, sim_world);
}

fn redraw(world: PublishedWorld, minimap: &MiniMap, camera: &CameraTargets, sim_world: &ee_sim::World) {
    if world.map == 0 || !minimap.installed() {
        return;
    }
    let r = super::map::rts(world.map, sim_world);
    minimap.visit(|map| {
        let mut host = MiniMapIoHost::new(&world, camera, sim_world);
        map.layers.width = r.mL195614;
        map.layers.height = r.mL195610;
        map.layers.redraw(&mut host, sim_world);
    });
}

/// Recolor: every player's dots in their current colours (units in the player colour, buildings in the shade).
pub fn ee_gamecpp_minimap_recolor(sim_world: &ee_sim::World) {
    let mut units = [0u16; 17];
    let mut colors = [0u16; 17];
    let world = PublishedWorld::from_world(sim_world);
    for i in 0..world.count as usize {
        let (color, shade) =
            super::records::with_player(world.at(i as i64), |p| (p.objects.mColor, p.objects.mShadeColor), sim_world);
        units[i] = pack_a4r4g4b4(color);
        colors[i] = pack_a4r4g4b4(shade);
    }
    sim_world.shared.minimap.visit(|map| map.layers.recolor(&units, &colors));
}

/// Refresh the camera trapezoid from one viewport and transform.
pub fn ee_gamecpp_minimap_refresh(sim_world: &ee_sim::World) {
    let orthographic = super::global_objects::with_settings(|p| p.mB5D6);
    sim_world.shared.minimap.visit(|map| {
        let view = ee_render::gfx::minimap::view_trapezoid(
            &super::rast::game_viewport(),
            orthographic,
            &map.layers.map_to_pixel,
        );
        [map.mCorner0, map.mCorner1, map.mCorner2, map.mCorner3] = view.corners;
    });
}

pub fn refresh_view(sim_world: &ee_sim::World) {
    if sim_world.shared.minimap.visit(|map| map.has_map).unwrap_or(false) {
        ee_gamecpp_minimap_refresh(sim_world);
    }
}

pub fn ee_gamecpp_minimap_redraw_all(sim_world: &ee_sim::World) {
    redraw_pixels([0, 128, 0, 128], sim_world);
}

/// The tiles' rectangle `[left, right, bottom, top]` redrawn.
pub fn ee_gamecpp_minimap_redraw_rect(tiles: [i32; 4], sim_world: &ee_sim::World) {
    if let Some(rect) = sim_world.shared.minimap.visit(|map| map.layers.pixel_rect(tiles)) {
        redraw_pixels(rect, sim_world);
    }
}

fn redraw_pixels(rect: [i32; 4], sim_world: &ee_sim::World) {
    #[cfg(not(test))]
    {
        let world = PublishedWorld::from_world(sim_world);
        let minimap = &sim_world.shared.minimap;
        let camera = &sim_world.shared.camera;
        let recording = &sim_world.shared.recording;
        minimap.visit(|map| {
            let mut host = MiniMapIoHost::new(&world, camera, sim_world);
            map.layers.redraw_pixels(&mut host, *LIGHT, rect, |bits, pitch| {
                ee_app_capture_minimap_pixels(recording, rect, bits, pitch);
            });
        });
    }
    #[cfg(test)]
    let _ = rect;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_thresholds_and_camera_override_keep_the_original_word() {
        let camera = CameraTargets::default();
        for (word, all, seen, visible) in [
            (0, false, false, false),
            (1, false, false, true),
            (2, false, true, false),
            (0, true, true, false),
            (1, true, true, false),
            (7, true, true, false),
        ] {
            let expected = TileSight { seen, visible, all, visibility: word };
            camera.set_free(all);
            assert_eq!(tile_sight(word, false, &camera), expected);
            camera.set_free(false);
            assert_eq!(tile_sight(word, all, &camera), expected);
        }
    }
}
