//! The map's plain members as Rust records the C++ classes derive from (R5b.4, the twenty-eighth round): `RTSMap`'s
//! block `mF1955F4` (+0x1955f4 in the original) .. `mB195620` and `EEMap`'s `mMapCharacteristics` (+0x19564c) ..
//! `mChecksumCursor` are [`EeUnitsRtsMapFields`] and [`EeUnitsMapFields`] (ee/EEMap.h; names, C++ types and order
//! kept). Their Load and Save are ee_sim::units::map_save's. The map's plain pointers (the scenario/RTS lane's round
//! 4) are [`EeMapObjects`].

#![allow(non_snake_case)]

use std::os::raw::{c_long, c_ulong};

use crate::combat::regions::EeCombatUnitRegions;
use crate::world::cxx::EeCxxCriticalSection;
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

/// The map's plain pointers and their counts (ee/EEMap.h; the scenario/RTS lane's round 4: were `RTSMap`'s +0x14,
/// +0x1955ec, +0x1955f0 and `EEMap`'s +0x195640 .. +0x195648 members), the last record base. Not saved.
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
}
