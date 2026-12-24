//! A game message's fields, string and list, and what the codec and the bodies read of them.
use ee_sim::message_ids::EEMessageID;

use crate::app::game_options::EeAppOptionsPlayerFields;

use ee_sim::netmsg::classes::CLASSES;
use ee_sim::netmsg::ffi::{ee_netmsg_fixed_size, Incoming, Member, Outgoing, Source};
use ee_sim::netmsg::records::{
    ee_netmsg_record_class, ee_netmsg_record_field, ee_netmsg_record_member, ee_netmsg_record_rules,
    EeNetMsgRecordField, NumericValue, EE_NETMSG_RECORD_FIELD_BLOB, EE_NETMSG_RECORD_FIELD_LIST,
    EE_NETMSG_RECORD_FIELD_NONE, EE_NETMSG_RECORD_FIELD_STRING,
};

use crate::commands::game_actions::ActionValue;

use crate::lle::nemsg::{message_type, MessageHeader, NetMessage};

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
    pub string: Option<&'a [u8]>,
    pub list: Option<Ids<'a>>,
}

fn verify(ok: bool, line: i64) {
    if !ok {
        crate::gamecpp::gameops_direct::verify(false, line);
    }
}

#[derive(Clone)]
pub(crate) struct GameMessage {
    pub(crate) header: MessageHeader,
    fast_selection_id: u8,
    can_send_when_out: bool,
    record: [u8; MR_RECORD_BYTES],
    string: Vec<u8>,
    list: Vec<u8>,
}

impl GameMessage {
    fn new(kind: u8, can_send_when_out: bool) -> Self {
        Self {
            header: MessageHeader::new(kind),
            fast_selection_id: 0,
            can_send_when_out,
            record: [0; MR_RECORD_BYTES],
            string: Vec::new(),
            list: Vec::new(),
        }
    }

    fn assign_text(&mut self, bytes: &[u8]) {
        self.string = ee_base::ustring::until_nul(bytes).to_vec();
    }
}

/// The message's fixed payload.
pub(crate) fn fixed_fields(m: &NetMessage) -> [u8; ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES] {
    m.game().record
}

/// The same local fields as execute_body's, including strings stored outside the fixed record and independent of its
/// list.
pub(crate) struct TapeFields<'a> {
    pub slot: u8,
    pub fast: u8,
    pub fields: &'a [u8; MR_RECORD_BYTES],
    pub list: &'a [u8],
    pub text: Option<&'a [u8]>,
}

pub(crate) fn tape_fields(m: &NetMessage) -> TapeFields<'_> {
    let r = m.game();
    let class = &CLASSES[ee_netmsg_record_class(r.header.message_type) as usize];
    let has_text = class.fields.iter().any(|f| f.kind == ee_sim::netmsg::schema::Kind::WStr);
    TapeFields {
        slot: r.header.originating_slot,
        fast: r.fast_selection_id,
        fields: &r.record,
        list: &r.list,
        text: has_text.then_some(&*r.string),
    }
}

pub(crate) fn set_fast_id(m: &mut NetMessage, value: u8) {
    m.game_mut().fast_selection_id = value;
}

pub(crate) fn string(m: &NetMessage) -> &[u8] {
    &m.game().string
}

pub(crate) fn can_send_when_out(m: &NetMessage) -> bool {
    m.game().can_send_when_out
}

pub(super) fn list(m: &NetMessage) -> &[u8] {
    &m.game().list
}

pub fn list_assign_slice(m: &mut NetMessage, bytes: &[u8]) {
    m.game_mut().list = bytes.to_vec();
}

/// Import from the actual received bytes. Allocate only after all spans check out.
pub(super) fn new_record_from(data: &[u8]) -> Option<NetMessage> {
    let &kind = data.get(1)?;
    let class = ee_netmsg_record_class(kind);
    if class == u32::MAX {
        return None;
    }
    let imported = ee_sim::netmsg::ffi::try_import(class, data).ok()?;
    let mut r = GameMessage::new(kind, false);
    r.header.import(imported.header);
    for (i, member) in imported.members.iter().enumerate() {
        // member 0 is the fast selection id, then the record's members
        let f = ee_netmsg_record_field(class, i as u32);
        match *member {
            Incoming::Fixed(wire) if i == 0 => r.fast_selection_id = wire[0],
            Incoming::Fixed(wire) => {
                r.record[f.offset as usize..][..wire.len()].copy_from_slice(wire);
            }
            Incoming::Str { offset, len } => {
                r.assign_text(&data[offset + 4..][..len]);
            }
            Incoming::Records { offset, count } => {
                let bytes = data.bytes(offset, count * f.size as usize, "list").expect("received list");
                r.list = bytes.to_vec();
            }
            Incoming::Blob { bytes, .. } => r.list = bytes.to_vec(),
            Incoming::Inputs { .. } => {}
        }
    }
    Some(r.into())
}

/// The members to export.
pub(crate) fn with_outgoing<R>(m: &NetMessage, run: impl FnOnce(u32, &Outgoing<'_>) -> R) -> R {
    let r = m.game();
    let class = ee_netmsg_record_class(r.header.message_type);
    let header = r.header.wire();
    let fast = std::slice::from_ref(&r.fast_selection_id);
    let rec = &r.record;
    let field_count = CLASSES[class as usize].fields.len();
    let mut members = Vec::with_capacity(field_count);
    members.push(Member::Fixed(fast));
    for n in 1..field_count as u32 {
        let f = ee_netmsg_record_field(class, n);
        members.push(match f.kind {
            EE_NETMSG_RECORD_FIELD_STRING => Member::Str(&r.string),
            EE_NETMSG_RECORD_FIELD_LIST => {
                let list = &r.list;
                let whole = list.len() / f.size as usize * f.size as usize;
                Member::Records { size: f.size, bytes: &list[..whole] }
            }
            EE_NETMSG_RECORD_FIELD_BLOB => Member::Blob(&r.list),
            _ => Member::Fixed(&rec[f.offset as usize..][..f.size as usize]),
        });
    }
    run(class, &Outgoing { header, members })
}

pub use ee_sim::netmsg::batch::Framing;

/// Run the message on a copy of its fields.
pub fn execute(
    owner: &'static crate::sim_world::WorldCell,
    m: &NetMessage,
    framing: Framing,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let r = m.game();
    let (kind, slot, fast) = (r.header.message_type, r.header.originating_slot, r.fast_selection_id);
    execute_body(m, |fields, list| {
        let frame = super::msg_host::Frame { kind, slot, fast, fields, list };
        super::msg_host::Network { owner, shared, message: m }.execute(frame, framing, sim_world);
    });
}

/// The body gets a copy of the fields, and what it changes there ends with the run: a move adjusts its place, a loading
/// report its percentage. The message itself stays as it was given, because the server keeps it in the tick it sent and
/// may have to send that tick again after its own run.
fn execute_body(m: &NetMessage, run: impl FnOnce(&mut [u8; MR_RECORD_BYTES], &[u8])) {
    let r = m.game();
    run(&mut r.record.clone(), &r.list);
}

/// EEMessage::ExportSize: the class's fixed size, else the codec's size of the members.
pub fn export_size(m: &NetMessage) -> u32 {
    let class = ee_netmsg_record_class(message_type(m));
    let fixed = ee_netmsg_fixed_size(class);
    if fixed != 0 {
        fixed
    } else {
        with_outgoing(m, ee_sim::netmsg::ffi::export_size)
    }
}

/// Validate the declared member and its complete range before accessing the packed payload.
fn field_range(kind: u8, index: u32, width: usize) -> Option<std::ops::Range<usize>> {
    let field = ee_netmsg_record_member(kind, index);
    let start = field.offset as usize;
    let end = start.checked_add(width)?;
    (field.kind != EE_NETMSG_RECORD_FIELD_NONE && field.size as usize == width && end <= MR_RECORD_BYTES)
        .then_some(start..end)
}

pub(crate) fn field<const N: usize>(m: &NetMessage, index: u32) -> [u8; N] {
    let Some(range) = field_range(message_type(m), index, N) else {
        verify(false, 143);
        return [0; N];
    };
    m.game().record[range].try_into().unwrap()
}

pub(crate) fn set_field(m: &mut NetMessage, index: u32, bytes: &[u8]) {
    let Some(range) = field_range(message_type(m), index, bytes.len()) else {
        verify(false, 143);
        return;
    };
    m.game_mut().record[range].copy_from_slice(bytes);
}

pub(crate) fn word(m: &NetMessage, index: u32) -> u32 {
    u32::from_le_bytes(field(m, index))
}

pub(crate) fn set_rectangle(m: &mut NetMessage, rect: ee_base::math::types::GeRectangle) {
    let components = [rect.bottom, rect.left, rect.right, rect.top].map(f32::to_le_bytes);
    set_field(m, 3, components.as_flattened());
}

pub(crate) fn rectangle(m: &NetMessage) -> ee_base::math::types::GeRectangle {
    let bytes = field::<16>(m, 3);
    let number = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    ee_base::math::types::GeRectangle { bottom: number(0), left: number(4), right: number(8), top: number(12) }
}

impl EeGamecppMrValue<'_> {
    fn numeric(&self) -> NumericValue {
        if self.is_float {
            NumericValue::Floats(self.floats)
        } else {
            NumericValue::Integer(self.integer)
        }
    }
}

/// `new EEMRecord(kind, {values})` from Rust: the bare record (`EEMRecord(kind)`), then its members in wire order.
pub fn new_record(kind: u8, values: &[EeGamecppMrValue]) -> NetMessage {
    let when_out =
        ee_sim::netmsg::records::ee_netmsg_record_flags(kind) & ee_sim::netmsg::records::EE_NETMSG_RECORD_WHEN_OUT != 0;
    let mut r = GameMessage::new(kind, when_out);
    verify(ee_netmsg_record_class(kind) != u32::MAX, 98);
    for (i, v) in values.iter().enumerate() {
        let index = i as u32 + 1;
        let f: EeNetMsgRecordField = ee_netmsg_record_member(kind, index);
        verify(f.kind != EE_NETMSG_RECORD_FIELD_NONE, 143);
        match f.kind {
            EE_NETMSG_RECORD_FIELD_STRING => {
                if let Some(text) = v.string {
                    r.assign_text(text);
                } else {
                    verify(false, 111);
                }
            }
            EE_NETMSG_RECORD_FIELD_LIST => {
                if let Some(ids) = v.list {
                    r.list.clear();
                    ids.append(f.size as usize, &mut r.list);
                } else {
                    verify(false, 115);
                }
            }
            _ => {
                v.numeric().write(f, &mut r.record);
            }
        }
    }
    r.into()
}

impl<'a> EeGamecppMrValue<'a> {
    pub fn ids(ids: Ids<'a>) -> Self {
        Self { list: Some(ids), ..Self::integer(0) }
    }
    /// An integer value (`EEMRecordValue(T)` of an integral or enum `T`).
    pub fn integer(integer: i64) -> Self {
        EeGamecppMrValue { integer, floats: [0.0; 3], is_float: false, string: None, list: None }
    }

    /// The message copies the text while the caller still owns it.
    pub fn string(string: &'a [u8]) -> Self {
        EeGamecppMrValue { string: Some(string), ..Self::integer(0) }
    }
}

impl EeGamecppMrValue<'_> {
    /// A float value (`EEMRecordValue(double)`).
    pub fn float(x: f32) -> Self {
        EeGamecppMrValue { floats: [x, 0.0, 0.0], is_float: true, ..Self::integer(0) }
    }
}

/// Copy the options before allocating a message or calling any host code.
pub(crate) fn new_full_options(shared: &ee_sim::world::game_hooks::SharedWorld) -> NetMessage {
    let o = crate::gamecpp::records::lobby_options(shared);
    let map_type = super::records::lobby_options_ptr(shared) + super::global_objects::OPT_MAP_TYPE;
    let map_name = super::wstr::bytes(map_type);
    let i = |x: i64| EeGamecppMrValue::integer(x);
    let values = [
        i(o.allow_custom_civs as i64),
        i(o.b407 as i64),
        i(o.cheat_codes as i64),
        i(o.difficulty as i32 as i64),
        i(o.epoch_end as i64),
        i(o.game_speed as i32 as i64),
        i(o.load_type as i32 as i64),
        i(o.variant as i32 as i64),
        i(o.lock_speed as i64),
        i(o.lock_teams as i64),
        i(o.map_size as i32 as i64),
        i(o.record_games as i64),
        i(o.resources as i32 as i64),
        i(o.reveal_map as i64),
        i(o.epoch_start as i64),
        i(o.unit_limit as i32 as i64),
        i(o.victory as i64),
        i(o.wonders_for_victory as i32 as i64),
        EeGamecppMrValue::string(&map_name),
        i(o.lock_difficulty as i64), // port
    ];
    new_record(EEMessageID::kMessageFullGameOptions as u8, &values)
}

/// EENewFullPlayerInformation (was EEMRecord.cpp's, WON lobby/net 43): one lobby slot, whole (the server sends it
/// to the players), the members in wire order; `name` is the slot's name.
pub(crate) fn new_full_player(p: &EeAppOptionsPlayerFields, name: &[u8]) -> NetMessage {
    let i = |x: i64| EeGamecppMrValue::integer(x);
    let values = [
        i(p.slot as i64),
        i(p.kind as i64),
        i(p.loaded_type as i64),
        EeGamecppMrValue::string(name),
        EeGamecppMrValue::float(p.ping),
        i(p.color as i64),
        i(p.team as i64),
        i(p.starting_citizens as i64),
        i(p.is_ready as i64),
        i(p.is_local as i64),
        i(p.b36 as i64),
        i(p.engine as i32 as i64),
        i(p.computer_difficulty.map_or(-1, i64::from)),
    ];
    new_record(EEMessageID::kMessageFullPlayerInformation as u8, &values)
}

/// A game action's record value (`ActionValue`) as the sender's (were EEARust.cpp's EEMRecordValue
/// conversions): a point (`EEMRecordValue(GE2DPoint)`) and a float (`EEMRecordValue(double)`) are float values, an
/// integer an integer.
pub fn ga_value(v: &ActionValue) -> EeGamecppMrValue<'static> {
    let floats = match *v {
        ActionValue::Int(v) => return EeGamecppMrValue::integer(v),
        ActionValue::Float(v) => [v, 0.0, 0.0],
        ActionValue::Point([x, y]) => [x, y, 0.0],
    };
    EeGamecppMrValue { floats, is_float: true, ..EeGamecppMrValue::integer(0) }
}

/// Game action messages carry at most seven fields, in wire order.
pub(crate) fn action_record(kind: u32, values: &[ActionValue]) -> NetMessage {
    let fields: Vec<_> = values.iter().take(7).map(ga_value).collect();
    new_record(kind as u8, &fields)
}

/// GetSendToAllAndWaitMessageID: the type's wait member, if it has one.
pub fn wait_id(m: &NetMessage) -> Option<u32> {
    let rules = ee_netmsg_record_rules(message_type(m));
    (rules.wait_field != 0).then(|| word(m, rules.wait_field as u32))
}

/// SetSendToAllAndWaitMessageID: the type's wait member, if it has one.
pub fn set_wait_id(m: &mut NetMessage, id: u32) {
    let rules = ee_netmsg_record_rules(message_type(m));
    if rules.wait_field != 0 {
        set_field(m, rules.wait_field as u32, &id.to_le_bytes());
    }
}

/// IsResponse: the type's rule (the response's type, this message's and the response's members equal as int32).
pub fn is_response(m: &NetMessage, other: &NetMessage) -> bool {
    let rules = ee_netmsg_record_rules(message_type(m));
    rules.response_type != 0
        && message_type(other) == rules.response_type
        && word(m, rules.response_mine as u32) == word(other, rules.response_theirs as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::NetSlot;
    use ee_sim::netmsg::records::{
        EE_NETMSG_RECORD_FIELD_BOOL, EE_NETMSG_RECORD_FIELD_FLOAT, EE_NETMSG_RECORD_FIELD_INTEGER,
    };
    fn value_forms(v: &EeGamecppMrValue) -> (i64, f32, bool) {
        v.numeric().forms()
    }

    fn member_bytes(kind: u8, size: usize, v: &EeGamecppMrValue) -> Option<Vec<u8>> {
        let mut data = vec![0; size];
        v.numeric().write(EeNetMsgRecordField { kind, offset: 0, size: size as u32 }, &mut data).then_some(data)
    }

    fn value(integer: i64, floats: [f32; 3], is_float: bool) -> EeGamecppMrValue<'static> {
        EeGamecppMrValue { integer, floats, is_float, string: None, list: None }
    }

    #[test]
    fn a_running_body_reads_what_was_given_while_the_message_is_edited() {
        let mut m = NetMessage::from(GameMessage::new(EEMessageID::kMessageSelectUnits as u8, false));
        list_assign_slice(&mut m, &[1, 2, 3]);
        let running = m.clone();
        execute_body(&running, |fields, given| {
            execute_body(&running, |nested, _| nested[0] = 9);
            m.game_mut().record[0] = 4;
            list_assign_slice(&mut m, &[7]);
            assert_eq!(fields[0], 0);
            assert_eq!(given, [1, 2, 3]);
        });
        assert_eq!(fixed_fields(&m)[0], 4);
        assert_eq!(list(&m), [7]);
        assert_eq!((fixed_fields(&running)[0], list(&running)), (0, &[1, 2, 3][..]));
    }

    /// The server runs the orders of a tick from the tick it keeps, and sends that tick again to a client that has not
    /// answered. Both must hold the orders as they were given.
    #[test]
    fn a_tick_sent_again_after_its_orders_ran_has_the_same_bytes() {
        use crate::lle::{nemsg, netrecord};
        for &(kind, _) in &ee_sim::netmsg::classes::TYPES {
            let mut tick = netrecord::new_filled(0x26, &[], &[]);
            let mut order = new_record(kind, &[]);
            assert!(netrecord::add_player_input(&mut tick, &order));
            let first = nemsg::export_msg_bytes(&tick);
            execute_body(&order, |fields, _| fields.fill(0x3f));
            assert_eq!(nemsg::export_msg_bytes(&tick), first, "{kind:#x}");
            // nor does the tick see what the physics' queue writes into the order it holds
            nemsg::set_originating_slot(&mut order, NetSlot::from_wire(5));
            set_fast_id(&mut order, 6);
            assert_eq!(nemsg::export_msg_bytes(&tick), first, "{kind:#x}");
        }
    }

    #[test]
    fn chat_text_owns_its_bytes_up_to_the_first_nul() {
        use crate::lle::nemsg;
        let mut text = b"Ren\xc3\xa9\0ignored".to_vec();
        let m = new_record(EEMessageID::kMessageInGameChat as u8, &[EeGamecppMrValue::string(&text)]);
        text.fill(0);
        let wire = nemsg::export_msg_bytes(&m);
        drop(m);
        let copy = new_record_from(&wire).expect("a message");
        assert_eq!(nemsg::export_msg_bytes(&copy), wire);
        assert_eq!(string(&copy), b"Ren\xc3\xa9");
    }

    #[test]
    fn engine_tick_owns_game_input_across_concurrent_exports() {
        use crate::lle::{nemsg, netrecord};
        let mut tick = netrecord::new_filled(0x26, &[], &[]);
        let child = new_record(EEMessageID::kMessageSelectUnits as u8, &[]);
        assert!(nemsg::is_game(&child) && !nemsg::is_game(&tick));
        assert!(netrecord::add_player_input(&mut tick, &child));
        let wire = nemsg::export_msg_bytes(&tick);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    let _held = child.clone();
                    assert_eq!(nemsg::export_msg_bytes(&tick), wire);
                });
            }
        });
        let held = child.watch();
        drop(child);
        assert!(held());
        drop(tick);
        assert!(!held());
    }

    #[test]
    fn every_game_factory_layout_preserves_exported_bytes_and_slots() {
        use crate::lle::nemsg;
        for &(kind, class) in &ee_sim::netmsg::classes::TYPES {
            let mut m = new_record(kind, &[]);
            let r = m.game_mut();
            r.fast_selection_id = 7;
            r.header.for_specific_slot = 3;
            r.header.originating_slot = 4;
            r.assign_text("René".as_bytes());
            for i in 1..CLASSES[class as usize].fields.len() as u32 {
                let f = ee_netmsg_record_field(class, i);
                match f.kind {
                    EE_NETMSG_RECORD_FIELD_LIST => r.list = vec![42; f.size as usize * 2],
                    EE_NETMSG_RECORD_FIELD_BLOB => {
                        r.record[0] = 3;
                        r.list = vec![1, 2, 3];
                    }
                    _ => {}
                }
            }
            let wire = nemsg::export_msg_bytes(&m);
            assert_eq!(&wire[..5], &[0, kind, 3, 4, 7], "{kind:#x}");
            assert_eq!(wire.len(), export_size(&m) as usize, "{kind:#x}");
            let imported = new_record_from(&wire).unwrap_or_else(|| panic!("{kind:#x}"));
            assert_eq!(nemsg::export_msg_bytes(&imported), wire, "{kind:#x}");
            let tape = tape_fields(&imported);
            assert_eq!((tape.fast, tape.slot), (7, 4));
            assert_eq!(*tape.fields, fixed_fields(&imported));
            assert_eq!(tape.list, list(&imported));
            assert_eq!(tape.text.unwrap_or_default(), string(&imported), "{kind:#x}");
        }
    }

    #[test]
    fn selection_message_owns_its_list_across_export_and_import() {
        use crate::lle::nemsg;
        let values = [4, 0, 0, 12].map(EeGamecppMrValue::integer);
        let mut m = new_record(EEMessageID::kMessageSelectUnits as u8, &values);
        let mut data = [2, 3, 5, 7];
        list_assign_slice(&mut m, &data);
        data.fill(0);
        let mut wire = nemsg::export_msg_bytes(&m);
        assert_eq!(wire.len(), export_size(&m) as usize);
        for n in 0..wire.len() {
            assert!(new_record_from(&wire[..n]).is_none());
        }
        let copy = new_record_from(&wire).expect("a message");
        wire.fill(0);
        assert_eq!(list(&copy), [2, 3, 5, 7]);
    }

    /// One message of every kind, with a value of its own in every field, has the bytes on the wire that it had while a
    /// message was a number in a table: the count and the digest are that build's.
    #[test]
    fn every_message_has_the_bytes_it_had() {
        use crate::lle::{nemsg, netrecord};
        use ee_sim::netmsg::ne_records as ne;
        let (mut count, mut digest) = (0, 0xcbf2_9ce4_8422_2325_u64);
        let mut add = |bytes: Vec<u8>| {
            count += 1;
            for byte in (bytes.len() as u32).to_le_bytes().into_iter().chain(bytes) {
                digest = (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
            }
        };
        let order = |kind: u8| {
            let fields = (1..).map(|i| (i, ee_netmsg_record_member(kind, i).kind));
            let values: Vec<_> = fields
                .take_while(|&(_, field)| field != EE_NETMSG_RECORD_FIELD_NONE)
                .map(|(i, field)| match field {
                    EE_NETMSG_RECORD_FIELD_STRING => EeGamecppMrValue::string("René".as_bytes()),
                    EE_NETMSG_RECORD_FIELD_LIST => EeGamecppMrValue::ids(Ids::Units(&[1, 0x0203, 0x0004_0506])),
                    _ => EeGamecppMrValue::integer(0x7182_9304 + i64::from(i) * 0x0101_0101),
                })
                .collect();
            let mut m = new_record(kind, &values);
            nemsg::set_originating_slot(&mut m, Some(NetSlot::Client(4)));
            nemsg::set_for_specific_slot(&mut m, Some(NetSlot::Client(3)));
            m
        };
        for &(kind, _) in &ee_sim::netmsg::classes::TYPES {
            add(nemsg::export_msg_bytes(&order(kind)));
        }
        for kind in 0x20..=0x3a {
            let layout = ne::ee_netmsg_ne_type(kind);
            if layout.class_id == u32::MAX {
                continue;
            }
            let of = |text: bool| {
                (0..layout.fields).filter(move |&i| match ne::ee_netmsg_ne_field(kind, i).kind {
                    ne::EE_NETMSG_NE_FIELD_STRING => text,
                    ne::EE_NETMSG_NE_FIELD_INTEGER | ne::EE_NETMSG_NE_FIELD_BOOL => !text,
                    _ => false,
                })
            };
            let numbers = of(false);
            let numbers: Vec<_> = numbers.map(|i| 0x7182_9304 + i64::from(i) * 0x0101_0101).collect();
            let strings: Vec<_> = of(true).map(|i| &b"abcdefgh"[..=i as usize % 8]).collect();
            let mut m = netrecord::new_filled(kind, &numbers, &strings);
            if [0x26, 0x27].contains(&kind) {
                for &(input, _) in &ee_sim::netmsg::classes::TYPES[..40] {
                    assert!(netrecord::add_player_input(&mut m, &order(input)));
                }
                assert!(netrecord::add_player_input(&mut m, &netrecord::new_filled(0x22, &[1, 42], &[b"one", b"two"])));
            }
            nemsg::set_originating_slot(&mut m, Some(NetSlot::Client(2)));
            add(nemsg::export_msg_bytes(&m));
        }
        assert_eq!((count, digest), (130, 0xf78c_b3a4_d185_a0f0));
    }

    #[test]
    fn the_longest_mod_command_fits_a_packet() {
        use crate::lle::nemsg;
        use ee_data::mod_commands::{LONGEST_MESSAGE, LONGEST_PAYLOAD};
        let mut m = new_record(0xb0, &[]);
        list_assign_slice(&mut m, &[7; LONGEST_PAYLOAD]);
        let wire = nemsg::export_msg_bytes(&m);
        assert_eq!((wire.len(), export_size(&m) as usize), (LONGEST_MESSAGE, LONGEST_MESSAGE));
        assert!(new_record_from(&wire[..LONGEST_MESSAGE - 1]).is_none());
        // a count that promises more than came
        let mut lying = wire.clone();
        lying[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(new_record_from(&lying).is_none());
        let copy = new_record_from(&wire).expect("a message");
        assert_eq!(list(&copy), [7; LONGEST_PAYLOAD]);
    }

    #[test]
    fn a_game_action_value_is_a_senders_value() {
        let point = ga_value(&ActionValue::Point([1.5, 2.5]));
        assert_eq!((point.integer, point.is_float, point.floats), (0, true, [1.5, 2.5, 0.0]));
        let float = ga_value(&ActionValue::Float(3.0));
        assert_eq!(value_forms(&float), (3, 3.0, true));
        let int = ga_value(&ActionValue::Int(-4));
        assert_eq!((value_forms(&int), int.is_float), ((-4, -4.0, true), false));
    }

    #[test]
    fn the_value_constructors() {
        let v = EeGamecppMrValue::integer(7);
        assert_eq!(value_forms(&v), (7, 7.0, true));
        assert!(v.string.is_none() && v.list.is_none());
        let w = EeGamecppMrValue::string(b"town");
        assert_eq!((w.string.unwrap(), w.integer, w.is_float), (b"town".as_slice(), 0, false));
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
        let mut message = new_record(kind, &[4, 0, 0, 12].map(EeGamecppMrValue::integer));
        let rect = GeRectangle { bottom: -1.5, left: 0.5, right: 2.0, top: 17.25 };
        set_rectangle(&mut message, rect);
        let read = rectangle(&message);
        assert_eq!([read.bottom, read.left, read.right, read.top], [-1.5, 0.5, 2.0, 17.25]);
        assert_eq!(word(&message, 4), 12);
    }
}
