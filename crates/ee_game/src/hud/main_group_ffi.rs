//! The group key is resolved on each operation so reentrant actions may replace the group.

use crate::hud::main_group::{self, GroupHost};

pub(crate) struct Panel {
    pub(crate) group: usize,
}

impl crate::hud::main_group_calls::CommandPanel for Panel {
    fn node_kind(&self, node: usize, sim_world: &ee_sim::World) -> i64 {
        crate::ui_runtime::uit_direct::sbt_node_kind(node, sim_world)
    }
}

impl Panel {
    fn fields<T: Default>(
        &self,
        f: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainGroupFields) -> T,
    ) -> T {
        crate::hud::main_form_fields::with_group(self.group, |g| f(&mut g.fields)).unwrap_or_default()
    }
}

impl GroupHost for Panel {
    fn mode(&mut self) -> i32 {
        self.fields(|r| r.mMode)
    }
    fn set_mode(&mut self, mode: i32) {
        self.fields(|r| r.mMode = mode);
    }
    fn hit_points(&mut self) -> i32 {
        self.fields(|r| r.mHitPoints)
    }
    fn set_hit_points(&mut self, hp: i32) {
        self.fields(|r| r.mHitPoints = hp);
    }
    fn shown_id(&mut self) -> u32 {
        self.fields(|r| r.mUnitID)
    }
    fn set_shown_id(&mut self, id: u32) {
        self.fields(|r| r.mUnitID = id);
    }
    fn previous_id(&mut self) -> u32 {
        self.fields(|r| r.mPreviousID)
    }
    fn set_previous_id(&mut self, id: u32) {
        self.fields(|r| r.mPreviousID = id);
    }
    fn reset_status(&mut self) {
        self.fields(|r| r.mL1C = 0);
    }
    fn set_class_value(&mut self, value: i32) {
        self.fields(|r| r.mL20 = value);
    }
    fn has_unit(&mut self) -> bool {
        self.fields(|r| r.mHasUnit)
    }
    fn set_has_unit(&mut self, shown: bool) {
        self.fields(|r| r.mHasUnit = shown);
    }
    fn reset_pending(&mut self) -> bool {
        self.fields(|r| r.mReset.pending())
    }
    fn clear_reset(&mut self) {
        self.fields(|r| r.mReset.set(false));
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, sim_world: &mut ee_sim::World) -> i64 {
        let Some(owner) = crate::hud::main_form_fields::with_group(self.group, |group| group.owner) else {
            return 0;
        };
        if op == main_group::EE_SCREENS_MGR_OP_UI_STATE {
            return crate::hud::main_form_fields::with_fields(owner, |fields| i64::from(fields.mUIState)).unwrap_or(0);
        }
        if let Some(r) = crate::hud::hud_views::main_group(op, a, b, c, sim_world) {
            return r;
        }
        if op == main_group::EE_SCREENS_MGR_OP_REMOVE_HOT_KEYS {
            crate::input::hud_shortcuts::live::Shortcuts::for_owner(owner).clear(a as usize);
            return 0;
        }
        if let Some(r) = crate::hud::hud_views::main_group_visibility(op, a, b) {
            return r;
        }
        if let Some(r) = crate::hud::hud_direct::main_group(op, a, b) {
            return r;
        }
        if op == main_group::EE_SCREENS_MGR_OP_SHOW_COMMANDS {
            crate::hud::main_group_calls::show_commands(
                &mut crate::ui_host::game_cpp::Ffi,
                self.group,
                a as usize,
                self,
                sim_world,
            );
            return 0;
        }
        crate::hud::main_group_calls::call(&mut crate::ui_host::game_cpp::Ffi, self.group, op, a, b, c, sim_world)
    }
}

/// A network message refreshes the shown unit and its buttons together.
pub(crate) fn show_selected_commands(group: usize, sim_world: &mut ee_sim::World) {
    {
        let mut panel = Panel { group };
        let unit = main_group::selected_unit(&mut panel, sim_world) as usize;
        crate::hud::main_group_calls::show_commands(
            &mut crate::ui_host::game_cpp::Ffi,
            group,
            unit,
            &mut panel,
            sim_world,
        );
    }
}
