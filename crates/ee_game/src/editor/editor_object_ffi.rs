//! Trigger object selection dispatches a separate action per gesture.
use ee_base::ustring::until_nul;
use ee_sim::ids::UnitHandle;
use ee_sim::scenario::fields::EeScenarioObjectFields;
use ee_sim::scenario::lists::ScenarioElementKind;

use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::{FormCommand, SharedEditorModel};
use crate::editor::editor_form_ffi::{
    editor_snapshot, selected_unit, selected_unit_count, selected_unit_id, set_trigger_text,
};
use crate::editor::editor_hosts::trigger_command;
use crate::editor::editor_object::selection::{Button, Gesture, Pointer};
use crate::editor::editor_object::*;
use crate::editor::editor_records::{Edit, Fields, RecordText};
use crate::editor::editor_scenario_lists::{display_names, edit_scenario_list, scenario_element};
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tsubs::PageEvent;
use crate::hud::hud_direct::resource_string;
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

use crate::ui_host::ui14a_direct;

struct Host(&'static crate::sim_world::WorldCell);

fn scenario_object(
    owner: &crate::sim_world::WorldCell,
    entry: u32,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::ScenarioElementId> {
    scenario_element(owner, ScenarioElementKind::Objects, entry, sim_world)
}

impl Host {
    fn commit(&self, entry: u32, edit: Edit<'_>, sim_world: &mut ee_sim::World) {
        if let Some(id) = scenario_object(self.0, entry, sim_world) {
            edit.commit(self.0, id, sim_world);
        }
    }
}

impl ObjectHost for Host {
    fn activate(&mut self, sim_world: &mut ee_sim::World) {
        trigger_command(TriggerCommand::ShowText(false), sim_world);
        trigger_command(TriggerCommand::ShowAlphaSort(true), sim_world);
    }
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World) {
        edit_scenario_list(ScenarioElementKind::Objects, edit, sim_world);
    }
    fn fields(&mut self, entry: u32, sim_world: &ee_sim::World) -> EeScenarioObjectFields {
        scenario_object(self.0, entry, sim_world)
            .and_then(|id| Fields::read(self.0, id, sim_world)?.object())
            .unwrap_or_default()
    }
    fn edit(&mut self, entry: u32, edit: &mut dyn FnMut(&mut EeScenarioObjectFields), sim_world: &mut ee_sim::World) {
        let Some(id) = scenario_object(self.0, entry, sim_world) else { return };
        if let Some(object) = sim_world.scenario_mut().element_mut(id).and_then(|element| element.as_object_mut()) {
            edit(&mut object.mFields);
        }
    }
    fn set_parent(&mut self, entry: u32, parent: u32, sim_world: &mut ee_sim::World) {
        if let Some(id) = scenario_object(self.0, entry, sim_world) {
            ee_sim::scenario::entry::object_set_parent_for(sim_world, id, parent as i32);
        }
    }
    fn name(&mut self, entry: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        let id = scenario_object(self.0, entry, sim_world)?;
        let mut name = RecordText::ObjectName.read(self.0, id, sim_world).unwrap_or_default();
        name.truncate(until_nul(&name).len());
        Some(name)
    }
    fn show_name(&mut self, entry: u32, sim_world: &ee_sim::World) {
        if let Some(name) = self.name(entry, sim_world) {
            set_trigger_text(false, &name);
        }
    }
    fn store_name(&mut self, entry: u32, sim_world: &mut ee_sim::World) {
        let name = editor_snapshot().trigger_draft.name;
        self.commit(entry, Edit::Text(RecordText::ObjectName, until_nul(&name)), sim_world);
    }
    fn rename(&mut self, entry: u32, name: &[u8], sim_world: &mut ee_sim::World) {
        self.commit(entry, Edit::Text(RecordText::ObjectName, until_nul(name)), sim_world);
        self.show_name(entry, sim_world);
    }

    fn clear_selection(&mut self, sim_world: &mut ee_sim::World) {
        crate::editor::editor_calls::run_form_command(FormCommand::ClearSelection, sim_world);
    }
    fn selected_ids(&mut self) -> Vec<u32> {
        (0..selected_unit_count()).map(selected_unit_id).collect()
    }
    fn selected_class_name(&mut self, index: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        let id = crate::ui_runtime::uit_direct::sh_unit_name_id(
            UnitHandle::opt_raw(selected_unit(index, sim_world)),
            sim_world,
        );
        resource_string(i64::from(id as u32)).map(|name| until_nul(name).to_vec())
    }
    fn player_count(&mut self) -> u32 {
        crate::editor::editor_hosts::player_count().max(0) as u32
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        resource_string(i64::from(id)).unwrap_or_default().to_vec()
    }

    fn store_units(&mut self, entry: u32, ids: &[u32], sim_world: &mut ee_sim::World) {
        self.commit(entry, Edit::Units(ids), sim_world);
    }

    fn restore_units(&mut self, entry: u32, sim_world: &mut ee_sim::World) {
        // Selection can call back into the scenario. Finish reading its store before selecting live units.
        let Some(id) = scenario_object(self.0, entry, sim_world) else { return };
        let ids = ({
            let world = &*sim_world;
            world.scenario().element(id).and_then(|element| element.as_object()).map(|o| o.mUnits.items.clone())
        })
        .unwrap_or_default();
        for id in ids {
            if let Some(unit) = UnitHandle::from_raw(crate::rts::world::g_world_unit(id, sim_world)) {
                crate::editor::editor_calls::run_form_command(FormCommand::Select(unit), sim_world);
            }
        }
    }

    fn pointer(&self) -> Pointer {
        Pointer {
            view: crate::ui_host::obj_direct::view_rect(),
            press: if Ffi.mouse_left_just_pressed() {
                Some(Button::Left)
            } else if Ffi.mouse_right_just_pressed() {
                Some(Button::Right)
            } else {
                None
            },
            held: [Ffi.mouse_left_down(), Ffi.mouse_right_down()],
            released: [Ffi.mouse_left_just_unpressed(), Ffi.mouse_right_just_unpressed()],
            double: crate::input::input_direct::mouse_left_just_double_pressed(),
        }
    }
    fn gesture(&mut self, gesture: Gesture, sim_world: &mut ee_sim::World) {
        match gesture {
            Gesture::Begin => {
                Ffi.mouse_set_bounds(Ffi.view_left(), Ffi.view_top(), Ffi.view_right(), Ffi.view_bottom());
                return;
            }
            Gesture::Cancel => {}
            Gesture::Click(Button::Left, _) | Gesture::Box(..) => {
                ui14a_direct::trigger_selection(self.0, gesture, sim_world)
            }
            Gesture::Click(Button::Right, at) => {
                // (a miss gives the closest tile's centre)
                let point = crate::gamecpp::utilities::point_unit_or_tile(at, false, sim_world).position;
                ui14a_direct::trigger_remove(self.0, point.x, point.y, sim_world);
            }
            Gesture::SameType => {
                if let Some(unit) = crate::ui_host::tk_direct::su_pick(self.0, sim_world) {
                    if Ffi.unit_has_complex(unit, sim_world) {
                        ui14a_direct::trigger_add_visible_type(self.0, unit, sim_world);
                    }
                    crate::gamecpp::unit_dereference(self.0, unit.raw(), sim_world);
                }
            }
        }
        reset_bounds();
    }

    fn unit_sets(&mut self, sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)> {
        ee_sim::app::unit_sets::editor_sets_in(sim_world)
    }

    fn object_classes(&mut self, sim_world: &ee_sim::World) -> Vec<(u32, Vec<u8>)> {
        let entries = {
            let world = sim_world;
            ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot(world.unit_classes()).objects()
        };
        crate::editor::editor_sorted::object_classes(entries, |id| {
            crate::hud::hud_direct::resource_string(id as i64).unwrap_or_default()
        })
    }

    fn scenario_names(
        &mut self,
        kind: ee_sim::scenario::lists::NameList,
        sim_world: &mut ee_sim::World,
    ) -> Vec<String> {
        display_names(self.0, kind, sim_world)
    }
}

pub(super) struct ObjectPage(Object, &'static crate::sim_world::WorldCell);
impl ObjectPage {
    pub(crate) fn new(
        index: &mut u32,
        model: SharedEditorModel,
        owner: &'static crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> Self {
        let object =
            Object::new(&mut Host(owner), index, model, crate::gamecpp::startup::editor_font_height(), sim_world);
        Self(object, owner)
    }
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        let o = &self.0;
        let h = &mut Host(self.1);
        if let Some(edit) = event.list_edit(selection.wrapping_add(1)) {
            return o.edit_list(h, edit, sim_world);
        }
        match event {
            PageEvent::Deactivate => o.deactivate(h, sim_world),
            PageEvent::Activate => o.activate(h, sim_world),
            PageEvent::Store => o.store(h, selection, sim_world),
            PageEvent::Load => o.load(
                h,
                selection,
                |mode, sim_world| {
                    crate::editor::scenario_editor_ffi::select_object_mode(
                        crate::ui_runtime::ui_objects::editor_form(),
                        mode,
                        sim_world,
                    )
                },
                sim_world,
            ),
            PageEvent::MouseMove([x, y]) => o.mouse_move(h, x, y, sim_world),
            _ => {}
        }
    }
    pub(super) fn update_selection(&self, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.update_selection(&mut Host(self.1), selection, sim_world);
    }
    pub(super) fn is_select_on_map(&self) -> bool {
        self.0.is_select_on_map()
    }
    pub(super) fn set_select_on_map(&self, on_map: bool, sim_world: &mut ee_sim::World) {
        self.0.cancel_selection(&mut Host(self.1), sim_world);
        self.0.set_mode(if on_map { ObjectMode::Map } else { ObjectMode::Specification });
    }
    pub(super) fn clear_unit_list(&self) {
        self.0.clear_unit_list();
    }
    pub(super) fn clear_unit_ids(&self) {
        self.0.clear_unit_ids();
    }
}
impl Drop for ObjectPage {
    fn drop(&mut self) {
        if self.0.cancel_active_selection() {
            reset_bounds();
        }
    }
}

fn reset_bounds() {
    Ffi.mouse_set_bounds(
        0.,
        0.,
        crate::ui_host::obj_direct::gb_window_width(),
        crate::ui_host::obj_direct::gb_window_height(),
    );
}
