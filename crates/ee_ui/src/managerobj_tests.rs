use super::*;

#[test]
fn a_manager_without_a_host_answers_its_getters() {
    let m = EeUiManager::blank(Host::new(core::ptr::null_mut(), None), Config { window_size: || (800, 600) });
    let snapshot = || m.stack_snapshot().into_iter().map(|(ptr, visible)| (ptr as usize, visible)).collect::<Vec<_>>();
    assert!(m.current_form_ptr().is_null());
    m.push(0x40usize as Form);
    assert_eq!(m.current_form_ptr() as usize, 0x40);
    assert!(m.on_stack(0x40usize as Form));
    assert!(m.is_visible(0x40usize as Form));
    assert_eq!(snapshot(), [(0x40, true)]);
    m.push(0x50usize as Form);
    assert_eq!(snapshot(), [(0x40, false), (0x50, true)]);
    m.pop();
    assert_eq!(snapshot(), [(0x40, true)]);
    m.pop();
    m.pop();
    assert!(snapshot().is_empty());
}

/// The top form's mouse pass, counted by a host that asks for it on every update.
unsafe fn mouse_pass_host(
    obj: *mut c_void,
    op: crate::obj::EeUiOp,
    _a: isize,
    b: isize,
    _c: isize,
    _d: isize,
    _f: *mut f32,
) -> isize {
    use crate::obj::EeUiOp as Op;
    match op {
        Op::MgrMouseShouldUpdate => 1,
        Op::MgrFormCall if b == F_UPDATE_MOUSE => {
            // SAFETY: the test's counter
            unsafe { *(obj as *mut u32) += 1 };
            0
        }
        _ => 0,
    }
}

#[test]
fn a_covered_top_form_loses_the_mouse_pass() {
    let mut passes: u32 = 0;
    let c = Config { window_size: || (800, 600) };
    let m = EeUiManager::blank(Host::new(&mut passes as *mut u32 as *mut c_void, Some(mouse_pass_host)), c);
    let update = || m.update_mouse(UiPoint { x: 10., y: 20. });
    m.push(0x40usize as Form);
    update();
    m.set_top_covered(true);
    update();
    update();
    m.set_top_covered(false);
    update();
    m.release();
    assert_eq!(passes, 2);
}

#[test]
fn frame_copies_only_visible_forms() {
    thread_local! {
        static CALLS: std::cell::RefCell<Vec<(isize, isize)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn record(_: *mut c_void, op: Op, form: isize, action: isize, _: isize, _: isize, _: *mut f32) -> isize {
        if matches!(op, Op::MgrFormCall | Op::MgrFormRectCall) {
            CALLS.with_borrow_mut(|calls| calls.push((form, action)));
        }
        0
    }
    let c = Config { window_size: || (800, 600) };
    let m = EeUiManager::blank(Host::new(core::ptr::null_mut(), Some(record)), c);
    m.copy_frame();
    m.with(|s| {
        s.stack.extend([1, 2, 3]);
        s.visible.extend([2, 3]);
    });
    m.copy_frame();
    m.copy_frame();
    CALLS.with_borrow(|calls| assert_eq!(calls.as_slice(), [(2, F_COPY), (3, F_COPY), (2, F_COPY), (3, F_COPY),]));
}

#[test]
fn shortcuts_only_consume_keyboard_input() {
    thread_local! {
        static PASSES: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn record(_: *mut c_void, op: Op, _: isize, action: isize, _: isize, _: isize, _: *mut f32) -> isize {
        match op {
            Op::MgrKeyboardShouldUpdate | Op::MgrMouseShouldUpdate => 1,
            Op::MgrFormCall if matches!(action, F_UPDATE_KEYBOARD | F_UPDATE_MOUSE) => {
                PASSES.with_borrow_mut(|calls| calls.push(action));
                0
            }
            _ => 0,
        }
    }
    let c = Config { window_size: || (800, 600) };
    let m = EeUiManager::blank(Host::new(core::ptr::null_mut(), Some(record)), c);
    m.update_input(0.0, 0.0, || panic!("no active form"));
    m.with(|s| {
        s.stack.push(1);
        s.force_update = true;
    });
    m.update_input(3.0, 4.0, || true);
    assert!(!m.with(|s| s.force_update));
    m.update_input(3.0, 4.0, || false);
    PASSES.with_borrow(|calls| {
        assert_eq!(calls.as_slice(), [F_UPDATE_MOUSE, F_UPDATE_KEYBOARD, F_UPDATE_MOUSE]);
    });
}
