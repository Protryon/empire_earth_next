//! Engine messages retain the common reference count and slot header. Rust owns
//! everything after that header. The wire layout comes from ee_sim, independently
//! of the in-memory representation.

use super::nemsg;
use ee_sim::netmsg::ffi::{Incoming, Input, Member, Outgoing};
use ee_sim::netmsg::ne_records::{
    ee_netmsg_ne_field, ee_netmsg_ne_type, EeNetMsgNeField, EE_NETMSG_NE_FIELD_BOOL, EE_NETMSG_NE_FIELD_INPUTS,
    EE_NETMSG_NE_FIELD_INTEGER, EE_NETMSG_NE_FIELD_NONE, EE_NETMSG_NE_FIELD_STRING, EE_NETMSG_NE_NONE,
};

#[repr(C)]
pub struct EeNeRecordObj {
    pub reference_count: u32,
    pub message_type: u8,
    pub for_specific_slot: u8,
    pub originating_slot: u8,
    pub reserved: u8,
    record: Box<[u8]>,
    strings: [ee_base::ustring::EeUWideStringObj; 2],
    player_inputs: Vec<usize>,
}

const _: () = assert!(
    core::mem::offset_of!(EeNeRecordObj, message_type) == super::nemsg::TYPE_AT
        && core::mem::offset_of!(EeNeRecordObj, record) == super::nemsg::RECORD_FIELDS_AT
);

impl EeNeRecordObj {
    fn new(message_type: u8) -> Self {
        let ty = ee_netmsg_ne_type(message_type);
        verify(ty.class_id != u32::MAX, c"theType.class_id != 0xffffffffu");
        Self {
            reference_count: 1,
            message_type,
            for_specific_slot: 0xff,
            originating_slot: 0xff,
            reserved: 0,
            record: vec![0; ty.record_size as usize + 1].into_boxed_slice(),
            strings: Default::default(),
            player_inputs: Vec::new(),
        }
    }
    fn fixed(&mut self, index: u32, size: usize) -> &mut [u8] {
        let f = field(self.message_type, index);
        verify(
            f.kind != EE_NETMSG_NE_FIELD_NONE && f.size as usize == size && size != 0,
            c"theField.kind != EE_NETMSG_NE_FIELD_NONE && theField.size == inSize && inSize != 0",
        );
        &mut self.record[f.offset as usize..][..size]
    }
}

impl Drop for EeNeRecordObj {
    fn drop(&mut self) {
        while let Some(input) = self.player_inputs.pop() {
            nemsg::release(input);
        }
        for text in &mut self.strings {
            // SAFETY: each string was constructed here and is owned until the last reference drops.
            unsafe { text.free() };
        }
    }
}

// Keep the borrow within the synchronous call on the live message handle.
fn with_record<R>(record: usize, f: impl FnOnce(&mut EeNeRecordObj) -> R) -> R {
    f(crate::gamecpp::records::at_head_mut(record, 0))
}

/// # Safety
/// The last reference to a record created here has just been released.
pub(super) unsafe fn free(m: usize) {
    drop(Box::from_raw(m as *mut EeNeRecordObj));
}

/// Build an engine record from a received packet or the remaining part of a tick.
pub fn build(data: &[u8]) -> usize {
    let Some(&t) = data.get(1) else { return 0 };
    let class = ee_netmsg_ne_type(t).class_id;
    if class == u32::MAX {
        verify_at(false, 227, c"\"Undefined message type\" == NULL");
        return 0;
    }
    let Ok(imported) = ee_sim::netmsg::ffi::try_import(class, data) else { return 0 };
    let mut r = Box::new(EeNeRecordObj::new(t));
    [r.reserved, r.message_type, r.for_specific_slot, r.originating_slot] = imported.header;
    for (i, member) in imported.members.iter().enumerate() {
        let f = field(t, i as u32);
        match *member {
            Incoming::Fixed(wire) => {
                r.record[f.offset as usize..][..wire.len()].copy_from_slice(wire);
            }
            Incoming::Str { offset, len } if f.kind == EE_NETMSG_NE_FIELD_STRING => {
                let wire = &data[offset..][..4 + len];
                r.strings[f.offset as usize].as_record_mut().unwrap().import_bytes(wire);
            }
            Incoming::Inputs { offset, count } => {
                let mut rest = &data[offset + 1..];
                for _ in 0..count {
                    // The original walk never advances past an unknown input.
                    // Keep the inputs before it, but reject a truncated header.
                    if rest.len() < 4 {
                        return 0;
                    }
                    if !matches!(rest[1],0x20..=0x3c|0x41..=0xfd) {
                        break;
                    }
                    let input = nemsg::convert_memory(rest);
                    if input == 0 {
                        return 0;
                    }
                    r.player_inputs.push(input);
                    let Some(tail) = rest.get(nemsg::export_size(input) as usize..) else { return 0 };
                    rest = tail;
                }
            }
            _ => {}
        }
    }
    Box::into_raw(r) as usize
}

pub fn new_filled(message_type: u8, values: &[i64], strings: &[&[u8]]) -> usize {
    let mut r = Box::new(EeNeRecordObj::new(message_type));
    fill(&mut r, values, strings);
    Box::into_raw(r) as usize
}

pub fn input_count(record: usize) -> usize {
    with_record(record, |r| r.player_inputs.len())
}
pub fn input_at(record: usize, index: usize) -> usize {
    with_record(record, |r| r.player_inputs[index])
}

/// `kErrorOK`, `kErrorBadPath`, `kErrorBeyondEnd`.
const OK: i32 = 0;
/// (round 8 had 0x10 and 6, kErrorNotReadable and kErrorBusy: tests/net's ne_message_test golden has the original's)
const BAD_PATH: i32 = ee_base::lle_enums::ESError::kErrorBadPath as i32;
const BEYOND_END: i32 = ee_base::lle_enums::ESError::kErrorBeyondEnd as i32;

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

fn fill(r: &mut EeNeRecordObj, values: &[i64], strings: &[&[u8]]) {
    let t = r.message_type;
    let ty = ee_netmsg_ne_type(t);
    let slice = &mut r.record;
    let (mut v, mut s) = (values.iter(), strings.iter());
    let (mut v_left, mut s_left) = (values.len(), strings.len());
    for i in 0..ty.fields {
        let f = field(t, i);
        if f.kind == EE_NETMSG_NE_FIELD_STRING && s_left > 0 {
            s_left -= 1;
            r.strings[f.offset as usize].as_record_mut().unwrap().assign_bytes(s.next().expect("a string"));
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

pub(crate) fn with_field<R>(record: usize, spec: (u32, usize), f: impl FnOnce(&mut [u8]) -> R) -> R {
    with_record(record, |r| f(r.fixed(spec.0, spec.1)))
}

pub(crate) fn integer(record: usize, index: u32, size: usize) -> u64 {
    with_field(record, (index, size), |bytes| {
        let mut out = [0; 8];
        out[..bytes.len()].copy_from_slice(bytes);
        u64::from_le_bytes(out)
    })
}

/// Scalar fields and input counts only. Transfer blocks are copied while the record is live.
pub fn value(record: usize, index: u32) -> usize {
    let f = field(nemsg::message_type(record), index);
    if f.kind == EE_NETMSG_NE_FIELD_INPUTS {
        return input_count(record);
    }
    assert!(f.size <= 8, "block requested as a scalar message field");
    integer(record, index, f.size as usize) as usize
}

pub fn string(record: usize, index: u32) -> usize {
    with_record(record, |r| {
        let f = field(r.message_type, index);
        verify(f.kind == EE_NETMSG_NE_FIELD_STRING, c"theField.kind == EE_NETMSG_NE_FIELD_STRING");
        core::ptr::from_ref(&r.strings[f.offset as usize]) as usize
    })
}

/// `GetSendToAllAndWaitMessageID`: the type's id member, if it has one.
pub fn s2aw_id(record: usize, out: &mut u32) -> bool {
    let ty = ee_netmsg_ne_type(nemsg::message_type(record));
    if ty.s2aw_field == EE_NETMSG_NE_NONE {
        return false;
    }
    *out = get_u32(record, ty.s2aw_field as u32);
    true
}

/// `SetSendToAllAndWaitMessageID`.
pub fn set_s2aw_id(record: usize, id: u32) {
    let ty = ee_netmsg_ne_type(nemsg::message_type(record));
    if ty.s2aw_field != EE_NETMSG_NE_NONE {
        with_field(record, (ty.s2aw_field as u32, 4), |b| b.copy_from_slice(&id.to_le_bytes()));
    }
}

/// `IsResponse`: the type's rule (a tick and the response for its tick, a pause or an unpause and the response with
/// its unique id).
pub fn is_response(record: usize, other: usize) -> bool {
    let ty = ee_netmsg_ne_type(nemsg::message_type(record));
    ty.response_type != 0
        && nemsg::message_type(other) == ty.response_type
        && get_u32(record, ty.response_mine as u32) == get_u32(other, ty.response_theirs as u32)
}

fn get_u32(record: usize, index: u32) -> u32 {
    integer(record, index, 4) as u32
}

pub fn add_player_input(record: usize, input: usize) -> i32 {
    with_record(record, |r| {
        if r.player_inputs.len() >= 255 {
            return BAD_PATH;
        }
        r.player_inputs.push(input);
        OK
    })
}

pub fn player_input(record: usize, index: u32, out: &mut usize) -> i32 {
    with_record(record, |r| match r.player_inputs.get(index as usize) {
        Some(&input) => {
            *out = input;
            OK
        }
        None => BEYOND_END,
    })
}

/// Borrow the record and any nested exports only while the codec is running.
pub(super) fn with_outgoing<R>(record: usize, encode: bool, run: impl FnOnce(u32, &Outgoing<'_>) -> R) -> R {
    with_record(record, |r| {
        let ty = ee_netmsg_ne_type(r.message_type);
        let buffers: Vec<_> =
            if encode { r.player_inputs.iter().map(|&m| nemsg::export_msg_bytes(m)).collect() } else { Vec::new() };
        let mut members = Vec::with_capacity(ty.wire_fields as usize);
        for i in 0..ty.wire_fields {
            let f = field(r.message_type, i);
            members.push(match f.kind {
                EE_NETMSG_NE_FIELD_STRING => Member::Str(r.strings[f.offset as usize].bytes()),
                EE_NETMSG_NE_FIELD_INPUTS => Member::Inputs(
                    r.player_inputs
                        .iter()
                        .enumerate()
                        .map(|(i, &m)| {
                            let bytes = buffers.get(i).map(Vec::as_slice);
                            Input { size: bytes.map_or_else(|| nemsg::export_size(m) as usize, <[u8]>::len), bytes }
                        })
                        .collect(),
                ),
                _ => Member::Fixed(&r.record[f.offset as usize..][..f.size as usize]),
            });
        }
        let header = [r.reserved, r.message_type, r.for_specific_slot, r.originating_slot];
        run(ty.class_id, &Outgoing { header, members })
    })
}

pub fn export_size(record: usize) -> u32 {
    with_outgoing(record, false, ee_sim::netmsg::ffi::export_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_layout_round_trips_with_owned_fields() {
        let mut checked = 0;
        for t in 0x20..=0x3c {
            let ty = ee_netmsg_ne_type(t);
            if ty.class_id == u32::MAX {
                continue;
            }
            let m = new_filled(t, &[], &[]);
            with_record(m, |r| {
                r.for_specific_slot = 3;
                r.originating_slot = 4;
                r.strings[0].as_record_mut().unwrap().assign_bytes(b"version");
                r.strings[1].as_record_mut().unwrap().assign_bytes(b"player");
            });
            if (0..ty.wire_fields).any(|i| field(t, i).kind == EE_NETMSG_NE_FIELD_INPUTS) {
                assert_eq!(add_player_input(m, new_filled(0x22, &[1, 42], &[b"one", b"two"])), OK);
            }
            let wire = nemsg::export_msg_bytes(m);
            assert_eq!(wire.len(), export_size(m) as usize);
            assert_eq!(&wire[..4], &[0, t, 3, 4]);
            nemsg::release(m);
            for len in 0..wire.len() {
                assert_eq!(build(&wire[..len]), 0, "type {t:#x} length {len}");
            }
            let copy = build(&wire);
            assert_ne!(copy, 0);
            assert_eq!(nemsg::export_msg_bytes(copy), wire, "type {t:#x}");
            nemsg::release(copy);
            checked += 1;
        }
        assert_eq!(checked, 28);
    }

    #[test]
    fn unknown_input_preserves_the_preceding_inputs_only() {
        let tick = new_filled(0x26, &[], &[]);
        let mut wire = nemsg::export_msg_bytes(tick);
        nemsg::release(tick);
        *wire.last_mut().unwrap() = 3;
        let known = [0, 0x21, 0xff, 0xff];
        wire.extend_from_slice(&known);
        wire.extend_from_slice(&[0, 0xfe, 0, 0]);
        wire.extend_from_slice(&known);
        let rebuilt = build(&wire);
        assert_ne!(rebuilt, 0);
        assert_eq!(input_count(rebuilt), 1);
        assert_eq!(nemsg::export_msg_bytes(input_at(rebuilt, 0)), known);
        nemsg::release(rebuilt);
    }

    #[test]
    fn transfer_copy_preserves_the_tail_and_rejects_oversize_chunks() {
        let t = ee_net::msgid::NEMessageID::kNetMessageXferMessage as u8;
        let m = new_filled(t, &[], &[]);
        let size = field(t, 2).size as usize;
        nemsg::copy_xfer_block(m, &vec![0x55; size]);
        nemsg::copy_xfer_block(m, &[1, 2, 3, 4]);
        assert!(std::panic::catch_unwind(|| value(m, 2)).is_err());
        let snapshot = nemsg::transfer_data(m);
        assert_eq!(u32::from_le_bytes(snapshot[..4].try_into().unwrap()), 0x04030201);
        assert_eq!(u32::from_le_bytes(snapshot[4..8].try_into().unwrap()), 0x55555555);
        assert!(std::panic::catch_unwind(|| nemsg::copy_xfer_block(m, &vec![1; size + 1])).is_err());
        assert_eq!(nemsg::transfer_data(m), snapshot);
        nemsg::copy_xfer_block(m, &[9]);
        nemsg::release(m);
        assert_eq!(&snapshot[..4], &[1, 2, 3, 4]);
        assert!(snapshot[4..].iter().all(|&b| b == 0x55));
    }

    #[test]
    fn inputs_are_capped_at_255_and_released_with_the_owner() {
        let parent = new_filled(0x26, &[], &[]);
        let input = new_filled(0x22, &[], &[]);
        for _ in 0..255 {
            nemsg::reference(input);
            assert_eq!(add_player_input(parent, input), OK);
        }
        assert_eq!(add_player_input(parent, input), BAD_PATH);
        let mut out = 0;
        assert_eq!(player_input(parent, 254, &mut out), OK);
        assert_eq!(out, input);
        assert_eq!(player_input(parent, 255, &mut out), BEYOND_END);
        nemsg::release(parent);
        assert_eq!(with_record(input, |r| r.reference_count), 1);
        nemsg::release(input);
    }

    #[test]
    fn filling_truncates_integers_and_normalises_bools() {
        // the client connection request (0x22): its fixed members and strings per ne_records.rs
        let t = 0x22u8;
        let ty = ee_netmsg_ne_type(t);
        assert_ne!(ty.class_id, u32::MAX);
        let mut r = EeNeRecordObj::new(t);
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
            assert_eq!(text.bytes(), expected)
        }
    }
}
