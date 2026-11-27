//! The UI thread's host calls Rust answers itself (LLE/UI lane, round 3): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= uit_direct::name` in game_cpp.rs. Each was a one-statement C++
//! shim of `EEUserInterface.cpp` whose statement was a chain of the toolkit's non-virtual forwarders
//! (`GetForm()->GetManager()->GetScreen()`, `gUIManager->Push(gUIManager->GetFormByID(id))`): every link one inward
//! call on a Rust object, which [`ee_ui::direct`] makes from the C++ pointer. The logic over `Cpp` and its tests on
//! the recording fake are unchanged; only the FFI implementation of these calls is.
//!
//! As the toolkit's direct calls do, an unknown or NULL object answers 0 (the C++ would have crashed).

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use core::ffi::{c_long, c_ulong};

use ee_ui::bgobj::EeUiBackgroundFields;
use ee_ui::direct::{self, Cpp, Kind};
use ee_ui::formobj::EeUiFormCall as F;
use ee_ui::managerobj::EeUiManagerCall as M;

fn ui(p: usize) -> Cpp {
    p as Cpp
}

/// The game's manager (`gUIManager`).
fn manager() -> Cpp {
    direct::manager_of(core::ptr::null_mut())
}

fn mgr(m: Cpp, call: M, a: isize) -> isize {
    direct::manager_call(m, call, a, 0, 0)
}

/// `gUIManager->GetFormByID(id)`.
fn form_by_id(id: u32) -> Cpp {
    direct::form_by_id(manager(), id as c_ulong)
}

/// The background's form (`GetForm()`), NULL for an unknown background.
fn bg_form(bg: usize) -> Cpp {
    let rec = direct::find(Kind::Background, ui(bg)) as *const EeUiBackgroundFields;
    if rec.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: the registry's record of a live background
    unsafe { (*rec).mForm }
}

/// The control's form (`GetForm()`), NULL for an unknown control.
fn ctl_form(c: usize) -> Cpp {
    direct::with_fields(ui(c), |r| r.mForm).unwrap_or(core::ptr::null_mut())
}

/// The form's mouse location (`GetMouseLocation()`: the address of the Rust form's point), (0, 0) for none.
fn form_mouse(form: Cpp) -> (f32, f32) {
    let p = direct::form_call(form, F::MouseLocation, 0, 0) as *const f32;
    if p.is_null() {
        return (0.0, 0.0);
    }
    // SAFETY: the Rust form's GE2DPoint (two floats), live with the form
    unsafe { (*p, *p.add(1)) }
}

// ---- the generic background's (ee_screens backgrounds_calls.rs)

/// `GetForm()->GetManager()->GetRasterizer()`.
pub(crate) fn gb_rasterizer(bg: usize) -> usize {
    mgr(direct::manager_of(bg_form(bg)), M::Rasterizer, 0) as usize
}
/// `GetForm()->GetManager()->GetScreen()`.
pub(crate) fn gb_screen(bg: usize) -> u32 {
    mgr(direct::manager_of(bg_form(bg)), M::Screen, 0) as c_ulong as u32
}
/// `(float)GetForm()->GetDesignedWidth()`.
pub(crate) fn gb_designed_width(bg: usize) -> f32 {
    direct::form_call(bg_form(bg), F::DesignedWidth, 0, 0) as c_ulong as f32
}
/// `(float)GetForm()->GetDesignedHeight()`.
pub(crate) fn gb_designed_height(bg: usize) -> f32 {
    direct::form_call(bg_form(bg), F::DesignedHeight, 0, 0) as c_ulong as f32
}

// ---- a control's form

/// `GetForm()->UpdateHelpString()` (the improvement button's, the portrait's).
fn update_help(c: usize) {
    direct::form_call(ctl_form(c), F::UpdateHelpString, 0, 0);
}
pub(crate) fn upb_update_help(button: usize) {
    update_help(button)
}
pub(crate) fn pt_update_help(p: usize) {
    update_help(p)
}
/// The mini map's `GetForm()->GetMouseLocation().GetX()`.
pub(crate) fn mm_form_mouse_x(map: usize) -> f32 {
    form_mouse(ctl_form(map)).0
}
pub(crate) fn mm_form_mouse_y(map: usize) -> f32 {
    form_mouse(ctl_form(map)).1
}
/// `GetForm()->GetControlById(id)`.
pub(crate) fn sh_form_control(control: usize, id: i64) -> usize {
    direct::form_call(ctl_form(control), F::ControlById, id as c_ulong as isize, 0) as usize
}

// ---- the forms and managers

pub(crate) fn um_current_form(manager: usize) -> usize {
    mgr(ui(manager), M::CurrentForm, 0) as usize
}
pub(crate) fn um_form_by_id(manager: usize, id: u32) -> usize {
    direct::form_by_id(ui(manager), id as c_ulong) as usize
}
pub(crate) fn form_keyboard_captured(form: usize) -> bool {
    direct::form_call(ui(form), F::KeyboardCaptured, 0, 0) != 0
}
pub(crate) fn form_manager(form: usize) -> usize {
    direct::form_call(ui(form), F::Manager, 0, 0) as usize
}

// ---- gUIManager's

pub(crate) fn mm_redraw_all() {
    mgr(manager(), M::RedrawAll, 0);
}
pub(crate) fn manager_lock_for_copy() {
    mgr(manager(), M::LockForCopy, 0);
}
pub(crate) fn manager_unlock_for_copy() {
    mgr(manager(), M::LockForCopy, 1);
}
/// `IsFormVisible(GetFormByID(id))`.
pub(crate) fn manager_form_visible(form: u32) -> bool {
    mgr(manager(), M::IsFormVisible, form_by_id(form) as isize) != 0
}
/// `GetFormByID(id)->SetFormOpenEvent(event)` (the Rust form's event 0).
pub(crate) fn manager_form_set_open_event(form: u32, event: usize) {
    direct::form_call(form_by_id(form), F::SetEvent, 0, event as isize);
}
/// `GetFormByID(id)->SetFormCloseEvent(event)` (the Rust form's event 1).
pub(crate) fn manager_form_set_close_event(form: u32, event: usize) {
    direct::form_call(form_by_id(form), F::SetEvent, 1, event as isize);
}
pub(crate) fn manager_pop_to(form: u32) {
    mgr(manager(), M::PopTo, form_by_id(form) as isize);
}
pub(crate) fn manager_push(form: u32) {
    mgr(manager(), M::Push, form_by_id(form) as isize);
}
pub(crate) fn manager_form(form: u32) -> usize {
    form_by_id(form) as usize
}

// ---- the game classes' Rust records (hud_fields.rs and the others: each class's second base, at the offset C++
// gives it: `ee_screenscpp_rec_offset`)

/// The records' kinds: `ee_screenscpp_rec_offset`'s switch.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Rec {
    Background = 0,
    Portrait = 1,
    MiniMap = 2,
    Upgrade = 3,
    Attribute = 4,
    StatusBar = 5,
    StatusButton = 6,
    StatusButtonObjects = 7,
    UiManager = 8,
    MainForm = 9,
    MainFormObjects = 10,
    Action = 11,
    CommandUnits = 12,
    UserInterface = 13,
}

extern "C" {
    fn ee_screenscpp_rec_offset(kind: u32) -> isize;
}

/// The record `T` of kind `kind` in the C++ object `o` (a pointer to the class `ee_screenscpp_rec_offset` names).
fn rec<T>(o: usize, kind: Rec) -> *mut T {
    // SAFETY: a plain C++ function of a constant answer
    (o as isize + unsafe { ee_screenscpp_rec_offset(kind as u32) }) as *mut T
}

/// `o`'s record of kind `$kind` read or written: `$e` over `r`.
macro_rules! with_rec {
    ($o:expr, $kind:ident, $t:ty, |$r:ident| $e:expr) => {{
        // SAFETY: the shim's contract: `o` a live object of the kind's class, whose record is at the offset
        let $r: &mut $t = unsafe { &mut *rec::<$t>($o, Rec::$kind) };
        $e
    }};
}

use crate::screens::hud_fields::{
    EeScreensAttributeFields as AttF, EeScreensBackgroundFields as BgF, EeScreensMiniMapFields as MmF,
    EeScreensPortraitFields as PtF, EeScreensStatusBarFields as SbaF, EeScreensStatusButtonObjects as SboF,
    EeScreensUpgradeFields as UpF,
};
use crate::screens::main_form_fields::EeScreensStatusButtonFields as SbbF;
use crate::screens::ui_objects::EeScreensUiManagerFields as UmF;

pub(crate) fn gb_set_opacity(bg: usize, opacity: f32) {
    with_rec!(bg, Background, BgF, |r| r.mOpacity = opacity)
}
pub(crate) fn gb_set_flags(bg: usize, flags: u32) {
    with_rec!(bg, Background, BgF, |r| r.mFrameFlags = flags as c_ulong)
}
pub(crate) fn gb_set_scale_x(bg: usize, scale: f32) {
    with_rec!(bg, Background, BgF, |r| r.mScaleX = scale)
}
pub(crate) fn gb_set_scale_y(bg: usize, scale: f32) {
    with_rec!(bg, Background, BgF, |r| r.mScaleY = scale)
}
pub(crate) fn gb_opacity(bg: usize) -> f32 {
    with_rec!(bg, Background, BgF, |r| r.mOpacity)
}

pub(crate) fn pt_level(p: usize) -> u64 {
    with_rec!(p, Portrait, PtF, |r| r.mLevel as u64)
}
pub(crate) fn pt_first_bar(p: usize) -> bool {
    with_rec!(p, Portrait, PtF, |r| r.mShowFirstBar)
}
pub(crate) fn pt_second_bar(p: usize) -> bool {
    with_rec!(p, Portrait, PtF, |r| r.mShowSecondBar)
}
pub(crate) fn pt_set_level(p: usize, v: u64) {
    with_rec!(p, Portrait, PtF, |r| r.mLevel = v as c_ulong)
}
pub(crate) fn pt_set_first_bar(p: usize, v: bool) {
    with_rec!(p, Portrait, PtF, |r| r.mShowFirstBar = v)
}
pub(crate) fn pt_set_second_bar(p: usize, v: bool) {
    with_rec!(p, Portrait, PtF, |r| r.mShowSecondBar = v)
}
pub(crate) fn pt_set_show_level(p: usize, v: bool) {
    with_rec!(p, Portrait, PtF, |r| r.mShowLevel = v)
}

/// The attribute's queued count (its improvement button's).
pub(crate) fn att_queued(attr: usize) -> i64 {
    with_rec!(attr, Upgrade, UpF, |r| r.mNumQueued as i64)
}
pub(crate) fn att_set_show(attr: usize, show: bool) {
    with_rec!(attr, Attribute, AttF, |r| r.mShowLevel = show)
}
pub(crate) fn att_show(attr: usize) -> bool {
    with_rec!(attr, Attribute, AttF, |r| r.mShowLevel)
}

pub(crate) fn sba_set_pressed(bar: usize, pressed: bool) {
    with_rec!(bar, StatusBar, SbaF, |r| r.mPressed = pressed)
}
pub(crate) fn sba_set_show_count(bar: usize, show: bool) {
    with_rec!(bar, StatusBar, SbaF, |r| r.mShowCount = show)
}
/// The status bar's queued count (its improvement button's).
pub(crate) fn sba_queued(bar: usize) -> i64 {
    with_rec!(bar, Upgrade, UpF, |r| r.mNumQueued as i64)
}
pub(crate) fn sba_copy_enabled(bar: usize) {
    with_rec!(bar, StatusBar, SbaF, |r| r.mCopiedEnabled = r.mEnabled)
}
pub(crate) fn sba_copied_enabled(bar: usize) -> bool {
    with_rec!(bar, StatusBar, SbaF, |r| r.mCopiedEnabled)
}
pub(crate) fn sba_show_count(bar: usize) -> bool {
    with_rec!(bar, StatusBar, SbaF, |r| r.mShowCount)
}

pub(crate) fn sbt_object_clear(button: usize) {
    with_rec!(button, StatusButtonObjects, SboF, |r| r.mButtonObject = core::ptr::null_mut())
}
pub(crate) fn sbt_set_button(button: usize, index: u32) {
    with_rec!(button, StatusButton, SbbF, |r| r.mButton = index as c_ulong)
}
pub(crate) fn sbt_set_unit_id(button: usize, id: u32) {
    with_rec!(button, StatusButton, SbbF, |r| r.mUnitID = id as c_ulong)
}
pub(crate) fn sbt_draw_icon(button: usize) -> bool {
    with_rec!(button, StatusButton, SbbF, |r| r.mDrawIcon)
}
pub(crate) fn sbt_available(button: usize) -> bool {
    with_rec!(button, StatusButton, SbbF, |r| r.mAvailable)
}
pub(crate) fn sbt_show_count(button: usize) -> bool {
    with_rec!(button, StatusButton, SbbF, |r| r.mShowCount)
}
pub(crate) fn sbm_is_command(button: usize) -> bool {
    with_rec!(button, StatusButton, SbbF, |r| r.mIsCommand)
}

pub(crate) fn mm_set_show_flare(map: usize, show: bool) {
    with_rec!(map, MiniMap, MmF, |r| r.mShowFlare = show)
}
pub(crate) fn mm_set_flare_blink(map: usize, blink: bool) {
    with_rec!(map, MiniMap, MmF, |r| r.mFlareBlink = blink)
}
pub(crate) fn mm_show_flare(map: usize) -> bool {
    with_rec!(map, MiniMap, MmF, |r| r.mShowFlare)
}
pub(crate) fn mm_flare_blink(map: usize) -> bool {
    with_rec!(map, MiniMap, MmF, |r| r.mFlareBlink)
}

pub(crate) fn um_clear_u138(manager: usize) {
    with_rec!(manager, UiManager, UmF, |r| r.mU138 = 0)
}
pub(crate) fn um_set_in_editor(manager: usize) {
    with_rec!(manager, UiManager, UmF, |r| r.mInScenarioEditor = true)
}
pub(crate) fn um_in_editor(manager: usize) -> bool {
    with_rec!(manager, UiManager, UmF, |r| r.mInScenarioEditor)
}
pub(crate) fn um_clear_editor(manager: usize) {
    with_rec!(manager, UiManager, UmF, |r| r.mScenarioEditorForm = core::ptr::null_mut())
}

// ---- the improvement button's members, through its call record (`UPB(call)`), its pointer (`UPBB(button)`) or
// the status box's control (`SBX(call, ctl)`); the status bar's (an improvement button: its first base)

use crate::screens::hud_fields::{EeScreensStatusBoxCallObjects as BoxCall, EeScreensUpgradeCallObjects as UpCall};
use crate::screens::main_form_fields::EeScreensStatusBoxFields as BoxF;

/// The call record's button (`UPB(call)`: `EEUIBUpgradeCall::mButton`; the pointers are the record's first base).
fn up_button(call: usize) -> usize {
    // SAFETY: the shim's contract: a live EEUIBUpgradeCall
    unsafe { (*(call as *const UpCall)).mButton as usize }
}

/// The status box's control `ctl` (`SBX(call, ctl)`: `GetBoxControl` on the call record's box; the box is its
/// record, at offset 0), 0 for none (the C++ would have crashed).
fn box_control(call: usize, ctl: i64) -> usize {
    // SAFETY: the shim's contract: a live EEUIFMGStatusBoxCall (its pointers first) of a live box or NULL
    unsafe {
        let b = (*(call as *const BoxCall)).mBox as *const BoxF;
        if b.is_null() {
            0
        } else {
            (*b).control(ctl) as usize
        }
    }
}

pub(crate) fn up_attribute(call: usize) -> i64 {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mAttribute as i64)
}
pub(crate) fn up_set_attribute(call: usize, value: i64) {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mAttribute = value as c_long)
}
pub(crate) fn up_level(call: usize) -> i64 {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mLevel as i64)
}
pub(crate) fn up_set_level(call: usize, value: i64) {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mLevel = value as c_long)
}
/// `(int64_t)(long)mLastMessageTime`.
pub(crate) fn up_last_message(call: usize) -> i64 {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mLastMessageTime as c_long as i64)
}
/// `mLastMessageTime = (unsigned long)(long)value`.
pub(crate) fn up_set_last_message(call: usize, value: i64) {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mLastMessageTime = value as c_long as c_ulong)
}
pub(crate) fn up_editor(call: usize) -> bool {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mScenarioEditor)
}
pub(crate) fn up_disabled(call: usize) -> bool {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mDisabled)
}
pub(crate) fn up_set_disabled(call: usize, value: bool) {
    with_rec!(up_button(call), Upgrade, UpF, |r| r.mDisabled = value)
}
pub(crate) fn up_bar_enabled(call: usize) -> bool {
    with_rec!(up_button(call), StatusBar, SbaF, |r| r.mEnabled)
}
pub(crate) fn up_bar_pressed(call: usize) -> bool {
    with_rec!(up_button(call), StatusBar, SbaF, |r| r.mPressed)
}
/// The upgrade op's `mPressed = a != 0` (`b` unread).
pub(crate) fn upx_bar_set_pressed(call: usize, a: i64, _b: i64) {
    with_rec!(up_button(call), StatusBar, SbaF, |r| r.mPressed = a != 0)
}

pub(crate) fn upb_set_num_queued(button: usize, value: i64) {
    with_rec!(button, Upgrade, UpF, |r| r.mNumQueued = value as c_long)
}
pub(crate) fn upb_set_level(button: usize, value: i64) {
    with_rec!(button, Upgrade, UpF, |r| r.mLevel = value as c_long)
}
pub(crate) fn upb_set_last_message(button: usize, value: u64) {
    with_rec!(button, Upgrade, UpF, |r| r.mLastMessageTime = value as c_ulong)
}
pub(crate) fn upb_set_cost_label(button: usize, label: usize) {
    with_rec!(button, Upgrade, UpF, |r| r.mCostLabel = label as *mut core::ffi::c_void)
}
pub(crate) fn upb_set_disabled(button: usize, value: bool) {
    with_rec!(button, Upgrade, UpF, |r| r.mDisabled = value)
}

pub(crate) fn sb_upgrade_queued(call: usize, ctl: i64) -> i64 {
    match box_control(call, ctl) {
        0 => 0,
        c => with_rec!(c, Upgrade, UpF, |r| r.mNumQueued as i64),
    }
}
pub(crate) fn sb_upgrade_set_queued(call: usize, ctl: i64, count: i64) {
    match box_control(call, ctl) {
        0 => {}
        c => with_rec!(c, Upgrade, UpF, |r| r.mNumQueued = count as c_long),
    }
}
pub(crate) fn sb_upgrade_attribute(call: usize, ctl: i64) -> i64 {
    match box_control(call, ctl) {
        0 => 0,
        c => with_rec!(c, Upgrade, UpF, |r| r.mAttribute as i64),
    }
}
pub(crate) fn sb_upgrade_set_attribute(call: usize, ctl: i64, value: i64) {
    match box_control(call, ctl) {
        0 => {}
        c => with_rec!(c, Upgrade, UpF, |r| r.mAttribute = value as c_long),
    }
}
pub(crate) fn sb_upgrade_cost_label_clear(call: usize, ctl: i64) {
    match box_control(call, ctl) {
        0 => {}
        c => with_rec!(c, Upgrade, UpF, |r| r.mCostLabel = core::ptr::null_mut()),
    }
}
pub(crate) fn sb_bar_enabled(call: usize, ctl: i64, enabled: bool) {
    match box_control(call, ctl) {
        0 => {}
        c => with_rec!(c, StatusBar, SbaF, |r| r.mEnabled = enabled),
    }
}

// ---- the status button's members (through the form call record's button, `SBRB(rec)`, or its pointer)

use crate::screens::hud_direct::EeScreensFormCallObjects as FormCall;

/// The main game form call record's pointers (`R(rec)`: an `EEUIFMGFormCall`, whose first base they are).
fn form_call(rec: usize) -> *mut FormCall {
    rec as *mut FormCall
}

/// `SBRB(rec)`: the call record's status button.
fn call_button(rec: usize) -> usize {
    // SAFETY: the shim's contract: a live call record
    unsafe { (*form_call(rec)).mButton as usize }
}

pub(crate) fn sbt_is_command(rec: usize) -> bool {
    with_rec!(call_button(rec), StatusButton, SbbF, |r| r.mIsCommand)
}
pub(crate) fn sbt_set_draw_icon(rec: usize, draw: bool) {
    with_rec!(call_button(rec), StatusButton, SbbF, |r| r.mDrawIcon = draw)
}
pub(crate) fn sbt_set_count(button: usize, count: i64) {
    with_rec!(button, StatusButton, SbbF, |r| r.mCount = count as c_long)
}
pub(crate) fn sbt_set_command(button: usize, command: bool) {
    with_rec!(button, StatusButton, SbbF, |r| r.mIsCommand = command)
}
pub(crate) fn sbt_set_technology(button: usize, technology: i64) {
    with_rec!(button, StatusButton, SbbF, |r| r.mTechnology = technology as c_long)
}
pub(crate) fn sbt_set_unit_type(button: usize, kind: u32) {
    with_rec!(button, StatusButton, SbbF, |r| r.mUnitType = kind as c_ulong)
}

// ---- the main game form's (`R(rec)->mForm`, an `EEUIFMainGame*`), its call record's, its actions' (`EEARust`'s
// record), the mini map's action's, the right-drag command's, the user interface's, the status box call's

use crate::screens::game_actions::EeScreensGaFields as GaF;
use crate::screens::hud_fields::EeScreensCommandUnitsObjects as CuO;
use crate::screens::main_form_fields::{EeScreensMainFormFields as MfF, EeScreensMainFormObjects as MfO};
use crate::screens::ui_objects::EeScreensUserInterfaceFields as UiF;

/// `R(rec)->mForm`.
fn call_form(rec: usize) -> usize {
    // SAFETY: the shim's contract: a live call record
    unsafe { (*form_call(rec)).mForm as usize }
}

pub(crate) fn mf_current_group(rec: usize) -> u32 {
    with_rec!(call_form(rec), MainForm, MfF, |r| r.mCurrentGroup as u32)
}
pub(crate) fn mff_strings_changed(form: usize) {
    with_rec!(form, MainForm, MfF, |r| r.mStringsChanged = true)
}
pub(crate) fn mf_picked_clear(rec: usize) {
    // SAFETY: the shim's contract: a live call record
    unsafe { (*form_call(rec)).mPicked = core::ptr::null_mut() }
}
pub(crate) fn mf_caster_clear(rec: usize) {
    // SAFETY: as above
    unsafe { (*form_call(rec)).mCaster = core::ptr::null_mut() }
}
/// `MF(rec)->mBuild`'s technology (an `EEABuild`: its `EEARust` record's).
pub(crate) fn mf_build_tech(rec: usize) -> i64 {
    let build = with_rec!(call_form(rec), MainFormObjects, MfO, |r| r.mBuild as usize);
    with_rec!(build, Action, GaF, |r| r.mTechnology as i64)
}
/// The mini map's action's mode (`(long)mode`, kept in the record's `int32_t`).
pub(crate) fn mm_action_mode(map: usize, mode: i64) {
    let action = with_rec!(map, MiniMap, MmF, |r| r.mAction as usize);
    with_rec!(action, Action, GaF, |r| r.mMode = mode as c_long as i32)
}
pub(crate) fn mm_action_modifiers(map: usize, modifiers: u32) {
    let action = with_rec!(map, MiniMap, MmF, |r| r.mAction as usize);
    with_rec!(action, Action, GaF, |r| r.mModifiers = modifiers)
}
pub(crate) fn quick_save_set_load(action: usize) {
    with_rec!(action, Action, GaF, |r| r.mIsLoad = true)
}
pub(crate) fn cu_set_listener(cu: usize, listener: usize) {
    with_rec!(cu, CommandUnits, CuO, |r| r.mListener = listener as *mut core::ffi::c_void)
}
pub(crate) fn cu_set_texture(cu: usize, texture: usize) {
    with_rec!(cu, CommandUnits, CuO, |r| r.mTexture = texture as *mut core::ffi::c_void)
}
pub(crate) fn uim_icon_bar_posted_clear(ui: usize) {
    with_rec!(ui, UserInterface, UiF, |r| r.mIconBarUpdatePosted = false)
}
/// `SBC(call).mTextures[index] = texture` (an index past the four: nothing).
pub(crate) fn sb_set_texture(call: usize, index: i64, texture: usize) {
    // SAFETY: the shim's contract: a live EEUIFMGStatusBoxCall (its pointers first)
    let c = unsafe { &mut *(call as *mut BoxCall) };
    if let Some(slot) = usize::try_from(index).ok().and_then(|i| c.mTextures.get_mut(i)) {
        *slot = texture as *mut core::ffi::c_void;
    }
}
/// The status box call's unit (`(int64_t)mUnit`).
pub(crate) fn status_box_unit(call: *mut core::ffi::c_void) -> i64 {
    // SAFETY: the shim's contract: a live EEUIFMGStatusBoxCall
    unsafe { (*(call as *const BoxCall)).mUnit as i64 }
}
/// The status box call's box has its third and fourth bars (`mCA8`, `mCAC` bound).
pub(crate) fn status_box_two_bars(call: *mut core::ffi::c_void) -> bool {
    // SAFETY: the shim's contract: a live EEUIFMGStatusBoxCall of a live box (the box is its record)
    unsafe {
        let b = (*(call as *const BoxCall)).mBox as *const BoxF;
        !(*b).mCA8.is_null() && !(*b).mCAC.is_null()
    }
}

// ---- the engine's subsystems' records (gGraphics', gMouse', gPhysics': each class's plain members, a base the
// RTS class's shim `ee_rts*cpp_fields` upcasts to; the globals are Rust's, gamecpp globals.rs)

use crate::rts::graphics::EeRtsGraphicsFields;
use crate::rts::mouse::EeRtsMouseFields;
use crate::rts::physics::EeRtsPhysicsFields;

/// cbindgen:ignore
mod rts_sys {
    use super::{EeRtsGraphicsFields, EeRtsMouseFields, EeRtsPhysicsFields};
    extern "C" {
        pub fn ee_rtsgcpp_fields(graphics: usize) -> *mut EeRtsGraphicsFields;
        pub fn ee_rtsmcpp_fields(mouse: usize) -> *mut EeRtsMouseFields;
        pub fn ee_rtsphyscpp_fields(physics: usize) -> *mut EeRtsPhysicsFields;
    }
}
use rts_sys::{ee_rtsgcpp_fields, ee_rtsmcpp_fields, ee_rtsphyscpp_fields};

/// `gGraphics->mIsPaused`, read afresh (the graphics thread writes it; ResumeGraphics polls it).
fn graphics_paused() -> bool {
    // SAFETY: the game's graphics object (the UI thread's calls run while it lives); the member is its record's
    unsafe {
        let g = *core::ptr::addr_of!(crate::gamecpp::globals::gGraphics) as usize;
        let f = ee_rtsgcpp_fields(g);
        core::ptr::read_volatile(core::ptr::addr_of!((*f).mIsPaused) as *const u8) != 0
    }
}

/// `gMouse`'s record `f` over `e`.
fn with_mouse<R>(e: impl FnOnce(&mut EeRtsMouseFields) -> R) -> R {
    // SAFETY: the game's mouse (alive while the UI runs); its record
    unsafe {
        let m = *core::ptr::addr_of!(crate::gamecpp::globals::gMouse) as usize;
        e(&mut *ee_rtsmcpp_fields(m))
    }
}

pub(crate) fn ug_graphics_paused() -> bool {
    graphics_paused()
}
pub(crate) fn uim_gfx_paused() -> bool {
    graphics_paused()
}
pub(crate) fn gfx_paused() -> bool {
    graphics_paused()
}
/// ResumeGraphics' poll (ui_objects_ffi.rs).
pub(crate) fn ui_graphics_paused() -> bool {
    graphics_paused()
}
/// `gMouse->mPointer = kind` (the cursor's, cursor_ffi.rs).
pub(crate) fn cur_set_pointer(kind: i32) {
    with_mouse(|m| m.mPointer = kind as c_long)
}
pub(crate) fn mouse_shift_off() {
    with_mouse(|m| m.mShiftMode = false)
}
pub(crate) fn mouse_set_pointer(pointer: i32) {
    with_mouse(|m| m.mPointer = pointer as c_long)
}
pub(crate) fn mm_pointer_clear() {
    with_mouse(|m| m.mPointer = 0)
}
pub(crate) fn mm_pointer() -> i64 {
    with_mouse(|m| m.mPointer as i64)
}
/// `gPhysics->mTimerRunning` (volatile: the simulation thread writes it).
pub(crate) fn ug_timer_running() -> bool {
    // SAFETY: the game's physics object; its record's member
    unsafe {
        let p = *core::ptr::addr_of!(crate::gamecpp::globals::gPhysics) as usize;
        let f = ee_rtsphyscpp_fields(p);
        core::ptr::read_volatile(core::ptr::addr_of!((*f).mTimerRunning) as *const u8) != 0
    }
}
