//! Plain scalar records for [`Map`](crate::world::Map): `EeUnitsRtsMapFields`, `EeUnitsMapFields`,
//! `EeMapColoredRectangle`, and `EeMapTileRun`.
use crate::rmap::kinds::MapCharacteristics;

/// `RTSMap`'s plain members (ee/EEMap.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsRtsMapFields {
    /// the constructor's tile size (copied to `gMapTileSize`)
    pub f1955f4: f32,
    pub f1955f8: f32,
    pub f1955fc: f32,
    pub l195600: i32,
    pub l195604: i32,
    pub l195608: i32,
    pub l19560c: i32,
    /// saved: `Create`'s height
    pub l195610: i32,
    /// saved: `Create`'s width
    pub l195614: i32,
    /// tiles per side
    pub size: i32,
    /// saved: the player count
    pub u19561c: u32,
    /// the tiles exist
    pub b195620: bool,
}

/// `EEMap`'s plain members (ee/EEMap.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsMapFields {
    /// saved
    pub map_characteristics: MapCharacteristics,
    /// saved: the base terrain
    pub u195650: u32,
    /// the next free entry of the tile array
    pub next_tile: u32,
    pub tile_array_count: u32,
    /// saved: the cliff terrain
    pub u19565c: u32,
    /// `ComputeChecksum` checks 64 x 64 tiles from here
    pub checksum_cursor: u32,
}

/// A coloured tile rectangle (`RTSColoredRectangle`): the rectangle (bottom, left, right, top),
/// its colour, its opacity (0: the terrain's snapshot erases it) and a long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeMapColoredRectangle {
    pub rect: [i32; 4],
    pub color: [f32; 3],
    pub opacity: f32,
    pub l20: i32,
}

/// A straight run of tiles from (`start_x`, `start_y`) to (`end_x`, `end_y`) (`RTSMapTileRun`):
/// a continent outline's piece, drawn as grid lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeMapTileRun {
    pub start_x: i32,
    pub start_y: i32,
    pub end_x: i32,
    pub end_y: i32,
}
