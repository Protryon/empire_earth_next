//! `EEUnitAI.cpp` hosts answered directly in Rust (sim round 3): unit AI script file I/O,
//! and goal host (`GoalOp`).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::ffi::{c_void, CStr};

#[cfg(not(test))]
use ee_base::fs::path_obj::FoundFile;
use ee_base::ustring::EeUWideStringObj;
use ee_sim::combat::goal_attack::EE_COMBAT_G_VERIFY_TARGET;
use ee_sim::units::goal_obj::ee_units_goal_register_host;
use ee_sim::units::goal_split::*;
use ee_sim::units::rust_goal::{
    run_goal, EeUnitsGoalContext, EeUnitsGoalHost, EeUnitsGoalIo, EE_UNITS_GOAL_DEBUG_LINE, EE_UNITS_GOAL_DUMP,
    EE_UNITS_GOAL_HOST_APPEND_CLASS_NAME,
};
#[cfg(not(test))]
use ee_sim::units::script::{read_script, ScriptFile, ScriptSource};

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::records::{self as rec};
use crate::gamecpp::{wstr, P};

/// `IDS_HAS_STARTED_CONSTRUCTING_WONDER` (ee/EEStringIDs.h).
const IDS_HAS_STARTED_CONSTRUCTING_WONDER: i64 = 30478;
#[cfg(not(test))]
/// `kFileAccessRead` (lle/FSFile.h).
const FILE_ACCESS_READ: u32 = 1;
/// `keeucwTotal` (ee/EEUnitClassKinds.h).
#[allow(dead_code)]
const WEAPON_TOTAL: i32 = 6;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    pub(crate) use ee_sim::units::uu_ffi::ee_units_uu_targetable;
}

#[cfg(not(test))]
#[derive(Default)]
pub(super) struct UnitScript(Option<FoundFile>);
#[cfg(not(test))]
impl ScriptFile for UnitScript {
    fn find(&mut self, name: &[u8]) -> bool {
        self.0 = super::startup::with_data_path(|path| path.find_owned(name).ok()).flatten();
        self.0.is_some()
    }
    fn open(&mut self) -> bool {
        self.0.as_mut().is_some_and(|f| f.file_mut().open(FILE_ACCESS_READ) == 0)
    }
    fn length(&self) -> u32 {
        let mut len = 0;
        if let Some(f) = &self.0 {
            f.file().length(&mut len);
        }
        len
    }
    fn read_bytes(&mut self, bytes: &mut [u8]) {
        if let Some(f) = &mut self.0 {
            f.file_mut().read_bytes(bytes);
        }
    }
    fn close(&mut self) {
        self.0 = None;
    }
}

#[cfg(not(test))]
impl ScriptSource for UnitScript {
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        read_script(self, name)
    }
}

/// `WonderStartedChat`: notice of another player's wonder in the chat log.
fn wonder_started_chat(unit: usize, target: usize) {
    use crate::screens::editor_selt::{c_format, EeScreensSeltArg as Arg};
    let mut fmt = EeUWideStringObj::new();
    let mut name = EeUWideStringObj::new();
    wstr::resource(&mut fmt as *mut _ as P, IDS_HAS_STARTED_CONSTRUCTING_WONDER);
    let target_class = rec::unit_class(target);
    wstr::resource(&mut name as *mut _ as P, rec::uc(target_class).mNameStringID as i64);
    let pl = rec::unit_player(unit);
    let pl_name = rec::ref_of(ee_sim::units::player_objects::names_of(pl as u64)).mName.bytes_vec();
    let out = c_format(fmt.bytes(), &[Arg::Text(&pl_name), Arg::Text(name.bytes())]);
    wstr::add_chat_text(&out);
    wstr::free_wide(&mut fmt);
    wstr::free_wide(&mut name);
}

/// `GoalOp`: world host for unit goals (was `EEUnitAI.cpp`).
pub fn goal_host_op(ctx: &EeUnitsGoalContext, op: i32, targets: [u64; 2], io: &mut EeUnitsGoalIo) -> i64 {
    let [a, b] = targets;
    match op {
        EE_UNITS_GOAL_HOST_X_HAS_TEXT => i64::from(!ctx.text.is_null()),
        EE_UNITS_GOAL_HOST_X_APPEND_TEXT => {
            wstr::append(ctx.text as usize, io.text.as_bytes());
            0
        }
        EE_UNITS_GOAL_HOST_X_APPEND_DUMP => {
            ctx.dump.borrow_mut().push_str(&io.text);
            0
        }
        EE_UNITS_GOAL_HOST_APPEND_CLASS_NAME => {
            if let Some(name) = rec::try_with_unit_class(a as usize, |class| class.name_str().to_owned()) {
                wstr::append(ctx.text as usize, name.as_bytes());
            }
            0
        }
        EE_UNITS_GOAL_HOST_X_RANDOM_CONTINENT => super::app_direct::goal_random_continent() as i64,
        EE_UNITS_GOAL_HOST_X_NODE_NEW_CLASS => {
            let node = crate::tech_tree::objects::live(a as usize);
            let ev_id = crate::tech_tree::objects::nd(node).mResearchedEvent;
            let eff_idx = ee_sim::scenario::event::event_effect_index(ev_id, 0).expect("researched event effect");
            let eff = ee_sim::scenario::event::effect_by_index(eff_idx as u32).expect("event effect");
            eff.mNewUnitClass as i64
        }
        EE_UNITS_GOAL_HOST_X_MAIN_GAME_FORM => crate::screens::ui_objects::main_game_form() as usize as i64,
        EE_UNITS_GOAL_HOST_X_REFRESH_GROUP => {
            crate::gamecpp::records::with_main_form(|r| r.mRefreshGroup = true);
            0
        }
        EE_UNITS_GOAL_HOST_X_WONDER_CHAT => {
            wonder_started_chat(a as usize, b as usize);
            0
        }
        EE_COMBAT_G_VERIFY_TARGET => {
            #[cfg(not(test))]
            {
                let target = io.i[0] as u64;
                let class = rec::unit_class(target as usize) as u64;
                if sys::ee_units_uu_targetable(a, class, 0) == 0 {
                    ee_base::error::verify(
                        "EEUnitAI.cpp",
                        729,
                        "ee_units_uu_targetable(inA, target->GetClass(), 0) != 0",
                    );
                }
                let w = rec::uc(class as P).mWeapon;
                if !(0..WEAPON_TOTAL).contains(&w) {
                    ee_base::error::verify("EEUnitAI.cpp", 730, "weapon >= 0 && weapon < keeucwTotal");
                }
            }
            0
        }
        _ => 0,
    }
}

/// Registers [`goal_host_op`] with `ee_sim` (was `EEUnitAI.cpp`'s static `sGoalHostRegistered`).
pub(crate) fn register_goal_host() {
    ee_units_goal_register_host(goal_host_op);
}

fn run_goal_cmd(cmd: i32, goal: u64, ctx: EeUnitsGoalContext) -> String {
    let host = EeUnitsGoalHost { context: ctx, op: goal_host_op };
    let mut io = EeUnitsGoalIo::default();
    let k = ee_sim::units::goal_obj::goal_kind_at(goal as usize);
    run_goal((cmd, k), goal, (0, 0), &mut io, &host);
    host.context.dump.into_inner()
}

pub(crate) fn goal_dump(goal: usize) -> String {
    if goal == 0 {
        return String::new();
    }
    run_goal_cmd(EE_UNITS_GOAL_DUMP, goal as u64, EeUnitsGoalContext::default())
}

/// `EEUGRust::GetDebugLine(UWideString&)` (was `EEUnitAI.cpp`).
pub fn ee_gamecpp_goal_debug_line(goal: u64, text: *mut c_void) {
    let ctx = EeUnitsGoalContext { text, ..Default::default() };
    run_goal_cmd(EE_UNITS_GOAL_DEBUG_LINE, goal, ctx);
}

/// Unused `CStr` import guard helper for clippy.
#[allow(dead_code)]
fn _cstr_marker(_: &CStr) {}

// ---- EEFOFindNewTargetNearOldTarget.cpp hosts

/// `ee_units_uu_host_sound_view` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
pub fn uu_host_sound_view(which: i32, location: Option<&[f32; 3]>, out_values: Option<&mut [f32; 4]>) -> f32 {
    use ee_sim::units::uu_world::{
        EE_UNITS_UU_SOUND_CAMERA, EE_UNITS_UU_SOUND_CAMERA_POINT, EE_UNITS_UU_SOUND_SEEN, EE_UNITS_UU_SOUND_Y_CLIP,
        EE_UNITS_UU_SOUND_ZOOM,
    };
    match which {
        EE_UNITS_UU_SOUND_SEEN => {
            let loc = *location.unwrap_or(&[0.0; 3]);
            let x = loc[0].floor() as i32 as u32;
            let y = loc[1].floor() as i32 as u32;
            let token = rec::world_read();
            let Some(world) = ee_sim::world::view::WorldView::global(&token) else { return 0.0 };
            let Some(tile) = world.map().and_then(|map| map.tile(i64::from(x), i64::from(y))) else {
                return 0.0;
            };
            if world
                .current_player()
                .is_some_and(|player| player.sees_all() || tile.visibility(player.id() as usize) > 1)
            {
                1.0
            } else {
                0.0
            }
        }
        EE_UNITS_UU_SOUND_CAMERA_POINT => {
            if let (Some(loc), Some(out)) = (location, out_values) {
                let mut pt = ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };
                let mut dist = 0.0f32;
                crate::gamecpp::utilities::ee_gamecpp_camera_point(
                    loc.as_ptr().cast(),
                    core::ptr::from_mut(&mut pt).cast(),
                    &mut dist,
                );
                out[0] = pt.x;
                out[1] = pt.y;
                out[2] = pt.z;
                out[3] = dist;
            }
            0.0
        }
        EE_UNITS_UU_SOUND_CAMERA => {
            let t = rec::g_rts().mTransformation;
            if let Some(out) = out_values {
                out[0] = t.m[0][3];
                out[1] = t.m[1][3];
                out[2] = t.m[2][3];
            }
            0.0
        }
        EE_UNITS_UU_SOUND_Y_CLIP => rec::ref_of(crate::gamecpp::rast::game_viewport()).y_clipping_plane,
        EE_UNITS_UU_SOUND_ZOOM => crate::gamecpp::camera_io::zoom(),
        _ => 0.0,
    }
}

/// The editor uses -1 when no unit is under the mouse.
pub fn editor_unit_under_mouse() -> i32 {
    #[cfg(not(test))]
    {
        use crate::screens::{editor_groups::TAB_UNITS, editor_groups_ffi::unit_tab};
        unit_tab(TAB_UNITS as usize + 1).map_or(-1, |tab| tab.state().under_mouse)
    }
    #[cfg(test)]
    0
}

// ---- EEComplexUnit.cpp hosts

/// `ee_rtsucpp_dummy_head`, `_head_first_slot` (was `EEComplexUnit.cpp`).
/// The world's unit list head when `link` is it, else 0.
pub fn rtsucpp_dummy_head(link: usize) -> usize {
    let head = rec::g_world() + core::mem::offset_of!(gobj::WorldM, mUnits);
    if link == head {
        link
    } else {
        0
    }
}

/// The head's first slot (its first member).
pub fn rtsucpp_head_first_slot(head: usize) -> *mut usize {
    head as *mut usize
}

/// Execute immediately: conversion must grant the upgrade before copying the unit,
/// and replanting posts to the local input stream in simulation order.
pub fn apply_unit_action(action: ee_sim::units::uu_body::UnitAction<'_>) {
    use ee_sim::units::player_objects::with_player_civ_mut;
    use ee_sim::units::uu_body::UnitAction;
    match action {
        UnitAction::Grant { player, upgrade } => {
            let (_, cost) = crate::civilization::price(player, upgrade);
            with_player_civ_mut(player, |_, civ| {
                civ.mMaxPoints = civ.mMaxPoints.wrapping_add(cost);
                civ.mAvailablePoints = civ.mMaxPoints;
            });
            crate::civilization::buy_for_player(player, upgrade);
        }
        UnitAction::Announce { player, message } => {
            wstr::add_chat_line(
                crate::gamecpp::pcolor(player as usize),
                &crate::gamecpp::player_name(player as usize),
                message,
                wstr::chat_time().wrapping_mul(2),
                0,
            );
        }
        UnitAction::Replant { unit_id } => {
            let msg = crate::gamecpp::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8,
                &[crate::gamecpp::mrecord::EeGamecppMrValue::integer(i64::from(unit_id))],
            );
            crate::gamecpp::net::global().local_input(msg, 0xff);
        }
    }
}

/// Answer a single placement preview query with caller-owned outputs.
pub fn ghost_host(ghost: u64, request: ee_sim::units::ghost_body::GhostRequest<'_>) -> i64 {
    use ee_sim::units::ghost_body::GhostRequest::*;
    // the ghost's record by value (`ghost` its id's `to_raw`; a gone one reads as the default)
    let g_fields = || rec::ghost(ghost).map(|g| g.fields).unwrap_or_default();
    let ghost_model = || {
        let gf = g_fields();
        let unit_type = rec::with_class_at(gf.mUnitClass?.index(), |class| class.unit_class().fields.mUnitType)?;
        let upgrade = ee_sim::units::player_upgrades::upgrade(gf.mPlayer.raw() as u64, i64::from(unit_type));
        ee_sim::world::unit_class_upgrade::with_upgrade(upgrade, |record| record.links.mModel.raw() as u64)
    };
    match request {
        AreaEffect { x, y } => {
            #[cfg(not(test))]
            {
                let pid = rec::pl_rts_mut(g_fields().mPlayer.raw()).mPlayerID;
                i64::from(
                    crate::screens::civ_whole_ffi::ee_screens_aem_find(3, x as f32, y as f32, pid, true, None)
                        .is_some(),
                )
            }
            #[cfg(test)]
            {
                let _ = (x, y);
                0
            }
        }
        ViewContains(pt) => {
            let r = crate::gamecpp::rast::game_viewport_ref().view_rectangle;
            i64::from(pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom)
        }
        Ground(mut screen, out) => {
            let mut tile = core::ptr::null_mut();
            let mut point = ee_base::math::types::Ge3DPoint::default();
            let found = crate::gamecpp::utilities::ee_gamecpp_point_unit_or_tile(
                core::ptr::from_mut(&mut screen).cast_const().cast(),
                &mut tile,
                core::ptr::from_mut(&mut point).cast(),
                true,
            );
            *out = [point.x, point.y, point.z];
            i64::from(found)
        }
        Model => {
            let _ = ghost_model();
            0
        }
        PickUnit(pt) => {
            #[cfg(not(test))]
            {
                crate::gamecpp::picker::pick_default_at([pt.x, pt.y], 0, true) as i64
            }
            #[cfg(test)]
            {
                let _ = pt;
                0
            }
        }
        Tile(mut screen, [x, y]) => {
            let mut tile = core::ptr::null_mut();
            crate::gamecpp::utilities::ee_gamecpp_point_tile_xy(
                core::ptr::from_mut(&mut screen).cast_const().cast(),
                &mut tile,
                x,
                y,
                true,
            );
            0
        }
        StartFrame(index) => ghost_model()
            .and_then(crate::preload_media::graphic_object_fields_by_handle)
            .and_then(|model| model.mStartFrames.get(index).copied())
            .map_or(0, i64::from),
    }
}
