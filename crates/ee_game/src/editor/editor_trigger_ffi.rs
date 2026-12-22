//! Trigger detail page lifetime and scenario operations. No toolkit controls are allocated.

use crate::editor::editor_form::SharedEditorModel;

use crate::editor::editor_players::SeplHost;
use crate::editor::editor_trigger::Trigger;
use crate::editor::editor_trigger::*;

struct Host(&'static crate::sim_world::WorldCell);

impl SeplHost for Host {
    fn op(
        &mut self,
        op: u32,
        p: [usize; 3],
        i: &mut [i32; 4],
        _f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        crate::editor::editor_trigx_ffi::setr(self.0, op, p, i, sim_world).unwrap_or(0)
    }
}

use crate::editor::editor_trigx_ffi::display_names;

pub(super) struct TriggerPage(Trigger, &'static crate::sim_world::WorldCell);
impl TriggerPage {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        Self(Trigger::new(index, model), owner)
    }
    pub(super) fn call(&self, what: u32, selection: u32, a: u32, sim_world: &mut ee_sim::World) {
        let t = &self.0;
        let h = &mut Host(self.1);
        match what {
            EE_SCREENS_SETR_LIST_OP => t.list_op(h, a as i32, selection, sim_world),
            EE_SCREENS_SETR_ACTIVATE => {
                use ee_sim::scenario::lists::NameList;
                t.activate(
                    h,
                    display_names(self.1, NameList::Conditions, sim_world),
                    display_names(self.1, NameList::Effects, sim_world),
                    sim_world,
                );
            }
            EE_SCREENS_SETR_STORE => t.store(h, selection, sim_world),
            EE_SCREENS_SETR_LOAD => t.load(h, selection, sim_world),
            EE_SCREENS_SETR_HIDE => t.show_options(false),
            EE_SCREENS_SETR_SHOW => t.show_options(true),
            EE_SCREENS_SETR_CHANGE_OPERATOR => t.change_operator(h, selection, a, sim_world),
            EE_SCREENS_SETR_REMOVE_ENTRY => t.remove_entry(h, selection, a, sim_world),
            EE_SCREENS_SETR_STEP => t.step(h, selection, a, sim_world),
            _ => {}
        }
    }
}
