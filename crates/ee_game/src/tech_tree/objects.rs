//! The tech tree's objects read and changed (player/tech lane, round 3; sim-records lane): a tree is its Rust record
//! (an address, for now), a node or an epoch is a [`TechNodeId`] into the world's tech store (ee_sim tech store.rs,
//! made and freed by tree_objects.rs); the virtual members the original dispatched on the class (an epoch's
//! GetIsObsolete, GetCost, GetBuildTime, LoadMedia and UnloadMedia, its destructor) dispatch here on whether the node
//! has an epoch's lists.

use ee_sim::ids::{TechNodeId, TechTreeId};
use ee_sim::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeFields};
use ee_sim::tech::tree_objects as to;
use ee_sim::units::player_objects::HumanPlayerHandle;

use crate::gamecpp::P;

/// The tree a host handle names ([`TechTreeId::to_raw`]; None for 0).
pub(crate) fn tree_id(tree: P) -> Option<TechTreeId> {
    TechTreeId::from_raw(tree as u64)
}

/// The live tree a host handle names.
pub(crate) fn live_tree(tree: P) -> TechTreeId {
    tree_id(tree).expect("a live tech tree")
}

/// Reads a live tree's fields in a short window (no host calls inside `f`).
#[track_caller]
pub(crate) fn with_tree<R>(tree: P, f: impl FnOnce(&EeTechTreeFields) -> R, sim_world: &ee_sim::World) -> R {
    let id = live_tree(tree);
    f(sim_world.tech().tree_fields(id))
}

/// Mutates a live tree's fields in a short window (no host calls inside `f`).
#[allow(dead_code)]
#[track_caller]
pub(crate) fn with_tree_mut<R>(
    tree: P,
    f: impl FnOnce(&mut EeTechTreeFields) -> R,
    sim_world: &mut ee_sim::World,
) -> R {
    let id = live_tree(tree);
    f(sim_world.tech_mut().tree_fields_mut(id))
}

/// The node a UI or host handle names ([`TechNodeId::to_raw`]; None for 0).
pub(crate) fn node_of_handle(handle: usize) -> Option<TechNodeId> {
    TechNodeId::from_raw(handle as u64)
}

/// A node's UI or host handle (0: none).
pub(crate) fn handle_of(node: Option<TechNodeId>) -> usize {
    node.map_or(0, |n| n.to_raw() as usize)
}

/// The node a UI or host handle names (the callers pass a live one).
#[cfg(not(test))]
pub(crate) fn live(handle: usize) -> TechNodeId {
    node_of_handle(handle).expect("a live tech node")
}

/// The node's record (a copy).
#[track_caller]
pub(crate) fn nf(node: TechNodeId, sim_world: &ee_sim::World) -> EeTechNodeFields {
    *sim_world.tech().fields(node)
}

/// Whether the node has data.
pub(crate) fn has_data(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    nf(node, sim_world).mData.is_some()
}

/// The node's data's record (a copy; the node has data: the load made it).
#[track_caller]
pub(crate) fn nd(node: TechNodeId, sim_world: &ee_sim::World) -> EeTechNodeDataFields {
    sim_world.tech().node_data(node).expect("a loaded tech node's data").fields
}

/// The research command's icon.
#[cfg(not(test))]
pub(crate) fn button(node: TechNodeId, sim_world: &ee_sim::World) -> P {
    nf(node, sim_world).mButton.raw()
}

/// `Get(id)`.
pub(crate) fn get(tree: P, id: i32, sim_world: &ee_sim::World) -> Option<TechNodeId> {
    let tree = tree_id(tree)?;
    sim_world.tech().tree_get(tree, id)
}

/// `tree->Get(id)->mData` (a copy; the callers ask for the tree's own node, which has data).
#[cfg_attr(test, allow(dead_code))] // the screens' (not built for the tests)
pub(crate) fn tree_data(tree: P, id: i32, sim_world: &ee_sim::World) -> EeTechNodeDataFields {
    nd(get(tree, id, sim_world).expect("the tree's tech node"), sim_world)
}

/// The player's tree (`mTechnologies`; 0 without one).
pub(crate) fn player_tree(player: P, sim_world: &ee_sim::World) -> P {
    if player == 0 {
        return 0;
    }
    {
        sim_world
            .player_id_of_addr(player)
            .and_then(|id| sim_world.player(id))
            .map_or(0, |p| to::tree_raw(p.objects.mTechnologies))
    }
}

/// The virtual `GetIsAvailable` (an epoch's answer is the walk's too).
#[cfg(not(test))]
pub(crate) fn is_available(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    sim_world.tech_available(node)
}

/// The virtual `GetCost`: an epoch's or a node's.
pub fn ee_gamecpp_tech_obj_cost(
    node: TechNodeId,
    resource: i32,
    unit_class: i32,
    scale: f32,
    sim_world: &ee_sim::World,
) -> i32 {
    ee_sim::tech::pricing::PreparedCost::in_world(sim_world, node, unit_class).resource(sim_world, resource, scale)
}

/// The virtual `LoadMedia` (`load`) and `UnloadMedia`: an epoch's (its buildings' unit classes, then its own), a
/// node's walk.
pub fn ee_gamecpp_tech_obj_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    node: TechNodeId,
    player: HumanPlayerHandle,
    load: bool,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(test)]
    if !load {
        return;
    }
    enum MediaPlan {
        #[cfg(not(test))]
        Unload(to::MediaUnload),
        Epoch(Vec<TechNodeId>),
        Node(ee_sim::tech::node_media::NodeMedia),
    }
    let plan = (|world: &ee_sim::World| {
        let store = world.tech();
        #[cfg(not(test))]
        if !load {
            return to::MediaUnload::read(store, node).map(MediaPlan::Unload);
        }
        if store.lists(node).is_some() {
            Some(MediaPlan::Epoch(store.epoch_nodes(node)))
        } else {
            store.fields(node).mTree?;
            Some(MediaPlan::Node(ee_sim::tech::node_media::NodeMedia::read(store, node)))
        }
    })(sim_world);
    match plan {
        #[cfg(not(test))]
        Some(MediaPlan::Unload(media)) => {
            media.apply(owner, ee_sim::ids::PlayerHandle::from_raw(player.raw()), sim_world)
        }
        Some(MediaPlan::Epoch(nodes)) => {
            super::host::ee_gamecpp_tech_epoch_load_media(owner, node, player.raw(), nodes, sim_world)
        }
        Some(MediaPlan::Node(media)) => {
            media.apply(owner, ee_sim::ids::PlayerHandle::from_raw(player.raw()), true, sim_world)
        }
        None => (),
    }
}

/// `GetUnitClass(i)`: the node data's unit class `i`, its default class past the end.
#[cfg(not(test))]
pub(crate) fn unit_class(node: TechNodeId, i: usize, sim_world: &ee_sim::World) -> i32 {
    sim_world.tech().node_data(node).map_or(0, |d| d.unit_class(i))
}

/// The database's global tech tree (`gTechTree`, owned by the world's tech store).
#[cfg(not(test))]
pub(crate) fn global_tree(sim_world: &mut ee_sim::World) -> P {
    let id = sim_world.tech().existing_global_tree().unwrap_or_else(|| sim_world.tech_mut().global_tree());
    id.to_raw() as P
}

/// The saved game's version.
#[cfg(not(test))]
pub(crate) fn save_version() -> (u32, u32) {
    use crate::gamecpp::global_objects::{kSaveGameMajorVersion, kSaveGameMinorVersion};
    (kSaveGameMajorVersion, kSaveGameMinorVersion)
}

// ---- the world's reads the tree's bodies make (were EETechTree.cpp's host cases), through the world views

/// `gUnitClassTable[i]` (0: none).
pub(crate) fn class_at(i: i64, sim_world: &ee_sim::World) -> P {
    usize::try_from(i)
        .ok()
        .and_then(ee_sim::units::rec::ClassRef::at)
        .and_then(|key| key.resolve(sim_world).map(|c| c.as_handle().raw()))
        .unwrap_or(0)
}

#[cfg(not(test))]
pub(crate) fn class_type(class: P, sim_world: &ee_sim::World) -> i64 {
    {
        ee_sim::units::rec::ClassRef::Handle(ee_sim::ids::UnitClassHandle::from_raw(class))
            .resolve(sim_world)
            .map_or(0, |c| i64::from(c.fields.mUnitType))
    }
}

/// `gWorld.GetPlayer(i)` (0: none).
pub fn world_player(i: i64, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::records::PublishedWorld::from_world(sim_world).at(i)
}

/// The tree's `mCurrentEpoch`.
pub(crate) fn current_epoch(tree: P, sim_world: &ee_sim::World) -> i64 {
    with_tree(tree, |t| t.mCurrentEpoch as i64, sim_world)
}

/// The node's `mIsAllowed`.
pub(crate) fn allowed(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    nf(node, sim_world).mIsAllowed
}

#[cfg(not(test))]
pub(crate) fn tree_depends(tree: TechTreeId, pair: (i32, i32), sim_world: &ee_sim::World) -> bool {
    {
        let s = sim_world.tech();
        let node = s.tree_get(tree, pair.0).expect("the tree's tech node");
        s.node_depends_on(tree, node, pair.1)
    }
}
