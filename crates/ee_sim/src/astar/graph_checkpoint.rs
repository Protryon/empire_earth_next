//! Unit-owned graph searches between two passes. The frontier is already
//! priced against the influence at the time of each expansion. Reissuing
//! the route after other units move would compute different costs.
use super::{
    GraphClaim, GraphPlanner, GraphSearch, GraphSearchId, Machine, MachineType, SavedGraph, UnitHandle, FAILED,
};
use crate::World;

impl GraphSearch {
    /// Build a detached machine. Loading a bad archive must not reserve
    /// a graph handle or acquire either of the two walker references.
    pub(in crate::astar) fn restore_route(world: &World, saved: &SavedGraph, unit: UnitHandle) -> Option<Self> {
        let mut walker = None;
        let (spec, load) = GraphClaim::Saved(saved, None).resolve(world, &mut walker)?;
        let load = load?;
        let g = load.saved;
        let actor = world.units().get_by_handle(unit)?;
        let target = (saved.node[1], saved.node[2]);
        let dest = crate::astar::pm_host::sub_sector_at(world, target);
        if walker != Some(unit)
            || load.unit != walker
            || saved.request.is_some()
            || spec.kind != MachineType::LAND
            || !g.found
            || g.flags[FAILED]
            || !(1..=500).contains(&saved.node[7])
            || g.machine[3] <= 0
            || g.machine[4] <= 0
            || g.machine[5] < 0
            || g.goal[9] <= 0
            || g.goal[10] <= 0
            || g.goal[11] != g.goal[15]
            || g.goal[12] != g.goal[16]
            || g.goal[15] <= 0
            || g.goal[16] <= 0
            || !g.weights.into_iter().all(f32::is_finite)
            || !matches!(load.modifier, None | Some(GraphPlanner::EnemyAvoidance(_) | GraphPlanner::WallPlanner(_)))
        {
            return None;
        }
        let mut search = Self::new(spec.kind, spec.count);
        if !search.load_storage(world, g, load.storage) {
            return None;
        }
        search.restore_endpoints(world, g);
        if search.goal.player_id.slot() != actor.rts.player || search.goal.to != dest {
            return None;
        }
        search.modifier = load.modifier;
        search.goal.unit = Some(unit);
        Some(search)
    }

    /// The queue has already validated the live identity of this walker.
    /// Its node and search each hold a reference until completion.
    pub(in crate::astar) fn install_route(mut self, world: &mut World) -> GraphSearchId {
        let planner = self.modifier.take();
        self.bind_planner(world, planner);
        let handle = self.reserve_handle(world);
        world.graph_searches.restore(handle, self);
        handle
    }
}
