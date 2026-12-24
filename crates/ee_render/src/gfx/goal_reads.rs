//! What the goal markers read of the World: the current player's selection, its units, their queued goals as line
//! segments between points on the map. Making a marker can change the selection, so every read takes the group's id and
//! resolves its units again.

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::ids::{GroupId, PlayerId, UnitId};
use ee_sim::world::{Unit, WorldView};
use ee_sim::World;

use crate::gfx::effect_world::outer_part;
use crate::gfx::goal_markers::{EeGfxGoalPlayer, EeGfxGoalStep, EeGfxGoalUnit, GoalKind, GoalSegment};

fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint { x: t.x(), y: t.y(), z: t.z() }
}

fn selected_unit(world: &World, group: GroupId, index: u32) -> &Unit {
    let group = world.groups().get(group).expect("live marker selection");
    let handle = group.units[index as usize];
    world.units().get_by_handle(handle).expect("live selected unit")
}

pub(super) fn player_count(world: &World) -> u32 {
    WorldView::from_world(world).expect("live marker world").num_players() as u32
}

pub(super) fn selection(world: &World) -> (PlayerId, Option<GroupId>, EeGfxGoalPlayer) {
    let view = WorldView::from_world(world).expect("live marker world");
    let id = view.current_player_id().expect("live marker player");
    let player = view.current_player().expect("live marker player");
    let group = player.selected_group_id();
    let epoch = player.tech_tree_in(world).map_or(0, |t| t.current_epoch());
    let facts = EeGfxGoalPlayer {
        late_epoch: world.tech().era(epoch as i32) >= Some(ee_data::era::Era::AtomicWw2),
        shift_mode: player.player().fields.shift_mode,
        unit_count: group.and_then(|id| world.group_len(id)).unwrap_or(0) as u32,
    };
    (id, group, facts)
}

pub(super) fn unit(group: GroupId, index: u32, world: &World) -> EeGfxGoalUnit {
    let unit = selected_unit(world, group, index);
    let class = &world.class(unit.unit.unit_class.expect("marker class id")).expect("live marker class").fields;
    let on_tile = unit.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
    EeGfxGoalUnit {
        category: class.category,
        unit_type: class.unit_type as u32,
        air_traffic_type: class.air_traffic_type as i32,
        on_tile,
        held: unit.complex.container.is_some(),
        queue_count: if unit.rts.object_kind.value == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            unit.goal_queue_count() as u32
        } else {
            0
        },
    }
}

pub(super) fn goal_count(group: GroupId, index: u32, queue: u32, world: &World) -> u32 {
    let unit = selected_unit(world, group, index);
    let goals = unit.owned_goal_queue(queue as usize).expect("live goal queue");
    let sites = if queue == 0 { queued_build_sites(world, unit).count() } else { 0 };
    (goals.len() + sites) as u32
}

pub(super) fn goal(group: GroupId, segment: GoalSegment, world: &World) -> EeGfxGoalStep {
    let unit = selected_unit(world, group, segment.unit);
    goal_step(world, unit, segment).expect("live goal marker queue, endpoints and target")
}

/// Shift builds become goals only when a worker starts the next site. Project
/// the remaining sites after the primary queue, in the same order as PopBuildTarget.
/// The renderer already gates a citizen's waypoints on Shift.
fn queued_build_sites<'a>(world: &'a World, unit: &'a Unit) -> impl Iterator<Item = Ge3DPoint> + 'a {
    unit.complex.citizen_build_queue.iter().flatten().filter_map(|&id| {
        let site = world.units().get(id)?;
        if !site.rts.is_valid || site.rts.is_queued_for_delete {
            return None;
        }
        let mut at = position(&site.physical_model.location);
        goal_target(world, id, &mut at)?;
        Some(at)
    })
}

/// Project the entire segment before creating any marker effects.
fn goal_step(world: &World, unit: &Unit, segment: GoalSegment) -> Option<EeGfxGoalStep> {
    use ee_sim::units::goal_calls;
    let queue = unit.owned_goal_queue(segment.queue as usize)?;
    let goal = queue.goal(segment.goal as usize).flatten();
    let kind = world.goals().get(goal).map_or(0, |r| i64::from(r.kind));
    let mut step = EeGfxGoalStep { kind: GoalKind::of(kind), ..Default::default() };
    if step.kind == GoalKind::Location && goal_calls::location_goal_of_in(world, goal).auto_waypoint {
        step.auto_waypoint = true;
        return Some(step);
    }
    let location = |index: u32| {
        let index = index as usize;
        if let Some(g) = queue.goal(index) {
            let [x, y, z] = goal_calls::visual_location_in(world, g);
            return Some(Ge3DPoint { x, y, z });
        }
        queued_build_sites(world, unit).nth(index.checked_sub(queue.len())?)
    };
    step.to = location(segment.goal)?;
    if matches!(step.kind, GoalKind::LoadGarrison | GoalKind::AttackUnit) {
        step.has_target = true;
        step.target = goal_calls::visual_target_in(world, goal);
    }
    step.from = match segment.previous {
        Some(index) if queue.goal(index as usize) != Some(None) => location(index)?,
        _ => {
            let at = if segment.on_tile { unit } else { world.units().get(unit.complex.container?)? };
            position(&at.physical_model.location)
        }
    };
    if let Some(target) = segment.target(&step) {
        step.target = Some(goal_target(world, target, &mut step.to)?);
    }
    Some(step)
}

/// A placed target's outer part; a land building's: the goal's point on its centre's tile corner.
fn goal_target(world: &World, target: UnitId, to: &mut Ge3DPoint) -> Option<UnitId> {
    let units = world.units();
    let unit = units.get(target)?;
    let outer = if unit.rts.tile_node.is_some() { outer_part(units, target) } else { target };
    let part = units.get(outer)?;
    if let Some(class) = part
        .unit
        .unit_class
        .and_then(|id| world.class(id))
        .filter(|class| ee_sim::units::cls_dispatch::is_land_building(class.fields.category))
    {
        if part.rts.tile_node.is_some() {
            let at = &units.get(part.unit.complex_unit?)?.physical_model.location;
            to.x = at.x();
            to.y = at.y();
        }
        let size = class.fields.tile_size as f32;
        to.x = to.x + size * 0.5 - 0.25;
        to.y = to.y - size * 0.5 + 0.25;
    }
    Some(outer)
}

#[cfg(test)]
#[path = "goal_reads_tests.rs"]
mod tests;
