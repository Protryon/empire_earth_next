//! A map tile's game side in Rust (game core lane, round 9; was EETile.cpp): the building images' part of the
//! the load, the out-of-sync dump and the save, and the terrain type (deep and shallow
//! water from the tile's height and its corners). Each C++ call or member is a case of the lane B chain
//! (EEMiniMap.cpp's `EECore9OpB3`). The map's Rust calls these bodies directly (`ee_gamecpp_tile_*`; EETile's C++
//! forwards are gone since the scenario/RTS lane's round 4), with image removal handled by the simulation. The RTSTile part of the
//! load, dump and save is rts tile.rs', called directly.
//!
//! Simulation code (RUST_PLAN 2.1): the terrain type's comparisons are the C++'s.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::fs::{FileHandle, FsFile};
use ee_sim::ids::TileHandle;

use ee_sim::units::dm_body;
use ee_sim::units::dop_calls;
use ee_sim::units::obj_fields::DoppelgangerView;
use ee_sim::world::game_hooks::GameWorld;

use super::{fwrite_bytes, P};
use crate::rts::tile as rts_tile;
use ee_base::fs::ResultCode as _;

/// The RTSTile base's bodies (rts tile.rs) over the FFI (a test build has no C++: its fake)
#[cfg(not(test))]
fn base<R>(f: impl FnOnce(&mut ee_base::seam::Live) -> R) -> R {
    f(&mut ee_base::seam::Live)
}
#[cfg(test)]
fn base<R>(f: impl FnOnce(&mut ee_base::seam::Fake) -> R) -> R {
    f(&mut ee_base::seam::Fake::default())
}

/// `kTerrainDeepWater`, `kTerrainShallowWater`, `kTerrainSpace` (static_assert'd in EEEffectHost.cpp and
/// EEMiniMap.cpp).
const TL_DEEP_WATER: i32 = 1;
const TL_SHALLOW_WATER: i32 = 10;
const TL_SPACE: i32 = 12;

/// The tile's building images.
fn images(tile: P, sim_world: &ee_sim::World) -> Vec<ee_sim::ids::DoppelgangerId> {
    super::map::tile_doppelgangers(tile, sim_world)
}

/// Capture each building image's unit ID in tile order before doing any I/O.
fn image_unit_ids(_owner: &dyn GameWorld, tile: P, sim_world: &ee_sim::World) -> Vec<u32> {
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
                image.unit().expect("live image unit").rts.mUnitID
            })
            .collect()
    }
}

/// EETile::Load: the tile and its building images from the saved game; the image count's read result.
pub fn tile_load(
    _owner: &crate::sim_world::WorldCell,
    t: P,
    version: (u32, u32),
    mut file: FileHandle,
    players: u32,
    sim_world: &mut ee_sim::World,
) -> i32 {
    base(|c| rts_tile::load(c, t as usize, file, players, sim_world));
    let mut count: u32 = 0;
    let result = file.read_u32().store_in(&mut count);
    if let Some(handle) = TileHandle::from_raw(t).filter(|_| result == 0 && count != 0) {
        ({
            let world = &mut *sim_world;
            dm_body::load_tile(world, file, version, handle, count)
        });
    }
    result
}

/// EETile::Dump: the building images' unit ids, then the base state, to the out-of-sync dump.
pub fn tile_dump(owner: &dyn GameWorld, t: P, file: FileHandle, players: u32, sim_world: &mut ee_sim::World) {
    for (i, id) in image_unit_ids(owner, t, sim_world).into_iter().enumerate() {
        let s = format!("Doppelganger {} has unit id of {}\n", i as u32, id);
        fwrite_bytes(file, s.as_bytes(), sim_world);
    }
    base(|c| rts_tile::dump(c, t as usize, file, players, sim_world));
}

/// EETile::Save: the tile and its valid building images that belong to it (or to none); the first error.
pub(super) fn tile_save(
    _owner: &crate::sim_world::WorldCell,
    t: P,
    mut file: FileHandle,
    players: u32,
    sim_world: &ee_sim::World,
) -> i32 {
    let mut result = base(|c| rts_tile::save(c, t as usize, file, players, sim_world));
    if result == 0 {
        let ids = images(t, sim_world);
        let kept: Vec<_> = TileHandle::from_raw(t).map_or_else(Vec::new, |tile| {
            ids.into_iter().filter_map(|id| dop_calls::ImageSave::capture(sim_world, id, tile)).collect()
        });
        result = ee_base::fs::FsWrite::write_i32(&mut file, kept.len() as u32 as i32).code();
        for image in kept {
            if result != 0 {
                break;
            }
            result = image.write(file).code();
        }
    }
    result
}

/// EETile::SetTerrainType: the terrain type and the mesh's space flag; a tile below sea level becomes deep water when
/// deep, else shallow water unless three of its corners are dry.
pub fn tile_set_terrain_type(
    t: P,
    kind: i32,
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
            let tile_size = map.rts.mF1955F4;
            let terrain = &mut map.terrain;
            terrain.set_is_space(x as u32, y as u32, kind == TL_SPACE);

            if height < 0.0 {
                if height < -(tile_size as f64 * 0.75) {
                    kind = TL_DEEP_WATER;
                } else {
                    let mut count: i32 = 0;
                    for (cx, cy) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                        if terrain.is_valid_point(cx as u32, cy as u32) && terrain.z(cx as u32, cy as u32) >= 0.0 {
                            count += 1;
                        }
                    }
                    if count < 3 {
                        kind = TL_SHALLOW_WATER;
                    }
                }
            }
        },
        sim_world,
    );
    super::map::tile_set_terrain_type(t, kind as i32, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terrain_kinds_are_the_tables() {
        assert_eq!((TL_DEEP_WATER, TL_SHALLOW_WATER, TL_SPACE), (1, 10, 12));
    }
}
