//! Trigger object selection dispatches a separate action per gesture.
use crate::editor::editor_form::SharedEditorModel;

use crate::editor::editor_object::selection::{Button, Gesture, Pointer};
use crate::editor::editor_object::*;
use crate::editor::editor_players::SeplHost;
use crate::editor::editor_tsubs::PageEvent;
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

use crate::ui_host::ui14a_direct;

struct Host(&'static crate::sim_world::WorldCell);

fn scenario_object(
    owner: &crate::sim_world::WorldCell,
    entry: u32,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::ScenarioElementId> {
    crate::editor::editor_trigx_ffi::scenario_element(
        owner,
        ee_sim::scenario::lists::ScenarioElementKind::Objects,
        entry,
        sim_world,
    )
}

impl ObjectHost for Host {
    fn store_units(&mut self, entry: u32, ids: &[u32], sim_world: &mut ee_sim::World) {
        if let Some(id) = scenario_object(self.0, entry, sim_world) {
            crate::editor::editor_records::Edit::Units(ids).commit(self.0, id, sim_world);
        }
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
            let unit = Ffi.world_unit(u64::from(id), sim_world);
            if unit != 0 {
                crate::editor::editor_calls::run_form_command(
                    crate::editor::editor_form::FormCommand::Select(unit),
                    sim_world,
                );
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
        use crate::ui_host::ui15a_direct as pick;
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
                Ffi.uh_point_reset();
                pick::selection_point(at, sim_world);
                ui14a_direct::trigger_remove(self.0, Ffi.uh_point_x(), Ffi.uh_point_y(), sim_world);
            }
            Gesture::SameType => {
                let unit = crate::ui_host::tk_direct::su_pick(self.0, sim_world);
                if unit != 0 {
                    if Ffi.unit_has_complex(unit, sim_world) {
                        ui14a_direct::trigger_add_visible_type(self.0, unit, sim_world);
                    }
                    crate::gamecpp::unit_dereference(self.0, unit, sim_world);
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
        crate::editor::editor_trigx_ffi::display_names(self.0, kind, sim_world)
    }
}

impl SeplHost for Host {
    fn op(
        &mut self,
        op: u32,
        args: [usize; 3],
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        self.trigger(op, &mut crate::editor::editor_trigx::Statement { args, ..Default::default() }, i, f, sim_world)
    }

    fn trigger(
        &mut self,
        op: u32,
        call: &mut crate::editor::editor_trigx::Statement<'_>,
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        if op >= 100 {
            if let Some(r) = crate::editor::editor_direct::seob(op, call, i) {
                return r;
            }
            if let Some(r) = crate::editor::editor_trigx_ffi::seob(self.0, op, call, i, f, sim_world) {
                return r;
            }
            crate::editor::editor_hosts::seobx(op, call.args, i, f, sim_world)
        } else {
            crate::editor::editor_world::host(sim_world, op, i, f, |i, f, sim_world| {
                crate::editor::editor_direct::sepl(Some(self.0), op, call.args, i, f, sim_world)
            })
        }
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
        if let Some(op) = list_number(event) {
            return o.list_op(h, op, selection, sim_world);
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
                        crate::ui_runtime::ui_objects::editor_word(),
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

/// The object page's host still numbers the list changes.
fn list_number(event: PageEvent) -> Option<i32> {
    Some(match event {
        PageEvent::Sort => EE_SCREENS_SEOB_SM_SORT,
        PageEvent::MoveDown => EE_SCREENS_SEOB_SM_DOWN,
        PageEvent::MoveUp => EE_SCREENS_SEOB_SM_UP,
        PageEvent::Delete => EE_SCREENS_SEOB_SM_DELETE,
        PageEvent::Duplicate => EE_SCREENS_SEOB_SM_DUPLICATE,
        PageEvent::New => EE_SCREENS_SEOB_SM_NEW,
        _ => return None,
    })
}

fn reset_bounds() {
    Ffi.mouse_set_bounds(
        0.,
        0.,
        crate::ui_host::obj_direct::gb_window_width(),
        crate::ui_host::obj_direct::gb_window_height(),
    );
}
