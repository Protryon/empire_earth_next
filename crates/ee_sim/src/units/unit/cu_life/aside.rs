//! A unit that steps aside, and what stands next to it.

use super::*;

pub(super) enum Aside<G> {
    Gather(G),
    Move { size: i64, gathering: bool },
}

/// Resolve the worker's eligibility and the current goal in the same generation.
/// The gather callback and the shuffle both run after this read ends.
pub(super) trait AsideRecords {
    type Gather;
    fn query<Q: super::super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &crate::World) -> Q::Value;
    fn gather(&mut self, _world: &crate::World) -> Option<Self::Gather>;

    fn plan(
        &mut self,
        player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
        force: bool,
        sim_world: &crate::World,
    ) -> Option<Aside<Self::Gather>> {
        let command = self.query(CurrentCommand::ForMovement, sim_world);
        let unarmed = self.query(Query::Class(ClassField::Family), sim_world) == i64::from(known::family::ANIMAL.raw())
            && self.query(FloatField::Attack, sim_world) == 0.0;
        if !(matches!(
            command,
            EEUnitActionID::kActionIdle
                | EEUnitActionID::kActionWaitForOpenPosition
                | EEUnitActionID::kActionGatherResource
        ) && self.query(FloatField::MaxVelocity, sim_world) > 0.0
            && player.is_some()
            && (self.query(Query::Friend(player), sim_world) != 0 || unarmed || force))
        {
            return None;
        }
        if command == EEUnitActionID::kActionWaitForOpenPosition {
            return self.gather(sim_world).map(Aside::Gather);
        }
        Some(Aside::Move {
            size: self.query(Query::SelectedClass(class, ClassField::TileSize), sim_world),
            gathering: command == EEUnitActionID::kActionGatherResource,
        })
    }
}

impl AsideRecords for super::super::unit_queries::Target<'_> {
    type Gather = super::super::goal_obj::GoalCall;
    fn query<Q: super::super::cu_records::RecordQuery>(&mut self, query: Q, _sim_world: &crate::World) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn gather(&mut self, _world: &crate::World) -> Option<Self::Gather> {
        let goal = self.current_goal();
        goal.is_kind(EEUnitGoalKind::kGoalGather).then(|| {
            super::super::goal_obj::GoalCall::from_record(
                goal.id,
                super::super::rust_goal::GoalAction::GatherFindSpot,
                goal.record,
            )
        })
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> AsideRecords for S<'_, H> {
    type Gather = GoalId;
    fn query<Q: super::super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &crate::World) -> Q::Value {
        self.h.read_record(self.unit, query, sim_world)
    }
    fn gather(&mut self, sim_world: &crate::World) -> Option<Self::Gather> {
        self.h.gather_goal(self.unit, sim_world)
    }
}

#[cfg(not(test))]
struct AsideTiles<'a> {
    unit: Option<UnitHandle>,
    tiles: &'a [[i32; 2]],
}

#[cfg(not(test))]
impl super::super::goal_obj::GoalMutation for AsideTiles<'_> {
    type Pending = Option<GoalId>;

    fn prepare_in(self, world: &mut crate::World) -> Option<GoalId> {
        use super::super::uu::PlacementReader;
        let mut reader = super::super::uu_cases::View(world);
        let map = reader.map_handle();
        let &[x, y] = self.tiles.iter().rev().find(|&&at| {
            let tile = reader.tile_handle(map, at);
            super::super::uu_ffi::stand_check(&mut reader, at, self.unit, tile, world)
        })?;
        super::super::goal_obj::GoalSeed::Location(super::super::location::EeUnitsLocationGoal {
            location: [x as f32 + 0.5, y as f32 + 0.5, 0.],
            forced_move: true,
            group_movement: false,
            ..Default::default()
        })
        .insert_in(world, false)
    }
}

/// `StepAside(player, class, x, y, force)`: an idle or gathering unit sent to a random free tile around a
/// footprint being placed (a waiting gatherer looks for another spot); true if it was sent away.
#[allow(clippy::too_many_arguments)]
pub fn step_aside<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    class: Option<UnitClassHandle>,
    x: i64,
    y: i64,
    force: bool,
    sim_world: &mut crate::World,
) -> bool {
    #[cfg(not(test))]
    let (plan, shuffle) = super::super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
        h.world_owner(),
        |mut target| {
            let plan = target.plan(player, class, force, sim_world);
            let shuffle = matches!(plan, Some(Aside::Move { .. })).then(|| target.world.gameplay_shuffle());
            (plan, shuffle)
        },
        sim_world,
    );
    #[cfg(test)]
    let plan = S { h, unit }.plan(player, class, force, sim_world);
    let (size, gathering) = match plan {
        None => return false,
        Some(Aside::Gather(goal)) => {
            #[cfg(not(test))]
            let found = goal.invoke_in(h.world_owner(), crate::units::rust_goal::GoalArgs::Unit(unit), sim_world) != 0;
            #[cfg(test)]
            let found = h.find_gather_spot(unit, Some(goal), sim_world);
            if found {
                h.start_action(unit, EEUnitActionID::kActionMoveToWaitingArea, sim_world);
                h.action_changed(unit, sim_world);
            }
            return false;
        }
        Some(Aside::Move { size, gathering }) => (size, gathering),
    };
    let (min_x, max_x) = (x - size - 1, x + size + 1);
    let (min_y, max_y) = (y - size - 1, y + size + 1);
    // the original's local tile vector (units round 14: the body's, was a C++ scratch static)
    let mut tiles: Vec<[i32; 2]> = Vec::new();
    for tx in min_x..=max_x {
        if tx != min_x && tx != max_x {
            tiles.push([tx as i32, min_y as i32]);
            tiles.push([tx as i32, max_y as i32]);
        } else {
            for ty in min_y..=max_y {
                tiles.push([tx as i32, ty as i32]);
            }
        }
    }
    #[cfg(not(test))]
    let goal = {
        use super::super::goal_obj::GoalMutation;
        if !shuffle.expect("move candidates").apply(h.world_owner(), &mut tiles, sim_world) {
            return false;
        }
        let Some(goal) = (AsideTiles { unit, tiles: &tiles }).commit_for(h.world_owner(), sim_world) else {
            return false;
        };
        goal
    };
    #[cfg(test)]
    let goal = {
        h.shuffle_tiles(unit, &mut tiles, sim_world);
        let Some([fx, fy]) =
            tiles.into_iter().rev().find(|&[x, y]| h.can_stand_on(unit, (x.into(), y.into()), sim_world))
        else {
            return false;
        };
        h.new_location_goal([fx as f32 + 0.5, fy as f32 + 0.5], sim_world)
    };
    h.set_goal(unit, Some(goal), (gathering, 0), sim_world);
    #[cfg(not(test))]
    super::super::cu_body::prepare_to_move_in(h.world_owner(), unit, sim_world);
    #[cfg(test)]
    {
        h.start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
        h.action_changed(unit, sim_world);
    }
    true
}

/// Keep the original side-before-corner capture order.
pub(in crate::units) fn next_to_tile(world: &crate::World, [x, y]: [i32; 2], size: i32, tile: [i64; 2]) -> bool {
    if [x, y].map(i64::from) == tile {
        return true;
    }
    let matches = |p: &[i32; 2]| p.map(i64::from) == tile;
    let footprint = crate::units::uu_tiles::TileFootprint::square([x, y], size);
    super::super::uu_direct::square_ring(world, footprint).iter().any(matches)
        || super::super::uu_direct::corners_in(world, 0, footprint).iter().any(matches)
}

/// `IsNextToTile(x, y)`: the unit's tile, or one of the side or corner tiles around its footprint.
#[cfg(test)]
pub fn is_next_to_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    let tx = s.h.read_record(s.unit, Query::TileX, sim_world);
    let ty = s.h.read_record(s.unit, Query::TileY, sim_world);
    if tx == x && ty == y {
        return true;
    }
    // the original's local point vector (units round 14: the body's, was a C++ scratch static)
    let mut points: Vec<crate::units::uu_tiles::Tile> = Vec::new();
    for corners in [false, true] {
        s.h.scratch_ring(unit, corners, &mut points, sim_world);
        if points.iter().any(|p| x == i64::from(p[0]) && y == i64::from(p[1])) {
            return true;
        }
    }
    false
}
