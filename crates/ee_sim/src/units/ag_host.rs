//! Active group planning and the commands it issues to units, goals and formations.

#![cfg(not(test))]

use super::goals::QueueEntry;
use crate::ids::{CalamityClassHandle, GoalId, PlayerHandle, UnitClassHandle, UnitHandle, UnitHandleKey};
use crate::units::uc_body::{EditTarget, UnitEdit};
use crate::world::game_hooks::GameWorld;

use super::{
    host::{EeGoalSpec, GroupGoal, GroupStart},
    player::PlayerMutation,
};
use crate::units::ag::{self, AgHost, EeUnitsAgGroup, EeUnitsAgUnit, LocationFields, NewLocation, Rect};
use crate::units::group_host::GameGroups;
use crate::units::group_obj as go;

use super::{cu_body::game::Game as ComplexUnitGame, cu_misc, cu_world, goals};

/// The game's world for the active group bodies.
pub(crate) struct AgGame<'a> {
    pub(crate) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(crate) markers: bool,
}

impl ag::AgRecords for crate::World {
    fn live_handle(&self, id: u32) -> Option<UnitHandle> {
        UnitHandle::from_raw(super::ffi::UnitLookup::Live.resolve_in(self, id))
    }
    fn cast_target(&self, order: ag::CastOrder) -> (u64, Option<UnitHandle>) {
        super::player::PlayerQuery::read(
            super::commands::SplitTarget { technology: order.technology, target: order.target },
            self,
            order.player,
        )
    }

    // (`c_long` is 32 bits on Windows and 64 elsewhere: the cast is needed there)
    #[allow(clippy::unnecessary_cast)]
    fn group(&self, g: crate::ids::GroupId) -> EeUnitsAgGroup {
        let (f, goal, count) =
            self.groups().get(g).map(|group| (group.fields, group.goal, group.units.len() as u32)).unwrap_or_default();
        EeUnitsAgGroup {
            goal,
            goal_kind: if goal.is_none() { -1 } else { i32::from(crate::units::goal_obj::goal_kind_at_in(self, goal)) },
            action: f.mAction as i32,
            count,
            speed: f.mSpeed,
            queued: f.mIsQueued as u8,
            moves_together: f.mMovesTogether as u8,
            special_attack: f.mIsSpecialAttack as u8,
        }
    }
    fn group_unit(&self, g: crate::ids::GroupId, i: u32) -> Option<UnitHandle> {
        self.groups().get(g)?.units.get(i as usize).copied()
    }
    fn unit(&self, u: impl UnitHandleKey) -> EeUnitsAgUnit {
        ag_unit_fields(self, u)
    }
    fn queued_goal(&self, u: UnitHandle, q: u32) -> Option<GoalId> {
        super::goals::with_queue_in(self, u, q as usize, |q| q.goals.first().copied().flatten()).flatten()
    }
    fn can_take(&self, storage: UnitHandle, resource_type: u32) -> bool {
        const RESOURCE_ANY: u64 = 1;
        super::rec::unit_in(self, storage).is_some_and(|unit| {
            let accepted = unit.unit.mResourceType as u64;
            accepted == RESOURCE_ANY || accepted == u64::from(resource_type)
        })
    }
    fn nearest_footprint(&self, u: UnitHandle, target: UnitHandle) -> (i32, i32) {
        let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(self, (u.raw_u64(), target.raw_u64()));
        (x as i32, y as i32)
    }
    fn has_tile(&self, x: i32, y: i32) -> bool {
        super::rec::MapSource::Active(0).select(self).is_some_and(|m| m.tile(i64::from(x), i64::from(y)).is_some())
    }
    fn tile_at(&self, p: [f32; 3]) -> Option<(f32, i32)> {
        let (x, y) = (ee_base::math::um::floor_unsigned(p[0]), ee_base::math::um::floor_unsigned(p[1]));
        let map = super::rec::MapSource::Active(0).select(self)?;
        let tile = map.tile(i64::from(x), i64::from(y))?;
        Some((tile.height(), tile.terrain_type()))
    }
    fn can_attack_class(&self, u: UnitHandle, class: Option<UnitClassHandle>) -> bool {
        attack_class(self, u.raw_u64(), class)
    }
    fn num_cargo(&self, u: UnitHandle) -> u32 {
        super::rec::UnitKey::ComplexOf(u.raw_u64()).resolve(self).map_or(0, |(_, cx)| cx.complex.mCargo.len() as u32)
    }
    fn tile_units(&self, x: i32, y: i32) -> Vec<UnitHandle> {
        super::rec::MapSource::Active(0)
            .select(self)
            .and_then(|m| {
                m.tile(i64::from(x), i64::from(y))
                    .map(|t| t.units().iter().filter_map(|&unit| UnitHandle::from_u64(unit)).collect())
            })
            .unwrap_or_default()
    }
    fn passable_by(&self, obj: UnitHandle, by: UnitHandle) -> bool {
        super::unit_calls::game::is_passable_by_in(self, obj.raw_u64(), by.raw_u64())
    }
    fn can_cast(&self, u: UnitHandle, (calamity, node): (u64, u64)) -> bool {
        let Some((unit, class)) = super::rec::unit_and_class_in(self, u.raw_u64()) else { return false };
        let calamity = crate::tech::calamity_class::ClassKey::Handle(CalamityClassHandle::from_u64(calamity));
        let cost = self.calamity_classes.class(calamity).map_or(0, |c| c.cost);
        unit.complex.mPower >= cost
            && class.is_some_and(|ty| {
                crate::ids::TechNodeId::from_raw(node)
                    .and_then(|id| self.tech().node_data(id))
                    .is_some_and(|d| d.contains_class(ty.fields.mUnitType as i32))
            })
    }
    fn location_fields(&self, goal: Option<GoalId>) -> LocationFields {
        let (b1c, l) = super::location::with_argument_in(self, goal);
        LocationFields { b1c, forced: l.forced_move, should_face: l.should_face, yaw: l.yaw }
    }
    fn goal_b1c(&self, goal: Option<GoalId>) -> bool {
        super::goal_obj::goal_b1c_in(self, goal)
    }
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        super::goal_obj::GoalRecord::in_world(self, goal).attack().target
    }
    fn is_convert_attack(&self, goal: Option<GoalId>) -> bool {
        super::goal_obj::GoalRecord::in_world(self, goal).attack().convert != 0
    }
    fn heal_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        super::goal_obj::GoalRecord::in_world(self, goal).heal().target
    }
    fn gather_targets(&self, goal: Option<GoalId>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
        let record = self.goals().get(goal?)?;
        if i32::from(record.kind) != ag::GOAL_GATHER {
            return None;
        }
        Some(match &record.state {
            crate::world::goal::GoalKind::Gather(g) => {
                let (resource, storage) = g.handles();
                (resource, storage)
            }
            _ => (None, None),
        })
    }
    fn has_action(&self, class: Option<UnitClassHandle>, action: i32) -> bool {
        self.unit_classes().by_handle(class).is_some_and(|c| super::script::class_action(self, c, action) != 0)
    }
    fn patrol_point(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        super::patrol::order_point(self, goal)
    }
}

/// Commands from the player carry a saved target ID. A planner already holds
/// the target handle and uses the group's current player.
pub(super) enum MarkerSource {
    Planner { target: Option<UnitHandle> },
    Player { player: Option<PlayerHandle>, target: u32, queue: i32 },
}

impl MarkerSource {
    pub(super) fn send(self, group: crate::ids::GroupId, command: i32, world: &mut crate::World) {
        let (target, player_id, queue) = match self {
            Self::Planner { target } => {
                let player = go::player_of_in(world, group);
                (target, world.player_by_handle(player).map_or(0, crate::world::Player::raw_id), 0)
            }
            Self::Player { player, target, queue } => {
                let unit = UnitHandle::from_raw(crate::units::ffi::UnitLookup::Live.resolve_in(world, target));
                let id = crate::world::PlayerView::from_world_handle(world, player).map_or(0, |p| p.id());
                (unit, id, queue)
            }
        };
        let order = ag::MarkerOrder { group, target, player_id, command, queue };
        order.publish(world);
    }
}

pub(super) fn prepare_order(world: &mut crate::World, plan: &mut ag::Plan) -> Option<super::goal_obj::GoalCall> {
    let (goal, unload) = plan.prepare(world, world.has_outputs(), |world, unit, to| {
        crate::astar::cm_unit::can_get_to_in(world, Some(unit), to)
    })?;
    if unload {
        go::GroupOrder { group: plan.group, together: Some(true), ..go::GroupOrder::new(plan.group) }.apply_in(world);
    }
    Some(super::goal_obj::GoalCall::from_record(goal, super::rust_goal::GoalAction::Location, world.goals().get(goal)))
}

struct Assignment {
    goal: GroupGoal,
    action: i32,
    queued: bool,
    pending: Option<PlayerHandle>,
    phase: AssignmentPhase,
}

enum AssignmentPhase {
    Reset(Option<go::ResetPaths>),
    Retire(Option<GoalId>),
    Install(Option<GoalId>),
}

enum AssignmentCall {
    Builder(super::cu_records::FinalRelease),
    Delete(super::goal_obj::PendingDelete),
    Construct(super::goal_spec::PendingGoal),
}

impl Assignment {
    /// Finish each destructor before reading the next queue or goal.
    /// Once the old goal is gone an attack reads the current selection.
    fn advance(&mut self, world: &mut crate::World, group: crate::ids::GroupId) -> Option<AssignmentCall> {
        use super::{goal_obj::GoalMutation, goal_spec};
        if let AssignmentPhase::Reset(paths) = &mut self.phase {
            let paths = paths.get_or_insert_with(|| go::ResetPaths::begin(world, group));
            if let Some(last) = paths.advance(world) {
                return Some(AssignmentCall::Builder(last));
            }
            self.phase = AssignmentPhase::Retire(None);
        }
        if let AssignmentPhase::Retire(released) = self.phase {
            if let Some(pending) = go::OrderEnd::Clear.retire(world, group, released) {
                return Some(AssignmentCall::Delete(pending));
            }
            self.phase = AssignmentPhase::Install(None);
        }
        let AssignmentPhase::Install(constructed) = self.phase else { unreachable!("retired order") };
        let goal = match (&self.goal, constructed) {
            (_, Some(goal)) => Some(goal),
            (GroupGoal::Prepared(goal), None) => goal.as_ref().map(|g| g.id()),
            (source, None) => {
                let spec = match *source {
                    GroupGoal::Create(spec) => spec,
                    GroupGoal::Attack { selection, target, convert } => {
                        let attacker = go::command_id(world, go::first_unit(world, selection.id()));
                        EeGoalSpec::AttackUnit { attacker, target, convert, b1c: true }
                    }
                    GroupGoal::Prepared(_) => unreachable!(),
                };
                match goal_spec::Order::Spec(&spec).prepare_in(world) {
                    Some(pending @ (_, Some(_))) => return Some(AssignmentCall::Construct(pending)),
                    Some((goal, None)) => Some(goal),
                    None => None,
                }
            }
        };
        // A failed allocation still publishes the action, but keeps the queue and movement flags.
        if let Some(goal) = goal {
            go::install_goal::<GameGroups<'_>>(world, group, Some(goal), self.queued, Some(self.action));
        } else {
            go::GroupOrder { group, action: Some(self.action), ..go::GroupOrder::new(group) }.apply_in(world);
        }
        if let Some(player) = self.pending {
            go::group_lists_mut(world, player).pending.push(group);
        }
        None
    }

    fn resume(&mut self, owner: &dyn GameWorld, call: AssignmentCall, sim_world: &mut crate::World) {
        match call {
            AssignmentCall::Builder(last) => last.finish(owner, sim_world),
            AssignmentCall::Delete(old) => self.phase = AssignmentPhase::Retire(Some(old.release(owner, sim_world))),
            AssignmentCall::Construct(new) => {
                self.phase = AssignmentPhase::Install(Some(super::goal_spec::finish(owner, new, sim_world)))
            }
        }
    }
}

impl AgGame<'_> {
    pub(super) fn issue(
        &mut self,
        group: crate::ids::GroupId,
        goal: GroupGoal,
        queued: bool,
        action: i32,
        start: GroupStart,
        sim_world: &mut crate::World,
    ) {
        let (phase, pending) = match start {
            GroupStart::Replace => (AssignmentPhase::Retire(None), None),
            GroupStart::ResetPaths => (AssignmentPhase::Reset(None), None),
            GroupStart::Publish(player) => (AssignmentPhase::Install(None), PlayerHandle::from_u64(player.raw())),
        };
        let mut plan = ag::Plan::new(group);
        self.advance_order(&mut plan, Some(Assignment { goal, action, queued, pending, phase }), sim_world);
        ag::plan_from(self, plan, sim_world);
    }

    fn advance_order(&mut self, plan: &mut ag::Plan, mut assignment: Option<Assignment>, sim_world: &mut crate::World) {
        use std::ops::ControlFlow;
        let call = loop {
            let edit = self.owner.update_in(sim_world, |world| {
                if let Some(call) = assignment.as_mut().and_then(|order| order.advance(world, plan.group)) {
                    return ControlFlow::Continue(call);
                }
                ControlFlow::Break(prepare_order(world, plan))
            });
            match edit {
                ControlFlow::Break(call) => break call,
                ControlFlow::Continue(pending) => {
                    assignment.as_mut().expect("pending order").resume(self.owner, pending, sim_world)
                }
            }
        };
        plan.location = call.map(|call| call.location_for_owner(self.owner, sim_world));
    }
}

impl AgHost for AgGame<'_> {
    fn advance_plan(&mut self, plan: &mut ag::Plan, sim_world: &mut crate::World) {
        self.advance_order(plan, None, sim_world);
    }
    fn next_departure(
        &mut self,
        walk: &mut ag::FilterWalk,
        groups: &mut ag::SplitGroups,
        sim_world: &mut crate::World,
    ) -> Option<(UnitHandle, ag::Departure)> {
        go::next_departure(&mut GameGroups::for_owner(self.owner), walk, groups, sim_world)
    }
    fn remove(&mut self, g: crate::ids::GroupId, u: UnitHandle, sim_world: &mut crate::World) {
        go::remove_unit(&mut GameGroups::for_owner(self.owner), g, u, sim_world)
    }
    fn finish(&mut self, g: crate::ids::GroupId, sim_world: &mut crate::World) {
        go::finish(&mut GameGroups::for_owner(self.owner), g, sim_world)
    }
    fn request_all_paths(&mut self, g: crate::ids::GroupId, sim_world: &mut crate::World) {
        go::request_all_paths(&mut GameGroups::for_owner(self.owner), g, sim_world)
    }
    fn request_paths(&mut self, g: crate::ids::GroupId, units: &[UnitHandle], sim_world: &mut crate::World) {
        go::request_paths(&mut GameGroups::for_owner(self.owner), g, units, sim_world);
    }
    fn send_command(&mut self, g: crate::ids::GroupId, marker: ag::PlannerMarker, sim_world: &mut crate::World) {
        if self.markers {
            let (target, command) = marker.encode();
            MarkerSource::Planner { target }.send(g, command as i32, sim_world);
        }
    }
    fn arrange(
        &mut self,
        group: crate::ids::GroupId,
        center: [f32; 3],
        facing: ag::FormationFacing,
        scan: &mut ag::FormationScan,
        sim_world: &mut crate::World,
    ) -> Option<ag::FormationStep> {
        self.owner.update_in(sim_world, |world| {
            if let Some(held) = scan.held_aircraft(world, group, center, facing) {
                return Some(held);
            }
            go::Arrange { group, center, facing }.apply_in(world).map(ag::FormationStep::Ready)
        })
    }
    fn join_split(
        &mut self,
        groups: &mut ag::SplitGroups,
        unit: UnitHandle,
        route: ag::SplitRoute,
        sim_world: &mut crate::World,
    ) {
        go::AdmissionPass::Split { groups, unit, route }.run(&mut GameGroups::for_owner(self.owner), sim_world);
    }
    fn launch(&mut self, g: crate::ids::GroupId, order: crate::units::ag::SplitOrder, sim_world: &mut crate::World) {
        let crate::units::ag::SplitOrder { group: ng, goal, action, marker } = order;
        // Both seeds have inert constructors. Copy the source formation,
        // read the leader and publish the new goal before starting the plan.
        let mut plan = ag::Plan::new(ng);
        let (player, call) = self.owner.update_in(sim_world, |world| {
            use super::goal_obj::GoalSeed;
            use crate::formations::units::{replace_group_in, FormationSource};
            if !matches!(goal, ag::SplitGoal::Attack { inherit: false, .. }) {
                replace_group_in(world, ng, FormationSource::FromGroup(g));
            }
            let first = ag::first_unit(world, ng);
            let seed = match goal {
                ag::SplitGoal::Move { point, aim } => {
                    let leader = crate::world::UnitView::from_world_handle(world, first)
                        .and_then(|unit| unit.complex_unit_in(world))
                        .map_or([0.; 3], |unit| unit.location());
                    GoalSeed::Location(ag::SplitGoal::movement(point, aim, leader).into())
                }
                ag::SplitGoal::Attack { target, .. } => GoalSeed::Attack { attacker: first, target, convert: false },
            };
            let goal = seed.insert_in(world, true).expect("split goals accept absent targets");
            let queued = ag::AgRecords::group(&*world, g).queued != 0;
            let player = go::player_of_in(world, g);
            go::install_goal::<GameGroups<'_>>(world, ng, Some(goal), queued, Some(action));
            crate::units::player::with_player_mut_in(world, player, |p| {
                p.group_lists.as_mut().map(|lists| lists.get_mut(go::GroupList::Pending).push(ng))
            })
            .flatten()
            .expect("live player for group lists");
            (player, prepare_order(world, &mut plan))
        });
        plan.location = call.map(|call| call.location_for_owner(self.owner, sim_world));
        ag::plan_from(self, plan, sim_world);
        self.send_command(ng, marker, sim_world);
        crate::units::selection::acknowledge_group(
            self.owner,
            player.expect("the split group has an owner"),
            ng,
            sim_world,
        );
    }
    fn clear_goal_queue(&mut self, u: UnitHandle, q: u32, sim_world: &mut crate::World) {
        cu_misc::clear_goal_queue(&mut ComplexUnitGame::for_owner(self.owner), u.raw_u64(), i64::from(q), sim_world);
    }
    fn clear_goals(&mut self, u: UnitHandle, q: u32, sim_world: &mut crate::World) {
        super::cu_life::clear_goals(
            &mut ComplexUnitGame::for_owner(self.owner),
            Some(u),
            i64::from(q as i32),
            sim_world,
        );
    }
    fn queue_goal(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World) {
        goals::queue_and_refresh(
            self.owner,
            super::unit_queries::UnitQueries { unit: u.raw_u64(), class: None },
            entry,
            sim_world,
        );
    }
    fn set_flight_goal(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) -> i32 {
        goals::QueuePass::flight(goal).run(self.owner, unit.raw_u64(), sim_world).command() as i32
    }
    fn set_goal(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World) {
        goals::unit_set_goal_in(self.owner, u.raw_u64(), entry, false, sim_world);
    }
    fn queue_add(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World) {
        // `mGoalQueues[q].Add(goal)` (goals.rs)
        self.queue_goal(u, entry, sim_world);
    }
    fn add_time(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        goals::change_timer_in(self.owner, u.raw_u64(), 1, goals::TimerUpdate::Extend { delay: 1 }, sim_world);
    }
    fn act(&mut self, u: UnitHandle, action: i32, sim_world: &mut crate::World) {
        super::cu_body::start_action(
            &mut ComplexUnitGame::for_owner(self.owner),
            Some(u),
            i64::from(action),
            sim_world,
        );
        super::uck_kinds::game::current_action(self.owner, u.raw_u64(), true, sim_world);
    }
    fn squadron(
        &mut self,
        u: UnitHandle,
        goal: Option<GoalId>,
        flag: bool,
        queued: bool,
        sim_world: &mut crate::World,
    ) {
        let mut game = ComplexUnitGame::for_owner(self.owner);
        if queued {
            cu_world::queue_squadron_goals(&mut game, Some(u), goal, flag, sim_world);
        } else {
            cu_world::set_squadron_goals(&mut game, Some(u), goal, flag, sim_world);
        }
    }
    fn clear_gathered(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        cu_misc::set_gathered_resource(&mut ComplexUnitGame::for_owner(self.owner), Some(u), None, sim_world);
    }
    fn set_special_attack(&mut self, u: UnitHandle, v: bool, sim_world: &mut crate::World) {
        EditTarget::Direct(u.raw_u64()).edit(
            &mut super::eu_more::Game::for_owner(self.owner),
            UnitEdit::SpecialAttack(v),
            sim_world,
        );
    }
    fn place_member(
        &mut self,
        unit: UnitHandle,
        slot: ag::Slot,
        group: &EeUnitsAgGroup,
        (index, rank): (u32, i32),
        sim_world: &mut crate::World,
    ) -> (ag::FormationPlace, Option<GoalId>) {
        self.owner.update_in(sim_world, |world| {
            let place = ag::FormationPlace::read(world, unit, group, index);
            UnitEdit::Formation { slot: place.slot, rank }.apply_in(world, unit.raw_u64());
            let goal = place.location(slot).map(|l| {
                crate::units::goal_obj::GoalSeed::Location(l.into())
                    .insert_in(world, l.b1c)
                    .expect("a location needs no targets")
            });
            (place, goal)
        })
    }
    fn can_convert(&mut self, u: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) -> bool {
        // Group planning only uses eligibility. The cursor also consumes the shield state.
        super::ucp_people::game::conversion(self.owner, u.raw_u64(), target.raw_u64(), sim_world).0
    }
    fn seen_by(&mut self, target: Option<UnitHandle>, player: Option<PlayerHandle>, sim_world: &crate::World) -> bool {
        // `EECombatIsSeenBy(target, player, true)` (cg_query.rs)
        // SAFETY: a live unit and player
        crate::combat::cg_query::is_seen_by_for(self.owner, target, player, true, sim_world)
    }
    fn can_priest_convert(&mut self, u: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) -> bool {
        crate::units::uu_body::game::can_priest_convert(self.owner, Some(u), Some(target), sim_world)
    }
    fn dereference(&mut self, u: UnitHandle, sim_world: &mut crate::World) {
        GameGroups::for_owner(self.owner).dereference_unit(u, sim_world)
    }
    fn rect_closest(&mut self, r: Rect, p: [f32; 2]) -> [f32; 2] {
        // `U2DRectangle<float>::GetClosestPoint` (ee_base math u2d.rs)
        ee_base::math::u2d::rect_closest_point([r.left, r.top, r.right, r.bottom], p)
    }
    fn clone_for_yard(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (Option<GoalId>, bool) {
        let (copy, append) =
            super::goal_obj::clone_order_for_owner(self.owner, goal, false, Some((unit, 2)), sim_world);
        (copy, append)
    }
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId> {
        crate::units::goal_obj::clone_goal_in(self.owner, goal, sim_world)
    }
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        crate::units::goal_obj::delete_goal_in(self.owner, goal, sim_world);
    }
    fn new_location(&mut self, l: NewLocation, sim_world: &mut crate::World) -> GoalId {
        // `EEUGRust::NewLocation(&point, b1c, forced, face, yaw, auto_waypoint, group_state)` (goal_calls.rs)
        crate::units::goal_calls::goal_new_location_in(self.owner, l.b1c, l.into(), sim_world)
    }
    fn new_unload(&mut self, u: UnitHandle, [x, y]: [i32; 2], sim_world: &mut crate::World) -> GoalId {
        crate::units::goal_calls::unload_in(self.owner, true, u.raw_u64(), [x, y], sim_world)
    }
    fn can_unload_at_destination(&mut self, goal: GoalId, sim_world: &mut crate::World) -> bool {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::UnloadCanUnload,
            crate::units::rust_goal::GoalArgs::None,
            sim_world,
        ) != 0
    }
    fn prepare_formation_goal(
        &mut self,
        goal: GoalId,
        behind: bool,
        carrier: Option<(UnitHandle, u32)>,
        sim_world: &mut crate::World,
    ) -> bool {
        self.owner.update_in(sim_world, |world| {
            crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::Formation { behind })
                .apply_in(world.goals_mut(), goal);
            carrier.is_some_and(|(unit, queue)| ag::AgRecords::queued_goal(world, unit, queue).is_none())
        })
    }
    fn set_gather_storage(&mut self, goal: GoalId, storage: UnitHandle, sim_world: &mut crate::World) {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::GatherSetStorage,
            crate::units::rust_goal::GoalArgs::Unit(Some(storage)),
            sim_world,
        );
    }
    fn clear_attacker(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) {
        crate::combat::goal_attack::set_attacker(self.owner, goal, None, sim_world);
    }
    fn suits(&mut self, goal: Option<GoalId>, u: UnitHandle, sim_world: &mut crate::World) -> bool {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::Suits,
            crate::units::rust_goal::GoalArgs::Unit(Some(u)),
            sim_world,
        ) != 0
    }
    fn set_explore_tile(&mut self, goal: Option<GoalId>, [x, y]: [i32; 2], sim_world: &mut crate::World) {
        let mut io = EeUnitsGoalIo::default();
        io.i[0] = x as i64;
        io.i[1] = y as i64;
        super::goal_obj::invoke_io_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::ExploreSetTile,
            crate::units::rust_goal::GoalArgs::None,
            &mut io,
            sim_world,
        );
    }
}

use crate::units::group_obj::GroupHost;
use crate::units::rust_goal::EeUnitsGoalIo;

/// A scripted or sweep operation on an existing active group. Only planning
/// and spreading publish command markers.
pub(crate) enum GroupAction {
    Plan,
    KeepAttackers,
    KeepMobile,
    AroundUnit { target: Option<UnitHandle>, tile: [i32; 2] },
    AroundResource(Option<UnitHandle>),
    AroundTile([i32; 2]),
    ForUnload([i32; 2]),
}

impl GroupAction {
    pub(crate) fn apply(self, owner: &dyn GameWorld, group: crate::ids::GroupId, world: &mut crate::World) {
        let markers = !matches!(self, Self::KeepAttackers | Self::KeepMobile);
        let host = &mut AgGame { owner, markers };
        match self {
            Self::Plan => ag::plan(host, group, world),
            Self::KeepAttackers => ag::keep_attackers(host, group, world),
            Self::KeepMobile => ag::keep_mobile(host, group, world),
            Self::AroundUnit { target, tile } => {
                ag::spread_around_unit(host, group, ag::SpreadTarget::Handle(target), tile, world)
            }
            Self::AroundResource(target) => ag::spread_around_resource(host, group, target, world),
            Self::AroundTile(tile) => ag::spread_around_tile(host, group, tile, false, world),
            Self::ForUnload(tile) => ag::spread_around_tile(host, group, tile, true, world),
        }
    }
}

/// `kUnitCategory*` of `IsPriest()` and `IsTransport()`; the crusaders' unit types (`IsCrusader()`)
const PRIEST_CATEGORIES: [u64; 4] = [0xd, 0xe, 0x1a, 0x1e];
const TRANSPORT_CATEGORIES: [u64; 5] = [0x10, 0x11, 0x12, 0x21, 0x1d];
const CRUSADER_TYPES: [u64; 4] = [
    ee_data::known::unit::INF04_SHORT_SWORD_CRUSADER as u64,
    ee_data::known::unit::INF06_LONGSWORD_CRUSADER as u64,
    ee_data::known::unit::CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER as u64,
    ee_data::known::unit::CAV06_KNIGHT_CRUSADER as u64,
];

// (`c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there)
#[allow(clippy::unnecessary_cast)]
fn ag_unit_fields(world: &crate::World, unit: impl UnitHandleKey) -> EeUnitsAgUnit {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return EeUnitsAgUnit::default() };
    let class = u.class_in(world);
    let (x, y) = u.tile_xy();
    let mut o = EeUnitsAgUnit {
        class_obj: class.map(|c| c.handle()),
        complex: UnitHandle::from_u64(u.complex_unit_handle_in(world)),
        player: u.player_in(world).map(|p| p.key()),
        tile_x: x as i32,
        tile_y: y as i32,
        hit_points: u.hit_points() as i32,
        resource_amount: u.resource_amount() as i32,
        resource_type: u.resource_type() as u32,
        is_valid: u8::from(u.valid()),
        tile_height: u.tile_in(world).map_or(0.0, |t| t.height()),
        ..EeUnitsAgUnit::default()
    };
    if let Some(x) = u.complex_unit_in(world) {
        let c = x.complex_fields();
        o.goal_state = x.goal_id();
        o.container = c.mContainer.and_then(|id| world.units().key_of(id));
        o.power = x.power() as i32;
        o.formation_slot = x.formation_slot() as u32;
        o.velocity = c.mVelocity;
        o.location = x.location();
        o.commandable = u8::from(x.commandable());
        o.is_built = u8::from(x.is_built());
        o.detached = u8::from(c.mIsDetachedFromAI);
    }
    if let Some(c) = class {
        let f = &c.unit_class().fields;
        o.category = c.category() as u32;
        o.unit_type = c.unit_type() as u32;
        o.ai_kind = c.ai_kind() as u32;
        o.family = c.family() as u32;
        o.tile_size = c.tile_size() as i32;
        o.air_traffic_type = f.mAirTrafficType;
        o.class_max_velocity = f.mMaxVelocity;
        o.inner_sphere = f.mInnerCollisionSphere;
        o.can_attack_ground = u8::from(f.mCanAttackGround);
        o.paratrooper_bomber = u8::from(f.mIsParatrooperBomber);
        o.can_patrol = u8::from(f.mCanPatrol);
        o.has_special_attack = u8::from(f.mHasSpecialAttack);
        o.is_priest = u8::from(PRIEST_CATEGORIES.contains(&c.category()));
        o.is_crusader = u8::from(CRUSADER_TYPES.contains(&c.unit_type()));
        o.is_transport = u8::from(TRANSPORT_CATEGORIES.contains(&c.category()));
    }
    if let Some(s) = u.stats() {
        let f = &s.upgrade().fields;
        o.max_velocity = f.mMaxVelocity;
        o.acceleration = f.mAcceleration;
        o.max_angular_velocity = f.mMaxAngularVelocity;
        o.angular_acceleration = f.mAngularAcceleration;
        o.range = f.mRange;
        o.line_of_sight = f.mLineOfSight;
        o.attack = f.mAttack;
    }
    o
}

use super::uh_body::attack_class;
pub use super::uh_body::can_attack_class_in;

impl From<NewLocation> for crate::units::location::EeUnitsLocationGoal {
    fn from(l: NewLocation) -> Self {
        crate::units::location::EeUnitsLocationGoal {
            location: l.point,
            yaw: l.yaw,
            forced_move: l.forced,
            should_face: l.face,
            auto_waypoint: l.auto_waypoint,
            group_path_state: l.group_state,
            group_movement: false,
        }
    }
}
