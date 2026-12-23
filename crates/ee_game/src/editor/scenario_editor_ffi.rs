//! Dispatch editor commands to the live form without a control entity.

use crate::ui_runtime::{cpp_events::ScreenEvent, game_event::UiEvent, world_form::FormKey};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;

use crate::commands::game_actions::ActionKind;
use crate::commands::game_actions_ffi::{set_camera_unit, set_location};
use crate::editor::editor_calls as calls;
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_groups::{EditorPage, TabKey};
use crate::editor::editor_object::ObjectMode;
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tscreen_ffi::TriggerPages;
use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
use crate::editor::editor_whole::SewKind;
use crate::editor::scenario_editor::{EditorAction, SeHost};
use crate::gamecpp::game_actions_cpp_host::{ga_new, with_fields};
use crate::menu::save_load::SaveLoadEvent;

const IDS_SAVE_SCENARIO_BEFORE_EXITING: i64 = 10014;

/// The editor form, or the current one without a form.
struct Editor(Option<FormKey>);

impl Editor {
    fn tab(&self, page: EditorPage) -> Option<TabKey> {
        crate::editor::editor_form_ffi::tab(self.0, page)
    }
    fn pages<R: Default>(&self, call: impl FnOnce(&TriggerPages) -> R) -> R {
        calls::with_trigger_pages(self.tab(EditorPage::Triggers), call).unwrap_or_default()
    }
}

/// An action that centres the camera on what `target` sets, made and released.
fn center_camera(
    target: impl FnOnce(&mut crate::commands::game_actions::EeScreensGaFields, &mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    let action = ga_new(ActionKind::CenterCamera);
    with_fields(action, |fields| target(fields, sim_world));
    crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
}

impl SeHost for Editor {
    fn trigger_tab(&mut self, command: TriggerCommand, sim_world: &mut ee_sim::World) {
        calls::send_trigger(self.tab(EditorPage::Triggers), command, sim_world);
    }
    fn toggle_debug_ids(&mut self, sim_world: &mut ee_sim::World) {
        let Some(manager) = crate::editor::editor_world::current_manager(sim_world) else { return };
        if let Some(manager) = sim_world.scenario_mut().manager_mut(manager) {
            manager.fields.mShowDebugIDs = !manager.fields.mShowDebugIDs;
        }
    }

    fn set_object_on_map(&mut self, on_map: bool, sim_world: &mut ee_sim::World) {
        self.pages(|pages| pages.set_object_on_map(on_map, sim_world));
    }
    fn object_on_map(&mut self) -> bool {
        self.pages(TriggerPages::object_on_map)
    }
    fn clear_object_unit_list(&mut self) {
        self.pages(TriggerPages::clear_object_unit_list);
    }
    fn clear_object_unit_ids(&mut self) {
        self.pages(TriggerPages::clear_object_unit_ids);
    }
    fn update_object_selection(&mut self, sim_world: &mut ee_sim::World) {
        self.pages(|pages| pages.update_object_selection(sim_world));
    }
    fn clear_selection(&mut self, sim_world: &mut ee_sim::World) {
        calls::run_form_command(FormCommand::ClearSelection, sim_world);
    }
    fn selected_unit_count(&mut self, sim_world: &ee_sim::World) -> u32 {
        sim_world.editor.selected.len() as u32
    }
    fn center_on_unit(&mut self, index: u32, sim_world: &mut ee_sim::World) {
        let id = crate::editor::editor_form_ffi::selected_unit_id(index, sim_world);
        center_camera(|fields, sim_world| set_camera_unit(fields, id, sim_world), sim_world);
    }

    fn area_center(&mut self) -> Option<[f32; 2]> {
        calls::area_center()
    }
    fn center_on_area(&mut self, [x, y]: [f32; 2], sim_world: &mut ee_sim::World) {
        center_camera(|fields, sim_world| set_location(fields, x as i32, y as i32, sim_world), sim_world);
    }
    fn change_effect_action(&mut self, sim_world: &mut ee_sim::World) {
        self.pages(|pages| pages.change_effect_action(sim_world));
    }

    fn reselect_unit_type(&mut self, sim_world: &mut ee_sim::World) {
        send_unit_event(self.tab(EditorPage::Units), UnitEvent::Reselect, sim_world);
    }
    fn fill_tech_lists(&mut self, sim_world: &mut ee_sim::World) {
        calls::with_players(self.tab(EditorPage::Players), |tab, h| tab.fill_tech_lists(h, sim_world));
    }
    fn rebuild_tech_lists(&mut self, sim_world: &mut ee_sim::World) {
        calls::with_players(self.tab(EditorPage::Players), |tab, h| tab.rebuild_tech_lists(h, sim_world));
    }
    fn home_rotation(&mut self, sim_world: &mut ee_sim::World) {
        let Some(owner) = crate::editor::editor_form_ffi::editor_owner(None) else { return };
        let mut turn = GeTransformation::IDENTITY;
        crate::gamecpp::camera_io::set_view_turn(&turn, false, sim_world, owner);
        turn.set_orientation(RotationOrder::Ypr, core::f32::consts::FRAC_PI_4, -0.610_865_24, 0.0);
        crate::gamecpp::camera_io::set_offset_turn(&turn, false, sim_world, owner);
    }
    fn open_civ_builder(&mut self) -> i32 {
        if let Some(form) = self.0 {
            crate::ui_runtime::ui_objects_ffi::post_editor_civ_builder(form);
        }
        0
    }
    fn load_triggers(&mut self, sim_world: &mut ee_sim::World) {
        crate::editor::editor_form_host::load_triggers(sim_world);
    }

    fn in_editor(&mut self) -> bool {
        crate::ui_runtime::ui_objects::in_scenario_editor()
    }
    fn post_load_event(&mut self, event: SaveLoadEvent, sim_world: &mut ee_sim::World) {
        let event = UiEvent::new(ScreenEvent::Screen(event.into()));
        calls::run_form_command(FormCommand::PostLoad(event), sim_world);
    }
    fn post_action(&mut self, action: EditorAction, sim_world: &mut ee_sim::World) {
        let kind = match action {
            EditorAction::Save => SewKind::Save,
            EditorAction::Test => SewKind::Test,
            EditorAction::Exit => SewKind::Exit,
        };
        let action = crate::gamecpp::editor_actions_host::sea_new(kind, sim_world);
        crate::commands::runtime::post(action);
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
    }
    fn ask_exit(&mut self) {
        use crate::menu::dialog::request::{Answer, Request};
        let text = crate::hud::hud_direct::resource_string(IDS_SAVE_SCENARIO_BEFORE_EXITING);
        let choices = crate::menu::question_answers_ffi::scenario_exit().map(|q| q.map(Answer::Question));
        crate::menu::dialog_inputs_ffi::show(
            crate::menu::dialog::Display::YesNoCancel,
            Request::new(text.unwrap_or_default().to_vec(), choices),
        );
    }
    fn exit_after_save(&mut self) {
        calls::exit_after_save();
    }
}

/// One of the editor's events and its result; `None` for another form's.
pub(crate) fn dispatch(form: Option<FormKey>, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::editor::scenario_editor::dispatch(&mut Editor(form), event, sim_world)
}

/// Repeated clicks on the same row still center the camera.
pub(crate) fn select_object_unit(form: Option<FormKey>, line: u32, sim_world: &mut ee_sim::World) {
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
pub(crate) fn select_object_mode(form: Option<FormKey>, mode: ObjectMode, sim_world: &mut ee_sim::World) {
    let on_map = mode == ObjectMode::Map;
    if Editor(form).object_on_map() == on_map {
        return;
    }
    crate::editor::scenario_editor::set_object_mode(&mut Editor(form), on_map, sim_world);
}
