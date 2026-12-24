//! The scenario editor's events (the editor's form, `EEUIFScenarioEditor`, and its trigger tab): each event is a [`ScenarioEvent`]
//! and its handler here, over the editor's pages, camera, files and actions ([`SeHost`]).
//!
//! The iced editor sends its controls' changes to the pages typed; the events those controls once sent are only in
//! the captured traces of the original, whose replay is in `scenario_editor/captured.rs`.

use crate::editor::editor_tscreen::TriggerCommand;
use crate::menu::save_load::{FileKind, SaveLoadEvent};

crate::menu::menu_event::screen_events! {
    /// The events of the trigger tab (`EESEEvents.cpp`'s classes), of the editor's form and of its other tabs.
    pub enum ScenarioEvent {
        /// A pick in the trigger tab's list.
        SelectEntry = 0x2402,
        NewEntry = 0x2403,
        DuplicateEntry = 0x2404,
        DeleteEntry = 0x2405,
        IncPriority = 0x2406,
        DecPriority = 0x2407,
        AlphaSort = 0x2408,
        /// The scenario manager's debug ids shown or hidden.
        ShowDebugIds = 0x2409,
        /// Enter in a name or text box.
        SelectName = 0x240a,
        CenterCameraOnArea = 0x240f,
        ChangeEffectAction = 0x2412,
        /// Another player to edit.
        NewPlayer = 0x2420,
        /// The camera's home rotation.
        HomeRotation = 0x2421,
        OpenCivBuilder = 0x2422,
        /// Ctrl+L.
        LoadTriggersOnly = 0x2423,
        /// The player tab's epoch box.
        DisplayEpoch = 0x2425,
        LoadScenario = 0x2428,
        SaveScenario = 0x2429,
        TestScenario = 0x242a,
        ExitScenario = 0x242b,
        /// The exit question's Yes.
        SaveBeforeExit = 0x242c,
        /// The exit question's No.
        ExitWithoutSaving = 0x242d,
    }
}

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
    fn object_on_map(&mut self) -> bool;
    fn clear_object_unit_list(&mut self);
    fn clear_object_unit_ids(&mut self);
    fn update_object_selection(&mut self, sim_world: &mut ee_sim::World);
    /// The editor form's `ClearSelection`.
    fn clear_selection(&mut self, sim_world: &mut ee_sim::World);
    fn selected_unit_count(&mut self, sim_world: &ee_sim::World) -> u32;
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
    fn post_load_event(&mut self, event: SaveLoadEvent, sim_world: &mut ee_sim::World);
    fn post_action(&mut self, action: EditorAction, sim_world: &mut ee_sim::World);
    /// The save question (Yes saves then exits, No exits, Cancel stays).
    fn ask_exit(&mut self);
    /// The editor exits once the save is done.
    fn exit_after_save(&mut self);
}

/// The camera centred on the editor's selected unit `selection` (`None`, or past the selection: nothing).
pub(crate) fn center_object_unit(h: &mut dyn SeHost, selection: Option<u32>, sim_world: &mut ee_sim::World) {
    if let Some(index) = selection.filter(|&index| index < h.selected_unit_count(sim_world)) {
        h.center_on_unit(index, sim_world);
    }
}

/// Every handler but the civilization builder's answers 0, `kErrorOK`.
pub(crate) fn dispatch(h: &mut dyn SeHost, event: ScenarioEvent, sim_world: &mut ee_sim::World) -> i32 {
    match event {
        ScenarioEvent::SelectEntry => h.trigger_tab(TriggerCommand::SelectEntry, sim_world),
        ScenarioEvent::NewEntry => h.trigger_tab(TriggerCommand::NewEntry, sim_world),
        ScenarioEvent::DuplicateEntry => h.trigger_tab(TriggerCommand::DuplicateEntry, sim_world),
        ScenarioEvent::DeleteEntry => h.trigger_tab(TriggerCommand::DeleteEntry, sim_world),
        ScenarioEvent::IncPriority => h.trigger_tab(TriggerCommand::IncPriority, sim_world),
        ScenarioEvent::DecPriority => h.trigger_tab(TriggerCommand::DecPriority, sim_world),
        ScenarioEvent::AlphaSort => h.trigger_tab(TriggerCommand::AlphaSort, sim_world),
        ScenarioEvent::ShowDebugIds => {
            h.toggle_debug_ids(sim_world);
            h.trigger_tab(TriggerCommand::SelectEntry, sim_world);
        }
        ScenarioEvent::SelectName => h.trigger_tab(TriggerCommand::SelectName, sim_world),
        ScenarioEvent::CenterCameraOnArea => {
            if let Some(center) = h.area_center() {
                h.center_on_area(center, sim_world);
            }
        }
        ScenarioEvent::ChangeEffectAction => h.change_effect_action(sim_world),
        ScenarioEvent::NewPlayer => {
            h.reselect_unit_type(sim_world);
            h.fill_tech_lists(sim_world);
        }
        ScenarioEvent::HomeRotation => h.home_rotation(sim_world),
        ScenarioEvent::OpenCivBuilder => return h.open_civ_builder(),
        ScenarioEvent::LoadTriggersOnly => h.load_triggers(sim_world),
        ScenarioEvent::DisplayEpoch => h.rebuild_tech_lists(sim_world),
        ScenarioEvent::LoadScenario => {
            let kind = FileKind::of(h.in_editor());
            h.post_load_event(SaveLoadEvent::OpenLoad(kind), sim_world);
        }
        ScenarioEvent::SaveScenario => h.post_action(EditorAction::Save, sim_world),
        ScenarioEvent::TestScenario => h.post_action(EditorAction::Test, sim_world),
        ScenarioEvent::ExitScenario => h.ask_exit(),
        ScenarioEvent::SaveBeforeExit => {
            h.post_action(EditorAction::Save, sim_world);
            h.exit_after_save();
        }
        ScenarioEvent::ExitWithoutSaving => h.post_action(EditorAction::Exit, sim_world),
    }
    0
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
    if !h.object_on_map() {
        h.clear_selection(sim_world);
        h.clear_object_unit_list();
        h.clear_selection(sim_world);
        h.clear_object_unit_ids();
    }
    h.update_object_selection(sim_world);
}

#[cfg(test)]
mod captured;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden2;
