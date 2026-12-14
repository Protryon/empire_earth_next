//! Technology queries for the classic Lua hosts. The player and node are already
//! known at the binding, so look them up by typed key, without another player lookup.
use crate::ids::TechNodeId;
use crate::tech::nodes::EeTechNodeOp;
use crate::tech::tree_objects as to;

/// The player's difficulty modifier applies to the final integer value,
/// after each base resource price has been rounded by GetCost.
pub(crate) fn resource_costs(player: &crate::world::PlayerView<'_>, node: TechNodeId, unit_class: i32) -> [i32; 5] {
    let base = (crate::host::game().ee_gamecpp_tech_resource_costs)(node, unit_class);
    let cp = player.computer_fields();
    base.map(|cost| cp.get().scale_cost(cost))
}

pub(super) fn player_node(player: &crate::world::PlayerView<'_>, tech: i32) -> Option<TechNodeId> {
    crate::tech::store::tree_get(player.player().objects.mTechnologies?, tech)
}

pub(in crate::ai) fn available(node: TechNodeId) -> bool {
    to::walk_node(node, EeTechNodeOp::IsAvailable, 0, false, 0) != 0
}
