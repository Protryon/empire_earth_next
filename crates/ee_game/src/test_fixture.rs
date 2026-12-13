//! Direct Rust host implementations for the in-process UI fixture and EE-SIM drivers (TEST ONLY).
//!
//! Answers operations that read Rust-owned records or call Rust FFI directly, reducing the C++ host
//! switches in `src/Empire Earth/Empire Earth/EETestFixture.cpp` to only the minimal C++ glue that
//! still touches C++-only objects or layouts.

use std::ffi::c_void;
use std::ptr::null_mut;

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_sim::units::goal_obj::EeUnitsGoalBase;

use crate::fixture::host::{EeFixtureCall, EeFixtureOp};
use crate::gamecpp as gc;
use crate::sim_driver::sed_host::EeSimDriverSed;
use crate::sim_driver::sim_ops::EeSimDriverSim;

/// `kActionGetNextPatrolPoint` (unit_ids.h).
const K_ACTION_GET_NEXT_PATROL_POINT: i32 = 8020;
/// `kModifierShift` (lle_enums.h).
const K_MODIFIER_SHIFT: i64 = 1;

/// cbindgen:ignore
mod sys {

    pub(crate) use ee_sim::combat::cg_query::ee_units_cgq_is_seen_by;
    pub(crate) use ee_sim::combat::goal_objects::ee_combat_ground_target_point;
    pub(crate) use ee_sim::units::cu_body::game::ee_units_cu_body;
    pub(crate) use ee_sim::units::eu_body::game::ee_units_eu_can_gather;
    pub(crate) use ee_sim::units::ghost_make::game::ee_units_ghost_create;
    pub(crate) use ee_sim::units::ghost_more::game::ee_units_ghost_more;
    pub(crate) use ee_sim::units::goal_calls::ee_units_location_goal_point;
    pub(crate) use ee_sim::units::group_host::ee_units_group_len;
    pub(crate) use ee_sim::units::group_host::ee_units_group_unit;
    pub(crate) use ee_sim::units::group_sweep::game::ee_units_group_command_sweep;
    pub(crate) use ee_sim::units::pm::ee_units_pm_step0;
    pub(crate) use ee_sim::units::script::ee_units_script_find;
    pub(crate) use ee_sim::units::uc_rest::game::ee_units_uc_rest_f;
}

#[inline]
fn ptr<T>(h: usize) -> *mut T {
    core::ptr::with_exposed_provenance_mut(h)
}

#[inline]
fn cptr<T>(h: usize) -> *const T {
    core::ptr::with_exposed_provenance(h)
}

/// Direct Rust answers for [`EeFixtureOp`] cases that previously bounced through `EETestFixture.cpp`'s
/// `EEFixtureHost`. Returns `None` for operations still handled by C++.
pub fn fixture_direct(c: &mut EeFixtureCall) -> Option<i64> {
    use ee_sim::units::cu_world::{EE_UNITS_CU_DO_CAN_DELETE, EE_UNITS_CU_DO_FIND_NEAREST_TOWN};
    use ee_sim::units::goal_obj::ee_units_goal_call;
    use ee_sim::units::rust_goal::{
        EE_UNITS_GOAL_GATHER_FIELDS, EE_UNITS_GOAL_PATROL_GROUP, EE_UNITS_GOAL_PATROL_TARGET,
    };
    use ee_sim::units::uc_rest::EE_UNITS_UC_DO_R_DISTANCE_3D;
    use gc::records as rec;
    use EeFixtureOp as Op;

    let i = c.i;
    let r = unsafe {
        match c.op {
            Op::CanGetTo => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EEComplexUnit*
                i64::from(ee_sim::astar::cm_unit::ee_astar_cm_can_get_to(c.h, i[0] as i32, i[1] as i32))
            }
            Op::CalamityCount => {
                let m = gc::calamity_objects::calamity_manager();
                if m != 0 {
                    gc::calamity_objects::mgr(m).mCalamityClasses.len() as u32 as i64
                } else {
                    0
                }
            }
            Op::FxMessageType => {
                if c.h == 0 {
                    return Some(0);
                }
                i64::from(crate::lle::nemsg::message_type(c.h as usize))
            }
            Op::FxMessageLocal => {
                if c.h == 0 {
                    return Some(0);
                }
                let cur = rec::world_current_player(rec::g_world());
                if cur != 0 {
                    let slot = crate::lle::nemsg::originating_slot(c.h as usize);
                    let by_slot = gc::world::ee_gamecpp_world_player_by_slot(ptr(rec::g_world()), slot) as usize;
                    i64::from(by_slot == cur)
                } else {
                    0
                }
            }
            Op::FxMouseLock => {
                if !gc::globals::get!(gMouse).is_null() {
                    // SAFETY: gMouse is live
                    ee_base::ts::ee_ts_section_enter(rec::g_mouse_rts().mInputLock.cast());
                }
                0
            }
            Op::FxMouseUnlock => {
                if !gc::globals::get!(gMouse).is_null() {
                    // SAFETY: gMouse is live
                    ee_base::ts::ee_ts_section_leave(rec::g_mouse_rts().mInputLock.cast());
                }
                0
            }
            Op::FxMouseX => {
                c.f[0] = if !gc::globals::get!(gMouse).is_null() { rec::g_mouse_rts().mPosition.x } else { 0.0 };
                0
            }
            Op::FxMouseY => {
                c.f[0] = if !gc::globals::get!(gMouse).is_null() { rec::g_mouse_rts().mPosition.y } else { 0.0 };
                0
            }
            Op::FxModifierState => {
                (ee_base::input::ffi::ee_input_keyboard_modifiers(ee_base::input::system::system_keyboard()) & (1 | 2))
                    as i64
            }
            Op::FxTileSeenByLocal => {
                if c.h == 0 {
                    return Some(0);
                }
                i64::from(gc::map::tile_seen_by(c.h as usize, rec::world_current_player(rec::g_world())))
            }
            Op::FxCalamityClassAt => {
                let m = ptr::<c_void>(gc::calamity_objects::calamity_manager());
                if m.is_null() {
                    return Some(0);
                }
                gc::calamity_objects::ee_gamecpp_calamity_class_of(m, i[0] as u32) as usize as i64
            }
            Op::FxCastAtUnit => {
                let m = ptr::<c_void>(gc::calamity_objects::calamity_manager());
                if m.is_null() {
                    return Some(0);
                }
                i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                    m,
                    2,
                    i[0] as u32,
                    i[1] as u32,
                    i[3] as u32,
                    0,
                    0,
                    i[2] as u32,
                ))
            }
            Op::FxCastAtLocation => {
                let m = ptr::<c_void>(gc::calamity_objects::calamity_manager());
                if m.is_null() {
                    return Some(0);
                }
                i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                    m,
                    1,
                    i[0] as u32,
                    i[1] as u32,
                    0,
                    i[3] as i32,
                    i[4] as i32,
                    i[2] as u32,
                ))
            }
            Op::FxCastGlobal => {
                let m = ptr::<c_void>(gc::calamity_objects::calamity_manager());
                if m.is_null() {
                    return Some(0);
                }
                i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                    m,
                    0,
                    i[0] as u32,
                    i[1] as u32,
                    0,
                    0,
                    0,
                    i[2] as u32,
                ))
            }
            Op::FxCalamityCount => {
                let m = gc::calamity_objects::calamity_manager();
                if m != 0 {
                    gc::calamity_objects::mgr(m).mCalamities.len() as i64
                } else {
                    0
                }
            }
            Op::FxCalamityEnumAt => {
                let m = gc::calamity_objects::calamity_manager();
                if m == 0 || i[0] < 0 {
                    return Some(0);
                }
                let cal = gc::calamity_objects::mgr(m).mCalamities.get(i[0] as usize).map_or(0, |&p| p as usize);
                if cal == 0 {
                    return Some(0);
                }
                let kl = rec::cal_links(cal).mClass as usize;
                if kl == 0 {
                    return Some(0);
                }
                // SAFETY: kl is a live EECalamityClass*
                (*rec::kl_fields(kl)).mClassEnum as u32 as i64
            }
            Op::FxCalamityTimeAlive => {
                let m = gc::calamity_objects::calamity_manager();
                if m == 0 || i[0] < 0 {
                    return Some(0);
                }
                let cal = gc::calamity_objects::mgr(m).mCalamities.get(i[0] as usize).map_or(0, |&p| p as usize);
                if cal == 0 {
                    return Some(0);
                }
                // SAFETY: cal is a live EECalamity*
                (*rec::cal_fields(cal)).mTimeAlive as i32 as i64
            }
            Op::CanDelete => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EEComplexUnit*
                i64::from({ sys::ee_units_cu_body(EE_UNITS_CU_DO_CAN_DELETE, ptr(c.h as usize), 0, 0, 0) } != 0)
            }
            Op::Distance => {
                if c.h == 0 {
                    c.f[0] = 0.0;
                    return Some(0);
                }
                // SAFETY: c.h is a live EEComplexUnit*
                c.f[0] = {
                    sys::ee_units_uc_rest_f(
                        EE_UNITS_UC_DO_R_DISTANCE_3D,
                        null_mut(),
                        ptr(c.h as usize),
                        0,
                        c.f[0],
                        c.f[1],
                        c.f[2],
                    )
                };
                0
            }
            Op::PatrolAction => {
                if c.h == 0 {
                    return Some(0);
                }
                let uc = rec::unit_class(c.h as usize);
                if uc == 0 {
                    return Some(0);
                }
                let script = rec::uc_links(uc).mAIScript.raw();
                if script == 0 {
                    return Some(0);
                }
                i64::from(sys::ee_units_script_find(script as u64, K_ACTION_GET_NEXT_PATROL_POINT) != 0)
            }
            Op::FxShiftModifier => K_MODIFIER_SHIFT,
            Op::FxMapSize => {
                if rec::g_rts().mMap.is_null() {
                    0
                } else {
                    rec::world_map_rts().mSize as i64
                }
            }
            Op::FxActiveGroup => {
                let idx = rec::g_fields().mCurrentPlayer as usize;
                let cur = if idx < 17 { rec::g_rts().mPlayers[idx] as usize } else { 0 };
                if cur != 0 {
                    // SAFETY: cur is the live current EEPlayer*
                    (*ee_sim::world::player_fields::objects_of(cur as u64)).mActiveGroup.raw() as i64
                } else {
                    0
                }
            }
            // SAFETY: c.h is a live EEGroup*
            Op::FxGroupUnitCount => {
                if c.h == 0 {
                    0
                } else {
                    sys::ee_units_group_len(ptr::<_>(c.h as usize)) as i64
                }
            }
            // SAFETY: c.h is a live EEGroup*
            Op::FxGroupUnit => {
                if c.h == 0 {
                    0
                } else {
                    sys::ee_units_group_unit(ptr::<_>(c.h as usize), i[0] as i32) as usize as i64
                }
            }
            // SAFETY: c.h is a live EEComplexUnit*
            Op::FxNearestTown => {
                if c.h == 0 {
                    0
                } else {
                    sys::ee_units_cu_body(EE_UNITS_CU_DO_FIND_NEAREST_TOWN, ptr(c.h as usize), 0, 0, 0)
                }
            }
            Op::FxGoalAttackTarget => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EEUnitGoal*
                gc::unit_ai_host::ee_gamecpp_goal_attack_target(cptr::<EeUnitsGoalBase>(c.h as usize)) as usize as i64
            }
            Op::Chat => {
                gc::wstr::add_chat_text(b"TEST chat line: the chat display (EEUICChatLine)");
                1
            }
            #[cfg(not(test))]
            Op::PlayerUnit => {
                if c.h == 0 {
                    0
                } else {
                    crate::rts::units::player_unit(&mut ee_base::shim::ShimFfi, c.h as usize, i[0] as u32) as i64
                }
            }
            #[cfg(test)]
            Op::PlayerUnit => 0,
            Op::CanGather => {
                if c.h == 0 || c.h2 == 0 {
                    return Some(0);
                }
                // SAFETY: c.h and c.h2 are live EEUnit*
                i64::from(
                    {
                        sys::ee_units_eu_can_gather(
                            ptr(c.h as usize),
                            c.h2 as *mut c_void,
                            i[0],
                            i[1],
                            u8::from(i[2] != 0),
                            u8::from(i[3] != 0),
                        )
                    } != 0,
                )
            }
            Op::SeenBy => {
                if c.h == 0 || c.h2 == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EEUnit*, c.h2 is a live EEPlayer*
                i64::from(sys::ee_units_cgq_is_seen_by(c.h, c.h2, true))
            }
            Op::LastQueued => {
                if c.h == 0 {
                    return Some(0);
                }
                let queues = ee_sim::units::goals::unit_queues(c.h);
                if queues.is_empty() {
                    0
                } else {
                    // SAFETY: live goal queue of c.h
                    (*queues[0]).goals.last().map_or(0, |&goal| goal as i64)
                }
            }
            Op::FxScreenCount => {
                if gc::globals::get!(gRasterizer).is_null() {
                    0
                } else {
                    gc::rast::rast().screen_count() as i64
                }
            }
            Op::FxWindowAt => {
                let rast = gc::globals::get!(gRasterizer) as usize;
                if rast == 0 || i[0] < 0 || (i[0] as usize) >= gc::rast::rast().screen_count() as usize {
                    return Some(0);
                }
                gc::rast::rast_on(i[0] as u32).window_handle() as i64
            }
            Op::FxWindowWidth | Op::FxWindowHeight => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live GEWindow*
                {
                    let w = ee_render::ge::cppobj::plain::<ee_render::ge::smallobj::EeGeWin>(c.h as usize);
                    ee_render::ge::smallobj::ee_ge_win_size(w, c.op == Op::FxWindowHeight) as i64
                }
            }
            Op::FxViewSide => {
                let r = crate::screens::obj_direct::view_rect();
                c.f[0] = match i[0] {
                    0 => r.left,
                    1 => r.top,
                    2 => r.right,
                    _ => r.bottom,
                };
                0
            }
            #[cfg(not(test))]
            Op::FxNewCenterCamera => {
                // SAFETY: allocates an EEACenterCamera via C++ new
                {
                    crate::gamecpp::game_actions_cpp_host::ga_new(
                        crate::screens::game_actions::EE_SCREENS_GA_CENTER_CAMERA,
                    ) as usize as i64
                }
            }
            #[cfg(test)]
            Op::FxNewCenterCamera => 0,
            #[cfg(not(test))]
            Op::FxCenterCameraAt => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: the fixture owns the live camera action.
                crate::screens::game_actions_ffi::ee_screens_ga_set_location(
                    &mut *crate::screens::actions::ga_fields(c.h as usize),
                    i[0] as i32,
                    i[1] as i32,
                );
                0
            }
            #[cfg(test)]
            Op::FxCenterCameraAt => 0,
            Op::FxPickUnit => gc::picker::pick_default_at([c.f[0], c.f[1]], i[0] as i32, false) as i64,
            Op::FxPointUnitOrTile => {
                let screen = Ge2DPoint { x: c.f[0], y: c.f[1] };
                let mut tile: *mut c_void = null_mut();
                let mut out = Ge3DPoint { x: c.f[2], y: c.f[3], z: c.f[4] };
                let ok = gc::utilities::ee_gamecpp_point_unit_or_tile(
                    core::ptr::from_ref(&screen).cast(),
                    &mut tile,
                    core::ptr::from_mut(&mut out).cast(),
                    true,
                );
                c.h2 = tile as usize as u64;
                c.f[2] = out.x;
                c.f[3] = out.y;
                c.f[4] = out.z;
                i64::from(ok)
            }
            Op::FxGoalKind => {
                if c.h == 0 {
                    0
                } else {
                    ee_sim::units::goal_obj::goal_kind_at(c.h as usize) as i64
                }
            }
            // SAFETY: c.h is a live EEUnitGoal*
            Op::FxGoalGatherResource => {
                if c.h == 0 {
                    0
                } else {
                    {
                        ee_units_goal_call(
                            EE_UNITS_GOAL_GATHER_FIELDS,
                            cptr::<EeUnitsGoalBase>(c.h as usize),
                            0,
                            0,
                            null_mut(),
                        )
                    }
                }
            }
            // SAFETY: c.h is a live EEUnitGoal*
            Op::FxGoalPatrolTarget => {
                if c.h == 0 {
                    0
                } else {
                    {
                        ee_units_goal_call(
                            EE_UNITS_GOAL_PATROL_TARGET,
                            cptr::<EeUnitsGoalBase>(c.h as usize),
                            0,
                            0,
                            null_mut(),
                        )
                    }
                }
            }
            // SAFETY: c.h is a live EEUnitGoal*
            Op::FxGoalPatrolGroup => {
                if c.h == 0 {
                    0
                } else {
                    {
                        ee_units_goal_call(
                            EE_UNITS_GOAL_PATROL_GROUP,
                            cptr::<EeUnitsGoalBase>(c.h as usize),
                            0,
                            0,
                            null_mut(),
                        )
                    }
                }
            }
            Op::FxGoalLocationAt => {
                if c.h == 0 {
                    c.f[0] = 0.0;
                    return Some(0);
                }
                let pt: Ge3DPoint = sys::ee_units_location_goal_point(c.h);
                c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
                0
            }
            Op::FxGoalGroundAt => {
                if c.h == 0 {
                    c.f[0] = 0.0;
                    return Some(0);
                }
                let pt: Ge3DPoint = sys::ee_combat_ground_target_point(c.h);
                c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
                0
            }
            Op::FxBuildQueueSize => {
                if c.h == 0 {
                    0
                } else {
                    rec::cx(c.h as usize).mCitizenBuildQueue.len() as i64
                }
            }
            Op::FxBuildQueueAt => {
                if c.h == 0 || i[0] < 0 {
                    return Some(0);
                }
                rec::cx(c.h as usize)
                    .mCitizenBuildQueue
                    .get(i[0] as usize)
                    .copied()
                    .flatten()
                    .map_or(0, |id| rec::unit_handle_opt(Some(id)) as i64)
            }
            Op::FxCalamityClassEnum => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EECalamityClass*
                (*rec::kl_fields(c.h as usize)).mClassEnum as u32 as i64
            }
            Op::FxCalamityClassTarget => {
                if c.h == 0 {
                    return Some(0);
                }
                // SAFETY: c.h is a live EECalamityClass*
                let kind = { (*rec::kl_fields(c.h as usize)).mClassEnum };
                #[allow(clippy::unnecessary_cast)]
                let target = ee_sim::tech::calamity_class::ee_calamity_class_target_kind(kind as i32);
                target as i32 as i64
            }
            Op::FxLobbyOpen => i64::from(crate::won_glue::ee_app_won_lobby_state(0)),
            _ => return None,
        }
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSim`] cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sim`.
pub fn sim_direct(op: EeSimDriverSim, p: usize, a: &[i64; 6], _f: &[f32; 4]) -> Option<i64> {
    use gc::records as rec;
    use EeSimDriverSim as O;

    let r = unsafe {
        match op {
            O::PhysicsRandom => {
                let phys = gc::globals::get!(gPhysics) as *mut crate::physics::EePhysicsObject;
                if !phys.is_null() {
                    // SAFETY: phys is live
                    core::ptr::addr_of_mut!((*phys).random) as usize as i64
                } else {
                    0
                }
            }
            O::MiniMapSnapshot => {
                let mm = gc::globals::get!(gMiniMap) as *const crate::rts::minimap::EeRtsMiniMapFields;
                if let Some(mm) = mm.as_ref().filter(|_| ee_sim::app::capture::ee_app_capture_active()) {
                    if let Some(map) = mm.mRust.as_ref() {
                        let pitch = mm.mPixelsPerRow as usize;
                        // The locked unit surface has 64 rows, with optional padding.
                        let pixels =
                            (!mm.mPixels.is_null()).then(|| std::slice::from_raw_parts(mm.mPixels, pitch * 64));
                        crate::app::world_capture::ee_app_capture_minimap_snapshot(map, pixels, pitch);
                    }
                }
                0
            }
            O::DmPhysLastOos => {
                let phys = gc::globals::get!(gPhysics) as *const crate::physics::EePhysicsObject;
                if phys.is_null() {
                    0
                } else {
                    // SAFETY: gPhysics is live
                    (*phys).members.mLastOutOfSynchChecksum as i64
                }
            }
            O::DmPhysSetLastOos => {
                let phys = gc::globals::get!(gPhysics) as *mut crate::physics::EePhysicsObject;
                if !phys.is_null() {
                    // SAFETY: gPhysics is live
                    (*phys).members.mLastOutOfSynchChecksum = a[0] as u32;
                }
                0
            }
            O::DmPhysInputs => {
                let phys = gc::globals::get!(gPhysics) as *const crate::physics::EePhysicsObject;
                if phys.is_null() {
                    0
                } else {
                    // SAFETY: gPhysics is live
                    (*phys).members.mInputMessagesProcessed as i64
                }
            }
            O::DmTownHullCount => {
                if p == 0 {
                    return Some(0);
                }
                let pts =
                    ee_sim::astar::area::ee_astar_area_hull_points(&*cptr::<ee_sim::astar::area::EeAStarAreaRecord>(p));
                pts.len() as u32 as i64
            }
            O::DmTownHullX => {
                if p == 0 || a[0] < 0 {
                    return Some(0);
                }
                let pts =
                    ee_sim::astar::area::ee_astar_area_hull_points(&*cptr::<ee_sim::astar::area::EeAStarAreaRecord>(p));
                pts.get(a[0] as u32 as usize).map_or(0, |pt| pt.x as i64)
            }
            O::DmTownHullY => {
                if p == 0 || a[0] < 0 {
                    return Some(0);
                }
                let pts =
                    ee_sim::astar::area::ee_astar_area_hull_points(&*cptr::<ee_sim::astar::area::EeAStarAreaRecord>(p));
                pts.get(a[0] as u32 as usize).map_or(0, |pt| pt.y as i64)
            }
            O::DmCxCommand => {
                if p == 0 {
                    return Some(-1);
                }
                let cmd = ee_sim::ids::ActionHandle::opt_raw(rec::cx(p).mCommand) as *const u32;
                if !cmd.is_null() {
                    // SAFETY: cmd is a live EEUnitAction* (first field mType: u32)
                    *cmd as i32 as i64
                } else {
                    -1
                }
            }
            O::DmCxAffectingUnitId => {
                let Some(effect) = unit_effect(p, a[0], true) else { return Some(0) };
                let unit = crate::screens::area_effect_obj::fields(effect).mUnit as usize;
                rec::try_with_unit(unit, |u| i64::from(u.rts.mUnitID)).unwrap_or(0)
            }
            O::PlayerSetStance => {
                if p == 0 || a[0] == 0 {
                    return Some(0);
                }
                let has_map = !rec::g_rts().mMap.is_null();
                let refs = ee_sim::units::player::ee_units_player_refs(cptr(p));
                // SAFETY: p and a[0] are live EEPlayer*
                {
                    ee_sim::units::player_diplomacy::ee_units_player_diplomacy(
                        &refs,
                        0,
                        ptr(a[0] as usize),
                        0,
                        has_map,
                    );
                }
                0
            }
            O::ClassStep => {
                if p == 0 || a[0] == 0 {
                    return Some(0);
                }
                let pm = rec::uc_links(p).mPhysicsModel.as_ptr().cast::<i32>();
                if pm.is_null() {
                    return Some(0);
                }
                // SAFETY: pm is a live EEPhysicsModel* (mKind is its first field) and a[0] is a live EEComplexUnit*
                sys::ee_units_pm_step0(*pm, ptr(a[0] as usize));
                0
            }
            O::GroupCommandSweep => {
                sys::ee_units_group_command_sweep();
                0
            }
            O::DmCxAeCount => {
                if p == 0 {
                    0
                } else {
                    rec::cx(p).mAreaEffects.len() as i64
                }
            }
            O::DmCxAffectingCount => {
                if p == 0 {
                    0
                } else {
                    rec::cx(p).mAffectingAreaEffects.len() as i64
                }
            }
            O::DmCalClass => {
                if p == 0 {
                    return Some(-1);
                }
                let cl = rec::cal_links(p).mClass as usize;
                if cl != 0 {
                    // SAFETY: cl is a live EECalamityClass*
                    (*rec::kl_fields(cl)).mClassEnum as i64
                } else {
                    -1
                }
            }
            O::DmCalTileX => {
                if p == 0 {
                    0
                } else {
                    rec::cal_tile(p)[0] as i64
                }
            }
            O::DmCalTileY => {
                if p == 0 {
                    0
                } else {
                    rec::cal_tile(p)[1] as i64
                }
            }
            O::DmMapRegions => {
                let m = rec::g_rts().mMap as usize;
                if m != 0 {
                    // SAFETY: m is the live EEMap*
                    crate::rts::map::map_ref(m).unit_regions_handle() as i64
                } else {
                    0
                }
            }
            O::PlayerAddPendingUnits => {
                if p != 0 {
                    gc::h(gc::O::PlAddPendingUnits, p, &[0, 1]);
                }
                0
            }
            O::SetScenarioDialogs => {
                gc::globals::set!(gScenarioSimDialogs, a[0] != 0);
                0
            }
            O::DialogShowing => {
                let sm = rec::g_fields().mScenarioManager as usize;
                i64::from(
                    gc::globals::get!(gScenarioSimDialogs)
                        && ee_sim::ids::ScenarioManagerId::from_raw(sm as u64)
                            .and_then(|mid| {
                                ee_sim::scenario::store::with_manager(mid, |mgr| mgr.fields.mIsShowingDialog)
                            })
                            .unwrap_or(false),
                )
            }
            O::DmCxWpCount => {
                if p == 0 {
                    return Some(0);
                }
                rec::try_with_unit(p, |u| u.waypoints.as_deref().map_or(0, |wp| wp.len() as i64)).unwrap_or(0)
            }
            O::DmCxFrame => {
                if p == 0 {
                    return Some(0);
                }
                rec::try_with_unit(p, |u| u.physical_model.frame as i64).unwrap_or(0)
            }
            O::DmCxQueues => {
                if p == 0 {
                    0
                } else {
                    ee_sim::units::goals::unit_queues(p as u64).len() as i32 as i64
                }
            }
            O::DmCxQueueSize => {
                if p == 0 || a[0] < 0 {
                    return Some(0);
                }
                let queues = ee_sim::units::goals::unit_queues(p as u64);
                let Some(&q) = queues.get(a[0] as usize) else {
                    return Some(0);
                };
                // SAFETY: live goal queue
                (*q).len() as i64
            }
            O::DmCxGoal => {
                if p == 0 || a[0] < 0 || a[1] < 0 {
                    return Some(0);
                }
                let queues = ee_sim::units::goals::unit_queues(p as u64);
                let Some(&q) = queues.get(a[0] as usize) else {
                    return Some(0);
                };
                // SAFETY: live goal queue and valid index
                (*q).goal(a[1] as usize).unwrap_or(0) as i64
            }
            O::DmCxContactHead => {
                if p == 0 {
                    return Some(0);
                }
                ee_sim::world::unit::contact_cursor::first_of(p as u64) as i64
            }
            O::DmNodeNext => {
                if p == 0 {
                    return Some(0);
                }
                ee_sim::world::unit::contact_cursor::next(p as u64) as i64
            }
            O::DmNodeUnitId => {
                if p == 0 {
                    return Some(0);
                }
                let u = ee_sim::world::unit::contact_cursor::data(p as u64) as usize;
                if u != 0 {
                    rec::rts(u).mUnitID as u32 as i64
                } else {
                    0
                }
            }
            O::DmUnitSize => core::mem::offset_of!(ee_sim::world::unit::Unit, complex) as i64,
            O::DmCxSize => {
                (core::mem::offset_of!(ee_sim::world::unit::Unit, physical_model)
                    + core::mem::size_of::<ee_sim::world::unit::UnitPhysicalModel>()) as i64
            }
            _ => return None,
        }
    };
    Some(r)
}

/// Copy just the effect identity under the unit borrow. The effect store and
/// the owner unit are accessed separately, never with the world still held.
fn unit_effect(unit: usize, index: i64, affecting: bool) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    if unit == 0 {
        return None;
    }
    gc::records::try_with_unit(unit, |u| {
        let effects = if affecting { &u.complex.mAffectingAreaEffects } else { &u.complex.mAreaEffects };
        effects.items().get(index).map(|item| *item as usize)
    })
    .flatten()
    .filter(|&item| item != 0)
}

/// Floating-point simulation probes. Missing units and rows read as zero.
pub fn sim_direct_float(op: EeSimDriverSim, p: usize, a: &[i64; 6]) -> Option<f64> {
    use EeSimDriverSim as O;
    Some(match op {
        O::DmCxAeX | O::DmCxAeY => {
            let Some(effect) = unit_effect(p, a[0], false) else { return Some(0.0) };
            let point = crate::screens::area_effect_obj::fields(effect).mLocation;
            f64::from(if op == O::DmCxAeX { point.x } else { point.y })
        }
        O::DmCxWpX | O::DmCxWpY | O::DmCxWpZ | O::DmCxWpDistance | O::DmCxWpStart => {
            if p == 0 || a[0] < 0 {
                return Some(0.0);
            }
            gc::records::try_with_unit(p, |u| {
                let wp = u.waypoints.as_deref()?.get(a[0] as usize)?;
                Some(f64::from(match op {
                    O::DmCxWpX => wp.location[0],
                    O::DmCxWpY => wp.location[1],
                    O::DmCxWpZ => wp.location[2],
                    O::DmCxWpDistance => wp.distance,
                    _ => wp.start_distance,
                }))
            })
            .flatten()
            .unwrap_or(0.0)
        }
        _ => return None,
    })
}

/// Direct Rust answers for [`EeSimDriverSed`] cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed`.
pub fn sed_direct(op: EeSimDriverSed, p: usize, a: &[i64; 6], f: &[f32; 4], s: Option<&[u8]>) -> Option<i64> {
    use ee_sim::units::ghost_more::EE_UNITS_GHOST_M_DO_SET_FARM_SLOT_TILE;
    use gc::records as rec;
    use EeSimDriverSed as O;

    let r = unsafe {
        match op {
            O::TriggerStoring => i64::from(gc::globals::get!(gB4C3220)),
            O::ClickSetMessage => {
                if p != 0 {
                    // SAFETY: p is a live EEARust*
                    (*crate::screens::actions::ga_fields(p)).mMessage = ptr(a[0] as usize);
                }
                0
            }
            #[cfg(not(test))]
            O::LassoSelectInRectangle => {
                if p == 0 {
                    return Some(0);
                }
                let r = ee_base::math::types::GeRectangle { bottom: f[3], left: f[0], right: f[2], top: f[1] };
                // SAFETY: p is a live EESEALasso*
                {
                    crate::screens::game_actions_ffi::ee_screens_ga_select_in_rectangle(
                        &mut *crate::screens::actions::ga_fields(p),
                        &r,
                    );
                }
                0
            }
            O::SpecFOpen => {
                if p == 0 {
                    return Some(0);
                }
                let mode = std::ffi::CString::new(s.unwrap_or(&[])).unwrap_or_default();
                ee_base::fs::CppFile(ptr(p)).as_file_mut().fopen(&mode) as i64
            }
            #[cfg(not(test))]
            O::PostAction => {
                crate::screens::actions_ffi::ee_screens_actions_post(ptr(p));
                0
            }
            #[cfg(test)]
            O::PostAction => 0,
            O::GhostSetPosition => {
                if p == 0 {
                    return Some(0);
                }
                // p is the ghost's id (`to_raw`)
                ee_sim::units::obj_fields::with_ghost_mut(p as u64, |g| {
                    g.transformation.m[0][3] = f[0];
                    g.transformation.m[1][3] = f[1];
                    g.transformation.m[2][3] = f[2];
                });
                0
            }
            O::SpecNew => ee_base::fs::path_obj::spec_object_new() as usize as i64,
            O::SpecSetDirectoryStartup => {
                if p == 0 {
                    return Some(0);
                }
                let sub = s.unwrap_or(&[]);
                let mut file = ee_base::fs::CppFile(ptr(p));
                if let ee_base::fs::spec::FsFileMut::Spec(spec) = file.as_file_mut() {
                    spec.directory.assign(ee_base::ustring::startup_path(true));
                    spec.directory.append_bytes(sub);
                }
                0
            }
            O::SpecSetFile => {
                if p != 0 {
                    gc::server_direct::file_set_file(p, s.unwrap_or(&[]));
                }
                0
            }
            O::SpecOpenWrite => {
                if p == 0 {
                    0
                } else {
                    ee_base::fs::CppFile(ptr(p)).open(2) as i64
                }
            }
            O::MouseSetPosition => {
                if !gc::globals::get!(gMouse).is_null() {
                    rec::g_mouse_rts().mPosition = Ge2DPoint { x: f[0], y: f[1] };
                }
                0
            }
            O::MapGetTile => gc::map::map_tile(gc::map::world_map(), a[0] as i32 as i64, a[1] as i32 as i64) as i64,
            O::OptionsPlayerColor => {
                let slot = gc::global_objects::opt_slot(rec::world_options_ptr(rec::g_world()), a[0] as u32)
                    as *const crate::app::game_options::EeAppOptionsPlayerFields;
                if slot.is_null() {
                    0
                } else {
                    // SAFETY: slot is a valid player slot in gWorld.mGameOptions
                    (*slot).mColor as i64
                }
            }
            O::OptionsPlayerB36 => {
                let slot = gc::global_objects::opt_slot(rec::world_options_ptr(rec::g_world()), a[0] as u32)
                    as *const crate::app::game_options::EeAppOptionsPlayerFields;
                if slot.is_null() {
                    0
                } else {
                    // SAFETY: slot is a valid player slot in gWorld.mGameOptions
                    i64::from((*slot).mB36)
                }
            }
            O::GhostsChanged => {
                gc::globals::set!(gGhostUnitsChanged, true);
                0
            }
            O::GhostCreate => {
                if a[1] < 0 || (a[1] as usize) >= 17 {
                    return Some(0);
                }
                let pl = rec::g_player(a[1] as usize) as *mut c_void;
                // SAFETY: pl is gWorld.mPlayers[a[1]]
                sys::ee_units_ghost_create(a[0] as i32 as i64, pl, f[2], 0);
                0
            }
            O::GhostLocationToTile => {
                if p == 0 {
                    return Some(0);
                }
                // p is the ghost's id (`to_raw`): its tile worked out from a copy, then stored
                let Some(g) = rec::ghost(p as u64) else { return Some(0) };
                let (mut x, mut y) = (g.fields.mTileX, g.fields.mTileY);
                ee_sim::units::uck_dispatch::game::location_to_tile(
                    g.fields.class_handle(),
                    [f[0], f[1], f[2]],
                    &mut x,
                    &mut y,
                );
                ee_sim::units::obj_fields::with_ghost_mut(p as u64, |g| (g.fields.mTileX, g.fields.mTileY) = (x, y));
                0
            }
            // SAFETY: p is a live EEPlayer*
            O::PlayerResourceCap => {
                if p == 0 || a[0] < 0 || (a[0] as usize) >= 7 {
                    0
                } else {
                    (*rec::pl_saved(p)).mResourceCaps[a[0] as usize] as i64
                }
            }
            // SAFETY: p is a live EEPlayer*
            O::PlayerEnemy => {
                if p == 0 || a[0] < 0 || (a[0] as usize) >= 17 {
                    0
                } else {
                    (*rec::pl_saved(p)).mEnemies[a[0] as usize] as i32 as i64
                }
            }
            O::GhostUnitType => {
                if p == 0 {
                    return Some(0);
                }
                let uc = rec::ghost(p as u64).map_or(0, |g| g.fields.class_handle()) as usize;
                if uc == 0 {
                    0
                } else {
                    rec::uc(uc).mUnitType as i32 as i64
                }
            }
            O::GhostTileSize => {
                if p == 0 {
                    return Some(0);
                }
                let uc = rec::ghost(p as u64).map_or(0, |g| g.fields.class_handle()) as usize;
                if uc == 0 {
                    0
                } else {
                    rec::uc(uc).mTileSize as i64
                }
            }
            O::GhostSetFarmSlot => {
                if p == 0 {
                    return Some(0);
                }
                {
                    sys::ee_units_ghost_more(
                        EE_UNITS_GHOST_M_DO_SET_FARM_SLOT_TILE,
                        p as u64,
                        null_mut(),
                        i64::from(a[0] as i32),
                        0,
                    );
                }
                0
            }
            #[cfg(not(test))]
            O::SeaNew => {
                // SAFETY: allocates EEARust(EE_SCREENS_GA_EDITOR_WHOLE), binds and begins EeScreensSewAction
                {
                    let act = crate::gamecpp::game_actions_cpp_host::ga_new(
                        crate::screens::game_actions::EE_SCREENS_GA_EDITOR_WHOLE,
                    );
                    let w = crate::screens::editor_whole_ffi::ee_screens_sew_new(
                        act,
                        a[0] as u32,
                        ptr(p),
                        a[1] as i32,
                        a[2] as i32,
                        a[3] as i32,
                        a[4] as i32,
                    );
                    (*crate::screens::actions::ga_fields(act as usize)).mAction = w.clone();
                    if let Some(ref w) = w {
                        crate::screens::editor_whole_ffi::ee_screens_sew_begin(w);
                    }
                    act as usize as i64
                }
            }
            #[cfg(not(test))]
            O::ClickNew => {
                // SAFETY: allocates EESEAMouseClick
                {
                    crate::gamecpp::game_actions_cpp_host::ga_new(
                        crate::screens::game_actions::EE_SCREENS_GA_EDITOR_CLICK,
                    ) as usize as i64
                }
            }
            #[cfg(not(test))]
            O::TsClickNew => {
                // SAFETY: allocates EESETSAMouseClick
                {
                    crate::gamecpp::game_actions_cpp_host::ga_new(
                        crate::screens::game_actions::EE_SCREENS_GA_TRIGGER_CLICK,
                    ) as usize as i64
                }
            }
            #[cfg(not(test))]
            O::LassoNew => {
                // SAFETY: allocates EESEALasso
                {
                    crate::gamecpp::game_actions_cpp_host::ga_new(
                        crate::screens::game_actions::EE_SCREENS_GA_EDITOR_LASSO,
                    ) as usize as i64
                }
            }
            #[cfg(not(test))]
            O::ClickExecute => {
                if p == 0 {
                    return Some(0);
                }
                // SAFETY: p is a live EEARust*
                {
                    crate::screens::game_actions_ffi::ee_screens_ga_click_execute(
                        &mut *crate::screens::actions::ga_fields(p),
                        f[0],
                        f[1],
                        false,
                        0,
                        a[0] != 0,
                        0.0,
                        false,
                    );
                }
                0
            }
            O::LassoSetSelect => {
                if p == 0 {
                    return Some(0);
                }
                let rect = ee_base::math::types::GeRectangle { bottom: f[3], left: f[0], right: f[2], top: f[1] };
                // SAFETY: p is a live EEARust*; rect is live
                {
                    (*crate::screens::actions::ga_fields(p)).mMessage =
                        gc::msg_objs::ee_gamecpp_msg_select_units(rect, a[0] as i32, a[1] as u8);
                }
                0
            }
            #[cfg(not(test))]
            O::QuickSaveNew => crate::gamecpp::game_actions_cpp_host::ga_new_with(
                crate::screens::game_actions::EE_SCREENS_GA_EDITOR_QUICK,
                |action| action.name.assign_bytes(s.unwrap_or_default()),
            ) as usize as i64,
            O::TerrainColorType => {
                let t = ee_data::db_tables::terrains().at(a[0] as i32 as u32 as usize)
                    as *const ee_data::tables::EeDataTerrainFields;
                if t.is_null() {
                    0
                } else {
                    // SAFETY: valid terrain index
                    (*t).mColorType as i64
                }
            }
            _ => return None,
        }
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSed`] text cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed_text`.
pub fn sed_direct_text(op: EeSimDriverSed, p: usize, a: i64, s: Option<&str>) -> Option<Vec<u8>> {
    use EeSimDriverSed as O;

    Some(match op {
        O::SaveTextName => {
            let text = s.unwrap_or("").as_bytes();
            let bytes = text.split(|&b| b == 0).next().unwrap_or_default();
            gc::persist_text::save_text_name(bytes, text.len() as u32, a != 0)
        }
        O::EditorSaveName => gc::persist_text::quick_save_name(crate::sim_driver::sim_host::extension(1).as_bytes()),
        O::PlayerName => ee_sim::units::player_objects::player_name(p as u64),
        O::PlayerCivilizationFile => ee_sim::units::player_objects::player_civ_file(p as u64),
        O::SmMediaSection => ee_sim::ids::ScenarioManagerId::from_raw(p as u64)
            .and_then(|mid| {
                ee_sim::scenario::store::with_manager_mut(mid, |mgr| mgr.media_strings.section(a as usize).bytes_vec())
            })
            .unwrap_or_default(),
        O::StartupPath => {
            let vol = ee_base::ustring::startup_path(false).bytes();
            let dir = ee_base::ustring::startup_path(true).bytes();
            [vol, dir].concat()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;

    #[test]
    fn editor_save_names_keep_the_scenario_extension_and_c_string_boundary() {
        use EeSimDriverSed::{EditorSaveName, SaveTextName};
        assert_eq!(sed_direct_text(EditorSaveName, 0, 0, None).unwrap(), b"EEQuickSave.scn");
        let name = |keep, text| sed_direct_text(SaveTextName, 0, keep, Some(text)).unwrap();
        assert_eq!(name(0, "a.scn"), b"a.txt");
        assert_eq!(name(0, "ab\0long"), b"abtxt");
        assert_eq!(name(1, "ab\0long"), b"ab");
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(K_ACTION_GET_NEXT_PATROL_POINT, 8020);
        assert_eq!(K_MODIFIER_SHIFT, 1);
    }

    #[test]
    fn shift_modifier_direct() {
        let mut call = EeFixtureCall {
            op: EeFixtureOp::FxShiftModifier,
            h: 0,
            h2: 0,
            i: [0; 6],
            f: [0.0; 6],
            s: null(),
            ids: null(),
            n: 0,
            sink: null_mut(),
        };
        assert_eq!(fixture_direct(&mut call), Some(1));
    }

    #[test]
    fn scripted_placements_share_the_live_tools_and_reject_retired_tabs() {
        use crate::screens::mouse_modes::{EeScreensSeUnitParts as Parts, UnitPartsOwner};
        use std::sync::Arc;
        assert!(Parts::lookup(0).is_none());
        let mut active = Arc::new(UnitPartsOwner::take(Parts::register()));
        let retained = Arc::clone(&active);
        let id = active.id();
        let tools = Parts::lookup(id).unwrap();
        assert_eq!(tools.wall.editor_tab(), Some(id));
        assert_eq!(tools.gate.editor_tab(), Some(id));
        tools.wall.set(|w| w.start.x = 17.5);
        tools.gate.set(|g| g.direction = 3);
        let call = Parts::lookup(id).unwrap();
        active = Arc::new(UnitPartsOwner::take(Parts::register()));
        assert!(Parts::lookup(id).is_some());
        drop(retained);
        assert!(Parts::lookup(id).is_none());
        assert_eq!(call.wall.snapshot().start.x, 17.5);
        assert_eq!(call.gate.snapshot().direction, 3);
        let next = active.id();
        assert_ne!(next, id);
        assert_eq!(Parts::lookup(next).unwrap().wall.snapshot().start.x, -99.0);
        drop(active);
        assert!(Parts::lookup(next).is_none());
    }

    #[test]
    fn null_handles_return_defaults_without_panicking() {
        let mk = |op| EeFixtureCall {
            op,
            h: 0,
            h2: 0,
            i: [0; 6],
            f: [0.0; 6],
            s: null(),
            ids: null(),
            n: 0,
            sink: null_mut(),
        };
        for op in [
            EeFixtureOp::CanGetTo,
            EeFixtureOp::FxMessageType,
            EeFixtureOp::FxMessageLocal,
            EeFixtureOp::FxMouseX,
            EeFixtureOp::FxMouseY,
            EeFixtureOp::FxTileSeenByLocal,
            EeFixtureOp::FxCalamityCount,
            EeFixtureOp::FxCalamityEnumAt,
            EeFixtureOp::FxCalamityTimeAlive,
            EeFixtureOp::CanDelete,
            EeFixtureOp::Distance,
            EeFixtureOp::PatrolAction,
            EeFixtureOp::FxMapSize,
            EeFixtureOp::FxActiveGroup,
            EeFixtureOp::FxGroupUnitCount,
            EeFixtureOp::FxGroupUnit,
            EeFixtureOp::FxNearestTown,
            EeFixtureOp::FxGoalAttackTarget,
            EeFixtureOp::CanGather,
            EeFixtureOp::SeenBy,
            EeFixtureOp::LastQueued,
            EeFixtureOp::FxScreenCount,
            EeFixtureOp::FxWindowAt,
            EeFixtureOp::FxWindowWidth,
            EeFixtureOp::FxWindowHeight,
            EeFixtureOp::FxGoalKind,
            EeFixtureOp::FxBuildQueueSize,
            EeFixtureOp::FxBuildQueueAt,
        ] {
            let mut c = mk(op);
            assert_eq!(fixture_direct(&mut c), Some(0), "fixture_direct({op:?})");
        }

        let zeros = [0i64; 6];
        let fzeros = [0.0f32; 4];
        for op in [
            EeSimDriverSim::MiniMapSnapshot,
            EeSimDriverSim::DmPhysLastOos,
            EeSimDriverSim::DmPhysInputs,
            EeSimDriverSim::DmTownHullCount,
            EeSimDriverSim::DmTownHullX,
            EeSimDriverSim::DmTownHullY,
            EeSimDriverSim::DmCxAffectingUnitId,
            EeSimDriverSim::DmCxAeCount,
            EeSimDriverSim::DmCxWpCount,
            EeSimDriverSim::DmCxQueues,
            EeSimDriverSim::DmCxQueueSize,
            EeSimDriverSim::DmCxGoal,
            EeSimDriverSim::DmMapRegions,
            EeSimDriverSim::DialogShowing,
            EeSimDriverSim::DmNodeUnitId,
        ] {
            assert_eq!(sim_direct(op, 0, &zeros, &fzeros), Some(0), "sim_direct({op:?})");
        }
        assert_eq!(sim_direct(EeSimDriverSim::DmCxCommand, 0, &zeros, &fzeros), Some(-1));
        assert_eq!(sim_direct(EeSimDriverSim::DmCalClass, 0, &zeros, &fzeros), Some(-1));
        assert_eq!(sim_direct_float(EeSimDriverSim::DmCxAeX, 0, &zeros), Some(0.0));
        assert_eq!(sim_direct_float(EeSimDriverSim::DmCxWpX, 0, &zeros), Some(0.0));

        for op in [
            EeSimDriverSed::GhostSetPosition,
            EeSimDriverSed::OptionsPlayerColor,
            EeSimDriverSed::PlayerResourceCap,
            EeSimDriverSed::PlayerEnemy,
            EeSimDriverSed::GhostUnitType,
        ] {
            assert_eq!(sed_direct(op, 0, &zeros, &fzeros, None), Some(0), "sed_direct({op:?})");
        }
        for op in [EeSimDriverSed::PlayerName, EeSimDriverSed::PlayerCivilizationFile, EeSimDriverSed::SmMediaSection] {
            assert_eq!(sed_direct_text(op, 0, 0, None), Some(Vec::new()), "sed_direct_text({op:?})");
        }
    }
}
