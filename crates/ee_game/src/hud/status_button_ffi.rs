//! The command buttons' live host: the HUD resolves a slot to a command or a technology, and the calls go through the
//! form call that owns the slot.

use ee_sim::World;

use super::command_panel::EE_SCREENS_BUTTON_ICON_NONE;
use super::hud_direct::FormCallHead;
use super::hud_views as views;
use super::main_form::{
    EeScreensMainFormIo, EE_SCREENS_MF_FIELD_CURSOR_LOCKED, EE_SCREENS_MF_OP_CHAT_LOG_ERROR,
    EE_SCREENS_MF_OP_MAIN_BACKGROUND, EE_SCREENS_MF_OP_MAIN_ENTITY_GROUP, EE_SCREENS_MF_OP_PLAY_SOUND,
    EE_SCREENS_MF_OP_REFRESH_MAIN_FORM, EE_SCREENS_MF_OP_RESOURCE, EE_SCREENS_MF_OP_SET_FIELD,
    EE_SCREENS_MF_OP_TEXT_STRING,
};
use super::main_form_ffi;
use super::status_button::*;
use super::status_button_calls as calls;
use crate::iced_ui::hud::CommandFace;
use crate::iced_ui::hud_model;
use crate::input::mouse_modes::{EE_SCREENS_MF_OP_MD_FIRST, EE_SCREENS_MF_OP_MD_POINTER, EE_SCREENS_MF_OP_MD_UI_STATE};
use crate::sim_world::WorldScope;
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_host::{tk_direct, ui14a_direct as game, ui15a_direct};
use crate::ui_runtime::{uit_direct, uit_globals};

struct LiveHost<'a, 'scope> {
    call: &'a mut FormCallHead<'scope>,
    target: CommandTarget,
    last_error: &'a mut u32,
    face: CommandFace,
}

impl LiveHost<'_, '_> {
    /// One of the form's own calls.
    fn form(&mut self, op: u32, a: i64, b: i64, world: &mut World) -> i64 {
        main_form_ffi::op(self.call, op, a, b, &mut EeScreensMainFormIo::default(), world)
    }
    fn research(&self) -> Option<Research> {
        match self.target {
            CommandTarget::Research(research) => Some(research),
            CommandTarget::Button(_) => None,
        }
    }
    fn node(&self, world: &World) -> Option<usize> {
        let research = self.research()?;
        Some(game::research_node(self.call, research.technology, world))
    }
    fn start(&mut self, mode: u32, world: &mut World) {
        if let Some(research) = self.research() {
            main_form_ffi::ee_screens_main_form_start(self.call, mode, research.technology.into(), world);
        }
    }
    fn hot_key_name(&mut self, key: Option<crate::input::hotkeyobj::HotKey>) -> Option<Vec<u8>> {
        ui15a_direct::sbt_hot_key_name(self.call, key?);
        Some(self.call.text.bytes().to_vec())
    }
    fn views<'w>(&self, world: &'w World) -> WorldScope<'w> {
        WorldScope::borrowed(world, self.call.owner)
    }
}

impl ButtonHost for LiveHost<'_, '_> {
    fn is_command(&mut self) -> bool {
        matches!(self.target, CommandTarget::Button(_))
    }
    fn button(&mut self) -> u32 {
        match self.target {
            CommandTarget::Button(index) => index,
            CommandTarget::Research(_) => 0,
        }
    }

    fn node_present(&mut self, world: &World) -> bool {
        self.node(world).is_some_and(|node| node != 0)
    }
    fn node_kind(&mut self, world: &World) -> i32 {
        self.node(world).map_or(0, |node| uit_direct::sbt_node_kind(node, world) as i32)
    }
    fn node_class(&mut self, world: &World) -> i64 {
        self.node(world).map_or(0, |node| uit_direct::sbt_node_class(node, world))
    }
    fn node_makes_unit(&mut self, world: &World) -> bool {
        self.node(world).is_some_and(|node| uit_direct::sbt_node_makes_unit(node, world) != 0)
    }
    fn node_contains(&mut self, unit_type: i64, world: &World) -> bool {
        self.node(world).is_some_and(|node| game::sbt_node_contains(node, unit_type, world))
    }
    fn node_name_id(&mut self, world: &World) -> i32 {
        self.node(world).map_or(0, |node| uit_direct::sbt_node_name_id(node, world) as i32)
    }
    fn node_calamity(&mut self, world: &World) -> u32 {
        self.node(world).map_or(0, |node| uit_direct::sbt_node_calamity(node, world) as u32)
    }
    fn node_calamity_cost(&mut self, world: &World) -> i64 {
        let calamity = self.node(world).map_or(0, |node| ui15a_direct::sbt_node_calamity_class(node, world));
        if calamity == 0 {
            0
        } else {
            game::sbt_calamity_cost(calamity, world)
        }
    }
    fn calamity_cost(&mut self, calamity: u32, world: &World) -> i32 {
        let class = Ffi.sbt_calamity_class(calamity.into(), world);
        Ffi.sbt_calamity_cost(class, world) as i32
    }

    fn class_present(&mut self, class: i64, world: &World) -> bool {
        calls::class_present(self.call, class, world)
    }
    fn class_is_land_building(&mut self, class: i64, world: &World) -> bool {
        calls::class_is_land_building(&mut Ffi, self.call, class, world)
    }
    fn class_is_gate(&mut self, class: i64, world: &World) -> bool {
        calls::class_is_gate(self.call, class, world)
    }
    fn class_upgrade_named(&mut self, class: i64, world: &World) -> bool {
        let class = Ffi.sbt_class(self.call, class, world);
        Ffi.sbt_class_upgrade_named(class, world)
    }
    fn class_population(&mut self, class: i64, world: &World) -> i32 {
        let class = Ffi.sbt_class(self.call, class, world);
        Ffi.sbt_class_population(class, world) as i32
    }
    fn class_name_id(&mut self, class: i64, world: &World) -> i64 {
        calls::class_name_id(self.call, class, world)
    }

    fn group_count(&mut self, world: &World) -> Option<u32> {
        views::group_count(&self.views(world))
    }
    fn has_unit(&mut self, index: u32, world: &World) -> bool {
        views::group_unit_type(&self.views(world), index).is_some()
    }
    fn unit_type(&mut self, index: u32, world: &World) -> i64 {
        views::group_unit_type(&self.views(world), index).unwrap_or(0)
    }
    fn held_power(&mut self, index: u32, world: &World) -> i64 {
        let unit = Ffi.sbt_unit(index.into(), world);
        Ffi.sbt_unit_power(unit, world)
    }
    fn power(&mut self, index: u32, world: &World) -> i64 {
        let unit = Ffi.sbt_unit(index.into(), world);
        Ffi.sbt_unit_get_power(unit, world)
    }
    fn is_cloaked(&mut self, index: u32, world: &World) -> bool {
        let unit = Ffi.sbt_unit(index.into(), world);
        Ffi.sbt_unit_cloaked(unit, world)
    }
    fn is_priest(&mut self, index: u32, world: &World) -> bool {
        calls::is_priest(&mut Ffi, index, world)
    }
    fn conversion_cost(&mut self, index: u32, world: &World) -> i32 {
        let unit = Ffi.sbt_unit(index.into(), world);
        Ffi.sbt_conversion_cost(unit, world) as i32
    }
    fn in_fanatic_set(&mut self, unit_type: i64, world: &World) -> bool {
        Ffi.sbt_in_fanatic_set(self.call, unit_type, world)
    }
    fn find_transport(&mut self, world: &mut World) -> bool {
        // (the answer's second bit: a unit is held)
        self.form(EE_SCREENS_MF_OP_MD_FIRST, 0, 0, world) & 1 != 0
    }
    fn transport_category(&mut self, world: &World) -> i64 {
        Ffi.sbt_first_category(self.call, world)
    }
    fn transport_type(&mut self, world: &World) -> i64 {
        Ffi.sbt_first_type(self.call, world)
    }

    fn unload_cost(&mut self) -> i64 {
        i64::from(ee_sim::units::ucx_transports::FORTRESS_UNLOAD_COST)
    }
    fn game_resources(&mut self, world: &World) -> i32 {
        Ffi.sbt_game_resources(world) as i32
    }
    fn game_clock(&mut self, world: &World) -> f32 {
        Ffi.sbt_game_clock(world)
    }
    fn world_long(&mut self, index: i64) -> i64 {
        Ffi.sbt_world_long(index)
    }
    fn can_produce(&mut self, count: i64, world: &mut World) -> bool {
        self.research().is_some_and(|r| game::can_produce_research(self.call, r, count, world))
    }
    fn can_produce_quietly(&mut self, world: &mut World) -> bool {
        self.research().is_some_and(|r| game::can_produce_quiet(self.call, r, world))
    }
    fn resource(&mut self, resource: i64, world: &mut World) -> i64 {
        // (the form counts the resources from the second)
        self.form(EE_SCREENS_MF_OP_RESOURCE, resource - 2, 0, world)
    }
    fn trade_price(&mut self, trade: Trade, world: &World) -> i64 {
        Ffi.sbt_trade_price(trade.resource, trade.sell, world)
    }
    fn shift_held(&mut self) -> bool {
        Ffi.sbt_shift()
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn last_refusal(&mut self) -> u32 {
        *self.last_error
    }
    fn set_last_refusal(&mut self, time: u32) {
        *self.last_error = time;
    }
    fn help_text(&mut self, text: HelpText, world: &World) -> Option<Vec<u8>> {
        match (text, self.target) {
            (HelpText::String(id), _) => Ffi.sbt_text_string(self.call, id),
            (HelpText::UpgradeName(class), _) => Ffi.sbt_text_upgrade_name(self.call, class, world),
            (HelpText::ObjectHotKey, CommandTarget::Button(index)) => {
                return self.hot_key_name(game::mg_object_hot_key(index));
            }
            (HelpText::NodeHotKey, CommandTarget::Research(_)) => {
                let node = self.node(world)?;
                return self.hot_key_name(uit_globals::sbt_node_hot_key(node, world));
            }
            (HelpText::Cost, CommandTarget::Research(r)) => game::hud_node_cost(self.call, r, world),
            _ => return None,
        }
        debug_assert_eq!(tk_direct::sbt_text_length(self.call), self.call.text.bytes().len() as i64);
        Some(self.call.text.bytes().to_vec())
    }

    fn send(&mut self, message: ButtonMessage, world: &mut World) {
        match (message, self.target) {
            (ButtonMessage::Unload, _) => Ffi.sbt_send_unload(self.call, world),
            (ButtonMessage::Research { five }, CommandTarget::Research(r)) => {
                game::send_research(r.unit_id, r.technology, five)
            }
            (ButtonMessage::CancelResearch { five }, CommandTarget::Research(r)) => {
                game::send_remove_research(r.unit_id, r.technology, five)
            }
            _ => {
                if let Some(message) = super::hud_sends::status_button(message) {
                    super::hud_sends::send(&message);
                }
            }
        }
    }
    fn play_sound(&mut self, sound: i64, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_PLAY_SOUND, sound, 0, world);
    }
    fn show_panel(&mut self, group: i64, background: i64, shown: bool, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_MAIN_ENTITY_GROUP, group, shown.into(), world);
        self.form(EE_SCREENS_MF_OP_MAIN_BACKGROUND, background, shown.into(), world);
    }
    fn refill_main_group(&mut self, flag: bool) {
        calls::refill_main_group(&mut Ffi, flag);
    }
    fn refresh_group(&mut self, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_REFRESH_MAIN_FORM, 0, 0, world);
    }
    fn lock_cursor(&mut self, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_SET_FIELD, EE_SCREENS_MF_FIELD_CURSOR_LOCKED, 1, world);
    }
    fn set_pointer(&mut self, pointer: i64, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_MD_POINTER, pointer, 0, world);
    }
    fn set_ui_state(&mut self, state: i64, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_MD_UI_STATE, state, 0, world);
    }
    fn show_cancel(&mut self) {
        hud_model::record_visible(crate::iced_ui::hud::CTL_CANCEL_UI_MODE, true);
    }
    fn start_patrol(&mut self, world: &mut World) {
        main_form_ffi::ee_screens_main_form_start(self.call, 4, 0, world);
    }
    fn start_flare(&mut self, world: &mut World) {
        main_form_ffi::ee_screens_main_form_start(self.call, 3, 0, world);
    }
    fn start_wall(&mut self, world: &mut World) {
        self.start(1, world);
    }
    fn start_gate(&mut self, world: &mut World) {
        self.start(0, world);
    }
    fn start_calamity(&mut self, world: &mut World) {
        self.start(2, world);
    }
    fn build_unit(&mut self, world: &mut World) {
        if let Some(r) = self.research() {
            main_form_ffi::ee_screens_main_form_build_unit(self.call, r.unit_id.into(), r.technology.into(), world);
        }
    }
    fn chat_string(&mut self, string: i64) {
        calls::chat_string(&mut Ffi, string);
    }
    fn set_reason(&mut self, string: i64, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_TEXT_STRING, string, 0, world);
    }
    fn chat_reason(&mut self, world: &mut World) {
        self.form(EE_SCREENS_MF_OP_CHAT_LOG_ERROR, 0, 0, world);
    }

    fn queued_count(&mut self) -> i64 {
        self.face.queue_count.into()
    }
    fn set_available(&mut self, available: bool) {
        self.face.disabled = !available;
    }
    fn has_object(&mut self) -> bool {
        self.face.icon_id.is_some()
    }
    fn set_icon(&mut self, icon: u32) {
        if icon == EE_SCREENS_BUTTON_ICON_NONE {
            self.face.icon_id = None;
            self.face.disabled = false;
        }
    }
}

pub(crate) fn dispatch_live_click(
    form: usize,
    target: CommandTarget,
    last_error: &mut u32,
    right_button: bool,
    shift: bool,
    sim_world: &mut World,
) {
    game::with_form_call(WorldScope::outputs(sim_world), form, |call| {
        dispatch_hud_click(
            &mut LiveHost { call, target, last_error, face: CommandFace::default() },
            right_button,
            shift,
            sim_world,
        )
    });
}

pub(crate) fn hud_command_help(target: CommandTarget, sim_world: &mut World) -> String {
    game::with_form_call(WorldScope::outputs(sim_world), crate::ui_runtime::ui_objects::main_game_word(), |call| {
        let mut host = LiveHost { call, target, last_error: &mut 0, face: CommandFace::default() };
        String::from_utf8_lossy(&help_bytes(&mut host, sim_world)).into_owned()
    })
}

/// Reuse the current form call after its group refresh. Do all game queries outside
/// the mailbox lock, then publish the command panel as one update.
pub(crate) fn refresh_commands(call: &mut FormCallHead, sim_world: &mut World) {
    let mut buttons = hud_model::command_snapshot();
    for (_, target, face) in &mut buttons {
        face.icon_id = game::command_icon(*target, sim_world);
        let mut host = LiveHost { call, target: *target, last_error: &mut 0, face: *face };
        copy_data(&mut host, sim_world);
        *face = host.face;
    }
    hud_model::publish_commands(buttons);
}
