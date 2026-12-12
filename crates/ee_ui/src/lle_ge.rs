// Window, text and audio operations for the remaining input forms.

use core::ffi::c_void;

use crate::controlobj::EeUiControlFields;
use crate::direct::{self, Cpp};
use crate::formobj::EeUiFormCall as F;
use crate::managerobj::EeUiManagerCall as M;
use ee_render::ge::cppobj::{plain, str_text};
use ee_render::ge::rastobj::{ee_ge_rast_screen, EeGeRastScreen};
use ee_render::ge::smallobj::{ee_ge_win_origin, ee_ge_win_size};

fn mgr_call(m: usize, call: M) -> isize {
    direct::manager_call(m as Cpp, call, 0, 0, 0)
}
/// `form->GetManager()`.
fn form_mgr(form: usize) -> usize {
    direct::form_call(form as Cpp, F::Manager, 0, 0) as usize
}
/// `control->GetForm()->GetManager()`.
fn ctl_mgr(control: usize) -> usize {
    form_mgr(direct::with_fields(control as Cpp, |r: &mut EeUiControlFields| r.mForm as usize).unwrap_or(0))
}
/// `m->GetScreen()`.
fn screen(m: usize) -> u32 {
    mgr_call(m, M::Screen) as u32
}
/// The rasterizer's record of the manager's screen (`m->GetRasterizer()`'s `ee_ge_rast_screen`).
unsafe fn rast_screen(m: usize) -> *mut EeGeRastScreen {
    // SAFETY: the manager's live rasterizer (its Rust object is the C++ object's first member)
    unsafe { ee_ge_rast_screen(plain(mgr_call(m, M::Rasterizer) as usize), screen(m)) }
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`'s size.
unsafe fn window_size(m: usize, height: bool) -> isize {
    // SAFETY: the screen's live window
    unsafe { ee_ge_win_size(plain((*rast_screen(m)).window as usize), height) as isize }
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`.
pub(crate) fn mgr_window(m: usize) -> usize {
    // SAFETY: the manager's rasterizer
    unsafe { (*rast_screen(m)).window as usize }
}
/// `w->GetClientOrigin().GetX()`.
pub(crate) fn window_origin_x(w: usize) -> f32 {
    // SAFETY: a live GEWindow
    unsafe { (*ee_ge_win_origin(plain(w))).x }
}
/// `w->GetClientOrigin().GetY()`.
pub(crate) fn window_origin_y(w: usize) -> f32 {
    // SAFETY: a live GEWindow
    unsafe { (*ee_ge_win_origin(plain(w))).y }
}
pub(crate) fn window_width(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), false) as u32 }
}
pub(crate) fn window_height(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), true) as u32 }
}
// ---- the host ops (lle_hosts_tables.rs `x`): o the host's object, a..d its numbers, f its floats

macro_rules! ops {
    ($( $(#[$m:meta])* $name:ident => |$o:ident, $a:ident, $b:ident, $c:ident, $d:ident, $f:ident| $e:expr; )*) => {$(
        $(#[$m])*
        #[allow(unused_variables, unused_unsafe, clippy::unnecessary_cast)]
        pub(crate) fn $name($o: *mut c_void, $a: isize, $b: isize, $c: isize, $d: isize, $f: &mut [f32]) -> isize {
            // SAFETY: the host contract
            unsafe { $e }
        }
    )*};
}

ops! {
    /// The window's size of the form `o`'s manager.
    form_window_width => |o, a, b, c, d, f| window_size(form_mgr(o as usize), false);
    form_window_height => |o, a, b, c, d, f| window_size(form_mgr(o as usize), true);
}

// ---- the hot keys' events (typed shims)

use crate::hotkey::HotKeyEvent;

fn hot_key_set(key: usize, which: HotKeyEvent, event: usize) {
    if let Some(k) = direct::hotkey(key as Cpp) {
        k.set_event(which, event);
    }
}
/// `key->SetJustPressedEvent(event)`.
pub(crate) fn hot_key_set_just_pressed(key: usize, event: usize) {
    hot_key_set(key, HotKeyEvent::JustPressed, event)
}
/// `key->SetPressedEvent(event)`.
pub(crate) fn hot_key_set_pressed(key: usize, event: usize) {
    hot_key_set(key, HotKeyEvent::Pressed, event)
}
/// `key->SetJustUnpressedEvent(event)`.
pub(crate) fn hot_key_set_just_unpressed(key: usize, event: usize) {
    hot_key_set(key, HotKeyEvent::JustUnpressed, event)
}
/// `key->SetDoublePressedEvent(event)`.
pub(crate) fn hot_key_set_double_pressed(key: usize, event: usize) {
    hot_key_set(key, HotKeyEvent::DoublePressed, event)
}
ops! {
    /// `((UIEntity*)a)->GetType() == kControlTypeButton` (the entity's type is its first member).
    group_is_button => |o, a, b, c, d, f| (*(a as *const u32) == crate::ids::UIControlType::kControlTypeButton as u32) as isize;
    /// `((UIControl*)a)->UIEntity::GetType()`.
    form_ctl_entity_type => |o, a, b, c, d, f| *(a as *const u32) as isize;
    /// `theForm->GetManager()->GetStringTable()->GetString(b, *(UWideString*)a)` (o the control).
    ctl_help_string => |o, a, b, c, d, f| { super::own::mgr_string(0, b as u32 as u32, a as usize); 0 };
}

// ---- Batch A: remaining toolkit C++ shims moved to Rust (User Interface.cpp) ----

/// `EeSoundWide`: preserves all-ones sentinel values (`-1`, `-2`) on LP64.
fn sound_wide(v: u32) -> u32 {
    if v >= 0xffff_fffe {
        v as i32 as u32
    } else {
        v
    }
}

/// `m->GetSoundManager()`.
fn mgr_sound(m: usize) -> *mut c_void {
    mgr_call(m, M::SoundManager) as *mut c_void
}

thread_local! {
    /// `sUIFormHelpString`: the UI thread's shared help string.
    static HELP_STRING: core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>> =
        const { core::cell::RefCell::new(None) };
    /// `sUIManagerKey`: the UI thread's translated key character.
    static MANAGER_KEY: core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>> =
        const { core::cell::RefCell::new(None) };
}

fn with_tl_wstr<R>(
    cell: &'static std::thread::LocalKey<core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>>>,
    f: impl FnOnce(&mut ee_base::ustring::EeUWideStringObj) -> R,
) -> R {
    cell.with(|c| {
        let mut guard = c.borrow_mut();
        let obj = guard
            .get_or_insert_with(|| ee_base::ustring::EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() });
        f(obj)
    })
}

// ---- Typed shims moved to `lle_cpp.rs` `rust:` ----

pub(crate) fn key_copy(key: usize) {
    with_tl_wstr(&MANAGER_KEY, |s| {
        // SAFETY: live record and C string
        unsafe { ee_base::ustring::ee_uwstring_copy_text(s.rec, key as *const core::ffi::c_char, 1) };
    });
}

pub(crate) fn form_translated_key(form: usize, repeat: i32) -> i32 {
    let text = with_tl_wstr(&MANAGER_KEY, |s| {
        // SAFETY: live record
        unsafe { ee_base::ustring::ee_uwstring_text(s.rec) }
    });
    // SAFETY: live form and NUL-terminated text
    unsafe {
        crate::formobj::ee_ui_form_virtual(
            form as *mut c_void,
            crate::formobj::EeUiFormSlot::UpdateTranslatedKey,
            text as isize,
            repeat as i16 as isize,
            core::ptr::null_mut(),
        ) as i32
    }
}

pub(crate) fn form_help_clear() {
    with_tl_wstr(&HELP_STRING, |s| {
        // SAFETY: live record
        unsafe { ee_base::ustring::ee_uwstring_assign_text(s.rec, c"".as_ptr()) };
    });
}

/// Deliver the current virtual GetHelpString result before the UI thread reuses it.
pub(crate) fn publish_help(sink: fn(&[u8], u32), delay_ms: u32) {
    with_tl_wstr(&HELP_STRING, |s| sink(s.bytes(), delay_ms));
}

pub(crate) fn control_help_string(control: usize) -> bool {
    // the virtual call (`CTL(control)->GetHelpString(sUIFormHelpString)`), not `UIControl`'s base body
    with_tl_wstr(&HELP_STRING, |s| crate::ctlslots::help_string(control as Cpp, s as *mut _ as isize))
}

pub(crate) fn event_initialize(event: usize) {
    // SAFETY: live UIEvent
    unsafe {
        crate::eventobj::ee_ui_event_call(
            crate::eventobj::fields_of(event as *mut c_void),
            None, // No event overrides the initializer or finalizer. A missing host returns kErrorOK.
            crate::eventobj::EeUiEventCall::Initialize,
        );
    }
}

pub(crate) fn event_uninitialize(event: usize) {
    // SAFETY: live UIEvent
    unsafe {
        crate::eventobj::ee_ui_event_call(
            crate::eventobj::fields_of(event as *mut c_void),
            None, // No event overrides the initializer or finalizer. A missing host returns kErrorOK.
            crate::eventobj::EeUiEventCall::Uninitialize,
        );
    }
}

// ---- Host table ops (`lle_hosts_tables.rs` `x`) ----

ops! {
    /// `s->GetSoundManager()->Load(*(const UString*)a, 0, 1)`.
    button_sound_load => |o, a, b, c, d, f| {
        let name = core::ffi::CStr::from_ptr(str_text(a as usize)).to_bytes();
        sound_wide(ee_audio::sound::managerobj::ee_sound_manager_load(mgr_sound(ctl_mgr(o as usize)) as usize, name, 0, 1)) as isize
    };
    /// `s->GetSoundManager()->Unload(a)`.
    button_sound_unload => |o, a, b, c, d, f| {
        ee_audio::sound::managerobj::ee_sound_manager_unload(mgr_sound(ctl_mgr(o as usize)) as usize, a as u32 as u32);
        0
    };
    /// `s->GetSoundManager()->Play(a, 1.0, 0.0, 1.0, false, NULL)`.
    button_sound_play => |o, a, b, c, d, f| {
        ee_audio::sound::managerobj::ee_sound_manager_play(mgr_sound(ctl_mgr(o as usize)) as usize, a as u32 as u32, 1.0, 0.0, 1.0, false);
        0
    };
    /// `new UIEntityGroup`.
    form_group_new => |o, a, b, c, d, f| {
        let g = Box::into_raw(Box::new(None::<crate::groupobj::GroupRef>));
        *g = Some(crate::groupobj::ee_ui_entity_group_new(g.cast(), Some(crate::lle_hosts::ee_ui_group_host)));
        g as isize
    };
    /// `delete (UIEntityGroup*)a`.
    form_group_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let g = Box::from_raw(a as *mut Option<crate::groupobj::GroupRef>);
            if let Some(ref group) = *g {
                crate::groupobj::ee_ui_entity_group_free(group);
            }
        }
        0
    };
    /// `new UIEvent(EeUiEventKind::WheelScroll)`.
    form_wheel_event_new => |o, a, b, c, d, f| {
        crate::eventobj::event_new(crate::eventobj::EeUiEventKind::WheelScroll, 0, 0, 0) as isize
    };

}
