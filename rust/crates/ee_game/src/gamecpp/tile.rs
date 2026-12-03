//! A map tile's game side in Rust (game core lane, round 9; was EETile.cpp): the building images' part of the
//! checksum, the load, the out-of-sync dump and the save, an image's removal, and the terrain type (deep and shallow
//! water from the tile's height and its corners). Each C++ call or member is a case of the lane B chain
//! (EEMiniMap.cpp's `EECore9OpB3`). The map's Rust calls these bodies directly (`ee_gamecpp_tile_*`; EETile's C++
//! forwards are gone since the scenario/RTS lane's round 4), and an image's removal from C++. The RTSTile part of the
//! checksum, load, dump and save is rts tile.rs', called directly.
//!
//! Simulation code (RUST_PLAN 2.1): the terrain type's comparisons are the C++'s.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use ee_render::ge::tmobj::{ee_ge_tm_is_valid, ee_ge_tm_point, ee_ge_tm_tile_edit, EeGeTerrainMesh};

use ee_sim::units::dop_calls::{ee_units_dop_call, EE_UNITS_DC_SAVE};

use super::{h, hp, pa, ptr, O, P};
use crate::rts::tile as rts_tile;

/// The RTSTile base's bodies (rts tile.rs) over the FFI (a test build has no C++: its fake)
#[cfg(not(test))]
fn base<R>(f: impl FnOnce(&mut ee_base::shim::ShimFfi) -> R) -> R {
    f(&mut ee_base::shim::ShimFfi)
}
#[cfg(test)]
fn base<R>(f: impl FnOnce(&mut ee_base::shim::ShimFake) -> R) -> R {
    f(&mut ee_base::shim::ShimFake::default())
}

/// `kTerrainDeepWater`, `kTerrainShallowWater`, `kTerrainSpace` (static_assert'd in EEEffectHost.cpp and
/// EEMiniMap.cpp).
const TL_DEEP_WATER: c_long = 1;
const TL_SHALLOW_WATER: c_long = 10;
const TL_SPACE: c_long = 12;

/// The tile's building images.
fn images(tile: P) -> Vec<P> {
    let count = h(O::MmTileDoppCount, tile, &[]) as c_ulong;
    (0..count).map(|i| hp(O::MmTileDopp, tile, &[i as i64])).collect()
}

/// A building image's unit's id.
fn image_unit_id(d: P) -> c_ulong {
    // SAFETY: the unit's record
    unsafe { (*crate::gamecpp::records::un_rts(crate::gamecpp::records::dop::unit(d))).mUnitID }
}

/// EETile::GetChecksum: the tile's base checksum plus the unit ids of its building images.
pub fn ee_gamecpp_tile_checksum(tile: *const c_void, players: c_ulong) -> c_long {
    let t = tile as P;
    let mut sum: c_long = 0;
    for d in images(t) {
        sum = sum.wrapping_add(image_unit_id(d) as c_long);
    }
    base(|c| rts_tile::checksum(c, t as usize, players)).wrapping_add(sum)
}

/// EETile::Load: the tile and its building images from the saved game; the image count's read result.
pub fn ee_gamecpp_tile_load(
    tile: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
    players: c_ulong,
) -> c_long {
    let t = tile as P;
    let file_addr = file as usize as i64;
    base(|c| rts_tile::load(c, t as usize, file as usize, players));
    let mut count: c_ulong = 0;
    let result = h(O::MpFileReadUlong, file as P, &[ptr(&mut count)]) as c_long;
    if result == 0 {
        for _ in 0..count {
            let d = hp(O::TlLoadImage, 0, &[major as i64, minor as i64, file_addr]);
            if d != 0 {
                h(O::TlImageSetTile, d, &[pa(t)]);
            }
        }
    }
    result
}

/// EETile::Dump: the building images' unit ids, then the base state, to the out-of-sync dump.
pub fn ee_gamecpp_tile_dump(tile: *const c_void, file: *mut c_void, players: c_ulong) {
    let t = tile as P;
    for (i, d) in images(t).into_iter().enumerate() {
        h(O::TlDumpImage, file as P, &[i as i64, image_unit_id(d) as c_long as i64]);
    }
    base(|c| rts_tile::dump(c, t as usize, file as usize, players));
}

/// EETile::RemoveDoppelganger: the image removed from the tile, if it is there.
#[no_mangle]
pub extern "C" fn ee_gamecpp_tile_remove_image(tile: *mut c_void, image: *mut c_void) {
    let t = tile as P;
    if let Some(i) = images(t).iter().position(|&d| d == image as P) {
        h(O::TlEraseImage, t, &[i as i64]);
    }
}

/// EETile::Save: the tile and its valid building images that belong to it (or to none); the first error.
pub fn ee_gamecpp_tile_save(tile: *mut c_void, file: *mut c_void, players: c_ulong) -> c_long {
    let t = tile as P;
    let file_addr = file as usize as i64;
    let mut result = base(|c| rts_tile::save(c, t as usize, file as usize, players));
    if result == 0 {
        let kept: Vec<P> = images(t)
            .into_iter()
            .filter(|&d| {
                crate::gamecpp::records::dop::is_valid(d)
                    && (crate::gamecpp::records::dop::tile(d) == 0 || crate::gamecpp::records::dop::tile(d) == t as P)
            })
            .collect();
        result = h(O::TlWriteUlong, file as P, &[kept.len() as c_ulong as i64]) as c_long;
        if result == 0 {
            let mut j = 0;
            while j < kept.len() && result == 0 {
                // SAFETY: a live doppelganger and the open file
                let dop = kept[j] as *mut c_void;
                result = unsafe { ee_units_dop_call(EE_UNITS_DC_SAVE, dop, file_addr as usize as *mut c_void, 0, 0) }
                    as c_long;
                j += 1;
            }
        }
    }
    result
}

/// EETile::SetTerrainType: the terrain type and the mesh's space flag; a tile below sea level becomes deep water when
/// deep, else shallow water unless three of its corners are dry.
pub fn ee_gamecpp_tile_set_terrain_type(tile: *mut c_void, kind: c_long, x: c_long, y: c_long, map: *mut c_void) {
    let t = tile as P;
    let m = map as P;
    let mut kind = kind;
    let mesh = super::rast::mesh_of(m) as *mut EeGeTerrainMesh;
    // SAFETY: the live map's mesh (GETerrainMesh::SetIsSpace)
    unsafe { ee_ge_tm_tile_edit(mesh, x as c_ulong, y as c_ulong, 6, (kind == TL_SPACE) as c_ulong) };
    let height = super::map::tile_height(t) as f64;
    if height < 0.0 {
        if height < -(crate::rts::map::tile_size() as f64 * 0.75) {
            kind = TL_DEEP_WATER;
        } else {
            let mut count: c_long = 0;
            for (cx, cy) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                // SAFETY: as above (GetIsValidPoint, GetZ)
                if unsafe { ee_ge_tm_is_valid(mesh, cx as c_ulong, cy as c_ulong, false) }
                    && unsafe { (*ee_ge_tm_point(mesh, cx as c_ulong, cy as c_ulong)).z } >= 0.0
                {
                    count += 1;
                }
            }
            if count < 3 {
                kind = TL_SHALLOW_WATER;
            }
        }
    }
    super::map::tile_set_terrain_type(t, kind as c_long);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terrain_kinds_are_the_tables() {
        assert_eq!((TL_DEEP_WATER, TL_SHALLOW_WATER, TL_SPACE), (1, 10, 12));
    }
}
