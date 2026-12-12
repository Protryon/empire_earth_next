//! The two technology lists share a 443-pixel scroll bar and a 20-pixel thumb.
use super::scroll::{ListScroll, ListScrollCall};
use crate::screens::editor_players::tech::{Lists, Side, TechList};

const TRACK: i32 = 97;
const TRAVEL: i32 = 443 - 2 * 20 - 20;

pub(crate) fn window(list: &TechList, side: Side) -> ListScroll {
    let top = list.top;
    let last = list.max_top();
    let x = if side == Side::Enabled { 471 } else { 771 };
    let thumb = (last != 0).then(|| {
        let y = TRACK + (top * TRAVEL as usize / last) as i32;
        [x, y, x + 20, y + 20]
    });
    ListScroll { top, shown: TechList::SHOWN, thumb, track_top: Some(TRACK) }
}

pub(crate) fn scroll(lists: &mut Lists, call: ListScrollCall) {
    use ListScrollCall::*;
    let control = match call {
        Step { control, .. } | Wheel { control, .. } | Drag { control, .. } | Release { control, .. } => control,
    };
    let Some(side) = Side::from_id(control) else { return };
    let list = &mut lists[side as usize];
    let view = window(list, side);
    let Some([_, thumb, _, _]) = view.thumb else { return };
    let last = list.max_top();
    list.top = match call {
        Step { by, .. } | Wheel { by, .. } => view.top.saturating_add_signed(by as isize),
        Drag { y, .. } => (y.clamp(TRACK, TRACK + TRAVEL) - TRACK) as usize * last / TRAVEL as usize,
        Release { y, .. } if y < thumb => view.top.saturating_sub(view.shown - 1),
        Release { .. } => view.top + view.shown - 1,
    }
    .min(last);
}

#[test]
fn both_lists_scroll_independently_and_preserve_selection() {
    use ListScrollCall::*;
    let mut lists = Lists::default();
    lists[0].ids = (0..60).collect();
    lists[0].select(0);
    let control = Side::Enabled.id();
    scroll(&mut lists, Wheel { control, by: 1 });
    assert_eq!(lists[0].top, 1);
    scroll(&mut lists, Release { control, x: 480, y: 425 });
    assert_eq!(lists[0].top, 27);
    scroll(&mut lists, Drag { control, x: 480, y: 540 });
    assert_eq!(lists[0].top, 33);
    assert_eq!(lists[0].selected, Some(0));
    assert_eq!(lists[1].top, 0);
    assert!(window(&lists[1], Side::Disabled).thumb.is_none());
}
