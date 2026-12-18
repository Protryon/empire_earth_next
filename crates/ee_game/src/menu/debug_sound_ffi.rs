//! The selected unit's debug sound panel.
use crate::iced_ui::{debug_sound::Message, with_nav_model, FORM_DEBUG_SOUND};
use crate::menu::debug_sound::{self, DebugSoundHost, Slider};
use crate::ui_host::{
    game_cpp::{Cpp, Ffi},
    sgvw,
};

pub(crate) fn run(message: Message, sim_world: &mut ee_sim::World) {
    let Some(command) = message.command() else { return };
    debug_sound::execute(&mut Host(Ffi), command, sim_world);
}

pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    debug_sound::dispatch(&mut Host(Ffi), event, None, sim_world)
}

struct Host<C>(C);

impl<C: Cpp> DebugSoundHost for Host<C> {
    fn select_sound(&mut self, slider: Slider, sim_world: &mut ee_sim::World) -> bool {
        let begun = sgvw::begin();
        let c = &mut self.0;
        c.sc_dsu_unit_clear();
        c.sc_dsu_clear();
        let selected = c.sc_dsu_first_selected(sim_world) && c.sc_dsu_has_complex(sim_world);
        let found = selected && {
            match slider {
                Slider::AcknowledgeOne => c.sc_dsu_sound1(sim_world),
                Slider::AcknowledgeTwo => c.sc_dsu_sound2(sim_world),
                Slider::Creation => c.sc_dsu_sound3(sim_world),
                Slider::Death => c.sc_dsu_sound4(sim_world),
                Slider::SelectionOne => c.sc_dsu_sound5(sim_world),
                Slider::SelectionTwo => c.sc_dsu_sound6(sim_world),
                Slider::FirstModelStart => c.sc_dsu_sound7(sim_world),
                Slider::SecondModelStart => c.sc_dsu_sound8(sim_world),
                Slider::FirstModelEnd => c.sc_dsu_sound9(sim_world),
                Slider::SecondModelEnd => c.sc_dsu_sound10(sim_world),
            }
            c.sc_dsu_has_sound()
        };
        if let Some(g) = begun {
            // Preserve the historical world-read trace for debug sound lookup (0x2ba).
            let kind = slider as u32 + 1;
            let answer = u32::from(selected) + u32::from(found);
            sgvw::record(g, &format!("C 698 {kind} 0 0 0 -> {answer}"));
        }
        found
    }
    fn set_volume(&mut self, volume: f32, _world: &mut ee_sim::World) {
        self.0.sc_dsu_volume(volume);
    }
    fn show_value(&mut self, slider: Slider, value: i32) {
        with_nav_model(FORM_DEBUG_SOUND, |m| m.sound_values.set(slider, value));
    }
    fn close(&mut self, world: &mut ee_sim::World) {
        crate::iced_ui::close_top(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;
    #[test]
    fn debug_sound_selects_each_sound_of_the_first_unit() {
        let world = &mut ee_sim::World::new();
        let mut host = Host(Fake::default());
        assert!(!host.select_sound(Slider::Death, world));
        assert_eq!(host.0.calls(), "sc_dsu_unit_clear()\nsc_dsu_clear()\nsc_dsu_first_selected()");
        for (slot, slider) in Slider::ALL.into_iter().enumerate() {
            let mut host = Host(Fake::default());
            host.0
                .answer("sc_dsu_first_selected", &[1])
                .answer("sc_dsu_has_complex", &[1])
                .answer("sc_dsu_has_sound", &[1]);
            assert!(host.select_sound(slider, world));
            assert!(host.0.calls().ends_with(&format!("sc_dsu_sound{}()\nsc_dsu_has_sound()", slot + 1)));
        }
        let mut host = Host(Fake::default());
        host.0.answer("sc_dsu_first_selected", &[1]).answer("sc_dsu_has_complex", &[1]);
        assert!(!host.select_sound(Slider::Creation, world));
    }
}
