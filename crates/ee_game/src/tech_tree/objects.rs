//! The tech tree's objects read and changed (player/tech lane, round 3; sim-records lane): a tree is a [`TechTreeId`]
//! and a node or an epoch a [`TechNodeId`] into the world's tech store (ee_sim tech store.rs,
//! made and freed by tree_objects.rs); the virtual members the original dispatched on the class (an epoch's
//! GetIsObsolete, GetCost, GetBuildTime, LoadMedia and UnloadMedia, its destructor) dispatch here on whether the node
//! has an epoch's lists.

use ee_sim::game_ids::ResourceType;
use ee_sim::ids::{PlayerHandle, PlayerKey, TechNodeId, TechTreeId, TechnologyId, UnitClassHandle};
use ee_sim::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeFields};

/// The tree of a caller that needs one: a player without a tree has no place there.
pub(crate) fn live_tree(tree: impl Into<Option<TechTreeId>>) -> TechTreeId {
    tree.into().expect("a live tech tree")
}

/// Reads a live tree's fields in a short window (no host calls inside `f`).
#[track_caller]
pub(crate) fn with_tree<R>(
    tree: impl Into<Option<TechTreeId>>,
    f: impl FnOnce(&EeTechTreeFields) -> R,
    sim_world: &ee_sim::World,
) -> R {
    let id = live_tree(tree);
    f(sim_world.tech().tree_fields(id))
}

/// Mutates a live tree's fields in a short window (no host calls inside `f`).
#[allow(dead_code)]
#[track_caller]
pub(crate) fn with_tree_mut<R>(
    tree: impl Into<Option<TechTreeId>>,
    f: impl FnOnce(&mut EeTechTreeFields) -> R,
    sim_world: &mut ee_sim::World,
) -> R {
    let id = live_tree(tree);
    f(sim_world.tech_mut().tree_fields_mut(id))
}

/// The node's record (a copy).
#[track_caller]
pub(crate) fn nf(node: TechNodeId, sim_world: &ee_sim::World) -> EeTechNodeFields {
    *sim_world.tech().fields(node)
}

/// Whether the node has data.
pub(crate) fn has_data(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    nf(node, sim_world).data.is_some()
}

/// The node's data's record (a copy; the node has data: the load made it).
#[track_caller]
pub(crate) fn nd(node: TechNodeId, sim_world: &ee_sim::World) -> EeTechNodeDataFields {
    sim_world.tech().node_data(node).expect("a loaded tech node's data").fields
}

/// The research command's icon.
#[cfg(not(test))]
pub(crate) fn button(node: TechNodeId, sim_world: &ee_sim::World) -> Option<ee_sim::ids::ButtonHandle> {
    nf(node, sim_world).button
}

/// `Get(id)`.
pub(crate) fn get(
    tree: impl Into<Option<TechTreeId>>,
    id: TechnologyId,
    sim_world: &ee_sim::World,
) -> Option<TechNodeId> {
    sim_world.tech().tree_get(tree.into()?, id)
}

/// `tree->Get(id)->mData` (a copy; the callers ask for the tree's own node, which has data).
#[cfg_attr(test, allow(dead_code))] // the screens' (not built for the tests)
pub(crate) fn tree_data(
    tree: impl Into<Option<TechTreeId>>,
    id: TechnologyId,
    sim_world: &ee_sim::World,
) -> EeTechNodeDataFields {
    nd(get(tree, id, sim_world).expect("the tree's tech node"), sim_world)
}

/// The player's tree (`technologies`).
pub(crate) fn player_tree(player: impl PlayerKey, sim_world: &ee_sim::World) -> Option<TechTreeId> {
    player
        .key()
        .and_then(|player| sim_world.player_id_of_addr(player))
        .and_then(|id| sim_world.player(id))
        .and_then(|p| p.objects.technologies)
}

/// The virtual `GetIsAvailable` (an epoch's answer is the walk's too).
#[cfg(not(test))]
pub(crate) fn is_available(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    sim_world.tech_available(node)
}

/// The virtual `GetCost`: an epoch's or a node's.
pub fn tech_obj_cost(
    node: TechNodeId,
    resource: ResourceType,
    unit_class: i32,
    scale: f32,
    sim_world: &ee_sim::World,
) -> i32 {
    ee_sim::tech::pricing::PreparedCost::in_world(sim_world, node, unit_class).resource(sim_world, resource, scale)
}

/// `GetUnitClass(i)`: the node data's unit class `i`, its default class past the end.
#[cfg(not(test))]
pub(crate) fn unit_class(node: TechNodeId, i: usize, sim_world: &ee_sim::World) -> i32 {
    sim_world.tech().node_data(node).map_or(0, |d| d.unit_class(i))
}

/// The database's global tech tree (`gTechTree`, owned by the world's tech store).
#[cfg(not(test))]
pub(crate) fn global_tree(sim_world: &mut ee_sim::World) -> TechTreeId {
    sim_world.tech().existing_global_tree().unwrap_or_else(|| sim_world.tech_mut().global_tree())
}

/// The saved game's version.
#[cfg(not(test))]
pub(crate) fn save_version() -> (u32, u32) {
    use crate::gamecpp::global_objects::{kSaveGameMajorVersion, kSaveGameMinorVersion};
    (kSaveGameMajorVersion, kSaveGameMinorVersion)
}

// ---- the world's reads the tree's bodies make (were EETechTree.cpp's host cases), through the world views

/// `gUnitClassTable[i]`.
pub(crate) fn class_at(i: i64, sim_world: &ee_sim::World) -> Option<UnitClassHandle> {
    usize::try_from(i)
        .ok()
        .and_then(ee_sim::units::rec::ClassRef::at)
        .and_then(|key| key.resolve(sim_world).map(|c| c.as_handle()))
}

/// `gWorld.GetPlayer(i)` (0: none).
pub(crate) fn published_player(i: i64, sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    crate::gamecpp::records::PublishedWorld::from_world(sim_world).at(i)
}

/// The tree's `current_epoch`.
pub(crate) fn current_epoch(tree: impl Into<Option<TechTreeId>>, sim_world: &ee_sim::World) -> i64 {
    with_tree(tree, |t| t.current_epoch as i64, sim_world)
}

/// The node's `is_allowed`.
pub(crate) fn allowed(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    nf(node, sim_world).is_allowed
}

#[cfg(not(test))]
pub(crate) fn tree_depends(tree: TechTreeId, pair: (TechnologyId, TechnologyId), sim_world: &ee_sim::World) -> bool {
    {
        let s = sim_world.tech();
        let node = s.tree_get(tree, pair.0).expect("the tree's tech node");
        s.node_depends_on(tree, node, pair.1)
    }
}
