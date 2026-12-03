//! The editor form's single statements answered in Rust (were `EEUIFScenarioEditor::Statement` cases,
//! `ee_screenscpp_sefmx`; scenario/RTS round 5): the toolkit controls' calls through `ee_ui::direct`, the texts'
//! colours on their Rust objects, the camera, the world, the mini map and the game's flags through their Rust
//! owners. [`answer`] is None for a statement the C++ host still answers.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_long, c_ulong, c_void};

use ee_ui::buttonobj::EeUiButtonCall as B;
use ee_ui::controlobj::EeUiControlCall;
use ee_ui::direct::{self, Cpp};
use ee_ui::formobj::EeUiFormCall;
use ee_ui::labelobj::EeUiLabelCall as L;
use ee_ui::managerobj::EeUiManagerCall;

use crate::gamecpp::globals::{get, set};
use crate::screens::editor_form::*;
use crate::screens::editor_sefmx::*;
use crate::screens::editor_tabsx::{EE_SCREENS_SEELX_FONT_HEIGHT, EE_SCREENS_SEELX_MOUSE_X, EE_SCREENS_SEELX_MOUSE_Y};
use crate::screens::game_cpp::{Cpp as _, Ffi};

/// `EESEOut`: the handle into i0 (low 32 bits) and i1 (high).
fn out(i: &mut [i32; 4], v: usize) -> i32 {
    i[0] = v as u64 as u32 as i32;
    i[1] = (v as u64 >> 32) as u32 as i32;
    0
}

/// A control's record member set in place (`SetAlwaysDirty`, `SetStringTableID`: inline stores in the C++).
fn fields(c: Cpp, set: impl FnOnce(&mut ee_ui::controlobj::EeUiControlFields)) {
    direct::with_fields(c, set);
}

/// The text `GEText*` p0's Rust text.
pub(crate) fn ge_text(text: usize) -> *mut ee_render::ge::smallobj::EeGeText {
    // SAFETY: a live GEText (its head's Rust text)
    unsafe { ee_render::ge::cppobj::plain::<ee_render::ge::smallobj::EeGeText>(text) }
}

/// The kind's override of the once-virtual member `slot` (`UIControl::KindVirt`): false when the toolkit class's body
/// runs (or `c` is no control).
fn kind_virt(c: Cpp, slot: ee_ui::controlobj::EeUiControlSlot, a: isize) -> bool {
    let r = direct::fields(c);
    // SAFETY: the live control's record
    !r.is_null() && unsafe { ee_ui::controlobj::ee_ui_control_kind_virt(r, c, slot, a) }
}

/// `SetDirty(true)`: the kind's override, else UIControl's.
fn set_dirty(c: Cpp) {
    if !kind_virt(c, ee_ui::controlobj::EeUiControlSlot::SetDirty, 1) {
        direct::control_call(c, EeUiControlCall::SetDirty, 1, 0);
    }
}

/// The radio button's `Check()`: the kind's override, else UIRadioButton's.
pub(crate) fn radio_check(c: Cpp) {
    if !kind_virt(c, ee_ui::controlobj::EeUiControlSlot::Check, 0) {
        direct::button_call(c, B::RadioCheck, 0, 0);
    }
}

/// The base class's once-virtual member `slot` of the form (`UIForm::FormBase`), as the `int32_t` the statement
/// answers.
fn form_base(form: Cpp, slot: ee_ui::formobj::EeUiFormSlot) -> i32 {
    let o = direct::find(direct::Kind::Form, form) as *const ee_ui::formobj::EeUiForm;
    // SAFETY: the live form's Rust object
    (unsafe { ee_ui::formobj::ee_ui_form_base(o, slot, 0, 0, core::ptr::null_mut()) }) as c_long as i32
}

/// The hot key's event `which` set (`SetDoublePressedEvent` 0, `SetJustPressedEvent` 1, `SetPressedEvent` 2,
/// `SetJustUnpressedEvent` 3).
fn hot_key(key: usize, which: isize, event: usize) {
    use ee_ui::hotkeyobj::{ee_ui_hotkey_call, EeUiHotKeyCall, EeUiHotKeyFields};
    let r = direct::find(direct::Kind::HotKey, key as *const c_void) as *mut EeUiHotKeyFields;
    if !r.is_null() {
        // SAFETY: a live hot key record
        unsafe { ee_ui_hotkey_call(r, EeUiHotKeyCall::SetEvent, which, event as isize) };
    }
}

/// `gUIManager`.
fn ui_manager() -> Cpp {
    get!(gUIManager)
}

/// The form's statements answered in Rust: p0 the statement's object, p1 the form, p2 a second object (as
/// `ee_screenscpp_sefmx` takes them); None for the C++ host's.
pub(crate) fn answer(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    let (c, form) = (p[0] as Cpp, p[1] as Cpp);
    let seelx = |k: u32| EE_SCREENS_SEFMX_SEELX + k;
    match op {
        // ---- the controls
        EE_SCREENS_SEFMX_ADD_CONTROL => {
            direct::form_call(form, EeUiFormCall::AddControl, c as isize, i[0] as c_ulong as isize);
        }
        EE_SCREENS_SEFMX_HIDE => {
            let hidden = ee_ui::ids::UIDisplayMode::kDisplayModeHidden as isize;
            direct::control_call(c, EeUiControlCall::SetDisplayMode, hidden, 0);
        }
        EE_SCREENS_SEFMX_COMBO_TEXTBOX_OPACITY => {
            // `PartOf(0)->SetBgOpacity(f0)`
            let part = direct::combo_call(c, ee_ui::comboobj::EeUiComboCall::Part, 0, 0).unwrap_or(0) as Cpp;
            direct::control_set_bg(part, false, [f[0], 0.0, 0.0, 0.0]);
        }
        EE_SCREENS_SEFMX_COMBO_GETEXT => {
            let o = direct::find(direct::Kind::Combo, c) as *const ee_ui::comboobj::EeUiCombo;
            // SAFETY: the live combo box
            return Some(out(i, unsafe { ee_ui::comboobj::ee_ui_combo_ge_text(o) } as usize));
        }
        EE_SCREENS_SEFMX_LABEL_GETEXT => {
            return Some(out(i, direct::label_call(c, L::Text, 0, 0).unwrap_or(0) as usize));
        }
        EE_SCREENS_SEFMX_BUTTON_GETEXT => {
            return Some(out(i, direct::button_call(c, B::Text, 0, 0).unwrap_or(0) as usize));
        }
        EE_SCREENS_SEFMX_TEXT_FG => text_fg(p[0], [f[0], f[1], f[2]]),
        // SAFETY: the live text
        EE_SCREENS_SEFMX_TEXT_TRANSPARENT => unsafe {
            ee_render::ge::smallobj::ee_ge_text_set_transparent(ge_text(p[0]), true)
        },
        EE_SCREENS_SEFMX_BG_OPACITY => direct::control_set_bg(c, false, [f[0], 0.0, 0.0, 0.0]),
        EE_SCREENS_SEFMX_BG_COLOR => direct::control_set_bg(c, true, [f[0], f[1], f[2], 0.0]),
        EE_SCREENS_SEFMX_ALWAYS_DIRTY => fields(c, |r| r.mAlwaysDirty = true),
        EE_SCREENS_SEFMX_STRING_ID => fields(c, |r| r.mStringTableID = i[0] as c_ulong),
        EE_SCREENS_SEFMX_HIDE_UI_HELP => fields(c, |r| r.mStringTableID = ee_base::string_ids::IDS_HIDE_UI as c_ulong),
        EE_SCREENS_SEFMX_SET_TRIGGER => {
            direct::control_call(c, EeUiControlCall::SetTrigger, i[0] as c_ulong as isize, p[2] as isize);
        }
        EE_SCREENS_SEFMX_SET_DIRTY => set_dirty(c),
        EE_SCREENS_SEFMX_LABEL_ALIGN => {
            direct::label_call(c, L::SetAlignment, i[0] as c_ulong as isize, 0);
        }
        EE_SCREENS_SEFMX_LABEL_FIT => {
            direct::label_call(c, L::SetFitRectToText, 1, 0);
        }
        EE_SCREENS_SEFMX_CHECK_SET => {
            direct::button_call(c, B::CheckSetChecked, 1, 0);
        }
        EE_SCREENS_SEFMX_RADIO_CHECK => radio_check(c),
        EE_SCREENS_SEFMX_CHECK_DIRECT => {
            use crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT;
            // SAFETY: no floats
            unsafe {
                crate::screens::shells_ffi::ee_screens_shell_op_at(
                    p[0] as *const c_void,
                    EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                    core::ptr::null_mut(),
                )
            };
        }
        EE_SCREENS_SEFMX_FORM_OPEN => {
            form_base(form, ee_ui::formobj::EeUiFormSlot::Open);
        }
        EE_SCREENS_SEFMX_FORM_CLOSE => {
            form_base(form, ee_ui::formobj::EeUiFormSlot::Close);
        }
        EE_SCREENS_SEFMX_BASE_COPY_DATA => return Some(form_base(form, ee_ui::formobj::EeUiFormSlot::CopyData)),
        EE_SCREENS_SEFMX_BASE_UPDATE_KEYBOARD => {
            return Some(form_base(form, ee_ui::formobj::EeUiFormSlot::UpdateKeyboard));
        }
        EE_SCREENS_SEFMX_BASE_UPDATE_MOUSE => return Some(form_base(form, ee_ui::formobj::EeUiFormSlot::UpdateMouse)),
        EE_SCREENS_SEFMX_FORM_RUST => {
            return Some(out(i, crate::screens::editor_form_ffi::editor_rust() as usize));
        }
        // ---- the hot keys
        EE_SCREENS_SEFMX_NEW_HOT_KEY => return Some(out(i, direct::hot_key_new() as usize)),
        EE_SCREENS_SEFMX_HOT_KEY_JUST_PRESSED => hot_key(p[0], 1, p[1]),
        EE_SCREENS_SEFMX_HOT_KEY_PRESSED => hot_key(p[0], 2, p[2]),
        EE_SCREENS_SEFMX_HOT_KEY_JUST_UNPRESSED => hot_key(p[0], 3, p[2]),
        EE_SCREENS_SEFMX_FORM_ADD_HOT_KEY => {
            direct::form_call(form, EeUiFormCall::AddHotKey, p[0] as isize, 0);
        }
        // ---- the events and actions
        EE_SCREENS_SEFMX_SEE_EVENT => return Some(out(i, see_on(i[0] as u32, p[2]))),
        EE_SCREENS_SEFMX_DEREF_ACTION => Ffi.action_dereference(p[0]),
        EE_SCREENS_SEFMX_POST_ACTION => crate::screens::actions_ffi::ee_screens_actions_post(p[0] as *mut c_void),
        EE_SCREENS_SEFMX_SCREEN_EVENT => return Some(out(i, Ffi.screen_event_new(i[0] as u32))),
        EE_SCREENS_SEFMX_EVENT_RELEASE => Ffi.event_dereference(p[0]),
        // ---- the form
        EE_SCREENS_SEFMX_FORM_TOOL_TIPS => {
            direct::form_call(form, EeUiFormCall::SetUseToolTips, 1, 0);
        }
        EE_SCREENS_SEFMX_FORM_HELP_DELAY => {
            direct::form_call(form, EeUiFormCall::SetHelpTextTimeDelay, i[0] as c_ulong as isize, 0);
        }
        // `SetMouseWheelMoveEvent`, `SetMouseMiddleButtonPressedEvent`, `...UnpressedEvent`: the form's events 12, 5, 6
        EE_SCREENS_SEFMX_FORM_WHEEL_EVENT => {
            direct::form_call(form, EeUiFormCall::SetEvent, 12, p[0] as isize);
        }
        EE_SCREENS_SEFMX_FORM_MIDDLE_PRESSED => {
            direct::form_call(form, EeUiFormCall::SetEvent, 5, p[0] as isize);
        }
        EE_SCREENS_SEFMX_FORM_MIDDLE_UNPRESSED => {
            direct::form_call(form, EeUiFormCall::SetEvent, 6, p[0] as isize);
        }
        EE_SCREENS_SEFMX_FORM_SCREEN => {
            return Some(direct::manager_call(direct::manager_of(form), EeUiManagerCall::Screen, 0, 0, 0) as i32);
        }
        EE_SCREENS_SEFMX_FORM_BUTTON_TEXTURE => {
            let editor = crate::screens::editor_form_ffi::editor_rust() as usize;
            return Some(out(i, crate::screens::editor_calls::sefm_get(editor, EE_SCREENS_SEFM_BUTTON_TEXTURE)));
        }
        EE_SCREENS_SEFMX_MOUSE_X | EE_SCREENS_SEFMX_MOUSE_Y => {
            // `GetMouseLocation()`: the form's point (x, y)
            let at = direct::form_call(form, EeUiFormCall::MouseLocation, 0, 0) as *const f32;
            // SAFETY: the live form's mouse location
            f[0] = unsafe { *at.add((op == EE_SCREENS_SEFMX_MOUSE_Y) as usize) };
        }
        EE_SCREENS_SEFMX_MANAGER_EDITOR => return Some(out(i, crate::screens::ui_objects::editor_form() as usize)),
        EE_SCREENS_SEFMX_REDRAW_ALL => {
            direct::manager_call(ui_manager(), EeUiManagerCall::RedrawAll, 0, 0, 0);
        }
        EE_SCREENS_SEFMX_CURRENT_FORM_DIRTY => {
            let current = direct::manager_call(ui_manager(), EeUiManagerCall::CurrentForm, 0, 0, 0);
            direct::form_call(current as Cpp, EeUiFormCall::SetAllControlsDirty, 0, 0);
        }
        // ---- the fonts and the game's flags
        EE_SCREENS_SEFMX_FONT_SMALL => {
            let font = get!(gU531930);
            set!(gSeplScreenFont, font)
        }
        EE_SCREENS_SEFMX_FONT_LARGE => {
            let font = get!(gU531938);
            set!(gSeplScreenFont, font)
        }
        _ if op == seelx(EE_SCREENS_SEELX_FONT_HEIGHT) => {
            return Some(crate::screens::editor_hosts::font_height(get!(gSeplScreenFont)) as i32);
        }
        EE_SCREENS_SEFMX_SCREEN_INDEX => return Some(crate::gamecpp::records::settings().mScreenID as c_ulong as i32),
        EE_SCREENS_SEFMX_FREE_CAMERA => set!(gFreeCamera, i[0] != 0),
        EE_SCREENS_SEFMX_B529065 => set!(gB529065, i[0] != 0),
        EE_SCREENS_SEFMX_B529066_OFF => set!(gB529066, false),
        EE_SCREENS_SEFMX_FOLLOWING_OFF => set!(gCameraFollowing, false),
        EE_SCREENS_SEFMX_B529068_OFF => set!(gB529068, false),
        EE_SCREENS_SEFMX_SIGHT_UPDATES_OFF => set!(gSightUpdatesEnabled, false),
        // ---- the world, the camera and the view
        EE_SCREENS_SEFMX_GAME_VIEW => crate::screens::cpp_direct::set_game_view(f[0], f[1], f[2], f[3]),
        EE_SCREENS_SEFMX_RELEASE_GRAB_SCROLL => crate::screens::camera_ffi::ee_screens_camera_grab_reset(1),
        EE_SCREENS_SEFMX_REBUILD_ACTIVE_UNITS => {
            crate::gamecpp::world::ee_gamecpp_world_rebuild_active(crate::gamecpp::records::g_world() as *mut c_void)
        }
        EE_SCREENS_SEFMX_REFRESH_UNITS => {
            crate::gamecpp::world::ee_gamecpp_world_sight_all(crate::gamecpp::records::g_world() as *mut c_void, false)
        }
        EE_SCREENS_SEFMX_CAMERA_MODE => crate::gamecpp::camera_io::set_mode(i[0] as c_long),
        EE_SCREENS_SEFMX_CAMERA_MODE_PREFERRED => {
            crate::gamecpp::camera_io::set_mode(crate::gamecpp::records::settings().mZoomStyle)
        }
        EE_SCREENS_SEFMX_CAMERA_CHANGED => crate::gamecpp::camera_io::set_changed(),
        EE_SCREENS_SEFMX_VIEW_LEFT
        | EE_SCREENS_SEFMX_VIEW_TOP
        | EE_SCREENS_SEFMX_VIEW_RIGHT
        | EE_SCREENS_SEFMX_VIEW_BOTTOM => {
            use crate::gamecpp::rast::{game_viewport, view_rectangle};
            let r = view_rectangle(game_viewport());
            f[0] = match op {
                EE_SCREENS_SEFMX_VIEW_LEFT => r.left,
                EE_SCREENS_SEFMX_VIEW_TOP => r.top,
                EE_SCREENS_SEFMX_VIEW_RIGHT => r.right,
                _ => r.bottom,
            };
        }
        _ if op == seelx(EE_SCREENS_SEELX_MOUSE_X) => f[0] = crate::gamecpp::msg_direct::mouse_position().x,
        _ if op == seelx(EE_SCREENS_SEELX_MOUSE_Y) => f[0] = crate::gamecpp::msg_direct::mouse_position().y,
        // ---- the mini map
        EE_SCREENS_SEFMX_MINIMAP => return Some(!get!(gMiniMap).is_null() as i32),
        EE_SCREENS_SEFMX_MINIMAP_REFRESH_VIEW => crate::gamecpp::minimap::refresh_view(get!(gMiniMap)),
        EE_SCREENS_SEFMX_MINIMAP_UPDATE => {
            crate::screens::mini_map_calls::ffi::ee_screens_mm_update(get!(gMiniMap) as usize)
        }
        EE_SCREENS_SEFMX_MINIMAP_REDRAW => crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(get!(gMiniMap)),
        _ if (EE_SCREENS_SEFMX_TEXTURE_SETUP..EE_SCREENS_SEFMX_TEXTURE_SETUP + 8).contains(&op) => {
            texture_setup(p[0], op - EE_SCREENS_SEFMX_TEXTURE_SETUP)
        }
        // ---- the units
        EE_SCREENS_SEFMX_UNIT_PLACED => {
            // SAFETY: the live unit p0's record
            return Some(unsafe { !(*crate::gamecpp::records::un_rts(p[0] as _)).mTileNode.is_null() } as i32);
        }
        _ => return None,
    }
    Some(0)
}

/// The texture `GETexture*`'s step `k` of the editor's set-up (`SetFrame(0)`, `SetStageAlphaMode(kStageOpTexture,
/// -1)`, `SetStageColorMode(kStageOpTexture, -1)`, `SetStageMinFilterMode(0, -1)`, `SetStageMagFilterMode(0, -1)`,
/// `SetStageMipFilterMode(kMipFilterNone, -1)`, `SetStageMipMapBias(-1.0f, -1)`,
/// `SetStageTextureAddressingMode(kAddressingWrap, -1)`): each the header's inline call on its Rust texture.
fn texture_setup(texture: usize, k: u32) {
    use ee_render::ge::texobj_tex::{
        ee_ge_tex_set_frame, ee_ge_tex_set_stage, ee_ge_tex_set_stage_bias, EeGeTexStageField as S, EeGeTexture,
    };
    use ee_render::gestate::{GEAddressingMode, GEMipMapFilter, GEStageOperation};
    // SAFETY: a live GETexture (its Rust texture)
    unsafe {
        let t = ee_render::ge::cppobj::counted::<EeGeTexture>(texture);
        let op = GEStageOperation::kStageOpTexture as c_ulong;
        match k {
            0 => ee_ge_tex_set_frame(t, 0),
            1 => ee_ge_tex_set_stage(t, S::AlphaMode, op),
            2 => ee_ge_tex_set_stage(t, S::ColorMode, op),
            3 => ee_ge_tex_set_stage(t, S::MinFilterMode, 0),
            4 => ee_ge_tex_set_stage(t, S::MagFilterMode, 0),
            5 => ee_ge_tex_set_stage(t, S::MipFilterMode, GEMipMapFilter::kMipFilterNone as c_ulong),
            6 => ee_ge_tex_set_stage_bias(t, -1.0),
            _ => ee_ge_tex_set_stage(t, S::TextureAddressingMode, GEAddressingMode::kAddressingWrap as c_ulong),
        }
    }
}

/// cbindgen:ignore
mod sys {
    use core::ffi::c_void;

    extern "C" {
        pub fn ee_screenscpp_see_wrap(event: *mut c_void) -> *mut c_void;
    }
}

/// `new EESEERust(kind)`: a Rust event of `kind` with no object, wrapped.
fn see_new(kind: u32) -> usize {
    let e = crate::screens::editor_whole_ffi::ee_screens_see_new(kind, core::ptr::null_mut());
    // SAFETY: a new Rust event, owned by the wrapper made
    unsafe { sys::ee_screenscpp_see_wrap(e as *mut c_void) as usize }
}

/// `EEUIShell::Op(control, op, a)`.
fn shell_op(control: usize, op: u32, a: i64) -> i64 {
    // SAFETY: no floats
    unsafe {
        crate::screens::shells_ffi::ee_screens_shell_op_at(control as *const c_void, op, a, 0, core::ptr::null_mut())
    }
}

/// A text's foreground colour set (`GetGEText()->SetFgColor(GEColor(r, g, b))`).
pub(crate) fn text_fg(text: usize, rgb: [f32; 3]) {
    // SAFETY: the live text's foreground colour (red, green, blue)
    unsafe {
        let c = ee_render::ge::smallobj::ee_ge_text_color(ge_text(text), true);
        core::ptr::copy_nonoverlapping(rgb.as_ptr(), c, 3);
    }
}

/// The unit tab's host ops and statements answered in Rust (were `ee_screenscpp_seunx` cases: `EE_SCREENS_SEUN_OP_*`
/// with p0 the tab's control, `EE_SCREENS_SEUNX_*` with p0 the made object's out slot, p1 the object, p2 a second
/// one); None for the C++ host's.
pub(crate) fn seunx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_seunx::*;
    use crate::screens::editor_unit::*;
    use crate::screens::shells_unit::*;
    let editor = || crate::screens::editor_form_ffi::editor_rust() as usize;
    // SAFETY: p0 the statement's out slot where named
    let slot = |v: usize| unsafe { *(p[0] as *mut usize) = v };
    let o = p[1] as Cpp;
    match op {
        // ---- the host ops
        EE_SCREENS_SEUN_OP_SORT_EVENT => slot(see_new(crate::screens::editor_events::EE_SCREENS_SEE_SORT_UNIT_LIST)),
        EE_SCREENS_SEUN_OP_REDRAW => {
            let form = direct::with_fields(p[0] as Cpp, |r| r.mForm as usize).unwrap_or(0);
            direct::manager_call(direct::manager_of(form as Cpp), EeUiManagerCall::RedrawAll, 0, 0, 0);
        }
        EE_SCREENS_SEUN_OP_CLEAR_SELECTION => {
            crate::screens::editor_calls::sefm_call(editor(), EE_SCREENS_SEFM_CLEAR_SELECTION, 0, 0, core::ptr::null());
        }
        // SAFETY: the live panel and unit
        EE_SCREENS_SEUN_OP_SHOW_UNIT => unsafe {
            crate::screens::editor_tabsx::ee_screens_seup_show(p[0] as *mut c_void, p[1] as *mut c_void)
        },
        EE_SCREENS_SEUN_OP_TYPE_MODE => return Some(crate::screens::shells_unit::ee_screens_shell_unit_type_mode()),
        EE_SCREENS_SEUN_OP_LIST_TOP => {
            direct::list_call(p[0] as Cpp, ee_ui::listobj::EeUiListCall::SetScrollValue, 0, 0);
        }
        EE_SCREENS_SEUN_OP_CARGO_CLEAR => {
            shell_op(p[0], EE_SCREENS_SKOP_CARGO_CLEAR, 0);
        }
        EE_SCREENS_SEUN_OP_SELECTED_COUNT => {
            return Some(crate::screens::editor_calls::sefm_selected(editor(), -1) as i32);
        }
        EE_SCREENS_SEUN_OP_LIST_SORT => {
            shell_op(p[0], EE_SCREENS_SKOP_UL_SORT, i[0] as i64);
        }
        EE_SCREENS_SEUN_OP_LIST_EMPTY => {
            shell_op(p[0], EE_SCREENS_SKOP_UL_CLEAR, 0);
        }
        EE_SCREENS_SEUN_OP_LIST_ADD => {
            shell_op(p[0], EE_SCREENS_SKOP_UL_ADD, i[0] as i64);
        }
        EE_SCREENS_SEUN_OP_IN_VIEW => return Some(Ffi.view_contains(f[0], f[1]) as i32),
        // ---- the statements
        EE_SCREENS_SEUNX_BUTTON_TEXTURE => {
            slot(crate::screens::editor_calls::sefm_get(editor(), EE_SCREENS_SEFM_BUTTON_TEXTURE))
        }
        // SAFETY: a live GEBitmap (its Rust bitmap)
        EE_SCREENS_SEUNX_BITMAP_RUST => slot(unsafe { ee_render::ge::cppobj::counted::<c_void>(p[1]) } as usize),
        // SAFETY: as above
        EE_SCREENS_SEUNX_BITMAP_SCALE => unsafe {
            let b = ee_render::ge::cppobj::counted::<ee_render::ge::bmpobj::EeGeBitmap>(p[1]);
            ee_render::ge::bmpobj::ee_ge_bmp_set_xy_scale(b, f[0], f[1])
        },
        EE_SCREENS_SEUNX_RADIO_UP_CHECKED => {
            direct::button_call(o, B::RadioSetUpChecked, p[2] as isize, 0);
        }
        EE_SCREENS_SEUNX_RADIO_DOWN_CHECKED => {
            direct::button_call(o, B::RadioSetDownChecked, p[2] as isize, 0);
        }
        EE_SCREENS_SEUNX_RADIO_DOWN_UNCHECKED => {
            direct::button_call(o, B::RadioSetDownUnchecked, p[2] as isize, 0);
        }
        EE_SCREENS_SEUNX_RADIO_UP_UNCHECKED => {
            direct::button_call(o, B::RadioSetUpUnchecked, p[2] as isize, 0);
        }
        EE_SCREENS_SEUNX_RADIO_NO_FOCUS => {
            direct::button_call(o, B::SetFocusedBitmap, 0, 0);
        }
        EE_SCREENS_SEUNX_RADIO_DRAW_OFFSET => {
            direct::button_call_f(o, B::SetBitmapDrawOffset, 0, 0, &mut [0.0; 4]);
        }
        EE_SCREENS_SEUNX_RADIO_TRIGGER => {
            let up = ee_ui::ids::UIControlTriggerID::kControlTriggerButtonUp as isize;
            direct::control_call(o, EeUiControlCall::SetTrigger, up, p[2] as isize);
        }
        EE_SCREENS_SEUNX_RADIO_STRING_ID => fields(o, |r| r.mStringTableID = i[0] as c_ulong),
        EE_SCREENS_SEUNX_ROTATION_STRING => {
            fields(o, |r| r.mStringTableID = ee_base::string_ids::IDS_ROTATE as c_ulong)
        }
        EE_SCREENS_SEUNX_ADD_RADIO | EE_SCREENS_SEUNX_ADD_BUTTON => {
            direct::form_call(o, EeUiFormCall::AddControl, p[2] as isize, i[0] as c_ulong as isize);
        }
        EE_SCREENS_SEUNX_ADD_SELECT_UNITS | EE_SCREENS_SEUNX_ADD_COMMAND_UNITS => {
            direct::form_call(o, EeUiFormCall::AddControl, p[2] as isize, 0);
        }
        EE_SCREENS_SEUNX_BUTTON_OPAQUE => direct::control_set_bg(o, false, [1.0, 0.0, 0.0, 0.0]),
        EE_SCREENS_SEUNX_BUTTON_TEXT_WHITE => {
            text_fg(direct::button_call(o, B::Text, 0, 0).unwrap_or(0) as usize, [1.0; 3])
        }
        EE_SCREENS_SEUNX_BUTTON_TEXT_TRANSPARENT => {
            let t = direct::button_call(o, B::Text, 0, 0).unwrap_or(0) as usize;
            // SAFETY: the button's live text
            unsafe { ee_render::ge::smallobj::ee_ge_text_set_transparent(ge_text(t), true) }
        }
        EE_SCREENS_SEUNX_TEX_FRAME => texture_setup(p[1], 0),
        EE_SCREENS_SEUNX_TEX_ALPHA => texture_setup(p[1], 1),
        EE_SCREENS_SEUNX_TEX_COLOR => texture_setup(p[1], 2),
        EE_SCREENS_SEUNX_TEX_MIN => texture_setup(p[1], 3),
        EE_SCREENS_SEUNX_TEX_MAG => texture_setup(p[1], 4),
        EE_SCREENS_SEUNX_TEX_MIP => texture_setup(p[1], 5),
        EE_SCREENS_SEUNX_TEX_BIAS => texture_setup(p[1], 6),
        EE_SCREENS_SEUNX_TEX_WRAP => texture_setup(p[1], 7),
        EE_SCREENS_SEUNX_UPGRADE_PANEL => {
            let ids = p[2] as *mut c_ulong;
            // SAFETY: p2 the panel's two words (its id and index), p1 the form
            let panel =
                unsafe { crate::screens::editor_tabsx::ee_screens_seup_new(ids, ids.add(1), p[1] as *mut c_void) };
            slot(panel as usize)
        }
        EE_SCREENS_SEUNX_RELEASE_ACTION => Ffi.action_dereference(p[1]),
        EE_SCREENS_SEUNX_RELEASE_EVENT => Ffi.event_dereference(p[1]),
        // SAFETY: the live panel, freed once
        EE_SCREENS_SEUNX_DELETE_PANEL => unsafe {
            crate::screens::editor_tabsx::ee_screens_seup_free(p[1] as *mut c_void)
        },
        EE_SCREENS_SEUNX_CLEAR_GHOSTS => {
            crate::gamecpp::world::ee_gamecpp_world_clear_ghosts(crate::gamecpp::records::g_world() as *mut c_void)
        }
        EE_SCREENS_SEUNX_GAME_VIEW => crate::screens::cpp_direct::set_game_view(f[0], f[1], f[2], f[3]),
        EE_SCREENS_SEUNX_CLEAR_B529066 => set!(gB529066, false),
        EE_SCREENS_SEUNX_CLEAR_FOLLOWING => set!(gCameraFollowing, false),
        EE_SCREENS_SEUNX_CLEAR_B529068 => set!(gB529068, false),
        EE_SCREENS_SEUNX_MINIMAP => return Some(!get!(gMiniMap).is_null() as i32),
        EE_SCREENS_SEUNX_MINIMAP_REFRESH => crate::gamecpp::minimap::refresh_view(get!(gMiniMap)),
        EE_SCREENS_SEUNX_REDRAW_ALL => {
            direct::manager_call(ui_manager(), EeUiManagerCall::RedrawAll, 0, 0, 0);
        }
        EE_SCREENS_SEUNX_ALL_DIRTY => {
            let current = direct::manager_call(ui_manager(), EeUiManagerCall::CurrentForm, 0, 0, 0);
            direct::form_call(current as Cpp, EeUiFormCall::SetAllControlsDirty, 0, 0);
        }
        EE_SCREENS_SEUNX_ROTATION_ANGLE => {
            return Some(shell_op(p[1], EE_SCREENS_SKOP_ROTATION_ANGLE, 0) as u32 as i32);
        }
        EE_SCREENS_SEUNX_TYPE_AT => {
            return Some(shell_op(p[1], EE_SCREENS_SKOP_UL_TYPE_AT, i[0] as c_ulong as i64) as c_long as i32);
        }
        EE_SCREENS_SEUNX_L_PRESSED => return Some(Ffi.mouse_left_just_pressed() as i32),
        EE_SCREENS_SEUNX_L_RELEASED => return Some(Ffi.mouse_left_just_unpressed() as i32),
        EE_SCREENS_SEUNX_L_DOWN => return Some(Ffi.mouse_left_down() as i32),
        EE_SCREENS_SEUNX_R_PRESSED => return Some(Ffi.mouse_right_just_pressed() as i32),
        EE_SCREENS_SEUNX_R_RELEASED => return Some(Ffi.mouse_right_just_unpressed() as i32),
        EE_SCREENS_SEUNX_GET_UNIT => slot(Ffi.world_unit(i[0] as u32 as u64)),
        EE_SCREENS_SEUNX_PLAYER => slot(crate::gamecpp::records::g_player(i[0] as c_ulong as usize) as usize),
        _ => return crate::screens::editor_seunx_direct::seunx(op, p, i, f),
    }
    Some(0)
}

/// `new EESEERust(kind, object)`: a Rust event of `kind` on `object`, wrapped.
fn see_on(kind: u32, object: usize) -> usize {
    let e = crate::screens::editor_whole_ffi::ee_screens_see_new(kind, object as *mut c_void);
    // SAFETY: a new Rust event, owned by the wrapper made
    unsafe { sys::ee_screenscpp_see_wrap(e as *mut c_void) as usize }
}

/// The radio button's label (`GetTextLabel()`).
fn radio_label(radio: Cpp) -> Cpp {
    direct::button_call(radio, B::TextLabel, 0, 0).unwrap_or(0) as Cpp
}

/// The terrain tab's host ops and statements answered in Rust (were `ee_screenscpp_setnx` cases: p0 the control or
/// the made object's out slot, p1 the form, the object or a control, p2 a second one); None for the C++ host's.
pub(crate) fn setnx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_events::{EE_SCREENS_SEE_TERRAIN_COLOR, EE_SCREENS_SEE_TERRAIN_TYPE};
    use crate::screens::editor_setnx::*;
    use crate::screens::editor_terrain::*;
    // SAFETY: p0 the statement's out slot where named
    let slot = |v: usize| unsafe { *(p[0] as *mut usize) = v };
    let o = p[1] as Cpp;
    let selection_changed = ee_ui::ids::UIControlTriggerID::kControlTriggerSelectionChanged as isize;
    let add = |control: usize, group: isize| {
        direct::form_call(p[1] as Cpp, EeUiFormCall::AddControl, control as isize, group);
    };
    match op {
        // ---- the host ops (p0 the control)
        EE_SCREENS_SETN_OP_ADD => add(p[0], i[0] as c_ulong as isize),
        EE_SCREENS_SETN_OP_FIRE => {
            direct::control_call(p[0] as Cpp, EeUiControlCall::FireTrigger, selection_changed, 0);
        }
        EE_SCREENS_SETN_OP_DIRTY => set_dirty(p[0] as Cpp),
        // ---- the statements
        EE_SCREENS_SETNX_FONT_HEIGHT => {
            return Some(crate::screens::editor_hosts::font_height(get!(gSeplScreenFont)) as i32);
        }
        EE_SCREENS_SETNX_LABEL_BG => direct::control_set_bg(radio_label(o), false, [0.4, 0.0, 0.0, 0.0]),
        EE_SCREENS_SETNX_LABEL_TRANSPARENT => {
            let t = direct::label_call(radio_label(o), L::Text, 0, 0).unwrap_or(0) as usize;
            // SAFETY: the label's live text
            unsafe { ee_render::ge::smallobj::ee_ge_text_set_transparent(ge_text(t), true) }
        }
        EE_SCREENS_SETNX_LABEL_YELLOW => {
            text_fg(direct::label_call(radio_label(o), L::Text, 0, 0).unwrap_or(0) as usize, [f[0], f[1], f[2]])
        }
        EE_SCREENS_SETNX_RADIO_CONTROL
        | EE_SCREENS_SETNX_TYPE_CONTROL
        | EE_SCREENS_SETNX_COLOR_CONTROL
        | EE_SCREENS_SETNX_UIBITMAP_CONTROL => slot(p[1]),
        EE_SCREENS_SETNX_TYPE_EVENT => slot(see_on(EE_SCREENS_SEE_TERRAIN_TYPE, p[1])),
        EE_SCREENS_SETNX_COLOR_EVENT => slot(see_on(EE_SCREENS_SEE_TERRAIN_COLOR, p[1])),
        EE_SCREENS_SETNX_TYPE_TRIGGER | EE_SCREENS_SETNX_COLOR_TRIGGER => {
            direct::control_call(o, EeUiControlCall::SetTrigger, selection_changed, p[2] as isize);
        }
        EE_SCREENS_SETNX_EVENT_RELEASE => Ffi.event_dereference(p[1]),
        EE_SCREENS_SETNX_TYPE_BG | EE_SCREENS_SETNX_COLOR_BG => direct::control_set_bg(o, false, [0.4, 0.0, 0.0, 0.0]),
        EE_SCREENS_SETNX_TYPE_ADD
        | EE_SCREENS_SETNX_COLOR_ADD
        | EE_SCREENS_SETNX_ADD_CONTROL
        | EE_SCREENS_SETNX_UIBITMAP_ADD => add(p[2], 3),
        EE_SCREENS_SETNX_LOAD_PREVIEWS => crate::gamecpp::db_media::ee_gamecpp_db_terrain_previews(true),
        EE_SCREENS_SETNX_RELEASE_PREVIEWS => crate::gamecpp::db_media::ee_gamecpp_db_terrain_previews(false),
        EE_SCREENS_SETNX_PAINT_CENTERED => {
            use crate::screens::shells_paint::EE_SCREENS_SKOP_PAINT_SET_CENTERED;
            shell_op(p[1], EE_SCREENS_SKOP_PAINT_SET_CENTERED, (i[0] != 0) as i64);
        }
        _ => return None,
    }
    Some(0)
}

/// The map tab's statements answered in Rust (were `ee_screenscpp_sempx` cases: p0 the control, p1 the form; a made
/// or found object's handle into i0 and i1); None for the C++ host's.
pub(crate) fn sempx(op: u32, p: [usize; 3], i: &mut [i32; 4]) -> Option<i32> {
    use crate::screens::editor_tabsx::{
        EE_SCREENS_SEMPX_FILE_COMBO_HELP, EE_SCREENS_SEMPX_FONT_HEIGHT, EE_SCREENS_SEMPX_RADIO_LABEL,
    };
    match op {
        EE_SCREENS_SEMPX_FONT_HEIGHT => {
            Some(crate::screens::editor_hosts::font_height(get!(gSeplScreenFont)) as c_ulong as i32)
        }
        EE_SCREENS_SEMPX_RADIO_LABEL => Some(out(i, radio_label(p[0] as Cpp) as usize)),
        EE_SCREENS_SEMPX_FILE_COMBO_HELP => {
            let id = ee_base::string_ids::IDS_ELEVATION_FILE_TO_USE_WITH_BLANK as c_ulong;
            fields(p[0] as Cpp, |r| r.mStringTableID = id);
            Some(0)
        }
        _ => None,
    }
}

/// The shared maker's statements answered in Rust (were `ee_screenscpp_sepx` cases: p0 the control or the action, p1
/// a label, a control or an event; a made object's handle into i0 and i1); None for the C++ host's.
pub(crate) fn sepx(op: u32, p: [usize; 3], i: &mut [i32; 4]) -> Option<i32> {
    use crate::screens::editor_sepl::*;
    use crate::screens::editor_seplx::*;
    let c = p[0] as Cpp;
    match op {
        EE_SCREENS_SEPX_EVENT_START_EPOCH => {
            return Some(out(i, see_on(crate::screens::editor_events::EE_SCREENS_SEE_START_EPOCH, p[1])));
        }
        EE_SCREENS_SEPX_EVENT_DISPLAY_EPOCH => {
            let e = Ffi.screen_event_new(crate::screens::scenario_editor::EE_SCREENS_SE_DISPLAY_EPOCH);
            return Some(out(i, e));
        }
        EE_SCREENS_SEPX_EVENT_SCREEN => return Some(out(i, Ffi.screen_event_new(i[0] as u32))),
        EE_SCREENS_SEPX_SET_TRIGGER => {
            direct::control_call(c, EeUiControlCall::SetTrigger, i[0] as c_ulong as isize, p[1] as isize);
        }
        EE_SCREENS_SEPX_EVENT_RELEASE => Ffi.event_dereference(p[1]),
        EE_SCREENS_SEPX_POST_ACTION => crate::screens::actions_ffi::ee_screens_actions_post(p[0] as *mut c_void),
        EE_SCREENS_SEPX_ACTION_RELEASE => Ffi.action_dereference(p[0]),
        EE_SCREENS_SEPX_MINIMAP => return Some(!get!(gMiniMap).is_null() as i32),
        EE_SCREENS_SEPX_MINIMAP_REDRAW => crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(get!(gMiniMap)),
        EE_SCREENS_SEPX_FONT_HEIGHT => {
            let font = crate::screens::editor_shells::sepl_font(i[0] as u32);
            return Some(crate::screens::editor_hosts::font_height(font as *mut c_void) as i32);
        }
        EE_SCREENS_SEPX_SCREEN_FONT => return Some(out(i, get!(gSeplScreenFont) as usize)),
        EE_SCREENS_SEPX_SET_SCREEN_FONT => set!(gSeplScreenFont, p[0] as *mut c_void),
        EE_SCREENS_SEPX_BRUSH_SIZE => {
            return Some(shell_op(p[0], crate::screens::shells::EE_SCREENS_SKOP_BRUSH_SIZE, 0) as i32);
        }
        EE_SCREENS_SEPX_CIV_COUNT => return Some(ee_sim::tech::civ::ee_tech_civ_civilization_count() as i32),
        _ => return None,
    }
    Some(0)
}
