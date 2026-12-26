//! The tech tree's objects (player/tech lane, round 3; sim-records lane): the nodes and epochs, their data and an
//! epoch's lists are owned by the world's tech store (store.rs) and named by [`TechNodeId`]; a tree's epoch list
//! (`epochs`, was a C++ vector of owners) holds the epochs' ids. The store resolves a node's epoch from the id tables
//! (tech_ids.rs), then the epoch itself or one of its nodes.
//!
//! Player-tree construction, copying and destruction live in tree_lifecycle.rs.

use crate::ids::{PlayerHandle, TechNodeId, TechTreeId};
use crate::tech::nodes::EeTechTreeFields;
use crate::tech::store;
use crate::units::{player::PlayerQuery, player_units::Roster};

impl store::TechStore {
    pub fn delete_data(&mut self, node: TechNodeId) {
        if let Some(data) = self.fields_mut(node).data.take() {
            self.remove_data(data);
        }
    }
}

impl EeTechTreeFields {
    /// `epochs`: the epochs, in order.
    pub fn epochs(&self) -> &[TechNodeId] {
        self.epochs.as_deref().map_or(&[], |v| v.as_slice())
    }
    /// The epoch list to change (made on first use).
    pub fn epochs_mut(&mut self) -> &mut Vec<TechNodeId> {
        self.epochs.get_or_insert_with(Box::default)
    }
    /// `&epochs[i]` (None past the list).
    pub fn epoch(&self, i: i64) -> Option<TechNodeId> {
        usize::try_from(i).ok().and_then(|i| self.epochs().get(i).copied())
    }
    /// The epoch list taken out of the tree (its destructor frees the epochs, in order).
    pub fn take_epochs(&mut self) -> Vec<TechNodeId> {
        self.epochs.take().map_or_else(Vec::new, |v| *v)
    }
}

/// Staged live trees carry an explicit player. A standalone tree can
/// instead be linked by slot, provided the player points back to this
/// tree. This needs neither terrain nor a published roster.
pub(crate) fn attached_player_in(world: &crate::World, id: TechTreeId) -> Option<PlayerHandle> {
    let tree = world.tech().tree_fields(id);
    let handle = tree.player;
    if handle.is_some() || !world.standalone_match() {
        return handle;
    }
    crate::ids::PlayerId::from_index(tree.player_index as usize)
        .and_then(|slot| world.player(slot))
        .filter(|p| p.objects.technologies == Some(id))
        .map(|p| p.handle())
}

/// Queries which also permit lookup through the active roster.
pub fn tree_owner_in(world: &crate::World, id: TechTreeId) -> Option<PlayerHandle> {
    attached_player_in(world, id).or_else(|| {
        let slot = crate::ids::PlayerId::from_index(world.tech().tree_fields(id).player_index as usize)?;
        Roster::Slot(slot).resolve_key(world)
    })
}

pub(crate) struct TreeOwner(pub(crate) TechTreeId);

impl PlayerQuery for TreeOwner {
    type Output = Option<PlayerHandle>;
    fn read(self, world: &crate::World, _: Option<PlayerHandle>) -> Option<PlayerHandle> {
        tree_owner_in(world, self.0)
    }
}

/// Epochs use the owner's research speed. Ordinary nodes use their recorded time.
pub fn build_time(world: &crate::World, node: TechNodeId) -> i32 {
    let s = world.tech();
    let time = s.node_data(node).expect("a loaded tech node's data").fields.build_time;
    let n = s.node(node).expect("a live tech node");
    if !n.is_epoch() {
        return time;
    }
    let owner = TreeOwner(n.fields.tree.expect("live tech tree")).read(world, None);
    let human = world
        .player_by_handle(owner)
        .is_some_and(|p| p.kind.kind == crate::units::player_kind::EeUnitsPlayerKindTag::Human);
    let result = crate::tech::tree::epoch_build_time(i32::from(human), time);
    crate::tech::nodes_capture::epoch_time(&world.shared.recording, human, time, result);
    result
}

/// Tree predicates use only the selected records, including in headless worlds.
impl store::TechStore {
    pub fn is_available(&self, n: TechNodeId) -> bool {
        let Some(t) = self.fields(n).tree else { return false };
        crate::tech::nodes::available_in(self, crate::tech::nodes::Tree(t), n, self.epochs.count)
    }

    pub fn is_obsolete(&self, n: TechNodeId) -> bool {
        let node = self.node(n).expect("a live technology");
        if node.is_epoch() {
            return node.fields.is_obsolete;
        }
        let Some(t) = node.fields.tree else { return false };
        crate::tech::nodes::obsolete_in(self, crate::tech::nodes::Tree(t), n, self.epochs.count)
    }
}

#[path = "tree_lifecycle.rs"]
mod lifecycle;
pub use lifecycle::{copy_database, delete_tree};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;

    use crate::tech::nodes::BoundTree;
    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use std::panic::Location;
    use std::sync::{Arc, Mutex};

    struct TestOwner(Mutex<WorldAccess>);

    impl TestOwner {
        fn new() -> Self {
            Self(Mutex::new(WorldAccess::new(crate::World::new())))
        }
    }

    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.lock().unwrap().read(caller, f);
        }
        fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.0.lock().unwrap().write(caller, f);
        }
    }

    #[test]
    fn a_bound_tree_retains_only_its_world_recording() {
        let mut world = crate::World::new();
        let other = crate::World::new();
        let first = Arc::downgrade(&world.shared.recording);
        let second = Arc::downgrade(&other.shared.recording);
        let id = world.tech_mut().new_tree();
        let tree = BoundTree::resolve(&world, id).unwrap();
        drop((world, other));
        assert!(first.upgrade().is_some());
        assert!(second.upgrade().is_none());
        drop(tree);
        assert!(first.upgrade().is_none());
    }

    #[test]
    fn a_walk_resolves_only_live_tree_generations() {
        let cell = Arc::new(TestOwner::new());
        let owner: &dyn GameWorld = cell.as_ref();
        let (first, second) = owner.update(|w| (w.tech_mut().new_tree(), w.tech_mut().new_tree()));
        let node = owner.update(|w| {
            let s = w.tech_mut();
            let node = s.new_node(false);
            s.fields_mut(node).tree = Some(second);
            node
        });
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(owner.inspect(|w| w.tech().fields(node).is_available));
        // Retiring a tree between walks invalidates the node's binding.
        owner.update(|w| w.tech_mut().remove_tree(second).unwrap());
        owner.update(|w| w.tech_mut().fields_mut(node).is_available = false);
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(!owner.inspect(|w| w.tech().fields(node).is_available));
        owner.update(|w| w.tech_mut().fields_mut(node).tree = Some(first));
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(owner.inspect(|w| w.tech().fields(node).is_available));
        owner.update(|w| w.tech_mut().remove_node(node));
    }

    #[test]
    fn headless_epoch_checks_need_no_game_adapter() {
        let mut s = store::TechStore::default();
        s.epochs.count = 1;
        let tree = s.new_tree();
        let epoch = s.prepare_epoch(tree, 0);
        s.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
        let f = s.fields_mut(epoch);
        f.is_available = true;
        f.is_obsolete = false;
        f.is_researched = false;
        assert!(s.is_available(epoch));
        assert!(!s.is_obsolete(epoch));
        s.fields_mut(epoch).is_obsolete = true;
        assert!(!s.is_available(epoch));
        assert!(s.is_obsolete(epoch));
        s.delete_data(epoch);
        assert!(s.fields(epoch).data.is_none());
    }
    #[test]
    fn an_epoch_reads_its_explicit_owner_before_the_roster_is_installed() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        let mut w = crate::World::new();
        let mut human = Box::new(crate::world::Player::new());
        human.kind.kind = EeUnitsPlayerKindTag::Human;
        let h = w.register_unplaced_player(human);
        let t = w.tech_mut().new_tree();
        let tree = w.tech_mut().tree_mut(t).unwrap();
        tree.player = Some(h);
        tree.player_index = -1;
        let epoch = w.tech_mut().new_node(true);
        let data = w.tech_mut().new_data();
        w.tech_mut().data_mut(data).unwrap().fields.build_time = 321;
        let fields = w.tech_mut().fields_mut(epoch);
        fields.tree = Some(t);
        fields.data = Some(data);
        assert_eq!(TreeOwner(t).read(&w, None), Some(h));
        use crate::app::capture::{record_bytes, tests::recorded_on};
        let bytes = recorded_on("epoch build time", w.shared.recording.clone(), |_| {
            assert_eq!(build_time(&w, epoch), 321);
            w.tech_mut().tree_mut(t).unwrap().player = None;
            assert_eq!(TreeOwner(t).read(&w, None), None);
            assert_eq!(build_time(&w, epoch), 160);
        });
        let expected = [(1, 321), (0, 160)]
            .into_iter()
            .flat_map(|(human, result)| {
                let payload =
                    [6_i32, -1, human, 321, result, 0].into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>();
                record_bytes(u32::from_le_bytes(*b"TNMT"), &payload)
            })
            .collect::<Vec<_>>();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn a_tree_finds_its_epochs_and_nodes() {
        let mut s = store::TechStore::default();
        let tree = s.new_tree();
        let e = s.prepare_epoch(tree, 0);
        let n = s.prepare_node(e);
        assert!(!s.node(n).unwrap().is_epoch() && s.node(e).unwrap().is_epoch());
        s.node_data_mut(e).unwrap().fields.id = TechnologyId::new(3);
        s.lists_mut(e).unwrap().nodes.insert(TechnologyId::new(2), n);
        s.tree_fields_mut(tree).epochs_mut().extend([e, e, e]);
        assert_eq!(s.tree_get(tree, TechnologyId::new(3)), Some(e));
        assert_eq!(s.tree_get(tree, TechnologyId::new(2)), Some(n));
        assert_eq!(s.tree_get(tree, TechnologyId::new(1)), None);
    }

    #[test]
    fn a_tree_s_epochs() {
        let e = store::TechStore::default().new_node(true);
        let mut t = EeTechTreeFields::default();
        assert_eq!(t.epochs().len(), 0);
        assert_eq!(t.epoch(0), None);
        t.epochs_mut().push(e);
        assert_eq!((t.epochs().len(), t.epoch(0), t.epoch(1), t.epoch(-1)), (1, Some(e), None, None));
        assert_eq!(t.take_epochs(), vec![e]);
        assert!(t.epochs.is_none());
    }

    #[test]
    fn two_world_owners_isolate_store_and_tree_object_queries_without_global_hooks() {
        use crate::tech::{nodes::EeTechTreeRecord, tech_ids};

        let first = TestOwner::new();
        let second = TestOwner::new();
        let setup = |owner: &dyn GameWorld, (cur_epoch, food_cost): (i32, i32), title: i32| {
            let (tree, epoch, node) = owner.update(|world| {
                let s = world.tech_mut();
                s.begin_database();
                let db = s.global_tree();
                let e = s.prepare_epoch(db, 1);
                s.load_database_epoch(
                    e,
                    tech_ids::DatabaseEntry {
                        record: EeTechTreeRecord { id: 1, title_id: title, ..Default::default() },
                        classes: vec![],
                        button: None,
                    },
                );
                let n = s.prepare_node(e);
                s.load_database_node(
                    n,
                    tech_ids::DatabaseEntry {
                        record: EeTechTreeRecord {
                            id: 1074,
                            cost2: food_cost,
                            build_time: food_cost + 10,
                            ..Default::default()
                        },
                        classes: vec![crate::ids::ClassId::new(17)],
                        button: None,
                    },
                );
                s.index_database_node(e, 1, n);
                s.finish_database(db, cur_epoch + 2);
                s.tree_fields_mut(db).current_epoch = cur_epoch;
                s.civ_mut().powers_category = food_cost as u32;
                (db, e, n)
            });
            let player_key = owner.update(|w| {
                let slot = crate::ids::PlayerId::new(1).expect("player slot 1");
                let mut player = Box::new(crate::world::Player::new());
                player.objects.technologies = Some(tree);
                let key = w.name_player(&mut player);
                w.set_player(slot, player);
                key
            });
            (tree, epoch, node, player_key)
        };

        let (tree_a, _epoch_a, node_a, player_a) = setup(&first, (2, 120), 41001);
        let (tree_b, _epoch_b, node_b, player_b) = setup(&second, (5, 340), 42001);
        // Independent arenas allocate identical generational IDs, proving queries stay scoped to `owner`.
        assert_eq!(tree_a, tree_b);
        assert_eq!(node_a, node_b);

        for (store, expected) in [(&first, (4, 41001, 120)), (&second, (7, 42001, 340))] {
            (store as &dyn GameWorld).inspect(|world| {
                let titles = world.tech().epoch_titles();
                assert_eq!((titles.count, titles.title_id(1), world.tech().civ_tables().powers_category), expected);
            });
        }

        for (owner, player, tree, node, epoch, cost) in
            [(&first, player_a, tree_a, node_a, 2, 120), (&second, player_b, tree_b, node_b, 5, 340)]
        {
            (owner as &dyn GameWorld).inspect(|world| {
                let s = world.tech();
                let player = world.player_by_handle(player).unwrap();
                assert_eq!(player.objects.technologies, Some(tree));
                assert_eq!(s.epoch_of(TechnologyId::new(1074)), 1);
                assert_eq!(s.tree_fields(tree).current_epoch, epoch);
                assert_eq!(s.tree_get(tree, TechnologyId::new(1074)), Some(node));
                let fields = &s.node_data(node).unwrap().fields;
                assert_eq!(fields.costs[2], cost);
                assert_eq!(fields.build_time, cost + 10);
            });
        }

        // Mutating `first` leaves `second` untouched.
        (&first as &dyn GameWorld).update(|world| {
            let s = world.tech_mut();
            s.fields_mut(node_a).is_researched = true;
            s.tree_fields_mut(tree_a).current_epoch = 3;
        });
        let state = |owner: &dyn GameWorld| {
            owner.inspect(|world| {
                let s = world.tech();
                (s.fields(node_a).is_researched, s.tree_fields(tree_a).current_epoch)
            })
        };
        assert_eq!(state(&first), (true, 3));
        assert_eq!(state(&second), (false, 5));
    }
}
