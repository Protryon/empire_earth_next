//! Technology queries for the classic Lua hosts. The player and node are already
//! known at the binding, so look them up by typed key, without another player lookup.
use crate::ai::next_game::{EE_AI_NEXT_HOST_EPOCH_COUNT, EE_AI_NEXT_HOST_NODE_TEST};
use crate::ids::TechNodeId;
use crate::tech::nodes::EeTechNodeOp;
use crate::tech::tree_objects as to;

pub(super) fn player_node(player: &crate::world::PlayerView<'_>, tech: i32) -> Option<TechNodeId> {
    crate::tech::store::tree_get(player.player().objects.mTechnologies?, tech)
}

pub(super) fn available(node: TechNodeId) -> bool {
    to::walk_node(node, EeTechNodeOp::IsAvailable, 0, false, 0) != 0
}

/// The next host's operation `op`, `None` for the others.
pub(crate) fn next(op: i32, a: i64, b: i64) -> Option<i64> {
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    Some(match op {
        EE_AI_NEXT_HOST_NODE_TEST => {
            i64::from(to::from_handle(a).is_some_and(|n| if b != 0 { to::is_obsolete(n) } else { available(n) }))
        }
        EE_AI_NEXT_HOST_EPOCH_COUNT => crate::tech::tech_ids::epoch_count() as i64,
        _ => return None,
    })
}
