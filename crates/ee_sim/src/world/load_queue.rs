//! First-tick work belongs to the receiving session. The driver executes
//! adjacent edits together and releases the World before resolving external work.

use super::{GameWorld, LoadPhase};
use crate::ids::UnitHandle;
use crate::tech::{
    area_effect_save::{AreaRestore, EeAreaEffectRunning},
    area_records::AreaLinks,
};
#[cfg(not(test))]
use crate::units::tick_driver::offline::Admission;
#[cfg(not(test))]
use crate::units::world_save::SavedSchedule;
use crate::units::world_save::{Pending, StepRestore, WorldPause};
use crate::{astar::pm, cp::save::PlayerRestore};

/// An ordered diagnostic request for the host. Gameplay restoration
/// completes inside the receiving simulation.
pub enum RestoreRecord {
    Dump(String),
}

/// First-tick work is saved data. Only the receiving driver supplies a
/// World and executes the steps that must run between exclusive borrows.
pub(crate) enum WorldFixup {
    #[cfg(not(test))]
    ServerStart(Option<crate::units::game_over::OfflineVictory>),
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
    ReleaseContacts,
    #[cfg(not(test))]
    Contacts(Vec<(u64, u32, Vec<u32>)>),
    Unit {
        unit: Option<UnitHandle>,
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
    fn run(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<WorldFixup> {
        match self {
            Self::Areas(restore, links) => {
                links.release(owner, sim_world);
                return Some(WorldFixup::Areas(restore));
            }
            Self::LostAreas(count) => ee_base::error::debug_out_str(&format!(
                "EEAEManager: {} saved area effects are not the loaded ones\n",
                count as u32
            )),
            Self::World(pause) => return pause.finish(owner, sim_world).map(WorldFixup::Steps),
            Self::Searches(searches) => searches.resolve(owner, sim_world),
            #[cfg(not(test))]
            Self::Warning(text) => ee_base::error::debug_out(text.as_bytes()),
            #[cfg(not(test))]
            Self::Groups(restore, pause) => {
                pause.run(owner, sim_world);
                return Some(WorldFixup::Groups(restore));
            }
            #[cfg(not(test))]
            Self::Ghosts(units) => {
                for unit in units {
                    crate::units::cu_fwd_view::release_unit_ref_in(
                        owner,
                        crate::ids::UnitHandle::from_u64(unit as u64),
                        sim_world,
                    );
                }
                return Some(WorldFixup::ClearGhosts);
            }
            #[cfg(not(test))]
            Self::Contacts(saved) => {
                for &(unit, id, _) in &saved {
                    crate::units::cu_world::clear_loaded_contacts(
                        owner,
                        crate::ids::UnitHandle::from_u64(unit),
                        id,
                        sim_world,
                    );
                }
                return Some(WorldFixup::Contacts(saved));
            }
            #[cfg(not(test))]
            Self::Model(angles, model) => {
                let parts = model.graphics.turret_count(model.handle);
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
            Self::ServerStart(victory) => {
                world.bind_offline_round(victory);
                world.start_offline_projectiles();
                world.restore_loaded_seed();
            }
            Self::Clock { tick, seed } => world.restore_physics_tick(tick, seed),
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
                let (unit_raw, current) = (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(current));
                let angles = crate::units::dop_load::live_apply(world, unit_raw, current, *state)?;
                let model = crate::units::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
                return Some(OutsideWorld::Model(angles, model));
            }
            #[cfg(not(test))]
            Self::Turrets(angles) => angles.apply(world),
            #[cfg(test)]
            Self::Apply(f) => f(world),
            #[cfg(test)]
            Self::ReleaseContacts | Self::Unit { .. } => panic!("unit fixup requires live unit services"),
        }
        None
    }
}

fn restore_technologies(world: &mut crate::World, lists: &[Vec<i32>]) {
    for (slot, disabled) in lists.iter().enumerate() {
        let player = crate::units::world_save::player_at(world, slot).and_then(|id| world.player(id));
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
    restore: Vec<RestoreTask>,
    resolve: Vec<RestoreTask>,
}

impl LoadQueue {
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
    pub fn restore(&mut self, record: RestoreRecord) {
        self.restore.push(RestoreTask::Record(record));
    }

    /// Preserve the original position of each running-state block among
    /// other repairs, including callbacks that release a unit.
    pub fn restore_world(&mut self, pending: Pending) {
        self.queue(WorldFixup::World(pending));
    }

    /// Apply the simulation's own clock and generator together on the first tick.
    pub fn restore_tick(&mut self, tick: u32, seed: u32) {
        self.queue(WorldFixup::Clock { tick, seed });
    }

    /// Reconnect area lists to the receiving world's generated effects in save order.
    pub fn restore_areas(&mut self, state: EeAreaEffectRunning) {
        self.queue(WorldFixup::Areas(Box::new(AreaRestore::new(state))));
    }

    /// Reapply the saved terrain to the destination map after loading.
    pub fn restore_terrain(&mut self, types: Vec<i32>) {
        self.queue(WorldFixup::Terrain(types));
    }

    /// Saved lists contain disallowed node IDs in ascending order.
    pub fn restore_technologies(&mut self, lists: Vec<Vec<i32>>) {
        self.queue(WorldFixup::Technologies(lists));
    }

    #[cfg(not(test))]
    pub fn restore_computer(&mut self, block: crate::cp::player_game::LoadedCpBlock) {
        self.queue(WorldFixup::Computer(block));
    }

    #[cfg(not(test))]
    pub fn release_ghosts(&mut self) {
        self.queue(WorldFixup::ReleaseGhosts);
    }

    #[cfg(test)]
    fn after_load(&mut self, phase: LoadPhase, f: Box<dyn FnOnce() + Send>) {
        self.batch(phase).push(RestoreTask::Run(f));
    }

    #[cfg(test)]
    fn after_load_world(&mut self, f: Box<dyn FnOnce(&mut crate::World) + Send>) {
        self.queue(WorldFixup::Apply(f));
    }

    pub(crate) fn queue(&mut self, task: WorldFixup) {
        self.restore.push(RestoreTask::Edit(task));
    }

    /// Graph records and their owning groups can arrive in either order.
    /// Keep the first position in the resolution batch. A registration
    /// during resolution schedules a fresh pass on the next tick.
    pub(crate) fn queue_graphs(&mut self) {
        if !self.resolve.iter().any(|t| matches!(t, RestoreTask::Edit(WorldFixup::ResolveGraphs))) {
            self.resolve.push(RestoreTask::Edit(WorldFixup::ResolveGraphs));
        }
    }

    /// Discard both pending phases. The caller owns the destination world.
    pub fn discard(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        self.restore.is_empty() && self.resolve.is_empty()
    }

    fn take(&mut self, phase: LoadPhase) -> std::vec::IntoIter<RestoreTask> {
        std::mem::take(self.batch(phase)).into_iter()
    }

    #[cfg(not(test))]
    pub(crate) fn server_records<'a>(
        owner: &'a super::WorldStore,
        victory: Option<crate::units::game_over::OfflineVictory>,
        admission: Admission<'a>,
        sim_world: &'a mut crate::World,
    ) -> impl Iterator<Item = RestoreRecord> + 'a {
        let mut resume = Self::records(owner, Some(WorldFixup::ServerStart(victory)), Some(admission));
        std::iter::from_fn(move || resume(Some(sim_world)))
    }

    /// Replay the multiplayer seed in the first repair edit, even on an
    /// idle turn. A load started by a repair belongs to the following turn.
    /// Handle each yielded host record before advancing. Detach the next phase
    /// only after the last callback from the current phase has finished.
    #[cfg(not(test))]
    pub fn restore_pass(owner: &dyn GameWorld) -> impl FnMut(&mut crate::World) -> Option<RestoreRecord> + '_ {
        let mut resume = Self::records(owner, None, None);
        move |world| resume(Some(world))
    }

    #[cfg(not(test))]
    pub fn records_for<'a>(
        owner: &'a dyn GameWorld,
        world: &'a mut crate::World,
    ) -> impl Iterator<Item = RestoreRecord> + 'a {
        let mut resume = Self::restore_pass(owner);
        std::iter::from_fn(move || resume(world))
    }

    #[cfg(test)]
    pub fn records_for(owner: &dyn GameWorld) -> impl Iterator<Item = RestoreRecord> + '_ {
        let mut resume = Self::records(owner, None);
        std::iter::from_fn(move || resume(None))
    }

    fn records<'a>(
        owner: &'a dyn GameWorld,
        mut resume: Option<WorldFixup>,
        #[cfg(not(test))] mut admission: Option<Admission<'a>>,
    ) -> impl FnMut(Option<&mut crate::World>) -> Option<RestoreRecord> + 'a {
        enum Pause {
            Host(RestoreRecord),
            Outside(OutsideWorld),
            Deliver,
            #[cfg(test)]
            Run(Box<dyn FnOnce() + Send>),
        }
        let mut phases = [LoadPhase::Restore, LoadPhase::Resolve].into_iter();
        let mut tasks = Vec::new().into_iter();
        let mut started = false;
        move |mut sim_world| loop {
            let advance = |world: &mut crate::World| {
                // Include the standalone startup in the first edit, after
                // detaching the restore list. A reentrant addition then waits.
                if !started {
                    tasks = world.fixups.take(phases.next().expect("restore phase"));
                    // ServerStart restores the seed after installing projectiles.
                    if resume.is_none() {
                        world.restore_loaded_seed();
                    }
                    started = true;
                }
                loop {
                    let edit = if let Some(edit) = resume.take() {
                        edit
                    } else {
                        match tasks.next() {
                            None => {
                                let Some(phase) = phases.next() else {
                                    #[cfg(not(test))]
                                    if let Some(turn) = admission.take() {
                                        turn.after_repairs(world);
                                    }
                                    return None;
                                };
                                tasks = world.fixups.take(phase);
                                continue;
                            }
                            Some(RestoreTask::Record(record)) => return Some(Pause::Host(record)),
                            #[cfg(test)]
                            Some(RestoreTask::Run(run)) => return Some(Pause::Run(run)),
                            Some(RestoreTask::Edit(edit)) => edit,
                        }
                    };
                    if let Some(outside) = edit.apply(world) {
                        return Some(Pause::Outside(outside));
                    }
                    if world.has_outputs() {
                        return Some(Pause::Deliver);
                    }
                }
            };
            let pause = match sim_world.as_deref_mut() {
                Some(world) => {
                    let mut advance = advance;
                    advance(world)
                }
                #[cfg(test)]
                None => owner.update(advance),
                #[cfg(not(test))]
                None => unreachable!(),
            }?;
            match pause {
                Pause::Host(record) => return Some(record),
                Pause::Outside(outside) => {
                    resume = match sim_world.as_deref_mut() {
                        Some(world) => outside.run(owner, world),
                        #[cfg(test)]
                        None => owner.update(|world| outside.run(owner, world)),
                        #[cfg(not(test))]
                        None => unreachable!(),
                    }
                }
                Pause::Deliver => {}
                #[cfg(test)]
                Pause::Run(run) => run(),
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn run(world: &mut crate::World) {
        Self::run_with(world, |world, task| assert!(task.apply(world).is_none()));
    }

    #[cfg(test)]
    pub(crate) fn run_with(world: &mut crate::World, mut edit: impl FnMut(&mut crate::World, WorldFixup)) {
        for phase in [LoadPhase::Restore, LoadPhase::Resolve] {
            for task in world.fixups.take(phase) {
                match task {
                    RestoreTask::Record(_) => panic!("expected only simulation fixups"),
                    RestoreTask::Run(run) => run(),
                    RestoreTask::Edit(task) => edit(world, task),
                }
            }
        }
    }
}

#[test]
fn same_thread_queues_preserve_owner_order_and_reentrant_phase_boundaries() {
    use std::sync::mpsc;
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    b.shared = a.shared.clone();
    let queue = &mut a.fixups;
    let (tx, rx) = mpsc::channel();
    let record = |n| {
        let tx = tx.clone();
        Box::new(move || tx.send(n).unwrap()) as Box<dyn FnOnce() + Send>
    };
    queue.after_load(LoadPhase::Resolve, record(3));
    queue.after_load(LoadPhase::Restore, record(1));
    b.fixups.after_load(LoadPhase::Restore, record(6));
    let (resolve, later, log) = (record(4), record(5), tx.clone());
    queue.after_load_world(Box::new(move |world| {
        log.send(2).unwrap();
        world.fixups.after_load(LoadPhase::Resolve, resolve);
        world.fixups.after_load(LoadPhase::Restore, later);
    }));
    LoadQueue::run(&mut a);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2, 3, 4]);
    LoadQueue::run(&mut a);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [5]);
    LoadQueue::run(&mut b);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [6]);
}

#[test]
fn a_seed_armed_during_repair_waits_until_the_next_input_pass() {
    let owner = super::WorldStore::default();
    owner.update(|world| {
        world.set_loaded_seed(Some(17));
        world.fixups.after_load_world(Box::new(|world| {
            assert_eq!(world.gameplay_seed(), 17);
            world.restore_gameplay_seed(23);
        }));
        world.fixups.restore(RestoreRecord::Dump("inspect".into()));
    });
    let mut pass = LoadQueue::records_for(&owner);
    assert!(matches!(pass.next(), Some(RestoreRecord::Dump(_))));
    owner.update(|world| world.set_loaded_seed(Some(37)));
    assert!(pass.next().is_none());
    assert_eq!(owner.inspect(|world| world.gameplay_seed()), 23);
    assert!(LoadQueue::records_for(&owner).next().is_none());
    assert_eq!(owner.inspect(|world| world.gameplay_seed()), 37);
    owner.update(|world| world.restore_gameplay_seed(44));
    assert!(LoadQueue::records_for(&owner).next().is_none());
    assert_eq!(owner.inspect(|world| world.gameplay_seed()), 44);
}

#[test]
fn work_posted_while_resolving_waits_for_both_phases_of_the_next_tick() {
    use std::sync::mpsc;
    thread_local! {
        static OWNER: super::WorldStore = super::WorldStore::default();
    }

    let (tx, rx) = mpsc::channel();
    OWNER.with(|owner| {
        owner.update(|world| {
            world.fixups.after_load(
                LoadPhase::Resolve,
                Box::new(move || {
                    let later = tx.clone();
                    OWNER.with(|owner| {
                        owner.update(|world| {
                            world.fixups.after_load(LoadPhase::Resolve, Box::new(move || later.send(2).unwrap()));
                            world.fixups.after_load(LoadPhase::Restore, Box::new(move || tx.send(1).unwrap()));
                        })
                    });
                }),
            )
        });
        assert!(LoadQueue::records_for(owner).next().is_none());
        assert!(rx.try_iter().next().is_none());
        assert!(LoadQueue::records_for(owner).next().is_none());
    });
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn an_aborted_load_releases_captures_and_cannot_edit_the_next_game() {
    use std::sync::Arc;
    let mut world = crate::World::new();
    let capture = Arc::new(());
    let weak = Arc::downgrade(&capture);
    let queue = &mut world.fixups;
    queue.after_load(LoadPhase::Restore, Box::new(move || drop(capture)));
    queue.after_load_world(Box::new(|_| panic!("stale world edit")));
    queue.after_load(LoadPhase::Resolve, Box::new(|| panic!("stale resolution")));
    queue.discard();
    assert!(weak.upgrade().is_none());
    assert!(queue.is_empty());
    queue.restore_tick(7, 11);
    LoadQueue::run(&mut world);
    assert_eq!(world.gameplay_seed(), 11);
}

#[test]
fn host_records_share_restore_order_and_cannot_outlive_discard() {
    let owner = super::WorldStore::default();
    let seed = || owner.inspect(|world| world.gameplay_seed());
    owner.update(|world| {
        let queue = &mut world.fixups;
        queue.restore(RestoreRecord::Dump("discarded".into()));
        queue.discard();
        queue.restore_tick(7, 11);
        queue.restore(RestoreRecord::Dump("now".into()));
        queue.restore_tick(9, 13);
    });
    let mut records = LoadQueue::records_for(&owner);
    assert!(matches!(records.next(), Some(RestoreRecord::Dump(path)) if path == "now"));
    assert_eq!(seed(), 11);
    owner.update(|w| w.fixups.restore(RestoreRecord::Dump("later".into())));
    assert!(records.next().is_none());
    assert_eq!(seed(), 13);
    let mut later = LoadQueue::records_for(&owner);
    assert!(matches!(later.next(), Some(RestoreRecord::Dump(path)) if path == "later"));
    assert!(later.next().is_none());
}

#[test]
fn restoring_restrictions_uses_the_installed_tree_even_without_game_records() {
    let owner = super::WorldStore::default();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    owner.update(|w| w.fixups.restore_technologies(vec![vec![], vec![1000, 1000]]));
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
    assert!(LoadQueue::records_for(&owner).next().is_none());
    assert!(!owner.inspect(|w| w.tech().fields(node).mIsAllowed));
    owner.update(|w| w.fixups.restore_technologies(vec![vec![], vec![]]));
    assert!(LoadQueue::records_for(&owner).next().is_none());
    assert!(owner.inspect(|w| w.tech().fields(node).mIsAllowed));
}

#[test]
fn graph_resolution_coalesces_for_one_generation_and_can_be_requeued_after_discard() {
    let mut queue = LoadQueue::default();
    queue.queue_graphs();
    queue.queue_graphs();
    assert_eq!(queue.resolve.len(), 1);
    queue.discard();
    queue.queue_graphs();
    let mut tasks = queue.take(LoadPhase::Resolve);
    assert!(matches!(tasks.next(), Some(RestoreTask::Edit(WorldFixup::ResolveGraphs))));
    queue.queue_graphs();
    assert!(tasks.next().is_none());
    assert_eq!(queue.take(LoadPhase::Resolve).count(), 1);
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
    let seed = || owner.0 .0.lock().unwrap().gameplay_seed();
    {
        let mut guard = owner.0 .0.lock().unwrap();
        let queue = &mut guard.fixups;
        queue.restore_tick(1, 2);
        queue.restore_tick(2, 3);
        queue.restore(RestoreRecord::Dump("before".into()));
        queue.after_load_world(Box::new(|world| {
            assert_eq!(world.gameplay_seed(), 3);
            world.fixups.after_load(LoadPhase::Resolve, Box::new(|| {}));
            world.fixups.restore_tick(4, 5);
        }));
        queue.restore_tick(3, 4);
    }
    let mut records = LoadQueue::records_for(&owner);
    assert!(matches!(records.next(), Some(RestoreRecord::Dump(path)) if path == "before"));
    assert_eq!(owner.1.load(Ordering::Relaxed), 1);
    assert_eq!(seed(), 3);
    let called = std::sync::Arc::new(AtomicUsize::new(0));
    let from_host = called.clone();
    let host_call = Box::new(move || {
        from_host.fetch_add(1, Ordering::Relaxed);
    });
    owner.0 .0.lock().unwrap().fixups.after_load(LoadPhase::Resolve, host_call);
    assert!(records.next().is_none());
    assert_eq!(called.load(Ordering::Relaxed), 1);
    assert_eq!(seed(), 4);
    // Two host calls run between the final restore edit and exhaustion.
    assert_eq!(owner.1.load(Ordering::Relaxed), 4);
    assert!(LoadQueue::records_for(&owner).next().is_none());
    assert_eq!(seed(), 5);
}
