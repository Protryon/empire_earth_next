//! The events of the db tables, and their load.

use super::*;

// ---- the tables (were EEEvent.cpp's `gEventEffects` and `EEEvent::sEvents`)

/// An event (`EEEvent`): its owned effect indices (4 bytes each in the file), count, and id.
#[derive(Debug, Default)]
pub struct EeScenarioEvent {
    /// The effect indices (empty when none).
    pub effects: Vec<i32>,
    /// Count read from the file (`num_effects`).
    pub num_effects: u32,
    pub id: u32,
}

/// Every dbeffects record and every dbevents row with its owned effect list.
#[derive(Debug, Default)]
pub struct EvTable {
    /// EETechTree temporarily suppresses events while applying changes.
    suppressed: Arc<AtomicBool>,
    pub(super) effects: Vec<EeScenarioEvEffect>,
    pub(super) events: Vec<EeScenarioEvent>,
}

/// The database files distinguish scalar reads from record blocks.
pub(super) trait EventFile {
    fn open_read(&mut self);
    fn length_or(&self, fallback: u32) -> u32;
    fn number(&mut self) -> ee_base::fs::Result<u32>;
    fn block(&mut self, out: &mut [u8]) -> ee_base::fs::Result<()>;
}

impl EventFile for ee_base::fs::GameFile {
    fn open_read(&mut self) {
        let _ = self.as_file_mut().open(ee_base::lle_enums::FileAccess::Read);
    }
    fn length_or(&self, fallback: u32) -> u32 {
        self.as_file().length().unwrap_or(fallback)
    }
    fn number(&mut self) -> ee_base::fs::Result<u32> {
        ee_base::fs::FsFile::read_i32(self).map(|n| n as u32)
    }
    fn block(&mut self, out: &mut [u8]) -> ee_base::fs::Result<()> {
        self.read_text(out).map(drop)
    }
}

/// Research can trigger other technology operations. Keep only the gate
/// alive across callbacks and restore its prior state on every exit.
#[must_use]
pub(crate) struct EventSuppression {
    gate: Arc<AtomicBool>,
    previous: bool,
}

impl Drop for EventSuppression {
    fn drop(&mut self) {
        self.gate.store(self.previous, Ordering::Relaxed);
    }
}

impl EvTable {
    /// Decode the compiler's count-free event and effect tables before
    /// installing either in a World. Empty slots are significant: callers
    /// address events by row, independently of the stored `id`.
    pub fn from_compiled(mut events: &[u8], effects: &[u8]) -> Result<Self, &'static str> {
        let (records, tail) = effects.as_chunks::<88>();
        if records.is_empty() || !tail.is_empty() {
            return Err("invalid compiled effect table length");
        }
        let mut table = Self::default();
        for record in records {
            let effect = EeScenarioEvEffect::from_le_bytes(record);
            if effect.run_on_load > 1 || ![effect.value, effect.offset, effect.factor].into_iter().all(f32::is_finite) {
                return Err("invalid compiled effect values");
            }
            table.effects.push(effect);
        }
        if events.is_empty() {
            return Err("empty compiled event table");
        }
        while !events.is_empty() {
            // A 100-byte name and two little-endian words, then exactly
            // num_effects signed indices. Bound the list before allocating.
            let (header, rest) = events.split_first_chunk::<108>().ok_or("truncated compiled event header")?;
            let id = u32::from_le_bytes(header[100..104].try_into().unwrap());
            let count = u32::from_le_bytes(header[104..].try_into().unwrap());
            let bytes = (count as usize).checked_mul(4).ok_or("compiled event length overflow")?;
            let (list, next) = rest.split_at_checked(bytes).ok_or("truncated compiled event effects")?;
            let mut links = Vec::with_capacity(count as usize);
            for &index in list.as_chunks::<4>().0 {
                let index = i32::from_le_bytes(index);
                if index < 0 || index as usize >= table.effects.len() {
                    return Err("invalid compiled event effect index");
                }
                links.push(index);
            }
            table.events.push(EeScenarioEvent { effects: links, num_effects: count, id });
            events = next;
        }
        Ok(table)
    }

    #[cfg(test)]
    pub(crate) fn from_records(events: Vec<EeScenarioEvent>, effects: Vec<EeScenarioEvEffect>) -> Self {
        Self { events, effects, ..Default::default() }
    }

    pub(crate) fn suppress(&self) -> EventSuppression {
        // The simulation serializes research. This flag carries no other data.
        EventSuppression { gate: self.suppressed.clone(), previous: self.suppressed.swap(true, Ordering::Relaxed) }
    }

    pub(super) fn enabled(&self) -> bool {
        !self.suppressed.load(Ordering::Relaxed)
    }

    pub(super) fn install(&mut self, table: Self) {
        self.effects = table.effects;
        self.events = table.events;
    }

    /// Read complete effect records, then event headers and their index lists.
    /// The original returns the last count or index read status and reuses the
    /// effect file length when the event length query fails.
    pub(super) fn load(events: &mut impl EventFile, effects: &mut impl EventFile) -> (Self, ee_base::fs::Result<()>) {
        events.open_read();
        effects.open_read();
        let effect_length = effects.length_or(0);
        let mut data = vec![0; effect_length as usize / 88 * 88];
        if !data.is_empty() {
            let _ = effects.block(&mut data);
        }
        let mut table = Self {
            effects: data.as_chunks::<88>().0.iter().map(EeScenarioEvEffect::from_le_bytes).collect(),
            ..Default::default()
        };
        let length = events.length_or(effect_length);
        let mut position = 0u32;
        let mut result = Ok(());
        while position.wrapping_add(108) <= length {
            let _ = events.block(&mut [0; 100]);
            let id = events.number().unwrap_or(0);
            let count = events.number();
            result = count.map(drop);
            let count = count.unwrap_or(0);
            position = position.wrapping_add(108).wrapping_add(count.wrapping_mul(4));
            let mut row = EeScenarioEvent { id, num_effects: count, ..Default::default() };
            if count != 0 {
                let mut bytes = vec![0; (count as usize).wrapping_mul(4)];
                result = events.block(&mut bytes);
                row.effects = bytes.as_chunks::<4>().0.iter().copied().map(i32::from_le_bytes).collect();
            }
            table.events.push(row);
        }
        (table, result)
    }

    /// `EEEvent::GetEventEffect(index)` (None past the table).
    pub fn effect_by_index(&self, index: u32) -> Option<EeScenarioEvEffect> {
        self.effects.get(index as usize).copied()
    }

    /// `EEEvent::Get(id)` (None for an id off the table).
    pub fn event_by_id(&self, id: i32) -> Option<&EeScenarioEvent> {
        usize::try_from(id).ok().and_then(|i| self.events.get(i))
    }

    pub(crate) fn event_step(
        &self,
        id: i32,
        index: Option<usize>,
        missing_key: Option<u32>,
    ) -> (usize, Option<EventStep>) {
        let row = self.event_by_id(id);
        let count = row.map_or(0, |event| event.num_effects as usize);
        let Some(index) = index else { return (count, None) };
        let key = row
            .filter(|_| index < count)
            .and_then(|event| event.effects.get(index))
            .map(|&id| id as u32)
            .or(missing_key);
        (count, key.map(|key| EventStep { key, effect: self.effect_by_index(key), enabled: self.enabled() }))
    }
}
