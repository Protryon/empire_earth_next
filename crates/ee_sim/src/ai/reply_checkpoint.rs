//! Portable standalone reply checkpoint. EARP v1 uses little-endian numbers,
//! u32 byte lengths and byte-sized flags. The caller keeps the remaining
//! AIRE tape, client configuration and player saves separately.

use super::{LlmRequestId, ReplyCheckpoint, ReplySlot};
use crate::ai::manifest::{id_ok, module_ok, Entry, MAX_AIS};

const MAGIC: &[u8; 4] = b"EARP";
const VERSION: u8 = 1;

fn put_bytes(out: &mut Vec<u8>, value: &[u8]) -> Result<(), &'static str> {
    let len = u32::try_from(value.len()).map_err(|_| "AI checkpoint field too long")?;
    out.extend(len.to_le_bytes());
    out.extend_from_slice(value);
    Ok(())
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn read<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (value, tail) = self.0.split_first_chunk::<N>().ok_or("truncated AI checkpoint")?;
        self.0 = tail;
        Ok(*value)
    }

    fn byte(&mut self) -> Result<u8, &'static str> {
        Ok(self.read::<1>()?[0])
    }

    fn bytes(&mut self) -> Result<Vec<u8>, &'static str> {
        let len = u32::from_le_bytes(self.read()?) as usize;
        // Never allocate from a claimed length before checking the input.
        let (value, tail) = self.0.split_at_checked(len).ok_or("truncated AI checkpoint field")?;
        self.0 = tail;
        Ok(value.to_vec())
    }
}

impl ReplyCheckpoint {
    fn validate(&self) -> Result<(), &'static str> {
        let mut latest = 1; // The first request returns 1 and completes with sequence 2.
        for (i, (&seq, bytes)) in self.answer_seq.iter().zip(&self.answers).enumerate() {
            if seq == 0 {
                if !bytes.is_empty() {
                    return Err("AI checkpoint answer without sequence");
                }
            } else {
                // Empty bytes with a sequence represent a cancellation.
                if seq == 1 || self.answer_seq[..i].contains(&seq) {
                    return Err("invalid AI checkpoint answer sequence");
                }
                latest = latest.max(seq);
            }
        }
        if let Some(id) = self.slot.pending {
            if id.generation != self.slot.generation
                || id.seq != self.request_seq
                || crate::ids::PlayerId::from_index(id.player as usize).is_none()
            {
                return Err("invalid AI checkpoint request");
            }
        }
        if latest.checked_add(u64::from(self.slot.pending.is_some())) != Some(self.request_seq) {
            return Err("invalid AI checkpoint cursor");
        }
        if self.catalog.len() > MAX_AIS {
            return Err("AI checkpoint catalog too large");
        }
        for (i, entry) in self.catalog.iter().enumerate() {
            if !id_ok(&entry.id)
                || matches!(entry.id.as_slice(), b"classic" | b"random" | b"next" | b"none")
                || !module_ok(&entry.script)
                || self.catalog[..i].iter().any(|other| other.id == entry.id)
            {
                return Err("invalid AI checkpoint catalog");
            }
        }
        Ok(())
    }

    /// Encode only the replay cursor, per-player answers and manifest.
    /// The pending request shares its generation and sequence with the cursor.
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        self.validate()?;
        let mut out = MAGIC.to_vec();
        out.push(VERSION);
        out.push(
            u8::from(self.available) | u8::from(self.configured) << 1 | u8::from(self.slot.pending.is_some()) << 2,
        );
        out.extend(self.slot.generation.to_le_bytes());
        out.extend(self.slot.tick.to_le_bytes());
        out.extend(self.request_seq.to_le_bytes());
        if let Some(id) = self.slot.pending {
            out.push(id.player as u8);
        }
        for (seq, bytes) in self.answer_seq.iter().zip(&self.answers) {
            out.extend(seq.to_le_bytes());
            put_bytes(&mut out, bytes)?;
        }
        out.push(self.catalog.len() as u8);
        for entry in &self.catalog {
            out.push(
                u8::from(entry.random)
                    | u8::from(entry.sees_all) << 1
                    | u8::from(entry.fills_garrison) << 2
                    | u8::from(entry.classic) << 3,
            );
            for bytes in [&entry.id, &entry.name, &entry.script, &entry.description] {
                put_bytes(&mut out, bytes)?;
            }
        }
        Ok(out)
    }

    /// Decode exactly one checkpoint without reading files or changing a world.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut input = Reader(bytes);
        if &input.read::<4>()? != MAGIC || input.byte()? != VERSION {
            return Err("unsupported AI checkpoint");
        }
        let flags = input.byte()?;
        if flags & !7 != 0 {
            return Err("invalid AI checkpoint flags");
        }
        let generation = u64::from_le_bytes(input.read()?);
        let tick = u64::from_le_bytes(input.read()?);
        let request_seq = u64::from_le_bytes(input.read()?);
        let pending = if flags & 4 != 0 {
            Some(LlmRequestId { generation, seq: request_seq, player: i32::from(input.byte()?) })
        } else {
            None
        };
        let mut answer_seq = [0; 16];
        let mut answers: [Vec<u8>; 16] = Default::default();
        for (seq, answer) in answer_seq.iter_mut().zip(&mut answers) {
            *seq = u64::from_le_bytes(input.read()?);
            *answer = input.bytes()?;
        }
        let count = usize::from(input.byte()?);
        if count > MAX_AIS {
            return Err("AI checkpoint catalog too large");
        }
        let mut catalog = Vec::with_capacity(count);
        for _ in 0..count {
            let bits = input.byte()?;
            if bits & !15 != 0 {
                return Err("invalid AI checkpoint catalog flags");
            }
            catalog.push(Entry {
                id: input.bytes()?,
                name: input.bytes()?,
                script: input.bytes()?,
                description: input.bytes()?,
                random: bits & 1 != 0,
                sees_all: bits & 2 != 0,
                fills_garrison: bits & 4 != 0,
                classic: bits & 8 != 0,
                // port: the lobby's menu only (not in a checkpoint)
                hidden: false,
                lobby_difficulties: Vec::new(),
            });
        }
        if !input.0.is_empty() {
            return Err("trailing AI checkpoint bytes");
        }
        let checkpoint = Self {
            slot: ReplySlot { generation, tick, pending },
            request_seq,
            answer_seq,
            answers,
            available: flags & 1 != 0,
            configured: flags & 2 != 0,
            catalog: catalog.into_boxed_slice(),
        };
        checkpoint.validate()?;
        Ok(checkpoint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkpoint() -> ReplyCheckpoint {
        let id = LlmRequestId { generation: 7, player: 16, seq: 4 };
        let mut saved = ReplyCheckpoint {
            slot: ReplySlot { generation: id.generation, tick: 1 << 40, pending: Some(id) },
            request_seq: id.seq,
            answer_seq: [0; 16],
            answers: Default::default(),
            available: true,
            configured: false,
            catalog: Box::new([Entry {
                id: b"probe".to_vec(),
                name: "Étude".as_bytes().to_vec(),
                script: b"test.probe".to_vec(),
                description: b"player".to_vec(),
                random: true,
                sees_all: false,
                fills_garrison: true,
                classic: false,
                hidden: false,
                lobby_difficulties: Vec::new(),
            }]),
        };
        saved.answer_seq[0] = 2;
        saved.answers[0] = vec![0, 255];
        saved.answer_seq[15] = 3; // Cancelled
        saved
    }

    #[test]
    fn version_one_preserves_binary_answers_cancellations_and_catalog_flags() {
        let mut saved = checkpoint();
        for pending in [true, false] {
            if !pending {
                saved.slot.pending = None;
                saved.request_seq = 3;
            }
            let bytes = saved.encode().unwrap();
            assert_eq!(&bytes[..5], b"EARP\x01");
            assert_eq!(&bytes[6..14], &7u64.to_le_bytes());
            let other = ReplyCheckpoint::decode(&bytes).unwrap();
            assert!(other.slot == saved.slot);
            assert_eq!(other.answer_seq, saved.answer_seq);
            assert_eq!(other.answers, saved.answers);
            assert_eq!(other.catalog, saved.catalog);
            assert!(other.available && !other.configured);
            assert_eq!(other.encode().unwrap(), bytes);
        }
    }

    #[test]
    fn replay_permits_lobby_menu_changes_but_checks_the_saved_script_and_flags() {
        use crate::ai::manifest::same_replay_catalog;
        let mut live = checkpoint();
        live.catalog[0].lobby_difficulties = vec![b"easy".to_vec(), b"hard".to_vec()];
        let restored = ReplyCheckpoint::decode(&live.encode().unwrap()).unwrap();
        assert_ne!(restored.catalog, live.catalog);
        assert!(same_replay_catalog(&restored.catalog, &live.catalog));
        assert!(!same_replay_catalog(&restored.catalog, &[]));
        live.catalog[0].sees_all = true;
        assert!(!same_replay_catalog(&restored.catalog, &live.catalog));
        live.catalog[0].sees_all = false;
        live.catalog[0].script = b"different".to_vec();
        assert!(!same_replay_catalog(&restored.catalog, &live.catalog));
    }

    #[test]
    fn empty_v1_checkpoint_has_a_fixed_layout_without_native_word_sizes() {
        // 6 header bytes, three little-endian u64s, 16 empty (u64, u32)
        // answers and a zero catalog count. Request sequences start at 1.
        let mut bytes = [0; 223];
        bytes[..5].copy_from_slice(b"EARP\x01");
        bytes[22] = 1;
        let saved = ReplyCheckpoint::decode(&bytes).unwrap();
        assert_eq!(saved.encode().unwrap(), bytes);
    }

    #[test]
    fn malformed_bytes_never_produce_a_partial_checkpoint() {
        let bytes = checkpoint().encode().unwrap();
        for n in 0..bytes.len() {
            assert!(ReplyCheckpoint::decode(&bytes[..n]).is_err(), "prefix of {n}");
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(ReplyCheckpoint::decode(&extra).is_err());

        // Header, pending player, first two answer slots, catalog count and flags.
        let catalog = 31 + 16 * 12 + 2;
        for (offset, value) in [
            (0, 0),
            (4, 2),
            (5, 0x80),
            (22, 3),
            (30, 17),
            (31, 0),
            (31, 4),
            (45, 2),
            (catalog, 65),
            (catalog + 1, 16),
            (catalog + 6, b'/'),
        ] {
            let mut invalid = bytes.clone();
            invalid[offset] = value;
            assert!(ReplyCheckpoint::decode(&invalid).is_err(), "offset {offset}");
        }
        let mut invalid = bytes;
        invalid[39..43].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(ReplyCheckpoint::decode(&invalid).is_err());
    }
}
