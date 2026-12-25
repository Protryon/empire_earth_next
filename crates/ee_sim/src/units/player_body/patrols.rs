//! The patrols after a load.

use super::*;

/// The point can have its own patrol, distinct from the town's route.
#[derive(Debug, PartialEq)]
pub(super) struct PatrolTarget {
    pub(super) unit: UnitHandle,
    pub(super) point: UnitHandle,
    pub(super) patrol: PatrolGroupId,
}

/// The nearest-town search reads geometry and records its outline checks
/// without leaving the borrow that creates the active group.
pub(super) fn repatrol_target(world: &crate::World, player: PlayerHandle, index: usize) -> Option<PatrolTarget> {
    let lists = world.player_by_handle(player)?.lists.as_deref()?;
    let unit = *lists.repatrol.get(index)?;
    let units = world.units();
    let member = units.get_by_handle(unit)?;
    if member.complex.is_disabled {
        return None;
    }
    let point = nearest_patrol(world, unit)?.1?;
    let patrol = units.get_by_handle(point)?.complex.patrol_group?;
    Some(PatrolTarget { unit, point, patrol })
}

/// Scenario patrols use the town route, while restoring existing orders
/// uses the nearest point's own patrol group. A route can be without points.
pub(crate) fn nearest_patrol(world: &crate::World, unit: UnitHandle) -> Option<(PatrolGroupId, Option<UnitHandle>)> {
    use super::super::cu_records::RecordQuery;
    use crate::astar::area_ops::GeometryCapture;
    let units = world.units();
    let member = units.get_by_handle(unit)?;
    let town = super::super::cu_world::NearestTown(GeometryCapture::TopLevel).resolve(world, Some(unit))?;
    let id = world.towns().get(town)?.town.patrol_group?;
    let route = world.patrol_groups().get(id)?;
    let point = route.closest(units, member.rts.tile_or_far());
    Some((id, point))
}

#[derive(Default)]
pub(super) struct PatrolRestore {
    pub(super) remaining: Option<usize>,
    pub(super) phase: PatrolPhase,
}

#[derive(Default)]
pub(super) enum PatrolPhase {
    #[default]
    Next,
    Publish {
        group: crate::ids::GroupId,
        target: PatrolTarget,
    },
    Goal {
        group: crate::ids::GroupId,
        target: PatrolTarget,
    },
    Install {
        group: crate::ids::GroupId,
        goal: Option<crate::ids::GoalId>,
    },
}

pub(super) enum PatrolAction {
    Depart { group: crate::ids::GroupId, unit: UnitHandle, departure: go::Departure },
    Filter(crate::ids::GroupId),
    Delete(crate::ids::GoalId),
    Plan(crate::ids::GroupId),
}

impl PatrolRestore {
    /// Freeze the list length, but find the nearest point only after all
    /// callbacks for later entries have finished. Admission can destroy a
    /// previous group, so publish the new one only after it completes.
    pub(super) fn advance<H: GroupHost>(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Option<PatrolAction> {
        loop {
            match std::mem::take(&mut self.phase) {
                PatrolPhase::Next => {
                    let count = self.remaining.get_or_insert_with(|| {
                        super::super::player_lists::with_player_lists_in(world, player, |lists| lists.repatrol.len())
                            .expect("live player for mLists")
                    });
                    *count = count.checked_sub(1)?;
                    let Some(target) = repatrol_target(world, player, *count) else { continue };
                    let group = go::new_active_group(world, Some(player));
                    let unit = target.unit;
                    self.phase = PatrolPhase::Publish { group, target };
                    let admission = go::Admission::Check { remove_old: false };
                    if let Some(departure) = admission.apply(world, group, unit) {
                        return Some(PatrolAction::Depart { group, unit, departure });
                    }
                }
                PatrolPhase::Publish { group, target } => {
                    go::group_lists_mut(world, player).pending.push(group);
                    self.phase = PatrolPhase::Goal { group, target };
                    return Some(PatrolAction::Filter(group));
                }
                PatrolPhase::Goal { group, target } => {
                    let goal = super::super::goal_obj::GoalSeed::PatrolRoute {
                        group: Some(target.patrol),
                        target: Some(target.point),
                    }
                    .insert_in(world, true)
                    .expect("a patrol accepts absent targets");
                    self.phase = PatrolPhase::Install { group, goal: Some(goal) };
                    // Filtering may have installed a goal. Its destructor
                    // must still see the old link and the new goal's holders.
                    if let Some(old) = go::goal_of(world, group) {
                        return Some(PatrolAction::Delete(old));
                    }
                }
                PatrolPhase::Install { group, goal } => {
                    go::install_goal::<H>(
                        world,
                        group,
                        goal,
                        false,
                        Some(EEUnitActionID::kActionMoveToNextPatrolPoint),
                    );
                    return Some(PatrolAction::Plan(group));
                }
            }
        }
    }
}

/// Restore patrols from the last waiting unit to the first. Release the
/// waiting list only after every new order has run.
pub fn restore_patrols<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    let mut pass = PatrolRestore::default();
    while let Some(action) = h.world_owner().update_in(sim_world, |world| pass.advance::<H>(world, p)) {
        match action {
            PatrolAction::Depart { group, unit, departure } => {
                go::finish_admission(h, group, unit, Some(departure), sim_world)
            }
            PatrolAction::Filter(group) => h.keep_mobile(group, sim_world),
            PatrolAction::Delete(goal) => h.delete_goal(goal, sim_world),
            PatrolAction::Plan(group) => h.plan_patrol(group, sim_world),
        }
    }
    h.clear_units(p, HeldUnits::Repatrol, sim_world);
}
