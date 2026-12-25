//! A scenario's messages in a game with several people.
//!
//! An effect may wait until the dialogue is over, so the machines must agree on the tick at which a message ends. They
//! all keep the same queue, and a message lasts as long as this module says, counted in ticks. No screen is asked. A
//! machine shows a message only to the player it is for, and closing it early hides it there and ends nothing.
//!
//! How long a voice is depends on a sound file, so the host measures the voices and sends the lengths to all before
//! the first tick.

use super::elements::EESMDialogMessage;
use super::lists::ScenarioElementKind;
use super::store::{ScenarioManager, ScenarioStore};
use crate::units::save_prim::SaveIo;
use crate::world::World;

/// What the queue has of a message beyond what the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared {
    /// a bit for each player's number
    pub recipients: u32,
    pub length_ms: u32,
}

impl Shared {
    /// A message from a save that does not say more: for everybody, as long as the scenario writes.
    fn unknown(message: &EESMDialogMessage) -> Self {
        Self { recipients: u32::MAX, length_ms: message.fields.duration }
    }

    fn of(message: &EESMDialogMessage) -> Self {
        message.shared.unwrap_or_else(|| Self::unknown(message))
    }
}

/// How long the voice of an effect is, by the effect's own number in the scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub effect: u32,
    pub ms: u32,
}

impl Voice {
    const BYTES: usize = 8;

    /// The voices of a host's order. An incomplete one at the end is left out.
    pub fn read_all(bytes: &[u8]) -> Vec<Self> {
        let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
        bytes.chunks_exact(Self::BYTES).map(|b| Self { effect: word(&b[..4]), ms: word(&b[4..]) }).collect()
    }

    pub fn write_all(voices: &[Self]) -> Vec<u8> {
        voices.iter().flat_map(|v| [v.effect, v.ms]).flat_map(u32::to_le_bytes).collect()
    }
}

/// The screen waits this long after a voice, before the duration that the scenario writes.
const AFTER_VOICE_MS: u32 = 300;

/// How long a message lasts: with a voice as on a single player's screen, where the text fits.
pub(super) fn length(voices: &[Voice], effect: u32, duration_ms: u32) -> u32 {
    match voices.iter().find(|voice| voice.effect == effect) {
        Some(voice) => voice.ms.saturating_add(AFTER_VOICE_MS).saturating_add(duration_ms),
        None => duration_ms,
    }
}

/// A set of players, from their numbers.
pub(super) fn recipients(players: &[i32]) -> u32 {
    players.iter().filter_map(|&p| 1u32.checked_shl(u32::try_from(p).ok()?)).fold(0, |all, bit| all | bit)
}

impl ScenarioManager {
    /// The message that is shown now is over.
    pub(super) fn end_message(&mut self) {
        self.fields.showing_dialog = None;
        self.fields.message_left_ms = None;
    }

    /// A tick -> whether it ended the message that was shown.
    pub(super) fn pass_message(&mut self, ms: f32) -> bool {
        let Some(left) = &mut self.fields.message_left_ms else { return false };
        *left -= ms;
        let over = *left <= 0.0;
        if over {
            self.end_message();
        }
        over
    }
}

impl ScenarioStore {
    /// Whether the machines of several people play the game, each with its own screen.
    pub fn shares_messages(&self) -> bool {
        self.shares_messages
    }

    /// What a save has of the messages: its game takes it as it begins.
    pub fn stage_messages(&mut self, saved: SavedMessages) {
        self.saved_messages = saved;
    }

    /// How long a message is shown before the ticks end it. None: the screen says when it is over.
    pub(super) fn shown_ms(&self, message: &EESMDialogMessage) -> Option<f32> {
        self.shares_messages.then(|| Shared::of(message).length_ms as f32)
    }

    /// Whether this machine shows the message: its player is `player`.
    pub(super) fn shows(&self, message: &EESMDialogMessage, player: i64) -> bool {
        let bit = u32::try_from(player).ok().and_then(|player| 1u32.checked_shl(player));
        !self.shares_messages || bit.is_some_and(|bit| Shared::of(message).recipients & bit != 0)
    }
}

impl World {
    /// The game begins: whether other people's machines play it too, and whether it is a loaded one.
    pub fn begin_scenario_messages(&mut self, shared: bool, loaded: bool) {
        let store = self.scenario_mut();
        store.shares_messages = shared;
        let saved = std::mem::take(&mut store.saved_messages);
        if let Some(manager) = self.scenario_messages().filter(|_| loaded) {
            saved.restore(manager);
        }
    }

    fn scenario_messages(&mut self) -> Option<&mut ScenarioManager> {
        let id = self.world_record.scenario_manager?;
        self.scenario_mut().manager_mut(id)
    }

    /// The host's lengths of the voices.
    pub fn set_voices(&mut self, voices: Vec<Voice>) {
        if let Some(manager) = self.scenario_messages() {
            for voice in voices {
                manager.voices.retain(|known| known.effect != voice.effect);
                manager.voices.push(voice);
            }
        }
    }

    /// The voices whose lengths are known.
    pub fn voices(&self) -> &[Voice] {
        let manager = self.world_record.scenario_manager.and_then(|id| self.scenario().manager(id));
        manager.map_or(&[], |manager| &manager.voices)
    }

    /// The effects of the scenario that speak, each with its sound file.
    pub fn speaking_effects(&self) -> Vec<(u32, Vec<u8>)> {
        let store = self.scenario();
        let Some(manager) = self.world_record.scenario_manager.and_then(|id| store.manager(id)) else {
            return Vec::new();
        };
        let effects = manager.lists.list(ScenarioElementKind::Effects).iter();
        effects
            .filter_map(|&id| store.element(id)?.as_effect())
            .filter(|effect| super::media_effects::speaks(&effect.fields))
            .map(|effect| (effect.fields.id, effect.file_name.bytes_vec()))
            .filter(|(_, file)| !file.is_empty())
            .collect()
    }
}

/// What a save has of the messages: the lengths of the voices, and who the queued messages are for. Both are empty in a
/// single player's game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedMessages {
    voices: Vec<Voice>,
    queue: Vec<Shared>,
}

impl SavedMessages {
    pub(crate) fn capture(world: &World) -> Self {
        let store = world.scenario();
        let manager = world.world_record.scenario_manager.and_then(|id| store.manager(id));
        let Some(manager) = manager.filter(|_| store.shares_messages) else { return Self::default() };
        Self { voices: manager.voices.clone(), queue: manager.messages.items.iter().map(Shared::of).collect() }
    }

    fn restore(self, manager: &mut ScenarioManager) {
        manager.voices = self.voices;
        for (message, shared) in manager.messages.items.iter_mut().zip(self.queue) {
            message.shared = Some(shared);
        }
    }

    pub(crate) fn save<F: SaveIo + ?Sized>(&self, file: &mut F) -> i32 {
        let voices = self.voices.iter().map(|v| [v.effect, v.ms]).collect::<Vec<_>>();
        let queue = self.queue.iter().map(|m| [m.recipients, m.length_ms]).collect::<Vec<_>>();
        for pairs in [voices, queue] {
            let words = std::iter::once(pairs.len() as u32).chain(pairs.into_iter().flatten());
            for word in words {
                let result = file.write_ulong(word);
                if result != 0 {
                    return result;
                }
            }
        }
        0
    }

    pub(crate) fn load<F: SaveIo + ?Sized>(file: &mut F) -> Result<Self, i32> {
        let voices = pairs(file)?.into_iter().map(|[effect, ms]| Voice { effect, ms }).collect();
        let queue = pairs(file)?.into_iter().map(|[recipients, length_ms]| Shared { recipients, length_ms }).collect();
        Ok(Self { voices, queue })
    }
}

fn word<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let mut value = 0;
    match file.read_ulong(&mut value) {
        0 => Ok(value),
        error => Err(error),
    }
}

/// (a count that the file does not hold ends with the file)
fn pairs<F: SaveIo + ?Sized>(file: &mut F) -> Result<Vec<[u32; 2]>, i32> {
    (0..word(file)?).map(|_| Ok([word(file)?, word(file)?])).collect()
}
