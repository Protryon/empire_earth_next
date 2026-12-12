//! The scenario editor's trigger object screen (`EESETSObject`). The shared model owns the mode,
//! numeric fields, filters and fixed choices. The unit list, selection tool and dynamic combos
//! still use the editor's control host. Store and load translate between the UI and the scenario
//! entry, including generated names and the selected unit IDs.
//!
//! Selection callbacks may re-enter the screen, so release any model lock or borrow of
//! the selected unit IDs before calling the host.

use crate::screens::editor_form::SharedEditorModel;
use crate::screens::editor_players::*;
use crate::screens::scenario_editor::EE_SCREENS_SE_OBJECT_UNIT_SELECT;
use core::cell::RefCell;

// ---- the object screen's host ops (`ee_screenscpp_seob`)

/// The selection tool: p0 -> three handles (the click, the lasso, the `EESEUICTriggerSelectUnits` made at the
/// index i0 on the form p2, added to group 0).
pub const EE_SCREENS_SEOB_OP_SELECT_UNITS: u32 = 100;
/// The click p0 and the lasso p1 released (`Dereference`).
pub const EE_SCREENS_SEOB_OP_RELEASE: u32 = 101;
/// -> the unit set manager's size / whether its set i0 is listed in the editor.
pub const EE_SCREENS_SEOB_OP_UNIT_SET_COUNT: u32 = 102;
pub const EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN: u32 = 103;
/// The class list: the scenario-selectable unit classes (no projectile or missile) after class 0, sorted by name
/// (the original's `std::sort` and comparator), into the buffer p0 of i0 entries -> their count.
pub const EE_SCREENS_SEOB_OP_UNIT_TYPES: u32 = 104;
/// The combo box p0 emptied, then "Any Class" and the names of the classes p1[1..i0].
pub const EE_SCREENS_SEOB_OP_CLASS_NAMES: u32 = 105;
/// The scenario objects' list: i0 the operation (`EE_SCREENS_SEOB_SM_*`) on the entry i1.
pub const EE_SCREENS_SEOB_OP_SM: u32 = 107;
/// The editor's unit selection cleared (the form of the control p0).
pub const EE_SCREENS_SEOB_OP_CLEAR_SELECTION: u32 = 108;
/// -> the player tab's player count (the form of the control p0).
pub const EE_SCREENS_SEOB_OP_PLAYER_COUNT: u32 = 109;
/// The trigger screen's description hidden and its alphabetical sort shown.
pub const EE_SCREENS_SEOB_OP_TRIGGER_TEXT: u32 = 110;
/// The scenario's names i0 (`EE_SCREENS_SEOB_NAMES_*`) appended to the combo boxes p0 and p1 (p1 may be none).
pub const EE_SCREENS_SEOB_OP_APPEND_NAMES: u32 = 112;
/// The scenario object i0 (1 from the first): its field i1 (`EE_SCREENS_SEOB_F_*`) -> / set to i2.
pub const EE_SCREENS_SEOB_OP_OBJ_GET: u32 = 114;
pub const EE_SCREENS_SEOB_OP_OBJ_SET: u32 = 115;
/// The scenario object i0 named from the trigger screen's name / given the units p0[..i1] / -> whether it exists.
pub const EE_SCREENS_SEOB_OP_OBJ_NAME_FROM_SCREEN: u32 = 116;
pub const EE_SCREENS_SEOB_OP_OBJ_SET_UNITS: u32 = 117;
pub const EE_SCREENS_SEOB_OP_OBJ_EXISTS: u32 = 118;
/// The trigger screen's name box set to the scenario object i0's name.
pub const EE_SCREENS_SEOB_OP_NAME_TO_EDIT: u32 = 119;
/// The scenario object i0's existing units selected in the editor (the form of the control p0).
pub const EE_SCREENS_SEOB_OP_SELECT_OBJECT_UNITS: u32 = 120;
/// The unit list p0 refilled with the names of the editor's selected units (the form p1) -> their count.
pub const EE_SCREENS_SEOB_OP_UNIT_LIST_FILL: u32 = 123;
/// -> the editor's (the form p0) selected unit i0's id / the number of selected units.
pub const EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID: u32 = 124;
pub const EE_SCREENS_SEOB_OP_SELECTED_COUNT: u32 = 125;
/// A text (`EE_SCREENS_SEOB_TEXT_*` i0 with i1, the control p1) into the buffer p0 of i2 bytes -> its length
/// (the whole length even when longer than the buffer; -1 for none).
pub const EE_SCREENS_SEOB_OP_TEXT: u32 = 126;
/// The scenario object i0 named the bytes p0[..i1] (`SetName`), the trigger screen's name box set to it.
pub const EE_SCREENS_SEOB_OP_OBJ_SET_NAME: u32 = 127;
/// -> whether the game view holds the point (f0, f1) and a mouse button was just pressed.
pub const EE_SCREENS_SEOB_OP_VIEW_PRESS: u32 = 128;
/// The selection tool p0's selection started at (f0, f1).
pub const EE_SCREENS_SEOB_OP_START_SELECTION: u32 = 129;

/// The scenario list operations: sort, move down, move up, delete, duplicate, new.
pub const EE_SCREENS_SEOB_SM_SORT: i32 = 0;
pub const EE_SCREENS_SEOB_SM_DOWN: i32 = 1;
pub const EE_SCREENS_SEOB_SM_UP: i32 = 2;
pub const EE_SCREENS_SEOB_SM_DELETE: i32 = 3;
pub const EE_SCREENS_SEOB_SM_DUPLICATE: i32 = 4;
pub const EE_SCREENS_SEOB_SM_NEW: i32 = 5;

/// The scenario's names: the areas and every object.
pub const EE_SCREENS_SEOB_NAMES_AREAS: i32 = 0;
pub const EE_SCREENS_SEOB_NAMES_OBJECTS: i32 = 1;

/// The texts: the scenario object i1's name (by its own index, not from the selection), the editor's selected
/// unit i1's class name, the resource string i1, the line i1 of the combo box p1.
pub const EE_SCREENS_SEOB_TEXT_OBJECT_NAME: i32 = 0;
pub const EE_SCREENS_SEOB_TEXT_UNIT_CLASS: i32 = 1;
pub const EE_SCREENS_SEOB_TEXT_STRING: i32 = 2;
pub const EE_SCREENS_SEOB_TEXT_LINE: i32 = 3;

/// The scenario object's fields (`EESMObject`): owner, family, class, min and max counts, area, near mode, near
/// object, parent (`SetParent`), attribute, its min and max, visible by, state, selected by; the six checks (in
/// area, near, has attribute, visible by, has state, selected by); select on map, dynamic, attribute percent.
pub const EE_SCREENS_SEOB_F_OWNER: i32 = 0;
pub const EE_SCREENS_SEOB_F_FAMILY: i32 = 1;
pub const EE_SCREENS_SEOB_F_CLASS: i32 = 2;
pub const EE_SCREENS_SEOB_F_MIN: i32 = 3;
pub const EE_SCREENS_SEOB_F_MAX: i32 = 4;
pub const EE_SCREENS_SEOB_F_AREA: i32 = 5;
pub const EE_SCREENS_SEOB_F_NEAR_MODE: i32 = 6;
pub const EE_SCREENS_SEOB_F_NEAR_OBJECT: i32 = 7;
pub const EE_SCREENS_SEOB_F_PARENT: i32 = 8;
pub const EE_SCREENS_SEOB_F_ATTRIBUTE: i32 = 9;
pub const EE_SCREENS_SEOB_F_ATTRIBUTE_MIN: i32 = 10;
pub const EE_SCREENS_SEOB_F_ATTRIBUTE_MAX: i32 = 11;
pub const EE_SCREENS_SEOB_F_VISIBLE_BY: i32 = 12;
pub const EE_SCREENS_SEOB_F_STATE: i32 = 13;
pub const EE_SCREENS_SEOB_F_SELECTED_BY: i32 = 14;
pub const EE_SCREENS_SEOB_F_IN_AREA_CHECK: i32 = 15;
pub const EE_SCREENS_SEOB_F_NEAR_CHECK: i32 = 16;
pub const EE_SCREENS_SEOB_F_HAS_ATTRIBUTE_CHECK: i32 = 17;
pub const EE_SCREENS_SEOB_F_VISIBLE_BY_CHECK: i32 = 18;
pub const EE_SCREENS_SEOB_F_HAS_STATE_CHECK: i32 = 19;
pub const EE_SCREENS_SEOB_F_SELECTED_BY_CHECK: i32 = 20;
pub const EE_SCREENS_SEOB_F_SELECT_ON_MAP: i32 = 21;
pub const EE_SCREENS_SEOB_F_DYNAMIC: i32 = 22;
pub const EE_SCREENS_SEOB_F_PERCENT: i32 = 23;

// ---- the language's strings (`ee/EEStringIDs.h`; the host `static_assert`s them)

pub const EE_SCREENS_SEOB_IDS_ANY_CLASS: u32 = 13000;
pub const EE_SCREENS_SEOB_IDS_NONE: u32 = 13001;
pub const EE_SCREENS_SEOB_IDS_SE_UNIT_GROUP_UNITS: u32 = 20531;
pub const EE_SCREENS_SEOB_IDS_FAMILY: u32 = 20538;
/// Select On Map, Object Specification, Owner, Class, -, Min, Max, Dynamic, In Area, Visible By, Has State,
/// Selected By, Has Attribute: 30308..30320.
pub const EE_SCREENS_SEOB_IDS_SELECT_ON_MAP: u32 = 30308;
pub const EE_SCREENS_SEOB_IDS_UNIT_SELECTED_LIST: u32 = 30322;
pub const EE_SCREENS_SEOB_IDS_TRIGGER_EDITOR_USE_OBJECT: u32 = 30375;
pub const EE_SCREENS_SEOB_IDS_TRIGGER_PROXIMITY_FIRST: u32 = 29001;
pub const EE_SCREENS_SEOB_IDS_TRIGGER_ATTRIBUTE_FIRST: u32 = 29100;

pub(crate) const IDS_OWNER: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 2;
pub(crate) const IDS_CLASS: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 3;
pub(crate) const IDS_MIN: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 5;
pub(crate) const IDS_MAX: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 6;
pub(crate) const IDS_DYNAMIC: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 7;
const IDS_IN_AREA: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 8;
const IDS_VISIBLE_BY: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 9;
const IDS_HAS_STATE: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 10;
const IDS_SELECTED_BY: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 11;
const IDS_HAS_ATTRIBUTE: u32 = EE_SCREENS_SEOB_IDS_SELECT_ON_MAP + 12;

/// The unit groups listed before the unit sets in the family combo box.
pub const EE_SCREENS_SEOB_FAMILIES: u32 = 0x75;

/// The unit actions the state combo box lists (those with a name), in id order.
pub const EE_SCREENS_SEOB_ACTIONS: [i32; 24] = [
    1000, 1002, 1003, 1006, 1008, 1009, 1012, 1013, 1017, 2001, 2004, 2011, 2017, 2021, 4002, 4004, 4012, 4026, 5000,
    6001, 6002, 10003, 15000, 15001,
];

/// The control ids (`kSETSObject*`; the ones the check boxes are told apart by).
pub const EE_SCREENS_SEOB_AREA_CHECK: u32 = 0x846;
pub const EE_SCREENS_SEOB_NEAR_CHECK: u32 = 0x848;
pub const EE_SCREENS_SEOB_ATTRIBUTE_CHECK: u32 = 0x84a;
pub const EE_SCREENS_SEOB_VISIBLE_BY_CHECK: u32 = 0x84e;
pub const EE_SCREENS_SEOB_HAS_STATE_CHECK: u32 = 0x850;
pub const EE_SCREENS_SEOB_SELECTED_BY_CHECK: u32 = 0x852;
pub const EE_SCREENS_SEOB_SELECT_UNITS: u32 = 0x855;

/// The object's control group.
const GROUP: u32 = 10;

/// The trigger screens' combo box classes (`EE_SCREENS_SEPL_LIST_COMBO`'s extra[0]).
pub const EE_SCREENS_SEPL_COMBO_PLAIN: i32 = 0;
pub const EE_SCREENS_SEPL_COMBO_OBJECT: i32 = 1;
pub const EE_SCREENS_SEPL_COMBO_PLAYER: i32 = 2;
pub const EE_SCREENS_SEPL_COMBO_SCENARIO: i32 = 3;
/// Its lines (extra[1]): none, the unit families and the listed unit sets, the resource strings from `string`
/// (`number` of them).
pub const EE_SCREENS_SEPL_COMBO_LINES_NONE: i32 = 0;
pub const EE_SCREENS_SEPL_COMBO_LINES_FAMILIES: i32 = 1;
pub const EE_SCREENS_SEPL_COMBO_LINES_STRINGS: i32 = 2;

/// The trigger screens' screen event triggers (`EE_SCREENS_SEPL_OP_SCREEN_EVENT`'s i1 bits): checked, unchecked,
/// selection changed, button up, Enter (an edit box).
pub const EE_SCREENS_SEPL_ON_CHECKED: i32 = 1;
pub const EE_SCREENS_SEPL_ON_UNCHECKED: i32 = 2;
pub const EE_SCREENS_SEPL_ON_SELECTION: i32 = 4;
pub const EE_SCREENS_SEPL_ON_BUTTON_UP: i32 = 8;
pub const EE_SCREENS_SEPL_ON_ENTER: i32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectMode {
    #[default]
    Map,
    Specification,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterState {
    #[default]
    Off,
    On,
    Negated,
}

impl FilterState {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Negated,
            Self::Negated => Self::Off,
        }
    }

    fn from_field(value: i32) -> Self {
        match value {
            1 => Self::On,
            2 => Self::Negated,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFilter {
    Area,
    Near,
    Attribute,
    VisibleBy,
    HasState,
    SelectedBy,
}

impl ObjectFilter {
    pub const ALL: [Self; 6] =
        [Self::Area, Self::Near, Self::Attribute, Self::VisibleBy, Self::HasState, Self::SelectedBy];

    pub fn id(self) -> u32 {
        match self {
            Self::Area => EE_SCREENS_SEOB_AREA_CHECK,
            Self::Near => EE_SCREENS_SEOB_NEAR_CHECK,
            Self::Attribute => EE_SCREENS_SEOB_ATTRIBUTE_CHECK,
            Self::VisibleBy => EE_SCREENS_SEOB_VISIBLE_BY_CHECK,
            Self::HasState => EE_SCREENS_SEOB_HAS_STATE_CHECK,
            Self::SelectedBy => EE_SCREENS_SEOB_SELECTED_BY_CHECK,
        }
    }

    pub fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|filter| filter.id() == id)
    }

    pub fn label(self) -> Option<u32> {
        Some(match self {
            Self::Area => IDS_IN_AREA,
            Self::Near => return None,
            Self::Attribute => IDS_HAS_ATTRIBUTE,
            Self::VisibleBy => IDS_VISIBLE_BY,
            Self::HasState => IDS_HAS_STATE,
            Self::SelectedBy => IDS_SELECTED_BY,
        })
    }

    fn field(self) -> i32 {
        match self {
            Self::Area => EE_SCREENS_SEOB_F_IN_AREA_CHECK,
            Self::Near => EE_SCREENS_SEOB_F_NEAR_CHECK,
            Self::Attribute => EE_SCREENS_SEOB_F_HAS_ATTRIBUTE_CHECK,
            Self::VisibleBy => EE_SCREENS_SEOB_F_VISIBLE_BY_CHECK,
            Self::HasState => EE_SCREENS_SEOB_F_HAS_STATE_CHECK,
            Self::SelectedBy => EE_SCREENS_SEOB_F_SELECTED_BY_CHECK,
        }
    }
}

/// Both count and attribute ranges use five-digit numeric edits. Keep the empty state until store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectFields {
    pub player_count: u32,
    pub player_lines: [Option<u32>; 3],
    pub filters: [FilterState; 6],
    pub proximity: u32,
    pub attribute: u32,
    pub state_line: Option<u32>,
    pub counts: ObjectRange,
    pub attributes: ObjectRange,
    pub dynamic: bool,
    pub percent: bool,
}

/// Each list has a different set of player categories before the numbered players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectPlayer {
    Owner,
    VisibleBy,
    SelectedBy,
}

impl ObjectPlayer {
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0x841 => Some(Self::Owner),
            0x84f => Some(Self::VisibleBy),
            0x853 => Some(Self::SelectedBy),
            _ => None,
        }
    }

    pub(crate) fn list(self, fields: &ObjectFields) -> crate::screens::shells::PlayerList {
        let flags = match self {
            Self::Owner => 0xe7,
            Self::VisibleBy => 0xc6,
            Self::SelectedBy => 0x82,
        };
        crate::screens::shells::PlayerList { flags, count: fields.player_count }
    }

    pub fn select(self, fields: &mut ObjectFields, line: u32) {
        if line < self.list(fields).len() {
            fields.player_lines[self as usize] = Some(line);
        }
    }

    fn load(self, fields: &mut ObjectFields, player: i32) {
        self.select(fields, self.list(fields).line_of(player as u32));
    }

    fn store(self, fields: &ObjectFields) -> i32 {
        self.list(fields).player_of(fields.player_lines[self as usize].unwrap_or(NONE)) as i32
    }
}

/// The fixed lists use localized string table entries or the simulation action names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectChoice {
    Proximity,
    Attribute,
    State,
}

fn action_name(id: i32) -> &'static [u8] {
    let name = ee_sim::units::script::action_name(id as u32);
    name.strip_suffix(&[0]).unwrap_or(name)
}

impl ObjectChoice {
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0x849 => Some(Self::Proximity),
            0x84b => Some(Self::Attribute),
            0x851 => Some(Self::State),
            _ => None,
        }
    }

    fn count(self) -> u32 {
        match self {
            Self::Proximity => 3,
            Self::Attribute => 75,
            Self::State => EE_SCREENS_SEOB_ACTIONS.len() as u32,
        }
    }

    pub fn labels(self, mut localized: impl FnMut(u32) -> String) -> Vec<String> {
        (0..self.count())
            .map(|n| match self {
                Self::Proximity => localized(EE_SCREENS_SEOB_IDS_TRIGGER_PROXIMITY_FIRST + n),
                Self::Attribute => localized(EE_SCREENS_SEOB_IDS_TRIGGER_ATTRIBUTE_FIRST + n),
                Self::State => String::from_utf8_lossy(action_name(EE_SCREENS_SEOB_ACTIONS[n as usize])).into_owned(),
            })
            .collect()
    }

    /// SetCurrentSelection ignores invalid rows, retaining the previous line.
    pub fn select(self, fields: &mut ObjectFields, line: u32) {
        if line < self.count() {
            match self {
                Self::Proximity => fields.proximity = line,
                Self::Attribute => fields.attribute = line,
                Self::State => fields.state_line = Some(line),
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectRange {
    pub min: std::sync::Arc<str>,
    pub max: std::sync::Arc<str>,
}

impl ObjectRange {
    fn new(min: i32, max: i32) -> Self {
        Self { min: numeric_edit(&(min as u32).to_string()), max: numeric_edit(&(max as u32).to_string()) }
    }

    fn store(&mut self) -> (i32, i32) {
        let min = self.min.parse().unwrap_or(0);
        let max = self.max.parse().unwrap_or(0);
        if max < min {
            self.max = self.min.clone();
        }
        (min, max.max(min))
    }
}

pub fn numeric_edit(text: &str) -> std::sync::Arc<str> {
    text.chars().take(5).filter(char::is_ascii_digit).collect::<String>().into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectNumber {
    Minimum,
    Maximum,
    AttributeMin,
    AttributeMax,
}

impl ObjectNumber {
    pub fn edit(self, fields: &mut ObjectFields, text: &str) {
        let field = match self {
            Self::Minimum => &mut fields.counts.min,
            Self::Maximum => &mut fields.counts.max,
            Self::AttributeMin => &mut fields.attributes.min,
            Self::AttributeMax => &mut fields.attributes.max,
        };
        *field = numeric_edit(text);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFlag {
    Dynamic,
    Percent,
}

impl ObjectFlag {
    pub fn set(self, fields: &mut ObjectFields, value: bool) {
        match self {
            Self::Dynamic => fields.dynamic = value,
            Self::Percent => fields.percent = value,
        }
    }
}

/// The object screen (`EESETSObject`).
#[derive(Debug, Default)]
pub struct Object {
    pub form: usize,
    pub mouse_click: usize,
    pub lasso: usize,
    pub select_units: usize,
    model: SharedEditorModel,
    pub group_combo: usize,
    pub type_combo: usize,
    pub parent_combo: usize,
    pub unit_list: usize,
    pub area_combo: usize,
    pub near_object: usize,
    /// the unit sets listed after the unit groups (their indexes in the unit set manager)
    pub unit_sets: Vec<i32>,
    /// the units picked on the map (their ids)
    pub unit_ids: RefCell<Vec<u32>>,
    /// the class combo box's classes (0 first), built on the first `Activate`
    pub unit_types: RefCell<Vec<u32>>,
}

/// A combo box of the trigger screens (`kind` its class, `lines` its lines) at (x, y), 20 pixels high.
#[allow(clippy::too_many_arguments)]
fn combo(kind: i32, id: u32, x: f32, y: f32, w: f32, lines: i32, border: i32, dirty: bool) -> EeScreensSeplCtl {
    EeScreensSeplCtl::new(EE_SCREENS_SEPL_LIST_COMBO, id, x, y, w, 20.0)
        .font(EE_SCREENS_SEPL_FONT_530)
        .flags(EE_SCREENS_SEPL_FG)
        .bg(1.0)
        .bg2(YELLOW_BG)
        .group(GROUP)
        .extra([kind, lines, border, dirty as i32])
}

pub(crate) fn screen_event<H: SeplHost + ?Sized>(h: &mut H, control: usize, code: u32, on: i32) {
    call(h, EE_SCREENS_SEPL_OP_SCREEN_EVENT, [control, 0, 0], [code as i32, on, 0, 0]);
}

fn line_count<H: SeplHost + ?Sized>(h: &mut H, combo: usize) -> u32 {
    call(h, EE_SCREENS_SEPL_OP_LINE_COUNT, [combo, 0, 0], [0; 4]) as u32
}

/// A text from the host (`EE_SCREENS_SEOB_OP_TEXT`); `None` for none.
fn text<H: SeplHost + ?Sized>(h: &mut H, kind: i32, arg: i32, control: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 256];
    loop {
        let p = [buf.as_mut_ptr() as usize, control, 0];
        let n = call(h, EE_SCREENS_SEOB_OP_TEXT, p, [kind, arg, buf.len() as i32, 0]);
        if n < 0 {
            return None;
        }
        if (n as usize) <= buf.len() {
            buf.truncate(n as usize);
            return Some(buf);
        }
        buf = vec![0u8; n as usize];
    }
}

fn obj_get<H: SeplHost + ?Sized>(h: &mut H, entry: u32, field: i32) -> i32 {
    call(h, EE_SCREENS_SEOB_OP_OBJ_GET, [0; 3], [entry as i32, field, 0, 0])
}

fn obj_set<H: SeplHost + ?Sized>(h: &mut H, entry: u32, field: i32, value: i32) {
    call(h, EE_SCREENS_SEOB_OP_OBJ_SET, [0; 3], [entry as i32, field, value, 0]);
}

impl Object {
    /// `EESETSObject`'s constructor on the form: the selection tool, then the controls (group 10) from the control
    /// index `*index` (advanced), in the original's order; the specification mode first (`SetDetailMode(true)`:
    /// units picked on the map).
    pub(crate) fn new<H: SeplHost + ?Sized>(
        h: &mut H,
        form: usize,
        index: &mut u32,
        model: SharedEditorModel,
        font_height: f32,
    ) -> Object {
        let mut o = Object { form, model, ..Default::default() };
        let mut tools = [0usize; 3];
        call(h, EE_SCREENS_SEOB_OP_SELECT_UNITS, [tools.as_mut_ptr() as usize, 0, form], [*index as i32, 0, 0, 0]);
        [o.mouse_click, o.lasso, o.select_units] = tools;
        // The selection tool is followed by two logical mode controls in the original index sequence.
        let mut m = Maker { h, form, index: *index + 3 };
        // Counts, their captions and the dynamic flag are model fields.
        m.index += 5;
        // the specification column: owner, family, class, parent
        const OB: i32 = EE_SCREENS_SEPL_COMBO_OBJECT;
        const NO: i32 = EE_SCREENS_SEPL_COMBO_LINES_NONE;
        // Preserve the owner label and dropdown and the family label.
        m.index += 3;
        let y = 480.0 + 2.0 * font_height;
        let count = call(m.h, EE_SCREENS_SEOB_OP_UNIT_SET_COUNT, [0; 3], [0; 4]);
        for j in 0..count {
            if call(m.h, EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN, [0; 3], [j, 0, 0, 0]) != 0 {
                o.unit_sets.push(j);
            }
        }
        o.group_combo = m.make(combo(OB, 0x841, 589.0, y, 200.0, EE_SCREENS_SEPL_COMBO_LINES_FAMILIES, 2, true));
        let y = rect(m.h, o.group_combo)[3] + 3.0;
        m.index += 1;
        let y = y + font_height;
        o.type_combo = m.make(combo(OB, 0x841, 589.0, y, 200.0, NO, 2, true));
        let y = rect(m.h, o.type_combo)[3] + 3.0;
        m.index += 1;
        let y = y + font_height;
        o.parent_combo = m.make(combo(OB, 0x859, 589.0, y, 200.0, NO, 2, true));
        // the units picked on the map, as tall as down to the max count's box
        m.index += 1;
        let y = 458.0 + font_height;
        let bottom = 572.0 + 2.0 * font_height;
        let c = EeScreensSeplCtl::new(EE_SCREENS_SEPL_UNIT_LIST, 0x836, 589.0, y, 200.0, bottom - y)
            .font(EE_SCREENS_SEPL_FONT_530)
            .flags(EE_SCREENS_SEPL_FG)
            .bg(YELLOW_BG)
            .bg2(YELLOW_BG)
            .group(GROUP);
        o.unit_list = m.make(c);
        screen_event(m.h, o.unit_list, EE_SCREENS_SE_OBJECT_UNIT_SELECT, EE_SCREENS_SEPL_ON_SELECTION);
        // The filter checkboxes occupy logical slots between their associated combos.
        m.index += 1;
        let c = combo(EE_SCREENS_SEPL_COMBO_SCENARIO, 0x847, 114.0, 616.0, 270.0, NO, 2, true);
        o.area_combo = m.make(c.text(EE_SCREENS_SEPL_TEXT_NONE, SCREEN_AREA, SCREEN_OBJECT));
        // Near check and proximity list.
        m.index += 2;
        o.near_object = m.make(combo(EE_SCREENS_SEPL_COMBO_PLAIN, 0x849, 114.0, 652.0, 270.0, NO, 2, true));
        // All fields after the near-object list now belong to the model.
        m.index += 14;
        *index = m.index;
        o.set_mode(ObjectMode::Map);
        o.refresh(m.h);
        o
    }

    /// The destructor: every control deleted in the original's order, the click and the lasso released.
    pub fn destroy<H: SeplHost + ?Sized>(&self, h: &mut H) {
        for c in [
            self.near_object,
            self.parent_combo,
            self.group_combo,
            self.type_combo,
            self.unit_list,
            self.area_combo,
            self.select_units,
        ] {
            delete(h, c);
        }
        call(h, EE_SCREENS_SEOB_OP_RELEASE, [self.mouse_click, self.lasso, 0], [0; 4]);
    }

    fn specification(&self) -> [usize; 3] {
        [self.type_combo, self.parent_combo, self.group_combo]
    }

    /// `Refresh`: the unit list in the pick-on-map mode, else the specification column.
    pub fn refresh<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let map = self.is_select_on_map();
        for c in self.specification() {
            display(h, c, !map);
        }
        display(h, self.unit_list, map);
    }

    /// `Show`: the current mode's controls.
    pub fn show<H: SeplHost + ?Sized>(&self, h: &mut H) {
        self.refresh(h);
    }

    /// `Hide`: the specification column and the unit list.
    pub fn hide<H: SeplHost + ?Sized>(&self, h: &mut H) {
        for c in [self.group_combo, self.type_combo, self.parent_combo, self.unit_list] {
            display(h, c, false);
        }
    }

    fn set_filter<H: SeplHost + ?Sized>(&self, h: &mut H, filter: ObjectFilter, state: FilterState) {
        self.model.lock().object_fields.filters[filter as usize] = state;
        let target = match filter {
            ObjectFilter::Area => self.area_combo,
            ObjectFilter::Near => self.near_object,
            _ => return, // Iced reads the remaining filters directly.
        };
        display(h, target, state != FilterState::Off);
    }

    pub fn cycle_filter<H: SeplHost + ?Sized>(&self, h: &mut H, filter: ObjectFilter) {
        let next = self.model.lock().object_fields.filters[filter as usize].next();
        self.set_filter(h, filter, next);
    }

    pub fn clear_unit_list<H: SeplHost + ?Sized>(&self, h: &mut H) {
        if self.unit_list != 0 {
            call(h, EE_SCREENS_SEPL_OP_LIST_CLEAR, [self.unit_list, 0, 0], [0; 4]);
        }
    }

    /// `Deactivate`: the editor's selection cleared.
    pub fn deactivate<H: SeplHost + ?Sized>(&self, h: &mut H) {
        call(h, EE_SCREENS_SEOB_OP_CLEAR_SELECTION, [self.select_units, 0, 0], [0; 4]);
    }

    /// The scenario objects' list operations (`Sort`, `MoveDown`, `MoveUp`, `Delete` (the editor's selection
    /// cleared first), `Duplicate`, `New`) on the screen's entry `selection`.
    pub fn list_op<H: SeplHost + ?Sized>(&self, h: &mut H, op: i32, selection: u32) {
        if op == EE_SCREENS_SEOB_SM_DELETE {
            call(h, EE_SCREENS_SEOB_OP_CLEAR_SELECTION, [self.select_units, 0, 0], [0; 4]);
        }
        call(h, EE_SCREENS_SEOB_OP_SM, [0; 3], [op, selection.wrapping_add(1) as i32, 0, 0]);
    }

    /// Activate the player and area lists, populate unit classes once, and clear the action selection.
    pub fn activate<H: SeplHost + ?Sized>(&self, h: &mut H) {
        let players = call(h, EE_SCREENS_SEOB_OP_PLAYER_COUNT, [self.select_units, 0, 0], [0; 4]);
        call(h, EE_SCREENS_SEOB_OP_TRIGGER_TEXT, [0; 3], [0; 4]);
        {
            let mut model = self.model.lock();
            model.object_fields.player_count = players.max(0) as u32;
            model.object_fields.player_lines = [None; 3];
        }
        call(h, EE_SCREENS_SEPL_OP_COMBO_CLEAR, [self.area_combo, 0, 0], [0; 4]);
        call(h, EE_SCREENS_SEOB_OP_APPEND_NAMES, [self.area_combo, 0, 0], [EE_SCREENS_SEOB_NAMES_AREAS, 0, 0, 0]);
        if self.unit_types.borrow().is_empty() {
            let cap = 4096usize;
            let mut types = vec![0u32; cap];
            let n = call(h, EE_SCREENS_SEOB_OP_UNIT_TYPES, [types.as_mut_ptr() as usize, 0, 0], [cap as i32, 0, 0, 0]);
            types.truncate((n.max(0) as usize).min(cap));
            let p = [self.type_combo, types.as_ptr() as usize, 0];
            call(h, EE_SCREENS_SEOB_OP_CLASS_NAMES, p, [types.len() as i32, 0, 0, 0]);
            *self.unit_types.borrow_mut() = types;
        }
        self.model.lock().object_fields.state_line = None;
    }

    /// `Store`: the controls written into the scenario object of the entry `selection`: its name (the trigger
    /// screen's), the mode, the picked units, the counts (the larger kept no smaller than the other), dynamic, the
    /// owner, family (a unit set by its manager's index), class, parent, the filters and their values.
    pub fn store<H: SeplHost + ?Sized>(&self, h: &mut H, selection: u32) {
        let e = selection.wrapping_add(1);
        call(h, EE_SCREENS_SEOB_OP_OBJ_NAME_FROM_SCREEN, [0; 3], [e as i32, 0, 0, 0]);
        let v = self.is_select_on_map() as i32;
        obj_set(h, e, EE_SCREENS_SEOB_F_SELECT_ON_MAP, v);
        let ids = self.unit_ids.borrow().clone();
        call(h, EE_SCREENS_SEOB_OP_OBJ_SET_UNITS, [ids.as_ptr() as usize, 0, 0], [e as i32, ids.len() as i32, 0, 0]);
        let (min, max) = self.model.lock().object_fields.counts.store();
        obj_set(h, e, EE_SCREENS_SEOB_F_MIN, min);
        obj_set(h, e, EE_SCREENS_SEOB_F_MAX, max);
        let dynamic = self.model.lock().object_fields.dynamic;
        obj_set(h, e, EE_SCREENS_SEOB_F_DYNAMIC, dynamic as i32);
        let v = ObjectPlayer::Owner.store(&self.model.lock().object_fields);
        obj_set(h, e, EE_SCREENS_SEOB_F_OWNER, v);
        let mut family = selection_of(h, self.group_combo);
        if family >= EE_SCREENS_SEOB_FAMILIES {
            // (a family past the sets: the original read past its list; the first set's here)
            let k = (family - EE_SCREENS_SEOB_FAMILIES) as usize;
            let set = self.unit_sets.get(k).or(self.unit_sets.first()).copied().unwrap_or(0);
            family = (set as u32).wrapping_add(EE_SCREENS_SEOB_FAMILIES);
        }
        obj_set(h, e, EE_SCREENS_SEOB_F_FAMILY, family as i32);
        let mut t = selection_of(h, self.type_combo);
        if t == NONE {
            t = 0;
        }
        let class = self.unit_types.borrow().get(t as usize).copied().unwrap_or(0);
        obj_set(h, e, EE_SCREENS_SEOB_F_CLASS, class as i32);
        let v = selection_of(h, self.parent_combo);
        obj_set(h, e, EE_SCREENS_SEOB_F_PARENT, v as i32);
        let filters = self.model.lock().object_fields.filters;
        for filter in ObjectFilter::ALL {
            obj_set(h, e, filter.field(), filters[filter as usize] as i32);
        }
        let area = selection_of(h, self.area_combo);
        if area != NONE {
            obj_set(h, e, EE_SCREENS_SEOB_F_AREA, area as i32);
        } else {
            obj_set(h, e, EE_SCREENS_SEOB_F_IN_AREA_CHECK, 0);
        }
        let v = self.model.lock().object_fields.proximity;
        obj_set(h, e, EE_SCREENS_SEOB_F_NEAR_MODE, v as i32);
        let near = selection_of(h, self.near_object);
        if near != NONE {
            obj_set(h, e, EE_SCREENS_SEOB_F_NEAR_OBJECT, near as i32);
        } else {
            obj_set(h, e, EE_SCREENS_SEOB_F_NEAR_CHECK, 0);
        }
        let v = self.model.lock().object_fields.attribute;
        obj_set(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE, v as i32);
        let (min, max) = self.model.lock().object_fields.attributes.store();
        obj_set(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE_MIN, min);
        obj_set(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE_MAX, max);
        let percent = self.model.lock().object_fields.percent;
        obj_set(h, e, EE_SCREENS_SEOB_F_PERCENT, percent as i32);
        let v = ObjectPlayer::VisibleBy.store(&self.model.lock().object_fields);
        obj_set(h, e, EE_SCREENS_SEOB_F_VISIBLE_BY, v);
        let state = self.model.lock().object_fields.state_line;
        let v = state.map_or(0, |line| EE_SCREENS_SEOB_ACTIONS[line as usize]);
        obj_set(h, e, EE_SCREENS_SEOB_F_STATE, v);
        let v = ObjectPlayer::SelectedBy.store(&self.model.lock().object_fields);
        obj_set(h, e, EE_SCREENS_SEOB_F_SELECTED_BY, v);
    }

    /// `Load`: the object lists, then the controls from the scenario object of the entry `selection` (a value past
    /// its list selects the first line), the picked units selected in the editor, the name regenerated.
    pub fn load<H: SeplHost + ?Sized>(&self, h: &mut H, selection: u32, mode_changed: impl FnOnce(ObjectMode)) {
        let e = selection.wrapping_add(1);
        call(h, EE_SCREENS_SEPL_OP_COMBO_CLEAR, [self.near_object, 0, 0], [0; 4]);
        call(h, EE_SCREENS_SEPL_OP_COMBO_CLEAR, [self.parent_combo, 0, 0], [0; 4]);
        let p = [self.near_object, self.parent_combo, 0];
        call(h, EE_SCREENS_SEOB_OP_APPEND_NAMES, p, [EE_SCREENS_SEOB_NAMES_OBJECTS, 0, 0, 0]);
        call(h, EE_SCREENS_SEOB_OP_NAME_TO_EDIT, [0; 3], [e as i32, 0, 0, 0]);
        let mode = if obj_get(h, e, EE_SCREENS_SEOB_F_SELECT_ON_MAP) != 0 {
            ObjectMode::Map
        } else {
            ObjectMode::Specification
        };
        // A radio change used to synchronously clear the old selection and update the generated name.
        if self.model.lock().object_mode != mode {
            mode_changed(mode);
        }
        call(h, EE_SCREENS_SEOB_OP_CLEAR_SELECTION, [self.select_units, 0, 0], [0; 4]);
        self.unit_ids.borrow_mut().clear();
        call(h, EE_SCREENS_SEOB_OP_SELECT_OBJECT_UNITS, [self.select_units, 0, 0], [e as i32, 0, 0, 0]);
        let min = obj_get(h, e, EE_SCREENS_SEOB_F_MIN);
        let max = obj_get(h, e, EE_SCREENS_SEOB_F_MAX);
        let value = obj_get(h, e, EE_SCREENS_SEOB_F_DYNAMIC) != 0;
        {
            let mut model = self.model.lock();
            model.object_fields.counts = ObjectRange::new(min, max);
            model.object_fields.dynamic = value;
        }
        let v = obj_get(h, e, EE_SCREENS_SEOB_F_OWNER);
        ObjectPlayer::Owner.load(&mut self.model.lock().object_fields, v);
        let family = obj_get(h, e, EE_SCREENS_SEOB_F_FAMILY) as u32;
        let mut group = family;
        if group >= EE_SCREENS_SEOB_FAMILIES {
            let set = family.wrapping_sub(EE_SCREENS_SEOB_FAMILIES) as i32;
            group = match self.unit_sets.iter().position(|&s| s == set) {
                Some(k) => k as u32 + EE_SCREENS_SEOB_FAMILIES,
                None => 0,
            };
        }
        let lines = line_count(h, self.group_combo);
        set_selection(h, self.group_combo, if group < lines { group } else { 0 });
        set_selection(h, self.type_combo, 0);
        let class = obj_get(h, e, EE_SCREENS_SEOB_F_CLASS) as u32;
        let found = self.unit_types.borrow().iter().position(|&t| t == class);
        if let Some(t) = found {
            set_selection(h, self.type_combo, t as u32);
        }
        for filter in ObjectFilter::ALL {
            let value = obj_get(h, e, filter.field());
            self.set_filter(h, filter, FilterState::from_field(value));
        }
        for (combo, field) in [
            (self.area_combo, EE_SCREENS_SEOB_F_AREA),
            (self.near_object, EE_SCREENS_SEOB_F_NEAR_OBJECT),
            (self.parent_combo, EE_SCREENS_SEOB_F_PARENT),
        ] {
            let v = obj_get(h, e, field) as u32;
            let lines = line_count(h, combo);
            if v < lines {
                set_selection(h, combo, v);
            } else if lines > 0 {
                set_selection(h, combo, 0);
            }
        }
        let proximity = obj_get(h, e, EE_SCREENS_SEOB_F_NEAR_MODE) as u32;
        let attribute = obj_get(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE) as u32;
        let min = obj_get(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE_MIN);
        let max = obj_get(h, e, EE_SCREENS_SEOB_F_ATTRIBUTE_MAX);
        let value = obj_get(h, e, EE_SCREENS_SEOB_F_PERCENT) != 0;
        {
            let mut model = self.model.lock();
            ObjectChoice::Proximity.select(&mut model.object_fields, proximity);
            ObjectChoice::Attribute.select(&mut model.object_fields, attribute);
            model.object_fields.attributes = ObjectRange::new(min, max);
            model.object_fields.percent = value;
        }
        let v = obj_get(h, e, EE_SCREENS_SEOB_F_VISIBLE_BY);
        ObjectPlayer::VisibleBy.load(&mut self.model.lock().object_fields, v);
        let state = obj_get(h, e, EE_SCREENS_SEOB_F_STATE);
        let line = EE_SCREENS_SEOB_ACTIONS.iter().position(|&id| id == state).unwrap_or(0);
        self.model.lock().object_fields.state_line = Some(line as u32);
        let v = obj_get(h, e, EE_SCREENS_SEOB_F_SELECTED_BY);
        ObjectPlayer::SelectedBy.load(&mut self.model.lock().object_fields, v);
        self.update_selection(h, selection);
    }

    /// `UpdateSelection`: in the pick-on-map mode the editor's selected units listed (their ids kept); then an
    /// object named automatically (`<...>`) is renamed: from its units (the first one's class and id % 1000, "+"
    /// for more), else from its parent ("#:" and its name), its class, its family or its owner's units, "*" when
    /// dynamic.
    pub fn update_selection<H: SeplHost + ?Sized>(&self, h: &mut H, selection: u32) {
        let map = self.is_select_on_map();
        if map {
            let n = call(h, EE_SCREENS_SEOB_OP_UNIT_LIST_FILL, [self.unit_list, self.form, 0], [0; 4]).max(0) as u32;
            let mut ids = Vec::with_capacity(n as usize);
            for i in 0..n {
                ids.push(call(h, EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID, [self.form, 0, 0], [i as i32, 0, 0, 0]) as u32);
            }
            *self.unit_ids.borrow_mut() = ids;
        }
        let e = selection.wrapping_add(1);
        if call(h, EE_SCREENS_SEOB_OP_OBJ_EXISTS, [0; 3], [e as i32, 0, 0, 0]) == 0 {
            return;
        }
        let name = text(h, EE_SCREENS_SEOB_TEXT_OBJECT_NAME, e as i32, 0).unwrap_or_default();
        if name.first() != Some(&b'<') {
            return;
        }
        let mut type_name: Vec<u8>;
        if self.is_select_on_map() {
            let count = call(h, EE_SCREENS_SEOB_OP_SELECTED_COUNT, [self.form, 0, 0], [0; 4]) as u32;
            if count > 0 {
                type_name = text(h, EE_SCREENS_SEOB_TEXT_UNIT_CLASS, 0, self.form).unwrap_or_default();
                let id = call(h, EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID, [self.form, 0, 0], [0; 4]);
                type_name.extend_from_slice(format!("{}", id as u32 % 1000).as_bytes());
            } else {
                type_name =
                    text(h, EE_SCREENS_SEOB_TEXT_STRING, EE_SCREENS_SEOB_IDS_NONE as i32, 0).unwrap_or_default();
            }
            if count > 1 {
                type_name.push(b'+');
            }
        } else {
            let parent = selection_of(h, self.parent_combo);
            if parent == 0 {
                let mut combo = self.type_combo;
                let mut s = selection_of(h, combo);
                if s == 0 {
                    combo = self.group_combo;
                    s = selection_of(h, combo);
                }
                if s != 0 {
                    type_name = text(h, EE_SCREENS_SEOB_TEXT_LINE, s as i32, combo).unwrap_or_default();
                } else {
                    let (list, row) = {
                        let m = self.model.lock();
                        let fields = &m.object_fields;
                        (ObjectPlayer::Owner.list(fields), fields.player_lines[ObjectPlayer::Owner as usize])
                    };
                    type_name = list.label(row.unwrap_or(NONE), |id| {
                        text(h, EE_SCREENS_SEOB_TEXT_STRING, id as i32, 0).unwrap_or_default()
                    });
                    type_name.push(b' ');
                    let units = EE_SCREENS_SEOB_IDS_SE_UNIT_GROUP_UNITS as i32;
                    type_name.extend(text(h, EE_SCREENS_SEOB_TEXT_STRING, units, 0).unwrap_or_default());
                }
            } else {
                type_name = b"#:".to_vec();
                type_name.extend(text(h, EE_SCREENS_SEOB_TEXT_OBJECT_NAME, parent as i32, 0).unwrap_or_default());
            }
            if self.model.lock().object_fields.dynamic {
                type_name.push(b'*');
            }
        }
        let mut name = vec![b'<'];
        name.extend(type_name);
        name.push(b'>');
        call(h, EE_SCREENS_SEOB_OP_OBJ_SET_NAME, [name.as_ptr() as usize, 0, 0], [e as i32, name.len() as i32, 0, 0]);
    }

    pub fn is_select_on_map(&self) -> bool {
        self.model.lock().object_mode == ObjectMode::Map
    }

    pub fn set_mode(&self, mode: ObjectMode) {
        self.model.lock().object_mode = mode;
    }

    /// `MouseMove`: a press in the game view starts a selection while units are picked on the map.
    pub fn mouse_move<H: SeplHost + ?Sized>(&self, h: &mut H, x: f32, y: f32) {
        let (mut i, mut f) = ([0i32; 4], [x, y, 0.0, 0.0]);
        if h.op(EE_SCREENS_SEOB_OP_VIEW_PRESS, [0; 3], &mut i, &mut f) != 0 && self.is_select_on_map() {
            let (mut i, mut f) = ([0i32; 4], [x, y, 0.0, 0.0]);
            h.op(EE_SCREENS_SEOB_OP_START_SELECTION, [self.select_units, 0, 0], &mut i, &mut f);
        }
    }
}

/// A combo box's selection (`GetCurrentSelection`: none reads as `NONE`).
fn selection_of<H: SeplHost + ?Sized>(h: &mut H, combo: usize) -> u32 {
    selection(h, combo)
}

/// The scenario combo box's screens (`kSETriggerScreenObject`, `kSETriggerScreenArea`).
const SCREEN_OBJECT: i32 = 3;
const SCREEN_AREA: u32 = 4;

/// `Refresh`, `Show`, `Hide`, `ClearUnitList`, `Deactivate`, a list operation
/// (`a`: `EE_SCREENS_SEOB_SM_*`, `b`: the selection), `Activate`, `Store(a)`, `Load(a)`, `UpdateSelection(a)`,
/// `GetIsSelectOnMap` (answered), the mode set (`a`), the picked units' ids cleared.
pub const EE_SCREENS_SEOB_REFRESH: u32 = 1;
pub const EE_SCREENS_SEOB_SHOW: u32 = 2;
pub const EE_SCREENS_SEOB_HIDE: u32 = 3;
pub const EE_SCREENS_SEOB_CLEAR_UNIT_LIST: u32 = 5;
pub const EE_SCREENS_SEOB_DEACTIVATE: u32 = 6;
pub const EE_SCREENS_SEOB_LIST_OP: u32 = 7;
pub const EE_SCREENS_SEOB_ACTIVATE: u32 = 8;
pub const EE_SCREENS_SEOB_STORE: u32 = 9;
pub const EE_SCREENS_SEOB_LOAD: u32 = 10;
pub const EE_SCREENS_SEOB_UPDATE_SELECTION: u32 = 11;
pub const EE_SCREENS_SEOB_IS_SELECT_ON_MAP: u32 = 12;
pub const EE_SCREENS_SEOB_SET_SELECT_ON_MAP: u32 = 13;
pub const EE_SCREENS_SEOB_CLEAR_UNIT_IDS: u32 = 14;
pub const EE_SCREENS_SEOB_CYCLE_FILTER: u32 = 15;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A recording host: controls are handles from 1 with their records (the selection tool from 1000); a
    /// rectangle is its record's (a font height of 16). Display modes, tri-states, selections and
    /// scenario fields are kept. Other operations are logged.
    #[derive(Default)]
    struct Rec {
        made: Vec<EeScreensSeplCtl>,
        mode: HashMap<usize, i32>,
        sel: HashMap<usize, u32>,
        lines: HashMap<usize, u32>,
        fields: HashMap<(i32, i32), i32>,
        names: HashMap<i32, Vec<u8>>,
        selected: Vec<(i32, Vec<u8>)>,
        log: Vec<(u32, [usize; 3], [i32; 4])>,
    }

    impl SeplHost for Rec {
        fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
            match op {
                EE_SCREENS_SEPL_OP_MAKE => {
                    let c = unsafe { *(p[1] as *const EeScreensSeplCtl) };
                    self.made.push(c);
                    unsafe { *(p[0] as *mut usize) = self.made.len() };
                    0
                }
                EE_SCREENS_SEOB_OP_SELECT_UNITS => {
                    let out = p[0] as *mut usize;
                    unsafe { *out = 1000 };
                    unsafe { *out.add(1) = 1001 };
                    unsafe { *out.add(2) = 1002 };
                    0
                }
                EE_SCREENS_SEPL_OP_RECT => {
                    let c = self.made[p[0] - 1];
                    let h = if c.flags & EE_SCREENS_SEPL_FONT_HEIGHT != 0 { 16.0 + c.h } else { c.h };
                    *f = [c.x, c.y, c.x + c.w - 1.0, c.y + h - 1.0];
                    0
                }
                EE_SCREENS_SEPL_OP_SET_DISPLAY => {
                    self.mode.insert(p[0], i[0]);
                    0
                }
                EE_SCREENS_SEPL_OP_SET_SELECTION => {
                    self.sel.insert(p[0], i[0] as u32);
                    0
                }
                EE_SCREENS_SEPL_OP_COMBO_SELECTION => *self.sel.get(&p[0]).unwrap_or(&u32::MAX) as i32,
                EE_SCREENS_SEPL_OP_LINE_COUNT => *self.lines.get(&p[0]).unwrap_or(&0) as i32,
                EE_SCREENS_SEOB_OP_OBJ_GET => *self.fields.get(&(i[0], i[1])).unwrap_or(&0),
                EE_SCREENS_SEOB_OP_OBJ_SET => {
                    self.fields.insert((i[0], i[1]), i[2]);
                    0
                }
                EE_SCREENS_SEOB_OP_OBJ_EXISTS => self.names.contains_key(&i[0]) as i32,
                EE_SCREENS_SEOB_OP_UNIT_SET_COUNT => 4,
                EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN => (i[0] % 2 == 1) as i32,
                EE_SCREENS_SEOB_OP_UNIT_TYPES => {
                    let out = p[0] as *mut u32;
                    for (k, t) in [0u32, 30, 10, 20].into_iter().enumerate() {
                        unsafe { *out.add(k) = t };
                    }
                    4
                }
                EE_SCREENS_SEOB_OP_SELECTED_COUNT | EE_SCREENS_SEOB_OP_UNIT_LIST_FILL => self.selected.len() as i32,
                EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID => self.selected[i[0] as usize].0,
                EE_SCREENS_SEOB_OP_TEXT => {
                    let t: Vec<u8> = match i[0] {
                        EE_SCREENS_SEOB_TEXT_OBJECT_NAME => match self.names.get(&i[1]) {
                            Some(n) => n.clone(),
                            None => return -1,
                        },
                        EE_SCREENS_SEOB_TEXT_UNIT_CLASS => self.selected[i[1] as usize].1.clone(),
                        EE_SCREENS_SEOB_TEXT_STRING => format!("S{}", i[1]).into_bytes(),
                        _ => format!("L{}.{}", p[1], i[1]).into_bytes(),
                    };
                    let n = t.len().min(i[2] as usize);
                    unsafe { core::ptr::copy_nonoverlapping(t.as_ptr(), p[0] as *mut u8, n) };
                    t.len() as i32
                }
                EE_SCREENS_SEOB_OP_OBJ_SET_NAME => {
                    let s = unsafe { core::slice::from_raw_parts(p[0] as *const u8, i[1] as usize) };
                    self.names.insert(i[0], s.to_vec());
                    0
                }
                _ => {
                    self.log.push((op, p, *i));
                    0
                }
            }
        }
    }

    fn made() -> (Rec, Object, u32) {
        let mut h = Rec::default();
        let mut index = 227;
        let o = Object::new(&mut h, 99, &mut index, SharedEditorModel::default(), 16.0);
        (h, o, index)
    }

    #[test]
    fn the_screen_makes_its_controls_in_the_originals_order() {
        let (h, o, index) = made();
        // Preserve the logical slots of the mode controls and labels.
        let retired = [
            228, 229, 230, 231, 232, 233, 234, 235, 236, 237, 239, 241, 243, 245, 247, 248, 250, 251, 252, 253, 254,
            255, 256, 257, 258, 259, 260, 261, 262, 263,
        ];
        assert_eq!(index, 264);
        assert_eq!(
            h.made.iter().map(|c| c.index).collect::<Vec<_>>(),
            (228..264).filter(|i| !retired.contains(i)).collect::<Vec<_>>()
        );
        assert!(h.made.iter().all(|c| c.groups == 1 << 10));
        assert!(o.is_select_on_map());
        // the family combo: the unit sets 1 and 3 listed
        assert_eq!(o.unit_sets, vec![1, 3]);
        // the unit list down to the max count's box (583 + 22 - 1)
        let list = &h.made[o.unit_list - 1];
        assert_eq!(list.kind, EE_SCREENS_SEPL_UNIT_LIST);
        assert_eq!(list.y, 458.0 + 16.0);
        assert_eq!(list.h, 583.0 + 22.0 - 1.0 - 474.0);
        // the pick-on-map mode shown: the unit list, not the specification
        assert_eq!(h.mode[&o.unit_list], EE_SCREENS_SEPL_SHOWN);
        assert_eq!(h.mode[&o.group_combo], EE_SCREENS_SEPL_HIDDEN);
    }

    #[test]
    fn refresh_shows_one_mode_and_nonzero_filters_reveal_their_controls() {
        let (mut h, o, _) = made();
        o.set_mode(ObjectMode::Specification);
        o.refresh(&mut h);
        for c in o.specification() {
            assert_eq!(h.mode[&c], EE_SCREENS_SEPL_SHOWN);
        }
        assert_eq!(h.mode[&o.unit_list], EE_SCREENS_SEPL_HIDDEN);
        o.set_filter(&mut h, ObjectFilter::Attribute, FilterState::Negated);
        assert_eq!(o.model.lock().object_fields.filters[ObjectFilter::Attribute as usize], FilterState::Negated);
        o.set_filter(&mut h, ObjectFilter::Attribute, FilterState::Off);
        assert_eq!(o.model.lock().object_fields.filters[ObjectFilter::Attribute as usize], FilterState::Off);
        o.set_filter(&mut h, ObjectFilter::SelectedBy, FilterState::On);
        assert_eq!(o.model.lock().object_fields.filters[ObjectFilter::SelectedBy as usize], FilterState::On);
        o.hide(&mut h);
        assert_eq!(h.mode[&o.group_combo], EE_SCREENS_SEPL_HIDDEN);
    }

    #[test]
    fn every_filter_cycles_on_negated_off_and_toggles_its_companion() {
        let (mut h, o, _) = made();
        for (filter, child) in ObjectFilter::ALL.into_iter().zip([o.area_combo, o.near_object, 0, 0, 0, 0]) {
            for state in [FilterState::On, FilterState::Negated, FilterState::Off] {
                o.cycle_filter(&mut h, filter);
                assert_eq!(o.model.lock().object_fields.filters[filter as usize], state);
                if child == 0 {
                    continue;
                }
                assert_eq!(
                    h.mode[&child],
                    if state == FilterState::Off { EE_SCREENS_SEPL_HIDDEN } else { EE_SCREENS_SEPL_SHOWN }
                );
            }
        }
    }

    #[test]
    fn fixed_choices_round_trip_and_ignore_invalid_rows() {
        let (mut h, o, _) = made();
        h.fields.insert((2, EE_SCREENS_SEOB_F_NEAR_MODE), 2);
        h.fields.insert((2, EE_SCREENS_SEOB_F_ATTRIBUTE), 74);
        o.load(&mut h, 1, |mode| o.set_mode(mode));
        {
            let mut model = o.model.lock();
            ObjectChoice::Proximity.select(&mut model.object_fields, 3);
            ObjectChoice::Attribute.select(&mut model.object_fields, u32::MAX);
        }
        o.store(&mut h, 2);
        assert_eq!(h.fields[&(3, EE_SCREENS_SEOB_F_NEAR_MODE)], 2);
        assert_eq!(h.fields[&(3, EE_SCREENS_SEOB_F_ATTRIBUTE)], 74);
    }

    #[test]
    fn the_action_names_lose_their_nul() {
        assert_eq!(action_name(0), b"Invalid");
        assert_eq!(action_name(-7), b"");
    }

    #[test]
    fn state_choices_round_trip_every_named_action_and_default_unknown_ids_to_the_first_row() {
        let (mut h, o, _) = made();
        let labels = ObjectChoice::State.labels(|_| unreachable!());
        assert_eq!(labels.len(), 24);
        for (line, (&id, label)) in EE_SCREENS_SEOB_ACTIONS.iter().zip(&labels).enumerate() {
            assert_eq!(ee_sim::units::script::action_id(label.as_bytes()), id);
            h.fields.insert((2, EE_SCREENS_SEOB_F_STATE), id);
            o.load(&mut h, 1, |mode| o.set_mode(mode));
            assert_eq!(o.model.lock().object_fields.state_line, Some(line as u32));
            o.store(&mut h, 2);
            assert_eq!(h.fields[&(3, EE_SCREENS_SEOB_F_STATE)], id);
        }
        h.fields.insert((2, EE_SCREENS_SEOB_F_STATE), -1);
        o.load(&mut h, 1, |mode| o.set_mode(mode));
        assert_eq!(o.model.lock().object_fields.state_line, Some(0));
        o.activate(&mut h);
        assert_eq!(o.model.lock().object_fields.state_line, None);
    }

    #[test]
    fn activate_builds_the_class_list_once() {
        let (mut h, o, _) = made();
        o.activate(&mut h);
        o.activate(&mut h);
        assert_eq!(*o.unit_types.borrow(), vec![0, 30, 10, 20]);
        let n = h.log.iter().filter(|l| l.0 == EE_SCREENS_SEOB_OP_CLASS_NAMES).count();
        assert_eq!(n, 1);
    }

    #[test]
    fn player_categories_and_numbered_players_round_trip_each_role() {
        let mut fields = ObjectFields { player_count: 2, ..Default::default() };
        for (role, ids) in [
            (ObjectPlayer::Owner, &[0, 1, 2, 5, 6, 7, 8][..]),
            (ObjectPlayer::VisibleBy, &[1, 2, 6, 7, 8][..]),
            (ObjectPlayer::SelectedBy, &[1, 7, 8][..]),
        ] {
            let list = role.list(&fields);
            assert_eq!(list.len() as usize, ids.len());
            for (line, &id) in ids.iter().enumerate() {
                role.load(&mut fields, id);
                assert_eq!(fields.player_lines[role as usize], Some(line as u32));
                assert_eq!(role.store(&fields), id);
            }
            assert_eq!(list.label(list.len() - 1, |_| b"Player %ld".to_vec()), b"Player 2");
        }
    }

    #[test]
    fn numeric_fields_preserve_the_five_character_limit_and_clamp_on_store() {
        let mut fields = ObjectFields::default();
        ObjectNumber::Minimum.edit(&mut fields, "12a34x");
        ObjectNumber::Maximum.edit(&mut fields, "");
        assert_eq!(&*fields.counts.min, "1234");
        assert_eq!(fields.counts.store(), (1234, 1234));
        ObjectNumber::AttributeMin.edit(&mut fields, "123456");
        ObjectNumber::AttributeMax.edit(&mut fields, "10");
        assert_eq!(fields.attributes.store(), (12345, 12345));
        assert_eq!(&*fields.attributes.max, "12345");
    }

    #[test]
    fn store_clamps_the_counts_and_maps_the_unit_sets() {
        let (mut h, o, _) = made();
        o.activate(&mut h);
        o.model.lock().object_fields.counts = ObjectRange::new(5, 3);
        o.model.lock().object_fields.attributes = ObjectRange::new(9, 12);
        h.sel.insert(o.group_combo, EE_SCREENS_SEOB_FAMILIES + 1);
        h.sel.insert(o.type_combo, 2);
        h.sel.insert(o.parent_combo, 1);
        o.set_filter(&mut h, ObjectFilter::Area, FilterState::On);
        o.set_filter(&mut h, ObjectFilter::Near, FilterState::Negated);
        // no area selected: the area check cleared; a near object: kept
        h.sel.insert(o.near_object, 0);
        o.store(&mut h, 4);
        let f = |h: &Rec, k| h.fields[&(5, k)];
        assert_eq!(&*o.model.lock().object_fields.counts.max, "5");
        assert_eq!((f(&h, EE_SCREENS_SEOB_F_MIN), f(&h, EE_SCREENS_SEOB_F_MAX)), (5, 5));
        assert_eq!((f(&h, EE_SCREENS_SEOB_F_ATTRIBUTE_MIN), f(&h, EE_SCREENS_SEOB_F_ATTRIBUTE_MAX)), (9, 12));
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_FAMILY), 3 + EE_SCREENS_SEOB_FAMILIES as i32);
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_CLASS), 10);
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_PARENT), 1);
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_IN_AREA_CHECK), 0);
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_NEAR_CHECK), 2);
        assert_eq!(f(&h, EE_SCREENS_SEOB_F_NEAR_OBJECT), 0);
        assert_eq!(h.fields.get(&(5, EE_SCREENS_SEOB_F_AREA)), None);
        // the min count raised to the max when it is the larger one
        o.model.lock().object_fields.counts = ObjectRange::new(1, 0);
        o.store(&mut h, 4);
        assert_eq!(&*o.model.lock().object_fields.counts.max, "1");
    }

    #[test]
    fn load_selects_within_the_lists_and_maps_the_sets_back() {
        let (mut h, o, _) = made();
        o.activate(&mut h);
        h.lines.insert(o.group_combo, 200);
        h.lines.insert(o.area_combo, 2);
        h.lines.insert(o.parent_combo, 3);
        h.lines.insert(o.near_object, 0);
        h.fields.insert((2, EE_SCREENS_SEOB_F_FAMILY), 3 + EE_SCREENS_SEOB_FAMILIES as i32);
        h.fields.insert((2, EE_SCREENS_SEOB_F_CLASS), 20);
        h.fields.insert((2, EE_SCREENS_SEOB_F_AREA), 5);
        h.fields.insert((2, EE_SCREENS_SEOB_F_PARENT), 2);
        h.fields.insert((2, EE_SCREENS_SEOB_F_NEAR_OBJECT), 1);
        h.fields.insert((2, EE_SCREENS_SEOB_F_HAS_STATE_CHECK), 2);
        o.load(&mut h, 1, |mode| o.set_mode(mode));
        assert_eq!(h.sel[&o.group_combo], EE_SCREENS_SEOB_FAMILIES + 1);
        assert_eq!(h.sel[&o.type_combo], 3);
        assert_eq!(h.sel[&o.area_combo], 0);
        assert_eq!(h.sel[&o.parent_combo], 2);
        assert_eq!(h.sel.get(&o.near_object), None);
        assert_eq!(o.model.lock().object_fields.filters[ObjectFilter::HasState as usize], FilterState::Negated);
        assert!(!o.is_select_on_map());
        // an unknown set: any family
        h.fields.insert((2, EE_SCREENS_SEOB_F_FAMILY), 2 + EE_SCREENS_SEOB_FAMILIES as i32);
        o.load(&mut h, 1, |_| panic!("unchanged mode must preserve selection"));
        assert_eq!(h.sel[&o.group_combo], 0);
    }

    #[test]
    fn update_selection_names_an_automatic_object() {
        let (mut h, o, _) = made();
        h.names.insert(1, b"<x>".to_vec());
        h.names.insert(2, b"Mine".to_vec());
        o.set_mode(ObjectMode::Map);
        h.selected = vec![(1234, b"Citizen".to_vec()), (7, b"Clubman".to_vec())];
        o.update_selection(&mut h, 0);
        assert_eq!(h.names[&1], b"<Citizen234+>");
        assert_eq!(*o.unit_ids.borrow(), vec![1234, 7]);
        h.selected.clear();
        o.update_selection(&mut h, 0);
        assert_eq!(h.names[&1], format!("<S{}>", EE_SCREENS_SEOB_IDS_NONE).into_bytes());
        // the specification: the parent, else the class, the family, the owner's units; dynamic
        o.set_mode(ObjectMode::Specification);
        o.model.lock().object_fields.dynamic = true;
        h.sel.insert(o.parent_combo, 2);
        o.update_selection(&mut h, 0);
        assert_eq!(h.names[&1], b"<#:Mine*>");
        o.model.lock().object_fields.dynamic = false;
        h.sel.insert(o.parent_combo, 0);
        h.sel.insert(o.type_combo, 0);
        h.sel.insert(o.group_combo, 4);
        o.update_selection(&mut h, 0);
        assert_eq!(h.names[&1], format!("<L{}.4>", o.group_combo).into_bytes());
        h.sel.insert(o.group_combo, 0);
        ObjectPlayer::Owner.select(&mut o.model.lock().object_fields, 1);
        o.update_selection(&mut h, 0);
        let want = format!("<S29051 S{}>", EE_SCREENS_SEOB_IDS_SE_UNIT_GROUP_UNITS);
        assert_eq!(h.names[&1], want.into_bytes());
        // a name of the person's own: kept
        o.update_selection(&mut h, 1);
        assert_eq!(h.names[&2], b"Mine");
    }

    #[test]
    fn delete_clears_the_selection_first_and_the_destructor_deletes_every_control() {
        let (mut h, o, _) = made();
        h.log.clear();
        o.list_op(&mut h, EE_SCREENS_SEOB_SM_DELETE, 2);
        assert_eq!(h.log[0].0, EE_SCREENS_SEOB_OP_CLEAR_SELECTION);
        assert_eq!((h.log[1].0, h.log[1].2[0], h.log[1].2[1]), (EE_SCREENS_SEOB_OP_SM, EE_SCREENS_SEOB_SM_DELETE, 3));
        h.log.clear();
        o.destroy(&mut h);
        let deleted: Vec<usize> = h.log.iter().filter(|l| l.0 == EE_SCREENS_SEPL_OP_DELETE).map(|l| l.1[0]).collect();
        assert_eq!(deleted.len(), 7);
        let mut sorted = deleted.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 7);
        assert_eq!(h.log.last().unwrap().0, EE_SCREENS_SEOB_OP_RELEASE);
    }
}
