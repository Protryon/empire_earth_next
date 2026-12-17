//! Storm media, persistence and STRM capture. The simulator chooses the
//! route and advances weather, including the authoritative snow bounds.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::sync::Arc;

use ee_base::math::um;
use ee_sim::app::storm::{self as st, EeAppStormFields, StormState};
use ee_sim::app::storm::{StormRoute, STORM_BLIZZARD, STORM_HURRICANE, STORM_RAIN, STORM_SNOW, STORM_UNKNOWN};
use ee_sim::app::{capture::Recording, capture_record::Payload};
use ee_sim::records::EeEnvironmentFields;
#[cfg(test)]
use ee_sim::world::environment::StormArea;
use ee_sim::world::environment::{Environment, StormRect};

use super::persistent::Pf;
use super::P;
use ee_base::fs::ResultCode as _;
use ee_render::gfx::effect_obj::EffectId;
use ee_render::gfx::effect_state::EeGfxEffectRecord;
use ee_render::gfx::effect_storm::ArchivedStorm;
use ee_render::gfx::manager_obj::{ee_gfx_manager_find, EeGfxEffectManager};

/// `kGraphicEffectRain`, `kGraphicEffectSnow`.
const EFFECT_RAIN: i64 = 0x54;
const EFFECT_SNOW: i64 = 0xac;
// ---- the storm

/// A storm of the environment manager (was the C++ class EEEMStorm, sizeof 0x74: its name, which nothing read, went
/// with it). Made by [`new_storm`], freed by [`delete_storm`]; `P` is its address.
#[derive(Default)]
pub struct Storm {
    simulation: StormState,
    /// Live, referenced weather effect. Only assigned after a successful lookup.
    effect: P,
    /// The legacy geometry's ID remains valid when presentation is suppressed.
    archive_handle: u32,
    /// its environment manager
    manager: P,
}

fn sm<'a>(s: P) -> &'a mut Storm {
    super::records::at_head_mut(s, 0)
}

fn fields<'a>(s: P) -> &'a mut EeAppStormFields {
    &mut sm(s).simulation.fields
}

fn effect<'a>(s: P) -> &'a mut P {
    &mut sm(s).effect
}

/// The storm's effect (`EffGet`'s store key).
fn effect_id(eff: P) -> EffectId {
    EffectId::from_key(eff).expect("the storm's effect")
}

/// `f` over the storm effect's record.
fn with_effect_head_record<R>(eff: P, f: impl FnOnce(&mut EeGfxEffectRecord) -> R) -> R {
    ee_render::gfx::effect_obj::with_record(effect_id(eff), f).expect("the storm's live effect")
}

fn area(s: P) -> StormRect {
    sm(s).simulation.area.bounds()
}

/// `f` over the storm's effect's record.
fn with_effect_record<R>(s: P, f: impl FnOnce(&mut EeGfxEffectRecord) -> R) -> R {
    with_effect_head_record(*effect(s), f)
}

/// `new EEEMStorm(kind, manager)`.
fn new_storm(storm_type: i32, manager: P) -> P {
    let s = Box::into_raw(Box::new(Storm { manager, ..Storm::default() })) as P;
    *fields(s) = st::new_fields(storm_type);
    *effect(s) = 0;
    s
}

/// `delete storm` (its destructor released it).
fn delete_storm(world: &dyn ee_sim::world::game_hooks::GameWorld, s: P) {
    storm_release(world, s);
    // SAFETY: made by new_storm, not used after
    drop(super::take_boxed::<Storm>(s));
}

fn effect_reference(eff: P) {
    ee_render::gfx::effect_obj::ee_gfx_effect_reference(effect_id(eff));
}

fn effect_release(eff: P) {
    // the storm's reference
    ee_render::gfx::effect_obj::ee_gfx_effect_release(effect_id(eff))
}

fn point_io(pt: &mut [i32; 2], file: Pf, save: bool) -> i64 {
    i64::from(ee_base::math::u2d::point_io_long(&mut file.f(), pt, save).code())
}

fn rect_io(rect: &mut StormRect, file: Pf, save: bool) {
    let mut fields = [rect.bottom, rect.left, rect.right, rect.top];
    let _ = ee_base::math::u2d::rect_io_long(&mut file.f(), file.is_open(), &mut fields, save);
    if !save {
        // A short read still updates the fields read before the error.
        [rect.bottom, rect.left, rect.right, rect.top] = fields;
    }
}

/// Publish the footprint before asking for a route. Creating the weather
/// effect can itself run game callbacks.
fn storm_begin(world: &dyn ee_sim::world::game_hooks::GameWorld, env: &Environment, s: P) {
    let kind = fields(s).mType;
    let route = StormRoute::choose(world, kind.into(), &env.random);
    sm(s).simulation.route = route;
    let visited = route.footprint(world, kind.into(), &env.random);
    let graphic = if st::is_rain(kind) {
        env.graphic_effects().get(EFFECT_RAIN as u32)
    } else if st::is_snow(kind) {
        env.graphic_effects().get(EFFECT_SNOW as u32)
    } else {
        0
    };
    sm(s).archive_handle = visited.handle;
    if let Some(visual) = super::fx_world::create_storm(&visited, graphic) {
        *effect(s) = visual.key();
        effect_reference(*effect(s));
        with_effect_record(s, |r| r.storm.sustained = true);
    }
    sm(s).simulation.begin(world, visited.tiles);
}

/// `Release`: the route request cancelled, the effect ended and released.
fn storm_release(world: &dyn ee_sim::world::game_hooks::GameWorld, s: P) {
    sm(s).simulation.cancel(world);
    if *effect(s) == 0 {
        return;
    }
    with_effect_record(s, |r| r.storm.sustained = false);
    end_effect(s);
    effect_release(*effect(s));
    *effect(s) = 0;
}

/// `Load`: the route, the areas, the effect's handle (as the pointer, until `Restore`), the step's members; always 0.
fn storm_load(s: P, f: Pf) -> i32 {
    let mut count: u32 = 0;
    let mut r = f.read_ulong(&mut count);
    if r != 0 {
        return 0;
    }
    sm(s).simulation.path.resize(count as usize, [0, 0]);
    for i in 0..count as usize {
        if r == 0 {
            r = point_io(&mut sm(s).simulation.path[i], f, false);
        }
    }
    if r != 0 {
        return 0;
    }
    let mut bounds = area(s);
    rect_io(&mut bounds, f, false);
    point_io(&mut sm(s).simulation.route.start, f, false);
    point_io(&mut sm(s).simulation.route.goal, f, false);
    rect_io(&mut bounds, f, false);
    sm(s).simulation.area.set(bounds);
    let mut buf = [0u8; 4];
    r = super::cpp_file_read_bytes(f.0, &mut buf) as i64;
    sm(s).archive_handle = u32::from_ne_bytes(buf);
    let k = fields(s);
    if r == 0
        && f.read_f32(&mut k.mTargetIntensity) == 0
        && f.read_f32(&mut k.mIntensity) == 0
        && f.read_f32(&mut k.mStep) == 0
        && f.read_long(&mut k.mType) == 0
        && f.read_long(&mut k.mState) == 0
        && f.read_ulong(&mut k.mNextMoveTime) == 0
        && f.read_bool(&mut k.mIsSevere) == 0
    {
        f.read_ulong(&mut k.mEndTime);
    }
    0
}

/// The two save chunks can arrive in either order. Decode the footprint
/// from the last loaded pair before detail filtering can retire the visual.
/// A dangling archive link is still invalid, as in older saves.
pub(super) fn restore_geometry(manager: P, effects: P) {
    let Some(env) = owner(manager) else { return };
    let source = if effects == 0 {
        std::ptr::null_mut()
    } else {
        *super::records::at_head_mut::<*mut EeGfxEffectManager>(effects, 0)
    };
    for s in env.storm_handles(manager) {
        let storm = sm(s);
        let archived = if source.is_null() { None } else { ee_gfx_manager_find(source, storm.archive_handle) };
        let restored = archived.and_then(|archived| {
            ee_render::gfx::effect_obj::with_record(archived, |record| {
                if !ee_render::gfx::effect_weather::is_weather(record.kind) {
                    return false;
                }
                let center = [record.storm.center_x, record.storm.center_y];
                storm.simulation.restore(center, ee_render::gfx::effect_common::storm_tiles(record));
                true
            })
        });
        if restored != Some(true) {
            storm.archive_handle = 0;
        }
    }
}

fn attach_visual(s: P, visual: Option<EffectId>) {
    if let Some(visual) = visual {
        *effect(s) = visual.key();
        effect_reference(*effect(s));
        if sm(s).simulation.path.is_empty() {
            with_effect_record(s, |r| r.storm.sustained = false);
        }
    }
}

fn radius(bounds: StormRect) -> f32 {
    (bounds.right.wrapping_sub(bounds.left) / 2).max(bounds.bottom.wrapping_sub(bounds.top) / 2) as f32
}

impl Storm {
    fn fallback(&self) -> ArchivedStorm {
        let state = &self.simulation;
        let rain = st::is_rain(state.fields.mType);
        ArchivedStorm {
            handle: self.archive_handle,
            rain,
            graphic_id: if rain { EFFECT_RAIN } else { EFFECT_SNOW } as i32,
            tiles: state.tiles.clone(),
            center: state.center,
            radius: radius(state.area.bounds()),
            intensity: state.fields.mIntensity,
        }
    }
}

/// Only synthesize archive data if the effects chunk will not write it.
/// This also covers retained effects that are no longer indexed.
pub(super) fn missing_storms(manager: &EeGfxEffectManager) -> Vec<ArchivedStorm> {
    let env = manager.environment();
    env.active_storm_handles()
        .into_iter()
        .filter_map(|s| {
            let storm = sm(s);
            let linked = manager.visual(storm.archive_handle);
            (storm.archive_handle != 0 && linked.is_none()).then(|| storm.fallback())
        })
        .collect()
}

/// `Save`: as `Load`; always 0.
fn storm_save(s: P, f: Pf) -> i32 {
    let count = sm(s).simulation.path.len() as u32;
    let mut r = f.write_ulong(count);
    if r != 0 {
        return 0;
    }
    for i in 0..count as usize {
        if r == 0 {
            r = point_io(&mut sm(s).simulation.path[i], f, true);
        }
    }
    if r != 0 {
        return 0;
    }
    rect_io(&mut area(s), f, true);
    point_io(&mut sm(s).simulation.route.start, f, true);
    point_io(&mut sm(s).simulation.route.goal, f, true);
    rect_io(&mut area(s), f, true);
    let handle = sm(s).archive_handle;
    let k = *fields(s);
    if f.write_ulong(handle) == 0
        && f.write_f32(k.mTargetIntensity) == 0
        && f.write_f32(k.mIntensity) == 0
        && f.write_f32(k.mStep) == 0
        && f.write_long(k.mType) == 0
        && f.write_long(k.mState) == 0
        && f.write_ulong(k.mNextMoveTime) == 0
        && f.write_bool(k.mIsSevere) == 0
    {
        f.write_ulong(k.mEndTime);
    }
    0
}

/// The effect ended now (its elapsed time its duration).
fn end_effect(s: P) {
    // the C++'s implicit unsigned -> float
    with_effect_record(s, |r| r.storm.elapsed = r.storm.duration as f32);
}

/// Mirror the simulator's new geometry for rendering and the legacy effect
/// archive. No movement decision reads the effect back.
fn publish_move(s: P) {
    let handle = *effect(s);
    if handle == 0 {
        return;
    }
    let state = &sm(s).simulation;
    let bounds = state.area.bounds();
    let [x, y] = state.center;
    with_effect_head_record(handle, |record| {
        ee_render::gfx::effect_common::ee_gfx_storm_new(record, &state.tiles);
        record.storm.center_x = x;
        record.storm.center_y = y;
        record.bounding_radius = radius(bounds);
    });
    let mut t = ee_base::math::types::GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = super::map::world_terrain().z(x as u32, y as u32);
    ee_render::gfx::effect_obj::ee_gfx_effect_set_transformation(effect_id(handle), t);
}

fn storm_step(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    s: P,
    time: u32,
    env: &Environment,
    recording: &Recording,
) {
    if sm(s).simulation.move_due(world, time, recording) {
        publish_move(s);
    }
    let output = sm(s).simulation.finish(world, time, &env.random);
    if output.end_effect && *effect(s) != 0 {
        end_effect(s);
    }
    if output.reset_color {
        ef(sm(s).manager).mC18 = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
    }
    if let Some(value) = output.intensity {
        if *effect(s) != 0 {
            with_effect_record(s, |r| r.storm.intensity = value);
        }
    }
    capture_storm(s, 1, time, recording);
}

/// STRM (TEST ONLY): a storm's state after its creation (phase 0) and each step (1, with its time).
fn capture_storm(s: P, phase: u32, time: u32, recording: &Recording) {
    if !recording.active() {
        return;
    }
    let k = *fields(s);
    let mut r = Payload::default();
    r.u32(phase);
    r.u32(time as u32);
    r.i32(k.mType as i32);
    r.i32(k.mState as i32);
    r.f32(k.mTargetIntensity);
    r.f32(k.mIntensity);
    r.f32(k.mStep);
    r.u32(k.mNextMoveTime as u32);
    r.u32(k.mEndTime as u32);
    r.u32(k.mIsSevere as u32);
    let (start, goal, a) = (sm(s).simulation.route.start, sm(s).simulation.route.goal, area(s));
    for v in [start[0], start[1], goal[0], goal[1], a.top, a.left, a.bottom, a.right] {
        r.i32(v as i32);
    }
    r.u32(sm(s).simulation.path.len() as u32);
    for p in sm(s).simulation.path.clone() {
        r.i32(p[0] as i32);
        r.i32(p[1] as i32);
    }
    r.u32((sm(s).simulation.request != 0) as u32);
    let c = sm(s).simulation.center;
    r.i32(c[0]);
    r.i32(c[1]);
    r.u32(sm(s).simulation.tiles.len() as u32);
    recording.commit(u32::from_le_bytes(*b"STRM"), &r.0);
}

/// EE-SIM --app-sweep's storms (TEST ONLY): the weather on, one storm of each kind, each recorded (STRM phase 0).
pub fn ee_gamecpp_capture_storm_sweep(world: &dyn ee_sim::world::game_hooks::GameWorld, recording: &Recording) {
    let m = crate::gamecpp::records::world_fields().mEnvironmentManager as P;
    if !recording.active() || m == 0 {
        return;
    }
    ee_gamecpp_env_set_enabled(m as *mut c_void, true);
    let env = owner(m).expect("live weather manager");
    for kind in [STORM_RAIN, STORM_SNOW, STORM_HURRICANE, STORM_BLIZZARD] {
        let s = new_storm(kind, m);
        storm_begin(world, &env, s);
        capture_storm(s, 0, 0, recording);
        let storm = sm(s);
        env.add_storm(m, s, &storm.simulation.fields, storm.simulation.area.clone());
    }
}

// ---- the environment manager (p: an EEEnvironmentManager*)

/// The manager's numbers (`EeEnvironmentFields`, ee_sim records.rs: its cast).
pub(super) fn ef<'a>(m: P) -> &'a mut ee_sim::records::EeEnvironmentFields {
    // SAFETY: the live manager's record, used before the next C++ call
    crate::gamecpp::records::env_mut(m)
}

pub(super) fn new_manager(environment: Arc<Environment>) -> P {
    let fields = EeEnvironmentFields {
        environment,
        mState: 0,
        mNextStep: 0,
        mIsEnabled: false,
        mL50: 0,
        mC18: Default::default(),
        mC24: Default::default(),
        mWind: 1.25e-06,
        mWindTarget: 1.25e-06,
        mWindRate: 1.3333333e-06,
        mInterval: 5000,
        mMaxStorms: 3,
        mF40: 0.25,
        mF44: 0.75,
    };
    Box::into_raw(Box::new(fields)) as P
}

/// Retain the live manager's owner before any callback can mutate its fields.
pub(crate) fn owner(m: P) -> Option<Arc<Environment>> {
    if m == 0 {
        return None;
    }
    let manager = super::records::ref_of::<EeEnvironmentFields>(core::ptr::with_exposed_provenance(m));
    Some(Arc::clone(&manager.environment))
}

/// A staged manager contributes no snow until installed.
pub(super) fn install_manager(manager: P) {
    if let Some(env) = owner(manager) {
        env.install_manager(manager);
    }
}

pub(crate) fn delete_manager(m: P) {
    if m != 0 {
        ee_gamecpp_env_delete_storms(core::ptr::with_exposed_provenance_mut(m));
        let manager = super::take_boxed::<EeEnvironmentFields>(m);
        manager.environment.uninstall_manager(m);
    }
}

/// `Step`: the storms and the wind, a finished state cleared, the next step by the game speed (the time of day the
/// C++ read for them is unused).
pub fn ee_gamecpp_env_step(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    manager: *mut c_void,
    time: u32,
    recording: &Recording,
) {
    let m = manager as P;
    let env = owner(m).expect("live weather manager");
    update_storms(world, m, time, &env, recording);
    update_wind(m, &env);
    let state = &mut ef(m).mState;
    if *state == 2 {
        *state = 0;
    }
    let interval = ef(m).mInterval;
    let next = um::lrintf(crate::gamecpp::records::world_rts().mGameSpeed * interval as f32) as i32;
    ef(m).mNextStep = (next as u32).wrapping_add(time);
}

/// `UpdateStorms`: each storm stepped, the ones over released and deleted; then a roll for a new storm below the
/// limit that never makes one (the roll, its extra draw and the rain effect's lookup are all it does).
fn update_storms(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    m: P,
    time: u32,
    env: &Environment,
    recording: &Recording,
) {
    let storms = env.storm_handles(m);
    let mut remaining = storms.len();
    for (i, s) in storms.into_iter().enumerate().rev() {
        storm_step(world, s, time, env, recording);
        if sm(s).simulation.is_over() {
            storm_release(world, s);
            env.remove_storm(m, i);
            remaining -= 1;
            delete_storm(world, s);
        }
    }
    let max = ef(m).mMaxStorms as u32;
    if st::roll_for_rain(&env.random, remaining, max) {
        env.graphic_effects().get(EFFECT_RAIN as u32);
    }
}

fn update_wind(m: P, env: &Environment) {
    let (wind, target, rate) = (ef(m).mWind, ef(m).mWindTarget, ef(m).mWindRate);
    match st::advance_wind(&env.random, wind, target, rate) {
        st::WindChange::Step(value) => ef(m).mWind = value,
        st::WindChange::Target { target, rate } => {
            ef(m).mWindTarget = target;
            if let Some(rate) = rate {
                ef(m).mWindRate = rate;
            }
        }
    }
}

/// `Load`: the storms (each a new unknown storm loaded), the state, the wind, the timing and the colours; the first
/// read error.
pub(super) fn load(m: P, f: Pf) -> i32 {
    let mut count: u32 = 0;
    let mut r = f.read_ulong(&mut count);
    if r != 0 {
        return r as i32;
    }
    let env = owner(m).expect("live weather manager");
    env.clear_storms(m);
    for _ in 0..count {
        let s = new_storm(STORM_UNKNOWN, m);
        if r == 0 {
            r = storm_load(s, f) as i64;
        }
        let storm = sm(s);
        env.add_storm(m, s, &storm.simulation.fields, storm.simulation.area.clone());
    }
    if r != 0 {
        return r as i32;
    }
    if {
        r = f.read_long(&mut ef(m).mState);
        r == 0
    } && {
        r = f.read_f32(&mut ef(m).mWind);
        r == 0
    } && {
        r = f.read_f32(&mut ef(m).mWindTarget);
        r == 0
    } && {
        r = f.read_f32(&mut ef(m).mWindRate);
        r == 0
    } && {
        r = f.read_ulong(&mut ef(m).mNextStep);
        r == 0
    } && {
        r = f.read_long(&mut ef(m).mInterval);
        r == 0
    } && {
        let mut c = [ef(m).mC24.red, ef(m).mC24.green, ef(m).mC24.blue];
        r = ee_data::value_codecs::color_load(&mut c, &mut { f.0 }).code() as _;
        ef(m).mC24.red = c[0];
        ef(m).mC24.green = c[1];
        ef(m).mC24.blue = c[2];
        r == 0
    } && {
        let mut c = [ef(m).mC18.red, ef(m).mC18.green, ef(m).mC18.blue];
        r = ee_data::value_codecs::color_load(&mut c, &mut { f.0 }).code() as _;
        ef(m).mC18.red = c[0];
        ef(m).mC18.green = c[1];
        ef(m).mC18.blue = c[2];
        r == 0
    } {
        r = f.read_ulong(&mut ef(m).mL50);
    }
    r as i32
}

/// Reconnect visuals when available. Only a broken link in the original
/// archive invalidates the storm, never the local graphics setting.
pub fn ee_gamecpp_env_repair(world: &dyn ee_sim::world::game_hooks::GameWorld, manager: *mut c_void) -> i32 {
    let m = manager as P;
    let env = owner(m).expect("live weather manager");
    for (i, s) in env.storm_handles(m).into_iter().enumerate().rev() {
        if sm(s).archive_handle == 0 {
            delete_storm(world, s);
            env.remove_storm(m, i);
        } else {
            let manager = super::fx_world::current();
            let visual =
                if manager.is_null() { None } else { super::records::ref_of(manager).visual(sm(s).archive_handle) };
            attach_visual(s, visual);
        }
    }
    0
}

/// `Save`: as `Load`; the first write error.
pub(super) fn save(m: P, f: Pf) -> i32 {
    let storms = owner(m).expect("live weather manager").storm_handles(m);
    let count = storms.len() as u32;
    let mut r = f.write_ulong(count);
    if r != 0 {
        return r as i32;
    }
    for s in storms {
        if r == 0 {
            r = storm_save(s, f) as i64;
        }
    }
    if r != 0 {
        return r as i32;
    }
    if {
        r = f.write_long(ef(m).mState);
        r == 0
    } && {
        r = f.write_f32(ef(m).mWind);
        r == 0
    } && {
        r = f.write_f32(ef(m).mWindTarget);
        r == 0
    } && {
        r = f.write_f32(ef(m).mWindRate);
        r == 0
    } && {
        r = f.write_ulong(ef(m).mNextStep);
        r == 0
    } && {
        r = f.write_long(ef(m).mInterval);
        r == 0
    } && {
        let c = ef(m).mC24;
        r = ee_data::value_codecs::color_save(&[c.red, c.green, c.blue], &mut { f.0 }).code() as _;
        r == 0
    } && {
        let c = ef(m).mC18;
        r = ee_data::value_codecs::color_save(&[c.red, c.green, c.blue], &mut { f.0 }).code() as _;
        r == 0
    } {
        r = f.write_ulong(ef(m).mL50);
    }
    r as i32
}

/// `SetEnabled`: off deletes every storm and unloads the rain and snow effects, on loads them.
pub fn ee_gamecpp_env_set_enabled(manager: *mut c_void, enabled: bool) {
    let m = manager as P;
    let on = &mut ef(m).mIsEnabled;
    if *on == enabled {
        return;
    }
    *on = enabled;
    if !enabled {
        ee_gamecpp_env_delete_storms(manager);
    }
    crate::preload_media::effect_batch([EFFECT_RAIN, EFFECT_SNOW], enabled);
}

/// `DeleteStorms`: every storm released and deleted, the list emptied (and freed: the manager's destructor calls
/// this; a later storm makes a new one).
pub fn ee_gamecpp_env_delete_storms(manager: *mut c_void) {
    let world = crate::sim_world::cell();
    let m = manager as P;
    let env = owner(m).expect("live weather manager");
    for s in env.storm_handles(m).into_iter().rev() {
        storm_release(world, s);
        delete_storm(world, s);
    }
    env.clear_storms(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_without_a_visual_keeps_its_geometry_and_saved_id() {
        let source = new_storm(STORM_SNOW, 0);
        let state = &mut sm(source).simulation;
        state.fields.mState = 2;
        state.fields.mIntensity = 0.7;
        state.path = vec![[1, 4], [2, 3]];
        state.tiles = vec![[2, 2], [3, 3]];
        state.center = [2, 2];
        state.area.set(StormRect::at([2, 2]).grown(1, 8));
        sm(source).archive_handle = 27;
        let file = super::super::persistent::MemFile::new(256, 1);
        let io = Pf(file.handle());
        assert_eq!(storm_save(source, io), 0);
        let archive = sm(source).fallback();
        super::super::cpp_file_rewind(file.handle());
        let loaded = new_storm(STORM_UNKNOWN, 0);
        assert_eq!(storm_load(loaded, io), 0);
        sm(loaded).simulation.restore(archive.center, &archive.tiles);
        attach_visual(loaded, None);
        assert_eq!(*effect(loaded), 0);
        assert_eq!(sm(loaded).archive_handle, 27);
        assert_eq!(sm(loaded).simulation.path, [[1, 4], [2, 3]]);
        assert_eq!(area(loaded), area(source));
        assert_eq!(fields(loaded).mState, 8);
        let saved = sm(loaded).fallback();
        assert_eq!(saved.tiles, archive.tiles);
        assert_eq!(saved.center, archive.center);
        assert_eq!(saved.intensity, 0.7);
        for handle in [source, loaded] {
            delete_storm(crate::sim_world::cell(), handle);
        }
    }

    #[test]
    fn truncated_weather_releases_staged_storms_without_dereferencing_saved_ids() {
        let env = Arc::new(Environment::default());
        let manager = new_manager(env.clone());
        let file = super::super::persistent::MemFile::new(128, 1);
        let data = Pf(file.handle());
        assert_eq!(data.write_ulong(1), 0);
        // Empty route, two rectangles and the start/goal tile coordinates.
        for _ in 0..13 {
            assert_eq!(data.write_ulong(0), 0);
        }
        assert_eq!(data.write_ulong(0x1234), 0);
        super::super::cpp_file_rewind(file.handle());
        assert_ne!(load(manager, data), 0);
        let staged = env.storm_handles(manager);
        assert_eq!(staged.len(), 1);
        assert_eq!(sm(staged[0]).archive_handle, 0x1234);
        assert_eq!(*effect(staged[0]), 0);
        delete_manager(manager);
        assert!(env.storm_handles(manager).is_empty());
    }

    #[test]
    fn weather_stays_with_its_owner_during_replacement() {
        assert_eq!(core::mem::offset_of!(EeEnvironmentFields, mState), 0);
        assert!(owner(0).is_none());
        delete_manager(0);
        install_manager(0);
        let a = Arc::new(Environment::default());
        let b = Arc::new(Environment::default());
        let first = new_manager(a.clone());
        let replacement = new_manager(a.clone());
        let independent = new_manager(b.clone());
        assert!(Arc::ptr_eq(&owner(first).unwrap(), &a));
        assert!(Arc::ptr_eq(&owner(independent).unwrap(), &b));
        assert_eq!(ef(first).mInterval, 5000);
        assert!(!ef(first).mIsEnabled);
        install_manager(first);
        install_manager(replacement);
        delete_manager(first);
        let snow = EeAppStormFields { mType: STORM_SNOW, ..Default::default() };
        a.add_storm(replacement, 9, &snow, StormArea::default());
        assert!(a.in_snow([0, 0]));
        assert!(!b.in_snow([0, 0]));
        a.clear_storms(replacement);
        delete_manager(replacement);
        delete_manager(independent);
        assert_eq!(Arc::strong_count(&a), 1);
        assert_eq!(Arc::strong_count(&b), 1);
    }

    #[test]
    fn the_rectangles_grow_clamped_in_the_cpp_order() {
        let r = StormRect::at([2, 50]).grown(4, 52);
        assert_eq!(r, StormRect { bottom: 52, left: 0, right: 6, top: 46 });
        assert!(r.contains([0, 46]) && r.contains([6, 52]) && !r.contains([7, 50]));
        assert_eq!(std::mem::size_of::<StormRect>(), 4 * std::mem::size_of::<i32>());
        let a = r.astar();
        assert_eq!((a.bottom, a.left, a.right, a.top), (52, 0, 6, 46));
    }
}
