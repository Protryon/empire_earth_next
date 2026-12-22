//! `NESynchronousServer` whole (the original NESynchronousServer.cpp, LLE 0x10047400..0x10049eee, with its inline
//! members; PORT_LEARNINGS "LLE Network Engine, round 4"): the lock-step multiplayer server. Its main thread
//! ("CommMain") starts, pauses and stops the game, hands the clients' packets to the recorder, waits for the answers to
//! a send-to-all-and-wait (resending, then booting the laggers) and for reconnecting clients; its send thread
//! ("CommSend") sends a communications tick every send interval (`send_communications_tick`, the lock-step heart: the
//! inputs queued since the last tick, the physics ticks it lets run, the checksums it asks for); its transfer thread
//! ("CommXfer") pumps the queued file transfers. The message manager (`msgmgr`), the tuning (`tune`) and the recorder
//! (`recplay`) are this object's own; their calls out that reach the server are its methods.
//!
//! The original's critical sections are re-entrant locks held where it held them (the tick across its whole send;
//! the send-to-all-and-wait queue across the tick and the main thread's answer; pause and unpause; the incoming
//! inputs); the queues are reached only under them and never across a call out. Every other field is an atomic: the
//! original shared them between its threads without a lock. The C++ class keeps the type callers hold, its virtual
//! members (the game's `EEServer` overrides them), the base class's fields and the published name, all reached
//! through the host.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use ee_base::fs;

use crate::net::msgmgr::{Host as ManagerCalls, MsgMgr, BLOCK};
use crate::net::qhost::*;
use crate::net::recplay::RecPlay;
use crate::net::tune::{f32_to_u32, Field as TuField, Tune, TuneHost};
use parking_lot::ReentrantMutex;

/// The lock outlives a server lookup, including removal during a callback.
pub type TickGuard = parking_lot::ArcReentrantMutexGuard<parking_lot::RawMutex, parking_lot::RawThreadId, ()>;

pub use crate::net::comms::Comms;
pub use crate::net::ffi_comms::EeNetCommsField as BaseField;
pub use crate::net::ffi_server::{
    EeNetSvEvent as SvEvent, EeNetSvGet as SvGet, EeNetSvMsgFlag as MsgFlag, EeNetSvSet as SvSet,
};

/// `ESVERIFY_AT`'s unit for this file (QHost::verify)
pub const UNIT: u32 = 4;

/// The server's own slot, and none
pub const SLOT_SERVER: u8 = 0xfe;
pub const SLOT_NONE: u8 = 0xff;

/// The thread kinds this object starts (`QHost::thread_new`; 0 to 5 are the queues' and the client's)
pub const THREAD_SV_PLAYBACK: u32 = 6;
pub const THREAD_SV_MAIN: u32 = 7;
pub const THREAD_SV_SEND: u32 = 8;
pub const THREAD_SV_XFER: u32 = 9;

// the game states (NEServerGameState)
pub const STATE_OPEN: u8 = 0;
pub const STATE_CLOSED: u8 = 1;
pub const STATE_RUNNING: u8 = 3;
pub const STATE_PAUSED: u8 = 4;

// message types (rust/net/msgid.h)
pub const MSG_ADD_PLAYER_RESPONSE: u8 = 0x21;
pub const MSG_CLIENT_CONNECTION_REQUEST: u8 = 0x22;
pub const MSG_CLIENT_DISCONNECTION_NOTIFICATION: u8 = 0x24;
pub const MSG_COMMUNICATIONS_TICK_RESPONSE: u8 = 0x27;
pub const MSG_PLAYER_CONNECTION_CHECK_RESPONSE: u8 = 0x2a;
pub const MSG_START_GAME_RESPONSE: u8 = 0x2e;
pub const MSG_STOP_GAME_RESPONSE: u8 = 0x30;
pub const MSG_WORLD_DATABASE_CHECKSUM_RESPONSE: u8 = 0x32;
pub const MSG_PAUSE_GAME: u8 = 0x33;
pub const MSG_PAUSE_GAME_RESPONSE: u8 = 0x34;
pub const MSG_UNPAUSE_GAME: u8 = 0x35;
pub const MSG_UNPAUSE_GAME_RESPONSE: u8 = 0x36;
pub const MSG_CLIENT_RECONNECTION_REQUEST: u8 = 0x37;
// the messages the server makes
pub const MSG_COMMUNICATIONS_TICK: u8 = 0x26;
pub const MSG_PLAYER_CONNECTION_CHECK: u8 = 0x29;
pub const MSG_REMOVE_PLAYER: u8 = 0x2b;
pub const MSG_STOP_GAME: u8 = 0x2f;
pub const MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE: u8 = 0x38;
pub const MSG_SERVER_IS_ALIVE: u8 = 0x3a;

// the members the server reads (NEMRecord's numbering: ee_netmsg engine.rs's wire order)
/// the tick response's last tick processed, its average physics tick time and its players' inputs (their count)
const TICK_RESPONSE_LAST_CT: u32 = 0;
const TICK_RESPONSE_PHYSICS_TIME: u32 = 2;
const TICK_RESPONSE_INPUTS: u32 = 3;
/// the checksum response's tick and checksum
const CHECKSUM_RESPONSE_TICK: u32 = 0;
const CHECKSUM_RESPONSE_CHECKSUM: u32 = 1;
/// the reconnection request's tick
const RECONNECTION_REQUEST_CT: u32 = 0;

/// A received packet's buffer (`unsigned char theBuffer[0x200]`)
const PACKET_SIZE: usize = 0x200;
/// A tick's packet: its inputs stop before their export reaches it (with 0x1c bytes of header)
const TICK_PACKET: u32 = 0x240;

/// The server's calls out besides the queues' (`QHost`): the engine, the protocol and its server, the messages, the
/// message manager's calls that reach the C++ and the C++ class's virtual members.
pub trait ServerHost: QHost {
    /// `TSEvent::WaitAny`
    fn wait_any(&self, events: &[&Self::Event], timeout: u32) -> WaitAny;
    /// Real-time (unscaled) millisecond clock for transport timeouts, pings, and RTT measurement.
    fn real_time(&self) -> u32 {
        self.time()
    }
    /// Real-time (unscaled) `TSEvent::WaitAny` for transport timeouts.
    fn wait_any_real(&self, events: &[&Self::Event], timeout: u32) -> WaitAny {
        self.wait_any(events, timeout)
    }
    /// `SetPriority(TimeCritical)`
    fn thread_priority(&self, t: &Self::Thread);
    /// `PlatSleep(ms)`
    fn sleep(&self, ms: u32);
    /// Real-time (unscaled) sleep for transport transfer pacing.
    fn sleep_real(&self, ms: u32) {
        self.sleep(ms);
    }
    /// `SIM_MODE` (TEST ONLY: the headless simulation's physics thread sends the ticks)
    fn sim_mode(&self) -> bool;
    /// The message manager's calls out that leave the server (NESynchronousServer::MessageManagerHost's)
    fn manager(&self) -> &dyn ManagerHost<File = Self::File>;

    /// `NEProtocol::GetCount()`
    fn protocol_count(&self) -> u32;
    /// `NEProtocol::GetProtocol(0, out)`
    fn protocol_get(&self, out: &mut usize) -> i32;
    /// `Publish("EEService", mName, 2, input, xfer input, xfer accept, out, allow, announce, adapter)` (the name, the
    /// announcement and the adapter are the C++ constructor's)
    fn publish(&self, protocol: usize, events: [&Self::Event; 3], server: &mut usize, allow: bool) -> i32;
    /// `AllowNewConnections(server, allow)`
    fn allow_new_connections(&self, protocol: usize, server: usize, allow: bool);
    /// `AcceptForXfer(server, connection)` (the connection a local the original never read)
    fn accept_for_xfer(&self, protocol: usize, server: usize);
    /// `SearchForGame(UString("Anything"), UString("EEService"), start)`
    fn search_for_game(&self, protocol: usize, start: bool) -> i32;
    /// `NEServer::SendTo(slot, data, size)`
    fn server_send_to(&self, server: usize, slot: u8, data: &mut [u8]) -> i32;
    /// `NEServer::ReceiveFrom(size, buffer, size out, index out)`
    fn server_receive_from(&self, server: usize, buf: &mut [u8], size: &mut u32, index: &mut u32) -> i32;
    /// `NEServer::Close()`
    fn server_close(&self, server: usize);

    fn msg_type(&self, m: Msg) -> u8;
    /// `SetForSpecificSlot` (false) or `SetOriginatingSlot` (true)
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8);
    fn msg_flag(&self, m: Msg, f: MsgFlag) -> bool;
    /// `GetOriginatingSlot()` (any message)
    fn msg_slot(&self, m: Msg) -> u8;
    /// an engine message's member `i` (`NEMRecord`'s numbering): its value, the players' inputs' count for the inputs
    fn msg_get(&self, m: Msg, i: u32) -> u32;
    /// a new engine message of a type (`new NEMRecord(type, values)`): its fixed members in record order
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Msg;
    /// `NEMCommunicationsTickResponse::GetPlayerInput(i, out)`
    fn msg_tick_response_input(&self, m: Msg, i: u32, out: &mut Msg) -> i32;
    /// `NEMCommunicationsTick::AddPlayerInput(input)`
    fn msg_add_input(&self, tick: Msg, input: Msg) -> i32;
    /// `SetSendToAllAndWaitMessageID(id)`
    fn msg_set_s2aw_id(&self, m: Msg, id: u32);
    /// `ExportMessage`: exported bytes of `m`
    fn msg_export_bytes(&self, m: Msg) -> Vec<u8>;
    /// Optional cleanup hook after broadcasting an exported message (used by golden replay tests).
    fn bytes_free(&self) {}

    // the C++ class's virtual members (the game's EEServer)
    fn boot_player(&self, slot: u8, was_booted: bool, game_is_exiting: bool);
    fn server_slot28(&self) -> bool;
    fn is_migrating(&self) -> bool;
    fn before_removing_players(&self);
    fn handle_reconnect_wait_timed_out(&self);
    fn player_send_to_slot(&self, player: u8) -> u8;
    fn filter_player_input(&self, m: Msg) -> bool;
    fn prepare_local_input(&self, m: Msg);
    fn is_player_present(&self, player: u8) -> bool;
    fn report_laggers(&self, slots: &[u8], warning: bool);
    fn process_system_message(&self, m: Msg);

    /// TEST ONLY (the test profile's fixture, `commhold`): the physics tick the communications ticks are to let the
    /// physics run no further than, the server standing at `pt` (a tick past it goes out with its inputs and fewer
    /// or no PTs); `None` in a production game.
    fn test_physics_tick_hold(&self, _pt: u32) -> Option<u32> {
        None
    }
}

/// The message manager's calls out that leave the server (`msgmgr::Host` but the server's own fields, which
/// [`Back`] answers): the messages, the protocol server, the game and the transfer files.
pub trait ManagerHost {
    /// A transfer's file (`FSFileSpec*`): the spec queued and the manager's own copy of it.
    type File;
    fn msg_reference(&self, m: Msg);
    fn msg_dereference(&self, m: Msg);
    fn msg_type(&self, m: Msg) -> u8;
    /// `sent->IsResponse(resp)`
    fn msg_is_response(&self, sent: Msg, resp: Msg) -> bool;
    /// `GetOriginatingSlot()`
    fn msg_slot(&self, m: Msg) -> u8;
    /// The message exported and sent to `slot` by the protocol server's `SendTo`: its result
    fn msg_send_to(&self, slot: u8, m: Msg) -> u32;
    /// `GetCurrentCommunicationsTick()`
    fn msg_tick(&self, m: Msg) -> u32;
    /// The response of a kind (tick, pause, unpause) to the server's message, from the server's slot (one reference)
    fn new_response(&self, kind: u8, m: Msg) -> Msg;
    /// `ProcessSystemMessage(m)`
    fn process_system_message(&self, m: Msg);
    /// `ResetClientConnection(slot)`
    fn reset_client_connection(&self, slot: u8);
    /// `HandleXferStatus(slot, percent, id, status)`
    fn xfer_status(&self, slot: u8, percent: u8, id: u32, status: u8);
    /// An `NEMXferMessage` sent to `slot`: whether it went
    fn xfer_send(&self, slot: u8, status: u8, data: &[u8]) -> bool;
    /// A copy of the transfer's `FSFileSpec`
    fn file_clone(&self, spec: Self::File) -> Self::File;
    fn file_free(&self, f: Self::File);
    fn file_is_open(&self, f: Self::File) -> bool;
    /// `Open(kFileAccessRead) == kErrorOK`
    fn file_open(&self, f: Self::File) -> bool;
    fn file_close(&self, f: Self::File);
    fn file_length(&self, f: Self::File) -> u32;
    /// One block read: its size, `None` when the read failed
    fn file_read(&self, f: Self::File, buf: &mut [u8; BLOCK]) -> Option<u32>;
    /// The file's name (at most 512 bytes)
    fn file_name(&self, f: Self::File) -> Vec<u8>;
}

/// A weak pointer back to the server for the objects it owns (it frees them first)
pub struct Back<H: ServerHost + 'static> {
    srv: Weak<Server<H>>,
}

impl<H: ServerHost> Back<H> {
    fn s(&self) -> Arc<Server<H>> {
        self.srv.upgrade().expect("server outlives its owned objects")
    }
}

/// The message manager's calls out: the server's fields here, the rest the host's [`ManagerHost`]
impl<H: ServerHost> ManagerCalls for Back<H> {
    type File = H::File;
    fn msg_reference(&self, m: Msg) {
        self.s().host.manager().msg_reference(m)
    }
    fn msg_dereference(&self, m: Msg) {
        self.s().host.manager().msg_dereference(m)
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.s().host.manager().msg_type(m)
    }
    fn msg_is_response(&self, sent: Msg, resp: Msg) -> bool {
        self.s().host.manager().msg_is_response(sent, resp)
    }
    fn msg_slot(&self, m: Msg) -> u8 {
        self.s().host.manager().msg_slot(m)
    }
    fn msg_send_to(&self, slot: u8, m: Msg) -> u32 {
        self.s().host.manager().msg_send_to(slot, m)
    }
    fn msg_tick(&self, m: Msg) -> u32 {
        self.s().host.manager().msg_tick(m)
    }
    fn new_response(&self, kind: u8, m: Msg) -> Msg {
        self.s().host.manager().new_response(kind, m)
    }
    // the base class's fields
    fn last_tick(&self) -> i32 {
        self.s().comms.last_tick_received()
    }
    fn set_last_tick(&self, tick: u32) {
        self.s().comms.set(BaseField::LastTickReceived, tick);
    }
    fn cts_processed(&self) -> u32 {
        self.s().comms.get(BaseField::CtsProcessed)
    }
    fn avg_physics(&self) -> u32 {
        self.s().comms.get(BaseField::AveragePhysicsUpdateTime)
    }
    fn process_system_message(&self, m: Msg) {
        self.s().host.manager().process_system_message(m)
    }
    fn force_ct(&self) {
        let s = self.s();
        s.host.event_set(s.ev(EV_SEND_FORCE_CT));
    }
    fn last_ct_message_id(&self) -> u32 {
        self.s().last_ct_message_id.load(SeqCst)
    }
    fn start_send_to_all_and_wait(&self, number: u32, kind: u8, timeout: u32, retries: u32) {
        let s = self.s();
        s.s2aw_number.store(number, SeqCst);
        s.s2aw_type.store(kind, SeqCst);
        s.s2aw_timeout.store(timeout, SeqCst);
        s.s2aw_retries.store(retries, SeqCst);
        s.host.event_set(s.ev(EV_WAIT_FOR_RESPONSE));
    }
    fn time(&self) -> u32 {
        self.s().host.real_time()
    }
    fn reset_client_connection(&self, slot: u8) {
        self.s().host.manager().reset_client_connection(slot)
    }
    fn xfer_status(&self, slot: u8, percent: u8, id: u32, status: u8) {
        self.s().host.manager().xfer_status(slot, percent, id, status)
    }
    fn xfer_send(&self, slot: u8, status: u8, data: &[u8]) -> bool {
        self.s().host.manager().xfer_send(slot, status, data)
    }
    fn file_clone(&self, spec: H::File) -> H::File {
        self.s().host.manager().file_clone(spec)
    }
    fn file_free(&self, f: H::File) {
        self.s().host.manager().file_free(f)
    }
    fn file_is_open(&self, f: H::File) -> bool {
        self.s().host.manager().file_is_open(f)
    }
    fn file_open(&self, f: H::File) -> bool {
        self.s().host.manager().file_open(f)
    }
    fn file_close(&self, f: H::File) {
        self.s().host.manager().file_close(f)
    }
    fn file_length(&self, f: H::File) -> u32 {
        self.s().host.manager().file_length(f)
    }
    fn file_read(&self, f: H::File, buf: &mut [u8; BLOCK]) -> Option<u32> {
        self.s().host.manager().file_read(f, buf)
    }
    fn file_name(&self, f: H::File) -> Vec<u8> {
        self.s().host.manager().file_name(f)
    }
}

/// The tuning's calls out: the server's fields, events, message manager and the game
impl<H: ServerHost> TuneHost for Back<H> {
    fn get(&self, f: TuField) -> u32 {
        let s = self.s();
        match f {
            TuField::SendInterval => s.send_interval.load(SeqCst),
            TuField::SendIntervalIncrement => s.send_interval_increment.load(SeqCst),
            TuField::MaxSendInterval => s.max_send_interval.load(SeqCst),
            TuField::PTsPerSecond => s.pts_per_second.load(SeqCst) as u32,
            TuField::MaxPTsPerSecond => s.max_pts_per_second.load(SeqCst),
            TuField::MinPTsPerSecond => s.min_pts_per_second.load(SeqCst),
            TuField::CostFactor => s.cost_factor.load(SeqCst),
            TuField::DefaultSendInterval => s.default_send_interval.load(SeqCst),
            TuField::LastCtMessageId => s.last_ct_message_id.load(SeqCst),
            TuField::GameState => s.game_state.load(SeqCst) as u32,
            TuField::IsMultiplayerSession => s.comms.get(BaseField::IsMultiplayerSession),
            TuField::CurrentCommunicationsTick => s.current_ct.load(SeqCst),
            TuField::PTsPerCt => s.pts_per_ct.load(SeqCst) as u32,
        }
    }
    fn set(&self, f: TuField, value: u32) {
        let s = self.s();
        match f {
            TuField::SendInterval => s.send_interval.store(value, SeqCst),
            TuField::PTsPerSecond => s.pts_per_second.store(value as u8, SeqCst),
            TuField::PTsPerCt => s.pts_per_ct.store(value as u8, SeqCst),
            _ => {}
        }
    }
    fn event_set(&self, which: u32) {
        let s = self.s();
        let e = match which {
            0 => EV_CHANGE_SEND_INTERVAL,
            1 => EV_PAUSE_GAME,
            _ => EV_UNPAUSE_GAME,
        };
        s.signal(e);
    }
    fn mm_outstanding(&self, number: u32) -> u8 {
        self.s().mm().outstanding(number)
    }
    fn mm_highest_response_time(&self) -> u32 {
        self.s().mm().highest_response_time()
    }
    fn mm_highest_cpu(&self) -> u16 {
        self.s().mm().highest_cpu()
    }
    fn mm_lowest_ct(&self) -> u32 {
        self.s().mm().lowest_ct()
    }
    fn mm_resend(&self, number: u32) {
        self.s().mm().resend(number);
    }
    fn mm_who(&self, number: u32) -> u8 {
        self.s().mm().who_has_not_responded(number)
    }
    fn mm_who_next(&self, slot: u8, number: u32) -> u8 {
        self.s().mm().who_has_not_responded_next(slot, number)
    }
    fn mm_num_clients(&self) -> u8 {
        self.s().mm().num_clients()
    }
    fn mm_slowest_responder(&self) -> u8 {
        self.s().mm().slowest_responder()
    }
    fn mm_slowest_client_cpu(&self) -> u8 {
        self.s().mm().slowest_client_cpu()
    }
    fn mm_set_force_ct(&self, on: bool) {
        self.s().mm().set_force_ct(on)
    }
    fn unregister_slot(&self, slot: u8) {
        self.s().unregister_slot(slot)
    }
    fn before_removing_players(&self) {
        self.s().host.before_removing_players()
    }
    fn boot_player(&self, slot: u8, was_booted: bool, game_is_exiting: bool) {
        self.s().host.boot_player(slot, was_booted, game_is_exiting)
    }
    fn report_laggers(&self, slots: &[u8], warning: bool) {
        self.s().host.report_laggers(slots, warning)
    }
    fn remove_player_input(&self, slot: u8) {
        let s = self.s();
        // the player; not out of sync, not exiting, booted
        let m = s.host.msg_new(MSG_REMOVE_PLAYER, &[slot as u32, 0, 0, 1]);
        s.process_local_user_input(m, SLOT_NONE);
    }
}

/// The recorder's calls out: the server's, except that its callback is the server's method and its thread the
/// server's kind
impl<H: ServerHost> QHost for Back<H> {
    type Event = H::Event;
    type Thread = H::Thread;
    type File = H::File;
    fn time(&self) -> u32 {
        self.s().host.time()
    }
    fn verify(&self, unit: u32, line: u32) {
        self.s().host.verify(unit, line)
    }
    fn fpu_start(&self) {
        self.s().host.fpu_start()
    }
    fn fpu_check(&self) {
        self.s().host.fpu_check()
    }
    fn event_new(&self) -> H::Event {
        self.s().host.event_new()
    }
    fn event_free(&self, e: &H::Event) {
        self.s().host.event_free(e)
    }
    fn event_set(&self, e: &H::Event) {
        self.s().host.event_set(e)
    }
    fn event_clear(&self, e: &H::Event) {
        self.s().host.event_clear(e)
    }
    fn event_wait(&self, e: &H::Event, timeout: u32) -> Wait {
        self.s().host.event_wait(e, timeout)
    }
    fn thread_new(&self, _kind: u32, obj: usize) -> Option<H::Thread> {
        let s = self.s();
        let h = s.self_handle.load(SeqCst);
        s.host.thread_new(THREAD_SV_PLAYBACK, if h != 0 { h } else { obj })
    }
    fn thread_name(&self, t: &H::Thread, name: &str) {
        self.s().host.thread_name(t, name)
    }
    fn thread_free(&self, t: H::Thread) {
        self.s().host.thread_free(t)
    }
    fn msg_reference(&self, m: Msg) {
        self.s().host.msg_reference(m)
    }
    fn msg_dereference(&self, m: Msg) {
        self.s().host.msg_dereference(m)
    }
    fn msg_export_size(&self, m: Msg) -> u32 {
        self.s().host.msg_export_size(m)
    }
    fn msg_export(&self, m: Msg, buf: &mut [u8]) -> u32 {
        self.s().host.msg_export(m, buf)
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        self.s().host.msg_from_bytes(data)
    }
    fn deliver(&self, _kind: u32, m: Msg) -> i32 {
        self.s().record_playback_callback(m);
        0
    }
    fn file_create(&self, f: H::File) -> fs::Result<()> {
        self.s().host.file_create(f)
    }
    fn file_delete(&self, f: H::File) -> fs::Result<()> {
        self.s().host.file_delete(f)
    }
    fn file_open(&self, f: H::File, access: FileAccess) -> fs::Result<()> {
        self.s().host.file_open(f, access)
    }
    fn file_close(&self, f: H::File) {
        self.s().host.file_close(f)
    }
    fn file_write(&self, f: H::File, data: &[u8]) -> fs::Result<()> {
        self.s().host.file_write(f, data)
    }
    fn file_write_u32(&self, f: H::File, value: u32) -> fs::Result<()> {
        self.s().host.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: H::File, value: &mut u32) -> fs::Result<()> {
        self.s().host.file_read_u32(f, value)
    }
    fn file_read(&self, f: H::File, buf: &mut [u8]) -> fs::Result<usize> {
        self.s().host.file_read(f, buf)
    }
}

// the events, by the original's member order
const EV_CHANGE_SEND_INTERVAL: usize = 0;
const EV_INPUT_AVAILABLE: usize = 1;
const EV_XFER_INPUT_AVAILABLE: usize = 2;
const EV_XFER_ACCEPT: usize = 3;
const EV_XFER_STUFF_WAITING: usize = 4;
const EV_XFER_STARTED: usize = 5;
const EV_XFER_EXIT: usize = 6;
const EV_XFER_FINISHED: usize = 7;
const EV_MAIN_EXIT: usize = 8;
const EV_MAIN_STARTED: usize = 9;
const EV_MAIN_FINISHED: usize = 10;
const EV_PAUSE_GAME: usize = 11;
const EV_UNPAUSE_GAME: usize = 12;
const EV_RESUME_MIGRATED: usize = 13;
const EV_SEND_EXIT: usize = 14;
const EV_SEND_STARTED: usize = 15;
const EV_SEND_FINISHED: usize = 16;
const EV_SEND_FORCE_CT: usize = 17;
const EV_START_GAME: usize = 18;
const EV_STOP_GAME: usize = 19;
const EV_WAIT_FOR_RESPONSE: usize = 20;
const EV_WAIT_FOR_RECONNECTS: usize = 21;
const EV_START_PING: usize = 22;
const EV_STOP_PING: usize = 23;
const EVENTS: usize = 24;

/// The constructor's events before Publish
const EVENTS_BEFORE_PUBLISH: [usize; 4] =
    [EV_INPUT_AVAILABLE, EV_XFER_INPUT_AVAILABLE, EV_XFER_ACCEPT, EV_XFER_STUFF_WAITING];
/// ... and after it
const EVENTS_AFTER_PUBLISH: [usize; 20] = [
    EV_CHANGE_SEND_INTERVAL,
    EV_MAIN_STARTED,
    EV_MAIN_EXIT,
    EV_MAIN_FINISHED,
    EV_SEND_STARTED,
    EV_SEND_EXIT,
    EV_SEND_FINISHED,
    EV_SEND_FORCE_CT,
    EV_START_GAME,
    EV_PAUSE_GAME,
    EV_UNPAUSE_GAME,
    EV_RESUME_MIGRATED,
    EV_STOP_GAME,
    EV_WAIT_FOR_RESPONSE,
    EV_WAIT_FOR_RECONNECTS,
    EV_START_PING,
    EV_STOP_PING,
    EV_XFER_STARTED,
    EV_XFER_EXIT,
    EV_XFER_FINISHED,
];
/// The destructor's order (a published server's; then the four of before Publish)
const EVENTS_FREED: [usize; 18] = [
    EV_CHANGE_SEND_INTERVAL,
    EV_MAIN_STARTED,
    EV_MAIN_EXIT,
    EV_MAIN_FINISHED,
    EV_RESUME_MIGRATED,
    EV_SEND_STARTED,
    EV_SEND_EXIT,
    EV_SEND_FINISHED,
    EV_SEND_FORCE_CT,
    EV_START_GAME,
    EV_PAUSE_GAME,
    EV_UNPAUSE_GAME,
    EV_STOP_GAME,
    EV_WAIT_FOR_RESPONSE,
    EV_WAIT_FOR_RECONNECTS,
    EV_XFER_STARTED,
    EV_XFER_EXIT,
    EV_XFER_FINISHED,
];

/// The constructor's arguments
#[derive(Clone, Copy, Debug)]
pub struct ServerArgs {
    pub max_players: u8,
    pub default_send_interval: u32,
    pub pts_per_ct: u8,
    pub max_pts_per_second: u32,
    pub min_pts_per_second: u32,
    pub cost_factor: f32,
    pub max_send_interval: u32,
    pub send_interval_increment: u32,
    pub send_interval_decrement: u32,
    pub current_communications_tick: u32,
    pub current_physics_tick: u32,
    pub allow_new_connections: bool,
}

/// The checksums of each tick: (checksum, slot) in a `std::multimap`'s order (by checksum, equal ones as they came)
#[derive(Default)]
struct Checks {
    responses: BTreeMap<u32, Vec<(u32, u8)>>,
    oos_slots: Vec<u8>,
}

impl Checks {
    fn insert(&mut self, tick: u32, checksum: u32, slot: u8) {
        let list = self.responses.entry(tick).or_default();
        let at = list.partition_point(|e| e.0 <= checksum);
        list.insert(at, (checksum, slot));
    }
}

/// A freshly allocated game message with one reference. If no server accepts
/// it or the server goes away before the next tick, the producer's release
/// function disposes of the unsubmitted message.
pub struct OwnedMessage(Msg, fn(Msg));

impl OwnedMessage {
    pub fn new(m: Msg, release: fn(Msg)) -> Self {
        Self(m, release)
    }
}

impl Drop for OwnedMessage {
    fn drop(&mut self) {
        (self.1)(self.0);
    }
}

enum QueuedMessage {
    Referenced(Msg),
    Owned(OwnedMessage),
}

impl QueuedMessage {
    fn id(&self) -> Msg {
        match self {
            Self::Referenced(m) => *m,
            Self::Owned(m) => m.0,
        }
    }

    /// The server host releases this reference after dispatch. The producer's
    /// fallback destructor is only for messages that never reach dispatch.
    fn into_host_reference(self) -> Msg {
        let m = self.id();
        core::mem::forget(self);
        m
    }
}

/// A queued send-to-all-and-wait: the message, its answers' timeout and retries
struct S2aw {
    m: QueuedMessage,
    timeout: u32,
    retries: u32,
}

#[derive(Default)]
struct PlayerInputs {
    queued: VecDeque<Msg>,
    restored: Vec<OwnedMessage>,
}

impl PlayerInputs {
    fn resume(&mut self, ticks: u8) -> Vec<OwnedMessage> {
        // Startup uses 0xff and the save barrier and pause use zero.
        // Those packets run before the first playable tick.
        if ticks == 0 || ticks == 0xff {
            Vec::new()
        } else {
            std::mem::take(&mut self.restored)
        }
    }
}

pub struct Server<H: ServerHost + 'static> {
    pub host: H,
    /// the base class's fields (NESynchronousCommunications, shared with the C++ base)
    pub comms: Arc<Comms>,
    self_handle: AtomicUsize,
    mm: OnceLock<MsgMgr<Back<H>>>,
    tune: OnceLock<Tune<Back<H>>>,
    rec: OnceLock<RecPlay<Back<H>>>,
    /// mChecksumResponses and mOOSSlots under mChecksumResponsesLock
    checks: Mutex<Checks>,
    is_oos: AtomicBool,
    inputs_lock: ReentrantMutex<()>,
    inputs: Mutex<PlayerInputs>,
    s2aw_lock: ReentrantMutex<()>,
    s2aw: Mutex<Vec<S2aw>>,
    pause_lock: ReentrantMutex<()>,
    sct_lock: Arc<ReentrantMutex<()>>,
    send_to_slot: Mutex<BTreeMap<u8, u8>>,
    protocol: AtomicUsize,
    server: AtomicUsize,
    main_thread: ThreadSlot<H::Thread>,
    send_thread: ThreadSlot<H::Thread>,
    xfer_thread: ThreadSlot<H::Thread>,
    /// Made by the constructor, the threads' only when published.
    events: [OnceLock<H::Event>; EVENTS],
    cost_factor: AtomicU32,
    game_state: AtomicU8,
    current_physics_tick: AtomicU32,
    checksum_interval: AtomicU32,
    next_checksum_ct: AtomicU32,
    restart_ct: AtomicU32,
    application_start_time: AtomicU32,
    current_ct: AtomicU32,
    send_interval: AtomicU32,
    default_send_interval: AtomicU32,
    last_ct_message_id: AtomicU32,
    last_ping_time: AtomicU32,
    s2aw_number: AtomicU32,
    s2aw_timeout: AtomicU32,
    s2aw_retries: AtomicU32,
    max_pts_per_second: AtomicU32,
    min_pts_per_second: AtomicU32,
    wait_for_reconnects_time: AtomicU32,
    max_send_interval: AtomicU32,
    send_interval_increment: AtomicU32,
    reconnect_count: AtomicU32,
    lowest_reconnect_ct: AtomicU32,
    s2aw_type: AtomicU8,
    pts_per_ct: AtomicU8,
    pts_per_second: AtomicU8,
    max_players: AtomicU8,
    number_of_players: AtomicU8,
    temp_oos_pts: AtomicU8,
    game_was_published: AtomicBool,
    ping: AtomicBool,
    processing_s2aw: AtomicBool,
}

impl<H: ServerHost> Server<H> {
    /// The constructor: protocol 0, the fields, the message manager with the server's own slot, the tuning, four
    /// events and Publish ("EEService"); published, the threads' events and the recorder passing.
    pub fn new(host: H, comms: Arc<Comms>, a: ServerArgs) -> Arc<Self> {
        let s = Arc::new(Server {
            host,
            comms,
            self_handle: AtomicUsize::new(0),
            mm: OnceLock::new(),
            tune: OnceLock::new(),
            rec: OnceLock::new(),
            checks: Mutex::new(Checks::default()),
            is_oos: AtomicBool::new(false),
            inputs_lock: ReentrantMutex::new(()),
            inputs: Mutex::default(),
            s2aw_lock: ReentrantMutex::new(()),
            s2aw: Mutex::new(Vec::new()),
            pause_lock: ReentrantMutex::new(()),
            sct_lock: Arc::default(),
            send_to_slot: Mutex::new(BTreeMap::new()),
            protocol: AtomicUsize::new(0),
            server: AtomicUsize::new(0),
            main_thread: ThreadSlot::new(),
            send_thread: ThreadSlot::new(),
            xfer_thread: ThreadSlot::new(),
            events: std::array::from_fn(|_| OnceLock::new()),
            cost_factor: AtomicU32::new(a.cost_factor.to_bits()),
            game_state: AtomicU8::new(STATE_OPEN),
            current_physics_tick: AtomicU32::new(a.current_physics_tick),
            checksum_interval: AtomicU32::new(1),
            next_checksum_ct: AtomicU32::new(40),
            restart_ct: AtomicU32::new(0),
            application_start_time: AtomicU32::new(0),
            current_ct: AtomicU32::new(a.current_communications_tick),
            send_interval: AtomicU32::new(WAIT_INFINITE),
            default_send_interval: AtomicU32::new(a.default_send_interval),
            last_ct_message_id: AtomicU32::new(0xffff_ffff),
            last_ping_time: AtomicU32::new(0),
            s2aw_number: AtomicU32::new(0),
            s2aw_timeout: AtomicU32::new(3000),
            s2aw_retries: AtomicU32::new(40),
            max_pts_per_second: AtomicU32::new(a.max_pts_per_second),
            min_pts_per_second: AtomicU32::new(a.min_pts_per_second),
            wait_for_reconnects_time: AtomicU32::new(0),
            max_send_interval: AtomicU32::new(a.max_send_interval),
            send_interval_increment: AtomicU32::new(a.send_interval_increment),
            reconnect_count: AtomicU32::new(0),
            lowest_reconnect_ct: AtomicU32::new(0xffff_ffff),
            s2aw_type: AtomicU8::new(0),
            pts_per_ct: AtomicU8::new(a.pts_per_ct),
            // (1000 / interval * PTs, in unsigned long, kept as a byte; an interval of 0 crashed the original)
            pts_per_second: AtomicU8::new(
                1000u32.checked_div(a.default_send_interval).unwrap_or(0).wrapping_mul(a.pts_per_ct as u32) as u8,
            ),
            max_players: AtomicU8::new(a.max_players),
            number_of_players: AtomicU8::new(0),
            temp_oos_pts: AtomicU8::new(0),
            game_was_published: AtomicBool::new(false),
            ping: AtomicBool::new(false),
            processing_s2aw: AtomicBool::new(false),
        });
        s.verify(s.host.protocol_count() > 0, 138);
        let mut protocol = 0;
        let r = s.host.protocol_get(&mut protocol);
        s.protocol.store(protocol, SeqCst);
        s.verify(r == ERROR_OK, 140);
        s.verify((a.max_players as u32) < 0xff + 1, 149);
        let me = Arc::downgrade(&s);
        let mm = MsgMgr::new(Back { srv: me.clone() });
        let _ = s.mm.set(mm);
        s.mm().register_slot(SLOT_SERVER);
        s.application_start_time.store(s.host.real_time(), SeqCst);
        let tune = Tune::new(Back { srv: me.clone() }, a.send_interval_decrement);
        let _ = s.tune.set(tune);
        for e in EVENTS_BEFORE_PUBLISH {
            s.new_event(e);
        }
        let mut server = 0;
        let events = [s.ev(EV_INPUT_AVAILABLE), s.ev(EV_XFER_INPUT_AVAILABLE), s.ev(EV_XFER_ACCEPT)];
        let r = s.host.publish(protocol, events, &mut server, a.allow_new_connections);
        s.server.store(server, SeqCst);
        if r != ERROR_OK {
            return s;
        }
        s.game_was_published.store(true, SeqCst);
        for e in EVENTS_AFTER_PUBLISH {
            s.new_event(e);
        }
        let rec = RecPlay::new(Back { srv: me });
        let _ = s.rec.set(rec);
        s.rec().unwrap().pass_mode();
        s
    }

    fn new_event(&self, e: usize) {
        let _ = self.events[e].set(self.host.event_new());
    }

    /// The destructor's work: a published server's recorder, events, threads and server; the four events of before
    /// Publish and the message manager (its transfers' files released)
    pub fn release(&self) {
        let published = self.game_was_published.load(SeqCst);
        if published {
            if let Some(r) = self.rec() {
                r.release();
            }
            for e in EVENTS_FREED {
                self.free_event(e);
            }
            self.send_thread.free(&self.host);
            self.main_thread.free(&self.host);
            self.xfer_thread.free(&self.host);
        }
        for e in [EV_INPUT_AVAILABLE, EV_XFER_INPUT_AVAILABLE, EV_XFER_ACCEPT, EV_XFER_STUFF_WAITING] {
            self.free_event(e);
        }
        self.mm().release();
        if published {
            self.host.server_close(self.server.load(SeqCst));
        }
    }

    pub fn mm(&self) -> &MsgMgr<Back<H>> {
        self.mm.get().unwrap()
    }
    pub fn tune(&self) -> &Tune<Back<H>> {
        self.tune.get().unwrap()
    }
    /// The recorder (none when the server was not published)
    pub fn rec(&self) -> Option<&RecPlay<Back<H>>> {
        self.rec.get()
    }
    fn event(&self, i: usize) -> Option<&H::Event> {
        self.events[i].get()
    }
    /// An event the server made (all of them when published: its threads run only then).
    fn ev(&self, i: usize) -> &H::Event {
        self.event(i).expect("the server made its events")
    }
    /// `Set()` (nothing for an event an unpublished server never made).
    fn signal(&self, i: usize) {
        if let Some(e) = self.event(i) {
            self.host.event_set(e);
        }
    }
    fn wait_event(&self, i: usize, timeout: u32) {
        if let Some(e) = self.event(i) {
            self.host.event_wait(e, timeout);
        }
    }
    fn free_event(&self, i: usize) {
        if let Some(e) = self.event(i) {
            self.host.event_free(e);
        }
    }
    fn verify(&self, ok: bool, line: u32) {
        if !ok {
            self.host.verify(UNIT, line);
        }
    }
    fn multiplayer(&self) -> bool {
        self.comms.get(BaseField::IsMultiplayerSession) != 0
    }
    /// The recorder's Process; a server whose Publish failed has none and passes nothing on (it crashed before)
    fn record(&self, m: Msg) {
        if let Some(r) = self.rec() {
            r.process(m);
        }
    }
    fn with_inputs<R>(&self, f: impl FnOnce(&mut PlayerInputs) -> R) -> R {
        f(&mut self.inputs.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn with_s2aw<R>(&self, f: impl FnOnce(&mut Vec<S2aw>) -> R) -> R {
        f(&mut self.s2aw.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn checks(&self) -> std::sync::MutexGuard<'_, Checks> {
        self.checks.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn slots(&self) -> std::sync::MutexGuard<'_, BTreeMap<u8, u8>> {
        self.send_to_slot.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// A message to all, guaranteed, then given back (the original's `new X; SetOriginatingSlot(server); ...`)
    fn new_server_message(&self, message_type: u8, values: &[u32]) -> Msg {
        let m = self.host.msg_new(message_type, values);
        if m != 0 {
            self.host.msg_set_slot(m, true, SLOT_SERVER);
        }
        m
    }

    // ---- the accessors (the header's inline members)
    pub fn field(&self, f: SvGet) -> u32 {
        match f {
            SvGet::CurrentCommunicationsTick => self.current_ct.load(SeqCst),
            SvGet::CurrentPhysicsTick => self.current_physics_tick.load(SeqCst),
            SvGet::GameState => self.game_state.load(SeqCst) as u32,
            SvGet::GameWasPublished => self.game_was_published.load(SeqCst) as u32,
            SvGet::LastCtMessageId => self.last_ct_message_id.load(SeqCst),
            SvGet::MaxPlayers => self.max_players.load(SeqCst) as u32,
            SvGet::NumberOfPlayers => self.number_of_players.load(SeqCst) as u32,
            SvGet::ProcessingSendToAllAndWait => self.processing_s2aw.load(SeqCst) as u32,
            SvGet::PTsPerCt => self.pts_per_ct.load(SeqCst) as u32,
            SvGet::RestartCt => self.restart_ct.load(SeqCst),
            SvGet::SendInterval => self.send_interval.load(SeqCst),
            SvGet::IsOos => self.is_oos.load(SeqCst) as u32,
            SvGet::PTsPerSecond => self.pts_per_second.load(SeqCst) as u32,
            SvGet::NextChecksumCt => self.next_checksum_ct.load(SeqCst),
            SvGet::ReconnectCount => self.reconnect_count.load(SeqCst),
            SvGet::LowestReconnectCt => self.lowest_reconnect_ct.load(SeqCst),
            SvGet::WaitForReconnectsTime => self.wait_for_reconnects_time.load(SeqCst),
            SvGet::Ping => self.ping.load(SeqCst) as u32,
            SvGet::Protocol => self.protocol.load(SeqCst) as u32,
            SvGet::TempOutOfSynchPTs => self.temp_oos_pts.load(SeqCst) as u32,
        }
    }
    pub fn protocol(&self) -> usize {
        self.protocol.load(SeqCst)
    }
    pub fn server(&self) -> usize {
        self.server.load(SeqCst)
    }
    pub fn set_field(&self, f: SvSet, v: u32) {
        match f {
            SvSet::CurrentCommunicationsTick => self.current_ct.store(v, SeqCst),
            SvSet::CurrentPhysicsTick => self.current_physics_tick.store(v, SeqCst),
            SvSet::GameState => self.game_state.store(v as u8, SeqCst),
            SvSet::LastCtMessageId => self.last_ct_message_id.store(v, SeqCst),
            SvSet::RestartCt => self.restart_ct.store(v, SeqCst),
            SvSet::TempOutOfSynchPTs => self.temp_oos_pts.store(v as u8, SeqCst),
            SvSet::Ping => self.ping.store(v != 0, SeqCst),
        }
    }
    /// AllowNewPlayers: open (or closed) to new players, and the protocol's server told
    pub fn allow_new_players(&self, allow: bool) {
        if allow {
            self.game_state.store(STATE_OPEN, SeqCst);
        }
        if !allow {
            self.game_state.store(STATE_CLOSED, SeqCst);
        }
        self.host.allow_new_connections(self.protocol(), self.server(), allow);
    }
    pub fn clear_send_to_slot_array(&self) {
        self.slots().clear();
    }
    /// SetSendToSlotForPlayer: a player's slot, unless it has one (std::map::insert)
    pub fn set_send_to_slot_for_player(&self, player: u8, slot: u8) {
        self.slots().entry(player).or_insert(slot);
    }
    pub fn send_to_slot_for_player(&self, player: u8) -> u8 {
        self.slots().get(&player).copied().unwrap_or(0xff)
    }
    pub fn set_send_interval(&self, interval: u32) {
        self.send_interval.store(interval, SeqCst);
        self.signal(EV_CHANGE_SEND_INTERVAL);
    }
    /// The events the inline members set: StartGame, StopGame, ResumeMigratedGame, ForceNextCT
    pub fn set_event(&self, which: SvEvent) {
        let e = match which {
            SvEvent::StartGame => EV_START_GAME,
            SvEvent::StopGame => EV_STOP_GAME,
            SvEvent::ResumeMigratedGame => EV_RESUME_MIGRATED,
            SvEvent::ForceNextCt => EV_SEND_FORCE_CT,
        };
        self.signal(e);
    }
    pub fn start_waiting_for_reconnects(&self, time: u32) {
        self.wait_for_reconnects_time.store(time, SeqCst);
        self.signal(EV_WAIT_FOR_RECONNECTS);
    }
    /// SendExitMessage: the send thread, then the main thread told to end and waited for
    pub fn send_exit_message(&self) {
        self.signal(EV_SEND_EXIT);
        self.wait_event(EV_SEND_FINISHED, WAIT_INFINITE);
        self.signal(EV_MAIN_EXIT);
        self.wait_event(EV_MAIN_FINISHED, WAIT_INFINITE);
    }
    /// Local connection requests enter the same world callback as remote
    /// requests. Take the reentrant tick lock first on both paths.
    pub(crate) fn with_communications_tick<R>(&self, apply: impl FnOnce() -> R) -> R {
        let _tick = self.sct_lock.lock();
        apply()
    }

    pub fn lock_send_communications_tick(&self) -> TickGuard {
        self.sct_lock.lock_arc()
    }

    /// SimGameRunning (TEST ONLY): running or paused
    pub fn sim_game_running(&self) -> bool {
        let g = self.game_state.load(SeqCst);
        g == STATE_RUNNING || g == STATE_PAUSED
    }
    pub fn record_playback_mode(&self) -> u8 {
        self.rec().map_or(crate::net::recplay::MODE_PASSING, |r| r.mode())
    }

    // ---- the members

    pub fn abort_xfer(&self, id: u32) {
        self.mm().abort_xfer(id)
    }
    pub fn boot_all_laggers(&self, number: u32) {
        self.tune().boot_all_laggers(number)
    }

    pub fn set_handle(&self, h: usize) {
        self.self_handle.store(h, SeqCst);
    }

    pub fn playback_thread(&self) -> u32 {
        self.rec().map_or(0, |r| r.playback_thread())
    }

    /// BroadcastMessage: the message to every present player's slot; the first send error stops it and is answered
    pub fn broadcast_message(&self, m: Msg) -> i32 {
        let mut data = self.host.msg_export_bytes(m);
        let mut result = ERROR_OK;
        let mut i: u8 = 0;
        while i < self.max_players.load(SeqCst) {
            if self.host.is_player_present(i) {
                let slot = self.host.player_send_to_slot(i);
                if slot != SLOT_NONE {
                    result = self.host.server_send_to(self.server(), slot, &mut data);
                    if result != ERROR_OK {
                        break;
                    }
                }
            }
            i = i.wrapping_add(1);
        }
        self.host.bytes_free();
        result
    }

    pub fn is_oos(&self) -> bool {
        self.is_oos.load(SeqCst)
    }

    /// LogChecksumResponse: collects a tick's checksums; once as many have come as there are humans, a tick whose
    /// checksums differ names its out-of-sync slots (two humans: every client; more: the slots off the most common
    /// checksum, the server's winning a tie, the server's slot first) and the server is out of sync. The ticks before
    /// it are forgotten (the tick itself is kept, as the original's erase left it).
    pub fn log_checksum_response(&self, tick: u32, checksum: u32, slot: u8) {
        let num_players = self.comms.get(BaseField::NumHumanPlayers) as u8;
        let mut c = self.checks();
        if tick == 0 || num_players <= 1 {
            return;
        }
        let known = c.responses.contains_key(&tick);
        c.insert(tick, checksum, slot);
        if !known {
            return;
        }
        let list = c.responses[&tick].clone();
        if list.len() != num_players as usize {
            return;
        }
        let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
        for e in &list {
            *counts.entry(e.0).or_insert(0) += 1;
        }
        if counts.len() != 1 {
            // (the field read again under the lock, as the original did; a getter, no call back)
            if self.comms.get(BaseField::NumHumanPlayers) as u8 == 2 {
                for e in &list {
                    if e.1 != SLOT_SERVER {
                        c.oos_slots.push(e.1);
                    }
                }
            } else {
                let servers = list.iter().find(|e| e.1 == SLOT_SERVER).map_or(0, |e| e.0);
                let mut highest = 0u32;
                let mut most_common = 0u32;
                for (&k, &n) in &counts {
                    if n > highest || (n == highest && k == servers) {
                        most_common = k;
                        highest = n;
                    }
                }
                for e in &list {
                    if e.0 != most_common {
                        c.oos_slots.push(e.1);
                    }
                }
                if c.oos_slots.len() > 1 {
                    // std::sort with "the server's slot before any other" over a few slots: an insertion sort, so
                    // the others keep their order
                    c.oos_slots.sort_by_key(|&s| s != SLOT_SERVER);
                }
            }
            self.is_oos.store(true, SeqCst);
        }
        c.responses.retain(|&t, _| t >= tick);
    }

    pub fn log_response(&self, m: Msg) {
        self.mm().log_response(m)
    }

    /// PauseGame and UnpauseGame: the request queued to every client, its answers awaited
    pub fn pause_game(&self, pause: bool) {
        let _l = self.pause_lock.lock();
        let message_type = if pause { MSG_PAUSE_GAME } else { MSG_UNPAUSE_GAME };
        let m = self.new_server_message(message_type, &[self.current_ct.load(SeqCst)]);
        if m != 0 {
            self.send_to_all_and_wait(m, 3000, 40);
            self.host.msg_dereference(m);
        }
    }

    /// ProcessCommunicationsTickResponse: a client's inputs replayed, its response time and answer logged
    fn process_communications_tick_response(&self, m: Msg) {
        let mut i = 0;
        while i < self.host.msg_get(m, TICK_RESPONSE_INPUTS) {
            let mut input = 0;
            if self.host.msg_tick_response_input(m, i, &mut input) == ERROR_OK {
                self.host.msg_reference(input);
                self.record(input);
            }
            i += 1;
        }
        let slot = self.msg_slot(m);
        let ct = self.host.msg_get(m, TICK_RESPONSE_LAST_CT);
        let cpu = self.host.msg_get(m, TICK_RESPONSE_PHYSICS_TIME);
        self.mm().log_response_time(slot, ct, cpu as u16);
        self.mm().log_response(m);
        self.host.msg_dereference(m);
    }

    /// ProcessLocalUserInput: the server's player's input, unless paused in a multiplayer game (or not to be sent), to
    /// the recorder
    pub fn process_local_user_input(&self, m: Msg, player: u8) -> i32 {
        let send = (!self.multiplayer()
            || self.comms.get(BaseField::IsGamePaused) == 0
            || self.host.msg_flag(m, MsgFlag::CanSendWhilePaused))
            && self.host.msg_flag(m, MsgFlag::IsAvailableToSend);
        if send {
            self.host.msg_set_slot(m, true, SLOT_SERVER);
            self.host.msg_set_slot(m, false, player);
            self.host.prepare_local_input(m);
            self.record(m);
        } else {
            self.host.msg_dereference(m);
        }
        ERROR_OK
    }

    /// ProcessLocalUserInput2 (the recorder's callback for the server's own input): queued for the next tick, unless
    /// migrating (but the two types a migration sends) or paused in a multiplayer game
    fn process_local_user_input2(&self, m: Msg) {
        if (self.host.is_migrating() && self.host.msg_type(m) != 0x7c && self.host.msg_type(m) != 0x91)
            || (self.game_state.load(SeqCst) == STATE_PAUSED
                && self.multiplayer()
                && !self.host.msg_flag(m, MsgFlag::IsAvailableToSend))
        {
            self.host.msg_dereference(m);
        } else {
            self.host.msg_set_slot(m, true, SLOT_SERVER);
            self.queue_input(m);
        }
    }

    /// A single-player save can interrupt delivery between admission and
    /// the next communications tick. Copy a scalar field from matching
    /// records in delivery order. Never consume the running game's inputs.
    pub fn pending_local_values(&self, kind: u8, field: u32) -> Vec<u32> {
        if self.multiplayer() {
            return Vec::new();
        }
        let _guard = self.inputs_lock.lock();
        // The outer lock keeps the references alive. Release the queue
        // borrow before inspecting records through the host.
        let inputs =
            self.with_inputs(|q| q.queued.iter().copied().chain(q.restored.iter().map(|m| m.0)).collect::<Vec<_>>());
        inputs.into_iter().filter(|&m| self.host.msg_type(m) == kind).map(|m| self.host.msg_get(m, field)).collect()
    }

    /// Keep saved local orders away from the loading handshake. Replace any
    /// abandoned launch, releasing its messages even if play never starts.
    pub fn restore_local_inputs(&self, messages: Vec<OwnedMessage>) {
        let _guard = self.inputs_lock.lock();
        let previous = self.with_inputs(|q| std::mem::replace(&mut q.restored, messages));
        drop(previous);
    }

    fn queue_input(&self, m: Msg) {
        if self.host.filter_player_input(m) {
            let _l = self.inputs_lock.lock();
            self.with_inputs(|q| q.queued.push_back(m));
        }
    }

    /// ProcessPendingPlayerInputs: one client packet read, its message to the recorder with the client's slot
    fn process_pending_player_inputs(&self) {
        let mut buf = [0u8; PACKET_SIZE];
        let mut size = 0;
        let mut index = 0;
        if self.host.server_receive_from(self.server(), &mut buf, &mut size, &mut index) != ERROR_OK {
            return;
        }
        let m = buf.get(..size as usize).map_or(0, |data| self.host.msg_from_bytes(Some(data)));
        if m != 0 {
            self.host.msg_set_slot(m, true, index as u8);
            self.record(m);
        }
    }

    /// ProcessPendingPlayerInputs2 (the recorder's callback for a client's message): connection and reconnection
    /// requests, tick responses, checksums and pause answers handled; any other input queued
    fn process_pending_player_inputs2(&self, m: Msg) {
        self.verify(m != 0, 958);
        match self.host.msg_type(m) {
            MSG_ADD_PLAYER_RESPONSE | MSG_START_GAME_RESPONSE | MSG_STOP_GAME_RESPONSE => {
                self.host.msg_dereference(m);
            }
            MSG_CLIENT_CONNECTION_REQUEST => {
                // Tick delivery holds this lock while entering the world. Take
                // it first here too, before the host enters the world and
                // re-enters the tick lock to update lobby slots.
                self.with_communications_tick(|| {
                    if self.game_state.load(SeqCst) == STATE_OPEN {
                        self.mm().register_slot(self.msg_slot(m));
                        self.host.process_system_message(m);
                    }
                });
            }
            MSG_CLIENT_DISCONNECTION_NOTIFICATION => {
                // Tick delivery enters the world under this lock: the same order here.
                let _tick = self.sct_lock.lock();
                self.host.process_system_message(m);
            }
            MSG_COMMUNICATIONS_TICK_RESPONSE => self.process_communications_tick_response(m),
            MSG_PLAYER_CONNECTION_CHECK_RESPONSE => {
                self.host.process_system_message(m);
                self.host.msg_dereference(m);
            }
            MSG_WORLD_DATABASE_CHECKSUM_RESPONSE => {
                let tick = self.host.msg_get(m, CHECKSUM_RESPONSE_TICK);
                let checksum = self.host.msg_get(m, CHECKSUM_RESPONSE_CHECKSUM);
                self.log_checksum_response(tick, checksum, self.msg_slot(m));
                self.host.msg_dereference(m);
            }
            MSG_PAUSE_GAME_RESPONSE | MSG_UNPAUSE_GAME_RESPONSE => {
                self.mm().log_response(m);
                self.host.msg_dereference(m);
            }
            MSG_CLIENT_RECONNECTION_REQUEST => {
                let _l = self.sct_lock.lock();
                if self.reconnect_count.load(SeqCst) < self.wait_for_reconnects_time.load(SeqCst)
                    && self.game_state.load(SeqCst) == STATE_OPEN
                {
                    self.mm().register_slot(self.msg_slot(m));
                    if self.host.msg_get(m, RECONNECTION_REQUEST_CT) < self.lowest_reconnect_ct.load(SeqCst) {
                        let ct = self.host.msg_get(m, RECONNECTION_REQUEST_CT);
                        self.lowest_reconnect_ct.store(ct, SeqCst);
                        self.restart_ct.store(ct, SeqCst);
                    }
                    let slot = self.msg_slot(m);
                    // the error, the new send-to slot, the tick
                    let values = [0, self.msg_slot(m) as u32, self.current_ct.load(SeqCst)];
                    let response = self.host.msg_new(MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE, &values);
                    self.mm().send_to(response, slot, true);
                    self.host.process_system_message(m);
                    self.host.msg_dereference(m);
                    let count = self.reconnect_count.fetch_add(1, SeqCst).wrapping_add(1);
                    if count == self.wait_for_reconnects_time.load(SeqCst) {
                        self.comms.set(BaseField::NumHumanPlayers, (count as u8).wrapping_add(1) as u32);
                        self.signal(EV_RESUME_MIGRATED);
                    }
                } else {
                    self.host.msg_dereference(m);
                }
            }
            _ => self.queue_input(m),
        }
    }

    fn msg_slot(&self, m: Msg) -> u8 {
        self.host.msg_slot(m)
    }

    /// RecordPlaybackCallback: the server's own messages to ProcessLocalUserInput2, the clients' to
    /// ProcessPendingPlayerInputs2
    fn record_playback_callback(&self, m: Msg) {
        if self.msg_slot(m) == SLOT_SERVER {
            self.process_local_user_input2(m);
        } else {
            self.process_pending_player_inputs2(m);
        }
    }

    pub fn register_slot(&self, slot: u8) {
        self.mm().register_slot(slot);
    }

    /// RemovePlayerFromGameInProgress: the player whose send slot is `slot` (the server's slot: its own player 0xfe)
    /// is announced removed; a booted client's slot is unregistered and counted out of the humans
    pub fn remove_player_from_game_in_progress(&self, slot: u8, was_booted: bool, is_oos: bool, game_is_exiting: bool) {
        let mut player: u8 = SLOT_SERVER;
        let mut found = true;
        if slot != SLOT_SERVER {
            found = false;
            player = 1;
            while player < self.max_players.load(SeqCst) {
                self.host.player_send_to_slot(player);
                if !self.host.is_player_present(player) || self.host.player_send_to_slot(player) != slot {
                    player = player.wrapping_add(1);
                    continue;
                }
                if player != SLOT_SERVER && was_booted {
                    self.unregister_slot(slot);
                    let n = self.comms.get(BaseField::NumHumanPlayers) as u8;
                    self.comms.set(BaseField::NumHumanPlayers, n.wrapping_sub(1) as u32);
                }
                found = true;
                break;
            }
        }
        if !found {
            return;
        }
        let values = [player as u32, is_oos as u32, game_is_exiting as u32, was_booted as u32];
        let m = self.host.msg_new(MSG_REMOVE_PLAYER, &values);
        if m != 0 {
            self.process_local_user_input(m, SLOT_NONE);
        }
    }

    pub fn search_for_game(&self, start: bool) -> i32 {
        self.host.search_for_game(self.protocol(), start)
    }

    /// SendCommunicationsTick: the next tick to every client with the inputs queued since the last (a keep-alive
    /// instead while the tuning holds the game); the first queued send-to-all-and-wait goes out first and holds the
    /// physics until its answers come; out of sync, the out-of-sync players are removed after the tick
    pub fn send_communications_tick(&self, generate_checksum: bool, tune: bool) {
        let _t = self.sct_lock.lock();
        let _s = self.s2aw_lock.lock();
        if !self.is_oos() && tune && !self.tune().tune_server() {
            let m = self.new_server_message(MSG_SERVER_IS_ALIVE, &[]);
            self.mm().send(m, false);
            self.host.msg_dereference(m);
            return;
        }
        if !self.processing_s2aw.load(SeqCst) {
            let next = self.with_s2aw(|q| q.first().map(|r| (r.m.id(), r.timeout, r.retries)));
            if let Some((m, timeout, retries)) = next {
                self.host.msg_set_s2aw_id(m, self.current_ct.load(SeqCst));
                self.mm().send_to_all_and_wait(m, timeout, retries);
                let sent = self.with_s2aw(|q| q.remove(0));
                self.host.msg_dereference(sent.m.into_host_reference());
                self.processing_s2aw.store(true, SeqCst);
            }
        }
        let pts: u8;
        if self.game_state.load(SeqCst) != STATE_RUNNING {
            pts = if self.game_state.load(SeqCst) == STATE_PAUSED || self.processing_s2aw.load(SeqCst) {
                0
            } else {
                0xff
            };
            if self.ping.load(SeqCst) && self.host.real_time().wrapping_sub(self.last_ping_time.load(SeqCst)) > 3000 {
                let now = self.host.real_time();
                self.last_ping_time.store(now, SeqCst);
                let m = self.host.msg_new(MSG_PLAYER_CONNECTION_CHECK, &[now]);
                self.process_local_user_input(m, SLOT_NONE);
            }
        } else if !self.is_oos()
            && !self.processing_s2aw.load(SeqCst)
            && (!self.host.server_slot28() || !self.multiplayer())
        {
            let now = self.current_physics_tick.load(SeqCst);
            pts = match self.host.test_physics_tick_hold(now) {
                Some(hold) => self.pts_per_ct.load(SeqCst).min(hold.saturating_sub(now).min(0xff) as u8),
                None => self.pts_per_ct.load(SeqCst),
            };
            self.current_physics_tick.fetch_add(pts as u32, SeqCst);
        } else {
            pts = 0;
        }
        let checksum = ((generate_checksum && pts > 0) || self.is_oos()) && self.multiplayer();
        // the tick, its PTs, the PTs a second, the checksum flag, the world dump (out of sync)
        let rate = self.pts_per_second.load(SeqCst) as u32;
        let values = [self.current_ct.load(SeqCst), pts as u32, rate, checksum as u32, self.is_oos() as u32];
        let tick = self.host.msg_new(MSG_COMMUNICATIONS_TICK, &values);
        if tick == 0 {
            return;
        }
        let mut size = self.host.msg_export_size(tick);
        if !self.processing_s2aw.load(SeqCst) {
            let _i = self.inputs_lock.lock();
            let restored = self.with_inputs(|q| q.resume(pts));
            if !restored.is_empty() && !self.multiplayer() {
                for message in restored {
                    self.process_local_user_input(QueuedMessage::Owned(message).into_host_reference(), SLOT_NONE);
                }
            }
            while let Some(input) = self.with_inputs(|q| q.queued.front().copied()) {
                let input_size = self.host.msg_export_size(input);
                if input_size.wrapping_add(size).wrapping_add(0x1c) >= TICK_PACKET {
                    break;
                }
                self.with_inputs(|q| q.queued.pop_front());
                self.host.msg_add_input(tick, input);
                size = size.wrapping_add(self.host.msg_export_size(input));
            }
        }
        self.host.msg_set_slot(tick, true, SLOT_SERVER);
        let id = self.mm().send(tick, true);
        self.last_ct_message_id.store(id, SeqCst);
        self.current_ct.fetch_add(1, SeqCst);
        self.host.msg_dereference(tick);
        self.remove_oos_players();
    }

    /// SendCommunicationsTick's out-of-sync block (after the tick went): the game is told players go, each
    /// out-of-sync slot's player is removed as booted, and the server is in sync again
    pub fn remove_oos_players(&self) {
        if !self.is_oos() {
            return;
        }
        self.host.before_removing_players();
        let mut i = 0;
        loop {
            let slot = {
                let c = self.checks();
                if i >= c.oos_slots.len() {
                    break;
                }
                c.oos_slots[i]
            };
            self.remove_player_from_game_in_progress(slot, true, true, false);
            i += 1;
        }
        self.is_oos.store(false, SeqCst);
        self.checks().oos_slots.clear();
    }

    /// SimCommunicationsTick (TEST ONLY, platform/PlatSim.h): the headless simulation's next tick, sent by its physics
    /// thread: the configured maximum rate and the default interval's PTs per tick, never tuned
    pub fn sim_communications_tick(&self) {
        {
            let _t = self.sct_lock.lock();
            let rate = self.max_pts_per_second.load(SeqCst) as u8;
            self.pts_per_second.store(rate, SeqCst);
            let pts = f32_to_u32(rate as f32 / (1000.0f32 / self.default_send_interval.load(SeqCst) as f32));
            self.pts_per_ct.store(if pts < 0xff { pts as u8 } else { 0xfe }, SeqCst);
        }
        self.send_communications_tick(false, false);
    }

    pub fn send_message_to(&self, slot: u8, m: Msg, guaranteed: bool) -> u32 {
        self.mm().send_to(m, slot, guaranteed)
    }
    pub fn send_message_to_all(&self, m: Msg, guaranteed: bool) -> u32 {
        self.mm().send(m, guaranteed)
    }

    /// SendToAllAndWait: queued for the next tick (referenced), with its answers' timeout and retries
    ///
    /// The queue's own lock is enough to append. The send thread holds `s2aw_lock` for a whole tick, in which it can
    /// wait for the world (the lag report, an input's filter): a caller that holds the world, as a save from the UI
    /// does, must not wait for it here. The tick takes only the queue's first entry, so an append cannot disturb it.
    pub fn send_to_all_and_wait(&self, m: Msg, timeout: u32, retries: u32) -> i32 {
        self.host.msg_reference(m);
        self.with_s2aw(|q| q.push(S2aw { m: QueuedMessage::Referenced(m), timeout, retries }));
        ERROR_OK
    }

    /// Transfer the original reference. The producer must never decrement a
    /// non-atomic message count after the communication thread can dequeue it.
    /// Waits for no tick, as [`Self::send_to_all_and_wait`].
    pub(crate) fn enqueue_owned(&self, message: OwnedMessage, timeout: u32, retries: u32) {
        self.with_s2aw(|q| q.push(S2aw { m: QueuedMessage::Owned(message), timeout, retries }));
    }

    /// StartThreads: the main, send and transfer threads of a published server, started and named
    pub fn start_threads(&self, me: usize) {
        if !self.game_was_published.load(SeqCst) {
            return;
        }
        for (kind, slot, line) in [
            (THREAD_SV_MAIN, &self.main_thread, 1584),
            (THREAD_SV_SEND, &self.send_thread, 1585),
            (THREAD_SV_XFER, &self.xfer_thread, 1586),
        ] {
            let t = self.host.thread_new(kind, me);
            self.verify(t.is_some(), line);
            slot.put(t);
        }
        self.main_thread.with(|t| self.host.thread_priority(t));
        self.send_thread.with(|t| self.host.thread_priority(t));
        self.wait_event(EV_MAIN_STARTED, WAIT_INFINITE);
        self.wait_event(EV_SEND_STARTED, WAIT_INFINITE);
        self.wait_event(EV_XFER_STARTED, WAIT_INFINITE);
        self.main_thread.with(|t| self.host.thread_name(t, "CommMain"));
        self.send_thread.with(|t| self.host.thread_name(t, "CommSend"));
        self.xfer_thread.with(|t| self.host.thread_name(t, "CommXfer"));
    }

    /// StopThreads: the send, main and transfer threads told to end and waited for
    pub fn stop_threads(&self) {
        if !self.game_was_published.load(SeqCst) {
            return;
        }
        for (exit, finished) in
            [(EV_SEND_EXIT, EV_SEND_FINISHED), (EV_MAIN_EXIT, EV_MAIN_FINISHED), (EV_XFER_EXIT, EV_XFER_FINISHED)]
        {
            self.signal(exit);
            self.wait_event(finished, WAIT_INFINITE);
        }
    }

    pub fn tune_server(&self) -> bool {
        self.tune().tune_server()
    }

    /// UnregisterSlot: a client's slot (never the server's or none) out of the message manager
    pub fn unregister_slot(&self, slot: u8) {
        if slot != SLOT_SERVER && slot != SLOT_NONE {
            self.mm().unregister_slot(slot);
        }
    }

    /// XferFileToClient: a file transfer queued to a client's slot, the transfer thread woken; the transfer's id
    /// (None: the slot takes no transfer)
    pub fn xfer_file_to_client(&self, spec: H::File, user_data: u32, slot: u8) -> Option<u32> {
        let id = self.mm().add_xfer(spec, user_data, slot)?;
        self.signal(EV_XFER_STUFF_WAITING);
        Some(id)
    }

    /// The main thread ("CommMain"): the game started, paused, unpaused and stopped; the clients' packets read; a
    /// send-to-all-and-wait's answers awaited (the send interval 3 s meanwhile in a multiplayer game; resent at each
    /// timeout, the laggers booted after the retries); reconnecting clients awaited (20 s, cut to 3 s once all came)
    pub fn main_thread(&self) -> u32 {
        let mut saved_send_interval = WAIT_INFINITE;
        let mut exit = false;
        let mut deadline: u32 = 0;
        let mut timed_out = false;
        let mut wait_state = 0u32;
        let mut retries: u32 = 0;
        self.signal(EV_MAIN_STARTED);
        self.host.fpu_start();
        let events = [
            self.ev(EV_START_GAME),
            self.ev(EV_PAUSE_GAME),
            self.ev(EV_STOP_GAME),
            self.ev(EV_MAIN_EXIT),
            self.ev(EV_INPUT_AVAILABLE),
            self.ev(EV_WAIT_FOR_RESPONSE),
            self.ev(EV_WAIT_FOR_RECONNECTS),
            self.ev(EV_XFER_INPUT_AVAILABLE),
            self.ev(EV_XFER_ACCEPT),
            self.ev(EV_RESUME_MIGRATED),
            self.ev(EV_UNPAUSE_GAME),
        ];
        self.game_state.store(STATE_OPEN, SeqCst);
        self.send_interval.store(self.default_send_interval.load(SeqCst), SeqCst);
        self.signal(EV_CHANGE_SEND_INTERVAL);
        let mut timeout = WAIT_INFINITE;
        loop {
            self.host.fpu_check();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => {
                    self.host.event_clear(events[0]);
                    self.game_state.store(STATE_RUNNING, SeqCst);
                    self.send_interval.store(self.default_send_interval.load(SeqCst), SeqCst);
                    self.signal(EV_CHANGE_SEND_INTERVAL);
                    if wait_state == 2 {
                        timeout = WAIT_INFINITE;
                        wait_state = 0;
                    }
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(events[1]);
                    if wait_state != 2 && self.game_state.load(SeqCst) == STATE_RUNNING {
                        self.game_state.store(STATE_PAUSED, SeqCst);
                        self.comms.set(BaseField::IsGamePaused, 1);
                    }
                }
                WaitAny::TimedOut => timed_out = true,
                WaitAny::Failed => {}
                WaitAny::Set(2) => {
                    self.host.event_clear(events[2]);
                    if wait_state != 2 {
                        let m = self.host.msg_new(MSG_STOP_GAME, &[]);
                        if m != 0 {
                            self.host.msg_set_slot(m, true, SLOT_SERVER);
                            self.mm().send(m, true);
                            self.host.msg_dereference(m);
                            self.game_state.store(STATE_OPEN, SeqCst);
                            self.send_interval.store(WAIT_INFINITE, SeqCst);
                            self.signal(EV_CHANGE_SEND_INTERVAL);
                        }
                    }
                }
                WaitAny::Set(3) => {
                    self.host.event_clear(events[3]);
                    if wait_state != 2 {
                        exit = true;
                    }
                }
                WaitAny::Set(4) => {
                    self.host.event_clear(events[4]);
                    self.process_pending_player_inputs();
                    if wait_state == 1 {
                        timed_out = true;
                    }
                    if wait_state == 2 && self.host.real_time() > deadline {
                        self.host.handle_reconnect_wait_timed_out();
                    }
                }
                WaitAny::Set(5) => {
                    self.host.event_clear(events[5]);
                    saved_send_interval = self.send_interval.load(SeqCst);
                    if self.multiplayer() {
                        self.send_interval.store(3000, SeqCst);
                        self.signal(EV_CHANGE_SEND_INTERVAL);
                    }
                    timeout = saved_send_interval;
                    deadline = self.host.real_time().wrapping_add(self.s2aw_timeout.load(SeqCst));
                    retries = 0;
                    wait_state = 1;
                }
                WaitAny::Set(6) => {
                    self.host.event_clear(events[6]);
                    timeout = 1000;
                    deadline = self.host.real_time().wrapping_add(20000);
                    wait_state = 2;
                }
                WaitAny::Set(7) => self.host.event_clear(events[7]),
                WaitAny::Set(8) => {
                    self.host.event_clear(events[8]);
                    self.host.accept_for_xfer(self.protocol(), self.server());
                }
                WaitAny::Set(9) => {
                    self.host.event_clear(events[9]);
                    self.wait_for_reconnects_time.store(0, SeqCst);
                    let now = self.host.real_time();
                    if now < deadline && deadline.wrapping_sub(now) > 3500 {
                        deadline = now.wrapping_add(3000);
                    }
                }
                WaitAny::Set(10) => {
                    self.host.event_clear(events[10]);
                    if wait_state != 2 && self.game_state.load(SeqCst) == STATE_PAUSED {
                        self.comms.set(BaseField::IsGamePaused, 0);
                        self.game_state.store(STATE_RUNNING, SeqCst);
                    }
                }
                _ => {}
            }
            if timed_out {
                match wait_state {
                    1 => {
                        let number = self.s2aw_number.load(SeqCst);
                        if self.mm().outstanding(number) == 0 {
                            let _l = self.s2aw_lock.lock();
                            match self.s2aw_type.load(SeqCst) {
                                MSG_PAUSE_GAME if self.game_state.load(SeqCst) != STATE_PAUSED => {
                                    self.signal(EV_PAUSE_GAME);
                                }
                                MSG_UNPAUSE_GAME if self.game_state.load(SeqCst) == STATE_PAUSED => {
                                    self.signal(EV_UNPAUSE_GAME);
                                }
                                _ => {}
                            }
                            self.processing_s2aw.store(false, SeqCst);
                            self.send_interval.store(saved_send_interval, SeqCst);
                            self.signal(EV_CHANGE_SEND_INTERVAL);
                            timeout = WAIT_INFINITE;
                            wait_state = 0;
                        } else if self.host.real_time() > deadline {
                            retries = retries.wrapping_add(1);
                            if retries >= self.s2aw_retries.load(SeqCst) {
                                self.boot_all_laggers(self.s2aw_number.load(SeqCst));
                                self.send_interval.store(self.default_send_interval.load(SeqCst), SeqCst);
                                self.signal(EV_CHANGE_SEND_INTERVAL);
                                timeout = WAIT_INFINITE;
                            } else {
                                self.mm().resend(self.s2aw_number.load(SeqCst));
                                deadline = self.host.real_time().wrapping_add(self.s2aw_timeout.load(SeqCst));
                            }
                        }
                    }
                    2 if self.host.real_time() > deadline => self.host.handle_reconnect_wait_timed_out(),
                    _ => {}
                }
                timed_out = false;
            }
            if exit {
                break;
            }
        }
        self.signal(EV_MAIN_FINISHED);
        0
    }

    /// The send thread ("CommSend"): a tick every send interval (50 ms early, the lateness carried to the next),
    /// with a checksum from tick 40 on; a forced tick at once; a new interval from the change event
    pub fn send_thread(&self) -> u32 {
        let wait = |interval: u32| -> i32 {
            // (long arithmetic: 32 bits, as on Windows)
            if interval == WAIT_INFINITE {
                WAIT_INFINITE as i32
            } else {
                let t = interval.wrapping_sub(50) as i32;
                if t < 0 {
                    1
                } else {
                    t
                }
            }
        };
        let mut send_interval = self.send_interval.load(SeqCst);
        let mut timeout: i32 = wait(send_interval);
        let mut last_time = self.host.time();
        self.signal(EV_SEND_STARTED);
        self.host.fpu_start();
        let events = [self.ev(EV_CHANGE_SEND_INTERVAL), self.ev(EV_SEND_EXIT), self.ev(EV_SEND_FORCE_CT)];
        loop {
            self.host.fpu_check();
            let result = self.host.wait_any(&events, timeout as u32);
            let now = self.host.time();
            let drift = last_time.wrapping_sub(now).wrapping_add(send_interval) as i32;
            match result {
                WaitAny::Set(0) => {
                    self.host.event_clear(events[0]);
                    send_interval = self.send_interval.load(SeqCst);
                    timeout = wait(send_interval);
                    last_time = now;
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(events[1]);
                    self.signal(EV_SEND_FINISHED);
                    return 0;
                }
                WaitAny::Set(2) => {
                    self.host.event_clear(events[2]);
                    if !(self.host.sim_mode() && self.sim_game_running()) {
                        self.send_communications_tick(false, true);
                    }
                    self.mm().set_force_ct(false);
                    timeout = wait(send_interval);
                    last_time = now;
                }
                WaitAny::TimedOut => {
                    if self.host.sim_mode() && self.sim_game_running() {
                        timeout = 50;
                        last_time = now;
                        continue;
                    }
                    if self.current_ct.load(SeqCst) >= self.next_checksum_ct.load(SeqCst) {
                        self.send_communications_tick(true, true);
                        self.next_checksum_ct.fetch_add(self.checksum_interval.load(SeqCst), SeqCst);
                    } else {
                        self.send_communications_tick(false, true);
                    }
                    timeout = WAIT_INFINITE as i32;
                    if send_interval != WAIT_INFINITE {
                        timeout = (drift as u32).wrapping_add(send_interval).wrapping_sub(50) as i32;
                        if timeout < 0 {
                            timeout = 1;
                        }
                    }
                    last_time = (drift as u32).wrapping_add(now);
                }
                _ => {}
            }
        }
    }

    /// The transfer thread ("CommXfer"): the queued transfers pumped every 500 ms until none remain
    pub fn xfer_thread(&self) -> u32 {
        let mut exit = false;
        let mut waiting = false;
        let mut timeout = WAIT_INFINITE;
        self.signal(EV_XFER_STARTED);
        self.host.fpu_start();
        let events = [self.ev(EV_XFER_EXIT), self.ev(EV_XFER_STUFF_WAITING)];
        while !exit {
            self.host.fpu_check();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => {
                    self.host.event_clear(events[0]);
                    exit = true;
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(events[1]);
                    waiting = true;
                    timeout = 500;
                }
                WaitAny::TimedOut => {
                    if waiting {
                        waiting = self.mm().process_xfers();
                        if !waiting {
                            timeout = WAIT_INFINITE;
                        }
                    }
                    self.host.sleep_real(1);
                }
                _ => {}
            }
        }
        self.signal(EV_XFER_FINISHED);
        0
    }

    /// The checksums' state (the tests): "tick:checksum/slot,...;..." then the out-of-sync slots
    pub fn checks_state(&self) -> String {
        let c = self.checks();
        let mut s = String::new();
        for (t, list) in &c.responses {
            s += &format!("{t}:");
            for (i, e) in list.iter().enumerate() {
                s += &format!("{}{}/{}", if i > 0 { "," } else { "" }, e.0, e.1);
            }
            s += ";";
        }
        s += " oos";
        for o in &c.oos_slots {
            s += &format!(" {o}");
        }
        s
    }

    /// `f` while another thread holds `s2aw_lock`, as a tick does: it must not wait for it.
    #[cfg(test)]
    pub(crate) fn while_a_tick_holds_the_queue<R>(&self, f: impl FnOnce() -> R) -> R
    where
        Self: Sync,
    {
        let (held, holding) = std::sync::mpsc::channel();
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let _tick = self.s2aw_lock.lock();
                held.send(()).unwrap();
                finished.recv_timeout(std::time::Duration::from_secs(5)).expect("the call waited for the tick");
            });
            holding.recv().unwrap();
            let result = f();
            done.send(()).unwrap();
            result
        })
    }

    /// The queues' lengths (the tests): the incoming inputs, the send-to-all-and-waits
    pub fn queue_lengths(&self) -> (usize, usize) {
        let i = {
            let _l = self.inputs_lock.lock();
            self.with_inputs(|q| q.queued.len())
        };
        let s = {
            let _l = self.s2aw_lock.lock();
            self.with_s2aw(|q| q.len())
        };
        (i, s)
    }
}

#[cfg(test)]
mod owned_message_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn transferred_reference_is_released_by_exactly_one_owner() {
        static RELEASES: AtomicUsize = AtomicUsize::new(0);
        let message = || {
            OwnedMessage::new(42, |m| {
                assert_eq!(m, 42);
                RELEASES.fetch_add(1, SeqCst);
            })
        };
        let closed = crate::net::ffi_server::ServerId::from_raw(usize::MAX).unwrap();
        // the closed server refuses it, and the refused message is released
        assert_eq!(closed.enqueue_owned(message(), 15000, 12), Err(crate::net::NetError::Gone));
        assert_eq!(RELEASES.load(SeqCst), 1);
        drop(QueuedMessage::Owned(message()));
        assert_eq!(RELEASES.load(SeqCst), 2);
        let queued = QueuedMessage::Owned(message());
        assert_eq!(queued.id(), 42);
        assert_eq!(queued.into_host_reference(), 42);
        assert_eq!(RELEASES.load(SeqCst), 2);
    }
}

#[cfg(test)]
mod restored_input_tests {
    use super::*;

    #[test]
    fn restored_inputs_wait_for_physics_and_are_consumed_once_in_order() {
        let mut q = PlayerInputs::default();
        q.restored.extend([7, 3, 7].map(|id| OwnedMessage::new(id, |_| {})));
        for ticks in [0xff, 0xff, 0] {
            assert!(q.resume(ticks).is_empty());
        }
        let ids = q.resume(14).into_iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!(ids, [7, 3, 7]);
        assert!(q.resume(14).is_empty());
    }
}
