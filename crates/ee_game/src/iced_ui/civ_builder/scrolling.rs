//! How far the lists are scrolled, and the scroll bar's geometry.

use super::*;

/// Returns the number of whole rows that fit in `list_height` (at least 1 when positive).
pub(crate) fn visible_row_count(list_height: f32, row_height: f32) -> usize {
    if row_height <= 0.0 || list_height <= 0.0 {
        return 0;
    }
    (list_height / row_height).floor().max(1.0) as usize
}

/// Returns whether a list of `item_count` rows overflows `list_height` and requires a toolkit scrollbar.
pub(crate) fn list_needs_scrollbar(item_count: usize, list_height: f32, row_height: f32) -> bool {
    let visible = visible_row_count(list_height, row_height);
    visible > 0 && item_count > visible
}

/// Which scrollable list in the Civilization Builder a scroll event targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScrollList {
    Available,
    Purchased,
    SaveFiles,
    LoadFiles,
}

/// Per-list row scroll offsets (`UIListBox::mStartingDisplayLine` / `EeUiListCall::DisplayLine`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScrollOffsets {
    pub available: usize,
    pub purchased: usize,
    pub save_files: usize,
    pub load_files: usize,
}

impl ScrollOffsets {
    pub(super) fn get(self, list: ScrollList) -> usize {
        match list {
            ScrollList::Available => self.available,
            ScrollList::Purchased => self.purchased,
            ScrollList::SaveFiles => self.save_files,
            ScrollList::LoadFiles => self.load_files,
        }
    }

    pub(super) fn set(&mut self, list: ScrollList, offset: usize) {
        match list {
            ScrollList::Available => self.available = offset,
            ScrollList::Purchased => self.purchased = offset,
            ScrollList::SaveFiles => self.save_files = offset,
            ScrollList::LoadFiles => self.load_files = offset,
        }
    }
}

/// Pure geometry and step calculations for a toolkit vertical `UIScrollBar` / `UISlider`.
///
/// Matches `ee_base::plat_ui::slider` (`UISlider::init` / `loc_from_range` / `range_from_loc`): the thumb is a square
/// `SCROLL_BUTTON_SIZE x SCROLL_BUTTON_SIZE` (`20 x 20` `DragBar` orb) clamped to the track height, positioned
/// along `0..=(track_height - thumb_height)` proportionally to `scroll_offset / max_scroll`.
/// Page steps keep one row visible and advance by at least one row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScrollGeometry {
    pub total_rows: usize,
    pub visible_rows: usize,
    pub max_scroll: usize,
    pub page_size: usize,
    pub scroll_offset: usize,
    pub track_top: f32,
    pub track_height: f32,
    pub thumb_height: f32,
    pub thumb_y: f32,
}

/// Row counts and current scroll offset for a scrollable list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollRange {
    pub total_rows: usize,
    pub visible_rows: usize,
    pub scroll_offset: usize,
}

impl ScrollGeometry {
    pub(crate) fn compute(bar_height: f32, range: ScrollRange) -> Self {
        let ScrollRange { total_rows, visible_rows, scroll_offset } = range;
        let visible = visible_rows.max(1);
        let max_scroll = total_rows.saturating_sub(visible);
        let offset = scroll_offset.min(max_scroll);
        let page_size = visible.saturating_sub(1).max(1);
        let track_top = SCROLL_BUTTON_SIZE;
        let track_height = (bar_height - 2.0 * SCROLL_BUTTON_SIZE).max(0.0);
        let thumb_height = SCROLL_BUTTON_SIZE.min(track_height);
        let max_thumb_y = (track_height - thumb_height).max(0.0);
        let thumb_y = if max_scroll == 0 || max_thumb_y <= 0.0 {
            0.0
        } else if offset == max_scroll {
            max_thumb_y
        } else {
            ((offset as f32 / max_scroll as f32) * max_thumb_y).floor()
        };
        ScrollGeometry {
            total_rows,
            visible_rows: visible,
            max_scroll,
            page_size,
            scroll_offset: offset,
            track_top,
            track_height,
            thumb_height,
            thumb_y,
        }
    }

    pub(crate) fn offset_for_thumb_y(&self, rel_y: f32) -> usize {
        let max_thumb_y = (self.track_height - self.thumb_height).max(0.0);
        if self.max_scroll == 0 || max_thumb_y <= 0.0 {
            return 0;
        }
        let y = rel_y.clamp(0.0, max_thumb_y);
        if y <= 0.0 {
            0
        } else if y >= max_thumb_y {
            self.max_scroll
        } else {
            ((y / max_thumb_y) * self.max_scroll as f32).round().clamp(0.0, self.max_scroll as f32) as usize
        }
    }

    pub(crate) fn step_up(&self) -> usize {
        self.scroll_offset.saturating_sub(1)
    }

    pub(crate) fn step_down(&self) -> usize {
        (self.scroll_offset + 1).min(self.max_scroll)
    }

    pub(crate) fn page_up(&self) -> usize {
        self.scroll_offset.saturating_sub(self.page_size)
    }

    pub(crate) fn page_down(&self) -> usize {
        (self.scroll_offset + self.page_size).min(self.max_scroll)
    }

    pub(crate) fn step_by(&self, delta: i32) -> usize {
        (self.scroll_offset as i64 + delta as i64).clamp(0, self.max_scroll as i64) as usize
    }
}

/// Each wheel event scrolls exactly one row regardless of delta magnitude.
pub(crate) const WHEEL_STEP_ROWS: i32 = 1;

pub(crate) fn wheel_delta_rows(delta: mouse::ScrollDelta, row_height: f32) -> i32 {
    match delta {
        mouse::ScrollDelta::Lines { y, .. } => {
            if y > 0.0 {
                -WHEEL_STEP_ROWS
            } else if y < 0.0 {
                WHEEL_STEP_ROWS
            } else {
                0
            }
        }
        mouse::ScrollDelta::Pixels { y, .. } => {
            if y == 0.0 || row_height <= 0.0 {
                0
            } else if y > 0.0 {
                -WHEEL_STEP_ROWS
            } else {
                WHEEL_STEP_ROWS
            }
        }
    }
}
