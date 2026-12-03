//! The map's plain members as Rust records the C++ classes derive from (R5b.4, the twenty-eighth round): `RTSMap`'s
//! block `mF1955F4` (+0x1955f4 in the original) .. `mB195620` and `EEMap`'s `mMapCharacteristics` (+0x19564c) ..
//! `mChecksumCursor` are [`EeUnitsRtsMapFields`] and [`EeUnitsMapFields`] (ee/EEMap.h; names, C++ types and order
//! kept). Their Load and Save are ee_sim::units::map_save's. The map's plain pointers (the scenario/RTS lane's round
//! 4) are [`EeMapObjects`].

#![allow(non_snake_case)]

use std::os::raw::{c_long, c_ulong, c_void};

use crate::combat::regions::EeCombatUnitRegions;
use crate::world::cxx::{EeCxxCriticalSection, EeCxxTerrainMesh};
use crate::world::unit_fields::EeCxxRtsTile;

/// `RTSMap`'s plain members (ee/EEMap.h), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsRtsMapFields {
    /// the constructor's tile size (copied to `gMapTileSize`)
    pub mF1955F4: f32,
    pub mF1955F8: f32,
    pub mF1955FC: f32,
    pub mL195600: c_long,
    pub mL195604: c_long,
    pub mL195608: c_long,
    pub mL19560C: c_long,
    /// saved: `Create`'s height
    pub mL195610: c_long,
    /// saved: `Create`'s width
    pub mL195614: c_long,
    /// tiles per side
    pub mSize: c_long,
    /// saved: the player count
    pub mU19561C: c_ulong,
    /// the tiles exist
    pub mB195620: bool,
}

/// `EEMap`'s plain members (ee/EEMap.h), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsMapFields {
    /// saved
    pub mMapCharacteristics: c_ulong,
    /// saved: the base terrain
    pub mU195650: c_ulong,
    /// the next free entry of the tile array
    pub mNextTile: c_ulong,
    pub mTileArrayCount: c_ulong,
    /// saved: the cliff terrain
    pub mU19565C: c_ulong,
    /// `ComputeChecksum` checks 64 x 64 tiles from here
    pub mChecksumCursor: c_ulong,
}

/// A coloured tile rectangle (`RTSColoredRectangle`, 0x24 bytes in the original): the rectangle (a
/// `U2DRectangle<long>`: bottom, left, right, top), its colour, its opacity (0: the terrain's snapshot erases it) and a
/// long. EEROTerrain::RenderScene drew each with DrawTerrainHighlight; nothing in the game adds one.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeMapColoredRectangle {
    pub mRect: [c_long; 4],
    pub mColor: [f32; 3],
    pub mOpacity: f32,
    pub mL20: c_long,
}

/// A straight run of tiles from (`mStartX`, `mStartY`) to (`mEndX`, `mEndY`) (`RTSMapTileRun`, 0x10 bytes in the
/// original): a continent outline's piece, drawn as grid lines.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeMapTileRun {
    pub mStartX: c_long,
    pub mStartY: c_long,
    pub mEndX: c_long,
    pub mEndY: c_long,
}

/// A Rust-owned array of coloured rectangles (world unit_arrays.rs: a pointer, a count and a capacity).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeMapColoredRectangleArray {
    pub mData: *mut EeMapColoredRectangle,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of tile runs (as [`EeMapColoredRectangleArray`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeMapTileRunArray {
    pub mData: *mut EeMapTileRun,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// The map's plain pointers and their counts (ee/EEMap.h; the scenario/RTS lane's round 4: were `RTSMap`'s +0x14,
/// +0x1955ec, +0x1955f0 and `EEMap`'s +0x195640 .. +0x195648 members; round 5: its containers, the mesh and the effect
/// regions too), the last record base. Not saved.
#[repr(C)]
#[derive(Debug)]
pub struct EeMapObjects {
    /// the coloured rectangles' lock (named by the original ctor's assert; ee_base ts's section, made by
    /// ee_game rts map.rs `construct`)
    pub mCriticalSectionForColoredRectangles: *mut EeCxxCriticalSection,
    /// (+0x1955ec; = 0 by the ctor)
    pub mL1955EC: c_long,
    /// the tile table, row-major `mSize` x `mSize` (0 where the map's diamond has no tile): Rust's
    /// (ee_game rts map.rs `create`), `mTileTableLength` pointers
    pub mTiles: *mut *mut EeCxxRtsTile,
    pub mTileTableLength: usize,
    /// the units per region (ee_sim combat regions.rs; null before the map has them)
    pub mUnitRegions: *mut EeCombatUnitRegions,
    /// the tiles (C++'s `new EETile[n]`: ReserveTiles; CreateTile hands them out)
    pub mTileArray: *mut EeCxxRtsTile,
    /// the tiles' visibility words, (players + 1) / 2 per tile (ee_sim units tile_sight_host.rs)
    pub mVisibilityWords: *mut u32,
    /// the effects per region (+0x19563c; ee_render gfx effect_obj.rs' `EeGfxEffectRegions`, which ee_sim does not
    /// name: an opaque handle; made and freed by ee_game gamecpp map.rs)
    pub mEffectRegions: *mut c_void,
    /// the coloured rectangles (+0x04, under `mCriticalSectionForColoredRectangles`; ee_game ro_views.rs reads them)
    pub mColoredRectangles: EeMapColoredRectangleArray,
    /// the continent outlines' tile runs (+0x1955dc; `BuildAreaOutlines`, ee_game gamecpp map.rs)
    pub mTileRuns: EeMapTileRunArray,
    /// the terrain mesh (+0x1c; the C++ `GETerrainMesh`, made and deleted by EEMap's constructor and destructor)
    pub mTerrainMesh: *mut EeCxxTerrainMesh,
}
