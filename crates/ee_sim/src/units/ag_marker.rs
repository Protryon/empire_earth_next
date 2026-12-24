//! Capture order confirmations while the issuing group and its goal queues
//! still belong to the command. Reading a marker never invokes a goal action.

use crate::ids::UnitId;
use crate::unit_ids::EEUnitGoalKind as Kind;
use crate::unit_ids::{AiKind, EEUnitCategory};
use crate::units::{goal_calls::visual_location_in, goals::MarkerQueue, rec::MapSource};
use crate::world::{GoalKind, Unit};
use crate::World;
use ee_base::math::types::Ge3DPoint;
use ee_data::mod_events::{ScriptValue, SimEvent};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupMarker {
    pub player_id: u32,
    pub queue: u32,
    pub placement: MarkerPlacement,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkerPlacement {
    Move { unit: UnitId, point: [f32; 3] },
    AttackGround([f32; 3]),
    TargetUnit(UnitId),
    TargetPoint([f32; 3]),
}

fn location(kind: u8) -> bool {
    kind == Kind::kGoalLocation as u8 || kind == Kind::kGoalHealUnit as u8
}

fn ground(world: &World, unit: &Unit, goal: Option<crate::ids::GoalId>, direct: bool) -> Option<[f32; 3]> {
    let [x, y, z] = visual_location_in(world, goal);
    let map = MapSource::Published.select(world)?;
    if direct {
        map.tile(i64::from(x as i32 as u32), i64::from(y as i32 as u32))?;
    }
    let at = crate::terrain::ground::ground_point(&map.terrain, &Ge3DPoint { x, y, z });
    let mut point = [at.x, at.y, at.z];
    let class = &world.class(unit.unit.mUnitClass?)?.fields;
    crate::units::uck_dispatch::project_ground(
        class.mCategory,
        class.mUnitType,
        class.mCruiseAltitude,
        &mut point,
        |x, y| map.terrain.mesh_z(x, y),
    );
    if direct && point[2] < 0. {
        point[2] = 0.;
    }
    Some(point)
}

fn unload_point(world: &World, goal: Option<crate::ids::GoalId>) -> [f32; 3] {
    if let Some(GoalKind::Unload(order)) = world.goals().kind_state(goal) {
        let transport = order.transport();
        let fortress = world
            .units()
            .get_by_handle(transport)
            .and_then(|u| world.class(u.unit.mUnitClass?))
            .is_some_and(|c| c.fields.mCategory == EEUnitCategory::kUnitCategoryFortress);
        if fortress {
            return crate::units::unit_geom::position_of_in(world, transport);
        }
    }
    visual_location_in(world, goal)
}

/// What the marker of an order confirms. Mods get its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandMarker {
    Move = 0,
    Attack = 1,
    Target = 2,
    Unload = 3,
}

impl CommandMarker {
    /// The number of its graphic effect, which the original and its recordings name it by.
    pub(crate) fn effect(self) -> u32 {
        0xb8 + self as u32
    }
}

/// Only used while planning a command. Outputs carry neither group nor goal handles.
#[derive(Clone, Copy)]
pub(crate) struct MarkerOrder {
    pub group: crate::ids::GroupId,
    pub target: Option<crate::ids::UnitHandle>,
    pub player_id: u32,
    pub command: CommandMarker,
    pub queue: i32,
}

impl MarkerOrder {
    pub(crate) fn publish(self, world: &mut World) {
        let asked = self.ask_mods(world);
        for marker in self.collect(world, asked.as_deref()) {
            world.show_group_marker(marker);
        }
    }

    /// The mods' word on each unit of the group, when one has a say.
    fn ask_mods(self, world: &mut World) -> Option<Vec<bool>> {
        if !world.hears(SimEvent::CommandMarker) {
            return None;
        }
        let members = world.groups().get(self.group).filter(|members| members.formation.is_some())?;
        let formation = crate::units::group_obj::marker_formation(world, self.group);
        let has_marker = marker_rule(formation, members.units.len());
        let units = members.units.iter().enumerate().map(|(i, &unit)| {
            let slot = world.units().get_by_handle(unit).map_or(u32::MAX, |u| u.complex.mFormationSlot);
            (world.script_unit(unit), has_marker(slot, i))
        });
        let units: Vec<_> = units.collect();
        let command = ScriptValue::Whole(self.command as i64);
        let mut ask = |unit, shown| {
            let answer = ScriptValue::YesNo(shown);
            world.ask_mods(SimEvent::CommandMarker, &[unit, command], answer) == ScriptValue::YesNo(true)
        };
        Some(units.into_iter().map(|(unit, shown)| ask(unit, shown)).collect())
    }

    fn collect(self, world: &World, asked: Option<&[bool]>) -> Vec<GroupMarker> {
        let Self { group, target, player_id, command, queue } = self;
        use MarkerPlacement::*;
        let mut out = Vec::new();
        let Some(members) = world.groups().get(group) else { return out };
        if members.formation.is_none() || members.units.is_empty() {
            return out;
        }
        let formation = crate::units::group_obj::marker_formation(world, group);
        let mut selection = MarkerQueue { index: queue as u32, latest: 0 };
        let mut fallback = true;
        let has_marker = marker_rule(formation, members.units.len());
        for (i, &handle) in members.units.iter().enumerate() {
            let Some(id) = world.units().id_of_handle(handle) else { continue };
            let Some(unit) = world.units().get(id) else { continue };
            let own = || has_marker(unit.complex.mFormationSlot, i);
            if !asked.map_or_else(own, |asked| asked.get(i).copied().unwrap_or(false)) {
                continue;
            }
            // Aircraft and space carriers and airports choose the newest nonempty queue.
            let scan = unit.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| {
                matches!(c.fields.mAIKind, AiKind::AIRCRAFT_CARRIER | AiKind::SPACE_CARRIER)
                    || c.fields.mUnitType == ee_data::known::unit::B_AIRPORT as u32
            });
            if !scan {
                selection.index = queue as u32;
            }
            let (goal, kind) = selection.last(world, unit, scan);
            if goal.is_none() {
                fallback = false;
                continue;
            }
            let marker = |placement| GroupMarker { player_id, queue: selection.index, placement };
            match command {
                CommandMarker::Move if location(kind) => {
                    if let Some(point) = ground(world, unit, goal, true) {
                        out.push(marker(Move { unit: id, point }));
                    }
                }
                CommandMarker::Attack if kind == Kind::kGoalAttackUnit as u8 => break,
                CommandMarker::Attack if kind == Kind::kGoalAttackGround as u8 => {
                    out.push(marker(AttackGround(visual_location_in(world, goal))));
                    return out;
                }
                CommandMarker::Unload => {
                    out.push(marker(Move { unit: id, point: unload_point(world, goal) }));
                    if out.len() == 10 {
                        return out;
                    }
                }
                _ if target.is_some() => {
                    if kind == Kind::kGoalBuildRepair as u8
                        || kind == Kind::kGoalGather as u8
                        || kind == Kind::kGoalLoadGarrison as u8
                    {
                        break;
                    }
                    if let Some(target) = world.units().id_of_handle(target) {
                        out.push(marker(TargetUnit(target)));
                    }
                    return out;
                }
                _ => {
                    out.push(marker(TargetPoint(visual_location_in(world, goal))));
                    return out;
                }
            }
        }

        // A missing goal suppresses the fallback even if no effect was shown.
        // This pass also keeps the queue selected by the first pass.
        if fallback && out.is_empty() && matches!(command, CommandMarker::Attack | CommandMarker::Target) {
            for &handle in &members.units {
                let Some(id) = world.units().id_of_handle(handle) else { continue };
                let Some(unit) = world.units().get(id) else { continue };
                let (goal, kind) = selection.last(world, unit, false);
                if goal.is_some() && location(kind) {
                    if let Some(point) = ground(world, unit, goal, false) {
                        out.push(GroupMarker {
                            player_id,
                            queue: selection.index,
                            placement: Move { unit: id, point },
                        });
                    }
                    break;
                }
            }
        }
        out
    }
}

/// Which units of a group of `count` show a marker, by their formation slot and their place in the group. Dense
/// formations show one for each five percent of the group.
fn marker_rule(formation: i32, count: usize) -> impl Fn(u32, usize) -> bool {
    move |slot, place| match formation {
        0 => slot < 15,
        1..=5 => slot < 20,
        6 | 7 => place.is_multiple_of((count as f32 * 0.05f32).ceil().max(1.) as usize),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::units::location::EeUnitsLocationGoal;
    use crate::world::{outputs::Output, Group};

    fn fixture() -> (World, crate::ids::GroupId, UnitId, u64, crate::ids::GoalId) {
        let mut world = World::new();
        let goal = world.goals_mut().alloc(Kind::kGoalLocation as u8, false, 5);
        world.goals_mut().set_kind_state(
            goal,
            GoalKind::Location(EeUnitsLocationGoal { location: [1., 2., 3.], ..Default::default() }),
        );
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        world.units_mut().name(&mut unit);
        crate::units::goals::grow_unit_goal_queues(&mut unit, 2);
        unit.owned_goal_queue_mut(1).unwrap().goals.push(Some(goal));
        let (id, handle) = world.units_mut().insert(unit, false);
        let formation = crate::formations::units::formation_new_in(&mut world, 0);
        let group = world.groups_mut().alloc(Group {
            formation,
            units: vec![UnitHandle::from_u64(handle).unwrap()],
            ..Default::default()
        });
        (world, group, id, handle, goal)
    }

    #[test]
    fn marker_order_cannot_follow_a_reused_group_slot() {
        let (mut world, stale, _, _, _) = fixture();
        let group = world.groups_mut().remove(stale).unwrap();
        let current = world.groups_mut().alloc(group);
        assert_eq!(stale.index(), current.index());
        assert_ne!(stale.gen(), current.gen());
        let markers = |group| {
            MarkerOrder { group, target: None, player_id: 4, command: CommandMarker::Target, queue: 1 }
                .collect(&world, None)
        };
        assert!(markers(stale).is_empty());
        assert_eq!(markers(current).len(), 1);
    }

    #[test]
    fn discarding_markers_preserves_the_goal_queue_and_delayed_points_are_owned() {
        let (mut world, group, id, _, goal) = fixture();
        let count = world.goals().counter();
        let before = world.units().get(id).unwrap().owned_goal_queue(1).unwrap().clone();
        for _ in 0..2 {
            MarkerOrder { group, target: None, player_id: 4, command: CommandMarker::Target, queue: 1 }
                .publish(&mut world);
        }
        let mut delayed = world.take_outputs().unwrap();
        delayed.pop().unwrap();
        assert_eq!(world.goals().counter(), count);
        assert_eq!(world.units().get(id).unwrap().owned_goal_queue(1), Some(&before));
        assert_eq!(visual_location_in(&world, goal), [1., 2., 3.]);
        world.groups_mut().remove(group);
        world.goals_mut().remove(goal);
        world.units_mut().remove(id);
        assert_eq!(
            delayed,
            [Output::GroupMarker(GroupMarker {
                player_id: 4,
                queue: 1,
                placement: MarkerPlacement::TargetPoint([1., 2., 3.])
            })]
        );
    }

    #[test]
    fn delayed_target_cannot_follow_a_reused_unit_slot() {
        let (mut world, group, id, handle, _) = fixture();
        let markers = MarkerOrder {
            group,
            target: UnitHandle::from_u64(handle),
            player_id: 7,
            command: CommandMarker::Target,
            queue: 1,
        }
        .collect(&world, None);
        let MarkerPlacement::TargetUnit(target) = markers[0].placement else { panic!("target marker") };
        assert_eq!(world.units().key_of(target), UnitHandle::from_u64(handle));
        world.units_mut().remove(id);
        world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert!(world.units().key_of(target).is_none());
    }

    #[test]
    fn unload_markers_keep_formation_filter_and_limit() {
        let (mut world, group, id, handle, _) = fixture();
        world.groups_mut().get_mut(group).unwrap().units = vec![UnitHandle::from_u64(handle).unwrap(); 12];
        assert_eq!(
            MarkerOrder { group, target: None, player_id: 3, command: CommandMarker::Unload, queue: 1 }
                .collect(&world, None),
            vec![
                GroupMarker {
                    player_id: 3,
                    queue: 1,
                    placement: MarkerPlacement::Move { unit: id, point: [1., 2., 3.] }
                };
                10
            ]
        );
        world.units_mut().get_mut(id).unwrap().complex.mFormationSlot = 15;
        assert!(MarkerOrder { group, target: None, player_id: 3, command: CommandMarker::Unload, queue: 1 }
            .collect(&world, None)
            .is_empty());
    }
}
