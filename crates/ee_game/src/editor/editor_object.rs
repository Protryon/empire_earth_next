//! The scenario editor's trigger object screen (`EESETSObject`). The shared model owns the mode,
//! fields, unit list, and map selection gesture.
//! Store and load translate between the UI and the scenario
//! entry, including generated names and the selected unit IDs.
//!
//! Selection callbacks may re-enter the screen. Release the model lock before calling the host.

pub mod selection;
use ee_sim::scenario::fields::EeScenarioObjectFields;

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_players::NONE;
use selection::{Gesture, Pointer};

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

    fn from_field(value: u32) -> Self {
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

    fn field(self, object: &mut EeScenarioObjectFields) -> &mut u32 {
        match self {
            Self::Area => &mut object.mInAreaCheck,
            Self::Near => &mut object.mNearCheck,
            Self::Attribute => &mut object.mHasAttributeCheck,
            Self::VisibleBy => &mut object.mVisibleByCheck,
            Self::HasState => &mut object.mHasStateCheck,
            Self::SelectedBy => &mut object.mSelectedByCheck,
        }
    }
}

/// Both count and attribute ranges use five-digit numeric edits. Keep the empty state until store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectFields {
    pub font_height: u32,
    /// The scenario remembers these IDs even if the displayed list is cleared while switching modes.
    pub unit_ids: std::sync::Arc<[u32]>,
    pub unit_labels: std::sync::Arc<[String]>,
    pub unit_line: Option<usize>,
    pub families: ObjectTypes,
    pub classes: ObjectTypes,
    pub area_names: std::sync::Arc<[String]>,
    pub object_names: std::sync::Arc<[String]>,
    pub references: [Option<u32>; 3],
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

/// Preserve the original bytes for generated scenario names. The stored IDs differ
/// from row numbers for visible unit sets and alphabetically sorted unit classes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectTypes {
    entries: std::sync::Arc<[(u32, Vec<u8>)]>,
    pub line: usize,
}

impl ObjectTypes {
    pub fn labels(&self) -> Vec<String> {
        self.entries.iter().map(|(_, label)| String::from_utf8_lossy(label).into_owned()).collect()
    }

    fn load(&mut self, id: u32) {
        self.line = self.entries.iter().position(|(value, _)| *value == id).unwrap_or_default();
    }

    fn id(&self) -> u32 {
        self.entries.get(self.line).map_or(0, |(id, _)| *id)
    }

    fn name(&self) -> Option<Vec<u8>> {
        if self.line == 0 {
            None
        } else {
            self.entries.get(self.line).map(|(_, label)| label.clone())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectCategory {
    Family,
    Class,
}

impl ObjectCategory {
    pub fn select(self, fields: &mut ObjectFields, line: usize) {
        let list = match self {
            Self::Family => &mut fields.families,
            Self::Class => &mut fields.classes,
        };
        if line < list.entries.len() {
            list.line = line;
        }
    }
}

/// The scenario's objects, the editor's selected units and the mouse. An object is named by its place in the
/// scenario's list; nothing happens for one that is not there.
pub trait ObjectHost {
    /// The trigger tab's text box hidden and its alphabetical sort shown.
    fn activate(&mut self, sim_world: &mut ee_sim::World);
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World);
    /// The object's numbers (all zero for a missing one).
    fn fields(&mut self, entry: u32, sim_world: &ee_sim::World) -> EeScenarioObjectFields;
    fn edit(&mut self, entry: u32, edit: &mut dyn FnMut(&mut EeScenarioObjectFields), sim_world: &mut ee_sim::World);
    /// The scenario keeps its own record of each object's parent.
    fn set_parent(&mut self, entry: u32, parent: u32, sim_world: &mut ee_sim::World);
    fn name(&mut self, entry: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>>;
    /// The object's name shown on the trigger tab / taken from it / changed and shown.
    fn show_name(&mut self, entry: u32, sim_world: &ee_sim::World);
    fn store_name(&mut self, entry: u32, sim_world: &mut ee_sim::World);
    fn rename(&mut self, entry: u32, name: &[u8], sim_world: &mut ee_sim::World);
    fn store_units(&mut self, entry: u32, ids: &[u32], sim_world: &mut ee_sim::World);
    fn restore_units(&mut self, entry: u32, sim_world: &mut ee_sim::World);

    /// The units selected in the editor.
    fn clear_selection(&mut self, sim_world: &mut ee_sim::World);
    fn selected_ids(&mut self, sim_world: &ee_sim::World) -> Vec<u32>;
    /// The class name of the selected unit `index`.
    fn selected_class_name(&mut self, index: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>>;

    fn player_count(&mut self) -> u32;
    /// A language string (empty when there is none).
    fn string(&mut self, id: u32) -> Vec<u8>;
    fn pointer(&self) -> Pointer;
    fn gesture(&mut self, gesture: Gesture, sim_world: &mut ee_sim::World);

    fn unit_sets(&mut self, sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)>;
    fn object_classes(&mut self, sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)>;
    fn scenario_names(&mut self, kind: ee_sim::scenario::lists::NameList, sim_world: &mut ee_sim::World)
        -> Vec<String>;
}

/// The parent and proximity lists share the scenario's object names, including built-ins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectReference {
    Area,
    Near,
    Parent,
}

impl ObjectReference {
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0x847 => Some(Self::Area),
            0x854 => Some(Self::Near),
            0x859 => Some(Self::Parent),
            _ => None,
        }
    }

    pub fn names(self, fields: &ObjectFields) -> &[String] {
        if self == Self::Area {
            &fields.area_names
        } else {
            &fields.object_names
        }
    }

    pub fn select(self, fields: &mut ObjectFields, line: u32) {
        if (line as usize) < self.names(fields).len() {
            fields.references[self as usize] = Some(line);
        }
    }

    fn load(self, fields: &mut ObjectFields, line: u32) {
        let len = self.names(fields).len();
        fields.references[self as usize] = match len {
            0 => None,
            _ if (line as usize) < len => Some(line),
            _ => Some(0),
        };
    }
}

impl ObjectFields {
    pub fn cycle(&mut self, filter: ObjectFilter) {
        let state = &mut self.filters[filter as usize];
        *state = state.next();
    }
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

    pub(crate) fn list(self, fields: &ObjectFields) -> crate::editor::editor_players::PlayerList {
        let flags = match self {
            Self::Owner => 0xe7,
            Self::VisibleBy => 0xc6,
            Self::SelectedBy => 0x82,
        };
        crate::editor::editor_players::PlayerList { flags, count: fields.player_count }
    }

    pub fn select(self, fields: &mut ObjectFields, line: u32) {
        if line < self.list(fields).len() {
            fields.player_lines[self as usize] = Some(line);
        }
    }

    fn load(self, fields: &mut ObjectFields, player: u32) {
        self.select(fields, self.list(fields).line_of(player));
    }

    fn store(self, fields: &ObjectFields) -> u32 {
        self.list(fields).player_of(fields.player_lines[self as usize].unwrap_or(NONE))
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
    fn new(min: u32, max: u32) -> Self {
        Self { min: numeric_edit(&min.to_string()), max: numeric_edit(&max.to_string()) }
    }

    fn store(&mut self) -> (u32, u32) {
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
    model: SharedEditorModel,
}

impl Object {
    /// Create the map selection tool, preserving the original control indices for later panels.
    pub(crate) fn new<H: ObjectHost + ?Sized>(
        h: &mut H,
        index: &mut u32,
        model: SharedEditorModel,
        font_height: f32,
        sim_world: &mut ee_sim::World,
    ) -> Object {
        let o = Object { model };
        let view = h.pointer().view;
        o.model.edit().object_selection = selection::Selection::new(*index, view);
        use crate::editor::editor_selt::{c_format, EeScreensSeltArg};
        use crate::editor::editor_seplx::{EE_SCREENS_SEPX_IDS_SET, EE_SCREENS_SEPX_IDS_UNIT_FAMILY_FIRST};
        let mut families: Vec<_> = (0..EE_SCREENS_SEOB_FAMILIES)
            .map(|id| (id, h.string(EE_SCREENS_SEPX_IDS_UNIT_FAMILY_FIRST as u32 + id)))
            .collect();
        let format = h.string(EE_SCREENS_SEPX_IDS_SET as u32);
        for (id, name) in h.unit_sets(sim_world) {
            let label = c_format(&format, &[EeScreensSeltArg::Text(&name)]);
            families.push((EE_SCREENS_SEOB_FAMILIES + id, label));
        }
        {
            let mut model = o.model.edit();
            model.object_fields.families.entries = families.into();
            model.object_fields.font_height = font_height as u32;
        }
        *index += 37;
        o.set_mode(ObjectMode::Map);
        o
    }

    pub(super) fn cancel_active_selection(&self) -> bool {
        self.model.edit().object_selection.cancel()
    }

    pub fn destroy<H: ObjectHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.cancel_selection(h, sim_world);
    }

    pub(crate) fn cancel_selection<H: ObjectHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let active = self.cancel_active_selection();
        if active {
            h.gesture(Gesture::Cancel, sim_world);
        }
    }

    pub fn clear_unit_ids(&self) {
        self.model.edit().object_fields.unit_ids = Default::default();
    }

    pub fn clear_unit_list(&self) {
        let mut m = self.model.edit();
        m.object_fields.unit_labels = Default::default();
        m.object_fields.unit_line = None;
    }

    /// `Deactivate`: the editor's selection cleared.
    pub fn deactivate<H: ObjectHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.cancel_selection(h, sim_world);
        h.clear_selection(sim_world);
    }

    /// The scenario's object list changed; the editor's selection is cleared before an object is deleted.
    pub fn edit_list<H: ObjectHost + ?Sized>(&self, h: &mut H, edit: ListEdit, sim_world: &mut ee_sim::World) {
        if matches!(edit, ListEdit::Delete(_)) {
            h.clear_selection(sim_world);
        }
        h.edit_list(edit, sim_world);
    }

    /// Activate the player and area lists, populate unit classes once, and clear the action selection.
    pub fn activate<H: ObjectHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let players = h.player_count();
        h.activate(sim_world);
        {
            let mut model = self.model.edit();
            model.object_fields.player_count = players;
            model.object_fields.player_lines = [None; 3];
        }
        let areas = h.scenario_names(ee_sim::scenario::lists::NameList::Areas, sim_world);
        {
            let mut model = self.model.edit();
            model.object_fields.area_names = areas.into();
            model.object_fields.references[ObjectReference::Area as usize] = None;
        }
        if self.model.edit().object_fields.classes.entries.is_empty() {
            let mut classes = h.object_classes(sim_world);
            classes.truncate(4096);
            self.model.edit().object_fields.classes.entries = classes.into();
        }
        self.model.edit().object_fields.state_line = None;
    }

    /// `Store`: the controls written into the scenario object of the entry `selection`: its name (the trigger
    /// screen's), the mode, the picked units, the counts (the larger kept no smaller than the other), dynamic, the
    /// owner, family (a unit set by its manager's index), class, parent, the filters and their values.
    pub fn store<H: ObjectHost + ?Sized>(&self, h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
        let e = selection.wrapping_add(1);
        h.store_name(e, sim_world);
        let on_map = self.is_select_on_map();
        let (fields, counts, attributes) = {
            let mut model = self.model.edit();
            let counts = model.object_fields.counts.store();
            let attributes = model.object_fields.attributes.store();
            (model.object_fields.clone(), counts, attributes)
        };
        h.store_units(e, &fields.unit_ids, sim_world);
        h.edit(
            e,
            &mut |object| {
                object.mIsSelectOnMap = on_map;
                (object.mMinCount, object.mMaxCount) = counts;
                object.mIsDynamic = fields.dynamic;
                object.mOwner = ObjectPlayer::Owner.store(&fields);
                object.mFamily = fields.families.id();
                object.mClass = fields.classes.id();
            },
            sim_world,
        );
        h.set_parent(e, fields.references[ObjectReference::Parent as usize].unwrap_or(NONE), sim_world);
        h.edit(
            e,
            &mut |object| {
                for filter in ObjectFilter::ALL {
                    *filter.field(object) = fields.filters[filter as usize] as u32;
                }
                // without an area or a near object there is nothing to check
                match fields.references[ObjectReference::Area as usize] {
                    Some(area) => object.mArea = area,
                    None => object.mInAreaCheck = 0,
                }
                object.mNearMode = fields.proximity;
                match fields.references[ObjectReference::Near as usize] {
                    Some(near) => object.mNearObject = near,
                    None => object.mNearCheck = 0,
                }
                object.mAttribute = fields.attribute;
                (object.mAttributeMin, object.mAttributeMax) = attributes;
                object.mIsAttributePercent = fields.percent;
                object.mVisibleByPlayer = ObjectPlayer::VisibleBy.store(&fields);
                object.mState = fields.state_line.map_or(0, |line| EE_SCREENS_SEOB_ACTIONS[line as usize] as u32);
                object.mSelectedByPlayer = ObjectPlayer::SelectedBy.store(&fields);
            },
            sim_world,
        );
    }

    /// `Load`: the object lists, then the controls from the scenario object of the entry `selection` (a value past
    /// its list selects the first line), the picked units selected in the editor, the name regenerated.
    pub fn load<H: ObjectHost + ?Sized>(
        &self,
        h: &mut H,
        selection: u32,
        mode_changed: impl FnOnce(ObjectMode, &mut ee_sim::World),
        sim_world: &mut ee_sim::World,
    ) {
        let e = selection.wrapping_add(1);
        self.cancel_selection(h, sim_world);
        let objects = h.scenario_names(ee_sim::scenario::lists::NameList::Objects, sim_world);
        {
            let mut model = self.model.edit();
            model.object_fields.object_names = objects.into();
            model.object_fields.references[ObjectReference::Parent as usize] = None;
            model.object_fields.references[ObjectReference::Near as usize] = None;
        }
        h.show_name(e, sim_world);
        let mode = if h.fields(e, sim_world).mIsSelectOnMap { ObjectMode::Map } else { ObjectMode::Specification };
        // A radio change used to synchronously clear the old selection and update the generated name.
        if self.model.edit().object_mode != mode {
            mode_changed(mode, sim_world);
        }
        h.clear_selection(sim_world);
        self.clear_unit_ids();
        h.restore_units(e, sim_world);
        let mut object = h.fields(e, sim_world);
        {
            let mut model = self.model.edit();
            let fields = &mut model.object_fields;
            fields.counts = ObjectRange::new(object.mMinCount, object.mMaxCount);
            fields.dynamic = object.mIsDynamic;
            ObjectPlayer::Owner.load(fields, object.mOwner);
            fields.families.load(object.mFamily);
            fields.classes.load(object.mClass);
            for filter in ObjectFilter::ALL {
                fields.filters[filter as usize] = FilterState::from_field(*filter.field(&mut object));
            }
            ObjectReference::Area.load(fields, object.mArea);
            ObjectReference::Near.load(fields, object.mNearObject);
            ObjectReference::Parent.load(fields, object.mParent);
            ObjectChoice::Proximity.select(fields, object.mNearMode);
            ObjectChoice::Attribute.select(fields, object.mAttribute);
            fields.attributes = ObjectRange::new(object.mAttributeMin, object.mAttributeMax);
            fields.percent = object.mIsAttributePercent;
            ObjectPlayer::VisibleBy.load(fields, object.mVisibleByPlayer);
            let line = EE_SCREENS_SEOB_ACTIONS.iter().position(|&id| id as u32 == object.mState).unwrap_or(0);
            fields.state_line = Some(line as u32);
            ObjectPlayer::SelectedBy.load(fields, object.mSelectedByPlayer);
        }
        self.update_selection(h, selection, sim_world);
    }

    /// `UpdateSelection`: in the pick-on-map mode the editor's selected units listed (their ids kept); then an
    /// object named automatically (`<...>`) is renamed: from its units (the first one's class and id % 1000, "+"
    /// for more), else from its parent ("#:" and its name), its class, its family or its owner's units, "*" when
    /// dynamic.
    pub fn update_selection<H: ObjectHost + ?Sized>(&self, h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
        let map = self.is_select_on_map();
        if map {
            let ids = h.selected_ids(sim_world);
            let mut labels = Vec::with_capacity(ids.len());
            let mut label = String::new();
            for i in 0..ids.len() as u32 {
                // A missing class resource leaves the previous name in the original's buffer.
                if let Some(name) = h.selected_class_name(i, sim_world) {
                    label = String::from_utf8_lossy(&name).into_owned();
                }
                labels.push(label.clone());
            }
            let mut m = self.model.edit();
            m.object_fields.unit_ids = ids.into();
            m.object_fields.unit_labels = labels.into();
            m.object_fields.unit_line = None;
        }
        let e = selection.wrapping_add(1);
        let Some(name) = h.name(e, sim_world) else { return };
        if name.first() != Some(&b'<') {
            return;
        }
        let mut type_name: Vec<u8>;
        if self.is_select_on_map() {
            let ids = h.selected_ids(sim_world);
            if let Some(id) = ids.first() {
                type_name = h.selected_class_name(0, sim_world).unwrap_or_default();
                type_name.extend_from_slice(format!("{}", id % 1000).as_bytes());
            } else {
                type_name = h.string(EE_SCREENS_SEOB_IDS_NONE);
            }
            if ids.len() > 1 {
                type_name.push(b'+');
            }
        } else {
            let parent = self.model.edit().object_fields.references[ObjectReference::Parent as usize].unwrap_or(NONE);
            if parent == 0 {
                let selected = {
                    let m = self.model.edit();
                    m.object_fields.classes.name().or_else(|| m.object_fields.families.name())
                };
                if let Some(name) = selected {
                    type_name = name;
                } else {
                    let (list, row) = {
                        let m = self.model.edit();
                        let fields = &m.object_fields;
                        (ObjectPlayer::Owner.list(fields), fields.player_lines[ObjectPlayer::Owner as usize])
                    };
                    type_name = list.label(row.unwrap_or(NONE), |id| h.string(id));
                    type_name.push(b' ');
                    type_name.extend(h.string(EE_SCREENS_SEOB_IDS_SE_UNIT_GROUP_UNITS));
                }
            } else {
                type_name = b"#:".to_vec();
                type_name.extend(h.name(parent, sim_world).unwrap_or_default());
            }
            if self.model.edit().object_fields.dynamic {
                type_name.push(b'*');
            }
        }
        let mut name = vec![b'<'];
        name.extend(type_name);
        name.push(b'>');
        h.rename(e, &name, sim_world);
    }

    pub fn is_select_on_map(&self) -> bool {
        self.model.edit().object_mode == ObjectMode::Map
    }

    pub fn set_mode(&self, mode: ObjectMode) {
        self.model.edit().object_mode = mode;
    }

    /// The editor sends pointer samples while the map-selection page is active.
    pub fn mouse_move<H: ObjectHost + ?Sized>(&self, h: &mut H, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        if !self.is_select_on_map() {
            self.cancel_selection(h, sim_world);
            return;
        }
        let input = h.pointer();
        let gesture = self.model.edit().object_selection.update(ee_base::math::types::Ge2DPoint { x, y }, input);
        if let Some(gesture) = gesture {
            h.gesture(gesture, sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Rec {
        class_reads: usize,
        pointer: Pointer,
        gestures: Vec<Gesture>,
        fields: HashMap<u32, EeScenarioObjectFields>,
        names: HashMap<u32, Vec<u8>>,
        selected: Vec<(u32, Vec<u8>)>,
        stored: HashMap<u32, Vec<u32>>,
        did: Vec<Did>,
    }

    #[derive(Debug, PartialEq)]
    enum Did {
        ClearSelection,
        List(ListEdit),
    }

    impl ObjectHost for Rec {
        fn activate(&mut self, _: &mut ee_sim::World) {}
        fn edit_list(&mut self, edit: ListEdit, _: &mut ee_sim::World) {
            self.did.push(Did::List(edit));
        }
        fn fields(&mut self, entry: u32, _: &ee_sim::World) -> EeScenarioObjectFields {
            self.fields.get(&entry).copied().unwrap_or_default()
        }
        fn edit(&mut self, entry: u32, edit: &mut dyn FnMut(&mut EeScenarioObjectFields), _: &mut ee_sim::World) {
            edit(self.fields.entry(entry).or_default());
        }
        fn set_parent(&mut self, entry: u32, parent: u32, _: &mut ee_sim::World) {
            self.fields.entry(entry).or_default().mParent = parent;
        }
        fn name(&mut self, entry: u32, _: &ee_sim::World) -> Option<Vec<u8>> {
            self.names.get(&entry).cloned()
        }
        fn show_name(&mut self, _: u32, _: &ee_sim::World) {}
        fn store_name(&mut self, _: u32, _: &mut ee_sim::World) {}
        fn rename(&mut self, entry: u32, name: &[u8], _: &mut ee_sim::World) {
            self.names.insert(entry, name.to_vec());
        }
        fn clear_selection(&mut self, _: &mut ee_sim::World) {
            self.did.push(Did::ClearSelection);
        }
        fn selected_ids(&mut self, _: &ee_sim::World) -> Vec<u32> {
            self.selected.iter().map(|(id, _)| *id).collect()
        }
        fn selected_class_name(&mut self, index: u32, _: &ee_sim::World) -> Option<Vec<u8>> {
            Some(self.selected[index as usize].1.clone()).filter(|name| !name.is_empty())
        }
        fn player_count(&mut self) -> u32 {
            0
        }
        fn string(&mut self, id: u32) -> Vec<u8> {
            if id == 30481 {
                b"Set: %s".to_vec()
            } else {
                format!("S{id}").into_bytes()
            }
        }
        fn store_units(&mut self, entry: u32, ids: &[u32], _sim_world: &mut ee_sim::World) {
            self.stored.insert(entry, ids.to_vec());
        }
        fn restore_units(&mut self, entry: u32, _sim_world: &mut ee_sim::World) {
            if let Some(ids) = self.stored.get(&entry) {
                self.selected = ids.iter().map(|&id| (id, format!("Unit {id}").into_bytes())).collect();
            }
        }

        fn pointer(&self) -> Pointer {
            self.pointer
        }
        fn gesture(&mut self, gesture: Gesture, _sim_world: &mut ee_sim::World) {
            self.gestures.push(gesture);
        }

        fn unit_sets(&mut self, _sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)> {
            vec![(1, b"Ships".to_vec()), (3, b"Ground".to_vec())]
        }
        fn object_classes(&mut self, _sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)> {
            self.class_reads += 1;
            [0, 30, 10, 20].into_iter().map(|id| (id, format!("Class{id}").into_bytes())).collect()
        }
        fn scenario_names(
            &mut self,
            kind: ee_sim::scenario::lists::NameList,
            _sim_world: &mut ee_sim::World,
        ) -> Vec<String> {
            if kind == ee_sim::scenario::lists::NameList::Areas {
                vec!["Off Map".into(), "A".into()]
            } else {
                vec!["None".into(), "B".into(), "C".into()]
            }
        }
    }

    impl Rec {
        fn object(&mut self, entry: u32) -> &mut EeScenarioObjectFields {
            self.fields.entry(entry).or_default()
        }
    }

    fn made(sim_world: &mut ee_sim::World) -> (Rec, Object, u32) {
        let mut h = Rec::default();
        let mut index = 227;
        let o = Object::new(&mut h, &mut index, SharedEditorModel::default(), 16.0, sim_world);
        (h, o, index)
    }

    #[test]
    fn the_selection_tool_preserves_control_indices_and_loads_families() {
        let sim_world = &mut ee_sim::World::new();
        let (_, o, index) = made(sim_world);
        assert_eq!(index, 264);
        assert!(o.is_select_on_map());
        // the family combo: the unit sets 1 and 3 listed
        let f = o.model.edit().object_fields.families.clone();
        assert_eq!(f.entries.len(), EE_SCREENS_SEOB_FAMILIES as usize + 2);
        assert_eq!(f.entries[117], (118, b"Set: Ships".to_vec()));
        assert_eq!(f.entries[118], (120, b"Set: Ground".to_vec()));
    }

    #[test]
    fn unit_list_preserves_order_and_last_found_name_and_clears_selection() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        h.selected = vec![(7, b"Pike".to_vec()), (2, vec![]), (3, b"Citizen".to_vec())];
        o.update_selection(&mut h, 0, sim_world);
        assert_eq!(&*o.model.edit().object_fields.unit_labels, ["Pike", "Pike", "Citizen"]);
        assert_eq!(&*o.model.edit().object_fields.unit_ids, [7, 2, 3]);
        o.model.edit().object_fields.unit_line = Some(2);
        o.clear_unit_list();
        assert!(o.model.edit().object_fields.unit_labels.is_empty());
        assert_eq!(o.model.edit().object_fields.unit_line, None);
    }

    #[test]
    fn stored_map_units_round_trip_in_order_independently_of_the_display_list() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        h.selected = vec![(8, b"Citizen".to_vec()), (2, b"Pike".to_vec())];
        o.update_selection(&mut h, 0, sim_world);
        o.clear_unit_list();
        o.store(&mut h, 0, sim_world);
        assert_eq!(h.stored[&1], [8, 2]);
        o.clear_unit_ids();
        h.selected.clear();
        o.load(&mut h, 0, |mode, _| o.set_mode(mode), sim_world);
        let restored = o.model.edit().object_fields.clone();
        assert_eq!(&*restored.unit_ids, [8, 2]);
        assert_eq!(&*restored.unit_labels, ["Unit 8", "Unit 2"]);
        o.clear_unit_ids();
        o.store(&mut h, 0, sim_world);
        assert!(h.stored[&1].is_empty());
        assert_eq!(&*restored.unit_ids, [8, 2]);
    }

    #[test]
    fn every_filter_cycles_on_negated_off() {
        let mut fields = ObjectFields::default();
        for filter in ObjectFilter::ALL {
            for state in [FilterState::On, FilterState::Negated, FilterState::Off] {
                fields.cycle(filter);
                assert_eq!(fields.filters[filter as usize], state);
            }
        }
        ObjectReference::Near.load(&mut fields, 123);
        assert_eq!(fields.references[ObjectReference::Near as usize], None);
    }

    #[test]
    fn fixed_choices_round_trip_and_ignore_invalid_rows() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        h.object(2).mNearMode = 2;
        h.object(2).mAttribute = 74;
        o.load(&mut h, 1, |mode, _| o.set_mode(mode), sim_world);
        {
            let mut model = o.model.edit();
            ObjectChoice::Proximity.select(&mut model.object_fields, 3);
            ObjectChoice::Attribute.select(&mut model.object_fields, u32::MAX);
        }
        o.store(&mut h, 2, sim_world);
        assert_eq!(h.object(3).mNearMode, 2);
        assert_eq!(h.object(3).mAttribute, 74);
    }

    #[test]
    fn the_action_names_lose_their_nul() {
        assert_eq!(action_name(0), b"Invalid");
        assert_eq!(action_name(-7), b"");
    }

    #[test]
    fn state_choices_round_trip_every_named_action_and_default_unknown_ids_to_the_first_row() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        let labels = ObjectChoice::State.labels(|_| unreachable!());
        assert_eq!(labels.len(), 24);
        for (line, (&id, label)) in EE_SCREENS_SEOB_ACTIONS.iter().zip(&labels).enumerate() {
            assert_eq!(ee_sim::units::script::action_id(label.as_bytes()), id);
            h.object(2).mState = id as u32;
            o.load(&mut h, 1, |mode, _| o.set_mode(mode), sim_world);
            assert_eq!(o.model.edit().object_fields.state_line, Some(line as u32));
            o.store(&mut h, 2, sim_world);
            assert_eq!(h.object(3).mState, id as u32);
        }
        h.object(2).mState = u32::MAX;
        o.load(&mut h, 1, |mode, _| o.set_mode(mode), sim_world);
        assert_eq!(o.model.edit().object_fields.state_line, Some(0));
        o.activate(&mut h, sim_world);
        assert_eq!(o.model.edit().object_fields.state_line, None);
    }

    #[test]
    fn activate_builds_the_class_list_once() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        o.activate(&mut h, sim_world);
        o.activate(&mut h, sim_world);
        assert_eq!(h.class_reads, 1);
        assert_eq!(o.model.edit().object_fields.classes.labels(), ["Class0", "Class30", "Class10", "Class20"]);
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
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        o.activate(&mut h, sim_world);
        o.model.edit().object_fields.counts = ObjectRange::new(5, 3);
        o.model.edit().object_fields.attributes = ObjectRange::new(9, 12);
        ObjectCategory::Family.select(&mut o.model.edit().object_fields, EE_SCREENS_SEOB_FAMILIES as usize + 1);
        ObjectCategory::Class.select(&mut o.model.edit().object_fields, 2);
        o.model.edit().object_fields.references[ObjectReference::Parent as usize] = Some(1);
        o.model.edit().object_fields.filters[ObjectFilter::Area as usize] = FilterState::On;
        o.model.edit().object_fields.filters[ObjectFilter::Near as usize] = FilterState::Negated;
        // no area selected: the area check cleared; a near object: kept
        o.model.edit().object_fields.references[ObjectReference::Near as usize] = Some(0);
        o.store(&mut h, 4, sim_world);
        let object = *h.object(5);
        assert_eq!(&*o.model.edit().object_fields.counts.max, "5");
        assert_eq!((object.mMinCount, object.mMaxCount), (5, 5));
        assert_eq!((object.mAttributeMin, object.mAttributeMax), (9, 12));
        assert_eq!(object.mFamily, 3 + EE_SCREENS_SEOB_FAMILIES);
        assert_eq!(object.mClass, 10);
        assert_eq!(object.mParent, 1);
        assert_eq!(object.mInAreaCheck, 0);
        assert_eq!(object.mNearCheck, 2);
        assert_eq!(object.mNearObject, 0);
        assert_eq!(object.mArea, 0);
        // the min count raised to the max when it is the larger one
        o.model.edit().object_fields.counts = ObjectRange::new(1, 0);
        o.store(&mut h, 4, sim_world);
        assert_eq!(&*o.model.edit().object_fields.counts.max, "1");
    }

    #[test]
    fn load_selects_within_the_lists_and_maps_the_sets_back() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        o.activate(&mut h, sim_world);
        h.object(2).mFamily = 3 + EE_SCREENS_SEOB_FAMILIES;
        h.object(2).mClass = 20;
        h.object(2).mArea = 5;
        h.object(2).mParent = 2;
        h.object(2).mNearObject = 1;
        h.object(2).mHasStateCheck = 2;
        o.load(&mut h, 1, |mode, _| o.set_mode(mode), sim_world);
        assert_eq!(o.model.edit().object_fields.families.line, EE_SCREENS_SEOB_FAMILIES as usize + 1);
        assert_eq!(o.model.edit().object_fields.classes.line, 3);
        assert_eq!(o.model.edit().object_fields.references, [Some(0), Some(1), Some(2)]);
        assert_eq!(o.model.edit().object_fields.filters[ObjectFilter::HasState as usize], FilterState::Negated);
        assert!(!o.is_select_on_map());
        // an unknown set: any family
        h.object(2).mFamily = 2 + EE_SCREENS_SEOB_FAMILIES;
        o.load(&mut h, 1, |_, _| panic!("unchanged mode must preserve selection"), sim_world);
        assert_eq!(o.model.edit().object_fields.families.line, 0);
    }

    #[test]
    fn update_selection_names_an_automatic_object() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        h.names.insert(1, b"<x>".to_vec());
        h.names.insert(2, b"Mine".to_vec());
        o.set_mode(ObjectMode::Map);
        h.selected = vec![(1234, b"Citizen".to_vec()), (7, b"Clubman".to_vec())];
        o.update_selection(&mut h, 0, sim_world);
        assert_eq!(h.names[&1], b"<Citizen234+>");
        assert_eq!(&*o.model.edit().object_fields.unit_ids, [1234, 7]);
        h.selected.clear();
        o.update_selection(&mut h, 0, sim_world);
        assert_eq!(h.names[&1], format!("<S{}>", EE_SCREENS_SEOB_IDS_NONE).into_bytes());
        // the specification: the parent, else the class, the family, the owner's units; dynamic
        o.set_mode(ObjectMode::Specification);
        o.model.edit().object_fields.dynamic = true;
        o.model.edit().object_fields.references[ObjectReference::Parent as usize] = Some(2);
        o.update_selection(&mut h, 0, sim_world);
        assert_eq!(h.names[&1], b"<#:Mine*>");
        o.model.edit().object_fields.dynamic = false;
        o.model.edit().object_fields.references[ObjectReference::Parent as usize] = Some(0);
        ObjectCategory::Class.select(&mut o.model.edit().object_fields, 0);
        ObjectCategory::Family.select(&mut o.model.edit().object_fields, 4);
        o.update_selection(&mut h, 0, sim_world);
        assert_eq!(h.names[&1], b"<S31955>");
        ObjectCategory::Family.select(&mut o.model.edit().object_fields, 0);
        ObjectPlayer::Owner.select(&mut o.model.edit().object_fields, 1);
        o.update_selection(&mut h, 0, sim_world);
        let want = format!("<S29051 S{}>", EE_SCREENS_SEOB_IDS_SE_UNIT_GROUP_UNITS);
        assert_eq!(h.names[&1], want.into_bytes());
        // a name of the person's own: kept
        o.update_selection(&mut h, 1, sim_world);
        assert_eq!(h.names[&2], b"Mine");
    }

    #[test]
    fn the_object_screen_owns_map_gestures_only_while_selecting_on_the_map() {
        let sim_world = &mut ee_sim::World::new();
        use selection::Button;
        let (mut h, o, _) = made(sim_world);
        h.pointer.view.right = 200.;
        h.pointer.view.bottom = 150.;
        h.pointer.press = Some(Button::Left);
        o.set_mode(ObjectMode::Specification);
        o.mouse_move(&mut h, 30., 40., sim_world);
        assert!(h.gestures.is_empty());
        o.set_mode(ObjectMode::Map);
        o.mouse_move(&mut h, 30., 40., sim_world);
        h.pointer.press = None;
        h.pointer.held[0] = true;
        o.mouse_move(&mut h, 100., 70., sim_world);
        assert!(o.model.edit().object_selection.outline().is_some());
        o.deactivate(&mut h, sim_world);
        assert_eq!(h.gestures, [Gesture::Begin, Gesture::Cancel]);
        assert!(!o.model.edit().object_selection.active());
    }

    #[test]
    fn loading_another_map_object_cancels_the_previous_press_even_when_the_mode_is_unchanged() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        h.pointer.view.right = 200.;
        h.pointer.view.bottom = 150.;
        h.pointer.press = Some(selection::Button::Right);
        o.mouse_move(&mut h, 30., 40., sim_world);
        h.object(2).mIsSelectOnMap = true;
        o.load(&mut h, 1, |_, _| panic!("mode did not change"), sim_world);
        h.pointer.press = None;
        h.pointer.released[1] = true;
        o.mouse_move(&mut h, 30., 40., sim_world);
        assert_eq!(h.gestures, [Gesture::Begin, Gesture::Cancel]);
        assert!(!o.model.edit().object_selection.active());
    }

    #[test]
    fn delete_clears_the_selection_first_and_destruction_needs_no_control_callbacks() {
        let sim_world = &mut ee_sim::World::new();
        let (mut h, o, _) = made(sim_world);
        o.edit_list(&mut h, ListEdit::Duplicate(3), sim_world);
        o.edit_list(&mut h, ListEdit::Delete(3), sim_world);
        let want = [Did::List(ListEdit::Duplicate(3)), Did::ClearSelection, Did::List(ListEdit::Delete(3))];
        assert_eq!(h.did, want);
        h.did.clear();
        o.destroy(&mut h, sim_world);
        assert!(h.did.is_empty());
    }
}
