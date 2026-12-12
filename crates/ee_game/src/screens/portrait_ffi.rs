//! `extern "C"` for the selected unit's portrait (`portrait.rs`): `EEUICPortrait`'s members forward here with the
//! portrait; the host is `EEUIRustControl`'s (`ee_screenscpp_hud_ctl`, the class's own ops through its `RustOp`) (`User Interface Thread/EEUICPortrait.cpp`).

use core::ffi::c_void;

use crate::screens::portrait::{self, PortraitHost};

enum Portrait<'a> {
    Editor(*mut c_void),
    Hud(&'a mut HudPortrait),
}

/// The HUD borrows the unit for one refresh or input event. No toolkit control or
/// simulation reference survives the call.
#[derive(Default)]
struct HudPortrait {
    unit: usize,
    state: i64,
    top: bool,
    widths: [f32; 2],
    help: String,
}

impl PortraitHost for Portrait<'_> {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        use crate::screens::{
            game_cpp::{Cpp, Ffi},
            hud_sends, hud_views,
            portrait::*,
            str_direct, ui14a_direct, ui15a_direct, uit_direct,
        };
        if let Some(value) = hud_views::portrait(op, a) {
            return value;
        }
        if let Some(message) = hud_sends::portrait(op, || hud_views::unit_id(a), b) {
            hud_sends::send(&message);
            return 0;
        }
        let hud = match self {
            Self::Hud(hud) => hud,
            Self::Editor(control) => {
                let (op, a) = portrait::hud_op(op, a);
                let class = crate::screens::hud_ctl::EE_SCREENS_HC_CLASS;
                if op >= class {
                    if let Some(r) =
                        crate::screens::portrait_calls::op(&mut Ffi, *control as usize, op - class, a, b, f)
                    {
                        return r;
                    }
                }
                return crate::screens::hud_ctl::HudHost::op(&mut crate::screens::hud_ctl::Cpp(*control), op, a, b, f);
            }
        };
        let c = &mut Ffi;
        match op {
            EE_SCREENS_PT_OP_STATE => return hud.state,
            EE_SCREENS_PT_OP_SET_STATE => hud.state = a,
            EE_SCREENS_PT_OP_COMPLEX | EE_SCREENS_PT_OP_COMPLEX_FIELD => {
                return uit_direct::mg_unit_complex(hud.unit) as i64
            }
            EE_SCREENS_PT_OP_RECT => f.copy_from_slice(&[0.0, 0.0, 1.0, 1.0]),
            EE_SCREENS_PT_OP_SET_BAR => {
                // The original improvement bar includes one extra pixel. Restore it at layout time.
                hud.widths[a as usize] = f[2] - f[0] - if a == 1 { 1.0 } else { 0.0 };
            }
            EE_SCREENS_PT_OP_CONTAINS => return hud.top as i64,
            EE_SCREENS_PT_OP_BUILDING => return ui15a_direct::portrait_unit_building(hud.unit) as i64,
            EE_SCREENS_PT_OP_ALIVE => {
                return (uit_direct::portrait_unit_alive(hud.unit) && uit_direct::mg_unit_complex(hud.unit) != 0) as i64
            }
            EE_SCREENS_PT_OP_SCALE => {
                if !c.pt_node_makes_unit(a as usize) {
                    return -1;
                }
                let upgrade = ui14a_direct::portrait_upgrade(hud.unit, a as usize);
                return if upgrade == 0 { -1 } else { c.pt_upgrade_build_scale(upgrade).to_bits() as i64 };
            }
            EE_SCREENS_PT_OP_HELP_RESEARCH | EE_SCREENS_PT_OP_HELP_IMPROVEMENT => {
                c.pt_strings_clear();
                c.pt_name_clear();
                if op == EE_SCREENS_PT_OP_HELP_RESEARCH {
                    c.pt_format_research();
                    if c.pt_node_makes_unit(a as usize) {
                        c.pt_name_unit_class(a as usize);
                    } else {
                        c.pt_name_node(a as usize);
                    }
                } else {
                    c.pt_format_improvement();
                    ui15a_direct::portrait_improvement_name(hud.unit);
                }
                hud.help = str_direct::portrait_help();
            }
            // Only the operations independent of the editor's portrait record are shared.
            EE_SCREENS_PT_OP_NODE
            | EE_SCREENS_PT_OP_RESEARCHED
            | EE_SCREENS_PT_OP_BUILD_TIME
            | EE_SCREENS_PT_OP_IMPROVEMENT_LEVEL
            | EE_SCREENS_PT_OP_IMPROVEMENT_TIME
            | EE_SCREENS_PT_OP_PROGRESS
            | EE_SCREENS_PT_OP_SOUND => {
                return crate::screens::portrait_calls::op(c, 0, op, a, b, f).unwrap_or_default();
            }
            _ => {}
        }
        0
    }
}

pub(crate) fn hud_portrait(unit: usize) -> crate::iced_ui::hud_model::SelectedPortrait {
    use crate::iced_ui::hud::{PortraitFace, PortraitProgress};
    use crate::screens::{hud_views, uit_direct};
    if unit == 0 {
        return Default::default();
    }
    let button = uit_direct::unit_stats_button(unit);
    let icon_id = (button != 0).then(|| uit_direct::mg_object_id(button) as i32);
    let mut host = HudPortrait { unit, ..Default::default() };
    portrait::update(&mut Portrait::Hud(&mut host));
    let progress = PortraitProgress {
        training: (host.state & (1 << 32) != 0).then_some(host.widths[0].clamp(0.0, 1.0)),
        improvement: (host.state & (1 << 33) != 0).then_some(host.widths[1]),
    };
    let mut help = [String::new(), String::new()];
    if progress.training.is_some() || progress.improvement.is_some() {
        for (slot, top) in help.iter_mut().zip([true, false]) {
            host.top = top;
            portrait::help(&mut Portrait::Hud(&mut host));
            *slot = core::mem::take(&mut host.help);
        }
    }
    crate::iced_ui::hud_model::SelectedPortrait {
        unit_id: Some(hud_views::unit_id(unit as i64) as u32),
        face: PortraitFace { icon_id, progress },
        help,
    }
}

pub(crate) fn cancel_hud(id: u32, top: bool) {
    let unit = crate::rts::units::ee_rts_unit_resolve(id) as usize;
    if unit == 0 {
        return;
    }
    let mut host = HudPortrait { unit, top, ..Default::default() };
    portrait::update(&mut Portrait::Hud(&mut host));
    portrait::mouse_down(&mut Portrait::Hud(&mut host));
}

/// `EEUICPortrait::Update`.
pub fn ee_screens_portrait_update(portrait: *mut c_void) {
    portrait::update(&mut Portrait::Editor(portrait));
}

/// `EEUICPortrait::GetHelpString`: whether there is a tooltip; `out` (a `UWideString*`) emptied, then the host builds
/// the text there.
///
/// # Safety
/// `out` is the caller's live string.
pub unsafe fn ee_screens_portrait_help(portrait: *mut c_void, out: *mut c_void) -> bool {
    // (the contract: `out` is live while the host's shims print into it)
    crate::screens::str_direct::pt_help_target(out);
    crate::screens::str_direct::pt_help_clear();
    portrait::help(&mut Portrait::Editor(portrait))
}

/// `EEUICPortrait::MouseLButtonDown` (and the right press).
pub fn ee_screens_portrait_mouse_down(portrait: *mut c_void) -> i64 {
    portrait::mouse_down(&mut Portrait::Editor(portrait))
}

/// `EEUICPortrait::SetUnit(unit)` (an `EEUnit*`, NULL for none).
pub fn ee_screens_portrait_set_unit(portrait: *mut c_void, unit: *mut c_void) {
    portrait::set_unit(&mut Portrait::Editor(portrait), unit as i64);
}

/// The constructor's body (`EEUICPortrait::EEUICPortrait`: the rectangle, the level shown).
pub fn ee_screens_portrait_init(portrait: *mut c_void, left: f32, top: f32, right: f32, bottom: f32, show: bool) {
    crate::screens::portrait_calls::init(
        &mut crate::screens::game_cpp::Ffi,
        portrait as usize,
        [left, top, right, bottom],
        show,
    )
}

/// The destructor's body (`EEUICPortrait::~EEUICPortrait`).
pub fn ee_screens_portrait_free(portrait: *mut c_void) {
    crate::screens::portrait_calls::free(&mut crate::screens::game_cpp::Ffi, portrait as usize)
}

/// `EEUICPortrait::DrawTextA` -> its result.
pub fn ee_screens_portrait_draw_text(portrait: *mut c_void) -> i64 {
    crate::screens::portrait_calls::draw_text(&mut crate::screens::game_cpp::Ffi, portrait as usize)
}

/// `EEUICPortrait::MouseMove` -> 0.
pub fn ee_screens_portrait_mouse_move(portrait: *mut c_void) -> i64 {
    crate::screens::portrait_calls::mouse_move(&mut crate::screens::game_cpp::Ffi, portrait as usize)
}
