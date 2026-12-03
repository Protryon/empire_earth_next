//! More of the scenario editor's single statements answered in Rust (UI round 14; were cases of
//! `ee_screenscpp_seet`/`_sect`, `_seetx`, `_sepl`, `_sepx`, `_sefmx`, `_seltx` and `_setnx` in Scenario
//! Editor/EEUIFScenarioEditor.cpp): the toolkit's calls on its Rust objects, the tables' reads, the file specs.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_char, c_long, c_ulong, c_void};

use ee_base::ustring::EeUWideStringObj;
use ee_ui::controlobj::EeUiControlCall;
use ee_ui::direct::{self, Cpp};
use ee_ui::listobj::{EeUiList, EeUiListCall, EeUiListSlot};

/// cbindgen:ignore
mod sys {
    use core::ffi::c_void;

    extern "C" {
        pub fn ee_units_uck_dispatch(
            row: usize,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut f32,
        ) -> i64;
    }
}

/// `EEUnitClass::IsLandBuilding()` (its class body).
fn is_land_building(class: usize) -> bool {
    use ee_sim::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING;
    let n = core::ptr::null_mut();
    // SAFETY: a live unit class
    unsafe {
        sys::ee_units_uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, class as *mut c_void, n, 0, 0, 0, n.cast()) != 0
    }
}

/// Unit set `index` is one the editor shows (`GetSet(index) != NULL && GetSet(index)->ShowInEditor() == true`).
fn set_shown(index: i32) -> bool {
    let set = ee_sim::app::unit_sets::ee_unit_sets_get(index as c_ulong as usize);
    // SAFETY: a unit set of the manager's
    !set.is_null() && unsafe { ee_sim::app::unit_sets::ee_unit_set_show_in_editor(set) }
}

/// The object screen's unit sets (were `ee_screenscpp_seobx` cases); None for another statement.
pub(crate) fn seobx(op: u32, i: &[i32; 4]) -> Option<i32> {
    use crate::screens::editor_object::{EE_SCREENS_SEOB_OP_UNIT_SET_COUNT, EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN};
    match op {
        EE_SCREENS_SEOB_OP_UNIT_SET_COUNT => Some(ee_sim::app::unit_sets::ee_unit_sets_count() as c_ulong as i32),
        EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN => Some(set_shown(i[0]) as i32),
        _ => None,
    }
}

use crate::gamecpp::db_media::EeGameTerrain;
use crate::gamecpp::globals::get;

/// The text of `length` bytes at `bytes` as the C++ made a `UWideString` of it (up to its first NUL).
///
/// # Safety
/// `bytes` holds `length` bytes.
unsafe fn wide(bytes: usize, length: i32) -> EeUWideStringObj {
    // SAFETY: the contract
    EeUWideStringObj::from_bytes(unsafe { core::slice::from_raw_parts(bytes as *const u8, length.max(0) as usize) })
}

fn list(control: Cpp) -> *const EeUiList {
    direct::find(direct::Kind::List, control) as *const EeUiList
}

/// A list's `GetSelectedBackground()->SetColor(GEColor(rgb))`.
fn list_selected_bg(l: Cpp, rgb: [f32; 3]) {
    let r = direct::list_call(l, EeUiListCall::SelectedBackground, 0, 0).unwrap_or(0) as usize;
    if r != 0 {
        let c = &rgb as *const [f32; 3] as *const c_void;
        // SAFETY: the list's live rhombus (its one word, the primitive); four colours
        unsafe {
            ee_render::ge::prim::ee_ge_prim_vertices4(
                *(r as *const *mut ee_render::ge::prim::EeGePrim),
                ee_render::ge::bmpobj::EeGeBmpOp::VertexSetColor,
                c,
                c,
                c,
                c,
            )
        };
    }
}

/// `UIComboBox::SetListBoxSelectedBgColor(GEColor(rgb))`: the list's selection rhombus, then the combo box's own.
pub(crate) fn combo_selected_bg(combo: usize, rgb: [f32; 3]) {
    list_selected_bg(direct::combo_list(combo as Cpp), rgb);
    let o = direct::find(direct::Kind::Combo, combo as Cpp) as *const ee_ui::comboobj::EeUiCombo;
    let mut f = [rgb[0], rgb[1], rgb[2], 0.0];
    if !o.is_null() {
        // SAFETY: the live combo box
        unsafe {
            ee_ui::comboobj::ee_ui_combo_call(o, ee_ui::comboobj::EeUiComboCall::SetSelectedColor, 0, 0, f.as_mut_ptr())
        };
    }
}

/// The effect and condition screens' shared ops (were `SeetOp` cases: p0 the controls, p1 the entry or a handle, p2 a
/// buffer; i0 the control array, i1 its index, i2 and i3 the arguments); None for the C++ host's.
pub(crate) fn seet(condition: bool, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_direct::*;
    use crate::screens::editor_effects::*;
    // SAFETY: the screen's live record p0
    let at = |a: u32, k: i32| unsafe { ee_screens_seet_slot(p[0] as *mut c_void, condition, a, k as u32) as Cpp };
    let (a, k) = (i[0] as u32, i[1]);
    match op {
        EE_SCREENS_SEET_OP_SET_RECT => {
            // `SetRectangle(GERectangle(GE2DPoint(f0, f1), GE2DPoint(f2, f3)))`: the rectangle as UIF4 passes it
            let c = at(a, k);
            let mut r = [f[3], f[0], f[2], f[1]];
            // SAFETY: the live control (its record first)
            unsafe { ee_ui::controlobj::ee_ui_control_set_rectangle(direct::fields(c), c, r.as_mut_ptr()) };
        }
        EE_SCREENS_SEET_OP_EVENT_PROCESS => {
            // SAFETY: p1 the live event; the editor's form and the control
            unsafe {
                ee_ui::eventobj::ee_ui_event_process(
                    ee_ui::eventobj::fields_of(p[1] as *mut c_void),
                    crate::screens::ui_objects::editor_form(),
                    at(a, k),
                )
            };
        }
        EE_SCREENS_SEET_OP_LIST_INSERT => {
            // SAFETY: p2 the line's i2 bytes; the live list
            unsafe {
                let mut line = wide(p[2], i[2]);
                ee_ui::listobj::ee_ui_list_insert(
                    list(at(EE_SCREENS_SEET_A_LIST, k)),
                    &line as *const EeUWideStringObj as *const c_void,
                    i[3] as u32 as c_ulong,
                    core::ptr::null_mut(),
                    None,
                );
                line.free();
            }
        }
        EE_SCREENS_SEET_OP_LIST_DELETE => {
            // SAFETY: the live list
            unsafe {
                ee_ui::listobj::ee_ui_list_virtual(
                    list(at(EE_SCREENS_SEET_A_LIST, k)),
                    EeUiListSlot::DeleteLine,
                    i[2] as u32 as c_ulong as isize,
                    0,
                    0,
                    core::ptr::null_mut(),
                )
            };
        }
        EE_SCREENS_SEET_OP_SLIDER_MODIFIER => {
            // the slider's range event's change (`GetTriggerEvent(kControlTriggerRangeChanged)->SliderChange()`)
            let e = direct::control_call(at(EE_SCREENS_SEET_A_SLIDER, k), EeUiControlCall::TriggerEvent, 0x3e8, 0);
            // SAFETY: the live event (a slider change: its first argument)
            unsafe {
                let change = (*ee_ui::eventobj::fields_of(e as *mut c_void)).mEventArgs[0];
                ee_ui::slider_change::ee_ui_slider_change_set(change as *const _, 0, f[0], 0);
            }
        }
        EE_SCREENS_SEET_OP_GRAPHIC_COUNT => {
            return Some(ee_render::gfx::geffect_table::ee_gfx_geffect_count() as i32);
        }
        EE_SCREENS_SEET_OP_BEHAVIOR_COUNT => return Some(129),
        EE_SCREENS_SEET_OP_UNIT_TYPE_COUNT => return Some(ee_sim::units::uc_rest::ee_units_unit_type_count() as i32),
        EE_SCREENS_SEET_OP_TECH => return Some(crate::screens::editor_sorted::tech_at(i[2])),
        _ => return None,
    }
    Some(0)
}

/// The trigger tab family's statements (were `ee_screenscpp_seetx` cases: p0 and p1 the objects, p2 the out word);
/// None for the C++ host's.
pub(crate) fn seetx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_effects::*;
    use crate::screens::editor_trigx::*;
    // SAFETY: p2 the statement's out word where named
    let out = |v: usize| unsafe { *(p[2] as *mut usize) = v };
    let font = |text: usize| {
        let font = get!(gU531930);
        // SAFETY: the control's live text; the game's font
        unsafe {
            ee_render::ge::smallobj::ee_ge_text_set_font(crate::screens::editor_sefmx_direct::ge_text(text), font)
        }
    };
    let behavior = |k: i32| {
        // SAFETY: the behaviours' table (129 rows), read on the UI thread as the C++ did
        unsafe {
            &*(core::ptr::addr_of!(ee_data::tables::gCPBehaviors) as *const ee_data::tables::EeDataCpBehavior)
                .add(k as usize)
        }
    };
    match op {
        EE_SCREENS_SEETX_EDIT_FONT_530 => {
            font(direct::edit_call(p[0] as Cpp, ee_ui::editobj::EeUiEditCall::Text, 0, 0).unwrap_or(0) as usize)
        }
        EE_SCREENS_SEETX_COMBO_FONT_530 => {
            let o = direct::find(direct::Kind::Combo, p[0] as Cpp) as *const ee_ui::comboobj::EeUiCombo;
            // SAFETY: the live combo box
            font(unsafe { ee_ui::comboobj::ee_ui_combo_ge_text(o) } as usize)
        }
        EE_SCREENS_SEETX_EVENT_ADD_STRING => {
            // SAFETY: p1 the live slider change event; p0 the text's i0 bytes
            unsafe {
                let change = (*ee_ui::eventobj::fields_of(p[1] as *mut c_void)).mEventArgs[0];
                let mut text = wide(p[0], i[0]);
                ee_ui::slider_change::ee_ui_slider_change_add(
                    change as *const _,
                    f[0],
                    text.bytes().as_ptr() as *const c_char,
                );
                text.free();
            }
        }
        EE_SCREENS_SEETX_GRAPHIC => {
            out(ee_render::gfx::geffect_table::ee_gfx_geffect_get(i[0] as u32 as c_ulong) as usize)
        }
        EE_SCREENS_SEETX_UNIT_TYPE_CLASS => {
            out(crate::gamecpp::records::uc_at(ee_sim::units::uc_rest::ee_units_unit_type_at(i[0] as u32) as usize)
                as usize)
        }
        _ if (EE_SCREENS_SEETX_BEHAVIOR..EE_SCREENS_SEETX_BEHAVIOR + 16).contains(&op) => {
            let b = behavior(i[0]);
            return Some(match (op - EE_SCREENS_SEETX_BEHAVIOR) as i32 {
                EE_SCREENS_SEET_B_SETTABLE => b.mIsSettable as i32,
                EE_SCREENS_SEET_B_INT1_MIN => b.mIntValue1Min,
                EE_SCREENS_SEET_B_INT1_MAX => b.mIntValue1Max,
                EE_SCREENS_SEET_B_INT2_MIN => b.mIntValue2Min,
                EE_SCREENS_SEET_B_INT2_MAX => b.mIntValue2Max,
                EE_SCREENS_SEET_B_FLOAT_MIN => b.mFloatSliderMin,
                EE_SCREENS_SEET_B_FLOAT_MAX => b.mFloatSliderMax,
                EE_SCREENS_SEET_B_FLOAT_SCALE => b.mFloatSliderScale,
                _ => return None,
            });
        }
        _ => return None,
    }
    Some(0)
}

/// The player tab's host ops on a control p0 (were `ee_screenscpp_sepl` cases); None for the C++ host's.
pub(crate) fn sepl(op: u32, p: [usize; 3], i: &mut [i32; 4]) -> Option<i32> {
    use crate::screens::editor_players::*;
    use crate::screens::shells::{EE_SCREENS_SKOP_COLOR, EE_SCREENS_SKOP_SET_COLOR};
    use crate::screens::shells_seditor::{EE_SCREENS_SKOP_DIPLOMACY_SET, EE_SCREENS_SKOP_DIPLOMACY_STATE};
    let c = p[0] as Cpp;
    // SAFETY: no floats
    let shell = |op: u32, a: i64| unsafe {
        crate::screens::shells_ffi::ee_screens_shell_op_at(c, op, a, 0, core::ptr::null_mut())
    };
    match op {
        EE_SCREENS_SEPL_OP_DELETE => direct::control_delete(c),
        EE_SCREENS_SEPL_OP_COLOR => return Some(shell(EE_SCREENS_SKOP_COLOR, 0) as i32),
        EE_SCREENS_SEPL_OP_SET_COLOR => {
            shell(EE_SCREENS_SKOP_SET_COLOR, i[0] as i64);
        }
        EE_SCREENS_SEPL_OP_RADIO_CHECK => crate::screens::editor_sefmx_direct::radio_check(c),
        EE_SCREENS_SEPL_OP_DIPLOMACY => return Some(shell(EE_SCREENS_SKOP_DIPLOMACY_STATE, 0) as i32),
        EE_SCREENS_SEPL_OP_SET_DIPLOMACY => {
            shell(EE_SCREENS_SKOP_DIPLOMACY_SET, i[0] as i64);
        }
        EE_SCREENS_SEPL_OP_SET_STANCE => crate::gamecpp::world::ee_gamecpp_world_set_stance(
            crate::gamecpp::records::g_world() as *mut c_void,
            i[0] as c_ulong,
            i[1] as c_long,
            i[2] as c_long,
        ),
        EE_SCREENS_SEPL_OP_MINIMAP_RECOLOR => crate::gamecpp::minimap::ee_gamecpp_minimap_recolor(get!(gMiniMap)),
        EE_SCREENS_SEPL_OP_NAME_TO_EDIT | EE_SCREENS_SEPL_OP_NAME_FROM_EDIT | EE_SCREENS_SEPL_OP_NAME_TO_LABEL => {
            // `gWorld.mPlayers[i0]->mName` to the edit box p0, from its line 0, or to the label p0
            let player = crate::gamecpp::records::g_player(i[0] as usize);
            // SAFETY: the live player's names record; its name a live string
            let name = unsafe { &mut (*ee_sim::units::player_objects::names_of(player as u64)).mName };
            match op {
                EE_SCREENS_SEPL_OP_NAME_TO_EDIT => crate::screens::editor_direct::edit_set_text(c, name.bytes()),
                EE_SCREENS_SEPL_OP_NAME_FROM_EDIT => {
                    let line = crate::screens::editor_direct::edit_line(c);
                    // SAFETY: the player's live name
                    unsafe { crate::screens::editor_trigx_ffi::wide_set(name, &line) }
                }
                _ => {
                    let text = direct::c_text(name.bytes());
                    direct::label_call_f(
                        c,
                        ee_ui::labelobj::EeUiLabelCall::SetText,
                        text.as_ptr() as isize,
                        1,
                        &mut [0.0; 4],
                    );
                }
            }
        }
        _ => return None,
    }
    Some(0)
}

/// The shared maker's statements (were `ee_screenscpp_sepx` cases: p2 the made control); None for the C++ host's.
pub(crate) fn sepx(op: u32, p: [usize; 3], i: &[i32; 4]) -> Option<i32> {
    use crate::screens::editor_sepl::EE_SCREENS_SEPX_TT_LAND_BUILDING;
    use crate::screens::editor_sepl::{
        EE_SCREENS_SEPX_COMBO_SELECT_BLUE, EE_SCREENS_SEPX_LIST_SELECT_BLUE, EE_SCREENS_SEPX_POST_403,
    };
    use crate::screens::editor_seplx::{
        EE_SCREENS_SEPX_SETS_COUNT, EE_SCREENS_SEPX_SET_NAME, EE_SCREENS_SEPX_SET_SHOWN,
    };
    match op {
        EE_SCREENS_SEPX_COMBO_SELECT_BLUE => combo_selected_bg(p[2], [0.0, 0.0, 1.0]),
        EE_SCREENS_SEPX_LIST_SELECT_BLUE => list_selected_bg(p[2] as Cpp, [0.0, 0.0, 1.0]),
        // `GetLoadThread()->Post403((void*)(uintptr_t)i0, i1 != 0)`: a player's tech tree to reload
        EE_SCREENS_SEPX_POST_403 => {
            crate::screens::editor_selt_direct::post_editor(0x403, i[0] as isize as usize, (i[1] != 0) as usize)
        }
        EE_SCREENS_SEPX_TT_LAND_BUILDING => {
            return Some(is_land_building(crate::gamecpp::records::uc_at(i[0] as usize) as usize) as i32)
        }
        EE_SCREENS_SEPX_SET_SHOWN => return Some(set_shown(i[0]) as i32),
        EE_SCREENS_SEPX_SET_NAME => {
            // the set's name into the caller's buffer (p1, i3 bytes): its whole length (`EESEWrite`)
            // SAFETY: a unit set of the manager's (its NUL-terminated name); p1 holds i3 bytes
            unsafe {
                let set = ee_sim::app::unit_sets::ee_unit_sets_get(i[0] as c_ulong as usize);
                let name = core::ffi::CStr::from_ptr(ee_sim::app::unit_sets::ee_unit_set_name(set)).to_bytes();
                let n = name.len().min(i[3].max(0) as usize);
                core::ptr::copy_nonoverlapping(name.as_ptr(), p[1] as *mut u8, n);
                return Some(name.len() as i32);
            }
        }
        EE_SCREENS_SEPX_SETS_COUNT => return Some(ee_sim::app::unit_sets::ee_unit_sets_count() as c_ulong as i32),
        _ => return None,
    }
    Some(0)
}

/// The form's statements (were `ee_screenscpp_sefmx` cases: p0 the statement's object); None for the C++ host's.
pub(crate) fn sefmx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &[f32; 4]) -> Option<i32> {
    use crate::screens::editor_sefmx::*;
    use crate::screens::editor_selt_direct::{new, post};
    match op {
        EE_SCREENS_SEFMX_NEW_LOAD_THREAD => {
            // `new EESELoadThread(p2, 0)`: the handle into i0 (low 32 bits) and i1 (high)
            let t = new(p[2]) as u64;
            (i[0], i[1]) = (t as u32 as i32, (t >> 32) as u32 as i32);
        }
        // `Post401()` (leave the editor and quit), `Post404()`, `Post405()` (start the scenario test)
        EE_SCREENS_SEFMX_POST_401 => post(p[0], 0x401, 0, 0),
        EE_SCREENS_SEFMX_POST_404 => post(p[0], 0x404, 0, 0),
        EE_SCREENS_SEFMX_POST_405 => post(p[0], 0x405, 0, 0),
        EE_SCREENS_SEFMX_THREAD_POST => post(p[0], i[0] as u32 as c_ulong, p[2], 0),
        EE_SCREENS_SEFMX_COMBO_SELECTED_BG => combo_selected_bg(p[0], [f[0], f[1], f[2]]),
        _ => return None,
    }
    Some(0)
}

/// The load thread's and the text actions' statements (were `ee_screenscpp_seltx` cases: p1 the terrain or the file
/// spec, p2 a text of a2 bytes); None for the C++ host's.
pub(crate) fn seltx(op: u32, p: [usize; 3], a: [i64; 4]) -> Option<i64> {
    use crate::screens::editor_selt::*;
    use ee_base::fs::spec::EeFsSpec;
    // `EETerrainTable::Get(a0)`: the loaded entry, 0 past the table's end or for a negative id
    let terrain = |index: i64| {
        let t = ee_data::db_tables::terrains().at(index as c_ulong as usize) as *const EeGameTerrain;
        // SAFETY: a loaded terrain
        if t.is_null() || unsafe { (*t).fields.mID } < 0 {
            core::ptr::null()
        } else {
            t
        }
    };
    let spec = p[1] as *mut EeFsSpec;
    // SAFETY: (every arm) the statement's contract: p1 a live terrain or file spec
    unsafe {
        Some(match op {
            EE_SCREENS_SELTX_TERRAIN => terrain(a[0]) as usize as i64,
            EE_SCREENS_SELTX_TERRAIN_NAME_ID => (*terrain(a[0])).fields.mNameID as i64,
            EE_SCREENS_SELTX_TERRAIN_CLASSES => (*(p[1] as *const EeGameTerrain)).members.mUnitClassCount as i64,
            EE_SCREENS_SELTX_TERRAIN_CLASS => {
                *(*(p[1] as *const EeGameTerrain)).members.mUnitClasses.add(a[0] as c_ulong as usize) as i64
            }
            EE_SCREENS_SELTX_FOPEN_W => ee_base::fs::cppfile::ee_fs_file_fopen(spec, c"w".as_ptr()) as i64,
            EE_SCREENS_SELTX_FOPEN_R => ee_base::fs::cppfile::ee_fs_file_fopen(spec, c"r".as_ptr()) as i64,
            EE_SCREENS_SELTX_CLOSE => {
                ee_base::fs::cppfile::ee_fs_file_close(spec);
                0
            }
            EE_SCREENS_SELTX_CLASS_LAND_BUILDING => is_land_building(p[1]) as i64,
            EE_SCREENS_SELTX_SPEC_FILE => {
                // `SetFile(text)`: the text p2's a2 bytes
                let t = crate::screens::game_cpp::EeScreensShimText { ptr: p[2] as *const u8, len: a[2] as usize };
                crate::screens::fs_direct::spec_set_file(p[1], t);
                0
            }
            EE_SCREENS_SELTX_SPEC_DELETE => {
                crate::screens::fs_direct::spec_delete(p[1]);
                0
            }
            _ => return None,
        })
    }
}

/// The unit tab's `GetLoadThread()->Post402(i0, i1)` (was an `ee_screenscpp_seunx` case): a unit class's placement
/// ghost to create for a player.
pub(crate) fn seunx(op: u32, i: &[i32; 4]) -> Option<i32> {
    if op != crate::screens::editor_seunx::EE_SCREENS_SEUNX_POST_402 {
        return None;
    }
    crate::screens::editor_selt_direct::post_editor(0x402, i[0] as isize as usize, i[1] as isize as usize);
    Some(0)
}

/// The terrain tab's statements on a terrain p1 (were `ee_screenscpp_setnx` cases); None for the C++ host's.
pub(crate) fn setnx(op: u32, p: [usize; 3], i: &[i32; 4]) -> Option<i32> {
    use crate::screens::editor_setnx::*;
    // `GetLoadThread()->Post408(i0)`, `Post409(i0)`: a terrain type's media to load, to unload
    if op == EE_SCREENS_SETNX_POST_408 || op == EE_SCREENS_SETNX_POST_409 {
        let message = if op == EE_SCREENS_SETNX_POST_408 { 0x408 } else { 0x409 };
        crate::screens::editor_selt_direct::post_editor(message, i[0] as isize as usize, 0);
        return Some(0);
    }
    // SAFETY: (every arm) p1 a loaded terrain; p2 the statement's out word
    unsafe {
        let t = &*(p[1] as *const EeGameTerrain);
        Some(match op {
            EE_SCREENS_SETNX_T_CLASS_COUNT => t.members.mUnitClassCount as i32,
            EE_SCREENS_SETNX_T_PREVIEW => {
                *(p[2] as *mut usize) = t.members.mPreviewTexture as usize;
                0
            }
            EE_SCREENS_SETNX_T_CLASS => *t.members.mUnitClasses as i32,
            _ => return None,
        })
    }
}
