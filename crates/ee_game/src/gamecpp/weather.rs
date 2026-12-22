//! Storm presentation and legacy save chunks. The simulation owns each
//! storm's live state, including route requests, bounds and movement.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::sync::Arc;

use ee_sim::app::storm::archive::{load_storms, save_storms, StormRecord};
use ee_sim::app::storm::{self as st, StormSchedule, StormState};
use ee_sim::app::storm::{PendingStorm, StormKind};
use ee_sim::records::EeEnvironmentFields;
use ee_sim::world::environment::{Environment, StormRect};
use ee_sim::world::game_hooks::GameWorld;
use ee_sim::world::game_hooks::SharedWorld;

use super::persistent::Pf;
use super::P;
use ee_base::fs::ResultCode as _;
use ee_render::gfx::effect_obj::{self, EffectLink, EffectRef};
use ee_render::gfx::effect_state::EeGfxEffectRecord;
use ee_render::gfx::effect_storm::ArchivedStorm;
use ee_render::gfx::manager_obj::EeGfxEffectManager;

/// `kGraphicEffectRain`, `kGraphicEffectSnow`.
const EFFECT_RAIN: i64 = 0x54;
const EFFECT_SNOW: i64 = 0xac;

/// The manager holds an opaque key to this game-owned link. A loaded
/// archive number is never treated as a live render arena ID.
#[derive(Default)]
struct StormVisual {
    effect: Option<EffectLink>,
    archive_handle: u32,
}

/// Only keys returned by the simulation for this manager are used here.
/// The adapter releases a link after its last projection or explicit removal.
static LINKS: super::slots::Slots<std::sync::Mutex<StormVisual>> = super::slots::Slots::new();
fn with_link<T>(handle: P, read: impl FnOnce(&mut StormVisual) -> T) -> T {
    let link = LINKS.get(handle).expect("live storm");
    let mut guard = link.lock().unwrap_or_else(|e| e.into_inner());
    read(&mut guard)
}

impl StormVisual {
    fn register(self, _world: &dyn GameWorld, manager: P, state: StormState, sim_world: &mut ee_sim::World) {
        let handle = LINKS.insert(std::sync::Mutex::new(self));
        sim_world.storms.add_state(manager, handle, state);
    }

    fn attach(&mut self, effect: Option<EffectLink>, sustained: Option<bool>, sim_world: &mut ee_sim::World) {
        let Some(link) = effect else { return };
        link.get().reference();
        if let Some(value) = sustained {
            with_visual(link.get(), |record| record.storm.sustained = value);
        }
        if let Some(previous) = self.effect.replace(link) {
            previous.get().release(sim_world);
        }
    }

    fn release(handle: P, sim_world: &mut ee_sim::World) {
        let link = LINKS.take(handle).into_inner().unwrap_or_else(|e| e.into_inner());
        if let Some(effect) = link.effect {
            with_visual(effect.get(), |record| {
                record.storm.sustained = false;
                record.storm.elapsed = record.storm.duration as f32;
            });
            effect.get().release(sim_world);
        }
    }
}

fn with_visual(e: EffectRef<'_>, edit: impl FnOnce(&mut EeGfxEffectRecord)) {
    effect_obj::with_record(e, edit).expect("a referenced storm visual");
}

/// The two save chunks can arrive in either order. Decode the footprint
/// from the last loaded pair before detail filtering can retire the visual.
/// A dangling archive link is still invalid, as in older saves.
pub(super) fn restore_geometry(_world: &dyn GameWorld, manager: P, effects: P, sim_world: &mut ee_sim::World) {
    if manager == 0 {
        return;
    }
    let source = super::fx_world::manager_in(effects);
    for s in sim_world.storms.storm_handles(manager) {
        let archive_handle = with_link(s, |link| link.archive_handle);
        let archived = source.as_ref().and_then(|m| m.visual(archive_handle));
        let footprint = archived.and_then(|archived| {
            ee_render::gfx::effect_obj::with_record(archived.get(), |record| {
                ee_render::gfx::effect_weather::is_weather(record.kind)
                    .then(|| ([record.storm.center_x, record.storm.center_y], record.storm_tiles().to_vec()))
            })
            .flatten()
        });
        if let Some((center, tiles)) = footprint {
            sim_world.storms.restore_storm(manager, s, center, &tiles);
        } else {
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
pub(super) fn missing_storms(
    _world: &dyn GameWorld,
    manager: &EeGfxEffectManager,
    sim_world: &ee_sim::World,
) -> Vec<ArchivedStorm> {
    sim_world
        .storms
        .active_storm_states()
        .into_iter()
        .filter_map(|(handle, state)| {
            let archive_handle = with_link(handle, |link| link.archive_handle);
            (archive_handle != 0 && manager.visual(archive_handle).is_none())
                .then(|| with_link(handle, |link| link.fallback(&state)))
        })
        .collect()
}

/// Mirror the simulator's new geometry for rendering and the legacy effect
/// archive. No movement decision reads the effect back.
fn publish_move(sim_world: &ee_sim::World, e: EffectRef<'_>, state: &StormState) {
    let bounds = state.area.bounds();
    let [x, y] = state.center;
    with_visual(e, |record| {
        record.init_storm(&state.tiles);
        record.storm.center_x = x;
        record.storm.center_y = y;
        record.bounding_radius = radius(bounds);
    });
    let mut t = ee_base::math::types::GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = super::map::terrain_in(sim_world).z(x as u32, y as u32);
    e.set_transformation(t);
}

/// EE-SIM --app-sweep's storms (TEST ONLY): the weather on, one storm of each kind, each recorded (STRM phase 0).
pub fn ee_gamecpp_capture_storm_sweep(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    shared: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let recording = &shared.recording;
    let m = crate::gamecpp::records::world_fields(&sim_world.shared).mEnvironmentManager as P;
    if !recording.active() || m == 0 {
        return;
    }
    set_weather(world, m, true, sim_world);
    let env = owner(m).expect("live weather manager");
    for kind in [StormKind::Rain, StormKind::Snow, StormKind::Hurricane, StormKind::Blizzard] {
        let pending = PendingStorm::prepare(world, kind, sim_world);
        let visited = pending.footprint();
        let graphic = env.graphic_effects().id(if st::is_rain(kind as i32) { EFFECT_RAIN } else { EFFECT_SNOW } as u32);
        let mut link = StormVisual { archive_handle: visited.handle, effect: None };
        // Preserve the original effect creation point before requesting the path.
        link.attach(super::fx_world::create_storm(visited, graphic, sim_world), Some(true), sim_world);
        let state = pending.begin(sim_world);
        state.capture(recording, None);
        link.register(world, m, state, sim_world);
    }
}

// ---- the environment manager (p: an EEEnvironmentManager*)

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
    super::global_objects::store_environment(fields)
}

/// Retain the live manager's owner before any callback can mutate its fields.
pub(crate) fn owner(m: P) -> Option<Arc<Environment>> {
    if m == 0 {
        return None;
    }
    Some(super::records::with_environment(m, |e| Arc::clone(&e.environment)))
}

/// A staged manager contributes no snow until installed.
pub(super) fn install_manager(_world: &dyn GameWorld, manager: P, sim_world: &mut ee_sim::World) {
    if manager != 0 {
        let enabled = crate::gamecpp::records::with_environment(manager, |e| e.mIsEnabled);
        sim_world.storms.install_manager_with_weather(manager, enabled);
    }
}

pub(crate) fn delete_manager(world: &dyn GameWorld, m: P, sim_world: &mut ee_sim::World) {
    if m != 0 {
        clear_storms(world, m, sim_world);
        sim_world.storms.uninstall_manager(m);
        super::global_objects::retire_environment(m);
    }
}

/// Consume visual changes only after the simulation has advanced the
/// whole manager. Render calls hold no storm state or environment lock.
pub(crate) fn publish_storms(update: ee_sim::units::tick_driver::StormUpdate, sim_world: &mut ee_sim::World) {
    let ee_sim::units::tick_driver::StormUpdate { manager: m, schedule, changes } = update;
    crate::gamecpp::records::edit_environment(m, |e| schedule.publish(e));
    for change in changes {
        let output = change.output;
        let effect = with_link(change.handle, |link| link.effect.clone());
        if let Some(effect) = &effect {
            if change.moved {
                publish_move(sim_world, effect.get(), &change.state);
            }
            if output.end_effect {
                with_visual(effect.get(), |record| record.storm.elapsed = record.storm.duration as f32);
            }
        }
        if output.reset_color {
            crate::gamecpp::records::edit_environment(m, |e| {
                e.mC18 = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. }
            });
        }
        if let (Some(effect), Some(intensity)) = (&effect, output.intensity) {
            with_visual(effect.get(), |record| record.storm.intensity = intensity);
        }
        if change.expired {
            StormVisual::release(change.handle, sim_world);
        }
    }
}

/// Load into a staged manager. Geometry may arrive from the effects chunk later.
pub(super) fn load(world: &dyn GameWorld, m: P, f: Pf, sim_world: &mut ee_sim::World) -> i32 {
    let mut file = f.f();
    let storms = match load_storms(&mut file) {
        Ok(storms) => storms,
        Err(error) => return error.code(),
    };
    clear_storms(world, m, sim_world);
    for StormRecord { state, effect } in storms {
        StormVisual { archive_handle: effect, effect: None }.register(world, m, state, sim_world);
    }
    crate::gamecpp::records::edit_environment(m, |e| e.load_weather_fields(&mut file)).code()
}

/// Reconnect visuals when available. Only a broken link in the original
/// archive invalidates the storm, never the local graphics setting.
pub fn ee_gamecpp_env_repair(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    m: P,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let storms = sim_world.storms.storm_states(m);
    for (i, (s, state)) in storms.into_iter().enumerate().rev() {
        let archive_handle = with_link(s, |link| link.archive_handle);
        if archive_handle == 0 {
            sim_world.storms.remove_storm(m, i).cancel(world, sim_world);
            StormVisual::release(s, sim_world);
        } else {
            let visual = super::fx_world::current(sim_world).and_then(|m| m.visual(archive_handle));
            with_link(s, |link| link.attach(visual, state.path.is_empty().then_some(false), sim_world));
        }
    }
    0
}

pub(super) fn save(_world: &dyn GameWorld, m: P, f: Pf, sim_world: &ee_sim::World) -> i32 {
    let mut file = f.f();
    let storms = sim_world.storms.storm_states(m);
    let records =
        storms.into_iter().map(|(s, state)| StormRecord { state, effect: with_link(s, |link| link.archive_handle) });
    save_storms(&mut file, records)
        .and_then(|()| crate::gamecpp::records::with_environment(m, |e| e.save_weather_fields(&mut file)))
        .code()
}

pub(super) fn set_weather(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    manager: P,
    enabled: bool,
    sim_world: &mut ee_sim::World,
) {
    assert_ne!(manager, 0, "live weather manager");
    if let Some(pending) = sim_world.storms.set_weather(enabled) {
        let change = pending.finish(world, sim_world);
        assert_eq!(change.manager, manager);
        project_weather(change, sim_world);
    }
}

pub(crate) fn project_weather(change: ee_sim::world::environment::WeatherProjection, sim_world: &mut ee_sim::World) {
    let environment = crate::gamecpp::records::edit_environment(change.manager, |e| {
        e.mIsEnabled = change.enabled;
        e.environment.clone()
    });
    for handle in change.removed {
        StormVisual::release(handle, sim_world);
    }
    crate::preload_media::effect_batch(&environment, [EFFECT_RAIN, EFFECT_SNOW], change.enabled);
}

/// `DeleteStorms`: every storm released and deleted, the list emptied (and freed: the manager's destructor calls
/// this; a later storm makes a new one).
fn clear_storms(world: &dyn GameWorld, manager: P, sim_world: &mut ee_sim::World) {
    let removed = sim_world.storms.clear_storms(manager);
    for (handle, mut state) in removed.into_iter().rev() {
        if state.request != 0 {
            state.cancel(world, sim_world);
        }
        StormVisual::release(handle, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_without_a_visual_keeps_its_geometry_and_saved_id() {
        let mut state = StormState { fields: st::new_fields(st::STORM_SNOW), ..Default::default() };
        state.fields.mState = 2;
        state.fields.mIntensity = 0.7;
        state.path = vec![[1, 4], [2, 3]];
        state.tiles = vec![[2, 2], [3, 3]];
        state.center = [2, 2];
        state.area.set(StormRect::at([2, 2]).grown(1, 8));
        let source = StormVisual { effect: None, archive_handle: 27 };
        let file = super::super::persistent::MemFile::new(256, 1);
        let io = Pf(file.handle());
        save_storms(&mut io.f(), std::iter::once(StormRecord { state: state.clone(), effect: source.archive_handle }))
            .unwrap();
        let archive = source.fallback(&state);
        super::super::cpp_file_rewind(file.handle());
        let saved = load_storms(&mut io.f()).unwrap().next().unwrap();
        let link = StormVisual { archive_handle: saved.effect, effect: None };
        let loaded = saved.state;
        let cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &cell;
        world.update(|sim_world| link.register(world, 1, loaded, sim_world));
        let handle = world.inspect(|w| w.storms.storm_handles(1)[0]);
        world.update(|w| w.storms.restore_storm(1, handle, archive.center, &archive.tiles));
        let loaded = world.inspect(|w| w.storms.storm_state(1, handle).unwrap());
        assert!(with_link(handle, |link| link.effect.is_none()));
        assert_eq!(with_link(handle, |link| link.archive_handle), 27);
        assert_eq!(loaded.path, [[1, 4], [2, 3]]);
        assert_eq!(loaded.area.bounds(), state.area.bounds());
        assert_eq!(loaded.fields.mState, 8);
        let saved = with_link(handle, |link| link.fallback(&loaded));
        assert_eq!(saved.tiles, archive.tiles);
        assert_eq!(saved.center, archive.center);
        assert_eq!(saved.intensity, 0.7);
        world.update(|sim_world| clear_storms(world, 1, sim_world));
    }

    #[test]
    fn repairing_a_missing_effect_discards_only_the_staged_storm() {
        let cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &cell;
        let env = cell.shared().environment.clone();
        let live = new_manager(env.clone());
        let staged = new_manager(env.clone());
        world.update(|sim_world| install_manager(world, live, sim_world));
        let mut snow = StormState { fields: st::new_fields(st::STORM_SNOW), ..Default::default() };
        snow.area.set(StormRect::at([6, 9]));
        snow.route.start = [6, 9];
        snow.route.goal = [2, 1];
        world.update(|sim_world| {
            StormVisual { archive_handle: 17, effect: None }.register(world, live, snow, sim_world)
        });
        let file = super::super::persistent::MemFile::new(512, 1);
        let io = Pf(file.handle());
        assert_eq!(world.update(|sim_world| save(world, live, io, sim_world)), 0);
        super::super::cpp_file_rewind(file.handle());
        assert_eq!(world.update(|sim_world| load(world, staged, io, sim_world)), 0);
        let key = world.inspect(|w| w.storms.storm_handles(staged))[0];
        assert_eq!(world.inspect(|w| w.storms.storm_state(staged, key)).unwrap().route.goal, [2, 1]);
        assert_eq!(with_link(key, |link| link.archive_handle), 17);
        world.update(|sim_world| restore_geometry(world, staged, 0, sim_world));
        assert_eq!(world.update(|sim_world| ee_gamecpp_env_repair(world, staged, sim_world)), 0);
        assert!(world.inspect(|w| w.storms.storm_handles(staged)).is_empty());
        assert!(world.inspect(|w| w.storms.in_snow([6, 9])));
        world.update(|sim_world| delete_manager(world, staged, sim_world));
        world.update(|sim_world| delete_manager(world, live, sim_world));
        assert!(!world.inspect(|w| w.storms.in_snow([6, 9])));
    }

    #[test]
    fn truncated_weather_releases_staged_storms_without_dereferencing_saved_ids() {
        let cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &cell;
        let env = cell.shared().environment.clone();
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
        assert_ne!(world.update(|sim_world| load(world, manager, data, sim_world)), 0);
        let staged = world.inspect(|w| w.storms.storm_handles(manager));
        assert_eq!(staged.len(), 1);
        assert_eq!(with_link(staged[0], |link| link.archive_handle), 0x1234);
        assert!(with_link(staged[0], |link| link.effect.is_none()));
        world.update(|sim_world| delete_manager(world, manager, sim_world));
        assert!(world.inspect(|w| w.storms.storm_handles(manager)).is_empty());
    }

    #[test]
    fn weather_stays_with_its_owner_during_replacement() {
        assert_eq!(core::mem::offset_of!(EeEnvironmentFields, mState), 0);
        assert!(owner(0).is_none());
        let first_cell = crate::sim_world::WorldCell::isolated();
        let second_cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &first_cell;
        let other: &dyn GameWorld = &second_cell;
        world.update(|sim_world| delete_manager(world, 0, sim_world));
        world.update(|sim_world| install_manager(world, 0, sim_world));
        let a = first_cell.shared().environment.clone();
        let b = second_cell.shared().environment.clone();
        let counts = (Arc::strong_count(&a), Arc::strong_count(&b));
        let first = new_manager(a.clone());
        let replacement = new_manager(a.clone());
        let independent = new_manager(b.clone());
        assert!(Arc::ptr_eq(&owner(first).unwrap(), &a));
        assert!(Arc::ptr_eq(&owner(independent).unwrap(), &b));
        assert_eq!(crate::gamecpp::records::with_environment(first, |e| e.mInterval), 5000);
        assert!(!crate::gamecpp::records::with_environment(first, |e| e.mIsEnabled));
        world.update(|sim_world| install_manager(world, first, sim_world));
        other.update(|sim_world| install_manager(other, independent, sim_world));
        world.update(|sim_world| install_manager(world, replacement, sim_world));
        world.update(|sim_world| delete_manager(world, first, sim_world));
        let snow = StormState { fields: st::new_fields(st::STORM_SNOW), ..Default::default() };
        world.update(|sim_world| StormVisual::default().register(world, replacement, snow, sim_world));
        assert!(world.inspect(|w| w.storms.in_snow([0, 0])));
        assert!(!other.inspect(|w| w.storms.in_snow([0, 0])));
        world.update(|sim_world| delete_manager(world, replacement, sim_world));
        other.update(|sim_world| delete_manager(other, independent, sim_world));
        assert_eq!((Arc::strong_count(&a), Arc::strong_count(&b)), counts);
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
