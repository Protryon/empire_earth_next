//! Storm presentation and legacy save chunks. The simulation owns each
//! storm's live state, including route requests, bounds and movement.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::sync::Arc;

use ee_sim::app::capture::Recording;
use ee_sim::app::storm::{self as st, StormSchedule, StormState};
use ee_sim::app::storm::{StormRoute, STORM_BLIZZARD, STORM_HURRICANE, STORM_RAIN, STORM_SNOW, STORM_UNKNOWN};
use ee_sim::records::EeEnvironmentFields;
use ee_sim::world::environment::{Environment, StormRect};

use super::persistent::Pf;
use super::P;
use ee_base::fs::ResultCode as _;
use ee_render::gfx::effect_obj::{self, EffectId};
use ee_render::gfx::effect_state::EeGfxEffectRecord;
use ee_render::gfx::effect_storm::ArchivedStorm;
use ee_render::gfx::manager_obj::{ee_gfx_manager_find, EeGfxEffectManager};

/// `kGraphicEffectRain`, `kGraphicEffectSnow`.
const EFFECT_RAIN: i64 = 0x54;
const EFFECT_SNOW: i64 = 0xac;

/// The manager holds an opaque key to this game-owned link. A loaded
/// archive number is never treated as a live render arena ID.
#[derive(Default)]
struct StormVisual {
    effect: Option<EffectId>,
    archive_handle: u32,
}

/// Only keys returned by the simulation for this manager are used here.
/// The adapter releases a link after its last projection or explicit removal.
fn with_link<T>(handle: P, read: impl FnOnce(&mut StormVisual) -> T) -> T {
    read(super::records::at_head_mut(handle, 0))
}

impl StormVisual {
    fn register(self, env: &Environment, manager: P, state: StormState) {
        let handle = Box::into_raw(Box::new(self)).expose_provenance();
        env.add_state(manager, handle, state);
    }

    fn attach(&mut self, effect: Option<EffectId>, sustained: Option<bool>) {
        let Some(id) = effect else { return };
        effect_obj::ee_gfx_effect_reference(id);
        if let Some(value) = sustained {
            with_visual(id, |record| record.storm.sustained = value);
        }
        if let Some(previous) = self.effect.replace(id) {
            effect_obj::ee_gfx_effect_release(previous);
        }
    }

    fn release(handle: P) {
        let link = super::take_boxed::<Self>(handle);
        if let Some(id) = link.effect {
            with_visual(id, |record| {
                record.storm.sustained = false;
                record.storm.elapsed = record.storm.duration as f32;
            });
            effect_obj::ee_gfx_effect_release(id);
        }
    }
}

fn with_visual(id: EffectId, edit: impl FnOnce(&mut EeGfxEffectRecord)) {
    effect_obj::with_record(id, edit).expect("a referenced storm visual");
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

/// A short read still leaves the fields read so far in the staged save.
fn storm_load(state: &mut StormState, link: &mut StormVisual, f: Pf) {
    let mut count: u32 = 0;
    let mut r = f.read_ulong(&mut count);
    if r != 0 {
        return;
    }
    state.path.resize(count as usize, [0, 0]);
    for point in &mut state.path {
        if point_io(point, f, false) != 0 {
            return;
        }
    }
    let mut bounds = state.area.bounds();
    rect_io(&mut bounds, f, false);
    point_io(&mut state.route.start, f, false);
    point_io(&mut state.route.goal, f, false);
    rect_io(&mut bounds, f, false);
    state.area.set(bounds);
    let mut buf = [0u8; 4];
    r = super::cpp_file_read_bytes(f.0, &mut buf) as i64;
    link.archive_handle = u32::from_ne_bytes(buf);
    let k = &mut state.fields;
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
        let archive_handle = with_link(s, |link| link.archive_handle);
        let archived = if source.is_null() { None } else { ee_gfx_manager_find(source, archive_handle) };
        let restored = archived.and_then(|archived| {
            ee_render::gfx::effect_obj::with_record(archived, |record| {
                if !ee_render::gfx::effect_weather::is_weather(record.kind) {
                    return false;
                }
                let center = [record.storm.center_x, record.storm.center_y];
                env.restore_storm(manager, s, center, ee_render::gfx::effect_common::storm_tiles(record));
                true
            })
        });
        if restored != Some(true) {
            with_link(s, |link| link.archive_handle = 0);
        }
    }
}

fn radius(bounds: StormRect) -> f32 {
    (bounds.right.wrapping_sub(bounds.left) / 2).max(bounds.bottom.wrapping_sub(bounds.top) / 2) as f32
}

impl StormVisual {
    fn fallback(&self, state: &StormState) -> ArchivedStorm {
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
    env.active_storm_states()
        .into_iter()
        .filter_map(|(handle, state)| {
            let archive_handle = with_link(handle, |link| link.archive_handle);
            (archive_handle != 0 && manager.visual(archive_handle).is_none())
                .then(|| with_link(handle, |link| link.fallback(&state)))
        })
        .collect()
}

/// Per-storm I/O errors do not change the manager save result.
fn storm_save(state: &mut StormState, handle: u32, f: Pf) {
    let count = state.path.len() as u32;
    if f.write_ulong(count) != 0 {
        return;
    }
    for point in &mut state.path {
        if point_io(point, f, true) != 0 {
            return;
        }
    }
    rect_io(&mut state.area.bounds(), f, true);
    point_io(&mut state.route.start, f, true);
    point_io(&mut state.route.goal, f, true);
    rect_io(&mut state.area.bounds(), f, true);
    let k = state.fields;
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
}

/// Mirror the simulator's new geometry for rendering and the legacy effect
/// archive. No movement decision reads the effect back.
fn publish_move(id: EffectId, state: &StormState) {
    let bounds = state.area.bounds();
    let [x, y] = state.center;
    with_visual(id, |record| {
        ee_render::gfx::effect_common::ee_gfx_storm_new(record, &state.tiles);
        record.storm.center_x = x;
        record.storm.center_y = y;
        record.bounding_radius = radius(bounds);
    });
    let mut t = ee_base::math::types::GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = super::map::world_terrain().z(x as u32, y as u32);
    effect_obj::ee_gfx_effect_set_transformation(id, t);
}

/// EE-SIM --app-sweep's storms (TEST ONLY): the weather on, one storm of each kind, each recorded (STRM phase 0).
pub fn ee_gamecpp_capture_storm_sweep(world: &dyn ee_sim::world::game_hooks::GameWorld, recording: &Recording) {
    let m = super::records::g_fields().mEnvironmentManager as P;
    if !recording.active() || m == 0 {
        return;
    }
    ee_gamecpp_env_set_enabled(m as *mut c_void, true);
    let env = owner(m).expect("live weather manager");
    for kind in [STORM_RAIN, STORM_SNOW, STORM_HURRICANE, STORM_BLIZZARD] {
        let route = StormRoute::choose(world, kind.into(), &env.random);
        let mut state = StormState { fields: st::new_fields(kind), route, ..Default::default() };
        let visited = route.footprint(world, kind.into(), &env.random);
        let graphic = env.graphic_effects().get(if st::is_rain(kind) { EFFECT_RAIN } else { EFFECT_SNOW } as u32);
        let mut link = StormVisual { archive_handle: visited.handle, effect: None };
        // Preserve the original effect creation point before requesting the path.
        link.attach(super::fx_world::create_storm(&visited, graphic), Some(true));
        state.begin(world, visited.tiles);
        state.capture(recording, None);
        link.register(&env, m, state);
    }
}

// ---- the environment manager (p: an EEEnvironmentManager*)

/// The manager's numbers (`EeEnvironmentFields`, ee_sim records.rs: its cast).
pub(super) fn ef<'a>(m: P) -> &'a mut ee_sim::records::EeEnvironmentFields {
    // SAFETY: the live manager's record, used before the next C++ call
    crate::gamecpp::records::env_mut(m)
}

pub(super) fn new_manager(environment: Arc<Environment>) -> P {
    let schedule = StormSchedule::default();
    let fields = EeEnvironmentFields {
        environment,
        mState: schedule.state,
        mNextStep: schedule.next_step,
        mIsEnabled: false,
        mL50: 0,
        mC18: Default::default(),
        mC24: Default::default(),
        mWind: schedule.wind,
        mWindTarget: schedule.target,
        mWindRate: schedule.rate,
        mInterval: schedule.interval,
        mMaxStorms: schedule.max_storms,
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

/// Consume visual changes only after the simulation has advanced the
/// whole manager. Render calls hold no storm state or environment lock.
pub fn ee_gamecpp_env_step(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    manager: *mut c_void,
    time: u32,
    recording: &Recording,
) {
    let m = manager as P;
    let env = owner(m).expect("live weather manager");
    let mut schedule = StormSchedule::from(&*ef(m));
    let changes = env.advance_storms(world, m, time, recording, &mut schedule);
    schedule.publish(ef(m));
    for change in changes {
        let output = change.output;
        let effect = with_link(change.handle, |link| link.effect);
        if let Some(id) = effect {
            if change.moved {
                publish_move(id, &change.state);
            }
            if output.end_effect {
                with_visual(id, |record| record.storm.elapsed = record.storm.duration as f32);
            }
        }
        if output.reset_color {
            ef(m).mC18 = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
        }
        if let (Some(id), Some(intensity)) = (effect, output.intensity) {
            with_visual(id, |record| record.storm.intensity = intensity);
        }
        if change.expired {
            StormVisual::release(change.handle);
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
    clear_storms(&env, m);
    for _ in 0..count {
        let mut state = StormState { fields: st::new_fields(STORM_UNKNOWN), ..Default::default() };
        let mut link = StormVisual::default();
        storm_load(&mut state, &mut link, f);
        link.register(&env, m, state);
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
        let archive_handle = with_link(s, |link| link.archive_handle);
        if archive_handle == 0 {
            env.remove_storm(m, i).cancel(world);
            StormVisual::release(s);
        } else {
            let manager = super::fx_world::current();
            let id = if manager.is_null() { None } else { super::records::ref_of(manager).visual(archive_handle) };
            let state = env.storm_state(m, s).expect("restored storm");
            with_link(s, |link| link.attach(id, state.path.is_empty().then_some(false)));
        }
    }
    0
}

/// `Save`: as `Load`; the first write error.
pub(super) fn save(m: P, f: Pf) -> i32 {
    let env = owner(m).expect("live weather manager");
    let storms = env.storm_handles(m);
    let count = storms.len() as u32;
    let mut r = f.write_ulong(count);
    if r != 0 {
        return r as i32;
    }
    for s in storms {
        let mut state = env.storm_state(m, s).expect("saved storm");
        let archive_handle = with_link(s, |link| link.archive_handle);
        storm_save(&mut state, archive_handle, f);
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
    let m = manager as P;
    let env = owner(m).expect("live weather manager");
    clear_storms(&env, m);
}

fn clear_storms(env: &Environment, manager: P) {
    for (handle, mut state) in env.clear_storms(manager).into_iter().rev() {
        if state.request != 0 {
            state.cancel(crate::sim_world::cell());
        }
        StormVisual::release(handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_without_a_visual_keeps_its_geometry_and_saved_id() {
        let mut state = StormState { fields: st::new_fields(STORM_SNOW), ..Default::default() };
        state.fields.mState = 2;
        state.fields.mIntensity = 0.7;
        state.path = vec![[1, 4], [2, 3]];
        state.tiles = vec![[2, 2], [3, 3]];
        state.center = [2, 2];
        state.area.set(StormRect::at([2, 2]).grown(1, 8));
        let source = StormVisual { effect: None, archive_handle: 27 };
        let file = super::super::persistent::MemFile::new(256, 1);
        let io = Pf(file.handle());
        storm_save(&mut state, source.archive_handle, io);
        let archive = source.fallback(&state);
        super::super::cpp_file_rewind(file.handle());
        let mut loaded = StormState::default();
        let mut link = StormVisual::default();
        storm_load(&mut loaded, &mut link, io);
        let env = Environment::default();
        link.register(&env, 1, loaded);
        let handle = env.storm_handles(1)[0];
        env.restore_storm(1, handle, archive.center, &archive.tiles);
        let loaded = env.storm_state(1, handle).unwrap();
        assert!(with_link(handle, |link| link.effect.is_none()));
        assert_eq!(with_link(handle, |link| link.archive_handle), 27);
        assert_eq!(loaded.path, [[1, 4], [2, 3]]);
        assert_eq!(loaded.area.bounds(), state.area.bounds());
        assert_eq!(loaded.fields.mState, 8);
        let saved = with_link(handle, |link| link.fallback(&loaded));
        assert_eq!(saved.tiles, archive.tiles);
        assert_eq!(saved.center, archive.center);
        assert_eq!(saved.intensity, 0.7);
        clear_storms(&env, 1);
    }

    #[test]
    fn repairing_a_missing_effect_discards_only_the_staged_storm() {
        let world = crate::sim_world::WorldCell::isolated();
        let env = Arc::new(Environment::default());
        let live = new_manager(env.clone());
        let staged = new_manager(env.clone());
        install_manager(live);
        let mut snow = StormState { fields: st::new_fields(STORM_SNOW), ..Default::default() };
        snow.area.set(StormRect::at([6, 9]));
        snow.route.start = [6, 9];
        snow.route.goal = [2, 1];
        StormVisual { archive_handle: 17, effect: None }.register(&env, live, snow);
        let file = super::super::persistent::MemFile::new(512, 1);
        let io = Pf(file.handle());
        assert_eq!(save(live, io), 0);
        super::super::cpp_file_rewind(file.handle());
        assert_eq!(load(staged, io), 0);
        let key = env.storm_handles(staged)[0];
        assert_eq!(env.storm_state(staged, key).unwrap().route.goal, [2, 1]);
        assert_eq!(with_link(key, |link| link.archive_handle), 17);
        restore_geometry(staged, 0);
        assert_eq!(ee_gamecpp_env_repair(&world, staged as *mut c_void), 0);
        assert!(env.storm_handles(staged).is_empty());
        assert!(env.in_snow([6, 9]));
        delete_manager(staged);
        delete_manager(live);
        assert!(!env.in_snow([6, 9]));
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
        assert_eq!(with_link(staged[0], |link| link.archive_handle), 0x1234);
        assert!(with_link(staged[0], |link| link.effect.is_none()));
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
        let snow = StormState { fields: st::new_fields(STORM_SNOW), ..Default::default() };
        StormVisual::default().register(&a, replacement, snow);
        assert!(a.in_snow([0, 0]));
        assert!(!b.in_snow([0, 0]));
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
