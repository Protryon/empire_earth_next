//! Rust-allocated toolkit `UIControl` subclasses (UI round 16): replaces `User Interface.cpp`'s
//! `ee_uicpp_tbl_make_*` C++ `new` shims with direct `Box::into_raw` allocations matching each
//! C++ control class's exact memory layout and base-constructor sequence.
//!
//! Every control created here stores its matching `free_box::<T>` deallocator in
//! `EeUiControlFields::mRustFree`, so both Rust-initiated deletion (`delete_part`) and C++
//! `delete` (`UIControl::operator delete` -> `ee_ui_control_free_mem`) free it with the exact
//! matching Rust allocator.

#![cfg(not(test))]

use core::ffi::{c_char, c_void};
use core::ptr::addr_of_mut;

use ee_render::ge::cppobj::wstr_text;

use crate::buttonobj::{ee_ui_button_new, EeUiButton};
use crate::controlobj::EeUiControlKind;
use crate::direct;
use crate::editobj::{ee_ui_edit_flags, ee_ui_edit_new, EeUiEdit};

use crate::control_make::{EeUiTableKind as K, EeUiTableMake};
use crate::hotkeyobj::EeUiHotKey;
use crate::ids::UIControlType;
use crate::labelobj::{ee_ui_label_call, ee_ui_label_new, EeUiLabel, EeUiLabelCall};
use crate::lle_control::{delete_control_rust, ee_ui_control_construct, free_box, RustControlHead};
use crate::lle_edit::ee_ui_edit_host;
use crate::lle_hosts::{ee_ui_button_host, ee_ui_label_host, ee_ui_scroll_bar_host, ee_ui_slider_host};
use crate::rect::{UiPoint, UiRect};
use crate::scrollbarobj::{ee_ui_scroll_bar_layout, ee_ui_scroll_bar_new, EeUiScrollBar};
use crate::sliderobj::{ee_ui_slider_new, EeUiSlider};

/// `UIControl` + typed shared `Arc<T>` (`UIButton`, `UISlider`, `UIScrollBar`, `UITextLabel`,
/// `UIEditBox`, and their zero-member subclasses).
#[repr(C)]
struct RustControlObj<T> {
    head: RustControlHead,
    rust: Option<std::sync::Arc<T>>,
}

// ---- Helpers ----

fn rect_floats(r: UiRect) -> [f32; 4] {
    [r.bottom, r.left, r.right, r.top]
}

/// The control head's fields set in place.
///
/// # Safety
/// `head` is the live head of the control `ctl`; `form` is its live form.
#[allow(clippy::too_many_arguments)]
pub unsafe fn init_head<T>(
    ctl: *mut c_void,
    head: *mut RustControlHead,
    control_type: UIControlType,
    id: u32,
    rect: UiRect,
    form: *mut c_void,
    index: u32,
    border: u32,
    border_type: u32,
) {
    let rf = rect_floats(rect);
    // SAFETY: `head` is the live `RustControlHead` at the start of `ctl`
    unsafe {
        (*head).entity_type = 1;
        ee_ui_control_construct(
            &mut *addr_of_mut!((*head).fields),
            ctl,
            control_type as u32,
            id,
            rf.as_ptr(),
            form,
            index,
            border,
            border_type,
        );
        (*head).fields.mRustFree = Some(free_box::<T>);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn init_button_in_place<T>(
    ctl: *mut RustControlObj<EeUiButton>,
    id: u32,
    normal: *mut c_void,
    focused: *mut c_void,
    pressed: *mut c_void,
    rect: UiRect,
    form: *mut c_void,
    index: u32,
    border: u32,
) {
    // SAFETY: `ctl` is freshly allocated
    unsafe {
        init_head::<T>(
            ctl.cast(),
            addr_of_mut!((*ctl).head),
            UIControlType::kControlTypeButton,
            id,
            rect,
            form,
            index,
            border,
            1,
        );
        (*ctl).rust = Some(ee_ui_button_new(ctl.cast(), Some(ee_ui_button_host), normal, focused, pressed));
        (*ctl).head.fields.mControlKind = EeUiControlKind::Button;
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn init_label_in_place<T>(
    ctl: *mut RustControlObj<EeUiLabel>,
    text_cstr: *const c_char,
    font: *mut c_void,
    id: u32,
    rect: UiRect,
    form: *mut c_void,
    label_type: u32,
    index: u32,
    border: u32,
) {
    let mut rf = rect_floats(rect);
    let mut zero = [0.0f32; 4];
    // SAFETY: `ctl` is freshly allocated
    unsafe {
        init_head::<T>(
            ctl.cast(),
            addr_of_mut!((*ctl).head),
            UIControlType::kControlTypeTextLabel,
            id,
            rect,
            form,
            index,
            border,
            0,
        );
        let label = ee_ui_label_new(ctl.cast(), Some(ee_ui_label_host), rf.as_mut_ptr(), font, label_type, border);
        (*ctl).head.fields.mControlKind = EeUiControlKind::TextLabel;
        ee_ui_label_call(&label, EeUiLabelCall::Init, text_cstr as isize, 0, zero.as_mut_ptr());
        (*ctl).rust = Some(label);
    }
}

// ---- Public makers ----

/// Construct the editor or composite control described by `m`.
///
/// # Safety
/// `m` holds valid pointers (`form`, `font`, `text`, `strings`, bitmaps) for `m.kind`.
pub unsafe fn make_control(m: &EeUiTableMake) -> *mut c_void {
    let form = m.form as *mut c_void;
    let font = m.font as *mut c_void;
    let normal = m.normal as *mut c_void;
    let focused = m.focused as *mut c_void;
    let pressed = m.pressed as *mut c_void;
    let rect = m.rect;
    // SAFETY: every arm mirrors its C++ constructor's exact base-init chain
    unsafe {
        match m.kind {
            K::Button => {
                let ctl =
                    Box::into_raw(Box::new(RustControlObj::<EeUiButton> { head: core::mem::zeroed(), rust: None }));
                init_button_in_place::<RustControlObj<EeUiButton>>(
                    ctl, m.id, normal, focused, pressed, rect, form, m.index, m.border,
                );
                ctl.cast()
            }
            K::EditBox => {
                let ctl = Box::into_raw(Box::new(RustControlObj::<EeUiEdit> { head: core::mem::zeroed(), rust: None }));
                init_head::<RustControlObj<EeUiEdit>>(
                    ctl.cast(),
                    addr_of_mut!((*ctl).head),
                    UIControlType::kControlTypeEditBox,
                    m.id,
                    rect,
                    form,
                    m.index,
                    m.border,
                    0,
                );
                (*ctl).rust = Some(ee_ui_edit_new(
                    ctl.cast(),
                    Some(ee_ui_edit_host),
                    font,
                    m.max_chars as u32,
                    ee_ui_edit_flags(m.flag_a, m.flag_b, m.flag_c),
                    m.border,
                ));
                (*ctl).head.fields.mControlKind = EeUiControlKind::EditBox;
                ctl.cast()
            }
            K::ScrollBar => {
                let ctl =
                    Box::into_raw(Box::new(RustControlObj::<EeUiScrollBar> { head: core::mem::zeroed(), rust: None }));
                let tl = rect.top_left();
                let layout = ee_ui_scroll_bar_layout(UiPoint { x: tl.x, y: tl.y }, m.length, m.style as u32);
                init_head::<RustControlObj<EeUiScrollBar>>(
                    ctl.cast(),
                    addr_of_mut!((*ctl).head),
                    UIControlType::kControlTypeScrollBar,
                    m.id,
                    layout.rect,
                    form,
                    m.index,
                    0,
                    0,
                );
                let mut f = [tl.x, tl.y, m.length, 0.0];
                (*ctl).rust = Some(ee_ui_scroll_bar_new(
                    ctl.cast(),
                    Some(ee_ui_scroll_bar_host),
                    f.as_mut_ptr(),
                    m.style as u32,
                    m.border,
                ));
                (*ctl).head.fields.mControlKind = EeUiControlKind::ScrollBar;
                ctl.cast()
            }
            K::Slider => {
                let ctl =
                    Box::into_raw(Box::new(RustControlObj::<EeUiSlider> { head: core::mem::zeroed(), rust: None }));
                init_head::<RustControlObj<EeUiSlider>>(
                    ctl.cast(),
                    addr_of_mut!((*ctl).head),
                    UIControlType::kControlTypeSlider,
                    m.id,
                    rect,
                    form,
                    m.index,
                    m.border,
                    0,
                );
                (*ctl).head.fields.mControlKind = EeUiControlKind::Slider;
                (*ctl).rust = Some(ee_ui_slider_new(ctl.cast(), Some(ee_ui_slider_host), m.style as u32));
                ctl.cast()
            }
            K::TextLabel => {
                let ctl =
                    Box::into_raw(Box::new(RustControlObj::<EeUiLabel> { head: core::mem::zeroed(), rust: None }));
                let cstr = if m.text != 0 { wstr_text(m.text as usize) } else { m.chars };
                init_label_in_place::<RustControlObj<EeUiLabel>>(
                    ctl,
                    cstr,
                    font,
                    m.id,
                    rect,
                    form,
                    m.style as u32,
                    m.index,
                    m.border,
                );
                ctl.cast()
            }
        }
    }
}

/// Host op `DeletePart` (shared by `form` and `part` tables): frees Rust-allocated controls directly in Rust.
///
/// # Safety
/// `a` is NULL or a live `UIControl*` not used again.
pub(crate) fn delete_part(_o: *mut c_void, a: isize, _b: isize, _c: isize, _d: isize, _f: &mut [f32]) -> isize {
    // SAFETY: every `UIControl` in the game is Rust-allocated (`mRustFree` is set)
    let _ = unsafe { delete_control_rust(a as *mut c_void) };
    0
}

// ---- Rust-allocated UIHotKey ----

pub(crate) fn form_hot_key_copy(o: *mut c_void, a: isize, _b: isize, _c: isize, _d: isize, _f: &mut [f32]) -> isize {
    direct::hot_key_copy(o.expose_provenance(), crate::hotkey::HotKey(a as usize)).0 as isize
}

pub(crate) fn form_hot_key_delete(_o: *mut c_void, a: isize, _b: isize, _c: isize, _d: isize, _f: &mut [f32]) -> isize {
    EeUiHotKey::destroy(crate::hotkey::HotKey(a as usize));
    0
}
