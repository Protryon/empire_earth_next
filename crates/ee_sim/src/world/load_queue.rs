//! First-tick work belongs to the receiving session. The driver executes
//! adjacent edits together and releases the World before resolving external work.

use super::{GameWorld, LoadPhase};
use crate::tech::{
    area_effect_save::{AreaRestore, EeAreaEffectRunning},
    area_records::AreaLinks,
};
#[cfg(not(test))]
use crate::units::world_save::SavedSchedule;
use crate::units::world_save::{Pending, StepRestore, WorldPause};
use crate::{astar::pm, cp::save::PlayerRestore};
use std::sync::Mutex;

impl super::SharedWorld {
    /// Consume the multiplayer seed before any delayed repair can draw.
    /// Apply the same order even for an idle turn before a new batch.
    pub fn restore_before_input<'a>(&'a self, owner: &'a dyn GameWorld) -> impl Iterator<Item = RestoreRecord> + 'a {
        self.restore_loaded_seed();
        self.fixups.records_for(owner)
    }
}

/// An ordered diagnostic request for the host. Gameplay restoration
/// completes inside the receiving simulation.
pub enum RestoreRecord {
    Dump(String),
}

/// First-tick work is saved data. Only the receiving driver supplies a
/// World and executes the steps that must run between exclusive borrows.
pub(crate) enum WorldFixup {
    #[cfg(not(test))]
    ServerStart,
    Clock {
        tick: u32,
        seed: u32,
    },
    Areas(Box<AreaRestore>),
    World(Pending),
    Steps(Box<StepRestore>),
    Terrain(Vec<i32>),
    Technologies(Vec<Vec<i32>>),
    Player(PlayerRestore),
    ClearTowns,
    PathRunning,
    PathSearches,
    ResolveGraphs,
    #[cfg(not(test))]
    Computer(crate::cp::player_game::LoadedCpBlock),
    #[cfg(not(test))]
    Schedule(SavedSchedule),
    #[cfg(not(test))]
    Groups(Box<crate::units::group_obj::GroupRestore>),
    #[cfg(not(test))]
    ReleaseGhosts,
    #[cfg(not(test))]
    ClearGhosts,
    #[cfg(not(test))]
    ReleaseContacts,
    #[cfg(not(test))]
    Contacts(Vec<(u64, u32, Vec<u32>)>),
    #[cfg(not(test))]
    Unit {
        unit: u64,
        saved_id: u32,
        state: Box<crate::units::dop_load::EeUnitsLiveState>,
    },
    #[cfg(not(test))]
    Turrets(crate::units::dop_load::LoadedTurrets),
    #[cfg(test)]
    Apply(Box<dyn FnOnce(&mut crate::World) + Send>),
}

/// This value never enters the queue. It owns detached work only until
/// callbacks finish, before the next restore record can start.
pub(crate) enum OutsideWorld {
    Areas(Box<AreaRestore>, AreaLinks),
    LostAreas(u64),
    World(WorldPause),
    Searches(Box<pm::SavedSearches>),
    #[cfg(not(test))]
    Warning(&'static str),
    #[cfg(not(test))]
    Groups(Box<crate::units::group_obj::GroupRestore>, crate::units::group_obj::RestorePause),
    #[cfg(not(test))]
    Ghosts(Vec<usize>),
    #[cfg(not(test))]
    Contacts(Vec<(u64, u32, Vec<u32>)>),
    #[cfg(not(test))]
    Model(crate::units::dop_load::LoadedTurrets, crate::units::host_fwd::UnitModel),
}

impl OutsideWorld {
    fn run(self, owner: &dyn GameWorld) -> Option<WorldFixup> {
        match self {
            Self::Areas(restore, links) => {
                links.release(owner);
                return Some(WorldFixup::Areas(restore));
            }
            Self::LostAreas(count) => ee_base::error::debug_out_str(&format!(
                "EEAEManager: {} saved area effects are not the loaded ones\n",
                count as u32
            )),
            Self::World(pause) => return pause.finish(owner).map(WorldFixup::Steps),
            Self::Searches(searches) => searches.resolve(owner),
            #[cfg(not(test))]
            Self::Warning(text) => ee_base::error::debug_out(text.as_bytes()),
            #[cfg(not(test))]
            Self::Groups(restore, pause) => {
                pause.run(owner);
                return Some(WorldFixup::Groups(restore));
            }
            #[cfg(not(test))]
            Self::Ghosts(units) => {
                for unit in units {
                    crate::units::cu_fwd_view::release_unit_ref_in(owner, unit as u64);
                }
                return Some(WorldFixup::ClearGhosts);
            }
            #[cfg(not(test))]
            Self::Contacts(saved) => {
                for &(unit, id, _) in &saved {
                    crate::units::cu_world::clear_loaded_contacts(owner, unit, id);
                }
                return Some(WorldFixup::Contacts(saved));
            }
            #[cfg(not(test))]
            Self::Model(angles, model) => {
                let parts = model.assets.graphics.turret_count(model.handle);
                return angles.limit(parts).map(WorldFixup::Turrets);
            }
        }
        None
    }
}

impl WorldFixup {
    pub(crate) fn apply(self, world: &mut crate::World) -> Option<OutsideWorld> {
        match self {
            #[cfg(not(test))]
            Self::ServerStart => {
                world.start_offline_projectiles();
                world.shared.restore_loaded_seed();
            }
            Self::Clock { tick, seed } => {
                world.shared.random.set_seed(seed);
                world.shared.clock.update(|clock| clock.mCurrentTick = tick);
            }
            Self::Areas(mut restore) => {
                if let Some(links) = restore.advance(world) {
                    return Some(OutsideWorld::Areas(restore, links));
                }
                return (restore.lost != 0).then_some(OutsideWorld::LostAreas(restore.lost));
            }
            Self::World(pending) => return pending.apply(world).map(OutsideWorld::World),
            Self::Steps(steps) => return steps.advance(world, String::new()).map(OutsideWorld::World),
            Self::Terrain(types) => {
                let map = crate::units::world_save::restore_map(world);
                crate::units::world_save::restore_terrain(world, map, &types);
            }
            Self::Technologies(lists) => restore_technologies(world, &lists),
            Self::Player(saved) => saved.apply(world),
            Self::ClearTowns => world.pending_towns = None,
            Self::PathRunning => pm::apply_saved_running(world),
            Self::PathSearches => return pm::SavedSearches::take(world).map(OutsideWorld::Searches),
            Self::ResolveGraphs => return pm::prepare_graph_restore(world).map(OutsideWorld::Searches),
            #[cfg(not(test))]
            Self::Schedule(saved) => return world.ai_schedule.restore(saved).err().map(OutsideWorld::Warning),
            #[cfg(not(test))]
            Self::Computer(block) => {
                use crate::cp::player_game::{apply_loaded_zones, LoadedCpBlock};
                match block {
                    LoadedCpBlock::Timers => world.cp_timers.apply_loaded_timers(),
                    LoadedCpBlock::Claims(zones) => {
                        world.cp_timers.apply_loaded_claims();
                        apply_loaded_zones(world, zones);
                    }
                }
            }
            #[cfg(not(test))]
            Self::Groups(mut restore) => {
                return restore.advance(world).map(|pause| OutsideWorld::Groups(restore, pause))
            }
            #[cfg(not(test))]
            Self::ReleaseGhosts => {
                return Some(OutsideWorld::Ghosts(crate::units::world_save::take_ghost_references(world)))
            }
            #[cfg(not(test))]
            Self::ClearGhosts => crate::units::world_save::clear_ghost_records(world),
            #[cfg(not(test))]
            Self::ReleaseContacts => {
                return Some(OutsideWorld::Contacts(std::mem::take(&mut world.dop_contacts_loaded)))
            }
            #[cfg(not(test))]
            Self::Contacts(saved) => crate::units::dop_file::restore_loaded_contacts(world, saved),
            #[cfg(not(test))]
            Self::Unit { unit, saved_id, state } => {
                let current = crate::units::uu_cases::world_unit_in(world, saved_id);
                let angles = crate::units::dop_load::live_apply(world, unit, current, *state)?;
                let model = crate::units::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
                return Some(OutsideWorld::Model(angles, model));
            }
            #[cfg(not(test))]
            Self::Turrets(angles) => angles.apply(world),
            #[cfg(test)]
            Self::Apply(f) => f(world),
        }
        None
    }
}

fn restore_technologies(world: &mut crate::World, lists: &[Vec<i32>]) {
    for (slot, disabled) in lists.iter().enumerate() {
        let player = match crate::world::WorldView::from_world(world) {
            Some(view) if slot < view.num_players() as usize => view
                .player(slot)
                .and_then(|p| world.player_id_of_addr(p.handle() as usize))
                .and_then(|id| world.player(id)),
            Some(_) => break,
            None => crate::ids::PlayerId::from_index(slot).and_then(|id| world.player(id)),
        };
        let Some(tree) = player.and_then(|p| p.objects.mTechnologies) else { continue };
        let nodes: Vec<_> =
            world.tech().node_keys(tree, None).filter_map(|id| Some((id, world.tech().tree_get(tree, id)?))).collect();
        for (id, node) in nodes {
            world.tech_mut().fields_mut(node).mIsAllowed = crate::order::search(disabled, &id).is_err();
        }
    }
}

/// The driver supplies host services only for file and presentation records.
/// An edit can request follow-up work after its world borrow ends.
enum RestoreTask {
    Record(RestoreRecord),
    #[cfg(test)]
    Run(Box<dyn FnOnce() + Send>),
    Edit(WorldFixup),
}

#[derive(Default)]
pub struct LoadQueue {
    pending: Mutex<Batches>,
}

#[derive(Default)]
struct Batches {
    restore: Vec<RestoreTask>,
    resolve: Vec<RestoreTask>,
}

impl Batches {
    fn batch(&mut self, phase: LoadPhase) -> &mut Vec<RestoreTask> {
        match phase {
            LoadPhase::Restore => &mut self.restore,
            LoadPhase::Resolve => &mut self.resolve,
        }
    }
}

impl std::fmt::Debug for LoadQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadQueue").finish_non_exhaustive()
    }
}

impl LoadQueue {
    fn pending(&self) -> std::sync::MutexGuard<'_, Batches> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn restore(&self, record: RestoreRecord) {
        self.pending().restore.push(RestoreTask::Record(record));
    }

    /// Preserve the original position of each running-state block among
    /// other repairs, including callbacks that release a unit.
    pub fn restore_world(&self, pending: Pending) {
        self.queue(WorldFixup::World(pending));
    }

    /// Apply the simulation's own clock and generator together on the first tick.
    pub fn restore_tick(&self, tick: u32, seed: u32) {
        self.queue(WorldFixup::Clock { tick, seed });
    }

    /// Reconnect area lists to the receiving world's generated effects in save order.
    pub fn restore_areas(&self, state: EeAreaEffectRunning) {
        self.queue(WorldFixup::Areas(Box::new(AreaRestore::new(state))));
    }

    /// Reapply the saved terrain to the destination map after loading.
    pub fn restore_terrain(&self, types: Vec<i32>) {
        self.queue(WorldFixup::Terrain(types));
    }

    /// Saved lists contain disallowed node IDs in ascending order.
    pub fn restore_technologies(&self, lists: Vec<Vec<i32>>) {
        self.queue(WorldFixup::Technologies(lists));
    }

    #[cfg(not(test))]
    pub fn restore_computer(&self, block: crate::cp::player_game::LoadedCpBlock) {
        self.queue(WorldFixup::Computer(block));
    }

    #[cfg(not(test))]
    pub fn release_ghosts(&self) {
        self.queue(WorldFixup::ReleaseGhosts);
    }

    #[cfg(test)]
    fn after_load(&self, phase: LoadPhase, f: Box<dyn FnOnce() + Send>) {
        self.pending().batch(phase).push(RestoreTask::Run(f));
    }

    #[cfg(test)]
    fn after_load_world(&self, f: Box<dyn FnOnce(&mut crate::World) + Send>) {
        self.queue(WorldFixup::Apply(f));
    }

    pub(crate) fn queue(&self, task: WorldFixup) {
        self.pending().restore.push(RestoreTask::Edit(task));
    }

    /// Graph records and their owning groups can arrive in either order.
    /// Keep the first position in the resolution batch. A registration
    /// during resolution schedules a fresh pass on the next tick.
    pub(crate) fn queue_graphs(&self) {
        let mut pending = self.pending();
        if !pending.resolve.iter().any(|t| matches!(t, RestoreTask::Edit(WorldFixup::ResolveGraphs))) {
            pending.resolve.push(RestoreTask::Edit(WorldFixup::ResolveGraphs));
        }
    }

    /// Abandon both phases atomically. Dropping the detached tasks can
    /// reenter this queue, so release the guard before releasing captures.
    pub fn discard(&self) {
        let abandoned = std::mem::take(&mut *self.pending());
        drop(abandoned);
    }

    /// A snapshot of pending work. An executing batch has already detached.
    pub fn is_empty(&self) -> bool {
        let pending = self.pending();
        pending.restore.is_empty() && pending.resolve.is_empty()
    }

    /// Detach one phase at a time. Restore work can enqueue a resolution
    /// for this tick. New work for a detached phase waits for the next tick.
    /// No lock survives a yield to the driver.
    fn batches(&self) -> impl Iterator<Item = Vec<RestoreTask>> + '_ {
        [LoadPhase::Restore, LoadPhase::Resolve].into_iter().map(|phase| std::mem::take(self.pending().batch(phase)))
    }

    #[cfg(test)]
    fn tasks(&self) -> impl Iterator<Item = RestoreTask> + '_ {
        self.batches().flatten()
    }

    /// Only the standalone server binds pending shot endpoints. Start
    /// before the first host record even on an idle or empty turn.
    #[cfg(not(test))]
    pub(crate) fn server_records<'a>(
        &'a self,
        owner: &'a super::WorldStore,
    ) -> impl Iterator<Item = RestoreRecord> + 'a {
        self.records(owner, Some(WorldFixup::ServerStart))
    }

    /// Drive first-tick simulation edits in order. Handle each yielded host
    /// record before advancing. No World borrow or queue lock crosses a yield.
    /// Drain the iterator to finish both phases.
    pub fn records_for<'a>(&'a self, owner: &'a dyn GameWorld) -> impl Iterator<Item = RestoreRecord> + 'a {
        self.records(owner, None)
    }

    fn records<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        mut first: Option<WorldFixup>,
    ) -> impl Iterator<Item = RestoreRecord> + 'a {
        self.batches().flat_map(move |batch| {
            // Never peek into the next phase. The last callback of this
            // batch can still add work to the following resolution pass.
            let mut tasks = first.take().map(RestoreTask::Edit).into_iter().chain(batch).peekable();
            std::iter::from_fn(move || loop {
                match tasks.next()? {
                    RestoreTask::Record(record) => return Some(record),
                    RestoreTask::Edit(mut edit) => {
                        while let Some(next) = owner.update(|world| loop {
                            let outside = edit.apply(world);
                            if outside.is_some()
                                || world.has_outputs()
                                || !matches!(tasks.peek(), Some(RestoreTask::Edit(_)))
                            {
                                return outside;
                            }
                            let Some(RestoreTask::Edit(next)) = tasks.next() else { unreachable!() };
                            edit = next;
                        }) {
                            let Some(resume) = next.run(owner) else { break };
                            edit = resume;
                        }
                    }
                    #[cfg(test)]
                    RestoreTask::Run(run) => run(),
                }
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn run(&self, mut edit: impl FnMut(WorldFixup)) {
        self.tasks().for_each(|task| match task {
            RestoreTask::Record(_) => panic!("expected only simulation fixups"),
            RestoreTask::Run(run) => run(),
            RestoreTask::Edit(task) => edit(task),
        });
    }
}

#[test]
fn same_thread_queues_preserve_owner_order_and_reentrant_phase_boundaries() {
    use std::sync::{mpsc, Arc};
    let mut a = crate::World::new();
    let b = crate::World::new();
    let queue = a.shared.fixups.clone();
    let (tx, rx) = mpsc::channel();
    let record = |n| {
        let tx = tx.clone();
        Box::new(move || tx.send(n).unwrap()) as Box<dyn FnOnce() + Send>
    };
    queue.after_load(LoadPhase::Resolve, record(3));
    queue.after_load(LoadPhase::Restore, record(1));
    b.shared.fixups.after_load(LoadPhase::Restore, record(6));
    let (resolve, later, log) = (record(4), record(5), tx.clone());
    let owner = Arc::downgrade(&queue);
    queue.after_load_world(Box::new(move |world| {
        assert!(Arc::ptr_eq(&owner.upgrade().unwrap(), &world.shared.fixups));
        log.send(2).unwrap();
        world.shared.fixups.after_load(LoadPhase::Resolve, resolve);
        world.shared.fixups.after_load(LoadPhase::Restore, later);
    }));
    queue.run(|task| assert!(task.apply(&mut a).is_none()));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2, 3, 4]);
    queue.run(|_| unreachable!());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [5]);
    b.shared.fixups.run(|_| unreachable!());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [6]);
}

#[test]
fn work_posted_while_resolving_waits_for_both_phases_of_the_next_tick() {
    use std::sync::{mpsc, Arc};

    let queue = Arc::new(LoadQueue::default());
    let pending = Arc::downgrade(&queue);
    let (tx, rx) = mpsc::channel();
    queue.after_load(
        LoadPhase::Resolve,
        Box::new(move || {
            let queue = pending.upgrade().unwrap();
            let later = tx.clone();
            queue.after_load(LoadPhase::Resolve, Box::new(move || later.send(2).unwrap()));
            queue.after_load(LoadPhase::Restore, Box::new(move || tx.send(1).unwrap()));
        }),
    );
    queue.run(|_| unreachable!());
    assert!(rx.try_iter().next().is_none());
    queue.run(|_| unreachable!());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn an_aborted_load_releases_captures_and_cannot_edit_the_next_game() {
    use std::sync::{Arc, Weak};

    struct Pending(Weak<LoadQueue>);
    impl Drop for Pending {
        fn drop(&mut self) {
            let queue = self.0.upgrade().unwrap();
            let pending = queue.pending.try_lock().unwrap();
            assert!(pending.restore.is_empty() && pending.resolve.is_empty());
            drop(pending);
            // Work submitted after detachment must survive the discard.
            queue.restore_tick(7, 11);
        }
    }

    let queue = Arc::new(LoadQueue::default());
    let capture = Arc::new(Pending(Arc::downgrade(&queue)));
    let weak = Arc::downgrade(&capture);
    queue.after_load(LoadPhase::Restore, Box::new(move || drop(capture)));
    queue.after_load_world(Box::new(|_| panic!("stale world edit")));
    queue.after_load(LoadPhase::Resolve, Box::new(|| panic!("stale resolution")));
    queue.discard();
    assert!(weak.upgrade().is_none());

    let mut edits = 0;
    queue.run(|task| {
        assert!(matches!(task, WorldFixup::Clock { tick: 7, seed: 11 }));
        edits += 1;
    });
    assert_eq!(edits, 1);
}

#[test]
fn host_records_share_restore_order_and_cannot_outlive_discard() {
    let owner = super::WorldStore::default();
    let shared = owner.shared();
    let queue = &shared.fixups;
    queue.restore(RestoreRecord::Dump("discarded".into()));
    queue.discard();
    queue.restore_tick(7, 11);
    queue.restore(RestoreRecord::Dump("now".into()));
    queue.restore_tick(9, 13);
    let mut records = queue.records_for(&owner);
    assert!(matches!(records.next(), Some(RestoreRecord::Dump(path)) if path == "now"));
    assert_eq!(shared.random.seed(), 11);
    queue.restore(RestoreRecord::Dump("later".into()));
    assert!(records.next().is_none());
    assert_eq!(shared.random.seed(), 13);
    let mut later = queue.records_for(&owner);
    assert!(matches!(later.next(), Some(RestoreRecord::Dump(path)) if path == "later"));
    assert!(later.next().is_none());
}

#[test]
fn restoring_restrictions_uses_the_installed_tree_even_without_game_records() {
    let owner = super::WorldStore::default();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let queue = owner.shared().fixups.clone();
    queue.restore_technologies(vec![vec![], vec![1000, 1000]]);
    let node = owner.update(|w| {
        let store = w.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let node = store.prepare_node(epoch);
        store.node_data_mut(node).unwrap().fields.mID = 1000;
        store.fields_mut(node).mIsAllowed = true;
        store.index_database_node(epoch, 0, node);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        w.set_player(slot, player);
        node
    });
    assert!(queue.records_for(&owner).next().is_none());
    assert!(!owner.inspect(|w| w.tech().fields(node).mIsAllowed));
    queue.restore_technologies(vec![vec![], vec![]]);
    assert!(queue.records_for(&owner).next().is_none());
    assert!(owner.inspect(|w| w.tech().fields(node).mIsAllowed));
}

#[test]
fn graph_resolution_coalesces_for_one_generation_and_can_be_requeued_after_discard() {
    let queue = LoadQueue::default();
    queue.queue_graphs();
    queue.queue_graphs();
    assert_eq!(queue.pending().resolve.len(), 1);
    queue.discard();
    queue.queue_graphs();
    let mut tasks = queue.tasks();
    assert!(matches!(tasks.next(), Some(RestoreTask::Edit(WorldFixup::ResolveGraphs))));
    queue.queue_graphs();
    assert!(tasks.next().is_none());
    assert_eq!(queue.tasks().count(), 1);
}

#[test]
fn adjacent_restore_edits_share_a_borrow_but_late_resolution_stays_ordered() {
    use std::panic::Location;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Owner(super::TestOwner, AtomicUsize);
    impl GameWorld for Owner {
        fn write(&self, caller: &'static Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.write(caller, edit);
        }
    }
    let owner = Owner(Default::default(), AtomicUsize::new(0));
    let shared = owner.0 .0.lock().unwrap().shared.clone();
    let queue = &shared.fixups;
    queue.restore_tick(1, 2);
    queue.restore_tick(2, 3);
    queue.restore(RestoreRecord::Dump("before".into()));
    queue.after_load_world(Box::new(|world| {
        assert_eq!(world.shared.random.seed(), 3);
        world.shared.fixups.after_load(LoadPhase::Resolve, Box::new(|| {}));
        world.shared.fixups.restore_tick(4, 5);
    }));
    queue.restore_tick(3, 4);
    let mut records = queue.records_for(&owner);
    assert!(matches!(records.next(), Some(RestoreRecord::Dump(path)) if path == "before"));
    assert_eq!(owner.1.load(Ordering::Relaxed), 1);
    assert_eq!(shared.random.seed(), 3);
    let from_host = shared.clone();
    queue.after_load(LoadPhase::Resolve, Box::new(move || from_host.random.set_seed(44)));
    assert!(records.next().is_none());
    assert_eq!(shared.random.seed(), 44);
    assert_eq!(owner.1.load(Ordering::Relaxed), 2);
    assert!(queue.records_for(&owner).next().is_none());
    assert_eq!(shared.random.seed(), 5);
}
