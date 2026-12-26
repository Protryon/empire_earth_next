//! Sparse tile sets used by AI areas, path sub-sectors and exploration goals.
//! The owning record exposes its set through ordinary Rust borrows.

pub mod set;

use set::SparseArray;

/// A tile (`U2DPoint<long>`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TilePoint {
    pub x: i32,
    pub y: i32,
}

impl TilePoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

impl From<(i32, i32)> for TilePoint {
    fn from((x, y): (i32, i32)) -> Self {
        Self { x, y }
    }
}

impl From<TilePoint> for (i32, i32) {
    fn from(p: TilePoint) -> Self {
        (p.x, p.y)
    }
}

/// One `U2DSparseArrayPointContainer`'s points.
#[derive(Clone, Debug, Default)]
pub struct SparsePoints {
    pub set: SparseArray,
}
