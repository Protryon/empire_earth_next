//! Storm presentation and legacy save chunks. The simulation owns each
//! storm's live state, including route requests, bounds and movement.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::sync::Arc;

use ee_sim::app::storm::archive::{load_storms, save_storms, StormRecord};
use ee_sim::app::storm::{PendingStorm, StormKind, StormVisual};
use ee_sim::app::storm::{StormSchedule, StormState};
use ee_sim::game_ids::EEGraphicEffectID;
use ee_sim::ids::EnvironmentHandle;
use ee_sim::records::EeEnvironmentFields;
use ee_sim::world::environment::{Environment, StormRect};
use ee_sim::world::game_hooks::GameWorld;
use ee_sim::world::game_hooks::SharedWorld;

use ee_base::fs::{self, GameFile};
use ee_render::gfx::effect_obj::{self, EffectLink, EffectRef};
use ee_render::gfx::effect_state::EffectState;
use ee_render::gfx::effect_storm::ArchivedStorm;
use ee_render::gfx::effect_storm::EeGfxEffectStorm;
use ee_render::gfx::manager_obj::EeGfxEffectManager;

/// The effect that shows a storm.
fn storm_effect(rain: bool) -> EEGraphicEffectID {
    if rain {
        EEGraphicEffectID::kGraphicEffectRain
    } else {
        EEGraphicEffectID::kGraphicEffectSnow
    }
}

/// A storm's effect, referenced while the storm has it.
struct StormEffect(EffectLink);

impl std::fmt::Debug for StormEffect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("StormEffect").field(&self.0.get().id()).finish()
    }
}

/// `sustained`: whether the effect lasts until its storm ends it (`None`: as its record says).
fn visual(effect: Option<EffectLink>, sustained: Option<bool>) -> Option<Arc<dyn StormVisual>> {
    let link = effect?;
    link.get().reference();
    if let Some(value) = sustained {
        with_visual(link.get(), |storm| storm.sustained = value);
    }
    Some(Arc::new(StormEffect(link)))
}

impl StormVisual for StormEffect {
    fn moved(&self, state: &StormState, world: &ee_sim::World) {
        publish_move(world, self.0.get(), state);
    }
    fn set_intensity(&self, intensity: f32) {
        with_visual(self.0.get(), |storm| storm.intensity = intensity);
    }
    fn end(&self) {
        with_visual(self.0.get(), |storm| storm.elapsed = storm.duration as f32);
    }
    fn release(&self, world: &mut ee_sim::World) {
        with_visual(self.0.get(), |storm| storm.sustained = false);
        self.end();
        self.0.get().release(world);
    }
}

fn with_visual(e: EffectRef<'_>, edit: impl FnOnce(&mut EeGfxEffectStorm)) {
    effect_obj::with_record(e, |record| {
        if let EffectState::Storm(storm) = &mut record.own {
            edit(storm)
        }
    })
    .expect("a referenced storm visual");
}

/// The two save chunks can arrive in either order. Decode the footprint
/// from the last loaded pair before detail filtering can retire the visual.
/// A dangling archive link is still invalid, as in older saves.
pub(super) fn restore_geometry(
    owner: &crate::sim_world::WorldCell,
    manager: EnvironmentHandle,
    effects: Option<ee_sim::ids::EffectManagerHandle>,
    sim_world: &mut ee_sim::World,
) {
    let source = effects.and_then(|effects| super::fx_world::manager(owner, effects));
    for storm in sim_world.storms.storms_mut(manager) {
        let archived = source.as_ref().and_then(|m| m.visual(storm.handle as u32));
        let footprint = archived.and_then(|archived| {
            ee_render::gfx::effect_obj::with_record(archived.get(), |record| match &record.own {
                EffectState::Storm(storm) => Some(([storm.center_x, storm.center_y], storm.tiles().to_vec())),
                _ => None,
            })
            .flatten()
        });
        if let Some((center, tiles)) = footprint {
            storm.state.restore(center, &tiles);
        } else {
            storm.handle = 0;
        }
    }
}

fn radius(bounds: StormRect) -> f32 {
    (bounds.right.wrapping_sub(bounds.left) / 2).max(bounds.bottom.wrapping_sub(bounds.top) / 2) as f32
}

fn fallback(handle: u32, state: &StormState) -> ArchivedStorm {
    let rain = state.fields.kind.is_some_and(StormKind::is_rain);
    ArchivedStorm {
        handle,
        rain,
        graphic_id: storm_effect(rain) as i32,
        tiles: state.tiles.clone(),
        center: state.center,
        radius: radius(state.area.bounds()),
        intensity: state.fields.intensity,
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
            let handle = handle as u32;
            (handle != 0 && manager.visual(handle).is_none()).then(|| fallback(handle, &state))
        })
        .collect()
}

/// Mirror the simulator's new geometry for rendering and the legacy effect
/// archive. No movement decision reads the effect back.
fn publish_move(sim_world: &ee_sim::World, e: EffectRef<'_>, state: &StormState) {
    let bounds = state.area.bounds();
    let [x, y] = state.center;
    with_visual(e, |storm| {
        storm.set_tiles(&state.tiles);
        (storm.center_x, storm.center_y) = (x, y);
    });
    effect_obj::with_record(e, |record| record.base.bounding_radius = radius(bounds));
    let mut t = ee_base::math::types::GeTransformation::IDENTITY;
    t.m[0][3] = x as f32;
    t.m[1][3] = y as f32;
    t.m[2][3] = super::map::terrain_in(sim_world).z(x as u32, y as u32);
    e.set_transformation(t);
}

/// EE-SIM --app-sweep's storms (TEST ONLY): the weather on, one storm of each kind, each recorded (STRM phase 0).
pub(crate) fn capture_storm_sweep(
    world: &crate::sim_world::WorldCell,
    shared: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let recording = &shared.recording;
    let Some(m) = sim_world.world_record.environment_manager.filter(|_| recording.active()) else { return };
    set_weather(world, m, true, sim_world);
    let env = owner(m, sim_world).expect("live weather manager");
    for kind in [StormKind::Rain, StormKind::Snow, StormKind::Hurricane, StormKind::Blizzard] {
        let pending = PendingStorm::prepare(world, kind, sim_world);
        let visited = pending.footprint();
        let handle = visited.handle as usize;
        let graphic = env.graphic_effects().id(storm_effect(kind.is_rain()) as u32);
        // Preserve the original effect creation point before requesting the path.
        let effect = visual(super::fx_world::create_storm(world, visited, graphic, sim_world), Some(true));
        let state = StormState { visual: effect, ..pending.begin(sim_world) };
        state.capture(recording, None);
        sim_world.storms.add_state(m, handle, state);
    }
}

// ---- the environment manager

pub(super) fn new_manager(environment: Arc<Environment>, sim_world: &mut ee_sim::World) -> EnvironmentHandle {
    let schedule = StormSchedule::default();
    let fields = EeEnvironmentFields {
        environment,
        state: schedule.state,
        next_step: schedule.next_step,
        is_enabled: false,
        l50: 0,
        c18: Default::default(),
        c24: Default::default(),
        wind: schedule.wind,
        wind_target: schedule.target,
        wind_rate: schedule.rate,
        interval: schedule.interval,
        max_storms: schedule.max_storms,
        f40: 0.25,
        f44: 0.75,
    };
    sim_world.environments.insert(fields)
}

/// The environment of the manager `m`, if there is one.
pub(crate) fn owner(m: EnvironmentHandle, sim_world: &ee_sim::World) -> Option<Arc<Environment>> {
    Some(Arc::clone(&sim_world.environments.get(m)?.environment))
}

/// The record of the live manager `m`.
fn record(m: EnvironmentHandle, sim_world: &mut ee_sim::World) -> &mut EeEnvironmentFields {
    sim_world.environments.get_mut(m).expect("live weather")
}

/// A staged manager contributes no snow until installed.
pub(super) fn install_manager(_world: &dyn GameWorld, manager: EnvironmentHandle, sim_world: &mut ee_sim::World) {
    let enabled = record(manager, sim_world).is_enabled;
    sim_world.storms.install_manager_with_weather(manager, enabled);
}

pub(crate) fn delete_manager(world: &dyn GameWorld, m: EnvironmentHandle, sim_world: &mut ee_sim::World) {
    clear_storms(world, m, sim_world);
    sim_world.storms.uninstall_manager(m);
    sim_world.environments.remove(m);
}

/// Consume visual changes only after the simulation has advanced the
/// whole manager. Render calls hold no storm state or environment lock.
pub(crate) fn publish_storms(update: ee_sim::units::tick_driver::StormUpdate, sim_world: &mut ee_sim::World) {
    let ee_sim::units::tick_driver::StormUpdate { manager: m, schedule, changes } = update;
    schedule.publish(record(m, sim_world));
    for change in changes {
        let output = change.output;
        let effect = &change.state.visual;
        if let Some(effect) = effect {
            if change.moved {
                effect.moved(&change.state, sim_world);
            }
            if output.end_effect {
                effect.end();
            }
        }
        if output.reset_color {
            record(m, sim_world).c18 = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
        }
        if let (Some(effect), Some(intensity)) = (effect, output.intensity) {
            effect.set_intensity(intensity);
        }
        if let (Some(effect), true) = (effect, change.expired) {
            effect.release(sim_world);
        }
    }
}

/// Load into a staged manager. Geometry may arrive from the effects chunk later.
pub(super) fn load(
    world: &dyn GameWorld,
    m: EnvironmentHandle,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let storms = load_storms(file)?;
    clear_storms(world, m, sim_world);
    for StormRecord { state, effect } in storms {
        sim_world.storms.add_state(m, effect as usize, state);
    }
    record(m, sim_world).load_weather_fields(file)
}

/// Reconnect visuals when available. Only a broken link in the original
/// archive invalidates the storm, never the local graphics setting.
pub(crate) fn env_repair(
    world: &crate::sim_world::WorldCell,
    m: EnvironmentHandle,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let storms = sim_world.storms.storm_states(m);
    for (i, (handle, state)) in storms.into_iter().enumerate().rev() {
        if handle == 0 {
            let mut removed = sim_world.storms.remove_storm(m, i);
            removed.cancel(world, sim_world);
            release(removed, sim_world);
        } else if state.visual.is_none() {
            let effect = super::fx_world::current(world, sim_world).and_then(|m| m.visual(handle as u32));
            let effect = visual(effect, state.path.is_empty().then_some(false));
            sim_world.storms.storms_mut(m)[i].state.visual = effect;
        }
    }
    0
}

pub(super) fn save(
    _world: &dyn GameWorld,
    m: EnvironmentHandle,
    file: &mut GameFile,
    sim_world: &ee_sim::World,
) -> fs::Result<()> {
    let storms = sim_world.storms.storm_states(m);
    let records = storms.into_iter().map(|(handle, state)| StormRecord { state, effect: handle as u32 });
    save_storms(file, records)
        .and_then(|()| sim_world.environments.get(m).expect("live weather").save_weather_fields(file))
}

pub(super) fn set_weather(
    world: &dyn ee_sim::world::game_hooks::GameWorld,
    manager: EnvironmentHandle,
    enabled: bool,
    sim_world: &mut ee_sim::World,
) {
    if let Some(pending) = sim_world.storms.set_weather(enabled) {
        let change = pending.finish(world, sim_world);
        assert_eq!(change.manager, manager);
        project_weather(change, sim_world);
    }
}

pub(crate) fn project_weather(change: ee_sim::world::environment::WeatherProjection, sim_world: &mut ee_sim::World) {
    record(change.manager, sim_world).is_enabled = change.enabled;
    for visual in change.visuals {
        visual.release(sim_world);
    }
}

/// `DeleteStorms`: every storm released and deleted, the list emptied (and freed: the manager's destructor calls
/// this; a later storm makes a new one).
fn clear_storms(world: &dyn GameWorld, manager: EnvironmentHandle, sim_world: &mut ee_sim::World) {
    let removed = sim_world.storms.clear_storms(manager);
    for (_, mut state) in removed.into_iter().rev() {
        state.cancel(world, sim_world);
        release(state, sim_world);
    }
}

/// A removed storm's effect ends with it.
fn release(storm: StormState, sim_world: &mut ee_sim::World) {
    if let Some(visual) = storm.visual {
        visual.release(sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::fs::FsWrite as _;
    use ee_sim::app::storm::new_fields;

    #[test]
    fn a_storm_without_a_visual_keeps_its_geometry_and_saved_id() {
        let mut state = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
        state.fields.state = 2;
        state.fields.intensity = 0.7;
        state.path = vec![[1, 4], [2, 3]];
        state.tiles = vec![[2, 2], [3, 3]];
        state.center = [2, 2];
        state.area.set(StormRect::at([2, 2]).grown(1, 8));
        let mut file = super::super::persistent::MemFile::new(256, 1);
        save_storms(file.file(), std::iter::once(StormRecord { state: state.clone(), effect: 27 })).unwrap();
        let archive = fallback(27, &state);
        let _ = file.file().as_file_mut().set_position(0, 0, false);
        let saved = load_storms(file.file()).unwrap().next().unwrap();
        let cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &cell;
        let manager = world.update(|w| new_manager(cell.shared().environment.clone(), w));
        world.update(|w| w.storms.add_state(manager, saved.effect as usize, saved.state));
        world.update(|w| w.storms.storms_mut(manager)[0].state.restore(archive.center, &archive.tiles));
        let loaded = world.inspect(|w| w.storms.storm_state(manager, 27).unwrap());
        assert!(loaded.visual.is_none());
        assert_eq!(loaded.path, [[1, 4], [2, 3]]);
        assert_eq!(loaded.area.bounds(), state.area.bounds());
        assert_eq!(loaded.fields.state, 8);
        let saved = fallback(27, &loaded);
        assert_eq!(saved.tiles, archive.tiles);
        assert_eq!(saved.center, archive.center);
        assert_eq!(saved.intensity, 0.7);
        world.update(|sim_world| clear_storms(world, manager, sim_world));
    }

    #[test]
    fn repairing_a_missing_effect_discards_only_the_staged_storm() {
        let cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &cell;
        let env = cell.shared().environment.clone();
        let live = world.update(|sim_world| new_manager(env.clone(), sim_world));
        let staged = world.update(|sim_world| new_manager(env.clone(), sim_world));
        world.update(|sim_world| install_manager(world, live, sim_world));
        let mut snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
        snow.area.set(StormRect::at([6, 9]));
        snow.route.start = [6, 9];
        snow.route.goal = [2, 1];
        world.update(|sim_world| sim_world.storms.add_state(live, 17, snow));
        let mut file = super::super::persistent::MemFile::new(512, 1);
        assert_eq!(world.update(|sim_world| save(world, live, file.file(), sim_world)), Ok(()));
        let _ = file.file().as_file_mut().set_position(0, 0, false);
        assert_eq!(world.update(|sim_world| load(world, staged, file.file(), sim_world)), Ok(()));
        let key = world.inspect(|w| w.storms.storm_handles(staged))[0];
        assert_eq!(world.inspect(|w| w.storms.storm_state(staged, key)).unwrap().route.goal, [2, 1]);
        assert_eq!(key, 17);
        world.update(|sim_world| restore_geometry(&cell, staged, None, sim_world));
        assert_eq!(world.update(|sim_world| env_repair(&cell, staged, sim_world)), 0);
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
        let manager = world.update(|sim_world| new_manager(env.clone(), sim_world));
        let mut file = super::super::persistent::MemFile::new(128, 1);
        let data = file.file();
        assert_eq!(data.write_u32(1), Ok(()));
        // Empty route, two rectangles and the start/goal tile coordinates.
        for _ in 0..13 {
            assert_eq!(data.write_u32(0), Ok(()));
        }
        assert_eq!(data.write_u32(0x1234), Ok(()));
        let _ = file.file().as_file_mut().set_position(0, 0, false);
        assert_eq!(world.update(|sim_world| load(world, manager, file.file(), sim_world)), Err(fs::Error::EndOfFile));
        let staged = world.inspect(|w| w.storms.storm_handles(manager));
        assert_eq!(staged.len(), 1);
        assert_eq!(staged[0], 0x1234);
        assert!(world.inspect(|w| w.storms.storm_state(manager, staged[0])).unwrap().visual.is_none());
        world.update(|sim_world| delete_manager(world, manager, sim_world));
        assert!(world.inspect(|w| w.storms.storm_handles(manager)).is_empty());
    }

    #[test]
    fn weather_stays_with_its_owner_during_replacement() {
        assert_eq!(core::mem::offset_of!(EeEnvironmentFields, state), 0);
        let first_cell = crate::sim_world::WorldCell::isolated();
        let second_cell = crate::sim_world::WorldCell::isolated();
        let world: &dyn GameWorld = &first_cell;
        let other: &dyn GameWorld = &second_cell;
        let a = first_cell.shared().environment.clone();
        let b = second_cell.shared().environment.clone();
        let counts = (Arc::strong_count(&a), Arc::strong_count(&b));
        let first = world.update(|sim_world| new_manager(a.clone(), sim_world));
        let replacement = world.update(|sim_world| new_manager(a.clone(), sim_world));
        let independent = other.update(|sim_world| new_manager(b.clone(), sim_world));
        assert!(world.inspect(|w| Arc::ptr_eq(&owner(first, w).unwrap(), &a)));
        assert!(other.inspect(|w| Arc::ptr_eq(&owner(independent, w).unwrap(), &b)));
        world.update(|w| assert_eq!((record(first, w).interval, record(first, w).is_enabled), (5000, false)));
        world.update(|sim_world| install_manager(world, first, sim_world));
        other.update(|sim_world| install_manager(other, independent, sim_world));
        world.update(|sim_world| install_manager(world, replacement, sim_world));
        world.update(|sim_world| delete_manager(world, first, sim_world));
        let snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
        world.update(|sim_world| sim_world.storms.add_state(replacement, 0, snow));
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
