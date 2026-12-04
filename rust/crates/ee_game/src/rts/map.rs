//! `RTSMap`'s own bodies (LLE round 8, from `src/RTS Engine/Map/RTSMap.cpp`): the construction and teardown and
//! `Create` (the tile table's diamond of tiles and the flat mesh). Simulation code (the oracle and the editor). The
//! terrain edits were Rust already (ee_render map_raise.rs); the `EEMap::` members of the unit are game core's.
//!
//! The class stays C++ (`ee/EEMap.h`, RTSMap folded into EEMap); its plain members are the records
//! `EeUnitsRtsMapFields` and `EeMapObjects` it derives from (the scenario/RTS lane's round 4 moved the lock, the tile
//! table and the map's pointers into the second), read and written in place at the head's offsets (ee_sim world
//! heads.rs `MapHead`). The tile table is Rust's (a boxed slice of tile pointers); the tile size is [`tile_size`].
//! What stays C++ is EEMap's (the tiles, the mesh) through [`MapCpp`]. `ApplyVertexColors` is gone: nothing queued
//! vertex colours.

use core::ffi::{c_long, c_ulong, c_void};
use core::sync::atomic::{AtomicU32, Ordering};

use ee_sim::world::heads::MapHead;
use ee_sim::world::map_fields::{EeMapColoredRectangleArray, EeMapObjects, EeMapTileRunArray, EeUnitsRtsMapFields};
#[cfg(not(test))]
use ee_sim::world::unit_arrays::RawArray;
use ee_sim::world::unit_fields::EeCxxRtsTile;

ee_base::cpp_shims! {
    trait MapCpp;
    fn reserve_tiles(map: usize, count: c_ulong) = rust::reserve_tiles;
    fn create_tile(map: usize, height: f32) -> usize = rust::create_tile;
    fn create_flat_mesh(map: usize, width: c_long, height: c_long) = rust::create_flat_mesh;
}

/// The calls [`MapCpp`] answers in Rust: what were the map's pure slots (EEMap's bodies, gamecpp map.rs) and the
/// mesh's Rust object.
#[cfg(not(test))]
mod rust {
    use core::ffi::{c_long, c_ulong, c_void};
    /// `ReserveTiles` (the slot +0x1c)
    pub fn reserve_tiles(map: usize, count: c_ulong) {
        crate::gamecpp::map::ee_gamecpp_map_reserve_tiles(map as *mut c_void, count)
    }
    /// `CreateTile` (the slot +0x18)
    pub fn create_tile(map: usize, height: f32) -> usize {
        crate::gamecpp::map::ee_gamecpp_map_create_tile(map as *mut c_void, height) as usize
    }
    /// `mTerrainMesh.CreateFlatMesh(width, height)`
    pub fn create_flat_mesh(map: usize, width: c_long, height: c_long) {
        let mesh = crate::gamecpp::rast::mesh_of(map) as *mut ee_render::ge::tmobj::EeGeTerrainMesh;
        // SAFETY: the live map's mesh
        unsafe { ee_render::ge::tmobj::ee_ge_tm_create_flat_mesh(mesh, width, height) }
    }
}

/// `gMapTileSize` (0x52988c: set from `mF1955F4` by the map's ctor, read by EETile::SetTerrainType; was a C++
/// global).
static TILE_SIZE: AtomicU32 = AtomicU32::new(0);

/// The map's tile size (`gMapTileSize`).
pub fn tile_size() -> f32 {
    f32::from_bits(TILE_SIZE.load(Ordering::Relaxed))
}

/// The map `map`'s engine record (`static_cast<EeUnitsRtsMapFields*>`).
pub fn rts_of(map: usize) -> *mut EeUnitsRtsMapFields {
    (map + core::mem::offset_of!(MapHead, rts)) as *mut EeUnitsRtsMapFields
}

/// The map `map`'s pointers (`static_cast<EeMapObjects*>`).
pub fn objects_of(map: usize) -> *mut EeMapObjects {
    (map + core::mem::offset_of!(MapHead, objects)) as *mut EeMapObjects
}

/// The tile table freed (`delete[] mTiles`).
fn delete_tiles(o: &mut EeMapObjects) {
    if !o.mTiles.is_null() {
        // SAFETY: `new_tiles`'s boxed slice of `mTileTableLength` pointers
        drop(unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(o.mTiles, o.mTileTableLength)) });
    }
    o.mTiles = core::ptr::null_mut();
    o.mTileTableLength = 0;
}

/// A tile table of `count` pointers, all null (`new EEMapTile*[count]`, which left them unset).
fn new_tiles(o: &mut EeMapObjects, count: usize) {
    let table = vec![core::ptr::null_mut::<EeCxxRtsTile>(); count].into_boxed_slice();
    o.mTileTableLength = table.len();
    o.mTiles = Box::into_raw(table) as *mut *mut EeCxxRtsTile;
}

/// `RTSMap::RTSMap`: the members' starting values (the records have no initializers), the coloured rectangles'
/// lock, the tile size copied to `gMapTileSize`.
///
/// # Safety
/// `r` and `o` are the records of the C++ object under construction (`o` may be unset memory).
pub unsafe fn construct(r: *mut EeUnitsRtsMapFields, o: *mut EeMapObjects, scale: f32, lock: *mut c_void) {
    unsafe {
        o.write(EeMapObjects {
            mCriticalSectionForColoredRectangles: lock.cast(),
            mL1955EC: 0,
            mTiles: core::ptr::null_mut(),
            mTileTableLength: 0,
            mUnitRegions: core::ptr::null_mut(),
            mTileArray: core::ptr::null_mut(),
            mVisibilityWords: core::ptr::null_mut(),
            mEffectRegions: core::ptr::null_mut(),
            mColoredRectangles: EeMapColoredRectangleArray { mData: core::ptr::null_mut(), mCount: 0, mCapacity: 0 },
            mTileRuns: EeMapTileRunArray { mData: core::ptr::null_mut(), mCount: 0, mCapacity: 0 },
            mTerrainMesh: core::ptr::null_mut(),
        });
        (*r).mF1955F4 = scale;
        (*r).mF1955F8 = 0.0;
        (*r).mF1955FC = 0.0;
        (*r).mB195620 = false;
        (*r).mL195600 = 0;
        (*r).mL195604 = 0;
        (*r).mL195610 = 0;
        (*r).mL195614 = 0;
        (*r).mSize = 0;
        (*r).mL195608 = 0;
        (*r).mL19560C = 0;
        TILE_SIZE.store((*r).mF1955F4.to_bits(), Ordering::Relaxed);
    }
}

/// `RTSMap::Create`: the old tiles deleted, the sizes, the tile table (`size * size`) with the tiles of the
/// diamond the map's rows cover (a row's span shrinks to the left edge, then grows back; its right end grows to the
/// edge, then shrinks), then the flat mesh.
#[allow(clippy::too_many_arguments)]
pub fn create<C: MapCpp>(
    c: &mut C,
    map: usize,
    f: &mut EeUnitsRtsMapFields,
    o: &mut EeMapObjects,
    width: c_long,
    height: c_long,
    players: c_ulong,
    create_tiles: bool,
) {
    let mut right = height;
    let mut left = height - 1;
    let mut left_shrinking = true;
    let mut right_growing = true;
    // (the original deleted the table only when `mB195620` said it was made; the table is null otherwise)
    delete_tiles(o);
    f.mL195608 = height - 1;
    f.mL195614 = width;
    f.mSize = width + height;
    f.mL195610 = height;
    f.mU19561C = players;
    f.mL19560C = f.mSize + width - 1;
    f.mB195620 = true;
    f.mF1955F8 = 84.0;
    f.mF1955FC = 42.0;
    let size = f.mSize;
    let count = size.wrapping_mul(size);
    c.reserve_tiles(map, count as c_ulong);
    new_tiles(o, count as usize);
    for y in 0..size {
        if create_tiles {
            for x in 0..size {
                let tile = if x >= left && x < right + 1 { c.create_tile(map, 0.0) } else { 0 };
                // SAFETY: the new table of size * size
                unsafe { *o.mTiles.add((size * y + x) as usize) = tile as *mut EeCxxRtsTile };
            }
        }
        if left_shrinking {
            if left != 0 {
                left -= 1;
            } else {
                left_shrinking = false;
            }
        } else {
            left += 1;
        }
        if right_growing {
            right += 1;
            if right == size {
                right = size - 1;
                right_growing = false;
            }
        } else {
            right -= 1;
        }
    }
    c.create_flat_mesh(map, width, height);
}

/// `RTSMap::Create` on the live map `map` (gamecpp map.rs).
///
/// # Safety
/// `map` is a live `EEMap`.
#[cfg(not(test))]
pub unsafe fn create_map(map: usize, width: c_long, height: c_long, players: c_ulong, create_tiles: bool) {
    // SAFETY: the live map's records
    let (f, o) = unsafe { (&mut *rts_of(map), &mut *objects_of(map)) };
    create(&mut ee_base::shim::ShimFfi, map, f, o, width, height, players, create_tiles)
}

#[cfg(not(test))]
mod ffi {
    use super::*;

    /// `RTSMap::RTSMap`.
    ///
    /// # Safety
    /// `map` is the C++ object under construction.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_map_construct(map: *mut c_void, scale: f32) {
        let lock = ee_base::ts::ee_ts_section_new().cast::<c_void>();
        unsafe { construct(rts_of(map as usize), objects_of(map as usize), scale, lock) }
    }

    /// `RTSMap::~RTSMap`: the tiles, the rectangles and runs, then the lock.
    ///
    /// # Safety
    /// `map` is the C++ object being destroyed.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_map_destruct(map: *mut c_void) {
        // SAFETY: the map's record
        let o = unsafe { &mut *objects_of(map as usize) };
        delete_tiles(o);
        o.mColoredRectangles.free();
        o.mTileRuns.free();
        unsafe { ee_base::ts::ee_ts_section_free(o.mCriticalSectionForColoredRectangles.cast()) };
        o.mCriticalSectionForColoredRectangles = core::ptr::null_mut();
    }
}

#[cfg(not(test))]
pub(crate) use ffi::{ee_rts_map_construct, ee_rts_map_destruct};

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::shim::ShimFake;

    fn objects() -> EeMapObjects {
        let mut o = core::mem::MaybeUninit::<EeMapObjects>::uninit();
        // SAFETY: a record of the test's own
        unsafe {
            construct(&mut EeUnitsRtsMapFields::default(), o.as_mut_ptr(), 1.0, core::ptr::null_mut());
            o.assume_init()
        }
    }

    #[test]
    fn create_makes_the_diamond_of_tiles() {
        let mut f = EeUnitsRtsMapFields::default();
        let mut o = objects();
        let mut c = ShimFake::default();
        c.answer("create_tile", &[1; 25]);
        // width 2, height 3: size 5
        create(&mut c, 1, &mut f, &mut o, 2, 3, 4, true);
        assert_eq!(f.mSize, 5);
        assert_eq!((f.mL195608, f.mL195614, f.mL195610, f.mU19561C, f.mL19560C), (2, 2, 3, 4, 6));
        assert!(f.mB195620);
        assert_eq!(o.mTileTableLength, 25);
        // SAFETY: the table of 25
        let table = unsafe { core::slice::from_raw_parts(o.mTiles, 25) };
        let rows: Vec<String> =
            table.chunks(5).map(|r| r.iter().map(|&t| if !t.is_null() { '#' } else { '.' }).collect()).collect();
        assert_eq!(rows, ["..##.", ".####", "#####", "####.", ".##.."]);
        assert!(c.calls().contains("reserve_tiles(1, 25)"));
        assert!(c.calls().ends_with("create_flat_mesh(1, 2, 3)"));
        // a second Create replaces the table
        create(&mut c, 1, &mut f, &mut o, 1, 1, 4, false);
        assert_eq!(o.mTileTableLength, 4);
        delete_tiles(&mut o);
        assert!(o.mTiles.is_null());
        assert_eq!(tile_size(), 1.0);
    }
}
