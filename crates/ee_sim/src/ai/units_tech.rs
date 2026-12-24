//! Technology queries for the classic Lua hosts. The player and node are already
//! known at the binding, so look them up by typed key, without another player lookup.
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechNodeId;
use crate::ids::TechnologyId;

/// The listed price comes from the node's default table. The actual
/// price may use a producer-specific table and emits capture records.
pub(in crate::ai) struct Price {
    paid: [i32; 5],
    listed: [i32; 5],
    scale: crate::cp::player::CostScale,
}

impl Price {
    pub(in crate::ai) fn prepare(
        world: &crate::World,
        player: &crate::world::Player,
        node: TechNodeId,
        unit_class: Option<ClassId>,
    ) -> Self {
        let default = &world.tech().node_data(node).expect("a loaded tech node's data").fields.costs;
        let cost = crate::tech::pricing::PreparedCost::in_world(world, node, unit_class);
        Self {
            paid: ResourceType::STOCKED.map(|r| cost.resource(world, r, 1.0)),
            listed: std::array::from_fn(|i| default[i + 2]),
            scale: player.computer().expect("computer player").fields.cost_scale(),
        }
    }
    pub(in crate::ai) fn paid(&self) -> [i32; 5] {
        self.paid.map(|cost| self.scale.apply(cost))
    }
    pub(super) fn amounts(self) -> ([i32; 5], [i32; 5]) {
        (self.paid(), self.listed.map(|cost| self.scale.apply(cost)))
    }
}

pub(in crate::ai) fn player_node_in(
    world: &crate::World,
    player: &crate::world::PlayerView<'_>,
    tech: TechnologyId,
) -> Option<TechNodeId> {
    world.tech().tree_get(player.player().objects.technologies?, tech)
}
