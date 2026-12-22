//! The tech tree's objects (player/tech lane, round 3; sim-records lane): the nodes and epochs, their data and an
//! epoch's lists are owned by the world's tech store (store.rs) and named by [`TechNodeId`]; a tree's epoch list
//! (`mEpochs`, was a C++ vector of owners) holds the epochs' ids. The store resolves a node's epoch from the id tables
//! (tech_ids.rs), then the epoch itself or one of its nodes.
//!
//! Player-tree construction, copying and destruction live in tree_lifecycle.rs.
#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::ids::{PlayerHandle, TechNodeId, TechTreeId};
use crate::tech::nodes::EeTechTreeFields;
use crate::tech::store;
use crate::units::{player::PlayerQuery, player_units::Roster, upgrade_media::ButtonAsset};
use crate::world::unit_class_fields::ButtonHandle;

/// The handle of a node passed through an integer host argument ([`TechNodeId::to_raw`]; 0 for none).
pub fn handle(n: Option<TechNodeId>) -> i64 {
    n.map_or(0, |n| n.to_raw() as i64)
}

/// The node an integer host argument names ([`handle`]; None for 0).
pub fn from_handle(h: i64) -> Option<TechNodeId> {
    TechNodeId::from_raw(h as u64)
}

impl store::TechStore {
    pub fn delete_data(&mut self, node: TechNodeId) {
        if let Some(data) = self.fields_mut(node).mData.take() {
            self.remove_data(data);
        }
    }
}

impl EeTechTreeFields {
    /// `mEpochs`: the epochs, in order.
    pub fn epochs(&self) -> &[TechNodeId] {
        self.mEpochs.as_deref().map_or(&[], |v| v.as_slice())
    }
    /// The epoch list to change (made on first use).
    pub fn epochs_mut(&mut self) -> &mut Vec<TechNodeId> {
        self.mEpochs.get_or_insert_with(Box::default)
    }
    /// `&mEpochs[i]` (None past the list).
    pub fn epoch(&self, i: i64) -> Option<TechNodeId> {
        usize::try_from(i).ok().and_then(|i| self.epochs().get(i).copied())
    }
    /// The epoch list taken out of the tree (its destructor frees the epochs, in order).
    pub fn take_epochs(&mut self) -> Vec<TechNodeId> {
        self.mEpochs.take().map_or_else(Vec::new, |v| *v)
    }
}

/// A tree's integer handle (the tree bodies' and the walks' argument: its id's `to_raw`; 0 for none).
pub fn tree_raw(tree: Option<TechTreeId>) -> usize {
    tree.map_or(0, |t| t.to_raw() as usize)
}

/// Staged live trees carry an explicit player. A standalone tree can
/// instead be linked by slot, provided the player points back to this
/// tree. This needs neither terrain nor a published roster.
pub(crate) fn attached_player_in(world: &crate::World, id: TechTreeId) -> Option<PlayerHandle> {
    let tree = world.tech().tree_fields(id);
    let handle = PlayerHandle::from_raw(tree.mPlayer.raw());
    if handle.is_some() || !world.standalone_match() {
        return handle;
    }
    crate::ids::PlayerId::from_index(tree.mPlayerIndex as usize)
        .and_then(|slot| world.player(slot))
        .filter(|p| p.objects.mTechnologies == Some(id))
        .map(|p| p.handle())
}

/// Queries which also permit lookup through the active roster.
pub fn tree_owner_in(world: &crate::World, id: TechTreeId) -> Option<PlayerHandle> {
    attached_player_in(world, id)
        .or_else(|| Roster::Slot(world.tech().tree_fields(id).mPlayerIndex as usize).resolve_key(world))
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
    let time = s.node_data(node).expect("a loaded tech node's data").fields.mBuildTime;
    let n = s.node(node).expect("a live tech node");
    if !n.is_epoch() {
        return time;
    }
    let owner = TreeOwner(n.fields.mTree.expect("live tech tree")).read(world, None);
    let human = i32::from(
        world
            .player_by_handle(owner)
            .is_some_and(|p| p.kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Human),
    );
    let result = crate::tech::tree::epoch_build_time(human, time);
    crate::tech::nodes_capture::node_walk(world, 6, None, human, time, result);
    result
}

/// Resolve the requested class and emit the media decision from one snapshot.
/// Slot zero and out-of-range indices do not name a class.
pub fn needed_unit_media(world: &crate::World, node: TechNodeId) -> Option<i32> {
    let s = world.tech();
    let n = s.fields(node);
    let unit_class = s.node_data(node).expect("loaded technology").fields.mUnitClass;
    let tree = s.tree_fields(n.mTree.expect("live tech tree"));
    let family = u16::try_from(unit_class)
        .ok()
        .filter(|&id| id != 0)
        .and_then(|id| world.class(crate::ids::ClassId::new(id)))
        .map(|c| c.fields.mFamily as i32);
    let needed = crate::tech::tree::needs_unit_media(
        family.is_some(),
        family.unwrap_or(-1),
        n.mScenEditorObsoleted,
        n.mObsoleteEpoch,
        tree.mStartEpoch,
    );
    crate::tech::nodes_capture::node_walk(world, 10, Some(node), unit_class, family.unwrap_or(-1), i32::from(needed));
    needed.then_some(unit_class)
}

/// A technology's class list stays fixed for this change. Each media callback
/// may replace the player, the button, or the loaded state of a later class.
#[derive(Default)]
pub(crate) struct ClassButtons {
    remaining: Option<std::vec::IntoIter<u32>>,
    // Keep the selected handle across release. Resolve its asset only
    // after the callback, which can replace the database.
    pending: Option<ButtonHandle>,
}

pub struct ButtonSwap {
    asset: ButtonAsset,
    load: bool,
}

impl ButtonSwap {
    pub(crate) fn apply(self) {
        self.asset.apply(self.load);
    }
}

impl ClassButtons {
    pub(crate) fn next(
        &mut self,
        world: &crate::World,
        id: TechNodeId,
        replacement: Option<u32>,
    ) -> Option<ButtonSwap> {
        let step = |handle, load| ButtonSwap { asset: ButtonAsset::read(world.data(), handle), load };
        if let Some(new) = self.pending.take() {
            return Some(step(new, true));
        }
        let store = world.tech();
        let classes = self.remaining.get_or_insert_with(|| {
            store.node_data(id).map(|d| d.unit_classes().to_vec()).unwrap_or_default().into_iter()
        });
        for class in classes {
            let node = store.fields(id);
            let player = match replacement {
                Some(_) => node.mTree.and_then(|tree| tree_owner_in(world, tree)),
                None => tree_owner_in(world, node.mTree.expect("player tree")),
            };
            if !player.is_some_and(|player| crate::units::player_body::has_loaded_buttons(world, player, class)) {
                continue;
            }
            let new = replacement
                .map_or(ButtonHandle::NONE, |index| ButtonHandle::from_raw(world.data.button_handle(index as usize)));
            if !node.mButton.is_null() {
                self.pending = (!new.is_null()).then_some(new);
                return Some(step(node.mButton, false));
            }
            if !new.is_null() {
                return Some(step(new, true));
            }
        }
        None
    }
}

/// A node can snapshot its own media immediately. An epoch must release
/// its classes first, keeping the live list visible to every callback.
pub enum MediaUnload {
    Epoch { node: TechNodeId, classes: Vec<i32> },
    Node(crate::tech::node_media::NodeMedia),
}

impl MediaUnload {
    fn node(store: &store::TechStore, node: TechNodeId) -> Option<crate::tech::node_media::NodeMedia> {
        store.tree(store.fields(node).mTree?)?;
        Some(crate::tech::node_media::NodeMedia::read(store, node))
    }

    pub fn read(store: &store::TechStore, node: TechNodeId) -> Option<Self> {
        match store.lists(node) {
            Some(lists) => Some(Self::Epoch { node, classes: lists.loaded.clone() }),
            None => Self::node(store, node).map(Self::Node),
        }
    }

    pub(super) fn finish_epoch(
        store: &mut store::TechStore,
        node: TechNodeId,
    ) -> Option<crate::tech::node_media::NodeMedia> {
        store.lists_mut(node).expect("an epoch's lists").loaded.clear();
        Self::node(store, node)
    }

    #[cfg(not(test))]
    pub fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        use super::node_media::MediaWalk;
        let walk = match self {
            Self::Node(media) => MediaWalk::Ready(media),
            Self::Epoch { node, classes } => {
                for class in classes {
                    crate::units::host_fwd::player_class_media(
                        owner,
                        PlayerHandle::opt_u64(player),
                        class,
                        crate::units::upgrade_media::Request::Unload,
                        sim_world,
                    );
                }
                MediaWalk::AfterClasses(node)
            }
        };
        walk.apply(owner, player, false, sim_world);
    }
}

/// Tree predicates use only the selected records, including in headless worlds.
impl store::TechStore {
    pub fn is_available(&self, n: TechNodeId) -> bool {
        let Some(t) = self.fields(n).mTree else { return false };
        crate::tech::nodes::available_in(self, crate::tech::nodes::Tree(t), n, self.epochs.count)
    }

    pub fn is_obsolete(&self, n: TechNodeId) -> bool {
        let node = self.node(n).expect("a live technology");
        if node.is_epoch() {
            return node.fields.mIsObsolete;
        }
        let Some(t) = node.fields.mTree else { return false };
        crate::tech::nodes::obsolete_in(self, crate::tech::nodes::Tree(t), n, self.epochs.count)
    }
}

#[path = "tree_lifecycle.rs"]
mod lifecycle;
pub use lifecycle::PREHISTORIC_AGE;
#[cfg(not(test))]
pub use lifecycle::{copy_database_in, delete_tree_in};

#[cfg(test)]
mod tests {
    use super::*;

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
    fn unload_keeps_epoch_classes_until_callbacks_finish_and_rechecks_the_tree() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.new_node(true);
        store.fields_mut(epoch).mTree = Some(tree);
        store.lists_mut(epoch).unwrap().loaded = vec![7, 3, 7];
        let Some(MediaUnload::Epoch { node, classes }) = MediaUnload::read(store, epoch) else {
            panic!("epoch unload")
        };
        store.lists_mut(epoch).unwrap().loaded.push(11);
        assert_eq!(classes, [7, 3, 7]);
        assert_eq!(store.lists(epoch).unwrap().loaded, [7, 3, 7, 11]);
        store.remove_tree(tree);
        use crate::tech::node_media::MediaWalk;
        let mut walk = MediaWalk::AfterClasses(node);
        assert!(walk.publish_next(&mut world, false).is_none());
        assert!(matches!(walk, MediaWalk::AfterClasses(_)));
        assert!(world.take_outputs().is_none());
        let store = world.tech_mut();
        assert!(store.lists(epoch).unwrap().loaded.is_empty());
        let stale = store.new_node(false);
        store.fields_mut(stale).mTree = Some(tree);
        assert!(MediaUnload::read(store, stale).is_none());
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
            s.fields_mut(node).mTree = Some(second);
            node
        });
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(owner.inspect(|w| w.tech().fields(node).mIsAvailable));
        // Retiring a tree between walks invalidates the node's binding.
        owner.update(|w| w.tech_mut().remove_tree(second).unwrap());
        owner.update(|w| w.tech_mut().fields_mut(node).mIsAvailable = false);
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(!owner.inspect(|w| w.tech().fields(node).mIsAvailable));
        owner.update(|w| w.tech_mut().fields_mut(node).mTree = Some(first));
        if let Some(tree) = owner.inspect(|world| BoundTree::of_node(world, node)) {
            owner.update(|sim_world| tree.walk_in(owner).make_available(node, sim_world));
        }
        assert!(owner.inspect(|w| w.tech().fields(node).mIsAvailable));
        owner.update(|w| w.tech_mut().remove_node(node));
    }

    #[test]
    fn headless_epoch_checks_need_no_game_adapter() {
        let mut s = store::TechStore::default();
        s.epochs.count = 1;
        let tree = s.new_tree();
        let epoch = s.prepare_epoch(tree, 0);
        s.node_data_mut(epoch).unwrap().fields.mID = 0;
        let f = s.fields_mut(epoch);
        f.mIsAvailable = true;
        f.mIsObsolete = false;
        f.mIsResearched = false;
        assert!(s.is_available(epoch));
        assert!(!s.is_obsolete(epoch));
        s.fields_mut(epoch).mIsObsolete = true;
        assert!(!s.is_available(epoch));
        assert!(s.is_obsolete(epoch));
        s.delete_data(epoch);
        assert!(s.fields(epoch).mData.is_none());
    }
    #[test]
    fn an_epoch_reads_its_explicit_owner_before_the_roster_is_installed() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::units::player_objects::HumanPlayerHandle;
        let mut w = crate::World::new();
        let mut human = Box::new(crate::world::Player::new());
        human.kind.mKind = EeUnitsPlayerKindTag::Human;
        let h = w.register_unplaced_player(human);
        let t = w.tech_mut().new_tree();
        let tree = w.tech_mut().tree_mut(t).unwrap();
        tree.mPlayer = HumanPlayerHandle::from_raw(h.raw());
        tree.mPlayerIndex = -1;
        let epoch = w.tech_mut().new_node(true);
        let data = w.tech_mut().new_data();
        w.tech_mut().data_mut(data).unwrap().fields.mBuildTime = 321;
        let fields = w.tech_mut().fields_mut(epoch);
        fields.mTree = Some(t);
        fields.mData = Some(data);
        assert_eq!(TreeOwner(t).read(&w, None), Some(h));
        assert_eq!(build_time(&w, epoch), 321);
        w.tech_mut().tree_mut(t).unwrap().mPlayer = HumanPlayerHandle::NONE;
        assert_eq!(TreeOwner(t).read(&w, None), None);
        assert_eq!(build_time(&w, epoch), 160);
    }

    #[test]
    fn media_follows_the_owning_world_and_rejects_invalid_class_indices() {
        let mut w = crate::World::new();
        let t = w.tech_mut().new_tree();
        w.tech_mut().tree_fields_mut(t).mStartEpoch = 4;
        let epoch = w.tech_mut().prepare_epoch(t, 0);
        let node = w.tech_mut().prepare_node(epoch);
        w.tech_mut().fields_mut(node).mObsoleteEpoch = 4;
        w.tech_mut().fields_mut(node).mScenEditorObsoleted = false;
        let mut building = crate::world::UnitClass::new();
        building.fields.mFamily = 3;
        w.unit_classes_mut().insert(crate::ids::ClassId::new(1), building);
        for index in [-1, 0, 2, 65537, 1] {
            w.tech_mut().node_data_mut(node).unwrap().fields.mUnitClass = index;
            assert_eq!(needed_unit_media(&w, node), (index == 1).then_some(1));
        }
        w.tech_mut().tree_fields_mut(t).mStartEpoch = 5;
        assert_eq!(needed_unit_media(&w, node), None);
    }

    #[test]
    fn a_tree_finds_its_epochs_and_nodes() {
        let mut s = store::TechStore::default();
        let tree = s.new_tree();
        let e = s.prepare_epoch(tree, 0);
        let n = s.prepare_node(e);
        assert!(!s.node(n).unwrap().is_epoch() && s.node(e).unwrap().is_epoch());
        s.node_data_mut(e).unwrap().fields.mID = 3;
        s.lists_mut(e).unwrap().nodes.insert(2, n);
        s.tree_fields_mut(tree).epochs_mut().extend([e, e, e]);
        assert_eq!(s.tree_get(tree, 3), Some(e));
        assert_eq!(s.tree_get(tree, 2), Some(n));
        assert_eq!(s.tree_get(tree, 1), None);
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
        assert!(t.mEpochs.is_none());
    }

    #[test]
    fn two_world_owners_isolate_store_and_tree_object_queries_without_global_hooks() {
        use crate::tech::{nodes::EeTechTreeRecord, tech_ids};
        use crate::world::unit_class_fields::ButtonHandle;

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
                        record: EeTechTreeRecord { mID: 1, mTitleID: title, ..Default::default() },
                        classes: vec![],
                        button: ButtonHandle::NONE,
                    },
                );
                let n = s.prepare_node(e);
                s.load_database_node(
                    n,
                    tech_ids::DatabaseEntry {
                        record: EeTechTreeRecord {
                            mID: 1074,
                            mCost2: food_cost,
                            mBuildTime: food_cost + 10,
                            ..Default::default()
                        },
                        classes: vec![17],
                        button: ButtonHandle::NONE,
                    },
                );
                s.index_database_node(e, 1, n);
                s.finish_database(db, cur_epoch + 2);
                s.tree_fields_mut(db).mCurrentEpoch = cur_epoch;
                s.civ_mut().powers_category = food_cost as u32;
                (db, e, n)
            });
            let player_addr = owner.update(|w| {
                let slot = crate::ids::PlayerId::new(1).expect("player slot 1");
                let mut player = Box::new(crate::world::Player::new());
                player.objects.mTechnologies = Some(tree);
                let addr = w.name_player(&mut player).raw();
                w.set_player(slot, player);
                addr
            });
            (tree, epoch, node, player_addr)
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
                let player = world.player_by_handle(player as u64).unwrap();
                assert_eq!(player.objects.mTechnologies, Some(tree));
                assert_eq!(s.epoch_of(1074), 1);
                assert_eq!(s.tree_fields(tree).mCurrentEpoch, epoch);
                assert_eq!(s.tree_get(tree, 1074), Some(node));
                let fields = &s.node_data(node).unwrap().fields;
                assert_eq!(fields.mCosts[2], cost);
                assert_eq!(fields.mBuildTime, cost + 10);
            });
        }

        // Mutating `first` leaves `second` untouched.
        (&first as &dyn GameWorld).update(|world| {
            let s = world.tech_mut();
            s.fields_mut(node_a).mIsResearched = true;
            s.tree_fields_mut(tree_a).mCurrentEpoch = 3;
        });
        let state = |owner: &dyn GameWorld| {
            owner.inspect(|world| {
                let s = world.tech();
                (s.fields(node_a).mIsResearched, s.tree_fields(tree_a).mCurrentEpoch)
            })
        };
        assert_eq!(state(&first), (true, 3));
        assert_eq!(state(&second), (false, 5));
    }
}
