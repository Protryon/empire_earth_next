//! Active group planning and the commands it issues to units, goals and formations.

#![cfg(not(test))]

use crate::units::uc_body::{EditTarget, UnitEdit};
use crate::world::game_hooks::GameWorld;
use std::ffi::c_void;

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
    fn live_handle(&self, id: u32) -> u64 {
        super::ffi::UnitLookup::Live.resolve_in(self, id) as u64
    }
    fn cast_target(&self, order: ag::CastOrder) -> (u64, u64) {
        super::player::PlayerQuery::read(
            super::commands::SplitTarget { technology: order.technology, target: order.target },
            self,
            order.player,
        )
    }

    // (`c_long` is 32 bits on Windows and 64 elsewhere: the cast is needed there)
    #[allow(clippy::unnecessary_cast)]
    fn group(&self, g: u64) -> EeUnitsAgGroup {
        let (f, goal, count) = self
            .groups()
            .get_raw(g)
            .map(|group| (group.fields, group.goal, group.units.len() as u32))
            .unwrap_or_default();
        EeUnitsAgGroup {
            goal,
            goal_kind: if goal == 0 {
                -1
            } else {
                i32::from(crate::units::goal_obj::goal_kind_at_in(self, goal as usize))
            },
            action: f.mAction as i32,
            count,
            speed: f.mSpeed,
            queued: f.mIsQueued as u8,
            moves_together: f.mMovesTogether as u8,
            special_attack: f.mIsSpecialAttack as u8,
        }
    }
    fn group_unit(&self, g: u64, i: u32) -> u64 {
        self.groups().get_raw(g).and_then(|gr| gr.units.get(i as usize)).copied().unwrap_or(0)
    }
    fn unit(&self, u: u64) -> EeUnitsAgUnit {
        ag_unit_fields(self, u)
    }
    fn queued_goal(&self, u: u64, q: u32) -> u64 {
        super::goals::with_queue_in(self, u, q as usize, |q| q.goals.first().copied().unwrap_or(0)).unwrap_or(0)
    }
    fn can_take(&self, storage: u64, resource_type: u32) -> bool {
        const RESOURCE_ANY: u64 = 1;
        super::rec::unit_in(self, storage).is_some_and(|unit| {
            let accepted = unit.unit.mResourceType as u64;
            accepted == RESOURCE_ANY || accepted == u64::from(resource_type)
        })
    }
    fn nearest_footprint(&self, u: u64, target: u64) -> (i32, i32) {
        let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(self, (u, target));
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
    fn can_attack_class(&self, u: u64, class: u64) -> bool {
        attack_class(self, u, class)
    }
    fn num_cargo(&self, u: u64) -> u32 {
        super::rec::UnitKey::ComplexOf(u).resolve(self).map_or(0, |(_, cx)| cx.complex.mCargo.len() as u32)
    }
    fn tile_units(&self, x: i32, y: i32) -> Vec<u64> {
        super::rec::MapSource::Active(0)
            .select(self)
            .and_then(|m| m.tile(i64::from(x), i64::from(y)).map(|t| t.units().to_vec()))
            .unwrap_or_default()
    }
    fn passable_by(&self, obj: u64, by: u64) -> bool {
        super::unit_calls::game::is_passable_by_in(self, obj, by)
    }
    fn can_cast(&self, u: u64, (calamity, node): (u64, u64)) -> bool {
        let Some((unit, class)) = super::rec::unit_and_class_in(self, u) else { return false };
        let cost = self
            .shared
            .environment
            .calamities
            .class(crate::tech::calamity_class::ClassKey::Handle(calamity))
            .map_or(0, |c| c.cost);
        unit.complex.mPower >= cost
            && class.is_some_and(|ty| {
                crate::ids::TechNodeId::from_raw(node)
                    .and_then(|id| self.tech().node_data(id))
                    .is_some_and(|d| d.contains_class(ty.fields.mUnitType as i32))
            })
    }
    fn location_fields(&self, goal: u64) -> LocationFields {
        let (b1c, l) = super::location::with_argument_in(self, goal);
        LocationFields { b1c, forced: l.forced_move, should_face: l.should_face, yaw: l.yaw }
    }
    fn goal_b1c(&self, goal: u64) -> bool {
        super::goal_obj::goal_b1c_in(self, goal)
    }
    fn attack_target(&self, goal: u64) -> u64 {
        super::goal_obj::GoalRecord::in_world(self, goal).attack().target
    }
    fn is_convert_attack(&self, goal: u64) -> bool {
        super::goal_obj::GoalRecord::in_world(self, goal).attack().convert != 0
    }
    fn heal_target(&self, goal: u64) -> u64 {
        super::goal_obj::GoalRecord::in_world(self, goal).heal().target
    }
    fn gather_targets(&self, goal: u64) -> Option<(u64, u64)> {
        if goal == 0 {
            return None;
        }
        let record = self.goals().get_raw(goal)?;
        if i32::from(record.kind) != ag::GOAL_GATHER {
            return None;
        }
        Some(match &record.state {
            crate::world::goal::GoalKind::Gather(g) => g.handles(),
            _ => (0, 0),
        })
    }
    fn has_action(&self, class: u64, action: i32) -> bool {
        self.unit_classes().by_handle(class).is_some_and(|c| super::script::class_action(self, c, action) != 0)
    }
    fn patrol_point(&self, goal: u64) -> u64 {
        super::patrol::order_point(self, goal)
    }
}

/// Commands from the player carry a saved target ID. A planner already holds
/// the target handle and uses the group's current player.
pub(super) enum MarkerSource {
    Planner { target: u64 },
    Player { player: u64, target: u32, queue: i32 },
}

impl MarkerSource {
    pub(super) fn send(self, _groups: &GameGroups<'_>, group: u64, command: i32, sim_world: &mut crate::World) {
        {
            let world = &mut *sim_world;
            let (target, player_id, queue) = match self {
                Self::Planner { target } => {
                    let player = go::player_of_in(world, group);
                    (target, world.player_by_handle(player).map_or(0, crate::world::Player::raw_id), 0)
                }
                Self::Player { player, target, queue } => {
                    let unit = crate::units::ffi::UnitLookup::Live.resolve_in(world, target) as u64;
                    let id = crate::world::PlayerView::from_world_handle(world, player).map_or(0, |p| p.id());
                    (unit, id, queue)
                }
            };
            let order = ag::MarkerOrder { group, target, player_id, command, queue };
            order.publish(world);
        }
    }
}

fn group_key(group: u64) -> go::G {
    group as go::G
}

pub(super) fn prepare_order(world: &mut crate::World, plan: &mut ag::Plan) -> Option<super::goal_obj::GoalCall> {
    let (goal, unload) = plan.prepare(world, world.has_outputs(), crate::astar::cm_unit::can_get_to_in)?;
    if unload {
        go::GroupOrder { group: plan.group, together: Some(true), ..Default::default() }.apply_in(world);
    }
    Some(super::goal_obj::GoalCall::from_record(
        goal,
        super::rust_goal::GoalAction::Location,
        world.goals().get_raw(goal),
    ))
}

struct Assignment {
    goal: GroupGoal,
    action: i32,
    queued: bool,
    pending: Option<u64>,
    phase: AssignmentPhase,
}

enum AssignmentPhase {
    Reset(Option<go::ResetPaths>),
    Retire(Option<u64>),
    Install(Option<u64>),
}

enum AssignmentCall {
    Builder(super::cu_records::FinalRelease),
    Delete(super::goal_obj::PendingDelete),
    Construct(super::goal_spec::PendingGoal),
}

impl Assignment {
    /// Finish each destructor before reading the next queue or goal.
    /// Once the old goal is gone an attack reads the current selection.
    fn advance(&mut self, world: &mut crate::World, group: u64) -> Option<AssignmentCall> {
        use super::{goal_obj::GoalMutation, goal_spec};
        if let AssignmentPhase::Reset(paths) = &mut self.phase {
            let paths = paths.get_or_insert_with(|| go::ResetPaths::begin(world, group_key(group)));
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
            (GroupGoal::Prepared(goal), None) => goal.as_ref().map(|g| g.as_ptr() as usize as u64),
            (source, None) => {
                let spec = match *source {
                    GroupGoal::Create(spec) => spec,
                    GroupGoal::Attack { selection, target, convert } => {
                        let attacker = go::command_id(world, go::first_unit(world, selection.0.cast()));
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
            go::install_goal::<GameGroups<'_>>(world, group_key(group), goal, self.queued, Some(self.action));
        } else {
            go::GroupOrder { group, action: Some(self.action), ..Default::default() }.apply_in(world);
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
        group: u64,
        goal: GroupGoal,
        queued: bool,
        action: i32,
        start: GroupStart,
        sim_world: &mut crate::World,
    ) {
        let (phase, pending) = match start {
            GroupStart::Replace => (AssignmentPhase::Retire(None), None),
            GroupStart::ResetPaths => (AssignmentPhase::Reset(None), None),
            GroupStart::Publish(player) => (AssignmentPhase::Install(None), Some(player.0 as u64)),
        };
        let mut plan = ag::Plan::new(group);
        self.advance_order(&mut plan, Some(Assignment { goal, action, queued, pending, phase }), sim_world);
        ag::plan_from(self, plan, sim_world);
    }

    fn advance_order(&mut self, plan: &mut ag::Plan, mut assignment: Option<Assignment>, sim_world: &mut crate::World) {
        use std::ops::ControlFlow;
        let call = loop {
            let edit = (|world: &mut crate::World| {
                if let Some(call) = assignment.as_mut().and_then(|order| order.advance(world, plan.group)) {
                    return ControlFlow::Continue(call);
                }
                ControlFlow::Break(prepare_order(world, plan))
            })(sim_world);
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
    ) -> Option<(u64, ag::Departure)> {
        go::next_departure(&mut GameGroups::for_owner(self.owner), walk, groups, sim_world)
    }
    fn remove(&mut self, g: u64, u: u64, sim_world: &mut crate::World) {
        go::remove_unit(&mut GameGroups::for_owner(self.owner), group_key(g), u, sim_world)
    }
    fn finish(&mut self, g: u64, sim_world: &mut crate::World) {
        go::finish(&mut GameGroups::for_owner(self.owner), group_key(g), sim_world)
    }
    fn request_all_paths(&mut self, g: u64, sim_world: &mut crate::World) {
        go::request_all_paths(&mut GameGroups::for_owner(self.owner), group_key(g), sim_world)
    }
    fn request_paths(&mut self, g: u64, units: &[u64], sim_world: &mut crate::World) {
        go::request_paths(&mut GameGroups::for_owner(self.owner), group_key(g), units, sim_world);
    }
    fn send_command(&mut self, g: u64, target: u64, command: u32, sim_world: &mut crate::World) {
        if self.markers {
            MarkerSource::Planner { target }.send(&GameGroups::for_owner(self.owner), g, command as i32, sim_world);
        }
    }
    fn arrange(
        &mut self,
        group: u64,
        center: [f32; 3],
        facing: ag::FormationFacing,
        scan: &mut ag::FormationScan,
        sim_world: &mut crate::World,
    ) -> Option<ag::FormationStep> {
        (|world: &mut crate::World| {
            if let Some(held) = scan.held_aircraft(world, group, center, facing) {
                return Some(held);
            }
            go::Arrange { group, center, facing }.apply_in(world).map(ag::FormationStep::Ready)
        })(sim_world)
    }
    fn join_split(
        &mut self,
        groups: &mut ag::SplitGroups,
        unit: u64,
        route: ag::SplitRoute,
        sim_world: &mut crate::World,
    ) {
        go::AdmissionPass::Split { groups, unit, route }.run(&mut GameGroups::for_owner(self.owner), sim_world);
    }
    fn launch(&mut self, g: u64, order: crate::units::ag::SplitOrder, sim_world: &mut crate::World) {
        let crate::units::ag::SplitOrder { group: ng, goal, action, target, command } = order;
        // Both seeds have inert constructors. Copy the source formation,
        // read the leader and publish the new goal before starting the plan.
        let mut plan = ag::Plan::new(ng);
        let (player, call) = {
            let world = &mut *sim_world;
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
            go::install_goal::<GameGroups<'_>>(world, group_key(ng), goal, queued, Some(action));
            crate::units::player::with_player_mut_in(world, player, |p| {
                p.group_lists.as_mut().map(|lists| lists.get_mut(go::GroupList::Pending).push(ng))
            })
            .flatten()
            .expect("live player for group lists");
            (player, prepare_order(world, &mut plan))
        };
        plan.location = call.map(|call| call.location_for_owner(self.owner, sim_world));
        ag::plan_from(self, plan, sim_world);
        self.send_command(ng, target, command, sim_world);
        crate::units::selection::acknowledge_group(self.owner, player, ng, sim_world);
    }
    fn clear_goal_queue(&mut self, u: u64, q: u32, sim_world: &mut crate::World) {
        cu_misc::clear_goal_queue(&mut ComplexUnitGame::for_owner(self.owner), u, i64::from(q), sim_world);
    }
    fn clear_goals(&mut self, u: u64, q: u32, sim_world: &mut crate::World) {
        super::cu_life::clear_goals(&mut ComplexUnitGame::for_owner(self.owner), u, i64::from(q as i32), sim_world);
    }
    fn queue_goal(&mut self, u: u64, goal: u64, q: u32, sim_world: &mut crate::World) {
        queue_goal(self.owner, u, goal, q as i32, sim_world);
    }
    fn set_flight_goal(&mut self, unit: u64, goal: u64, sim_world: &mut crate::World) -> i32 {
        goals::QueuePass::flight(goal).run(self.owner, unit, sim_world).command() as i32
    }
    fn set_goal(&mut self, u: u64, goal: u64, q: u32, sim_world: &mut crate::World) {
        goals::unit_set_goal_in(self.owner, u, goals::QueueEntry { index: q as usize, goal }, false, sim_world);
    }
    fn queue_add(&mut self, u: u64, goal: u64, q: u32, sim_world: &mut crate::World) {
        // `mGoalQueues[q].Add(goal)` (goals.rs)
        queue_goal(self.owner, u, goal, q as i32, sim_world);
    }
    fn add_time(&mut self, u: u64, sim_world: &mut crate::World) {
        goals::change_timer_in(self.owner, u, 1, goals::TimerUpdate::Extend { delay: 1 }, sim_world);
    }
    fn act(&mut self, u: u64, action: i32, sim_world: &mut crate::World) {
        super::cu_body::start_action(&mut ComplexUnitGame::for_owner(self.owner), u, i64::from(action), sim_world);
        super::uck_kinds::game::current_action(self.owner, u, true, sim_world);
    }
    fn squadron(&mut self, u: u64, goal: u64, flag: bool, queued: bool, sim_world: &mut crate::World) {
        let mut game = ComplexUnitGame::for_owner(self.owner);
        if queued {
            cu_world::queue_squadron_goals(&mut game, u, goal, flag, sim_world);
        } else {
            cu_world::set_squadron_goals(&mut game, u, goal, flag, sim_world);
        }
    }
    fn clear_gathered(&mut self, u: u64, sim_world: &mut crate::World) {
        cu_misc::set_gathered_resource(&mut ComplexUnitGame::for_owner(self.owner), u, 0, sim_world);
    }
    fn set_special_attack(&mut self, u: u64, v: bool, sim_world: &mut crate::World) {
        EditTarget::Direct(u).edit(
            &mut super::eu_more::Game::for_owner(self.owner),
            UnitEdit::SpecialAttack(v),
            sim_world,
        );
    }
    fn place_member(
        &mut self,
        slot: ag::Slot,
        group: &EeUnitsAgGroup,
        (index, rank): (u32, i32),
        sim_world: &mut crate::World,
    ) -> (ag::FormationPlace, Option<u64>) {
        {
            let world = &mut *sim_world;
            let place = ag::FormationPlace::read(world, slot.unit, group, index);
            UnitEdit::Formation { slot: place.slot, rank }.apply_in(world, slot.unit);
            let goal = place.location(slot).map(|l| {
                crate::units::goal_obj::GoalSeed::Location(l.into())
                    .insert_in(world, l.b1c)
                    .expect("a location needs no targets")
            });
            (place, goal)
        }
    }
    fn can_convert(&mut self, u: u64, target: u64, flag: &mut bool, sim_world: &mut crate::World) -> bool {
        // (the flag in place: `io.list` names the caller's bool)
        crate::units::ucp_people::game::ee_units_ucp_can_convert(
            self.owner,
            u as usize as *mut c_void,
            target as usize as *mut c_void,
            flag,
            sim_world,
        )
    }
    fn seen_by(&mut self, target: u64, player: u64, sim_world: &crate::World) -> bool {
        // `EECombatIsSeenBy(target, player, true)` (cg_query.rs)
        // SAFETY: a live unit and player
        crate::combat::cg_query::is_seen_by_for(self.owner, target, player, true, sim_world)
    }
    fn can_priest_convert(&mut self, u: u64, target: u64, sim_world: &mut crate::World) -> bool {
        crate::units::uu_body::game::can_priest_convert(self.owner, u, target, sim_world)
    }
    fn dereference(&mut self, u: u64, sim_world: &mut crate::World) {
        GameGroups::for_owner(self.owner).dereference_unit(u, sim_world)
    }
    fn rect_closest(&mut self, r: Rect, p: [f32; 2]) -> [f32; 2] {
        // `U2DRectangle<float>::GetClosestPoint` (ee_base math u2d.rs)
        ee_base::math::u2d::rect_closest_point([r.left, r.top, r.right, r.bottom], p)
    }
    fn clone_for_yard(&mut self, unit: u64, goal: u64, sim_world: &mut crate::World) -> (u64, bool) {
        super::goal_obj::clone_order_for_owner(self.owner, goal, false, Some((unit, 2)), sim_world)
    }
    fn clone_goal(&mut self, goal: u64, sim_world: &mut crate::World) -> u64 {
        crate::units::goal_obj::clone_goal_in(self.owner, goal, sim_world)
    }
    fn delete_goal(&mut self, goal: u64, sim_world: &mut crate::World) {
        crate::units::goal_obj::delete_goal_in(self.owner, goal, sim_world);
    }
    fn new_location(&mut self, l: NewLocation, sim_world: &mut crate::World) -> u64 {
        // `EEUGRust::NewLocation(&point, b1c, forced, face, yaw, auto_waypoint, group_state)` (goal_calls.rs)
        crate::units::goal_calls::goal_new_location_in(self.owner, l.b1c, l.into(), sim_world)
    }
    fn new_unload(&mut self, u: u64, x: i32, y: i32, sim_world: &mut crate::World) -> u64 {
        crate::units::goal_calls::unload_in(self.owner, true, u, [x, y], sim_world)
    }
    fn can_unload_at_destination(&mut self, goal: u64, sim_world: &mut crate::World) -> bool {
        goal_call(
            self.owner,
            crate::units::rust_goal::GoalAction::UnloadCanUnload,
            goal,
            0,
            0,
            &mut EeUnitsGoalIo::default(),
            sim_world,
        ) != 0
    }
    fn prepare_formation_goal(
        &mut self,
        goal: u64,
        behind: bool,
        carrier: Option<(u64, u32)>,
        sim_world: &mut crate::World,
    ) -> bool {
        {
            let world = &mut *sim_world;
            crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::Formation { behind })
                .apply_in(world.goals_mut(), goal);
            carrier.is_some_and(|(unit, queue)| ag::AgRecords::queued_goal(world, unit, queue) == 0)
        }
    }
    fn set_gather_storage(&mut self, goal: u64, storage: u64, sim_world: &mut crate::World) {
        goal_call(
            self.owner,
            crate::units::rust_goal::GoalAction::GatherSetStorage,
            goal,
            storage,
            0,
            &mut EeUnitsGoalIo::default(),
            sim_world,
        );
    }
    fn clear_attacker(&mut self, goal: u64, sim_world: &mut crate::World) {
        crate::combat::goal_attack::set_attacker(self.owner, goal, 0, sim_world);
    }
    fn suits(&mut self, goal: u64, u: u64, sim_world: &mut crate::World) -> bool {
        goal_call(
            self.owner,
            crate::units::rust_goal::GoalAction::Suits,
            goal,
            u,
            0,
            &mut EeUnitsGoalIo::default(),
            sim_world,
        ) != 0
    }
    fn set_explore_tile(&mut self, goal: u64, x: i32, y: i32, sim_world: &mut crate::World) {
        let mut io = EeUnitsGoalIo::default();
        io.i[0] = x as i64;
        io.i[1] = y as i64;
        goal_call(self.owner, crate::units::rust_goal::GoalAction::ExploreSetTile, goal, 0, 0, &mut io, sim_world);
    }
}

use crate::units::group_obj::GroupHost;
use crate::units::rust_goal::EeUnitsGoalIo;

/// One body of a goal (`EEUnitGoal::Call`).
fn goal_call(
    owner: &dyn crate::world::game_hooks::GameWorld,
    op: crate::units::rust_goal::GoalAction,
    goal: u64,
    a: u64,
    b: u64,
    io: &mut EeUnitsGoalIo,
    sim_world: &mut crate::World,
) -> i64 {
    crate::units::goal_obj::invoke_io_in(owner, goal, op, (a, b), io, sim_world)
}

// ---- the entry points (the `EEActiveGroup` members; `group` is the group's address)

/// `EEActiveGroup::Plan`.
pub fn ee_units_ag_plan(owner: &dyn crate::world::game_hooks::GameWorld, group: u64, sim_world: &mut crate::World) {
    ag::plan(&mut AgGame { owner, markers: true }, group, sim_world)
}

/// `EEActiveGroup::KeepAttackers`.
pub fn ee_units_ag_keep_attackers(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: u64,
    sim_world: &mut crate::World,
) {
    ag::keep_attackers(&mut AgGame { owner, markers: false }, group, sim_world)
}

/// `EEActiveGroup::KeepMobileUnits`.
pub fn ee_units_ag_keep_mobile(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: u64,
    sim_world: &mut crate::World,
) {
    ag::keep_mobile(&mut AgGame { owner, markers: false }, group, sim_world)
}

/// `EEActiveGroup::SpreadAroundUnit(target, x, y)`.
pub fn ee_units_ag_spread_around_unit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: u64,
    target: u64,
    x: i32,
    y: i32,
    sim_world: &mut crate::World,
) {
    ag::spread_around_unit(
        &mut AgGame { owner, markers: true },
        group,
        ag::SpreadTarget::Handle(target),
        x,
        y,
        sim_world,
    )
}

/// `EEActiveGroup::SpreadAroundResource(target)`.
pub fn ee_units_ag_spread_around_resource(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: u64,
    target: u64,
    sim_world: &mut crate::World,
) {
    ag::spread_around_resource(&mut AgGame { owner, markers: true }, group, target, sim_world)
}

/// `EEActiveGroup::SpreadAroundTile(x, y)` (`for_unload` 0) and `SpreadForUnload(x, y)` (1).
pub fn ee_units_ag_spread_around_tile(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: u64,
    x: i32,
    y: i32,
    for_unload: u8,
    sim_world: &mut crate::World,
) {
    ag::spread_around_tile(&mut AgGame { owner, markers: true }, group, x, y, for_unload != 0, sim_world)
}

/// `kUnitCategory*` of `IsPriest()` and `IsTransport()`; the crusaders' unit types (`IsCrusader()`)
const PRIEST_CATEGORIES: [u64; 4] = [0xd, 0xe, 0x1a, 0x1e];
const TRANSPORT_CATEGORIES: [u64; 5] = [0x10, 0x11, 0x12, 0x21, 0x1d];
const CRUSADER_TYPES: [u64; 4] = [0x2e6, 0x2e7, 0x2e8, 0x2e9];

// (`c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there)
#[allow(clippy::unnecessary_cast)]
fn ag_unit_fields(world: &crate::World, unit: u64) -> EeUnitsAgUnit {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return EeUnitsAgUnit::default() };
    let class = u.class_in(world);
    let (x, y) = u.tile_xy();
    let mut o = EeUnitsAgUnit {
        obj: u.handle(),
        class_obj: class.map_or(0, |c| c.handle()),
        complex: u.complex_unit_handle_in(world),
        player: u.player_in(world).map_or(0, |p| p.handle()),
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
        o.goal_state = x.goal_handle();
        o.container = world.units().handle_of_opt(c.mContainer);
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

/// `EEComplexUnit::QueueGoal(goal, item)`: the goal appended to queue `item` (the unit its owner), then
/// `RefreshGoals()` and `RefreshActiveGoal()` (units round 20: was C++, EEComputerPlayer.cpp, through EEGroup.cpp's
/// hosts).
pub(crate) fn queue_goal(owner: &dyn GameWorld, unit: u64, goal: u64, item: i32, sim_world: &mut crate::World) {
    use crate::units::goals;
    goals::queue_and_refresh(
        owner,
        super::unit_queries::UnitQueries { unit, class: 0 },
        goals::QueueEntry { index: item as usize, goal },
        sim_world,
    );
}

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
