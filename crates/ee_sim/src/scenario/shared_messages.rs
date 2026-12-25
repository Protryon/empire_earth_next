//! Multiplayer dialogue uses the scenario clock. All machines keep the same queue, including the line currently
//! playing. A local screen can hide a line early, but only a tick or a cinematic transition can remove it.
//! A voice may be absent on any machine, so its length comes from the host before the first tick.

use std::collections::BTreeMap;

use super::elements::EESMDialogMessage;
use super::lists::ScenarioElementKind;
use super::store::{ScenarioManager, ScenarioStore};
use crate::ids::{PlayerId, ScenarioManagerId};
use crate::units::save_prim::SaveIo;
use crate::world::World;

/// The original manager stream already saves the text, speaker and sound of every queued line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared {
    pub(super) recipients: u32,
    pub(super) length_ms: u32,
}

impl Shared {
    fn of(message: &EESMDialogMessage) -> Self {
        // A queue from before 0.304 has neither an audience nor a measured length.
        message.shared.unwrap_or(Self { recipients: u32::MAX, length_ms: message.fields.duration })
    }
}

pub(super) fn recipients(players: &[PlayerId]) -> u32 {
    const { assert!(PlayerId::MAX_SLOTS <= u32::BITS as usize) };
    players.iter().fold(0, |all, player| all | (1 << player.raw()))
}

/// The effect number identifies a voice independently of the local audio files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub effect: u32,
    pub ms: u32,
}

impl Voice {
    const BYTES: usize = 8;
    /// The same 512-byte message budget as a mod command, with nine header
    /// bytes. The server discards inputs that cannot fit in a tick.
    pub const PER_ORDER: usize = ee_data::mod_commands::LONGEST_PAYLOAD / Self::BYTES;

    pub fn read_all(bytes: &[u8]) -> Option<Vec<Self>> {
        let (voices, tail) = bytes.as_chunks::<{ Self::BYTES }>();
        if voices.is_empty() || voices.len() > Self::PER_ORDER || !tail.is_empty() {
            return None;
        }
        let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
        Some(voices.iter().map(|b| Self { effect: word(&b[..4]), ms: word(&b[4..]) }).collect())
    }

    pub fn write_all(voices: &[Self]) -> Vec<u8> {
        voices.iter().flat_map(|v| [v.effect, v.ms]).flat_map(u32::to_le_bytes).collect()
    }
}

/// The pause the screen adds to a spoken line before counting down the duration written in the scenario.
const AFTER_VOICE_MS: u32 = 300;

pub(super) fn length(voices: &BTreeMap<u32, u32>, effect: u32, duration_ms: u32) -> u32 {
    match voices.get(&effect) {
        Some(voice) => voice.saturating_add(AFTER_VOICE_MS).saturating_add(duration_ms),
        None => duration_ms,
    }
}

/// Cinematics can pass over earlier lines in the queue. The selected index is stable until this line ends.
/// A wide clock also makes progress for a very long duration at a small tick interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub(super) index: usize,
    left_ms: f64,
}

impl ScenarioManager {
    pub(super) fn start_message(&mut self, index: usize) {
        // After a load the new screen needs its own receipt. Keep the running clock.
        self.fields.playing.get_or_insert_with(|| Playing {
            index,
            left_ms: Shared::of(&self.messages.items[index]).length_ms.into(),
        });
    }

    pub(super) fn end_message(&mut self) {
        if let Some(playing) = self.fields.playing.take() {
            self.messages.erase(playing.index);
        }
        self.fields.showing_dialog = None;
    }

    /// Returns true when the local display should retire the previous line.
    pub(super) fn pass_message(&mut self, ms: f32) -> bool {
        let Some(playing) = &mut self.fields.playing else { return false };
        playing.left_ms -= f64::from(ms);
        if playing.left_ms > 0. {
            return false;
        }
        self.end_message();
        true
    }
}

impl ScenarioStore {
    pub fn shares_messages(&self) -> bool {
        self.shared_manager.is_some()
    }

    pub fn stage_messages(&mut self, saved: SavedMessages) {
        self.saved_messages = saved;
    }

    /// The world and scenario chunks may arrive in either order. Check their
    /// counts together before replacing a running game or publishing a roster.
    pub fn install_staged_messages(&mut self, manager: Option<ScenarioManagerId>) -> Result<(), &'static str> {
        let Some(queue) = self.saved_messages.0.take() else { return Ok(()) };
        self.attach_messages(manager.ok_or("missing shared message manager")?, queue, false)
    }

    pub(super) fn shows(&self, message: &EESMDialogMessage, player: Option<PlayerId>) -> bool {
        !self.shares_messages() || player.is_some_and(|id| Shared::of(message).recipients & (1 << id.raw()) != 0)
    }

    /// A standalone checkpoint already has the receipt in its round header.
    /// A new game screen must post its own copy of a saved line.
    pub(crate) fn restore_messages(
        &mut self,
        manager: ScenarioManagerId,
        saved: SavedMessages,
        checkpoint: bool,
    ) -> Result<(), &'static str> {
        let Some(queue) = saved.0 else { return Ok(()) };
        self.attach_messages(manager, queue, checkpoint)?;
        self.shared_manager = Some(manager);
        Ok(())
    }

    fn attach_messages(
        &mut self,
        manager: ScenarioManagerId,
        queue: Queue,
        checkpoint: bool,
    ) -> Result<(), &'static str> {
        let state = self.manager_mut(manager).ok_or("missing shared message manager")?;
        if state.messages.items.len() != queue.messages.len() {
            return Err("inconsistent shared message count");
        }
        if checkpoint && state.fields.showing_dialog.is_some() != queue.playing.is_some() {
            return Err("inconsistent shared dialog receipt");
        }
        state.voices = queue.voices;
        state.voices_restored = true;
        for (message, shared) in state.messages.items.iter_mut().zip(queue.messages) {
            message.shared = Some(shared);
        }
        if !checkpoint {
            state.fields.showing_dialog = None;
        }
        state.fields.playing = queue.playing;
        Ok(())
    }
}

impl World {
    /// Called after the loaded scenario manager has replaced the previous one.
    pub fn begin_scenario_messages(&mut self, shared: bool, loaded: bool) {
        let id = self.world_record.scenario_manager;
        let store = self.scenario_mut();
        store.shared_manager = id.filter(|&id| shared && store.manager(id).is_some());
        if shared && loaded {
            // The loader has already paired the queue and the manager. Older
            // saves have no metadata, so they use their written durations.
            return;
        }
        if let Some(manager) = id.and_then(|id| store.manager_mut(id)) {
            manager.voices.clear();
            manager.voices_restored = false;
            manager.fields.playing = None;
        }
    }

    pub fn set_voices(&mut self, voices: Vec<Voice>) {
        let Some(id) = self.scenario().shared_manager else { return };
        if let Some(manager) = self.scenario_mut().manager_mut(id).filter(|m| !m.voices_restored) {
            manager.voices.extend(voices.into_iter().map(|v| (v.effect, v.ms)));
        }
    }

    /// A resumed game keeps the original host's measurements, including voices it did not have.
    pub fn speaking_effects(&self) -> Vec<(u32, Vec<u8>)> {
        let store = self.scenario();
        let Some(manager) = store.shared_manager.and_then(|id| store.manager(id)) else {
            return Vec::new();
        };
        if manager.voices_restored {
            return Vec::new();
        }
        manager
            .lists
            .list(ScenarioElementKind::Effects)
            .iter()
            .filter_map(|&id| store.element(id)?.as_effect())
            .filter(|effect| super::media_effects::speaks(&effect.fields))
            .map(|effect| (effect.fields.id, effect.file_name.bytes_vec()))
            .filter(|(_, file)| !file.is_empty())
            .collect()
    }
}

/// Version 0.304 appends the multiplayer metadata to the world stream. The scenario manager itself keeps
/// the messages in queue order. An absent marker means there is no shared manager, even an idle one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedMessages(Option<Queue>);

#[derive(Clone, Debug, PartialEq)]
struct Queue {
    voices: BTreeMap<u32, u32>,
    messages: Vec<Shared>,
    playing: Option<Playing>,
}

impl SavedMessages {
    pub(crate) fn capture(world: &World) -> Self {
        let store = world.scenario();
        let manager = store.shared_manager.and_then(|id| store.manager(id));
        Self(manager.map(|manager| Queue {
            voices: manager.voices.clone(),
            messages: manager.messages.items.iter().map(Shared::of).collect(),
            playing: manager.fields.playing,
        }))
    }

    fn words(&self) -> impl Iterator<Item = u32> + '_ {
        let queue = self.0.iter().flat_map(|queue| {
            let voices = queue.voices.iter().flat_map(|(&effect, &ms)| [effect, ms]);
            let messages = queue.messages.iter().flat_map(|m| [m.recipients, m.length_ms]);
            let playing = queue.playing.into_iter().flat_map(|p| {
                let bits = p.left_ms.to_bits();
                [p.index as u32, bits as u32, (bits >> 32) as u32]
            });
            [queue.voices.len() as u32]
                .into_iter()
                .chain(voices)
                .chain([queue.messages.len() as u32])
                .chain(messages)
                .chain([u32::from(queue.playing.is_some())])
                .chain(playing)
        });
        std::iter::once(u32::from(self.0.is_some())).chain(queue)
    }

    pub(crate) fn checkpoint(&self) -> Option<Vec<u8>> {
        self.0.as_ref()?;
        Some(self.words().flat_map(u32::to_le_bytes).collect())
    }

    pub(crate) fn from_checkpoint(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut file = crate::units::save_prim::NativeFields(bytes);
        let saved = Self::load(&mut file).map_err(|_| "invalid shared messages")?;
        if !file.0.is_empty() || saved.0.is_none() {
            return Err("invalid shared message checkpoint");
        }
        Ok(saved)
    }

    pub(crate) fn save<F: SaveIo + ?Sized>(&self, file: &mut F) -> i32 {
        for word in self.words() {
            let result = file.write_ulong(word);
            if result != 0 {
                return result;
            }
        }
        0
    }

    pub(crate) fn load<F: SaveIo + ?Sized>(file: &mut F) -> Result<Self, i32> {
        match word(file)? {
            0 => return Ok(Self::default()),
            1 => {}
            _ => return Err(-1),
        }
        let mut voices = BTreeMap::new();
        for _ in 0..pairs(file)? {
            if voices.insert(word(file)?, word(file)?).is_some() {
                return Err(-1);
            }
        }
        let mut messages = Vec::new();
        for _ in 0..pairs(file)? {
            messages.push(Shared { recipients: word(file)?, length_ms: word(file)? });
        }
        let playing = match word(file)? {
            0 => None,
            1 => {
                let index = word(file)? as usize;
                let bits = u64::from(word(file)?) | (u64::from(word(file)?) << 32);
                let left_ms = f64::from_bits(bits);
                let duration = messages.get(index).ok_or(-1)?.length_ms;
                if !(0.0..=f64::from(duration)).contains(&left_ms) {
                    return Err(-1);
                }
                Some(Playing { index, left_ms })
            }
            _ => return Err(-1),
        };
        Ok(Self(Some(Queue { voices, messages, playing })))
    }
}

fn word<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let mut value = 0;
    match file.read_ulong(&mut value) {
        0 => Ok(value),
        error => Err(error),
    }
}

fn pairs<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let count = word(file)?;
    if file.remaining_bytes().is_some_and(|n| count as usize > n / 8) {
        return Err(-1);
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::save_prim::WordFile;

    fn sample() -> SavedMessages {
        SavedMessages(Some(Queue {
            voices: BTreeMap::from([(4, 410), (12, u32::MAX)]),
            messages: vec![
                Shared { recipients: 1 << 1, length_ms: 123 },
                Shared { recipients: 1 << 16, length_ms: 1500 },
            ],
            playing: Some(Playing { index: 1, left_ms: 124.0000000003 }),
        }))
    }

    #[test]
    fn save_and_checkpoint_keep_a_partial_tick_and_agree_on_every_byte() {
        let mut file = WordFile::default();
        assert_eq!(SavedMessages::default().save(&mut file), 0);
        assert_eq!(file.words, [0]);
        assert_eq!(SavedMessages::load(&mut file), Ok(SavedMessages::default()));
        assert_eq!(SavedMessages::default().checkpoint(), None);
        assert!(SavedMessages::from_checkpoint(&0u32.to_le_bytes()).is_err());

        let mut file = WordFile::default();
        let saved = sample();
        assert_eq!(saved.save(&mut file), 0);
        assert_eq!(SavedMessages::load(&mut file), Ok(saved.clone()));
        assert_eq!(file.at, file.words.len());
        let mut bytes = saved.checkpoint().unwrap();
        assert_eq!(bytes, file.words.iter().flat_map(|&w| (w as u32).to_le_bytes()).collect::<Vec<_>>());
        assert_eq!(SavedMessages::from_checkpoint(&bytes), Ok(saved));
        for n in 0..bytes.len() {
            assert!(SavedMessages::from_checkpoint(&bytes[..n]).is_err());
        }
        bytes.push(1);
        assert!(SavedMessages::from_checkpoint(&bytes).is_err());
        file.words.pop();
        file.at = 0;
        assert_eq!(SavedMessages::load(&mut file), Err(5));
    }

    #[test]
    fn invalid_lengths_indices_duplicate_effects_and_impossible_counts_are_rejected() {
        for left_ms in [f64::NAN, f64::INFINITY, -1., 1500.1] {
            let mut saved = sample();
            saved.0.as_mut().unwrap().playing.as_mut().unwrap().left_ms = left_ms;
            assert!(SavedMessages::from_checkpoint(&saved.checkpoint().unwrap()).is_err());
        }
        let bytes = sample().checkpoint().unwrap();
        for (word, invalid) in [(0, 2u32), (1, u32::MAX), (4, 4), (6, u32::MAX), (11, 2), (12, 2)] {
            let mut bad = bytes.clone();
            bad[4 * word..4 * word + 4].copy_from_slice(&invalid.to_le_bytes());
            assert!(SavedMessages::from_checkpoint(&bad).is_err(), "word {word}");
        }
    }

    #[test]
    fn the_world_and_scenario_chunks_must_agree_before_the_new_game_begins() {
        let world = &mut World::new();
        let id = world.scenario_mut().new_manager();
        world.world_record.scenario_manager = Some(id);
        let store = world.scenario_mut();
        store.stage_messages(sample());
        assert!(store.install_staged_messages(None).is_err());
        store.stage_messages(sample());
        assert!(store.install_staged_messages(Some(id)).is_err());
        assert!(store.manager(id).unwrap().voices.is_empty());
        store.manager_mut(id).unwrap().messages.resize(2);
        assert!(store.restore_messages(id, sample(), true).is_err());
        store.stage_messages(sample());
        store.install_staged_messages(Some(id)).unwrap();
        assert!(!store.shares_messages());
        world.begin_scenario_messages(true, true);
        // A later host may have other media. Keep the original lengths.
        world.set_voices(vec![Voice { effect: 4, ms: 99 }, Voice { effect: 99, ms: 100 }]);
        assert_eq!(SavedMessages::capture(world), sample());
        let store = world.scenario();
        let state = store.manager(id).unwrap();
        assert_eq!(length(&state.voices, 4, 50), 760);
        assert_eq!(length(&state.voices, 12, 50), u32::MAX);
        assert_eq!(length(&state.voices, 99, 50), 50);
        assert!(store.shows(&state.messages.items[1], PlayerId::new(16)));
        assert!(!store.shows(&state.messages.items[1], PlayerId::new(1)));
        let state = world.scenario_mut().manager_mut(id).unwrap();
        state.start_message(1);
        assert!(!state.pass_message(124.));
        assert!(state.pass_message(0.25));
        assert_eq!(state.messages.items.len(), 1);
        assert!(state.fields.playing.is_none());
        world.begin_scenario_messages(false, true);
        assert_eq!(SavedMessages::capture(world), SavedMessages::default());
    }
}
