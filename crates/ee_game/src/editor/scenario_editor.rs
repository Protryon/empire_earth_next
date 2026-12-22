//! The scenario editor's events (the editor's form, `EEUIFScenarioEditor`, and its trigger tab): each event is an
//! `EEScreenEvent` code and its handler here, over the editor's pages, camera, files and actions ([`SeHost`]).
//!
//! The iced editor sends its controls' changes to the pages typed; the events those controls once sent are only in
//! the captured traces of the original, whose replay is in `scenario_editor/captured.rs`.

use crate::editor::editor_tscreen::TriggerCommand;

/// The trigger tab's events (`EESEEvents.cpp`'s classes): the list's pick, new, duplicate, delete, up, down, sort,
/// the debug ids, a name or text box's Enter; the camera centred on the area, the effect's action.
pub const EE_SCREENS_SE_SELECT_ENTRY: u32 = 0x2402;
pub const EE_SCREENS_SE_NEW_ENTRY: u32 = 0x2403;
pub const EE_SCREENS_SE_DUPLICATE_ENTRY: u32 = 0x2404;
pub const EE_SCREENS_SE_DELETE_ENTRY: u32 = 0x2405;
pub const EE_SCREENS_SE_INC_PRIORITY: u32 = 0x2406;
pub const EE_SCREENS_SE_DEC_PRIORITY: u32 = 0x2407;
pub const EE_SCREENS_SE_ALPHA_SORT: u32 = 0x2408;
pub const EE_SCREENS_SE_SHOW_DEBUG_IDS: u32 = 0x2409;
pub const EE_SCREENS_SE_SELECT_NAME: u32 = 0x240a;
pub const EE_SCREENS_SE_CENTER_CAMERA_ON_AREA: u32 = 0x240f;
pub const EE_SCREENS_SE_CHANGE_EFFECT_ACTION: u32 = 0x2412;

/// The editor form's own events and its tabs': the player combo box's change, the camera's home rotation, the
/// civilization builder's button, the triggers-only load (Ctrl+L), the player tab's epoch box, the main buttons' load,
/// save, test and exit, the exit question's answers.
pub const EE_SCREENS_SE_NEW_PLAYER: u32 = 0x2420;
pub const EE_SCREENS_SE_HOME_ROTATION: u32 = 0x2421;
pub const EE_SCREENS_SE_OPEN_CIV_BUILDER: u32 = 0x2422;
pub const EE_SCREENS_SE_LOAD_TRIGGERS_ONLY: u32 = 0x2423;
pub const EE_SCREENS_SE_DISPLAY_EPOCH: u32 = 0x2425;
pub const EE_SCREENS_SE_LOAD_SCENARIO: u32 = 0x2428;
pub const EE_SCREENS_SE_SAVE_SCENARIO: u32 = 0x2429;
pub const EE_SCREENS_SE_TEST_SCENARIO: u32 = 0x242a;
pub const EE_SCREENS_SE_EXIT_SCENARIO: u32 = 0x242b;
pub const EE_SCREENS_SE_SAVE_BEFORE_EXIT: u32 = 0x242c;
pub const EE_SCREENS_SE_EXIT_WITHOUT_SAVING: u32 = 0x242d;

/// The editor's own actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorAction {
    Save,
    Test,
    Exit,
}

/// The editor's form, pages, camera and files.
pub(crate) trait SeHost {
    fn trigger_tab(&mut self, command: TriggerCommand, sim_world: &mut ee_sim::World);
    /// The scenario manager's debug ids flag toggled.
    fn toggle_debug_ids(&mut self, sim_world: &mut ee_sim::World);

    /// The object page's units picked on the map or by their family and class.
    fn set_object_on_map(&mut self, on_map: bool, sim_world: &mut ee_sim::World);
    fn object_on_map(&mut self, sim_world: &mut ee_sim::World) -> bool;
    fn clear_object_unit_list(&mut self, sim_world: &mut ee_sim::World);
    fn clear_object_unit_ids(&mut self, sim_world: &mut ee_sim::World);
    fn update_object_selection(&mut self, sim_world: &mut ee_sim::World);
    /// The editor form's `ClearSelection`.
    fn clear_selection(&mut self, sim_world: &mut ee_sim::World);
    fn selected_unit_count(&mut self) -> u32;
    fn center_on_unit(&mut self, index: u32, sim_world: &mut ee_sim::World);

    /// The area page's centre, when it has one.
    fn area_center(&mut self) -> Option<[f32; 2]>;
    fn center_on_area(&mut self, center: [f32; 2], sim_world: &mut ee_sim::World);
    /// The effect page's `ChangeEffectAction`.
    fn change_effect_action(&mut self, sim_world: &mut ee_sim::World);

    fn reselect_unit_type(&mut self, sim_world: &mut ee_sim::World);
    fn fill_tech_lists(&mut self, sim_world: &mut ee_sim::World);
    fn rebuild_tech_lists(&mut self, sim_world: &mut ee_sim::World);
    /// The camera's view turn the identity, its offset turn yaw 45 degrees, pitch -35.
    fn home_rotation(&mut self, sim_world: &mut ee_sim::World);
    /// `OpenCivilizationBuilder` on the editor's civilization; its result.
    fn open_civ_builder(&mut self) -> i32;
    /// The scenario manager loaded from "ScenarioTriggers.scn" (when it opens).
    fn load_triggers(&mut self, sim_world: &mut ee_sim::World);

    /// Whether the UI manager is in the scenario editor.
    fn in_editor(&mut self) -> bool;
    /// The editor suspended and the screen event `screen` posted once it is.
    fn post_load_event(&mut self, screen: u32, sim_world: &mut ee_sim::World);
    fn post_action(&mut self, action: EditorAction, sim_world: &mut ee_sim::World);
    /// The save question (Yes saves then exits, No exits, Cancel stays).
    fn ask_exit(&mut self);
    /// The editor exits once the save is done.
    fn exit_after_save(&mut self);
}

/// The camera centred on the editor's selected unit `selection` (`None`, or past the selection: nothing).
pub(crate) fn center_object_unit(h: &mut dyn SeHost, selection: Option<u32>, sim_world: &mut ee_sim::World) {
    if let Some(index) = selection.filter(|&index| index < h.selected_unit_count()) {
        h.center_on_unit(index, sim_world);
    }
}

/// One of the editor's events; `None` for another form's. Every handler but the civilization builder's answers
/// `kErrorOK`.
pub(crate) fn dispatch(h: &mut dyn SeHost, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    match event {
        EE_SCREENS_SE_SELECT_ENTRY => h.trigger_tab(TriggerCommand::SelectEntry, sim_world),
        EE_SCREENS_SE_NEW_ENTRY => h.trigger_tab(TriggerCommand::NewEntry, sim_world),
        EE_SCREENS_SE_DUPLICATE_ENTRY => h.trigger_tab(TriggerCommand::DuplicateEntry, sim_world),
        EE_SCREENS_SE_DELETE_ENTRY => h.trigger_tab(TriggerCommand::DeleteEntry, sim_world),
        EE_SCREENS_SE_INC_PRIORITY => h.trigger_tab(TriggerCommand::IncPriority, sim_world),
        EE_SCREENS_SE_DEC_PRIORITY => h.trigger_tab(TriggerCommand::DecPriority, sim_world),
        EE_SCREENS_SE_ALPHA_SORT => h.trigger_tab(TriggerCommand::AlphaSort, sim_world),
        EE_SCREENS_SE_SHOW_DEBUG_IDS => {
            h.toggle_debug_ids(sim_world);
            h.trigger_tab(TriggerCommand::SelectEntry, sim_world);
        }
        EE_SCREENS_SE_SELECT_NAME => h.trigger_tab(TriggerCommand::SelectName, sim_world),
        EE_SCREENS_SE_CENTER_CAMERA_ON_AREA => {
            if let Some(center) = h.area_center() {
                h.center_on_area(center, sim_world);
            }
        }
        EE_SCREENS_SE_CHANGE_EFFECT_ACTION => h.change_effect_action(sim_world),
        EE_SCREENS_SE_NEW_PLAYER => {
            h.reselect_unit_type(sim_world);
            h.fill_tech_lists(sim_world);
        }
        EE_SCREENS_SE_HOME_ROTATION => h.home_rotation(sim_world),
        EE_SCREENS_SE_OPEN_CIV_BUILDER => return Some(h.open_civ_builder()),
        EE_SCREENS_SE_LOAD_TRIGGERS_ONLY => h.load_triggers(sim_world),
        EE_SCREENS_SE_DISPLAY_EPOCH => h.rebuild_tech_lists(sim_world),
        EE_SCREENS_SE_LOAD_SCENARIO => {
            let screen = if h.in_editor() {
                crate::menu::save_load::EE_SCREENS_SL_LOAD_SCREEN_SCENARIO
            } else {
                crate::menu::save_load::EE_SCREENS_SL_LOAD_SCREEN_GAME
            };
            h.post_load_event(screen, sim_world);
        }
        EE_SCREENS_SE_SAVE_SCENARIO => h.post_action(EditorAction::Save, sim_world),
        EE_SCREENS_SE_TEST_SCENARIO => h.post_action(EditorAction::Test, sim_world),
        EE_SCREENS_SE_EXIT_SCENARIO => h.ask_exit(),
        EE_SCREENS_SE_SAVE_BEFORE_EXIT => {
            h.post_action(EditorAction::Save, sim_world);
            h.exit_after_save();
        }
        EE_SCREENS_SE_EXIT_WITHOUT_SAVING => h.post_action(EditorAction::Exit, sim_world),
        _ => return None,
    }
    Some(0)
}

/// `atoi` of a run of decimal digits (the CRT's: past `i32::MAX` it answers `i32::MAX`; an empty run 0).
fn atoi(digits: &[u8]) -> i32 {
    let mut value: i64 = 0;
    for &d in digits {
        value = (value * 10 + i64::from(d - b'0')).min(i64::from(i32::MAX) + 1);
    }
    value.min(i64::from(i32::MAX)) as i32
}

/// A text the `///id,id` notation's expansion reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LookupText {
    /// A line of the document.
    Line(u32),
    /// A string of the game.
    String(u32),
}

/// Expand the editor's `///id,id` notation: a text starting "///" followed by string ids separated by commas (read
/// across the document's lines) becomes those strings of the game run together; the expansion stops at the first
/// other character (the ids read so far are kept). Empty for any other text. A draft supplies one unwrapped document,
/// the captured edit boxes supply lines.
pub(crate) fn lookup_text(lines: u32, mut read: impl FnMut(LookupText) -> Vec<u8>) -> Vec<u8> {
    let first = read(LookupText::Line(0));
    if !first.starts_with(b"///") {
        return Vec::new();
    }
    let mut text: Vec<u8> = Vec::new();
    let mut number: Vec<u8> = Vec::new();
    let mut line = 0u32;
    let mut current = first;
    let mut at = 3usize;
    while line < lines {
        match current.get(at).copied().unwrap_or(0) {
            0 => {
                line += 1;
                if lines <= line {
                    break;
                }
                current = read(LookupText::Line(line));
                at = 0;
                continue;
            }
            d @ b'0'..=b'9' => number.push(d),
            b',' => {
                text.extend(read(LookupText::String(atoi(&number) as u32)));
                number.clear();
            }
            _ => break,
        }
        at += 1;
    }
    if !number.is_empty() {
        text.extend(read(LookupText::String(atoi(&number) as u32)));
    }
    text
}

/// The object screen's mode: picking units on the map or not; leaving map mode clears the editor's unit selection
/// (the manager's form's and the event's form's, the same form) and the object's unit list.
pub(crate) fn set_object_mode(h: &mut dyn SeHost, on_map: bool, sim_world: &mut ee_sim::World) {
    h.set_object_on_map(on_map, sim_world);
    if !h.object_on_map(sim_world) {
        h.clear_selection(sim_world);
        h.clear_object_unit_list(sim_world);
        h.clear_selection(sim_world);
        h.clear_object_unit_ids(sim_world);
    }
    h.update_object_selection(sim_world);
}

#[cfg(test)]
mod captured;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden2;
