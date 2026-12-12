//! Explicitly registered events, shared by hotkeys and controls. Only the historical replay
//! loads control and form events from database records.

use core::any::Any;
#[cfg(test)]
use core::ffi::c_int;
use core::ffi::c_void;
use std::sync::Arc;

use crate::event::{self, EventCountHost};
#[cfg(test)]
use crate::event::{DbEvent, EventsHost};
use crate::obj::{EeUiHostFn, EeUiOp as Op, Host};

/// A control, hotkey or queued action owns one handler. The two diagnostic words
/// remain at offsets 0x14 and 0x18 in the allocation for presentation_bridge.c.
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Debug)]
pub struct EeUiEventFields {
    pub mInitializeCount: u32,
    kind: u32,
    code: u32,
    handler: Arc<dyn Event>,
}

pub trait Event: Any + Send + Sync + core::fmt::Debug {
    /// # Safety
    /// The caller supplies live form and entity pointers, or null where allowed.
    unsafe fn process(&self, form: *mut c_void, entity: *mut c_void) -> i32;
}

impl EeUiEventFields {
    pub fn handler<T: Event>(&self) -> Option<&T> {
        (self.handler.as_ref() as &dyn Any).downcast_ref()
    }
}

#[cfg(not(test))]
#[derive(Debug)]
pub(crate) struct WheelScroll;

#[cfg(not(test))]
impl Event for WheelScroll {
    unsafe fn process(&self, form: *mut c_void, _: *mut c_void) -> i32 {
        crate::direct::form_call(form.cast(), crate::formobj::EeUiFormCall::WheelScroll, 0, 0) as i32
    }
}

/// The record of the C++ event `event` (a `UIEvent*`): its base after `UReferenceCounter`'s vtable and count
/// (lle/UIEvent.h's static_assert).
pub fn fields_of(event: *mut c_void) -> *mut EeUiEventFields {
    (event as *mut u8).wrapping_add(16).cast()
}

/// A Rust-allocated `UIEvent`: `UReferenceCounter` head (16 bytes: kind word + refcount + padding), then
/// `EeUiEventFields` at offset 16 (matching `class UIEvent : public UReferenceCounter, public EeUiEventFields`).
#[repr(C)]
struct RustEvent {
    kind: usize,
    count: u32,
    fields: EeUiEventFields,
}

unsafe extern "C" fn drop_rust_event(object: *mut c_void) {
    // SAFETY: the reference counter releases this allocation exactly once.
    unsafe { drop(Box::from_raw(object.cast::<RustEvent>())) };
}

/// Allocate a reference-counted event. The kind and code are exposed to the
/// presentation harness. Dispatch uses the handler itself.
pub fn event_new(kind: u32, code: u32, handler: impl Event) -> *mut c_void {
    const _: () = assert!(core::mem::offset_of!(RustEvent, fields) == 16);
    const _: () = assert!(core::mem::offset_of!(RustEvent, fields.kind) == 0x14);
    const _: () = assert!(core::mem::offset_of!(RustEvent, fields.code) == 0x18);
    // SAFETY: `drop_rust_event` deletes a `RustEvent`
    let ref_kind = unsafe {
        ee_base::util::refcount::ee_ref_kind(ee_base::util::refcount::EeRefKind::UiEventRust, drop_rust_event)
    };
    Box::into_raw(Box::new(RustEvent {
        kind: ref_kind,
        count: 1,
        fields: EeUiEventFields { mInitializeCount: 0, kind, code, handler: Arc::new(handler) },
    })) as *mut c_void
}

/// Process an event on a form, with its originating entity when available.
///
/// # Safety
/// `rec` a live event's record; `form` and `entity` the event's form and control (or NULL).
pub unsafe fn ee_ui_event_process(rec: *mut EeUiEventFields, form: *mut c_void, entity: *mut c_void) -> i32 {
    // The callback may release the final control reference or replace the event.
    // SAFETY: rec is live on entry. No access to rec occurs after cloning.
    let handler = unsafe { Arc::clone(&(*rec).handler) };
    // SAFETY: the caller supplies the event's form and entity.
    unsafe { handler.process(form, entity) }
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
        unsafe { (*self.rec).mInitializeCount }
    }
    fn set_count(&mut self, count: u32) {
        // SAFETY: as count
        unsafe { (*self.rec).mInitializeCount = count }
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
#[cfg(test)]
struct Events {
    host: Host,
    kind: c_int,
    manager: *mut c_void,
}

#[cfg(test)]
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
pub(crate) unsafe fn ee_ui_event_call(rec: *mut EeUiEventFields, host: EeUiHostFn, call: EeUiEventCall) -> i32 {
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
#[cfg(test)]
pub(crate) unsafe fn ee_ui_event_create(file: *mut c_void, host: EeUiHostFn, kind: c_int, manager: *mut c_void) -> i32 {
    event::create_events(&mut Events { host: Host::new(file, host), kind, manager })
}

#[cfg(test)]
#[path = "eventobj_tests.rs"]
mod tests;
