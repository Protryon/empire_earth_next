//! An engine message's fields, byte strings and player inputs. Wire layout comes from ee_sim.
use super::nemsg;
use super::nemsg::{MessageHeader, NetMessage};
use ee_sim::message_ids::{EngineMessageKind as Kind, MessageKind};
use ee_sim::netmsg::engine::{field, info, member_count, record_size};
use ee_sim::netmsg::ffi::{Incoming, Input, Member, Outgoing};
use ee_sim::netmsg::records::{FieldKind, RecordField};
use ee_sim::netmsg::schema::MsgClass;

#[derive(Clone)]
pub(crate) struct EngineMessage {
    pub(super) kind: Kind,
    pub(super) header: MessageHeader,
    record: Vec<u8>,
    strings: [Vec<u8>; 2],
    player_inputs: Vec<NetMessage>,
}

fn text(bytes: &[u8]) -> Vec<u8> {
    ee_base::ustring::until_nul(bytes).to_vec()
}

impl EngineMessage {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            header: MessageHeader::new(),
            record: vec![0; record_size(kind) + 1],
            strings: Default::default(),
            player_inputs: Vec::new(),
        }
    }
    /// Where a fixed field's bytes are.
    fn fixed(&self, index: u32, size: usize) -> std::ops::Range<usize> {
        let field = field(self.kind, index);
        let fits = field.is_some_and(|field| field.size == size && size != 0);
        verify(fits, c"theField.kind != EE_NETMSG_NE_FIELD_NONE && theField.size == inSize && inSize != 0");
        let offset = field.map_or(0, |field| field.offset);
        offset..offset + size
    }
}

/// Build an engine message from a received packet or the remaining part of a tick. None: the bytes are no message.
pub fn build(kind: Kind, data: &[u8], recording: Option<&ee_sim::app::capture::Recording>) -> Option<NetMessage> {
    let imported = ee_sim::netmsg::ffi::try_import(&info(kind).class, data).ok()?;
    let mut r = EngineMessage::new(kind);
    r.header = MessageHeader::import(imported.header);
    for (i, member) in imported.members.iter().enumerate() {
        let field = field(kind, i as u32)?;
        match *member {
            Incoming::Fixed(wire) => {
                r.record[field.offset..][..wire.len()].copy_from_slice(wire);
            }
            Incoming::Str { offset, len } if field.kind == FieldKind::Text => {
                r.strings[field.offset] = text(&data[offset + 4..][..len]);
            }
            Incoming::Inputs { offset, count } => {
                let mut rest = &data[offset + 1..];
                for _ in 0..count {
                    // The original walk never advances past an unknown input.
                    // Keep the inputs before it, but reject a truncated header.
                    if rest.len() < 4 {
                        return None;
                    }
                    let Some(input) = MessageKind::from_byte(rest[1]) else { break };
                    // Only the host makes ticks and only a client answers them: neither is ever an input. Each level
                    // would copy all that is inside it.
                    if carries_inputs(input) {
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
fn carries_inputs(kind: MessageKind) -> bool {
    use ee_sim::netmsg::schema::Kind::Inputs;
    let MessageKind::Engine(kind) = kind else { return false };
    info(kind).class.fields.iter().any(|field| field.kind == Inputs)
}

pub fn new_filled(kind: Kind, values: &[i64], strings: &[&[u8]]) -> NetMessage {
    let mut r = EngineMessage::new(kind);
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

fn fill(r: &mut EngineMessage, values: &[i64], strings: &[&[u8]]) {
    let slice = &mut r.record;
    let (mut v, mut s) = (values.iter(), strings.iter());
    let (mut v_left, mut s_left) = (values.len(), strings.len());
    for RecordField { kind, offset, size } in (0..member_count(r.kind)).filter_map(|index| field(r.kind, index)) {
        if kind == FieldKind::Text && s_left > 0 {
            s_left -= 1;
            r.strings[offset] = text(s.next().expect("a string"));
        } else if matches!(kind, FieldKind::Integer | FieldKind::Bool) && v_left > 0 {
            v_left -= 1;
            let mut value = *v.next().expect("a value");
            if kind == FieldKind::Bool {
                value = (value != 0) as i64;
            }
            slice[offset..offset + size].copy_from_slice(&value.to_le_bytes()[..size]);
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
    match field(m.engine().kind, index) {
        Some(RecordField { kind: FieldKind::Inputs, .. }) => input_count(m),
        field => integer(m, index, field.map_or(0, |field| field.size)) as usize,
    }
}

pub fn string(m: &NetMessage, index: u32) -> Vec<u8> {
    let r = m.engine();
    let field = field(r.kind, index);
    verify(field.is_some_and(|field| field.kind == FieldKind::Text), c"theField.kind == EE_NETMSG_NE_FIELD_STRING");
    r.strings[field.map_or(0, |field| field.offset)].clone()
}

/// `GetSendToAllAndWaitMessageID`: the type's id member, if it has one.
pub fn s2aw_id(m: &NetMessage) -> Option<u32> {
    info(m.engine().kind).wait_field.map(|field| get_u32(m, field))
}

/// `SetSendToAllAndWaitMessageID`.
pub fn set_s2aw_id(m: &mut NetMessage, id: u32) {
    if let Some(field) = info(m.engine().kind).wait_field {
        let r = m.engine_mut();
        let place = r.fixed(field, 4);
        r.record[place].copy_from_slice(&id.to_le_bytes());
    }
}

/// `IsResponse`: the type's rule (a tick and the response for its tick, a pause or an unpause and the response with
/// its unique id).
pub fn is_response(m: &NetMessage, other: &NetMessage) -> bool {
    info(m.engine().kind).response.is_some_and(|response| {
        nemsg::message_type(other) == response.kind.into()
            && get_u32(m, response.mine) == get_u32(other, response.theirs)
    })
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
pub(super) fn with_outgoing<R>(m: &NetMessage, encode: bool, run: impl FnOnce(&MsgClass, &Outgoing<'_>) -> R) -> R {
    let &EngineMessage { kind, ref header, ref record, ref strings, ref player_inputs } = m.engine();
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

    let class = &info(kind).class;
    let on_wire = (0..class.fields.len() as u32).filter_map(|index| field(kind, index));
    let members = on_wire
        .map(|field| match field.kind {
            FieldKind::Text => Member::Str(&strings[field.offset]),
            FieldKind::Inputs => Member::Inputs(
                buffers.iter().map(|(size, bytes)| Input { size: *size, bytes: bytes.as_deref() }).collect(),
            ),
            _ => Member::Fixed(&record[field.offset..][..field.size]),
        })
        .collect();
    run(class, &Outgoing { header: header.wire(kind.into()), members })
}

pub fn export_size(m: &NetMessage) -> u32 {
    with_outgoing(m, false, ee_sim::netmsg::ffi::export_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn received(data: &[u8]) -> Option<NetMessage> {
        nemsg::convert_memory(data, None)
    }

    #[test]
    fn request_strings_outlive_their_input_and_are_bounded_by_the_first_nul() {
        let name = b"Ren\xc3\xa9\0junk".to_vec();
        let request = new_filled(Kind::ClientConnectionRequest, &[1, 0xfeed_beef], &[b"v1", &name]);
        drop(name);
        let copy = received(&nemsg::export_msg_bytes(&request)).expect("a message");
        let (version, held) = (string(&request, 1), request.watch());
        drop(request);
        assert!(!held());
        assert_eq!(version, b"v1");
        assert_eq!(string(&copy, 2), b"Ren\xc3\xa9");
        assert_eq!(value(&copy, 3), 0xfeed_beef);
    }

    #[test]
    fn nested_ticks_end_with_their_last_holder() {
        let mut outer = new_filled(Kind::CommunicationsTick, &[], &[]);
        let mut inner = new_filled(Kind::CommunicationsTick, &[], &[]);
        let request = new_filled(Kind::ClientConnectionRequest, &[0, 7], &[b"1", b"A"]);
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
        for kind in Kind::ALL {
            let mut m = new_filled(kind, &[], &[]);
            let r = m.engine_mut();
            r.header.for_specific_slot = 3;
            r.header.originating_slot = 4;
            r.strings = [b"version".to_vec(), b"player".to_vec()];
            if carries_inputs(kind.into()) {
                assert!(add_player_input(
                    &mut m,
                    &new_filled(Kind::ClientConnectionRequest, &[1, 42], &[b"one", b"two"])
                ));
            }
            let wire = nemsg::export_msg_bytes(&m);
            assert_eq!(wire.len(), export_size(&m) as usize);
            assert_eq!(&wire[..4], &[0, kind.byte(), 3, 4]);
            for len in 0..wire.len() {
                assert!(received(&wire[..len]).is_none(), "{kind:?} length {len}");
            }
            let copy = received(&wire).expect("a message");
            assert_eq!(nemsg::export_msg_bytes(&copy), wire, "{kind:?}");
        }
    }

    #[test]
    fn a_received_type_that_names_no_message_is_dropped() {
        for byte in 0..=u8::MAX {
            if received(&[0, byte, 0, 0]).is_some() {
                assert!(MessageKind::from_byte(byte).is_some(), "type {byte:#x}");
            }
        }
        // one unassigned byte in each range
        for byte in [0x2c, 0xc2] {
            assert_eq!(MessageKind::from_byte(byte), None, "type {byte:#x}");
            assert!(received(&[0, byte, 0xff, 0xff, 0, 0, 0, 0, 0]).is_none());
        }
    }

    #[test]
    fn unknown_input_preserves_the_preceding_inputs_only() {
        // outside both factories' ranges, and unassigned inside each
        for unknown in [0xfe, 0x2c, 0xc2] {
            keeps_the_input_before(unknown);
        }
    }

    /// A cinematic ended with Escape ends on every machine, and the orders after it in the same tick arrive.
    #[test]
    fn the_end_of_a_cinematic_travels_in_a_tick_with_the_orders_after_it() {
        use ee_sim::message_ids::GameMessageKind::{EndCinematic, GameSpeed};
        let mut tick = new_filled(Kind::CommunicationsTick, &[], &[]);
        for kind in [EndCinematic, GameSpeed] {
            assert!(add_player_input(&mut tick, &crate::gamecpp::mrecord::new_record(kind, &[])));
        }
        let wire = nemsg::export_msg_bytes(&tick);
        let arrived = received(&wire).expect("a tick");
        let kinds: Vec<_> = (0..input_count(&arrived)).map(|i| nemsg::message_type(input_at(&arrived, i))).collect();
        assert_eq!(kinds, [EndCinematic, GameSpeed].map(MessageKind::from));
        assert_eq!(nemsg::export_msg_bytes(&arrived), wire);
    }

    #[test]
    fn a_received_tick_inside_a_tick_is_refused() {
        let ticks = [Kind::CommunicationsTick, Kind::CommunicationsTickResponse];
        assert!(Kind::ALL.into_iter().filter(|&kind| carries_inputs(kind.into())).eq(ticks));
        for outer in ticks {
            for inner in ticks {
                let mut tick = new_filled(outer, &[], &[]);
                assert!(add_player_input(&mut tick, &new_filled(inner, &[], &[])));
                assert!(received(&nemsg::export_msg_bytes(&tick)).is_none(), "{inner:?} in {outer:?}");
            }
        }
    }

    fn keeps_the_input_before(unknown: u8) {
        let mut wire = nemsg::export_msg_bytes(&new_filled(Kind::CommunicationsTick, &[], &[]));
        *wire.last_mut().unwrap() = 3;
        let known = [0, 0x21, 0xff, 0xff];
        wire.extend_from_slice(&known);
        wire.extend_from_slice(&[0, unknown, 0, 0]);
        wire.extend_from_slice(&known);
        let rebuilt = received(&wire).expect("a tick");
        assert_eq!(input_count(&rebuilt), 1);
        assert_eq!(nemsg::export_msg_bytes(input_at(&rebuilt, 0)), known);
    }

    #[test]
    fn inputs_are_capped_at_255_and_end_with_the_owner() {
        let mut parent = new_filled(Kind::CommunicationsTick, &[], &[]);
        let input = new_filled(Kind::ClientConnectionRequest, &[], &[]);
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
        let kind = Kind::ClientConnectionRequest;
        let mut r = EngineMessage::new(kind);
        let fields: Vec<_> = (0..member_count(kind)).filter_map(|index| field(kind, index)).collect();
        let numbers: Vec<_> =
            fields.iter().filter(|field| matches!(field.kind, FieldKind::Integer | FieldKind::Bool)).collect();
        let ints: Vec<i64> = (0..numbers.len() as i64).map(|i| 0x1_0000_0002 + i).collect();
        let texts = fields.iter().filter(|field| field.kind == FieldKind::Text).count();
        let strings = &[b"a".as_slice(), b"b".as_slice()][..texts];
        fill(&mut r, &ints, strings);
        for (field, int) in numbers.into_iter().zip(ints) {
            let bytes = &r.record[field.offset..field.offset + field.size];
            match field.kind {
                FieldKind::Bool => assert_eq!(bytes, [1]),
                _ => assert_eq!(bytes, &int.to_le_bytes()[..field.size]),
            }
        }
        for (text, expected) in r.strings.iter().zip(strings) {
            assert_eq!(text, expected)
        }
    }
}
