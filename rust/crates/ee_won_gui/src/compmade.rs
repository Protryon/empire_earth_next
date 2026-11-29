//! Components Rust makes (R6 WON GUI round 46: the C++ hosts' `new Component`, `new LayoutPoint`, `new Container`,
//! `new Button` and `new TabBar`): a C++ RefCount without a vtable laid out as the class (compmem.rs's block after
//! RefCount's head, then the class's members), its class the kind in RefCount's padding, as round 44's events. C++
//! reads and calls it as the class (none of them has a virtual but the destructor, round 45's component handle);
//! `RefCount::Release` gives its last reference to `ee_won_gstr_free`, which frees it here by its kind (the class's
//! destructors' statements, most derived first). A C++ `dynamic_cast` of a component that may be one of these is
//! `WONCompCast` (WONLobbyGUI.h), which asks `ee_won_comp_made_is`.

use std::ffi::c_void;

use crate::compmem::EeWonCompMembers;
use crate::compobj::{ee_won_comp_extra_free, EeWonCompCall as K, EeWonCompExtraData};

/// The class of a Rust-made component (its kind as a Rust RefCount: guistrobj.rs's texts are 0, ..., compobj.rs's
/// component events 5).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonMadeClass {
    /// not a Rust-made component's class (a C++ class's `WONCompCast` asks with it: never one)
    None = 0,
    Component = 6,
    LayoutPoint = 7,
    Container = 8,
    Button = 9,
    TabBar = 10,
}

/// A Rust-made component: the vtable pointer (NULL), the count, the class, Component's members, and its class's
/// pointer member (Button's `mBtn`, TabBar's `mBar`; unused for the others) and a spare.
#[repr(C)]
struct Made {
    vtable: *const c_void,
    refs: i32,
    class: u32,
    m: EeWonCompMembers,
    tail: [isize; 2],
}
const _: () = assert!(std::mem::offset_of!(Made, m) == crate::compmem::EE_WON_COMP_MEMBERS_AT);
const _: () = assert!(std::mem::offset_of!(Made, tail) == crate::records::EE_WON_COMPONENT_SIZE);

fn class_of(c: isize) -> EeWonMadeClass {
    if c == 0 {
        return EeWonMadeClass::None;
    }
    // SAFETY: a live component (the callers' contract): its first word is its vtable pointer
    if unsafe { *(c as *const usize) } != 0 {
        return EeWonMadeClass::None;
    }
    // SAFETY: a Rust RefCount: the kind after the count
    let k = unsafe { (*(c as *const Made)).class };
    use EeWonMadeClass as M;
    [M::Component, M::LayoutPoint, M::Container, M::Button, M::TabBar]
        .into_iter()
        .find(|m| *m as u32 == k)
        .unwrap_or(M::None)
}

/// Whether the Rust RefCount `p` (one with no vtable) is a Rust-made component (guistrobj.rs's free asks).
pub(crate) fn is_made(kind: u32) -> bool {
    (EeWonMadeClass::Component as u32..=EeWonMadeClass::TabBar as u32).contains(&kind)
}

/// Whether the component `c` is a Rust-made one of class `class` or of a class derived from it (`dynamic_cast` on
/// it: a Button and a TabBar are Components, a TabBar a Container, a LayoutPoint a Component).
#[no_mangle]
pub extern "C" fn ee_won_comp_made_is(c: *const c_void, class: EeWonMadeClass) -> bool {
    use EeWonMadeClass as M;
    let k = class_of(c as isize);
    match class {
        M::None => false,
        M::Component => k != M::None,
        M::Container => matches!(k, M::Container | M::TabBar),
        _ => k == class,
    }
}

/// A new component of `class` (no reference yet), Component's constructor's statements, then its class's.
fn make(class: EeWonMadeClass) -> isize {
    let m = Box::into_raw(Box::new(Made {
        vtable: std::ptr::null(),
        refs: 0,
        class: class as u32,
        m: EeWonCompMembers::default(),
        tail: [0, 0],
    }));
    m as isize
}

/// `new Component`.
pub(crate) fn new_component() -> isize {
    make(EeWonMadeClass::Component)
}

/// `new LayoutPoint` (left, top, width and height 0: `SetPosSize(0, 0, 0, 0)`).
pub(crate) fn new_layout_point() -> isize {
    let c = make(EeWonMadeClass::LayoutPoint);
    let s = [0i32, 0];
    // SAFETY: the new component; the call re-enters through Component's entry
    unsafe { crate::compobj::ee_won_comp_call(c as *mut c_void, crate::compobj::host(), K::SetPosSize, 0, 0, s.as_ptr() as isize) };
    c
}

/// Container's constructor on the new component `c` (the Rust container: no host in the game, every op its own).
fn container(c: isize) {
    // SAFETY: the new component
    let ct = unsafe { crate::ctobj::ee_won_ct_make(c as *mut c_void, None, None, false) };
    // SAFETY: the new component
    unsafe { (*(c as *mut Made)).m.ct = ct as isize };
}

/// `new Container`.
pub(crate) fn new_container() -> isize {
    let c = make(EeWonMadeClass::Container);
    container(c);
    c
}

/// `new Button` (the Rust button: its click sound its own, no host in the game).
pub(crate) fn new_button() -> isize {
    let c = make(EeWonMadeClass::Button);
    // SAFETY: the new component
    let b = unsafe { crate::btnobj::ee_won_btn_make(c as *mut c_void, None) };
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = b as isize };
    c
}

/// `new TabBar(ctrl)`.
pub(crate) fn new_tab_bar(ctrl: isize) -> isize {
    let c = make(EeWonMadeClass::TabBar);
    container(c);
    let ct = crate::compmem::get(c).ct as *const crate::ctobj::EeWonContainer;
    // SAFETY: the new component and its container
    let bar = unsafe {
        crate::tabobj::ee_won_tabbar_new(c as *mut c_void, None, ct, ctrl as *const crate::tabobj::EeWonTabCtrl)
    };
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = bar as isize };
    c
}

/// A Rust-made tab bar's Rust bar (`TabBar::mBar`), NULL for any other component.
pub(crate) fn tab_bar_of(c: isize) -> isize {
    if class_of(c) != EeWonMadeClass::TabBar {
        return 0;
    }
    // SAFETY: a live Rust-made tab bar
    unsafe { (*(c as *const Made)).tail[0] }
}

/// A Rust-made component freed at its last reference: its class's destructors, most derived first (the Rust
/// button, the Rust bar, the Rust container), then Component's (the extra data, the layers left).
///
/// # Safety
/// `p` was made here and is not used again.
pub(crate) unsafe fn free(p: *mut c_void) {
    use EeWonMadeClass as M;
    let class = class_of(p as isize);
    // SAFETY: the contract: made by Box
    let m = unsafe { &mut *(p as *mut Made) };
    match class {
        // SAFETY: its Rust button
        M::Button => unsafe { crate::btnobj::ee_won_btn_free(m.tail[0] as *mut crate::btnobj::EeWonButton) },
        // SAFETY: its Rust bar
        M::TabBar => unsafe { crate::tabobj::ee_won_tabbar_free(m.tail[0] as *mut crate::tabobj::EeWonTabBar) },
        _ => {}
    }
    if matches!(class, M::Container | M::TabBar) {
        // SAFETY: its Rust container
        unsafe { crate::ctobj::ee_won_ct_free(m.m.ct as *mut crate::ctobj::EeWonContainer) };
        m.m.ct = 0;
    }
    // SAFETY: its extra data (made on demand, owned)
    unsafe { ee_won_comp_extra_free(m.m.extra as *mut EeWonCompExtraData) };
    crate::compkind::ee_won_comp_layers_drop(p);
    // SAFETY: the contract
    drop(unsafe { Box::from_raw(p as *mut Made) });
}
