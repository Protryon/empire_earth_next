//! WONGUI's StretchImage as a Rust object (R6 WON round 38): the nine-piece border image every skinned frame,
//! button and scroll bar draws. The original's StretchImage.cpp: the four borders, the tiling and skip-centre
//! settings, whether the cached image must be rebuilt (a size change marks it; the border and image setters do not,
//! as the original's did not), the attributes a configuration copies, the duplicate's settings and the paint's plan
//! (`guidraw`'s `stretch_paint`).
//!
//! The C++ `StretchImage` stays the image type (the configurations, frames and skins hold it); it keeps its
//! C++-object members (the source raw image and the cached native image) and the Image base's size, and builds the
//! cached image with a StretchImageFilter set from this object (`ee_won_stretch_get`).

use crate::guidraw::{stretch_paint, EeWonDrawOp};

/// The Rust StretchImage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EeWonStretchImg {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
    pub tile_horz: bool,
    pub tile_vert: bool,
    pub skip_center: bool,
    pub need_recalc: bool,
}

/// A setting (`ee_won_stretch_get`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonStretchField {
    Left = 1,
    Top,
    Right,
    Bottom,
    TileHorz,
    TileVert,
    SkipCenter,
    NeedRecalc,
}

impl EeWonStretchImg {
    /// The constructor: the borders, tiling both ways, the centre drawn, the cache to build.
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        EeWonStretchImg {
            left,
            right,
            top,
            bottom,
            tile_horz: true,
            tile_vert: true,
            skip_center: false,
            need_recalc: true,
        }
    }

    /// `SetSize` against the image's current size: whether it changes (then the cache must be rebuilt).
    pub fn set_size(&mut self, cur_width: i32, cur_height: i32, width: i32, height: i32) -> bool {
        if width == cur_width && height == cur_height {
            return false;
        }
        self.need_recalc = true;
        true
    }

    /// `CopyAttributes`' settings (the C++ copies the size): borders, tiling, skip-centre.
    pub fn copy_attributes(&mut self, from: &EeWonStretchImg) {
        self.left = from.left;
        self.top = from.top;
        self.right = from.right;
        self.bottom = from.bottom;
        self.tile_horz = from.tile_horz;
        self.tile_vert = from.tile_vert;
        self.skip_center = from.skip_center;
    }

    /// `Duplicate`'s settings: the borders, tiling and skip-centre, a cache to build.
    pub fn duplicate(&self) -> Self {
        EeWonStretchImg { need_recalc: true, ..*self }
    }

    pub fn get(&self, f: EeWonStretchField) -> i32 {
        use EeWonStretchField as F;
        match f {
            F::Left => self.left,
            F::Top => self.top,
            F::Right => self.right,
            F::Bottom => self.bottom,
            F::TileHorz => self.tile_horz as i32,
            F::TileVert => self.tile_vert as i32,
            F::SkipCenter => self.skip_center as i32,
            F::NeedRecalc => self.need_recalc as i32,
        }
    }

    /// `Paint`'s plan at the image's size (after the C++ rebuilt the cache when it had to).
    pub fn paint(&self, width: i32, height: i32) -> Vec<EeWonDrawOp> {
        stretch_paint(self.skip_center, self.left, self.right, self.top, self.bottom, width, height)
    }
}

#[cfg(test)]
#[path = "stretchobj_tests.rs"]
mod tests;
