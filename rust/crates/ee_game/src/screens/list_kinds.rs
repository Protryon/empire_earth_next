//! The game's list box classes' overrides (LLE/UI round 9): `UIListBox<T>` and its subclasses have no virtuals of
//! their own; each class is a kind of the Rust list (ee_ui listobj.rs `EeUiListKind`, set by its constructor) and
//! its once-virtual members are this match, registered at start (`ee_rust_init`). `None` runs the base's (the
//! string list's or the plain list's, listobj.rs). `list` is the C++ list box (its `UIControl*`).
//!
//! - the civilization builder's list (`EECBUIListBox`): its lines, selection, snapshot, draw and tabbing (civ_list.rs);
//! - the shells' string list (`EEUIShellList`): `ButtonUp` and `ChangeSelectionIndex`, the kind's when its mask has
//!   them (shells_ffi.rs);
//! - the WON boxes (games, rooms, statistics): their snapshot and draw (ee_won_lobby wonfront.rs);
//! - the editor's terrain lists (colour, type): their snapshot and draws (editor_setnx.rs).

use core::ffi::c_void;

use ee_ui::listobj::{EeUiListKind as K, EeUiListSlot as S};
use ee_won_lobby::wonfront::{ee_won_front_call, EeWonFrontCall as W};

use crate::screens::editor_setnx as setnx;
use crate::screens::shells::{EE_SCREENS_SV_BUTTON_UP, EE_SCREENS_SV_CHANGE_SELECTION_INDEX};

/// The kind's override of `slot`, `None` for the base's. (`list` is the live list box ee_ui's object was made for:
/// the registered type is a safe fn, the pointer passed on to its class's members.)
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub(crate) fn virt(
    kind: K,
    list: *mut c_void,
    slot: S,
    a: isize,
    b: isize,
    c: isize,
    _: &mut [f32; 4],
) -> Option<isize> {
    let l = list as usize;
    let won = |call: W| Some(ee_won_front_call(call, list, 0));
    // SAFETY: the live list box of the kind's class (its `this`)
    let setlb =
        |which: u32| Some(unsafe { crate::screens::editor_terrain_ffi::ee_screens_setlb_call(which, list) } as isize);
    match (kind, slot) {
        (K::CivBuilder, S::AppendStringArray) => {
            crate::screens::hud_bodies_ffi::ee_screens_cbb_append(l, c as usize);
            Some(0)
        }
        (K::CivBuilder, S::ChangeSelectionIndex) => {
            crate::screens::civ_whole_ffi::ee_screens_cbl_change_selection(list, a as u32, b & 1 != 0, b & 2 != 0);
            Some(0)
        }
        (K::CivBuilder, S::CopyData) => Some(crate::screens::hud_bodies_ffi::ee_screens_cbb_copy_data(l) as isize),
        (K::CivBuilder, S::DeleteLine) => {
            crate::screens::civ_whole_ffi::ee_screens_cbl_delete_line(list, a as u32);
            Some(0)
        }
        (K::CivBuilder, S::DrawText) => Some(crate::screens::civ_whole_ffi::ee_screens_cbl_draw_text(list) as isize),
        (K::CivBuilder, S::Tabable) => Some(crate::screens::civ_list_state::ee_screens_cbl_tabable(l) as isize),
        (K::CivBuilder, S::TabbedTo) => {
            crate::screens::civ_whole_ffi::ee_screens_cbl_tabbed_to(list);
            Some(0)
        }
        (K::ShellList, S::ButtonUp) => {
            crate::screens::shells_ffi::virt_of(list, EE_SCREENS_SV_BUTTON_UP, 0, 0).map(|r| r as isize)
        }
        (K::ShellList, S::ChangeSelectionIndex) => {
            crate::screens::shells_ffi::virt_of(list, EE_SCREENS_SV_CHANGE_SELECTION_INDEX, a as i64, b as i64)
                .map(|r| r as isize)
        }
        (K::WonGames, S::CopyData) => won(W::GamesCopyData),
        (K::WonGames, S::DrawText) => won(W::GamesDrawText),
        (K::WonRooms, S::CopyData) => won(W::RoomsCopyData),
        (K::WonRooms, S::DrawText) => won(W::RoomsDrawText),
        (K::WonStat, S::CopyData) => won(W::StatCopyData),
        (K::WonStat, S::DrawText) => won(W::StatDrawText),
        (K::TerrainColor, S::CopyData) => setlb(setnx::EE_SCREENS_SETLB_COLOR_COPY),
        (K::TerrainColor, S::DrawPolygons) => setlb(setnx::EE_SCREENS_SETLB_COLOR_DRAW),
        (K::TerrainType, S::CopyData) => setlb(setnx::EE_SCREENS_SETLB_TYPE_COPY),
        (K::TerrainType, S::DrawPolygons) => setlb(setnx::EE_SCREENS_SETLB_TYPE_DRAW),
        (K::TerrainType, S::DrawText) => setlb(setnx::EE_SCREENS_SETLB_TYPE_TEXT),
        _ => None,
    }
}

/// The game's background classes' overrides (LLE/UI round 10: `UIBackground`'s family has no vtable; ee_ui bgobj.rs
/// `EeUiBgKind`, set by the constructor): the framed background's (`EEUIBGenericBackground`) `DrawBackground` and
/// `Open`, the campaign map's (`EEUIBMapBackground`) `LoadBackground`; `None` runs the base class's. `bg` is the C++
/// background (its record is at its address: the family's first base, no vtable).
#[cfg(not(test))]
#[allow(clippy::not_unsafe_ptr_arg_deref, clippy::unnecessary_cast)] // (c_ulong is u64 on LP64)
pub(crate) fn bg_virt(
    kind: ee_ui::bgobj::EeUiBgKind,
    bg: *mut ee_ui::bgobj::EeUiBackgroundFields,
    slot: ee_ui::bgobj::EeUiBgSlot,
    f: &[f32; 4],
) -> Option<isize> {
    use crate::screens::hud_fields::EeScreensBackgroundFields as BgF;
    use ee_ui::bgobj::{EeUiBgKind as K, EeUiBgSlot as S};
    let b = bg as usize;
    match (kind, slot) {
        (K::Generic, S::Draw) => {
            let (sx, sy, flags) =
                crate::screens::uit_direct::with_rec!(b, Background, BgF, |r| (r.mScaleX, r.mScaleY, r.mFrameFlags));
            // SAFETY: the live background's rectangle; f the clip in GERectangle's memory order
            let rect = unsafe { core::ptr::addr_of!((*bg).mRectangle) } as *const c_void;
            Some(unsafe {
                crate::screens::frame_ffi::ee_screens_frame_draw(
                    bg as *mut c_void,
                    rect,
                    sx,
                    sy,
                    flags as u32,
                    f.as_ptr() as *const c_void,
                )
            } as isize)
        }
        (K::Generic, S::Open) => {
            crate::screens::backgrounds_calls::ffi::ee_screens_gb_open(b);
            Some(0)
        }
        (K::Map, S::Load) => Some(crate::screens::backgrounds_calls::ffi::ee_screens_mb_load(b) as isize),
        _ => None,
    }
}

/// The game's form classes' overrides (LLE/UI round 10: `UIForm`'s family has no vtable; ee_ui formobj.rs
/// `EeUiFormKind`, set by the constructor): the slots each kind overrides run its C++ member
/// (`ee_screenscpp_form_kind`, EEUserInterface.cpp); `None` runs `UIForm`'s. A shell form's members ask its Rust kind
/// (its override mask) themselves; the destructor bodies are the `Destroy` slot.
#[cfg(not(test))]
pub(crate) fn form_virt(
    kind: ee_ui::formobj::EeUiFormKind,
    form: *mut c_void,
    slot: ee_ui::formobj::EeUiFormSlot,
    a: isize,
    b: isize,
    f: *mut f32,
) -> Option<isize> {
    use ee_ui::formobj::{EeUiFormKind as K, EeUiFormSlot as S};
    extern "C" {
        fn ee_screenscpp_form_kind(form: *mut c_void, kind: K, slot: S, a: i64, b: i64, f: *mut f32) -> i64;
    }
    if kind == K::MainGame {
        return main_game_slot(form, slot);
    }
    let over = match kind {
        K::MainGame => matches!(
            slot,
            S::Activate
                | S::Deactivate
                | S::SetHelpTextPopupLocation
                | S::UpdateKeyboard
                | S::UpdateMouse
                | S::Close
                | S::CopyData
                | S::DrawPolygons
                | S::Open
                | S::Destroy
        ),
        K::ScenarioEditor => matches!(
            slot,
            S::UpdateKeyboard | S::Open | S::DrawBackground | S::Close | S::CopyData | S::UpdateMouse | S::Destroy
        ),
        K::Shell => true,
        K::Plain => false,
    };
    // SAFETY: the live form of the kind's class; f four live floats (ee_ui_form_virtual's)
    over.then(|| unsafe { ee_screenscpp_form_kind(form, kind, slot, a as i64, b as i64, f) } as isize)
}

/// The game's control kinds' overrides (LLE/UI round 10: `UIRadioButton::Check`/`UnCheck`, `UIComboBox::ChangeSelection`,
/// `UISlider::ChangeRange`, `UIEditBox::ProcessEnterKey` and `UIControl::SetDirty` are plain members that ask the
/// control's kind, ee_ui controlobj.rs `EeUiControlKind`): the upgrade buttons' `SetDirty`, and a shell's are its
/// Rust kind's when its override mask has them; whether the override ran (else the toolkit class's body runs).
#[cfg(not(test))]
pub(crate) fn control_virt(
    kind: ee_ui::controlobj::EeUiControlKind,
    control: *mut c_void,
    slot: ee_ui::controlobj::EeUiControlSlot,
    a: isize,
) -> bool {
    use crate::screens::shells as sh;
    use ee_ui::controlobj::EeUiControlKind as K;
    use ee_ui::controlobj::EeUiControlSlot as S;
    if slot == S::SetDirty && kind.is_a(K::Upgrade) {
        crate::screens::hud_bodies_ffi::ee_screens_upb_set_dirty(control as usize, a != 0);
        return true;
    }
    if !kind.is_shell() {
        return false;
    }
    let v = match slot {
        S::Check => sh::EE_SCREENS_SV_CHECK,
        S::UnCheck => sh::EE_SCREENS_SV_UNCHECK,
        S::ChangeSelection => sh::EE_SCREENS_SV_CHANGE_SELECTION,
        S::ChangeRange => sh::EE_SCREENS_SV_CHANGE_RANGE,
        S::ProcessEnterKey => sh::EE_SCREENS_SV_PROCESS_ENTER,
        S::SetDirty => sh::EE_SCREENS_SV_SET_DIRTY,
        // UIControl's once-virtual members: ctl_slots.rs
        _ => return false,
    };
    crate::screens::shells_ffi::virt_of(control, v, a as i64, 0).is_some()
}

/// The main game form's (`EEUIFMainGame`) members by slot, on a fresh call record (`EEUIFMGFormCall(this)`: the form,
/// the other objects NULL, three empty strings); `None` for the slots it does not override (UIForm's run).
#[cfg(not(test))]
fn main_game_slot(form: *mut c_void, slot: ee_ui::formobj::EeUiFormSlot) -> Option<isize> {
    use crate::screens::hud_direct::{EeScreensFormCallObjects, FormCallHead};
    use crate::screens::main_form as mf;
    use crate::screens::main_form_ffi::{ee_screens_main_form_copy_data, ee_screens_main_form_member};
    use core::ffi::c_long;
    use ee_base::ustring::{ee_uwstring_new, EeUWideStringObj};
    use ee_ui::formobj::EeUiFormSlot as S;
    let which = match slot {
        S::Activate => mf::EE_SCREENS_MF_DO_ACTIVATE,
        S::Deactivate => mf::EE_SCREENS_MF_DO_DEACTIVATE,
        S::UpdateKeyboard => mf::EE_SCREENS_MF_DO_KEYBOARD,
        S::UpdateMouse => mf::EE_SCREENS_MF_DO_MOUSE,
        S::Close => mf::EE_SCREENS_MF_DO_CLOSE,
        S::DrawPolygons => mf::EE_SCREENS_MF_DO_DRAW,
        S::Open => mf::EE_SCREENS_MF_DO_OPEN,
        S::CopyData => 0,
        // the form's destructor body (its actions, groups, poll and unit hack)
        S::Destroy => {
            crate::screens::hud_bodies_ffi::ee_screens_mfb_destroy(form as usize);
            return Some(0);
        }
        // (an empty `ret` in the original)
        S::SetHelpTextPopupLocation => return Some(0),
        _ => return None,
    };
    // the keyboard mode of the form's interface state (`mKeyboardModes[mUIState]`)
    let a = if slot == S::UpdateKeyboard {
        // SAFETY: the live main form's record
        crate::screens::main_form_fields::record(form)
            .map_or(0, |r| unsafe { (*r).mKeyboardModes.get((*r).mUIState as usize).copied().unwrap_or(0) as i64 })
    } else {
        0
    };
    let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
    // SAFETY: an all-NULL objects record is the C++ constructor's (only mForm set)
    let mut objects: EeScreensFormCallObjects = unsafe { core::mem::zeroed() };
    objects.mForm = form;
    let mut call = FormCallHead { o: objects, text: wide(), name: wide(), chat: wide() };
    let p = &mut call as *mut FormCallHead as *mut c_void;
    let r =
        if slot == S::CopyData { ee_screens_main_form_copy_data(p) } else { ee_screens_main_form_member(p, which, a) };
    // SAFETY: the three strings were made here and nothing holds them
    unsafe {
        call.text.free();
        call.name.free();
        call.chat.free();
    }
    // (the members' results are `long`s)
    Some(r as c_long as isize)
}
