//! A town edits its area, counters and patrol membership together. Creating
//! and retiring path points requires a separate, reentrant unit phase.
#![cfg(not(test))]

use super::town::{EeTownFields, Town};
use super::town_world::{PatrolAction, TownPhase};
use crate::astar::objects::AreaEdit;
use crate::ids::{PlayerHandle, TownHandle};
use crate::units::patrol_group::{game_dereference, game_set_points};
use crate::world::game_hooks::GameWorld;

fn edit_town_in<R>(
    owner: &dyn GameWorld,
    edit: AreaEdit<EeTownFields>,
    body: impl FnOnce(&mut TownPhase<'_>, &mut EeTownFields) -> R,
    sim_world: &mut crate::World,
) -> (Option<TownHandle>, R) {
    use std::ops::ControlFlow::{Break, Continue};
    AreaEdit::run_phase(
        owner,
        |_| edit,
        |world, town, fields, runtime| {
            let mut phase =
                TownPhase { world, town: TownHandle::opt_u64(town), transition: runtime.transition, patrol: None };
            let outcome = (town, body(&mut phase, fields));
            match phase.patrol {
                Some(action) => Continue((outcome, action)),
                None => Break(outcome),
            }
        },
        |_, (outcome, action), sim_world| {
            match action {
                PatrolAction::Set { group, player, points } => {
                    game_set_points(owner, group.to_raw(), &points, PlayerHandle::opt_u64(player), sim_world)
                }
                PatrolAction::Release(group) => game_dereference(owner, group.to_raw(), sim_world),
            }
            outcome
        },
        sim_world,
    )
}

fn with_town_in<R>(
    owner: &dyn GameWorld,
    town: u64,
    body: impl FnOnce(&mut Town<'_, TownPhase<'_>>) -> R,
    sim_world: &mut crate::World,
) -> R {
    edit_town_in(
        owner,
        AreaEdit::Update(TownHandle::from_u64(town)),
        |phase, fields| body(&mut Town::new(phase, fields)),
        sim_world,
    )
    .1
}

/// `EETown::AddUnit`.
pub fn add_unit_in(owner: &dyn GameWorld, town: u64, unit: u64, sim_world: &mut crate::World) -> bool {
    with_town_in(owner, town, |t| t.add_unit(unit), sim_world)
}

/// `EETown::RemoveUnit`.
pub fn remove_unit_in(owner: &dyn GameWorld, town: u64, unit: u64, sim_world: &mut crate::World) -> bool {
    with_town_in(owner, town, |t| t.remove_unit(unit), sim_world)
}

/// Candidate checks never change counters or start a patrol.
pub(crate) fn can_take(world: &mut crate::World, town: u64, unit: u64) -> bool {
    let mut fields = world.towns().get(town).map(|t| t.town).unwrap_or_default();
    let mut phase = TownPhase { world, town, transition: (false, false), patrol: None };
    Town::new(&mut phase, &mut fields).can_take(unit)
}

/// `EETown::Merge` snapshots both towns in `owner` before entering the simulation.
pub fn merge_in(owner: &dyn GameWorld, town: u64, other: u64, sim_world: &mut crate::World) {
    edit_town_in(
        owner,
        AreaEdit::Update(TownHandle::from_u64(town)),
        |phase, fields| {
            if let Some(source) = phase.world.towns().get(other).map(|obj| obj.town) {
                Town::new(phase, fields).merge(other, &source);
            }
        },
        sim_world,
    );
}

/// `new EETown(player, id)` in `owner`.
pub fn new_town_in(owner: &dyn GameWorld, player: PlayerHandle, id: i32, sim_world: &mut crate::World) -> u64 {
    let (town, ()) = edit_town_in(
        owner,
        AreaEdit::Create(Some(player)),
        |phase, fields| {
            let mut t = Town::new(phase, fields);
            t.set_town_id(id);
            t.reset();
        },
        sim_world,
    );
    TownHandle::opt_u64(town)
}

/// `delete` of a town in `owner` (0: nothing).
pub fn delete_town_in(owner: &dyn GameWorld, h: u64, sim_world: &mut crate::World) {
    if h == 0 {
        return;
    }
    edit_town_in(
        owner,
        AreaEdit::Delete(TownHandle::from_u64(h)),
        |phase, fields| Town::new(phase, fields).reset(),
        sim_world,
    );
}
