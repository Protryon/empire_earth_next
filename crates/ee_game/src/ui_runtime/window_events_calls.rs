//! The live host of the window events (`window_events.rs`) over the one-statement shims.

use core::sync::atomic::Ordering;

use crate::ui_host::game_cpp::Cpp;
use crate::ui_runtime::ui_objects::{self, UiSignal};
use crate::ui_runtime::window_events::WindowHost;

pub(crate) struct Host<'a, C: Cpp + ?Sized> {
    pub c: &'a mut C,
    pub owner: &'a crate::sim_world::WorldCell,
}

impl<C: Cpp + ?Sized> WindowHost for Host<'_, C> {
    fn lobby_shown(&mut self) -> bool {
        self.c.lobby_shown()
    }
    fn lobby_open(&mut self) -> bool {
        self.c.ui_lobby_open()
    }
    fn shut_lobby_down(&mut self) {
        self.c.ui_lobby_shutdown();
    }

    fn has_interface(&mut self) -> bool {
        ui_objects::ui().is_some()
    }
    fn quitting(&mut self) -> bool {
        ui_objects::ui().is_some_and(|ui| ui.is_quitting.load(Ordering::Acquire))
    }
    fn post_quit(&mut self) {
        UiSignal::Quit.post();
    }
    fn others_play(&mut self) -> bool {
        crate::gamecpp::utilities::in_network_game() || crate::iced_ui::in_lobby_game()
    }
    fn post_goodbye(&mut self) {
        UiSignal::QuitAfterGoodbye.post();
    }

    fn has_conductor(&mut self) -> bool {
        self.c.gv_has_conductor()
    }
    fn music_volume(&mut self) -> f32 {
        if self.c.gv_has_conductor() {
            self.c.conductor_volume()
        } else {
            0.0
        }
    }
    fn set_music_volume(&mut self, volume: f32) {
        self.c.ui_set_music_volume(volume);
    }
    fn has_sound(&mut self) -> bool {
        self.c.sound_manager().is_some()
    }
    fn master_volume(&mut self) -> f32 {
        if self.c.sound_manager().is_some() {
            self.c.master_volume()
        } else {
            0.0
        }
    }
    fn set_master_volume(&mut self, volume: f32) {
        self.c.ui_set_master_volume(volume);
    }
    fn set_muted(&mut self, muted: bool) {
        self.c.ui_mute(muted);
    }
    fn mutes_in_background(&mut self) -> bool {
        self.c.ui_mute_in_background()
    }

    fn has_keyboard(&mut self) -> bool {
        self.c.ui_has_keyboard()
    }
    fn resume_keyboard(&mut self) {
        self.c.keyboard_resume();
    }
    fn suspend_keyboard(&mut self) {
        self.c.keyboard_suspend();
    }
    fn has_mouse(&mut self) -> bool {
        self.c.ui_has_mouse()
    }
    fn resume_mouse(&mut self) {
        self.c.mouse_resume();
    }
    fn suspend_mouse(&mut self) {
        self.c.mouse_suspend();
    }

    fn has_window(&mut self) -> bool {
        self.c.ui_has_window(self.owner)
    }
    fn has_window_and_mouse(&mut self) -> bool {
        self.c.ui_has_window_and_mouse(self.owner)
    }
    fn place_mouse(&mut self, at: [i32; 2]) -> bool {
        self.c.ui_place_mouse(at[0], at[1], self.owner)
    }
    fn center_mouse(&mut self) {
        self.c.ui_center_mouse(self.owner);
    }
    fn full_screen(&mut self) -> bool {
        self.c.ui_full_screen()
    }
    fn minimize(&mut self) {
        self.c.ui_minimize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn the_volumes_need_their_managers() {
        let mut fake = Fake::default();
        let mut h = Host { c: &mut fake, owner: crate::sim_world::cell() };
        assert_eq!((h.music_volume(), h.master_volume()), (0.0, 0.0));
        assert!(!h.has_conductor() && !h.has_sound());
        assert_eq!(fake.calls(), "gv_has_conductor()\nsound_manager()\ngv_has_conductor()\nsound_manager()");
        let mut fake = Fake::default();
        fake.answer("gv_has_conductor", &[1, 1]).answer("conductor_volume", &[1]);
        fake.answer("sound_manager", &[3, 3]).answer("master_volume", &[1]);
        let mut h = Host { c: &mut fake, owner: crate::sim_world::cell() };
        assert_eq!((h.music_volume(), h.master_volume()), (1.0, 1.0));
        assert!(h.has_conductor() && h.has_sound());
        assert_eq!(
            fake.calls(),
            "gv_has_conductor()\nconductor_volume()\nsound_manager()\nmaster_volume()\ngv_has_conductor()\nsound_manager()"
        );
    }

    #[test]
    fn the_window_and_the_devices() {
        let mut fake = Fake::default();
        fake.answer("ui_has_window", &[1]);
        let mut h = Host { c: &mut fake, owner: crate::sim_world::cell() };
        assert!(h.has_window() && !h.has_window_and_mouse() && !h.has_keyboard() && !h.has_mouse());
        h.set_master_volume(0.5);
        h.set_music_volume(0.25);
        h.set_muted(true);
        h.resume_keyboard();
        h.suspend_keyboard();
        h.resume_mouse();
        h.suspend_mouse();
        assert_eq!(
            fake.calls(),
            "ui_has_window()\nui_has_window_and_mouse()\nui_has_keyboard()\nui_has_mouse()\n\
             ui_set_master_volume(0.5)\nui_set_music_volume(0.25)\nui_mute(true)\n\
             keyboard_resume()\nkeyboard_suspend()\nmouse_resume()\nmouse_suspend()"
        );
    }
}
