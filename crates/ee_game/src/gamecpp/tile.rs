//! A map tile's game side in Rust (game core lane, round 9; was EETile.cpp): the building images' part of the load, the
//! out-of-sync dump and the save, and the terrain type (deep and shallow water from the tile's height and its corners).
//! The map calls these bodies directly; the simulation removes the images. The RTSTile part of the load, dump and save
//! is rts tile.rs', called directly.
//!
//! Simulation code (RUST_PLAN 2.1): the terrain type's comparisons are the C++'s.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::fs::{FsFile as _, FsWrite as _, GameFile};
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::TileHandle;

use ee_sim::units::dm_body;
use ee_sim::units::dop_calls;
use ee_sim::units::obj_fields::DoppelgangerView;
use ee_sim::world::game_hooks::GameWorld;

use crate::rts::tile as rts_tile;

/// The tile's building images.
fn images(tile: TileHandle, sim_world: &ee_sim::World) -> Vec<ee_sim::ids::DoppelgangerId> {
    super::map::tile_doppelgangers(tile, sim_world)
}

/// Capture each building image's unit ID in tile order before doing any I/O.
fn image_unit_ids(_owner: &dyn GameWorld, tile: TileHandle, sim_world: &ee_sim::World) -> Vec<u32> {
    let images = images(tile, sim_world);
    if images.is_empty() {
        return Vec::new();
    }
    {
        let world = sim_world;
        images
            .into_iter()
            .map(|id| {
                let image = DoppelgangerView::new(world, id).expect("live tile image");
                image.unit().expect("live image unit").rts.unit_id
            })
            .collect()
    }
}

/// EETile::Load: the tile and its building images from the saved game. A short file leaves the rest as it was.
pub fn tile_load(t: TileHandle, version: (u32, u32), file: &mut GameFile, players: u32, sim_world: &mut ee_sim::World) {
    let _ = rts_tile::load(t, file, players, sim_world);
    if let Ok(count @ 1..) = file.read_u32() {
        dm_body::load_tile(sim_world, file, version, t, count);
    }
}

/// EETile::Dump: the building images' unit ids, then the base state, for the out-of-sync dump.
pub fn tile_dump(owner: &dyn GameWorld, t: TileHandle, players: u32, sim_world: &mut ee_sim::World) -> String {
    let mut text = String::new();
    for (i, id) in image_unit_ids(owner, t, sim_world).into_iter().enumerate() {
        text += &format!("Doppelganger {} has unit id of {}\n", i as u32, id);
    }
    text + &super::global_objects::with_tile(t, |tile| rts_tile::dump(tile, players), sim_world)
}

/// EETile::Save: the tile and its valid building images that belong to it (or to none); the first error.
pub(super) fn tile_save(
    t: TileHandle,
    file: &mut GameFile,
    players: u32,
    sim_world: &ee_sim::World,
) -> ee_base::fs::Result<()> {
    rts_tile::save(t, file, players, sim_world)?;
    let ids = images(t, sim_world);
    let kept: Vec<_> = ids.into_iter().filter_map(|id| dop_calls::ImageSave::capture(sim_world, id, t)).collect();
    file.write_i32(kept.len() as i32)?;
    for image in kept {
        image.write(file)?;
    }
    Ok(())
}

/// EETile::SetTerrainType: the terrain type and the mesh's space flag; a tile below sea level becomes deep water when
/// deep, else shallow water unless three of its corners are dry.
pub fn tile_set_terrain_type(
    t: TileHandle,
    kind: TerrainType,
    x: i32,
    y: i32,
    m: ee_sim::ids::MapHandle,
    sim_world: &mut ee_sim::World,
) {
    let mut kind = kind;
    let height = super::map::tile_height(t, sim_world) as f64;
    super::global_objects::edit_map(
        m,
        |map| {
            let tile_size = map.rts.f1955f4;
            let terrain = &mut map.terrain;
            terrain.set_is_space(x as u32, y as u32, kind == TerrainType::SPACE);

            if height < 0.0 {
                if height < -(tile_size as f64 * 0.75) {
                    kind = TerrainType::DEEP_WATER;
                } else {
                    let mut count: i32 = 0;
                    for (cx, cy) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                        if terrain.is_valid_point(cx as u32, cy as u32) && terrain.z(cx as u32, cy as u32) >= 0.0 {
                            count += 1;
                        }
                    }
                    if count < 3 {
                        kind = TerrainType::SHALLOW_WATER;
                    }
                }
            }
        },
        sim_world,
    );
    super::map::tile_set_terrain_type(t, kind, sim_world);
}
