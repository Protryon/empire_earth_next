//! The debug sound panel's host over the running game's calls.

use crate::iced_ui::{with_nav_model, ScreenId};
use crate::menu::debug_sound::{DebugSoundHost, Slider};
use crate::ui_host::{game_cpp::Cpp, sgvw};
use ee_sim::world::unit_class_fields::SoundObjectHandle;

pub(super) struct Host<C>(pub(super) C);

impl<C: Cpp> DebugSoundHost for Host<C> {
    fn selected_sound(&mut self, slider: Slider, sim_world: &mut ee_sim::World) -> Option<SoundObjectHandle> {
        let begun = sgvw::begin();
        let c = &mut self.0;
        let unit = c.first_selected_unit(sim_world);
        let selected = unit.is_some() && c.debug_sound_has_complex(unit, sim_world);
        let sound = selected.then(|| c.debug_sound_of(unit, slider, sim_world)).filter(|sound| !sound.is_null());
        if let Some(g) = begun {
            let answer = u32::from(selected) + u32::from(sound.is_some());
            sgvw::record(g, &format!("C debug_sound {slider:?} -> {answer}"));
        }
        sound
    }
    fn set_volume(&mut self, sound: SoundObjectHandle, volume: f32, _world: &mut ee_sim::World) {
        self.0.sound_set_volume(sound, volume);
    }
    fn show_value(&mut self, slider: Slider, value: i32) {
        with_nav_model(ScreenId::DebugSound, |m| m.sound_values.set(slider, value));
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
        assert_eq!(host.selected_sound(Slider::Death, world), None);
        assert_eq!(host.0.calls(), "first_selected_unit()");
        for slider in Slider::ALL {
            let mut host = Host(Fake::default());
            host.0
                .answer("first_selected_unit", &[1])
                .answer("debug_sound_has_complex", &[1])
                .answer("debug_sound_of", &[7]);
            let sound = host.selected_sound(slider, world).unwrap();
            assert_eq!(sound.raw(), 7);
            assert!(host.0.calls().ends_with(&format!(", {slider:?})")), "{}", host.0.calls());
            host.set_volume(sound, 0.5, world);
            assert!(host.0.calls().ends_with(&format!("sound_set_volume({sound:?}, 0.5)")), "{}", host.0.calls());
        }
        let mut host = Host(Fake::default());
        host.0.answer("first_selected_unit", &[1]).answer("debug_sound_has_complex", &[1]);
        assert_eq!(host.selected_sound(Slider::Creation, world), None);
    }
}
