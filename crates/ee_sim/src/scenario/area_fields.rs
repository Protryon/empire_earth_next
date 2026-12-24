//! `EESMArea`'s numbers as a record the C++ class derives from (`class EESMArea : public EeScenarioAreaFields`,
//! ee/EESMArea.h): the anchor, the rectangle, the cached centre tile, the select mode, the tile cache's time, the id
//! and the two flags keep their C++ names and layouts (`U2DPoint<long>`, `GERectangle`'s bottom, left, right, top),
//! so the C++ readers are unchanged. The defaults, the copy, the anchor and rectangle setters, `IsUnset`, `IsOffMap`,
//! the save's copies and the tile cache's test are these functions; the queries' bodies are area.rs over the record
//! [`EeScenarioAreaFields::record`] makes. The name, the text and the tile list stay members of the C++ class.
//!
//! [`region_input`] is an area's input to the continent manager's `BuildRegions` (the AI's scenario rectangles).

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts to the 32-bit records are needed there
#![allow(clippy::unnecessary_cast)]

use crate::astar::manager::EeScenarioArea;
use crate::scenario::area::EeScenarioAreaRecord;
use crate::scenario::fields::EeScenarioAreaSave;

/// The coordinate of no tile: an area without an anchor or a cached centre, a unit off the map. The files and the
/// units' own fields hold it.
pub const NO_TILE: i32 = -10000;
/// The ticks a cached tile list lives unread (`GetTiles` rebuilds it after them).
pub const TILES_TICKS: u32 = 3000;

/// `U2DPoint<long>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioAreaPoint {
    pub x: i32,
    pub y: i32,
}

/// `GERectangle` (its members' order).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioAreaRect {
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
}

/// `EESMArea`'s numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioAreaFields {
    pub anchor: EeScenarioAreaPoint,
    pub rect: EeScenarioAreaRect,
    /// The cached centre tile (-10000 while unset).
    pub center_tile: EeScenarioAreaPoint,
    pub select_mode: u32,
    pub tiles_time: u32,
    pub id: u32,
    pub has_rectangle: bool,
    pub has_anchor: bool,
}

impl EeScenarioAreaFields {
    /// The constructor's: no rectangle or anchor, rectangle mode, id 0, no cached centre.
    pub fn defaults() -> Self {
        EeScenarioAreaFields { center_tile: EeScenarioAreaPoint { x: NO_TILE, y: NO_TILE }, ..Default::default() }
    }

    /// `Copy`'s numbers: the rectangle, the anchor, the flags, the select mode and the id (not the tile cache or the
    /// cached centre).
    pub fn copy_from(&mut self, o: &EeScenarioAreaFields) {
        self.rect = o.rect;
        self.has_rectangle = o.has_rectangle;
        self.anchor = o.anchor;
        self.has_anchor = o.has_anchor;
        self.select_mode = o.select_mode;
        self.id = o.id;
    }

    /// `SetAnchor`'s numbers (the C++ clears the tile list): the anchor set, the centre forgotten.
    pub fn set_anchor(&mut self, x: i32, y: i32) {
        self.has_anchor = true;
        self.anchor = EeScenarioAreaPoint { x, y };
        self.center_tile.x = NO_TILE;
    }

    /// `SetRectangle`'s numbers (the C++ clears the tile list): the rectangle set, the centre forgotten.
    pub fn set_rectangle(&mut self, r: EeScenarioAreaRect) {
        self.has_rectangle = true;
        self.rect = r;
        self.center_tile.x = NO_TILE;
    }

    /// `IsUnset`: an anchor coordinate is the no-area value.
    pub fn is_unset(&self) -> bool {
        !(self.anchor.x != NO_TILE && self.anchor.y != NO_TILE)
    }

    /// `IsOffMap`: a negative anchor coordinate (compared as floats, as the original).
    pub fn is_off_map(&self) -> bool {
        (self.anchor.x as f32) < 0.0 || (self.anchor.y as f32) < 0.0
    }

    /// The queries' record (`EESMAreaRecord`: the 32-bit casts of the C++).
    pub fn record(&self) -> EeScenarioAreaRecord {
        EeScenarioAreaRecord {
            select_mode: self.select_mode as u32,
            anchor_x: self.anchor.x as i32,
            anchor_y: self.anchor.y as i32,
            left: self.rect.left,
            top: self.rect.top,
            right: self.rect.right,
            bottom: self.rect.bottom,
            center_x: self.center_tile.x as i32,
            center_y: self.center_tile.y as i32,
        }
    }

    /// The save's copy (`SaveIO`).
    pub fn save_record(&self) -> EeScenarioAreaSave {
        EeScenarioAreaSave {
            anchor_x: self.anchor.x,
            anchor_y: self.anchor.y,
            left: self.rect.left,
            top: self.rect.top,
            right: self.rect.right,
            bottom: self.rect.bottom,
            has_rectangle: self.has_rectangle,
            has_anchor: self.has_anchor,
            select_mode: self.select_mode,
            tiles_time: self.tiles_time,
            id: self.id,
        }
    }

    /// The save's copy stored back (`SaveIO` after the read or write).
    pub fn store_save_record(&mut self, s: &EeScenarioAreaSave) {
        self.anchor = EeScenarioAreaPoint { x: s.anchor_x, y: s.anchor_y };
        self.rect = EeScenarioAreaRect { bottom: s.bottom, left: s.left, right: s.right, top: s.top };
        self.has_rectangle = s.has_rectangle;
        self.has_anchor = s.has_anchor;
        self.select_mode = s.select_mode;
        self.tiles_time = s.tiles_time;
        self.id = s.id;
    }

    /// `GetTiles`' test: the cached list (of `tile_count` tiles) is rebuilt when empty or unread for 3000 ticks
    /// (`(unsigned long)(tick - tiles_time) >= 3000`).
    pub fn tiles_stale(&self, tile_count: usize, tick: u32) -> bool {
        tile_count == 0 || tick.wrapping_sub(self.tiles_time) >= TILES_TICKS
    }
}

/// An area's input to the continent manager's `BuildRegions` (`EEAIContinentManager::BuildRegions`' loop over the
/// scenario manager's areas): set when the area exists and is not unset, then its rectangle with its height
/// (bottom - top) and width (right - left); and its id (0 for no area).
pub fn region_input(area: Option<&EeScenarioAreaFields>) -> (EeScenarioArea, i32) {
    let Some(a) = area else {
        return (EeScenarioArea::default(), 0);
    };
    let mut input = EeScenarioArea { set: !a.is_unset(), ..Default::default() };
    if input.set {
        let r = &a.rect;
        input.top = r.top;
        input.bottom = r.bottom;
        input.left = r.left;
        input.right = r.right;
        input.height = r.bottom - r.top;
        input.width = r.right - r.left;
    }
    (input, a.id as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32) -> EeScenarioAreaFields {
        let mut a = EeScenarioAreaFields::defaults();
        a.set_anchor(x, y);
        a
    }

    #[test]
    fn defaults_are_the_constructors() {
        let a = EeScenarioAreaFields::defaults();
        assert_eq!(a.center_tile, EeScenarioAreaPoint { x: -10000, y: -10000 });
        assert_eq!(a.anchor, EeScenarioAreaPoint::default());
        assert!(!a.has_anchor && !a.has_rectangle);
        assert_eq!((a.select_mode, a.id, a.tiles_time), (0, 0, 0));
        // a fresh area's anchor is (0, 0): not unset, not off the map
        assert!(!a.is_unset() && !a.is_off_map());
    }

    #[test]
    fn unset_and_off_map() {
        assert!(area(-10000, 5).is_unset());
        assert!(area(5, -10000).is_unset());
        assert!(!area(5, 5).is_unset());
        assert!(area(-1, 5).is_off_map());
        assert!(area(5, -1).is_off_map());
        assert!(!area(0, 0).is_off_map());
    }

    #[test]
    fn setters_forget_the_centre() {
        let mut a = EeScenarioAreaFields::defaults();
        a.center_tile = EeScenarioAreaPoint { x: 3, y: 4 };
        a.set_rectangle(EeScenarioAreaRect { bottom: 9.0, left: 1.0, right: 8.0, top: 2.0 });
        assert!(a.has_rectangle);
        assert_eq!(a.center_tile, EeScenarioAreaPoint { x: -10000, y: 4 });
        a.center_tile.x = 3;
        a.set_anchor(7, 6);
        assert!(a.has_anchor);
        assert_eq!((a.anchor.x, a.anchor.y, a.center_tile.x), (7, 6, -10000));
    }

    #[test]
    fn copy_keeps_the_cache() {
        let mut a = area(1, 2);
        a.center_tile = EeScenarioAreaPoint { x: 10, y: 11 };
        a.tiles_time = 77;
        let mut b = area(5, 6);
        b.select_mode = 2;
        b.id = 9;
        b.set_rectangle(EeScenarioAreaRect { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 });
        b.tiles_time = 5;
        a.copy_from(&b);
        assert_eq!((a.anchor, a.select_mode, a.id, a.rect, a.has_rectangle), (b.anchor, 2, 9, b.rect, true));
        assert_eq!((a.center_tile.x, a.tiles_time), (10, 77));
    }

    #[test]
    fn save_record_round_trip() {
        let mut a = area(3, 4);
        a.set_rectangle(EeScenarioAreaRect { bottom: 4.5, left: 1.5, right: 3.5, top: 2.5 });
        a.select_mode = 1;
        a.tiles_time = 99;
        a.id = 12;
        let s = a.save_record();
        assert_eq!((s.left, s.top, s.right, s.bottom), (1.5, 2.5, 3.5, 4.5));
        let mut b = EeScenarioAreaFields::defaults();
        b.store_save_record(&s);
        assert_eq!(b.rect, a.rect);
        assert_eq!((b.anchor, b.select_mode, b.tiles_time, b.id), (a.anchor, 1, 99, 12));
        assert!(b.has_anchor && b.has_rectangle);
        // the cache is not saved
        assert_eq!(b.center_tile.x, -10000);
    }

    #[test]
    fn record_casts() {
        let mut a = area(-5, 7);
        a.rect = EeScenarioAreaRect { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 };
        a.select_mode = 2;
        let r = a.record();
        assert_eq!((r.anchor_x, r.anchor_y, r.select_mode), (-5, 7, 2));
        assert_eq!((r.left, r.top, r.right, r.bottom), (1.0, 2.0, 3.0, 4.0));
        assert_eq!((r.center_x, r.center_y), (-10000, -10000));
    }

    #[test]
    fn tiles_cache_test() {
        let mut a = EeScenarioAreaFields::defaults();
        a.tiles_time = 1000;
        assert!(a.tiles_stale(0, 1000));
        assert!(!a.tiles_stale(5, 3999));
        assert!(a.tiles_stale(5, 4000));
        // the unsigned difference wraps: a tick before the time reads as a long time
        assert!(a.tiles_stale(5, 999));
    }

    #[test]
    fn region_inputs() {
        assert_eq!(region_input(None), (EeScenarioArea::default(), 0));
        let mut a = area(2, 3);
        a.id = 41;
        a.rect = EeScenarioAreaRect { bottom: 20.0, left: 4.0, right: 10.0, top: 5.0 };
        let (input, id) = region_input(Some(&a));
        assert_eq!(id, 41);
        assert!(input.set);
        assert_eq!((input.top, input.bottom, input.left, input.right), (5.0, 20.0, 4.0, 10.0));
        assert_eq!((input.height, input.width), (15.0, 6.0));
        // an unset area: its id, nothing else
        let mut u = area(-10000, 3);
        u.id = 8;
        u.rect = a.rect;
        let (input, id) = region_input(Some(&u));
        assert_eq!((input, id), (EeScenarioArea::default(), 8));
    }
}
