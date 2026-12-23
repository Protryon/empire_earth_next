//! Diplomacy events use the active iced model and the current game view.

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::diplomacy::with_model;
use crate::iced_ui::nav::Trigger;
use crate::menu::diplomacy::{DiplomacyEvent, DiplomacyHost, EeScreensDiplomacyPlayer};
use crate::menu::menus_ffi::Form;
use crate::ui_host::{game_calls, game_cpp::Ffi, game_view};
use ee_sim::ids::PlayerId;

pub(crate) fn set_checked(control: u32, checked: bool) {
    let event = with_model(|m| m.set_checked(control, checked)).flatten();
    if let Some(event) = event {
        crate::iced_ui::queue_nav_event(event);
    }
}

impl DiplomacyHost for Form {
    fn shift_down(&mut self) -> bool {
        game_calls::hk_shift(&mut Ffi) as i32 > 0
    }

    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn player_count(&mut self, world: &ee_sim::World) -> u32 {
        game_view::player_count(world)
    }
    fn current_player(&mut self, world: &ee_sim::World) -> Option<PlayerId> {
        usize::try_from(game_view::current_player(world)).ok().and_then(PlayerId::from_index)
    }
    fn has_player(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::has_player(self, world)
    }
    fn teams_locked(&mut self, world: &ee_sim::World) -> bool {
        game_view::teams_locked(world)
    }
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_multiplayer(self, world)
    }
    fn is_server(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_server(self, world)
    }

    fn event_control(&mut self) -> u32 {
        with_model(|m| m.entity()).unwrap_or_default()
    }
    fn hide(&mut self, control: u32) {
        with_model(|m| m.set_display_mode(control, 0));
    }
    fn checked(&mut self, control: u32) -> bool {
        with_model(|m| m.checked(control)).unwrap_or_default()
    }
    fn set_checked(&mut self, control: u32, checked: bool) {
        set_checked(control, checked);
    }
    fn set_toggle_event(&mut self, control: u32, event: DiplomacyEvent) {
        with_model(|m| {
            m.set_trigger(control, Trigger::Checked, event);
            m.set_trigger(control, Trigger::Unchecked, event);
        });
    }
    fn set_click_event(&mut self, control: u32, event: DiplomacyEvent) {
        with_model(|m| m.set_trigger(control, Trigger::ButtonUp, event));
    }
    fn set_right_click_event(&mut self, control: u32, event: DiplomacyEvent) {
        with_model(|m| m.set_trigger(control, Trigger::RightButtonUp, event));
    }
    fn player(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        let begun = crate::ui_host::sgvw::begin();
        // SAFETY: a player of the world (the fill found it)
        let r = crate::hud::hud_views::diplomacy_player(
            player,
            || crate::editor::es_direct::player_is_human(player.raw().into(), sim_world),
            sim_world,
        );
        if let Some(g) = begun {
            crate::ui_host::sgvw::record(g, &format!("DP {} {r:?}", player.raw()));
        }
        r
    }
    fn player_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8> {
        game_view::player_name(&mut Ffi, player.raw().into(), world)
    }
    fn civilization_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8> {
        game_view::civilization_name(&mut Ffi, player.raw().into(), world)
    }
    fn set_label(&mut self, control: u32, text: &[u8]) {
        with_model(|m| m.set_label(control, text));
    }
    fn label_number(&mut self, control: u32) -> i32 {
        with_model(|m| crate::campaign::atoi(&m.label(control))).unwrap_or_default()
    }
    fn tribute(&mut self, control: u32) -> i32 {
        with_model(|m| m.tribute(control)).unwrap_or_default()
    }
    fn set_tribute(&mut self, control: u32, amount: i32) {
        with_model(|m| m.set_tribute(control, amount));
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn pay_tribute(&mut self, to: PlayerId, amounts: [u32; 5]) {
        hud_sends::send(&hud_sends::tribute(to, &amounts));
    }
    fn change_resource(&mut self, player: PlayerId, resource: crate::hud::resource::Resource, amount: u32, add: bool) {
        hud_sends::send(&hud_sends::change_resource(player, resource, amount, add));
    }
    fn send_stance(&mut self, player: PlayerId, hostile: bool) {
        hud_sends::send(&hud_sends::stance(player, hostile));
    }
    fn send_custom_chat(&mut self, player: PlayerId, selected: bool) {
        hud_sends::send(&hud_sends::custom_chat(player, selected));
    }
    fn computer_ais(&mut self) -> Vec<crate::computer_menu::ComputerAi> {
        crate::computer_menu::ais()
    }
    fn difficulty_locked(&mut self, sim_world: &ee_sim::World) -> bool {
        crate::computer_menu::difficulty_locked(sim_world)
    }
}
