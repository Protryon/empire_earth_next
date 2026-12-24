//! Post-admission input section. The network codec drops local record
//! members and limits nested input counts to a byte. Keep all 64 fixed
//! bytes (including float bit patterns), saved IDs and variable fields.
//! EEIB v1 uses little-endian u32 lengths and the original u8 message IDs.
use super::{Batch, PlayerId, Turn};
use crate::message_ids::MessageKind;
use crate::netmsg::{
    batch::TickHeader,
    bodies::replay::{Message, Supplement},
};
use crate::scenario::round::{DialogCompletion, DialogId};

const MAGIC: &[u8] = b"EEIB\x01";
// Version two prefixes a logical completion. The actual UI key and
// manager index belong to the original process and never enter the tape.
const WITH_DIALOG: &[u8] = b"EEIB\x02";
const RECORD_SIZE: usize = 64;
const NO_PLAYER: u8 = 0xff;

use super::sections::{put_bytes, Reader};

impl Batch<'_, '_> {
    /// Save before stepping. Orders can write results back into the records.
    /// Keep the server cursor, world, scripts and scenario round separately.
    pub fn checkpoint(&self, turn: &Turn<'_>) -> Result<Vec<u8>, &'static str> {
        if !crate::netmsg::bodies::replay::valid_counts(self.header, self.messages.len(), turn.message_fields.len()) {
            return Err("inconsistent command count");
        }
        let mut out = if let Some(dialog) = turn.dialog {
            let mut out = WITH_DIALOG.to_vec();
            out.extend(dialog.id.serial().to_le_bytes());
            out.push(dialog.paused.into());
            out
        } else {
            MAGIC.to_vec()
        };
        out.extend(self.header.inputs.to_le_bytes());
        out.extend([self.header.ticks, self.header.speed_divisor]);
        out.extend(self.ticks_per_second.to_le_bytes());
        out.push(u8::from(self.cheats_enabled) | u8::from(turn.scenario_game) << 1);
        out.push(turn.local.map_or(NO_PLAYER, PlayerId::raw));
        out.extend((turn.message_fields.len() as u32).to_le_bytes());
        for message in self.messages.iter() {
            out.extend([message.slot, message.target, message.kind.byte(), message.fast]);
            out.extend(message.fields);
            put_bytes(&mut out, message.list)?;
        }
        for field in turn.message_fields {
            match *field {
                Supplement::None => out.push(0),
                Supplement::Chat(bytes) => {
                    out.push(1);
                    put_bytes(&mut out, bytes)?;
                }
                Supplement::Text(bytes) => {
                    out.push(4);
                    put_bytes(&mut out, bytes)?;
                }
                Supplement::CollisionMode(mode) => {
                    out.push(2);
                    out.extend(mode.to_le_bytes());
                }
                Supplement::Civilization { name, resource, can_buy, allow_custom } => {
                    out.push(3);
                    out.extend(resource.to_le_bytes());
                    out.push(u8::from(can_buy) | u8::from(allow_custom) << 1);
                    put_bytes(&mut out, name)?;
                }
            }
        }
        Ok(out)
    }
}

impl<'a> Reader<'a> {
    fn flags(&mut self) -> Result<(bool, bool), &'static str> {
        let [flags] = self.read::<1>()?;
        if flags > 3 {
            return Err("unknown command flags");
        }
        Ok((flags & 1 != 0, flags & 2 != 0))
    }

    fn supplement(&mut self) -> Result<Supplement<'a>, &'static str> {
        let [tag] = self.read::<1>()?;
        Ok(match tag {
            0 => Supplement::None,
            1 => Supplement::Chat(self.bytes()?),
            2 => Supplement::CollisionMode(i32::from_le_bytes(self.read()?)),
            3 => {
                let resource = i32::from_le_bytes(self.read()?);
                let (can_buy, allow_custom) = self.flags()?;
                Supplement::Civilization { name: self.bytes()?, resource, can_buy, allow_custom }
            }
            4 => Supplement::Text(self.bytes()?),
            _ => return Err("unknown command supplement"),
        })
    }
}

/// Mutable fixed records for one execution. Lists and text borrow the
/// saved section so their lengths never drive a second allocation.
pub struct RestoredBatch<'a> {
    header: TickHeader,
    dialog: Option<DialogCompletion>,
    messages: Vec<Message<'a>>,
    ticks_per_second: u32,
    cheats_enabled: bool,
    local: Option<PlayerId>,
    scenario_game: bool,
    fields: Vec<Supplement<'a>>,
}

impl<'a> RestoredBatch<'a> {
    /// Decode one complete section from an already admitted input stream.
    /// The network layer must validate commands before admission.
    pub fn restore(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let (mut input, dialog) = if let Some(body) = bytes.strip_prefix(WITH_DIALOG) {
            let mut input = Reader(body);
            let id = DialogId::from_serial(u64::from_le_bytes(input.read()?)).ok_or("invalid dialog id")?;
            let paused = match input.read::<1>()? {
                [0] => false,
                [1] => true,
                _ => return Err("invalid dialog pause flag"),
            };
            (input, Some(DialogCompletion { id, paused }))
        } else {
            (Reader(bytes.strip_prefix(MAGIC).ok_or("unknown command batch version")?), None)
        };
        let inputs = u32::from_le_bytes(input.read()?);
        let [ticks, speed_divisor] = input.read::<2>()?;
        let ticks_per_second = u32::from_le_bytes(input.read()?);
        let (cheats_enabled, scenario_game) = input.flags()?;
        let local = match input.read::<1>()? {
            [NO_PLAYER] => None,
            [slot] => Some(PlayerId::new(slot).ok_or("invalid local seat")?),
        };
        let count = u32::from_le_bytes(input.read()?);
        // Every command needs a four-byte envelope, fixed record and list length.
        // Reject forged counts before allocating either table.
        if count > inputs || inputs as usize > input.0.len() / (4 + RECORD_SIZE + 4) {
            return Err("inconsistent command count");
        }
        let mut messages = Vec::new();
        messages.try_reserve_exact(inputs as usize).map_err(|_| "command batch exceeds memory")?;
        for _ in 0..inputs {
            let [slot, target, kind, fast] = input.read::<4>()?;
            let kind = MessageKind::from_byte(kind).ok_or("unknown message type")?;
            let fields = input.read::<RECORD_SIZE>()?;
            messages.push(Message { slot, target, kind, fast, fields, list: input.bytes()? });
        }
        let fields = (0..count).map(|_| input.supplement()).collect::<Result<Vec<_>, _>>()?;
        if !input.0.is_empty() {
            return Err("trailing command batch bytes");
        }
        Ok(Self {
            header: TickHeader { inputs, ticks, speed_divisor },
            dialog,
            messages,
            ticks_per_second,
            cheats_enabled,
            local,
            scenario_game,
            fields,
        })
    }

    /// Reattach the session's scripts and scenario state and supply both
    /// returned values to the normal standalone server step.
    pub fn resume<'b>(&'b mut self, turn: Turn<'b>) -> (Batch<'b, 'a>, Turn<'b>) {
        let batch = Batch {
            header: self.header,
            messages: &mut self.messages,
            ticks_per_second: self.ticks_per_second,
            cheats_enabled: self.cheats_enabled,
        };
        let turn = Turn {
            dialog: self.dialog,
            local: self.local,
            scenario_game: self.scenario_game,
            message_fields: &self.fields,
            ..turn
        };
        (batch, turn)
    }
}

const TAPE_MAGIC: &[u8] = b"EEIT\x01";

/// An ordered recording of admitted batches and successful save markers.
/// Each entry has a little-endian pre-step physics tick and a length-prefixed
/// EEIB section. Only an empty section marks a save. A zero-tick batch still
/// has a header and can carry commands.
pub struct InputTape<'a> {
    remaining: &'a [u8],
}

impl<'a> InputTape<'a> {
    /// Check the complete recording before replay can mutate the candidate.
    /// Hold only the bytes after the first matching save, without retaining
    /// decoded commands for an entire match.
    pub fn at_save(bytes: &'a [u8], pt: u32) -> Result<Self, &'static str> {
        let mut input = Reader(bytes.strip_prefix(TAPE_MAGIC).ok_or("unknown input tape version")?);
        let mut remaining = None;
        let mut previous = 0;
        while !input.0.is_empty() {
            let tick = u32::from_le_bytes(input.read()?);
            if tick < previous {
                return Err("input tape ticks out of order");
            }
            previous = tick;
            let section = input.bytes()?;
            if section.is_empty() {
                if tick == pt && remaining.is_none() {
                    remaining = Some(input.0);
                }
            } else {
                RestoredBatch::restore(section)?;
            }
        }
        Ok(Self { remaining: remaining.ok_or("save boundary not found in input tape")? })
    }

    /// After a complete run only save markers at the final tick may remain.
    /// Even a zero-tick packet can carry orders and needs to be replayed.
    pub fn finish(self, pt: u32) -> Result<(), &'static str> {
        let mut input = Reader(self.remaining);
        while !input.0.is_empty() {
            if u32::from_le_bytes(input.read()?) != pt || !input.bytes()?.is_empty() {
                return Err("input tape continues past the reported end");
            }
        }
        Ok(())
    }

    /// Consume exactly one batch at the caller's current physics tick.
    /// A later save is observational. A clock mismatch leaves the cursor
    /// unchanged so it cannot silently skip input.
    pub fn next_batch(&mut self, pt: u32) -> Result<RestoredBatch<'a>, &'static str> {
        self.next_batch_or_end(pt)?.ok_or("input tape exhausted")
    }

    /// A runner without a reference trace stops only at the end of the tape.
    /// Save markers alone cannot advance the clock.
    pub fn next_batch_or_end(&mut self, pt: u32) -> Result<Option<RestoredBatch<'a>>, &'static str> {
        let mut input = Reader(self.remaining);
        while !input.0.is_empty() {
            let tick = u32::from_le_bytes(input.read()?);
            let section = input.bytes()?;
            if tick != pt {
                return Err("input tape physics tick mismatch");
            }
            if section.is_empty() {
                continue;
            }
            let batch = RestoredBatch::restore(section)?;
            self.remaining = input.0;
            return Ok(Some(batch));
        }
        self.remaining = input.0;
        Ok(None)
    }
}
