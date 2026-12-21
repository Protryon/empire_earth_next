//! Diplomacy events use the active iced model and the current game view.

use crate::iced_ui::diplomacy::with_model;
use crate::menu::diplomacy::{DiplomacyHost, EeScreensDiplomacyPlayer};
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

    fn close_screen(&mut self, _world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32, sim_world: &mut ee_sim::World) -> u32 {
        use crate::menu::menus::{EE_SCREENS_OP_ENTITY_INDEX, EE_SCREENS_OP_SHOW};
        use crate::menu::settings_form::{
            EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_SET_CHECKBOX, EE_SCREENS_OP_TRIGGER_HERE,
        };
        match op {
            EE_SCREENS_OP_SET_CHECKBOX => set_checked(a, b != 0),
            EE_SCREENS_OP_CHECKBOX => return with_model(|m| m.checked(a)).unwrap_or_default() as u32,
            EE_SCREENS_OP_ENTITY_INDEX => return with_model(|m| m.entity()).unwrap_or_default(),
            EE_SCREENS_OP_SHOW => {
                with_model(|m| m.set_display_mode(a, b));
            }
            EE_SCREENS_OP_TRIGGER_HERE => {
                if let Some(trigger) = crate::iced_ui::nav::Trigger::of(b) {
                    with_model(|m| m.set_trigger(a, trigger, c));
                }
            }
            _ => return self.op(op, a, b, c, d, sim_world),
        }
        0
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
    fn player_color(&mut self, index: u32, sim_world: &ee_sim::World) -> Option<[f32; 3]> {
        let player = sim_world.player(ee_sim::ids::PlayerId::new(u8::try_from(index).ok()?)?)?;
        let c = player.objects.mColor;
        Some([c.red, c.green, c.blue])
    }
    fn text(&mut self, which: u32, arg: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(which, arg, sim_world)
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
        crate::hud::hud_sends::send(&crate::hud::hud_sends::tribute(to, &amounts));
    }
    fn computer_ais(&mut self) -> Vec<crate::computer_menu::ComputerAi> {
        crate::computer_menu::ais()
    }
    fn difficulty_locked(&mut self, sim_world: &ee_sim::World) -> bool {
        crate::computer_menu::difficulty_locked(sim_world)
    }
}
