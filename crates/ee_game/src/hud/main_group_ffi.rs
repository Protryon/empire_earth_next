//! The live main panel group. Its key is resolved on each access of the group's own state, so an action may replace the
//! group.

use crate::hud::command_panel::{Command, PanelMode};
use crate::hud::hud_views;
use crate::hud::main_form_fields::{with_fields, with_group, PanelKey};
use crate::hud::main_group::{self, BuildQueue, GroupHost, HotKeyStep, MissingFace, PanelUnit, UnitTraits};
use crate::hud::main_group_calls;
use crate::hud::status_box::BoxControl;
use crate::hud::status_button::CommandTarget;
use crate::iced_ui::hud::Control;
use crate::iced_ui::hud_model;
use crate::input::hud_shortcuts::live::Shortcuts;
use crate::input::mouse_modes::MouseMode;
use crate::mods::presentation;
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_runtime::world_form::FormKey;
use ee_data::mod_events::{ScriptValue, ViewEvent};
use ee_sim::formations::FormationKind;
use ee_sim::World;

pub(crate) struct Panel {
    group: PanelKey,
    /// The main game form's key.
    form: FormKey,
}

impl main_group_calls::CommandPanel for Panel {
    fn node_kind(
        &self,
        node: ee_sim::ids::TechNodeId,
        sim_world: &ee_sim::World,
    ) -> Option<ee_sim::tech_tree_ids::EETechKind> {
        crate::ui_runtime::uit_direct::sbt_node_kind(node, sim_world)
    }
}

impl Panel {
    /// `None` while the form has no such group.
    pub(crate) fn of_group(group: PanelKey) -> Option<Self> {
        with_group(group, |g| g.owner).map(|form| Self { group, form })
    }

    fn fields<T: Default>(
        &self,
        f: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainGroupFields) -> T,
    ) -> T {
        with_group(self.group, |g| f(&mut g.fields)).unwrap_or_default()
    }
}

impl GroupHost for Panel {
    fn mode(&mut self) -> PanelMode {
        self.fields(|r| r.mode)
    }
    fn set_mode(&mut self, mode: PanelMode) {
        self.fields(|r| r.mode = mode);
    }
    fn hit_points(&mut self) -> i32 {
        self.fields(|r| r.hit_points)
    }
    fn set_hit_points(&mut self, hp: i32) {
        self.fields(|r| r.hit_points = hp);
    }
    fn shown_id(&mut self) -> u32 {
        self.fields(|r| r.unit_id)
    }
    fn set_shown_id(&mut self, id: u32) {
        self.fields(|r| r.unit_id = id);
    }
    fn previous_id(&mut self) -> u32 {
        self.fields(|r| r.previous_id)
    }
    fn set_previous_id(&mut self, id: u32) {
        self.fields(|r| r.previous_id = id);
    }
    fn reset_status(&mut self) {
        self.fields(|r| r.l1c = 0);
    }
    fn set_class_value(&mut self, value: i32) {
        self.fields(|r| r.l20 = value);
    }
    fn has_unit(&mut self) -> bool {
        self.fields(|r| r.has_unit)
    }
    fn set_has_unit(&mut self, shown: bool) {
        self.fields(|r| r.has_unit = shown);
    }
    fn reset_pending(&mut self) -> bool {
        self.fields(|r| r.reset.pending())
    }
    fn clear_reset(&mut self) {
        self.fields(|r| r.reset.set(false));
    }

    fn ui_state(&mut self) -> MouseMode {
        with_fields(Some(self.form), |fields| fields.ui_state).unwrap_or_default()
    }
    fn in_cinematic(&mut self, world: &World) -> bool {
        hud_views::in_cinematic(world)
    }
    fn show_control(&mut self, control: Control, shown: bool) {
        hud_model::record_visible(control, shown);
    }
    fn close_unit_panels(&mut self) {
        for menu in crate::hud::main_form::UnitMenu::ALL {
            hud_model::close_menu(menu);
        }
    }

    fn selected_count(&mut self, world: &World) -> usize {
        hud_views::icon_count(world)
    }
    fn selected(&mut self, index: usize, world: &World) -> Option<PanelUnit> {
        hud_views::selected_icon(index, world).map(|unit| PanelUnit(unit.0))
    }
    fn viewed_unit(&mut self, world: &World) -> Option<PanelUnit> {
        hud_views::viewed_unit(world)
    }
    fn world_unit(&mut self, id: u32, world: &World) -> Option<PanelUnit> {
        Ffi.mg_world_unit(id, world).map(PanelUnit)
    }
    fn player_unit(&mut self, id: u32, world: &World) -> Option<PanelUnit> {
        hud_views::player_unit(id, world)
    }

    fn unit_hit_points(&mut self, unit: PanelUnit, world: &World) -> i32 {
        unit.hit_points(world)
    }
    fn unit_id(&mut self, unit: PanelUnit, world: &World) -> u32 {
        unit.id(world)
    }
    fn unit_traits(&mut self, unit: PanelUnit, world: &World) -> UnitTraits {
        unit.traits(world)
    }
    fn unit_class_value(&mut self, unit: PanelUnit, world: &World) -> i32 {
        unit.class_value(world)
    }
    fn on_map_and_local(&mut self, unit: PanelUnit, world: &World) -> bool {
        unit.on_map_and_local(world)
    }
    fn is_airport(&mut self, unit: PanelUnit, world: &World) -> bool {
        unit.is_airport(world)
    }
    fn is_local(&mut self, unit: PanelUnit, world: &World) -> bool {
        unit.is_local(world)
    }
    fn is_worker(&mut self, unit: PanelUnit, world: &World) -> bool {
        unit.is_worker(world)
    }
    fn behavior(&mut self, unit: PanelUnit, world: &World) -> Option<main_group::Behavior> {
        main_group_calls::behavior(&mut Ffi, unit, world)
    }
    fn class_command(&mut self, unit: PanelUnit, index: usize, world: &World) -> Command {
        Command::from_button(unit.class_command(index, world))
    }
    fn before_ww2(&mut self, unit: PanelUnit, world: &World) -> bool {
        unit.before_ww2(world)
    }
    fn goal_time_left(&mut self, unit: PanelUnit, queue: u32, world: &World) -> u32 {
        Ffi.mg_time_left(unit.0, queue.into(), world) as u32
    }
    fn queue_len(&mut self, unit: PanelUnit, queue: BuildQueue, world: &World) -> u32 {
        match queue {
            BuildQueue::Production => unit.production_len(world),
            BuildQueue::Citizen => Ffi.mg_queue_size(unit.0, world) as u32,
        }
    }
    fn queued_technology(
        &mut self,
        unit: PanelUnit,
        queue: BuildQueue,
        index: u32,
        world: &World,
    ) -> Option<ee_sim::ids::TechnologyId> {
        match queue {
            BuildQueue::Production => unit.production_technology(index as usize, world),
            BuildQueue::Citizen => Ffi.mg_queue_key(unit.0, index, world),
        }
    }
    fn cloak(&mut self, unit: PanelUnit, on: bool, world: &mut World) {
        if on {
            Ffi.mg_add_cloak(unit.0, world);
        } else {
            Ffi.mg_remove_cloak(unit.0, world);
        }
    }
    fn formation(&mut self, world: &World) -> Option<FormationKind> {
        ee_sim::units::group_obj::selected_formation(world)
    }

    fn hide_status_box(&mut self, world: &World) {
        Ffi.mg_box_hide(self.group, world);
    }
    // Open verifies the database slots. The HUD binds these through its status box writers.
    fn bind_box_control(&mut self, _index: usize, control: BoxControl) {
        debug_assert!(hud_model::owns_control(Control::Box(control)));
    }
    fn bind_box_icon(&mut self, index: u32) {
        debug_assert!(hud_model::owns_control(Control::Box(BoxControl::Icon(index))));
    }
    fn fill_status_box(&mut self, unit: Option<PanelUnit>, world: &World) {
        Ffi.mg_box_fill(self.group, unit.map(|unit| unit.0), world);
    }
    fn refresh_status_box(&mut self, unit: PanelUnit, world: &World) {
        Ffi.mg_box_refresh(self.group, unit.0, world);
    }
    fn update_box_queue(&mut self, unit: PanelUnit, world: &World) {
        Ffi.mg_box_queued(self.group, unit.0, world);
    }
    fn update_icon_bar(&mut self, world: &mut World) {
        Ffi.hud_icon_bar_update(world);
    }

    fn show_commands(&mut self, unit: Option<PanelUnit>, world: &mut World) {
        main_group_calls::show_commands(&mut Ffi, self.group, unit, self, world);
        let loading = || ee_sim::world::WorldView::from_world(world).is_some_and(|view| view.loading_saved_game());
        if presentation::hears(ViewEvent::CommandButtons) && hud_model::has_commands() && !loading() {
            let unit = unit.map_or(ScriptValue::Nil, |unit| world.script_unit(unit.0));
            presentation::show(world, ViewEvent::CommandButtons, &[unit]);
        }
    }
    fn button_exists(&mut self, command: Command) -> bool {
        Ffi.mg_button_exists(command.button())
    }
    fn set_command(&mut self, control: Control, command: Command) {
        hud_model::bind_command(control, CommandTarget::Command(command));
    }
    fn copy_face(&mut self, control: Control, source: Control) {
        hud_model::copy_command_sprites(control, source);
    }
    fn missing_face(&mut self, face: MissingFace) {
        // the failed checks' source lines
        Ffi.mg_verify(match face {
            MissingFace::Behavior => 415,
            MissingFace::Formation => 462,
        });
    }
    fn remove_command_hot_keys(&mut self) {
        Shortcuts::for_owner(Some(self.form)).clear(2);
    }
    fn has_hot_key(&mut self, command: Command) -> bool {
        Ffi.mg_object_has_hot_key(command.button())
    }
    fn hot_key(&mut self, command: Command, step: HotKeyStep, control: Control) {
        if let Some(key) = Ffi.mg_object_hot_key(command.button()) {
            main_group_calls::hot_key(&mut Ffi, self.group, key, control, step);
        }
    }
    fn show_timer(&mut self, control: Control, time: u32, world: &World) {
        main_group_calls::show_timer(&mut Ffi, control, time, world);
    }

    fn reset_queued(&mut self, control: Control) {
        hud_model::reset_queued(control);
    }
    fn add_queued(&mut self, control: Control, count: i32) {
        hud_model::add_queued(control, count);
    }
    fn number_buttons(&mut self, unit: PanelUnit, world: &World) {
        if !presentation::hears(ViewEvent::ProductionNumber) {
            return;
        }
        let Some(record) = world.units().get_by_handle(unit.0) else { return };
        for control in Control::researches() {
            let Some(technology) = hud_model::research_technology(control) else { continue };
            let making = (record.complex.current_research)
                .is_some_and(|current| ee_sim::units::uu_reads::is_same_research(current, technology));
            let queued = hud_model::queued(control);
            let args = [
                world.script_unit(unit.0),
                ScriptValue::Whole(technology.raw().into()),
                ScriptValue::Whole(queued.into()),
                ScriptValue::YesNo(making),
            ];
            let own = if queued > 0 { queued } else { -1 };
            let number = presentation::ask_whole(world, ViewEvent::ProductionNumber, &args, own);
            hud_model::number_command(control, number);
        }
    }
    fn research_technology(&mut self, control: Control) -> Option<ee_sim::ids::TechnologyId> {
        hud_model::research_technology(control)
    }
}

/// The group's selected unit, `None` without a group.
pub(crate) fn selected_unit(group: PanelKey, world: &World) -> Option<PanelUnit> {
    main_group::selected_unit(&mut Panel::of_group(group)?, world)
}

/// A network message refreshes the shown unit and its buttons together.
pub(crate) fn show_selected_commands(group: PanelKey, world: &mut World) {
    if let Some(mut panel) = Panel::of_group(group) {
        let unit = main_group::selected_unit(&mut panel, world);
        panel.show_commands(unit, world);
    }
}
