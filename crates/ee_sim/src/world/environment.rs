//! Simulation-owned weather and calamity state. A load can stage a new
//! environment while the previous one is still live. Only the installed
//! environment contributes storm bounds to unit movement.

use super::game_hooks::GameWorld;
use crate::app::capture::Recording;
use crate::app::storm::archive::StormRecord;
use crate::app::storm::{StormOutput, StormSchedule, StormState, STORM_BLIZZARD, STORM_SNOW};
use crate::astar::storage::AStarRect;
use crate::tech::calamity_record::Calamities;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Debug)]
pub struct Environment {
    pub random: Arc<ee_base::random::RandomStream>,
    /// Weather and calamity actions share area templates and their graphics.
    pub areas: Arc<crate::tech::area_records::AreaRecords>,
    pub calamities: Arc<Calamities>,
    storms: RwLock<Storms>,
}

impl Default for Environment {
    fn default() -> Self {
        let calamities = Arc::new(Calamities::default());
        Self { random: calamities.random.clone(), calamities, storms: Default::default(), areas: Default::default() }
    }
}

#[derive(Debug, Default)]
struct Storms {
    current: usize,
    enabled: bool,
    managers: BTreeMap<usize, Vec<StormEntry>>,
}

#[derive(Debug, Clone)]
struct StormEntry {
    handle: usize,
    state: StormState,
}

/// A detached snapshot for the visual and save adapters. Handles identify
/// the adapter's records and never participate in movement or random draws.
#[derive(Debug)]
pub struct StormProjection {
    pub handle: usize,
    pub moved: bool,
    pub state: StormState,
    pub output: StormOutput,
    pub expired: bool,
}

/// Save files carry bounds independently of the effect's footprint.
#[derive(Debug, Default, Clone)]
pub struct StormArea(StormRect);

impl StormArea {
    pub fn bounds(&self) -> StormRect {
        self.0
    }

    pub fn set(&mut self, bounds: StormRect) {
        self.0 = bounds;
    }
}

/// Presentation work remaining after a session weather transition.
/// Removed visuals are listed newest first, matching storm retirement.
#[derive(Debug, PartialEq, Eq)]
pub struct WeatherProjection {
    pub manager: usize,
    pub enabled: bool,
    pub removed: Vec<usize>,
}

impl Environment {
    pub fn graphic_effects(&self) -> &Arc<super::graphic_effects::GraphicEffects> {
        &self.areas.graphic_effects
    }

    pub fn install_manager(&self, manager: usize) {
        self.install_manager_with_weather(manager, true);
    }

    pub fn install_manager_with_weather(&self, manager: usize, enabled: bool) {
        let mut storms = self.storms.write().unwrap();
        storms.current = manager;
        storms.enabled = enabled;
    }

    /// Scenario weather can re-enable an installed but disabled manager.
    #[cfg(not(test))]
    pub(crate) fn has_manager(&self) -> bool {
        self.storms.read().unwrap().current != 0
    }

    pub fn enabled_manager(&self) -> Option<usize> {
        let storms = self.storms.read().unwrap();
        (storms.current != 0 && storms.enabled).then_some(storms.current)
    }

    /// A staged load may share this environment. Retire only the installed
    /// storms and release the lock before cancelling their path requests.
    pub fn set_weather(&self, owner: &dyn GameWorld, enabled: bool) -> Option<WeatherProjection> {
        let (manager, retired) = {
            let mut storms = self.storms.write().unwrap();
            let manager = storms.current;
            if manager == 0 || storms.enabled == enabled {
                return None;
            }
            storms.enabled = enabled;
            let retired = if enabled { Vec::new() } else { storms.managers.remove(&manager).unwrap_or_default() };
            (manager, retired)
        };
        let removed = retired
            .into_iter()
            .rev()
            .map(|mut storm| {
                storm.state.cancel(owner);
                storm.handle
            })
            .collect();
        Some(WeatherProjection { manager, enabled, removed })
    }

    /// Deleting a staged save or an old manager after replacement must
    /// leave the currently installed manager intact.
    pub fn uninstall_manager(&self, manager: usize) {
        let mut storms = self.storms.write().unwrap();
        if storms.current == manager {
            storms.current = 0;
        }
    }

    pub fn add_state(&self, manager: usize, handle: usize, state: StormState) {
        self.storms.write().unwrap().managers.entry(manager).or_default().push(StormEntry { handle, state });
    }

    /// The snapshot has no ownership of the live route request.
    pub fn storm_state(&self, manager: usize, handle: usize) -> Option<StormState> {
        let storms = self.storms.read().unwrap();
        let storm = storms.managers.get(&manager)?.iter().find(|storm| storm.handle == handle)?;
        Some(storm.state.clone())
    }

    pub fn restore_storm(&self, manager: usize, handle: usize, center: [i32; 2], tiles: &[[i32; 2]]) {
        let mut storms = self.storms.write().unwrap();
        let list = storms.managers.get_mut(&manager).expect("staged environment");
        let storm = list.iter_mut().find(|storm| storm.handle == handle).expect("staged storm");
        storm.state.restore(center, tiles);
    }

    /// Transfer the route request to the caller for cancellation without
    /// holding the manager lock.
    pub fn remove_storm(&self, manager: usize, index: usize) -> StormState {
        let mut storms = self.storms.write().unwrap();
        let list = storms.managers.get_mut(&manager).expect("live environment");
        let storm = list.remove(index);
        if list.is_empty() {
            storms.managers.remove(&manager);
        }
        storm.state
    }

    /// Storms can be disabled without changing which manager is installed.
    pub fn clear_storms(&self, manager: usize) -> Vec<(usize, StormState)> {
        let entries = self.storms.write().unwrap().managers.remove(&manager).unwrap_or_default();
        entries.into_iter().map(|s| (s.handle, s.state)).collect()
    }

    pub fn storm_handles(&self, manager: usize) -> Vec<usize> {
        let storms = self.storms.read().unwrap();
        storms.managers.get(&manager).into_iter().flatten().map(|s| s.handle).collect()
    }

    /// The effect archive belongs to the installed manager, never a
    /// replacement being staged by the loader.
    pub fn active_storm_states(&self) -> Vec<(usize, StormState)> {
        let storms = self.storms.read().unwrap();
        storms.managers.get(&storms.current).into_iter().flatten().map(|s| (s.handle, s.state.clone())).collect()
    }

    pub(crate) fn checkpoint_storms(&self, manager: usize) -> Option<(bool, Vec<StormRecord>)> {
        let storms = self.storms.read().unwrap();
        if manager == 0 || manager != storms.current {
            return None;
        }
        let mut records = Vec::new();
        for entry in storms.managers.get(&manager).into_iter().flatten() {
            records.push(StormRecord { effect: u32::try_from(entry.handle).ok()?, state: entry.state.clone() });
        }
        Some((storms.enabled, records))
    }

    /// Install a complete checkpoint into an empty replay session. Caller
    /// cancels any requests it issued if another manager is already present.
    pub(crate) fn install_checkpoint(
        &self,
        manager: usize,
        enabled: bool,
        records: Vec<StormRecord>,
        handles: &super::effect_store::EffectHandles,
        last: u32,
    ) -> Result<(), Vec<StormRecord>> {
        let mut storms = self.storms.write().unwrap();
        if storms.current != 0 || storms.managers.contains_key(&manager) {
            return Err(records);
        }
        let entries = records.into_iter().map(|r| StormEntry { handle: r.effect as usize, state: r.state }).collect();
        handles.restore_floor(last);
        storms.managers.insert(manager, entries);
        storms.current = manager;
        storms.enabled = enabled;
        Ok(())
    }

    fn publish(&self, manager: usize, index: usize, snapshot: &StormEntry) {
        let mut storms = self.storms.write().unwrap();
        let entry = &mut storms.managers.get_mut(&manager).expect("live environment")[index];
        assert_eq!(entry.handle, snapshot.handle);
        entry.state.clone_from(&snapshot.state);
    }

    /// Step newest first. Publish geometry before a stay/pause random draw,
    /// and commit STRM before cancellation or stepping the next storm. World
    /// access, draw observers and capture can all query the installed snow.
    pub(crate) fn step_storms(
        &self,
        owner: &dyn GameWorld,
        manager: usize,
        time: u32,
        recording: &Recording,
        mut schedule: Option<&mut StormSchedule>,
    ) -> Vec<StormProjection> {
        use crate::app::storm::{StormAction, StormInput};
        use std::ops::ControlFlow::{Break, Continue};
        let start = |index: usize| {
            let mut entry = self.storms.read().unwrap().managers[&manager][index].clone();
            let input = entry.state.prepare_step(time, recording);
            (entry, false, input)
        };
        let mut remaining = self.storms.read().unwrap().managers.get(&manager).map_or(0, Vec::len);
        let mut projections = Vec::with_capacity(remaining);
        let mut resume = None;
        let mut survivors = 0;
        while remaining != 0 || schedule.is_some() {
            // The last storm may have required capture or cancellation, or
            // the sweep may need a rain/wind draw before sampling game speed.
            let drawn = remaining == 0;
            if drawn {
                schedule.as_mut().expect("pending weather schedule").draw(&self.random, survivors);
            }
            // Fold consecutive ready requests, deadlines and retirements
            // into one edit. Stop before each externally visible operation.
            let next = resume.take().or_else(|| remaining.checked_sub(1).map(start));
            let work = match next {
                Some((snapshot, moved, Break(action))) => Some((snapshot, moved, action)),
                mut next => owner.update(|world| {
                    while let Some((mut snapshot, moved, input)) = next {
                        let index = remaining - 1;
                        let action = match input {
                            Break(action) => return Some((snapshot, moved, action)),
                            Continue(input) => snapshot.state.advance_in(world, time, recording, input),
                        };
                        if let StormAction::Complete(output) = action {
                            self.publish(manager, index, &snapshot);
                            let expired = snapshot.state.is_over();
                            if recording.active() || (expired && snapshot.state.request != 0) {
                                return Some((snapshot, moved, StormAction::Complete(output)));
                            }
                            if expired {
                                self.remove_storm(manager, index);
                            }
                            survivors += usize::from(!expired);
                            projections.push(StormProjection {
                                handle: snapshot.handle,
                                moved,
                                state: snapshot.state,
                                output,
                                expired,
                            });
                            remaining -= 1;
                            next = remaining.checked_sub(1).map(start);
                        } else {
                            return Some((snapshot, moved, action));
                        }
                    }
                    if let Some(clock) = schedule.as_mut() {
                        // A preceding output delivery can also change game speed.
                        if (drawn || !world.has_outputs())
                            && clock.finish_in(world, time, (!drawn).then_some(survivors))
                        {
                            schedule = None;
                        }
                    }
                    None
                }),
            };
            let Some((mut snapshot, mut moved, action)) = work else {
                continue;
            };
            let index = remaining - 1;
            let input = match action {
                StormAction::Tile(i) => StormInput::Clip { index: i, at: snapshot.state.candidate(recording, i) },
                StormAction::Draw { moved: changed } => {
                    moved = changed;
                    if moved {
                        self.publish(manager, index, &snapshot);
                    }
                    let moving = snapshot.state.fields.mState == 3;
                    StormInput::Delay { moving, delay: snapshot.state.draw_delay(&self.random) }
                }
                StormAction::Request => {
                    snapshot.state.request_route(owner);
                    StormInput::Requested
                }
                StormAction::Complete(output) => {
                    let StormEntry { handle, mut state } = snapshot;
                    state.capture(recording, Some(time));
                    let expired = state.is_over();
                    if expired {
                        state.cancel(owner);
                        self.remove_storm(manager, index);
                    }
                    survivors += usize::from(!expired);
                    projections.push(StormProjection { handle, moved, state, output, expired });
                    remaining -= 1;
                    continue;
                }
            };
            resume = Some((snapshot, moved, Continue(input)));
        }
        projections
    }

    pub fn advance_storms(
        &self,
        owner: &dyn GameWorld,
        manager: usize,
        time: u32,
        recording: &Recording,
        schedule: &mut StormSchedule,
    ) -> Vec<StormProjection> {
        if self.enabled_manager() != Some(manager) {
            return Vec::new();
        }
        self.step_storms(owner, manager, time, recording, Some(schedule))
    }

    pub fn in_snow(&self, tile: [i32; 2]) -> bool {
        let storms = self.storms.read().unwrap();
        storms.managers.get(&storms.current).is_some_and(|list| {
            list.iter().rev().any(|storm| {
                matches!(storm.state.fields.mType, STORM_SNOW | STORM_BLIZZARD)
                    && storm.state.area.bounds().contains(tile)
            })
        })
    }
}

/// `U2DRectangle<long>` in its member order (bottom, left, right, top).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StormRect {
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
    pub top: i32,
}

impl StormRect {
    /// `Set(point)`
    pub fn at(p: [i32; 2]) -> StormRect {
        StormRect { bottom: p[1], left: p[0], right: p[0], top: p[1] }
    }

    /// the edges out by `by`, clamped to [0, size] (the C++'s `max(x - by, 0)` and `min(x + by, size)`)
    pub fn grown(self, by: i32, size: i32) -> StormRect {
        let lo = |v: i32| if v - by > 0 { v - by } else { 0 };
        let hi = |v: i32| if v + by < size { v + by } else { size };
        StormRect { top: lo(self.top), left: lo(self.left), right: hi(self.right), bottom: hi(self.bottom) }
    }

    /// `Contains(point)`
    pub fn contains(&self, p: [i32; 2]) -> bool {
        p[0] >= self.left && p[0] <= self.right && p[1] >= self.top && p[1] <= self.bottom
    }

    pub fn astar(self) -> AStarRect {
        AStarRect { bottom: self.bottom, left: self.left, right: self.right, top: self.top }
    }
}

#[test]
fn snow_tracks_only_installed_storms_as_they_move_and_load() {
    use crate::app::storm::{new_fields, STORM_HURRICANE, STORM_RAIN};
    let state = |kind| {
        let mut state = StormState { fields: new_fields(kind), ..Default::default() };
        state.area.set(StormRect::at([5, 5]).grown(2, 10));
        state
    };
    let env = Environment::default();
    env.install_manager(1);
    env.add_state(1, 11, state(STORM_RAIN));
    env.add_state(1, 12, state(STORM_HURRICANE));
    let mut staged = state(STORM_BLIZZARD);
    staged.fields.mState = 2;
    env.add_state(2, 21, staged);
    env.restore_storm(2, 21, [1, 1], &[[1, 1]]);
    assert!(!env.in_snow([5, 5]));
    assert_eq!(env.storm_handles(1), [11, 12]);
    env.install_manager(2);
    env.uninstall_manager(1);
    assert!(env.in_snow([5, 5]));
    env.uninstall_manager(2);
    assert!(!env.in_snow([5, 5]));
    env.install_manager(2);
    assert!(env.in_snow([3, 7]));
    assert!(!env.in_snow([2, 7]));
    let mut snapshot = env.active_storm_states().pop().unwrap();
    assert_eq!(snapshot.0, 21);
    assert_eq!(snapshot.1.fields.mState, 8);
    snapshot.1.area.set(StormRect::at([0, 1]));
    assert!(env.in_snow([3, 7]));
    assert!(!env.in_snow([0, 1]));
    env.remove_storm(2, 0);
    assert!(!env.in_snow([3, 7]));
    env.add_state(2, 22, snapshot.1);
    assert!(env.in_snow([0, 1]));
    assert_eq!(env.clear_storms(2).len(), 1);
    assert!(!env.in_snow([0, 1]));
}

#[test]
fn reverse_steps_capture_expired_storms_and_keep_other_managers_untouched() {
    use crate::app::{
        capture::tests::recorded,
        storm::{new_fields, STORM_RAIN},
    };
    use crate::world::game_hooks::TestOwner;

    let owner = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let env = Environment::default();
    let storm = |kind, phase| {
        let mut state = StormState { fields: new_fields(kind), ..Default::default() };
        state.fields.mState = phase;
        state.area.set(StormRect::at([4, 5]));
        state
    };
    env.install_manager(1);
    env.add_state(1, 11, storm(STORM_SNOW, 5));
    env.add_state(1, 12, storm(STORM_RAIN, 2));
    env.add_state(1, 13, storm(STORM_BLIZZARD, 6));
    env.add_state(2, 21, storm(STORM_SNOW, 5));
    assert!(env.in_snow([4, 5]));
    let bytes = recorded(|recording| {
        let results = env.step_storms(&owner, 1, 42, recording, None);
        let ids: Vec<_> = results.iter().map(|row| (row.handle, row.expired)).collect();
        assert_eq!(ids, [(13, true), (12, false), (11, true)]);
        assert!(results[0].output.end_effect);
        assert!(!results[2].output.end_effect);
        assert_eq!(results[1].state.fields.mState, 3);
    });
    let expected = recorded(|recording| {
        for (kind, phase) in [(STORM_BLIZZARD, 6), (STORM_RAIN, 2), (STORM_SNOW, 5)] {
            let mut state = storm(kind, phase);
            assert!(matches!(
                state.advance_in(&mut owner.0.lock().unwrap(), 42, recording, crate::app::storm::StormInput::Start),
                crate::app::storm::StormAction::Complete(_)
            ));
            state.capture(recording, Some(42));
        }
    });
    assert!(!bytes.is_empty());
    assert_eq!(bytes, expected);
    assert!(!env.in_snow([4, 5]));
    assert_eq!(env.storm_handles(1), [12]);
    assert_eq!(env.storm_state(1, 12).unwrap().fields.mState, 3);
    assert_eq!(env.storm_state(2, 21).unwrap().fields.mState, 5);
    env.install_manager(2);
    assert!(env.in_snow([4, 5]));
}

#[test]
fn captured_and_batched_storm_steps_publish_motion_before_resampling_speed() {
    use crate::app::{
        capture::tests::recorded,
        storm::{new_fields, STORM_RAIN},
    };
    use crate::world::game_hooks::TestOwner;
    let run = |recording: &Recording| {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.mSize = 12;
        map.reserve_tiles(144);
        map.reset_grid(144);
        for y in 0..12 {
            for x in 0..12 {
                let (slot, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(slot));
            }
        }
        world.install_map(map);
        world.shared.clock.set_standalone_rate(1, 1.);
        let env = world.shared.environment.clone();
        let owner = Arc::new(TestOwner(std::sync::Mutex::new(world)));
        let mut moving = StormState {
            fields: new_fields(STORM_RAIN),
            center: [2, 2],
            tiles: vec![[2, 2]; 45],
            path: vec![[10, 2]],
            ..Default::default()
        };
        moving.fields.mState = 3;
        moving.route.goal = [10, 2];
        let mut ready = StormState { fields: new_fields(STORM_SNOW), ..Default::default() };
        ready.fields.mState = 2;
        env.install_manager(1);
        env.add_state(1, 1, ready.clone());
        env.add_state(1, 2, moving);
        env.add_state(1, 3, ready);
        env.random.set_seed(6000);
        let probe = owner.clone();
        env.random.set_trace(Some(Arc::new(move |_, _| {
            let world = probe.0.try_lock().expect("release storm world for draw");
            let weather = &world.shared.environment;
            assert_eq!(weather.storm_state(1, 3).unwrap().fields.mState, 3);
            assert_eq!(weather.storm_state(1, 1).unwrap().fields.mState, 2);
            let moving = weather.storm_state(1, 2).unwrap();
            assert_eq!(moving.center, [3, 2]);
            assert_eq!(moving.fields.mNextMoveTime, 0);
            world.shared.clock.set_standalone_rate(3, 1.5);
        })));
        let changes = env.step_storms(owner.as_ref(), 1, 100, recording, None);
        env.random.set_trace(None);
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[1].state.fields.mNextMoveTime, 22600);
        assert!(changes[1].moved);
        assert_eq!(changes[2].state.fields.mState, 3);
        (changes[1].state.tiles.clone(), changes[1].state.fields, env.random.seed())
    };
    let expected = run(&crate::World::new().shared.recording);
    let bytes = recorded(|recording| assert_eq!(run(recording), expected));
    assert!(!bytes.is_empty());
}

#[test]
fn deadline_shares_the_last_edit_until_expiration_opens_a_rain_slot() {
    use crate::app::storm::new_fields;
    use crate::world::game_hooks::TestOwner;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Sweep {
        owner: TestOwner,
        edits: AtomicUsize,
    }
    impl GameWorld for Sweep {
        fn write(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.edits.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, f);
        }
    }

    let world = crate::World::new();
    world.shared.clock.set_standalone_rate(1, 1.);
    let env = world.shared.environment.clone();
    let recording = world.shared.recording.clone();
    let owner = Arc::new(Sweep { owner: TestOwner(std::sync::Mutex::new(world)), edits: AtomicUsize::new(0) });
    env.install_manager(1);
    let mut storm = StormState { fields: new_fields(STORM_SNOW), ..Default::default() };
    storm.fields.mState = 2;
    env.add_state(1, 1, storm);
    env.random.set_seed(17);
    let mut schedule =
        StormSchedule { wind: 2., target: 1., rate: 0.25, max_storms: 1, interval: 100, ..Default::default() };
    let changes = env.advance_storms(owner.as_ref(), 1, 100, &recording, &mut schedule);
    assert!(!changes[0].expired);
    assert_eq!(owner.edits.load(Ordering::Relaxed), 1);
    assert_eq!((env.random.seed(), schedule.wind, schedule.next_step), (17, 1.75, 200));

    let mut storm = env.remove_storm(1, 0);
    storm.fields.mState = 5;
    env.add_state(1, 1, storm);
    let probe = owner.clone();
    env.random.set_trace(Some(Arc::new(move |_, _| {
        let world = probe.owner.0.try_lock().expect("rain observer runs after retirement");
        assert!(world.shared.environment.storm_handles(1).is_empty());
        world.shared.clock.set_standalone_rate(2, 1.5);
    })));
    let changes = env.advance_storms(owner.as_ref(), 1, 200, &recording, &mut schedule);
    env.random.set_trace(None);
    assert!(changes[0].expired);
    assert_eq!((schedule.wind, schedule.next_step), (1.5, 350));
}

#[test]
fn paused_weather_draws_before_the_only_world_edit_and_resamples_the_clock() {
    use crate::world::game_hooks::TestOwner;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        owner: TestOwner,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, f);
        }
    }
    let world = crate::World::new();
    world.shared.clock.set_standalone_rate(1, 1.);
    let env = world.shared.environment.clone();
    let recording = world.shared.recording.clone();
    let owner = Arc::new(Probe { owner: TestOwner(std::sync::Mutex::new(world)), writes: AtomicUsize::new(0) });
    env.install_manager(1);
    let mut storm = StormState { fields: crate::app::storm::new_fields(STORM_SNOW), ..Default::default() };
    storm.fields.mState = 4;
    env.add_state(1, 1, storm);
    env.random.set_seed(17);
    let probe = owner.clone();
    env.random.set_trace(Some(Arc::new(move |_, _| {
        assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
        let world = probe.owner.0.try_lock().unwrap();
        world.shared.clock.set_standalone_rate(2, 1.5);
    })));
    let changes = env.step_storms(owner.as_ref(), 1, 100, &recording, None);
    env.random.set_trace(None);
    let mut expected = ee_base::random::URandom::new(17);
    expected.generate();
    assert_eq!(env.random.seed(), expected.seed);
    assert_eq!(owner.writes.load(Ordering::Relaxed), 1);
    assert_eq!(changes[0].state.fields.mNextMoveTime, 22600);
}
