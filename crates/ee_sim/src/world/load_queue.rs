//! First-tick work belongs to the session receiving a save. Run callbacks
//! outside both the queue lock and the previous callback's World borrow.

use super::{AfterLoadWorldFn, GameWorld, LoadPhase, WorldFixup};
use std::sync::Mutex;

/// Records awaiting the destination owner's map, technology or file services.
/// Never retain the source owner, open files or host closures in a save queue.
pub enum RestoreRecord {
    World(crate::units::world_save::Pending),
    Terrain(Vec<i32>),
    Areas(crate::tech::area_effect_save::EeAreaEffectRunning),
    Dump(String),
}

enum Fixup {
    Record(RestoreRecord),
    #[cfg(test)]
    Run(Box<dyn FnOnce() + Send>),
    Edit(WorldFixup),
}

#[derive(Default)]
pub struct LoadQueue {
    restore: Mutex<Vec<Fixup>>,
    resolve: Mutex<Vec<Fixup>>,
}

impl std::fmt::Debug for LoadQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadQueue").finish_non_exhaustive()
    }
}

impl LoadQueue {
    fn batch(&self, phase: LoadPhase) -> std::sync::MutexGuard<'_, Vec<Fixup>> {
        let batch = match phase {
            LoadPhase::Restore => &self.restore,
            LoadPhase::Resolve => &self.resolve,
        };
        batch.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn restore(&self, record: RestoreRecord) {
        self.batch(LoadPhase::Restore).push(Fixup::Record(record));
    }

    /// Apply the simulation's own clock and generator together on the first tick.
    pub fn restore_tick(&self, tick: u32, seed: u32) {
        self.after_load_world(Box::new(move |world| {
            world.shared.random.set_seed(seed);
            world.shared.clock.update(|clock| clock.mCurrentTick = tick);
        }));
    }

    /// Saved lists contain the disallowed node IDs in ascending order.
    pub fn restore_technologies(&self, lists: Vec<Vec<i32>>) {
        self.after_load_world(Box::new(move |world| {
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
                let nodes: Vec<_> = world
                    .tech()
                    .node_keys(tree, None)
                    .filter_map(|id| Some((id, world.tech().tree_get(tree, id)?)))
                    .collect();
                for (id, node) in nodes {
                    world.tech_mut().fields_mut(node).mIsAllowed = crate::order::search(disabled, &id).is_err();
                }
            }
        }));
    }

    #[cfg(not(test))]
    pub fn restore_computer(&self, block: crate::cp::player_game::LoadedCpBlock) {
        use crate::cp::player_game::{apply_loaded_zones, LoadedCpBlock};
        self.after_load_world(Box::new(move |w| match block {
            LoadedCpBlock::Timers => w.cp_timers.apply_loaded_timers(),
            LoadedCpBlock::Claims(zones) => {
                w.cp_timers.apply_loaded_claims();
                apply_loaded_zones(w, zones);
            }
        }));
    }

    /// A final release may reenter gameplay. Keep ghost records available
    /// until every temporary reference has been released.
    #[cfg(not(test))]
    pub fn release_ghosts(&self) {
        self.queue(WorldFixup::Then(Box::new(|world| {
            let release = crate::units::world_save::take_ghost_references(world);
            Some(Box::new(move |owner| {
                for unit in release {
                    crate::units::cu_fwd_view::release_unit_ref_in(owner, unit as u64);
                }
                Some(Box::new(crate::units::world_save::clear_ghost_records))
            }))
        })));
    }

    #[cfg(test)]
    fn after_load(&self, phase: LoadPhase, f: Box<dyn FnOnce() + Send>) {
        self.batch(phase).push(Fixup::Run(f));
    }

    pub(crate) fn after_load_world(&self, f: AfterLoadWorldFn) {
        self.queue(WorldFixup::Apply(f));
    }

    pub(crate) fn queue(&self, task: WorldFixup) {
        self.queue_at(LoadPhase::Restore, task);
    }
    pub(crate) fn queue_at(&self, phase: LoadPhase, task: WorldFixup) {
        self.batch(phase).push(Fixup::Edit(task));
    }

    /// Abandon a load before its first tick. Release captured resources
    /// outside both locks, after detaching work from both phases.
    pub fn discard(&self) {
        let restore = std::mem::take(&mut *self.batch(LoadPhase::Restore));
        let resolve = std::mem::take(&mut *self.batch(LoadPhase::Resolve));
        drop((restore, resolve));
    }

    /// A callback can add work to the upcoming phase. Work added to the
    /// current or a completed phase stays queued for the next tick.
    fn drain(&self, mut handle: impl FnMut(Fixup)) {
        for phase in [LoadPhase::Restore, LoadPhase::Resolve] {
            let tasks = std::mem::take(&mut *self.batch(phase));
            for task in tasks {
                handle(task);
            }
        }
    }

    /// Complete each operation before dispatching the next. Only the current
    /// driver interprets host records. Its handler never enters the queue.
    pub fn run_for(&self, owner: &dyn GameWorld, mut restore: impl FnMut(RestoreRecord)) -> usize {
        let mut count = 0;
        self.drain(|task| {
            count += 1;
            match task {
                Fixup::Record(record) => restore(record),
                Fixup::Edit(mut task) => {
                    while let Some(next) = owner.update(|world| task.apply(world)) {
                        let Some(edit) = next(owner) else { break };
                        task = WorldFixup::Apply(edit);
                    }
                }
                #[cfg(test)]
                Fixup::Run(run) => run(),
            }
        });
        count
    }

    #[cfg(test)]
    pub(crate) fn run(&self, mut edit: impl FnMut(WorldFixup)) {
        self.drain(|task| match task {
            Fixup::Record(_) => panic!("expected only simulation fixups"),
            Fixup::Run(run) => run(),
            Fixup::Edit(task) => edit(task),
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
fn an_aborted_load_releases_captures_and_cannot_edit_the_next_game() {
    use std::sync::{Arc, Weak};

    struct Pending(Weak<LoadQueue>);
    impl Drop for Pending {
        fn drop(&mut self) {
            let queue = self.0.upgrade().unwrap();
            assert!(queue.restore.try_lock().unwrap().is_empty());
            assert!(queue.resolve.try_lock().unwrap().is_empty());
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

    queue.after_load_world(Box::new(|_| {}));
    let mut edits = 0;
    queue.run(|_| edits += 1);
    assert_eq!(edits, 1);
}

#[test]
fn host_records_share_restore_order_and_cannot_outlive_discard() {
    let owner = super::WorldStore::default();
    let shared = owner.shared();
    let queue = &shared.fixups;
    queue.restore(RestoreRecord::Terrain(vec![1]));
    queue.discard();
    queue.restore_tick(7, 11);
    queue.restore(RestoreRecord::Terrain(vec![2]));
    queue.restore_tick(9, 13);
    assert_eq!(
        queue.run_for(&owner, |record| {
            let RestoreRecord::Terrain(tiles) = record else { panic!() };
            assert_eq!(tiles, [2]);
            assert_eq!(shared.random.seed(), 11);
            queue.restore(RestoreRecord::Dump("later".into()));
        }),
        3
    );
    assert_eq!(shared.random.seed(), 13);
    assert_eq!(queue.run_for(&owner, |r| assert!(matches!(r, RestoreRecord::Dump(path) if path == "later"))), 1);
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
    queue.run_for(&owner, |_| panic!());
    assert!(!owner.inspect(|w| w.tech().fields(node).mIsAllowed));
    queue.restore_technologies(vec![vec![], vec![]]);
    queue.run_for(&owner, |_| panic!());
    assert!(owner.inspect(|w| w.tech().fields(node).mIsAllowed));
}
