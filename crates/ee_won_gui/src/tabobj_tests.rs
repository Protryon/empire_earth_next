//! The Rust TabBar and TabCtrl: their defaults, fields and copied attributes over a counting host, and the replay of
//! the original's golden (`golden_tabobj.txt`, printed by `tests/won/won_tabobj_test.cpp --print` over the original
//! TabCtrl.cpp and the container goldens' world) through the container golden's replay.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use super::*;
use crate::ctobj::tests::{env_of, fail, next_line, replay_host, replay_with, sequences_of, world_of, Ext};
use crate::ctobj::EeWonCtCall;

const GOLDEN: &str = include_str!("golden_tabobj.txt");

thread_local! {
    static PARTS: RefCell<(Vec<String>, isize, isize)> = const { RefCell::new((Vec::new(), 0, 0)) };
}

/// a host that makes the constructor's parts: the containers are components 5, 6, 7 in the order asked, the bar 9,
/// the layout point 10; the bar's Rust object is the one the test made
unsafe extern "C" fn parts_host(c: *mut c_void, op: Op, a: isize, b: isize, _cc: isize, _d: isize) -> isize {
    PARTS.with(|p| {
        let mut p = p.borrow_mut();
        let r = match op {
            Op::TabNewContainer => {
                p.1 += 1;
                4 + p.1
            }
            Op::TabNewBar => 9,
            Op::TabNewPoint => 10,
            Op::TabBarOf => p.2,
            _ => 0,
        };
        if c as isize == 2 {
            let a = if op == Op::TabNewBar { (a != 0) as isize } else { a };
            p.0.push(format!("{op:?} {a} {b}"));
        }
        r
    })
}

/// R6 WON GUI round 35: `TabCtrl::TabCtrl`'s members are made and held by the Rust control, in the constructor's
/// order, and released in the destructor in the members' reverse order.
#[test]
fn the_control_makes_and_holds_its_parts() {
    let _w = crate::compmem::zeroed_world(16);
    let bar_h = handles::insert(EeWonTabBar::new(dangling(), Some(parts_host), std::ptr::null(), std::ptr::null()));
    let bar = handles::lookup::<EeWonTabBar>(bar_h as usize).unwrap();
    PARTS.with(|p| *p.borrow_mut() = (Vec::new(), 0, bar_h as isize));
    let ct = crate::ctobj::ee_won_ct_new(3 as *mut c_void, Some(parts_host), false);
    let t_h = handles::insert(EeWonTabCtrl::new(2 as *mut c_void, Some(parts_host), ct));
    let t = handles::lookup::<EeWonTabCtrl>(t_h as usize).unwrap();
    t.self_handle.store(t_h as usize, Ordering::Relaxed);
    t.make_parts();
    let log = PARTS.with(|p| std::mem::take(&mut p.borrow_mut().0));
    // made and held: the bottom bar's container (5), the top bar's container (6), the bottom bar (9, given the
    // control), the top bar (7); the layout point (10, the C++ member's) not held; then the bar's object asked
    assert_eq!(
        &log[..9],
        [
            "TabNewContainer 0 0",
            "ChildHold 5 0",
            "TabNewContainer 0 0",
            "ChildHold 6 0",
            "TabNewBar 1 0",
            "ChildHold 9 0",
            "TabNewContainer 0 0",
            "ChildHold 7 0",
            "TabNewPoint 0 0",
        ]
    );
    assert_eq!(log[9], "TabBarOf 9 0");
    {
        let s = t.st.borrow();
        assert_eq!((s.bottom_ct, s.top_ct, s.bottom_bar, s.top_bar, s.layout), (5, 6, 9, 7, 10));
        assert!(s.bar == bar_h as usize && s.owns_parts);
    }
    // the constructor's statements ran on them (`init`): the layout point added
    assert!(log.contains(&"TabAddLayoutPoint 10 0".to_string()));
    bar.ctrl.store(t_h, Ordering::Relaxed);
    t.destroy();
    let log = PARTS.with(|p| std::mem::take(&mut p.borrow_mut().0));
    assert_eq!(log, ["ChildRelease 6 0", "ChildRelease 5 0", "ChildRelease 7 0", "ChildRelease 9 0"]);
    assert!(bar.ctrl.load(Ordering::Relaxed).is_null());
    // a control given its parts (`init`: the drivers) releases none
    let u = EeWonTabCtrl::new(2 as *mut c_void, Some(parts_host), ct);
    u.destroy();
    assert!(PARTS.with(|p| p.borrow().0.is_empty()));
    handles::remove::<EeWonTabCtrl>(t_h as usize);
    handles::remove::<EeWonTabBar>(bar_h as usize);
    crate::ctobj::ct_free(ct);
}

thread_local! {
    static HELD: RefCell<Vec<(u32, isize)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn counting_host(c: *mut c_void, op: Op, a: isize, _b: isize, _cc: isize, _d: isize) -> isize {
    // the control's own calls (component 2), not its container's (component 3)
    if c as isize == 2 && (op == Op::ChildHold || op == Op::ChildRelease) {
        HELD.with(|h| h.borrow_mut().push((op as u32, a)));
    }
    0
}

fn dangling() -> *mut c_void {
    std::ptr::dangling_mut::<c_void>()
}

#[test]
fn the_constructor_state_the_fields_and_copied_attributes() {
    let _w = crate::compmem::zeroed_world(16);
    let bar_h = handles::insert(EeWonTabBar::new(dangling(), Some(counting_host), std::ptr::null(), std::ptr::null()));
    let other_bar_h =
        handles::insert(EeWonTabBar::new(dangling(), Some(counting_host), std::ptr::null(), std::ptr::null()));
    let ct = crate::ctobj::ee_won_ct_new(3 as *mut c_void, Some(counting_host), false);
    let t = EeWonTabCtrl::new(2 as *mut c_void, Some(counting_host), ct);
    let u_h = handles::insert(EeWonTabCtrl::new(dangling(), Some(counting_host), std::ptr::null()));
    let u = handles::lookup::<EeWonTabCtrl>(u_h as usize).unwrap();
    t.st.borrow_mut().bar = bar_h as usize;
    u.st.borrow_mut().bar = other_bar_h as usize;
    type F = EeWonTabField;
    let f = |c: &EeWonTabCtrl, k: F| c.field(k as i32);
    assert_eq!(f(&t, F::CurTabId), -1);
    assert_eq!(f(&t, F::TabBarHeight), 0);
    assert_eq!(f(&t, F::TabOverlap), 4);
    assert_eq!(f(&t, F::TabBarOverlap), 1);
    assert_eq!(f(&t, F::BottomTabTopOffset), 3);
    assert_eq!(f(&t, F::BottomTabLeftOffset), 2);
    assert_eq!(f(&t, F::UserHasInteracted), 0);
    assert_eq!(t.st.borrow().pads, [5; 4]);
    for (k, v) in [(F::TabBarHeight, 22), (F::TabOverlap, 6), (F::TabBarOverlap, 2), (F::BottomTabTopOffset, 7)] {
        u.set_field(k as i32, v);
    }
    u.set_field(F::BottomTabLeftOffset as i32, 9);
    u.call(EeWonTabCall::SetArrowsOnLeft, 1, 0);
    u.call(EeWonTabCall::SetTabBarOnRight, 1, 0);
    u.st.borrow_mut().on_bottom = true;
    u.st.borrow_mut().pads = [1, 2, 3, 4];
    t.call(EeWonTabCall::CopyAttributes, u_h as isize, 0);
    assert_eq!(
        [F::TabBarHeight, F::TabOverlap, F::TabBarOverlap, F::BottomTabTopOffset, F::BottomTabLeftOffset]
            .map(|k| f(&t, k)),
        [22, 6, 2, 7, 9]
    );
    {
        let s = t.st.borrow();
        assert!(s.arrows_on_left && s.on_right && s.on_bottom);
        // the padding and the selection are not copied
        assert_eq!(s.pads, [5; 4]);
    }
    // a control copying itself
    t.copy_attributes(&t);
    assert_eq!(f(&t, F::TabBarHeight), 22);
    assert_eq!(t.tab_id_for_container(5), -1);
    t.st.borrow_mut().pages = vec![5, 0, 6];
    assert_eq!((t.tab_id_for_container(6), t.tab_id_for_container(0)), (2, 1));
    // the arrows: the old one released before the new one is held, nothing for the same one, the right one first
    t.set_tab_arrows(7, 8);
    t.set_tab_arrows(7, 9);
    t.destroy();
    let (hold, release) = (Op::ChildHold as u32, Op::ChildRelease as u32);
    assert_eq!(
        HELD.with(|h| h.borrow().clone()),
        vec![(hold, 7), (hold, 8), (release, 8), (hold, 9), (release, 9), (release, 7)]
    );
    assert!(handles::lookup::<EeWonTabBar>(bar_h as usize).unwrap().ctrl.load(Ordering::Relaxed).is_null());
    handles::remove::<EeWonTabCtrl>(u_h as usize);
    handles::remove::<EeWonTabBar>(bar_h as usize);
    handles::remove::<EeWonTabBar>(other_bar_h as usize);
    crate::ctobj::ct_free(ct);
}

// ---- the golden's replay: component 1 the control over container 1, 2 its bottom bar over container 2

thread_local! {
    static TAB: Cell<usize> = const { Cell::new(0) };
    static BAR: Cell<usize> = const { Cell::new(0) };
}

fn tab_of() -> Option<Arc<EeWonTabCtrl>> {
    handles::lookup::<EeWonTabCtrl>(TAB.with(|t| t.get()))
}

fn bar_of() -> Option<Arc<EeWonTabBar>> {
    handles::lookup::<EeWonTabBar>(BAR.with(|t| t.get()))
}

fn ct_of(id: usize) -> *const crate::ctobj::EeWonContainer {
    crate::ctobj::tests::ct_ptr(id) as *const crate::ctobj::EeWonContainer
}

/// The control's overrides of the container's calls (the C++ test's `TabOverride`).
fn side(ct: isize, call: EeWonCtCall, a: isize, b: isize, _c: isize) -> Option<isize> {
    type C = EeWonCtCall;
    if ct != 1 {
        return None;
    }
    let t = tab_of()?;
    let tc = match call {
        C::SizeChanged => EeWonTabCall::SizeChanged,
        C::DesiredSize => EeWonTabCall::DesiredSize,
        C::KeyDown => EeWonTabCall::KeyDown,
        C::AddedToParent => EeWonTabCall::AddedToParent,
        C::TabFocus => EeWonTabCall::TabFocus,
        _ => return None,
    };
    Some(t.call(tc, a, b))
}

fn read(_me: isize, op: Op, a: isize, b: isize, _c: isize, _d: isize) -> Option<isize> {
    Some(match op {
        Op::ChildRight => {
            let w = world_of(a);
            w.x.wrapping_add(w.w) as isize
        }
        Op::EventType => env_of(10) as isize,
        Op::EventControlId => env_of(12) as isize,
        Op::EventComponent => env_of(13) as isize,
        Op::TabTextIs => (a % 3 == b) as isize,
        _ => return None,
    })
}

fn line(me: isize, op: Op, a: isize, b: isize, _c: isize, _d: isize) -> Option<String> {
    match op {
        Op::FireEvent => {
            // SAFETY: the Rust fires an event code of the enum
            let e = EeWonGuiEvent::from_u32(a as u32).unwrap();
            Some(format!("op {} fire {} {b} @{me}", op as u32, crate::guihost::ee_won_gui_event_type(e)))
        }
        Op::ChildSetPosSize => {
            // SAFETY: the Rust passes its rectangle
            let q = unsafe { &*(b as *const EeWonRect4) };
            Some(format!("op {} {a} posrect {} {} {} {} @{me}", op as u32, q.x, q.y, q.w, q.h))
        }
        _ => None,
    }
}

fn check_result(r1: isize) {
    let want = format!("-> {r1} 0");
    let got = next_line();
    if got != want {
        fail(format!("golden {got:?}, rust {want:?}"));
    }
}

fn tab_call_of(n: i64) -> EeWonTabCall {
    assert!((1..=EeWonTabCall::SetField as i64).contains(&n), "tab call {n}");
    // SAFETY: a value of the enum's range (repr(u32), consecutive from 1)
    unsafe { std::mem::transmute::<u32, EeWonTabCall>(n as u32) }
}

fn word(w: &str, n: &[i64]) -> bool {
    match w {
        "tabctrl" => {
            let t = handles::insert(EeWonTabCtrl::new(dangling(), Some(replay_host), ct_of(1)));
            TAB.with(|c| c.set(t as usize));
        }
        "tabbar" => {
            let ctrl = TAB.with(|c| c.get()) as *const EeWonTabCtrl;
            let b = handles::insert(EeWonTabBar::new(2 as *mut c_void, Some(replay_host), ct_of(2), ctrl));
            BAR.with(|c| c.set(b as usize));
        }
        "tabinit" => {
            let parts = EeWonTabParts {
                bar: BAR.with(|c| c.get()) as *const EeWonTabBar,
                bottom_bar: 2,
                top_bar: 3,
                bottom_bar_container: 4,
                top_bar_container: 5,
                layout: 7,
            };
            tab_of().expect("a control").init(&parts);
        }
        "tab" => {
            let t = tab_of().expect("a control");
            let call = tab_call_of(n[0]);
            let r1 = if call == EeWonTabCall::DesiredSize {
                let (mut w, mut h) = (-1i32, -1i32);
                t.call(call, &mut w as *mut i32 as isize, &mut h as *mut i32 as isize);
                let want = format!("-> {w} {h}");
                let got = next_line();
                if got != want {
                    fail(format!("golden {got:?}, rust {want:?}"));
                }
                return true;
            } else {
                t.call(call, n[1] as isize, n[2] as isize)
            };
            check_result(r1);
        }
        "bar" => {
            let b = bar_of().expect("a bar");
            check_result(b.call(EeWonTabBarCall::HandleComponentEvent, n[1] as isize));
        }
        "free-tab" => {
            let p = TAB.with(|c| c.replace(0));
            ee_won_tab_free(p as *mut EeWonTabCtrl);
        }
        "free-bar" => {
            let p = BAR.with(|c| c.replace(0));
            ee_won_tabbar_free(p as *mut EeWonTabBar);
        }
        _ => return false,
    }
    true
}

fn cleanup() {
    let (t, b) = (TAB.with(|c| c.replace(0)), BAR.with(|c| c.replace(0)));
    if t != 0 {
        handles::remove::<EeWonTabCtrl>(t);
    }
    if b != 0 {
        handles::remove::<EeWonTabBar>(b);
    }
}

const EXT: Ext = Ext { side, read, line, word, cleanup };

#[test]
fn golden_sequences_replay() {
    let seqs = sequences_of(GOLDEN);
    assert!(seqs.len() >= 40, "{} sequences", seqs.len());
    for (name, lines) in &seqs {
        if let Some(f) = replay_with(lines, Some(EXT)) {
            panic!("{name}: {f}");
        }
    }
}

#[test]
fn golden_replay_fails_on_a_changed_scroll() {
    // the first bar scroll's x moved by one
    let seqs = sequences_of(GOLDEN);
    let pat = format!("op {} 2 ", Op::ChildSetPos as u32);
    let (name, lines) = seqs.iter().find(|(_, l)| l.iter().any(|x| x.starts_with(&pat))).expect("a bar scroll");
    let k = lines.iter().position(|x| x.starts_with(&pat)).unwrap();
    let mut changed = lines.clone();
    let rest = &changed[k][pat.len()..];
    let (x, tail) = rest.split_once(' ').unwrap();
    let moved = format!("{pat}{} {tail}", x.parse::<i64>().unwrap() + 1);
    changed[k] = Box::leak(moved.into_boxed_str());
    assert!(replay_with(&changed, Some(EXT)).is_some(), "{name} replayed with a moved bar");
    assert!(replay_with(lines, Some(EXT)).is_none());
}
