//! Scenario editor trigger pages. Iced renders the toolbar and chooses the page. The entry list and edit
//! controls are still shared with the five sub-screens for loading and storing the selected entry.
//!
//! A host call can come back into the tab (a sub-screen's store or load refreshes it, the editor's events call its
//! members). Read the selected screen from the editor model and release the lock before calling the host.

use crate::screens::editor_form::SharedEditorModel;

use crate::screens::editor_object::*;
use crate::screens::editor_players::*;
use crate::screens::scenario_editor::*;

// ---- the trigger tab's host ops (`ee_screenscpp_sets`)

/// -> the height of the font i0 (`EE_SCREENS_SEPL_FONT_*`).
pub const EE_SCREENS_SETS_OP_FONT_HEIGHT: u32 = 403;
/// The shell p0's sub-screen i0: its member i1 (`EE_SCREENS_SETS_SCREEN_*`; `MouseMove` at f0, f1).
pub const EE_SCREENS_SETS_OP_SCREEN: u32 = 404;
/// The shell p0's sub-screen i0's selection -> it; i1 -> whether it has one.
pub const EE_SCREENS_SETS_OP_SELECTION: u32 = 405;
/// The shell p0's sub-screen i0's selection set to i1 (unless negative), whether it has one to i2 (unless negative).
pub const EE_SCREENS_SETS_OP_SET_SELECTION: u32 = 406;
/// The list p0 filled with the names of the shell p1's sub-screen i0 (`GetNames`, `AppendStringArray`).
pub const EE_SCREENS_SETS_OP_NAMES: u32 = 407;
/// Leaving (i0 = 0) or entering (1) the tab: the hide-UI box, the game view, the camera flags, the mini map's view,
/// the manager redrawn and the current form's controls dirty (entering: the hide-UI event's views set, the box
/// checked, the tab's group 14 enabled by id).
pub const EE_SCREENS_SETS_OP_VIEW: u32 = 408;
/// The shell p0's panel background drawn where it overlaps the rectangle p1, unless the editor's UI is hidden.
pub const EE_SCREENS_SETS_OP_DRAW: u32 = 409;
/// -> the scenario's show debug ids flag.
pub const EE_SCREENS_SETS_OP_DEBUG_IDS: u32 = 410;
/// The list p0's selection -> it, -1 for none / its line count / the line i0 selected (i1: notify, i2: scroll).
pub const EE_SCREENS_SETS_OP_LIST_SELECTION: u32 = 411;
pub const EE_SCREENS_SETS_OP_LIST_COUNT: u32 = 412;
pub const EE_SCREENS_SETS_OP_LIST_SELECT: u32 = 413;
/// The edit box p0's caret put after its text.
pub const EE_SCREENS_SETS_OP_CARET_END: u32 = 414;
/// The UI manager redrawn.
pub const EE_SCREENS_SETS_OP_REDRAW: u32 = 415;
/// The writing-back flag (`gB4C3220`) set to i0.
pub const EE_SCREENS_SETS_OP_STORING: u32 = 416;
/// The form's control group i0 enabled (i1 = 1) or disabled (the form of the control p0).
pub const EE_SCREENS_SETS_OP_GROUP: u32 = 417;

/// The sub-screens' members (`EESETSBaseObject`'s slots).
pub const EE_SCREENS_SETS_SCREEN_SORT: i32 = 0;
pub const EE_SCREENS_SETS_SCREEN_MOVE_DOWN: i32 = 1;
pub const EE_SCREENS_SETS_SCREEN_DELETE: i32 = 2;
pub const EE_SCREENS_SETS_SCREEN_DEACTIVATE: i32 = 3;
pub const EE_SCREENS_SETS_SCREEN_DUPLICATE: i32 = 4;
pub const EE_SCREENS_SETS_SCREEN_ACTIVATE: i32 = 5;
pub const EE_SCREENS_SETS_SCREEN_STORE: i32 = 6;
pub const EE_SCREENS_SETS_SCREEN_HIDE: i32 = 7;
pub const EE_SCREENS_SETS_SCREEN_LOAD: i32 = 8;
pub const EE_SCREENS_SETS_SCREEN_MOVE_UP: i32 = 9;
pub const EE_SCREENS_SETS_SCREEN_NEW: i32 = 10;
pub const EE_SCREENS_SETS_SCREEN_SHOW: i32 = 11;
pub const EE_SCREENS_SETS_SCREEN_UPDATE: i32 = 12;
pub const EE_SCREENS_SETS_SCREEN_UPDATE_KEYS: i32 = 13;
pub const EE_SCREENS_SETS_SCREEN_MOUSE_MOVE: i32 = 14;
pub const EE_SCREENS_SETS_SCREEN_REFRESH: i32 = 15;

/// The sub-tabs' control ids (`kSETriggerTabTrigger`..), the sub-screens' first control group (9: the trigger).
pub const EE_SCREENS_SETS_TAB_FIRST: u32 = 0x7d0;
const GROUP_FIRST: i32 = 9;
/// Each sub-screen's control group (`kEntityGroup*`: the trigger 9, the condition 12, the effect 13, the object 10,
/// the area 11).
pub const EE_SCREENS_SETS_GROUPS: [i32; 5] = [9, 12, 13, 10, 11];
/// The tab's own control group.
const GROUP: u32 = 14;

/// Language resource IDs (New, Duplicate, Delete, Name are consecutive).
pub const EE_SCREENS_SETS_IDS_NEW: u32 = 30304;
pub const EE_SCREENS_SETS_IDS_DESCRIPTION: u32 = 30376;

/// The shared maker's flag: the control hidden before it is added to its groups.
pub const EE_SCREENS_SEPL_HIDE: u32 = 16;
/// The shared maker's unit list kind (`EE_SCREENS_SEPL_UNIT_LIST`'s extra 0): a plain `UILBString`.
pub const EE_SCREENS_SEPL_LIST_PLAIN: i32 = 3;

/// The trigger tab (`EESETriggerScreen`).
#[derive(Debug, Default)]
pub struct TriggerTab {
    /// the C++ shell (its sub-screens and panel rectangle)
    pub shell: usize,
    pub list: usize,
    pub name_edit: usize,
    pub text_edit: usize,
    model: SharedEditorModel,
}

fn op<H: SeplHost + ?Sized>(h: &mut H, op: u32, p: [usize; 3], ints: [i32; 4], floats: [f32; 4]) -> i32 {
    let (mut i, mut f) = (ints, floats);
    h.op(op, p, &mut i, &mut f)
}

/// State shared by the entry toolbar on the five trigger pages.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TriggerToolbar {
    pub show_debug_ids: bool,
    pub alpha_sort_visible: bool,
    pub description_visible: bool,
}

impl TriggerTab {
    pub(crate) fn screen(&self) -> i32 {
        self.model.lock().trigger_screen.unwrap_or(0) as i32
    }

    pub(crate) fn group(&self) -> i32 {
        self.model.lock().trigger_screen.map_or(0, |index| EE_SCREENS_SETS_GROUPS[index])
    }

    /// The entry list and text boxes remain on the form while the sub-screens load and store through them.
    /// Iced owns the tabs, labels and toolbar. Reserve their old indices for the later controls.
    pub(crate) fn new<H: SeplHost + ?Sized>(
        h: &mut H,
        shell: usize,
        form: usize,
        index: &mut u32,
        model: SharedEditorModel,
    ) -> TriggerTab {
        let mut t = TriggerTab { shell, model, ..TriggerTab::default() };
        let mut m = Maker { h, form, index: *index };
        t.list = m.make(
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_UNIT_LIST, 0x7da, 4.0, 480.0, 300.0, 105.0)
                .font(EE_SCREENS_SEPL_FONT_530)
                .flags(EE_SCREENS_SEPL_FG)
                .bg(YELLOW_BG)
                .bg2(YELLOW_BG)
                .group(GROUP)
                .extra([EE_SCREENS_SEPL_LIST_PLAIN, 0, 0, 0]),
        );
        screen_event(m.h, t.list, EE_SCREENS_SE_SELECT_ENTRY, EE_SCREENS_SEPL_ON_SELECTION);
        m.index += 5 + 3 + 3 + 1 + 1;
        let h530 =
            op(m.h, EE_SCREENS_SETS_OP_FONT_HEIGHT, [0; 3], [EE_SCREENS_SEPL_FONT_530 as i32, 0, 0, 0], [0.0; 4]);
        t.name_edit = m.make(
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_EDIT, 0x7db, 329.0, 480.0, 250.0, h530 as f32 + 6.0)
                .font(EE_SCREENS_SEPL_FONT_530)
                .flags(EE_SCREENS_SEPL_FG)
                .bg(YELLOW_BG)
                .group(GROUP)
                .extra([0x1c, 0, 0, 0]),
        );
        screen_event(m.h, t.name_edit, EE_SCREENS_SE_SELECT_NAME, EE_SCREENS_SEPL_ON_ENTER);
        m.index += 1;
        let label_height =
            op(m.h, EE_SCREENS_SETS_OP_FONT_HEIGHT, [0; 3], [EE_SCREENS_SEPL_FONT_SCREEN as i32, 0, 0, 0], [0.0; 4]);
        let y = 458.0 + (label_height as f32 - 1.0) + 5.0;
        t.text_edit = m.make(
            EeScreensSeplCtl::new(EE_SCREENS_SEPL_EDIT, 0x963, 589.0, y, 220.0, 98.0)
                .font(EE_SCREENS_SEPL_FONT_530)
                .flags(EE_SCREENS_SEPL_FG | EE_SCREENS_SEPL_HIDE)
                .bg(YELLOW_BG)
                .group(GROUP)
                .extra([6, 0, 1, 0]),
        );
        *index = m.index;
        t
    }

    /// The constructor's end, after the sub-screens: their groups disabled, the trigger sub-screen open.
    pub fn finish<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.hide_groups(h);
        self.model.lock().trigger_screen = Some(0);
    }

    /// The destructor (the shell deletes the sub-screens between the tabs and the name box: `delete_screens`).
    pub fn destroy_first<H: SeplHost + ?Sized>(&self, h: &mut H) {
        delete(h, self.list);
    }

    /// The destructor's rest, after the sub-screens.
    pub fn destroy_rest<H: SeplHost + ?Sized>(&self, h: &mut H) {
        for c in [self.name_edit, self.text_edit] {
            delete(h, c);
        }
    }

    fn screen_call<H: SeplHost + ?Sized>(&self, h: &mut H, what: i32) {
        op(h, EE_SCREENS_SETS_OP_SCREEN, [self.shell, 0, 0], [self.screen(), what, 0, 0], [0.0; 4]);
    }

    /// The open sub-screen's selection and whether it has one.
    fn selection_of<H: SeplHost + ?Sized>(&self, h: &mut H) -> (u32, bool) {
        let (mut i, mut f) = ([self.screen(), 0, 0, 0], [0.0f32; 4]);
        let s = h.op(EE_SCREENS_SETS_OP_SELECTION, [self.shell, 0, 0], &mut i, &mut f);
        (s as u32, i[1] != 0)
    }

    fn set_selection<H: SeplHost + ?Sized>(&self, h: &mut H, selection: Option<u32>, has: Option<bool>) {
        let s = selection.map_or(-1, |s| s as i32);
        let b = has.map_or(-1, |b| b as i32);
        op(h, EE_SCREENS_SETS_OP_SET_SELECTION, [self.shell, 0, 0], [self.screen(), s, b, 0], [0.0; 4]);
    }

    fn list_selection<H: SeplHost + ?Sized>(&self, h: &mut H) -> Option<u32> {
        let s = op(h, EE_SCREENS_SETS_OP_LIST_SELECTION, [self.list, 0, 0], [0; 4], [0.0; 4]);
        (s >= 0).then_some(s as u32)
    }

    fn line_count<H: SeplHost + ?Sized>(&self, h: &mut H) -> u32 {
        op(h, EE_SCREENS_SETS_OP_LIST_COUNT, [self.list, 0, 0], [0; 4], [0.0; 4]) as u32
    }

    fn select_line<H: SeplHost + ?Sized>(&self, h: &mut H, line: u32, scroll: bool) {
        op(h, EE_SCREENS_SETS_OP_LIST_SELECT, [self.list, 0, 0], [line as i32, 0, scroll as i32, 0], [0.0; 4]);
    }

    fn group_on<H: SeplHost + ?Sized>(&self, h: &mut H, control: usize, group: i32, enable: bool) {
        op(h, EE_SCREENS_SETS_OP_GROUP, [control, 0, 0], [group, enable as i32, 0, 0], [0.0; 4]);
    }

    /// `AlphaSort`: with a selection, the entries sorted and the first one selected.
    pub fn alpha_sort<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.list_selection(h).is_none() {
            return;
        }
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_SORT);
        self.set_selection(h, Some(0), None);
        self.fill_list(h);
        self.select_line(h, 0, true);
        self.show_selection(h);
    }

    /// `SelectEntry`: the open entry stored and the list's selected one loaded (the last one without a selection).
    pub fn select_entry<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let line = match self.list_selection(h) {
            Some(s) => s,
            None => {
                let count = self.line_count(h);
                if count == 0 {
                    self.set_selection(h, Some(0), Some(false));
                    return;
                }
                count - 1
            }
        };
        self.store_entry(h);
        self.set_selection(h, Some(line), None);
        self.fill_list(h);
        self.select_line(h, line, false);
        self.show_selection(h);
    }

    /// `Leave`: the hide-UI box hidden, the full game view, the sub-screens' groups disabled, the open entry stored,
    /// the sub-screen deactivated.
    pub fn leave<H: SeplHost + ?Sized>(&self, h: &mut H) {
        op(h, EE_SCREENS_SETS_OP_VIEW, [self.list, 0, 0], [0; 4], [0.0; 4]);
        self.hide_groups(h);
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_DEACTIVATE);
    }

    /// `Update`: the open sub-screen's.
    pub fn update<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_UPDATE);
    }

    /// `DecPriority`: the selected entry one place down, still selected.
    pub fn dec_priority<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let Some(s) = self.list_selection(h) else { return };
        if s >= self.line_count(h).wrapping_sub(1) {
            return;
        }
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_MOVE_DOWN);
        self.set_selection(h, Some(s + 1), None);
        self.fill_list(h);
        self.select_line(h, s + 1, true);
        self.show_selection(h);
    }

    /// `DeleteEntry`: the selected entry deleted, the entry now in its place selected (or the last one).
    pub fn delete_entry<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let Some(s) = self.list_selection(h) else { return };
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_DELETE);
        self.fill_list(h);
        self.set_selection(h, None, Some(false));
        let count = self.line_count(h);
        let line = if s < count { s } else { count.wrapping_sub(1) };
        self.select_line(h, line, true);
        self.show_selection(h);
    }

    /// `Draw`: the panel's background behind the tab (the rectangle `area`).
    pub fn draw<H: SeplHost + ?Sized>(&self, h: &mut H, area: usize) {
        op(h, EE_SCREENS_SETS_OP_DRAW, [self.shell, area, 0], [0; 4], [0.0; 4]);
    }

    /// `DuplicateEntry`: the selected entry copied, the copy at the end selected.
    pub fn duplicate_entry<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.list_selection(h).is_none() {
            return;
        }
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_DUPLICATE);
        self.fill_list(h);
        let line = self.line_count(h).wrapping_sub(1);
        self.select_line(h, line, true);
        self.show_selection(h);
    }

    /// `ShowTab`: the sub-screen of the tab button `id` opened: the open entry stored, the list refilled, the
    /// sub-screen's entry selected again (the last one when out of range), the sub-screen activated.
    pub fn show_tab<H: SeplHost + ?Sized>(&self, h: &mut H, id: u32) {
        self.store_entry(h);
        self.group_on(h, self.list, self.group(), false);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_DEACTIVATE);
        self.hide_text(h);
        let k = id.wrapping_sub(EE_SCREENS_SETS_TAB_FIRST);
        if k < 5 {
            self.model.lock().trigger_screen = Some(k as usize);
        }
        self.fill_list(h);
        let (s, has) = self.selection_of(h);
        let count = self.line_count(h);
        if has && count > s {
            self.select_line(h, s, true);
        } else if count > 0 {
            self.set_selection(h, Some(count - 1), None);
            self.select_line(h, count - 1, true);
        } else {
            self.set_selection(h, None, Some(false));
            self.set_selection(h, Some(0), None);
        }
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_ACTIVATE);
        self.show_selection(h);
        op(h, EE_SCREENS_SETS_OP_REDRAW, [0; 3], [0; 4], [0.0; 4]);
    }

    /// `StoreEntry`: the controls written back into the open entry when there is one (the writing-back flag set).
    pub fn store_entry<H: SeplHost + ?Sized>(&self, h: &mut H) {
        op(h, EE_SCREENS_SETS_OP_STORING, [0; 3], [1, 0, 0, 0], [0.0; 4]);
        if self.selection_of(h).1 {
            self.screen_call(h, EE_SCREENS_SETS_SCREEN_STORE);
        }
    }

    /// `Disable`: the tab's group disabled, the sub-screen's controls hidden.
    pub fn disable<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.group_on(h, self.name_edit, GROUP as i32, false);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_HIDE);
    }

    /// `HideText` / `ShowText`: the description's box and label.
    pub fn hide_text<H: SeplHost + ?Sized>(&self, h: &mut H) {
        display(h, self.text_edit, false);
        self.model.lock().trigger_toolbar.description_visible = false;
    }

    pub fn show_text<H: SeplHost + ?Sized>(&self, h: &mut H) {
        display(h, self.text_edit, true);
        self.model.lock().trigger_toolbar.description_visible = true;
    }

    /// `HideAlphaSort` / `ShowAlphaSort`.
    pub fn show_alpha_sort(&self, show: bool) {
        self.model.lock().trigger_toolbar.alpha_sort_visible = show;
    }

    /// `ShowSelection`: the list's selected entry loaded and the name, duplicate and delete controls shown; without
    /// a selection they and the description are hidden.
    pub fn show_selection<H: SeplHost + ?Sized>(&self, h: &mut H) {
        op(h, EE_SCREENS_SETS_OP_STORING, [0; 3], [0; 4], [0.0; 4]);
        let ids = op(h, EE_SCREENS_SETS_OP_DEBUG_IDS, [0; 3], [0; 4], [0.0; 4]) != 0;
        self.model.lock().trigger_toolbar.show_debug_ids = ids;
        let shown = self.list_selection(h);
        if let Some(s) = shown {
            self.set_selection(h, Some(s), Some(true));
        } else {
            self.set_selection(h, None, Some(false));
        }
        self.group_on(h, self.name_edit, self.group(), shown.is_some());
        display(h, self.name_edit, shown.is_some());
        if shown.is_some() {
            self.screen_call(h, EE_SCREENS_SETS_SCREEN_LOAD);
        } else {
            self.hide_text(h);
        }
    }

    /// `IncPriority`: the selected entry one place up, still selected.
    pub fn inc_priority<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let Some(s) = self.list_selection(h) else { return };
        if s == 0 {
            return;
        }
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_MOVE_UP);
        self.set_selection(h, Some(s - 1), None);
        self.fill_list(h);
        self.select_line(h, s - 1, true);
        self.show_selection(h);
    }

    /// `HideGroups`: the five sub-screens' groups (9..13) disabled.
    pub fn hide_groups<H: SeplHost + ?Sized>(&self, h: &mut H) {
        for g in GROUP_FIRST..GROUP_FIRST + 5 {
            self.group_on(h, self.list, g, false);
        }
    }

    /// `NewEntry`: the open entry stored, a new one added and selected.
    pub fn new_entry<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.store_entry(h);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_NEW);
        self.fill_list(h);
        let line = self.line_count(h).wrapping_sub(1);
        self.select_line(h, line, true);
        self.show_selection(h);
    }

    /// `Enter`: the game view above the panel, the hide-UI box shown and checked, the list refilled, the
    /// sub-screen's entry selected again when still valid, the sub-screen activated.
    pub fn enter<H: SeplHost + ?Sized>(&self, h: &mut H) {
        op(h, EE_SCREENS_SETS_OP_VIEW, [self.list, 0, 0], [1, 0, 0, 0], [0.0; 4]);
        self.group_on(h, self.list, self.group(), true);
        self.fill_list(h);
        let (s, has) = self.selection_of(h);
        if has {
            if s < self.line_count(h) {
                self.select_line(h, s, true);
            } else {
                self.set_selection(h, None, Some(false));
            }
        }
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_ACTIVATE);
    }

    /// `SelectName`: after Enter in the name box, the entry stored and shown, the list refilled, the caret at the
    /// end of the name.
    pub fn select_name<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let Some(s) = self.list_selection(h) else { return };
        self.store_entry(h);
        self.show_selection(h);
        self.fill_list(h);
        self.select_line(h, s, false);
        op(h, EE_SCREENS_SETS_OP_CARET_END, [self.name_edit, 0, 0], [0; 4], [0.0; 4]);
    }

    /// `FillList`: the list refilled from the open sub-screen; its group enabled only with entries.
    pub fn fill_list<H: SeplHost + ?Sized>(&self, h: &mut H) {
        call(h, EE_SCREENS_SEPL_OP_LIST_CLEAR, [self.list, 0, 0], [0; 4]);
        self.set_selection(h, None, Some(false));
        op(h, EE_SCREENS_SETS_OP_NAMES, [self.list, self.shell, 0], [self.screen(), 0, 0, 0], [0.0; 4]);
        let any = self.line_count(h) > 0;
        self.group_on(h, self.list, self.group(), any);
        if any {
            self.set_selection(h, None, Some(true));
        }
    }

    /// `Enable`: the tab's group enabled, the sub-screen's controls shown.
    pub fn enable<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.group_on(h, self.name_edit, GROUP as i32, true);
        self.screen_call(h, EE_SCREENS_SETS_SCREEN_SHOW);
    }

    /// `UpdateKeys`, `MouseMove`, `RefreshScreen`: the open sub-screen's, when it has a selection.
    pub fn when_selected<H: SeplHost + ?Sized>(&self, h: &mut H, what: i32, x: f32, y: f32) {
        if self.selection_of(h).1 {
            op(h, EE_SCREENS_SETS_OP_SCREEN, [self.shell, 0, 0], [self.screen(), what, 0, 0], [x, y, 0.0, 0.0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A recording host: the list's lines and selection, the sub-screens' selections, the calls.
    #[derive(Default)]
    struct Rec {
        made: Vec<EeScreensSeplCtl>,
        debug_ids: bool,
        lines: u32,
        selected: Option<u32>,
        screens: [(u32, bool); 5],
        names: [u32; 5],
        mode: HashMap<usize, i32>,
        log: Vec<(u32, [i32; 4])>,
    }

    impl SeplHost for Rec {
        fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], _f: &mut [f32; 4]) -> i32 {
            let out = |v: usize| unsafe { *(p[0] as *mut usize) = v };
            match op {
                EE_SCREENS_SEPL_OP_MAKE => {
                    let c = unsafe { *(p[1] as *const EeScreensSeplCtl) };
                    self.made.push(c);
                    out(self.made.len());
                    return 0;
                }
                EE_SCREENS_SETS_OP_DEBUG_IDS => return self.debug_ids as i32,
                EE_SCREENS_SEPL_OP_SET_DISPLAY => {
                    self.mode.insert(p[0], i[0]);
                }
                EE_SCREENS_SETS_OP_FONT_HEIGHT => return 11,
                EE_SCREENS_SETS_OP_LIST_SELECTION => return self.selected.map_or(-1, |s| s as i32),
                EE_SCREENS_SETS_OP_LIST_COUNT => return self.lines as i32,
                EE_SCREENS_SETS_OP_LIST_SELECT => {
                    if (i[0] as u32) < self.lines {
                        self.selected = Some(i[0] as u32);
                    }
                }
                EE_SCREENS_SEPL_OP_LIST_CLEAR => {
                    self.lines = 0;
                    self.selected = None;
                }
                EE_SCREENS_SETS_OP_NAMES => self.lines = self.names[i[0] as usize],
                EE_SCREENS_SETS_OP_SELECTION => {
                    let (s, b) = self.screens[i[0] as usize];
                    i[1] = b as i32;
                    return s as i32;
                }
                EE_SCREENS_SETS_OP_SET_SELECTION => {
                    let e = &mut self.screens[i[0] as usize];
                    if i[1] >= 0 {
                        e.0 = i[1] as u32;
                    }
                    if i[2] >= 0 {
                        e.1 = i[2] != 0;
                    }
                }
                EE_SCREENS_SETS_OP_SCREEN => match i[1] {
                    EE_SCREENS_SETS_SCREEN_NEW | EE_SCREENS_SETS_SCREEN_DUPLICATE => self.names[i[0] as usize] += 1,
                    EE_SCREENS_SETS_SCREEN_DELETE => self.names[i[0] as usize] -= 1,
                    _ => {}
                },
                _ => {}
            }
            self.log.push((op, *i));
            0
        }
    }

    fn screen_calls(r: &Rec) -> Vec<i32> {
        r.log.iter().filter(|(o, _)| *o == EE_SCREENS_SETS_OP_SCREEN).map(|(_, i)| i[1]).collect()
    }

    fn tab(r: &mut Rec) -> TriggerTab {
        let mut index = 100;
        let t = TriggerTab::new(r, 7, 8, &mut index, SharedEditorModel::default());
        t.finish(r);
        t
    }

    #[test]
    fn the_constructor_makes_the_controls_at_their_indexes() {
        let mut r = Rec::default();
        let mut index = 100;
        let t = TriggerTab::new(&mut r, 7, 8, &mut index, SharedEditorModel::default());
        assert_eq!(index, 100 + 1 + 5 + 3 + 3 + 1 + 4);
        let ids: Vec<(u32, u32)> = r.made.iter().map(|c| (c.id, c.index)).collect();
        assert_eq!(ids, [(0x7da, 100), (0x7db, 114), (0x963, 116)]);
        assert_eq!(r.made[1].h, 17.0);
        assert!(r.made[2].flags & EE_SCREENS_SEPL_HIDE != 0 && r.made[2].extra[2] == 1);
        assert_eq!(r.made[2].y, 473.0);
        t.finish(&mut r);
        assert_eq!((t.screen(), t.group()), (0, 9));
    }

    #[test]
    fn toolbar_tracks_sort_description_and_debug_ids_without_widgets() {
        let mut host = Rec { debug_ids: true, ..Rec::default() };
        let tab = tab(&mut host);
        tab.new_entry(&mut host);
        tab.show_alpha_sort(true);
        tab.show_text(&mut host);
        assert_eq!(
            tab.model.lock().trigger_toolbar,
            TriggerToolbar { alpha_sort_visible: true, description_visible: true, show_debug_ids: true }
        );
        tab.show_alpha_sort(false);
        host.debug_ids = false;
        tab.delete_entry(&mut host);
        assert_eq!(tab.model.lock().trigger_toolbar, TriggerToolbar::default());
    }

    #[test]
    fn new_duplicate_and_delete_keep_the_selection_in_range() {
        let mut r = Rec::default();
        let t = tab(&mut r);
        t.new_entry(&mut r);
        t.new_entry(&mut r);
        assert_eq!((r.lines, r.selected), (2, Some(1)));
        assert_eq!(r.screens[0], (1, true));
        t.duplicate_entry(&mut r);
        assert_eq!(r.selected, Some(2));
        t.delete_entry(&mut r);
        assert_eq!((r.lines, r.selected), (2, Some(1)));
        r.selected = Some(0);
        t.delete_entry(&mut r);
        assert_eq!((r.lines, r.selected), (1, Some(0)));
        // the description hidden with no selection
        t.delete_entry(&mut r);
        assert_eq!(r.lines, 0);
        assert_eq!(r.mode[&t.text_edit], EE_SCREENS_SEPL_HIDDEN);
        assert!(!t.model.lock().trigger_toolbar.description_visible);
    }

    #[test]
    fn priorities_move_within_the_list() {
        let mut r = Rec::default();
        let t = tab(&mut r);
        for _ in 0..3 {
            t.new_entry(&mut r);
        }
        r.log.clear();
        t.dec_priority(&mut r);
        assert!(screen_calls(&r).is_empty());
        r.selected = Some(0);
        t.inc_priority(&mut r);
        assert!(screen_calls(&r).is_empty());
        t.dec_priority(&mut r);
        assert_eq!(
            screen_calls(&r),
            [EE_SCREENS_SETS_SCREEN_STORE, EE_SCREENS_SETS_SCREEN_MOVE_DOWN, EE_SCREENS_SETS_SCREEN_LOAD]
        );
        assert_eq!(r.selected, Some(1));
        t.inc_priority(&mut r);
        assert_eq!(r.selected, Some(0));
    }

    #[test]
    fn all_trigger_pages_share_one_screen_with_the_editor() {
        let model = SharedEditorModel::default();
        let mut host = Rec::default();
        let mut index = 100;
        let tab = TriggerTab::new(&mut host, 7, 8, &mut index, model.clone());
        assert_eq!(model.lock().trigger_screen, None);
        tab.finish(&mut host);
        for (index, group) in EE_SCREENS_SETS_GROUPS.into_iter().enumerate() {
            tab.show_tab(&mut host, EE_SCREENS_SETS_TAB_FIRST + index as u32);
            assert_eq!(model.lock().trigger_screen, Some(index));
            assert_eq!(tab.group(), group);
        }
        tab.show_tab(&mut host, EE_SCREENS_SETS_TAB_FIRST - 1);
        assert_eq!(model.lock().trigger_screen, Some(4));
    }

    #[test]
    fn show_tab_switches_screens_and_groups() {
        let mut r = Rec::default();
        let t = tab(&mut r);
        r.names[2] = 3;
        r.screens[2] = (7, true);
        r.log.clear();
        t.show_tab(&mut r, EE_SCREENS_SETS_TAB_FIRST + 2);
        assert_eq!((t.screen(), t.group()), (2, 13));
        // out of range: the last entry
        assert_eq!(r.selected, Some(2));
        assert_eq!(r.screens[2], (2, true));
        let groups: Vec<[i32; 4]> =
            r.log.iter().filter(|(o, _)| *o == EE_SCREENS_SETS_OP_GROUP).map(|(_, i)| *i).collect();
        assert_eq!(groups[0], [9, 0, 0, 0]);
        // an empty sub-screen
        t.show_tab(&mut r, EE_SCREENS_SETS_TAB_FIRST + 4);
        assert_eq!(r.screens[4], (0, false));
        assert_eq!(r.selected, None);
    }

    #[test]
    fn select_entry_without_selection_takes_the_last_or_clears() {
        let mut r = Rec::default();
        let t = tab(&mut r);
        t.select_entry(&mut r);
        assert_eq!(r.screens[0], (0, false));
        r.names[0] = 2;
        t.fill_list(&mut r);
        t.select_entry(&mut r);
        assert_eq!(r.selected, Some(1));
        assert_eq!(r.screens[0], (1, true));
    }
}
