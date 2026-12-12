//! Historical database and event initializer replay.
use crate::event::{self, DbEvent, EventCountHost, EventsHost};
use crate::obj::{EeUiHostFn, EeUiOp as Op, Host};
use core::ffi::{c_int, c_void};

struct EeUiEventFields {
    count: u32,
}
/// UIEvent's inward calls on an event.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiEventCall {
    /// `Initialize()`: one more user, `InitializeEvent` on the first -> its result.
    Initialize = 1,
    /// `Uninitialize()`: one user less, `UninitializeEvent` when the last leaves -> its result.
    Uninitialize = 2,
}

struct Count {
    rec: *mut EeUiEventFields,
    host: Host,
}

impl EventCountHost for Count {
    fn count(&self) -> u32 {
        // SAFETY: a live record (ee_ui_event_call's contract), read afresh
        unsafe { (*self.rec).count }
    }
    fn set_count(&mut self, count: u32) {
        // SAFETY: as count
        unsafe { (*self.rec).count = count }
    }
    fn initialize_event(&mut self) -> i32 {
        self.host.op(Op::EvInitialize, 0, 0, 0, 0) as i32
    }
    fn uninitialize_event(&mut self) -> i32 {
        self.host.op(Op::EvUninitialize, 0, 0, 0, 0) as i32
    }
}

/// An events file and its owners: `kind` 0 the control tables (`CreateControlEvents`), 1 the manager's forms
/// (`CreateFormEvents`).
struct Events {
    host: Host,
    kind: c_int,
    manager: *mut c_void,
}

impl EventsHost for Events {
    fn open(&mut self) {
        self.host.op(Op::BgtFileOpen, 0, 0, 0, 0);
    }
    fn read_count(&mut self, count: &mut u32) -> i32 {
        let mut f = [0.0f32; 4];
        let r = self.host.op_f(Op::BgtFileCount, 0, 0, 0, 0, &mut f);
        *count = f[0].to_bits();
        r as i32
    }
    fn read_record(&mut self, record: &mut DbEvent) -> i32 {
        let p = (record as *mut DbEvent) as isize;
        self.host.op(Op::BgtFileRead, 0, p, core::mem::size_of::<DbEvent>() as isize, 0) as i32
    }
    fn owner(&mut self, owner: u32) -> *mut c_void {
        self.host.op(Op::EvOwner, self.kind as isize, owner as isize, self.manager as isize, 0) as *mut c_void
    }
    fn add(&mut self, owner: *mut c_void, event_id: u32, event_type: u32) {
        self.host.op(Op::EvAdd, self.kind as isize, owner as isize, event_id as isize, event_type as isize);
    }
    fn close(&mut self) {
        self.host.op(Op::BgtFileClose, 0, 0, 0, 0);
    }
}

/// One of UIEvent's methods on an event's record ([`EeUiEventCall`]); the host's object is the record.
///
/// # Safety
/// `rec` is a live record (a C++ event's base) for the call; the host's object is live.
unsafe fn ee_ui_event_call(rec: *mut EeUiEventFields, host: EeUiHostFn, call: EeUiEventCall) -> i32 {
    let mut c = Count { rec, host: Host::new(rec.cast(), host) };
    match call {
        EeUiEventCall::Initialize => event::initialize(&mut c),
        EeUiEventCall::Uninitialize => event::uninitialize(&mut c),
    }
}

/// `UIEvent::CreateControlEvents` (`kind` 0, no manager) and `CreateFormEvents` (`kind` 1): the host's object is the
/// file.
///
/// # Safety
/// `file` is the C++ caller's live file; the host answers the file's and owners' ops.
pub(crate) unsafe fn ee_ui_event_create(file: *mut c_void, host: EeUiHostFn, kind: c_int, manager: *mut c_void) -> i32 {
    event::create_events(&mut Events { host: Host::new(file, host), kind, manager })
}

#[path = "eventobj_tests.rs"]
mod tests;
