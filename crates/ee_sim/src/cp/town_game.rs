//! A town edits its area, counters and patrol membership together. Creating
//! and retiring path points requires a separate, reentrant unit phase.
#![cfg(not(test))]

use super::town::{EeTownFields, Town};
use super::town_world::{PatrolAction, TownPhase};
use crate::astar::objects::AreaEdit;
use crate::units::patrol_group::{game_dereference, game_set_points};
use crate::world::game_hooks::GameWorld;

fn edit_town_in<R>(
    owner: &dyn GameWorld,
    edit: AreaEdit<EeTownFields>,
    body: impl FnOnce(&mut TownPhase<'_>, &mut EeTownFields) -> R,
) -> (u64, R) {
    use std::ops::ControlFlow::{Break, Continue};
    edit.run_phase(
        owner,
        |world, town, fields, runtime| {
            let mut phase = TownPhase { world, town, transition: runtime.transition, patrol: None };
            let outcome = (town, body(&mut phase, fields));
            match phase.patrol {
                Some(action) => Continue((outcome, action)),
                None => Break(outcome),
            }
        },
        |_, (outcome, action)| {
            match action {
                PatrolAction::Set { group, player, points } => game_set_points(owner, group.to_raw(), &points, player),
                PatrolAction::Release(group) => game_dereference(owner, group.to_raw()),
            }
            outcome
        },
    )
}

fn with_town_in<R>(owner: &dyn GameWorld, town: u64, body: impl FnOnce(&mut Town<'_, TownPhase<'_>>) -> R) -> R {
    edit_town_in(owner, AreaEdit::Update(town), |phase, fields| body(&mut Town::new(phase, fields))).1
}

/// `EETown::AddUnit`.
pub fn add_unit_in(owner: &dyn GameWorld, town: u64, unit: u64) -> bool {
    with_town_in(owner, town, |t| t.add_unit(unit))
}

/// `EETown::RemoveUnit`.
pub fn remove_unit_in(owner: &dyn GameWorld, town: u64, unit: u64) -> bool {
    with_town_in(owner, town, |t| t.remove_unit(unit))
}

/// Candidate checks never change counters or start a patrol.
pub(crate) fn can_take(world: &mut crate::World, town: u64, unit: u64) -> bool {
    let mut fields = world.towns().get(town).map(|t| t.town).unwrap_or_default();
    let mut phase = TownPhase { world, town, transition: (false, false), patrol: None };
    Town::new(&mut phase, &mut fields).can_take(unit)
}

/// `EETown::Merge` snapshots both towns in `owner` before entering the simulation.
pub fn merge_in(owner: &dyn GameWorld, town: u64, other: u64) {
    edit_town_in(owner, AreaEdit::Update(town), |phase, fields| {
        if let Some(source) = phase.world.towns().get(other).map(|obj| obj.town) {
            Town::new(phase, fields).merge(other, &source);
        }
    });
}

/// Restart only recomputes geometry flags. Unlike a patrol refresh it cannot
/// create or retire units, so the player roster can retain the same world.
pub(crate) fn update_near_water_in(world: &mut crate::World, town: u64) {
    let Some(mut fields) = world.towns().get(town).map(|t| t.town) else { return };
    let mut phase = TownPhase { world, town, transition: (false, false), patrol: None };
    Town::new(&mut phase, &mut fields).update_near_water();
    if let Some(town) = world.towns_mut().get_mut(town) {
        town.town.mNearWater = fields.mNearWater;
        town.town.mNearMapEdge = fields.mNearMapEdge;
    }
}

/// `EETown::RefreshPatrolGroup`.
pub fn refresh_patrol_group_in(owner: &dyn GameWorld, town: u64) {
    with_town_in(owner, town, |t| t.refresh_patrol_group())
}

/// `new EETown(player, id)` in `owner`.
pub fn new_town_in(owner: &dyn GameWorld, player: u64, id: i32) -> u64 {
    edit_town_in(owner, AreaEdit::Create(player), |phase, fields| {
        let mut t = Town::new(phase, fields);
        t.set_town_id(id);
        t.reset();
    })
    .0
}

/// `delete` of a town in `owner` (0: nothing).
pub fn delete_town_in(owner: &dyn GameWorld, h: u64) {
    if h == 0 {
        return;
    }
    edit_town_in(owner, AreaEdit::Delete(h), |phase, fields| Town::new(phase, fields).reset());
}
