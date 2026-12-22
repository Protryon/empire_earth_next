//! The network messages as Rust objects (LLE/UI round 7, from `src/Low-Level Engine/Network Engine/NEMessage.cpp` and
//! `Network Engine.cpp`, both gone): the calls the engine's server, client, message manager and queues make on a
//! message (`NEMessage`'s virtuals and members) answered by the message's kind, the type byte's
//! (`ee_netmsg_message_kind`): an engine message is an `NEMRecord` (netrecord.rs), a game message an `EEMRecord`
//! (gamecpp mrecord.rs). Both share a reference count and four header bytes. Engine records use odd IDs,
//! disjoint from even game message IDs. No message ID is a memory address.
//! The last release destroys the record matching its type. Exported bytes stay in Rust vectors.

use ee_base::fs::{self, FileHandle, FsFile, FsWrite};
use ee_net::msgid::{NEMessageID, NESlot};
use ee_net::net::ffi::{MessageIo, QueueServices};
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::qhost::FileAccess;
use ee_sim::netmsg::ffi::{ee_netmsg_fixed_size, ee_netmsg_message_kind, EE_NETMSG_KIND_ENGINE, EE_NETMSG_KIND_GAME};
use ee_sim::netmsg::ne_records::{ee_netmsg_ne_type, EE_NETMSG_NE_PAUSED, EE_NETMSG_NE_THROTTLE};
use ee_sim::netmsg::records::{ee_netmsg_record_flags, EE_NETMSG_RECORD_PAUSED};

/// Construct an engine message from the caller's fixed fields.
pub fn make_fixed(message_type: u8, values: &[u32]) -> usize {
    let v: Vec<_> = values.iter().copied().map(i64::from).collect();
    super::netrecord::new_filled(message_type, &v, &[])
}

/// Slot addressing for both record kinds. Reserved comes first on the wire.
#[derive(Clone)]
pub(crate) struct MessageHeader {
    pub(crate) reference_count: u32,
    pub(crate) message_type: u8,
    pub(crate) for_specific_slot: u8,
    pub(crate) originating_slot: u8,
    pub(crate) reserved: u8,
}

impl MessageHeader {
    pub(crate) fn new(message_type: u8) -> Self {
        Self { reference_count: 1, message_type, for_specific_slot: 0xff, originating_slot: 0xff, reserved: 0 }
    }

    pub(crate) fn import(&mut self, bytes: [u8; 4]) {
        [self.reserved, self.message_type, self.for_specific_slot, self.originating_slot] = bytes;
    }

    pub(crate) fn wire(&self) -> [u8; 4] {
        [self.reserved, self.message_type, self.for_specific_slot, self.originating_slot]
    }

    pub(crate) fn release(&mut self) -> bool {
        self.reference_count = self.reference_count.checked_sub(1).expect("message reference underflow");
        self.reference_count == 0
    }
}

fn with_header<R>(m: usize, f: impl FnOnce(&mut MessageHeader) -> R) -> R {
    if super::netrecord::is_engine_handle(m) {
        super::netrecord::with_header(m, f)
    } else {
        crate::gamecpp::mrecord::with_header(m, f)
    }
}

/// `GetType()`.
pub fn message_type(m: usize) -> u8 {
    with_header(m, |h| h.message_type)
}

/// `GetForSpecificSlot()`.
pub fn for_specific_slot(m: usize) -> u8 {
    with_header(m, |h| h.for_specific_slot)
}

/// `GetOriginatingSlot()`.
pub fn originating_slot(m: usize) -> u8 {
    with_header(m, |h| h.originating_slot)
}

fn kind(m: usize) -> u8 {
    ee_netmsg_message_kind(message_type(m))
}

/// `SetOriginatingSlot(slot)`.
pub fn set_originating_slot(m: usize, slot: u8) {
    with_header(m, |h| h.originating_slot = slot);
}

/// `SetOriginatingSlot(slot)` (`originating`) or `SetForSpecificSlot(slot)`.
pub(crate) fn set_slot(m: usize, originating: bool, slot: u8) {
    if originating {
        set_originating_slot(m, slot);
    } else {
        with_header(m, |h| h.for_specific_slot = slot);
    }
}

/// `EEGameMessageCast(m) != NULL`: a game type's message (an `EEMRecord`).
pub fn is_game(m: usize) -> bool {
    kind(m) == EE_NETMSG_KIND_GAME
}

/// `Reference()`.
pub fn reference(m: usize) {
    with_header(m, |h| h.reference_count = h.reference_count.checked_add(1).expect("message reference overflow"));
}

/// Destroy the message only after releasing the last reference.
pub fn release(m: usize) {
    if super::netrecord::is_engine_handle(m) {
        super::netrecord::release(m);
    } else {
        crate::gamecpp::mrecord::release(m);
    }
}

/// Whether a message may be sent: a game message only while the local player plays or when its type allows it,
/// any other message always.
pub fn is_available_to_send(m: usize, session: &ee_sim::world::game_hooks::SharedWorld) -> bool {
    if kind(m) != EE_NETMSG_KIND_GAME {
        return true;
    }
    !session.local_player_out.load(std::sync::atomic::Ordering::Acquire)
        || crate::gamecpp::mrecord::can_send_when_out(m)
}

/// `GetCanSendWhilePaused()`: the type's flag (`NEMRecord`'s, `EEMRecord`'s), else `NEMessage`'s false.
pub fn can_send_while_paused(m: usize) -> bool {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).flags & EE_NETMSG_NE_PAUSED != 0,
        EE_NETMSG_KIND_GAME => ee_netmsg_record_flags(t) & EE_NETMSG_RECORD_PAUSED != 0,
        _ => false,
    }
}

/// `GetCountsTowardsPlayerInputThrottle()`: `NEMRecord`'s flag, else `NEMessage`'s true.
pub fn counts_towards_throttle(m: usize) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(message_type(m)).flags & EE_NETMSG_NE_THROTTLE != 0,
        _ => true,
    }
}

/// `GetSendToAllAndWaitMessageID(out)`.
pub fn s2aw_id(m: usize, out: &mut u32) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::s2aw_id(m, out),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::wait_id(m, out),
        _ => false,
    }
}

/// `SetSendToAllAndWaitMessageID(id)`.
pub fn set_s2aw_id(m: usize, id: u32) {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::set_s2aw_id(m, id),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::set_wait_id(m, id),
        _ => {}
    }
}

/// `IsResponse(other)`.
pub fn is_response(m: usize, other: usize) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::is_response(m, other),
        EE_NETMSG_KIND_GAME => crate::gamecpp::mrecord::is_response(m, other),
        _ => false,
    }
}

/// `ExportSize()`.
pub fn export_size(m: usize) -> u32 {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::export_size(m),
        _ => crate::gamecpp::mrecord::export_size(m),
    }
}

fn with_outgoing<R>(m: usize, run: impl FnOnce(u32, &ee_sim::netmsg::ffi::Outgoing<'_>) -> R) -> R {
    if kind(m) == EE_NETMSG_KIND_ENGINE {
        super::netrecord::with_outgoing(m, true, run)
    } else {
        crate::gamecpp::mrecord::with_outgoing(m, run)
    }
}

/// `GetMessageLabel()`: the type's label (an engine record's or a game record's).
pub fn label(m: usize) -> &'static str {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).label,
        _ => ee_sim::netmsg::records::ee_netmsg_record_label(t),
    }
}

/// `Execute()`: an engine record has no body; a game record runs its type's
/// ([`crate::gamecpp::mrecord::execute`], unframed).
pub fn execute(
    owner: &'static crate::sim_world::WorldCell,
    m: usize,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    if kind(m) == EE_NETMSG_KIND_ENGINE {
        return;
    }
    crate::gamecpp::mrecord::execute(owner, m, crate::gamecpp::mrecord::Framing::Raw, shared, sim_world)
}

/// Whether a type names a message that [`convert_memory`] can build.
pub(super) fn is_defined(kind: u8) -> bool {
    use ee_sim::netmsg::{
        ffi::ee_netmsg_class_of_type, ne_records::ee_netmsg_ne_type, records::ee_netmsg_record_class,
    };
    match kind {
        0x20..=0x3c => ee_netmsg_ne_type(kind).class_id != u32::MAX,
        0x41..=0xfd => {
            crate::gamecpp::msg_objs::builds_record(ee_netmsg_record_class(kind), ee_netmsg_class_of_type(kind))
        }
        _ => false,
    }
}

/// Select the factory from the type byte within the received packet. A type that names no message gives 0.
pub(super) fn convert_memory(data: &[u8], recording: Option<&ee_sim::app::capture::Recording>) -> usize {
    match data.get(1) {
        Some(0x20..=0x3c) => super::netrecord::build(data, recording),
        Some(0x41..=0xfd) => {
            let message = crate::gamecpp::msg_objs::ee_gamecpp_msg_build(data);
            if let Some(recording) = recording {
                crate::gamecpp::msg_capture::record_import(recording, message, data, false);
            }
            message
        }
        _ => 0,
    }
}

/// `NEMRecord::Value(i)` of an engine message.
pub(crate) fn value(m: usize, i: u32) -> usize {
    super::netrecord::value(m, i)
}

/// `AddPlayerInput(input)`.
pub(crate) fn add_input(m: usize, input: usize) -> i32 {
    super::netrecord::add_player_input(m, input)
}

/// The transfer message's (fixed) size (`NEMRecord::XferExportSize`).
pub(crate) fn xfer_export_size() -> u32 {
    ee_netmsg_fixed_size(ee_netmsg_ne_type(NEMessageID::kNetMessageXferMessage as u8).class_id)
}

/// The caller owns returned bytes and keeps the handle alive through the callback.
pub(crate) fn message_io(
    owner: &'static crate::sim_world::WorldCell,
    recording: std::sync::Arc<ee_sim::app::capture::Recording>,
    closing: crate::sim_world::Closing,
) -> MessageIo {
    MessageIo {
        export: export_msg_bytes,
        import: Box::new(move |data| convert_memory(data, Some(&recording))),
        make_fixed,
        wait_id: s2aw_id,
        player_input: super::netrecord::player_input,
        import_transfer,
        transfer_data,
        set_transfer_data: copy_xfer_block,
        create_transfer_file: Box::new(move |name, size| {
            let create = |world: &mut ee_sim::World| crate::gamecpp::server::create_transfer_file(name, size, world);
            owner.command_until(&closing, create).flatten()
        }),
        file_name: |file| {
            let name = file.file_name();
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            name[..end].to_vec()
        },
        file_write: |mut file, data| file.write_bytes(data),
        file_read: |mut file, buf| file.read_bytes(buf),
        file_read_u32: |mut file| file.read_u32(),
    }
}

fn import_transfer(data: &[u8]) -> usize {
    if data.get(1) == Some(&(NEMessageID::kNetMessageXferMessage as u8)) {
        super::netrecord::build(data, None)
    } else {
        0
    }
}

/// The response of a kind (tick, pause, unpause) to the server's message `sent`, from the server's slot: the tick's
/// carries the server's physics counts.
pub(crate) fn new_response(server: crate::gamecpp::session_objs::SessionId, kind: u8, sent: usize) -> usize {
    // the sent message's first member: the tick's tick, the pause's or unpause's unique ID
    let sent = value(sent, 0) as u32;
    let response = if kind == NEMessageID::kNetMessageCommunicationsTick as u8 {
        let comms = crate::gamecpp::session_objs::handles(server);
        let values = [
            comms.get(EeNetCommsField::CtsProcessed),
            sent,
            comms.get(EeNetCommsField::AveragePhysicsUpdateTime) as u16 as u32,
        ];
        make_fixed(NEMessageID::kNetMessageCommunicationsTickResponse as u8, &values)
    } else {
        let t = if kind == NEMessageID::kNetMessageUnPauseGame as u8 {
            NEMessageID::kNetMessageUnPauseGameResponse
        } else {
            NEMessageID::kNetMessagePauseGameResponse
        };
        make_fixed(t as u8, &[sent])
    };
    set_originating_slot(response, NESlot::kSlotServer as u8);
    response
}

/// Rust callers keep the encoded vector and never transfer it to the send queue.
pub fn export_msg_bytes(msg: usize) -> Vec<u8> {
    with_outgoing(msg, |class, m| {
        let mut bytes = vec![0; ee_sim::netmsg::ffi::export_size(class, m) as usize];
        let used = ee_sim::netmsg::ffi::export(class, m, &mut bytes);
        bytes.truncate(used as usize);
        bytes
    })
}

fn with_xfer_block<R>(msg: usize, f: impl FnOnce(&mut [u8]) -> R) -> R {
    let t = message_type(msg);
    assert_eq!(t, NEMessageID::kNetMessageXferMessage as u8);
    let size = ee_sim::netmsg::ne_records::ee_netmsg_ne_field(t, 2).size;
    super::netrecord::with_field(msg, (2, size as usize), f)
}

/// Copy into the transfer block, retaining the padding after a short final chunk.
pub fn copy_xfer_block(msg: usize, data: &[u8]) {
    if !data.is_empty() {
        with_xfer_block(msg, |block| block[..data.len()].copy_from_slice(data));
    }
}

/// The receive loop may release the record as soon as it has copied the block.
pub(super) fn transfer_data(msg: usize) -> Vec<u8> {
    with_xfer_block(msg, |block| block.to_vec())
}

/// The queues' messages and record files; their clocks, events and threads are the engine's own.
pub(crate) struct GameQueue;

impl QueueServices for GameQueue {
    fn msg_reference(&self, m: usize) {
        reference(m);
    }
    fn msg_dereference(&self, m: usize) {
        release(m);
    }
    fn msg_export_size(&self, m: usize) -> u32 {
        export_size(m)
    }
    fn file_create(&self, f: FileHandle) -> fs::Result<()> {
        f.create()
    }
    fn file_delete(&self, f: FileHandle) -> fs::Result<()> {
        f.delete()
    }
    fn file_open(&self, f: FileHandle, access: FileAccess) -> fs::Result<()> {
        f.open(access.bits())
    }
    fn file_close(&self, f: FileHandle) {
        let _ = f.close();
    }
    fn file_write_u32(&self, mut f: FileHandle, value: u32) -> fs::Result<()> {
        f.write_u32(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_net::net::ffi::QueueAdapter;
    use ee_net::net::qhost::QHost;

    fn queue() -> QueueAdapter {
        QueueAdapter {
            services: Box::new(GameQueue),
            io: message_io(crate::sim_world::cell(), Default::default(), Default::default()),
        }
    }

    #[test]
    fn import_queue_keeps_only_its_session_recording_until_drop() {
        use std::sync::Arc;
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let recording = Arc::downgrade(&session.recording);
        let retired = Arc::downgrade(&session);
        let io = message_io(crate::sim_world::cell(), session.recording.clone(), Default::default());
        drop(session);
        assert!(retired.upgrade().is_none());
        assert!(recording.upgrade().is_some());
        assert_eq!((io.import)(&[]), 0);
        drop(io);
        assert!(recording.upgrade().is_none());
    }

    #[test]
    fn queue_export_returns_the_full_size_even_for_short_destinations() {
        let q = queue();
        let original = (q.io.make_fixed)(0x21, &[]);
        let wire = (q.io.export)(original);
        assert_eq!(wire, [0, 0x21, 0xff, 0xff]);
        for capacity in 0..=wire.len() + 1 {
            let mut bytes = vec![0x55; capacity + 1];
            assert_eq!(q.msg_export(original, &mut bytes[..capacity]), wire.len() as u32);
            let n = capacity.min(wire.len());
            assert_eq!(bytes[..n], wire[..n]);
            assert!(bytes[n..].iter().all(|&b| b == 0x55));
        }
        q.msg_dereference(original);
        assert_eq!(q.msg_from_bytes(None), 0);
        assert_eq!(q.msg_from_bytes(Some(&[])), 0);
        assert_eq!((q.io.import_transfer)(&wire), 0);
        let copy = q.msg_from_bytes(Some(&wire));
        assert_ne!(copy, 0);
        assert_eq!((q.io.export)(copy), wire);
        q.msg_dereference(copy);
    }

    #[test]
    fn transfer_import_and_file_writes_use_only_the_valid_bytes() {
        let q = queue();
        let kind = NEMessageID::kNetMessageXferMessage as u8;
        let msg = (q.io.make_fixed)(kind, &[1, 3]);
        (q.io.set_transfer_data)(msg, b"abcxxxx");
        let wire = (q.io.export)(msg);
        q.msg_dereference(msg);
        assert_eq!((q.io.import_transfer)(&wire[..wire.len() - 1]), 0);
        let received = (q.io.import_transfer)(&wire);
        assert_ne!(received, 0);
        let n = value(received, 1);
        assert_eq!(n, 3);
        let data = (q.io.transfer_data)(received);
        q.msg_dereference(received);
        let file = crate::gamecpp::persistent::MemFile::new(32, 1);
        assert_eq!(q.file_write_u32(file.handle(), 0x12345678), Ok(()));
        assert_eq!((q.io.file_write)(file.handle(), &data[..n]), Ok(3));
        assert_eq!(file.handle().length(), Ok(7));
        crate::gamecpp::mem_file_rewind(file.handle());
        let mut number = 0;
        assert_eq!(q.file_read_u32(file.handle(), &mut number), Ok(()));
        assert_eq!(number, 0x12345678);
        let mut out = [0; 3];
        assert_eq!(q.file_read(file.handle(), &mut out), Ok(out.len()));
        assert_eq!(&out, b"abc");
        assert!((q.io.file_read)(file.handle(), &mut out).is_err());
    }
}
