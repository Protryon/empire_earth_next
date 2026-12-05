//! The random map's host (sim round 1 + round 2; was `Random Map/EERandomMap.cpp`, now deleted): ee_sim's
//! `rmap/object.rs` asks [`answer`] for every [`EeRmapCpp`] operation. Each answer is the C++ statement's, with its
//! conversions (a float as its bits).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_char, c_long, c_ulong, c_void};

use ee_base::fs::cppfile;
use ee_base::fs::spec::{self, EeFsString, TempSpec};
use ee_base::ustring::{
    ee_ustring_assign, ee_ustring_assign_text, ee_ustring_length, ee_ustring_startup_path, ee_ustring_text,
    EeUStringObj,
};
use ee_render::ge::tmobj::{
    ee_ge_tm_is_valid, ee_ge_tm_point, ee_ge_tm_point_edit, ee_ge_tm_tile_edit, EeGeTerrainMesh,
};
use ee_sim::rmap::object::EeRmapCpp as O;
use ee_sim::rmap::rmv::{ee_rmap_script_bytes_push, EeRmapScriptBytes};
use ee_sim::units::cu_body::EE_UNITS_CU_DO_SET_BUILT;

use super::db_media::{self, EeGameCliff, EeGameTerrain};
use super::map_more as mx;
use super::records as rec;

/// `ee_sim`'s exports that are absent from its test build
/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::c_void;
    extern "C" {
        pub fn ee_units_uc_create_at(
            class: *mut c_void,
            player: *mut c_void,
            x: f32,
            y: f32,
            tile_x: u32,
            tile_y: u32,
            map: *mut c_void,
            angle: f32,
        ) -> *mut c_void;
        pub fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
    }
}
#[cfg(not(test))]
use sys::{ee_units_cu_body, ee_units_uc_create_at};
#[cfg(test)]
unsafe fn ee_units_uc_create_at(
    _: *mut c_void,
    _: *mut c_void,
    _: f32,
    _: f32,
    _: u32,
    _: u32,
    _: *mut c_void,
    _: f32,
) -> *mut c_void {
    unreachable!("ee_units_uc_create_at: no game in the tests")
}
#[cfg(test)]
unsafe fn ee_units_cu_body(_: i32, _: *mut c_void, _: i64, _: i64, _: i64) -> i64 {
    unreachable!("ee_units_cu_body: no game in the tests")
}

/// The world a random map is made in (`EERMWorld`, `rmap_host`'s `p`): `map` is first.
#[repr(C)]
struct RmapWorld {
    map: usize,
    players_ptr: *const usize,
    players_len: usize,
}

/// `EERMFind`: the generator list's script search (`Data\Random Map Scripts\*.rmv`).
struct RmapFind {
    directory: TempSpec,
    file: TempSpec,
}

fn startup(directory: bool) -> *const EeFsString {
    ee_ustring_startup_path(directory) as *const EeFsString
}

fn push_bytes(sink: i64, bytes: &[u8]) {
    // SAFETY: `sink` is the live `EeRmapScriptBytes` of `object.rs::text`
    unsafe { ee_rmap_script_bytes_push(sink as *mut EeRmapScriptBytes, bytes.as_ptr(), bytes.len()) };
}

fn push_ustring_obj(sink: i64, s: &EeUStringObj) {
    // SAFETY: a live `UString` handle
    unsafe {
        let ptr = ee_ustring_text(s.rec);
        let len = ee_ustring_length(s.rec) as usize;
        if !ptr.is_null() {
            ee_rmap_script_bytes_push(sink as *mut EeRmapScriptBytes, ptr.cast(), len);
        }
    }
}

/// `UMFloorUnsigned(v)`: floor under round-to-nearest (`floorf` for non-negative values).
fn floor_unsigned(v: f32) -> u32 {
    let mut r = v.round_ties_even() as u32;
    if (r as f32) > v {
        r = r.wrapping_sub(1);
    }
    r
}

/// `EERandomMap::CreateRandomMap` for `options`, `players`, `local_index`, `generator`, `seed`, `map`.
pub(crate) fn create_random_map(
    options: usize,
    players: &[usize],
    local_index: u32,
    generator: *const c_char,
    seed: u32,
    map: usize,
    out_location: &mut [f32; 3],
) -> i32 {
    let mut world = RmapWorld { map, players_ptr: players.as_ptr(), players_len: players.len() };
    // SAFETY: live options, map, generator C string, and 3-float out_location
    unsafe {
        ee_sim::rmap::object::ee_rmap_create_random_map(
            (&mut world as *mut RmapWorld).cast(),
            map as *mut c_void,
            options as *mut c_void,
            local_index,
            generator,
            seed,
            out_location.as_mut_ptr(),
        )
    }
}

/// The answer to the random map's operation `op` (`p` the world it makes the map in, an `RmapWorld*`, or the object
/// named; `a` the integers, `f` the floats).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn answer(op: O, p: usize, a: &[i64; 6], f: &[f32; 4]) -> Option<i64> {
    // SAFETY (the three): the live world of the try (`W->mMap`), the map's record and its mesh's Rust object
    let world = || unsafe { &*(p as *const RmapWorld) };
    let map = || world().map;
    let rts = || unsafe { &*super::map::map_rts(map()) };
    let mesh = || super::rast::mesh_of(map()) as *mut EeGeTerrainMesh;
    let (x, y) = (a[0] as c_ulong, a[1] as c_ulong);
    // SAFETY: each arm is the C++ statement's call on the live object
    Some(match op {
        O::PlayerCount => world().players_len as i64,
        O::Player => unsafe { *world().players_ptr.add(a[0] as usize) as i64 },
        O::RuleMapSizeCount => ee_data::ffi::game_rules().game_options.map_sizes.len() as i64,
        O::RuleMapSizeTiles => ee_data::ffi::game_rules().game_options.map_sizes[a[0] as usize].tiles as c_long as i64,
        O::RuleMapSizeScript => {
            ee_data::ffi::game_rules().game_options.map_sizes[a[0] as usize].script_size as c_long as i64
        }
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
        O::ClassName => {
            let name_off = ee_sim::world::layout::layout().class_links as usize
                + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
                + core::mem::size_of::<usize>();
            push_ustring_obj(a[0], unsafe { &*((p + name_off) as *const EeUStringObj) });
            0
        }
        O::ClassIsLandCitizen => {
            let kinds = ee_sim::units::kinds::class_kinds_of(rec::uc(p).mCategory as u32);
            ((kinds & ee_sim::records::EE_CLASS_KIND_LAND_CITIZEN) != 0) as i64
        }
        O::ClassCreateAtPoint => unsafe {
            ee_units_uc_create_at(
                p as *mut c_void,
                a[0] as *mut c_void,
                f[0],
                f[1],
                floor_unsigned(f[0]),
                floor_unsigned(f[1]),
                a[1] as *mut c_void,
                f[2],
            ) as i64
        },
        O::ClassCreateAtTile => unsafe {
            let (tx, ty) = (a[1] as c_long as c_ulong, a[2] as c_long as c_ulong);
            ee_units_uc_create_at(
                p as *mut c_void,
                a[0] as *mut c_void,
                (tx as f32) + 0.5,
                (ty as f32) + 0.5,
                tx as u32,
                ty as u32,
                a[3] as *mut c_void,
                f[0],
            ) as i64
        },
        O::TerrainCount => db_media::terrains_len() as i64,
        O::Terrain => db_media::terrain_get(a[0] as c_ulong as c_long) as i64,
        O::TerrainName => {
            push_ustring_obj(a[0], unsafe { &(*(p as *const EeGameTerrain)).members.mName });
            0
        }
        O::TerrainUnitCount => unsafe { (*(p as *const EeGameTerrain)).members.mUnitClassCount as i64 },
        O::TerrainUnitClass => unsafe {
            *(*(p as *const EeGameTerrain)).members.mUnitClasses.add(a[0] as c_ulong as usize) as i64
        },
        O::CliffCount => db_media::cliff_count() as i64,
        O::Cliff => db_media::cliff_get(a[0] as c_ulong) as i64,
        O::CliffName => {
            push_ustring_obj(a[0], unsafe { &(*(p as *const EeGameCliff)).members.mName });
            0
        }
        O::CxSetBuilt => {
            unsafe {
                ee_units_cu_body(
                    EE_UNITS_CU_DO_SET_BUILT,
                    p as *mut c_void,
                    a[0] as c_long as i64,
                    a[1] as c_long as i64,
                    a[2] as c_long as i64,
                )
            };
            0
        }
        O::CxAnimation => rec::cx(p).mAnimation as c_ulong as i64,
        O::ScriptDirectory => {
            let mut path = unsafe { (*startup(false)).bytes() }.to_vec();
            path.extend_from_slice(unsafe { (*startup(true)).bytes() });
            path.extend_from_slice(b"Data\\Random Map Scripts\\");
            push_bytes(a[0], &path);
            0
        }
        O::DebugOut => {
            let bytes = unsafe { core::ffi::CStr::from_ptr(a[0] as *const c_char) }.to_bytes();
            let mut cut = bytes[..bytes.len().min(1023)].to_vec();
            cut.push(0);
            unsafe {
                ee_base::error::ee_error_debug_out(
                    cut.as_ptr().cast(),
                    ee_ustring_startup_path(false).cast(),
                    ee_ustring_startup_path(true).cast(),
                )
            };
            0
        }
        O::FindNew => {
            let mut directory = TempSpec::new();
            let mut file = TempSpec::new();
            unsafe {
                spec::ee_fs_basic_init(&mut directory.0);
                spec::ee_fs_spec_init(&mut directory.0, startup(false), startup(true));
                spec::ee_fs_basic_init(&mut file.0);
                spec::ee_fs_spec_init(&mut file.0, startup(false), startup(true));
                ee_ustring_assign(directory.0.volume.us(), (*startup(false)).usc());
                let mut d = (*startup(true)).bytes().to_vec();
                d.extend_from_slice(b"Data\\Random Map Scripts\\\0");
                ee_ustring_assign_text(directory.0.directory.us(), d.as_ptr().cast());
            }
            Box::into_raw(Box::new(RmapFind { directory, file })) as i64
        }
        O::FindDelete => {
            drop(unsafe { Box::from_raw(p as *mut RmapFind) });
            0
        }
        O::FindFirst => {
            let find = unsafe { &mut *(p as *mut RmapFind) };
            unsafe {
                cppfile::ee_fs_file_first_file(
                    &mut find.directory.0,
                    c"*.rmv".as_ptr(),
                    &mut find.file.0,
                    startup(false),
                    startup(true),
                ) as i64
            }
        }
        O::FindNext => {
            let find = unsafe { &mut *(p as *mut RmapFind) };
            unsafe { cppfile::ee_fs_file_next_file(&mut find.directory.0, &mut find.file.0) as i64 }
        }
        O::FindName => {
            let find = unsafe { &*(p as *const RmapFind) };
            push_bytes(a[0], find.file.0.file.bytes());
            0
        }
        O::FindPath => {
            let find = unsafe { &*(p as *const RmapFind) };
            let mut path = find.file.0.volume.bytes().to_vec();
            path.extend_from_slice(find.file.0.directory.bytes());
            path.extend_from_slice(find.file.0.file.bytes());
            push_bytes(a[0], &path);
            0
        }
        O::ResourceString => {
            let w = super::wstr::WStr::new();
            let res = super::wstr::resource(w.0, a[1] as c_ulong as i64);
            let bytes = super::wstr::bytes(w.0);
            push_bytes(a[0], &bytes);
            res
        }
        O::Verify => {
            if a[0] == 0 {
                unsafe {
                    ee_base::error::ee_error_verify(
                        c"EERandomMap.cpp".as_ptr(),
                        a[1] as c_long as c_ulong,
                        c"a[0] != 0".as_ptr(),
                    )
                };
            }
            0
        }
    })
}
