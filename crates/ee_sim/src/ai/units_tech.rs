//! Technology queries for the classic Lua hosts. The player and node are already
//! known at the binding, so look them up by typed key, without another player lookup.
use crate::cp::Selection;
use crate::ids::TechNodeId;

/// The listed price comes from the node's default table. The actual
/// price may use a producer-specific table and emits capture records.
pub(in crate::ai) struct Price {
    paid: crate::tech::pricing::PreparedCost,
    listed: [i32; 5],
    scale: crate::cp::player::CostScale,
}

impl Price {
    pub(in crate::ai) fn prepare(
        world: &crate::World,
        player: &crate::world::Player,
        node: TechNodeId,
        unit_class: i32,
    ) -> Self {
        let default = &world.tech().node_data(node).expect("a loaded tech node's data").fields.mCosts;
        Self {
            paid: crate::tech::pricing::PreparedCost::in_world(world, node, unit_class),
            listed: std::array::from_fn(|i| default[i + 2]),
            scale: player.computer().expect("computer player").fields.cost_scale(),
        }
    }
    pub(in crate::ai) fn for_player(me: crate::ai::CpHandle, node: TechNodeId, unit_class: i32) -> Self {
        crate::cp::Owner::Player(me.0)
            .read(|world, player| Self::prepare(world, player, node, unit_class))
            .expect("registered computer player")
    }
    /// Complete GetCost for all five resources before scaling, outside the
    /// world borrow, so capture callbacks are free to inspect the game.
    pub(in crate::ai) fn paid(&self) -> [i32; 5] {
        let base: [i32; 5] = std::array::from_fn(|i| self.paid.resource(i as i32 + 2, 1.0));
        base.map(|cost| self.scale.apply(cost))
    }
    pub(super) fn listed(&self) -> [i32; 5] {
        self.listed.map(|cost| self.scale.apply(cost))
    }
}

#[allow(dead_code)]
pub(in crate::ai) fn player_node_in(
    world: &crate::World,
    player: &crate::world::PlayerView<'_>,
    tech: i32,
) -> Option<TechNodeId> {
    world.tech().tree_get(player.player().objects.mTechnologies?, tech)
}

pub(super) fn player_node(player: &crate::world::PlayerView<'_>, tech: i32) -> Option<TechNodeId> {
    crate::tech::store::tree_get(player.player().objects.mTechnologies?, tech)
}
