//! Rust-owned game messages. The common header, fast selection ID, fixed
//! fields and wide string retain their established offsets for game calls.
//! The codec borrows the fields and variable-length list during export.

use std::ffi::c_void;

use ee_sim::message_ids::EEMessageID;

use crate::app::game_options::EeAppOptionsPlayerFields;

use ee_sim::netmsg::ffi::{ee_netmsg_fixed_size, Incoming, Member, Outgoing, Source};
use ee_sim::netmsg::records::{
    ee_netmsg_record_class, ee_netmsg_record_field, ee_netmsg_record_member, ee_netmsg_record_rules,
    EeNetMsgRecordField, EE_NETMSG_RECORD_FIELD_BLOB, EE_NETMSG_RECORD_FIELD_BOOL, EE_NETMSG_RECORD_FIELD_FLOAT,
    EE_NETMSG_RECORD_FIELD_INTEGER, EE_NETMSG_RECORD_FIELD_LIST, EE_NETMSG_RECORD_FIELD_NONE,
    EE_NETMSG_RECORD_FIELD_RAW, EE_NETMSG_RECORD_FIELD_STRING,
};

use crate::screens::game_actions::{EeScreensGaValue, EE_SCREENS_GA_VALUE_FLOAT, EE_SCREENS_GA_VALUE_POINT};

use super::P;
use crate::lle::nemsg::MessageHeader;

/// EEMRecord::mRecord's size (EE_NETMSG_RECORD_BYTES).
pub(crate) const MR_RECORD_BYTES: usize = 64;

/// The sender lends the list until the message copies its low bytes.
#[derive(Clone, Copy, Debug)]
pub enum Ids<'a> {
    Units(&'a [i32]),
    Upgrades(&'a [u32]),
}

impl Ids<'_> {
    fn append(self, width: usize, out: &mut Vec<u8>) {
        if !(1..=4).contains(&width) {
            verify(false, 115);
            return;
        }
        let mut push = |bytes: [u8; 4]| out.extend_from_slice(&bytes[..width]);
        match self {
            Self::Units(ids) => ids.iter().for_each(|id| push(id.to_le_bytes())),
            Self::Upgrades(ids) => ids.iter().for_each(|id| push(id.to_le_bytes())),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EeGamecppMrValue<'a> {
    pub integer: i64,
    pub floats: [f32; 3],
    pub is_float: bool,
    pub string: *const c_void,
    pub list: Option<Ids<'a>>,
}

fn verify(ok: bool, line: i64) {
    if !ok {
        crate::gamecpp::gameops_direct::verify(0, &[0, line], &[]);
    }
}

fn message_type(m: P) -> u8 {
    crate::lle::nemsg::message_type(m)
}

// EEMRecord's members in place (ee/EEMessage.h; EEMessage.cpp asserts the places): EEMessage's selection id and
// send-when-out flag right after NEMessage's four header bytes, the record at the next pointer boundary (its
// `alignas(8)`), then the string (a `UWideString`, its Rust state's pointer) and the list.
/// `EEMessage::mFastSelectionID`'s offset (then `mCanSendWhenOut`).
pub(crate) const FAST_ID_AT: usize = crate::lle::nemsg::TYPE_AT + 4;
/// `EEMRecord::mRecord`'s offset.
pub(crate) const RECORD_AT: usize = (FAST_ID_AT + 2 + 7) & !7;
/// `EEMRecord::mString`'s offset.
pub(crate) const STRING_AT: usize = RECORD_AT + MR_RECORD_BYTES;

/// Snapshot the message's fixed payload before order logging enters world callbacks.
pub(crate) fn fixed_fields(m: P) -> [u8; ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES] {
    with_record(m, |r| r.record)
}

pub(crate) fn set_fast_id(m: P, value: u8) {
    with_record(m, |r| r.fast_selection_id = value);
}

/// `&m->mString` (a `UWideString`).
pub(crate) fn string(m: P) -> P {
    m + STRING_AT
}

fn with_record<R>(m: P, f: impl FnOnce(&mut EeGamecppMRecord) -> R) -> R {
    f(super::records::at_head_mut(m, 0))
}

pub(crate) fn with_header<R>(m: P, f: impl FnOnce(&mut MessageHeader) -> R) -> R {
    with_record(m, |r| f(&mut r.header))
}

pub(crate) fn can_send_when_out(m: P) -> bool {
    with_record(m, |r| r.can_send_when_out)
}

pub(super) fn with_list<R>(m: P, f: impl FnOnce(&[u8]) -> R) -> R {
    with_record(m, |r| f(&r.list))
}

pub fn list_assign_slice(m: P, bytes: &[u8]) {
    with_record(m, |r| {
        r.list.clear();
        r.list.extend_from_slice(bytes);
    })
}

#[repr(C)]
pub struct EeGamecppMRecord {
    header: MessageHeader,
    pub fast_selection_id: u8,
    pub can_send_when_out: bool,
    padding: [u8; RECORD_AT - FAST_ID_AT - 2],
    record: [u8; MR_RECORD_BYTES],
    pub string: ee_base::ustring::EeUWideStringObj,
    list: Vec<u8>,
}

const _: () = assert!(
    std::mem::align_of::<EeGamecppMRecord>() >= 2
        && std::mem::offset_of!(EeGamecppMRecord, fast_selection_id) == FAST_ID_AT
        && std::mem::offset_of!(EeGamecppMRecord, record) == RECORD_AT
        && std::mem::offset_of!(EeGamecppMRecord, string) == STRING_AT
);

/// The bare record of a type (`EEMessage(type, flag)`: one reference, no slots, the rest zero).
fn alloc_record(kind: u8, can_send_when_out: bool) -> P {
    Box::into_raw(Box::new(EeGamecppMRecord {
        header: MessageHeader::new(kind),
        fast_selection_id: 0,
        can_send_when_out,
        padding: [0; RECORD_AT - FAST_ID_AT - 2],
        record: [0; MR_RECORD_BYTES],
        string: ee_base::ustring::EeUWideStringObj::new(),
        list: Vec::new(),
    })) as P
}

/// Import from the actual received bytes. Allocate only after all spans check out.
pub(super) fn new_record_from(data: &[u8]) -> P {
    let Some(&kind) = data.get(1) else { return 0 };
    let class = ee_netmsg_record_class(kind);
    if class == u32::MAX {
        return 0;
    }
    let Ok(imported) = ee_sim::netmsg::ffi::try_import(class, data) else { return 0 };
    let m = alloc_record(kind, false);
    with_header(m, |h| h.import(imported.header));
    for (i, member) in imported.members.iter().enumerate() {
        // member 0 is the fast selection id, then the record's members
        let f = ee_netmsg_record_field(class, i as u32);
        match *member {
            Incoming::Fixed(wire) if i == 0 => set_fast_id(m, wire[0]),
            Incoming::Fixed(wire) => {
                with_record(m, |r| r.record[f.offset as usize..][..wire.len()].copy_from_slice(wire));
            }
            Incoming::Str { offset, len } => {
                let wire = data.bytes(offset, 4 + len, "string").expect("received string");
                with_record(m, |r| r.string.as_record_mut().unwrap().import_bytes(wire));
            }
            Incoming::Records { offset, count } => {
                let bytes = data.bytes(offset, count * f.size as usize, "list").expect("received list");
                list_assign_slice(m, bytes);
            }
            Incoming::Blob { bytes, .. } => list_assign_slice(m, bytes),
            Incoming::Inputs { .. } => {}
        }
    }
    m
}

/// `delete` of a game record (its last reference): the list, the string and the record freed.
///
/// # Safety
/// `m` is a record [`alloc_record`] made, not used again.
pub fn free_record(m: P) {
    let mut r = super::take_boxed::<EeGamecppMRecord>(m);
    super::wstr::free_wide(&mut r.string);
}

/// The export can borrow record storage only during this call.
pub(crate) fn with_outgoing<R>(m: P, run: impl FnOnce(u32, &Outgoing<'_>) -> R) -> R {
    with_record(m, |r| {
        let class = ee_netmsg_record_class(r.header.message_type);
        let header = r.header.wire();
        let fast = std::slice::from_ref(&r.fast_selection_id);
        let rec = &r.record;
        let mut members = vec![Member::Fixed(fast)];
        let mut n = 1;
        loop {
            let f = ee_netmsg_record_field(class, n);
            if f.kind == EE_NETMSG_RECORD_FIELD_NONE {
                break;
            }
            members.push(match f.kind {
                EE_NETMSG_RECORD_FIELD_STRING => Member::Str(r.string.bytes()),
                EE_NETMSG_RECORD_FIELD_LIST => {
                    let list = &r.list;
                    let whole = list.len() / f.size as usize * f.size as usize;
                    Member::Records { size: f.size, bytes: &list[..whole] }
                }
                EE_NETMSG_RECORD_FIELD_BLOB => Member::Blob(&r.list),
                _ => Member::Fixed(&rec[f.offset as usize..][..f.size as usize]),
            });
            n += 1;
        }
        run(class, &Outgoing { header, members })
    })
}

/// `EEMRecord::Execute` (`framing` 0), `EEMessage::ExecuteSelectionMessage` (1), `ExecuteMessage` (2): the
/// type's body (ee_netmsg bodies.rs) over the record and its list (was EEMessage.cpp's EENetMsgExecute).
pub fn execute(m: P, framing: u8) {
    let (kind, slot, fast) =
        with_record(m, |r| (r.header.message_type, r.header.originating_slot, r.fast_selection_id));
    execute_body(m, |fields, list| {
        ee_sim::netmsg::bodies::ee_netmsg_execute(
            super::msg_host::netmsg_host,
            m as u64,
            kind,
            slot,
            fast,
            fields,
            list,
            framing,
        )
    });
}

/// Callbacks may reenter and edit either the fixed fields or the list. Only
/// commit our local fields if the body itself changed them.
fn execute_body(m: P, run: impl FnOnce(&mut [u8; MR_RECORD_BYTES], &[u8])) {
    let (before, list) = with_record(m, |r| (r.record, r.list.clone()));
    let mut fields = before;
    run(&mut fields, &list);
    if fields != before {
        with_record(m, |r| r.record = fields);
    }
}

/// EEMessage::ExportSize: the class's fixed size, else the codec's size of the members.
pub fn export_size(m: P) -> u32 {
    let class = ee_netmsg_record_class(message_type(m));
    let fixed = ee_netmsg_fixed_size(class);
    if fixed != 0 {
        fixed
    } else {
        with_outgoing(m, ee_sim::netmsg::ffi::export_size)
    }
}

// ---- EEMRecord (p the record as an NEMessage*)

/// Validate the declared member and its complete range before accessing the packed payload.
fn field_range(kind: u8, index: u32, width: usize) -> Option<std::ops::Range<usize>> {
    let field = ee_netmsg_record_member(kind, index);
    let start = field.offset as usize;
    let end = start.checked_add(width)?;
    (field.kind != EE_NETMSG_RECORD_FIELD_NONE && field.size as usize == width && end <= MR_RECORD_BYTES)
        .then_some(start..end)
}

pub(crate) fn field<const N: usize>(m: P, index: u32) -> [u8; N] {
    let Some(range) = field_range(message_type(m), index, N) else {
        verify(false, 143);
        return [0; N];
    };
    let record = fixed_fields(m);
    record[range].try_into().unwrap()
}

pub(crate) fn set_field(m: P, index: u32, bytes: &[u8]) {
    let Some(range) = field_range(message_type(m), index, bytes.len()) else {
        verify(false, 143);
        return;
    };
    with_record(m, |r| r.record[range].copy_from_slice(bytes));
}

pub(crate) fn word(m: P, index: u32) -> u32 {
    u32::from_le_bytes(field(m, index))
}

pub(crate) fn set_rectangle(m: P, rect: ee_base::math::types::GeRectangle) {
    let components = [rect.bottom, rect.left, rect.right, rect.top].map(f32::to_le_bytes);
    set_field(m, 3, components.as_flattened());
}

pub(crate) fn rectangle(m: P) -> ee_base::math::types::GeRectangle {
    let bytes = field::<16>(m, 3);
    let number = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    ee_base::math::types::GeRectangle { bottom: number(0), left: number(4), right: number(8), top: number(12) }
}

/// A sender's value as the member's integer, float and bool (an integer truncated, a float's integer part).
pub fn value_forms(v: &EeGamecppMrValue) -> (i64, f32, bool) {
    let float = if v.is_float { v.floats[0] } else { v.integer as f32 };
    let integer = if v.is_float { v.floats[0] as i64 } else { v.integer };
    let boolean = integer != 0 || (v.is_float && v.floats[0] != 0.0);
    (integer, float, boolean)
}

/// The bytes a fixed member of `kind` and `size` takes from a value (None: the member is not in the record).
pub fn member_bytes(kind: u8, size: usize, v: &EeGamecppMrValue) -> Option<Vec<u8>> {
    let (integer, float, boolean) = value_forms(v);
    match kind {
        EE_NETMSG_RECORD_FIELD_STRING | EE_NETMSG_RECORD_FIELD_LIST | EE_NETMSG_RECORD_FIELD_BLOB => None,
        EE_NETMSG_RECORD_FIELD_RAW => None,
        EE_NETMSG_RECORD_FIELD_INTEGER => Some(integer.to_le_bytes()[..size].to_vec()),
        EE_NETMSG_RECORD_FIELD_BOOL => Some(vec![boolean as u8]),
        EE_NETMSG_RECORD_FIELD_FLOAT => Some(float.to_le_bytes().to_vec()),
        _ => Some(v.floats.iter().flat_map(|x| x.to_le_bytes()).take(size).collect()), // a point or a vector
    }
}

/// `new EEMRecord(kind, {values})` from Rust: the bare record (`EEMRecord(kind)`), then its members in wire order.
pub fn new_record(kind: u8, values: &[EeGamecppMrValue]) -> P {
    let when_out =
        ee_sim::netmsg::records::ee_netmsg_record_flags(kind) & ee_sim::netmsg::records::EE_NETMSG_RECORD_WHEN_OUT != 0;
    let m = alloc_record(kind, when_out);
    verify(ee_netmsg_record_class(kind) != u32::MAX, 98);
    for (i, v) in values.iter().enumerate() {
        let index = i as u32 + 1;
        let f: EeNetMsgRecordField = ee_netmsg_record_member(kind, index);
        verify(f.kind != EE_NETMSG_RECORD_FIELD_NONE, 143);
        match f.kind {
            EE_NETMSG_RECORD_FIELD_STRING => {
                verify(!v.string.is_null(), 111);
                // mString = *v.string
                super::wstr::assign_from(string(m), v.string as P);
            }
            EE_NETMSG_RECORD_FIELD_LIST => {
                if let Some(ids) = v.list {
                    with_record(m, |r| ids.append(f.size as usize, &mut r.list));
                } else {
                    verify(false, 115);
                }
            }
            _ => {
                if let Some(b) = member_bytes(f.kind, f.size as usize, v) {
                    with_record(m, |r| r.record[f.offset as usize..][..b.len()].copy_from_slice(&b));
                }
            }
        }
    }
    m
}

impl<'a> EeGamecppMrValue<'a> {
    pub fn ids(ids: Ids<'a>) -> Self {
        Self { list: Some(ids), ..Self::integer(0) }
    }
    /// An integer value (`EEMRecordValue(T)` of an integral or enum `T`).
    pub fn integer(integer: i64) -> Self {
        EeGamecppMrValue { integer, floats: [0.0; 3], is_float: false, string: std::ptr::null(), list: None }
    }

    /// A string member's value (`EEMRecordValue(const UWideString&)`: `string` a UWideString alive for the call).
    pub fn string(string: P) -> Self {
        EeGamecppMrValue { string: string as *const c_void, ..Self::integer(0) }
    }
}

impl EeGamecppMrValue<'_> {
    /// A float value (`EEMRecordValue(double)`).
    pub fn float(x: f32) -> Self {
        EeGamecppMrValue { floats: [x, 0.0, 0.0], is_float: true, ..Self::integer(0) }
    }
}

/// Copy the options before allocating a message or calling any host code.
pub(crate) fn new_full_options() -> P {
    let o = *super::records::lobby_options();
    let map_type = super::records::lobby_options_ptr() + super::global_objects::OPT_MAP_TYPE;
    let i = |x: i64| EeGamecppMrValue::integer(x);
    let values = [
        i(o.mAllowCustomCivs as i64),
        i(o.mB407 as i64),
        i(o.mCheatCodes as i64),
        i(o.mDifficulty as i32 as i64),
        i(o.mEpochEnd as i64),
        i(o.mGameSpeed as i32 as i64),
        i(o.mLoadType as i32 as i64),
        i(o.mVariant as i32 as i64),
        i(o.mLockSpeed as i64),
        i(o.mLockTeams as i64),
        i(o.mMapSize as i32 as i64),
        i(o.mRecordGames as i64),
        i(o.mResources as i32 as i64),
        i(o.mRevealMap as i64),
        i(o.mEpochStart as i64),
        i(o.mUnitLimit as i32 as i64),
        i(o.mVictory as i64),
        i(o.mWondersForVictory as i32 as i64),
        EeGamecppMrValue::string(map_type),
    ];
    new_record(EEMessageID::kMessageFullGameOptions as u8, &values)
}

/// EENewFullPlayerInformation (was EEMRecord.cpp's, WON lobby/net 43): one lobby slot, whole (the server sends it
/// to the players), the members in wire order; `name` is the slot's mName.
pub(crate) fn new_full_player(p: &EeAppOptionsPlayerFields, name: &[u8]) -> P {
    let name = super::wstr::WStr::from_text(name);
    let i = |x: i64| EeGamecppMrValue::integer(x);
    let values = [
        i(p.mSlot as i64),
        i(p.mType as i64),
        i(p.mLoadedType as i64),
        EeGamecppMrValue::string(name.0),
        EeGamecppMrValue::float(p.mPing),
        i(p.mColor as i64),
        i(p.mTeam as i64),
        i(p.mStartingCitizens as i64),
        i(p.mIsReady as i64),
        i(p.mIsLocal as i64),
        i(p.mB36 as i64),
        i(p.mEngine as i32 as i64),
    ];
    new_record(EEMessageID::kMessageFullPlayerInformation as u8, &values)
}

/// A game action's record value (`EeScreensGaValue`) as the sender's (were EEARust.cpp's EEMRecordValue
/// conversions): a point (`EEMRecordValue(GE2DPoint)`) and a float (`EEMRecordValue(double)`) are float values, an
/// integer an integer.
pub fn ga_value(v: &EeScreensGaValue) -> EeGamecppMrValue<'static> {
    match v.kind {
        EE_SCREENS_GA_VALUE_POINT => {
            EeGamecppMrValue { floats: [v.f[0], v.f[1], 0.0], is_float: true, ..EeGamecppMrValue::integer(0) }
        }
        EE_SCREENS_GA_VALUE_FLOAT => {
            EeGamecppMrValue { floats: [v.f[0], 0.0, 0.0], is_float: true, ..EeGamecppMrValue::integer(0) }
        }
        _ => EeGamecppMrValue::integer(v.i),
    }
}

/// Game action messages carry at most seven fields, in wire order.
#[cfg(not(test))]
pub(crate) fn action_record(kind: u32, values: &[EeScreensGaValue]) -> P {
    let fields: Vec<_> = values.iter().take(7).map(ga_value).collect();
    new_record(kind as u8, &fields)
}

/// GetSendToAllAndWaitMessageID: the type's wait member (false when it has none).
pub fn wait_id(m: P, out: &mut u32) -> bool {
    let rules = ee_netmsg_record_rules(message_type(m));
    if rules.wait_field != 0 {
        *out = word(m, rules.wait_field as u32);
    }
    rules.wait_field != 0
}

/// SetSendToAllAndWaitMessageID: the type's wait member, if it has one.
pub fn set_wait_id(m: P, id: u32) {
    let rules = ee_netmsg_record_rules(message_type(m));
    if rules.wait_field != 0 {
        set_field(m, rules.wait_field as u32, &id.to_le_bytes());
    }
}

/// IsResponse: the type's rule (the response's type, this message's and the response's members equal as int32).
pub fn is_response(m: P, other: P) -> bool {
    let rules = ee_netmsg_record_rules(message_type(m));
    rules.response_type != 0
        && message_type(other) == rules.response_type
        && word(m, rules.response_mine as u32) == word(other, rules.response_theirs as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(integer: i64, floats: [f32; 3], is_float: bool) -> EeGamecppMrValue<'static> {
        EeGamecppMrValue { integer, floats, is_float, string: std::ptr::null(), list: None }
    }

    #[test]
    fn reentrant_execution_preserves_nested_edits_when_the_outer_body_only_reads() {
        let m = alloc_record(EEMessageID::kMessageSelectUnits as u8, false);
        list_assign_slice(m, &[1, 2, 3]);
        execute_body(m, |fields, list| {
            execute_body(m, |nested, _| nested[0] = 9);
            list_assign_slice(m, &[7]);
            assert_eq!(fields[0], 0);
            assert_eq!(list, [1, 2, 3]);
        });
        assert_eq!(fixed_fields(m)[0], 9);
        with_list(m, |list| assert_eq!(list, [7]));
        crate::lle::nemsg::release(m);
    }

    #[test]
    fn selection_message_owns_its_list_across_export_and_import() {
        use crate::lle::nemsg;
        let values = [4, 0, 0, 12].map(EeGamecppMrValue::integer);
        let m = new_record(EEMessageID::kMessageSelectUnits as u8, &values);
        let mut data = [2, 3, 5, 7];
        list_assign_slice(m, &data);
        data.fill(0);
        let mut wire = nemsg::export_msg_bytes(m);
        assert_eq!(wire.len(), export_size(m) as usize);
        nemsg::release(m);
        for n in 0..wire.len() {
            assert_eq!(new_record_from(&wire[..n]), 0);
        }
        let copy = new_record_from(&wire);
        assert_ne!(copy, 0);
        wire.fill(0);
        with_list(copy, |list| assert_eq!(list, [2, 3, 5, 7]));
        nemsg::release(copy);
    }

    #[test]
    fn a_game_action_value_is_a_senders_value() {
        let point = ga_value(&EeScreensGaValue { kind: EE_SCREENS_GA_VALUE_POINT, i: 9, f: [1.5, 2.5] });
        assert_eq!((point.integer, point.is_float, point.floats), (0, true, [1.5, 2.5, 0.0]));
        let float = ga_value(&EeScreensGaValue { kind: EE_SCREENS_GA_VALUE_FLOAT, i: 9, f: [3.0, 4.0] });
        assert_eq!(value_forms(&float), (3, 3.0, true));
        let int = ga_value(&EeScreensGaValue { kind: 0, i: -4, f: [3.0, 4.0] });
        assert_eq!((value_forms(&int), int.is_float), ((-4, -4.0, true), false));
    }

    #[test]
    fn the_value_constructors() {
        let v = EeGamecppMrValue::integer(7);
        assert_eq!(value_forms(&v), (7, 7.0, true));
        assert!(v.string.is_null() && v.list.is_none());
        let w = EeGamecppMrValue::string(0x1000);
        assert_eq!((w.string as usize, w.integer, w.is_float), (0x1000, 0, false));
    }

    #[test]
    fn a_value_converts_as_the_old_constructors_did() {
        assert_eq!(value_forms(&value(-3, [0.0; 3], false)), (-3, -3.0, true));
        assert_eq!(value_forms(&value(0, [2.75, 0.0, 0.0], true)), (2, 2.75, true));
        assert_eq!(value_forms(&value(0, [0.5, 0.0, 0.0], true)), (0, 0.5, true));
        assert_eq!(value_forms(&value(0, [0.0; 3], false)), (0, 0.0, false));
    }

    #[test]
    fn the_members_take_their_low_bytes() {
        let v = value(0x1234_5678, [0.0; 3], false);
        assert_eq!(member_bytes(EE_NETMSG_RECORD_FIELD_INTEGER, 2, &v), Some(vec![0x78, 0x56]));
        assert_eq!(member_bytes(EE_NETMSG_RECORD_FIELD_BOOL, 1, &v), Some(vec![1]));
        assert_eq!(member_bytes(EE_NETMSG_RECORD_FIELD_STRING, 0, &v), None);
        let p = value(0, [1.0, 2.0, 3.0], true);
        assert_eq!(member_bytes(5, 12, &p).map(|b| b.len()), Some(12));
        assert_eq!(member_bytes(EE_NETMSG_RECORD_FIELD_FLOAT, 4, &p), Some(1.0f32.to_le_bytes().to_vec()));
    }

    #[test]
    fn list_ids_keep_their_low_bytes_in_order() {
        let mut bytes = Vec::new();
        Ids::Units(&[-1, 0x12345678]).append(3, &mut bytes);
        Ids::Upgrades(&[0x11223344]).append(2, &mut bytes);
        assert_eq!(bytes, [255, 255, 255, 0x78, 0x56, 0x34, 0x44, 0x33]);
    }

    #[test]
    fn selection_rectangle_round_trips_without_touching_adjacent_fields() {
        use ee_base::math::types::GeRectangle;
        let kind = EEMessageID::kMessageSelectUnits as u8;
        assert!(field_range(kind, 3, 4).is_none());
        let message = new_record(kind, &[4, 0, 0, 12].map(EeGamecppMrValue::integer));
        let rect = GeRectangle { bottom: -1.5, left: 0.5, right: 2.0, top: 17.25 };
        set_rectangle(message, rect);
        let read = rectangle(message);
        assert_eq!([read.bottom, read.left, read.right, read.top], [-1.5, 0.5, 2.0, 17.25]);
        assert_eq!(word(message, 4), 12);
        crate::lle::nemsg::release(message);
    }
}
