//! Trigger object selection dispatches a separate action per gesture.
use super::editor_form::SharedEditorModel;

use crate::screens::editor_object::selection::{Button, Gesture, Pointer};
use crate::screens::editor_object::*;
use crate::screens::editor_players::SeplHost;
use crate::screens::game_cpp::{Cpp as _, Ffi};

use crate::screens::ui14a_direct;

struct Host(&'static crate::sim_world::WorldCell);

fn scenario_object(
    owner: &crate::sim_world::WorldCell,
    entry: u32,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::ScenarioElementId> {
    crate::screens::editor_trigx_ffi::scenario_element(
        owner,
        ee_sim::scenario::lists::ScenarioElementKind::Objects,
        entry,
        sim_world,
    )
}

impl ObjectHost for Host {
    fn store_units(&mut self, entry: u32, ids: &[u32], sim_world: &mut ee_sim::World) {
        if let Some(id) = scenario_object(self.0, entry, sim_world) {
            super::editor_records::Edit::Units(ids).commit(self.0, id, sim_world);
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
                crate::screens::editor_calls::sefm_call(
                    crate::screens::editor_form::EE_SCREENS_SEFM_SELECT_UNIT,
                    0,
                    unit,
                    None,
                    sim_world,
                );
            }
        }
    }

    fn pointer(&self) -> Pointer {
        Pointer {
            view: crate::screens::obj_direct::view_rect(),
            press: if Ffi.mouse_left_just_pressed() {
                Some(Button::Left)
            } else if Ffi.mouse_right_just_pressed() {
                Some(Button::Right)
            } else {
                None
            },
            held: [Ffi.mouse_left_down(), Ffi.mouse_right_down()],
            released: [Ffi.mouse_left_just_unpressed(), Ffi.mouse_right_just_unpressed()],
            double: crate::screens::input_direct::mouse_left_just_double_pressed(),
        }
    }
    fn gesture(&mut self, gesture: Gesture, sim_world: &mut ee_sim::World) {
        use crate::screens::ui15a_direct as pick;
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
                let unit = crate::screens::tk_direct::su_pick(self.0, sim_world);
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
            let world = &*sim_world;
            ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot(world.unit_classes()).objects()
        };
        super::editor_sorted::object_classes(entries, |id| {
            crate::screens::hud_direct::resource_string(id as i64).unwrap_or_default()
        })
    }

    fn scenario_names(
        &mut self,
        kind: ee_sim::scenario::lists::NameList,
        sim_world: &mut ee_sim::World,
    ) -> Vec<String> {
        super::editor_trigx_ffi::display_names(self.0, kind, sim_world)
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
        self.trigger(op, &mut crate::screens::editor_trigx::Statement { args, ..Default::default() }, i, f, sim_world)
    }

    fn trigger(
        &mut self,
        op: u32,
        call: &mut crate::screens::editor_trigx::Statement<'_>,
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        if op >= 100 {
            if let Some(r) = crate::screens::editor_direct::seob(op, call, i) {
                return r;
            }
            if let Some(r) = crate::screens::editor_trigx_ffi::seob(self.0, op, call, i, f, sim_world) {
                return r;
            }
            crate::screens::editor_hosts::seobx(op, call.args, i, f, sim_world)
        } else {
            crate::screens::editor_world::host(crate::sim_world::WorldScope::outputs(sim_world), op, i, f, |i, f| {
                crate::screens::editor_direct::sepl(Some(self.0), op, call.args, i, f, sim_world)
            })
        }
    }
}

pub(super) struct ObjectPage(Object, &'static crate::sim_world::WorldCell);
impl ObjectPage {
    pub(super) fn new(
        index: &mut u32,
        model: SharedEditorModel,
        owner: &'static crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> Self {
        let object =
            Object::new(&mut Host(owner), index, model, crate::gamecpp::startup::editor_font_height(), sim_world);
        Self(object, owner)
    }
    pub(super) fn call(&self, what: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32 {
        let o = &self.0;
        let h = &mut Host(self.1);
        match what {
            EE_SCREENS_SEOB_CLEAR_UNIT_LIST => o.clear_unit_list(),
            EE_SCREENS_SEOB_DEACTIVATE => o.deactivate(h, sim_world),
            EE_SCREENS_SEOB_LIST_OP => o.list_op(h, a as i32, b, sim_world),
            EE_SCREENS_SEOB_ACTIVATE => o.activate(h, sim_world),
            EE_SCREENS_SEOB_STORE => o.store(h, a, sim_world),
            EE_SCREENS_SEOB_LOAD => o.load(
                h,
                a,
                |mode, sim_world| {
                    crate::screens::scenario_editor_ffi::select_object_mode(
                        crate::screens::ui_objects::editor_form() as usize,
                        mode,
                        sim_world,
                    )
                },
                sim_world,
            ),
            EE_SCREENS_SEOB_UPDATE_SELECTION => o.update_selection(h, a, sim_world),
            EE_SCREENS_SEOB_IS_SELECT_ON_MAP => return o.is_select_on_map() as u32,
            EE_SCREENS_SEOB_SET_SELECT_ON_MAP => {
                o.cancel_selection(h, sim_world);
                o.set_mode(if a != 0 { ObjectMode::Map } else { ObjectMode::Specification })
            }
            EE_SCREENS_SEOB_CLEAR_UNIT_IDS => o.clear_unit_ids(),
            _ => {}
        }
        0
    }

    pub(super) fn mouse_move(&self, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        self.0.mouse_move(&mut Host(self.1), x, y, sim_world);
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
        crate::screens::obj_direct::gb_window_width(),
        crate::screens::obj_direct::gb_window_height(),
    );
}
