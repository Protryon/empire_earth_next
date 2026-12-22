//! The editor's events as the captured traces of the original hold them (`golden.rs`, `golden2.rs`): every host call
//! a number with two arguments and an answer. [`Captured`] turns the typed calls of the events' handlers into those
//! numbers, and [`dispatch_captured`] also runs the events only the original's toolkit controls sent, whose work the
//! iced editor's typed controls do now.

use super::*;

pub(super) const EE_SCREENS_SE_SHOW_TAB: u32 = 0x2401;
pub(super) const EE_SCREENS_SE_OBJECT_DETAIL: u32 = 0x240b;
pub(super) const EE_SCREENS_SE_OBJECT_CHECK: u32 = 0x240c;
pub(super) const EE_SCREENS_SE_OBJECT_UNIT_SELECT: u32 = 0x240d;
pub(super) const EE_SCREENS_SE_AREA_CHECK: u32 = 0x240e;
pub(super) const EE_SCREENS_SE_CHANGE_CONDITION_TYPE: u32 = 0x2410;
pub(super) const EE_SCREENS_SE_CONDITION_PLAYER_RESOURCE: u32 = 0x2417;
pub(super) const EE_SCREENS_SE_CHANGE_EFFECT_TYPE: u32 = 0x2411;
pub(super) const EE_SCREENS_SE_TRIGGER_OPERATOR: u32 = 0x2413;
pub(super) const EE_SCREENS_SE_TRIGGER_CONDITION_TIMER: u32 = 0x2414;
pub(super) const EE_SCREENS_SE_TRIGGER_CHANGE_INDEX: u32 = 0x2415;
pub(super) const EE_SCREENS_SE_TRIGGER_REMOVE: u32 = 0x2416;
pub(super) const EE_SCREENS_SE_ELEVATION_TOOL: u32 = 0x2424;
pub(super) const EE_SCREENS_SE_FIND_TEXT: u32 = 0x242e;

// ---- the traces' host calls (ee_screenscpp_se on the event's form, the editor's, and entity)

/// -> the entity's control id.
pub(super) const EE_SCREENS_SE_OP_ENTITY_ID: u32 = 1;
/// (method, arg) a call of the trigger tab (`EE_SCREENS_SE_TAB_*`).
pub(super) const EE_SCREENS_SE_OP_TAB: u32 = 2;
/// The scenario manager's debug ids flag toggled.
pub(super) const EE_SCREENS_SE_OP_TOGGLE_DEBUG_IDS: u32 = 3;
/// (flag) the object screen's select-on-map flag.
pub(super) const EE_SCREENS_SE_OP_OBJECT_SET_MAP: u32 = 4;
/// The object screen's `Refresh`.
pub(super) const EE_SCREENS_SE_OP_OBJECT_REFRESH: u32 = 5;
/// -> the object screen's `GetIsSelectOnMap`.
pub(super) const EE_SCREENS_SE_OP_OBJECT_IS_MAP: u32 = 6;
/// The UI manager's scenario editor form's `ClearSelection`.
pub(super) const EE_SCREENS_SE_OP_MANAGER_CLEAR_SELECTION: u32 = 7;
/// The object screen's `ClearUnitList`.
pub(super) const EE_SCREENS_SE_OP_OBJECT_CLEAR_UNIT_LIST: u32 = 8;
/// The event's form's `ClearSelection`.
pub(super) const EE_SCREENS_SE_OP_FORM_CLEAR_SELECTION: u32 = 9;
/// The object screen's unit ids cleared.
pub(super) const EE_SCREENS_SE_OP_OBJECT_CLEAR_IDS: u32 = 10;
/// The object screen's `UpdateSelection`.
pub(super) const EE_SCREENS_SE_OP_OBJECT_UPDATE_SELECTION: u32 = 11;
/// The object screen's `CheckChanged(entity)`.
pub(super) const EE_SCREENS_SE_OP_OBJECT_CHECK_CHANGED: u32 = 12;
/// -> the entity's (a string list's) current selection, `u32::MAX` when it has none.
pub(super) const EE_SCREENS_SE_OP_LIST_SELECTION: u32 = 13;
/// -> the editor's selected unit count.
pub(super) const EE_SCREENS_SE_OP_SELECTED_UNIT_COUNT: u32 = 14;
/// (index) a centre-camera action on the editor's selected unit.
pub(super) const EE_SCREENS_SE_OP_CENTER_ON_UNIT: u32 = 15;
/// -> the entity's (a combo box's) current selection, `u32::MAX` when it has none.
pub(super) const EE_SCREENS_SE_OP_COMBO_SELECTION: u32 = 16;
/// (flag) the area screen's rectangle mode.
pub(super) const EE_SCREENS_SE_OP_AREA_MODE: u32 = 17;
/// -> the area screen has a centre (kept for the next op).
pub(super) const EE_SCREENS_SE_OP_AREA_CENTER: u32 = 18;
/// A centre-camera action on the kept centre (each coordinate truncated to an integer).
pub(super) const EE_SCREENS_SE_OP_CENTER_ON_AREA: u32 = 19;
/// The condition screen's `ChangeConditionType`.
pub(super) const EE_SCREENS_SE_OP_CONDITION_TYPE: u32 = 20;
/// The effect screen's `ChangeEffectType`.
pub(super) const EE_SCREENS_SE_OP_EFFECT_TYPE: u32 = 21;
/// The effect screen's `ChangeEffectAction`.
pub(super) const EE_SCREENS_SE_OP_EFFECT_ACTION: u32 = 22;
/// (control id) the trigger screen's `ChangeOperator`.
pub(super) const EE_SCREENS_SE_OP_TRIGGER_OPERATOR: u32 = 23;
/// (step: 0 conditions back, 1 forward, 2 effects back, 3 forward) the trigger screen's pair index.
pub(super) const EE_SCREENS_SE_OP_TRIGGER_STEP: u32 = 24;
/// (control id) the trigger screen's `RemoveEntry`.
pub(super) const EE_SCREENS_SE_OP_TRIGGER_REMOVE: u32 = 25;
/// -> the entity (a check box) checked.
pub(super) const EE_SCREENS_SE_OP_CHECKED: u32 = 26;
/// (control id, mode) the form's control of the id (`GetControlById`) shown or hidden.
pub(super) const EE_SCREENS_SE_OP_SHOW: u32 = 27;

/// The unit tab's `ReselectUnitType`.
pub(super) const EE_SCREENS_SE_OP_UNIT_RESELECT: u32 = 28;
/// The player tab's `FillTechLists`.
pub(super) const EE_SCREENS_SE_OP_PLAYER_FILL_TECH: u32 = 29;
/// The camera's view turn the identity, its offset turn yaw 45 degrees, pitch -35.
pub(super) const EE_SCREENS_SE_OP_HOME_ROTATION: u32 = 30;
/// -> `OpenCivilizationBuilder` on the editor's civilization (its result).
pub(super) const EE_SCREENS_SE_OP_OPEN_CIV_BUILDER: u32 = 31;
/// The scenario manager loaded from "ScenarioTriggers.scn" (when it opens).
pub(super) const EE_SCREENS_SE_OP_LOAD_TRIGGERS: u32 = 32;
/// (control id) -> the form's slider's range value.
pub(super) const EE_SCREENS_SE_OP_RANGE: u32 = 33;
/// (control id, value) the form's text label's number.
pub(super) const EE_SCREENS_SE_OP_LABEL_NUMBER: u32 = 34;
/// The player tab's `RebuildTechLists`.
pub(super) const EE_SCREENS_SE_OP_PLAYER_REBUILD_TECH: u32 = 35;
/// -> the UI manager in the scenario editor.
pub(super) const EE_SCREENS_SE_OP_IN_EDITOR: u32 = 37;
/// (screen event code) the editor's `PostLoadEvent` of that screen event.
pub(super) const EE_SCREENS_SE_OP_POST_LOAD_EVENT: u32 = 38;
/// (kind: `EE_SCREENS_SE_ACTION_*`) the editor's action posted.
pub(super) const EE_SCREENS_SE_OP_POST_ACTION: u32 = 39;
/// The save question (Yes saves then exits, No exits, Cancel stays).
pub(super) const EE_SCREENS_SE_OP_ASK_EXIT: u32 = 40;
/// The editor exits once the save is done.
pub(super) const EE_SCREENS_SE_OP_EXIT_AFTER_SAVE: u32 = 41;
/// -> the entity's (an edit box's) line count.
pub(super) const EE_SCREENS_SE_OP_EDIT_LINES: u32 = 42;

/// The host's texts (`ee_screenscpp_se_text`): the entity's (an edit box's) line, a string of the game.
pub(super) const EE_SCREENS_SE_TEXT_EDIT_LINE: u32 = 0;
pub(super) const EE_SCREENS_SE_TEXT_STRING: u32 = 1;

/// The editor's actions (`EE_SCREENS_SE_OP_POST_ACTION`).
pub(super) const EE_SCREENS_SE_ACTION_SAVE: u32 = 0;
pub(super) const EE_SCREENS_SE_ACTION_TEST: u32 = 1;
pub(super) const EE_SCREENS_SE_ACTION_EXIT: u32 = 2;

/// The trigger tab's calls (`EE_SCREENS_SE_OP_TAB`'s method): `ShowTab(arg)`, then the argless ones.
pub(super) const EE_SCREENS_SE_TAB_SHOW: u32 = 0;
pub(super) const EE_SCREENS_SE_TAB_SELECT_ENTRY: u32 = 1;
pub(super) const EE_SCREENS_SE_TAB_NEW_ENTRY: u32 = 2;
pub(super) const EE_SCREENS_SE_TAB_DUPLICATE_ENTRY: u32 = 3;
pub(super) const EE_SCREENS_SE_TAB_DELETE_ENTRY: u32 = 4;
pub(super) const EE_SCREENS_SE_TAB_INC_PRIORITY: u32 = 5;
pub(super) const EE_SCREENS_SE_TAB_DEC_PRIORITY: u32 = 6;
pub(super) const EE_SCREENS_SE_TAB_ALPHA_SORT: u32 = 7;
pub(super) const EE_SCREENS_SE_TAB_SELECT_NAME: u32 = 8;

// the editor's control ids (editor_ids.rs)
const SE_OBJECT_UNITS_RADIO: u32 = 0x834;
pub(super) const SE_CONDITION_AMOUNT: u32 = 0x910;
const SE_CONDITION_USE_AMOUNT: u32 = 0x91a;
const SE_CONDITION_OTHER_PLAYER: u32 = 0x92f;
const SE_CONDITION_OTHER_ATTRIBUTE: u32 = 0x935;
const SE_TRIGGER_SECONDS_LABEL: u32 = 0x9cb;
const SE_TRIGGER_PREV_CONDITIONS: u32 = 0x9dc;
const SE_TRIGGER_NEXT_CONDITIONS: u32 = 0x9dd;
const SE_TRIGGER_PREV_EFFECTS: u32 = 0x9de;
const SE_TRIGGER_NEXT_EFFECTS: u32 = 0x9df;
const SE_TRIGGER_DURATION_BOX: u32 = 0x9e2;
const SE_ELEVATION_RAISE: u32 = 0x96;
const SE_ELEVATION_LOWER: u32 = 0x97;
const SE_ELEVATION_TITLE: u32 = 0x98;
const SE_ELEVATION_STRENGTH_TITLE: u32 = 0x99;
const SE_ELEVATION_SLIDER: u32 = 0x9d;
const SE_ELEVATION_STRENGTH_LABEL: u32 = 0x9f;
const SE_ELEVATION_LEVEL: u32 = 0xa0;
const SE_ELEVATION_STRENGTH_SLIDER: u32 = 0xa2;

/// A trace of numbered host calls.
pub(super) trait NumberedLog {
    fn call(&mut self, op: u32, a: u32, b: u32) -> u32;
    /// A text (`EE_SCREENS_SE_TEXT_*`).
    fn text(&mut self, which: u32, arg: u32) -> Vec<u8>;
    /// The entity's (an edit box's) text.
    fn set_edit_text(&mut self, text: &[u8]);
}

/// The host whose typed calls are numbered into `log`.
pub(super) struct Captured<L> {
    pub(super) log: L,
    /// The unit list was just cleared: the next selection cleared is the event's form's, not the manager's.
    unit_list_cleared: bool,
}

impl<L> Captured<L> {
    pub(super) fn new(log: L) -> Self {
        Captured { log, unit_list_cleared: false }
    }
}

impl<L: NumberedLog> SeHost for Captured<L> {
    fn trigger_tab(&mut self, command: TriggerCommand, _: &mut ee_sim::World) {
        let method = match command {
            TriggerCommand::SelectEntry => EE_SCREENS_SE_TAB_SELECT_ENTRY,
            TriggerCommand::NewEntry => EE_SCREENS_SE_TAB_NEW_ENTRY,
            TriggerCommand::DuplicateEntry => EE_SCREENS_SE_TAB_DUPLICATE_ENTRY,
            TriggerCommand::DeleteEntry => EE_SCREENS_SE_TAB_DELETE_ENTRY,
            TriggerCommand::IncPriority => EE_SCREENS_SE_TAB_INC_PRIORITY,
            TriggerCommand::DecPriority => EE_SCREENS_SE_TAB_DEC_PRIORITY,
            TriggerCommand::AlphaSort => EE_SCREENS_SE_TAB_ALPHA_SORT,
            TriggerCommand::SelectName => EE_SCREENS_SE_TAB_SELECT_NAME,
            _ => panic!("no event sends the trigger tab this command"),
        };
        self.log.call(EE_SCREENS_SE_OP_TAB, method, 0);
    }
    fn toggle_debug_ids(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_TOGGLE_DEBUG_IDS, 0, 0);
    }

    fn set_object_on_map(&mut self, on_map: bool, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_OBJECT_SET_MAP, on_map as u32, 0);
        // the page's controls laid out again (the iced page draws them from the mode)
        self.log.call(EE_SCREENS_SE_OP_OBJECT_REFRESH, 0, 0);
    }
    fn object_on_map(&mut self, _: &mut ee_sim::World) -> bool {
        self.log.call(EE_SCREENS_SE_OP_OBJECT_IS_MAP, 0, 0) != 0
    }
    fn clear_object_unit_list(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_OBJECT_CLEAR_UNIT_LIST, 0, 0);
        self.unit_list_cleared = true;
    }
    fn clear_object_unit_ids(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_OBJECT_CLEAR_IDS, 0, 0);
    }
    fn update_object_selection(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_OBJECT_UPDATE_SELECTION, 0, 0);
    }
    fn clear_selection(&mut self, _: &mut ee_sim::World) {
        let form = if core::mem::take(&mut self.unit_list_cleared) {
            EE_SCREENS_SE_OP_FORM_CLEAR_SELECTION
        } else {
            EE_SCREENS_SE_OP_MANAGER_CLEAR_SELECTION
        };
        self.log.call(form, 0, 0);
    }
    fn selected_unit_count(&mut self) -> u32 {
        self.log.call(EE_SCREENS_SE_OP_SELECTED_UNIT_COUNT, 0, 0)
    }
    fn center_on_unit(&mut self, index: u32, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_CENTER_ON_UNIT, index, 0);
    }

    fn area_center(&mut self) -> Option<[f32; 2]> {
        // (the traces keep the centre in the host)
        (self.log.call(EE_SCREENS_SE_OP_AREA_CENTER, 0, 0) != 0).then_some([0.0; 2])
    }
    fn center_on_area(&mut self, _: [f32; 2], _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_CENTER_ON_AREA, 0, 0);
    }
    fn change_effect_action(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_EFFECT_ACTION, 0, 0);
    }

    fn reselect_unit_type(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_UNIT_RESELECT, 0, 0);
    }
    fn fill_tech_lists(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_PLAYER_FILL_TECH, 0, 0);
    }
    fn rebuild_tech_lists(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_PLAYER_REBUILD_TECH, 0, 0);
    }
    fn home_rotation(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_HOME_ROTATION, 0, 0);
    }
    fn open_civ_builder(&mut self) -> i32 {
        self.log.call(EE_SCREENS_SE_OP_OPEN_CIV_BUILDER, 0, 0) as i32
    }
    fn load_triggers(&mut self, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_LOAD_TRIGGERS, 0, 0);
    }

    fn in_editor(&mut self) -> bool {
        self.log.call(EE_SCREENS_SE_OP_IN_EDITOR, 0, 0) != 0
    }
    fn post_load_event(&mut self, screen: u32, _: &mut ee_sim::World) {
        self.log.call(EE_SCREENS_SE_OP_POST_LOAD_EVENT, screen, 0);
    }
    fn post_action(&mut self, action: EditorAction, _: &mut ee_sim::World) {
        let action = match action {
            EditorAction::Save => EE_SCREENS_SE_ACTION_SAVE,
            EditorAction::Test => EE_SCREENS_SE_ACTION_TEST,
            EditorAction::Exit => EE_SCREENS_SE_ACTION_EXIT,
        };
        self.log.call(EE_SCREENS_SE_OP_POST_ACTION, action, 0);
    }
    fn ask_exit(&mut self) {
        self.log.call(EE_SCREENS_SE_OP_ASK_EXIT, 0, 0);
    }
    fn exit_after_save(&mut self) {
        self.log.call(EE_SCREENS_SE_OP_EXIT_AFTER_SAVE, 0, 0);
    }
}

/// The form's control `id` shown or hidden.
fn show<L: NumberedLog>(h: &mut Captured<L>, id: u32, shown: bool) {
    h.log.call(EE_SCREENS_SE_OP_SHOW, id, shown as u32);
}

/// One of the editor's events, those of the original's controls included; `None` for another form's.
pub(super) fn dispatch_captured<L: NumberedLog>(
    h: &mut Captured<L>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    if let Some(result) = dispatch(h, event, sim_world) {
        return Some(result);
    }
    match event {
        EE_SCREENS_SE_SHOW_TAB => {
            let id = h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0);
            h.log.call(EE_SCREENS_SE_OP_TAB, EE_SCREENS_SE_TAB_SHOW, id);
        }
        EE_SCREENS_SE_OBJECT_DETAIL => {
            let id = h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0);
            set_object_mode(h, id == SE_OBJECT_UNITS_RADIO, sim_world);
        }
        EE_SCREENS_SE_OBJECT_CHECK => {
            h.log.call(EE_SCREENS_SE_OP_OBJECT_CHECK_CHANGED, 0, 0);
        }
        EE_SCREENS_SE_OBJECT_UNIT_SELECT => {
            let selection = h.log.call(EE_SCREENS_SE_OP_LIST_SELECTION, 0, 0);
            center_object_unit(h, (selection != u32::MAX).then_some(selection), sim_world);
        }
        EE_SCREENS_SE_AREA_CHECK => {
            let selection = h.log.call(EE_SCREENS_SE_OP_COMBO_SELECTION, 0, 0);
            h.log.call(EE_SCREENS_SE_OP_AREA_MODE, (selection == 0) as u32, 0);
        }
        EE_SCREENS_SE_CHANGE_CONDITION_TYPE => {
            h.log.call(EE_SCREENS_SE_OP_CONDITION_TYPE, 0, 0);
        }
        EE_SCREENS_SE_CONDITION_PLAYER_RESOURCE => {
            // the amount box with 'use amount', else the other player's and attribute's combo boxes
            let amount = h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0) == SE_CONDITION_USE_AMOUNT;
            show(h, SE_CONDITION_AMOUNT, amount);
            show(h, SE_CONDITION_OTHER_PLAYER, !amount);
            show(h, SE_CONDITION_OTHER_ATTRIBUTE, !amount);
        }
        EE_SCREENS_SE_CHANGE_EFFECT_TYPE => {
            h.log.call(EE_SCREENS_SE_OP_EFFECT_TYPE, 0, 0);
        }
        EE_SCREENS_SE_TRIGGER_OPERATOR => {
            let id = h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0);
            h.log.call(EE_SCREENS_SE_OP_TRIGGER_OPERATOR, id, 0);
        }
        EE_SCREENS_SE_TRIGGER_CONDITION_TIMER => {
            let checked = h.log.call(EE_SCREENS_SE_OP_CHECKED, 0, 0) != 0;
            show(h, SE_TRIGGER_DURATION_BOX, checked);
            show(h, SE_TRIGGER_SECONDS_LABEL, checked);
        }
        EE_SCREENS_SE_TRIGGER_CHANGE_INDEX => {
            let step = match h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0) {
                SE_TRIGGER_PREV_CONDITIONS => Some(0),
                SE_TRIGGER_NEXT_CONDITIONS => Some(1),
                SE_TRIGGER_PREV_EFFECTS => Some(2),
                SE_TRIGGER_NEXT_EFFECTS => Some(3),
                _ => None,
            };
            if let Some(step) = step {
                h.log.call(EE_SCREENS_SE_OP_TRIGGER_STEP, step, 0);
            }
        }
        EE_SCREENS_SE_TRIGGER_REMOVE => {
            let id = h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0);
            h.log.call(EE_SCREENS_SE_OP_TRIGGER_REMOVE, id, 0);
        }
        EE_SCREENS_SE_ELEVATION_TOOL => elevation_tool(h),
        EE_SCREENS_SE_FIND_TEXT => find_text(h),
        _ => return None,
    }
    Some(0)
}

/// The elevation tab's tool radios: raise shows the elevation slider, lower the strength slider (each with the
/// titles and the value label, the value 40 less the elevation, or 40 less four times the strength); level hides
/// them all.
fn elevation_tool<L: NumberedLog>(h: &mut Captured<L>) {
    const TITLES: [u32; 3] = [SE_ELEVATION_TITLE, SE_ELEVATION_STRENGTH_TITLE, SE_ELEVATION_STRENGTH_LABEL];
    let value = match h.log.call(EE_SCREENS_SE_OP_ENTITY_ID, 0, 0) {
        SE_ELEVATION_RAISE => {
            show(h, SE_ELEVATION_STRENGTH_SLIDER, false);
            show(h, SE_ELEVATION_SLIDER, true);
            for id in TITLES {
                show(h, id, true);
            }
            40i32.wrapping_sub(h.log.call(EE_SCREENS_SE_OP_RANGE, SE_ELEVATION_SLIDER, 0) as i32)
        }
        SE_ELEVATION_LOWER => {
            show(h, SE_ELEVATION_STRENGTH_SLIDER, true);
            show(h, SE_ELEVATION_SLIDER, false);
            for id in TITLES {
                show(h, id, true);
            }
            let strength = h.log.call(EE_SCREENS_SE_OP_RANGE, SE_ELEVATION_STRENGTH_SLIDER, 0) as i32;
            ftol(40.0f32 - strength as f32 * 4.0f32)
        }
        SE_ELEVATION_LEVEL => {
            show(h, SE_ELEVATION_STRENGTH_SLIDER, false);
            show(h, SE_ELEVATION_SLIDER, false);
            for id in TITLES {
                show(h, id, false);
            }
            return;
        }
        _ => return,
    };
    h.log.call(EE_SCREENS_SE_OP_LABEL_NUMBER, SE_ELEVATION_STRENGTH_LABEL, value as u32);
}

/// The C cast `(long)` of a float as x86-64 compiles it: toward zero, `i32::MIN` for NaN or out of range.
fn ftol(value: f32) -> i32 {
    if (-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        value as i32
    } else {
        i32::MIN
    }
}

/// The instructions' edit boxes' Enter: the `///id,id` notation expanded; an empty result leaves the box as it is.
fn find_text<L: NumberedLog>(h: &mut Captured<L>) {
    let lines = h.log.call(EE_SCREENS_SE_OP_EDIT_LINES, 0, 0);
    let text = lookup_text(lines, |text| match text {
        LookupText::Line(line) => h.log.text(EE_SCREENS_SE_TEXT_EDIT_LINE, line),
        LookupText::String(id) => h.log.text(EE_SCREENS_SE_TEXT_STRING, id),
    });
    if !text.is_empty() {
        h.log.set_edit_text(&text);
    }
}
