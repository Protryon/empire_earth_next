use super::*;
use crate::formobj::{ee_ui_form_free, ee_ui_form_new};

fn p(v: usize) -> *mut c_void {
    v as *mut c_void
}

#[test]
fn put_find_forget() {
    let handle = p(0x7100);
    put_ref(Kind::Form, handle, Arc::new(1u32));
    assert_eq!(get_ref::<u32>(Kind::Form, handle).as_deref(), Some(&1));
    // A later object at the same address replaces the first.
    put_ref(Kind::Form, handle, Arc::new(2u32));
    assert_eq!(get_ref::<u32>(Kind::Form, handle).as_deref(), Some(&2));
    assert!(get_ref::<u64>(Kind::Form, handle).is_none());
    forget_cpp(Kind::Form, handle);
    assert!(!is(Kind::Form, handle));

    put_ref(Kind::Form, core::ptr::null(), Arc::new(1u32));
    assert!(!is(Kind::Form, core::ptr::null()));
    forget_cpp(Kind::Form, core::ptr::null());
}

#[test]
fn unknown_objects_answer_nothing() {
    let x = p(0x7700);
    assert_eq!(manager_call(x, EeUiManagerCall::Pop, 0, 0, 0), 0);
    assert_eq!(form_call(x, EeUiFormCall::FormId, 0, 0), 0);
    assert!(control(x, 3).is_null());
    assert_eq!(group_call(x, EeUiEntityGroupCall::Enable, 0), 0);
}

unsafe fn quiet(_: *mut c_void, _: EeUiOp, _: isize, _: isize, _: isize, _: isize, _: *mut f32) -> isize {
    0
}

#[test]
fn a_form_is_reached_by_its_cpp_pointer() {
    let cpp = p(0x7800);
    let form = ee_ui_form_new(cpp, Some(quiet), 4, 1, p(0x7900), 37, false);
    assert!(super::form(cpp).is_some_and(|f| std::sync::Arc::ptr_eq(&f, &form)));
    assert_eq!(form_call(cpp, EeUiFormCall::FormId, 0, 0), 37);
    assert_eq!(manager_of(cpp), p(0x7900));
    assert!(control(cpp, 2).is_null());
    ee_ui_form_free(&form);
    assert!(super::form(cpp).is_none());
    assert_eq!(form_call(cpp, EeUiFormCall::FormId, 0, 0), 0);
}

#[test]
fn texts() {
    assert_eq!(label_number_text(0), b"0\0");
    assert_eq!(label_number_text(-2147483648), b"-2147483648\0");
    assert_eq!(label_number_text(905), b"905\0");
    assert_eq!(c_text(b"ab\0cd"), b"ab\0");
    assert_eq!(c_text(b""), b"\0");
    assert_eq!(c_text("é".as_bytes()), "é\0".as_bytes());
    // SAFETY: a NUL-terminated literal
    assert_eq!(unsafe { c_bytes(c"xy".as_ptr() as *const c_void) }, b"xy");
    // SAFETY: NULL
    assert!(unsafe { c_bytes(core::ptr::null()) }.is_empty());
}
