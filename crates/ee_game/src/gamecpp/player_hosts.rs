//! Game-owned player alerts, media, messages and shared bonuses.

use ee_sim::units::player_events::AlertSound;
use ee_sim::world::outputs::AlertChannel;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// WorldCell publishes queued alerts before the next event resolves its viewer.
pub(crate) fn deliver_events(
    owner: &crate::sim_world::WorldCell,
    mut batch: ee_sim::units::player_events::EventBatch,
    sim_world: &mut ee_sim::World,
) {
    while let Some(boundary) = {
        let world = &mut *sim_world;
        batch.advance(world)
    } {
        boundary.deliver(owner, sim_world);
    }
}

use ee_audio::sound::managerobj::Node;
use ee_sim::world::unit_class_fields::SoundObjectHandle;

/// A player's five alerts and the one node retained for playback checks.
#[derive(Debug, Default)]
struct AlertSounds {
    samples: [SoundObjectHandle; 5],
    current: Option<Node>,
}

impl AlertSounds {
    fn load(mut get: impl FnMut(u32) -> SoundObjectHandle, mut load: impl FnMut(SoundObjectHandle)) -> Self {
        // Attack, garrison, flare and the two unused slots.
        let samples = [397, 134, 8, 0x7d0, 0x7d0].map(|index| {
            let sample = get(index);
            if !sample.is_null() {
                load(sample);
            }
            sample
        });
        Self { samples, current: None }
    }

    fn play_if_idle(
        &mut self,
        sound: AlertSound,
        playing: impl FnOnce(Node) -> bool,
        play: impl FnOnce(SoundObjectHandle) -> Option<Node>,
        retain: impl FnOnce(Node),
        mut release: impl FnMut(Node),
    ) {
        if self.current.is_some_and(playing) {
            return;
        }
        let sample = self.samples[match sound {
            AlertSound::UnderAttack => 0,
            AlertSound::Garrison => 1,
            AlertSound::Flare => 2,
        }];
        if sample.is_null() {
            return;
        }
        // Play returns a referenced node. Replace the previous node before
        // taking the list's reference and releasing the playback reference.
        let node = play(sample);
        if let Some(previous) = std::mem::replace(&mut self.current, node) {
            release(previous);
        }
        if let Some(node) = node {
            retain(node);
            release(node);
        }
    }

    fn shutdown(&mut self, mut unload: impl FnMut(SoundObjectHandle), release: impl FnOnce(Node)) {
        for sample in std::mem::take(&mut self.samples) {
            if !sample.is_null() {
                unload(sample);
            }
        }
        if let Some(node) = self.current.take() {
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

#[cfg(not(test))]
mod game {
    use super::{AlertChannels, AlertSounds};
    use ee_audio::sound::managerobj::{Node, SampleId, SoundManagerId};
    use ee_sim::app::minimap::Change;
    use ee_sim::world::outputs::PlayerAlert;
    use ee_sim::world::unit_class_fields::SoundObjectHandle;

    fn sound_manager() -> Option<SoundManagerId> {
        ee_audio::sound::managerobj::current()
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    fn sample_id(sound: SoundObjectHandle) -> Option<SampleId> {
        crate::preload_media::sound_sample_id(sound)
    }

    impl AlertChannels {
        pub(crate) fn deliver(&self, alert: PlayerAlert, minimap: &mut ee_sim::app::minimap::Changes) {
            let retired = match alert {
                PlayerAlert::Open(channel) => {
                    let sounds = AlertSounds::load(crate::preload_media::sound_get, |sound| {
                        let _ = crate::preload_media::sound_load_media(sound);
                    });
                    self.open(channel, sounds);
                    None
                }
                PlayerAlert::Close(channel) => self.close(channel),
                PlayerAlert::PlayIfIdle { channel, sound } => self.play(channel, |sounds| {
                    sounds.play_if_idle(
                        sound,
                        |node| sound_manager().and_then(|m| m.node_is_playing(node)).unwrap_or(false),
                        |sample| {
                            sound_manager()
                                .zip(sample_id(sample))
                                .and_then(|(m, id)| m.play_node(id, 1., 0., 1., false))
                        },
                        Node::reference,
                        Node::dereference,
                    );
                }),
                PlayerAlert::Ping { x, y } => {
                    minimap.push(Change::Flare(Some([x as f32, y as f32])));
                    None
                }
                PlayerAlert::StopPing => {
                    minimap.push(Change::Flare(None));
                    None
                }
                PlayerAlert::Text(id) => {
                    if id != -1 {
                        let text = crate::hud::hud_direct::resource_string(i64::from(id)).unwrap_or(b"");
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
                    Node::dereference,
                );
            }
        }
    }
}

#[cfg(test)]
mod alert_tests {
    use super::*;
    use std::cell::RefCell;

    fn node(number: usize) -> Option<Node> {
        std::num::NonZeroUsize::new(number).map(Node::new)
    }

    #[test]
    fn load_and_shutdown_preserve_slot_order_and_skip_missing_alerts() {
        let mut loaded = Vec::new();
        let mut alerts = AlertSounds::load(
            |id| SoundObjectHandle::from_raw(if id == 8 { 0 } else { id as usize }),
            |sound| loaded.push(sound),
        );
        assert_eq!(loaded, [397, 134, 0x7d0, 0x7d0].map(SoundObjectHandle::from_raw));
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
        a.open(id, AlertSounds { current: node(7), ..Default::default() });
        b.open(id, AlertSounds { current: node(8), ..Default::default() });
        let retired = a
            .play(id, |sounds| {
                assert_eq!(sounds.current, node(7));
                assert!(a.close(id).is_none());
                sounds.current = node(9);
            })
            .unwrap();
        assert_eq!(retired.current, node(9));
        assert!(a.close(id).is_none());
        assert_eq!(b.close(id).unwrap().current, node(8));
    }

    #[test]
    fn play_replaces_the_current_reference_then_shutdown_releases_it_once() {
        let log = RefCell::new(Vec::new());
        let mut alerts = AlertSounds { samples: [5, 0, 0, 0, 0].map(SoundObjectHandle::from_raw), current: node(7) };
        let release = |id: Node| log.borrow_mut().push(("release", id.number().get()));
        let retain = |id: Node| log.borrow_mut().push(("retain", id.number().get()));
        alerts.play_if_idle(
            AlertSound::UnderAttack,
            |playing| Some(playing) == node(7),
            |_| panic!("still playing"),
            retain,
            release,
        );
        alerts.play_if_idle(AlertSound::Garrison, |_| false, |_| panic!("no sample"), retain, release);
        assert_eq!(alerts.current, node(7));
        alerts.play_if_idle(
            AlertSound::UnderAttack,
            |_| false,
            |id| {
                log.borrow_mut().push(("play", id.raw()));
                node(9)
            },
            retain,
            release,
        );
        assert_eq!(alerts.current, node(9));
        alerts.shutdown(|id| log.borrow_mut().push(("unload", id.raw())), release);
        alerts.shutdown(|_| panic!("already unloaded"), release);
        assert_eq!(
            log.into_inner(),
            [("play", 5), ("release", 7), ("retain", 9), ("release", 9), ("unload", 5), ("release", 9)]
        );
    }
}
