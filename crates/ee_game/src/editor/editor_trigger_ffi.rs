//! Trigger detail page lifetime and scenario operations. No toolkit controls are allocated.

use crate::editor::editor_form::SharedEditorModel;

use crate::editor::editor_players::SeplHost;
use crate::editor::editor_trigger::{StatementAction, Trigger};
use crate::editor::editor_tsubs::PageEvent;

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
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        use ee_sim::scenario::lists::NameList;
        let t = &self.0;
        let h = &mut Host(self.1);
        if let Some(op) = list_number(event) {
            return t.list_op(h, op, selection, sim_world);
        }
        match event {
            PageEvent::Activate => t.activate(
                h,
                display_names(self.1, NameList::Conditions, sim_world),
                display_names(self.1, NameList::Effects, sim_world),
                sim_world,
            ),
            PageEvent::Store => t.store(h, selection, sim_world),
            PageEvent::Load => t.load(h, selection, sim_world),
            PageEvent::Hide => t.show_options(false),
            PageEvent::Show => t.show_options(true),
            _ => {}
        }
    }
    pub(super) fn statement_action(&self, action: StatementAction, selection: u32, sim_world: &mut ee_sim::World) {
        let h = &mut Host(self.1);
        match action {
            StatementAction::Operator(control) => self.0.change_operator(h, selection, control, sim_world),
            StatementAction::Remove(control) => self.0.remove_entry(h, selection, control, sim_world),
            StatementAction::Step(direction) => self.0.step(h, selection, direction, sim_world),
        }
    }
}

/// The trigger and object pages' hosts still number the list changes.
pub(super) fn list_number(event: PageEvent) -> Option<i32> {
    use crate::editor::editor_object::*;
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
