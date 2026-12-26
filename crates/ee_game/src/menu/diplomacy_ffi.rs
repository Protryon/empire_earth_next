//! Diplomacy events use the active iced model and the current game view.

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::diplomacy::with_model;
use crate::iced_ui::nav::Trigger;
use crate::menu::diplomacy::{Control, DiplomacyEvent, DiplomacyHost, EeScreensDiplomacyPlayer};
use crate::menu::menus_ffi::Form;
use crate::ui_host::{game_calls, game_cpp::Ffi, game_view};
use ee_sim::ids::PlayerId;

pub(crate) fn set_checked(control: Control, checked: bool) {
    let event = with_model(|m| m.set_checked(control.number(), checked)).flatten();
    if let Some(event) = event {
        crate::iced_ui::queue_nav_event(event);
    }
}

/// In both the window and the standalone game all reads, form actions
/// and display state use the same desktop model. The owner supplies
/// navigation, input modifiers and the destination for outgoing commands.
pub(crate) trait Channel {
    fn model<R>(&mut self, op: impl FnOnce(&mut crate::iced_ui::nav::Model) -> R) -> Option<R>;
    fn toggle(&mut self, control: Control, checked: bool);
    fn shift(&mut self) -> bool;
    fn close(&mut self);
    fn multiplayer(&mut self, world: &ee_sim::World) -> bool;
    fn server(&mut self, world: &ee_sim::World) -> bool;
    fn pay(&mut self, to: PlayerId, amounts: [u32; 5]);
    fn change(&mut self, player: PlayerId, resource: crate::hud::resource::Resource, amount: u32, add: bool);
    fn stance(&mut self, player: PlayerId, hostile: bool);
    fn chat(&mut self, player: PlayerId, selected: bool);
    fn computer(&mut self, player: PlayerId, engine: ee_data::player::ComputerEngine, difficulty: u8);
}

impl Channel for Form {
    fn model<R>(&mut self, op: impl FnOnce(&mut crate::iced_ui::nav::Model) -> R) -> Option<R> {
        with_model(op)
    }
    fn toggle(&mut self, control: Control, checked: bool) {
        set_checked(control, checked)
    }
    fn shift(&mut self) -> bool {
        game_calls::hk_shift(&mut Ffi) as i32 > 0
    }

    fn close(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn multiplayer(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_multiplayer(self, world)
    }
    fn server(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_server(self, world)
    }
    fn pay(&mut self, to: PlayerId, amounts: [u32; 5]) {
        hud_sends::send(&hud_sends::tribute(to, &amounts));
    }
    fn change(&mut self, player: PlayerId, resource: crate::hud::resource::Resource, amount: u32, add: bool) {
        hud_sends::send(&hud_sends::change_resource(player, resource, amount, add));
    }
    fn stance(&mut self, player: PlayerId, hostile: bool) {
        hud_sends::send(&hud_sends::stance(player, hostile));
    }
    fn chat(&mut self, player: PlayerId, selected: bool) {
        hud_sends::send(&hud_sends::custom_chat(player, selected));
    }

    fn computer(&mut self, player: PlayerId, engine: ee_data::player::ComputerEngine, difficulty: u8) {
        hud_sends::send(&hud_sends::computer_ai(player, engine, difficulty));
    }
}

pub(crate) fn apply(host: &mut impl Channel, action: crate::iced_ui::diplomacy::Action, world: &mut ee_sim::World) {
    use crate::iced_ui::diplomacy::Action;
    let event = match action {
        Action::ToggleCheckbox { control, checked } => {
            host.toggle(control, checked);
            return;
        }
        Action::TributeClick { control, event } => {
            host.model(|m| m.set_entity(control.number()));
            event
        }
        Action::Event(event) => event,
        Action::Ok { computers } => {
            for (player, c) in computers {
                if let Some(difficulty) = c.difficulty {
                    host.computer(player, c.engine, difficulty);
                }
            }
            DiplomacyEvent::Accept
        }
    };
    crate::menu::diplomacy::dispatch(host, event, world);
}

impl<T: Channel> DiplomacyHost for T {
    fn shift_down(&mut self) -> bool {
        self.shift()
    }
    fn close_screen(&mut self) {
        self.close()
    }
    fn player_count(&mut self, world: &ee_sim::World) -> u32 {
        game_view::player_count(world)
    }
    fn current_player(&mut self, world: &ee_sim::World) -> Option<PlayerId> {
        usize::try_from(game_view::current_player(world)).ok().and_then(PlayerId::from_index)
    }
    fn has_player(&mut self, world: &ee_sim::World) -> bool {
        game_view::has_player(world)
    }
    fn teams_locked(&mut self, world: &ee_sim::World) -> bool {
        game_view::teams_locked(world)
    }
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool {
        self.multiplayer(world)
    }
    fn is_server(&mut self, world: &ee_sim::World) -> bool {
        self.server(world)
    }

    fn event_control(&mut self) -> Option<Control> {
        self.model(|m| m.entity()).and_then(Control::in_rows)
    }
    fn hide(&mut self, control: Control) {
        self.model(|m| m.set_display_mode(control.number(), 0));
    }
    fn checked(&mut self, control: Control) -> bool {
        self.model(|m| m.checked(control.number())).unwrap_or_default()
    }
    fn set_checked(&mut self, control: Control, checked: bool) {
        self.toggle(control, checked);
    }
    fn set_toggle_event(&mut self, control: Control, event: DiplomacyEvent) {
        self.model(|m| {
            m.set_trigger(control.number(), Trigger::Checked, event);
            m.set_trigger(control.number(), Trigger::Unchecked, event);
        });
    }
    fn set_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        self.model(|m| m.set_trigger(control.number(), Trigger::ButtonUp, event));
    }
    fn set_right_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        self.model(|m| m.set_trigger(control.number(), Trigger::RightButtonUp, event));
    }
    fn player(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        let begun = crate::ui_host::sgvw::begin();
        // SAFETY: a player of the world (the fill found it)
        let r = crate::hud::hud_views::diplomacy_player(
            player,
            || crate::editor::es_direct::player_is_human(player, sim_world),
            sim_world,
        );
        if let Some(g) = begun {
            crate::ui_host::sgvw::record(g, &format!("DP {} {r:?}", player.raw()));
        }
        r
    }
    fn player_color(&mut self, player: PlayerId, world: &ee_sim::World) -> Option<[f32; 3]> {
        let c = world.player(player)?.objects.color;
        Some([c.red, c.green, c.blue])
    }
    fn player_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8> {
        game_view::player_name(&mut Ffi, player, world)
    }
    fn civilization_name(&mut self, player: PlayerId, world: &mut ee_sim::World) -> Vec<u8> {
        game_view::civilization_name(&mut Ffi, player, world)
    }
    fn set_label(&mut self, control: Control, text: &[u8]) {
        self.model(|m| m.set_label(control.number(), text));
    }
    fn label_number(&mut self, control: Control) -> i32 {
        self.model(|m| crate::campaign::atoi(&m.label(control.number()))).unwrap_or_default()
    }
    fn tribute(&mut self, control: Control) -> i32 {
        self.model(|m| m.tribute(control.number())).unwrap_or_default()
    }
    fn set_tribute(&mut self, control: Control, amount: i32) {
        self.model(|m| m.set_tribute(control.number(), amount));
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }

    fn pay_tribute(&mut self, to: PlayerId, amounts: [u32; 5]) {
        self.pay(to, amounts)
    }
    fn change_resource(&mut self, player: PlayerId, resource: crate::hud::resource::Resource, amount: u32, add: bool) {
        self.change(player, resource, amount, add)
    }
    fn send_stance(&mut self, player: PlayerId, hostile: bool) {
        self.stance(player, hostile)
    }
    fn send_custom_chat(&mut self, player: PlayerId, selected: bool) {
        self.chat(player, selected)
    }
    fn computer_ais(&mut self) -> Vec<crate::computer_menu::ComputerAi> {
        crate::computer_menu::ais()
    }
    fn difficulty_locked(&mut self, sim_world: &ee_sim::World) -> bool {
        crate::computer_menu::difficulty_locked(sim_world)
    }
}
