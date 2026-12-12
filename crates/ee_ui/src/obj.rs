//! Operations shared by the form and manager hosts.
//!
//! Integer inputs use `a` through `d`. Points, rectangles and colors use a four-float buffer `f`.
//! Rectangles have the original GE member order (bottom, left, right, top).

use core::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

use crate::rect::{UiPoint, UiRect};

/// A `Send + Sync` cell backed by a `Mutex`, drop-in replacement for `Cell`/`RefCell` inside
/// shared `Arc`-referenced UI objects.
pub(crate) struct SyncCell<T>(Mutex<T>);

#[allow(dead_code)]
impl<T> SyncCell<T> {
    pub(crate) const fn new(v: T) -> Self {
        Self(Mutex::new(v))
    }

    pub(crate) fn get(&self) -> T
    where
        T: Copy,
    {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set(&self, v: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }

    pub(crate) fn replace(&self, v: T) -> T {
        core::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), v)
    }

    pub(crate) fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn get_mut(&mut self) -> &mut T {
        self.0.get_mut().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn take(&self) -> T
    where
        T: Default,
    {
        core::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn as_ptr(&self) -> *const T {
        &*self.0.lock().unwrap_or_else(|e| e.into_inner()) as *const T
    }
}

/// The calls out of a whole object (numbered in ranges per class; the numbers appear in the goldens).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiOp {
    // ---- Help polling.
    /// `new TMPoll(a, 0, false)` -> the poll.
    PollCreate = 130,
    /// `delete` poll `a`.
    PollDelete = 131,
    /// *Pure*: poll `a`'s `GetIsRunning()`.
    PollRunning = 132,
    /// Poll `a`'s `Poll()` -> its result (nonzero: the time ran out).
    PollPoll = 133,
    /// Poll `a`'s `Start()`.
    PollStart = 134,
    /// Poll `a`'s `Stop()`.
    PollStop = 135,

    // ---- UIForm (R6 ui round 16): its controls, groups, backgrounds, hot keys, events and the manager by address
    /// *Pure*: the manager's `GetNumberOfSurfaces()`.
    FormSurfaces = 218,
    /// Event `a`'s `ProcessEvent(this, NULL)` -> its result.
    FormEventProcess = 275,
    /// The manager's `ProcessAllEventsForForm(this)`.
    FormManagerProcessEvents = 277,
    /// `TMGetTime()`.
    FormNow = 303,

    // ---- UIManager (R6 ui round 17, managerobj.rs); on the manager's C++ object
    /// *Pure*: form `a`'s `GetRectangle()` -> `f`.
    MgrFormRect = 400,
    /// *Pure*: form `a`'s `GetFormID()`.
    MgrFormId = 401,
    /// *Pure*: `gISKeyboard->GetShouldUpdate()`.
    MgrKeyboardShouldUpdate = 406,
    /// *Pure*: `gISMouse->GetShouldUpdate()`.
    MgrMouseShouldUpdate = 407,
    /// Form `a`'s call `b`: 0 `Open`, 1 `Close`, 2 `Activate`, 3 `Deactivate`, 4 `ClearAllClipRectangles`,
    /// 5 `SetAllControlsDirty`, 6 `CopyData`, 7 `DrawPolygons`, 8 `DrawTextA`, 9 `UpdateKeyboard`, 10 `UpdateMouse`,
    /// 11 `delete` -> its result.
    MgrFormCall = 427,
    /// Form `a`'s call `b` with `f`: 0 `AddDirtyRectangle`, 1 `RedrawIntersectControls`, 2 `AddClipRectangle`,
    /// 3 `RelayoutForm`, 4 `UpdateMouseLocation(f[0], f[1])`.
    MgrFormRectCall = 428,
    /// Event `a`'s `ProcessEvent(form b, entity c)`.
    MgrEventProcess = 431,
    /// `UIHotKey::UpdatePressedPollAmount()`.
    MgrHotKeyPoll = 438,
    /// `UIHotKey::DeleteHotKeys()`.
    MgrHotKeysDelete = 439,
}

impl EeUiOp {}

/// A whole object's host: `(the C++ object, op, a, b, c, d, f)` -> the op's result.
pub type EeUiHostFn =
    Option<unsafe fn(obj: *mut c_void, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: *mut f32) -> isize>;

/// A Rust object's way back into its C++ object.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub obj: usize,
    pub f: EeUiHostFn,
}

impl Host {
    /// Constructs a host for a raw object pointer and callback.
    pub fn new(obj: *mut c_void, f: EeUiHostFn) -> Self {
        Self { obj: obj as usize, f }
    }

    /// Returns the raw object pointer.
    pub fn obj_ptr(&self) -> *mut c_void {
        self.obj as *mut c_void
    }

    /// An op with integers only.
    pub fn op(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize) -> isize {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, b, c, d, &mut f)
    }

    /// An op with the float buffer.
    pub fn op_f(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: &mut [f32; 4]) -> isize {
        match self.f {
            // SAFETY: the host was given with its object; the buffer is four live floats; no borrow of a Rust
            // object's state is live across the call (callers copy their state out first)
            Some(h) => unsafe { h(self.obj as *mut c_void, op, a, b, c, d, f.as_mut_ptr()) },
            None => 0,
        }
    }

    /// A wide op (`EeUiOp::is_wide`): twelve floats.
    pub fn op_wide(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: &mut [f32; 12]) -> isize {
        match self.f {
            // SAFETY: as op_f, with twelve live floats
            Some(h) => unsafe { h(self.obj as *mut c_void, op, a, b, c, d, f.as_mut_ptr()) },
            None => 0,
        }
    }

    /// An op taking a point.
    pub fn op_point(&self, op: EeUiOp, a: isize, p: UiPoint) -> isize {
        let mut f = [p.x, p.y, 0.0, 0.0];
        self.op_f(op, a, 0, 0, 0, &mut f)
    }

    /// An op answering a rectangle.
    pub fn get_rect(&self, op: EeUiOp, a: isize) -> UiRect {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, 0, 0, 0, &mut f);
        buf_rect(&f)
    }

    /// An op answering a point.
    pub fn get_point(&self, op: EeUiOp, a: isize) -> UiPoint {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, 0, 0, 0, &mut f);
        UiPoint { x: f[0], y: f[1] }
    }
}

/// A rectangle in the float buffer.
pub(crate) fn rect_buf(r: UiRect) -> [f32; 4] {
    [r.bottom, r.left, r.right, r.top]
}

/// The float buffer as a rectangle.
pub(crate) fn buf_rect(f: &[f32; 4]) -> UiRect {
    UiRect { bottom: f[0], left: f[1], right: f[2], top: f[3] }
}

/// Reads the four floats a call's `f` points at (zeros for NULL).
///
/// # Safety
/// `f` is NULL or points at four live floats.
pub(crate) unsafe fn read_buf(f: *const f32) -> [f32; 4] {
    if f.is_null() {
        return [0.0; 4];
    }
    // SAFETY: the contract
    unsafe { [*f, *f.add(1), *f.add(2), *f.add(3)] }
}

/// Writes the four floats back to a call's `f` (nothing for NULL).
///
/// # Safety
/// `f` is NULL or points at four live floats.
pub(crate) unsafe fn write_buf(f: *mut f32, v: [f32; 4]) {
    if f.is_null() {
        return;
    }
    for (i, x) in v.iter().enumerate() {
        // SAFETY: the contract
        unsafe { *f.add(i) = *x };
    }
}
