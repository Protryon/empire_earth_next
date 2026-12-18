//! Simulation-owned weather and calamity state. A load can stage a new
//! environment while the previous one is still live. Only the installed
//! environment contributes storm bounds to unit movement.

use super::game_hooks::GameWorld;
use crate::app::capture::Recording;
use crate::app::storm::archive::StormRecord;
use crate::app::storm::{StormOutput, StormSchedule, StormState, STORM_BLIZZARD, STORM_SNOW};
use crate::astar::storage::AStarRect;
use crate::tech::calamity_record::Calamities;
use ee_base::random::RandomStream;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Default)]
pub struct Environment {
    /// Weather and calamity actions share area templates and their graphics.
    pub areas: Arc<crate::tech::area_records::AreaRecords>,
    pub calamities: Arc<Calamities>,
}

#[derive(Debug, Default)]
pub struct Storms {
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
    pub fn graphics(&self) -> &crate::geom::graphic_store::GraphicLibrary {
        &self.areas.graphics
    }

    pub fn graphic_effects(&self) -> &Arc<super::graphic_effects::GraphicEffects> {
        &self.areas.graphic_effects
    }
}

impl Storms {
    pub fn install_manager(&mut self, manager: usize) {
        self.install_manager_with_weather(manager, true);
    }

    pub fn install_manager_with_weather(&mut self, manager: usize, enabled: bool) {
        self.current = manager;
        self.enabled = enabled;
    }

    /// Scenario weather can re-enable an installed but disabled manager.
    #[cfg(not(test))]
    pub(crate) fn has_manager(&self) -> bool {
        self.current != 0
    }

    pub fn enabled_manager(&self) -> Option<usize> {
        (self.current != 0 && self.enabled).then_some(self.current)
    }
}

/// Pending route cancellations own the retired storms until the caller
/// releases the arena. Their visuals stay alive until cancellation finishes.
#[must_use]
pub struct WeatherChange {
    manager: usize,
    enabled: bool,
    retired: Vec<StormEntry>,
}

impl WeatherChange {
    /// Only route cancellation needs to leave the borrowed scenario phase.
    pub(crate) fn try_project(self) -> Result<WeatherProjection, Self> {
        if self.retired.iter().any(|entry| entry.state.request != 0) {
            return Err(self);
        }
        Ok(self.project())
    }

    fn project(self) -> WeatherProjection {
        let removed = self.retired.into_iter().rev().map(|storm| storm.handle).collect();
        WeatherProjection { manager: self.manager, enabled: self.enabled, removed }
    }

    pub fn finish(mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> WeatherProjection {
        for storm in self.retired.iter_mut().rev() {
            storm.state.cancel(owner, sim_world);
        }
        self.project()
    }
}

impl Storms {
    /// Detach only the active manager's storms. Staged managers retain
    /// their paths and visuals even when the current game disables weather.
    pub fn set_weather(&mut self, enabled: bool) -> Option<WeatherChange> {
        let manager = self.current;
        if manager == 0 || self.enabled == enabled {
            return None;
        }
        self.enabled = enabled;
        let retired = if enabled { Vec::new() } else { self.managers.remove(&manager).unwrap_or_default() };
        Some(WeatherChange { manager, enabled, retired })
    }

    /// Deleting a staged save or an old manager after replacement must
    /// leave the currently installed manager intact.
    pub fn uninstall_manager(&mut self, manager: usize) {
        if self.current == manager {
            self.current = 0;
        }
    }

    pub fn add_state(&mut self, manager: usize, handle: usize, state: StormState) {
        self.managers.entry(manager).or_default().push(StormEntry { handle, state });
    }

    /// The snapshot has no ownership of the live route request.
    pub fn storm_state(&self, manager: usize, handle: usize) -> Option<StormState> {
        let storm = self.managers.get(&manager)?.iter().find(|storm| storm.handle == handle)?;
        Some(storm.state.clone())
    }

    pub fn restore_storm(&mut self, manager: usize, handle: usize, center: [i32; 2], tiles: &[[i32; 2]]) {
        let list = self.managers.get_mut(&manager).expect("staged environment");
        let storm = list.iter_mut().find(|storm| storm.handle == handle).expect("staged storm");
        storm.state.restore(center, tiles);
    }

    /// Transfer the route request to the caller for cancellation without
    /// holding the world borrow.
    pub fn remove_storm(&mut self, manager: usize, index: usize) -> StormState {
        let list = self.managers.get_mut(&manager).expect("live environment");
        let storm = list.remove(index);
        if list.is_empty() {
            self.managers.remove(&manager);
        }
        storm.state
    }

    /// Storms can be disabled without changing which manager is installed.
    pub fn clear_storms(&mut self, manager: usize) -> Vec<(usize, StormState)> {
        let entries = self.managers.remove(&manager).unwrap_or_default();
        entries.into_iter().map(|s| (s.handle, s.state)).collect()
    }

    pub fn storm_handles(&self, manager: usize) -> Vec<usize> {
        self.managers.get(&manager).into_iter().flatten().map(|s| s.handle).collect()
    }

    /// The effect archive belongs to the installed manager, never a
    /// replacement being staged by the loader.
    pub fn active_storm_states(&self) -> Vec<(usize, StormState)> {
        self.storm_states(self.current)
    }

    pub fn storm_states(&self, manager: usize) -> Vec<(usize, StormState)> {
        self.managers.get(&manager).into_iter().flatten().map(|s| (s.handle, s.state.clone())).collect()
    }

    pub(crate) fn checkpoint_storms(&self, manager: usize) -> Option<(bool, Vec<StormRecord>)> {
        if manager == 0 || manager != self.current {
            return None;
        }
        let mut records = Vec::new();
        for entry in self.managers.get(&manager).into_iter().flatten() {
            records.push(StormRecord { effect: u32::try_from(entry.handle).ok()?, state: entry.state.clone() });
        }
        Some((self.enabled, records))
    }

    /// Install a complete checkpoint into an empty replay session. Caller
    /// cancels any requests it issued if another manager is already present.
    pub(crate) fn install_checkpoint(
        &mut self,
        manager: usize,
        enabled: bool,
        records: Vec<StormRecord>,
        handles: &super::effect_store::EffectHandles,
        last: u32,
    ) -> Result<(), Vec<StormRecord>> {
        if self.current != 0 || self.managers.contains_key(&manager) {
            return Err(records);
        }
        let entries = records.into_iter().map(|r| StormEntry { handle: r.effect as usize, state: r.state }).collect();
        handles.restore_floor(last);
        self.managers.insert(manager, entries);
        self.current = manager;
        self.enabled = enabled;
        Ok(())
    }

    fn publish(&mut self, manager: usize, index: usize, snapshot: &StormEntry) {
        let entry = &mut self.managers.get_mut(&manager).expect("live environment")[index];
        assert_eq!(entry.handle, snapshot.handle);
        entry.state.clone_from(&snapshot.state);
    }

    pub fn in_snow(&self, tile: [i32; 2]) -> bool {
        self.managers.get(&self.current).is_some_and(|list| {
            list.iter().rev().any(|storm| {
                matches!(storm.state.fields.mType, STORM_SNOW | STORM_BLIZZARD)
                    && storm.state.area.bounds().contains(tile)
            })
        })
    }
}

impl Storms {
    /// Step newest first. Publish geometry before a stay/pause random draw,
    /// and commit STRM before cancellation or stepping the next storm. World
    /// access, draw observers and capture can all query the installed snow.
    pub(crate) fn step_storms(
        owner: &dyn GameWorld,
        manager: usize,
        time: u32,
        recording: &Recording,
        random: &RandomStream,
        mut schedule: Option<&mut StormSchedule>,
        sim_world: &mut crate::World,
    ) -> Vec<StormProjection> {
        use crate::app::storm::{StormAction, StormInput};
        use std::ops::ControlFlow::{Break, Continue};
        let start = |world: &crate::World, index: usize| {
            let mut entry = world.storms.managers[&manager][index].clone();
            let input = entry.state.prepare_step(time, recording);
            (entry, false, input)
        };
        let mut initial = true;
        let mut remaining = 0;
        let mut resume = None;
        let mut projections = Vec::new();
        let mut survivors = 0;
        let mut retire = false;
        while initial || remaining != 0 || retire || schedule.is_some() {
            // The last storm may have required capture or cancellation, or
            // the sweep may need a rain/wind draw before sampling game speed.
            let drawn = !initial && remaining == 0 && !retire;
            if drawn {
                schedule.as_mut().expect("pending weather schedule").draw(random, survivors, sim_world);
            }
            // Fold consecutive ready requests, deadlines and retirements
            // into one edit. Stop before each externally visible operation.
            let work = sim_world.prepare_update(|world| {
                // Admit the installed manager and prepare the first action under
                // the same borrow. A draw, tile observation or route request
                // must leave pending output untouched until the first edit.
                let next = if initial {
                    initial = false;
                    debug_assert!(std::ptr::eq(random, world.shared.random.as_ref()));
                    if schedule.is_some() && world.storms.enabled_manager() != Some(manager) {
                        schedule = None;
                        return Break(None);
                    }
                    remaining = world.storms.managers.get(&manager).map_or(0, Vec::len);
                    let Some(index) = remaining.checked_sub(1) else { return Break(None) };
                    projections.reserve(remaining);
                    match start(world, index) {
                        (snapshot, moved, Break(action)) => return Break(Some((snapshot, moved, action))),
                        ready => Some(ready),
                    }
                } else {
                    resume.take()
                };
                Continue(|world: &mut crate::World| {
                    // The just-cancelled storm is still at the old index.
                    // Retire it before reading the next entry or rolling for rain.
                    if retire {
                        world.storms.remove_storm(manager, remaining);
                        retire = false;
                    }
                    let mut next = next.or_else(|| remaining.checked_sub(1).map(|index| start(world, index)));
                    while let Some((mut snapshot, moved, input)) = next {
                        let index = remaining - 1;
                        let action = match input {
                            Break(action) => return Some((snapshot, moved, action)),
                            Continue(input) => snapshot.state.advance_in(world, time, recording, input),
                        };
                        if let StormAction::Complete(output) = action {
                            world.storms.publish(manager, index, &snapshot);
                            let expired = snapshot.state.is_over();
                            if recording.active() || (expired && snapshot.state.request != 0) {
                                return Some((snapshot, moved, StormAction::Complete(output)));
                            }
                            if expired {
                                world.storms.remove_storm(manager, index);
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
                            next = remaining.checked_sub(1).map(|index| start(world, index));
                        } else {
                            if matches!(action, StormAction::Draw { moved: true }) {
                                world.storms.publish(manager, index, &snapshot);
                            }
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
                })
            });
            let Some((mut snapshot, mut moved, action)) = work else {
                continue;
            };
            let input = match action {
                StormAction::Tile(i) => StormInput::Clip { index: i, at: snapshot.state.candidate(recording, i) },
                StormAction::Draw { moved: changed } => {
                    moved = changed;
                    let moving = snapshot.state.fields.mState == 3;
                    StormInput::Delay { moving, delay: snapshot.state.draw_delay(random, sim_world) }
                }
                StormAction::Request => {
                    snapshot.state.request_route(owner, sim_world);
                    StormInput::Requested
                }
                StormAction::Complete(output) => {
                    let StormEntry { handle, mut state } = snapshot;
                    state.capture(recording, Some(time));
                    let expired = state.is_over();
                    if expired {
                        state.cancel(owner, sim_world);
                        retire = true;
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
        owner: &dyn GameWorld,
        manager: usize,
        time: u32,
        recording: &Recording,
        random: &RandomStream,
        schedule: &mut StormSchedule,
        sim_world: &mut crate::World,
    ) -> Vec<StormProjection> {
        Self::step_storms(owner, manager, time, recording, random, Some(schedule), sim_world)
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
fn resetting_the_match_discards_staged_weather_and_pending_routes() {
    let mut world = crate::World::new();
    world.storms.install_manager(1);
    for manager in [1, 2] {
        let request = crate::astar::request::from_record_in(&mut world, Default::default());
        world.storms.add_state(manager, 11, StormState { request, ..Default::default() });
    }
    let change = world.storms.set_weather(false).unwrap();
    assert!(change.try_project().is_err());
    world.storms.install_manager(2);
    world.clear();
    assert!(world.path_requests.is_empty());
    assert_eq!(world.storms.enabled_manager(), None);
    for manager in [1, 2] {
        world.storms.install_manager(manager);
        assert!(world.storms.storm_handles(manager).is_empty());
        world.storms.add_state(manager, 11, StormState::default());
        let change = world.storms.set_weather(false).unwrap();
        assert_eq!(change.try_project().ok().unwrap().removed, [11]);
    }
}

#[test]
fn shared_assets_do_not_share_installed_or_staged_storms() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::TestOwner;
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    second.shared = first.shared.clone();
    for (world, handle) in [(&mut first, 11), (&mut second, 22)] {
        world.storms.install_manager(1);
        world.storms.add_state(1, handle, StormState::default());
        world.storms.add_state(2, handle + 1, StormState::default());
    }
    let pending = first.storms.set_weather(false).unwrap();
    let owner = TestOwner(std::sync::Mutex::new(first));
    let retired = pending.finish(&owner, sim_world);
    assert_eq!(retired.removed, [11]);
    let first = owner.0.lock().unwrap();
    assert_eq!(first.storms.enabled_manager(), None);
    assert_eq!(first.storms.storm_handles(2), [12]);
    assert_eq!(second.storms.enabled_manager(), Some(1));
    assert_eq!(second.storms.storm_handles(1), [22]);
    assert_eq!(second.storms.storm_handles(2), [23]);
}

#[test]
fn snow_tracks_only_installed_storms_as_they_move_and_load() {
    use crate::app::storm::{new_fields, STORM_HURRICANE, STORM_RAIN};
    let state = |kind| {
        let mut state = StormState { fields: new_fields(kind), ..Default::default() };
        state.area.set(StormRect::at([5, 5]).grown(2, 10));
        state
    };
    let mut env = Storms::default();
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

    let mut world = crate::World::new();
    let env = &mut world.storms;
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
    let shared = world.shared.clone();
    let owner = TestOwner(std::sync::Mutex::new(world));
    let bytes = recorded(|recording| {
        let results = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| Storms::step_storms(&owner, 1, 42, recording, &shared.random, None, sim_world));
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
    let env = &mut owner.0.lock().unwrap().storms;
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
        world.set_standalone_rate(1, 1.);
        let random = world.shared.random.clone();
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
        world.storms.install_manager(1);
        world.storms.add_state(1, 1, ready.clone());
        world.storms.add_state(1, 2, moving);
        world.storms.add_state(1, 3, ready);
        let owner = Arc::new(TestOwner(std::sync::Mutex::new(world)));
        random.set_seed(6000);
        random.set_trace_in(move |_, _, world: &mut crate::World| {
            let weather = &world.storms;
            assert_eq!(weather.storm_state(1, 3).unwrap().fields.mState, 3);
            assert_eq!(weather.storm_state(1, 1).unwrap().fields.mState, 2);
            let moving = weather.storm_state(1, 2).unwrap();
            assert_eq!(moving.center, [3, 2]);
            assert_eq!(moving.fields.mNextMoveTime, 0);
            world.set_standalone_rate(3, 1.5);
        });
        let changes = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| Storms::step_storms(owner.as_ref(), 1, 100, recording, &random, None, sim_world));
        random.set_trace(None);
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[1].state.fields.mNextMoveTime, 22600);
        assert!(changes[1].moved);
        assert_eq!(changes[2].state.fields.mState, 3);
        (changes[1].state.tiles.clone(), changes[1].state.fields, random.seed())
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

    let mut world = crate::World::new();
    world.set_standalone_rate(1, 1.);
    let random = world.shared.random.clone();
    let recording = world.shared.recording.clone();
    world.storms.install_manager(1);
    let mut storm = StormState { fields: new_fields(STORM_SNOW), ..Default::default() };
    storm.fields.mState = 2;
    world.storms.add_state(1, 1, storm);
    let owner = Arc::new(Sweep { owner: TestOwner(std::sync::Mutex::new(world)), edits: AtomicUsize::new(0) });
    random.set_seed(17);
    let mut schedule =
        StormSchedule { wind: 2., target: 1., rate: 0.25, max_storms: 1, interval: 100, ..Default::default() };
    let changes = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        Storms::advance_storms(owner.as_ref(), 1, 100, &recording, &random, &mut schedule, sim_world)
    });
    assert!(!changes[0].expired);
    assert_eq!(owner.edits.load(Ordering::Relaxed), 1);
    assert_eq!((random.seed(), schedule.wind, schedule.next_step), (17, 1.75, 200));

    {
        let mut world = owner.owner.0.lock().unwrap();
        let mut storm = world.storms.remove_storm(1, 0);
        storm.fields.mState = 5;
        world.storms.add_state(1, 1, storm);
    }
    random.set_trace_in(move |_, _, world: &mut crate::World| {
        assert!(world.storms.storm_handles(1).is_empty());
        world.set_standalone_rate(2, 1.5);
    });
    let changes = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        Storms::advance_storms(owner.as_ref(), 1, 200, &recording, &random, &mut schedule, sim_world)
    });
    assert!(changes[0].expired);
    assert_eq!((schedule.wind, schedule.next_step), (1.5, 350));

    // With a writer, retirement waits for STRM. It must still precede
    // the rain probe, even if the final storm was the only one.
    let mut expired = changes.into_iter().next().unwrap().state;
    expired.fields.mState = 5;
    owner.owner.0.lock().unwrap().storms.add_state(1, 2, expired);
    random.set_seed(17);
    let bytes = crate::app::capture::tests::recorded(|capture| {
        let changes = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            Storms::advance_storms(owner.as_ref(), 1, 350, capture, &random, &mut schedule, sim_world)
        });
        assert_eq!(changes.len(), 1);
        assert!(changes[0].expired);
    });
    random.set_trace(None);
    assert!(!bytes.is_empty());
    assert_eq!((schedule.wind, schedule.next_step), (1.25, 500));
}

#[test]
fn paused_weather_draws_before_pending_outputs_are_delivered_and_resamples_the_clock() {
    use crate::world::game_hooks::{Access, OutputBatch, OutputSink, WorldStore};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        deliveries: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected { store: &self.store, sink: self }
        }
    }
    impl OutputSink for Probe {
        fn deliver(&self, batch: OutputBatch<'_>) {
            assert_eq!(batch.into_records().len(), 1);
            self.deliveries.fetch_add(1, Ordering::Relaxed);
        }
    }
    let mut world = crate::World::new();
    // A staged environment may share the live catalog, never its draw stream.
    let other = crate::World::new();
    world.shared = Arc::new(super::game_hooks::SharedWorld {
        environment: other.shared.environment.clone(),
        ..Default::default()
    });
    other.shared.random.set_seed(123);
    world.set_standalone_rate(1, 1.);
    let random = world.shared.random.clone();
    let recording = world.shared.recording.clone();
    world.storms.install_manager(1);
    let mut storm = StormState { fields: crate::app::storm::new_fields(STORM_SNOW), ..Default::default() };
    storm.fields.mState = 4;
    world.storms.add_state(1, 1, storm);
    world.improvement_rejected(vec![1]);
    let owner = Arc::new(Probe { store: WorldStore::new(world), deliveries: AtomicUsize::new(0) });
    random.set_seed(17);
    let probe = owner.clone();
    random.set_trace_in(move |_, _, world: &mut crate::World| {
        assert_eq!(probe.deliveries.load(Ordering::Relaxed), 0);
        {
            let world = &mut *world;
            world.set_standalone_rate(2, 1.5)
        };
    });
    let changes = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| Storms::step_storms(owner.as_ref(), 1, 100, &recording, &random, None, sim_world));
    random.set_trace(None);
    let mut expected = ee_base::random::URandom::new(17);
    expected.generate();
    assert_eq!(random.seed(), expected.seed);
    assert_eq!(other.shared.random.seed(), 123);
    assert_eq!(owner.deliveries.load(Ordering::Relaxed), 1);
    assert_eq!(changes[0].state.fields.mNextMoveTime, 22600);
}
