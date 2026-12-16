//! The calamity classes' world steps (was EECalamityUpdate.cpp's host: the calls every class shares and each class's
//! own steps, what the twenty EECC* units held, 0xaebb7..0xb5b7d): the answer to every call the Rust starts, stops
//! and updates (ee_sim tech calamity_start.rs, calamity_update.rs) make of the world. The C++ keeps the run's host
//! object (`EECalamityUpdateHost`: the class, the calamity, the two sounds, the units of the last search) and answers
//! each C++ call of these bodies in one case ([`super::EeGameCpp`]).
//!
//! The calamity's numeric members are written from the update's state before every call and read back after it, as
//! the C++ host did. Every capture record (CALW, CALT, CONT) is written by the call the C++ made, in its order.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]
// the C++'s own tests and literals, kept as written
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::ffi::c_void;

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeRectangle, GeTransformation, GeVector};
use ee_base::math::um::{floor, lrintf, um_arctan2, um_cos};
use ee_sim::tech::calamity_class::EeCalamityClassFields;
use ee_sim::tech::calamity_record::EeCalamityFields;
use ee_sim::tech::calamity_update::{EeCalamityCall, EeCalamityOp, EeCalamityReply, EeCalamityState};
use ee_sim::world::unit_class_fields::EeUnitsUnitClassFields;
use ee_sim::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

use super::{cptr, pa, position, ptr, set_position, P};
use ee_sim::tech::area_records::AreaRecords;

/// `EEContagionHelperAddUnit(helper, unit, true)`: the unit joins the helper's list, the functors told.
fn helper_add_unit(owner: &dyn ee_sim::world::game_hooks::GameWorld, id: i32, unit: P) {
    ee_sim::tech::contagion_store::with_helper(owner, id, |helper| {
        helper.expect("active contagion").add_unit(
            &mut crate::gamecpp::calamity_io::GameContagion(owner),
            unit as u64,
            true,
        );
    });
}

/// The calamity classes (`EECalamityEnum`, ee/EECalamityManager.h).
mod kind {
    pub(crate) const CAL_K_EARTHQUAKE: i32 = 3;
    pub(crate) const CAL_K_HURRICANE: i32 = 4;
    pub(crate) const CAL_K_PLAGUE: i32 = 7;
    pub(crate) const CAL_K_LEPROSY: i32 = 8;
    pub(crate) const CAL_K_VOLCANO: i32 = 9;
    pub(crate) const CAL_K_FIRE: i32 = 10;
    pub(crate) const CAL_K_MORALE: i32 = 13;
    pub(crate) const CAL_K_TIME_WARP: i32 = 14;
    pub(crate) const CAL_K_TELEPORT: i32 = 15;
    pub(crate) const CAL_K_AREA_EFFECT: i32 = 16;
    pub(crate) const CAL_K_AE_EXTRA_DAMAGE: i32 = 17;
    pub(crate) const CAL_K_AE_MIND_CONTROL: i32 = 19;
    pub(crate) const CAL_K_CONSCRIPTION: i32 = 20;
    pub(crate) const CAL_K_LOGIC_BOMB: i32 = 21;
    pub(crate) const CAL_K_DROP_OBJECT: i32 = 22;
    pub(crate) const CAL_K_CLOAKING: i32 = 23;
}

/// The C++ constants the steps pass (EEGameOps.cpp `static_assert`s each).
mod k {
    pub(crate) const CAL_C_ACTION_ATTACK_ENEMY_UNIT: i64 = 2001;
    pub(crate) const CAL_C_ACTION_CALAMITY_PRE_CAST: i64 = 2030;
    pub(crate) const CAL_C_ACTION_SPECIAL_LOCATION: i64 = 2032;
    pub(crate) const CAL_C_ACTION_IDLE: i64 = 5000;
    pub(crate) const CAL_C_ACTION_OPEN: i64 = 15000;
    pub(crate) const CAL_C_MOVEMENT_AIR: u8 = 1;
    pub(crate) const CAL_C_MOVEMENT_SEA: u8 = 4;
    pub(crate) const CAL_C_UNIT_TYPE_CAPITOL: u64 = 0x29;
    pub(crate) const CAL_C_UNIT_CATEGORY_GATE: u64 = 0x19;
    pub(crate) const CAL_C_GOAL_CAST_CALAMITY: i64 = 11;
    pub(crate) const CAL_C_TECH_CONSCRIPTION_SPELL: i64 = 1920;
    pub(crate) const CAL_C_EFFECT_2D_LIGHTNING: i64 = 0x8;
    pub(crate) const CAL_C_EFFECT_3D_DISEASE: i64 = 0x23;
    pub(crate) const CAL_C_EFFECT_3D_TRACER_BEAM: i64 = 0x40;
    /// `kCalamityStartSound` (EECalamityStartOp).
    pub(crate) const CAL_C_START_SOUND: i64 = 2;
}

/// The CALW events (were ee/EETechCapture.h's `EECalamityCaptureOp`: the helper update 1 .. the destroyed effect 26).
mod cap {
    pub(crate) const CAL_W_HELPER_UPDATE: i64 = 1;
    pub(crate) const CAL_W_UNITS_NEAR: i64 = 2;
    pub(crate) const CAL_W_TAKE_HIT: i64 = 3;
    pub(crate) const CAL_W_IMMUNE: i64 = 4;
    pub(crate) const CAL_W_STRIKE: i64 = 5;
    pub(crate) const CAL_W_CRACKS: i64 = 6;
    pub(crate) const CAL_W_RANDOM: i64 = 7;
    pub(crate) const CAL_W_SHAKE: i64 = 8;
    pub(crate) const CAL_W_CREATE_STORM: i64 = 9;
    pub(crate) const CAL_W_LAUNCH_METEOR: i64 = 10;
    pub(crate) const CAL_W_CREATE_VOLCANO: i64 = 11;
    pub(crate) const CAL_W_WARP_TINT: i64 = 12;
    pub(crate) const CAL_W_WARP_DEPART: i64 = 13;
    pub(crate) const CAL_W_WARP_RETURN: i64 = 14;
    pub(crate) const CAL_W_WARP_BLINK: i64 = 15;
    pub(crate) const CAL_W_HOLD: i64 = 16;
    pub(crate) const CAL_W_TELEPORT: i64 = 17;
    pub(crate) const CAL_W_LOGIC_BOMB_MARK: i64 = 18;
    pub(crate) const CAL_W_LOGIC_BOMB_DISABLE: i64 = 19;
    pub(crate) const CAL_W_CREATE_HELPER: i64 = 20;
    pub(crate) const CAL_W_APPLY_EFFECT: i64 = 21;
    pub(crate) const CAL_W_PLACED_EFFECT: i64 = 22;
    pub(crate) const CAL_W_MORALE: i64 = 23;
    pub(crate) const CAL_W_SPECIAL_ATTACK: i64 = 24;
    pub(crate) const CAL_W_SPECIAL_LOCATION: i64 = 25;
    pub(crate) const CAL_W_DESTROY_EFFECT: i64 = 26;
}

// ---- the records and members the steps read

fn rts<'a>(u: P) -> &'a mut EeUnitsRtsUnitFields {
    // SAFETY: a live unit's record, used before the next C++ call
    crate::gamecpp::records::un_rts_mut(u)
}

fn uf<'a>(u: P) -> &'a mut EeUnitsUnitFields {
    // SAFETY: as rts
    crate::gamecpp::records::un(u)
}

fn cf<'a>(cx: P) -> &'a mut EeUnitsComplexUnitFields {
    // SAFETY: a live complex unit's record, as rts
    crate::gamecpp::records::cx(cx)
}

fn ucf<'a>(uc: P) -> &'a EeUnitsUnitClassFields {
    // SAFETY: a live unit class's record, as rts
    crate::gamecpp::records::uc(uc)
}

fn player_id(pl: P) -> u32 {
    // SAFETY: a live player's record, as rts
    crate::gamecpp::records::pl_rts_mut(pl).mPlayerID
}

fn enemy(pl: P, other: u32) -> u32 {
    // SAFETY: as player_id
    crate::gamecpp::records::saved(pl).mEnemies[other as usize]
}

fn cal<'a>(c: P) -> &'a mut EeCalamityFields {
    // SAFETY: the run's live calamity, as rts
    crate::gamecpp::records::cal_mut(c)
}

fn klass<'a>(kl: P) -> &'a EeCalamityClassFields {
    // SAFETY: the run's live class, as rts
    &*super::records::kl_mut(kl)
}

fn effect_handle<'a>(c: P) -> &'a mut u32 {
    &mut super::records::cal_links(c).mEffectHandle.mValue
}

fn complex(u: P) -> P {
    crate::gamecpp::records::complex_of(u)
}

fn unit_player(u: P) -> P {
    crate::gamecpp::gameops_direct::un_player(u, &[], &[]) as usize
}

fn unit_class(u: P) -> P {
    crate::gamecpp::records::unit_class(u)
}

fn target(c: P) -> P {
    super::records::cal_links(c).mTargetUnit as P
}

fn caster(c: P) -> P {
    super::records::cal_links(c).mCasterUnit as P
}

fn target_location(c: P) -> Ge3DPoint {
    super::records::cal_links(c).mTargetLocation
}

fn unit_position(u: P) -> Ge3DPoint {
    let mut p = Ge3DPoint::default();
    crate::gamecpp::gameops_direct::un_position(u, &[ptr(&mut p)], &[]);
    p
}

fn location(cx: P) -> GeTransformation {
    crate::gamecpp::gameops_direct::cx_location(cx)
}

fn set_transformation(cx: P, t: &GeTransformation) {
    crate::gamecpp::gameops_direct::cx_set_transformation(cx, &[cptr(t), 1], &[]);
}

fn effect(kl: P, n: u32) -> P {
    let k = klass(kl);
    (match n {
        1 => k.mGraphicEffect1,
        2 => k.mGraphicEffect2,
        3 => k.mGraphicEffect3,
        _ => k.mGraphicEffect4,
    }) as P
}

fn mesh_valid(x: i64, y: i64) -> bool {
    crate::gamecpp::gameops_direct::mesh_valid_tile(0, &[x, y], &[]) != 0
}

fn mesh_z(x: f32, y: f32) -> f32 {
    crate::gamecpp::gameops_direct::mesh_z_f(0, &[], &[x, y]) as f32
}

fn capture(op: i64, a: i64, b: i64, c: f32, d: f32) {
    crate::gamecpp::calamity_capture::ee_gamecpp_capture_calamity_event(op as i32, a as i32, b as i32, c, d);
}

fn start_point(p: &Ge3DPoint) {
    crate::gamecpp::calamity_capture::ee_gamecpp_capture_start_point(1, p.x, p.y, p.z);
}

// the effect manager's calls (a handle out when asked for)
fn eff_unit(u: P, effect: P, handle: Option<&mut u32>) -> i64 {
    crate::gamecpp::gameops_direct::eff_unit(u, &[pa(effect), handle.map_or(0, ptr), 0, 0, 0], &[])
}

fn eff_between_units(from: P, to: P, effect: P, handle: Option<&mut u32>) -> i64 {
    crate::gamecpp::gameops_direct::eff_between_units(from, &[pa(to), pa(effect), handle.map_or(0, ptr)], &[])
}

fn eff_at(u: P, at: &Ge3DPoint, effect: P, handle: Option<&mut u32>) -> i64 {
    crate::gamecpp::gameops_direct::eff_at(u, &[cptr(at), pa(effect), handle.map_or(0, ptr), 0], &[])
}

fn eff_placed(at: &Ge3DPoint, effect: P, handle: Option<&mut u32>) -> i64 {
    crate::gamecpp::gameops_direct::eff_placed(0, &[cptr(at), pa(effect), handle.map_or(0, ptr)], &[])
}

fn eff_between(from: &Ge3DPoint, to: &Ge3DPoint, effect: P) -> i64 {
    crate::gamecpp::gameops_direct::eff_between(0, &[cptr(from), cptr(to), pa(effect), 0], &[])
}

/// `gSoundManager->PlayAndReturnReferencedNode(sound's sample, volume, pan, pitch, sound's looping, NULL)`.
fn play_node(sound: P, volume: f32, pan: f32, pitch: f32) -> P {
    crate::gamecpp::gameops_direct::so_play_node(sound, &[], &[volume, pan, pitch]) as P
}

fn volume(sound: P) -> f32 {
    crate::gamecpp::gameops_direct::so_volume_f(sound, &[], &[]) as f32
}

/// `SetSound(node)` and the node's own reference dropped (the calamity keeps one).
fn keep_sound(c: P, node: P, secondary: bool) {
    if secondary {
        super::calamity_objects::calamity_set_sound(c, node, true);
        let n = super::records::cal_links(c).mSecondarySound as P;
        if n != 0 {
            crate::gamecpp::gameops_direct::node_dereference(n, &[], &[]);
        }
    } else {
        super::calamity_objects::calamity_set_sound(c, node, false);
        let n = super::records::cal_links(c).mSound as P;
        if n != 0 {
            crate::gamecpp::gameops_direct::node_dereference(n, &[], &[]);
        }
    }
}

fn start_action(owner: &dyn ee_sim::world::game_hooks::GameWorld, cx: P, action: i64) {
    ee_sim::units::cu_body::start_action(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        cx as u64,
        action as i32 as i64,
    );
    crate::gamecpp::gameops_direct::uc_action_changed(unit_class(cx), &[pa(cx)], &[]);
}

fn set_disabled(owner: &dyn ee_sim::world::game_hooks::GameWorld, cx: P, disabled: bool, reason: i64) {
    ee_sim::units::cu_misc::set_disabled(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        cx as u64,
        disabled,
        reason as i32 as i64,
    );
}

fn set_target(owner: &dyn ee_sim::world::game_hooks::GameWorld, c: P, u: P) {
    super::calamity_objects::calamity_set_unit(owner, c, u, true);
}

fn off_map(owner: &crate::sim_world::WorldCell, cx: P, reason: i64) {
    ee_sim::units::cu_misc::take_off_map(&mut ee_sim::units::cu_body::game::Game::for_owner(owner), cx as u64);
    ee_sim::units::player_lists::set_off_map_reason(owner, cx as u64, reason as i32);
}

/// Transformation for the warp or teleport near the requested tile.
fn find_placement(owner: &crate::sim_world::WorldCell, kl: P, cx: P, x: u32, y: u32) -> Option<GeTransformation> {
    let size = super::records::try_with_unit_class_in(owner, cx, |c| c.fields.mTileSize).expect("a unit's class");
    let p = ee_sim::units::uc_produce::FindPlacement {
        point: [0.; 3],
        unit: cx as u64,
        class: 0,
        x,
        y,
        size,
        rings: klass(kl).mPlacementRange as i32,
        flags: [true, true, false, false],
        target: 0,
    };
    let mut t = GeTransformation::IDENTITY;
    ee_sim::units::uu_ffi::find_placement_of_in(owner, &p, &mut t.m).then_some(t)
}

/// The run's host (calamity_io.rs `CalHost`, a Rust object the run's ffi context points at).
fn ch<'a>(host: P) -> &'a mut super::calamity_io::CalHost {
    // SAFETY: the live run's host (class_run's), used on the run's thread
    super::records::at_head_mut(host, 0)
}

/// The host's tile list, emptied for a search.
fn host_tiles<'a>(host: P) -> &'a mut Vec<ee_sim::units::uu_tiles::Tile> {
    let t = &mut ch(host).tiles;
    t.clear();
    t
}

/// The host's unit list for a step's own search, emptied.
fn host_scratch<'a>(host: P) -> &'a mut Vec<u64> {
    let u = &mut ch(host).scratch;
    u.clear();
    u
}

// ---- the state around each call

fn state_to(s: &EeCalamityState, c: P) {
    cal(c).mTimeAlive = s.time_alive;
    cal(c).mFloatPlaceHolder1 = s.float1;
    cal(c).mFloatPlaceHolder2 = s.float2;
    cal(c).mIntPlaceHolder1 = s.int1 as i32;
    cal(c).mIntPlaceHolder2 = s.int2 as i32;
    super::records::cal_links(c).mTargetLocation = Ge3DPoint::new(s.target[0], s.target[1], s.target[2]);
    cal(c).mEpicenterFactor = s.epicenter_factor;
    *effect_handle(c) = s.effect_handle;
    cal(c).mBoolPlaceHolder1 = s.bool1;
    cal(c).mBoolPlaceHolder2 = s.bool2;
}

fn state_from(c: P, s: &mut EeCalamityState) {
    let f = *cal(c);
    let t = target_location(c);
    s.time_alive = f.mTimeAlive;
    s.float1 = f.mFloatPlaceHolder1;
    s.float2 = f.mFloatPlaceHolder2;
    s.int1 = f.mIntPlaceHolder1 as i32;
    s.int2 = f.mIntPlaceHolder2 as i32;
    s.target = [t.x, t.y, t.z];
    s.epicenter_factor = f.mEpicenterFactor;
    s.effect_handle = *effect_handle(c);
    s.bool1 = f.mBoolPlaceHolder1;
    s.bool2 = f.mBoolPlaceHolder2;
}

// ---- the classes' world steps (what each EECC* unit held; the original's addresses in each comment)

/// The class's first effect from the caster to (x, y, z) of the call (CALT records the point); its handle (none
/// asked for without `with_handle`).
fn caster_effect(kl: P, c: P, call: &EeCalamityCall, with_handle: bool) -> u32 {
    let at = Ge3DPoint::new(call.x, call.y, call.z);
    let mut handle = 0u32;
    start_point(&at);
    eff_at(caster(c), &at, effect(kl, 1), if with_handle { Some(&mut handle) } else { None });
    handle
}

/// A unit's orders cleared and the unit enabled (the time warp's start, the mind control's cure).
pub(super) fn clear_orders(owner: &dyn ee_sim::world::game_hooks::GameWorld, cx: P) {
    ee_sim::units::cu_world::clear_build_targets(&mut ee_sim::units::cu_body::game::Game::for_owner(owner), cx as u64);
    let mut i: u32 = 0;
    while owner.inspect(|world| {
        world.units().get_by_handle(cx as u64).is_some_and(|unit| {
            unit.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT
                && i < unit.goal_queues().len() as u32
        })
    }) {
        ee_sim::units::cu_misc::clear_goal_queue(
            &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
            cx as u64,
            i64::from(i),
        );
        i = i.wrapping_add(1);
    }
    ee_sim::units::cu_life::clear_goals(&mut ee_sim::units::cu_body::game::Game::for_owner(owner), cx as u64, 0);
    set_disabled(owner, cx, false, 0);
}

/// The quake's area around the target: `GERectangle(top left, bottom right)`.
fn set_area(c: P, kl: P) {
    let at = target_location(c);
    let r = klass(kl).mRadius;
    let rect = GeRectangle { bottom: at.y + r, left: at.x - r, right: at.x + r, top: at.y - r };
    super::records::cal_links(c).mRectangle = rect;
}

/// EECCEarthquake::CreateCracks 0xb0502 (with SetAffectedArea 0xb06b5 and CreateCrack 0xb071c): the quake's area,
/// then cracks radiating from the target at roughly even, randomly jittered angles until one fails.
fn quake_cracks(random: &ee_base::random::RandomStream, kl: P, c: P) {
    let mut t = GeTransformation::IDENTITY;
    let mut direction = GeVector::default();
    let count = klass(kl).mCrackCount;
    let step = 6.2831855f32 / count as f32;
    set_area(c, kl);
    let center = target_location(c);
    let mut i: u32 = 0;
    while i < count as u32 {
        direction.y = random.generate() - 0.5 + klass(kl).mRadius;
        t.rotate(((random.generate() * 0.5 - 0.25) * step) + step, 0.0, 0.0);
        let offset = t.apply_vector(direction);
        let to = Ge3DPoint::new(center.x + offset.x, offset.y + center.y, 0.0);
        if eff_between(&center, &to, effect(kl, 1)) != 0 {
            break;
        }
        i = i.wrapping_add(1);
    }
}

/// EECCHurricane::CreateStorm 0xb1226: the storm unit centred on the target at the calamity's height, with the storm
/// effect on it, as the calamity's target; false if the unit could not be created.
fn create_storm(owner: &crate::sim_world::WorldCell, kl: P, c: P) -> bool {
    let mut t = GeTransformation::IDENTITY;
    let at = target_location(c);
    let index = klass(kl).mUnitClassIndex as i64;
    let half = ucf(crate::tech_tree::objects::class_at(index)).mTileSize as f32 * 0.5;
    set_position(&mut t, at.x - half, at.y - half, cal(c).mHeight);
    let u = super::calamity_objects::create_unit(owner, c, index as i32, t.m, -1);
    if u == 0 {
        return false;
    }
    eff_unit(u, effect(kl, 2), None);
    crate::gamecpp::gameops_direct::cx_set_built(owner, complex(u), &[1, 0, 1], &[]);
    set_target(owner, c, u);
    true
}

/// The map tiles within the class's radius of the target (EECCAreaEffect 0xaf411: minus those an area effect makes
/// immune when immunity blocks it; EECCLeprosy 0xb1a97: all).
fn affected_tiles(run: &Run<'_>, immunity: bool) -> Vec<[i32; 2]> {
    let (areas, host, kl, c) = (run.areas, run.host, run.kl, run.c);
    let at = target_location(c);
    let v = host_tiles(host);
    ee_sim::units::uu_ffi::tiles_in_radius(
        run.recording,
        floor(at.x),
        floor(at.y),
        klass(kl).mRadiusTiles as u32,
        true,
        v,
    );
    let player = (immunity && klass(kl).mIsBlockedByImmunity).then(|| cal(c).mPlayerNumber as u32);
    run.owner
        .inspect(std::panic::Location::caller(), |world| {
            let published = ee_sim::world::WorldView::from_world(world)?.rts().get().mMap;
            let map = world.map_by_handle(published as u64)?;
            let mut tiles: Vec<_> = v
                .iter()
                .copied()
                .filter(|[x, y]| map.tile(i64::from(*x as u32), i64::from(*y as u32)).is_some())
                .collect();
            if let Some(player) = player {
                let search = areas.search_in(world, ee_sim::tech::area_records::Search::Effect(3), player, None);
                tiles.retain(|[x, y]| {
                    search.find_in(world, ee_base::math::types::Ge2DPoint { x: *x as f32, y: *y as f32 }).is_none()
                });
            }
            Some(tiles)
        })
        .unwrap_or_default()
}

/// EECCAreaEffect::ApplyEffect 0xaf726 (also the extra damage's and the mind control's, which affects the caster's
/// own units too) and EECCLeprosy::ApplyEffect 0xb1dd3: the units in range whose type is in the unit set handed to
/// the contagion helper; the area effects take enemies of the caster (of nature without one), the leprosy every unit
/// but an immune one (which shows its immunity when immunity blocks the leprosy).
fn apply_effect(run: &Run<'_>) {
    let (host, kl, c) = (run.host, run.kl, run.c);
    let leprosy = klass(kl).mClassEnum as i32 == kind::CAL_K_LEPROSY;
    let at = target_location(c);
    affected_tiles(run, !leprosy);
    let units = ee_sim::units::uu_ffi::units_in_radius_in(run.owner, [at.x, at.y], klass(kl).mRadiusTiles as f32);
    *host_scratch(host) = units.clone();
    let helper = cal(c).mIntPlaceHolder1;
    for &u in units.iter().rev() {
        let u = u as P;
        let member = ee_sim::units::UnitMembership { unit: u as u64, index: klass(kl).mUnitSet as u32 as usize };
        if !member.read_for(run.owner) {
            continue;
        }
        if leprosy {
            let immunity = if klass(kl).mIsBlockedByImmunity {
                ee_sim::units::cu_world::immunity_graphic(run.owner, u as u64)
            } else {
                None
            };
            if let Some(effect_out) = immunity {
                if effect_out != 0 {
                    eff_unit(u, effect_out, None);
                }
            } else {
                helper_add_unit(run.owner, helper, u);
            }
        } else if caster(c) != 0 {
            let caster_player = unit_player(caster(c));
            let player = unit_player(u);
            if (player != caster_player && enemy(caster_player, player_id(player)) != 0)
                || klass(kl).mClassEnum as i32 == kind::CAL_K_AE_MIND_CONTROL
            {
                helper_add_unit(run.owner, helper, u);
            }
        } else {
            let gaia = crate::gamecpp::records::g_player(0);
            let player = unit_player(u);
            if player != gaia && enemy(gaia, player_id(player)) != 0 {
                helper_add_unit(run.owner, helper, u);
            }
        }
    }
}

/// EECCLeprosy::ShowEffects 0xb1cca: the leprosy effect from the caster (or the target without one; 0xb1a52) to a
/// random point on every affected tile.
fn leprosy_effects(run: &Run<'_>) {
    let (random, kl, c) = (run.random, run.kl, run.c);
    let tiles = affected_tiles(run, false);
    let source = if caster(c) != 0 { position(&location(complex(caster(c)))) } else { target_location(c) };
    for t in tiles {
        let x = t[0] as f32 + (random.generate() - 0.5) + 0.5;
        let y = t[1] as f32 + (random.generate() - 0.5) + 0.5;
        let z = crate::gamecpp::gameops_direct::tile_height_f(
            crate::gamecpp::gameops_direct::map_tile(0, &[t[0] as i64, t[1] as i64], &[]) as usize,
            &[],
            &[],
        ) as f32;
        eff_between(&source, &Ge3DPoint::new(x, y, z), effect(kl, 1));
    }
}

/// EECCVolcano::ClearArea 0xb46bc: movable units off the volcano's footprint, to their next waypoint outside it, else
/// onto the first free ring tile (nearest the sort corner), their path dropped.
fn volcano_clear_area(run: &Run<'_>, uc: P, x: i32, y: i32) {
    let host = run.host;
    let size = ucf(uc).mTileSize;
    let half = size / 2;
    let left = x.wrapping_sub(half);
    let top = y.wrapping_sub(half);
    let extent = half - if size % 2 == 0 { 1 } else { 0 };
    let area = GeRectangle {
        bottom: y.wrapping_add(extent) as f32,
        left: left as f32,
        right: x.wrapping_add(extent) as f32,
        top: top as f32,
    };
    let v = host_scratch(host);
    ee_sim::units::uu_ffi::units_in_rectangle(
        run.owner,
        run.recording,
        [area.left, area.top, area.right, area.bottom],
        v,
    );
    let units = v.clone();
    for &u in &units {
        let cx = complex(u as P);
        if cx == 0 || !ee_sim::units::uu_ffi::is_unit_movable_in(run.owner, cx as u64) {
            continue;
        }
        let mut moved = false;
        use ee_sim::units::waypoints::{advance_waypoint_in, with_list_in};
        if with_list_in(run.owner, cx as u64, |path| !path.is_empty()).unwrap_or(false) {
            while advance_waypoint_in(run.owner, cx as u64) {
                let Some(([wx, wy, wz], _)) = with_list_in(run.owner, cx as u64, |path| path.path_start()).flatten()
                else {
                    continue;
                };
                if wx >= area.left && wx <= area.right && wy >= area.top && wy <= area.bottom {
                    continue;
                }
                let mut t = location(cx);
                set_position(&mut t, wx, wy, wz);
                set_transformation(cx, &t);
                moved = true;
                break;
            }
        }
        if moved {
            continue;
        }
        // the host's tile list (replaced: not appended), sorted nearest the corner first by MSVC's std::sort
        // (EETileDistanceLess: the order of tiles at one distance is the introsort's)
        let tv = &mut ch(host).tiles;
        ee_sim::units::uu_ffi::block_ring(
            run.owner,
            0,
            left as i32,
            top as i32,
            size as i32,
            size as i32,
            tv,
            false,
            true,
        );
        let (cx0, cy0) = (left.wrapping_add(size).wrapping_sub(1), top);
        let d = |t: &ee_sim::units::uu_tiles::Tile| {
            let (dy, dx) = (cy0.wrapping_sub(t[1] as i32), cx0.wrapping_sub(t[0] as i32));
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        ee_sim::units::msvc_sort::sort_by(tv, |a, b| d(a) < d(b));
        let tiles = tv.clone();
        for t in tiles {
            let (tx, ty) = (t[0] as i64, t[1] as i64);
            let tile = crate::gamecpp::gameops_direct::map_tile(0, &[tx, ty], &[]) as usize;
            if tile == 0
                || super::map::tile_has_units(tile)
                || !ee_sim::units::uu_ffi::can_stand_on_in(run.owner, [t[0], t[1]], cx as u64)
            {
                continue;
            }
            let mut tr = location(cx);
            let mut at = Ge3DPoint::new(t[0] as f32 + 0.5, t[1] as f32 + 0.5, tr.z());
            let class = unit_class(cx);
            if ucf(class).mDomains & k::CAL_C_MOVEMENT_AIR != 0 {
                at.z = crate::gamecpp::gameops_direct::uc_height_at_f(class, &[pa(cx), cptr(&at)], &[]) as f32;
            } else if mesh_valid(tx, ty) {
                at.z = mesh_z(at.x, at.y);
            }
            set_position(&mut tr, at.x, at.y, at.z);
            set_transformation(cx, &tr);
            ee_sim::units::waypoints::drop_path(run.owner, cx as u64);
            start_action(run.owner, cx, k::CAL_C_ACTION_IDLE);
            break;
        }
    }
}

/// The Windows `max(a, b)`: `(a > b) ? a : b`.
fn wmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// EECCVolcano::GetMaximumHeight 0xb4b62: the highest terrain mesh height in the 7 by 7 tile block around the
/// location.
fn volcano_maximum_height(at: &Ge3DPoint) -> f32 {
    let z = |x: i32, y: i32| crate::gamecpp::gameops_direct::mesh_get_z_f(0, &[x as i64, y as i64], &[]) as f32;
    let mut maximum = -3.4028235e38f32;
    let radius = floor(3.5);
    let end_x = floor(at.x).wrapping_add(radius);
    let start_y = floor(at.y).wrapping_sub(radius);
    let end_y = floor(at.y).wrapping_add(radius);
    let mut y = end_y;
    while y > start_y {
        let mut x = floor(at.x).wrapping_sub(radius);
        while x < end_x {
            maximum = wmax(maximum, z(x, y + 1));
            maximum = wmax(maximum, z(x + 1, y + 1));
            maximum = wmax(maximum, z(x + 1, y));
            maximum = wmax(maximum, z(x, y));
            x += 1;
        }
        y -= 1;
    }
    maximum
}

/// EECCVolcano::CreateVolcano 0xb4d19: the volcano unit for the calamity's player centred on the target, units cleared
/// off its footprint, as the calamity's target.
fn create_volcano(run: &Run<'_>) {
    let (kl, c) = (run.kl, run.c);
    let mut t = GeTransformation::IDENTITY;
    let at = target_location(c);
    let index = klass(kl).mUnitClassIndex as i64;
    let uc = crate::tech_tree::objects::class_at(index);
    let half = ucf(uc).mTileSize as f32 * 0.5;
    set_position(&mut t, at.x - half, at.y - half, cal(c).mHeight - 0.9);
    let u = super::calamity_objects::create_unit(run.owner, c, index as i32, t.m, cal(c).mPlayerNumber as i32);
    if u != 0 {
        crate::gamecpp::gameops_direct::cx_set_built(run.owner, complex(u), &[1, 0, 1], &[]);
        volcano_clear_area(run, uc, floor(at.x - 0.5) as i32, floor(at.y - 0.5) as i32);
        set_target(run.owner, c, u);
    }
}

/// EECCTimeWarp::PlayEffect 0xb3ede: the departure (main sound; the secondary one without it) or arrival (secondary
/// sound) effect at the location.
fn warp_effect(kl: P, at: &Ge3DPoint, c: P, departing: bool) {
    let mut handle = 0u32;
    let e = if departing { effect(kl, 2) } else { effect(kl, 3) };
    if e != 0 {
        eff_placed(at, e, Some(&mut handle));
        *effect_handle(c) = handle;
    }
    // the departure plays the main sound (the secondary one used to play here too, so the main sound was never heard)
    let main = klass(kl).mSound as P;
    let sound = if departing && main != 0 { main } else { klass(kl).mSecondarySound as P };
    let node = play_node(sound, volume(sound), 0.0, 1.0);
    keep_sound(c, node, !departing);
}

/// The ground under (x, y), 0 off the mesh.
fn ground_at(x: f32, y: f32) -> (f32, bool) {
    let valid = mesh_valid(floor(x) as i64, floor(y) as i64);
    (if valid { mesh_z(x, y) } else { 0.0 }, valid)
}

/// EECCTimeWarp::Return 0xb3fc9: the target back near its old tile (at its old height above ground if it flies, a
/// ship on the water, facing as before) with the arrival effects; killed if no place is found.
fn warp_return(owner: &crate::sim_world::WorldCell, kl: P, c: P) {
    let target_unit = target(c);
    if target_unit == 0 {
        return;
    }
    let cx = complex(target_unit);
    crate::gamecpp::gameops_direct::cx_set_is_tinted(cx, &[1], &[]);
    let tile = super::records::cal_tile(c);
    let Some(mut t) = find_placement(owner, kl, cx, tile[0], tile[1]) else {
        crate::gamecpp::gameops_direct::un_kill(cx, &[1, 0, 0], &[]);
        return;
    };
    let (ground, valid) = ground_at(t.x(), t.y());
    let class = unit_class(cx);
    let domains = ucf(class).mDomains;
    if domains & k::CAL_C_MOVEMENT_AIR != 0 {
        t.m[2][3] = cal(c).mFloatPlaceHolder1 + ground;
    } else if domains & k::CAL_C_MOVEMENT_SEA != 0 && valid {
        // put the ship back on the water surface
        let mut g = position(&t);
        crate::gamecpp::gameops_direct::uc_ground_location(owner, class, &[ptr(&mut g)], &[]);
        t.m[2][3] = g.z;
    }
    let mut at = position(&t);
    at.z = ee_sim::units::cu_more::effect_height(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        cx as u64,
        true,
    ) * 0.5
        + at.z;
    eff_placed(&at, effect(kl, 4), None);
    let mut at = position(&t);
    at.z = ee_sim::units::cu_more::effect_height(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        cx as u64,
        true,
    ) + at.z
        + 0.2;
    warp_effect(kl, &at, c, false);
    t.set_orientation(RotationOrder::Ypr, cal(c).mFloatPlaceHolder2, 0.0, 0.0);
    set_transformation(cx, &t);
}

/// EECCTimeWarp::Depart 0xb41dd: the live target off the map (off-map reason 3), its height above ground, facing and
/// position remembered; otherwise the calamity is marked finished.
fn warp_depart(owner: &crate::sim_world::WorldCell, c: P) {
    let target_unit = target(c);
    if target_unit == 0 {
        return;
    }
    let cx = complex(target_unit);
    if rts(cx).mTileX == -10000 || !(uf(cx).mHitPoints > 0) {
        let f = cal(c);
        f.mIntPlaceHolder2 = -1;
        f.mBoolPlaceHolder1 = true;
        f.mBoolPlaceHolder2 = true;
        return;
    }
    crate::gamecpp::gameops_direct::cx_set_is_tinted(cx, &[0], &[]);
    let p = unit_position(cx);
    let (ground, _) = ground_at(p.x, p.y);
    cal(c).mFloatPlaceHolder1 = p.z - ground;
    let o: GeOrientation = location(cx).orientation();
    cal(c).mFloatPlaceHolder2 = o.yaw;
    super::records::cal_links(c).mTargetLocation = p;
    off_map(owner, cx, 3);
}

/// The teleported caster placed at the tile (EECCTeleport::Teleport's two tries): its group told, the arrival
/// effect, its hit points scaled by the damage share (at least 1), enabled; false if no place is found.
fn teleport_to(owner: &crate::sim_world::WorldCell, kl: P, caster_unit: P, x: i32, y: i32) -> bool {
    let cx = complex(caster_unit);
    let Some(t) = find_placement(owner, kl, cx, x as u32, y as u32) else { return false };
    set_transformation(cx, &t);
    let at = position(&t);
    ee_sim::units::group_host::notify_group(owner, cx as u64, [at.x, at.y, at.z]);
    eff_unit(caster_unit, effect(kl, 2), None);
    let hit_points = lrintf(uf(cx).mHitPoints as f32 * klass(kl).mDamageShare);
    ee_sim::units::eu_body::game::set_hit_points_in(owner, cx as u64, i64::from(hit_points.max(1)));
    set_disabled(owner, cx, false, 0);
    true
}

/// EECCTeleport::Teleport 0xb3665: the live caster near the target, else near where it left, else killed; the
/// arrival sound.
fn teleport(owner: &crate::sim_world::WorldCell, kl: P, c: P) {
    let caster_unit = caster(c);
    if caster_unit == 0 || !(uf(caster_unit).mHitPoints > 0) {
        return;
    }
    let sound = klass(kl).mSecondarySound as P;
    let node = play_node(sound, volume(sound), 0.0, 1.0);
    keep_sound(c, node, true);
    let cx = complex(caster_unit);
    let at = target_location(c);
    // SAFETY: the unit's U2DPoint<float> member
    let left =
        *super::records::at_head_mut::<[f32; 2]>(crate::gamecpp::gameops_direct::cx_u0_dc(cx, &[], &[]) as usize, 0);
    if !teleport_to(owner, kl, caster_unit, floor(at.x) as i32, floor(at.y) as i32)
        && !teleport_to(owner, kl, caster_unit, floor(left[0]) as i32, floor(left[1]) as i32)
    {
        crate::gamecpp::gameops_direct::un_kill(cx, &[1, 0, 0], &[]);
    }
}

/// EECCTeleport::HoldCaster 0xb390b: the live caster off the map at its position, disabled, off-map reason 4.
fn teleport_hold(owner: &crate::sim_world::WorldCell, c: P) {
    let caster_unit = caster(c);
    if caster_unit == 0 || !(uf(caster_unit).mHitPoints > 0) {
        return;
    }
    let cx = complex(caster_unit);
    set_disabled(owner, cx, true, 0);
    let t = location(cx);
    let p = [t.x(), t.y()];
    crate::gamecpp::gameops_direct::cx_set2_d_position(cx, &[cptr(&p)], &[]);
    off_map(owner, cx, 4);
}

/// The first part of a unit's model, LOD 0's bounding radius (None without a model or part).
fn model_radius(u: P) -> Option<f32> {
    let model = crate::gamecpp::gameops_direct::un_get_model(u, &[], &[]) as usize;
    if model == 0 {
        return None;
    }
    let part = crate::gamecpp::gameops_direct::model_part0(model, &[], &[]) as usize;
    if part == 0 {
        return None;
    }
    Some(crate::gamecpp::gameops_direct::ge_model_radius_f(part, &[0], &[]) as f32)
}

/// EECCLogicBomb's AdjustLocation 0xb21c2: the location raised by the target model's first part's LOD-0 bounding
/// radius.
fn bomb_adjust(c: P, at: &mut Ge3DPoint) {
    let target_unit = target(c);
    if target_unit == 0 {
        return;
    }
    if let Some(r) = model_radius(target_unit) {
        at.z = r + at.z;
    }
}

/// EECCLogicBomb's disabling of a live target (its update): the disable effect above it, disabled (0x1c), a wonder
/// no more; halted, a gate opened.
fn bomb_disable(owner: &crate::sim_world::WorldCell, kl: P, c: P) {
    let target_unit = target(c);
    if target_unit == 0 {
        return;
    }
    let cx = crate::gamecpp::gameops_direct::un_get_complex(target_unit, &[], &[]) as usize;
    if !(uf(cx).mHitPoints > 0) {
        return;
    }
    let e = effect(kl, 3);
    if e != 0 {
        let mut handle = 0u32;
        let model = crate::gamecpp::gameops_direct::un_get_model(cx, &[], &[]) as usize;
        let height = crate::gamecpp::gameops_direct::ge_model_radius_f(
            crate::gamecpp::gameops_direct::model_part0(model, &[], &[]) as usize,
            &[0],
            &[],
        ) as f32;
        let mut p = unit_position(cx);
        p.z = p.z + height * 1.5;
        eff_placed(&p, e, Some(&mut handle));
        *effect_handle(c) = handle;
    }
    set_disabled(owner, cx, true, 0x1c);
    let node =
        crate::tech_tree::objects::node_of_handle(crate::gamecpp::gameops_direct::un_tech_node(cx, &[], &[]) as usize);
    if node.is_some_and(|n| crate::tech_tree::objects::data_kind(n) == 4) {
        if let Some(refs) = ee_sim::units::player::refs_of(owner, unit_player(cx) as u64) {
            ee_sim::units::player::with_ref(&refs, |p| p.remove_wonder(owner, cx as u64));
        }
    }
    if ucf(unit_class(target_unit)).mCategory as u64 != k::CAL_C_UNIT_CATEGORY_GATE {
        ee_sim::units::cu_misc::halt(&mut ee_sim::units::cu_body::game::Game::for_owner(owner), cx as u64);
    } else {
        start_action(owner, cx, k::CAL_C_ACTION_OPEN);
        crate::gamecpp::gameops_direct::cx_set_open_fraction(cx, &[], &[1.0]);
        let last = ee_sim::units::uc_rest::game::last_linked(owner, cx as u64);
        let carrier = super::records::unit_handle_opt_in(owner, super::records::cx(last as P).mPreviousPart);
        crate::gamecpp::gameops_direct::cx_set_open_fraction(carrier, &[], &[1.0]);
        crate::gamecpp::gameops_direct::cx_set_open_fraction(last as P, &[], &[1.0]);
    }
}

/// EECCMeteorStorm::LaunchMeteor 0xb2795: a nature-owned meteor 7 tiles north of and above a random point near the
/// target, diving onto that point.
fn launch_meteor(owner: &crate::sim_world::WorldCell, random: &ee_base::random::RandomStream, kl: P, c: P) {
    let at = target_location(c);
    let offset_x = (0.5 - random.generate()) * klass(kl).mRadius;
    let offset_y = (0.5 - random.generate()) * klass(kl).mRadius;
    let class = crate::tech_tree::objects::class_at(klass(kl).mUnitClassIndex as i64);
    let start = Ge3DPoint::new(at.x + offset_x, offset_y + (at.y + 7.0), at.z + 7.0);
    let goal_at = Ge3DPoint::new(start.x, at.y + offset_y, at.z);
    let gaia = crate::gamecpp::records::g_player(0);
    let u = crate::gamecpp::gameops_direct::uc_create_unit(
        class,
        &[floor(start.x) as i64, floor(start.y) as i64, player_id(gaia) as i64, 0, pa(caster(c))],
        &[],
    ) as usize;
    let meteor = complex(u);
    crate::gamecpp::gameops_direct::uc_play_creation_effect(class, &[pa(meteor)], &[]);
    crate::gamecpp::gameops_direct::cx_set_launcher_class(meteor, class);
    ee_sim::units::u12a_small::set_owner(
        &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
        meteor as u64,
        meteor as u64,
    );
    let goal = crate::gamecpp::gameops_direct::new_attack_ground(owner, 0, &[cptr(&goal_at), 0], &[]) as usize;
    crate::gamecpp::gameops_direct::cx_set_goal(owner, meteor, &[pa(goal), 0, 0], &[]);
    crate::gamecpp::gameops_direct::cx_set_velocity(
        meteor,
        &[],
        &[crate::gamecpp::gameops_direct::cx_max_velocity_f(meteor, &[], &[]) as f32],
    );
    crate::gamecpp::gameops_direct::cx_set_projectile_start(meteor, &[cptr(&start)], &[]);
    crate::gamecpp::gameops_direct::cx_set_location(meteor, &[cptr(&start), 1], &[]);
    crate::gamecpp::gameops_direct::cx_set_height(meteor, &[], &[start.z]);
    let mut t = location(meteor);
    let p = position(&t);
    let direction = t.apply_vector(GeVector::new(0.0, 1.0, 0.0));
    let yaw = um_arctan2(-direction.x, direction.y);
    crate::gamecpp::gameops_direct::cx_set_flight_time(meteor, &[0], &[]);
    crate::gamecpp::gameops_direct::cx_set_orientation(meteor, &[], &[yaw, -0.707, 0.0]);
    crate::gamecpp::gameops_direct::cx_set_projectile_start(meteor, &[cptr(&p)], &[]);
    crate::gamecpp::gameops_direct::cx_set_velocity(
        meteor,
        &[],
        &[um_cos(-0.707) * crate::gamecpp::gameops_direct::cx_max_velocity_f(meteor, &[], &[]) as f32],
    );
    t.set_orientation(RotationOrder::Ypr, yaw, -0.707, 0.0);
    ee_sim::units::uu_body::game::update_tile(owner, meteor as u64, &t.m);
}

/// EECCCloaking::CloakUnit 0xafd37: a living capitol that is not already casting casts cloaking on itself, its power
/// topped up to the cost first.
fn cloak_unit(owner: &crate::sim_world::WorldCell, c: P, cx: P) {
    let goal = crate::gamecpp::records::cx(cx).mGoalState.map_or(0, ee_sim::ids::GoalId::to_raw) as usize;
    if !(uf(cx).mHitPoints > 0)
        || (goal != 0 && (ee_sim::units::goal_obj::goal_kind_at(owner, goal) as i64) == k::CAL_C_GOAL_CAST_CALAMITY)
    {
        return;
    }
    let cost = klass(super::records::cal_links(c).mClass as P).mCost;
    if cf(cx).mPower < cost && cf(cx).mPower != cost {
        cf(cx).mPower = cost;
    }
    let (x, y) = (rts(cx).mTileX, rts(cx).mTileY);
    let goal =
        crate::gamecpp::gameops_direct::new_cast_calamity(owner, cx, &[0, x as i64, y as i64, 0x43d, 1], &[]) as usize;
    crate::gamecpp::gameops_direct::cx_set_goal(owner, cx, &[pa(goal), 0, 0], &[]);
    start_action(owner, cx, k::CAL_C_ACTION_CALAMITY_PRE_CAST);
}

/// EECCCloaking::CloakGroup 0xafb38: the player's capitols chained within twice the cloak radius of the caster, each
/// other one cloaked too (a capitol near several members is listed more than once).
fn cloak_group(run: &Run<'_>, cx: P, area_effect: P) {
    let (host, c, areas) = (run.host, run.c, run.areas);
    let v = host_scratch(host);
    let player = player_id(unit_player(cx));
    ee_sim::units::uu_ffi::player_units_of_type_in(run.owner, k::CAL_C_UNIT_TYPE_CAPITOL as i32, player as i32, v);
    let candidates = v.clone();
    let range = crate::gamecpp::gameops_direct::ae_radius_f(areas, area_effect) * 2.0;
    let mut group: Vec<P> = vec![cx];
    loop {
        let mut added = false;
        for &cand in &candidates {
            let cand = crate::gamecpp::gameops_direct::un_cast_complex(cand as P, &[], &[]) as usize;
            if group.contains(&cand) {
                continue;
            }
            let cl = unit_position(cand);
            let size = group.len();
            for m in 0..size {
                let ml = unit_position(group[m]);
                if (cl.x - ml.x).abs() <= range && (cl.y - ml.y).abs() <= range {
                    group.push(cand);
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    for &m in &group {
        let m = crate::gamecpp::gameops_direct::un_cast_complex(m, &[], &[]) as usize;
        if m != cx {
            cloak_unit(run.owner, c, m);
        }
    }
}

/// The run's objects.
struct Run<'a> {
    owner: &'a crate::sim_world::WorldCell,
    recording: &'a ee_sim::app::capture::Recording,
    random: &'a ee_base::random::RandomStream,
    table: &'a ee_sim::world::graphic_effects::GraphicEffects,
    areas: &'a AreaRecords,
    host: P,
    kl: P,
    c: P,
}

/// The classes' own steps of their Rust Start and Stop (EeCalamityOp::ClassStep, its index), by class.
fn class_step(r: &Run<'_>, call: &EeCalamityCall, out: &mut EeCalamityReply) -> bool {
    let (kl, c) = (r.kl, r.c);
    let target_unit = target(c);
    let caster_unit = caster(c);
    let class_enum = klass(kl).mClassEnum as i32;
    let step = class_enum.wrapping_mul(8).wrapping_add(call.index);
    let is = |kind: i32, index: i32| step == kind * 8 + index;
    if is(kind::CAL_K_EARTHQUAKE, 1) {
        // CreateSourceEffect's caster part: the quake's area around the target, the source effect from the caster
        let at = target_location(c);
        set_area(c, kl);
        let cx = complex(caster_unit);
        if cx != 0 {
            let source = position(&location(cx));
            out.ok = true;
            out.value = eff_between(&source, &at, effect(kl, 2)) as i32;
            out.x = source.distance_to(at);
        }
    } else if is(kind::CAL_K_HURRICANE, 1) {
        caster_effect(kl, c, call, false);
    } else if is(kind::CAL_K_LOGIC_BOMB, 4) || is(kind::CAL_K_DROP_OBJECT, 2) {
        caster_effect(kl, c, call, true);
    } else if is(kind::CAL_K_AREA_EFFECT, 1) || is(kind::CAL_K_AE_EXTRA_DAMAGE, 1) || is(kind::CAL_K_AE_MIND_CONTROL, 1)
    {
        // the area effects keep the handle
        out.id = caster_effect(kl, c, call, true);
    } else if is(kind::CAL_K_PLAGUE, 1) {
        // EECCPlague::ShowEffect 0xb3131: a disease effect between the caster's and the target's positions, or a
        // tracer beam between them
        if caster_unit != 0 {
            let e = effect(kl, 1);
            let kind = r.table.read(e, |row| row.fields.mKind as i64).unwrap_or_default();
            if kind == k::CAL_C_EFFECT_3D_DISEASE {
                let from = unit_position(caster_unit);
                let to = unit_position(target_unit);
                eff_between(&from, &to, e);
            } else if kind == k::CAL_C_EFFECT_3D_TRACER_BEAM {
                eff_between_units(caster_unit, target_unit, e, None);
            }
        }
    } else if is(kind::CAL_K_LEPROSY, 1) {
        leprosy_effects(r);
    } else if is(kind::CAL_K_VOLCANO, 1) {
        // the placed effect at the volcano, then the highest ground around it
        let at = Ge3DPoint::new(call.x, call.y, call.z);
        start_point(&at);
        eff_placed(&at, effect(kl, 1), None);
        out.x = volcano_maximum_height(&at);
    } else if is(kind::CAL_K_FIRE, 1) {
        eff_unit(target_unit, effect(kl, 1), None);
    } else if is(kind::CAL_K_MORALE, 1) {
        let mut handle = 0u32;
        eff_between_units(caster_unit, complex(target_unit), effect(kl, 1), Some(&mut handle));
        out.id = handle;
    } else if is(kind::CAL_K_MORALE, 2) {
        let f = cf(complex(target_unit));
        f.mPositiveMorale = f.mPositiveMorale.wrapping_sub(1);
    } else if is(kind::CAL_K_MORALE, 3) {
        let f = cf(complex(target_unit));
        f.mNegativeMorale = f.mNegativeMorale.wrapping_sub(1);
    } else if is(kind::CAL_K_TIME_WARP, 1) {
        let cx = complex(target_unit);
        set_disabled(r.owner, cx, true, 0xf);
        ee_sim::units::cu_misc::halt(
            &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
            complex(target_unit) as u64,
        );
    } else if is(kind::CAL_K_TIME_WARP, 2) {
        // the warp's effect above the unit
        let cx = complex(target_unit);
        let mut handle = 0u32;
        let mut at = unit_position(cx);
        at.z = ee_sim::units::cu_more::effect_height(
            &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
            cx as u64,
            true,
        ) + at.z
            + 0.2;
        start_point(&at);
        eff_at(caster_unit, &at, effect(kl, 1), Some(&mut handle));
        out.id = handle;
    } else if is(kind::CAL_K_TIME_WARP, 3) {
        // untinted, its orders cleared, enabled; its category
        let cx = complex(target_unit);
        crate::gamecpp::gameops_direct::cx_set_is_tinted(cx, &[0], &[]);
        clear_orders(r.owner, cx);
        out.value = ucf(unit_class(cx)).mCategory as i32;
    } else if is(kind::CAL_K_TIME_WARP, 4) {
        start_action(r.owner, complex(target_unit), call.value as i64);
    } else if is(kind::CAL_K_TELEPORT, 1) {
        set_disabled(r.owner, complex(caster_unit), true, 0x10);
        eff_unit(caster_unit, effect(kl, 1), None);
    } else if is(kind::CAL_K_TELEPORT, 2) {
        set_disabled(r.owner, complex(caster_unit), false, 0);
    } else if is(kind::CAL_K_CONSCRIPTION, 1) {
        let player = unit_player(caster_unit);
        let tech = crate::tech_tree::objects::get(
            crate::tech_tree::objects::player_tree(player),
            k::CAL_C_TECH_CONSCRIPTION_SPELL as i32,
        );
        let unit_type = ucf(unit_class(caster_unit)).mUnitType as i64;
        let tech = crate::tech_tree::objects::handle_of(tech);
        out.ok = ee_sim::units::player::ee_units_player_refs(r.owner, player as *const c_void).can_afford(
            r.owner,
            tech as u64,
            unit_type as i32,
            1,
        );
    } else if is(kind::CAL_K_CONSCRIPTION, 2) {
        let target_cx = complex(target_unit);
        let player = unit_player(caster_unit);
        let tech = crate::tech_tree::objects::get(
            crate::tech_tree::objects::player_tree(player),
            k::CAL_C_TECH_CONSCRIPTION_SPELL as i32,
        );
        let unit_type = ucf(unit_class(caster_unit)).mUnitType as i64;
        let tech = crate::tech_tree::objects::handle_of(tech);
        ee_sim::units::player_kind::pay(r.owner, player as u64, tech as u64, unit_type as i32, 1.0);
        crate::gamecpp::gameops_direct::cx_play_effect(r.owner, target_cx, &[0x138d], &[]);
        crate::gamecpp::gameops_direct::play_unit_effect(target_cx, &[0x138d], &[]);
    } else if is(kind::CAL_K_LOGIC_BOMB, 1) {
        let mut at = Ge3DPoint::new(call.x, call.y, call.z);
        bomb_adjust(c, &mut at);
        out.x = at.x;
        out.y = at.y;
        out.z = at.z;
    } else if is(kind::CAL_K_LOGIC_BOMB, 2) {
        // the target enabled again; its node's kind (-1 without one)
        set_disabled(r.owner, complex(target_unit), false, 0);
        crate::gamecpp::gameops_direct::uc_action_changed(unit_class(target_unit), &[pa(complex(target_unit))], &[]);
        let node = crate::gamecpp::gameops_direct::un_tech_node(target_unit, &[], &[]) as usize;
        out.value = crate::tech_tree::objects::node_of_handle(node)
            .map_or(-1, |n| crate::tech_tree::objects::data_kind(n) as i32);
    } else if is(kind::CAL_K_LOGIC_BOMB, 3) {
        let player = unit_player(target_unit);
        let unit = complex(target_unit);
        let refs = ee_sim::units::player::ee_units_player_refs(r.owner, player as *const c_void);
        ee_sim::units::player::with_ref(&refs, |p| p.add_wonder(r.owner, unit as u64, false));
    } else if is(kind::CAL_K_DROP_OBJECT, 1) {
        // the dropped unit next to the target, attacking it
        let dropper = complex(caster_unit);
        let mut point = [0.; 3];
        let drop_target =
            ee_sim::combat::cg_query::find_drop_location_for(r.owner, dropper as u64, target_unit as u64, &mut point)
                as usize;
        let at = Ge3DPoint { x: point[0], y: point[1], z: point[2] };
        let class = crate::tech_tree::objects::class_at(klass(kl).mUnitClassIndex as i64);
        let player = player_id(unit_player(dropper));
        let u = crate::gamecpp::gameops_direct::uc_create_unit(
            class,
            &[floor(at.x) as i64, floor(at.y) as i64, player as i64, 0, pa(dropper)],
            &[],
        ) as usize;
        crate::gamecpp::gameops_direct::cx_set_launcher_class(complex(u), class);
        ee_sim::units::u12a_small::set_owner(
            &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
            complex(u) as u64,
            complex(u) as u64,
        );
        let goal = crate::gamecpp::gameops_direct::new_attack_unit(
            r.owner,
            crate::gamecpp::gameops_direct::un_get_complex(u, &[], &[]) as usize,
            &[pa(drop_target), 0, 0],
            &[],
        ) as usize;
        crate::gamecpp::gameops_direct::cx_set_goal(r.owner, complex(u), &[pa(goal), 0, 0], &[]);
        crate::gamecpp::gameops_direct::cx_set_velocity(complex(u), &[], &[0.0]);
        crate::gamecpp::gameops_direct::cx_set_projectile_start(complex(u), &[cptr(&at)], &[]);
        crate::gamecpp::gameops_direct::cx_set_height(complex(u), &[], &[at.z]);
    } else if is(kind::CAL_K_CLOAKING, 1) {
        // the cloak's area effect on the caster, the target its position, the sound, the cloak flag; a capitol's
        // group
        // Resolve the caster and its variant together. A modified template
        // can use the morale bonus, and loading media can re-enter the game.
        let (cx, variant) = r.owner.inspect(std::panic::Location::caller(), |world| {
            use ee_sim::tech::area_records::AreaVariant;
            use ee_sim::units::kinds::{EE_OBJECT_KIND_COMPLEX_UNIT, EE_UNIT_OBJECT_KINDS};
            let Some(unit) = super::records::UnitKey::Handle(caster_unit).resolve(world) else {
                return (0, AreaVariant::capture(world, 0));
            };
            let kind = unit.rts.mObjectKind.mValue as usize;
            let cx = if EE_UNIT_OBJECT_KINDS[kind] & EE_OBJECT_KIND_COMPLEX_UNIT != 0 { caster_unit } else { 0 };
            (cx, AreaVariant::capture(world, ee_sim::world::view::game_variant_id(world)))
        });
        let area_effect = r
            .areas
            .create(r.owner, 0x2e, ee_sim::ids::AreaOwnerHandle::from_raw(cx), variant)
            .expect("live area effect");
        crate::gamecpp::gameops_direct::cx_area_effects_add(r.owner, r.areas, cx, area_effect);
        r.areas.release(r.owner, area_effect);
        super::records::cal_links(c).mTargetLocation = unit_position(cx);
        let sound = klass(kl).mSound as P;
        let node = play_node(sound, volume(sound), 0.0, 1.0);
        keep_sound(c, node, false);
        cf(cx).mCloaked = 1;
        ch(r.host).pending = area_effect.raw();
        out.ok = ucf(unit_class(cx)).mUnitType as u64 == k::CAL_C_UNIT_TYPE_CAPITOL;
    } else if is(kind::CAL_K_CLOAKING, 2) {
        let cx = crate::gamecpp::gameops_direct::un_cast_complex(caster_unit, &[], &[]) as usize;
        cloak_group(r, cx, ch(r.host).pending);
    } else if is(kind::CAL_K_CLOAKING, 3) {
        eff_unit(caster_unit, effect(kl, 1), None);
    } else if is(kind::CAL_K_CLOAKING, 4) {
        crate::gamecpp::gameops_direct::cx_area_effects_remove(
            r.owner,
            r.areas,
            crate::gamecpp::gameops_direct::un_cast_complex(caster_unit, &[], &[]) as usize,
            8,
        );
    } else if is(kind::CAL_K_CLOAKING, 5) {
        cf(crate::gamecpp::gameops_direct::un_cast_complex(caster_unit, &[], &[]) as usize).mCloaked = 0;
    } else {
        return false;
    }
    true
}

fn host_unit(host: P, index: i32) -> P {
    ch(host).units[index as usize] as P
}

/// Every call of the classes' Rust starts, stops and updates; false for one no class answers.
fn answer(r: &Run<'_>, call: &EeCalamityCall, out: &mut EeCalamityReply) -> bool {
    use EeCalamityOp as C;
    let (host, kl, c) = (r.host, r.kl, r.c);
    match call.op {
        // the handles the world views read through (calamity_views.rs: the target's, the caster's and the tiles'
        // plain members never reach this host)
        C::TargetHandle => out.key = target(c) as u64,
        C::CasterHandle => out.key = caster(c) as u64,
        C::WorldHandle => out.key = crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize as u64,
        C::HelperUpdate => {
            ee_sim::tech::contagion_store::with_helper(r.owner, call.index as i32, |helper| {
                capture(cap::CAL_W_HELPER_UPDATE, call.index as i64, helper.is_some() as i64, 0.0, 0.0);
                if let Some(helper) = helper {
                    crate::gamecpp::calamity_capture::ee_gamecpp_capture_contagion(
                        r.owner,
                        r.recording,
                        r.random,
                        helper,
                        call.x,
                    );
                }
            });
        }
        C::Sound => {
            let sound = ch(host).sounds[(call.index != 0) as usize];
            super::calamity_objects::calamity_class_update_sound(c, sound, call.x, call.y, call.value != 0);
        }
        C::UnitsNear => {
            let at = [call.x, call.y, call.z];
            ch(host).units = ee_sim::units::uu_ffi::units_near_in(r.owner, at, call.w);
            let near = ch(host).units.len() as i32;
            capture(cap::CAL_W_UNITS_NEAR, near as i64, 0, 0.0, 0.0);
            out.value = near;
            out.id = near as u32;
        }
        C::CasterContinent => {
            out.value = r.owner.inspect(std::panic::Location::caller(), |w| {
                ee_sim::astar::cm_inline::unit_non_space_region(w, caster(c) as u64)
            })
        }
        C::QuakeUnit => {
            // the earthquake's tests in its order: a land building, alive, then the continent
            let u = host_unit(host, call.index);
            out.id = rts(u).mUnitID as u32;
            if crate::gamecpp::gameops_direct::uc_is_land_building(unit_class(u), &[], &[]) != 0 {
                out.flags |= 1;
                if uf(u).mHitPoints > 0 {
                    out.flags |= 2;
                    out.value = r.owner.inspect(std::panic::Location::caller(), |w| {
                        ee_sim::astar::cm_inline::unit_non_space_region(w, u as u64)
                    });
                }
            }
        }
        C::Immune => {
            let u = host_unit(host, call.index);
            if let Some(e) = ee_sim::units::cu_world::immunity_graphic(r.owner, u as u64) {
                capture(cap::CAL_W_IMMUNE, rts(u).mUnitID as i64, 0, 0.0, 0.0);
                if e != 0 {
                    eff_unit(u, e, None);
                }
                out.ok = true;
            }
        }
        C::Carried => {
            let u = host_unit(host, call.index);
            if let Some(carrier) = crate::gamecpp::records::linked_carrier(u) {
                out.ok = true;
                out.key = carrier as u64;
            }
        }
        C::TakeHit => {
            let u = host_unit(host, call.index);
            let attacker = if call.x != 0.0 { target(c) } else { caster(c) };
            let mode: i64 = if klass(kl).mIsBlockedByImmunity { 2 } else { 3 };
            let player = cal(c).mPlayerNumber;
            capture(cap::CAL_W_TAKE_HIT, rts(u).mUnitID as i64, call.value as i64, player as f32, mode as f32);
            ee_sim::units::eu_hit::game::run_take_hit(
                r.owner,
                (u as u64, attacker as u64),
                call.value as i64,
                player as u32,
                mode,
            );
        }
        C::StormUnit => {
            // the hurricane's tests in its order, stopping at the first that skips the unit
            let storm = target(c);
            let storm_unit = complex(storm);
            let u = host_unit(host, call.index);
            out.id = rts(u).mUnitID as u32;
            let player = unit_player(u);
            let storm_player = unit_player(storm_unit);
            if rts(u).mUnitID == rts(storm).mUnitID {
                out.flags |= 1;
            } else if player == storm_player {
                out.flags |= 2;
            } else if enemy(storm_player, player_id(player)) != 0 {
                out.flags |= 4;
                let member =
                    ee_sim::units::UnitMembership { unit: u as u64, index: klass(kl).mUnitSet as u32 as usize };
                if member.read_for(r.owner) {
                    out.flags |= 8;
                    if uf(u).mHitPoints > 0 {
                        out.flags |= 16;
                        out.x = ee_sim::units::uu_ffi::distance_squared_in(r.owner, u as u64, storm_unit as u64);
                        out.y = ee_sim::units::uu_ffi::unit_radius_in(r.owner, u as u64, storm_unit as u64);
                        if player == crate::gamecpp::records::g_player(0) {
                            out.flags |= 32;
                        }
                    }
                }
            }
        }
        C::Random => {
            let x = r.random.generate();
            capture(cap::CAL_W_RANDOM, 0, 0, x, 0.0);
            out.x = x;
        }
        C::RandomGenerate => {
            let x = r.random.generate();
            capture(cap::CAL_W_RANDOM, 0, 0, x, 0.0);
            out.x = x;
        }
        C::RandomRange => {
            let x = r.random.generate() * (call.y - call.x) + call.x;
            capture(cap::CAL_W_RANDOM, 1, 0, x, 0.0);
            out.x = x;
        }
        C::PlayClassSound => {
            super::calamity_objects::calamity_class_play_sound(kl, c);
        }
        C::DestroyEffect => {
            let handle = call.value as u32;
            capture(cap::CAL_W_DESTROY_EFFECT, handle as i32 as i64, 0, 0.0, 0.0);
            crate::gamecpp::gameops_direct::eff_destroy(0, &[handle as i64], &[]);
        }
        C::MeshZ => out.x = mesh_z(call.x, call.y),
        // the starts' and stops' (calamity_start.rs)
        C::StopSound => {
            super::calamity_objects::calamity_stop_sound(c, call.index != 0);
        }
        C::DestroyHelper => {
            let done = ee_sim::tech::contagion_store::destroy(
                r.owner,
                &mut crate::gamecpp::calamity_io::GameContagion(r.owner),
                call.index as i32,
            );
            crate::gamecpp::gameops_direct::verify(0, &[done as i64, call.value as i64], &[]);
        }
        C::StartHelper => {
            let functor = klass(kl).mFunctor as P;
            let id = super::calamity_objects::contagion_create(r.owner, functor, c, 0);
            out.ok = r.owner.inspect(std::panic::Location::caller(), |world| world.contagions.helper(id).is_some());
            out.value = id as i32;
        }
        C::StartSound => {
            let sound = ch(host).sounds[0];
            let mut vol = volume(sound);
            let mut pan = 0.0f32;
            let mut pitch = 1.0f32;
            if call.value != 0 {
                let at = Ge3DPoint::new(call.x, call.y, call.z);
                crate::gamecpp::gameops_direct::so_calamity_params(
                    0,
                    &[cptr(&at), ptr(&mut vol), ptr(&mut pan), ptr(&mut pitch)],
                    &[volume(sound)],
                );
                crate::gamecpp::calamity_capture::ee_gamecpp_capture_start_event(
                    k::CAL_C_START_SOUND as i32,
                    0,
                    0,
                    vol,
                    pan,
                );
            }
            let node = play_node(sound, vol, pan, pitch);
            keep_sound(c, node, false);
        }
        C::SetHeight => cal(c).mHeight = call.x,
        C::KillTarget => {
            let u = target(c);
            crate::gamecpp::gameops_direct::un_kill(u, &[0, 0, 0], &[]);
            crate::gamecpp::gameops_direct::pl_deselect(
                r.owner,
                super::records::unit_player_in(r.owner, u),
                &[pa(u)],
                &[],
            );
            set_target(r.owner, c, 0);
        }
        C::CasterSightOff => {
            ee_sim::units::unit_calls::game::sight_here_in(r.owner, complex(caster(c)) as u64, false);
        }
        C::CasterSight => out.x = cf(complex(caster(c))).mSight,
        C::CasterSightOn => {
            let cx = complex(caster(c));
            crate::gamecpp::gameops_direct::cx_set_sight(cx, &[], &[call.x]);
            ee_sim::units::unit_calls::game::sight_here_in(r.owner, cx as u64, true);
        }
        C::TargetProtected => {
            out.ok = crate::gamecpp::gameops_direct::cx_is_protected(complex(target(c)), &[], &[]) != 0
        }
        // the classes' own (each answered for the classes whose runs send it)
        C::ClassStep => return class_step(r, call, out),
        C::Cracks => {
            capture(cap::CAL_W_CRACKS, 0, 0, 0.0, 0.0);
            quake_cracks(r.random, kl, c);
        }
        C::CameraDistance => {
            // the earthquake's UpdateEpicenterFactor: the distance from the camera to the target, in the view plane
            let at = target_location(c);
            let mut view = Ge3DPoint::default();
            crate::gamecpp::gameops_direct::viewport_inverse_apply(0, &[cptr(&at), ptr(&mut view)], &[]);
            view.y = 0.0;
            out.x = view.distance_to(Ge3DPoint::default());
        }
        C::Shake => {
            // the earthquake's ShakeCamera: the local player's camera (once per player and manager update)
            let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
            // SAFETY: the live player's record
            let shaken = &mut crate::gamecpp::records::pl_fields_mut(player).mEarthquakeShaken;
            if !*shaken {
                *shaken = true;
                let (angle, amplitude) = (call.x, call.y);
                capture(cap::CAL_W_SHAKE, 0, 0, angle, amplitude);
                let mut at = super::camera_io::location();
                at.x += um_cos(angle) * amplitude;
                at.y = at.y + um_cos(1.5707964 - angle) * amplitude;
                super::camera_io::set_location(&at, true, true);
                super::records::cal_links(c).mShakeLocation = at;
            }
        }
        C::CreateStorm => {
            let created = create_storm(r.owner, kl, c);
            capture(cap::CAL_W_CREATE_STORM, created as i64, 0, 0.0, 0.0);
        }
        C::StormPrepare => {
            let storm_unit = complex(target(c));
            crate::gamecpp::gameops_direct::cx_set_is_deletable(storm_unit, &[0], &[]);
            let p = position(&location(storm_unit));
            out.x = p.x;
            out.y = p.y;
            out.z = p.z;
        }
        C::Strike => {
            let storm_unit = complex(target(c));
            let u = host_unit(host, call.index);
            capture(cap::CAL_W_STRIKE, rts(u).mUnitID as i64, 0, 0.0, 0.0);
            let e = effect(kl, 3);
            if r.table.read(e, |row| row.fields.mKind as i64).unwrap_or_default() == k::CAL_C_EFFECT_2D_LIGHTNING {
                eff_unit(u, e, None);
            } else {
                eff_between_units(storm_unit, u, e, None);
            }
        }
        C::LaunchMeteor => {
            capture(cap::CAL_W_LAUNCH_METEOR, 0, 0, 0.0, 0.0);
            launch_meteor(r.owner, r.random, kl, c);
        }
        C::CreateVolcano => {
            create_volcano(r);
            let volcano = target(c);
            eff_unit(volcano, effect(kl, 3), None);
            let result = eff_unit(volcano, effect(kl, 2), None);
            capture(cap::CAL_W_CREATE_VOLCANO, result, 0, 0.0, 0.0);
            out.value = result as i32;
        }
        C::WarpTint | C::WarpAwayEffect => {
            // the time warp's departure: the unit tinted, its effect and sound above it; or the placed effect where
            // it leaves
            let cx = complex(target(c));
            let mut at = unit_position(cx);
            if call.op == C::WarpAwayEffect {
                at.z = ee_sim::units::cu_more::effect_height(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
                    cx as u64,
                    true,
                ) * 0.5
                    + at.z;
                eff_placed(&at, effect(kl, 4), None);
                return true;
            }
            at.z = ee_sim::units::cu_more::effect_height(
                &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
                cx as u64,
                true,
            ) + at.z
                + 0.2;
            capture(cap::CAL_W_WARP_TINT, 0, 0, 0.0, 0.0);
            crate::gamecpp::gameops_direct::cx_set_is_tinted(cx, &[1], &[]);
            warp_effect(kl, &at, c, true);
        }
        C::WarpDepart => {
            capture(cap::CAL_W_WARP_DEPART, 0, 0, 0.0, 0.0);
            warp_depart(r.owner, c);
        }
        C::WarpReturn => {
            capture(cap::CAL_W_WARP_RETURN, 0, 0, 0.0, 0.0);
            warp_return(r.owner, kl, c);
        }
        C::WarpBlink => {
            let cx = complex(target(c));
            capture(cap::CAL_W_WARP_BLINK, 0, 0, 0.0, 0.0);
            // the warped unit's tint, blinking while it is away (were EEGameOps.cpp's sWarpColor and sBlackColor:
            // EECCTimeWarp's two .bss colours 0x4e5fb8/0x4e5fc8)
            const WARP: [f32; 3] = [0.484375, 0.0, 0.734375];
            const BLACK: [f32; 3] = [0.0, 0.0, 0.0];
            if crate::gamecpp::gameops_direct::cx_is_color(cx, &[], &WARP) != 0 {
                crate::gamecpp::gameops_direct::cx_set_color(cx, &[], &BLACK);
            } else {
                crate::gamecpp::gameops_direct::cx_set_color(cx, &[], &WARP);
            }
        }
        C::Hold => {
            capture(cap::CAL_W_HOLD, 0, 0, 0.0, 0.0);
            teleport_hold(r.owner, c);
        }
        C::Teleport => {
            capture(cap::CAL_W_TELEPORT, 0, 0, 0.0, 0.0);
            teleport(r.owner, kl, c);
        }
        C::LogicBombMark => {
            capture(cap::CAL_W_LOGIC_BOMB_MARK, 0, 0, 0.0, 0.0);
            let mut at = target_location(c);
            bomb_adjust(c, &mut at);
            at.z = mesh_z(at.x, at.y) + 0.05;
            eff_placed(&at, effect(kl, 2), None);
        }
        C::LogicBombDisable => {
            capture(cap::CAL_W_LOGIC_BOMB_DISABLE, 0, 0, 0.0, 0.0);
            bomb_disable(r.owner, kl, c);
        }
        C::CreateHelper => {
            let id = super::calamity_objects::contagion_create(r.owner, klass(kl).mFunctor as P, c, 0);
            capture(cap::CAL_W_CREATE_HELPER, id as i64, 0, 0.0, 0.0);
            out.value = id as i32;
        }
        C::ApplyEffect => {
            capture(cap::CAL_W_APPLY_EFFECT, 0, 0, 0.0, 0.0);
            apply_effect(r);
        }
        C::PlacedEffect => {
            let at = Ge3DPoint::new(call.x, call.y, call.z);
            let mut handle = 0u32;
            eff_placed(&at, effect(kl, 2), Some(&mut handle));
            capture(cap::CAL_W_PLACED_EFFECT, handle as i32 as i64, 0, at.x, at.z);
            out.id = handle;
        }
        C::Morale => {
            capture(cap::CAL_W_MORALE, 0, 0, 0.0, 0.0);
            let t = target(c);
            let e = crate::gamecpp::records::uc_links(unit_class(t)).mMoraleEffect.raw();
            if e != 0 {
                let mut handle = 0u32;
                eff_unit(t, e, Some(&mut handle));
                if *effect_handle(c) != 0 {
                    crate::gamecpp::gameops_direct::eff_destroy(0, &[*effect_handle(c) as i64], &[]);
                }
                *effect_handle(c) = handle;
            }
            let f = cf(complex(t));
            if klass(kl).mPositive {
                f.mPositiveMorale = f.mPositiveMorale.wrapping_add(1);
            } else {
                f.mNegativeMorale = f.mNegativeMorale.wrapping_add(1);
            }
            let sound = klass(kl).mSecondarySound as P;
            if sound != 0 {
                crate::gamecpp::gameops_direct::so_play(sound, &[], &[volume(sound), 0.0, 1.0]);
            }
        }
        C::SpecialAttack | C::SpecialLocation => {
            // the caster's order: a special attack on the target unit, or to the target location
            let cx = complex(caster(c));
            if call.op == C::SpecialAttack {
                let t = target(c);
                capture(cap::CAL_W_SPECIAL_ATTACK, rts(t).mUnitID as i64, 0, 0.0, 0.0);
                ee_sim::units::cu_life::clear_goals(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
                    cx as u64,
                    0,
                );
                let goal = crate::gamecpp::gameops_direct::new_attack_unit(r.owner, cx, &[pa(t), 1, 0], &[]) as usize;
                crate::gamecpp::gameops_direct::cx_set_goal(r.owner, cx, &[pa(goal), 0, 0], &[]);
                cf(cx).mIsSpecialAttack = true;
                start_action(r.owner, cx, k::CAL_C_ACTION_ATTACK_ENEMY_UNIT);
            } else {
                let at = target_location(c);
                capture(cap::CAL_W_SPECIAL_LOCATION, 0, 0, 0.0, 0.0);
                ee_sim::units::cu_life::clear_goals(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(r.owner),
                    cx as u64,
                    0,
                );
                let goal =
                    crate::gamecpp::gameops_direct::new_location(r.owner, 0, &[cptr(&at), 1, 1, 0, 0, 0], &[0.0]) as P;
                crate::gamecpp::gameops_direct::cx_set_goal(r.owner, cx, &[pa(goal), 0, 0], &[]);
                start_action(r.owner, cx, k::CAL_C_ACTION_SPECIAL_LOCATION);
            }
        }
        _ => return false,
    }
    true
}

/// The host of the classes' Rust runs (`EeCalamityHostFfi::call`, set by EECalamityUpdate.cpp's runs): the calamity
/// as the Rust update has it for the world step, and back after it.
pub fn calamity_call(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    host: &mut super::calamity_io::CalHost,
    state: &mut EeCalamityState,
    call: &EeCalamityCall,
) -> EeCalamityReply {
    let host_p = core::ptr::from_mut(host) as P;
    let r = Run {
        owner,
        recording: &env.calamities.recording,
        random: &env.random,
        table: env.graphic_effects(),
        areas: &env.areas,
        host: host_p,
        kl: host.class,
        c: host.calamity,
    };
    state_to(state, r.c);
    let mut out = EeCalamityReply::default();
    let answered = answer(&r, call, &mut out);
    crate::gamecpp::gameops_direct::verify(0, &[answered as i64, 1], &[]);
    state_from(r.c, state);
    out
}

/// The calamity's numeric members as a run's state (the run's start).
///
/// # Safety
/// `calamity` is a live `EECalamity`.
pub fn ee_gamecpp_calamity_state(calamity: *mut c_void) -> EeCalamityState {
    let mut s = EeCalamityState::default();
    state_from(calamity as P, &mut s);
    s
}

/// The run's state back into the calamity (the run's end).
pub fn ee_gamecpp_calamity_set_state(state: &EeCalamityState, calamity: *mut c_void) {
    state_to(state, calamity as P);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_max_keeps_the_first_on_a_tie_and_takes_the_second_against_nan() {
        assert_eq!(wmax(1.0, 2.0), 2.0);
        assert_eq!(wmax(2.0, 1.0), 2.0);
        assert!(wmax(f32::NAN, 1.0) == 1.0);
        assert!(wmax(1.0, f32::NAN).is_nan());
        assert_eq!(wmax(-0.0, 0.0).to_bits(), 0.0f32.to_bits());
    }

    #[test]
    fn the_class_steps_are_keyed_as_the_cpp_switch() {
        // ClassStep's `mClassEnum * 8 + index`: no two keys of the classes collide
        let keys = [
            kind::CAL_K_EARTHQUAKE * 8 + 1,
            kind::CAL_K_HURRICANE * 8 + 1,
            kind::CAL_K_LOGIC_BOMB * 8 + 4,
            kind::CAL_K_DROP_OBJECT * 8 + 2,
            kind::CAL_K_AREA_EFFECT * 8 + 1,
            kind::CAL_K_CLOAKING * 8 + 5,
        ];
        let mut sorted = keys.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len());
        assert_eq!(cap::CAL_W_DESTROY_EFFECT, 26);
        assert_eq!(k::CAL_C_ACTION_OPEN, 15000);
    }
}
