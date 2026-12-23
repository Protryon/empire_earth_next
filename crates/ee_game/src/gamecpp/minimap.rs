//! The game's side of the minimap (was EEMiniMap.cpp): the commands that ask for a redraw, a recolour or another
//! map, and what the working map ([`crate::rts::minimap`]) reads from the world for them: the local player's sight of
//! the tiles, a tile's items, the terrain's colours. The cells, their dots and pixels are [`crate::app::minimap`].

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::GeVector;
use ee_sim::ids::{PlayerHandle, TileHandle};

use crate::app::minimap::{CellVisibility, EeAppMiniMap, EeAppMiniMapItem, MiniMapHost, TileSight};
#[cfg(not(test))]
use crate::app::world_capture::ee_app_capture_minimap_pixels;

use ee_sim::app::minimap::{pack_a4r4g4b4, Change, Dot, PlayerColors};
use ee_sim::units::obj_fields::DoppelgangerView;
use ee_sim::world::camera_targets::CameraTargets;

use super::P;

use super::records::PublishedWorld;

fn item(world: &ee_sim::World, handle: P, dot: Dot, player: P, cell: [i32; 2]) -> Option<EeAppMiniMapItem> {
    let unit = world.units().get_by_handle(handle as u64).expect("live mini map item");
    if matches!(dot, Dot::Unit)
        && (unit.unit.mHitPoints == 0
            || [unit.rts.mTileX, unit.rts.mTileY] != cell
            || ee_sim::units::uu_reads::cloaked_enemy_in(
                world,
                unit,
                ee_sim::ids::PlayerHandle::from_u64(player as u64),
            ))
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
        let sight = (player.is_some()).then(|| super::map::Sight::capture(player, sim_world));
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
        let shown = TileHandle::from_raw(tile).zip(PlayerHandle::from_raw(player));
        // Resolve palette colours with each dot, keeping remembered buildings first.
        {
            let world: &ee_sim::World = sim_world;
            let buildings = images.into_iter().filter_map(|id| {
                let (tile, viewer) = shown?;
                let unit = DoppelgangerView::new(world, id)?.minimap_unit(tile, viewer)?;
                item(world, unit.raw(), Dot::Building(None), player, [x, y])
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

/// The world has another map, or its map another size.
pub fn ee_gamecpp_minimap_set_map(minimap: &crate::rts::minimap::Published, map: P, sim_world: &mut ee_sim::World) {
    let r = super::map::rts(map, sim_world);
    sim_world.minimap.push(Change::Extent { height: r.mL195610, width: r.mL195614, size: r.mSize as i32 });
    #[cfg(not(test))]
    crate::hud::mini_map_calls::ffi::ee_screens_mm_update(minimap, sim_world);
    #[cfg(test)]
    let _ = minimap;
}

/// The sight, the units and the buildings are drawn again from the world.
pub fn ee_gamecpp_minimap_redraw(sim_world: &mut ee_sim::World) {
    sim_world.minimap.redraw();
}

pub(crate) fn redraw_layers(layers: &mut EeAppMiniMap, sim_world: &ee_sim::World) {
    let world = PublishedWorld::from_world(sim_world);
    if world.map == 0 {
        return;
    }
    let r = super::map::rts(world.map, sim_world);
    layers.width = r.mL195614;
    layers.height = r.mL195610;
    layers.redraw(&mut MiniMapIoHost::new(&world, &sim_world.shared.camera, sim_world), sim_world);
}

/// Pick the pixels of the cells that changed, as the local player sees them now.
pub(crate) fn settle(layers: &mut EeAppMiniMap, sim_world: &ee_sim::World) -> bool {
    let world = PublishedWorld::from_world(sim_world);
    layers.settle(&mut MiniMapIoHost::new(&world, &sim_world.shared.camera, sim_world))
}

/// Recolor: every player's dots in their current colours (units in the player colour, buildings in the shade).
pub fn ee_gamecpp_minimap_recolor(sim_world: &mut ee_sim::World) {
    let mut colors = Box::new(PlayerColors { units: [0; 17], buildings: [0; 17] });
    let world = PublishedWorld::from_world(sim_world);
    for i in 0..world.count as usize {
        let (color, shade) =
            super::records::with_player(world.at(i as i64), |p| (p.objects.mColor, p.objects.mShadeColor), sim_world);
        colors.units[i] = pack_a4r4g4b4(color);
        colors.buildings[i] = pack_a4r4g4b4(shade);
    }
    sim_world.minimap.push(Change::Colors(colors));
}

pub fn ee_gamecpp_minimap_redraw_all(sim_world: &mut ee_sim::World) {
    sim_world.minimap.push(Change::Terrain(None));
}

/// The tiles' rectangle `[left, right, bottom, top]` redrawn.
pub fn ee_gamecpp_minimap_redraw_rect(tiles: [i32; 4], sim_world: &mut ee_sim::World) {
    sim_world.minimap.push(Change::Terrain(Some(tiles)));
}

pub(crate) fn redraw_terrain(layers: &mut EeAppMiniMap, rect: [i32; 4], sim_world: &ee_sim::World) {
    #[cfg(not(test))]
    {
        let world = PublishedWorld::from_world(sim_world);
        let mut host = MiniMapIoHost::new(&world, &sim_world.shared.camera, sim_world);
        layers.redraw_pixels(&mut host, *LIGHT, rect, |bits, pitch| {
            ee_app_capture_minimap_pixels(&sim_world.shared.recording, rect, bits, pitch);
        });
    }
    #[cfg(test)]
    let _ = (layers, rect, sim_world);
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
