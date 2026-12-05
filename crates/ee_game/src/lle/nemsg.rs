//! The network messages as Rust objects (LLE/UI round 7, from `src/Low-Level Engine/Network Engine/NEMessage.cpp` and
//! `Network Engine.cpp`, both gone): the calls the engine's server, client, message manager and queues make on a
//! message (`NEMessage`'s virtuals and members) answered by the message's kind, the type byte's
//! (`ee_netmsg_message_kind`): an engine message is an `NEMRecord` (netrecord.rs), a game message an `EEMRecord`
//! (gamecpp mrecord.rs). Game core round 23: the classes have no vtable; every call the C++ made on a message
//! (`NEMessage`'s members, inline in lle/NEMessage.h) is an export here, answered by the kind, and the last
//! `Dereference` deletes it by its kind. Only what needs the C++ class stays C++: the objects' construction and
//! deletion and the byte blocks' `new[]`/`delete[]`, the calls `NEMessage::RegisterKnownMessages` registers
//! (lle/NEMessage.h `kNECppCalls`), and the game's deletion (`EEMessage::RegisterKnownMessages`). The hosts' cases
//! are each the statement the C++ host made.
//!
//! The objects' layout (lle/NEMessage.h, ee/EEMessage.h): the reference count (a C `unsigned long`, at 0: no
//! vtable), then `NEMessage`'s four header bytes (type, for-specific slot, originating slot, reserved);
//! `NEMRecord`'s members at the next pointer boundary (a C++ static_assert pins them); `EEMessage`'s
//! `mFastSelectionID` and `mCanSendWhenOut` where the ABI puts them after the header (the C++ hands their address).

use core::ffi::{c_char, c_long, c_ulong, c_void};
use core::sync::atomic::{AtomicPtr, Ordering};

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
pub(crate) const TYPE_AT: usize = COUNT_AT + core::mem::size_of::<c_ulong>();
/// `NEMRecord::mRecord`'s offset (then `mStrings[2]`, `mPlayerInputs`).
pub(crate) const RECORD_FIELDS_AT: usize = (TYPE_AT + 4 + 7) & !7;

/// The C++ calls a message needs (lle/NEMessage.h `kNECppCalls`, registered by `NEMessage::RegisterKnownMessages`).
#[repr(C)]
pub struct EeNeCppCalls {
    /// `new unsigned char[size]`
    pub bytes_new: unsafe extern "C" fn(size: usize) -> *mut u8,
    /// `delete[] bytes`
    pub bytes_delete: unsafe extern "C" fn(bytes: *mut u8),
}

static CPP: AtomicPtr<EeNeCppCalls> = AtomicPtr::new(core::ptr::null_mut());

/// Registers the C++ calls (`NEMessage::RegisterKnownMessages`).
///
/// # Safety
/// `calls` lives as long as the program.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_cpp_register(calls: *const EeNeCppCalls) {
    CPP.store(calls as *mut EeNeCppCalls, Ordering::Release);
}

/// A game message's calls when it is not the game's (tests/net's ne_message_test stands in a game message of its
/// own, with `NEMessage`'s defaults for the rest: available, not while paused, counted, no wait ID, no response, no
/// body); not registered: `EEMRecord`'s (gamecpp mrecord.rs).
#[repr(C)]
pub struct EeNeGameCalls {
    /// `ExportSize()`
    pub export_size: unsafe extern "C" fn(message: *mut c_void) -> c_ulong,
    /// `ExportMessage(out, size)`
    pub export: unsafe extern "C" fn(message: *mut c_void, out: *mut *mut u8, size: *mut c_ulong),
    /// `GetMessageLabel()`
    pub label: unsafe extern "C" fn(message: *mut c_void) -> *const c_char,
    /// `delete message` (its last reference)
    pub free: unsafe extern "C" fn(message: *mut c_void),
}

static GAME: AtomicPtr<EeNeGameCalls> = AtomicPtr::new(core::ptr::null_mut());

/// Registers a game message's export calls in place of `EEMRecord`'s (the drivers' stand-in game messages).
///
/// # Safety
/// `calls` lives as long as the program.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_game_register(calls: *const EeNeGameCalls) {
    GAME.store(calls as *mut EeNeGameCalls, Ordering::Release);
}

fn game() -> Option<&'static EeNeGameCalls> {
    let g = GAME.load(Ordering::Acquire);
    // SAFETY: a registered table lives as long as the program
    (!g.is_null()).then(|| unsafe { &*g })
}

fn cpp() -> &'static EeNeCppCalls {
    let c = CPP.load(Ordering::Acquire);
    assert!(!c.is_null(), "NEMessage::RegisterKnownMessages has not run");
    // SAFETY: a registered table lives as long as the program
    unsafe { &*c }
}

/// `new NEMRecord(data)` (a Rust record, netrecord.rs).
pub fn make_from(data: *mut u8) -> usize {
    // SAFETY: received bytes of an engine type
    unsafe { super::netrecord::new_from(data) }
}

/// `new NEMRecord(type, values, count)`.
pub fn make_fixed(message_type: u8, values: *const u32, count: usize) -> usize {
    // SAFETY: the caller's `count` values
    let v: Vec<i64> = if count == 0 {
        Vec::new()
    } else {
        unsafe { core::slice::from_raw_parts(values, count) }.iter().map(|&x| i64::from(x)).collect()
    };
    // SAFETY: no strings
    unsafe { super::netrecord::new_filled(message_type, &v, &[]) }
}

/// `new unsigned char[size]`.
pub fn bytes_new(size: usize) -> *mut u8 {
    // SAFETY: the registered allocation
    unsafe { (cpp().bytes_new)(size) }
}

/// `delete[] bytes`.
pub fn bytes_delete(bytes: *mut u8) {
    // SAFETY: a block `bytes_new` (or the C++ `new[]`) made
    unsafe { (cpp().bytes_delete)(bytes) }
}

fn byte(m: usize, at: usize) -> u8 {
    // SAFETY: a live message (the callers' contract): its header bytes
    unsafe { *((m + at) as *const u8) }
}

fn set_byte(m: usize, at: usize, v: u8) {
    // SAFETY: as `byte`
    unsafe { *((m + at) as *mut u8) = v }
}

/// `GetType()`.
pub fn message_type(m: usize) -> u8 {
    byte(m, TYPE_AT)
}

/// `SetType(type)`.
pub fn set_message_type(m: usize, t: u8) {
    set_byte(m, TYPE_AT, t)
}

/// `GetForSpecificSlot()`.
pub fn for_specific_slot(m: usize) -> u8 {
    byte(m, TYPE_AT + 1)
}

/// `GetOriginatingSlot()`.
pub fn originating_slot(m: usize) -> u8 {
    byte(m, TYPE_AT + 2)
}

fn kind(m: usize) -> u8 {
    ee_netmsg_message_kind(message_type(m))
}

/// `SetOriginatingSlot(slot)`.
pub fn set_originating_slot(m: usize, slot: u8) {
    set_byte(m, TYPE_AT + 2, slot)
}

/// `EEGameMessageCast(m) != NULL`: a game type's message (an `EEMRecord`).
pub fn is_game(m: usize) -> bool {
    kind(m) == EE_NETMSG_KIND_GAME
}

/// `Reference()`.
pub fn reference(m: usize) {
    // SAFETY: a live message's count
    unsafe { *((m + COUNT_AT) as *mut c_ulong) += 1 }
}

/// `Dereference()`: the last reference deletes it, by its kind (the engine record and the game record are Rust's,
/// a driver's stand-in game message its registered deletion).
pub fn release(m: usize) {
    // SAFETY: a live message's count
    let count = unsafe { &mut *((m + COUNT_AT) as *mut c_ulong) };
    *count -= 1;
    if *count != 0 {
        return;
    }
    let message = m as *mut c_void;
    // SAFETY: the registered deletions, on the message whose last reference this was
    unsafe {
        if kind(m) == EE_NETMSG_KIND_ENGINE {
            super::netrecord::free(m)
        } else if let Some(g) = game() {
            (g.free)(message)
        } else {
            crate::gamecpp::mrecord::free_record(m)
        }
    }
}

/// `GetIsAvailableToSend()`: `EEMessage`'s `!gLocalPlayerOut || mCanSendWhenOut`, else `NEMessage`'s true.
pub fn is_available_to_send(m: usize) -> bool {
    if kind(m) != EE_NETMSG_KIND_GAME || game().is_some() {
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
        EE_NETMSG_KIND_GAME if game().is_none() => ee_netmsg_record_flags(t) & EE_NETMSG_RECORD_PAUSED != 0,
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
pub fn s2aw_id(m: usize, out: &mut c_ulong) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::s2aw_id(&mut super::netrecord::Native, m, out),
        // SAFETY: a live game message, a writable out
        EE_NETMSG_KIND_GAME if game().is_none() => unsafe {
            crate::gamecpp::mrecord::ee_gamecpp_mrecord_wait_id(m as *const c_void, out)
        },
        _ => false,
    }
}

/// `SetSendToAllAndWaitMessageID(id)`.
pub fn set_s2aw_id(m: usize, id: c_ulong) {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::set_s2aw_id(&mut super::netrecord::Native, m, id),
        EE_NETMSG_KIND_GAME if game().is_none() => {
            crate::gamecpp::mrecord::ee_gamecpp_mrecord_set_wait_id(m as *mut c_void, id)
        }
        _ => {}
    }
}

/// `IsResponse(other)`.
pub fn is_response(m: usize, other: usize) -> bool {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::is_response(&mut super::netrecord::Native, m, other),
        EE_NETMSG_KIND_GAME if game().is_none() => {
            crate::gamecpp::mrecord::ee_gamecpp_mrecord_is_response(m as *mut c_void, other as *mut c_void)
        }
        _ => false,
    }
}

/// `ExportSize()`.
pub fn export_size(m: usize) -> c_ulong {
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => super::netrecord::export_size(&mut super::netrecord::Native, m),
        _ => match game() {
            // SAFETY: the registered call on a live message
            Some(g) => unsafe { (g.export_size)(m as *mut c_void) },
            None => crate::gamecpp::mrecord::ee_gamecpp_msg_export_size(m as *mut c_void),
        },
    }
}

/// `ExportMessage(out, size)`: a new `new[]` block.
///
/// # Safety
/// The outs are writable.
pub unsafe fn export(m: usize, out: *mut *mut u8, size: *mut c_ulong) {
    // SAFETY: the function's contract
    unsafe {
        match kind(m) {
            EE_NETMSG_KIND_ENGINE => super::netrecord::export(&mut super::netrecord::Native, m, out, size),
            _ => match game() {
                Some(g) => (g.export)(m as *mut c_void, out, size),
                None => crate::gamecpp::mrecord::ee_gamecpp_msg_export(m as *mut c_void, out, size),
            },
        }
    }
}

/// `GetMessageLabel()`: the type's label (an engine record's, a game record's), or a stand-in's.
pub fn label(m: usize) -> *const c_char {
    let t = message_type(m);
    match kind(m) {
        EE_NETMSG_KIND_ENGINE => ee_netmsg_ne_type(t).label,
        _ => match game() {
            // SAFETY: the registered call on a live message
            Some(g) => unsafe { (g.label)(m as *mut c_void) },
            None => ee_sim::netmsg::records::ee_netmsg_record_label(t),
        },
    }
}

/// `Execute()`: an engine record and a stand-in have no body; a game record runs its type's
/// ([`crate::gamecpp::mrecord::execute`], unframed).
pub fn execute(m: usize) {
    if kind(m) == EE_NETMSG_KIND_ENGINE || game().is_some() {
        return;
    }
    crate::gamecpp::mrecord::execute(m, 0)
}

// ---- `NEMessage`'s members (lle/NEMessage.h's inline members call these; `m` a live message in each)

/// `Reference()`.
///
/// # Safety
/// `m` is a live message.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_reference(m: *mut c_void) {
    reference(m as usize)
}
/// `Dereference()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_release(m: *mut c_void) {
    release(m as usize)
}
/// `Execute()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_execute(m: *mut c_void) {
    execute(m as usize)
}
/// `GetIsAvailableToSend()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_available(m: *const c_void) -> bool {
    is_available_to_send(m as usize)
}
/// `GetCanSendWhilePaused()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_paused(m: *const c_void) -> bool {
    can_send_while_paused(m as usize)
}
/// `GetCountsTowardsPlayerInputThrottle()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_throttle(m: *const c_void) -> bool {
    counts_towards_throttle(m as usize)
}
/// `GetSendToAllAndWaitMessageID(out)`.
///
/// # Safety
/// As [`ee_ne_msg_reference`]; `out` is writable.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_s2aw_id(m: *const c_void, out: *mut c_ulong) -> bool {
    // SAFETY: the caller's out
    s2aw_id(m as usize, unsafe { &mut *out })
}
/// `SetSendToAllAndWaitMessageID(id)`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_set_s2aw_id(m: *mut c_void, id: c_ulong) {
    set_s2aw_id(m as usize, id)
}
/// `IsResponse(other)`.
///
/// # Safety
/// `m` and `other` are live messages.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_is_response(m: *mut c_void, other: *mut c_void) -> bool {
    is_response(m as usize, other as usize)
}
/// `ExportSize()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_export_size(m: *mut c_void) -> c_ulong {
    export_size(m as usize)
}
/// `ExportMessage(out, size)`.
///
/// # Safety
/// As [`ee_ne_msg_reference`]; the outs are writable.
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_export(m: *mut c_void, out: *mut *mut u8, size: *mut c_ulong) {
    // SAFETY: the caller's outs
    unsafe { export(m as usize, out, size) }
}
/// `GetMessageLabel()`.
///
/// # Safety
/// As [`ee_ne_msg_reference`].
#[no_mangle]
pub unsafe extern "C" fn ee_ne_msg_label(m: *const c_void) -> *const c_char {
    label(m as usize)
}

/// `NEMessage::ConvertMemoryToMessage(data)`: the registered builder's message (NULL for a type with none).
///
/// # Safety
/// `data` holds a received message (NULL fails the check).
#[no_mangle]
pub unsafe extern "C" fn ee_ne_convert_memory(data: *mut u8) -> *mut c_void {
    super::netrecord::verify_at(!data.is_null(), 31, c"inMemory != NULL");
    // SAFETY: the function's contract
    unsafe { ee_sim::netmsg::ne_records::ee_netmsg_build(data) }
}

/// `NEMRecord::Value(i)` of an engine message.
fn value(m: usize, i: u32) -> usize {
    super::netrecord::value(&mut super::netrecord::Native, m, i)
}

/// `AddPlayerInput(input)`.
fn add_input(m: usize, input: usize) -> c_long {
    super::netrecord::add_player_input(&mut super::netrecord::Native, m, input)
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
#[no_mangle]
pub unsafe extern "C" fn ee_lle_ne_client_host(
    _client: *mut c_void,
    op: EeNetClOp,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> isize {
    use EeNetClOp as O;
    // SAFETY: the function's contract (each op's pointers)
    unsafe {
        match op {
            O::XferExportSize => xfer_export_size() as isize,
            O::MsgType => message_type(a) as isize,
            O::MsgCountsTowardsThrottle => counts_towards_throttle(a) as isize,
            O::MsgCanSendWhilePaused => can_send_while_paused(a) as isize,
            O::MsgIsAvailableToSend => is_available_to_send(a) as isize,
            O::MsgSetOriginatingSlot => {
                set_byte(a, TYPE_AT + 2, b as u8);
                0
            }
            O::MsgSetForSpecificSlot => {
                set_byte(a, TYPE_AT + 1, b as u8);
                0
            }
            O::MsgS2awId => s2aw_id(a, &mut *(b as *mut c_ulong)) as isize,
            O::MsgGet => value(a, b as u32) as isize,
            O::MsgNew => make_fixed(a as u8, b as *const u32, c) as isize,
            O::MsgImport => make_from(a as *mut u8) as isize,
            O::MsgAddInput => add_input(a, b) as isize,
            O::MsgExportNew => {
                export(a, b as *mut *mut u8, c as *mut c_ulong);
                0
            }
            O::BytesFree => {
                bytes_delete(a as *mut u8);
                0
            }
            O::FsWrite => f::file_write(a as *mut c_void, b as *const u8, c as c_ulong, d as *mut c_ulong) as isize,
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
}

/// The server's calls out to the engine (`NESynchronousServer::GameHost`'s default): the messages; 0 for an op
/// none of these answer.
///
/// # Safety
/// The arguments as each op of `EeNetSvOp` says.
#[no_mangle]
pub unsafe extern "C" fn ee_lle_ne_server_host(
    _server: *mut c_void,
    op: EeNetSvOp,
    a: usize,
    b: usize,
    c: usize,
    _d: usize,
) -> isize {
    use EeNetSvOp as O;
    // SAFETY: the function's contract (each op's pointers)
    unsafe {
        match op {
            O::SimMode => ee_base::plat_core::sim::gPlatSimMode.get() as isize,
            O::MsgType => message_type(a) as isize,
            O::MsgSetOriginatingSlot => {
                set_byte(a, TYPE_AT + 2, b as u8);
                0
            }
            O::MsgSetForSpecificSlot => {
                set_byte(a, TYPE_AT + 1, b as u8);
                0
            }
            O::MsgCanSendWhilePaused => can_send_while_paused(a) as isize,
            O::MsgIsAvailableToSend => is_available_to_send(a) as isize,
            O::MsgSlot => originating_slot(a) as isize,
            O::MsgGet => value(a, b as u32) as isize,
            O::MsgNew => make_fixed(a as u8, b as *const u32, c) as isize,
            O::MsgTickResponseInput => {
                let mut found = 0usize;
                let r = super::netrecord::player_input(&mut super::netrecord::Native, a, b as c_ulong, &mut found);
                if r == 0 {
                    *(c as *mut usize) = found;
                }
                r as isize
            }
            O::MsgAddInput => add_input(a, b) as isize,
            O::MsgSetS2awId => {
                set_s2aw_id(a, b as c_ulong);
                0
            }
            O::MsgExportNew => {
                export(a, b as *mut *mut u8, c as *mut c_ulong);
                0
            }
            O::BytesFree => {
                bytes_delete(a as *mut u8);
                0
            }
            _ => 0,
        }
    }
}

/// The message manager's calls out that reach the engine (`NESynchronousServer::GameMessageManagerHost`'s default):
/// the messages, the published server's responses, a transfer's file spec (the manager's own copy); 0 for an op
/// none of these answer (ForceCt, LastCtMessageId, StartSendToAllAndWait and Time are the Rust server's; MsgSendTo,
/// MsgTick, ResetClientConnection and XferSend its host's, ee_net ffi_server.rs; FileClone and FileFree: GameHost).
///
/// # Safety
/// `server` is the C++ `NESynchronousServer`; the arguments as each op of `EeNetMmOp` says.
#[no_mangle]
pub unsafe extern "C" fn ee_lle_ne_mm_host(
    server: *mut c_void,
    op: EeNetMmOp,
    a: usize,
    b: usize,
    c: usize,
    _d: usize,
) -> isize {
    use EeNetMmOp as O;
    // SAFETY: the function's contract (each op's pointers)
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
                    make_fixed(NEMessageID::kNetMessageCommunicationsTickResponse as u8, values.as_ptr(), values.len())
                } else {
                    let t = if a == NEMessageID::kNetMessageUnPauseGame as usize {
                        NEMessageID::kNetMessageUnPauseGameResponse
                    } else {
                        NEMessageID::kNetMessagePauseGameResponse
                    };
                    make_fixed(t as u8, &sent, 1)
                };
                set_byte(response, TYPE_AT + 2, NESlot::kSlotServer as u8);
                response as isize
            }
            O::FileIsOpen => f::file_is_open(a as *mut c_void) as isize,
            O::FileOpen => (f::file_open(a as *mut c_void, 1) == 0) as isize,
            O::FileClose => {
                f::file_close(a as *mut c_void);
                0
            }
            O::FileLength => {
                let mut length: c_ulong = 0;
                f::file_length(a as *mut c_void, &mut length);
                length as u32 as isize
            }
            O::FileRead => {
                let mut read: c_ulong = 0;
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
}

/// Safe helper: exports `msg` to a `Vec<u8>` and frees the C++ buffer.
pub fn export_msg_bytes(msg: usize) -> Vec<u8> {
    let mut ptr: *mut u8 = core::ptr::null_mut();
    let mut size: c_ulong = 0;
    // SAFETY: `msg` is a live `NEMessage`.
    unsafe {
        export(msg, &mut ptr, &mut size);
        if ptr.is_null() || size == 0 {
            if !ptr.is_null() {
                bytes_delete(ptr);
            }
            return Vec::new();
        }
        let out = core::slice::from_raw_parts(ptr, size as usize).to_vec();
        bytes_delete(ptr);
        out
    }
}

/// Safe helper: copies `data` into `NEMXferMessage`'s data buffer (member 2).
pub fn copy_xfer_block(msg: usize, data: &[u8]) {
    if data.is_empty() {
        return;
    }
    // SAFETY: `msg` is a freshly allocated `NEMXferMessage` with space for `data.len()` bytes.
    unsafe {
        let dst = value(msg, 2) as *mut u8;
        if !dst.is_null() {
            core::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
        }
    }
}

/// Safe helper: reads `(xfer_id, file_size)` from the first 8 bytes of `NEMXferMessage`'s data buffer (member 2).
pub fn read_xfer_head(msg: usize) -> (u32, u32) {
    // SAFETY: `msg` is a received `NEMXferMessage` with at least 8 bytes of header data.
    unsafe {
        let data = value(msg, 2) as *const u8;
        let head = core::slice::from_raw_parts(data, 8);
        (u32::from_le_bytes(head[0..4].try_into().unwrap()), u32::from_le_bytes(head[4..8].try_into().unwrap()))
    }
}

/// Safe adapter for `ee_lle_ne_queue_host` matching `ee_net::net::ffi::EeNetQHostFn`.
pub fn queue_host_safe(ctx: usize, op: EeNetQOp, a: usize, b: usize, c: usize, d: usize) -> isize {
    // SAFETY: `ctx` is a live `EEServer`/`EEClient` pointer.
    unsafe { ee_lle_ne_queue_host(ctx as *mut c_void, op, a, b, c, d) }
}

/// The lag simulator's and the recorder's calls out that reach the engine (`QueueHost`, the server's and the
/// client's): the messages and the recording's file (the clock, the events, the threads, Verify, FpuStart and
/// FpuCheck are ee_net native.rs'; Deliver the owner's).
///
/// # Safety
/// The arguments as each op of `EeNetQOp` says.
#[no_mangle]
pub unsafe extern "C" fn ee_lle_ne_queue_host(
    _owner: *mut c_void,
    op: EeNetQOp,
    a: usize,
    b: usize,
    c: usize,
    _d: usize,
) -> isize {
    use EeNetQOp as O;
    let file = a as *mut c_void;
    // SAFETY: the function's contract (each op's pointers)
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
                let mut data: *mut u8 = core::ptr::null_mut();
                let mut size: c_ulong = 0;
                export(a, &mut data, &mut size);
                if !data.is_null() {
                    core::ptr::copy_nonoverlapping(data, b as *mut u8, (size as usize).min(c));
                }
                bytes_delete(data);
                size as isize
            }
            O::MsgFromBytes => ee_ne_convert_memory(a as *mut u8) as isize,
            O::FileCreate => f::file_create(file) as isize,
            O::FileDelete => f::file_delete(file) as isize,
            O::FileOpen => f::file_open(file, b as c_ulong) as isize,
            O::FileClose => {
                f::file_close(file);
                0
            }
            O::FileWrite => {
                let mut written: c_ulong = 0;
                f::file_write(file, b as *const u8, c as c_ulong, &mut written) as isize
            }
            O::FileWriteU32 => {
                let v = b as u32;
                f::file_write(file, (&v as *const u32).cast(), 4, core::ptr::null_mut()) as isize
            }
            O::FileReadU32 => f::file_read(file, b as *mut u8, 4, core::ptr::null_mut()) as isize,
            O::FileRead => {
                let mut read: c_ulong = 0;
                f::file_read(file, b as *mut u8, c as c_ulong, &mut read) as isize
            }
            _ => 0,
        }
    }
}
