//! The network messages as Rust objects (LLE/UI round 7, from `src/Low-Level Engine/Network Engine/NEMessage.cpp` and
//! `Network Engine.cpp`, both gone): the calls the engine's server, client, message manager and queues make on a
//! message (`NEMessage`'s virtuals and members) answered by the message's kind, the type byte's
//! (`ee_netmsg_message_kind`): an engine message is an `NEMRecord` (netrecord.rs), a game message an `EEMRecord`
//! (gamecpp mrecord.rs). Both share a reference count followed by four header bytes.
//! The last release destroys the record matching its type. Only the legacy queues
//! still require a separately allocated export buffer.

use core::ffi::{c_char, c_void};

use ee_net::msgid::{NEMessageID, NESlot};
use ee_net::net::ffi::{EeNetMmOp, EeNetQOp};
use ee_net::net::ffi_client::EeNetClOp;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::ffi_server::EeNetSvOp;
use ee_sim::netmsg::ffi::{ee_netmsg_fixed_size, ee_netmsg_message_kind, EE_NETMSG_KIND_ENGINE, EE_NETMSG_KIND_GAME};
use ee_sim::netmsg::ne_records::{ee_netmsg_ne_type, EE_NETMSG_NE_PAUSED, EE_NETMSG_NE_THROTTLE};
use ee_sim::netmsg::records::{ee_netmsg_record_flags, EE_NETMSG_RECORD_PAUSED};

/// `NEMessage::mReferenceCount`'s offset (the first member: no vtable).
pub(crate) const COUNT_AT: usize = 0;
/// `NEMessage::mType`'s offset, after the count (then `mForSpecificSlot`, `mOriginatingSlot`, `mReserved`).
pub(crate) const TYPE_AT: usize = COUNT_AT + core::mem::size_of::<u32>();
/// Start of the Rust-owned engine fields after the common header.
pub(crate) const RECORD_FIELDS_AT: usize = (TYPE_AT + 4 + 7) & !7;

/// Construct an engine message from the caller's fixed fields.
pub fn make_fixed(message_type: u8, values: &[u32]) -> usize {
    let v: Vec<_> = values.iter().copied().map(i64::from).collect();
    super::netrecord::new_filled(message_type, &v, &[])
}

/// A received message's bytes, trusted as the original's imports trusted them (they take no length).
pub(crate) struct Received(pub(crate) *const u8);

impl ee_sim::netmsg::ffi::Source for Received {
    fn bytes(&self, offset: usize, len: usize, _member: &'static str) -> Result<&[u8], ee_sim::netmsg::codec::Error> {
        if len == 0 {
            return Ok(&[]);
        }
        // SAFETY: the received message holds the member the class's layout reads at `offset`
        Ok(unsafe { core::slice::from_raw_parts(self.0.wrapping_add(offset), len) })
    }
}

/// `new unsigned char[size]`.
pub fn bytes_new(size: usize) -> *mut u8 {
    // SAFETY: libc::malloc of at least 1 byte
    unsafe { libc::malloc(size.max(1)).cast() }
}

/// `delete[] bytes`.
pub fn bytes_delete(bytes: *mut u8) {
    if !bytes.is_null() {
        // SAFETY: block allocated by `bytes_new`
        unsafe { libc::free(bytes.cast()) };
    }
}

/// Common header of `NEMessage` (shared prefix of `EeNeRecordObj` and `EEMRecord`).
#[repr(C)]
struct MessageHeader {
    reference_count: u32,
    message_type: u8,
    for_specific_slot: u8,
    originating_slot: u8,
    reserved: u8,
}

fn with_header<R>(m: usize, f: impl FnOnce(&mut MessageHeader) -> R) -> R {
    f(crate::gamecpp::records::at_head_mut(m, 0))
}

fn byte(m: usize, at: usize) -> u8 {
    *crate::gamecpp::records::at_head_mut(m, at)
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

/// `EEGameMessageCast(m) != NULL`: a game type's message (an `EEMRecord`).
pub fn is_game(m: usize) -> bool {
    kind(m) == EE_NETMSG_KIND_GAME
}

/// `Reference()`.
pub fn reference(m: usize) {
    with_header(m, |h| h.reference_count = h.reference_count.checked_add(1).expect("message reference overflow"));
}

/// `Dereference()`: the last reference deletes it, by its kind (the engine record and the game record are Rust's,
/// a driver's stand-in game message its registered deletion).
pub fn release(m: usize) {
    let remaining = with_header(m, |h| {
        h.reference_count = h.reference_count.checked_sub(1).expect("message reference underflow");
        h.reference_count
    });
    if remaining != 0 {
        return;
    }
    // SAFETY: the registered deletions, on the message whose last reference this was
    unsafe {
        if kind(m) == EE_NETMSG_KIND_ENGINE {
            super::netrecord::free(m)
        } else {
            crate::gamecpp::mrecord::free_record(m)
        }
    }
}

/// `GetIsAvailableToSend()`: `EEMessage`'s `!gLocalPlayerOut || mCanSendWhenOut`, else `NEMessage`'s true.
pub fn is_available_to_send(m: usize) -> bool {
    if kind(m) != EE_NETMSG_KIND_GAME {
        return true;
    }
    // `mCanSendWhenOut` follows `mFastSelectionID`
    !crate::gamecpp::globals::get!(gLocalPlayerOut) || byte(m, crate::gamecpp::mrecord::FAST_ID_AT + 1) != 0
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

/// The legacy send queue takes ownership of a malloc buffer.
pub fn export(m: usize, out: &mut *mut u8, size: &mut u32) {
    with_outgoing(m, |class, msg| {
        let len = ee_sim::netmsg::ffi::export_size(class, msg) as usize;
        let data = bytes_new(len);
        assert!(!data.is_null());
        // SAFETY: initialize the fresh allocation before lending it to the codec.
        let bytes = unsafe {
            data.write_bytes(0, len);
            core::slice::from_raw_parts_mut(data, len)
        };
        *size = ee_sim::netmsg::ffi::export(class, msg, bytes);
        *out = data;
    })
}

/// `GetMessageLabel()`: the type's label (an engine record's or a game record's).
pub fn label(m: usize) -> *const c_char {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).label,
        _ => ee_sim::netmsg::records::ee_netmsg_record_label(t),
    }
}

/// `Execute()`: an engine record has no body; a game record runs its type's
/// ([`crate::gamecpp::mrecord::execute`], unframed).
pub fn execute(m: usize) {
    if kind(m) == EE_NETMSG_KIND_ENGINE {
        return;
    }
    crate::gamecpp::mrecord::execute(m, 0)
}

/// `NEMessage::ConvertMemoryToMessage(data)`: the message of the type at `data[1]` (the original's factory: the
/// engine's types 0x20..0x3c, the game's 0x41..0xfd; NULL for any other).
///
/// # Safety
/// `data` holds a received message (NULL fails the check).
pub(crate) unsafe fn convert_memory(data: *mut u8) -> *mut c_void {
    super::netrecord::verify_at(!data.is_null(), 31, c"inMemory != NULL");
    match *data.add(1) {
        0x20..=0x3c => super::netrecord::build(data) as *mut c_void,
        0x41..=0xfd => crate::gamecpp::entry::build_ee_msg(data),
        _ => std::ptr::null_mut(),
    }
}

/// `NEMRecord::Value(i)` of an engine message.
fn value(m: usize, i: u32) -> usize {
    super::netrecord::value(m, i)
}

/// `AddPlayerInput(input)`.
fn add_input(m: usize, input: usize) -> i32 {
    super::netrecord::add_player_input(m, input)
}

/// The transfer message's (fixed) size (`NEMRecord::XferExportSize`).
fn xfer_export_size() -> u32 {
    ee_netmsg_fixed_size(ee_netmsg_ne_type(NEMessageID::kNetMessageXferMessage as u8).class_id)
}

// ---- the C++ file calls of the hosts (ee_base fs cppfile.rs: by the file's kind)

use ee_base::fs::cppfile as f;

/// The client's calls out to the engine (`NESynchronousClient::GameHost`'s default): the messages, the transfer's
/// file; 0 for an op none of these answer.
///
/// # Safety
/// The arguments as each op of `EeNetClOp` says.
pub unsafe fn ee_lle_ne_client_host(
    _client: *mut c_void,
    op: EeNetClOp,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> isize {
    use EeNetClOp as O;
    match op {
        O::XferExportSize => xfer_export_size() as isize,
        O::MsgType => message_type(a) as isize,
        O::MsgCountsTowardsThrottle => counts_towards_throttle(a) as isize,
        O::MsgCanSendWhilePaused => can_send_while_paused(a) as isize,
        O::MsgIsAvailableToSend => is_available_to_send(a) as isize,
        O::MsgSetOriginatingSlot => {
            set_originating_slot(a, b as u8);
            0
        }
        O::MsgSetForSpecificSlot => {
            with_header(a, |h| h.for_specific_slot = b as u8);
            0
        }
        O::MsgS2awId => s2aw_id(a, &mut *(b as *mut u32)) as isize,
        O::MsgGet => value(a, b as u32) as isize,
        O::MsgNew => {
            make_fixed(a as u8, if c == 0 { &[] } else { core::slice::from_raw_parts(b as *const u32, c) }) as isize
        }
        O::MsgImport => super::netrecord::new_from(a as *mut u8) as isize,
        O::MsgAddInput => add_input(a, b) as isize,
        O::MsgExportNew => {
            export(a, &mut *(b as *mut *mut u8), &mut *(c as *mut u32));
            0
        }
        O::BytesFree => {
            bytes_delete(a as *mut u8);
            0
        }
        O::FsWrite => f::file_write(a as *mut c_void, b as *const u8, c as u32, d as *mut u32) as isize,
        O::FsClose => {
            f::file_close(a as *mut c_void);
            0
        }
        O::FsDelete => {
            f::file_delete(a as *mut c_void);
            0
        }
        // (ProcessLocalUserInput: the Rust client's own, ee_net client.rs local_user_input; FsFree and the game's
        // calls: GameHost)
        _ => 0,
    }
}

/// The server's calls out to the engine (`NESynchronousServer::GameHost`'s default): the messages; 0 for an op
/// none of these answer.
///
/// # Safety
/// The arguments as each op of `EeNetSvOp` says.
pub unsafe fn ee_lle_ne_server_host(
    _server: *mut c_void,
    op: EeNetSvOp,
    a: usize,
    b: usize,
    c: usize,
    _d: usize,
) -> isize {
    use EeNetSvOp as O;
    match op {
        O::SimMode => ee_base::plat_core::sim::gPlatSimMode.get() as isize,
        O::MsgType => message_type(a) as isize,
        O::MsgSetOriginatingSlot => {
            set_originating_slot(a, b as u8);
            0
        }
        O::MsgSetForSpecificSlot => {
            with_header(a, |h| h.for_specific_slot = b as u8);
            0
        }
        O::MsgCanSendWhilePaused => can_send_while_paused(a) as isize,
        O::MsgIsAvailableToSend => is_available_to_send(a) as isize,
        O::MsgSlot => originating_slot(a) as isize,
        O::MsgGet => value(a, b as u32) as isize,
        O::MsgNew => {
            make_fixed(a as u8, if c == 0 { &[] } else { core::slice::from_raw_parts(b as *const u32, c) }) as isize
        }
        O::MsgTickResponseInput => {
            let mut found = 0usize;
            let r = super::netrecord::player_input(a, b as u32, &mut found);
            if r == 0 {
                *(c as *mut usize) = found;
            }
            r as isize
        }
        O::MsgAddInput => add_input(a, b) as isize,
        O::MsgSetS2awId => {
            set_s2aw_id(a, b as u32);
            0
        }
        O::MsgExportNew => {
            export(a, &mut *(b as *mut *mut u8), &mut *(c as *mut u32));
            0
        }
        O::BytesFree => {
            bytes_delete(a as *mut u8);
            0
        }
        _ => 0,
    }
}

/// The message manager's calls out that reach the engine (`NESynchronousServer::GameMessageManagerHost`'s default):
/// the messages, the published server's responses, a transfer's file spec (the manager's own copy); 0 for an op
/// none of these answer (ForceCt, LastCtMessageId, StartSendToAllAndWait and Time are the Rust server's; MsgSendTo,
/// MsgTick, ResetClientConnection and XferSend its host's, ee_net ffi_server.rs; FileClone and FileFree: GameHost).
///
/// # Safety
/// `server` is the C++ `NESynchronousServer`; the arguments as each op of `EeNetMmOp` says.
pub unsafe fn ee_lle_ne_mm_host(server: *mut c_void, op: EeNetMmOp, a: usize, b: usize, c: usize, _d: usize) -> isize {
    use EeNetMmOp as O;
    match op {
        O::MsgReference => {
            reference(a);
            0
        }
        O::MsgDereference => {
            release(a);
            0
        }
        O::MsgType => message_type(a) as isize,
        O::MsgIsResponse => is_response(a, b) as isize,
        O::MsgSlot => originating_slot(a) as isize,
        O::NewResponse => {
            // the sent message's first member: the tick's tick, the pause's or unpause's unique ID
            let sent = value(b, 0) as u32;
            let response = if a == NEMessageID::kNetMessageCommunicationsTick as usize {
                // NESynchronousCommunications' fields (its mComms, its first member: no vtable)
                let comms = *(server as *const usize);
                let get = |field| ee_net::net::ffi_comms::ee_net_comms_get(comms, field);
                let values = [
                    get(EeNetCommsField::CtsProcessed),
                    sent,
                    get(EeNetCommsField::AveragePhysicsUpdateTime) as u16 as u32,
                ];
                make_fixed(NEMessageID::kNetMessageCommunicationsTickResponse as u8, &values)
            } else {
                let t = if a == NEMessageID::kNetMessageUnPauseGame as usize {
                    NEMessageID::kNetMessageUnPauseGameResponse
                } else {
                    NEMessageID::kNetMessagePauseGameResponse
                };
                make_fixed(t as u8, &[sent])
            };
            set_originating_slot(response, NESlot::kSlotServer as u8);
            response as isize
        }
        O::FileIsOpen => f::file_is_open(a as *mut c_void) as isize,
        O::FileOpen => (f::file_open(a as *mut c_void, 1) == 0) as isize,
        O::FileClose => {
            f::file_close(a as *mut c_void);
            0
        }
        O::FileLength => {
            let mut length: u32 = 0;
            f::file_length(a as *mut c_void, &mut length);
            length as u32 as isize
        }
        O::FileRead => {
            let mut read: u32 = 0;
            if f::file_read(a as *mut c_void, b as *mut u8, 0x400, &mut read) != 0 {
                return -1;
            }
            read as u32 as isize
        }
        O::FileName => {
            let p = f::file_name(a as *mut c_void) as *const c_char;
            if p.is_null() || b == 0 || c == 0 {
                return 0;
            }
            let bytes = core::ffi::CStr::from_ptr(p).to_bytes();
            let n = bytes.len().min(c);
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), b as *mut u8, n);
            n as isize
        }
        _ => 0,
    }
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

pub fn read_xfer_head(msg: usize) -> (u32, u32) {
    with_xfer_block(msg, |head| {
        (u32::from_le_bytes(head[0..4].try_into().unwrap()), u32::from_le_bytes(head[4..8].try_into().unwrap()))
    })
}

/// The lag simulator's and the recorder's calls out that reach the engine (`QueueHost`, the server's and the
/// client's): the messages and the recording's file (the clock, the events, the threads, Verify, FpuStart and
/// FpuCheck are ee_net native.rs'; Deliver the owner's). Matches `ee_net::net::ffi::EeNetQHostFn`.
pub fn queue_host_safe(_ctx: usize, op: EeNetQOp, a: usize, b: usize, c: usize, _d: usize) -> isize {
    use EeNetQOp as O;
    let file = a as *mut c_void;
    // SAFETY: the host's contract (each op's pointers)
    unsafe {
        match op {
            O::MsgReference => {
                reference(a);
                0
            }
            O::MsgDereference => {
                release(a);
                0
            }
            O::MsgExportSize => export_size(a) as isize,
            O::MsgExport => {
                let bytes = export_msg_bytes(a);
                let n = bytes.len().min(c);
                if n != 0 {
                    core::ptr::copy_nonoverlapping(bytes.as_ptr(), b as *mut u8, n);
                }
                bytes.len() as isize
            }
            O::MsgFromBytes => convert_memory(a as *mut u8) as isize,
            O::FileCreate => f::file_create(file) as isize,
            O::FileDelete => f::file_delete(file) as isize,
            O::FileOpen => f::file_open(file, b as u32) as isize,
            O::FileClose => {
                f::file_close(file);
                0
            }
            O::FileWrite => {
                let mut written: u32 = 0;
                f::file_write(file, b as *const u8, c as u32, &mut written) as isize
            }
            O::FileWriteU32 => {
                let v = b as u32;
                f::file_write(file, core::ptr::from_ref(&v).cast(), 4, core::ptr::null_mut()) as isize
            }
            O::FileReadU32 => f::file_read(file, b as *mut u8, 4, core::ptr::null_mut()) as isize,
            O::FileRead => {
                let mut read: u32 = 0;
                f::file_read(file, b as *mut u8, c as u32, &mut read) as isize
            }
            _ => 0,
        }
    }
}
