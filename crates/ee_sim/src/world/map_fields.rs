//! Plain scalar records for [`Map`](crate::world::Map): `EeUnitsRtsMapFields`, `EeUnitsMapFields`,
//! `EeMapColoredRectangle`, and `EeMapTileRun`.

#![allow(non_snake_case)]

use std::os::raw::{c_long, c_ulong};

/// `RTSMap`'s plain members (ee/EEMap.h).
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

/// `EEMap`'s plain members (ee/EEMap.h).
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

/// A coloured tile rectangle (`RTSColoredRectangle`): the rectangle (bottom, left, right, top),
/// its colour, its opacity (0: the terrain's snapshot erases it) and a long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeMapColoredRectangle {
    pub mRect: [c_long; 4],
    pub mColor: [f32; 3],
    pub mOpacity: f32,
    pub mL20: c_long,
}

/// A straight run of tiles from (`mStartX`, `mStartY`) to (`mEndX`, `mEndY`) (`RTSMapTileRun`):
/// a continent outline's piece, drawn as grid lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeMapTileRun {
    pub mStartX: c_long,
    pub mStartY: c_long,
    pub mEndX: c_long,
    pub mEndY: c_long,
}
