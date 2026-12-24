//! The game's and the engine's messages' `ExportSize`/`ExportMessage`/`ImportMessage` (`EEMessage.cpp`,
//! `NEMessage.cpp`) over typed members (the sim-records lane; were raw slots).
//!
//! A message to export is its header in wire order (reserved, type, target slot, originating slot) and one
//! [`Member`] per member of its class (`classes`, `engine`) in wire order: a fixed member's bytes (checked against
//! the class: a wrong binding stops the game with the member's name), a string's bytes, records with one record's
//! size, a blob's bytes, the players' inputs (each one's size and, to export, its bytes). An import answers the
//! header and an [`Incoming`] per member the class's import reads: a fixed member's wire bytes, and where a string,
//! records, a blob or the inputs are in the received bytes; the game builds the inputs with [`inputs_import`].

use crate::netmsg::codec::{self, Span, Value};
pub use crate::netmsg::codec::{Input, Source};
use crate::netmsg::schema::{Kind, MsgClass, HEADER_SIZE};
use crate::netmsg::units;

/// One member of a message on export, in wire order after the header (see the module comment).
#[derive(Clone, Debug)]
pub enum Member<'a> {
    /// a fixed member's bytes (its wire kind's size)
    Fixed(&'a [u8]),
    /// a string's bytes, without a terminator
    Str(&'a [u8]),
    /// records: one record's size, then all of them
    Records { size: u32, bytes: &'a [u8] },
    /// a blob's bytes
    Blob(&'a [u8]),
    /// the players' inputs: each one's size and (for an export) its bytes
    Inputs(Vec<Input<'a>>),
}

/// A message to export: its header in wire order (reserved, type, target slot, originating slot) and its members.
#[derive(Clone, Debug, Default)]
pub struct Outgoing<'a> {
    pub header: [u8; HEADER_SIZE],
    pub members: Vec<Member<'a>>,
}

/// A member as the import found it: a fixed member's wire bytes (the caller copies them into its member), or where
/// a variable member is in the received bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incoming<'a> {
    Fixed(&'a [u8]),
    /// the string's u32 at `offset`, `len` its value (the bytes + 2)
    Str {
        offset: usize,
        len: usize,
    },
    Records {
        offset: usize,
        count: usize,
    },
    /// the blob's bytes (from `offset`)
    Blob {
        offset: usize,
        bytes: &'a [u8],
    },
    /// the inputs' count byte at `offset`, and the count
    Inputs {
        offset: usize,
        count: usize,
    },
}

/// A received message: its header in wire order and the members the class's import reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported<'a> {
    pub header: [u8; HEADER_SIZE],
    pub members: Vec<Incoming<'a>>,
}

/// The members as the codec's values, each checked against the class's member.
fn values<'a>(c: &MsgClass, members: &'a [Member<'a>]) -> Vec<Value<'a>> {
    if members.len() != c.fields.len() {
        panic!("ee_netmsg: {} takes {} members, the game passed {}", c.name, c.fields.len(), members.len());
    }
    c.fields
        .iter()
        .zip(members)
        .map(|(f, m)| match (f.kind, m) {
            (Kind::WStr, Member::Str(b)) => Value::Str(b),
            (Kind::Records8(n) | Kind::Records32(n), Member::Records { size, bytes }) => {
                if *size != n {
                    panic!("ee_netmsg: {}::{} has {}-byte records, the game {}", c.name, f.name, n, size);
                }
                Value::Records { count: bytes.len() / n as usize, bytes }
            }
            (Kind::Blob, Member::Blob(b)) => Value::Blob(b),
            (Kind::Inputs, Member::Inputs(inputs)) => Value::Inputs(inputs),
            (k, Member::Fixed(b)) if k.fixed_size().is_some() => {
                let n = k.fixed_size().unwrap();
                if b.len() != n {
                    panic!("ee_netmsg: {}::{} is {} bytes on the wire, the game member {}", c.name, f.name, n, b.len());
                }
                Value::Fixed(b)
            }
            (k, m) => panic!("ee_netmsg: {}::{} is a {:?} member, the game passed {:?}", c.name, f.name, k, m),
        })
        .collect()
}

/// `ExportSize`: the wire size of the message.
pub fn export_size(c: &MsgClass, m: &Outgoing<'_>) -> u32 {
    match codec::encoded_size(c, &values(c, &m.members)) {
        Ok(n) => n as u32,
        Err(e) => panic!("ee_netmsg: {}: {:?}", c.name, e),
    }
}

/// `ExportMessage`: writes the message into `out` (from [`export_size`]); returns the bytes written.
pub fn export(c: &MsgClass, m: &Outgoing<'_>, out: &mut [u8]) -> u32 {
    match codec::encode(c, m.header, &values(c, &m.members), out) {
        Ok(n) => n as u32,
        Err(e) => panic!("ee_netmsg: {}: {:?}", c.name, e),
    }
}

/// Decode trusted fixtures with a diagnostic naming the failing layout.
pub fn import<'a, S: Source + ?Sized>(c: &MsgClass, data: &'a S) -> Imported<'a> {
    try_import(c, data).unwrap_or_else(|e| panic!("ee_netmsg: {}: {:?}", c.name, e))
}

/// Decode a received message. Check counted strings here as the span decoder
/// reads only their length prefix. Callers can then allocate the record once
/// the complete fixed portion and all variable members are available.
pub fn try_import<'a, S: Source + ?Sized>(c: &MsgClass, data: &'a S) -> Result<Imported<'a>, codec::Error> {
    let mut spans: Vec<Span> = Vec::with_capacity(c.fields.len());
    let header = codec::decode(c, data, &mut spans)?;
    let wire = |span: &Span, name| data.bytes(span.offset, span.len, name);
    let members = c
        .fields
        .iter()
        .zip(&spans)
        .map(|(f, span)| {
            Ok(match f.kind {
                Kind::WStr => {
                    data.bytes(span.offset, span.len.checked_add(4).ok_or(codec::Error::Short(f.name))?, f.name)?;
                    Incoming::Str { offset: span.offset, len: span.len }
                }
                Kind::Records8(_) | Kind::Records32(_) => Incoming::Records { offset: span.offset, count: span.count },
                Kind::Inputs => Incoming::Inputs { offset: span.offset, count: span.count },
                Kind::Blob => Incoming::Blob { offset: span.offset, bytes: wire(span, f.name)? },
                _ => Incoming::Fixed(wire(span, f.name)?),
            })
        })
        .collect::<Result<_, codec::Error>>()?;
    Ok(Imported { header, members })
}

/// `NEMPlayerInput::ImportMessage`'s walk: `count` inputs from the count byte on, `build` making each in turn at its
/// offset from the count byte and answering its size (0: none made; `codec::walk_inputs`); returns the offset after
/// the last input built.
pub fn inputs_import(count: u8, mut build: impl FnMut(usize) -> u32) -> u32 {
    codec::walk_inputs(count, |at| match build(at) {
        0 => None,
        n => Some(n as usize),
    }) as u32
}

/// `CompressUnits`: packs `ids` for `owner` into `out` (256 bytes); returns the byte count.
pub fn compress_units(ids: &[u32], owner: u32, out: &mut [u8; 256]) -> u8 {
    units::compress(ids, owner, out)
}

/// `DecompressUnits`: the ids of a buffer (256 bytes, `size` of them used) into `out` (at most `out.len()`); returns
/// the total decoded count.
pub fn decompress_units(buffer: &[u8; 256], size: u8, out: &mut [i32]) -> usize {
    let mut ids = Vec::new();
    units::decompress(buffer, size, &mut ids);
    let n = ids.len().min(out.len());
    out[..n].copy_from_slice(&ids[..n]);
    ids.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message_ids::EngineMessageKind;
    use crate::netmsg::classes;
    use crate::netmsg::engine;

    fn round_trip(c: &MsgClass, m: &Outgoing<'_>) -> Vec<u8> {
        let n = export_size(c, m) as usize;
        let mut out = vec![0u8; n];
        assert_eq!(export(c, m, &mut out) as usize, n);
        out
    }

    #[test]
    fn attack_unit_round_trips() {
        // EEMAttackUnit: selection id, target, queued, convert: 11 bytes
        let c = classes::ATTACK_UNIT;
        assert_eq!(c.fixed_size(), Some(11));
        let target = (-7i32).to_le_bytes();
        let m = Outgoing {
            header: [0, 0x4c, 0xff, 1],
            members: vec![Member::Fixed(&[9]), Member::Fixed(&target), Member::Fixed(&[1]), Member::Fixed(&[0])],
        };
        let out = round_trip(c, &m);
        assert_eq!(out, [0, 0x4c, 0xff, 1, 9, 0xf9, 0xff, 0xff, 0xff, 1, 0]);
        let back = import(c, out.as_slice());
        assert_eq!(back.header, [0, 0x4c, 0xff, 1]);
        assert_eq!(
            back.members,
            [Incoming::Fixed(&[9]), Incoming::Fixed(&target), Incoming::Fixed(&[1]), Incoming::Fixed(&[0])]
        );
    }

    #[test]
    fn a_string_import_reports_where_the_string_is() {
        let c = classes::CHAT;
        assert_eq!(c.fixed_size(), None);
        let m = Outgoing {
            header: [0, 0x93, 0, 0],
            members: vec![Member::Fixed(&[1]), Member::Fixed(&[2]), Member::Str(b"hi")],
        };
        let out = round_trip(c, &m);
        assert_eq!(out.len(), 6 + 2 + 6);
        let back = import(c, out.as_slice());
        assert_eq!(back.members, [Incoming::Fixed(&[1]), Incoming::Fixed(&[2]), Incoming::Str { offset: 6, len: 4 }]);
        assert_eq!(&out[10..12], b"hi");
    }

    #[test]
    fn a_tick_with_inputs_round_trips() {
        let class = &engine::info(EngineMessageKind::CommunicationsTick).class;
        let ct = 0x1234u32.to_le_bytes();
        let a = [0u8, 0x3a, 1, 2];
        let b = [0u8, 0x41, 1, 2, 5];
        let inputs = vec![Input { size: 4, bytes: Some(&a) }, Input { size: 5, bytes: Some(&b) }];
        let m = Outgoing {
            header: [0, 0x26, 0xff, 3],
            members: vec![
                Member::Fixed(&ct),
                Member::Fixed(&[2]),
                Member::Fixed(&[8]),
                Member::Fixed(&[1]),
                Member::Fixed(&[0]),
                Member::Inputs(inputs),
            ],
        };
        // sized alone, the inputs need no bytes
        let sized = Outgoing {
            members: vec![
                Member::Fixed(&ct),
                Member::Fixed(&[2]),
                Member::Fixed(&[8]),
                Member::Fixed(&[1]),
                Member::Fixed(&[0]),
                Member::Inputs(vec![Input { size: 4, bytes: None }, Input { size: 5, bytes: None }]),
            ],
            ..m.clone()
        };
        assert_eq!(export_size(class, &sized), 12 + 1 + 9);
        let out = round_trip(class, &m);
        assert_eq!(&out[..13], &[0, 0x26, 0xff, 3, 0x34, 0x12, 0, 0, 2, 8, 1, 0, 2]);
        assert_eq!(&out[13..], &[0, 0x3a, 1, 2, 0, 0x41, 1, 2, 5]);
        let back = import(class, out.as_slice());
        assert_eq!(back.header, [0, 0x26, 0xff, 3]);
        assert_eq!(back.members[0], Incoming::Fixed(&ct));
        assert_eq!(back.members[5], Incoming::Inputs { offset: 12, count: 2 });
        let mut seen: Vec<u8> = Vec::new();
        let end = inputs_import(out[12], |at| {
            let kind = out[12 + at + 1];
            seen.push(kind);
            match kind {
                0x3a => 4,
                0x41 => 5,
                _ => 0,
            }
        });
        assert_eq!((end, seen.as_slice()), (10, &[0x3a, 0x41][..]));
    }

    #[test]
    fn units_through_the_abi() {
        let ids = [1u32, 0x205];
        let mut buf = [0u8; 256];
        let mut out = [0i32; units::MAX_BUFFER];
        let n = compress_units(&ids, 4, &mut buf);
        assert_eq!(&buf[..n as usize], &[4, 1, 1, 0x41, 2, 5]);
        let k = decompress_units(&buf, n, &mut out);
        assert_eq!(&out[..k], &[0x0400_0001, 0x0400_0205]);
        assert_eq!(compress_units(&[], 0, &mut buf), 2);
    }

    #[test]
    #[should_panic(expected = "is 4 bytes on the wire")]
    fn a_wrong_member_size_stops() {
        let m = Outgoing {
            header: [0, 0x4c, 0, 0],
            members: vec![Member::Fixed(&[0]), Member::Fixed(&[0, 0]), Member::Fixed(&[0]), Member::Fixed(&[0])],
        };
        export_size(classes::ATTACK_UNIT, &m);
    }
}
