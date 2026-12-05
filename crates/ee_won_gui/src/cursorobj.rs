//! WONGUI's cursors as one Rust object (R6 WON GUI round 35).
//!
//! The original had `Cursor` (no native cursor, no component) and three subclasses: the platform's (MSCursor; the
//! port's PlatCursor over [`crate::platcursor`]), `CursorRef` (holds another cursor and answers with it: what the
//! standard cursors' table holds, so setting a standard cursor changes it for everyone who took the table's) and
//! `ComponentCursor` (a component drawn at the mouse, with its hot spot). Here a cursor is its kind; the C++ class is
//! one handle (the reference count, this object). The table of standard cursors is here too.
//!
//! The cursors and components a cursor holds are C++ reference-counted objects: the host adds and drops the
//! references, makes the handle of a new `CursorRef` and asks another cursor's handle (`GetNative`,
//! `GetComponent`). No reference to a cursor lives across a call out.
use crate::handles::{self, HandleTable, Handled};
use crate::platcursor::{new_pixels, new_system, EeWonPlatCursor, EeWonPlatCursorFns};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

/// What a cursor asks of the C++ (`a` a `Cursor*` unless said).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonCursorOp {
    /// `((Cursor*)a)->AddRef()`.
    Hold = 1,
    /// `((Cursor*)a)->Release()`.
    Release,
    /// `((Component*)a)->AddRef()`.
    CompHold,
    /// `((Component*)a)->Release()`.
    CompRelease,
    /// `((Cursor*)a)->GetNative()`.
    Native,
    /// `((Cursor*)a)->GetComponent(*(int*)b, *(int*)c)`.
    Component,
    /// `new Cursor((EeWonCursor*)a)`: the handle of a new cursor (no reference yet).
    Wrap,
    /// `((Cursor*)a)->mRust`.
    RustOf,
}

/// The host of [`EeWonCursorOp`].
pub type EeWonCursorHost = Option<unsafe extern "C" fn(op: EeWonCursorOp, a: isize, b: isize, c: isize) -> isize>;

enum Kind {
    /// `Cursor` itself.
    Plain,
    /// The platform's cursor (owned; its address is the platform module's "applied" mark).
    Plat(Mutex<Box<EeWonPlatCursor>>),
    /// `CursorRef`: `mCursor`, held (0: none).
    Ref(AtomicIsize),
    /// `ComponentCursor`: `mComponent` (held; 0: none), `mMouseX`, `mMouseY`.
    Component(isize, i32, i32),
}

/// One cursor.
pub struct EeWonCursor {
    host: EeWonCursorHost,
    kind: Kind,
}

static CURSORS: HandleTable<EeWonCursor> = HandleTable::new(25);
impl Handled for EeWonCursor {
    fn handle_table() -> &'static HandleTable<Self> {
        &CURSORS
    }
}

impl EeWonCursor {
    fn host(&self, op: EeWonCursorOp, a: isize, b: isize, c: isize) -> isize {
        use EeWonCursorOp as O;
        if let O::Hold | O::Release | O::CompHold | O::CompRelease = op {
            if let Some(r) = crate::gamewin::rf(a, matches!(op, O::Hold | O::CompHold)) {
                return r;
            }
        }
        match self.host {
            // SAFETY: the host's contract (the constructors')
            Some(h) => unsafe { h(op, a, b, c) },
            None => 0,
        }
    }

    /// `GetNative()`: the platform cursor is itself (`me`, its handle); a reference answers with its cursor's;
    /// the others have none.
    pub fn native(&self, me: isize) -> isize {
        match &self.kind {
            Kind::Plat(_) => me,
            Kind::Ref(c) => {
                let inner = c.load(Ordering::Relaxed);
                if inner != 0 {
                    self.host(EeWonCursorOp::Native, inner, 0, 0)
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    /// `GetComponent(x, y)`: a component cursor's component and hot spot; a reference answers with its cursor's;
    /// the others have none (the outs untouched).
    ///
    /// # Safety
    /// `x` and `y` are writable.
    pub unsafe fn component(&self, x: *mut i32, y: *mut i32) -> isize {
        match &self.kind {
            Kind::Component(comp, mx, my) => {
                // SAFETY: the contract
                unsafe {
                    *x = *mx;
                    *y = *my;
                }
                *comp
            }
            Kind::Ref(c) => {
                let inner = c.load(Ordering::Relaxed);
                if inner != 0 {
                    self.host(EeWonCursorOp::Component, inner, x as isize, y as isize)
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    /// `CursorRef::SetCursor(cursor)`: the SmartPtr's assignment (nothing for the same cursor; the old one
    /// released, then the new one held).
    pub fn set_inner(&self, cursor: isize) {
        let Kind::Ref(c) = &self.kind else { return };
        let old = c.load(Ordering::Relaxed);
        if old == cursor {
            return;
        }
        if old != 0 {
            self.host(EeWonCursorOp::Release, old, 0, 0);
        }
        if cursor != 0 {
            self.host(EeWonCursorOp::Hold, cursor, 0, 0);
        }
        c.store(cursor, Ordering::Relaxed);
    }
}

fn boxed(host: EeWonCursorHost, kind: Kind) -> *mut EeWonCursor {
    handles::insert(EeWonCursor { host, kind })
}

/// `Cursor()`: no native cursor, no component.
#[no_mangle]
pub extern "C" fn ee_won_cursor_new() -> *mut EeWonCursor {
    boxed(None, Kind::Plain)
}

/// `PlatCursor(inSystem)`: a system cursor (`PlatSystemCursor`).
#[no_mangle]
pub extern "C" fn ee_won_cursor_new_system(fns: &EeWonPlatCursorFns, cursor: u32) -> *mut EeWonCursor {
    boxed(None, Kind::Plat(Mutex::new(new_system(fns, cursor))))
}

/// `PlatCursor(inPixels, inWidth, inHeight, inHotX, inHotY)` from a slice.
pub(crate) fn new_pixels_cursor(
    fns: &EeWonPlatCursorFns,
    px: &[u32],
    width: i32,
    height: i32,
    hot_x: i32,
    hot_y: i32,
) -> *mut EeWonCursor {
    boxed(None, Kind::Plat(Mutex::new(new_pixels(fns, px, width, height, hot_x, hot_y))))
}

/// `PlatCursor(inPixels, inWidth, inHeight, inHotX, inHotY)`.
///
/// # Safety
/// `pixels` holds `width * height` values (or is NULL with a size of 0).
#[no_mangle]
pub unsafe extern "C" fn ee_won_cursor_new_pixels(
    fns: &EeWonPlatCursorFns,
    pixels: *const u32,
    width: i32,
    height: i32,
    hot_x: i32,
    hot_y: i32,
) -> *mut EeWonCursor {
    let n = (width.max(0) as usize) * (height.max(0) as usize);
    // SAFETY: the contract
    let px = if n == 0 || pixels.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(pixels, n) } };
    new_pixels_cursor(fns, px, width, height, hot_x, hot_y)
}

/// `CursorRef(cursor)`: holds the cursor (NULL: none).
#[no_mangle]
pub extern "C" fn ee_won_cursor_new_ref(host: EeWonCursorHost, cursor: isize) -> *mut EeWonCursor {
    let c = EeWonCursor { host, kind: Kind::Ref(AtomicIsize::new(cursor)) };
    if cursor != 0 {
        c.host(EeWonCursorOp::Hold, cursor, 0, 0);
    }
    handles::insert(c)
}

/// `ComponentCursor(component, mouseX, mouseY)`: holds the component (NULL: none).
#[no_mangle]
pub extern "C" fn ee_won_cursor_new_component(
    host: EeWonCursorHost,
    component: isize,
    x: i32,
    y: i32,
) -> *mut EeWonCursor {
    let c = EeWonCursor { host, kind: Kind::Component(component, x, y) };
    if component != 0 {
        c.host(EeWonCursorOp::CompHold, component, 0, 0);
    }
    handles::insert(c)
}

/// The cursor's destruction: what it holds given back (a reference's cursor, a component cursor's component, the
/// platform cursor).
#[no_mangle]
pub extern "C" fn ee_won_cursor_free(c: *mut EeWonCursor) {
    let Some(me) = handles::remove::<EeWonCursor>(c as usize) else { return };
    match &me.kind {
        Kind::Plain | Kind::Plat(_) => {}
        Kind::Ref(inner) => {
            let v = inner.swap(0, Ordering::Relaxed);
            if v != 0 {
                me.host(EeWonCursorOp::Release, v, 0, 0);
            }
        }
        Kind::Component(comp, _, _) => {
            if *comp != 0 {
                me.host(EeWonCursorOp::CompRelease, *comp, 0, 0);
            }
        }
    }
}

/// `GetNative()` of the cursor whose handle is `me`.
#[no_mangle]
pub extern "C" fn ee_won_cursor_native(c: *const EeWonCursor, me: isize) -> isize {
    handles::lookup::<EeWonCursor>(c as usize).map_or(0, |cur| cur.native(me))
}

/// The offset of `mRust` (the `EeWonCursor*`) in the game's `Cursor` handle, after RefCount's head (checked in
/// Container.cpp).
pub const EE_WON_CURSOR_RUST_AT: usize = 16;

/// `GetComponent(x, y)`.
///
/// # Safety
/// `x` and `y` are writable.
#[no_mangle]
pub unsafe extern "C" fn ee_won_cursor_component(c: *const EeWonCursor, x: *mut i32, y: *mut i32) -> isize {
    // SAFETY: the contract
    handles::lookup::<EeWonCursor>(c as usize).map_or(0, |cur| unsafe { cur.component(x, y) })
}

/// The platform window's cursor change (PlatGUIWindow's `dynamic_cast<PlatCursor*>`): a platform cursor is shown
/// (`show(1)`: PlatCursorShow) and made the pointer's shape; any other cursor, or none, changes nothing.
#[no_mangle]
pub extern "C" fn ee_won_cursor_apply(c: *const EeWonCursor, show: unsafe extern "C" fn(show: i32)) {
    let Some(cur) = handles::lookup::<EeWonCursor>(c as usize) else { return };
    if let Kind::Plat(p) = &cur.kind {
        // SAFETY: the platform's call
        unsafe { show(1) };
        p.lock().unwrap_or_else(|e| e.into_inner()).apply();
    }
}

/// `gStandardCursors`: one `CursorRef` handle per `StandardCursor` value (0: not set yet), each held once.
static STANDARD: Mutex<[isize; 7]> = Mutex::new([0; 7]);

fn slot(kind: i32) -> Option<usize> {
    usize::try_from(kind).ok().filter(|&i| i < 7)
}

/// `Cursor::GetStandardCursor(type)`: the table's cursor (a reference to the one last set), NULL when none was set.
#[no_mangle]
pub extern "C" fn ee_won_cursor_standard(kind: i32) -> isize {
    slot(kind).map_or(0, |i| STANDARD.lock().unwrap_or_else(|e| e.into_inner())[i])
}

/// `Cursor::SetStandardCursor(type, cursor)`: the first time the table gets a new reference to the cursor (held);
/// afterwards that reference is pointed at the new cursor, so everyone who took the table's cursor follows.
#[no_mangle]
pub extern "C" fn ee_won_cursor_set_standard(host: EeWonCursorHost, kind: i32, cursor: isize) {
    let (Some(i), Some(h)) = (slot(kind), host) else { return };
    let have = STANDARD.lock().unwrap_or_else(|e| e.into_inner())[i];
    if have == 0 {
        let r = ee_won_cursor_new_ref(host, cursor) as isize;
        // SAFETY: the host's Wrap and Hold contract
        let made = unsafe {
            let made = h(EeWonCursorOp::Wrap, r, 0, 0);
            h(EeWonCursorOp::Hold, made, 0, 0);
            made
        };
        STANDARD.lock().unwrap_or_else(|e| e.into_inner())[i] = made;
    } else {
        // SAFETY: the table's handle is live (held); its Rust cursor
        let r = unsafe { h(EeWonCursorOp::RustOf, have, 0, 0) } as usize;
        if let Some(cur) = handles::lookup::<EeWonCursor>(r) {
            cur.set_inner(cursor);
        }
    }
}

/// PlatWindowManager's constructor: the standard cursors, the WON hand from its bits (32 x 32, hot spot 12, 4;
/// platimg.rs), the others the system's (`PLAT_CURSOR_ARROW`, `_IBEAM`, `_SIZE_WE`, `_SIZE_NS`, `_SIZE_ALL`), set in
/// the original's order.
#[no_mangle]
pub extern "C" fn ee_won_cursor_install_standard(host: EeWonCursorHost, fns: &EeWonPlatCursorFns) {
    let Some(h) = host else { return };
    let hand = crate::platimg::hand_cursor();
    // (StandardCursor, the cursor): Hand, Arrow, IBeam, EastWest, NorthSouth, NorthSouthEastWest
    let first = new_pixels_cursor(fns, &hand, 32, 32, 12, 4);
    let rest = [(0, 0u32), (2, 2), (3, 3), (4, 4), (5, 5)];
    // SAFETY: the host's Wrap contract
    let wrapped_first = unsafe { h(EeWonCursorOp::Wrap, first as isize, 0, 0) };
    ee_won_cursor_set_standard(host, 1, wrapped_first);
    for (kind, system) in rest {
        let c = ee_won_cursor_new_system(fns, system);
        // SAFETY: the host's Wrap contract
        let w = unsafe { h(EeWonCursorOp::Wrap, c as isize, 0, 0) };
        ee_won_cursor_set_standard(host, kind, w);
    }
}

/// The kind of a Rust-made cursor handle (R6 WON GUI round 49: the game's `new Cursor((EeWonCursor*)a)`).
pub const EE_WON_RC_CURSOR: u32 = ee_won_net::rckind::EeWonRcKind::Cursor.raw();

/// A Rust-made `Cursor` handle: RefCount's head, then `mRust` (owned), as the class.
#[repr(C)]
struct MadeCursor {
    vtable: *const std::ffi::c_void,
    refs: i32,
    kind: u32,
    rust: *mut EeWonCursor,
}
const _: () = assert!(std::mem::offset_of!(MadeCursor, rust) == EE_WON_CURSOR_RUST_AT);

/// A handle's Rust cursor (`((Cursor*)a)->mRust`: a Rust-made handle's or the C++ ComponentCursor's).
fn rust_of(handle: isize) -> *const EeWonCursor {
    // SAFETY: a live handle (the ops' contract): its Rust cursor at its offset
    unsafe { *((handle as usize + EE_WON_CURSOR_RUST_AT) as *const *const EeWonCursor) }
}

/// The game's cursor host (WindowManager.cpp's WONCursorHost until R6 WON GUI round 49): the references through the
/// game's RefCount, another handle's answers from its Rust cursor, a new handle Rust-made.
///
/// # Safety
/// As [`EeWonCursorHost`]'s contract: `a` (`b`, `c`) as [`EeWonCursorOp`] says.
#[no_mangle]
pub unsafe extern "C" fn ee_won_cursor_game_host(op: EeWonCursorOp, a: isize, b: isize, c: isize) -> isize {
    use EeWonCursorOp as O;
    match op {
        O::Hold | O::CompHold => crate::gamewin::rf(a, true).unwrap_or(0),
        O::Release | O::CompRelease => crate::gamewin::rf(a, false).unwrap_or(0),
        O::Native => ee_won_cursor_native(rust_of(a), a),
        // SAFETY: `b` and `c` the writable hot spot (the op's contract)
        O::Component => unsafe { ee_won_cursor_component(rust_of(a), b as *mut i32, c as *mut i32) },
        O::Wrap => Box::into_raw(Box::new(MadeCursor {
            vtable: std::ptr::null(),
            refs: 0,
            kind: EE_WON_RC_CURSOR,
            rust: a as *mut EeWonCursor,
        })) as isize,
        O::RustOf => rust_of(a) as isize,
    }
}

/// A Rust-made handle freed at its last reference: its Rust cursor goes (Cursor's destructor).
///
/// # Safety
/// `p` came from [`ee_won_cursor_game_host`]'s `Wrap` and is not used again.
pub(crate) unsafe fn free_made(p: *mut std::ffi::c_void) {
    // SAFETY: the contract: made by Box
    let m = unsafe { Box::from_raw(p as *mut MadeCursor) };
    ee_won_cursor_free(m.rust);
}

#[cfg(test)]
#[path = "cursorobj_tests.rs"]
mod tests;
