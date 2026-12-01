//! EEGameOps.cpp's cases answered in Rust (game core round 25): the units', unit classes', players', world's, map's,
//! effects' and sounds' calls and members the gamecpp bodies ask through [`super::h`] and [`super::hd`]. Each arm is
//! the C++ statement it replaced, with its casts (`long` is `c_long`): a record read or write, or the Rust export the
//! C++ member forwarded to. None: the C++ answers. The tests run no C++ (and none of these exports), so there every
//! operation is left to the test's own panic.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use super::{O, P};

/// The integer answer of `op` (`ee_gamecpp`'s), None when it is not one of these.
#[cfg(not(test))]
pub(super) fn int(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<i64> {
    imp::int(op, p, a, f)
}

/// The float answer of `op` (`ee_gamecpp_f`'s).
#[cfg(not(test))]
pub(super) fn float(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<f64> {
    imp::float(op, p, a, f)
}

#[cfg(test)]
pub(super) fn int(_: O, _: P, _: &[i64; 8], _: &[f32; 8]) -> Option<i64> {
    None
}

#[cfg(test)]
pub(super) fn float(_: O, _: P, _: &[i64; 8], _: &[f32; 8]) -> Option<f64> {
    None
}

#[cfg(not(test))]
mod imp {
    use std::ffi::{c_long, c_ulong, c_void};

    use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, GeTransformation, U2DPointFloat};
    use ee_render::gfx::effect_reads::{model_radius, Gobj, GraphicEffect};
    use ee_render::gfx::effect_state::EeGfxEffectRecord;
    use ee_render::gfx::ffi_manager::{ee_gfx_manager_destroy, ee_gfx_manager_find, EeGfxEffectManager};
    use ee_sim::world::layout::layout;
    use ee_sim::world::view::{UnitView, WorldRead};

    use super::super::records as rec;
    use super::super::{map, rast, O, P};

    extern "C" {
        fn ee_units_unit_call(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
        fn ee_units_eu_take_hit(unit: *mut c_void, attacker: *mut c_void, damage: i64, player: u32, mode: i64);
        fn ee_units_eu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        fn ee_units_cu_tiny(
            what: i32,
            unit: *mut c_void,
            a: *const c_void,
            b: i64,
            c: i64,
            x: f32,
            y: f32,
            z: f32,
        ) -> i64;
        fn ee_units_cu_more(
            what: i32,
            unit: *mut c_void,
            a: i64,
            b: i64,
            c: i64,
            x: f32,
            y: f32,
            z: f32,
            out_x: *mut f32,
            out_y: *mut f32,
        ) -> f32;
        fn ee_units_cu_outermost_carrier(unit: *mut c_void) -> *mut c_void;
        fn ee_units_cu_set_velocity(unit: *const c_void, cx: *mut c_void, value: f32);
        fn ee_units_waypoints_len(list: *const c_void) -> usize;
        fn ee_units_waypoints_next(unit: u64) -> i32;
        fn ee_units_waypoints_start(list: *const c_void, out: *mut f32, length: *mut f32) -> i32;
        fn ee_units_waypoints_drop(unit: u64);
        fn ee_units_group_tell(g: *mut c_void, unit: *mut c_void, location: *const [f32; 3]);
        fn ee_units_unit_set_goal(unit: u64, goal: u64, keep: bool, index: i32);
        fn ee_units_ucp_call(what: i32, class: *mut c_void, unit: *mut c_void, a: u64, b: i64) -> i64;
        fn ee_units_ub_body(what: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> i64;
        fn ee_units_cgq_find_drop_location(unit: u64, target: u64, point: *mut [f32; 3]) -> u64;
        fn ee_units_goal_new_point(kind: u8, arg: bool, op: i32, x: f32, y: f32, z: f32) -> *mut c_void;
        fn ee_units_goal_new_call(
            kind: u8,
            arg: bool,
            op: i32,
            a: u64,
            b: u64,
            i0: i64,
            i1: i64,
            i2: i64,
        ) -> *mut c_void;
        fn ee_units_goal_new_location(
            arg: bool,
            x: f32,
            y: f32,
            z: f32,
            forced_move: bool,
            should_face: bool,
            yaw: f32,
            auto_waypoint: bool,
            group_path_state: u8,
        ) -> *mut c_void;
        fn ee_units_uck_call(what: i32, class: *mut c_void, unit: *mut c_void, a: u64, b: i64, c: i64, f: f32) -> i64;
        fn ee_units_uck_dispatch(
            row: usize,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut f32,
        ) -> i64;
        fn ee_units_uc_rest(
            what: i32,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut c_void,
        ) -> i64;
        fn ee_units_ucn_height_at(class: u64, unit: u64, x: f32, y: f32, z: f32) -> f32;
        fn ee_units_player_virtual(
            refs: *const c_void,
            op: i32,
            object: *mut c_void,
            a: i64,
            b: i64,
            base: bool,
        ) -> i64;
        fn ee_units_player_units(refs: *const c_void, what: u32, unit: *mut c_void, a: bool, b: bool) -> c_long;
        fn ee_units_player_pay(player: *mut c_void, tech: *mut c_void, unit_type: c_long, fraction: f32);
        fn ee_units_player_rest(player: *mut c_void, what: u32, a: u64, b: i64, c: i64) -> i64;
        fn ee_units_selection(
            player: *mut c_void,
            op: i32,
            unit: *mut c_void,
            id: i64,
            ids: *const c_long,
            n: usize,
            flag: bool,
            flag2: bool,
        ) -> bool;
        fn ee_units_off_map_info(lists: *mut c_void, unit: u64) -> *mut ee_sim::units::player_lists::EeUnitsOffMapInfo;
        fn ee_units_uu_compute_sound(
            volume: f32,
            location: *const [f32; 3],
            volume_out: *mut f32,
            pan: *mut f32,
            pitch: *mut f32,
        );
        fn ee_screens_aem_find(
            manager: *mut c_void,
            kind: c_long,
            x: f32,
            y: f32,
            player: c_ulong,
            mode: bool,
            exclude: *mut c_void,
        ) -> *mut c_void;
        fn ee_screens_aem_create(manager: usize, index: u64, unit: usize) -> usize;
        fn ee_screens_ae_dereference(effect: *mut c_void);
        fn ee_screens_ae_radius(effect: usize) -> f32;
        fn ee_screens_ael_add(list: *mut c_void, effect: *mut c_void);
        fn ee_screens_ael_remove(list: *mut c_void, kind: c_long) -> bool;
        fn ee_contagion_manager_create(m: *mut c_void, functor: u64, calamity: u64, target: u64) -> c_long;
        fn ee_contagion_manager_destroy(m: *mut c_void, id: c_long) -> bool;
        fn ee_contagion_manager_helper(m: *const c_void, id: c_long) -> *mut c_void;
        fn ee_unit_sets_contains(index: usize, unit_type: u32) -> bool;
        fn ee_astar_cmq_unit_region_id(r: *const c_void, unit: u64, kind: c_long) -> u16;
        fn ee_astar_cmq_region_id(r: *const c_void, x: c_long, y: c_long, kind: c_long) -> u16;
        fn ee_gfx_geffect_get(index: c_ulong) -> *mut c_void;
        fn ee_sound_manager_play_node(
            m: *const c_void,
            sample: u32,
            volume: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> *mut c_void;
        fn ee_sound_manager_play(
            m: *const c_void,
            sample: u32,
            volume: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> u32;
        fn ee_sound_manager_unload(m: *const c_void, id: u32) -> i32;
        fn ee_sound_manager_stop_node(m: *const c_void, node: *mut c_void, flag: bool) -> i32;
        fn ee_sound_manager_node_set_parameters(
            m: *const c_void,
            node: *mut c_void,
            volume: f32,
            pan: f32,
            pitch: f32,
        ) -> i32;
        fn ee_sound_node_reference(node: *mut c_void);
        fn ee_sound_node_dereference(node: *mut c_void);
        fn ee_ge_tm_is_valid(mesh: *const c_void, x: c_ulong, y: c_ulong, tile: bool) -> bool;
        fn ee_fs_file_open(file: *mut c_void, access: c_ulong) -> c_long;
        fn ee_fs_file_close(file: *mut c_void) -> c_long;
        fn ee_fs_read_ulong(file: *mut c_void, value: *mut c_ulong) -> c_long;
        fn ee_rtsphyscpp_random(physics: usize) -> f32;
        fn ee_error_verify(file: *const std::ffi::c_char, line: c_ulong, expression: *const std::ffi::c_char);
    }

    // the bodies' constants (ee_sim's, as the C++ passed them)
    use ee_sim::combat::goal_dispatch::{EE_COMBAT_GOAL_NEW_ATTACK, EE_COMBAT_GOAL_NEW_GROUND};
    use ee_sim::units::cls_dispatch::{
        EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_CREATE_UNIT_AT, EE_UNITS_BODY_GROUND_LOCATION,
        EE_UNITS_BODY_IS_LAND_BUILDING,
    };
    use ee_sim::units::cu_body::{EE_UNITS_CU_DO_SET_BUILT, EE_UNITS_CU_DO_START_ACTION};
    use ee_sim::units::cu_life::EE_UNITS_CU_DO_CLEAR_GOALS;
    use ee_sim::units::cu_misc::{
        EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, EE_UNITS_CU_DO_HALT, EE_UNITS_CU_DO_PLAY_EFFECT, EE_UNITS_CU_DO_SET_DISABLED,
        EE_UNITS_CU_DO_TAKE_OFF_MAP,
    };
    use ee_sim::units::cu_more::EE_UNITS_CUM_DO_EFFECT_HEIGHT;
    use ee_sim::units::cu_world::{EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, EE_UNITS_CU_DO_GET_EFFECT};
    use ee_sim::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
    use ee_sim::units::player::EE_UNITS_PLAYER_CAN_AFFORD;
    use ee_sim::units::player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK;
    use ee_sim::units::rust_goal::EE_UNITS_GOAL_NEW_CALAMITY;
    use ee_sim::units::u12a_small::{
        EE_UNITS_CU_T_DO_SET_LOCATION, EE_UNITS_CU_T_DO_SET_OWNER, EE_UNITS_CU_T_DO_SET_TRANSFORMATION,
    };
    use ee_sim::units::uc_rest::{EE_UNITS_UC_DO_R_LAST_LINKED, EE_UNITS_UC_DO_R_TILE_FREE};
    use ee_sim::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
    use ee_sim::units::ucp_people::EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT;
    use ee_sim::units::unit_calls::{EE_UNITS_VC_KILL, EE_UNITS_VC_SIGHT_OFF_HERE, EE_UNITS_VC_SIGHT_ON_HERE};
    use ee_sim::units::uu_body::{EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC, EE_UNITS_UB_DO_UPDATE_UNIT_TILE};

    /// `kGoalAttackGround` (rust/sim/unit_ids.h)
    const GOAL_ATTACK_GROUND: u8 = 3;
    /// `kAIPathNonSpace` (rust/sim/game_ids.h)
    const AI_PATH_NON_SPACE: c_long = 4;
    /// `kFileAccessRead` (rust/base/lle_enums.h)
    const FILE_ACCESS_READ: c_ulong = 1;

    fn v(p: P) -> *mut c_void {
        p as *mut c_void
    }

    /// A pointer argument as the C++ cast it.
    fn at<'a, T>(x: i64) -> &'a mut T {
        // SAFETY: the caller's live object of that type (the C++ case dereferenced the same pointer)
        unsafe { &mut *(x as usize as *mut T) }
    }

    fn b(x: i64) -> bool {
        x != 0
    }

    fn l(x: i64) -> c_long {
        x as c_long
    }

    /// `EEUnitCast<EEComplexUnit>(unit)`.
    fn complex_cast(u: P) -> P {
        if u == 0 {
            return 0;
        }
        let kind = rec::rts(u).mObjectKind.mValue as usize;
        if ee_sim::units::kinds::EE_UNIT_OBJECT_KINDS[kind] & ee_sim::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0 {
            u
        } else {
            0
        }
    }

    /// `cx->mPhysicalModel.GetLocation()`.
    fn location<'a>(cx: P) -> &'a mut GeTransformation {
        at((cx + layout().complex_location as usize) as i64)
    }

    /// `EEUnit::GetPosition`: a complex unit's model's location, else the centre of its tile at ground height.
    fn unit_position(u: P) -> Ge3DPoint {
        if complex_cast(u) != 0 {
            let t = location(u);
            return Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
        }
        let r = rec::rts(u);
        Ge3DPoint { x: r.mTileX as f32 + 0.5, y: r.mTileY as f32 + 0.5, z: map::tile_height(r.mTile as P) }
    }

    /// `EEUnit::GetModel`: a complex foundation's is its player's foundation graphic, else its upgrade's model.
    fn unit_model(u: P) -> P {
        let cx = complex_cast(u);
        if cx != 0 && rec::cx(cx).mIsFoundation {
            let un = rec::un(u);
            // SAFETY: EEGetPlayerClassGraphic's body (uu_body.rs)
            return unsafe {
                ee_units_ub_body(
                    EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                    rec::rts(u).mPlayer as u64,
                    un.mUnitClass as u64,
                    0,
                    0,
                    0,
                )
            } as P;
        }
        rec::stats_links(rec::un(u).mStats as P).mModel as P
    }

    /// `gWorld.mEffectManager->mRust`.
    fn effects() -> *mut EeGfxEffectManager {
        // SAFETY: the world's live effect manager (`EEEffectManager`'s only member, `mRust`)
        unsafe { *(rec::g_fields().mEffectManager as *const *mut EeGfxEffectManager) }
    }

    fn sound_manager() -> *const c_void {
        super::super::globals::get!(gSoundManager) as *const c_void
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        unsafe { *((sound + layout().sound_sample_id as usize) as *const c_ulong) as u32 }
    }

    fn sound<'a>(s: P) -> &'a ee_data::tables::EeDataSoundFields {
        // SAFETY: a live sound object's record
        unsafe { &*crate::preload_media::sound_fields(s) }
    }

    /// `EeSoundWide`: a none (-1) or paused (-2) id keeps all bits set on LP64.
    fn wide(x: u32) -> c_ulong {
        if x >= 0xffff_fffe {
            x as i32 as c_long as c_ulong
        } else {
            x as c_ulong
        }
    }

    /// `gContinentManager.mRecord` (its only member).
    fn continents() -> *const c_void {
        std::ptr::addr_of!(super::super::global_objects::gContinentManager) as *const c_void
    }

    /// `gWorld.GetContagionManager()->mRust` (the calamity helper's manager: its own case, `ContagionRust`).
    fn contagions() -> *mut c_void {
        super::super::hp(O::ContagionRust, 0, &[]) as *mut c_void
    }

    fn physics() -> usize {
        super::super::globals::get!(gPhysics) as usize
    }

    /// `EEPlayerRefs(player)` (the player's records and the registered host).
    fn refs(pl: P) -> ee_sim::units::player::EeUnitsPlayerRefs {
        ee_sim::units::player::refs_of(pl as u64).expect("a player host")
    }

    fn effect_record<'a>(e: P) -> &'a mut EeGfxEffectRecord {
        // SAFETY: a live effect's record (`EEEffect::mRecord`, its first member)
        unsafe { &mut **(e as *const *mut EeGfxEffectRecord) }
    }

    /// `ESVERIFY_AT(ok, line)`.
    fn verify(ok: bool, line: i64) {
        if !ok {
            // SAFETY: NUL-terminated strings
            unsafe {
                ee_error_verify(
                    c"C:\\EEX\\Empire Earth\\Empire Earth\\EEGameOps.cpp".as_ptr(),
                    line as c_ulong,
                    c"a[0] != 0".as_ptr(),
                )
            };
        }
    }

    pub(super) fn int(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<i64> {
        let cx = || rec::cx(p);
        // SAFETY (every unsafe block): the C++ case's call, over the live objects the caller passed
        Some(unsafe {
            match op {
                // ---- the units
                O::UnGetComplex => rec::un(p).mComplexUnit as i64,
                O::UnPlayer => rec::rts(p).mPlayer as i64,
                O::UnTileNode => rec::rts(p).mTileNode as i64,
                O::UnPosition => {
                    *at::<Ge3DPoint>(a[0]) = unit_position(p);
                    0
                }
                O::UnGetModel => unit_model(p) as i64,
                O::UnKill => ee_units_unit_call(
                    EE_UNITS_VC_KILL,
                    v(p),
                    (b(a[0]) as i64) | (b(a[1]) as i64) << 1 | (b(a[2]) as i64) << 2,
                    0,
                    0,
                    0,
                ),
                O::UnTakeHit => {
                    ee_units_eu_take_hit(
                        v(p),
                        a[0] as usize as *mut c_void,
                        l(a[1]) as i64,
                        a[2] as c_ulong as u32,
                        l(a[3]) as i64,
                    );
                    0
                }
                O::UnTechNode => {
                    let tree = crate::tech_tree::objects::player_tree(rec::rts(p).mPlayer as P);
                    let class = rec::un(p).mUnitClass as P;
                    crate::tech_tree::objects::get(tree, rec::uc(class).mTechnology as c_long) as i64
                }
                O::UnCastComplex => complex_cast(p) as i64,
                O::CxLocation => {
                    *at::<GeTransformation>(a[0]) = *location(p);
                    0
                }
                O::CxSetTransformation => {
                    let t = *at::<GeTransformation>(a[0]);
                    ee_units_cu_tiny(
                        EE_UNITS_CU_T_DO_SET_TRANSFORMATION,
                        v(p),
                        a[0] as usize as *const c_void,
                        b(a[1]) as i64,
                        0,
                        t.x(),
                        t.y(),
                        0.0,
                    );
                    0
                }
                O::CxClearBuildTargets => {
                    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, v(p), 0, 0, 0);
                    0
                }
                O::CxNumGoalQueues => {
                    let t = WorldRead::begin();
                    UnitView::of(&t, p as u64).map_or(0, |u| u.goal_queues().len()) as c_ulong as i64
                }
                O::CxClearGoalQueue => {
                    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, v(p), a[0] as c_ulong as i64, 0, 0);
                    0
                }
                O::CxClearGoals => {
                    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, v(p), l(a[0]) as i64, 0, 0);
                    0
                }
                O::CxSetDisabled => {
                    ee_units_cu_body(EE_UNITS_CU_DO_SET_DISABLED, v(p), b(a[0]) as i64, l(a[1]) as i64, 0);
                    0
                }
                O::CxStartAction => {
                    ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, v(p), l(a[0]) as i64, 0, 0);
                    0
                }
                O::CxHalt => {
                    ee_units_cu_body(EE_UNITS_CU_DO_HALT, v(p), 0, 0, 0);
                    0
                }
                O::CxSetBuilt => {
                    ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, v(p), l(a[0]) as i64, l(a[1]) as i64, l(a[2]) as i64);
                    0
                }
                O::CxSetIsTinted => {
                    cx().mIsTinted = b(a[0]);
                    0
                }
                O::CxTakeOffMap => {
                    ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, v(p), 0, 0, 0);
                    0
                }
                O::CxSetHitPoints => {
                    ee_units_eu_body(EE_UNITS_EU_DO_SET_HIT_POINTS, v(p), l(a[0]) as i64, 0, 0);
                    0
                }
                O::CxSetOpenFraction => {
                    cx().mOpenFraction = f[0];
                    0
                }
                O::CxGetEffect => {
                    (ee_units_cu_body(EE_UNITS_CU_DO_GET_EFFECT, v(p), l(a[0]) as i64, a[1], 0) != 0) as i64
                }
                O::CxIsCarried => (!cx().mPreviousPart.is_null() || !cx().mNextPart.is_null()) as i64,
                O::CxOutermostCarrier => ee_units_cu_outermost_carrier(v(p)) as i64,
                O::CxWaypointCount => {
                    let list = *((p + layout().complex_waypoints as usize) as *const *const c_void);
                    ee_units_waypoints_len(list) as i64
                }
                O::CxNextWaypoint => ee_units_waypoints_next(p as u64) as i64,
                O::CxGetPathStart => {
                    let list = *((p + layout().complex_waypoints as usize) as *const *const c_void);
                    ee_units_waypoints_start(list, &mut at::<Ge3DPoint>(a[0]).x, a[1] as usize as *mut f32) as c_long
                        as i64
                }
                O::CxDropPath => {
                    ee_units_waypoints_drop(p as u64);
                    0
                }
                O::CxSet2DPosition => {
                    cx().mU0DC = *at::<U2DPointFloat>(a[0]);
                    0
                }
                O::CxU0DC => std::ptr::addr_of_mut!(cx().mU0DC) as i64,
                O::GroupTell => {
                    ee_units_group_tell(v(p), a[0] as usize as *mut c_void, at::<[f32; 3]>(a[1]));
                    0
                }
                O::CxSetLauncherClass => {
                    cx().mLauncherClass = a[0] as usize as *mut _;
                    0
                }
                O::CxSetOwner => {
                    ee_units_cu_tiny(
                        EE_UNITS_CU_T_DO_SET_OWNER,
                        v(p),
                        a[0] as usize as *const c_void,
                        0,
                        0,
                        0.0,
                        0.0,
                        0.0,
                    );
                    0
                }
                O::CxSetGoal => {
                    ee_units_unit_set_goal(p as u64, a[0] as u64, b(a[1]), l(a[2]) as i32);
                    0
                }
                O::CxSetVelocity => {
                    ee_units_cu_set_velocity(
                        rec::un_fields(p) as *const c_void,
                        rec::cx_fields(p) as *mut c_void,
                        f[0],
                    );
                    0
                }
                O::CxSetProjectileStart => {
                    cx().mProjectileStart = *at::<Ge3DPoint>(a[0]);
                    0
                }
                O::CxSetLocation => {
                    let at = *at::<Ge3DPoint>(a[0]);
                    ee_units_cu_tiny(
                        EE_UNITS_CU_T_DO_SET_LOCATION,
                        v(p),
                        std::ptr::null(),
                        b(a[1]) as i64,
                        0,
                        at.x,
                        at.y,
                        at.z,
                    );
                    0
                }
                O::CxSetHeight => {
                    cx().mHeight = f[0];
                    0
                }
                O::CxSetFlightTime => {
                    cx().mFlightTime = l(a[0]);
                    0
                }
                O::CxSetOrientation => {
                    cx().mOrientation = GeOrientation { yaw: f[0], pitch: f[1], roll: f[2] };
                    0
                }
                O::CxPlayEffect => {
                    ee_units_cu_body(EE_UNITS_CU_DO_PLAY_EFFECT, v(p), l(a[0]) as i64, 0, 0);
                    0
                }
                O::PlayUnitEffect => {
                    ee_units_ucp_call(EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT, std::ptr::null_mut(), v(p), 0, l(a[0]) as i64);
                    0
                }
                O::CxSightOffHere => {
                    ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, v(p), 0, 0, 0, 0);
                    0
                }
                O::CxSightOnHere => {
                    ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, v(p), 0, 0, 0, 0);
                    0
                }
                O::CxSetSight => {
                    cx().mSight = f[0];
                    0
                }
                O::CxIsProtected => {
                    let c = cx();
                    (c.mIsDisabled && (c.mDisabledReason == 0x1a || c.mDisabledReason == 0x1c)) as i64
                }
                O::CxSetIsDeletable => {
                    cx().mIsDeletable = b(a[0]);
                    0
                }
                O::CxAreaEffectsAdd => {
                    ee_screens_ael_add(std::ptr::addr_of_mut!(cx().mAreaEffects).cast(), a[0] as usize as *mut c_void);
                    0
                }
                O::CxAreaEffectsRemove => {
                    ee_screens_ael_remove(std::ptr::addr_of_mut!(cx().mAreaEffects).cast(), l(a[0]));
                    0
                }
                O::UpdateUnitTile => {
                    ee_units_ub_body(EE_UNITS_UB_DO_UPDATE_UNIT_TILE, a[0] as u64, p as u64, a[1], a[2], 0);
                    0
                }
                O::CombatFindDrop => {
                    ee_units_cgq_find_drop_location(p as u64, a[0] as u64, at::<[f32; 3]>(a[1])) as i64
                }
                O::NewAttackGround => {
                    let t = *at::<Ge3DPoint>(a[0]);
                    ee_units_goal_new_point(GOAL_ATTACK_GROUND, b(a[1]), EE_COMBAT_GOAL_NEW_GROUND, t.x, t.y, t.z)
                        as i64
                }
                O::NewAttackUnit => ee_units_goal_new_call(
                    2,
                    b(a[1]),
                    EE_COMBAT_GOAL_NEW_ATTACK,
                    p as u64,
                    a[0] as u64,
                    b(a[2]) as i64,
                    0,
                    0,
                ) as i64,
                O::NewCastCalamity => ee_units_goal_new_call(
                    11,
                    b(a[4]),
                    EE_UNITS_GOAL_NEW_CALAMITY,
                    p as u64,
                    a[0] as u64,
                    l(a[1]) as i64,
                    l(a[2]) as i64,
                    l(a[3]) as i64,
                ) as i64,
                O::NewLocation => {
                    let t = *at::<Ge3DPoint>(a[0]);
                    ee_units_goal_new_location(b(a[1]), t.x, t.y, t.z, b(a[2]), b(a[3]), f[0], b(a[4]), a[5] as u8)
                        as i64
                }
                // ---- the unit classes
                O::UcActionChanged => {
                    ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, v(p), a[0] as usize as *mut c_void, 0, 0, 0, 0.0);
                    0
                }
                O::UcIsLandBuilding => {
                    (ee_units_uck_dispatch(
                        EE_UNITS_BODY_IS_LAND_BUILDING,
                        v(p),
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        std::ptr::null_mut(),
                    ) != 0) as i64
                }
                O::UcGroundLocation => {
                    ee_units_uck_dispatch(
                        EE_UNITS_BODY_GROUND_LOCATION,
                        v(p),
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        &mut at::<Ge3DPoint>(a[0]).x,
                    );
                    0
                }
                O::UcCreateUnit => ee_units_uck_dispatch(
                    EE_UNITS_BODY_CREATE_UNIT,
                    v(p),
                    std::ptr::null_mut(),
                    a[4] as u64,
                    (l(a[0]) as u32 as i64) | ((l(a[1]) as u32 as u64) << 32) as i64,
                    (l(a[2]) as i64) * 2 + b(a[3]) as i64,
                    std::ptr::null_mut(),
                ),
                O::UcCreateUnitAt => ee_units_uck_dispatch(
                    EE_UNITS_BODY_CREATE_UNIT_AT,
                    v(p),
                    std::ptr::null_mut(),
                    0,
                    a[0],
                    (l(a[1]) as i64) * 2,
                    std::ptr::null_mut(),
                ),
                O::UcPlayCreationEffect => {
                    let effect = rec::uc_links(p).mCreationEffect as P;
                    if effect != 0 {
                        super::super::fx_world::ee_gamecpp_fw_unit_effect(
                            effects(),
                            a[0] as usize as *mut c_void,
                            v(effect),
                            std::ptr::null_mut(),
                            false,
                            0,
                            0,
                        );
                    }
                    0
                }
                O::UcLastLinkedCarrier => {
                    let last = ee_units_uc_rest(
                        EE_UNITS_UC_DO_R_LAST_LINKED,
                        v(p),
                        std::ptr::null_mut(),
                        a[0] as u64,
                        0,
                        0,
                        std::ptr::null_mut(),
                    );
                    rec::cx(last as P).mPreviousPart as i64
                }
                O::UcLastLinked => ee_units_uc_rest(
                    EE_UNITS_UC_DO_R_LAST_LINKED,
                    v(p),
                    std::ptr::null_mut(),
                    a[0] as u64,
                    0,
                    0,
                    std::ptr::null_mut(),
                ),
                // ---- the players
                O::PlCanAfford => {
                    let r = refs(p);
                    (ee_units_player_virtual(
                        std::ptr::from_ref(&r).cast(),
                        EE_UNITS_PLAYER_CAN_AFFORD,
                        a[0] as usize as *mut c_void,
                        l(a[1]) as i64,
                        l(a[2]) as i64,
                        false,
                    ) != 0) as i64
                }
                O::PlPay => {
                    ee_units_player_pay(v(p), a[0] as usize as *mut c_void, l(a[1]), f[0]);
                    0
                }
                O::PlAddWonder => {
                    let r = refs(p);
                    ee_units_player_units(
                        std::ptr::from_ref(&r).cast(),
                        7,
                        a[0] as usize as *mut c_void,
                        b(a[1]),
                        false,
                    );
                    0
                }
                O::PlRemoveWonder => {
                    let r = refs(p);
                    ee_units_player_units(std::ptr::from_ref(&r).cast(), 8, a[0] as usize as *mut c_void, false, false);
                    0
                }
                O::PlDeselect => {
                    ee_units_selection(v(p), 7, a[0] as usize as *mut c_void, 0, std::ptr::null(), 0, false, false);
                    0
                }
                O::PlOffMapInfo => ee_units_off_map_info(super::super::pobj(p).mLists.cast(), a[0] as u64) as i64,
                O::OffMapSetReason => {
                    at::<ee_sim::units::player_lists::EeUnitsOffMapInfo>(p as i64).mReason = l(a[0]);
                    0
                }
                O::PlLoadClassMedia => {
                    ee_units_player_rest(v(p), EE_UNITS_PLAYER_REST_MEDIA_CHECK, l(a[0]) as u64, 0, 0);
                    0
                }
                // ---- the world, the map, the physics
                O::WorldAddr => rec::g_world() as i64,
                O::WorldCurrentPlayer => map::local_player() as i64,
                O::WorldUnit => map::world_unit(a[0] as c_ulong as i64) as i64,
                O::WorldTileBlocked => (map::tile_height(map::map_tile(map::world_map(), a[0], a[1])) < 0.0) as i64,
                O::MapTile => map::map_tile(map::world_map(), l(a[0]) as i64, l(a[1]) as i64) as i64,
                O::TileUnits => *((p + layout().tile_units as usize) as *const P) as i64,
                O::MeshValidTile => {
                    ee_ge_tm_is_valid(rast::world_mesh().cast(), l(a[0]) as c_ulong, l(a[1]) as c_ulong, true) as i64
                }
                O::MeshIsSpaceMap => {
                    (ee_render::ge::tmobj::ee_ge_tm_get(
                        rast::world_mesh(),
                        ee_render::ge::tmobj::EeGeTmVal::SpaceTileCount,
                    ) > 0) as i64
                }
                O::MapAreaOnMap => {
                    let (x, y, radius) = (a[0] as c_ulong, a[1] as c_ulong, a[2] as c_ulong);
                    let diagonal = ((radius.wrapping_mul(radius)) as f64 * 2.0).sqrt() as f32;
                    let r = ee_base::math::um::floor_unsigned(diagonal + 0.5) as c_ulong;
                    let m = map::world_map();
                    let has = |x: c_ulong, y: c_ulong| map::map_tile(m, x as i64, y as i64) != 0;
                    (has(x.wrapping_sub(r), y)
                        && has(x.wrapping_add(r), y)
                        && has(x, y.wrapping_sub(r))
                        && has(x, y.wrapping_add(r))) as i64
                }
                O::MapIsEdgeTile => {
                    let r = &*map::map_rts(map::world_map());
                    let (x, y) = (l(a[0]), l(a[1]));
                    (x + y == r.mL195608 || y - x == r.mL195610 || x + y == r.mL19560C || x - y == r.mL195610) as i64
                }
                O::TileFree => {
                    (ee_units_uc_rest(
                        EE_UNITS_UC_DO_R_TILE_FREE,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        0,
                        a[0] as c_ulong as i64,
                        a[1] as c_ulong as i64,
                        std::ptr::null_mut(),
                    ) != 0) as i64
                }
                O::AeHas | O::AeHas2 => {
                    (!ee_screens_aem_find(
                        crate::screens::ae_direct::aem_manager() as *mut c_void,
                        l(a[0]),
                        l(a[1]) as f32,
                        l(a[2]) as f32,
                        l(a[3]) as c_ulong,
                        op == O::AeHas2,
                        std::ptr::null_mut(),
                    )
                    .is_null()) as i64
                }
                O::AeCreate => ee_screens_aem_create(
                    crate::screens::ae_direct::aem_manager(),
                    a[0] as c_ulong as u64,
                    a[1] as usize,
                ) as i64,
                O::RefDereference => {
                    ee_screens_ae_dereference(v(p));
                    0
                }
                O::ContagionHelper => ee_contagion_manager_helper(contagions(), l(a[0])) as i64,
                O::ContagionCreate => {
                    ee_contagion_manager_create(contagions(), p as u64, a[0] as u64, a[1] as u64) as i64
                }
                O::ContagionDestroyVerify => {
                    verify(ee_contagion_manager_destroy(contagions(), l(a[0])), a[1]);
                    0
                }
                O::UnitSetContains => ee_unit_sets_contains(a[1] as c_ulong as usize, l(a[0]) as u32) as i64,
                O::ContinentOfUnit => ee_astar_cmq_unit_region_id(continents(), p as u64, AI_PATH_NON_SPACE) as i64,
                O::ContinentOfTile => ee_astar_cmq_region_id(continents(), l(a[0]), l(a[1]), AI_PATH_NON_SPACE) as i64,
                O::ViewportInverseApply => {
                    let inverse = (*rast::game_viewport()).camera_inverse;
                    *at::<Ge3DPoint>(a[1]) = inverse.apply_point(*at::<Ge3DPoint>(a[0]));
                    0
                }
                O::Verify => {
                    verify(a[0] != 0, a[1]);
                    0
                }
                // ---- the effects and the sounds
                O::EffUnit => super::super::fx_world::ee_gamecpp_fw_unit_effect(
                    effects(),
                    v(p),
                    a[0] as usize as *mut c_void,
                    a[1] as usize as *mut u32,
                    b(a[2]),
                    a[3] as c_long,
                    a[4] as c_long,
                ) as i64,
                O::EffBetweenUnits => super::super::fx_world::ee_gamecpp_fw_between_units(
                    effects(),
                    v(p),
                    a[0] as usize as *mut c_void,
                    a[1] as usize as *mut c_void,
                    a[2] as usize as *mut u32,
                ) as i64,
                O::EffAt => super::super::fx_world::ee_gamecpp_fw_unit_to_point(
                    effects(),
                    v(p),
                    a[0] as usize as *const Ge3DPoint,
                    a[1] as usize as *mut c_void,
                    a[2] as usize as *mut u32,
                    a[3] as c_long,
                ) as i64,
                O::EffPlaced => super::super::fx_world::ee_gamecpp_fw_placed(
                    effects(),
                    a[0] as usize as *const Ge3DPoint,
                    a[1] as usize as *mut c_void,
                    a[2] as usize as *mut u32,
                ) as i64,
                O::EffBetween => super::super::fx_world::ee_gamecpp_fw_between(
                    effects(),
                    a[0] as usize as *const Ge3DPoint,
                    a[1] as usize as *const Ge3DPoint,
                    a[2] as usize as *mut c_void,
                    a[3] as usize as *mut u32,
                ) as i64,
                O::EffDestroy => {
                    ee_gfx_manager_destroy(effects(), a[0] as u32);
                    0
                }
                O::EffGet => ee_gfx_manager_find(effects(), a[0] as u32) as i64,
                O::EffKindOf => effect_record(p).kind as c_long as i64,
                O::EffFinishDamaged => {
                    effect_record(p).damaged.finished = true;
                    0
                }
                O::GfxEffectGet => ee_gfx_geffect_get(l(a[0]) as c_ulong) as i64,
                O::SoundObjectGet => crate::preload_media::sound_get(l(a[0]) as c_ulong) as i64,
                O::SoPlayNode => {
                    ee_sound_manager_play_node(sound_manager(), sample_id(p), f[0], f[1], f[2], sound(p).mLooping)
                        as i64
                }
                O::SoPlay => {
                    wide(ee_sound_manager_play(sound_manager(), sample_id(p), f[0], f[1], f[2], sound(p).mLooping))
                        as i64
                }
                O::SoPlayOnce => {
                    wide(ee_sound_manager_play(sound_manager(), sample_id(p), f[0], f[1], f[2], false)) as i64
                }
                O::SoundUnloadSample => {
                    ee_sound_manager_unload(sound_manager(), sample_id(p));
                    0
                }
                O::SoundStop => {
                    ee_sound_manager_stop_node(sound_manager(), v(p), b(a[0]));
                    0
                }
                O::SoSetParams => {
                    ee_sound_manager_node_set_parameters(sound_manager(), v(p), f[0], f[1], f[2]);
                    0
                }
                O::NodeReference => {
                    ee_sound_node_reference(v(p));
                    0
                }
                O::NodeDereference => {
                    ee_sound_node_dereference(v(p));
                    0
                }
                O::SoCalamityParams => {
                    ee_units_uu_compute_sound(
                        f[0],
                        at::<[f32; 3]>(a[0]),
                        a[1] as usize as *mut f32,
                        a[2] as usize as *mut f32,
                        a[3] as usize as *mut f32,
                    );
                    0
                }
                O::ModelPart0 => Gobj(p).model(0) as i64,
                O::CxIsColor => (cx().mColor == GeColor { red: f[0], green: f[1], blue: f[2] }) as i64,
                O::CxSetColor => {
                    cx().mColor = GeColor { red: f[0], green: f[1], blue: f[2] };
                    0
                }
                // ---- the files
                O::FileOpenRead => {
                    ee_fs_file_open(v(p), FILE_ACCESS_READ);
                    0
                }
                O::FileClose => {
                    ee_fs_file_close(v(p));
                    0
                }
                O::FileReadULong => ee_fs_read_ulong(v(p), a[0] as usize as *mut c_ulong) as i64,
                _ => return None,
            }
        })
    }

    pub(super) fn float(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<f64> {
        // SAFETY (every unsafe block): the C++ case's call, over the live objects the caller passed
        Some(unsafe {
            match op {
                O::CxEffectHeight => f64::from(ee_units_cu_more(
                    EE_UNITS_CUM_DO_EFFECT_HEIGHT,
                    v(p),
                    b(a[0]) as i64,
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )),
                O::CxMaxVelocity => {
                    let group = rec::cx(p).mActiveGroup as *const ee_sim::units::group_obj::EeUnitsGroup;
                    f64::from(if !group.is_null() && (*group).mFields.mMovesTogether {
                        (*group).mFields.mSpeed
                    } else {
                        rec::stats(rec::un(p).mStats as P).mMaxVelocity
                    })
                }
                O::UcHeightAt => {
                    let t = *at::<Ge3DPoint>(a[1]);
                    f64::from(ee_units_ucn_height_at(p as u64, a[0] as u64, t.x, t.y, t.z))
                }
                O::TileHeight => f64::from(map::tile_height(p)),
                O::MeshZ => f64::from(rast::mesh_z(rast::world_mesh(), f[0], f[1])),
                O::MeshGetZ => f64::from(
                    (*ee_render::ge::tmobj::ee_ge_tm_point(rast::world_mesh(), l(a[0]) as c_ulong, l(a[1]) as c_ulong))
                        .z,
                ),
                O::PhysGetRandom => f64::from(ee_rtsphyscpp_random(physics())),
                O::PhysRandomRange => f64::from(ee_rtsphyscpp_random(physics()) * (f[1] - f[0]) + f[0]),
                O::AeRadius => f64::from(ee_screens_ae_radius(p)),
                O::SoVolume => f64::from(sound(p).mVolume),
                O::GeModelRadius => f64::from(model_radius(p, a[0] as c_ulong as usize)),
                O::GfxEffectSize => f64::from(GraphicEffect(p).fields().mSize),
                O::UcInnerSphere => f64::from(rec::uc(p).mInnerCollisionSphere),
                O::UnStatsAttack => f64::from(rec::stats(rec::un(p).mStats as P).mAttack),
                O::VariantQuakeFactor => {
                    let variant =
                        ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::GameVariants, l(a[0]) as usize)
                            as *const ee_data::tables::EeDataGameVariantFields;
                    f64::from((*variant).mEarthquakeDamageFactor)
                }
                _ => return None,
            }
        })
    }
}
