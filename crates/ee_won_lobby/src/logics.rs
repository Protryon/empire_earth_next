//! The lobby's PingLogic as a Rust object (R6 WONLobby round 8): the LAN game list's pings (a game host's reply timed
//! and its summary or details read, the pings beyond the connection speed queued, the hosted game's answers) with
//! its retried request PingGameOp. AccountLogic and InitLogic went with the WON Internet stack (the Internet page is
//! the lobby service's); their ops' and calls' numbers stay free.
//!
//! Every call on a lobby object (the model's games, the ops, the events) is one op of a host: the original's
//! statements with no decision between them. The decisions, the queue, the request ids, the retries and the
//! replies' bytes are here.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ops::Deref;
use std::sync::Arc;

use ee_won_core::handles::{StateCell, SyncCell};

use ee_won_net::buffer::EeWonReadBuffer;

/// The host's ops. `obj` is the shell (`PingLogic*`, `PingGameOp*`); `a`..`d`
/// are pointers or integers as each op says. An op that returns an object "held" gives Rust a reference it gives
/// back with `Release`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLogicOp {
    // ---- shared
    /// `((RefCount*)a)->AddRef()`.
    AddRef = 1,
    /// `((RefCount*)a)->Release()`.
    Release,
    /// `(int)((AsyncOp*)a)->GetStatus()`.
    OpStatus,
    /// `((AsyncOp*)a)->IsKilled()`.
    OpKilled,
    // 5..8 were AccountLogic's and InitLogic's (their numbers stay free, as the golden keeps PingLogic's)

    // ---- PingLogic
    /// `LobbyGetUDPManager()`.
    UdpManager = 20,
    /// `((UDPManager*)a)->SetDefaultCompletion(new LogicCompletion<PingLogic>(&PingLogic::HandleUDPRecv, obj))`.
    SetDefaultRecv,
    /// `static_cast<PingGameEvent*>(a)->mGame.get()`.
    #[cfg(test)]
    EventGame,
    /// `static_cast<PingGameEvent*>(a)->mFlag`.
    #[cfg(test)]
    EventFlag,
    /// `static_cast<UDPManagerRecvOp*>(a)->GetMsg()`: its data (NULL for none), its length in `*(size_t*)b`.
    RecvMsg = 24,
    /// `GetMyLobbyGame()`.
    MyGame,
    /// `((LobbyGame*)a)->GetIsHost()`.
    GameIsHost,
    /// `((LobbyGame*)a)->GetGameType()`.
    GameType,
    /// `((LobbyGame*)a)->IsInProgress()`.
    GameInProgress,
    /// `((LobbyGame*)a)->IsPinging()`.
    GameIsPinging,
    /// `((LobbyGame*)a)->IsQueryingDetails()`.
    GameQueryingDetails,
    /// `((LobbyGame*)a)->SetPing(b)`.
    GameSetPing,
    /// `((LobbyGame*)a)->SetPingReplied(true)`.
    GameSetPingReplied,
    /// the config's NoPingInProgress (false without a config; netlogicops.rs answers it from lobbyconf.rs in the game).
    NoPingInProgress,
    /// the config's PingCeiling, 5000 without a config (answered as NoPingInProgress).
    PingCeiling,
    /// `LobbyGetConnectionSpeed()`.
    ConnectionSpeed,
    /// `new WriteBuffer(3, true)` (the reply).
    ReplyNew,
    /// `((WriteBuffer*)a)->AppendBytes(b, c)`.
    BufAppend,
    /// `((LobbyGame*)a)->WriteSummary(*(WriteBuffer*)b)`.
    WriteSummary,
    /// `((LobbyGame*)a)->WriteDetails(*(WriteBuffer*)b)`.
    WriteDetails,
    /// `((UDPManager*)a)->Send(((WriteBuffer*)b)->ToByteBuffer(true).get(), ((UDPManagerRecvOp*)c)->GetFromAddr())`.
    ReplySend,
    /// `delete (WriteBuffer*)a`.
    BufFree,
    /// (obj a `PingGameOp*`) a `WriteBuffer(0, true)` of `b` bytes at `a`, `SetOutgoing(ToByteBuffer(true))`,
    /// `UDPManagerSendRecvOp::RunHook()`.
    RequestSend,
    /// (obj a `PingGameOp*`) `WONTickCount() - GetStartTime()`.
    Elapsed,
    /// `static_cast<PingGameOp*>(a)->mGame.get()`.
    OpGame,
    /// `static_cast<PingGameOp*>(a)->mRust`.
    OpRecord,
    /// `RunTrackedOp((AsyncOp*)a, new LogicCompletion<PingLogic>(&PingLogic::PingGameDone, obj), b)`.
    RunTracked,
    /// `((LobbyGame*)a)->ReadSummary(reader over *(EeWonReadBuffer*)b)` (the position written back): 0 or 1.
    ReadSummary,
    /// `((LobbyGame*)a)->ReadDetails(reader over *(EeWonReadBuffer*)b)` (the position written back).
    ReadDetails,
    /// `LobbyBroadcastEvent(new GameChangedEvent((LobbyGame*)a, 2), true)`.
    BroadcastGameChanged,
    /// `LobbyNotifyPingChange((LobbyGame*)a)`.
    NotifyPing,
    /// `mTracker.GetNumTrack()`.
    NumTracked,
    /// `dynamic_cast<PingGameOp*>(mTracker.GetTrackedOp(a))`'s `mGame.get()`, or NULL.
    TrackedGame,
    /// `mTracker.KillAll()`.
    KillTracked,
    /// `new PingGameOp((LobbyGame*)a, b, c)` held, then `SetUDPManager((UDPManager*)d)`.
    NewPingOp,
    // 60..292 were AccountLogic's and InitLogic's (gone with the WON Internet stack)
}

/// The inward calls (each a method of the logic, `a`..`c` its arguments).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, clippy::enum_variant_names)]
pub enum EeWonLogicCall {
    // ---- PingLogic
    /// `InitComponent`.
    PingInit = 1,
    /// `HandleUDPRecv(a)`.
    PingRecv = 3,
    /// `PingGameDone(a)`.
    PingDone,
    /// `GetNumPingsToDo()`.
    PingNumToDo,
    /// `PingGame(a, b, c)`.
    PingGame,
    /// `KillPings`.
    PingKill,
    /// the next request id (a member).
    PingNextId,
    /// the number of queued games (a member).
    PingPending,
}

/// Which logic an object is.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLogicKind {
    Ping = 1,
}

/// The host: `(obj, op, a, b, c, d) -> result`.
pub type EeWonLogicHostFn =
    Option<fn(obj: *mut c_void, op: EeWonLogicOp, a: isize, b: isize, c: isize, d: isize) -> isize>;

/// `PingGameOp::CheckResponse`'s answer when a read went past the reply's end (the C++ rethrows
/// `ReadBufferException`).
pub const EE_WON_LOGIC_THREW: i64 = i64::MIN;

type Op = EeWonLogicOp;

const WS_SUCCESS: i64 = 0;
const WS_NONE: i64 = 100004;
const PING_NONE: u16 = 0xffff;
const PING_NOT_PINGED: u16 = 0xfffe;
const PING_QUEUED: u16 = 0xfffd;
const PING_DETAILS: u16 = 0xfffc;

fn host_call(host: EeWonLogicHostFn, obj: *mut c_void, op: Op, a: isize, b: isize, c: isize, d: isize) -> isize {
    match host {
        Some(h) => h(obj, op, a, b, c, d),
        None => 0,
    }
}

/// A reader's next `n` bytes (the original's `ReadByte`/`ReadShort` read them; `None` where it threw).
fn take(r: &mut EeWonReadBuffer, n: u64) -> Option<&'static [u8]> {
    let at = r.take(n)?;
    // SAFETY: `take` checked the bytes are within the reader's live data
    Some(unsafe { std::slice::from_raw_parts(r.data.wrapping_add(at), n as usize) })
}

fn available(r: &EeWonReadBuffer) -> i64 {
    r.length as i64 - r.pos as i64
}

/// One logic object (its kind's members; the others stay at their defaults).
pub struct EeWonLogic {
    kind: EeWonLogicKind,
    obj: usize,
    host: EeWonLogicHostFn,
    // PingLogic
    next_id: SyncCell<u16>,
    pending: StateCell<VecDeque<isize>>,
}

/// Typed shared reference to a logic object (`PingLogic`).
#[derive(Clone)]
pub struct LogicRef(Arc<EeWonLogic>);

impl Deref for LogicRef {
    type Target = EeWonLogic;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl LogicRef {
    /// Creates a new logic of `kind` for `obj`.
    pub fn new(kind: EeWonLogicKind, obj: *mut c_void, host: EeWonLogicHostFn) -> Self {
        Self(Arc::new(EeWonLogic::new(kind, obj, host)))
    }

    /// Runs the shell's destructor (`release_all`).
    pub fn free(&self) {
        self.0.release_all();
    }
}

impl EeWonLogic {
    pub fn new(kind: EeWonLogicKind, obj: *mut c_void, host: EeWonLogicHostFn) -> Self {
        EeWonLogic {
            kind,
            obj: obj as usize,
            host,
            next_id: SyncCell::new(0),
            pending: StateCell::new(VecDeque::new()),
        }
    }

    fn op(&self, op: Op, a: isize, b: isize, c: isize, d: isize) -> isize {
        if let Some(r) = crate::netlogicops::game_model_op(op, a, b) {
            return r;
        }
        // the compositions' calls out reach the texts, the games' members and the shell's runs too (in the game;
        // the host's otherwise)
        let obj = self.obj as *mut c_void;
        let out = |o: Op, a: isize, b: isize, c: isize, d: isize| {
            crate::netlogicops::game_model_op(o, a, b)
                .or_else(|| crate::logicshell::logic_op(obj, o, a, b, c))
                .unwrap_or_else(|| host_call(self.host, obj, o, a, b, c, d))
        };
        if let Some(r) = crate::logicshell::logic_op(obj, op, a, b, c) {
            return r;
        }
        if let Some(r) = crate::netlogicops::game_logic_op(op, a, b, c, d, &out) {
            return r;
        }
        out(op, a, b, c, d)
    }

    fn op0(&self, op: Op) -> isize {
        self.op(op, 0, 0, 0, 0)
    }

    fn op1(&self, op: Op, a: isize) -> isize {
        self.op(op, a, 0, 0, 0)
    }

    fn op2(&self, op: Op, a: isize, b: isize) -> isize {
        self.op(op, a, b, 0, 0)
    }

    // ---- PingLogic

    fn ping_init(&self) {
        let manager = self.op0(Op::UdpManager);
        if manager != 0 {
            self.op1(Op::SetDefaultRecv, manager);
        }
    }

    /// `HandlePingRequest`: the hosted game's answer (a short request ends it where the original threw).
    fn ping_request(&self, reader: &mut EeWonReadBuffer, recv: isize) {
        let game = self.op0(Op::MyGame);
        if game == 0 || self.op1(Op::GameIsHost, game) == 0 {
            return;
        }
        let Some(id) = take(reader, 2) else { return };
        let id = [id[0], id[1]];
        let Some(kind) = take(reader, 1) else { return };
        let kind = kind[0];
        if self.op1(Op::GameType, game) != kind as isize {
            return;
        }
        if self.op1(Op::GameInProgress, game) != 0 && self.op0(Op::NoPingInProgress) != 0 {
            return;
        }
        let buffer = self.op0(Op::ReplyNew);
        let head = [8u8, id[0], id[1]];
        self.op(Op::BufAppend, buffer, head.as_ptr() as isize, 3, 0);
        let Some(flags) = take(reader, 1) else {
            self.op1(Op::BufFree, buffer);
            return;
        };
        let flags = flags[0] & 3;
        self.op(Op::BufAppend, buffer, &flags as *const u8 as isize, 1, 0);
        if flags & 1 != 0 {
            self.op2(Op::WriteSummary, game, buffer);
        }
        if flags & 2 != 0 {
            self.op2(Op::WriteDetails, game, buffer);
        }
        let manager = self.op0(Op::UdpManager);
        if manager != 0 {
            self.op(Op::ReplySend, manager, buffer, recv, 0);
        }
        self.op1(Op::BufFree, buffer);
    }

    fn ping_recv(&self, recv: isize) {
        if self.op1(Op::OpStatus, recv) as i32 != 0 || self.op1(Op::OpKilled, recv) != 0 {
            return;
        }
        let mut length = 0usize;
        let data = self.op2(Op::RecvMsg, recv, &mut length as *mut usize as isize);
        let mut reader = EeWonReadBuffer::new(data as *const u8, if data == 0 { 0 } else { length as _ });
        let Some(kind) = take(&mut reader, 1) else { return };
        if kind[0] as i8 == 7 {
            self.ping_request(&mut reader, recv);
        }
    }

    fn ping_done(&self, op: isize) {
        if self.op1(Op::OpKilled, op) != 0 {
            return;
        }
        let record = self.op1(Op::OpRecord, op) as *const EeWonPingOp;
        // SAFETY: the op's live record (the op is held by its completion)
        let record = unsafe { &*record };
        let ping = record.ping.get();
        let game = self.op1(Op::OpGame, op);
        if ping != PING_NONE {
            self.op1(Op::GameSetPingReplied, game);
        } else if record.retries.get() < 3 {
            record.retries.set(record.retries.get() + 1);
            let timeout = self.op0(Op::PingCeiling);
            self.op2(Op::RunTracked, op, timeout);
            return;
        }
        self.op2(Op::GameSetPing, game, ping as isize);
        let reply = record.reply.borrow().clone();
        if let Some(reply) = reply {
            let mut reader = EeWonReadBuffer::new(reply.as_ptr(), reply.len() as _);
            let flags = record.flags.get();
            let mut ok = true;
            if flags & 1 != 0 {
                ok = self.op2(Op::ReadSummary, game, &mut reader as *mut EeWonReadBuffer as isize) != 0;
            }
            if flags & 2 != 0 && ok {
                self.op2(Op::ReadDetails, game, &mut reader as *mut EeWonReadBuffer as isize);
            }
        }
        self.op1(Op::BroadcastGameChanged, game);
        self.op1(Op::NotifyPing, game);
        let maximum = self.op0(Op::ConnectionSpeed) as u16 as i64;
        loop {
            if self.pending.borrow().is_empty() {
                break;
            }
            if self.op0(Op::NumTracked) as i64 >= maximum && maximum != 0 {
                break;
            }
            let Some(next) = self.pending.borrow_mut().pop_front() else { break };
            if self.op1(Op::GameIsPinging, next) != 0 && self.op1(Op::GameQueryingDetails, next) == 0 {
                self.op2(Op::GameSetPing, next, PING_NOT_PINGED as isize);
                self.ping_game(next, false, true);
            }
            self.op1(Op::Release, next);
        }
    }

    fn ping_num_to_do(&self) -> isize {
        let pending = self.pending.borrow().len() as isize;
        pending + self.op0(Op::NumTracked) as i32 as isize
    }

    fn ping_game(&self, game: isize, details: bool, force: bool) {
        if game == 0 {
            return;
        }
        if self.op1(Op::GameInProgress, game) != 0 && self.op0(Op::NoPingInProgress) != 0 {
            return;
        }
        if details {
            if self.op1(Op::GameQueryingDetails, game) != 0 {
                return;
            }
        } else if self.op1(Op::GameIsPinging, game) != 0 {
            return;
        }
        if !force && !details {
            let maximum = self.op0(Op::ConnectionSpeed) as u16 as i64;
            if self.op0(Op::NumTracked) as i64 >= maximum && maximum > 0 {
                self.op2(Op::GameSetPing, game, PING_QUEUED as isize);
                self.op1(Op::NotifyPing, game);
                self.op1(Op::AddRef, game);
                self.pending.borrow_mut().push_back(game);
                return;
            }
        }
        let manager = self.op0(Op::UdpManager);
        if manager == 0 {
            return;
        }
        self.op2(Op::GameSetPing, game, if details { PING_DETAILS } else { PING_QUEUED } as isize);
        self.op1(Op::NotifyPing, game);
        let mut flags = 0isize;
        if self.op1(Op::GameType, game) == 3 {
            flags = 1;
        }
        if details {
            flags |= 2;
        }
        let id = self.next_id.get();
        self.next_id.set(id.wrapping_add(1));
        let op = self.op(Op::NewPingOp, game, id as isize, flags, manager);
        let timeout = self.op0(Op::PingCeiling);
        self.op2(Op::RunTracked, op, timeout);
        self.op1(Op::Release, op);
    }

    fn ping_kill(&self) {
        let pending: Vec<isize> = self.pending.borrow().iter().copied().collect();
        for &game in &pending {
            self.op2(Op::GameSetPing, game, PING_NOT_PINGED as isize);
        }
        let mut index = 0;
        while index < self.op0(Op::NumTracked) as i32 {
            let game = self.op1(Op::TrackedGame, index as isize);
            if game != 0 {
                self.op2(Op::GameSetPing, game, PING_NOT_PINGED as isize);
            }
            index += 1;
        }
        let cleared: Vec<isize> = self.pending.borrow_mut().drain(..).collect();
        for game in cleared {
            self.op1(Op::Release, game);
        }
        self.op0(Op::KillTracked);
    }

    pub fn call(&self, call: EeWonLogicCall, a: isize, b: isize, c: isize) -> isize {
        type C = EeWonLogicCall;
        match call {
            C::PingInit => self.ping_init(),
            C::PingRecv => self.ping_recv(a),
            C::PingDone => self.ping_done(a),
            C::PingNumToDo => return self.ping_num_to_do(),
            C::PingGame => self.ping_game(a, b != 0, c != 0),
            C::PingKill => self.ping_kill(),
            C::PingNextId => return self.next_id.get() as isize,
            C::PingPending => return self.pending.borrow().len() as isize,
        }
        0
    }

    /// The shell's destructor: the queued games' references given back.
    fn release_all(&self) {
        if self.kind == EeWonLogicKind::Ping {
            let games: Vec<isize> = self.pending.borrow_mut().drain(..).collect();
            for game in games {
                self.op1(Op::Release, game);
            }
        }
    }
}

/// `PingGameOp`'s members: the request id, the ping time (0xffff: no reply yet), the reply's flags (the request's
/// until a reply), the retries and the reply's bytes after its flags.
pub struct EeWonPingOp {
    /// the C++ op the host's calls get (a body's: set at its run, R6 WON lobby and network round 36)
    obj: Cell<*mut c_void>,
    host: EeWonLogicHostFn,
    /// `mGame` (a body's, a reference held; 0 for a driver's op, whose shell keeps it)
    game: isize,
    request_id: u16,
    ping: Cell<u16>,
    flags: Cell<u8>,
    retries: Cell<u16>,
    reply: RefCell<Option<Vec<u8>>>,
}

/// `PingGameOp`'s virtuals.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum EeWonPingOpCall {
    /// `RunHook()` (`a` the game).
    RunHook = 1,
    /// `CheckResponse(*(EeWonReadBuffer*)a)`: the status, or [`EE_WON_LOGIC_THREW`].
    CheckResponse,
    /// a member: 0 the request id, 1 the ping, 2 the flags, 3 the retries, 4 the reply's length (-1: none), 5 a
    /// body's game.
    Field,
}

impl EeWonPingOp {
    fn op(&self, op: Op, a: isize, b: isize) -> isize {
        // the game's references and its game's members are Rust's (netlogicops.rs), as the logic's own ops
        crate::netlogicops::game_prv_op(op, a, b, 0)
            .or_else(|| crate::netlogicops::game_model_op(op, a, b))
            .unwrap_or_else(|| host_call(self.host, self.obj.get(), op, a, b, 0, 0))
    }

    /// `r`: a body's request (the outgoing bytes set on it, R6 WON lobby and network round 40), else null (the
    /// host's `RequestSend`).
    fn run_hook(&self, game: isize, r: *const ee_won_net::udpops::EeWonUdpSendRecvOp) {
        let id = self.request_id.to_le_bytes();
        let kind = self.op(Op::GameType, game, 0) as u8;
        let request = [7u8, id[0], id[1], kind, self.flags.get()];
        self.ping.set(PING_NONE);
        if r.is_null() {
            self.op(Op::RequestSend, request.as_ptr() as isize, request.len() as isize);
        } else {
            // SAFETY: the body's live request
            unsafe { ee_won_net::udpops::ee_won_udpsendrecvop_set_outgoing_bytes(r, request.as_ptr(), request.len()) };
        }
    }

    /// The ping time: `WONTickCount() - GetStartTime()` on a body's op (`real`), else the host's `Elapsed`.
    fn elapsed(&self, real: bool) -> isize {
        if real {
            if let Some(start) = ee_won_net::cppcore::op_start_time(self.obj.get()) {
                return ee_won_net::ops::tick().wrapping_sub(start) as isize;
            }
        }
        self.op(Op::Elapsed, 0, 0)
    }

    fn check_response(&self, reader: &mut EeWonReadBuffer, real: bool) -> i64 {
        let Some(kind) = take(reader, 1) else { return EE_WON_LOGIC_THREW };
        if kind[0] != 8 {
            return WS_NONE;
        }
        let Some(id) = take(reader, 2) else { return EE_WON_LOGIC_THREW };
        // the signed ReadShort is compared with the unsigned member: ids from 0x8000 never match
        if i16::from_le_bytes([id[0], id[1]]) as i32 != self.request_id as i32 {
            return WS_NONE;
        }
        self.ping.set(self.elapsed(real) as u16);
        self.flags.set(0);
        if available(reader) <= 0 {
            return WS_SUCCESS;
        }
        let Some(flags) = take(reader, 1) else { return EE_WON_LOGIC_THREW };
        self.flags.set(flags[0]);
        let length = available(reader).max(0) as u64;
        let Some(rest) = take(reader, length) else { return EE_WON_LOGIC_THREW };
        *self.reply.borrow_mut() = Some(rest.to_vec());
        WS_SUCCESS
    }
}

// ---- ping op C ABI

/// A new ping op's members for `obj`.
#[cfg(test)]
pub(crate) fn ee_won_pingop_new(
    obj: *mut c_void,
    host: EeWonLogicHostFn,
    request_id: u16,
    flags: u8,
) -> *mut EeWonPingOp {
    Box::into_raw(Box::new(EeWonPingOp {
        obj: Cell::new(obj),
        host,
        game: 0,
        request_id,
        ping: Cell::new(0),
        flags: Cell::new(flags),
        retries: Cell::new(0),
        reply: RefCell::new(None),
    }))
}

// `PingGameOp::RunHook`: the request built and handed to the host (`RequestSend`), before the base's run
unsafe extern "C" fn ping_body_run(
    ctx: *mut c_void,
    op: *mut c_void,
    r: *const ee_won_net::udpops::EeWonUdpSendRecvOp,
) {
    // SAFETY: the body's contract: the op's live members
    let x = unsafe { &*(ctx as *const EeWonPingOp) };
    x.obj.set(op);
    x.run_hook(x.game, r);
}
// `PingGameOp::CheckResponse`
unsafe extern "C" fn ping_body_check(ctx: *mut c_void, op: *mut c_void, reader: *mut EeWonReadBuffer) -> i64 {
    // SAFETY: the body's contract: the op's live members and a live reader
    let x = unsafe { &*(ctx as *const EeWonPingOp) };
    x.obj.set(op);
    x.check_response(unsafe { &mut *reader }, true)
}
// `~PingGameOp`: the members freed, the game's reference given back
unsafe extern "C" fn ping_body_free(ctx: *mut c_void) {
    // SAFETY: the body's members, freed once
    let x = unsafe { Box::from_raw(ctx as *mut EeWonPingOp) };
    x.op(Op::Release, x.game, 0);
}

/// `PingGameOp(game, request id, flags)`'s body.
pub(crate) fn ee_won_pingop_body(
    game: isize,
    host: EeWonLogicHostFn,
    request_id: u16,
    flags: u8,
) -> ee_won_net::udpops::EeWonUdpBody {
    let x = Box::new(EeWonPingOp {
        obj: Cell::new(std::ptr::null_mut()),
        host,
        game,
        request_id,
        ping: Cell::new(0),
        flags: Cell::new(flags),
        retries: Cell::new(0),
        reply: RefCell::new(None),
    });
    x.op(Op::AddRef, game, 0);
    ee_won_net::udpops::EeWonUdpBody {
        kind: ee_won_net::udpops::EE_WON_UDP_BODY_PING,
        ctx: Box::into_raw(x) as *mut c_void,
        run: Some(ping_body_run),
        check: Some(ping_body_check),
        free: Some(ping_body_free),
        retry_limit: 0,
        timeout: 10000,
    }
}

/// The ping op's destructor.
///
/// # Safety
/// `p` came from [`ee_won_pingop_new`] (or is null), not used after.
#[cfg(test)]
pub(crate) unsafe fn ee_won_pingop_free(p: *mut EeWonPingOp) {
    if !p.is_null() {
        // SAFETY: the contract
        drop(unsafe { Box::from_raw(p) });
    }
}

/// A virtual of the ping op.
///
/// # Safety
/// `p` is a live ping op; for `CheckResponse`, `a` is a live reader.
pub(crate) unsafe fn ee_won_pingop_call(p: *const EeWonPingOp, call: EeWonPingOpCall, a: isize) -> i64 {
    // SAFETY: the contract
    let Some(x) = (unsafe { p.as_ref() }) else { return 0 };
    match call {
        EeWonPingOpCall::RunHook => {
            x.run_hook(a, std::ptr::null());
            0
        }
        // SAFETY: the contract
        EeWonPingOpCall::CheckResponse => x.check_response(unsafe { &mut *(a as *mut EeWonReadBuffer) }, false),
        EeWonPingOpCall::Field => match a {
            0 => x.request_id as i64,
            1 => x.ping.get() as i64,
            2 => x.flags.get() as i64,
            3 => x.retries.get() as i64,
            5 => x.game as i64,
            _ => x.reply.borrow().as_ref().map_or(-1, |r| r.len() as i64),
        },
    }
}

#[cfg(test)]
#[path = "logics_tests.rs"]
mod tests;
