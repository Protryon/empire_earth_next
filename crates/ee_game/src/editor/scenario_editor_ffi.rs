//! Dispatch editor commands to the live form without a control entity.

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;

use crate::commands::game_actions::ActionKind;
use crate::commands::game_actions_ffi::{set_camera_unit, set_location};
use crate::editor::editor_calls as calls;
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_object::{self as object, ObjectMode};
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
use crate::editor::editor_whole::SewKind;
use crate::editor::scenario_editor::{EditorAction, SeHost};
use crate::gamecpp::game_actions_cpp_host::{ga_new, with_fields};
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

const TAB_UNITS: u32 = 3;
const TAB_TRIGGERS: u32 = 4;
const TAB_PLAYERS: u32 = 5;
/// The trigger tab's pages.
const PAGE_EFFECT: u32 = 2;
const PAGE_OBJECT: u32 = 3;

const IDS_SAVE_SCENARIO_BEFORE_EXITING: i64 = 10014;

/// The live editor form.
struct Editor(usize);

impl Editor {
    fn tab(&self, tab: u32) -> usize {
        calls::segr_tab(calls::tab_group(self.0, tab))
    }
    fn object_page(&self, what: u32, arg: u32, sim_world: &mut ee_sim::World) -> u32 {
        calls::sets_sub_op(self.tab(TAB_TRIGGERS), PAGE_OBJECT, what, arg, 0, sim_world)
    }
}

/// An action that centres the camera on what `target` sets, made and released.
fn center_camera(
    target: impl FnOnce(&mut crate::commands::game_actions::EeScreensGaFields, &mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    let action = ga_new(ActionKind::CenterCamera);
    with_fields(action, |fields| target(fields, sim_world));
    Ffi.action_dereference(action, sim_world);
}

impl SeHost for Editor {
    fn trigger_tab(&mut self, command: TriggerCommand, sim_world: &mut ee_sim::World) {
        calls::send_trigger(self.tab(TAB_TRIGGERS), command, sim_world);
    }
    fn toggle_debug_ids(&mut self, sim_world: &mut ee_sim::World) {
        let Some(manager) = crate::editor::editor_world::current_manager(sim_world) else { return };
        if let Some(manager) = sim_world.scenario_mut().manager_mut(manager) {
            manager.fields.mShowDebugIDs = !manager.fields.mShowDebugIDs;
        }
    }

    fn set_object_on_map(&mut self, on_map: bool, sim_world: &mut ee_sim::World) {
        self.object_page(object::EE_SCREENS_SEOB_SET_SELECT_ON_MAP, on_map as u32, sim_world);
    }
    fn object_on_map(&mut self, sim_world: &mut ee_sim::World) -> bool {
        self.object_page(object::EE_SCREENS_SEOB_IS_SELECT_ON_MAP, 0, sim_world) != 0
    }
    fn clear_object_unit_list(&mut self, sim_world: &mut ee_sim::World) {
        self.object_page(object::EE_SCREENS_SEOB_CLEAR_UNIT_LIST, 0, sim_world);
    }
    fn clear_object_unit_ids(&mut self, sim_world: &mut ee_sim::World) {
        self.object_page(object::EE_SCREENS_SEOB_CLEAR_UNIT_IDS, 0, sim_world);
    }
    fn update_object_selection(&mut self, sim_world: &mut ee_sim::World) {
        self.object_page(object::EE_SCREENS_SEOB_UPDATE_SELECTION, 0, sim_world);
    }
    fn clear_selection(&mut self, sim_world: &mut ee_sim::World) {
        calls::run_form_command(FormCommand::ClearSelection, sim_world);
    }
    fn selected_unit_count(&mut self) -> u32 {
        calls::sefm_selected_count()
    }
    fn center_on_unit(&mut self, index: u32, sim_world: &mut ee_sim::World) {
        let id = crate::editor::editor_form_ffi::selected_unit_id(index);
        center_camera(|fields, sim_world| set_camera_unit(fields, id, sim_world), sim_world);
    }

    fn area_center(&mut self) -> Option<[f32; 2]> {
        calls::area_center()
    }
    fn center_on_area(&mut self, [x, y]: [f32; 2], sim_world: &mut ee_sim::World) {
        center_camera(|fields, sim_world| set_location(fields, x as i32, y as i32, sim_world), sim_world);
    }
    fn change_effect_action(&mut self, sim_world: &mut ee_sim::World) {
        let change = crate::editor::editor_subscreens::EE_SCREENS_SESC_CHANGE_ACTION;
        calls::sets_sub_op(self.tab(TAB_TRIGGERS), PAGE_EFFECT, change, 0, 0, sim_world);
    }

    fn reselect_unit_type(&mut self, sim_world: &mut ee_sim::World) {
        send_unit_event(self.tab(TAB_UNITS), UnitEvent::Reselect, sim_world);
    }
    fn fill_tech_lists(&mut self, sim_world: &mut ee_sim::World) {
        calls::with_players(self.tab(TAB_PLAYERS), |tab, h| tab.fill_tech_lists(h, sim_world));
    }
    fn rebuild_tech_lists(&mut self, sim_world: &mut ee_sim::World) {
        calls::with_players(self.tab(TAB_PLAYERS), |tab, h| tab.rebuild_tech_lists(h, sim_world));
    }
    fn home_rotation(&mut self, sim_world: &mut ee_sim::World) {
        let Some(owner) = crate::editor::editor_form_ffi::editor_owner(0) else { return };
        let mut turn = GeTransformation::IDENTITY;
        crate::gamecpp::camera_io::set_view_turn(&turn, false, sim_world, owner);
        turn.set_orientation(RotationOrder::Ypr, core::f32::consts::FRAC_PI_4, -0.610_865_24, 0.0);
        crate::gamecpp::camera_io::set_offset_turn(&turn, false, sim_world, owner);
    }
    fn open_civ_builder(&mut self) -> i32 {
        crate::ui_runtime::ui_objects_ffi::post_editor_civ_builder(self.0)
    }
    fn load_triggers(&mut self, sim_world: &mut ee_sim::World) {
        crate::editor::editor_form_host::load_triggers(sim_world);
    }

    fn in_editor(&mut self) -> bool {
        crate::ui_runtime::ui_objects::in_scenario_editor()
    }
    fn post_load_event(&mut self, screen: u32, sim_world: &mut ee_sim::World) {
        let event = Ffi.screen_event_new(screen);
        calls::run_form_command(FormCommand::PostLoad(event), sim_world);
        Ffi.event_dereference(event);
    }
    fn post_action(&mut self, action: EditorAction, sim_world: &mut ee_sim::World) {
        let kind = match action {
            EditorAction::Save => SewKind::Save,
            EditorAction::Test => SewKind::Test,
            EditorAction::Exit => SewKind::Exit,
        };
        let action = crate::gamecpp::editor_actions_host::sea_new(kind, sim_world);
        crate::commands::runtime::post(action);
        Ffi.action_dereference(action, sim_world);
    }
    fn ask_exit(&mut self) {
        use crate::menu::dialog::request::{Answer, Request};
        let text = crate::hud::hud_direct::resource_string(IDS_SAVE_SCENARIO_BEFORE_EXITING);
        let choices = crate::menu::question_answers_ffi::scenario_exit().map(|q| q.map(Answer::Question));
        crate::menu::dialog_inputs_ffi::show(
            crate::menu::dialog::EE_SCREENS_DIALOG_YES_NO_CANCEL,
            Request::new(text.unwrap_or_default().to_vec(), choices),
            false,
        );
    }
    fn exit_after_save(&mut self) {
        calls::exit_after_save();
    }
}

/// One of the editor's events and its result; `None` for another form's.
pub(crate) fn dispatch(form: usize, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::editor::scenario_editor::dispatch(&mut Editor(form), event, sim_world)
}

/// Repeated clicks on the same row still center the camera.
pub(crate) fn select_object_unit(form: usize, line: u32, sim_world: &mut ee_sim::World) {
    let mut valid = false;
    crate::editor::editor_form_ffi::update_model(form, |m| {
        if (line as usize) < m.object_fields.unit_labels.len() {
            m.object_fields.unit_line = Some(line as usize);
            valid = true;
        }
    });
    if valid {
        crate::editor::scenario_editor::center_object_unit(&mut Editor(form), Some(line), sim_world);
    }
}

/// Mode changes can come from an entry load, the editor or a replay.
pub(crate) fn select_object_mode(form: usize, mode: ObjectMode, sim_world: &mut ee_sim::World) {
    let on_map = mode == ObjectMode::Map;
    if Editor(form).object_on_map(sim_world) == on_map {
        return;
    }
    crate::editor::scenario_editor::set_object_mode(&mut Editor(form), on_map, sim_world);
}
