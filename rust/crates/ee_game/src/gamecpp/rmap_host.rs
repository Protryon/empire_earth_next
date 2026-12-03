//! The random map's statements on the map it makes and its terrain mesh (sim round 1; were cases of
//! EERandomMap.cpp's `ee_rmap_cpp` / `ee_rmap_cpp_f`): ee_sim's rmap object.rs asks [`answer`] before the C++ host;
//! None hands the operation on to it. Each answer is the C++ statement's, with its conversions (a float as its bits).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_long, c_ulong, c_void};

use ee_render::ge::tmobj::{
    ee_ge_tm_is_valid, ee_ge_tm_point, ee_ge_tm_point_edit, ee_ge_tm_tile_edit, EeGeTerrainMesh,
};
use ee_sim::rmap::object::EeRmapCpp as O;

use super::map_more as mx;

/// The answer to the random map's operation `op` (`p` the world it makes the map in, an `EERMWorld*`: the map is its
/// first member; `a` the integers, `f` the floats), None for the C++ host's.
pub(crate) fn answer(op: O, p: usize, a: &[i64; 6], f: &[f32; 4]) -> Option<i64> {
    // SAFETY (the three): the live world of the try (`W->mMap`), the map's record and its mesh's Rust object
    let map = || unsafe { *(p as *const usize) };
    let rts = || unsafe { &*super::map::map_rts(map()) };
    let mesh = || super::rast::mesh_of(map()) as *mut EeGeTerrainMesh;
    let (x, y) = (a[0] as c_ulong, a[1] as c_ulong);
    // SAFETY (the mesh calls): the C++ statement's call on the live mesh
    Some(match op {
        O::MapTileCount => super::map::ee_gamecpp_map_tile_count(map() as *mut c_void) as i64,
        // `EEMap::IsEdgeTile((long)a0, (long)a1)`
        O::MapIsEdgeTile => {
            let (x, y, r) = (a[0] as c_long, a[1] as c_long, rts());
            let sum = x.wrapping_add(y);
            (sum == r.mL195608
                || y.wrapping_sub(x) == r.mL195610
                || sum == r.mL19560C
                || x.wrapping_sub(y) == r.mL195610) as i64
        }
        O::MapPaintTerrain => {
            mx::ee_gamecpp_mx_paint(map() as *mut c_void, a[0] as c_long, a[1] as c_long, a[2] as c_long);
            0
        }
        O::MapSetCliffTexture => {
            mx::ee_gamecpp_mx_set_cliff_texture(map() as *mut c_void, a[0] as c_long);
            0
        }
        O::MapUpdateCliffs => {
            let size = rts().mSize;
            mx::ee_gamecpp_mx_update_cliffs(map() as *mut c_void, 0, size, 0, size);
            0
        }
        O::MapRaisedCorners => mx::ee_gamecpp_map_raised_corners(map() as *mut c_void, x, y) as i64,
        O::MeshSetZ => {
            unsafe { ee_ge_tm_point_edit(mesh(), x, y, 0, 0, f[0]) };
            0
        }
        O::MeshValidPoint => unsafe { ee_ge_tm_is_valid(mesh(), x, y, false) as i64 },
        O::MeshValidTile => unsafe { ee_ge_tm_is_valid(mesh(), x, y, true) as i64 },
        O::MeshWaterColorSet => {
            unsafe { ee_ge_tm_point_edit(mesh(), x, y, 3, 0, 0.0) };
            0
        }
        O::MeshVertexNormal => {
            unsafe { ee_ge_tm_point_edit(mesh(), x, y, 4, 0, 0.0) };
            0
        }
        O::MeshSetIsWater => {
            unsafe { ee_ge_tm_tile_edit(mesh(), x, y, 5, (a[2] != 0) as c_ulong) };
            0
        }
        O::MeshShorelines => {
            unsafe { ee_ge_tm_tile_edit(mesh(), x, y, 7, 0) };
            0
        }
        // the float answers (`ee_rmap_cpp_f`'s), as their bits
        O::MapTileUnit => rts().mF1955F4.to_bits() as i64,
        O::MeshZ => unsafe { (*ee_ge_tm_point(mesh(), x, y)).z.to_bits() as i64 },
        _ => return None,
    })
}
