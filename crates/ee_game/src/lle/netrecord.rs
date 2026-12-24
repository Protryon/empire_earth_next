//! An engine message's fields, byte strings and player inputs. Wire layout comes from ee_sim.
use super::nemsg;
use super::nemsg::{MessageHeader, NetMessage};
use ee_sim::netmsg::ffi::{Incoming, Input, Member, Outgoing};
use ee_sim::netmsg::ne_records::{
    ee_netmsg_ne_field, ee_netmsg_ne_type, EeNetMsgNeField, EE_NETMSG_NE_FIELD_BOOL, EE_NETMSG_NE_FIELD_INPUTS,
    EE_NETMSG_NE_FIELD_INTEGER, EE_NETMSG_NE_FIELD_NONE, EE_NETMSG_NE_FIELD_STRING, EE_NETMSG_NE_NONE,
};

#[derive(Clone)]
pub(crate) struct EngineMessage {
    pub(super) header: MessageHeader,
    record: Vec<u8>,
    strings: [Vec<u8>; 2],
    player_inputs: Vec<NetMessage>,
}

fn text(bytes: &[u8]) -> Vec<u8> {
    ee_base::ustring::until_nul(bytes).to_vec()
}

impl EngineMessage {
    fn new(message_type: u8) -> Self {
        let ty = ee_netmsg_ne_type(message_type);
        verify(ty.class_id != u32::MAX, c"theType.class_id != 0xffffffffu");
        Self {
            header: MessageHeader::new(message_type),
            record: vec![0; ty.record_size as usize + 1],
            strings: Default::default(),
            player_inputs: Vec::new(),
        }
    }
    /// Where a fixed field's bytes are.
    fn fixed(&self, index: u32, size: usize) -> std::ops::Range<usize> {
        let f = field(self.header.message_type, index);
        verify(
            f.kind != EE_NETMSG_NE_FIELD_NONE && f.size as usize == size && size != 0,
            c"theField.kind != EE_NETMSG_NE_FIELD_NONE && theField.size == inSize && inSize != 0",
        );
        f.offset as usize..f.offset as usize + size
    }
}

/// Build an engine message from a received packet or the remaining part of a tick. None: the bytes are no message.
pub fn build(data: &[u8], recording: Option<&ee_sim::app::capture::Recording>) -> Option<NetMessage> {
    let &t = data.get(1)?;
    let class = ee_netmsg_ne_type(t).class_id;
    // The type byte is the sender's: a type that names no message is dropped, not a fault in this process.
    if class == u32::MAX {
        return None;
    }
    let imported = ee_sim::netmsg::ffi::try_import(class, data).ok()?;
    let mut r = EngineMessage::new(t);
    r.header.import(imported.header);
    for (i, member) in imported.members.iter().enumerate() {
        let f = field(t, i as u32);
        match *member {
            Incoming::Fixed(wire) => {
                r.record[f.offset as usize..][..wire.len()].copy_from_slice(wire);
            }
            Incoming::Str { offset, len } if f.kind == EE_NETMSG_NE_FIELD_STRING => {
                r.strings[f.offset as usize] = text(&data[offset + 4..][..len]);
            }
            Incoming::Inputs { offset, count } => {
                let mut rest = &data[offset + 1..];
                for _ in 0..count {
                    // The original walk never advances past an unknown input.
                    // Keep the inputs before it, but reject a truncated header.
                    if rest.len() < 4 {
                        return None;
                    }
                    if !nemsg::is_defined(rest[1]) {
                        break;
                    }
                    // Only the host makes ticks and only a client answers them: neither is ever an input. Each level
                    // would copy all that is inside it.
                    if carries_inputs(rest[1]) {
                        return None;
                    }
                    let input = nemsg::convert_memory(rest, recording)?;
                    rest = rest.get(nemsg::export_size(&input) as usize..)?;
                    r.player_inputs.push(input);
                }
            }
            _ => {}
        }
    }
    Some(r.into())
}

/// Whether a message is a list of other messages: the communications tick and its response.
fn carries_inputs(t: u8) -> bool {
    matches!(t, 0x20..=0x3a)
        && (0..ee_netmsg_ne_type(t).wire_fields).any(|i| field(t, i).kind == EE_NETMSG_NE_FIELD_INPUTS)
}

pub fn new_filled(message_type: u8, values: &[i64], strings: &[&[u8]]) -> NetMessage {
    let mut r = EngineMessage::new(message_type);
    fill(&mut r, values, strings);
    r.into()
}

pub fn input_count(m: &NetMessage) -> usize {
    m.engine().player_inputs.len()
}
pub fn input_at(m: &NetMessage, index: usize) -> &NetMessage {
    &m.engine().player_inputs[index]
}

/// The verifies' file (the original's `__FILE__`).
#[cfg(not(test))]
const NEMESSAGE_CPP: &core::ffi::CStr = c"C:\\EEX\\Low-Level Engine\\Network Engine\\NEMessage.cpp";

/// `ESVERIFY_AT` of NEMessage.cpp (no line: the owner dropped line-number parity).
fn verify(ok: bool, expression: &core::ffi::CStr) {
    verify_at(ok, 0, expression)
}

/// `ESVERIFY_AT` of NEMessage.cpp at the original's line (tests/net's golden_message.txt traces the factory's).
pub(crate) fn verify_at(ok: bool, line: u32, expression: &core::ffi::CStr) {
    if ok {
        return;
    }
    #[cfg(not(test))]
    ee_base::error::verify_bytes(NEMESSAGE_CPP.to_bytes(), line, expression.to_bytes());
    #[cfg(test)]
    panic!("verify: {expression:?} {line}");
}

fn field(t: u8, i: u32) -> EeNetMsgNeField {
    ee_netmsg_ne_field(t, i)
}

fn fill(r: &mut EngineMessage, values: &[i64], strings: &[&[u8]]) {
    let t = r.header.message_type;
    let ty = ee_netmsg_ne_type(t);
    let slice = &mut r.record;
    let (mut v, mut s) = (values.iter(), strings.iter());
    let (mut v_left, mut s_left) = (values.len(), strings.len());
    for i in 0..ty.fields {
        let f = field(t, i);
        if f.kind == EE_NETMSG_NE_FIELD_STRING && s_left > 0 {
            s_left -= 1;
            r.strings[f.offset as usize] = text(s.next().expect("a string"));
        } else if (f.kind == EE_NETMSG_NE_FIELD_INTEGER || f.kind == EE_NETMSG_NE_FIELD_BOOL) && v_left > 0 {
            v_left -= 1;
            let mut value = *v.next().expect("a value");
            if f.kind == EE_NETMSG_NE_FIELD_BOOL {
                value = (value != 0) as i64;
            }
            let le = value.to_le_bytes();
            let off = f.offset as usize;
            let sz = f.size as usize;
            slice[off..off + sz].copy_from_slice(&le[..sz]);
        }
    }
    verify(v_left == 0 && s_left == 0, c"inValue == inValuesEnd && inString == inStringsEnd");
}

/// A fixed field's bytes.
pub(crate) fn fixed(m: &NetMessage, index: u32, size: usize) -> &[u8] {
    let r = m.engine();
    &r.record[r.fixed(index, size)]
}

pub(crate) fn integer(m: &NetMessage, index: u32, size: usize) -> u64 {
    let bytes = fixed(m, index, size);
    let mut out = [0; 8];
    out[..bytes.len()].copy_from_slice(bytes);
    u64::from_le_bytes(out)
}

/// Scalar fields and input counts only.
pub fn value(m: &NetMessage, index: u32) -> usize {
    let f = field(nemsg::message_type(m), index);
    if f.kind == EE_NETMSG_NE_FIELD_INPUTS {
        return input_count(m);
    }
    integer(m, index, f.size as usize) as usize
}

pub fn string(m: &NetMessage, index: u32) -> Vec<u8> {
    let r = m.engine();
    let f = field(r.header.message_type, index);
    verify(f.kind == EE_NETMSG_NE_FIELD_STRING, c"theField.kind == EE_NETMSG_NE_FIELD_STRING");
    r.strings[f.offset as usize].clone()
}

/// `GetSendToAllAndWaitMessageID`: the type's id member, if it has one.
pub fn s2aw_id(m: &NetMessage) -> Option<u32> {
    let ty = ee_netmsg_ne_type(nemsg::message_type(m));
    (ty.s2aw_field != EE_NETMSG_NE_NONE).then(|| get_u32(m, ty.s2aw_field as u32))
}

/// `SetSendToAllAndWaitMessageID`.
pub fn set_s2aw_id(m: &mut NetMessage, id: u32) {
    let ty = ee_netmsg_ne_type(nemsg::message_type(m));
    if ty.s2aw_field != EE_NETMSG_NE_NONE {
        let r = m.engine_mut();
        let place = r.fixed(ty.s2aw_field as u32, 4);
        r.record[place].copy_from_slice(&id.to_le_bytes());
    }
}

/// `IsResponse`: the type's rule (a tick and the response for its tick, a pause or an unpause and the response with
/// its unique id).
pub fn is_response(m: &NetMessage, other: &NetMessage) -> bool {
    let ty = ee_netmsg_ne_type(nemsg::message_type(m));
    ty.response_type != 0
        && nemsg::message_type(other) == ty.response_type
        && get_u32(m, ty.response_mine as u32) == get_u32(other, ty.response_theirs as u32)
}

fn get_u32(m: &NetMessage, index: u32) -> u32 {
    integer(m, index, 4) as u32
}

/// `AddPlayerInput`: whether it had room; then it holds the input too.
pub fn add_player_input(m: &mut NetMessage, input: &NetMessage) -> bool {
    let inputs = &mut m.engine_mut().player_inputs;
    let room = inputs.len() < 255;
    if room {
        inputs.push(input.clone());
    }
    room
}

/// `GetPlayerInput(index)`.
pub fn player_input(m: &NetMessage, index: u32) -> Option<NetMessage> {
    m.engine().player_inputs.get(index as usize).cloned()
}

/// The members to export, with the inputs' own exports or, not encoding, only their sizes.
pub(super) fn with_outgoing<R>(m: &NetMessage, encode: bool, run: impl FnOnce(u32, &Outgoing<'_>) -> R) -> R {
    let EngineMessage { header, record, strings, player_inputs } = m.engine();
    let buffers: Vec<_> = player_inputs
        .iter()
        .map(|input| {
            if encode {
                let bytes = nemsg::export_msg_bytes(input);
                (bytes.len(), Some(bytes))
            } else {
                (nemsg::export_size(input) as usize, None)
            }
        })
        .collect();

    let ty = ee_netmsg_ne_type(header.message_type);
    let mut members = Vec::with_capacity(ty.wire_fields as usize);
    for i in 0..ty.wire_fields {
        let f = field(header.message_type, i);
        members.push(match f.kind {
            EE_NETMSG_NE_FIELD_STRING => Member::Str(&strings[f.offset as usize]),
            EE_NETMSG_NE_FIELD_INPUTS => Member::Inputs(
                buffers.iter().map(|(size, bytes)| Input { size: *size, bytes: bytes.as_deref() }).collect(),
            ),
            _ => Member::Fixed(&record[f.offset as usize..][..f.size as usize]),
        });
    }
    let header = header.wire();
    run(ty.class_id, &Outgoing { header, members })
}

pub fn export_size(m: &NetMessage) -> u32 {
    with_outgoing(m, false, ee_sim::netmsg::ffi::export_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_strings_outlive_their_input_and_are_bounded_by_the_first_nul() {
        let name = b"Ren\xc3\xa9\0junk".to_vec();
        let request = new_filled(0x22, &[1, 0xfeed_beef], &[b"v1", &name]);
        drop(name);
        let copy = build(&nemsg::export_msg_bytes(&request), None).expect("a message");
        let (version, held) = (string(&request, 1), request.watch());
        drop(request);
        assert!(!held());
        assert_eq!(version, b"v1");
        assert_eq!(string(&copy, 2), b"Ren\xc3\xa9");
        assert_eq!(value(&copy, 3), 0xfeed_beef);
    }

    #[test]
    fn nested_ticks_end_with_their_last_holder() {
        let mut outer = new_filled(0x26, &[], &[]);
        let mut inner = new_filled(0x26, &[], &[]);
        let request = new_filled(0x22, &[0, 7], &[b"1", b"A"]);
        assert!(add_player_input(&mut inner, &request));
        assert!(add_player_input(&mut outer, &inner));
        let held = [request.watch(), inner.watch(), outer.watch()];
        drop((request, inner));
        let wire = nemsg::export_msg_bytes(&outer);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let outer = outer.clone();
                let wire = &wire;
                scope.spawn(move || assert_eq!(nemsg::export_msg_bytes(&outer), *wire));
            }
        });
        assert_eq!(export_size(&outer) as usize, wire.len());
        assert!(held.iter().all(|held| held()));
        drop(outer);
        assert!(held.iter().all(|held| !held()));
    }

    #[test]
    fn every_engine_layout_round_trips_with_owned_fields() {
        let mut checked = 0;
        for t in 0x20..=0x3a {
            let ty = ee_netmsg_ne_type(t);
            if ty.class_id == u32::MAX {
                continue;
            }
            let mut m = new_filled(t, &[], &[]);
            let r = m.engine_mut();
            r.header.for_specific_slot = 3;
            r.header.originating_slot = 4;
            r.strings = [b"version".to_vec(), b"player".to_vec()];
            if carries_inputs(t) {
                assert!(add_player_input(&mut m, &new_filled(0x22, &[1, 42], &[b"one", b"two"])));
            }
            let wire = nemsg::export_msg_bytes(&m);
            assert_eq!(wire.len(), export_size(&m) as usize);
            assert_eq!(&wire[..4], &[0, t, 3, 4]);
            for len in 0..wire.len() {
                assert!(build(&wire[..len], None).is_none(), "type {t:#x} length {len}");
            }
            let copy = build(&wire, None).expect("a message");
            assert_eq!(nemsg::export_msg_bytes(&copy), wire, "type {t:#x}");
            checked += 1;
        }
        assert_eq!(checked, 26);
    }

    #[test]
    fn a_received_type_that_names_no_message_is_dropped() {
        for kind in 0..=u8::MAX {
            if nemsg::convert_memory(&[0, kind, 0, 0], None).is_some() {
                assert!(nemsg::is_defined(kind), "type {kind:#x}");
            }
        }
        // one unassigned type in each factory's range
        for kind in [0x2c, 0xc2] {
            assert!(!nemsg::is_defined(kind), "type {kind:#x}");
            assert!(nemsg::convert_memory(&[0, kind], None).is_none());
        }
    }

    #[test]
    fn unknown_input_preserves_the_preceding_inputs_only() {
        // outside both factories' ranges, and unassigned inside each
        for unknown in [0xfe, 0x2c, 0xc2] {
            keeps_the_input_before(unknown);
        }
    }

    #[test]
    fn a_received_tick_inside_a_tick_is_refused() {
        assert!((0..=u8::MAX).filter(|&t| carries_inputs(t)).eq([0x26, 0x27]));
        for outer in [0x26, 0x27] {
            for inner in [0x26, 0x27] {
                let mut tick = new_filled(outer, &[], &[]);
                assert!(add_player_input(&mut tick, &new_filled(inner, &[], &[])));
                assert!(build(&nemsg::export_msg_bytes(&tick), None).is_none(), "{inner:#x} in {outer:#x}");
            }
        }
    }

    fn keeps_the_input_before(unknown: u8) {
        let mut wire = nemsg::export_msg_bytes(&new_filled(0x26, &[], &[]));
        *wire.last_mut().unwrap() = 3;
        let known = [0, 0x21, 0xff, 0xff];
        wire.extend_from_slice(&known);
        wire.extend_from_slice(&[0, unknown, 0, 0]);
        wire.extend_from_slice(&known);
        let rebuilt = build(&wire, None).expect("a tick");
        assert_eq!(input_count(&rebuilt), 1);
        assert_eq!(nemsg::export_msg_bytes(input_at(&rebuilt, 0)), known);
    }

    #[test]
    fn inputs_are_capped_at_255_and_end_with_the_owner() {
        let mut parent = new_filled(0x26, &[], &[]);
        let input = new_filled(0x22, &[], &[]);
        for _ in 0..255 {
            assert!(add_player_input(&mut parent, &input));
        }
        assert!(!add_player_input(&mut parent, &input));
        assert_eq!(input.holders(), 256);
        assert!(player_input(&parent, 254).is_some_and(|last| last.is_same(&input)));
        assert!(player_input(&parent, 255).is_none());
        drop(parent);
        assert_eq!(input.holders(), 1);
    }

    #[test]
    fn filling_truncates_integers_and_normalises_bools() {
        // the client connection request (0x22): its fixed members and strings per ne_records.rs
        let t = 0x22u8;
        let ty = ee_netmsg_ne_type(t);
        assert_ne!(ty.class_id, u32::MAX);
        let mut r = EngineMessage::new(t);
        let ints: Vec<i64> = (0..ty.fields)
            .filter(|&i| matches!(field(t, i).kind, EE_NETMSG_NE_FIELD_INTEGER | EE_NETMSG_NE_FIELD_BOOL))
            .map(|i| 0x1_0000_0000 + i as i64 + 2)
            .collect();
        let names = [b"a".as_slice(), b"b".as_slice()];
        let strings: Vec<&[u8]> = (0..ty.fields)
            .filter(|&i| field(t, i).kind == EE_NETMSG_NE_FIELD_STRING)
            .enumerate()
            .map(|(k, _)| names[k])
            .collect();
        fill(&mut r, &ints, &strings);
        let record = &r.record;
        let mut k = 0;
        for i in 0..ty.fields {
            let f = field(t, i);
            match f.kind {
                EE_NETMSG_NE_FIELD_BOOL => {
                    assert_eq!(record[f.offset as usize], 1);
                    k += 1;
                }
                EE_NETMSG_NE_FIELD_INTEGER => {
                    let mut v = [0u8; 8];
                    v[..f.size as usize].copy_from_slice(&record[f.offset as usize..(f.offset + f.size) as usize]);
                    let mask = if f.size >= 8 { u64::MAX } else { (1u64 << (8 * f.size)) - 1 };
                    assert_eq!(u64::from_le_bytes(v), (ints[k] as u64) & mask);
                    k += 1;
                }
                _ => {}
            }
        }
        for (text, expected) in r.strings.iter().zip(strings) {
            assert_eq!(text, expected)
        }
    }
}
