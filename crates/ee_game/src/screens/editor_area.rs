//! The trigger tab's area editor. The shared model owns both geometry and selection mode.
//! Iced renders the controls. The host supplies scenario data, map picking and paint actions.

use crate::screens::editor_form::SharedEditorModel;
use core::cell::Cell;

use crate::screens::editor_object::{
    EE_SCREENS_SEOB_SM_DELETE, EE_SCREENS_SEOB_SM_DOWN, EE_SCREENS_SEOB_SM_DUPLICATE, EE_SCREENS_SEOB_SM_NEW,
    EE_SCREENS_SEOB_SM_SORT, EE_SCREENS_SEOB_SM_UP,
};
use crate::screens::editor_players::SeplHost;

/// `EeScreensSeplCtl::flags`: the text red (and transparent); a combo box's list's selected line left in its
/// default colour (not set blue).
pub const EE_SCREENS_SEPL_FG_RED: u32 = 256;
pub const EE_SCREENS_SEPL_NO_SELECT_COLOR: u32 = 512;

// ---- the screen's host (`ee_screenscpp_sear`)

/// The areas' list operation i0 (`EE_SCREENS_SEOB_SM_*`) on the area i1 (the selection + 2).
pub const EE_SCREENS_SEAR_OP_LIST: u32 = 600;
/// The editor's paint area highlighted (i0 = 1) or not / set to (f0, f1, f2, f3) (`SetPaintArea`).
pub const EE_SCREENS_SEAR_OP_HIGHLIGHT: u32 = 602;
pub const EE_SCREENS_SEAR_OP_PAINT_AREA: u32 = 603;
/// The trigger tab's text box hidden and alphabetic sort shown (`Activate`) / its text box shown (`Load`).
pub const EE_SCREENS_SEAR_OP_ACTIVATE: u32 = 605;
pub const EE_SCREENS_SEAR_OP_SHOW_TEXT: u32 = 606;
/// The area i0: -> whether there is one; its rectangle into f, its anchor into i1, i2, its flags into i3 (1 a
/// rectangle, 2 an anchor) and its select mode into i0 (`Load`'s reads, the name and text boxes set
/// from it).
pub const EE_SCREENS_SEAR_OP_LOAD: u32 = 607;
/// The area i0's name and text from the trigger tab's boxes, its select mode from i1 (`Store`'s
/// first lines) / its rectangle set to f (`EESMArea::SetRectangle`) / its anchor to (i1, i2) (`SetAnchor`).
pub const EE_SCREENS_SEAR_OP_STORE: u32 = 608;
pub const EE_SCREENS_SEAR_OP_SET_RECT: u32 = 609;
pub const EE_SCREENS_SEAR_OP_SET_ANCHOR: u32 = 610;
/// -> whether the point (f0, f1) (the mouse's with i0 = 1) is in the game view.
pub const EE_SCREENS_SEAR_OP_IN_VIEW: u32 = 612;
/// The tile under the point (f0, f1) (the mouse's with i0 = 1) -> whether the map picks one (`PickScreenTile`),
/// its x, y into i1, i2; / the ground point under it (`GetTileAt`, the screen line solved at the tile's height)
/// -> its x, y truncated into i1, i2.
pub const EE_SCREENS_SEAR_OP_PICK: u32 = 613;
pub const EE_SCREENS_SEAR_OP_GROUND: u32 = 614;
/// -> the left mouse button: 1 held (value above 0), 2 just pressed, 4 just released.
pub const EE_SCREENS_SEAR_OP_LBUTTON: u32 = 615;
/// The paint action (`EESEARust` over `EESEAPaintArea`) begun at the tile (i0, i1) -> its handle into p0; the
/// mouse kept in the game view and the edge scroll's edges set to it.
pub const EE_SCREENS_SEAR_OP_PAINT_BEGIN: u32 = 616;
/// The paint action p0's corner dragged to the tile (i0, i1).
pub const EE_SCREENS_SEAR_OP_PAINT_CORNER: u32 = 617;
/// The paint action p0 ended: the mouse and the edge scroll given the window back, its rectangle into f, the
/// action released.
pub const EE_SCREENS_SEAR_OP_PAINT_END: u32 = 618;
/// The paint action p0 released (the destructor's).
pub const EE_SCREENS_SEAR_OP_PAINT_RELEASE: u32 = 619;

/// The screen's slots (`ee_screens_sear_call`, with the selection): `Sort`, `Update`, `MoveDown`, `Delete`,
/// `Deactivate`, `Duplicate`, `Activate`, `Store`, `Hide`, `Load`, `MoveUp`, `New`, `Show`; `SetAreaMode(a)`.
pub const EE_SCREENS_SEAR_SORT: u32 = 1;
pub const EE_SCREENS_SEAR_UPDATE: u32 = 2;
pub const EE_SCREENS_SEAR_MOVE_DOWN: u32 = 3;
pub const EE_SCREENS_SEAR_DELETE: u32 = 4;
pub const EE_SCREENS_SEAR_DEACTIVATE: u32 = 5;
pub const EE_SCREENS_SEAR_DUPLICATE: u32 = 6;
pub const EE_SCREENS_SEAR_ACTIVATE: u32 = 7;
pub const EE_SCREENS_SEAR_STORE: u32 = 8;
pub const EE_SCREENS_SEAR_HIDE: u32 = 9;
pub const EE_SCREENS_SEAR_LOAD: u32 = 10;
pub const EE_SCREENS_SEAR_MOVE_UP: u32 = 11;
pub const EE_SCREENS_SEAR_NEW: u32 = 12;
pub const EE_SCREENS_SEAR_SHOW: u32 = 13;
pub const EE_SCREENS_SEAR_SET_MODE: u32 = 14;

/// Persisted scenario selection modes. Both tile modes use an anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum AreaMode {
    #[default]
    Rectangle,
    ContinentTile,
    TownTile,
}

impl AreaMode {
    pub const ALL: [Self; 3] = [Self::Rectangle, Self::ContinentTile, Self::TownTile];
    fn from_index(index: i32) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }
}

fn call<H: SeplHost + ?Sized>(h: &mut H, op: u32, p0: usize, i: [i32; 4], f: [f32; 4]) -> (i32, [i32; 4], [f32; 4]) {
    let (mut i, mut f) = (i, f);
    let r = h.op(op, [p0, 0, 0], &mut i, &mut f);
    (r, i, f)
}

fn op<H: SeplHost + ?Sized>(h: &mut H, op: u32, a: i32) -> i32 {
    call(h, op, 0, [a, 0, 0, 0], [0.0; 4]).0
}

/// Area selected in the trigger editor, shared with the presentation and fixture readers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TriggerArea {
    pub rectangle: [f32; 4],
    pub point: [f32; 2],
    pub mode: AreaMode,
    pub no_selection_visible: bool,
    pub has_rectangle: bool,
    pub has_point: bool,
    pub painting: bool,
}

impl TriggerArea {
    fn point_rect(self) -> [f32; 4] {
        let [x, y] = self.point;
        [x, y, x, y]
    }

    /// The active geometry's center, using the original rectangle half-extent calculation.
    pub(crate) fn center(self) -> Option<[f32; 2]> {
        if self.mode == AreaMode::Rectangle {
            let [left, top, right, bottom] = self.rectangle;
            self.has_rectangle.then_some([(right - left) * 0.5 + left, (bottom - top) * 0.5 + top])
        } else {
            self.has_point.then_some(self.point)
        }
    }

    /// The original editor gate's mode, rectangle, anchor and painting bits.
    pub(crate) fn flags(self) -> u32 {
        (self.mode == AreaMode::Rectangle) as u32
            | (self.has_rectangle as u32) << 1
            | (self.has_point as u32) << 2
            | (self.painting as u32) << 3
    }
}

/// The current paint action stays local to the UI thread.
#[derive(Debug, Default)]
pub struct AreaScreen {
    paint_action: Cell<usize>,
    model: SharedEditorModel,
}

impl AreaScreen {
    pub(crate) fn state(&self) -> TriggerArea {
        self.model.lock().trigger_area
    }

    pub(crate) fn new(model: SharedEditorModel) -> AreaScreen {
        model.lock().trigger_area = TriggerArea::default();
        AreaScreen { model, paint_action: Cell::new(0) }
    }

    pub fn destroy<H: SeplHost + ?Sized>(&self, h: &mut H) {
        // The form may already have freed the edge scroll action at this point.
        let paint = self.take_paint();
        if paint != 0 {
            call(h, EE_SCREENS_SEAR_OP_PAINT_RELEASE, paint, [0; 4], [0.0; 4]);
        }
    }

    fn take_paint(&self) -> usize {
        let paint = self.paint_action.take();
        if paint != 0 {
            self.model.lock().trigger_area.painting = false;
        }
        paint
    }

    /// End capture before invoking the host, which can re-enter the screen. An interrupted
    /// drag restores the window mouse bounds and edge scrolling without storing its geometry.
    fn end_paint<H: SeplHost + ?Sized>(&self, h: &mut H, commit: bool) {
        let paint = self.take_paint();
        if paint == 0 {
            return;
        }
        let rect = call(h, EE_SCREENS_SEAR_OP_PAINT_END, paint, [0; 4], [0.0; 4]).2;
        if commit {
            let mut model = self.model.lock();
            model.trigger_area.rectangle = rect;
            model.trigger_area.has_rectangle = true;
        }
    }

    fn highlight<H: SeplHost + ?Sized>(&self, h: &mut H, shown: bool) {
        op(h, EE_SCREENS_SEAR_OP_HIGHLIGHT, shown as i32);
    }

    fn paint_area<H: SeplHost + ?Sized>(&self, h: &mut H, r: [f32; 4]) {
        call(h, EE_SCREENS_SEAR_OP_PAINT_AREA, 0, [0; 4], r);
    }

    /// The label or the centre button shown: the button when the area has `has` (and is highlighted at `r`), the
    /// label otherwise; with `labels` false (the editor's UI hidden) the two left as they are.
    fn show_area<H: SeplHost + ?Sized>(&self, h: &mut H, has: Option<[f32; 4]>, labels: bool) {
        match has {
            Some(r) => {
                self.highlight(h, true);
                self.paint_area(h, r);
            }
            None => self.highlight(h, false),
        }
        if labels {
            self.model.lock().trigger_area.no_selection_visible = has.is_none();
        }
    }

    /// The slot `what` (`EE_SCREENS_SEAR_*`) with the sub-screen's selection `sel` and argument `a`.
    pub fn call<H: SeplHost + ?Sized>(&self, h: &mut H, what: u32, sel: i32, a: i32) {
        let area = sel.wrapping_add(2);
        let list = |h: &mut H, o: i32, k: i32| {
            call(h, EE_SCREENS_SEAR_OP_LIST, 0, [o, k, 0, 0], [0.0; 4]);
        };
        if matches!(
            what,
            EE_SCREENS_SEAR_DEACTIVATE | EE_SCREENS_SEAR_LOAD | EE_SCREENS_SEAR_DELETE | EE_SCREENS_SEAR_NEW
        ) {
            self.end_paint(h, false);
        }
        match what {
            EE_SCREENS_SEAR_SORT => list(h, EE_SCREENS_SEOB_SM_SORT, 0),
            EE_SCREENS_SEAR_UPDATE => self.update(h),
            EE_SCREENS_SEAR_MOVE_DOWN => list(h, EE_SCREENS_SEOB_SM_DOWN, area),
            EE_SCREENS_SEAR_MOVE_UP => list(h, EE_SCREENS_SEOB_SM_UP, area),
            EE_SCREENS_SEAR_DELETE => {
                list(h, EE_SCREENS_SEOB_SM_DELETE, area);
                self.highlight(h, false);
            }
            EE_SCREENS_SEAR_DEACTIVATE => self.highlight(h, false),
            EE_SCREENS_SEAR_DUPLICATE => list(h, EE_SCREENS_SEOB_SM_DUPLICATE, area),
            EE_SCREENS_SEAR_NEW => list(h, EE_SCREENS_SEOB_SM_NEW, 0),
            EE_SCREENS_SEAR_ACTIVATE => {
                op(h, EE_SCREENS_SEAR_OP_ACTIVATE, 0);
            }
            EE_SCREENS_SEAR_STORE => self.store(h, area),
            EE_SCREENS_SEAR_HIDE => self.model.lock().trigger_area.no_selection_visible = false,
            EE_SCREENS_SEAR_LOAD => self.load(h, area),
            EE_SCREENS_SEAR_SHOW => {
                let mut model = self.model.lock();
                let area = &mut model.trigger_area;
                area.no_selection_visible = !area.has_rectangle && !area.has_point;
            }
            EE_SCREENS_SEAR_SET_MODE => self.set_area_mode(h, AreaMode::from_index(a)),
            _ => {}
        }
    }

    /// `Store` (0x57d272): the area's name, text and select mode, then its rectangle and anchor if the screen
    /// has them.
    fn store<H: SeplHost + ?Sized>(&self, h: &mut H, area: i32) {
        let state = self.state();
        call(h, EE_SCREENS_SEAR_OP_STORE, 0, [area, state.mode as i32, 0, 0], [0.0; 4]);
        if state.has_rectangle {
            call(h, EE_SCREENS_SEAR_OP_SET_RECT, 0, [area, 0, 0, 0], state.rectangle);
        }
        if state.has_point {
            let p = state.point;
            call(h, EE_SCREENS_SEAR_OP_SET_ANCHOR, 0, [area, p[0] as i32, p[1] as i32, 0], [0.0; 4]);
        }
    }

    /// `Load` (0x57d41b): the area's texts and mode, its rectangle or anchor highlighted (or the label shown).
    fn load<H: SeplHost + ?Sized>(&self, h: &mut H, area: i32) {
        let (there, i, f) = call(h, EE_SCREENS_SEAR_OP_LOAD, 0, [area, 0, 0, 0], [0.0; 4]);
        if there == 0 {
            return;
        }
        let state = {
            let mut model = self.model.lock();
            let state = &mut model.trigger_area;
            state.mode = AreaMode::from_index(i[0]);
            state.rectangle = f;
            state.point = [i[1] as f32, i[2] as f32];
            state.has_rectangle = i[3] & 1 != 0;
            state.has_point = i[3] & 2 != 0;
            *state
        };
        let has =
            state.has_rectangle.then_some(state.rectangle).or_else(|| state.has_point.then(|| state.point_rect()));
        self.show_area(h, has, true);
        // Selecting the loaded mode used to fire the combo's selection callback after loading the geometry.
        // Keep the initial brush rectangle but highlight only a shape belonging to the active mode.
        self.set_area_mode(h, state.mode);
    }

    /// `SetAreaMode` (0x57d5c5): rectangle or point mode; the area drawn in that mode highlighted, the label or
    /// the button shown unless the editor's UI is hidden.
    pub fn set_area_mode<H: SeplHost + ?Sized>(&self, h: &mut H, mode: AreaMode) {
        if mode != AreaMode::Rectangle {
            self.end_paint(h, false);
        }
        self.model.lock().trigger_area.mode = mode;
        let state = self.state();
        let has = if mode == AreaMode::Rectangle {
            state.has_rectangle.then_some(state.rectangle)
        } else {
            state.has_point.then(|| state.point_rect())
        };
        let labels = !self.model.lock().ui_hidden;
        self.show_area(h, has, labels);
    }

    /// The tile under the point (`mouse`: the mouse's), else the ground point under it.
    fn tile<H: SeplHost + ?Sized>(&self, h: &mut H, mouse: bool, x: f32, y: f32) -> (bool, i32, i32) {
        let (picked, i, _) = call(h, EE_SCREENS_SEAR_OP_PICK, 0, [mouse as i32, 0, 0, 0], [x, y, 0.0, 0.0]);
        (picked != 0, i[1], i[2])
    }

    fn ground<H: SeplHost + ?Sized>(&self, h: &mut H, mouse: bool, x: f32, y: f32) -> (i32, i32) {
        let i = call(h, EE_SCREENS_SEAR_OP_GROUND, 0, [mouse as i32, 0, 0, 0], [x, y, 0.0, 0.0]).1;
        (i[1], i[2])
    }

    fn corner<H: SeplHost + ?Sized>(&self, h: &mut H, x: i32, y: i32) {
        call(h, EE_SCREENS_SEAR_OP_PAINT_CORNER, self.paint_action.get(), [x, y, 0, 0], [0.0; 4]);
    }

    /// `Update` (0x57d0eb): the painted rectangle's corner dragged to the tile under the mouse (or the ground point).
    pub fn update<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.state().mode != AreaMode::Rectangle || self.paint_action.get() == 0 {
            return;
        }
        if call(h, EE_SCREENS_SEAR_OP_IN_VIEW, 0, [1, 0, 0, 0], [0.0; 4]).0 == 0 {
            return;
        }
        let (picked, mut x, mut y) = self.tile(h, true, 0.0, 0.0);
        if !picked {
            (x, y) = self.ground(h, true, 0.0, 0.0);
        }
        self.corner(h, x, y);
    }

    /// `MouseMove` (0x57d6a9) at (`mx`, `my`): in rectangle mode the left button paints the rectangle (begun on a
    /// tile, its corner dragged while held, ended on release); in point mode its release on a tile sets the anchor.
    pub fn mouse_move<H: SeplHost + ?Sized>(&self, h: &mut H, mx: f32, my: f32) {
        if call(h, EE_SCREENS_SEAR_OP_IN_VIEW, 0, [0; 4], [mx, my, 0.0, 0.0]).0 == 0 {
            if self.paint_action.get() != 0 && op(h, EE_SCREENS_SEAR_OP_LBUTTON, 0) & 1 == 0 {
                self.end_paint(h, false);
                self.set_area_mode(h, AreaMode::Rectangle);
            }
            return;
        }
        let (picked, mut x, mut y) = self.tile(h, false, mx, my);
        let button = op(h, EE_SCREENS_SEAR_OP_LBUTTON, 0);
        if self.state().mode == AreaMode::Rectangle {
            if self.paint_action.get() != 0 {
                if button & 1 != 0 {
                    if !picked {
                        (x, y) = self.ground(h, false, mx, my);
                    }
                    self.corner(h, x, y);
                } else if button & 4 != 0 {
                    self.end_paint(h, true);
                } else if button & 2 == 0 {
                    self.end_paint(h, false);
                    self.set_area_mode(h, AreaMode::Rectangle);
                }
                return;
            }
            if button & 2 == 0 || !picked {
                return;
            }
            let mut out = 0usize;
            let (mut i, mut f) = ([x, y, 0, 0], [0.0f32; 4]);
            h.op(EE_SCREENS_SEAR_OP_PAINT_BEGIN, [&mut out as *mut usize as usize, 0, 0], &mut i, &mut f);
            self.paint_action.set(out);
            self.model.lock().trigger_area.painting = out != 0;
        } else {
            if button & 4 == 0 || !picked {
                return;
            }
            let point_rect = {
                let mut model = self.model.lock();
                model.trigger_area.has_point = true;
                model.trigger_area.point = [x as f32, y as f32];
                model.trigger_area.point_rect()
            };
            self.paint_area(h, point_rect);
        }
        self.highlight(h, true);
        if !self.model.lock().ui_hidden {
            self.model.lock().trigger_area.no_selection_visible = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host recording the ops: handles 1, 2, ... for the controls; a loaded area.
    #[derive(Default)]
    struct Rec {
        ops: Vec<(u32, usize, [i32; 4], [f32; 4])>,
        next: usize,
        select_mode: i32,
        button: i32,
        picked: bool,
    }

    impl SeplHost for Rec {
        fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
            self.ops.push((op, p[0], *i, *f));
            match op {
                EE_SCREENS_SEAR_OP_PAINT_BEGIN => {
                    self.next += 1;
                    // SAFETY: the makers pass their out handle in p0
                    unsafe { *(p[0] as *mut usize) = self.next };
                    0
                }
                EE_SCREENS_SEAR_OP_IN_VIEW => 1,
                EE_SCREENS_SEAR_OP_LBUTTON => self.button,
                EE_SCREENS_SEAR_OP_PICK => {
                    i[1] = 7;
                    i[2] = 9;
                    self.picked as i32
                }
                EE_SCREENS_SEAR_OP_GROUND => {
                    i[1] = 70;
                    i[2] = 90;
                    0
                }
                EE_SCREENS_SEAR_OP_PAINT_END => {
                    *f = [1.0, 2.0, 3.0, 4.0];
                    0
                }
                EE_SCREENS_SEAR_OP_LOAD => {
                    i[0] = self.select_mode;
                    *f = [10.0, 12.0, 20.0, 30.0];
                    i[1] = 5;
                    i[2] = 6;
                    i[3] = 2;
                    1
                }
                _ => 0,
            }
        }
    }

    fn screen() -> (Rec, AreaScreen) {
        (Rec::default(), AreaScreen::new(SharedEditorModel::default()))
    }

    #[test]
    fn model_center_defaults_to_none_and_follows_the_active_geometry() {
        let mut area = TriggerArea { mode: AreaMode::ContinentTile, ..TriggerArea::default() };
        assert_eq!(area.center(), None);
        area.point = [9.0, 12.0];
        area.has_point = true;
        area.rectangle = [-2.0, 8.0, 5.0, 11.0];
        area.has_rectangle = true;
        assert_eq!(area.center(), Some([9.0, 12.0]));
        area.mode = AreaMode::Rectangle;
        assert_eq!(area.center(), Some([1.5, 9.5]));
        assert_eq!(area.flags(), 7);
    }

    #[test]
    fn new_is_in_rectangle_mode_with_nothing_drawn() {
        let (_, s) = screen();
        assert_eq!(s.state().flags(), 1);
        assert_eq!(s.state().center(), None);
    }

    #[test]
    fn load_of_an_anchor_shows_the_button_and_highlights_the_point() {
        let (mut h, s) = screen();
        s.call(&mut h, EE_SCREENS_SEAR_LOAD, 1, 0);
        // the area's index is the selection + 2
        assert_eq!(h.ops[0].2[0], 3);
        assert_eq!(s.state().flags(), 1 | 4);
        assert!(h.ops.iter().any(|o| o.0 == EE_SCREENS_SEAR_OP_PAINT_AREA && o.3 == [5.0, 6.0, 5.0, 6.0]));
        let last_highlight = h.ops.iter().rev().find(|o| o.0 == EE_SCREENS_SEAR_OP_HIGHLIGHT).unwrap();
        assert_eq!(last_highlight.2[0], 0);
        assert!(s.state().no_selection_visible);
        // rectangle mode with no rectangle: no centre; point mode: the anchor
        assert_eq!(s.state().center(), None);
        s.call(&mut h, EE_SCREENS_SEAR_SET_MODE, 1, 1);
        assert_eq!(s.state().center(), Some([5.0, 6.0]));
    }

    #[test]
    fn point_mode_round_trips_without_reading_a_combo() {
        let (mut h, s) = screen();
        s.set_area_mode(&mut h, AreaMode::TownTile);
        h.ops.clear();
        s.call(&mut h, EE_SCREENS_SEAR_STORE, 0, 0);
        assert_eq!(h.ops, vec![(EE_SCREENS_SEAR_OP_STORE, 0, [2, 2, 0, 0], [0.0; 4])]);
        s.set_area_mode(&mut h, AreaMode::Rectangle);
        h.select_mode = 2;
        s.call(&mut h, EE_SCREENS_SEAR_LOAD, 0, 0);
        assert_eq!(s.state().center(), Some([5.0, 6.0]));
    }

    #[test]
    fn set_mode_with_the_ui_hidden_leaves_the_label_and_button() {
        let (mut h, s) = screen();
        s.model.lock().ui_hidden = true;
        s.set_area_mode(&mut h, AreaMode::TownTile);
        assert!(!s.state().no_selection_visible);
        assert!(h.ops.iter().any(|o| o.0 == EE_SCREENS_SEAR_OP_HIGHLIGHT && o.2[0] == 0));
    }

    #[test]
    fn painting_a_rectangle_begins_drags_and_ends() {
        let (mut h, s) = screen();
        h.picked = true;
        h.button = 2;
        s.mouse_move(&mut h, 100.0, 100.0);
        assert_eq!(s.paint_action.get(), 1);
        assert_eq!(s.state().flags(), 1 | 8);
        h.button = 1;
        h.picked = false;
        s.mouse_move(&mut h, 120.0, 110.0);
        assert!(h.ops.iter().any(|o| o.0 == EE_SCREENS_SEAR_OP_PAINT_CORNER && o.1 == 1 && o.2[..2] == [70, 90]));
        h.button = 4;
        s.mouse_move(&mut h, 120.0, 110.0);
        assert_eq!(s.state().flags(), 1 | 2);
        assert_eq!(s.state().rectangle, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(s.state().center(), Some([2.0, 3.0]));
        // store: the rectangle set on the selected area, no anchor
        h.ops.clear();
        s.call(&mut h, EE_SCREENS_SEAR_STORE, 0, 0);
        let ops: Vec<u32> = h.ops.iter().map(|o| o.0).collect();
        assert_eq!(ops, vec![EE_SCREENS_SEAR_OP_STORE, EE_SCREENS_SEAR_OP_SET_RECT]);
    }

    #[test]
    fn changing_page_or_mode_ends_a_drag_once_without_storing_the_preview() {
        for change in [
            EE_SCREENS_SEAR_DEACTIVATE,
            EE_SCREENS_SEAR_SET_MODE,
            EE_SCREENS_SEAR_LOAD,
            EE_SCREENS_SEAR_DELETE,
            EE_SCREENS_SEAR_NEW,
        ] {
            let (mut h, s) = screen();
            h.picked = true;
            h.button = 2;
            s.mouse_move(&mut h, 100., 100.);
            assert!(s.state().painting);
            s.call(&mut h, change, 0, 1);
            assert!(!s.state().painting);
            assert!(!s.state().has_rectangle);
            assert_eq!(s.paint_action.get(), 0);
            s.destroy(&mut h);
            assert_eq!(h.ops.iter().filter(|o| o.0 == EE_SCREENS_SEAR_OP_PAINT_END).count(), 1);
            assert!(!h.ops.iter().any(|o| o.0 == EE_SCREENS_SEAR_OP_PAINT_RELEASE));
        }
    }

    #[test]
    fn lost_button_restores_the_saved_rectangle() {
        let (mut h, s) = screen();
        let saved = [10., 20., 40., 50.];
        {
            let mut model = s.model.lock();
            model.trigger_area.rectangle = saved;
            model.trigger_area.has_rectangle = true;
        }
        h.picked = true;
        h.button = 2;
        s.mouse_move(&mut h, 100., 100.);
        h.button = 0;
        s.mouse_move(&mut h, 125., 120.);
        assert!(!s.state().painting);
        assert_eq!(s.state().rectangle, saved);
        assert!(h.ops.iter().any(|o| o.0 == EE_SCREENS_SEAR_OP_PAINT_AREA && o.3 == saved));
    }

    #[test]
    fn point_mode_sets_the_anchor_on_release_over_a_tile() {
        let (mut h, s) = screen();
        s.set_area_mode(&mut h, AreaMode::TownTile);
        h.button = 4;
        s.mouse_move(&mut h, 1.0, 1.0);
        assert_eq!(s.state().flags(), 0);
        h.picked = true;
        s.mouse_move(&mut h, 1.0, 1.0);
        assert_eq!(s.state().flags(), 4);
        assert_eq!(s.state().point, [7.0, 9.0]);
    }
}
