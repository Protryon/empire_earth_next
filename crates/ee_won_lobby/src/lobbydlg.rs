//! Minimal dialog support for the historical account status, connection and saved-game traces.
//! No game code uses this module. Keep the recorded operation numbers stable across removals.
use std::collections::HashMap;
use std::ffi::CStr;
use std::ffi::{c_char, c_void};
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::{Mutex, Weak};

use ee_won_core::handles::StateCell;
use ee_won_core::handles::SyncCell;

use crate::dialogs;
use crate::eegame::{game_call, EeWonEeGameCall as GC};

/// A NUL-terminated string's bytes (none for NULL).
///
/// # Safety
/// `p` is NULL or a NUL-terminated string.
unsafe fn cstr_bytes(p: isize) -> Vec<u8> {
    if p == 0 {
        return Vec::new();
    }
    // SAFETY: the contract
    unsafe { CStr::from_ptr(p as *const c_char) }.to_bytes().to_vec()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgKind {
    Status = 8,
    OkCancel = 9,
    Connect = 15,
    File = 16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgType {
    Button = 1,
    Label = 2,
    Component = 4,
    Frame = 5,
    List = 8,
}
struct EeWonLobbyDlgSlot {
    name: &'static str,
    file: &'static str,
    line: i32,
    ty: EeWonLobbyDlgType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgString {
    Ok = 8,
    Cancel = 9,
    AbortLaunch = 10,
    LeaveGame = 11,
}
use crate::evmap::EeWonLobbyDlgEvent;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgOp {
    Find = 1,
    Release = 2,
    BaseEvent = 3,
    Relayout = 4,
    RequestFocus = 5,
    ButtonSetString = 19,
    Width = 32,
    Height = 33,
    Left = 34,
    Top = 35,
    SetSize = 36,
    SetSizeAtLeast = 37,
    SetDesiredSize = 38,
    SetDesiredWidth = 39,
    SetPos = 40,
    SetVertPad = 41,
    LabelSetText = 42,
    ButtonSetText = 43,
    FrameLeft = 44,
    FrameRight = 45,
    RootWidth = 46,
    RootHeight = 47,
    FontStringWidth = 48,
    FontStringWidthRange = 49,
    FontCharWidth = 50,
    FontHeight = 51,
    TickCount = 52,
    Invalidate = 53,
    IsDragging = 54,
    SetDragging = 55,
    TitleText = 56,
    ListBeginUpdate = 62,
    ListEndUpdate = 63,
    ListClear = 64,
    AdapterAddDefault = 72,
    ListNumItems = 75,
    AdapterInsertRow = 80,
    ListGetSel = 85,
    AddRef = 87,
    GameIsHost = 95,
    GameRust = 96,
    ConnectInsert = 97,
    DoDialog = 98,
    RootWindow = 99,
    EndDialog = 100,
    ListGetItem = 101,
    ConnectItemSlot = 102,
    ConnectItemSetImage = 103,
    ConnectItemNotReady = 104,
    FindFirst = 105,
    FindNameLength = 106,
    FileListInsert = 107,
    FindNext = 108,
    FindClose = 109,
    ItemText = 110,
    LoadSavedGame = 111,
    Root = 112,
    FileAskDelete = 113,
    FileDelete = 114,
    ListRemove = 115,
    EventDoubleClick = 116,
    EventButton = 117,
    ListRefresh = 118,
    AdminTitleRes = 121,
    TitleNew = 125,
    TitleAppendSpace = 126,
    TitleAppendName = 127,
    TitleFree = 128,
    AdapterSetDefaultName = 129,
    NameLength = 130,
    FileListInsertName = 131,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgCall {
    Init = 1,
    Event = 2,
    Slot = 4,
    Field = 15,
    SetText = 16,
    SetStatus = 17,
    SetStartTick = 18,
    ConnectRun = 27,
    ConnectEnd = 28,
    ConnectSetConnected = 29,
    FileListFiles = 30,
}
/// The host: `(dialog, op, a, b, c) -> result`. `dialog` is the C++ dialog the Rust object belongs to.
pub type EeWonLobbyDlgHostFn =
    Option<fn(dialog: *mut c_void, op: EeWonLobbyDlgOp, a: isize, b: isize, c: isize) -> isize>;

const MAX_SLOTS: usize = 7;

macro_rules! slot {
    ($name:literal, $file:literal, $line:expr, $ty:ident) => {
        EeWonLobbyDlgSlot { name: $name, file: $file, line: $line, ty: EeWonLobbyDlgType::$ty }
    };
}

static STATUS: [EeWonLobbyDlgSlot; 6] = [
    slot!("TitleLabel", "StatusDialog.cpp", 28, Label),
    slot!("CloseButton", "StatusDialog.cpp", 29, Button),
    slot!("StatusLabel", "StatusDialog.cpp", 30, Label),
    slot!("CancelButton", "StatusDialog.cpp", 31, Button),
    slot!("DialogComponent", "StatusDialog.cpp", 34, Component),
    slot!("Back", "StatusDialog.cpp", 33, Frame),
];
static OK_CANCEL: [EeWonLobbyDlgSlot; 7] = [
    slot!("TitleLabel", "OkCancelDialog.cpp", 26, Label),
    slot!("BodyLabel", "OkCancelDialog.cpp", 28, Label),
    slot!("OKButton", "OkCancelDialog.cpp", 30, Button),
    slot!("CancelButton", "OkCancelDialog.cpp", 31, Button),
    slot!("CloseButton", "OkCancelDialog.cpp", 27, Button),
    slot!("DialogComponent", "OkCancelDialog.cpp", 34, Component),
    slot!("Back", "OkCancelDialog.cpp", 33, Frame),
];
static CONNECT: [EeWonLobbyDlgSlot; 2] = [
    slot!("ConnectList", "EELobbyConnectDialog.cpp", 61, List),
    slot!("CancelButton", "EELobbyConnectDialog.cpp", 62, Button),
];
static FILE: [EeWonLobbyDlgSlot; 4] = [
    slot!("FileList", "EELobbyFileDialog.cpp", 37, List),
    slot!("DeleteButton", "EELobbyFileDialog.cpp", 40, Button),
    slot!("LoadButton", "EELobbyFileDialog.cpp", 38, Button),
    slot!("CancelButton", "EELobbyFileDialog.cpp", 39, Button),
];
/// StatusDialog looked its frame up before its body.
const STATUS_INIT_ORDER: [usize; 6] = [0, 1, 2, 3, 5, 4];
/// OkCancelDialog looked up its title, close button, body, buttons, frame, then its body component.
const OK_CANCEL_INIT_ORDER: [usize; 7] = [0, 4, 1, 2, 3, 6, 5];
/// EELobbyFileDialog looked its list, load, cancel, then delete button up.
const FILE_INIT_ORDER: [usize; 4] = [0, 2, 3, 1];

/// A kind's controls in member order (the order the `SmartPtr` members were destroyed in reverse).
fn slots(kind: EeWonLobbyDlgKind) -> &'static [EeWonLobbyDlgSlot] {
    match kind {
        EeWonLobbyDlgKind::Status => &STATUS,
        EeWonLobbyDlgKind::OkCancel => &OK_CANCEL,
        EeWonLobbyDlgKind::Connect => &CONNECT,
        EeWonLobbyDlgKind::File => &FILE,
    }
}

/// Compare the resource lookup with the original trace, retaining its source location.
pub(crate) fn find_trace(config: isize, kind: isize, index: isize) -> String {
    let table = match kind {
        8 => STATUS.as_slice(),
        9 => OK_CANCEL.as_slice(),
        15 => CONNECT.as_slice(),
        16 => FILE.as_slice(),
        _ => panic!("unknown dialog kind {kind}"),
    };
    let slot = &table[index as usize];
    format!("op {} {} {} {} {} {}", Op::Find as u32, config, slot.name, slot.file, slot.line, slot.ty as u32)
}

use EeWonLobbyDlgOp as Op;

// the controls of each kind, by member index
const ST_TITLE: usize = 0;
const ST_CLOSE: usize = 1;
const ST_STATUS: usize = 2;
const ST_CANCEL: usize = 3;
const ST_BODY: usize = 4;
const ST_BACK: usize = 5;
const OC_TITLE: usize = 0;
const OC_BODY: usize = 1;
const OC_OK: usize = 2;
const OC_CANCEL: usize = 3;
const OC_CLOSE: usize = 4;
const OC_COMPONENT: usize = 5;
const OC_BACK: usize = 6;
const CN_LIST: usize = 0;
const CN_CANCEL: usize = 1;
const FD_LIST: usize = 0;
const FD_DELETE: usize = 1;
const FD_LOAD: usize = 2;
/// The dialogs' OK (100001) and Cancel (100002) results.
pub(crate) const DIALOG_OK: isize = 100001;
const DIALOG_CANCEL: isize = 100002;
/// One lobby dialog's Rust half.
pub struct EeWonLobbyDlg {
    id: usize,
    dialog: usize,
    host: EeWonLobbyDlgHostFn,
    kind: EeWonLobbyDlgKind,
    controls: [SyncCell<isize>; MAX_SLOTS],
    /// StatusDialog's `mStartTick` (its constructor's tick, set through `SetStartTick`).
    start_tick: SyncCell<u32>,
    /// EELobbyConnectDialog's `mIsRunning` (false from its constructor).
    running: SyncCell<bool>,
    /// EELobbyConnectDialog's `mIsEnded` (unset by its constructor: false here).
    ended: SyncCell<bool>,
    /// EELobbyFileDialog's `mDirectory` and `mExtension` (`std::string`s: bytes).
    directory: StateCell<Vec<u8>>,
    extension: StateCell<Vec<u8>>,
}

/// Typed shared reference to a lobby dialog object.
#[derive(Clone)]
pub struct LobbyDlgRef(Arc<EeWonLobbyDlg>);

impl Deref for LobbyDlgRef {
    type Target = EeWonLobbyDlg;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
/// Weak back-references by unique id (for `Op::DialogRust` bridges).
static BY_ID: Mutex<Option<HashMap<usize, Weak<EeWonLobbyDlg>>>> = Mutex::new(None);

/// Looks up a live `LobbyDlgRef` by its unique id (upgrading its `Weak` back-reference).
pub fn lookup(id: isize) -> Option<LobbyDlgRef> {
    if id <= 0 {
        return None;
    }
    let weak = BY_ID.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&(id as usize))?.clone();
    weak.upgrade().map(LobbyDlgRef)
}

impl LobbyDlgRef {
    fn insert(d: EeWonLobbyDlg) -> Self {
        let id = d.id;
        let arc = Arc::new(d);
        BY_ID
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(id, Arc::downgrade(&arc));
        Self(arc)
    }

    /// Creates a new dialog object for `dialog` of `kind`.
    pub fn new(dialog: *mut c_void, kind: EeWonLobbyDlgKind, host: EeWonLobbyDlgHostFn) -> Self {
        Self::insert(EeWonLobbyDlg::new(dialog, kind, host))
    }

    /// The unique non-zero id for `isize`-typed op bridges (`Op::DialogRust`).
    pub fn id(&self) -> isize {
        self.0.id as isize
    }

    /// Releases the controls (reverse member order) and removes the weak entry.
    pub fn free(&self) {
        if let Some(m) = BY_ID.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            m.remove(&self.0.id);
        }
        self.0.release_all();
    }
}

impl EeWonLobbyDlg {
    pub fn new(dialog: *mut c_void, kind: EeWonLobbyDlgKind, host: EeWonLobbyDlgHostFn) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            dialog: dialog as usize,
            host,
            kind,
            controls: Default::default(),
            start_tick: SyncCell::new(0),
            running: SyncCell::new(false),
            ended: SyncCell::new(false),
            directory: StateCell::new(Vec::new()),
            extension: StateCell::new(Vec::new()),
        }
    }

    fn op(&self, op: Op, a: isize, b: isize, c: isize) -> isize {
        match self.host {
            Some(f) => f(self.dialog as *mut c_void, op, a, b, c),
            None => 0,
        }
    }

    fn ctl(&self, i: usize) -> isize {
        self.controls[i].get()
    }

    /// An op on control `i`.
    fn on(&self, i: usize, op: Op, b: isize, c: isize) -> isize {
        self.op(op, self.ctl(i), b, c)
    }

    /// `InitComponent` for a config init: every control looked up in the original's order (`SmartPtr`
    /// assignment: the new one held before the old one is released).
    fn init(&self, config: isize) {
        let table = slots(self.kind);
        let order: Vec<usize> = match self.kind {
            EeWonLobbyDlgKind::Status => STATUS_INIT_ORDER.to_vec(),
            EeWonLobbyDlgKind::OkCancel => OK_CANCEL_INIT_ORDER.to_vec(),
            EeWonLobbyDlgKind::File => FILE_INIT_ORDER.to_vec(),
            _ => (0..table.len()).collect(),
        };
        for i in order {
            let found = self.op(Op::Find, config, self.kind as isize, i as isize);
            let old = self.controls[i].replace(found);
            if old != 0 {
                self.op(Op::Release, old, 0, 0);
            }
        }
    }

    pub fn call(&self, call: EeWonLobbyDlgCall, a: isize, b: isize, c: isize) -> isize {
        use EeWonLobbyDlgCall as C;
        match call {
            C::Init => self.init(a),
            C::Event if self.kind == EeWonLobbyDlgKind::File => self.file_event(a, b as u32, c),
            C::Event => {
                self.op(Op::BaseEvent, a, 0, 0);
            }
            C::Slot => return if (a as usize) < MAX_SLOTS { self.ctl(a as usize) } else { 0 },
            C::Field => {
                return match a {
                    4 => self.start_tick.get() as isize,
                    7 => self.running.get() as isize,
                    8 => self.ended.get() as isize,
                    _ => 0,
                }
            }
            C::SetText => self.status_set_text(a, b, c != 0),
            C::SetStatus => {
                if self.kind == EeWonLobbyDlgKind::Status {
                    let title = self.on(ST_TITLE, Op::TitleText, 0, 0);
                    self.status_set_text(title, a, b != 0);
                }
            }
            C::SetStartTick => self.start_tick.set(a as u32),
            C::ConnectRun => {
                if self.kind == EeWonLobbyDlgKind::Connect {
                    return self.connect_run(a) as isize;
                }
            }
            C::ConnectEnd => {
                if self.kind == EeWonLobbyDlgKind::Connect {
                    self.connect_end(a != 0)
                }
            }
            C::ConnectSetConnected => {
                if self.kind == EeWonLobbyDlgKind::Connect {
                    self.connect_set_connected(a as u8, b != 0)
                }
            }
            C::FileListFiles => {
                if self.kind == EeWonLobbyDlgKind::File {
                    // SAFETY: the caller's two NUL-terminated strings (the contract)
                    let (dir, ext) = unsafe { (cstr_bytes(a), cstr_bytes(b)) };
                    self.list_files(dir, ext);
                }
            }
        }
        0
    }
}

// Only the golden traces exercise the original control messages for both dialogs.
impl EeWonLobbyDlg {
    // ---- EELobbyFileDialog

    /// ListFiles: the directory's files with the extension, listed without it (the directory ends in a separator).
    fn list_files(&self, mut dir: Vec<u8>, ext: Vec<u8>) {
        let list = self.ctl(FD_LIST);
        self.op(Op::ListBeginUpdate, list, 0, 0);
        self.op(Op::ListClear, list, 1, 0);
        if let Some(&last) = dir.last() {
            if last != b'/' && last != b'\\' {
                dir.push(b'\\');
            }
        }
        let mut pattern = dir.clone();
        pattern.push(b'*');
        pattern.extend_from_slice(&ext);
        pattern.push(0);
        *self.directory.borrow_mut() = dir;
        *self.extension.borrow_mut() = ext.clone();
        let find = self.op(Op::FindFirst, pattern.as_ptr() as isize, 0, 0);
        if find != 0 {
            loop {
                let length = self.op(Op::FindNameLength, find, 0, 0);
                if length > ext.len() as isize {
                    self.op(Op::FileListInsert, list, find, length - ext.len() as isize);
                }
                if self.op(Op::FindNext, find, 0, 0) == 0 {
                    break;
                }
            }
            self.op(Op::FindClose, find, 0, 0);
        }
        self.op(Op::ListEndUpdate, list, 0, 0);
    }

    /// A file entry's text (`TextListItem::mText`).
    fn item_text(&self, item: isize) -> Vec<u8> {
        let text = self.op(Op::ItemText, item, 0, 0);
        // SAFETY: the op's NUL-terminated copy of the entry's text, read before the next op
        unsafe { cstr_bytes(text) }
    }

    /// GetSelectedFile: the selected entry's path (the directory, the name, the extension), empty without one; as
    /// a NUL-terminated string.
    fn selected_file(&self) -> Vec<u8> {
        let item = self.op(Op::ListGetSel, self.ctl(FD_LIST), 0, 0);
        let mut path = Vec::new();
        if item != 0 {
            let name = self.item_text(item);
            path.extend_from_slice(&self.directory.borrow());
            path.extend_from_slice(&name);
            path.extend_from_slice(&self.extension.borrow());
        }
        path.push(0);
        path
    }

    /// LoadSelectedFile: the saved game loaded; the dialog ends with OK when that worked.
    fn load_selected_file(&self) {
        let path = self.selected_file();
        if path.len() > 1 && self.op(Op::LoadSavedGame, path.as_ptr() as isize, 0, 0) != 0 {
            let root = self.me(Op::Root, 0, 0);
            self.op(Op::EndDialog, root, DIALOG_OK, 0);
        }
    }

    fn delete_selected_file(&self) -> bool {
        if self.op(Op::FileAskDelete, 0, 0, 0) != DIALOG_OK {
            return false;
        }
        self.delete_file_now();
        true
    }

    /// The selected file removed, and its entry from the list.
    fn delete_file_now(&self) {
        let path = self.selected_file();
        self.op(Op::FileDelete, path.as_ptr() as isize, 0, 0);
        let list = self.ctl(FD_LIST);
        let item = self.op(Op::ListGetSel, list, 0, 0);
        self.op(Op::ListRemove, list, item, 0);
    }

    /// HandleComponentEvent: Delete (after a yes) removes the file and its entry; Load or a left double click
    /// loads it; anything else (a refused delete too) goes to the dialog.
    fn file_event(&self, event: isize, kind: u32, component: isize) {
        if kind == EeWonLobbyDlgEvent::ButtonPressed as u32 {
            if component == self.ctl(FD_DELETE) {
                if self.delete_selected_file() {
                    return;
                }
            } else if component == self.ctl(FD_LOAD) {
                self.load_selected_file();
                return;
            }
        } else if kind == EeWonLobbyDlgEvent::ListItemClicked as u32 {
            if self.op(Op::EventDoubleClick, event, 0, 0) != 0 && self.op(Op::EventButton, event, 0, 0) == 0 {
                self.load_selected_file();
            }
            return;
        }
        self.op(Op::BaseEvent, event, 0, 0);
    }

    /// EELobbyConnectDialog::Run: the game's seated players listed (the host ready, the others searching); unless
    /// all are ready, the dialog runs until every player connected (OK) or it is cancelled.
    fn connect_run(&self, game: isize) -> bool {
        if self.running.get() {
            return false;
        }
        if self.connect_list(game) {
            return true;
        }
        self.on(CN_LIST, Op::RequestFocus, 0, 0);
        self.ended.set(false);
        self.running.set(true);
        let result = self.me(Op::DoDialog, 0, 0);
        self.running.set(false);
        result == DIALOG_OK
    }

    /// The connect dialog's lines for `game`'s seated players (the host ready, the others searching) and its button
    /// (Abort Launch for the host, else Leave Game): whether every listed player is ready already.
    fn connect_list(&self, game: isize) -> bool {
        let mut all = true;
        let host = self.op(Op::GameIsHost, game, 0, 0) != 0;
        let text = if host { EeWonLobbyDlgString::AbortLaunch } else { EeWonLobbyDlgString::LeaveGame };
        self.on(CN_CANCEL, Op::ButtonSetString, text as isize, 0);
        self.on(CN_LIST, Op::ListBeginUpdate, 0, 0);
        self.on(CN_LIST, Op::ListClear, 1, 0);
        // GetPlayerSlot(i) of 0..7 is never NULL
        for i in 0..8 {
            let handle = self.op(Op::GameRust, game, 0, 0);
            if game_call(handle, GC::SlotRawOption, i, 0, 0) == 3 {
                let searching = (i != 0) as isize;
                let name = game_call(handle, GC::SlotGetName, i, 0, 0);
                if self.op(Op::ConnectInsert, self.ctl(CN_LIST), name, i | searching << 8) != 0 {
                    all = false;
                }
            }
        }
        self.on(CN_LIST, Op::ListEndUpdate, 0, 0);
        all
    }

    /// EELobbyConnectDialog::End: the dialog closed as launched or cancelled.
    fn connect_end(&self, ok: bool) {
        let root = self.me(Op::RootWindow, 0, 0);
        if root != 0 {
            self.ended.set(true);
            self.op(Op::EndDialog, root, if ok { DIALOG_OK } else { DIALOG_CANCEL }, 0);
        }
    }

    /// EELobbyConnectDialog::SetConnected: the slot's line marked connected or failed; the launch goes ahead once
    /// every listed player is connected.
    fn connect_set_connected(&self, slot: u8, connected: bool) {
        if !self.running.get() {
            return;
        }
        let mut all = true;
        // the original's SmartPtr<ListItem>
        let mut changed = 0;
        let mut i = 0;
        while i < self.on(CN_LIST, Op::ListNumItems, 0, 0) as i32 {
            let item = self.on(CN_LIST, Op::ListGetItem, i as isize, 0);
            if self.op(Op::ConnectItemSlot, item, 0, 0) as u8 == slot {
                self.op(Op::ConnectItemSetImage, item, (!connected) as isize, 0);
                if changed != item {
                    if changed != 0 {
                        self.op(Op::Release, changed, 0, 0);
                    }
                    changed = item;
                    if item != 0 {
                        self.op(Op::AddRef, item, 0, 0);
                    }
                }
            }
            if self.op(Op::ConnectItemNotReady, item, 0, 0) != 0 {
                all = false;
            }
            i += 1;
        }
        if changed != 0 {
            self.on(CN_LIST, Op::ListRefresh, changed, 0);
        }
        if all {
            self.connect_end(true);
        }
        if changed != 0 {
            self.op(Op::Release, changed, 0, 0);
        }
    }

    /// An op on the dialog itself.
    fn me(&self, op: Op, b: isize, c: isize) -> isize {
        self.op(op, self.dialog as isize, b, c)
    }

    fn int(&self, i: usize, op: Op) -> i32 {
        self.on(i, op, 0, 0) as i32
    }

    /// `StatusDialog::SetText`: title, message and Cancel/OK button; the dialog sized to the message (within 50 ms
    /// of its start tick it never shrinks).
    fn status_set_text(&self, title: isize, status: isize, cancel: bool) {
        use EeWonLobbyDlgString as S;
        let dragging = self.me(Op::IsDragging, 0, 0);
        let initial_width = self.me(Op::Width, 0, 0) as i32;
        let initial_height = self.me(Op::Height, 0, 0) as i32;
        let initial_status_width = self.int(ST_STATUS, Op::Width);
        let initial_status_height = self.int(ST_STATUS, Op::Height);
        let initial_body_width = self.int(ST_BODY, Op::Width);
        let initial_body_height = self.int(ST_BODY, Op::Height);
        let initial_button_y = self.int(ST_CANCEL, Op::Top);
        self.on(ST_TITLE, Op::LabelSetText, title, 0);
        self.on(ST_TITLE, Op::SetDesiredWidth, 0, 0);
        self.on(ST_CANCEL, Op::ButtonSetString, if cancel { S::Cancel } else { S::Ok } as isize, 0);
        self.on(ST_CANCEL, Op::SetDesiredSize, 0, 0);
        self.on(ST_CANCEL, Op::SetSizeAtLeast, 100, 0);
        self.on(ST_STATUS, Op::SetVertPad, 0, 0);
        self.on(ST_STATUS, Op::LabelSetText, 0, 0);
        self.on(ST_STATUS, Op::SetSize, 0, 0);
        self.me(Op::SetSize, 0, 0);
        let least = self
            .int(ST_TITLE, Op::Width)
            .wrapping_add(self.int(ST_CLOSE, Op::Width))
            .wrapping_add(self.int(ST_BACK, Op::FrameRight))
            .wrapping_add(self.int(ST_BACK, Op::FrameLeft))
            .wrapping_add(5);
        self.me(Op::SetSizeAtLeast, least as isize, 0);
        self.on(ST_BODY, Op::SetSize, 0, 0);
        self.on(ST_BODY, Op::SetDesiredSize, 0, 0);
        self.me(Op::SetDesiredSize, 20, 20);
        let old_width = self.me(Op::Width, 0, 0) as i32;
        let old_height = self.me(Op::Height, 0, 0) as i32;
        let old_status_height = self.int(ST_STATUS, Op::Height);
        let root_width = self.op(Op::RootWidth, 0, 0, 0) as i32;
        let root_height = self.op(Op::RootHeight, 0, 0, 0) as i32;
        let text_width = self.on(ST_STATUS, Op::FontStringWidth, status, 0) as i32;
        let m_width = self.on(ST_STATUS, Op::FontCharWidth, b'M' as isize, 0) as i32;
        let body_width = dialogs::status_body_width(text_width, m_width, root_width);
        let mut width_change = dialogs::growth(body_width, self.int(ST_STATUS, Op::Width));
        let h = self.int(ST_STATUS, Op::Height);
        self.on(ST_STATUS, Op::SetSize, body_width as isize, h as isize);
        self.on(ST_STATUS, Op::LabelSetText, status, 0);
        let label_height = self.int(ST_STATUS, Op::Height);
        let line_height = self.int(ST_STATUS, Op::FontHeight);
        if let Some(pad) = dialogs::status_pad(label_height, line_height) {
            self.on(ST_STATUS, Op::SetVertPad, pad as isize, pad as isize);
            self.on(ST_STATUS, Op::SetDesiredSize, 0, 0);
        }
        let mut height_change = dialogs::growth(self.int(ST_STATUS, Op::Height), old_status_height);
        let new_width = old_width.wrapping_add(width_change);
        let new_height = height_change.wrapping_add(old_height);
        if let Some(extra) = dialogs::status_extra_width(new_width, new_height, root_height, width_change, old_width) {
            width_change = width_change.wrapping_add(extra);
            let h = self.int(ST_STATUS, Op::Height);
            self.on(ST_STATUS, Op::SetSize, body_width.wrapping_add(extra) as isize, h as isize);
            height_change = self.int(ST_STATUS, Op::Height).wrapping_sub(old_status_height);
        }
        self.me(
            Op::SetSize,
            width_change.wrapping_add(old_width) as isize,
            height_change.wrapping_add(old_height) as isize,
        );
        let now = self.op(Op::TickCount, 0, 0, 0) as u32;
        if dialogs::status_young(now, self.start_tick.get()) {
            self.on(ST_STATUS, Op::SetSizeAtLeast, initial_status_width as isize, initial_status_height as isize);
            self.on(ST_BODY, Op::SetSizeAtLeast, initial_body_width as isize, initial_body_height as isize);
            self.me(Op::SetSizeAtLeast, initial_width as isize, initial_height as isize);
            if initial_button_y > self.int(ST_CANCEL, Op::Top) {
                let left = self.int(ST_CANCEL, Op::Left);
                self.on(ST_CANCEL, Op::SetPos, left as isize, initial_button_y as isize);
            }
        }
        self.me(Op::Invalidate, 0, 0);
        self.me(Op::SetDragging, dragging, 0);
    }

    /// `OkCancelDialog::SetText`: title, message and the two buttons' texts; the dialog sized to the message (up to
    /// 250 wide, 400 for long ones).
    pub(crate) fn ok_cancel_set_text(&self, title: isize, body: isize, ok: isize, cancel: isize) {
        self.on(OC_TITLE, Op::LabelSetText, title, 0);
        self.on(OC_TITLE, Op::SetDesiredWidth, 0, 0);
        self.on(OC_OK, Op::ButtonSetText, ok, 0);
        self.on(OC_OK, Op::SetDesiredSize, 0, 0);
        self.on(OC_OK, Op::SetSizeAtLeast, 100, 0);
        self.on(OC_CANCEL, Op::ButtonSetText, cancel, 0);
        self.on(OC_CANCEL, Op::SetDesiredSize, 0, 0);
        self.on(OC_CANCEL, Op::SetSizeAtLeast, 100, 0);
        self.on(OC_BODY, Op::SetVertPad, 0, 0);
        self.on(OC_BODY, Op::LabelSetText, 0, 0);
        self.on(OC_BODY, Op::SetSize, 0, 0);
        self.me(Op::SetSize, 0, 0);
        let least = self
            .int(OC_TITLE, Op::Width)
            .wrapping_add(self.int(OC_CLOSE, Op::Width))
            .wrapping_add(self.int(OC_BACK, Op::FrameLeft))
            .wrapping_add(self.int(OC_BACK, Op::FrameRight))
            .wrapping_add(5);
        self.me(Op::SetSizeAtLeast, least as isize, 0);
        self.on(OC_COMPONENT, Op::SetSize, 0, 0);
        self.on(OC_COMPONENT, Op::SetDesiredSize, 0, 0);
        self.me(Op::SetDesiredSize, 20, 20);
        let old_height = self.me(Op::Height, 0, 0) as i32;
        let old_width = self.me(Op::Width, 0, 0) as i32;
        let old_body_height = self.int(OC_BODY, Op::Height);
        let text_width = self.on(OC_BODY, Op::FontStringWidthRange, body, 0) as i32;
        let body_width = ok_cancel_body_width(text_width);
        let mut width_change = dialogs::growth(body_width, self.int(OC_BODY, Op::Width));
        let h = self.int(OC_BODY, Op::Height);
        self.on(OC_BODY, Op::SetSize, body_width as isize, h as isize);
        self.on(OC_BODY, Op::LabelSetText, body, 0);
        let label_height = self.int(OC_BODY, Op::Height);
        let lines = label_height / self.int(OC_BODY, Op::FontHeight);
        if lines < 5 {
            // the original read the font's height a second time here
            let pad = (5 - lines).wrapping_mul(self.int(OC_BODY, Op::FontHeight)) / 2;
            self.on(OC_BODY, Op::SetVertPad, pad as isize, pad as isize);
            self.on(OC_BODY, Op::SetDesiredSize, 0, 0);
        }
        let mut height_change = dialogs::growth(self.int(OC_BODY, Op::Height), old_body_height);
        // the original read the root's width and did not use it
        self.op(Op::RootWidth, 0, 0, 0);
        let root_height = self.op(Op::RootHeight, 0, 0, 0) as i32;
        let new_width = old_width.wrapping_add(width_change);
        let new_height = old_height.wrapping_add(height_change);
        if let Some(extra) = dialogs::status_extra_width(new_width, new_height, root_height, width_change, old_width) {
            width_change = width_change.wrapping_add(extra);
            let h = self.int(OC_BODY, Op::Height);
            self.on(OC_BODY, Op::SetSize, body_width.wrapping_add(extra) as isize, h as isize);
            height_change = self.int(OC_BODY, Op::Height).wrapping_sub(old_body_height);
        }
        self.me(
            Op::SetSize,
            old_width.wrapping_add(width_change) as isize,
            old_height.wrapping_add(height_change) as isize,
        );
    }
}

impl EeWonLobbyDlg {
    fn release_all(&self) {
        for i in (0..slots(self.kind).len()).rev() {
            let c = self.controls[i].replace(0);
            if c != 0 {
                self.op(Op::Release, c, 0, 0);
            }
        }
    }
}

/// `OkCancelDialog::SetText`: the message's width: its text's width up to 250, 250 up to 800, else 400.
pub(crate) fn ok_cancel_body_width(text_width: i32) -> i32 {
    if text_width < 250 {
        text_width
    } else if text_width < 800 {
        250
    } else {
        400
    }
}

#[path = "lobbydlg_tests.rs"]
mod tests;
