//! Commands and reads used by the HUD's unit icon bar.

use crate::hud::icon_bar::*;
use crate::hud::main_form::{EE_SCREENS_MF_SOUND_BUTTON1, EE_SCREENS_MF_SOUND_BUTTON2};
use crate::ui_host::game_cpp::Cpp;

/// Keep both click samples resident while the game form is open.
pub(crate) fn sounds(c: &mut impl Cpp, load: bool) {
    for id in [EE_SCREENS_MF_SOUND_BUTTON1, EE_SCREENS_MF_SOUND_BUTTON2] {
        let sound = c.sound_object(id as u32);
        if !sound.is_null() {
            if load {
                c.sound_load_media(sound);
            } else {
                c.sound_unload_media(sound);
            }
        }
    }
}

pub(crate) fn class(c: &mut impl Cpp, unit: IconUnit, world: &ee_sim::World) -> UnitClass {
    let handle = unit.0 as usize;
    UnitClass {
        transport: c.ib_class_transport(handle, world),
        air_base: c.ib_class_air_base(handle, world),
        paratrooper_bomber: c.ib_class_paratrooper_bomber(handle, world),
        family: c.ib_class_family(handle, world),
    }
}

pub(crate) fn no_goals(c: &mut impl Cpp, unit: IconUnit, world: &ee_sim::World) -> bool {
    let handle = unit.0 as usize;
    c.ib_goals_empty(handle, world) || c.ib_goal_front_none(handle, world)
}

pub(crate) fn play(c: &mut impl Cpp, sound: Sound) {
    c.mf_play_sound(match sound {
        Sound::Press => EE_SCREENS_MF_SOUND_BUTTON1,
        Sound::Collect => EE_SCREENS_MF_SOUND_BUTTON2,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn hud_plays_the_same_sounds_without_reading_control_slots() {
        let mut fake = Fake::default();
        for sound in [Sound::Press, Sound::Collect] {
            play(&mut fake, sound);
        }
        assert_eq!(fake.calls(), "mf_play_sound(519)\nmf_play_sound(520)");
    }

    #[test]
    fn no_goals_checks_the_front_of_a_nonempty_queue() {
        let mut fake = Fake::default();
        fake.answer("ib_goals_empty", &[0]).answer("ib_goal_front_none", &[1]);
        assert!(no_goals(&mut fake, IconUnit(5), &ee_sim::World::new()));
        assert_eq!(fake.calls(), "ib_goals_empty(5)\nib_goal_front_none(5)");
    }

    #[test]
    fn click_samples_follow_the_game_form_and_skip_missing_media() {
        let mut fake = Fake::default();
        fake.answer("sound_object", &[0, 7, 0, 7]);
        sounds(&mut fake, true);
        play(&mut fake, Sound::Collect);
        sounds(&mut fake, false);
        assert_eq!(fake.calls(), "sound_object(519)\nsound_object(520)\nsound_load_media(SoundObjectHandle(7))\nmf_play_sound(520)\nsound_object(519)\nsound_object(520)\nsound_unload_media(SoundObjectHandle(7))");
    }

    #[test]
    fn the_class_flags_and_family() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("ib_class_air_base", &[1]).answer("ib_class_family", &[3]);
        let r = class(&mut fake, IconUnit(5), sim_world);
        assert_eq!(r, UnitClass { transport: false, air_base: true, paratrooper_bomber: false, family: 3 });
    }

    #[test]
    fn no_goals_stops_at_an_empty_queue() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("ib_goals_empty", &[1]);
        assert!(no_goals(&mut fake, IconUnit(5), sim_world));
        assert_eq!(fake.calls(), "ib_goals_empty(5)");
    }
}
