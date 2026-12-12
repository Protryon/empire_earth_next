//! Shared control construction for the remaining editor widgets.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::cell::RefCell;
use core::ffi::c_void;

use ee_base::ustring::EeUWideStringObj;
use ee_ui::control_make::{EeUiTableKind as K, EeUiTableMake as Make};
use ee_ui::direct::{self, Cpp};
use ee_ui::rect::UiRect;

use crate::screens::editor_players::*;
use crate::screens::editor_sepl::*;
use crate::screens::editor_seplx::EE_SCREENS_SEPX_SET_TEXT;

/// The arguments every control takes (`GERectangle(left, top, right, bottom)`), the rest zero.
pub(crate) fn args(id: u32, form: usize, index: u32, border: u32, r: [f32; 4]) -> Make {
    let rect = UiRect::new(r[0], r[1], r[2], r[3]);
    Make::of(K::TextLabel, id as u32, form as *mut c_void, index as u32, border, rect)
}

fn label(mut m: Make, text: &[u8]) -> usize {
    let mut s = EeUWideStringObj::from_bytes(text);
    m.text = &s as *const EeUWideStringObj as isize;
    let c = direct::make(&m) as usize;
    // SAFETY: the label copied its text. Release the sole temporary.
    unsafe { s.free() };
    c
}

/// A C++ font global.
macro_rules! font {
    ($g:ident) => {
        crate::gamecpp::globals::get!($g) as usize
    };
}

/// `SeplFont`: the record's font.
pub(crate) fn sepl_font(font: u32) -> usize {
    match font {
        EE_SCREENS_SEPL_FONT_530 => font!(gU531930),
        EE_SCREENS_SEPL_FONT_534 => font!(gU531934),
        EE_SCREENS_SEPL_FONT_538 => font!(gU531938),
        _ => font!(gSeplScreenFont),
    }
}

thread_local! {
/// Text for the next control.
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The shared maker's statements answered in Rust (were `ee_screenscpp_sepx` cases): the controls it makes on the
/// record p0 in the form p1 (out in i0 and i1), the maker's text and lines; None for the C++'s.
pub(crate) fn sepx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    // SAFETY: a text in: p1 holds i2 bytes (the statement's contract)
    let text_in = || unsafe { core::slice::from_raw_parts(p[1] as *const u8, i[2].max(0) as usize) }.to_vec();
    match op {
        EE_SCREENS_SEPX_SET_TEXT => TEXT.with(|t| *t.borrow_mut() = text_in()),
        _ => {
            if let Some(r) = set(op, p, i, f).or_else(|| make(op, p, f).map(|c| out(i, c))) {
                return Some(r);
            }
            return crate::screens::editor_sefmx_direct::sepx(op, p, i)
                .or_else(|| crate::screens::editor_seunx_direct::sepx(op, p, i, f));
        }
    }
    Some(0)
}

/// The maker's settings on the made control p2 (were `ee_screenscpp_sepx` cases; the record p0, the form p1).
fn set(op: u32, p: [usize; 3], i: &[i32; 4], f: &[f32; 4]) -> Option<i32> {
    use ee_ui::labelobj::EeUiLabelCall as L;
    let h = p[2] as Cpp;
    let bg = |c: Cpp| direct::control_set_bg(c, false, [f[0], 0.0, 0.0, 0.0]);
    match op {
        EE_SCREENS_SEPX_ALIGN => {
            direct::label_call(h, L::SetAlignment, i[0] as u32 as isize, 0);
        }
        EE_SCREENS_SEPX_BG => bg(h),
        EE_SCREENS_SEPX_COLOR_LABEL => crate::screens::editor_seunx::set_control_color(h, i[0] as u32),
        EE_SCREENS_SEPX_ADD_CONTROL => {
            let group = i[0] as u32 as isize;
            direct::form_call(p[1] as Cpp, ee_ui::formobj::EeUiFormCall::AddControl, h as isize, group);
        }
        _ => return None,
    }
    Some(0)
}

/// `EESEOut`: the made control into i0 (low 32 bits) and i1 (high).
fn out(i: &mut [i32; 4], c: usize) -> i32 {
    i[0] = c as u64 as u32 as i32;
    i[1] = (c as u64 >> 32) as u32 as i32;
    0
}

/// The maker's controls (`EE_SCREENS_SEPX_MAKE_*`): the record p0's in the form p1 over the rectangle f.
fn make(op: u32, p: [usize; 3], f: &[f32; 4]) -> Option<usize> {
    if op != EE_SCREENS_SEPX_MAKE_LABEL {
        return None;
    }
    // SAFETY: the maker's live record p0
    let c = unsafe { *(p[0] as *const EeScreensSeplCtl) };
    let form = p[1];
    let font = sepl_font(c.font);
    let text = TEXT.with(|t| t.borrow().clone());
    let m = |border: u32| {
        let mut m = args(c.id, form, c.index, border, *f);
        m.font = font as isize;
        m
    };
    Some(match op {
        EE_SCREENS_SEPX_MAKE_LABEL => {
            let mut m = m(c.extra[0] as u32);
            m.style = 0;
            label(m, &text)
        }
        _ => return None,
    })
}

/// Trigger group operations.
pub(crate) fn setsx(op: u32, p: [usize; 3], i: &[i32; 4], _f: &[f32; 4]) -> Option<i32> {
    use crate::screens::editor_trigx::*;
    let t = p[0] as Cpp;
    match op {
        EE_SCREENS_SETSX_GROUP_ENABLE => {
            let by_id = ee_ui::formobj::EeUiFormCall::EntityGroupById;
            let g = direct::form_call(t, by_id, i[0] as u32 as isize, 0);
            direct::group_call(g as Cpp, ee_ui::groupobj::EeUiEntityGroupCall::Enable, 0);
        }
        _ => return None,
    }
    Some(0)
}
