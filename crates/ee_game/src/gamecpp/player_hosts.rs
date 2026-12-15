//! Game-owned player alerts, media, messages and shared bonuses.

use ee_sim::units::player_events::AlertSound;

/// A player's five alerts and the one node retained for playback checks.
#[derive(Debug, Default)]
struct AlertSounds {
    samples: [usize; 5],
    current: usize,
}

impl AlertSounds {
    fn load(mut get: impl FnMut(u32) -> usize, mut load: impl FnMut(usize)) -> Self {
        // Attack, garrison, flare and the two unused slots.
        let samples = [397, 134, 8, 0x7d0, 0x7d0].map(|index| {
            let sample = get(index);
            if sample != 0 {
                load(sample);
            }
            sample
        });
        Self { samples, current: 0 }
    }

    fn play(
        &mut self,
        sound: AlertSound,
        play: impl FnOnce(usize) -> usize,
        retain: impl FnOnce(usize),
        mut release: impl FnMut(usize),
    ) {
        let sample = self.samples[match sound {
            AlertSound::UnderAttack => 0,
            AlertSound::Garrison => 1,
            AlertSound::Flare => 2,
        }];
        if sample == 0 {
            return;
        }
        // Play returns a referenced node. Replace the previous node before
        // taking the list's reference and releasing the playback reference.
        let node = play(sample);
        if self.current != 0 {
            release(self.current);
        }
        self.current = node;
        if node != 0 {
            retain(node);
            release(node);
        }
    }

    fn shutdown(&mut self, mut unload: impl FnMut(usize), release: impl FnOnce(usize)) {
        for sample in std::mem::take(&mut self.samples) {
            if sample != 0 {
                unload(sample);
            }
        }
        let node = std::mem::take(&mut self.current);
        if node != 0 {
            release(node);
        }
    }
}

#[cfg(not(test))]
pub use game::*;
#[cfg(not(test))]
pub use hosts::*;

// the tests' stand-ins of the calls world.rs makes
#[cfg(test)]
pub fn share_bonus(_: bool) {}
#[cfg(test)]
pub fn player_update(_: crate::gamecpp::P, _: ee_sim::units::player_tick::PlayerTick) {}

#[cfg(not(test))]
mod game {
    use super::AlertSound;
    use crate::gamecpp::P;
    use ee_audio::sound::managerobj::{ee_sound_manager_node_is_playing, ee_sound_manager_play_node};
    use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};
    use ee_sim::units::player_events::PlayerAlerts;

    #[derive(Debug)]
    pub struct Alerts(super::AlertSounds);
    impl Alerts {
        pub fn load() -> Self {
            Self(super::AlertSounds::load(crate::preload_media::sound_get, |sound| {
                crate::preload_media::sound_load_media(sound);
            }))
        }
    }
    pub(super) fn sound_manager() -> usize {
        crate::gamecpp::globals::get!(gSoundManager) as usize
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    pub(super) fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        crate::preload_media::sound_sample_id(sound)
    }

    impl PlayerAlerts for Alerts {
        fn tile(&mut self, x: i32, y: i32, on: bool) {
            let terrain = crate::gamecpp::rast::terrain_of_mut(crate::gamecpp::map::world_map());
            if on {
                terrain.reference_tile(x as _, y as _);
            } else {
                terrain.dereference_tile(x as _, y as _);
            }
        }
        fn playing(&self) -> bool {
            let current = self.0.current;
            current != 0 && ee_sound_manager_node_is_playing(sound_manager(), current)
        }
        fn play(&mut self, sound: AlertSound) {
            self.0.play(
                sound,
                |sample| ee_sound_manager_play_node(sound_manager(), sample_id(sample), 1., 0., 1., false),
                ee_sound_node_reference,
                ee_sound_node_dereference,
            );
        }
        fn ping(&mut self, x: i32, y: i32) {
            crate::rts::minimap::with_map_mut(|map| {
                map.mU1216C.x = x as f32;
                map.mU1216C.y = y as f32;
                map.mB12185 = true;
            });
        }
        fn stop_ping(&mut self) {
            crate::rts::minimap::with_map_mut(|map| map.mB12185 = false);
        }
        fn text(&mut self, id: i32) {
            if id != -1 {
                let text = crate::screens::hud_direct::resource_string(i64::from(id)).unwrap_or(b"");
                crate::gamecpp::wstr::add_chat_text(text);
            }
        }
        fn shutdown(&mut self) {
            self.0.shutdown(
                |sample| {
                    crate::preload_media::sound_unload_media(sample);
                },
                ee_sound_node_dereference,
            );
        }
    }
}

/// Player services including messages, civilization files, and share bonuses.
#[cfg(not(test))]
pub(crate) mod hosts {
    use crate::gamecpp::{records, P};
    use ee_sim::units::player::{PlayState, PlayerServices};
    /// `kSoundSlavery`.
    const SOUND_SLAVERY: u32 = 1058;

    // ---- the tick

    /// `EEPlayer::UpdatePlayer` (the physics tick's; `game_time` the physics' game time): the PLST capture (TEST
    /// ONLY), then the Rust body (ee_units player_tick.rs).
    pub fn player_update(p: P, tick: ee_sim::units::player_tick::PlayerTick) {
        ee_sim::app::player_capture::capture_player_state(p as u64, tick.game_time);
        ee_sim::units::player_tick::ee_units_player_update(p as u64, tick);
    }

    // ---- the share bonus

    /// EEWorld::ApplyShareBonus (`remove` false) and RemoveShareBonus over every player's records (ee_units
    /// player_units.rs; was EEPlayer.cpp's EEPlayerShareBonus).
    pub fn share_bonus(remove: bool) {
        ee_sim::units::player_units::share_bonus(remove);
    }

    pub struct Services;
    impl PlayerServices for Services {
        fn play_state(&self) -> PlayState {
            let w = records::g_fields();
            PlayState {
                loading: w.mLoadingSavedGame,
                game_screen: w.mGameScreenActive,
                clearing: w.mClearing,
                shutdown: ee_base::util::system::ee_util_shutdown_in_progress(),
                interface: crate::gamecpp::globals::get!(gUserInterface) as usize != 0,
            }
        }
        fn refresh_group(&self) {
            crate::screens::ui_objects::UiSignal::RefreshGroup.post();
        }
        fn play_slavery_sound(&self) {
            let sound = crate::preload_media::sound_get(SOUND_SLAVERY);
            ee_audio::sound::managerobj::ee_sound_manager_play(
                super::game::sound_manager(),
                super::game::sample_id(sound),
                1.0,
                0.0,
                1.0,
                false,
            );
        }
        fn redraw_minimap(&self) {
            if crate::rts::minimap::installed() {
                crate::gamecpp::minimap::ee_gamecpp_minimap_redraw();
            }
        }
        fn variant_factor(&self, unit_type: i64) -> f32 {
            crate::gamecpp::app_direct::variant_factor(unit_type)
        }
    }
}

#[cfg(test)]
mod alert_tests {
    use super::*;
    use std::cell::RefCell;
    #[test]
    fn load_and_shutdown_preserve_slot_order_and_skip_missing_alerts() {
        let mut loaded = Vec::new();
        let mut alerts = AlertSounds::load(|id| if id == 8 { 0 } else { id as usize }, |sound| loaded.push(sound));
        assert_eq!(loaded, [397, 134, 0x7d0, 0x7d0]);
        let mut unloaded = Vec::new();
        alerts.shutdown(|sound| unloaded.push(sound), |_| panic!("no current alert"));
        assert_eq!(loaded, unloaded);
    }
    #[test]
    fn play_replaces_the_current_reference_then_shutdown_releases_it_once() {
        let log = RefCell::new(Vec::new());
        let mut alerts = AlertSounds { samples: [5, 0, 0, 0, 0], current: 7 };
        let release = |id| log.borrow_mut().push(("release", id));
        let retain = |id| log.borrow_mut().push(("retain", id));
        alerts.play(AlertSound::Garrison, |_| panic!("no sample"), retain, release);
        assert_eq!(alerts.current, 7);
        alerts.play(
            AlertSound::UnderAttack,
            |id| {
                log.borrow_mut().push(("play", id));
                9
            },
            retain,
            release,
        );
        assert_eq!(alerts.current, 9);
        alerts.shutdown(|id| log.borrow_mut().push(("unload", id)), release);
        alerts.shutdown(|_| panic!("already unloaded"), release);
        assert_eq!(
            log.into_inner(),
            [("play", 5), ("release", 7), ("retain", 9), ("release", 9), ("unload", 5), ("release", 9)]
        );
    }
}
