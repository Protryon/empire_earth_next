//! The editor's events as the captured traces of the original hold them (`golden.rs`, `golden2.rs`): every host call
//! a number with two arguments and an answer. [`Captured`] turns the typed calls of the events' handlers into those
//! numbers, and [`dispatch_captured`] also runs the events only the original's toolkit controls sent, whose work the
//! iced editor's typed controls do now.

use super::*;

crate::menu::menu_event::screen_events! {
    /// The events only the original's controls sent.
    pub(super) enum ControlEvent {
        ShowTab = 0x2401,
        ObjectDetail = 0x240b,
        ObjectCheck = 0x240c,
        ObjectUnitSelect = 0x240d,
        AreaCheck = 0x240e,
        ChangeConditionType = 0x2410,
        ConditionPlayerResource = 0x2417,
        ChangeEffectType = 0x2411,
        TriggerOperator = 0x2413,
        TriggerConditionTimer = 0x2414,
        TriggerChangeIndex = 0x2415,
        TriggerRemove = 0x2416,
        ElevationTool = 0x2424,
        FindText = 0x242e,
    }
}

/// The traces' host calls, by number (on the event's form, the editor's, and entity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    /// -> the entity's control id.
    EntityId = 1,
    /// (method, arg) a call of the trigger tab ([`TabCall`]).
    Tab = 2,
    /// The scenario manager's debug ids flag toggled.
    ToggleDebugIds = 3,
    /// (flag) the object screen's select-on-map flag.
    ObjectSetMap = 4,
    /// The object screen's `Refresh`.
    ObjectRefresh = 5,
    /// -> the object screen's `GetIsSelectOnMap`.
    ObjectIsMap = 6,
    /// The UI manager's scenario editor form's `ClearSelection`.
    ManagerClearSelection = 7,
    /// The object screen's `ClearUnitList`.
    ObjectClearUnitList = 8,
    /// The event's form's `ClearSelection`.
    FormClearSelection = 9,
    /// The object screen's unit ids cleared.
    ObjectClearIds = 10,
    /// The object screen's `UpdateSelection`.
    ObjectUpdateSelection = 11,
    /// The object screen's `CheckChanged(entity)`.
    ObjectCheckChanged = 12,
    /// -> the entity's (a string list's) current selection, `u32::MAX` when it has none.
    ListSelection = 13,
    /// -> the editor's selected unit count.
    SelectedUnitCount = 14,
    /// (index) a centre-camera action on the editor's selected unit.
    CenterOnUnit = 15,
    /// -> the entity's (a combo box's) current selection, `u32::MAX` when it has none.
    ComboSelection = 16,
    /// (flag) the area screen's rectangle mode.
    AreaMode = 17,
    /// -> the area screen has a centre (kept for the next op).
    AreaCenter = 18,
    /// A centre-camera action on the kept centre (each coordinate truncated to an integer).
    CenterOnArea = 19,
    /// The condition screen's `ChangeConditionType`.
    ConditionType = 20,
    /// The effect screen's `ChangeEffectType`.
    EffectType = 21,
    /// The effect screen's `ChangeEffectAction`.
    EffectAction = 22,
    /// (control id) the trigger screen's `ChangeOperator`.
    TriggerOperator = 23,
    /// (step: 0 conditions back, 1 forward, 2 effects back, 3 forward) the trigger screen's pair index.
    TriggerStep = 24,
    /// (control id) the trigger screen's `RemoveEntry`.
    TriggerRemove = 25,
    /// -> the entity (a check box) checked.
    Checked = 26,
    /// (control id, mode) the form's control of the id (`GetControlById`) shown or hidden.
    Show = 27,
    /// The unit tab's `ReselectUnitType`.
    UnitReselect = 28,
    /// The player tab's `FillTechLists`.
    PlayerFillTech = 29,
    /// The camera's view turn the identity, its offset turn yaw 45 degrees, pitch -35.
    HomeRotation = 30,
    /// -> `OpenCivilizationBuilder` on the editor's civilization (its result).
    OpenCivBuilder = 31,
    /// The scenario manager loaded from "ScenarioTriggers.scn" (when it opens).
    LoadTriggers = 32,
    /// (control id) -> the form's slider's range value.
    Range = 33,
    /// (control id, value) the form's text label's number.
    LabelNumber = 34,
    /// The player tab's `RebuildTechLists`.
    PlayerRebuildTech = 35,
    /// (flag) the effect page's areas shown for a placed effect.
    EffectAreas = 36,
    /// -> the UI manager in the scenario editor.
    InEditor = 37,
    /// (screen event code) the editor's `PostLoadEvent` of that screen event.
    PostLoadEvent = 38,
    /// (0 save, 1 test, 2 exit) the editor's action posted.
    PostAction = 39,
    /// The save question (Yes saves then exits, No exits, Cancel stays).
    AskExit = 40,
    /// The editor exits once the save is done.
    ExitAfterSave = 41,
    /// -> the entity's (an edit box's) line count.
    EditLines = 42,
}

/// The trigger tab's calls ([`Op::Tab`]'s method): `ShowTab(arg)`, then the argless ones.
#[derive(Clone, Copy)]
enum TabCall {
    Show = 0,
    SelectEntry = 1,
    NewEntry = 2,
    DuplicateEntry = 3,
    DeleteEntry = 4,
    IncPriority = 5,
    DecPriority = 6,
    AlphaSort = 7,
    SelectName = 8,
}

// The editor's control ids: keys of `dbuicontrols`, and what the recorded cases click.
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
    fn call(&mut self, op: Op, a: u32, b: u32) -> u32;
    /// A line of the entity (an edit box) or a string of the game.
    fn text(&mut self, text: LookupText) -> Vec<u8>;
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
            TriggerCommand::SelectEntry => TabCall::SelectEntry,
            TriggerCommand::NewEntry => TabCall::NewEntry,
            TriggerCommand::DuplicateEntry => TabCall::DuplicateEntry,
            TriggerCommand::DeleteEntry => TabCall::DeleteEntry,
            TriggerCommand::IncPriority => TabCall::IncPriority,
            TriggerCommand::DecPriority => TabCall::DecPriority,
            TriggerCommand::AlphaSort => TabCall::AlphaSort,
            TriggerCommand::SelectName => TabCall::SelectName,
            _ => panic!("no event sends the trigger tab this command"),
        };
        self.log.call(Op::Tab, method as u32, 0);
    }
    fn toggle_debug_ids(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::ToggleDebugIds, 0, 0);
    }

    fn set_object_on_map(&mut self, on_map: bool, _: &mut ee_sim::World) {
        self.log.call(Op::ObjectSetMap, on_map as u32, 0);
        // the page's controls laid out again (the iced page draws them from the mode)
        self.log.call(Op::ObjectRefresh, 0, 0);
    }
    fn object_on_map(&mut self) -> bool {
        self.log.call(Op::ObjectIsMap, 0, 0) != 0
    }
    fn clear_object_unit_list(&mut self) {
        self.log.call(Op::ObjectClearUnitList, 0, 0);
        self.unit_list_cleared = true;
    }
    fn clear_object_unit_ids(&mut self) {
        self.log.call(Op::ObjectClearIds, 0, 0);
    }
    fn update_object_selection(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::ObjectUpdateSelection, 0, 0);
    }
    fn clear_selection(&mut self, _: &mut ee_sim::World) {
        let form = if core::mem::take(&mut self.unit_list_cleared) {
            Op::FormClearSelection
        } else {
            Op::ManagerClearSelection
        };
        self.log.call(form, 0, 0);
    }
    fn selected_unit_count(&mut self, _: &ee_sim::World) -> u32 {
        self.log.call(Op::SelectedUnitCount, 0, 0)
    }
    fn center_on_unit(&mut self, index: u32, _: &mut ee_sim::World) {
        self.log.call(Op::CenterOnUnit, index, 0);
    }

    fn area_center(&mut self) -> Option<[f32; 2]> {
        // (the traces keep the centre in the host)
        (self.log.call(Op::AreaCenter, 0, 0) != 0).then_some([0.0; 2])
    }
    fn center_on_area(&mut self, _: [f32; 2], _: &mut ee_sim::World) {
        self.log.call(Op::CenterOnArea, 0, 0);
    }
    fn change_effect_action(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::EffectAction, 0, 0);
    }

    fn reselect_unit_type(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::UnitReselect, 0, 0);
    }
    fn fill_tech_lists(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::PlayerFillTech, 0, 0);
    }
    fn rebuild_tech_lists(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::PlayerRebuildTech, 0, 0);
    }
    fn home_rotation(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::HomeRotation, 0, 0);
    }
    fn open_civ_builder(&mut self) {
        self.log.call(Op::OpenCivBuilder, 0, 0);
    }
    fn load_triggers(&mut self, _: &mut ee_sim::World) {
        self.log.call(Op::LoadTriggers, 0, 0);
    }

    fn in_editor(&mut self) -> bool {
        self.log.call(Op::InEditor, 0, 0) != 0
    }
    fn post_load_event(&mut self, event: SaveLoadEvent, _: &mut ee_sim::World) {
        self.log.call(Op::PostLoadEvent, event.number(), 0);
    }
    fn post_action(&mut self, action: EditorAction, _: &mut ee_sim::World) {
        let action = match action {
            EditorAction::Save => 0,
            EditorAction::Test => 1,
            EditorAction::Exit => 2,
        };
        self.log.call(Op::PostAction, action, 0);
    }
    fn ask_exit(&mut self) {
        self.log.call(Op::AskExit, 0, 0);
    }
    fn exit_after_save(&mut self) {
        self.log.call(Op::ExitAfterSave, 0, 0);
    }
}

/// The form's control `id` shown or hidden.
fn show<L: NumberedLog>(h: &mut Captured<L>, id: u32, shown: bool) {
    h.log.call(Op::Show, id, shown as u32);
}

/// One of the editor's events, those of the original's controls included; false for another form's.
pub(super) fn dispatch_captured<L: NumberedLog>(
    h: &mut Captured<L>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> bool {
    if let Some(event) = ScenarioEvent::from_number(event) {
        dispatch(h, event, sim_world);
        return true;
    }
    let Some(event) = ControlEvent::from_number(event) else { return false };
    match event {
        ControlEvent::ShowTab => {
            let id = h.log.call(Op::EntityId, 0, 0);
            h.log.call(Op::Tab, TabCall::Show as u32, id);
        }
        ControlEvent::ObjectDetail => {
            let id = h.log.call(Op::EntityId, 0, 0);
            set_object_mode(h, id == SE_OBJECT_UNITS_RADIO, sim_world);
        }
        ControlEvent::ObjectCheck => {
            h.log.call(Op::ObjectCheckChanged, 0, 0);
        }
        ControlEvent::ObjectUnitSelect => {
            let selection = h.log.call(Op::ListSelection, 0, 0);
            center_object_unit(h, (selection != u32::MAX).then_some(selection), sim_world);
        }
        ControlEvent::AreaCheck => {
            let selection = h.log.call(Op::ComboSelection, 0, 0);
            h.log.call(Op::AreaMode, (selection == 0) as u32, 0);
        }
        ControlEvent::ChangeConditionType => {
            h.log.call(Op::ConditionType, 0, 0);
        }
        ControlEvent::ConditionPlayerResource => {
            // the amount box with 'use amount', else the other player's and attribute's combo boxes
            let amount = h.log.call(Op::EntityId, 0, 0) == SE_CONDITION_USE_AMOUNT;
            show(h, SE_CONDITION_AMOUNT, amount);
            show(h, SE_CONDITION_OTHER_PLAYER, !amount);
            show(h, SE_CONDITION_OTHER_ATTRIBUTE, !amount);
        }
        ControlEvent::ChangeEffectType => {
            h.log.call(Op::EffectType, 0, 0);
        }
        ControlEvent::TriggerOperator => {
            let id = h.log.call(Op::EntityId, 0, 0);
            h.log.call(Op::TriggerOperator, id, 0);
        }
        ControlEvent::TriggerConditionTimer => {
            let checked = h.log.call(Op::Checked, 0, 0) != 0;
            show(h, SE_TRIGGER_DURATION_BOX, checked);
            show(h, SE_TRIGGER_SECONDS_LABEL, checked);
        }
        ControlEvent::TriggerChangeIndex => {
            let step = match h.log.call(Op::EntityId, 0, 0) {
                SE_TRIGGER_PREV_CONDITIONS => Some(0),
                SE_TRIGGER_NEXT_CONDITIONS => Some(1),
                SE_TRIGGER_PREV_EFFECTS => Some(2),
                SE_TRIGGER_NEXT_EFFECTS => Some(3),
                _ => None,
            };
            if let Some(step) = step {
                h.log.call(Op::TriggerStep, step, 0);
            }
        }
        ControlEvent::TriggerRemove => {
            let id = h.log.call(Op::EntityId, 0, 0);
            h.log.call(Op::TriggerRemove, id, 0);
        }
        ControlEvent::ElevationTool => elevation_tool(h),
        ControlEvent::FindText => find_text(h),
    }
    true
}

/// The elevation tab's tool radios: raise shows the elevation slider, lower the strength slider (each with the
/// titles and the value label, the value 40 less the elevation, or 40 less four times the strength); level hides
/// them all.
fn elevation_tool<L: NumberedLog>(h: &mut Captured<L>) {
    const TITLES: [u32; 3] = [SE_ELEVATION_TITLE, SE_ELEVATION_STRENGTH_TITLE, SE_ELEVATION_STRENGTH_LABEL];
    let value = match h.log.call(Op::EntityId, 0, 0) {
        SE_ELEVATION_RAISE => {
            show(h, SE_ELEVATION_STRENGTH_SLIDER, false);
            show(h, SE_ELEVATION_SLIDER, true);
            for id in TITLES {
                show(h, id, true);
            }
            40i32.wrapping_sub(h.log.call(Op::Range, SE_ELEVATION_SLIDER, 0) as i32)
        }
        SE_ELEVATION_LOWER => {
            show(h, SE_ELEVATION_STRENGTH_SLIDER, true);
            show(h, SE_ELEVATION_SLIDER, false);
            for id in TITLES {
                show(h, id, true);
            }
            let strength = h.log.call(Op::Range, SE_ELEVATION_STRENGTH_SLIDER, 0) as i32;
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
    h.log.call(Op::LabelNumber, SE_ELEVATION_STRENGTH_LABEL, value as u32);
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
    let lines = h.log.call(Op::EditLines, 0, 0);
    let text = lookup_text(lines, |text| h.log.text(text));
    if !text.is_empty() {
        h.log.set_edit_text(&text);
    }
}
