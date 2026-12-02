//! A saved game's transfer between the lobby game's host and its clients as Rust objects (R6 WONLobby round 7; the
//! original EELobbyFileTransfer.cpp): EELobbyFileTransfer (the host serves the file on a port and sends it to every
//! client that connects; a client checks whether it has the host's file, by size and checksum, and else downloads
//! it, reporting its progress to the lobby game at most once a second) and its send operation SendFileOp (the file
//! in 0x2000-byte chunks over one client's socket).
//!
//! The C++ keeps `EELobbyFileTransfer` as a `RefCount` shell (the lobby game's `SmartPtr`, the completions'
//! references; the host's file name and address) and `SendFileOp` as a `SocketOp` shell whose virtuals forward
//! here. Every call on a socket, an op, the lobby game, a file or the clock is one op of the host
//! (`WONLobby/EELobbyGameHost.cpp`), the original's statements with no decision between them. The listening socket
//! and the clients' sockets are held here (a reference each, given back on release), the clients in pointer order
//! (`std::set<SmartPtr<AsyncSocket>>`'s).

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ffi::c_void;

use ee_won_gui::guistrobj::{data_units, gstr_ref, gstr_release, EeWonGstr, EE_WON_GSTR_WCHAR};
use ee_won_net::status::{WS_FAILED_TO_OPEN_FILE, WS_SUCCESS, WS_TIMED_OUT};

/// The saved games' directory (EELobbyFn2988E9's `sEELobbySavedGames`).
const SAVED_GAMES: &[u8] = b"data\\Saved Games\\";

/// The host's ops (`obj` the transfer's shell or the send op's).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonEeXferOp {
    // ---- the transfer
    /// `EELobbyGetSavedGameInfo(a, *(uint32_t*)b, *(uint32_t*)c)` (`a` a NUL-terminated path).
    SavedGameInfo = 1,
    /// `(unsigned long)PlatTimeMilliseconds64()`.
    Time,
    /// `GetMyLobbyGame()`.
    MyGame,
    /// `((EELobbyGame*)a)->UpdateTransferProgress(b, c)`.
    GameProgress,
    /// `((AsyncOp*)a)->Succeeded()` (0 or 1).
    Succeeded,
    /// `static_cast<SocketOp*>(a)->GetSocket()` (no reference).
    OpSocket,
    /// `static_cast<AcceptOp*>(a)->GetAcceptedSocket()` (no reference).
    AcceptedSocket,
    /// `static_cast<RecvChunkOp*>(a)->GetRecvOp()->GetBytesRead()`.
    BytesRead,
    /// `((RefCount*)a)->AddRef()`.
    AddRef,
    /// `((RefCount*)a)->Release()`.
    Release,
    /// `((AsyncSocket*)a)->Kill()`.
    Kill,
    /// `new QueueSocket(0)` with a reference added.
    NewSocket,
    /// `((QueueSocket*)a)->Fn2B0D90(b, 0)`: the status.
    Bind,
    /// `((QueueSocket*)a)->Listen(1000)`: the status.
    Listen,
    /// `a->SetRepeatCompletion(completion(OnClientAccepted)); a->SetRepeatOp(new AcceptOp(NULL))`.
    RepeatAccept,
    /// `a->SetCloseCompletion(completion(OnClientClosed)); a->QueueOp(new SendFileOp(path b, c bytes), -1);
    /// a->QueueOp(new CloseOp(NULL), -1)`.
    QueueSend,
    /// `this->mHost.IsValid()` (0 or 1).
    HostValid,
    /// `a->SetCloseCompletion(completion(OnClientClosed))`; a `RecvBytesOp(0, NULL)` with the completion
    /// `OnFileReceived`, the file path (`b`, `c` bytes) and the progress completion `OnProgress` every 10000 bytes;
    /// `a->QueueOp(new ConnectOp(this->mHost), -1); a->QueueOp(op, -1)`.
    QueueDownload,
    // ---- the send op
    /// `PlatFOpen(a, "rb")` (`a` a NUL-terminated path): the `FILE*` or 0.
    Open = 40,
    /// `fread(b, 1, c, (FILE*)a)`: the count.
    Read,
    /// `fclose((FILE*)a)`.
    Close,
    /// `GetSocket()->WaitForWrite(TimeLeft())`.
    WaitForWrite,
    /// `GetSocket()->Send(a, b, (int*)c)`: the status.
    Send,
    /// `TimeLeft()`.
    TimeLeft,
    // ---- R6 WON round 34: the statements of the compound cases eesplit.rs composes (the compound ops above are the
    // drivers': in the game no C++ case answers them)
    /// `new QueueSocket(0)` (no reference: the Rust adds it).
    NewQueueSocket = 60,
    /// `((QueueSocket*)a)->SetRepeatCompletion(completion(b))` (`b` an `EeWonEeXferCall`).
    SetRepeatCompletion,
    /// `((QueueSocket*)a)->SetRepeatOp(new AcceptOp(NULL))`.
    SetRepeatAccept,
    /// `((QueueSocket*)a)->SetCloseCompletion(completion(b))`.
    SetCloseCompletion,
    /// `((QueueSocket*)a)->QueueOp(new SendFileOp(path b, c bytes), -1)`.
    QueueSendFile,
    /// `((QueueSocket*)a)->QueueOp(new CloseOp(NULL), -1)`.
    QueueCloseOp,
    /// `new RecvBytesOp(0, NULL)` (no reference).
    NewRecvBytes,
    /// `((SocketOp*)a)->SetCompletion(completion(b))`.
    OpSetCompletion,
    /// `((SocketOp*)a)->SetFilePath(path b, c bytes)`.
    OpSetFilePath,
    /// `((SocketOp*)a)->SetProgressCompletion(completion(OnProgress), 10000)`.
    OpSetProgress,
    /// `((QueueSocket*)a)->QueueOp(new ConnectOp(this->mHost), -1)`.
    QueueConnect,
    /// `((QueueSocket*)a)->QueueOp((SocketOp*)b, -1)`.
    QueueOpOn,
}

/// The transfer's inward calls.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonEeXferCall {
    /// `SetPath(a, b bytes)`.
    SetPath = 1,
    /// `SetFileInfo`'s size `a` and checksum `b` (the shell keeps the name).
    SetFileInfo,
    /// `IsFileHere()` (0 or 1).
    IsFileHere,
    /// `Serve(a)`: the status.
    Serve,
    /// `Stop()`.
    Stop,
    /// `CloseClients()`.
    CloseClients,
    /// `Download()`.
    Download,
    /// the completions' callbacks (`a` the op).
    OnClientClosed,
    OnClientAccepted,
    OnProgress,
    OnFileReceived,
    /// a member: 0 `mLocalSize`, 1 `mLocalChecksum`, 2 `mSize`, 3 `mChecksum`, 4 `mLastProgressTime`,
    /// 5 `mConnection`, 6 the number of clients, 7 `mPath`'s length.
    Field,
}

/// The send op's inward calls.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonEeXferSendCall {
    /// `Start()`: the status.
    Start = 1,
    /// `Continue()`: the status.
    Continue,
    /// `CleanupHook()` (the file closed).
    Cleanup,
}

/// The host: `(object, op, a, b, c) -> result`.
pub type EeWonEeXferHostFn =
    Option<unsafe extern "C" fn(obj: *mut c_void, op: EeWonEeXferOp, a: isize, b: isize, c: isize) -> isize>;

const CHUNK: usize = 0x2000;

fn host_call(
    host: EeWonEeXferHostFn,
    obj: *mut c_void,
    xfer: *const EeWonEeXfer,
    op: EeWonEeXferOp,
    a: isize,
    b: isize,
    c: isize,
) -> isize {
    // the ops on the network objects, on their Rust objects in the game (netops.rs)
    if let Some(r) = crate::netops::xfer_op(op, a) {
        return r;
    }
    // the compound cases' statements (R6 WON round 34) and the send op (round 41), while the network core is bound
    if ee_won_net::cppnet::bound() {
        if let Some(r) = game_xfer_op(op, a, b, c, host, obj, xfer) {
            return r;
        }
        if let Some(r) = crate::eesplit::xfer_op(op, a, b, c, &|o, x, y, z| host_call(host, obj, xfer, o, x, y, z)) {
            return r;
        }
    }
    match host {
        // SAFETY: the host's contract (an op on its own object)
        Some(h) => unsafe { h(obj, op, a, b, c) },
        None => 0,
    }
}

/// A completion's callback as an op's argument (`(EeWonEeXferCall)b`).
fn xfer_call(b: isize) -> EeWonEeXferCall {
    use EeWonEeXferCall as C;
    [C::OnClientClosed, C::OnClientAccepted, C::OnProgress, C::OnFileReceived]
        .into_iter()
        .find(|&c| c as isize == b)
        .unwrap_or(C::OnFileReceived)
}

/// The transfer's ops answered in the game (R6 WON lobby and network round 41; `None`: the host's).
fn game_xfer_op(
    op: Op,
    a: isize,
    b: isize,
    c: isize,
    host: EeWonEeXferHostFn,
    obj: *mut c_void,
    xfer: *const EeWonEeXfer,
) -> Option<isize> {
    use ee_won_net::cppcore::EeWonCoreSocketOp as Kind;
    use std::ptr::null_mut;
    match op {
        // `((QueueSocket*)a)->QueueOp(new SendFileOp(path b, c bytes), -1)`: the send op a socket op of the body's
        // class (its file reads the transfer's host's)
        Op::QueueSendFile => {
            let path = if b == 0 || c <= 0 {
                &[][..]
            } else {
                // SAFETY: the transfer's own path bytes, live over the call
                unsafe { std::slice::from_raw_parts(b as *const u8, c as usize) }
            };
            let send = EeWonEeXferSend::new(obj, host, path);
            let o = ee_won_net::cppnet::new_body_socket_op(Box::new(send));
            ee_won_net::cppnet::queue_op(a as *mut c_void, o, -1);
            Some(0)
        }
        // a progress chunk's bytes read; `aSocket->QueueOp(new SocketOp(Close), -1)`; `new SocketOp(RecvBytes)`
        // `GetMyLobbyGame()` (the staging logic's slot)
        Op::MyGame => crate::lobbyprv::my_game(),
        Op::BytesRead => Some(ee_won_net::cppnet::chunk_bytes_read(a as *mut c_void) as isize),
        Op::QueueCloseOp => {
            let o = ee_won_net::cppnet::new_socket_op(Kind::Close, null_mut(), null_mut(), None, 0);
            ee_won_net::cppnet::queue_op(a as *mut c_void, o, -1);
            Some(0)
        }
        Op::NewRecvBytes => {
            Some(ee_won_net::cppnet::new_socket_op(Kind::RecvBytes, null_mut(), null_mut(), None, 0) as isize)
        }
        // R6 WON lobby and network round 45 (EELobbyGlueHost.cpp's cases, in the game only: the drivers' hosts log
        // them): the saved game's size and checksum are the glue's, the clock and the game's progress row Rust, the
        // file the C library's
        _ if !ee_won_gui::compobj::is_real_game() => None,
        // R6 WON round 53 (EELobbyGlueHost.cpp's transfer host, gone): the sockets, their completions and ops on
        // their Rust objects, the host's address the transfer's
        Op::Bind => Some(ee_won_net::cppnet::socket_bind_local(a as *mut c_void, b as u16) as isize),
        // SAFETY: the transfer's live Rust object (the op came from it)
        Op::HostValid => Some(unsafe { (*xfer).address.borrow().valid } as isize),
        Op::NewQueueSocket => Some(ee_won_net::cppnet::new_queue_socket(0) as isize),
        Op::SetRepeatCompletion | Op::SetCloseCompletion | Op::OpSetCompletion | Op::OpSetProgress => {
            let call = if op == Op::OpSetProgress { EeWonEeXferCall::OnProgress } else { xfer_call(b) };
            // SAFETY: the transfer's shell and Rust object
            let completion = unsafe { ee_won_eexfer_completion(obj, xfer, call) };
            let s = a as *mut c_void;
            match op {
                Op::SetRepeatCompletion => ee_won_net::cppnet::queue_set_repeat_completion(s, completion),
                Op::SetCloseCompletion => ee_won_net::cppnet::queue_set_close_completion(s, completion),
                Op::OpSetCompletion => ee_won_net::cppnet::op_set_completion(s, completion),
                _ => ee_won_net::cppnet::socketop_set_progress(s, completion, 10000),
            }
            Some(0)
        }
        Op::SetRepeatAccept => {
            let o = ee_won_net::cppnet::new_socket_op(Kind::Accept, null_mut(), null_mut(), None, 0);
            ee_won_net::cppnet::queue_set_repeat_op(a as *mut c_void, o);
            Some(0)
        }
        Op::OpSetFilePath => {
            // SAFETY: the transfer's path bytes, live over the call
            let path = if b == 0 || c <= 0 {
                &[][..]
            } else {
                unsafe { std::slice::from_raw_parts(b as *const u8, c as usize) }
            };
            ee_won_net::cppnet::socketop_set_path(a as *mut c_void, path);
            Some(0)
        }
        Op::QueueConnect => {
            // SAFETY: as HostValid's
            let address = unsafe { (*xfer).address.borrow().clone() };
            let o = ee_won_net::cppnet::new_socket_op(Kind::Connect, null_mut(), null_mut(), Some(&address), 0);
            ee_won_net::cppnet::queue_op(a as *mut c_void, o, -1);
            Some(0)
        }
        Op::QueueOpOn => {
            ee_won_net::cppnet::queue_op(a as *mut c_void, b as *mut c_void, -1);
            Some(0)
        }
        Op::SavedGameInfo => {
            // SAFETY: the glue's call with the op's arguments
            unsafe { crate::eeglue::ee_won_eeglue_call(crate::eeglue::EeWonEeGlueCall::SavedGameInfo, a, b, c) };
            Some(0)
        }
        Op::Time => Some(ee_base::plat_core::time::PlatTimeMilliseconds64() as u32 as isize),
        Op::GameProgress => {
            let ee = crate::modelobj::shell_ee(a);
            if !ee.is_null() {
                // SAFETY: the live game's Rust object
                unsafe {
                    crate::eegame::ee_won_eegame_call(
                        ee,
                        crate::eegame::EeWonEeGameCall::UpdateTransferProgress,
                        b,
                        c,
                        0,
                        0,
                    )
                };
            }
            Some(0)
        }
        #[cfg(not(test))]
        Op::Open => {
            extern "C" {
                fn PlatFOpen(path: *const std::ffi::c_char, mode: *const std::ffi::c_char) -> *mut c_void;
            }
            // SAFETY: a NUL-ended path (the op's contract)
            Some(unsafe { PlatFOpen(a as *const std::ffi::c_char, c"rb".as_ptr()) } as isize)
        }
        // SAFETY (the two): a stream Open gave and `c` bytes at `b`
        Op::Read => Some(unsafe { libc_fread(b as *mut c_void, c as usize, a as *mut c_void) } as isize),
        Op::Close => {
            unsafe { libc_fclose(a as *mut c_void) };
            Some(0)
        }
        _ => None,
    }
}

/// `fread(buffer, 1, count, stream)`.
unsafe fn libc_fread(buffer: *mut c_void, count: usize, stream: *mut c_void) -> usize {
    extern "C" {
        fn fread(buffer: *mut c_void, size: usize, count: usize, stream: *mut c_void) -> usize;
    }
    // SAFETY: the caller's
    unsafe { fread(buffer, 1, count, stream) }
}

/// `fclose(stream)`.
unsafe fn libc_fclose(stream: *mut c_void) {
    extern "C" {
        fn fclose(stream: *mut c_void) -> i32;
    }
    // SAFETY: the caller's
    unsafe { fclose(stream) };
}

/// A path with its NUL, as the C++ `std::string`'s `c_str()`.
fn c_path(path: &[u8]) -> Vec<u8> {
    let mut p = path.to_vec();
    p.push(0);
    p
}

/// One transfer.
pub struct EeWonEeXfer {
    obj: *mut c_void,
    host: EeWonEeXferHostFn,
    connection: Cell<isize>,
    clients: RefCell<BTreeSet<usize>>,
    path: RefCell<Vec<u8>>,
    local_size: Cell<u32>,
    local_checksum: Cell<u32>,
    size: Cell<u32>,
    checksum: Cell<u32>,
    last_progress: Cell<u32>,
    /// `mName` (+0x30): the host's file name, one counted reference to its text (null: the empty text; the
    /// shell's GUIString member until R6 WON lobby and network round 41)
    name: Cell<*mut EeWonGstr>,
    /// `mHost` (+0x3c): the host's address the download connects to (the shell's IPAddr until R6 WON round 53)
    address: RefCell<ee_won_net::ipobj::EeWonIpAddr>,
}

impl Drop for EeWonEeXfer {
    fn drop(&mut self) {
        self.set_name(0);
    }
}

type Op = EeWonEeXferOp;

impl EeWonEeXfer {
    pub fn new(obj: *mut c_void, host: EeWonEeXferHostFn) -> Self {
        EeWonEeXfer {
            obj,
            host,
            connection: Cell::new(0),
            clients: RefCell::new(BTreeSet::new()),
            path: RefCell::new(Vec::new()),
            local_size: Cell::new(0),
            local_checksum: Cell::new(0),
            size: Cell::new(0),
            checksum: Cell::new(0),
            last_progress: Cell::new(0),
            name: Cell::new(std::ptr::null_mut()),
            address: RefCell::new(Default::default()),
        }
    }

    /// `mHost = address` (the lobby game's address).
    pub(crate) fn set_address(&self, address: ee_won_net::ipobj::EeWonIpAddr) {
        *self.address.borrow_mut() = address;
    }

    /// `mHost.SetPort(port)`.
    pub(crate) fn set_address_port(&self, port: u16) {
        self.address.borrow_mut().set_port(port);
    }

    /// `mName = EELobbyStr(text)` (`text` a lobby text or 0, the empty text).
    pub(crate) fn set_name(&self, text: isize) {
        let p = text as *mut EeWonGstr;
        if !p.is_null() {
            // SAFETY: a live text (the caller's); the reference this now holds
            unsafe { gstr_ref(p) };
        }
        let old = self.name.replace(p);
        if !old.is_null() {
            // SAFETY: the reference this held
            unsafe { gstr_release(old) };
        }
    }

    /// `mName.mData.get()` (borrowed).
    pub(crate) fn name(&self) -> isize {
        let p = self.name.get();
        if p.is_null() {
            ee_won_gui::guistrobj::ee_won_gstr_empty() as isize
        } else {
            p as isize
        }
    }

    /// `SetPath(EELobbyFn2988E9() + mName)`: the saved games' directory (EELobbyGlueHost.cpp's sEELobbySavedGames)
    /// and the file's name, as the game's narrow text.
    pub(crate) fn set_saves_path(&self) {
        let mut path = SAVED_GAMES.to_vec();
        let p = self.name.get();
        if !p.is_null() {
            // SAFETY: the text this holds
            let units = unsafe { data_units(p.cast()) };
            path.extend(ee_won_gui::guistring::narrow(&units, EE_WON_GSTR_WCHAR as u32));
        }
        self.set_path(&path);
    }

    fn op(&self, op: Op, a: isize, b: isize, c: isize) -> isize {
        host_call(self.host, self.obj, self, op, a, b, c)
    }

    fn set_path(&self, path: &[u8]) {
        *self.path.borrow_mut() = path.to_vec();
        self.local_checksum.set(0);
        self.local_size.set(0);
        let p = c_path(path);
        let mut size = 0u32;
        let mut checksum = 0u32;
        self.op(
            Op::SavedGameInfo,
            p.as_ptr() as isize,
            &mut size as *mut u32 as isize,
            &mut checksum as *mut u32 as isize,
        );
        self.local_size.set(size);
        self.local_checksum.set(checksum);
    }

    fn is_file_here(&self) -> bool {
        self.size.get() == self.local_size.get() && self.checksum.get() == self.local_checksum.get()
    }

    /// A client's socket into the set, with a reference (none when it was there).
    fn insert_client(&self, socket: isize) {
        let fresh = self.clients.borrow_mut().insert(socket as usize);
        if fresh {
            self.op(Op::AddRef, socket, 0, 0);
        }
    }

    fn on_client_closed(&self, op: isize) {
        let socket = self.op(Op::OpSocket, op, 0, 0);
        let had = self.clients.borrow_mut().remove(&(socket as usize));
        if had {
            self.op(Op::Release, socket, 0, 0);
        }
    }

    fn on_client_accepted(&self, op: isize) {
        if self.op(Op::Succeeded, op, 0, 0) == 0 {
            return;
        }
        let socket = self.op(Op::AcceptedSocket, op, 0, 0);
        self.insert_client(socket);
        let path = self.path.borrow().clone();
        self.op(Op::QueueSend, socket, path.as_ptr() as isize, path.len() as isize);
    }

    fn on_progress(&self, op: isize) {
        let game = self.op(Op::MyGame, 0, 0, 0);
        if game == 0 {
            return;
        }
        let time = self.op(Op::Time, 0, 0, 0) as u32;
        if time.wrapping_sub(self.last_progress.get()) < 1000 {
            return;
        }
        self.last_progress.set(time);
        let read = self.op(Op::BytesRead, op, 0, 0);
        self.op(Op::GameProgress, game, read as i32 as isize, self.size.get() as i32 as isize);
    }

    fn on_file_received(&self, op: isize) {
        let game = self.op(Op::MyGame, 0, 0, 0);
        if game != 0 && self.op(Op::Succeeded, op, 0, 0) != 0 {
            let size = self.size.get() as i32 as isize;
            self.op(Op::GameProgress, game, size, size);
        }
    }

    fn serve(&self, port: u16) -> isize {
        self.stop();
        let socket = self.op(Op::NewSocket, 0, 0, 0);
        self.connection.set(socket);
        let status = self.op(Op::Bind, socket, port as isize, 0);
        if status != 0 {
            return status;
        }
        let status = self.op(Op::Listen, socket, 0, 0);
        if status != 0 {
            return status;
        }
        self.op(Op::RepeatAccept, socket, 0, 0);
        0
    }

    fn stop(&self) {
        self.close_clients();
        let c = self.connection.get();
        if c != 0 {
            self.op(Op::Kill, c, 0, 0);
            self.connection.set(0);
            self.op(Op::Release, c, 0, 0);
        }
    }

    fn close_clients(&self) {
        let clients: Vec<usize> = self.clients.borrow().iter().copied().collect();
        for &s in &clients {
            self.op(Op::Kill, s as isize, 0, 0);
        }
        let clients: Vec<usize> = std::mem::take(&mut *self.clients.borrow_mut()).into_iter().collect();
        for s in clients {
            self.op(Op::Release, s as isize, 0, 0);
        }
    }

    fn download(&self) {
        let empty = self.path.borrow().is_empty();
        if empty || self.op(Op::HostValid, 0, 0, 0) == 0 {
            return;
        }
        let time = self.op(Op::Time, 0, 0, 0) as u32;
        self.last_progress.set(time);
        let socket = self.op(Op::NewSocket, 0, 0, 0);
        let path = self.path.borrow().clone();
        self.op(Op::QueueDownload, socket, path.as_ptr() as isize, path.len() as isize);
        self.insert_client(socket);
        self.op(Op::Release, socket, 0, 0); // the local SmartPtr
    }

    pub fn call(&self, call: EeWonEeXferCall, a: isize, b: isize) -> isize {
        type C = EeWonEeXferCall;
        match call {
            C::SetPath => {
                let path = if a == 0 || b <= 0 {
                    Vec::new()
                } else {
                    // SAFETY: the caller's `b` bytes at `a`
                    unsafe { std::slice::from_raw_parts(a as *const u8, b as usize) }.to_vec()
                };
                self.set_path(&path);
            }
            C::SetFileInfo => {
                self.size.set(a as u32);
                self.checksum.set(b as u32);
            }
            C::IsFileHere => return self.is_file_here() as isize,
            C::Serve => return self.serve(a as u16),
            C::Stop => self.stop(),
            C::CloseClients => self.close_clients(),
            C::Download => self.download(),
            C::OnClientClosed => self.on_client_closed(a),
            C::OnClientAccepted => self.on_client_accepted(a),
            C::OnProgress => self.on_progress(a),
            C::OnFileReceived => self.on_file_received(a),
            C::Field => {
                return match a {
                    0 => self.local_size.get() as isize,
                    1 => self.local_checksum.get() as isize,
                    2 => self.size.get() as isize,
                    3 => self.checksum.get() as isize,
                    4 => self.last_progress.get() as isize,
                    5 => self.connection.get(),
                    6 => self.clients.borrow().len() as isize,
                    7 => self.path.borrow().len() as isize,
                    _ => 0,
                }
            }
        }
        0
    }

    /// The shell's destructor: the members' references given back (the clients, then the listening socket).
    fn release_all(&self) {
        let clients: Vec<usize> = std::mem::take(&mut *self.clients.borrow_mut()).into_iter().collect();
        for s in clients {
            self.op(Op::Release, s as isize, 0, 0);
        }
        let c = self.connection.replace(0);
        if c != 0 {
            self.op(Op::Release, c, 0, 0);
        }
    }
}

/// One send op: the path, the open file, the chunk and its read position.
pub struct EeWonEeXferSend {
    obj: *mut c_void,
    host: EeWonEeXferHostFn,
    path: Vec<u8>,
    file: Cell<isize>,
    buffer: RefCell<Box<[u8; CHUNK]>>,
    pos: Cell<u32>,
    len: Cell<u32>,
    /// the socket op running it as its body, over a call (null: the C++ shell's, whose host waits and sends)
    net: Cell<*const ee_won_net::sockop::EeWonSocketOp>,
    timing: Cell<Option<ee_won_net::ops::OpTiming>>,
}

impl EeWonEeXferSend {
    pub fn new(obj: *mut c_void, host: EeWonEeXferHostFn, path: &[u8]) -> Self {
        EeWonEeXferSend {
            obj,
            host,
            path: path.to_vec(),
            file: Cell::new(0),
            buffer: RefCell::new(Box::new([0; CHUNK])),
            pos: Cell::new(0),
            len: Cell::new(0),
            net: Cell::new(std::ptr::null()),
            timing: Cell::new(None),
        }
    }

    /// `GetSocket()->WaitForWrite(TimeLeft())`, `GetSocket()->Send(data, sent)` and `TimeLeft()`: on the body's op
    /// itself, or the host's.
    fn wait_for_write(&self) {
        match self.net_socket() {
            Some((s, t)) => s.wait(ee_won_net::socket::WAIT_WRITE, t.time_left(ee_won_net::ops::tick())),
            None => {
                self.op(Op::WaitForWrite, 0, 0, 0);
            }
        }
    }
    fn send(&self, data: &[u8], sent: &mut i32) -> i64 {
        match self.net_socket() {
            Some((s, _)) => {
                let mut n = -1;
                let r = s.send(data, &mut n);
                if n >= 0 {
                    *sent = n;
                }
                r
            }
            None => self.op(Op::Send, data.as_ptr() as isize, data.len() as isize, sent as *mut i32 as isize) as i64,
        }
    }
    fn time_left(&self) -> isize {
        match (self.net.get().is_null(), self.timing.get()) {
            (false, Some(t)) => t.time_left(ee_won_net::ops::tick()) as isize,
            _ => self.op(Op::TimeLeft, 0, 0, 0),
        }
    }
    fn net_socket(&self) -> Option<(&ee_won_net::sockobj::EeWonAsyncSocket, ee_won_net::ops::OpTiming)> {
        // SAFETY: the op running this body is live over the call
        let op = unsafe { self.net.get().as_ref() }?;
        Some((op.socket_object()?, self.timing.get()?))
    }
    /// A step run as the body of `op`.
    fn on_op(
        &self,
        op: &ee_won_net::sockop::EeWonSocketOp,
        timing: ee_won_net::ops::OpTiming,
        step: fn(&Self) -> i64,
    ) -> i64 {
        self.net.set(op);
        self.timing.set(Some(timing));
        let r = step(self);
        self.net.set(std::ptr::null());
        r
    }

    fn op(&self, op: Op, a: isize, b: isize, c: isize) -> isize {
        host_call(self.host, self.obj, std::ptr::null(), op, a, b, c)
    }

    fn close_file(&self) {
        let f = self.file.get();
        if f != 0 {
            self.op(Op::Close, f, 0, 0);
            self.file.set(0);
        }
    }

    fn read_chunk(&self) -> bool {
        let ptr = self.buffer.borrow_mut().as_mut_ptr() as isize;
        let mut count = self.op(Op::Read, self.file.get(), ptr, CHUNK as isize) as i32;
        if count < 0 {
            count = 0;
        }
        self.pos.set(0);
        self.len.set(count as u32);
        count > 0
    }

    fn start(&self) -> i64 {
        if self.path.is_empty() {
            return WS_FAILED_TO_OPEN_FILE;
        }
        let p = c_path(&self.path);
        let f = self.op(Op::Open, p.as_ptr() as isize, 0, 0);
        self.file.set(f);
        if f == 0 {
            return WS_FAILED_TO_OPEN_FILE;
        }
        self.read_chunk();
        self.cont()
    }

    fn cont(&self) -> i64 {
        loop {
            if self.pos.get() < self.len.get() {
                self.wait_for_write();
                let mut sent: i32 = 0;
                let status = {
                    let buffer = self.buffer.borrow();
                    self.send(&buffer[self.pos.get() as usize..self.len.get() as usize], &mut sent)
                };
                if sent > 0 {
                    self.pos.set(self.pos.get() + sent as u32);
                }
                if status == WS_TIMED_OUT && self.time_left() == 0 {
                    return WS_TIMED_OUT;
                }
                if status != WS_SUCCESS {
                    return status;
                }
            } else if !self.read_chunk() {
                self.close_file();
                return WS_SUCCESS;
            }
        }
    }

    pub fn call(&self, call: EeWonEeXferSendCall) -> i32 {
        (match call {
            EeWonEeXferSendCall::Start => self.start(),
            EeWonEeXferSendCall::Continue => self.cont(),
            EeWonEeXferSendCall::Cleanup => {
                self.close_file();
                0
            }
        }) as i32
    }
}

// the send op as a socket op's body in the game (its class's Start, Continue and CleanupHook)
impl ee_won_net::sockops::SocketBody for EeWonEeXferSend {
    fn start(&self, op: &ee_won_net::sockop::EeWonSocketOp, timing: ee_won_net::ops::OpTiming) -> i64 {
        self.on_op(op, timing, Self::start)
    }
    fn cont(&self, op: &ee_won_net::sockop::EeWonSocketOp, timing: ee_won_net::ops::OpTiming) -> i64 {
        self.on_op(op, timing, Self::cont)
    }
    fn cleanup(&self) {
        self.close_file();
    }
}

// ---- the C ABI

/// A new transfer for the C++ shell `obj`.
#[no_mangle]
pub extern "C" fn ee_won_eexfer_new(obj: *mut c_void, host: EeWonEeXferHostFn) -> *mut EeWonEeXfer {
    Box::into_raw(Box::new(EeWonEeXfer::new(obj, host)))
}

/// The shell's destructor.
///
/// # Safety
/// `p` came from [`ee_won_eexfer_new`] (or is null), not used after.
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_free(p: *mut EeWonEeXfer) {
    if !p.is_null() {
        // SAFETY: the contract
        let x = unsafe { Box::from_raw(p) };
        x.release_all();
    }
}

/// A method of the transfer.
///
/// # Safety
/// `p` is a live transfer; the host's calls may come back into it (a completion run at once).
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_call(p: *const EeWonEeXfer, call: EeWonEeXferCall, a: isize, b: isize) -> isize {
    // SAFETY: the contract; the state is in cells, no borrow is held across a host call
    match unsafe { p.as_ref() } {
        Some(x) => x.call(call, a, b),
        None => 0,
    }
}

/// `new EELobbyTransferCompletion(transfer, call)` (`LobbyCompletion<EELobbyFileTransfer>`, EELobbyGlueHost.cpp's
/// class until R6 WON round 52): a Rust-made completion holding the C++ shell `obj` whose call runs the transfer
/// `p`'s method `call` with the op on the window thread; no reference taken yet.
///
/// # Safety
/// `obj` is the live C++ transfer that owns `p`.
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_completion(
    obj: *mut c_void,
    p: *const EeWonEeXfer,
    call: EeWonEeXferCall,
) -> *mut c_void {
    let p = p as usize;
    crate::logicshell::lobby_completion(obj, move |_, op| {
        // SAFETY: the transfer lives while its shell (held by the completion) does
        unsafe { ee_won_eexfer_call(p as *const EeWonEeXfer, call, op as isize, 0) };
    })
}

/// A new send op for the C++ shell `obj`, of the file at `path` (`len` bytes).
///
/// # Safety
/// `path` holds `len` readable bytes (or `len` is 0).
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_send_new(
    obj: *mut c_void,
    host: EeWonEeXferHostFn,
    path: *const u8,
    len: usize,
) -> *mut EeWonEeXferSend {
    let p = if path.is_null() || len == 0 {
        &[][..]
    } else {
        // SAFETY: the contract
        unsafe { std::slice::from_raw_parts(path, len) }
    };
    Box::into_raw(Box::new(EeWonEeXferSend::new(obj, host, p)))
}

/// The send op's destructor (the file is not closed: the op's cleanup does that).
///
/// # Safety
/// `p` came from [`ee_won_eexfer_send_new`] (or is null), not used after.
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_send_free(p: *mut EeWonEeXferSend) {
    if !p.is_null() {
        // SAFETY: the contract
        drop(unsafe { Box::from_raw(p) });
    }
}

/// A virtual of the send op.
///
/// # Safety
/// `p` is a live send op.
#[no_mangle]
pub unsafe extern "C" fn ee_won_eexfer_send_call(p: *const EeWonEeXferSend, call: EeWonEeXferSendCall) -> i32 {
    // SAFETY: the contract
    match unsafe { p.as_ref() } {
        Some(s) => s.call(call),
        None => 0,
    }
}

#[cfg(test)]
#[path = "eexfer_tests.rs"]
mod tests;
