//! The group key is resolved on each operation so reentrant actions may replace the group.

use ee_sim::World;

use crate::hud::hud_views::main_group as reads;
use crate::hud::main_group::{self, GroupHost, HotKeyStep, UnitKind};
use crate::hud::main_group_calls;
use crate::iced_ui::hud_model;
use crate::ui_host::game_cpp::{Cpp, Ffi};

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

impl Panel {
    /// The main game form the group belongs to, while the group is registered.
    fn owner(&self) -> Option<usize> {
        crate::hud::main_form_fields::with_group(self.group, |group| group.owner)
    }

    /// A closed group answers nothing.
    fn live<T: Default>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        if self.owner().is_some() {
            f(self)
        } else {
            T::default()
        }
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

    fn ui_state(&mut self) -> i32 {
        self.owner()
            .and_then(|owner| crate::hud::main_form_fields::with_fields(owner, |fields| fields.mUIState))
            .unwrap_or(0) as i32
    }
    fn show_control(&mut self, control: u32, shown: bool) {
        self.live(|_| hud_model::record_visible(control, shown))
    }
    fn close_unit_panels(&mut self) {
        self.live(|_| {
            for (group, background) in [(9, 0x97), (8, 0x98)] {
                hud_model::record_group(group, false);
                hud_model::record_background(background, false);
            }
        })
    }
    fn show_commands(&mut self, unit: i64, world: &mut World) {
        self.live(|panel| main_group_calls::show_commands(&mut Ffi, panel.group, unit as usize, panel, world))
    }
    fn remove_hot_keys(&mut self, group: u32) {
        if let Some(owner) = self.owner() {
            crate::input::hud_shortcuts::live::Shortcuts::for_owner(owner).clear(group as usize);
        }
    }
    fn update_icon_bar(&mut self, world: &mut World) {
        self.live(|_| {
            Ffi.hud_icon_bar_update(world);
        })
    }
    fn in_cinematic(&mut self, world: &World) -> bool {
        self.live(|_| reads::in_cinematic(world))
    }
    fn selected_count(&mut self, world: &World) -> u32 {
        self.live(|_| reads::selected_count(world))
    }
    fn selected_unit(&mut self, index: u32, world: &World) -> i64 {
        self.live(|_| reads::selected_unit(index, world))
    }
    fn viewed_unit(&mut self, world: &World) -> i64 {
        self.live(|_| reads::viewed_unit(world))
    }
    fn world_unit(&mut self, id: u32, world: &World) -> i64 {
        self.live(|_| Ffi.mg_world_unit(id, world) as i64)
    }
    fn player_unit(&mut self, id: u32, world: &World) -> i64 {
        self.live(|_| reads::player_unit(id, world))
    }
    fn formation(&mut self, world: &World) -> i32 {
        self.live(|_| Ffi.mg_formation_type(world) as i32)
    }
    fn unit_hit_points(&mut self, unit: i64, world: &World) -> i32 {
        self.live(|_| reads::unit_hit_points(unit, world))
    }
    fn unit_id(&mut self, unit: i64, world: &World) -> u32 {
        self.live(|_| crate::hud::hud_views::unit_id(unit, world) as u32)
    }
    fn unit_kind(&mut self, unit: i64, world: &World) -> UnitKind {
        self.live(|_| reads::unit_kind(unit, world))
    }
    fn unit_class_value(&mut self, unit: i64, world: &World) -> i32 {
        self.live(|_| reads::unit_class_value(unit, world))
    }
    fn on_map_and_local(&mut self, unit: i64, world: &World) -> bool {
        self.live(|_| reads::on_map_and_local(unit, world))
    }
    fn is_airport(&mut self, unit: i64, world: &World) -> bool {
        self.live(|_| reads::is_airport(unit, world))
    }
    fn complex_is_local(&mut self, unit: i64, world: &World) -> bool {
        self.live(|_| reads::complex_is_local(unit, world))
    }
    fn is_worker(&mut self, unit: i64, world: &World) -> bool {
        self.live(|_| reads::is_worker(unit, world))
    }
    fn before_ww2(&mut self, unit: i64, world: &World) -> bool {
        self.live(|_| reads::before_ww2(unit, world))
    }
    fn set_cloaked(&mut self, unit: i64, cloaked: bool, world: &mut World) {
        self.live(|_| main_group_calls::set_cloaked(&mut Ffi, unit, cloaked, world))
    }
    fn behavior(&mut self, unit: i64, world: &World) -> Option<u32> {
        self.live(|_| main_group_calls::behavior(&mut Ffi, unit, world))
    }
    fn command(&mut self, unit: i64, slot: u32, world: &World) -> u32 {
        self.live(|_| reads::command(unit, slot, world))
    }
    fn time_left(&mut self, unit: i64, queue: u32, world: &World) -> u32 {
        self.live(|_| Ffi.mg_time_left(unit as usize, queue.into(), world) as u32)
    }
    fn queue_len(&mut self, unit: i64, worker: bool, world: &World) -> u32 {
        self.live(|_| {
            if worker {
                Ffi.mg_queue_size(unit as usize, world) as u32
            } else {
                reads::build_queue_len(unit, world)
            }
        })
    }
    fn queued_technology(&mut self, unit: i64, worker: bool, index: u32, world: &World) -> i32 {
        self.live(|_| {
            if worker {
                Ffi.mg_queue_key(unit as usize, index, world) as i32
            } else {
                reads::build_queue_technology(unit, index, world)
            }
        })
    }
    fn has_button_object(&mut self, button: u32) -> bool {
        self.live(|_| Ffi.mg_button_object(button) != 0)
    }
    fn has_hot_key(&mut self, button: u32) -> bool {
        self.live(|_| Ffi.mg_object_has_hot_key(button))
    }
    fn hot_key(&mut self, button: u32, control: u32, step: HotKeyStep) {
        self.live(|panel| {
            let key = Ffi.mg_object_hot_key(button);
            main_group_calls::hot_key(&mut Ffi, panel.group, key, control as usize, step);
        })
    }
    fn set_command(&mut self, control: u32, button: u32) {
        self.live(|_| {
            hud_model::bind_command(control, crate::hud::status_button::CommandTarget::Button(button));
        })
    }
    fn copy_bitmaps(&mut self, control: u32, source: u32) {
        self.live(|_| hud_model::copy_command_sprites(control, source))
    }
    fn show_timer(&mut self, control: u32, time: u32, world: &World) {
        self.live(|panel| main_group_calls::show_timer(&mut Ffi, panel.group, control, time, world))
    }
    fn button_technology(&mut self, control: u32) -> Option<i32> {
        self.live(|_| hud_model::command_technology(control))
    }
    fn reset_count(&mut self, control: u32) {
        self.live(|_| hud_model::reset_command_count(control))
    }
    fn add_count(&mut self, control: u32, count: i32) {
        self.live(|_| hud_model::add_command_count(control, count))
    }
    fn verify_failed(&mut self, line: u32) {
        self.live(|_| Ffi.mg_verify(line.into()))
    }
    fn fill_status_box(&mut self, unit: i64, world: &World) {
        self.live(|panel| Ffi.mg_box_fill(panel.group, unit as usize, world))
    }
    fn refresh_status_box(&mut self, unit: i64, world: &World) {
        self.live(|panel| Ffi.mg_box_refresh(panel.group, unit as usize, world))
    }
    fn hide_status_box(&mut self, world: &World) {
        self.live(|panel| Ffi.mg_box_hide(panel.group, world))
    }
    fn update_queued_counts(&mut self, unit: i64, world: &World) {
        self.live(|panel| Ffi.mg_box_queued(panel.group, unit as usize, world))
    }
    // Open verifies the database slots. The HUD binds these through its status box writers.
    fn bind_status_box(&mut self, _slot: u32, control: u32) {
        debug_assert!(hud_model::owns_control(control));
    }
    fn bind_status_box_pair(&mut self, index: u32) {
        debug_assert!(hud_model::owns_control(crate::iced_ui::hud::CTL_UPGRADE_FIRST + index));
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
