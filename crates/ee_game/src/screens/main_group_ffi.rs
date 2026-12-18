//! The group key is resolved on each operation so reentrant actions may replace the group.

use crate::screens::main_group::{self, GroupHost};

pub(super) struct Panel {
    pub(super) group: usize,
}

impl super::main_group_calls::CommandPanel for Panel {
    fn node_kind(&self, node: usize, sim_world: &ee_sim::World) -> i64 {
        super::uit_direct::sbt_node_kind(node, sim_world)
    }
}

impl GroupHost for Panel {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, sim_world: &mut ee_sim::World) -> i64 {
        let Some((owner, value)) = super::main_form_fields::with_group(self.group, |group| {
            (group.owner, super::main_form_fields::group_op(&mut group.fields, op, a, b))
        }) else {
            return 0;
        };
        if let Some(value) = value {
            return value;
        }
        if op == main_group::EE_SCREENS_MGR_OP_UI_STATE {
            return super::main_form_fields::with_fields(owner, |fields| i64::from(fields.mUIState)).unwrap_or(0);
        }
        if let Some(r) = crate::screens::hud_views::main_group(op, a, b, c, sim_world) {
            return r;
        }
        if op == main_group::EE_SCREENS_MGR_OP_REMOVE_HOT_KEYS {
            super::ui14a_direct::Shortcuts(owner as *mut _).clear(a as usize);
            return 0;
        }
        if let Some(r) = crate::screens::hud_views::main_group_visibility(op, a, b) {
            return r;
        }
        if let Some(r) = crate::screens::hud_direct::main_group(op, a, b) {
            return r;
        }
        if op == main_group::EE_SCREENS_MGR_OP_SHOW_COMMANDS {
            super::main_group_calls::show_commands(&mut super::game_cpp::Ffi, self.group, a as usize, self, sim_world);
            return 0;
        }
        super::main_group_calls::call(&mut super::game_cpp::Ffi, self.group, op, a, b, c, sim_world)
    }
}

/// A network message refreshes the shown unit and its buttons together.
pub(crate) fn show_selected_commands(group: usize, sim_world: &mut ee_sim::World) {
    {
        let mut panel = Panel { group };
        let unit = main_group::selected_unit(&mut panel, sim_world) as usize;
        super::main_group_calls::show_commands(&mut super::game_cpp::Ffi, group, unit, &mut panel, sim_world);
    }
}
