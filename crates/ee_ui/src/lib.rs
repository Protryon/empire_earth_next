//! The Low-Level Engine's UI toolkit (`src/Low-Level Engine/User Interface`), moving to Rust behind the C++ UI*
//! classes (docs/RUST_PLAN.md R6, a faithful port). The C++ classes keep their members, vtables and exported names
//! (the harness hooks some of them); their bodies forward to the algorithms here (`UITrampolines.cpp`).
//!
//! Text is UTF-8 bytes (`&[u8]`; decision D6, `text.rs`). Each module's behaviour is pinned by golden values
//! that a scratch driver printed from the real C++ unit (the module's tests say how).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

pub mod background;
pub mod background_table;
pub mod bgobj;
pub mod bgtableobj;
pub mod button;
pub mod button_variants;
pub mod buttonobj;
pub mod checkobj;
pub mod combo;
pub mod comboobj;
pub mod controlobj;
pub mod controls_table;
pub mod ctlslots;
pub mod cutoff;
pub mod direct;
pub mod draw;
pub mod draw2d;
pub mod edit;
pub mod edit_draw;
pub mod edit_keys;
pub mod editobj;
pub mod entity_group;
pub mod event;
pub mod eventobj;
pub mod filelistobj;
pub mod find_key;
pub mod font;
pub mod fonttableobj;
pub mod form;
pub mod form_state;
pub mod formobj;
pub mod graph;
pub mod graphobj;
pub mod groupobj;
pub(crate) mod handles;
pub mod hotkey;
pub mod hotkeyobj;
pub mod ids;
pub mod label_fit;
pub mod labelobj;
pub mod layout;
pub mod list;
pub mod listobj;
pub mod lle_bg_edit;
pub mod lle_combo;
pub mod lle_control;
pub mod lle_cpp;
pub mod lle_form;
pub mod lle_hosts;
#[cfg(not(any(test, feature = "no_cpp")))]
pub mod lle_make;
#[cfg(any(test, feature = "no_cpp"))]
#[allow(clippy::missing_safety_doc)]
pub mod lle_make {
    use core::ffi::{c_ulong, c_void};
    use ee_render::ge::cppobj::CppUWideString;

    use crate::graphobj::{EeUiGraphFormatFn, EeUiGraphKind};
    use crate::ids::UIControlType;
    use crate::listobj::{EeUiLineOps, EeUiList, EeUiListKind};
    use crate::lle_control::RustControlHead;
    use crate::rect::UiRect;
    use crate::tableobj::EeUiTableMake;

    #[repr(C)]
    pub struct RustLinesView {
        pub list: *mut EeUiList,
        pub which: u32,
    }

    #[repr(C)]
    pub struct RustLBString {
        pub head: RustControlHead,
        pub rust: *mut EeUiList,
        pub data: RustLinesView,
        pub copy: RustLinesView,
        pub text: *mut c_void,
        pub copied_text: *mut c_void,
    }

    #[repr(C)]
    pub struct CppWideVec {
        pub begin: *const CppUWideString,
        pub end: *const CppUWideString,
        pub cap: *const CppUWideString,
    }

    impl CppWideVec {
        pub const EMPTY: Self = Self { begin: core::ptr::null(), end: core::ptr::null(), cap: core::ptr::null() };
        pub unsafe fn from_raw(_ptr: *const c_void, _len: usize) -> Self {
            Self::EMPTY
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn init_head<T>(
        _: *mut c_void,
        _: *mut RustControlHead,
        _: UIControlType,
        _: c_ulong,
        _: UiRect,
        _: *mut c_void,
        _: c_ulong,
        _: c_ulong,
        _: c_ulong,
    ) {
        unreachable!()
    }
    pub unsafe fn manager_bitmap(_: *mut c_void, _: isize) -> *mut c_void {
        unreachable!()
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn init_lbstring_in_place<T>(
        _: *mut RustLBString,
        _: c_ulong,
        _: *const c_void,
        _: *mut c_void,
        _: bool,
        _: UiRect,
        _: *mut c_void,
        _: c_ulong,
        _: c_ulong,
        _: EeUiListKind,
    ) {
        unreachable!()
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn ee_ui_make_list_box_raw(
        _: c_ulong,
        _: *const EeUiLineOps,
        _: *const c_void,
        _: usize,
        _: usize,
        _: c_ulong,
        _: bool,
        _: UiRect,
        _: *mut c_void,
        _: c_ulong,
        _: c_ulong,
        _: EeUiListKind,
    ) -> *mut c_void {
        unreachable!()
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn make_graph(
        _: c_ulong,
        _: UiRect,
        _: *mut c_void,
        _: c_ulong,
        _: c_ulong,
        _: EeUiGraphKind,
        _: EeUiGraphFormatFn,
    ) -> *mut c_void {
        unreachable!()
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn make_tristate(
        _: c_ulong,
        _: *const c_void,
        _: *mut c_void,
        _: UiRect,
        _: *mut c_void,
        _: c_ulong,
        _: c_ulong,
    ) -> *mut c_void {
        unreachable!()
    }
    pub unsafe fn make_control(_: &EeUiTableMake) -> *mut c_void {
        unreachable!()
    }
    pub unsafe fn hot_key_copy(_: *mut c_void, _: *const c_void) -> *mut c_void {
        unreachable!()
    }
    pub fn strings_new() -> usize {
        unreachable!()
    }
    pub fn strings_clear(_: usize) {
        unreachable!()
    }
}
pub mod lle_manager;
pub mod lle_table;
pub mod manager;
pub mod manager_media;
pub mod managerobj;
pub mod mediaobj;
pub mod mouse;
pub mod obj;
/// The records C++ classes derive from or embed (include/rust/ui/records.h, declaring no function).
pub mod records;
pub mod rect;
pub mod scrollbar;
pub mod scrollbarobj;
pub mod scrolling;
pub mod slider;
pub mod slider_change;
pub mod sliderobj;
pub mod status;
pub mod statusobj;
pub mod tableobj;
pub mod text;
pub mod variantobj;
pub mod wrap;

// the hot keys' name and order (UIHotKey.cpp, UIForm.cpp)
mod hotkey_ffi;
// imports nothing: the clipped text draw takes the C++'s draw as a function
mod draw_ffi;
mod layout_ffi;
// imports the C++ controls' and form's mouse calls (UIControl.cpp, UIForm.cpp), absent from a test binary
#[cfg(not(any(test, feature = "no_cpp")))]
mod mouse_ffi;
// imports the C++ scrolling label's members, timers and lines (UITLScrolling.cpp), absent from a test binary
// imports the C++ text measuring (UITextLabel.cpp)

pub use layout::{Edge, Layout};
pub use rect::{float_to_long, um_floor, um_floor_unsigned, UiPoint, UiRect};
