//! Game-owned player alerts, media, messages and shared bonuses.

use ee_sim::units::player_events::AlertSound;
use ee_sim::world::outputs::AlertChannel;
use std::collections::BTreeMap;
use std::sync::Mutex;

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

    fn play_if_idle(
        &mut self,
        sound: AlertSound,
        playing: impl FnOnce(usize) -> bool,
        play: impl FnOnce(usize) -> usize,
        retain: impl FnOnce(usize),
        mut release: impl FnMut(usize),
    ) {
        if self.current != 0 && playing(self.current) {
            return;
        }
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

/// Each session owns its players' samples and retained playback nodes.
/// A vacant entry means playback is using the samples outside the lock.
#[derive(Default)]
pub(crate) struct AlertChannels(Mutex<BTreeMap<AlertChannel, Option<AlertSounds>>>);

impl AlertChannels {
    fn open(&self, channel: AlertChannel, sounds: AlertSounds) {
        let previous = self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(channel, Some(sounds));
        assert!(previous.is_none(), "duplicate alert channel");
    }

    fn close(&self, channel: AlertChannel) -> Option<AlertSounds> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&channel).flatten()
    }

    /// A close during audio I/O leaves this operation responsible for unloading.
    fn play(&self, channel: AlertChannel, play: impl FnOnce(&mut AlertSounds)) -> Option<AlertSounds> {
        let mut sounds = self.0.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&channel)?.take()?;
        play(&mut sounds);
        let mut channels = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = channels.get_mut(&channel) {
            *slot = Some(sounds);
            None
        } else {
            Some(sounds)
        }
    }
}

// the tests' stand-ins of the calls world.rs makes
#[cfg(test)]
pub fn share_bonus(_: &dyn ee_sim::world::game_hooks::GameWorld, _: bool) {}

#[cfg(not(test))]
mod game {
    use super::{AlertChannels, AlertSounds};
    use crate::gamecpp::P;
    use ee_audio::sound::managerobj::{ee_sound_manager_node_is_playing, ee_sound_manager_play_node};
    use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};
    use ee_sim::world::outputs::PlayerAlert;

    fn sound_manager() -> usize {
        crate::gamecpp::globals::get!(gSoundManager) as usize
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        crate::preload_media::sound_sample_id(sound)
    }

    impl AlertChannels {
        pub(crate) fn deliver(&self, alert: PlayerAlert) {
            let retired = match alert {
                PlayerAlert::Open(channel) => {
                    let sounds = AlertSounds::load(crate::preload_media::sound_get, |sound| {
                        crate::preload_media::sound_load_media(sound);
                    });
                    self.open(channel, sounds);
                    None
                }
                PlayerAlert::Close(channel) => self.close(channel),
                PlayerAlert::PlayIfIdle { channel, sound } => self.play(channel, |sounds| {
                    sounds.play_if_idle(
                        sound,
                        |node| ee_sound_manager_node_is_playing(sound_manager(), node),
                        |sample| ee_sound_manager_play_node(sound_manager(), sample_id(sample), 1., 0., 1., false),
                        ee_sound_node_reference,
                        ee_sound_node_dereference,
                    );
                }),
                PlayerAlert::Tile { x, y, show } => {
                    let terrain = crate::gamecpp::rast::terrain_of_mut(crate::gamecpp::map::world_map());
                    if show {
                        terrain.reference_tile(x as _, y as _);
                    } else {
                        terrain.dereference_tile(x as _, y as _);
                    }
                    None
                }
                PlayerAlert::Ping { x, y } => {
                    crate::rts::minimap::with_map_mut(|map, _| {
                        map.mU1216C.x = x as f32;
                        map.mU1216C.y = y as f32;
                        map.mB12185 = true;
                    });
                    None
                }
                PlayerAlert::StopPing => {
                    crate::rts::minimap::with_map_mut(|map, _| map.mB12185 = false);
                    None
                }
                PlayerAlert::Text(id) => {
                    if id != -1 {
                        let text = crate::screens::hud_direct::resource_string(i64::from(id)).unwrap_or(b"");
                        crate::gamecpp::wstr::add_chat_text(text);
                    }
                    None
                }
            };
            if let Some(mut sounds) = retired {
                sounds.shutdown(
                    |sample| {
                        crate::preload_media::sound_unload_media(sample);
                    },
                    ee_sound_node_dereference,
                );
            }
        }
    }
}

/// Apply or remove shared bonuses in roster order.
#[cfg(not(test))]
pub fn share_bonus(owner: &dyn ee_sim::world::game_hooks::GameWorld, remove: bool) {
    ee_sim::units::player_units::share_bonus(owner, remove);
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
    fn playback_is_scoped_to_a_session_and_close_can_reenter() {
        use ee_sim::world::outputs::{Output, PlayerAlert};
        let mut world = ee_sim::World::new();
        let _list = ee_sim::units::player_events::EeUnitsPlayerEventList::new(&mut world);
        let Output::PlayerAlert(PlayerAlert::Open(id)) = world.take_outputs().unwrap().pop().unwrap() else {
            panic!("expected a channel");
        };
        let a = AlertChannels::default();
        let b = AlertChannels::default();
        a.open(id, AlertSounds { current: 7, ..Default::default() });
        b.open(id, AlertSounds { current: 8, ..Default::default() });
        let retired = a
            .play(id, |sounds| {
                assert_eq!(sounds.current, 7);
                assert!(a.close(id).is_none());
                sounds.current = 9;
            })
            .unwrap();
        assert_eq!(retired.current, 9);
        assert!(a.close(id).is_none());
        assert_eq!(b.close(id).unwrap().current, 8);
    }

    #[test]
    fn play_replaces_the_current_reference_then_shutdown_releases_it_once() {
        let log = RefCell::new(Vec::new());
        let mut alerts = AlertSounds { samples: [5, 0, 0, 0, 0], current: 7 };
        let release = |id| log.borrow_mut().push(("release", id));
        let retain = |id| log.borrow_mut().push(("retain", id));
        alerts.play_if_idle(AlertSound::UnderAttack, |node| node == 7, |_| panic!("still playing"), retain, release);
        alerts.play_if_idle(AlertSound::Garrison, |_| false, |_| panic!("no sample"), retain, release);
        assert_eq!(alerts.current, 7);
        alerts.play_if_idle(
            AlertSound::UnderAttack,
            |_| false,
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
