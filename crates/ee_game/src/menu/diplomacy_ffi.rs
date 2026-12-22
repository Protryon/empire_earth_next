//! Diplomacy events use the active iced model and the current game view.

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::diplomacy::with_model;
use crate::iced_ui::nav::Trigger;
use crate::menu::diplomacy::{
    DiplomacyHost, EeScreensDiplomacyPlayer, EE_SCREENS_GAME_DS_CURRENT, EE_SCREENS_GAME_DS_PLAYERS,
    EE_SCREENS_GAME_DS_TEAMS_LOCKED, EE_SCREENS_TEXT_DS_CIVILIZATION, EE_SCREENS_TEXT_DS_NAME,
};
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::Form;

/// One of the diplomacy form's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::diplomacy::dispatch(host, event, sim_world)
}

pub(crate) fn set_checked(control: u32, checked: bool) {
    let event = with_model(|m| m.set_checked(control, checked)).flatten();
    if let Some(event) = event {
        crate::iced_ui::queue_nav_event(event);
    }
}

impl DiplomacyHost for Form {
    fn shift_down(&mut self) -> bool {
        crate::ui_host::game_calls::hk_shift(&mut crate::ui_host::game_cpp::Ffi) as i32 > 0
    }

    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn player_count(&mut self, world: &ee_sim::World) -> u32 {
        self.view(EE_SCREENS_GAME_DS_PLAYERS, 0, 0, world).unwrap_or_default()
    }
    fn current_player(&mut self, world: &ee_sim::World) -> u32 {
        self.view(EE_SCREENS_GAME_DS_CURRENT, 0, 0, world).unwrap_or_default()
    }
    fn has_player(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::has_player(self, world)
    }
    fn teams_locked(&mut self, world: &ee_sim::World) -> bool {
        self.view(EE_SCREENS_GAME_DS_TEAMS_LOCKED, 0, 0, world).is_some_and(|locked| locked != 0)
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
    fn set_toggle_event(&mut self, control: u32, event: u32) {
        with_model(|m| {
            m.set_trigger(control, Trigger::Checked, event);
            m.set_trigger(control, Trigger::Unchecked, event);
        });
    }
    fn set_click_event(&mut self, control: u32, event: u32) {
        with_model(|m| m.set_trigger(control, Trigger::ButtonUp, event));
    }
    fn set_right_click_event(&mut self, control: u32, event: u32) {
        with_model(|m| m.set_trigger(control, Trigger::RightButtonUp, event));
    }
    fn player(&mut self, index: u32, sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        let begun = crate::ui_host::sgvw::begin();
        // SAFETY: a player of the world (the fill found it)
        let r = crate::hud::hud_views::diplomacy_player(
            index,
            || crate::editor::es_direct::player_is_human(index, sim_world),
            sim_world,
        );
        if let Some(g) = begun {
            crate::ui_host::sgvw::record(g, &format!("DP {index} {r:?}"));
        }
        r
    }
    fn player_name(&mut self, index: u32, world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_DS_NAME, index, world)
    }
    fn civilization_name(&mut self, index: u32, world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_DS_CIVILIZATION, index, world)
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
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, sim_world)
    }
    fn pay_tribute(&mut self, to: u32, amounts: [u32; 5]) {
        hud_sends::send(&hud_sends::tribute(to, &amounts));
    }
    fn change_resource(&mut self, player: u32, resource: u32, amount: u32, add: bool) {
        hud_sends::send(&hud_sends::change_resource(player, resource, amount, add));
    }
    fn send_stance(&mut self, player: u32, hostile: bool) {
        hud_sends::send(&hud_sends::stance(player, hostile));
    }
    fn send_custom_chat(&mut self, player: u32, selected: bool) {
        hud_sends::send(&hud_sends::custom_chat(player, selected));
    }
    fn computer_ais(&mut self) -> Vec<crate::computer_menu::ComputerAi> {
        crate::computer_menu::ais()
    }
    fn difficulty_locked(&mut self, sim_world: &ee_sim::World) -> bool {
        crate::computer_menu::difficulty_locked(sim_world)
    }
}
