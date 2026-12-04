//! The class host's statements whose callee has a Rust body now (the units' lane, round 21): `ee_units_uc_host`'s
//! cases (EEUnitClass.cpp) that only called a goal's Rust entry points (EEUnitGoal's members are one call each, its
//! `New*` makers too), set a member of a unit's record (EEUnit.h's inline setters) or read the world table, the
//! effects, the store or another Rust body, are answered here before the C++ host is asked; their cases left the
//! host's switch. Each answer is the original statement on the same objects.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
// a constant not in scope would be a binding pattern: refuse it
#![deny(unreachable_patterns, non_snake_case)]

use std::os::raw::{c_long, c_ulong, c_void};
use std::ptr::null_mut;

use crate::combat::goal_attack::attack_of;
use crate::combat::goal_dispatch::{EE_COMBAT_GOAL_NEW_ATTACK, EE_COMBAT_GOAL_NEW_GROUND, EE_COMBAT_GOAL_SET_TARGET};
use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::goal_calls::{
    ee_units_goal_location_point_any, ee_units_goal_new_call, ee_units_goal_new_io, ee_units_goal_new_location,
    ee_units_goal_new_point, ee_units_goal_point, ee_units_location_goal_set_point,
};
use crate::units::goal_obj::{ee_units_goal_call, ee_units_goal_dealloc, EeUnitsGoalBase};
use crate::units::host_fwd::{cx, destroy_effect, queue, rts, uf, world_float};
use crate::units::rust_goal::*;
use crate::units::uu::UuHost;
use crate::units::uu_host::Game;
use crate::world::view::{ClassView, StatsView, WorldRead, WorldView};

use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_class::*;
use crate::units::uc_create::*;
use crate::units::uc_media::*;
use crate::units::uc_produce::*;
use crate::units::uc_rest::*;
use crate::units::uca_air::*;
use crate::units::ucb_gate::*;
use crate::units::ucb_release::*;
use crate::units::ucg_ground::*;
use crate::units::ucp_people::*;
use crate::units::ucs_impact::*;
use crate::units::ucs_shots::*;
use crate::units::ucx_transports::*;

fn g(h: u64) -> *const EeUnitsGoalBase {
    h as usize as *const EeUnitsGoalBase
}

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

fn h<T>(ptr: *mut T) -> u64 {
    ptr as usize as u64
}

/// `goal->mKind` (0 for none)
///
/// # Safety
/// `goal` a live goal or 0.
unsafe fn kind(goal: u64) -> u8 {
    // SAFETY: the caller's contract
    if goal == 0 {
        0
    } else {
        unsafe { (*g(goal)).kind }
    }
}

/// `EERustGoalCast(goal, kind)`: the goal when it is of `kind`, else 0
///
/// # Safety
/// `goal` a live goal or 0.
unsafe fn cast(goal: u64, k: K) -> u64 {
    // SAFETY: the caller's contract
    if unsafe { kind(goal) } == k as u8 {
        goal
    } else {
        0
    }
}

/// `EEGoalHasLocation(goal)`: a location or heal goal
///
/// # Safety
/// `goal` a live goal or 0.
unsafe fn has_location(goal: u64) -> i64 {
    // SAFETY: the caller's contract
    let k = unsafe { kind(goal) };
    i64::from(goal != 0 && (k == K::kGoalLocation as u8 || k == K::kGoalHealUnit as u8))
}

/// `goal->Call(op, a, b)` (no answer block)
///
/// # Safety
/// `goal` a live goal (as the C++ member's `this`).
unsafe fn call(op: i32, goal: u64, a: u64, b: u64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { ee_units_goal_call(op, g(goal), a, b, null_mut()) }
}

/// `goal->GetGoalLocation(f)` / `GetDestination(unit, f)`: the point operation seeded with `f[0..3]`
///
/// # Safety
/// `goal` a live goal.
unsafe fn point(op: i32, goal: u64, unit: u64, f: &mut [f32; 4]) -> i64 {
    let mut at = [f[0], f[1], f[2]];
    // SAFETY: the caller's contract; a local point
    unsafe { ee_units_goal_point(op, g(goal), unit, &mut at, true) };
    f[..3].copy_from_slice(&at);
    0
}

/// `ee_units_unit_set_goal(unit, goal, 0, 0)` (the units' `SetGoal(goal)`)
fn set_goal(unit: u64, goal: *mut EeUnitsGoalBase) -> i64 {
    crate::units::goals::ee_units_unit_set_goal(unit, h(goal), false, 0);
    0
}

/// `EEUGRust::NewAttackGround(point, arg)`
fn new_ground(f: &[f32; 4], arg: bool) -> *mut EeUnitsGoalBase {
    ee_units_goal_new_point(K::kGoalAttackGround as u8, arg, EE_COMBAT_GOAL_NEW_GROUND, f[0], f[1], f[2])
}

/// `EEUGRust::NewUnloadTransport(transport, x, y, false)`
///
/// # Safety
/// `transport` a live unit.
unsafe fn new_unload(transport: u64, x: i64, y: i64) -> i64 {
    // SAFETY: the caller's contract
    let goal = unsafe {
        ee_units_goal_new_call(
            K::kGoalUnloadTransport as u8,
            false,
            EE_UNITS_GOAL_NEW_UNLOAD,
            transport,
            0,
            x as c_long as i64,
            y as c_long as i64,
            0,
        )
    };
    h(goal) as i64
}

/// The game's exports these statements call (ee_game rts, declared in its header; absent from a test binary, as this
/// module is)
/// cbindgen:ignore
mod sys {
    use std::os::raw::c_void;
    extern "C" {
        #[link_name = "ee_rts_player_remove_killed_units"]
        pub(super) fn rts_player_remove_killed_units(player: *mut c_void);
        #[link_name = "ee_rts_world_flush_queued_placements"]
        pub(super) fn rts_world_flush_queued_placements(world: *mut c_void);
        #[link_name = "ee_rts_world_add_unit_entry"]
        pub(super) fn rts_world_add_unit_entry(world: *mut c_void, unit: *mut c_void, after: *mut c_void);
        #[link_name = "ee_gamecpp_db_button_acquire"]
        pub(super) fn button_acquire(button: *mut c_void) -> std::os::raw::c_long;
        #[link_name = "ee_gamecpp_db_button_release"]
        pub(super) fn button_release(button: *mut c_void) -> std::os::raw::c_long;
    }
}

/// `player->mTechnologies->Get(id)`'s answer `f` (None: no player, tree or node)
fn tech_node<R>(player: u64, id: i64, f: impl FnOnce(&crate::world::tech_view::NodeView<'_>) -> R) -> Option<R> {
    // SAFETY: a live player the body hands over (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let n = unsafe { crate::world::view::PlayerView::of(&t, player) }?.tech_tree()?.node(id)?;
    Some(f(&n))
}

/// A node's `mData->mUnitClass` (None: no data)
fn node_unit_class(n: &crate::world::tech_view::NodeView<'_>) -> Option<c_long> {
    n.data().map(|d| crate::world_field!(d, mUnitClass))
}

/// The live node `node`'s `mButton`
fn node_button(node: u64) -> Option<*mut c_void> {
    // SAFETY: a live node the body hands over (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let n = unsafe { crate::world::tech_view::NodeView::of(&t, node) }?;
    Some(crate::world_field!(n.fields(), mButton) as *mut c_void)
}

/// `player->IsHuman()`: its kind tag (player_kind.rs)
fn is_human(player: u64) -> i64 {
    i64::from(crate::units::player_kind::kind_of(player) == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
}

/// `stats->mMaxHitPoints` of a live stats record
fn max_hit_points(stats: u64) -> Option<c_long> {
    // SAFETY: the unit's live stats (the world held by the class body)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let s = unsafe { StatsView::of(&t, stats) }?;
    Some(crate::world_field!(s.fields(), mMaxHitPoints))
}

/// The class's `mHealDelay`, `mAmmunition` and `mBehavior`
fn class_members(class: u64) -> Option<(f32, c_long, *mut crate::world::unit_fields::EeCxxUnitBehavior)> {
    // SAFETY: the live class the body runs on (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let k = unsafe { ClassView::of(&t, class) }?;
    Some((
        crate::world_field!(k.fields(), mHealDelay),
        crate::world_field!(k.fields(), mAmmunition),
        crate::world_field!(crate::units::uc_view::links(&k), mBehavior),
    ))
}

/// `gWorld.mInCinematic`
fn in_cinematic() -> Option<bool> {
    // SAFETY: the world held by the class body
    let t = unsafe { WorldRead::begin() };
    Some(WorldView::global(&t)?.in_cinematic())
}

/// `gWorld.GetCurrentPlayer()`'s handle
fn current_player() -> Option<u64> {
    // SAFETY: the world held by the class body
    let t = unsafe { WorldRead::begin() };
    let w = WorldView::global(&t)?;
    Some(w.player(w.current_player_index() as usize).map_or(0, |pl| pl.handle()))
}

/// `gWorld.mEffectManager->CreateUnitEffect(unit, effect, out, keeps_unit, 0, 0)` (world effects.rs: the game's
/// registered effects): the new effect's handle into `out` (0: none) when it made one; its result
fn unit_effect(unit: u64, effect: u64, out: u64, keeps_unit: bool) -> i64 {
    use crate::world::effects::{effects, EffectPlace};
    let place = EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 };
    created(effects().create(&crate::world::effects::EffectRequest { graphic_effect: effect, place }), out)
}

/// `CreateEffectBetweenUnits(from, to, effect, out)`
fn between_units(from: u64, to: u64, effect: u64, out: u64) -> i64 {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    created(
        effects().create(&EffectRequest { graphic_effect: effect, place: EffectPlace::BetweenUnits { from, to } }),
        out,
    )
}

/// An entry point's answer: the handle into `out` when it made an effect, its result
fn created(c: crate::world::effects::EffectCreated, out: u64) -> i64 {
    if out != 0 && !c.handle.is_none() {
        // SAFETY: the statement's handle cell
        unsafe { *(out as usize as *mut u32) = c.handle.0 };
    }
    i64::from(c.result)
}

/// `EEGraphicEffect::Get(index)`
fn graphic_effect(index: u32) -> u64 {
    crate::world::effects::effects().graphic_effect(index)
}

/// The class's effect links (`mAttachedEffect` .. : `GetEffects`' array)
fn class_links(class: u64) -> Option<crate::world::unit_class_fields::EeUnitsUnitClassLinks> {
    // SAFETY: the live class the body runs on (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let k = unsafe { ClassView::of(&t, class) }?;
    // SAFETY: the class's live links record
    Some(unsafe { std::ptr::read(crate::units::uc_view::links(&k).ptr()) })
}

/// A live class's record (writable)
fn class_fields(class: u64) -> Option<*mut crate::world::unit_class_fields::EeUnitsUnitClassFields> {
    // SAFETY: the live class the body hands over (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let k = unsafe { ClassView::of(&t, class) }?;
    Some(crate::units::uc_view::class_mut(&k))
}

/// `player->GetPlayerID()` of a live player
fn player_id(player: u64) -> Option<u32> {
    // SAFETY: the live player the body hands over (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    Some(unsafe { crate::world::view::PlayerView::of(&t, player) }?.id())
}

/// `gUnitClassTable[index]` (0 for none)
fn class_at(index: usize) -> u64 {
    // SAFETY: the class table (the world held)
    let t = unsafe { WorldRead::begin() };
    ClassView::by_index(&t, index).map_or(0, |k| k.handle())
}

/// `EEGetConversionCost(unit)`: the world table's conversion cost, at most the unit's power (the CBCC record's)
///
/// # Safety
/// A live unit.
pub(crate) unsafe fn conversion_cost(unit: u64) -> i64 {
    use ee_data::world_constants::EEWorldConstant as W;
    // SAFETY: the caller's contract: the unit's stats record
    let power = unsafe {
        let stats = crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>(
            (*uf(unit)).mStats as u64,
            crate::world::layout::layout().stats_fields as usize,
        );
        (*stats).mPower
    };
    let input = crate::combat::EeCombatConversionCostIn {
        cost: crate::units::host_fwd::world_long(W::kWorldConversionFaithCost as u32) as i32,
        power: power as i32,
    };
    // SAFETY: a local record
    i64::from(unsafe { crate::combat::captured::ee_combat_conversion_cost_captured(&input) })
}

/// The answer of the class host's statement `op` (None: the C++ host answers it).
///
/// # Safety
/// As the host's: `class` a live class (or 0), `unit` its live unit, `a` the statement's object.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn uc(op: i32, class: u64, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let state = || (*cx(unit)).mGoalState as u64;
        let other = a;
        Some(match op {
            // the maps' geometry (ee_game gamecpp unit_map.rs, map.rs; sim round 1): a the map, or the world's
            EE_UNITS_UC_GROUND_POINT => {
                crate::units::host_fwd::sys::map_ground_point(a, f.as_ptr(), f.as_mut_ptr());
                0
            }
            EE_UNITS_UC_FIND_ANIMAL => {
                let rec = unit as usize as *const ee_data::tables::DbUnitClass;
                ee_data::ffi::ee_data_animal_find((*rec).mUnitType as c_long) as usize as i64
            }
            EE_UNITS_UC_SET_CREATION_SOUND => {
                let rec = unit as usize as *const ee_data::tables::DbUnitClass;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mCreationSound = crate::units::host_fwd::sys::snd_get((*rec).mCreationSound as c_ulong).cast();
                0
            }
            EE_UNITS_UC_SET_ACKNOWLEDGE_SOUND => {
                let rec = unit as usize as *const ee_data::tables::DbUnitClass;
                let id = if b == 0 { (*rec).mAcknowledgeSound1 } else { (*rec).mAcknowledgeSound2 };
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mAcknowledgeSounds[b as usize] = crate::units::host_fwd::sys::snd_get(id as c_ulong).cast();
                0
            }
            EE_UNITS_UC_SET_SELECTION_SOUND => {
                let rec = unit as usize as *const ee_data::tables::DbUnitClass;
                let id = if b == 0 { (*rec).mSelectionSound1 } else { (*rec).mSelectionSound2 };
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mSelectionSounds[b as usize] = crate::units::host_fwd::sys::snd_get(id as c_ulong).cast();
                0
            }
            EE_UNITS_UC_SET_DEATH_SOUND => {
                let rec = unit as usize as *const ee_data::tables::DbUnitClass;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mDeathSound = crate::units::host_fwd::sys::snd_get((*rec).mDeathSound as c_ulong).cast();
                0
            }
            EE_UNITS_UC_R_SOUND_VOLUME => {
                f[0] = crate::units::host_fwd::sys::snd_volume(p(a));
                0
            }
            EE_UNITS_UC_R_LOAD_INDICATOR => {
                let fx =
                    graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32);
                crate::units::host_fwd::sys::fx_media(p(fx), true);
                0
            }
            EE_UNITS_UC_R_UNLOAD_INDICATOR => {
                let fx =
                    graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32);
                crate::units::host_fwd::sys::fx_media(p(fx), false);
                0
            }
            EE_UNITS_UC_PLAY_SAMPLE => {
                crate::units::host_fwd::sys::snd_play_sample(p(a), 0.0, 0.0, 1.0, true, false);
                0
            }
            EE_UNITS_UC_SOUND_NONE => {
                crate::units::host_fwd::sys::snd_node_op((*cx(unit)).mSound.cast(), 5, 0.0, 0.0, 0.0)
            }
            EE_UNITS_UC_SOUND_SAMPLE => {
                crate::units::host_fwd::sys::snd_node_op((*cx(unit)).mSound.cast(), 6, 0.0, 0.0, 0.0)
            }
            EE_UNITS_UC_SET_SOUND_PARAMETERS => {
                crate::units::host_fwd::sys::snd_node_op((*cx(unit)).mSound.cast(), 7, f[0], f[1], f[2])
            }
            EE_UNITS_UC_PLAY_SOUND => {
                crate::units::host_fwd::sys::snd_play_sample(p(a), f[0], f[1], f[2], false, true);
                0
            }
            EE_UNITS_UC_STOP_SOUND => crate::units::host_fwd::sys::snd_node_op(p(a), 3, 0.0, 0.0, 0.0),
            EE_UNITS_UC_IS_LOOPING => crate::units::host_fwd::sys::snd_node_op(p(a), 4, 0.0, 0.0, 0.0),
            EE_UNITS_UC_PLAY_REFERENCED => {
                crate::units::host_fwd::sys::snd_play_node(p(a), f[0], f[1], f[2]) as usize as i64
            }
            EE_UNITS_UC_NODE_DEREFERENCE => crate::units::host_fwd::sys::snd_node_op(p(a), 1, 0.0, 0.0, 0.0),
            EE_UNITS_UC_SOUND_LOAD => {
                crate::units::host_fwd::sys::snd_media(p(a), true);
                0
            }
            EE_UNITS_UC_SOUND_UNLOAD => {
                crate::units::host_fwd::sys::snd_media(p(a), false);
                0
            }
            EE_UNITS_UC_EFFECT_LOAD_ID => {
                let fx = graphic_effect(b as c_long as u32);
                crate::units::host_fwd::sys::fx_media(p(fx), true);
                0
            }
            EE_UNITS_UC_EFFECT_UNLOAD_ID => {
                let fx = graphic_effect(b as c_long as u32);
                crate::units::host_fwd::sys::fx_media(p(fx), false);
                0
            }
            EE_UNITS_UC_EFFECT_LOAD => {
                crate::units::host_fwd::sys::fx_media(p(a), true);
                0
            }
            EE_UNITS_UC_EFFECT_UNLOAD => {
                crate::units::host_fwd::sys::fx_media(p(a), false);
                0
            }
            EE_UNITS_UCP_SOUND_PLAY => {
                crate::units::host_fwd::sys::snd_play(p(a), f[0], f[1], f[2]);
                0
            }
            EE_UNITS_UCP_PLAY_FULL => {
                crate::units::host_fwd::sys::snd_play_sample(p(a), 1.0, 0.0, 1.0, false, false);
                0
            }
            EE_UNITS_UCP_TOWER_SOUND_AT => {
                let snd = crate::units::host_fwd::sys::snd_get(
                    crate::game_ids::EESoundID::kSoundPriestTowerConvert as c_ulong,
                );
                let vol = crate::units::host_fwd::sys::snd_volume(snd);
                let loc = [f[0], f[1], f[2]];
                crate::units::uu_ffi::ee_units_uu_compute_sound(vol, &loc, &mut f[0], &mut f[1], &mut f[2]);
                0
            }
            EE_UNITS_UCP_PLAY_TOWER_SOUND => {
                let snd = crate::units::host_fwd::sys::snd_get(
                    crate::game_ids::EESoundID::kSoundPriestTowerConvert as c_ulong,
                );
                crate::units::host_fwd::sys::snd_play_sample(snd, f[0], f[1], f[2], false, false);
                0
            }
            EE_UNITS_UC_RECORD_EFFECT => {
                let id = crate::world::unit_class_fields::ee_units_uc_record_effect(
                    unit as usize as *const ee_data::tables::DbUnitClass,
                    b as i32,
                );
                graphic_effect(id as u32) as i64
            }
            EE_UNITS_UC_R_RTS_TILE_REMOVE | EE_UNITS_UCG_TILE_REMOVE => {
                crate::units::host_fwd::sys::rts_tile_remove_unit(p(a), p(b as u64));
                0
            }
            EE_UNITS_UC_R_CONTINENT_IS_LAND => i64::from(
                crate::astar::cm_io::continent(a).category
                    == crate::game_ids::EEAIContinentCategory::kContinentCategoryLand as u8,
            ),
            EE_UNITS_UC_AREA_EFFECT_AT => {
                let r = &*rts(other);
                let pid = crate::units::host_fwd::player_id_of(r.mPlayer as u64);
                crate::units::host_fwd::sys::screens_aem_find(
                    std::ptr::addr_of_mut!(crate::units::host_fwd::sys::AE_MANAGER).cast(),
                    8,
                    r.mTileX as f32,
                    r.mTileY as f32,
                    pid,
                    false,
                    null_mut(),
                ) as usize as i64
            }
            EE_UNITS_UC_PHYSICS_STEP => {
                let pm = class_links(class)?.mPhysicsModel as *const c_long;
                crate::units::pm::ee_units_pm_step(*pm as i32, p(unit));
                0
            }
            EE_UNITS_UC_SOUND_PARAMETERS => {
                crate::units::uck_dispatch::game::ee_units_uck_sound(
                    p(class),
                    p(unit),
                    p(a),
                    &mut f[0],
                    &mut f[1],
                    &mut f[2],
                );
                0
            }
            EE_UNITS_UC_COMPLEX_CREATE => crate::units::u12a_small::game::ee_units_cu_create_init(
                p(class),
                p(a),
                p(b as u64),
                c as u32 as c_ulong,
            ) as usize as i64,
            EE_UNITS_UC_SET_PHYSICAL_LOCATION => {
                crate::units::host_fwd::set_unit_transform(other, *(b as usize as *const [[f32; 4]; 4]));
                0
            }
            EE_UNITS_UC_LAUNCH_PROJECTILE => {
                let pt = [f[0], f[1], f[2]];
                i64::from(
                    crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                        crate::units::cls_dispatch::EE_UNITS_BODY_LAUNCH_PROJECTILE,
                        p(a),
                        p(b as u64),
                        std::ptr::addr_of!(pt) as usize as u64,
                        0,
                        0,
                        null_mut(),
                    ) != 0,
                )
            }
            EE_UNITS_UC_CAN_ATTACK_CLASS => {
                i64::from(crate::units::host_fwd::can_attack_class(unit, (*uf(a)).mUnitClass as u64))
            }
            EE_UNITS_UC_CREATE_DEATH_CLASS_UNIT => {
                let death_cls = class_links(class)?.mDeathClass;
                let r = &*rts(unit);
                let t = WorldRead::begin();
                let p0_id = WorldView::global(&t)?.player(0)?.id() as c_long as i64;
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT,
                    death_cls.cast(),
                    null_mut(),
                    0,
                    (r.mTileX as u32 as i64) | ((r.mTileY as u32 as u64 as i64) << 32),
                    p0_id * 2,
                    null_mut(),
                );
                0
            }
            EE_UNITS_UC_RESET_TRAIL_TIMER => {
                let fx = class_links(class)?.mTrailEffect as *const ee_data::tables::EeDataGraphicEffectFields;
                let t = (*fx).mTime1 as c_long;
                let slot = &mut (*cx(unit)).mTrailEffectTimer;
                if *slot != t {
                    *slot = t;
                }
                0
            }
            EE_UNITS_UC_RIPPLE_EFFECT_AT => {
                use crate::world::effects::{effects, EffectPlace, EffectRequest};
                let m = *(a as usize as *const [[f32; 4]; 4]);
                effects().create(&EffectRequest {
                    graphic_effect: class_links(class)?.mRippleEffect as u64,
                    place: EffectPlace::Transformation(ee_base::math::types::GeTransformation { m }),
                });
                0
            }
            EE_UNITS_UCS_BALLISTIC_PITCH => {
                let u = &*cx(unit);
                let launcher_type = (*class_fields(u.mLauncherClass as u64)?).mUnitType as usize;
                let stats = crate::units::player_upgrades::at((*rts(unit)).mPlayer as u64, launcher_type);
                i64::from(
                    crate::units::uu_fill::game::ee_units_lf_ballistic_pitch(
                        u.mOwner as u64,
                        stats,
                        a as usize as *const [f32; 3],
                        b as usize as *const [f32; 3],
                        &mut f[0],
                    ) != 0,
                )
            }
            EE_UNITS_UCS_SET_BLINK_COLOR => {
                let slot = &mut (*cx(other)).mColor;
                let col = ee_base::math::types::GeColor { red: 0.9, green: 0.0, blue: 0.2 };
                if *slot != col {
                    *slot = col;
                }
                0
            }
            EE_UNITS_UCP_PROTECTED_OF => {
                i64::from(crate::units::host_fwd::is_protected((*uf(other)).mComplexUnit as u64))
            }
            EE_UNITS_UCP_TILE_SEEN => {
                let player = (*rts(unit)).mPlayer as u64;
                let t = WorldRead::begin();
                let sees_all = crate::world::view::PlayerView::of(&t, player).is_some_and(|pl| pl.sees_all());
                let seen = crate::units::host_fwd::tile_visibility((*rts(a)).mTile as u64, player) > 1 || sees_all;
                i64::from(seen)
            }
            EE_UNITS_UCB_R_RANDOM_LOCATION => {
                let center = [f[0], f[1], f[2]];
                crate::units::host_fwd::sys::gamecpp_calamity_class_random_location(
                    p(a),
                    &center,
                    f.as_mut_ptr().cast(),
                );
                0
            }
            EE_UNITS_UCB_ADD_PENDING => {
                let lists = (*crate::units::player_objects::objects_of(a)).mGroupLists;
                crate::units::host_fwd::sys::rts_eeplayer_add_pending_units(p(a), lists.cast(), false, true);
                0
            }
            EE_UNITS_UCB_ENERGY_WALL => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_SPACE_ENERGY_WALL,
                    (*uf(a)).mComplexUnit as u64,
                    0,
                    1,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_UCB_SET_COLOR => {
                let slot = &mut (*cx(other)).mColor;
                let col = if b != 0 {
                    ee_base::math::types::GeColor { red: 0.0, green: 1.0, blue: 0.0 }
                } else {
                    ee_base::math::types::GeColor { red: 1.0, green: 1.0, blue: 1.0 }
                };
                if *slot != col {
                    *slot = col;
                }
                0
            }
            EE_UNITS_UCB_LOCATION_YAW => {
                let orient = ee_base::math::types::GeTransformation { m: crate::units::host_fwd::unit_transform(unit) }
                    .orientation();
                f[0] = orient.yaw;
                f[1] = orient.pitch;
                f[2] = orient.roll;
                0
            }
            EE_UNITS_UCB_SET_CARGO_SCALE => {
                let s = (*crate::units::rec::stats(other)).mScale
                    * ((f[0] * 0.5) / (*crate::units::rec::class(other)).mCruiseAltitude + 0.5);
                crate::units::host_fwd::set_unit_scale(other, s);
                0
            }
            EE_UNITS_UCA_AIRPLANE_MODEL => {
                let pm = class_links(class)?.mPhysicsModel as *const c_long;
                i64::from(!pm.is_null() && (*pm == 1 || *pm == 10))
            }
            EE_UNITS_UC_TERRAIN_PITCH => {
                f[0] = crate::units::host_fwd::sys::gamecpp_map_terrain_pitch(p(a), b as usize as *const [[f32; 4]; 4]);
                0
            }
            EE_UNITS_UC_TERRAIN_ROLL => {
                f[0] = crate::units::host_fwd::sys::gamecpp_map_terrain_roll(p(a), b as usize as *const [[f32; 4]; 4]);
                0
            }
            EE_UNITS_UC_LEVEL_GROUND => {
                let mesh = crate::units::host_fwd::sys::map_mesh_handle(a);
                crate::units::cls_level_host::ee_units_lv_level_ground(
                    class,
                    mesh,
                    b as c_ulong as u64,
                    c as c_ulong as u64,
                    f.as_mut_ptr(),
                );
                0
            }
            EE_UNITS_UC_CLOSEST_TILE => {
                let xy = a as usize as *mut c_long;
                crate::units::host_fwd::sys::map_closest_tile(0, f.as_ptr(), xy, xy.add(1));
                0
            }
            crate::units::uca_air::EE_UNITS_UCA_CLOSEST_TILE => {
                let xy = a as usize as *mut c_long;
                crate::units::host_fwd::sys::map_closest_tile(0, f.as_ptr(), xy, xy.add(1)) as i64
            }
            // the players' events (player_events.rs): the converted unit a's player's, from the priest's tile; the
            // transport's player's at (b, c)
            EE_UNITS_UCP_CONVERSION_EVENT => {
                let (o, u) = (&*rts(a), &*rts(unit));
                crate::units::host_fwd::add_event(o.mPlayer as u64, o.mTileX, o.mTileY, (u.mTileX, u.mTileY), 1, -1)
            }
            EE_UNITS_UCX_UNLOAD_EVENT => crate::units::host_fwd::add_event(
                (*rts(unit)).mPlayer as u64,
                b as c_long,
                c as c_long,
                crate::units::host_fwd::NO_SOURCE,
                2,
                0x274e,
            ),
            // the calamity manager's class media for player a; the volcano's class into the pointer at a
            EE_UNITS_UC_CALAMITY_LOAD | EE_UNITS_UC_CALAMITY_UNLOAD => {
                crate::units::host_fwd::sys::g_calamity_media(p(a), b as c_ulong, op == EE_UNITS_UC_CALAMITY_LOAD);
                0
            }
            EE_UNITS_UCB_R_VOLCANO_CLASS => {
                let class = crate::units::host_fwd::sys::g_calamity_class(9);
                *(a as usize as *mut *mut c_void) = class;
                i64::from(!class.is_null())
            }
            EE_UNITS_UCS_DECAL => {
                crate::units::host_fwd::sys::gamecpp_fx_place_impact_decal(p(unit), f.as_ptr());
                0
            }
            // the weather's IsInStorm(the unit's tile, false, true)
            EE_UNITS_UC_IN_STORM => {
                let r = &*rts(unit);
                i64::from(crate::units::host_fwd::sys::g_in_storm(r.mTileX, r.mTileY))
            }
            // `EEReplaceUnit(a, b, class c)` (uu_body.rs)
            EE_UNITS_UCB_REPLACE_UNIT => crate::units::uu_body::game::ee_units_ub_body(
                crate::units::uu_body::EE_UNITS_UB_DO_REPLACE_UNIT,
                a,
                c as u64,
                b as c_long as c_ulong as i64,
                0,
                0,
            ),
            // `EEComputeSoundParameters(volume, the point f, f[0], f[1], f[2], 4)` (uu_ffi.rs)
            EE_UNITS_UC_R_COMPUTE_SOUND | EE_UNITS_UCP_SOUND_AT => {
                let at = [f[0], f[1], f[2]];
                let volume = if op == EE_UNITS_UC_R_COMPUTE_SOUND { f[3] } else { 1.0 };
                let out = f.as_mut_ptr();
                crate::units::uu_ffi::ee_units_uu_compute_sound(volume, &at, out, out.add(1), out.add(2));
                0
            }
            // `EEGetDopplerPitch(unit a, sound b, &f[0], &f[1], &f[2])`: the pitch of volume f[0] against the camera
            // (`gWorld.mTransformation`'s position; uu_adapt.rs)
            EE_UNITS_UC_R_DOPPLER_PITCH => {
                let l = crate::world::layout::layout();
                let w = &*crate::units::host_fwd::at::<crate::records::EeRtsWorldFields>(
                    l.world_address,
                    l.rts_world_fields as usize,
                );
                let m = w.mTransformation.m;
                crate::units::uu_adapt::ee_units_uu_doppler_pitch_of(
                    a,
                    f[0],
                    m[0][3],
                    m[1][3],
                    m[2][3],
                    f.as_mut_ptr().add(2),
                );
                0
            }
            // the goals' members (EEUnitAI.cpp's one-call bodies)
            EE_UNITS_UC_HEAL_GOAL => cast(state(), K::kGoalHealUnit) as i64,
            EE_UNITS_UC_GOAL_LOCATION | EE_UNITS_UCA_GOAL_LOCATION => point(EE_UNITS_GOAL_LOCATION, a, 0, f),
            EE_UNITS_UCS_GOAL_LOCATION => point(EE_UNITS_GOAL_LOCATION, state(), 0, f),
            EE_UNITS_UC_R_GOAL_DESTINATION | EE_UNITS_UCX_DESTINATION | EE_UNITS_UCA_DESTINATION => {
                point(EE_UNITS_GOAL_DESTINATION, a, unit, f)
            }
            EE_UNITS_UC_GOAL_KIND => i64::from(kind(a)),
            EE_UNITS_UC_ATTACK_TARGET => attack_of(cast(a, K::kGoalAttackUnit)).target as i64,
            EE_UNITS_UCS_ATTACK_TARGET => attack_of(state()).target as i64,
            EE_UNITS_UCA_ATTACK_TARGET => attack_of(a).target as i64,
            EE_UNITS_UCP_CONVERSION_TARGET => attack_of(cast(state(), K::kGoalAttackUnit)).target as i64,
            EE_UNITS_UC_GOAL_SUITS => i64::from(call(EE_UNITS_GOAL_SUITS, a, b as u64, 0) != 0),
            EE_UNITS_UC_GOAL_CLONE => call(EE_UNITS_GOAL_CLONE, a, 0, u64::from((*g(a)).b1c)),
            EE_UNITS_UC_GOAL_IS_LOAD => i64::from(kind(a) == 7 || kind(a) == 12),
            EE_UNITS_UC_GOAL_ADD_CREATED => {
                call(EE_UNITS_GOAL_ADD_CREATED_UNIT, a, b as u64, 0);
                0
            }
            EE_UNITS_UC_LOAD_CONTAINER => call(EE_UNITS_GOAL_LOAD_FIELDS, cast(a, K::kGoalLoadGarrison), 0, 0),
            EE_UNITS_UC_ADD_LOAD_UNIT => {
                call(EE_UNITS_GOAL_LOAD_ADD_UNIT, cast(a, K::kGoalLoadGarrison), b as u64, 0);
                0
            }
            EE_UNITS_UC_R_GATHER_RESOURCE => call(EE_UNITS_GOAL_GATHER_FIELDS, a, 0, 0),
            EE_UNITS_UC_GOAL_SET_LOCATION => {
                ee_units_location_goal_set_point(a, f[0], f[1], f[2]);
                0
            }
            // `delete goal`: its destructor's DESTROY, then its storage
            EE_UNITS_UC_DELETE_GOAL => {
                if a != 0 {
                    call(EE_UNITS_GOAL_DESTROY, a, 0, 0);
                    ee_units_goal_dealloc(g(a) as *mut EeUnitsGoalBase);
                }
                0
            }
            EE_UNITS_UC_QUEUED_GOAL => crate::units::goals::ee_units_unit_queued_goal(unit, b as c_ulong as u32) as i64,
            EE_UNITS_UC_QUEUE_LEN => crate::units::goals::ee_units_gq_len(queue(unit, b as c_ulong as i64)) as i64,
            EE_UNITS_UC_QUEUE_GOAL => {
                crate::units::goals::ee_units_gq_get(queue(unit, b as c_ulong as i64), c as usize) as i64
            }
            EE_UNITS_UCB_CLEAR_QUEUE0 => {
                crate::units::goals::ee_units_gq_clear(queue(other, 0));
                0
            }
            EE_UNITS_UCB_GOAL_WORK | EE_UNITS_UCP_GOAL_WORK => {
                call(EE_UNITS_GOAL_WORK, state(), unit, 0);
                0
            }
            EE_UNITS_UCA_GOAL_STEP => {
                call(EE_UNITS_GOAL_STEP, a, unit, 0);
                0
            }
            EE_UNITS_UCA_GOAL_START_ACTION => call(EE_UNITS_GOAL_START_ACTION, a, 0, 0) as c_long as i64,
            EE_UNITS_UCA_SET_ATTACK_TARGET => {
                call(EE_COMBAT_GOAL_SET_TARGET, a, b as u64, 0);
                0
            }
            EE_UNITS_UCA_GOAL_B1C => i64::from((*g(a)).b1c),
            EE_UNITS_UCB_EXPLORE_CAST => cast(a, K::kGoalExplore) as i64,
            EE_UNITS_UCB_ATTACK_CAST => cast(a, K::kGoalAttackUnit) as i64,
            EE_UNITS_UCB_HAS_LOCATION | EE_UNITS_UCA_HAS_LOCATION => has_location(a),
            EE_UNITS_UCA_GOAL_CAST => {
                if a != 0 && i64::from(kind(a)) == b as u8 as i64 {
                    a as i64
                } else {
                    0
                }
            }
            EE_UNITS_UCA_LOCATION_POINT => {
                let at = ee_units_goal_location_point_any(g(a));
                f[..3].copy_from_slice(&[at.x, at.y, at.z]);
                0
            }
            EE_UNITS_UCA_PATROL_TILE_X => (*rts(call(EE_UNITS_GOAL_PATROL_TARGET, a, 0, 0) as u64)).mTileX as i64,
            EE_UNITS_UCA_PATROL_TILE_Y => (*rts(call(EE_UNITS_GOAL_PATROL_TARGET, a, 0, 0) as u64)).mTileY as i64,
            // the new goals (EEUGRust::New*)
            EE_UNITS_UC_NEW_LOCATION => {
                h(ee_units_goal_new_location(false, f[0], f[1], f[2], true, false, 0.0, false, 0)) as i64
            }
            EE_UNITS_UC_NEW_LOCATION_2D => {
                h(ee_units_goal_new_location(false, f[0], f[1], 0.0, true, false, 0.0, false, 0)) as i64
            }
            EE_UNITS_UCA_NEW_LOCATION => {
                h(ee_units_goal_new_location(b != 0, f[0], f[1], f[2], true, false, 0.0, false, 0)) as i64
            }
            EE_UNITS_UC_NEW_GATHER => {
                h(ee_units_goal_new_io(K::kGoalGather as u8, true, EE_UNITS_GOAL_NEW_GATHER, a, 0, null_mut())) as i64
            }
            EE_UNITS_UC_NEW_ATTACK_GROUND => h(new_ground(f, false)) as i64,
            EE_UNITS_UC_NEW_ATTACK_UNIT => h(ee_units_goal_new_call(
                K::kGoalAttackUnit as u8,
                false,
                EE_COMBAT_GOAL_NEW_ATTACK,
                other,
                b as u64,
                0,
                0,
                0,
            )) as i64,
            EE_UNITS_UCG_NEW_UNLOAD_TRANSPORT | EE_UNITS_UCB_NEW_UNLOAD_TRANSPORT => new_unload(other, b, c),
            EE_UNITS_UCS_ATTACK_GROUND | EE_UNITS_UCB_R_ATTACK_GROUND => set_goal(unit, new_ground(f, false)),
            EE_UNITS_UCA_ATTACK_GROUND_GOAL => set_goal(unit, new_ground(f, (*g(a)).b1c)),
            EE_UNITS_UCA_SET_GOAL => set_goal(unit, g(a) as *mut EeUnitsGoalBase),
            // the unit's Rust bodies on a goal's answer
            EE_UNITS_UC_ADD_BUILD_TARGET => {
                use crate::units::{cu_body::game::ee_units_cu_body, cu_cargo::EE_UNITS_CU_DO_ADD_BUILD_TARGET};
                let target = call(EE_UNITS_GOAL_BUILD_FIELDS, cast(b as u64, K::kGoalBuildRepair), 0, 0);
                ee_units_cu_body(EE_UNITS_CU_DO_ADD_BUILD_TARGET, p(other), target, 0, 0);
                0
            }
            EE_UNITS_UC_START_GOAL_ACTION => {
                use crate::units::cu_body::{game::ee_units_cu_body, EE_UNITS_CU_DO_START_ACTION};
                let action = call(EE_UNITS_GOAL_START_ACTION, (*cx(other)).mGoalState as u64, 0, 0) as c_long;
                ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, p(other), action as i64, 0, 0);
                0
            }
            EE_UNITS_UCA_HOME_LOAD => {
                use crate::units::{cu_body::game::ee_units_cu_body, cu_cargo::EE_UNITS_CU_DO_LOAD_CARGO};
                ee_units_cu_body(EE_UNITS_CU_DO_LOAD_CARGO, (*cx(unit)).mHomeBase.cast(), unit as i64, 1, 0);
                0
            }
            EE_UNITS_UC_INVERSE_MAX_VELOCITY => {
                use crate::units::uc_rest::game::ee_units_uc_rest_f;
                f[0] = ee_units_uc_rest_f(EE_UNITS_UC_DO_R_INVERSE_MAX_VELOCITY, null_mut(), p(unit), 0, 0.0, 0.0, 0.0);
                0
            }
            EE_UNITS_UC_UNIT_LOAD_MEDIA => {
                use crate::units::unit_calls::{game::ee_units_unit_call, EE_UNITS_VC_LOAD_MEDIA};
                ee_units_unit_call(EE_UNITS_VC_LOAD_MEDIA, p(a), i64::from(b != 0), 0, 0, 0);
                0
            }
            EE_UNITS_UC_INSERT_UNLISTED => {
                crate::units::us_fill::game::ee_units_store_insert_unlisted_object(a);
                0
            }
            // EEUnit.h's inline setters (`if (m != v) m = v`)
            EE_UNITS_UC_SET_PRODUCTION_TIME => {
                (*cx(unit)).mProductionTime = b as c_long;
                0
            }
            EE_UNITS_UC_SET_ROTTING => {
                (*cx(other)).mRottingAwayTime = b as c_long;
                0
            }
            EE_UNITS_UC_SET_REGENERATION_TIMER => {
                (*cx(unit)).mRegenerationTimer = b as c_long;
                0
            }
            EE_UNITS_UC_SET_PHYSICS_ACTION => {
                (*cx(unit)).mCurrentPhysicsAction = b as c_long as c_ulong;
                0
            }
            EE_UNITS_UC_NOT_COMMANDABLE => {
                (*cx(unit)).mIsCommandable = false;
                0
            }
            EE_UNITS_UC_SET_PAUSED => {
                (*cx(unit)).mIsAnimationPaused = b != 0;
                0
            }
            EE_UNITS_UC_SET_ANIMATION_TIME => {
                (*cx(unit)).mAnimationTime = b as c_ulong;
                0
            }
            EE_UNITS_UC_SET_NEXT_FRAME => {
                (*cx(unit)).mNextFrame = b as c_ulong as c_long;
                0
            }
            EE_UNITS_UC_SET_TRAIL_TIMER => {
                (*cx(unit)).mTrailEffectTimer = b as c_long;
                0
            }
            EE_UNITS_UC_KEEP_LAST_HIT_POINTS => {
                (*cx(unit)).mLastHitPoints = (*uf(unit)).mHitPoints;
                0
            }
            EE_UNITS_UC_OWN_LAUNCHER_CLASS => {
                (*cx(other)).mLauncherClass = (*uf(other)).mUnitClass;
                0
            }
            EE_UNITS_UC_SET_LAUNCHER => {
                (*cx(other)).mLauncherClass = class as usize as *mut _;
                0
            }
            // SetHeight: written only when it compares unequal (a -0.0 keeps a 0.0's bits, as the C++ setter did)
            EE_UNITS_UC_SET_HEIGHT_OF => {
                if (*cx(other)).mHeight != f[0] {
                    (*cx(other)).mHeight = f[0];
                }
                0
            }
            EE_UNITS_UC_R_SET_HEIGHT => {
                if (*cx(unit)).mHeight != f[0] {
                    (*cx(unit)).mHeight = f[0];
                }
                0
            }
            EE_UNITS_UCB_SET_GATE_DIRECTION_OF => {
                (*cx(other)).mGateDirection = b as c_ulong;
                0
            }
            EE_UNITS_UCB_SET_EXITING => {
                (*cx(unit)).mExitingUnitID = b as c_ulong as c_long;
                0
            }
            EE_UNITS_UCB_SET_FACING => {
                (*cx(unit)).mFacing = b as c_ulong;
                0
            }
            EE_UNITS_UCB_SET_TINTED | EE_UNITS_UCS_SET_TINTED => {
                (*cx(other)).mIsTinted = b != 0;
                0
            }
            EE_UNITS_UCX_SET_POWER => {
                (*cx(unit)).mPower = b as c_long;
                0
            }
            EE_UNITS_UC_SET_FULL_LAST_HIT_POINTS => {
                (*cx(unit)).mLastHitPoints = max_hit_points((*uf(unit)).mStats as u64)?;
                0
            }
            EE_UNITS_UC_SET_HEAL_SEARCH_TIMER => {
                (*cx(unit)).mHealSearchTimer = class_members(class)?.0;
                0
            }
            EE_UNITS_UC_SET_AMMUNITION => {
                (*cx(unit)).mAmmunition = class_members(class)?.1 as c_ulong;
                0
            }
            EE_UNITS_UC_SET_BEHAVIOR => {
                (*cx(unit)).mBehavior = class_members(class)?.2.cast();
                0
            }
            // the effects (world effects.rs: the game's registered ones)
            EE_UNITS_UC_HEAL_BETWEEN => i64::from(
                between_units(unit, crate::combat::goal_heal::ee_combat_heal_target(b as u64), a, c as u64) != 0,
            ),
            EE_UNITS_UC_HEAL_ON_TARGET => i64::from(
                unit_effect(crate::combat::goal_heal::ee_combat_heal_target(b as u64), a, c as u64, false) != 0,
            ),
            EE_UNITS_UC_PLACED_EFFECT => {
                use crate::world::effects::{effects, EffectPlace, EffectRequest};
                let at = ee_base::math::types::Ge3DPoint { x: f[0], y: f[1], z: f[2] };
                effects().create(&EffectRequest { graphic_effect: a, place: EffectPlace::Placed { at } });
                0
            }
            EE_UNITS_UC_ATTACHED_EFFECT_ON => {
                unit_effect(a, class_links(class)?.mAttachedEffect as u64, 0, b != 0);
                0
            }
            EE_UNITS_UC_CREATION_EFFECT_ON | EE_UNITS_UC_WORLD_CREATION_EFFECT_ON => {
                unit_effect(a, class_links(class)?.mCreationEffect as u64, 0, false);
                0
            }
            EE_UNITS_UC_DEATH_EFFECT_ON => {
                unit_effect(unit, class_links(class)?.mDeathEffect as u64, 0, false);
                0
            }
            EE_UNITS_UC_TRAIL_EFFECT_ON => {
                unit_effect(unit, class_links(class)?.mTrailEffect as u64, 0, false);
                0
            }
            EE_UNITS_UC_HORSE_BREATH => {
                between_units(
                    unit,
                    unit,
                    graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectHorseBreathUnits as u32),
                    0,
                );
                0
            }
            EE_UNITS_UCP_CREATE_INDICATOR => unit_effect(
                other,
                graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32),
                c as u64,
                false,
            ) as c_long as i64,
            EE_UNITS_UCP_CREATE_EFFECT => {
                unit_effect(unit, graphic_effect(b as c_long as u32), c as u64, false) as c_long as i64
            }
            EE_UNITS_UCP_HAS_ADAPTATION => {
                crate::units::host_fwd::has_power(unit, crate::tech_consts::EECivPowerID::kCivPowerAdaptation as c_long)
            }
            EE_UNITS_UCP_DESTROY_CLOAKED_EFFECT => destroy_effect((*cx(unit)).mCloaked as u32),
            EE_UNITS_UCP_DESTROY_GROW_EFFECT => destroy_effect((*cx(unit)).mGrowTime as u32),
            // the world's
            EE_UNITS_UC_WORLD_FLOAT | EE_UNITS_UC_R_WORLD_FLOAT => {
                f[0] = f32::from_bits(world_float(b as u32, false) as u32);
                0
            }
            EE_UNITS_UC_EXTRA_POPULATION => 1,
            EE_UNITS_UC_IN_CINEMATIC => i64::from(in_cinematic()?),
            EE_UNITS_UC_SEEN_BY_CURRENT => {
                i64::from(crate::combat::cg_query::ee_units_cgq_is_seen_by(unit, current_player()?, true))
            }
            // the class's flags (CreateUnitClasses')
            EE_UNITS_UC_SET_IS_WALL
            | EE_UNITS_UC_SET_IS_CYBER
            | EE_UNITS_UC_SET_IS_HORSE
            | EE_UNITS_UC_SET_IS_HUMAN
            | EE_UNITS_UC_SET_IS_MEDIC
            | EE_UNITS_UC_SET_IS_FLARE
            | EE_UNITS_UC_SET_IS_BOOBY_TRAP
            | EE_UNITS_UC_SET_IS_PARATROOPER_BOMBER
            | EE_UNITS_UC_SET_SKIPS_LINE_OF_FIRE => {
                let k = class_fields(a)?;
                let set = |s: usize| crate::app::unit_sets::ee_unit_sets_contains(s, (*k).mUnitType as u32);
                match op {
                    EE_UNITS_UC_SET_IS_WALL => (*k).mIsWall = set(9),
                    EE_UNITS_UC_SET_IS_CYBER => (*k).mIsCyber = set(0x38),
                    EE_UNITS_UC_SET_IS_HORSE => (*k).mIsHorse = set(0x6e),
                    EE_UNITS_UC_SET_IS_HUMAN => (*k).mIsHuman = set(0x71),
                    EE_UNITS_UC_SET_IS_MEDIC => (*k).mIsMedic = set(0x81),
                    EE_UNITS_UC_SET_IS_FLARE => (*k).mIsFlare = set(0x8a),
                    EE_UNITS_UC_SET_IS_BOOBY_TRAP => (*k).mIsBoobyTrap = set(0x97),
                    EE_UNITS_UC_SET_IS_PARATROOPER_BOMBER => (*k).mIsParatrooperBomber = set(0x96),
                    _ => (*k).mSkipsLineOfFireCheck = set(0x86),
                }
                0
            }
            EE_UNITS_UC_SET_LAND_BUILDING_CLASS => {
                use crate::units::{
                    cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING, uck_dispatch::game::ee_units_uck_dispatch,
                };
                let land =
                    ee_units_uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, p(a), null_mut(), 0, 0, 0, null_mut()) != 0;
                (*class_fields(a)?).mIsLandBuildingClass = land;
                0
            }
            // more Rust bodies (round 21, fork D's second pass)
            EE_UNITS_UC_UPDATE_ROTTING => {
                use crate::units::ucp_people::{game::ee_units_ucp_call, EE_UNITS_UCP_DO_ROTTING_TIME};
                ee_units_ucp_call(EE_UNITS_UCP_DO_ROTTING_TIME, null_mut(), p(unit), 0, 0) as c_long as i64
            }
            EE_UNITS_UC_CONTINUE_PRODUCTION => {
                use crate::units::cu_body::{game::ee_units_cu_body, EE_UNITS_CU_DO_START_PRODUCTION};
                if (*cx(unit)).mProductionTime == 0 && (*cx(unit)).mBuildQueue.mCount != 0 {
                    ee_units_cu_body(EE_UNITS_CU_DO_START_PRODUCTION, p(unit), 0, 0, 0);
                }
                0
            }
            // SetProjectileStart: written only when a coordinate compares unequal (GE3DPoint's operator!=)
            EE_UNITS_UC_SET_PROJECTILE_START => {
                let s = &mut (*cx(other)).mProjectileStart;
                if s.x != f[0] || s.y != f[1] || s.z != f[2] {
                    *s = ee_base::math::types::Ge3DPoint { x: f[0], y: f[1], z: f[2] };
                }
                0
            }
            EE_UNITS_UC_IS_FOUNDATION => {
                let kinds = &crate::units::kinds::EE_UNIT_OBJECT_KINDS;
                let complex = kinds[(*rts(unit)).mObjectKind.mValue as u8 as usize]
                    & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT
                    != 0;
                i64::from(complex && (*cx(unit)).mIsFoundation)
            }
            EE_UNITS_UC_CREATE_RUNWAYS => {
                let player = player_id(b as u64)?;
                crate::units::cls_level_host::ee_units_lv_create_runways(
                    class,
                    other,
                    player as c_long as i64,
                    u8::from(c != 0),
                );
                0
            }
            EE_UNITS_UC_CAN_PRODUCE => {
                let tech = class_fields(b as u64).map(|k| (*k).mTechnology)?;
                i64::from(crate::units::player_kind::ee_units_player_can_produce(
                    p(a),
                    tech as c_long,
                    0x20,
                    1,
                    false,
                    3,
                    null_mut(),
                ))
            }
            EE_UNITS_UC_FLAMING_CLASS => {
                let power = crate::tech_consts::EECivPowerID::kCivPowerFlamingArrows as i32;
                let unit_type = (*crate::tech::civ::ee_tech_civ_power_record(power)).mUnitType;
                class_at(unit_type as c_long as usize) as i64
            }
            EE_UNITS_UC_SET_PLANET => {
                use crate::units::uu_cloak::{game::ee_units_ck_body, EE_UNITS_CK_DO_LAND_CONTINENT_OF};
                (*cx(other)).mPlanetID = ee_units_ck_body(EE_UNITS_CK_DO_LAND_CONTINENT_OF, other, 0, 0, 0) as u16;
                0
            }
            EE_UNITS_UC_CHECK_BUTTONS | EE_UNITS_UC_LOAD_CLASS_MEDIA_OF => {
                use crate::units::player_rest::{game::ee_units_player_rest, EE_UNITS_PLAYER_REST_MEDIA_CHECK};
                let unit_type = class_fields(class).map(|k| (*k).mUnitType)?;
                ee_units_player_rest(
                    p(a),
                    EE_UNITS_PLAYER_REST_MEDIA_CHECK,
                    unit_type as u64,
                    i64::from(op == EE_UNITS_UC_CHECK_BUTTONS),
                    0,
                );
                0
            }
            EE_UNITS_UC_R_CAN_GET_TO_UNIT => i64::from(crate::astar::cm_inline::ee_astar_cm_can_get_to_unit(a, unit)),
            EE_UNITS_UC_R_FIND_DROP_LOCATION => {
                let mut at = [f[0], f[1], f[2]];
                crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, 0, &mut at);
                f[..3].copy_from_slice(&at);
                0
            }
            EE_UNITS_UC_R_ELEVATION => {
                f[0] = crate::combat::captured::ee_combat_elevation_captured(a as usize as *const _);
                0
            }
            EE_UNITS_UC_R_CONTINENT_OF => {
                crate::astar::cm_inline::ee_astar_cm_unit_continent_at(crate::units::host_fwd::cm(), other) as i64
            }
            EE_UNITS_UC_R_IS_SEEN => {
                i64::from(crate::combat::cg_query::ee_units_cgq_is_seen_by(a, current_player()?, true))
            }
            EE_UNITS_UC_IS_SEEN => {
                i64::from(crate::combat::cg_query::ee_units_cgq_is_seen_by(unit, current_player()?, true))
            }
            // the buildings' and people's free functions' bodies (ucn_noted.rs, uc_rest.rs, the conversion's cost)
            EE_UNITS_UCB_FIT_ON_UNIT => i64::from(crate::units::ucn_noted::ee_units_ucn_wall_gate_fit(
                (*rts(other)).mTileX as i32,
                (*rts(other)).mTileY as i32,
                b as i32,
                (b >> 32) as i32 as u32,
                c as u64,
            )),
            EE_UNITS_UCB_TILE_FREE => {
                use crate::units::uc_rest::{game::ee_units_uc_rest, EE_UNITS_UC_DO_R_TILE_FREE};
                let x = b as c_ulong as i64;
                let y = c as c_ulong as i64;
                i64::from(ee_units_uc_rest(EE_UNITS_UC_DO_R_TILE_FREE, null_mut(), p(other), 0, x, y, null_mut()) != 0)
            }
            EE_UNITS_UCB_FACING_QUARTER => {
                crate::units::ucn_noted::ee_units_ucn_facing(2, (*rts(unit)).mTileX as i32, (*rts(unit)).mTileY as i32)
                    as c_long as i64
            }
            EE_UNITS_UCP_CONVERSION_COST => conversion_cost(other),
            EE_UNITS_UCP_SPEND_FAITH => {
                (*cx(unit)).mPower = ((*cx(unit)).mPower as i64 - conversion_cost(unit)) as c_long;
                0
            }
            // the players' (player_kind.rs: `IsHuman` is the kind tag; the rts lists are ee_game's)
            EE_UNITS_UC_IS_HUMAN => is_human((*rts(unit)).mPlayer as u64),
            EE_UNITS_UC_PLAYER_IS_HUMAN => is_human(a),
            EE_UNITS_UCB_HUMAN_OF | EE_UNITS_UCB_PLAYER_HUMAN_OF => is_human((*rts(other)).mPlayer as u64),
            EE_UNITS_UCB_QUEUE_SHIFT_MODE => {
                let owner = crate::units::goals::ee_units_gq_unit(queue(unit, b as usize as i64));
                i64::from((*crate::world::player_fields::fields_of((*rts(owner)).mPlayer as u64)).mShiftMode)
            }
            EE_UNITS_UCB_REMOVE_KILLED => {
                sys::rts_player_remove_killed_units(p(a));
                0
            }
            EE_UNITS_UCB_FLUSH_PLACEMENTS => {
                sys::rts_world_flush_queued_placements(p(crate::world::layout::layout().world_address));
                0
            }
            EE_UNITS_UC_ADD_UNIT_ENTRY => {
                sys::rts_world_add_unit_entry(p(crate::world::layout::layout().world_address), p(a), p(b as u64));
                0
            }
            // round 21, fork H: the players' totals (cp player_world.rs), the globals, the positions, the map's
            // tiles and continents (uu_host.rs), the kinds' dispatchers and the shots' Rust bodies
            EE_UNITS_UC_TOTAL_POPULATION => {
                crate::cp::player_world::total_population((*rts(unit)).mPlayer as u64, true, false) as c_long as i64
            }
            EE_UNITS_UCX_TOTAL_POPULATION => {
                crate::cp::player_world::total_population((*rts(unit)).mPlayer as u64, false, false) as c_long as i64
            }
            EE_UNITS_UC_FREE_CAMERA => crate::units::host_fwd::free_camera(),
            EE_UNITS_UC_POSITION | EE_UNITS_UCS_POSITION | EE_UNITS_UCA_POSITION | EE_UNITS_UCB_POSITION_OF => {
                let of = match op {
                    EE_UNITS_UC_POSITION => a,
                    EE_UNITS_UCB_POSITION_OF => (*uf(a)).mComplexUnit as u64,
                    _ => unit,
                };
                f[..3].copy_from_slice(&crate::units::unit_geom::position_of(of));
                0
            }
            EE_UNITS_UC_R_CONTINENT_AT_TILE => Game.continent_at(b as c_long as i32, c as c_long as i32) as i64,
            EE_UNITS_UC_R_MAP_TILE_AT_TILE | EE_UNITS_UC_GET_TILE | EE_UNITS_UCA_GET_TILE | EE_UNITS_UCB_MAP_TILE => {
                let map = Game.map();
                Game.map_tile(map, b as c_long as i32, c as c_long as i32) as i64
            }
            EE_UNITS_UC_R_EDGE_TILE => i64::from(Game.is_edge_tile(b as c_long as i32, c as c_long as i32)),
            crate::units::uck_kinds::EE_UNITS_UCK_ACTION_CHANGED => {
                crate::units::upd_entry::ee_units_class_action_changed(b as i32, class, unit);
                0
            }
            crate::units::uck_kinds::EE_UNITS_UCK_UPDATE => {
                crate::units::upd_entry::ee_units_class_update(b as i32, class, unit);
                0
            }
            crate::units::uck_dispatch::EE_UNITS_UCK_D_IS_SIDE_PART => {
                i64::from(crate::combat::cg_context::side_part(unit)?)
            }
            EE_UNITS_UC_CLASS_IS_AIRCRAFT => crate::units::cu_fwd_view::is_aircraft(a),
            EE_UNITS_UC_ATTACK_FRAME_SET => {
                let k = class_fields((*uf(unit)).mUnitClass as u64)?;
                let stats = crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>(
                    (*uf(unit)).mStats as u64,
                    crate::world::layout::layout().stats_fields as usize,
                );
                i64::from(crate::units::cu_wheel::ee_units_cu_attack_frame_set(
                    (*cx(unit)).mIsSpecialAttack,
                    (*k).mUnitType as u32,
                    (*stats).mCanFireOverWalls,
                    (*cx(unit)).mIsFiringHigh,
                )) as c_long as i64
            }
            EE_UNITS_UCS_ON_TARGET_TILES => {
                use crate::units::ucs_shots::{game::ee_units_ucs_call, EE_UNITS_UCS_DO_ON_TARGET_TILES};
                let target = attack_of(state()).target;
                i64::from(
                    ee_units_ucs_call(EE_UNITS_UCS_DO_ON_TARGET_TILES, null_mut(), p(unit), target, null_mut()) != 0,
                )
            }
            EE_UNITS_UCS_FIND_DROP | EE_UNITS_UCA_FIND_DROP => {
                let mut at = [f[0], f[1], f[2]];
                let target = crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, 0, &mut at);
                f[..3].copy_from_slice(&at);
                target as i64
            }
            EE_UNITS_UCA_HIT_DISTANCE => {
                f[0] = crate::combat::cg_query::ee_units_cgq_hit_distance_squared(unit, a, -10000.0, -10000.0);
                0
            }
            EE_UNITS_UCA_CLASS_AT => class_at(b as usize) as i64,
            EE_UNITS_UCP_CONVERSION => {
                *(b as usize as *mut crate::combat::EeCombatConversionOut) =
                    crate::combat::captured::ee_combat_conversion_captured(a as usize as *const _);
                0
            }
            EE_UNITS_UCB_FACING_QUARTER_AT => {
                crate::units::ucn_noted::ee_units_ucn_facing(2, b as c_long as i32, c as c_long as i32) as c_long as i64
            }
            EE_UNITS_UCB_SET_LOCATION_OF => {
                let of = (*uf(a)).mComplexUnit as usize as *mut c_void;
                crate::units::u12a_small::game::ee_units_cu_set_location(of, f[0], f[1], f[2], true);
                0
            }
            // the upgrade's button and range from its class (Init's)
            EE_UNITS_UC_R_UPGRADE_BUTTON | EE_UNITS_UC_R_UPGRADE_RANGE => {
                use crate::world::layout::layout;
                use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
                let links =
                    crate::units::host_fwd::at::<EeUnitsUnitClassUpgradeLinks>(a, layout().stats_links as usize);
                let own = (*links).mUnitClass as u64;
                let own_links = class_links(own)?;
                if op == EE_UNITS_UC_R_UPGRADE_BUTTON {
                    (*links).mButton = own_links.mButton;
                } else {
                    let projectile = own_links.mProjectileClass as u64;
                    let fields = |k: u64| {
                        crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                            k,
                            layout().unit_class_fields as usize,
                        )
                    };
                    let range = (*fields(own)).mRange;
                    crate::units::improve::ee_units_upgrade_set_range(
                        crate::units::host_fwd::at::<EeUnitsUnitClassUpgradeFields>(a, layout().stats_fields as usize),
                        fields(own),
                        if projectile == 0 { std::ptr::null() } else { fields(projectile) },
                        range,
                    );
                }
                0
            }
            // the empty UpdateDone, the queue's front, the target tests, the stats' scale
            EE_UNITS_UC_UPDATE_DONE => 0,
            EE_UNITS_UCB_QUEUE_FRONT_OF => {
                crate::units::goals::ee_units_gq_get(queue(other, b as usize as i64), 0) as i64
            }
            EE_UNITS_UCS_TARGET_BUILDING => {
                let k = (*uf(a)).mUnitClass as u64;
                let land = crate::units::cu_fwd_view::class_test(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
                    k,
                );
                i64::from(land != 0 || (*class_fields(k)?).mIsWall)
            }
            EE_UNITS_UCB_TARGET_BUILDING => {
                let k = (*uf(a)).mUnitClass as u64;
                let land = crate::units::cu_fwd_view::class_test(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
                    k,
                );
                i64::from(
                    land != 0 && (*uf(a)).mHitPoints > 0 && crate::units::uu_ffi::ee_units_uu_targetable(0, k, 0) != 0,
                )
            }
            EE_UNITS_UCA_STATS_SCALE => {
                let stats = crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>(
                    (*uf(unit)).mStats as u64,
                    crate::world::layout::layout().stats_fields as usize,
                );
                f[0] = (*stats).mScale;
                0
            }
            // the players' tech trees (tech_view.rs: `mTechnologies->Get(id)`)
            EE_UNITS_UC_FARM_TYPE => {
                let robotic = crate::tech_tree_ids::EETechTreeTechID::kTechRoboticFarmUpgrade as i64;
                if tech_node(a, robotic, |n| n.researched())? {
                    0x33a
                } else {
                    0x2a
                }
            }
            EE_UNITS_UCB_TECH_CLASS => {
                let class = tech_node(a, b as c_long as i64, node_unit_class)??;
                class_at(class as usize) as i64
            }
            EE_UNITS_UCA_FIGHTER_CLASS => {
                let player = {
                    let t = WorldRead::begin();
                    WorldView::global(&t)?.player(b as usize)?.handle()
                };
                tech_node(player, c, node_unit_class)?? as i64
            }
            EE_UNITS_UCP_RESEARCH_NODE => {
                tech_node((*rts(unit)).mPlayer as u64, (*cx(unit)).mCurrentResearch as i64, |n| n.handle()).unwrap_or(0)
                    as i64
            }
            // the buttons' counts (ee_game gamecpp)
            EE_UNITS_UC_BUTTON_ACQUIRE => {
                sys::button_acquire(p(a));
                0
            }
            EE_UNITS_UC_BUTTON_RELEASE => {
                sys::button_release(p(a));
                0
            }
            EE_UNITS_UC_NODE_BUTTON_ACQUIRE | EE_UNITS_UC_NODE_BUTTON_RELEASE => {
                let button = node_button(a)?;
                if op == EE_UNITS_UC_NODE_BUTTON_ACQUIRE {
                    sys::button_acquire(button);
                } else {
                    sys::button_release(button);
                }
                0
            }
            EE_UNITS_UC_SET_BUTTON => {
                let rec = &*(unit as usize as *const ee_data::tables::DbUnitClass);
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mButton = crate::units::host_fwd::sys::btn_get(rec.mButton as c_long).cast();
                0
            }
            EE_UNITS_UC_SET_MODEL => {
                let rec = &*(unit as usize as *const ee_data::tables::DbUnitClass);
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class,
                    crate::world::layout::layout().class_links as usize,
                );
                (*links).mModel = crate::units::host_fwd::sys::media_get(rec.mGraphic as c_ulong).cast();
                0
            }
            EE_UNITS_UC_ANIMAL_ID => (*(a as usize as *const ee_data::tables::EeDataAnimalFields)).mAnimalID as i64,
            EE_UNITS_UC_MODEL_LOAD | EE_UNITS_UC_MODEL_UNLOAD => {
                crate::units::host_fwd::sys::media_load(p(a), op == EE_UNITS_UC_MODEL_LOAD);
                0
            }
            EE_UNITS_UC_COMMAND_ACQUIRE | EE_UNITS_UC_COMMAND_RELEASE => {
                crate::units::host_fwd::sys::btn_acquire(b as c_long, op == EE_UNITS_UC_COMMAND_ACQUIRE);
                0
            }
            EE_UNITS_UC_SET_CLASS_MEDIA => {
                crate::units::host_fwd::player_class_media(
                    a,
                    b as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
                0
            }
            EE_UNITS_UC_UNLOAD_CLASS_MEDIA => {
                crate::units::host_fwd::player_class_media(
                    a,
                    b as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
                0
            }
            EE_UNITS_UC_R_UPGRADE_MODEL => {
                let cls = (*crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                );
                crate::units::host_fwd::upgrade_set_media(
                    a,
                    crate::units::upgrade_media::EE_UNITS_MEDIA_MODEL,
                    (*links).mModel as u64,
                );
                0
            }
            EE_UNITS_UC_R_UPGRADE_ACKNOWLEDGE => {
                let cls = (*crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                );
                crate::units::host_fwd::upgrade_set_media(
                    a,
                    crate::units::upgrade_media::EE_UNITS_MEDIA_ACKNOWLEDGE + b as usize,
                    (*links).mAcknowledgeSounds[b as usize] as u64,
                );
                0
            }
            EE_UNITS_UC_R_UPGRADE_CREATION => {
                let cls = (*crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                );
                crate::units::host_fwd::upgrade_set_media(
                    a,
                    crate::units::upgrade_media::EE_UNITS_MEDIA_CREATION,
                    (*links).mCreationSound as u64,
                );
                0
            }
            EE_UNITS_UC_R_UPGRADE_DEATH => {
                let cls = (*crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                );
                crate::units::host_fwd::upgrade_set_media(
                    a,
                    crate::units::upgrade_media::EE_UNITS_MEDIA_DEATH,
                    (*links).mDeathSound as u64,
                );
                0
            }
            EE_UNITS_UC_R_UPGRADE_SELECTION => {
                let cls = (*crate::units::host_fwd::at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let links = crate::units::host_fwd::at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                );
                crate::units::host_fwd::upgrade_set_media(
                    a,
                    crate::units::upgrade_media::EE_UNITS_MEDIA_SELECTION + b as usize,
                    (*links).mSelectionSounds[b as usize] as u64,
                );
                0
            }
            EE_UNITS_UC_R_ORBITAL_UPDATE => {
                #[repr(C)]
                struct EeOrbital {
                    _model: *mut c_void,
                    speed: f32,
                    angle: f32,
                }
                let orb = *(*cx(unit)).mOrbitals.cast::<*mut EeOrbital>().add(b as usize);
                crate::units::host_fwd::sys::gfx_orbital_update(
                    std::ptr::addr_of_mut!((*orb).angle),
                    (*orb).speed,
                    crate::units::host_fwd::tick_seconds(),
                );
                0
            }
            crate::units::ucg_sea::EE_UNITS_UCG_WHEEL_UPDATE => {
                #[repr(C)]
                struct EeWheel {
                    _model: *mut c_void,
                    radius: f32,
                    angle: f32,
                }
                let wheel = *(*cx(unit)).mWheels.cast::<*mut EeWheel>().add(b as usize);
                let cxf = &*cx(unit);
                let stats = &*crate::units::rec::stats(unit);
                (*wheel).angle =
                    crate::units::cu_wheel::ee_units_cu_wheel_angle(crate::units::cu_wheel::EeUnitsWheelIn {
                        angle: (*wheel).angle,
                        scale: crate::units::host_fwd::unit_scale(unit),
                        radius: (*wheel).radius,
                        mode: cxf.mCurrentPhysicsAction as u32,
                        speed: cxf.mVelocity,
                        yaw: cxf.mAngularVelocity.yaw,
                        inverse_max_velocity: stats.mInverseMaxVelocity,
                        inverse_max_angular_velocity: stats.mInverseMaxAngularVelocity,
                        max_velocity: stats.mMaxVelocity,
                        tick_seconds: crate::units::host_fwd::tick_seconds(),
                    });
                0
            }
            crate::units::uck_dispatch::EE_UNITS_UCK_D_AIR_SOUND => {
                let out = c as usize as *const *mut f32;
                let (v, pan, pitch) = (*out, *out.add(1), *out.add(2));
                crate::units::uc_rest::game::ee_units_uc_rest_sound(
                    crate::units::uc_rest::EE_UNITS_UC_SOUND_BASE,
                    p(class),
                    p(a),
                    p(b as u64),
                    v,
                    pan,
                    pitch,
                );
                let mut cam_out = [0.0f32; 4];
                crate::units::host_fwd::sys::uu_host_sound_view(
                    crate::units::uu_world::EE_UNITS_UU_SOUND_CAMERA,
                    &[0.0; 3],
                    &mut cam_out,
                );
                let cam = [cam_out[0], cam_out[1], cam_out[2]];
                let cxu = (*uf(a)).mComplexUnit as u64;
                let loc = crate::units::host_fwd::unit_transform(cxu);
                crate::units::uu_ffi::ee_units_uu_doppler_pitch_unnoted(*v, (*cx(cxu)).mVelocity, &loc, &cam, pitch);
                0
            }
            EE_UNITS_UCP_REMOVAL_SOUND | EE_UNITS_UCP_THUNDER_SOUND => {
                let epoch = crate::units::host_fwd::player_epoch((*rts(unit)).mPlayer as u64);
                crate::units::host_fwd::epoch_sound(epoch, op == EE_UNITS_UCP_THUNDER_SOUND) as i64
            }
            EE_UNITS_UC_MODEL_SOUND1 => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_sound(p(m), 0, (*cx(unit)).mAnimation as usize) as u64 as i64
            }
            EE_UNITS_UC_MODEL_SOUND2 => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_sound(p(m), 1, (*cx(unit)).mAnimation as usize) as u64 as i64
            }
            EE_UNITS_UC_MODEL_SOUNDS1_AT => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_sound(p(m), 0, b as usize) as u64 as i64
            }
            EE_UNITS_UC_MODEL_SOUNDS2_AT => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_sound(p(m), 1, b as usize) as u64 as i64
            }
            EE_UNITS_UC_TAG_LIST | EE_UNITS_UCA_TAG_LIST => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_tag_points(p(m), (*cx(unit)).mAnimation as usize) as u64 as i64
            }
            EE_UNITS_UC_TAG_COUNT | EE_UNITS_UC_TAGS_SIZE | EE_UNITS_UCA_TAG_COUNT => {
                (*(a as usize as *const crate::units::host_fwd::TagList)).size as i64
            }
            EE_UNITS_UC_FIND_TURRET_PART => {
                let m = crate::units::host_fwd::unit_model(unit);
                let list = &*(crate::units::host_fwd::sys::gobj_tag_points(p(m), (*cx(unit)).mAnimation as usize)
                    as *const crate::units::host_fwd::TagList);
                let tag = &**list.data.add((*cx(unit)).mWeaponTagPoint as usize);
                i64::from(crate::units::host_fwd::sys::preload_find_turret_part(
                    p(m),
                    tag.model,
                    a as usize as *mut c_ulong,
                ))
            }
            EE_UNITS_UC_MODEL_TAGS => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_find_tags(p(m), b as c_ulong as usize, c as c_long) as u64 as i64
            }
            EE_UNITS_UC_RIPPLE_TAGS => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_find_tags(p(m), (*cx(unit)).mAnimation as usize, 0x22) as u64 as i64
            }
            EE_UNITS_UC_TURRET_PART_COUNT => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_vec_len(p(m), 0) as i64
            }
            EE_UNITS_UC_TURRET_PART_POSITION => {
                let m = crate::units::host_fwd::unit_model(unit);
                let mut pos = [0.0f32; 3];
                crate::units::host_fwd::sys::gobj_turret_part(p(m), b as usize, &mut pos, null_mut());
                f[0] = pos[0];
                f[1] = pos[1];
                f[2] = pos[2];
                0
            }
            EE_UNITS_UC_TURRET_PART_TRANSFORM => {
                let m = crate::units::host_fwd::unit_model(unit);
                crate::units::host_fwd::sys::gobj_turret_part(
                    p(m),
                    b as usize,
                    null_mut(),
                    a as usize as *mut [[f32; 4]; 4],
                );
                0
            }
            EE_UNITS_UC_TAGS_SCALE => {
                crate::units::host_fwd::sys::gfx_tags_scale(
                    b as usize as *mut [[f32; 4]; 4],
                    crate::units::host_fwd::unit_scale(unit),
                );
                0
            }
            EE_UNITS_UC_TAG_POINT_AT => {
                let list = &*(a as usize as *const crate::units::host_fwd::TagList);
                let tag = *list.data.add(b as c_ulong as usize);
                let mut pt = [0.0f32; 3];
                crate::units::host_fwd::sys::gfx_tag_point(
                    tag.cast(),
                    crate::units::host_fwd::unit_frame(unit),
                    c as usize as *const [[f32; 4]; 4],
                    std::ptr::null(),
                    &mut pt,
                );
                f[0] = pt[0];
                f[1] = pt[1];
                f[2] = pt[2];
                0
            }
            EE_UNITS_UCB_TAGS_EMPTY => i64::from((*(a as usize as *const crate::units::host_fwd::TagList)).size == 0),
            EE_UNITS_UCB_TAGS_SCALE_STATS => {
                crate::units::host_fwd::sys::gfx_tags_scale(
                    b as usize as *mut [[f32; 4]; 4],
                    (*crate::units::rec::stats(unit)).mScale,
                );
                0
            }
            EE_UNITS_UCB_TAG0_POINT => {
                let list = &*(a as usize as *const crate::units::host_fwd::TagList);
                let tag = *list.data;
                let mut pt = [0.0f32; 3];
                crate::units::host_fwd::sys::gfx_tag_point(
                    tag.cast(),
                    crate::units::host_fwd::unit_frame(b as u64),
                    c as usize as *const [[f32; 4]; 4],
                    std::ptr::null(),
                    &mut pt,
                );
                f[0] = pt[0];
                f[1] = pt[1];
                f[2] = pt[2];
                0
            }
            EE_UNITS_UCB_UPDATE_TURRETS => {
                let m = crate::units::host_fwd::unit_model(unit);
                if crate::units::host_fwd::sys::gobj_vec_len(p(m), 0) != 0 {
                    crate::units::uc_create::game::ee_units_uc_call(
                        crate::units::uc_anim::EE_UNITS_UC_DO_TURN_TURRETS,
                        (*uf(unit)).mUnitClass.cast(),
                        p(unit),
                        0,
                        0,
                        0,
                        std::ptr::null(),
                        std::ptr::null(),
                    );
                }
                0
            }
            EE_UNITS_UCA_TAG_OFFSET => {
                let list = &*(a as usize as *const crate::units::host_fwd::TagList);
                let tag = *list.data.add((*cx(unit)).mWeaponTagPoint as usize);
                let mut pt = [0.0f32; 3];
                crate::units::host_fwd::sys::gfx_tag_offset(
                    tag.cast(),
                    crate::units::host_fwd::unit_frame(unit),
                    std::ptr::null(),
                    &mut pt,
                );
                f[0] = pt[0];
                f[1] = pt[1];
                f[2] = pt[2];
                0
            }
            _ => return None,
        })
    }
}

/// The answer of the class bodies' host's statement `op` (`ee_units_cls_host`'s and `EEUnitClassMoveOp`'s: `a` the
/// unit, `b` a goal or another object, `io.p` a point; None: the C++ host answers it).
///
/// # Safety
/// As the host's: live objects.
pub(crate) unsafe fn cls(
    op: i32,
    a: u64,
    b: u64,
    c: i64,
    d: i64,
    io: &mut crate::units::cls_host::EeUnitsClsIo,
) -> Option<i64> {
    use crate::units::cls_carrier_host::*;
    use crate::units::cls_host::{
        EE_UNITS_CLS_GOAL_HAS_LOCATION, EE_UNITS_CLS_QUEUE_GOALS, EE_UNITS_CLS_R_ATTACK_GOAL,
        EE_UNITS_CLS_R_ATTACK_TARGET_OF, EE_UNITS_CLS_R_LOAD_GOAL, EE_UNITS_CLS_R_LOAD_GOAL_TILE,
        EE_UNITS_CLS_R_PATROL_TARGET,
    };
    use crate::units::cls_level_host::EE_UNITS_CLS_LV_SET_FACING;
    use crate::units::cls_move_host::*;
    use crate::units::cls_status_host::EE_UNITS_CLS_ST_CAMOUFLAGE_TIMING;
    use crate::units::host_fwd::sys as game;
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let state = || (*cx(a)).mGoalState as u64;
        Some(match op {
            // the world's map and mesh (ee_game gamecpp unit_map.rs; sim round 1)
            crate::units::cls_host::EE_UNITS_CLS_IS_SPACE_MAP => crate::units::host_fwd::is_space_map(),
            EE_UNITS_CLS_CR_SET_SCALE => {
                crate::units::host_fwd::set_unit_scale(a, io.f);
                0
            }
            crate::units::cls_level_host::EE_UNITS_CLS_LV_CAMERA_OFF => {
                std::ptr::addr_of_mut!(crate::units::host_fwd::sys::CAMERA_FOLLOWING).write(false);
                0
            }
            EE_UNITS_CLS_MV_CLOSEST_TILE => {
                let xy = io.list.cast::<c_long>();
                game::map_closest_tile(0, io.p.as_ptr(), xy, xy.add(1)) as i64
            }
            crate::units::cls_level_host::EE_UNITS_CLS_LV_MESH_Z => {
                io.f = game::mesh_handle_z(a, c as c_ulong, d as c_ulong, false, 0.0);
                0
            }
            crate::units::cls_level_host::EE_UNITS_CLS_LV_SET_MESH_Z => {
                game::mesh_handle_z(a, c as c_ulong, d as c_ulong, true, io.f);
                0
            }
            crate::units::cls_level_host::EE_UNITS_CLS_LV_MAP_MESH => game::map_mesh_handle(0) as i64,
            crate::units::cls_host::EE_UNITS_CLS_R_TILE_LOCATION => {
                game::gamecpp_map_tile_location(
                    p(crate::units::host_fwd::world_map()),
                    c as c_long,
                    d as c_long,
                    io.p.as_mut_ptr(),
                );
                0
            }
            EE_UNITS_CLS_GOAL_HAS_LOCATION => has_location(state()),
            EE_UNITS_CLS_QUEUE_GOALS => crate::units::goals::ee_units_gq_len(queue(a, c as c_ulong as i64)) as i64,
            EE_UNITS_CLS_MV_GOAL_LOCATION => {
                ee_units_goal_point(EE_UNITS_GOAL_LOCATION, g(b), 0, &mut io.p, true);
                0
            }
            EE_UNITS_CLS_MV_GOAL_DESTINATION => {
                ee_units_goal_point(EE_UNITS_GOAL_DESTINATION, g(b), a, &mut io.p, true);
                0
            }
            EE_UNITS_CLS_MV_AUTO_WAYPOINT => {
                i64::from(crate::units::goal_calls::ee_units_location_goal_of(b).auto_waypoint)
            }
            EE_UNITS_CLS_MV_GATHER_GOAL => cast(b, K::kGoalGather) as i64,
            EE_UNITS_CLS_MV_GATHER_RESOURCE => call(EE_UNITS_GOAL_GATHER_FIELDS, b, 0, 0),
            // `GetAttackTarget()->GetComplexUnit()`
            EE_UNITS_CLS_MV_ATTACK_TARGET => (*uf(attack_of(b).target)).mComplexUnit as i64,
            EE_UNITS_CLS_MV_AVOIDS_ENEMIES => {
                i64::from(crate::units::player_kind::ee_units_player_avoids_enemies((*rts(a)).mPlayer.cast(), p(a)))
            }
            EE_UNITS_CLS_MV_FLEE_GOAL => {
                let goal = ee_units_goal_new_location(true, io.p[0], io.p[1], 0.0, true, false, 0.0, false, 0);
                crate::units::goals::ee_units_unit_set_goal(a, h(goal), c != 0, 0);
                0
            }
            EE_UNITS_CLS_CR_HAS_LOCATION => has_location(b),
            EE_UNITS_CLS_CR_DECK_GOAL => {
                h(ee_units_goal_new_location(false, io.p[0], io.p[1], io.p[2], true, false, 0.0, false, 0)) as i64
            }
            EE_UNITS_CLS_CR_SET_LOCATION_POINT => {
                crate::units::goal_calls::ee_units_goal_set_location_point_any(g(b), io.p[0], io.p[1], io.p[2]);
                0
            }
            EE_UNITS_CLS_CR_LOCATION_GOAL_POINT => {
                let at = ee_units_goal_location_point_any(g(state()));
                io.p = [at.x, at.y, at.z];
                0
            }
            EE_UNITS_CLS_LV_SET_FACING => {
                (*cx(a)).mFacing = c as c_ulong;
                0
            }
            EE_UNITS_CLS_ST_CAMOUFLAGE_TIMING => {
                use ee_data::world_constants::EEWorldConstant as W;
                io.f = f32::from_bits(world_float(W::kWorldCamouflageTiming as u32, false) as u32);
                0
            }
            EE_UNITS_CLS_R_LOAD_GOAL => cast(state(), K::kGoalLoadTransport) as i64,
            EE_UNITS_CLS_R_LOAD_GOAL_TILE => {
                let x = crate::units::goal_calls::ee_units_goal_field(EE_UNITS_GOAL_LOAD_FIELDS, g(b), 2) as c_long;
                let y = crate::units::goal_calls::ee_units_goal_field(EE_UNITS_GOAL_LOAD_FIELDS, g(b), 3) as c_long;
                i64::from(x as u32) | (i64::from(y as u32) << 32)
            }
            EE_UNITS_CLS_R_ATTACK_GOAL => cast(state(), K::kGoalAttackUnit) as i64,
            EE_UNITS_CLS_R_ATTACK_TARGET_OF => attack_of(b).target as i64,
            EE_UNITS_CLS_R_PATROL_TARGET => call(EE_UNITS_GOAL_PATROL_TARGET, b, 0, 0),
            // round 21, fork H: the minimap's dot, the cloak's area effects, the trial location
            crate::units::cls_status_host::EE_UNITS_CLS_ST_MINI_MAP
            | crate::units::cls_status_host::EE_UNITS_CLS_ST_MINI_MAP_SHOW => {
                use crate::units::host_fwd::{minimap, sys::gamecpp_minimap_move_unit};
                let (x, y) = ((*rts(a)).mTileX, (*rts(a)).mTileY);
                if op == crate::units::cls_status_host::EE_UNITS_CLS_ST_MINI_MAP {
                    gamecpp_minimap_move_unit(minimap(), p(a), x, y, -10000, -10000);
                } else {
                    gamecpp_minimap_move_unit(minimap(), p(a), -10000, -10000, x, y);
                }
                0
            }
            crate::units::cls_status_host::EE_UNITS_CLS_ST_AREA_CLOAK => {
                let list = std::ptr::addr_of_mut!((*cx(a)).mAffectingAreaEffects);
                let v = io.list as *mut c_long;
                crate::units::host_fwd::sys::screens_ael_apply_modifiers(list.cast(), 3, v, v.add(1), p(a));
                0
            }
            crate::units::cls_host::EE_UNITS_CLS_SET_LOCATION => {
                crate::units::u12a_small::game::ee_units_cu_set_location(p(a), io.p[0], io.p[1], io.p[2], false);
                0
            }
            crate::units::cls_carrier_host::EE_UNITS_CLS_CR_TAG_LIST => {
                let m = crate::units::host_fwd::unit_model(a);
                crate::units::host_fwd::sys::gobj_tag_points(p(m), (*cx(a)).mAnimation as usize) as u64 as i64
            }
            crate::units::cls_carrier_host::EE_UNITS_CLS_CR_TAG_COUNT => {
                (*(b as usize as *const crate::units::host_fwd::TagList)).size as i64
            }
            crate::units::cls_carrier_host::EE_UNITS_CLS_CR_TAG => {
                let list = &*(d as usize as *const crate::units::host_fwd::TagList);
                let tag = *list.data.add(c as usize);
                crate::units::host_fwd::sys::gfx_tag_point(
                    tag.cast(),
                    crate::units::host_fwd::unit_frame(b),
                    io.list as *const [[f32; 4]; 4],
                    std::ptr::null(),
                    &mut io.p,
                );
                0
            }
            crate::units::cls_host::EE_UNITS_CLS_R_HULL_CENTER => {
                let hc = crate::astar::cm_io::area(b).hull_center;
                (hc.x as u32 as i64) | ((hc.y as u32 as i64) << 32)
            }
            crate::units::cls_host::EE_UNITS_CLS_SHORE_IN_REGION => {
                extern "C" fn push(ctx: *mut c_void, x: c_long, y: c_long) {
                    // SAFETY: valid EeUnitsClsListHandle from io.list
                    unsafe {
                        crate::units::cls_host::ee_units_cls_push(
                            ctx as *mut crate::units::cls_host::EeUnitsClsListHandle,
                            x as i32,
                            y as i32,
                        );
                    }
                }
                let id = b as u16;
                crate::astar::area_shore::ee_astar_continent_shore_in_regions(a, &id, 1, c as c_long, io.list, push);
                0
            }
            crate::units::cls_host::EE_UNITS_CLS_SHORE_NEXT_TO => {
                extern "C" fn push(ctx: *mut c_void, x: c_long, y: c_long) {
                    // SAFETY: valid EeUnitsClsListHandle from io.list
                    unsafe {
                        crate::units::cls_host::ee_units_cls_push(
                            ctx as *mut crate::units::cls_host::EeUnitsClsListHandle,
                            x as i32,
                            y as i32,
                        );
                    }
                }
                crate::astar::area_shore::ee_astar_continent_shore_next_to(a, b as u16, io.list, push);
                0
            }
            crate::units::cls_host::EE_UNITS_CLS_ADJACENT_IDS => {
                if let Some(r) = crate::astar::world_view::cm() {
                    let cap = r.flags_width.max(0) as usize;
                    let mut ids = vec![0u16; cap];
                    let n = crate::astar::cm_queries::ee_astar_cmq_adjacent_ids(r, b as u16, false, ids.as_mut_ptr());
                    for &id in &ids[..n] {
                        crate::units::cls_host::ee_units_cls_push(
                            io.list as *mut crate::units::cls_host::EeUnitsClsListHandle,
                            i32::from(id),
                            0,
                        );
                    }
                }
                0
            }
            _ => return None,
        })
    }
}

/// The answer of the shot host's statement `op` (`ee_units_shot_op`'s: `unit` the shot, `class` its class, `arg`,
/// `arg1` values; None: the C++ host answers it).
///
/// # Safety
/// As the host's: the live shot and class.
pub(crate) unsafe fn shot(op: i32, unit: u64, class: u64, arg: i32, arg1: i32) -> Option<i32> {
    use crate::combat::shots::*;
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            EE_COMBAT_SHOT_R_RANDOM => crate::units::uc_view::physics_generate().to_bits() as i32,
            EE_COMBAT_SHOT_R_WORLD_CLEARING => {
                let t = WorldRead::begin();
                i32::from(WorldView::global(&t)?.clearing())
            }
            EE_COMBAT_SHOT_R_FLAMING_CHANCE => {
                let power = crate::tech_consts::EECivPowerID::kCivPowerFlamingArrows as i32;
                ((*crate::tech::civ::ee_tech_civ_power_record(power)).mChance as f32).to_bits() as i32
            }
            EE_COMBAT_SHOT_R_FREE_CAMERA => crate::units::host_fwd::free_camera() as i32,
            EE_COMBAT_SHOT_MINIMAP_OFF => {
                use crate::units::host_fwd::{minimap, sys::gamecpp_minimap_move_unit};
                gamecpp_minimap_move_unit(minimap(), p(unit), (*rts(unit)).mTileX, (*rts(unit)).mTileY, -10000, -10000);
                0
            }
            EE_COMBAT_SHOT_R_TARGET_HIT_POINTS => {
                (*uf(attack_of((*cx(unit)).mGoalState as u64).target)).mHitPoints as i32
            }
            EE_COMBAT_SHOT_UPDATE_ROTTING => {
                use crate::units::ucp_people::{game::ee_units_ucp_call, EE_UNITS_UCP_DO_ROTTING_TIME};
                ee_units_ucp_call(EE_UNITS_UCP_DO_ROTTING_TIME, null_mut(), p(unit), 0, 0);
                0
            }
            EE_COMBAT_SHOT_DEATH_EFFECT => {
                unit_effect(unit, class_links(class)?.mDeathEffect as u64, 0, false);
                0
            }
            EE_COMBAT_SHOT_UNLOAD_CARGO => {
                use crate::units::cu_body::game::ee_units_cu_body;
                use crate::units::cu_cargo::EE_UNITS_CU_DO_UNLOAD_CARGO_AT_TILE;
                let (x, y) = (f32::from_bits(arg as u32) as c_long, f32::from_bits(arg1 as u32) as c_long);
                ee_units_cu_body(EE_UNITS_CU_DO_UNLOAD_CARGO_AT_TILE, p(unit), x as i64, y as i64, 0);
                0
            }
            EE_COMBAT_SHOT_SIGHT_OFF | EE_COMBAT_SHOT_SIGHT_ON => {
                use crate::units::unit_calls::{
                    game::ee_units_unit_call, EE_UNITS_VC_SIGHT_OFF_HERE, EE_UNITS_VC_SIGHT_ON_HERE,
                };
                let what =
                    if op == EE_COMBAT_SHOT_SIGHT_OFF { EE_UNITS_VC_SIGHT_OFF_HERE } else { EE_UNITS_VC_SIGHT_ON_HERE };
                ee_units_unit_call(what, p(unit), 0, 0, 0, 0);
                0
            }
            EE_COMBAT_SHOT_HANDLE_ACTION_CHANGED => {
                use crate::units::{actions::EE_UNITS_ACTION_BASE, upd_entry::ee_units_class_action_changed};
                ee_units_class_action_changed(EE_UNITS_ACTION_BASE, class, unit);
                0
            }
            EE_COMBAT_SHOT_REFRESH_SOUND => {
                use crate::units::uc_body::{game::ee_units_uc_body, EE_UNITS_UC_DO_REFRESH_SOUND};
                ee_units_uc_body(EE_UNITS_UC_DO_REFRESH_SOUND, p(class), p(unit));
                0
            }
            EE_COMBAT_SHOT_CREATE_CALAMITY => {
                let target = attack_of((*cx((*uf(unit)).mComplexUnit as u64)).mGoalState as u64).target;
                let tid = (*rts(target)).mUnitID as c_ulong;
                let pid = crate::units::host_fwd::player_id_of((*rts(unit)).mPlayer as u64);
                crate::units::host_fwd::sys::g_calamity_create(2, 0x18, c_ulong::MAX, tid, 0, 0, pid);
                0
            }
            EE_COMBAT_SHOT_STEP_PHYSICS => {
                let pm = class_links(class)?.mPhysicsModel as *const c_long;
                crate::units::pm::ee_units_pm_step(*pm as i32, p(unit));
                0
            }
            _ => return None,
        })
    }
}

/// The answer of the shot host's statement `op` (`ee_units_shot_op64`'s: `a` an object, `b` a value, `f` a point;
/// None: the C++ host answers it).
///
/// # Safety
/// As the host's: the live shot and class, `f` three writable floats.
pub(crate) unsafe fn shot64(op: i32, unit: u64, class: u64, a: u64, b: i64, f: *mut f32) -> Option<i64> {
    use crate::combat::shots::*;
    // SAFETY: the host's contract
    unsafe {
        let at = [*f, *f.add(1), *f.add(2), 0.0];
        Some(match op {
            // the flaming calamity's class into the pointer at a
            EE_COMBAT_SHOT_X_FLAMING_CLASS => {
                let class = crate::units::host_fwd::sys::g_calamity_class(0x17);
                *(a as usize as *mut *mut c_void) = class;
                i64::from(!class.is_null())
            }
            EE_COMBAT_SHOT_X_COMPLEX_GOAL_TARGET => {
                attack_of((*cx((*uf(unit)).mComplexUnit as u64)).mGoalState as u64).target as i64
            }
            EE_COMBAT_SHOT_X_ATTACK_GOAL => (*cx(unit)).mGoalState as i64,
            EE_COMBAT_SHOT_X_SET_CONTAINS => {
                i64::from(crate::app::unit_sets::ee_unit_set_contains(a as usize as *const _, b as c_ulong as u32))
            }
            // `EEUnitCast<EEComplexUnit>(a)`: the unit when it is a complex one
            EE_COMBAT_SHOT_X_COMPLEX_CAST => {
                let kinds = &crate::units::kinds::EE_UNIT_OBJECT_KINDS;
                if a != 0
                    && kinds[(*rts(a)).mObjectKind.mValue as u8 as usize]
                        & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT
                        != 0
                {
                    a as i64
                } else {
                    0
                }
            }
            EE_COMBAT_SHOT_X_ATTACK_TARGET => attack_of(a).target as i64,
            EE_COMBAT_SHOT_X_UNTINT => {
                (*cx(a)).mIsTinted = false;
                0
            }
            EE_COMBAT_SHOT_X_ATTACK_GROUND => set_goal(unit, new_ground(&at, b != 0)),
            EE_COMBAT_SHOT_X_SET_ATTACK_TARGET => {
                call(EE_COMBAT_GOAL_SET_TARGET, a, b as u64, 0);
                0
            }
            EE_COMBAT_SHOT_X_GOAL_LOCATION => {
                ee_units_goal_point(EE_UNITS_GOAL_LOCATION, g(a), 0, f as *mut [f32; 3], true);
                0
            }
            EE_COMBAT_SHOT_X_GOAL_B1C => i64::from((*g(a)).b1c),
            EE_COMBAT_SHOT_X_POSITION => {
                let at = crate::units::unit_geom::position_of(unit);
                std::ptr::copy_nonoverlapping(at.as_ptr(), f, 3);
                0
            }
            EE_COMBAT_SHOT_X_MAP_TILE => {
                let map = Game.map();
                Game.map_tile(map, a as c_long as i32, b as c_long as i32) as i64
            }
            EE_COMBAT_SHOT_X_SPLASH_AT => {
                use crate::world::effects::{effects, EffectPlace, EffectRequest};
                let place =
                    EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint { x: at[0], y: at[1], z: at[2] } };
                effects().create(&EffectRequest { graphic_effect: class_links(class)?.mSplashEffect as u64, place });
                0
            }
            EE_COMBAT_SHOT_X_SET_LOCATION_XYZ => {
                crate::units::host_fwd::set_unit_location_xyz(unit, at[0], at[1], at[2]);
                0
            }
            EE_COMBAT_SHOT_X_SOUND_PARAMETERS => {
                crate::units::uck_dispatch::game::ee_units_uck_sound(p(class), p(unit), p(a), f, f.add(1), f.add(2));
                0
            }
            EE_COMBAT_SHOT_X_UNIT_SET => {
                let set =
                    (*(a as usize as *const crate::tech::calamity_class::EeCalamityClassFields)).mUnitSet as usize;
                crate::app::unit_sets::ee_unit_sets_get(set) as usize as i64
            }
            EE_COMBAT_SHOT_X_PLAY => {
                crate::units::host_fwd::sys::snd_play_sample(p(a), at[0], at[1], at[2], false, true);
                0
            }
            _ => return None,
        })
    }
}
