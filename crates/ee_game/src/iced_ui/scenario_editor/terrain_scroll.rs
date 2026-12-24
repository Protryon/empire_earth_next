//! The terrain lists have five 16-pixel rows inside their 85-pixel frames.
//! Both use the same 20-pixel arrows, track and thumb at the 1024x768 design size.
use super::{ListScroll, ListScrollCall, TerrainList};
use crate::editor::editor_terrain::{TerrainSelection, PALETTE_ROWS};

const TRACK: i32 = 658;
const TRAVEL: i32 = 21;

pub(crate) fn window(selection: &TerrainSelection, list: TerrainList, total: usize) -> ListScroll {
    let (top, x) = match list {
        TerrainList::Types => (selection.kind_top, 429),
        TerrainList::Colours => (selection.colour_top, 554),
    };
    let last = total.saturating_sub(PALETTE_ROWS);
    let top = top.min(last);
    let thumb = (last != 0).then(|| {
        let y = TRACK + (top * TRAVEL as usize / last) as i32;
        [x, y, x + 20, y + 20]
    });
    ListScroll { top, shown: PALETTE_ROWS, thumb, track_top: Some(TRACK) }
}

pub(crate) fn scroll(selection: &mut TerrainSelection, palette: TerrainList, call: &ListScrollCall, total: usize) {
    use ListScrollCall::*;
    let list = window(selection, palette, total);
    let Some([_, thumb, _, _]) = list.thumb else { return };
    let last = total - list.shown;
    let next = match *call {
        Step { by } | Wheel { by } => list.top.saturating_add_signed(by as isize),
        Drag { y, .. } => (y.clamp(TRACK, TRACK + TRAVEL) - TRACK) as usize * last / TRAVEL as usize,
        Release { y, .. } if y < thumb => list.top.saturating_sub(list.shown - 1),
        Release { .. } => list.top + list.shown - 1,
    }
    .min(last);
    match palette {
        TerrainList::Types => selection.kind_top = next,
        TerrainList::Colours => selection.colour_top = next,
    }
}

#[test]
fn palettes_scroll_independently_with_clamped_arrows_wheel_page_and_drag() {
    use ListScrollCall::*;
    let mut selection = TerrainSelection::default();
    let (types, colours) = (TerrainList::Types, TerrainList::Colours);
    for (call, expected) in [
        (Wheel { by: -1 }, 0),
        (Step { by: 1 }, 1),
        (Release { x: 439, y: 697 }, 5),
        (Drag { x: 439, y: 700 }, 58),
        (Wheel { by: 1 }, 58),
    ] {
        scroll(&mut selection, types, &call, 63);
        assert_eq!(window(&selection, types, 63).top, expected);
    }
    assert_eq!(window(&selection, types, 63).thumb, Some([429, 679, 449, 699]));
    assert_eq!(window(&selection, colours, 68).top, 0);
    assert_eq!(window(&selection, colours, 4).thumb, None);
    scroll(&mut selection, colours, &Wheel { by: 1 }, 68);
    assert_eq!(window(&selection, colours, 68).window(68), 1..6);
}
