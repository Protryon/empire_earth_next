//! Orders issued to the active group of a scenario effect run.

use super::placement_effects::PlacementEffects;
use super::run_state::EeScenarioRunState;
use crate::ids::UnitHandle;
use crate::unit_ids::{EEUnitActionID as Action, EEUnitKindFlag as Kind};
use crate::units::group_obj;

/// A missing id inside the active range represents a stale member. Preserve
/// its slot so an order can continue to later members.
pub struct GroupSlot {
    pub count: u32,
    pub id: Option<u32>,
}

impl GroupSlot {
    pub(super) fn read(world: &crate::World, group: crate::ids::GroupId, index: u32) -> Self {
        let members = group_obj::members(world, group);
        let id = members.get(index as usize).and_then(|&unit| world.units().get_by_handle(unit)).map(|u| u.rts.mUnitID);
        Self { count: members.len() as u32, id }
    }
}

#[cfg(not(test))]
use crate::{
    scenario::{unit_effects::UnitEffects, world_views as views},
    units::{ag_host as ag, group_host as go},
};

/// Task groups are pending before the first member joins. Stances instead
/// publish to the unit's current owner after changing its active group.
pub(super) enum Members<'a> {
    Task { player: u32, units: &'a [i64], service_idle_aircraft: bool },
    Stance(u32),
}

fn queue_group(world: &mut crate::World, player: Option<crate::ids::PlayerHandle>, group: crate::ids::GroupId) {
    let player = world.player_by_handle_mut(player).expect("live group owner");
    player.group_lists.as_mut().expect("live player for group lists").pending.push(group);
}

impl Members<'_> {
    pub(super) fn next_member(
        &self,
        world: &mut crate::World,
        state: &mut EeScenarioRunState,
        index: usize,
        header: Option<crate::world::view::Header>,
    ) -> Option<Option<UnitHandle>> {
        use crate::unit_ids::EEUnitMovementFlag::kMovementAir;
        use crate::units::{rec, uu_cases::world_unit_in};
        use crate::world::group::GroupKind;
        let member = |world: &crate::World, id| {
            if header.is_some() {
                world_unit_in(world, id)
            } else {
                crate::units::uu_cases::scenario_unit_in(world, id)
            }
        };
        match *self {
            Self::Task { player, units, service_idle_aircraft } => {
                if index == 0 {
                    let view = header.map(|header| header.of(world));
                    let player =
                        super::world_views::roster_player(world, view, player as i32).expect("task source owner").key();
                    state.mGroup = Some(group_obj::new_in(world, GroupKind::Active, player, 0));
                    queue_group(world, Some(player), state.task_group());
                }
                let id = *units.get(index)? as u32;
                let handle = member(world, id);
                let part = crate::world::UnitView::from_world_handle(world, handle);
                let complex = part.and_then(|u| u.complex_unit_in(world));
                let unit = complex.map(|u| u.key());
                if service_idle_aircraft
                    && part
                        .and_then(|u| u.class_in(world))
                        .is_some_and(|class| class.unit_class().fields.mDomains & kMovementAir as u8 != 0)
                    && complex.is_some_and(|c| c.command_type() == Action::kActionIdle as u32)
                {
                    service_aircraft(world, unit);
                }
                Some(unit)
            }
            Self::Stance(id) => {
                let unit = rec::complex_of(world, member(world, id));
                let player = rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer).and_then(|id| world.player_key(id));
                if index == 0 {
                    state.mGroup = Some(group_obj::new_active_group(world, player));
                    Some(unit)
                } else {
                    queue_group(world, player, state.task_group());
                    None
                }
            }
        }
    }
}

#[cfg(not(test))]
/// Prepare a patrol route or the list of caster technologies before group
/// allocation. Adding a member can reenter, so resume with a fresh edit.
pub(super) fn assemble_group<T>(
    scene: views::ScenarioContext<'_>,
    state: &mut EeScenarioRunState,
    members: Members<'_>,
    prepare: impl FnOnce(views::ScenarioRecords<'_>, &mut EeScenarioRunState) -> Option<T>,
    sim_world: &mut crate::World,
) -> Option<T> {
    let count = match members {
        Members::Task { units, .. } => units.len().max(1),
        Members::Stance(_) => 2,
    };
    let mut groups = go::GameGroups::for_owner(scene.owner());
    let mut prepare = Some(prepare);
    let mut result = None;
    for index in 0..count {
        let Some(unit) = scene.edit(
            |edit| {
                if let Some(start) = prepare.take() {
                    result = Some(start(edit.snapshot(), state)?);
                }
                edit.group_member(state, &members, index)
            },
            sim_world,
        ) else {
            break;
        };
        if let Some(unit) = unit {
            group_obj::add_member(&mut groups, state.task_group(), unit, true, sim_world);
        }
    }
    result
}

pub(super) enum PatrolPhase {
    Begin { require_on_map: bool },
    Destination,
    Register,
}

impl PatrolPhase {
    /// Each point can run unit logic. Re-read the route after each addition
    /// and resolve the leader again when registering the completed patrol.
    pub(super) fn advance(
        self,
        world: &mut crate::World,
        state: &mut EeScenarioRunState,
        destination: [f32; 2],
    ) -> Option<(u64, [f32; 2], Self)> {
        use crate::units::{goal_calls, patrol, patrol_group};
        match self {
            Self::Begin { require_on_map } => {
                state.mGroupGoal = Some(goal_calls::empty_patrol_in(world, true));
                let first = group_obj::unit_at(world, state.task_group(), 0);
                let start = world.units().get_by_handle(first).map(|u| [u.rts.mTileX, u.rts.mTileY]);
                let tile = patrol_start(start, require_on_map)?;
                Some((patrol::group_in(world, state.mGroupGoal), tile.map(|v| v as f32), Self::Destination))
            }
            Self::Destination => Some((patrol::group_in(world, state.mGroupGoal), destination, Self::Register)),
            Self::Register => {
                let route = patrol::group_in(world, state.mGroupGoal);
                let leader = group_obj::unit_at(world, state.task_group(), 0);
                patrol_group::register_route(world, UnitHandle::opt_u64(leader), route);
                None
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum TaskDestination {
    Object(u32),
    Area { unset: bool },
}

impl TaskDestination {
    fn accepts(self, unit: &super::effect::EffectUnit) -> bool {
        super::task::taskable(unit)
            && (matches!(self, Self::Area { .. })
                || unit.on_tile
                || (unit.container.is_some()
                    && i64::from(unit.container_type) == super::effect::EE_SCENARIO_K_TYPE_AIRPORT))
    }
}

#[derive(Default)]
pub struct TaskBatch {
    pub(super) sources: Vec<i64>,
    pub(super) targets: Vec<i64>,
}

pub(super) struct TaskScan {
    object: u32,
    destination: TaskDestination,
    scan: super::unit_effects::MemberScan,
    batch: TaskBatch,
}

impl TaskScan {
    fn new(object: u32, destination: TaskDestination) -> Self {
        Self { object, destination, scan: Default::default(), batch: Default::default() }
    }

    /// Read the original count once and each ID after the preceding enable
    /// or placement. Resolve the target list only when all sources are ready.
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        manager: Option<crate::ids::ScenarioManagerId>,
    ) -> Option<u32> {
        use super::unit_change::UnitMutation;
        use super::unit_effects::{DetachTask, TaskPermissions};
        use super::unit_views::SavedUnit;
        loop {
            let lists = match manager {
                Some(manager) => super::store::ScenarioLists::new(world.scenario(), Some(manager)),
                None => super::store::ScenarioLists::current(world),
            };
            if !self.scan.finished() {
                let members = lists.object(self.object as usize).expect("live task object");
                let next = self.scan.remaining(&members.mUnits.items).find_map(|id| {
                    let unit = SavedUnit::resolve(world, id);
                    self.destination.accepts(&unit.effect()?).then_some((id, unit.handle))
                });
                if let Some((id, part)) = next {
                    let complex = DetachTask.apply(world, part);
                    if let Some(key) = world.units().id_of_handle(complex) {
                        crate::units::step::UnitStep::retained(world, key).enable(0);
                    }
                    if matches!(self.destination, TaskDestination::Object(_)) {
                        TaskPermissions { installed: manager.is_some() }.apply(world, part);
                        self.batch.sources.push(i64::from(id));
                        continue;
                    }
                    return Some(id);
                }
            }
            if let TaskDestination::Object(task) = self.destination {
                let targets = lists.object(task as usize).expect("live task target");
                self.batch.targets.extend(
                    targets
                        .mUnits
                        .items
                        .iter()
                        .copied()
                        .filter(|&id| SavedUnit::resolve(world, id).effect().is_some())
                        .map(i64::from),
                );
            }
            return None;
        }
    }
}

/// Repair issues one order per original slot, including missing entries.
/// Dropoff acknowledges any nonempty group. Other orders need a live leader.
#[derive(Clone, Copy)]
pub enum GroupFinish {
    Repair(u32),
    Dropoff,
    PatrolPoint,
}

impl GroupFinish {
    fn acknowledge(self, leader: &GroupSlot) -> bool {
        match self {
            Self::Dropoff => leader.count != 0,
            _ => leader.id.is_some(),
        }
    }
}

pub(super) struct Finishing {
    task: GroupFinish,
    index: u32,
    limit: Option<u32>,
}

pub(super) struct Repair {
    id: u32,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
}

impl Finishing {
    fn new(task: GroupFinish) -> Self {
        Self { task, index: 0, limit: None }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        group: crate::ids::GroupId,
        player: u32,
    ) -> Option<Repair> {
        use super::unit_views::SavedUnit;
        if let GroupFinish::Repair(target) = self.task {
            let slot = GroupSlot::read(world, group, self.index);
            if self.index < *self.limit.get_or_insert(slot.count) {
                self.index += 1;
                let id = slot.id.unwrap_or(u32::MAX);
                return Some(Repair {
                    id,
                    target: SavedUnit::resolve(world, target).handle,
                    unit: SavedUnit::resolve(world, id).complex_handle(),
                });
            }
        }
        if self.task.acknowledge(&GroupSlot::read(world, group, 0)) {
            crate::units::upgrade_media::GroupCue::ScenarioOrder(group.to_raw())
                .queue_in(world, crate::units::player_units::Roster::Slot(player as usize));
        }
        None
    }
}

pub trait GroupOrders {
    fn group_slot(&mut self, index: u32, sim_world: &crate::World) -> GroupSlot;
    fn group_keep_mobile(&mut self, sim_world: &mut crate::World);
    fn prepare_task(&mut self, object: u32, destination: TaskDestination, sim_world: &mut crate::World) -> TaskBatch;
    fn task_group(
        &mut self,
        player: u32,
        units: &[i64],
        service_idle_aircraft: bool,
        spell: Option<super::calamity_effects::CalamityIndex>,
        sim_world: &mut crate::World,
    );
    fn group_can_gather(&mut self, target: u32, sim_world: &crate::World) -> bool;
    fn group_gather(&mut self, target: u32, sim_world: &mut crate::World);
    fn group_attack(&mut self, target: u32, sim_world: &mut crate::World);
    fn group_spread(&mut self, x: i32, y: i32, sim_world: &mut crate::World);
    fn finish_group(&mut self, player: u32, task: GroupFinish, sim_world: &mut crate::World);
    fn group_dropoff(&mut self, target: u32, sim_world: &mut crate::World);
    fn group_patrol_point(&mut self, target: u32, sim_world: &mut crate::World);
    fn group_patrol_to(&mut self, player: u32, x: f32, y: f32, require_on_map: bool, sim_world: &mut crate::World);
    fn group_move(&mut self, x: f32, y: f32, normal: bool, sim_world: &mut crate::World);
    fn update_active_units(&mut self, sim_world: &mut crate::World);
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: crate::scenario::host::Host> GroupOrders for T {
    fn group_slot(&mut self, index: u32, _sim_world: &crate::World) -> GroupSlot {
        let count = self.record(Trace::GroupCount, &[]) as u32;
        let id = if index >= count {
            None
        } else if index == 0 {
            u32::try_from(self.record(Trace::GroupFirst, &[])).ok()
        } else {
            u32::try_from(self.record(Trace::GroupUnit, &[i64::from(index)])).ok()
        };
        GroupSlot { count, id }
    }
    fn group_keep_mobile(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::GroupKeepMobile, &[]);
    }
    fn prepare_task(&mut self, object: u32, destination: TaskDestination, sim_world: &mut crate::World) -> TaskBatch {
        use super::effect::{count, exists, unit, unit_at};
        let mut batch = TaskBatch::default();
        for i in 0..count(self, object, sim_world) {
            let id = unit_at(self, object, i, sim_world);
            if !destination.accepts(&unit(self, id, sim_world)) {
                continue;
            }
            self.record(Trace::TaskPrepare, &[i64::from(id as u32)]);
            if let TaskDestination::Area { unset } = destination {
                if !self.assign_area(id as u32, unset, sim_world) {
                    continue;
                }
            }
            batch.sources.push(id);
        }
        if let TaskDestination::Object(task) = destination {
            for i in 0..count(self, task, sim_world) {
                let id = unit_at(self, task, i, sim_world);
                if exists(self, id, sim_world) {
                    batch.targets.push(id);
                }
            }
        }
        batch
    }
    fn task_group(
        &mut self,
        player: u32,
        units: &[i64],
        service_idle_aircraft: bool,
        spell: Option<super::calamity_effects::CalamityIndex>,
        _sim_world: &mut crate::World,
    ) {
        if let Some(kind) = spell {
            self.record(Trace::CalNodes, &[i64::from(player), i64::from(kind.0)]);
        }
        self.record(Trace::GroupNew, &[i64::from(player)]);
        for &id in units {
            self.record(
                if service_idle_aircraft { Trace::GroupAddTasked } else { Trace::GroupAdd },
                &[i64::from(id as u32)],
            );
        }
    }
    fn group_can_gather(&mut self, target: u32, _sim_world: &crate::World) -> bool {
        self.record(Trace::GroupCanGather, &[i64::from(target)]) != 0
    }
    fn group_gather(&mut self, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::GroupGather, &[i64::from(target)]);
    }
    fn group_attack(&mut self, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::GroupAttack, &[i64::from(target)]);
    }
    fn group_spread(&mut self, x: i32, y: i32, _sim_world: &mut crate::World) {
        self.record(Trace::GroupSpread, &[i64::from(x), i64::from(y)]);
    }
    fn finish_group(&mut self, player: u32, task: GroupFinish, sim_world: &mut crate::World) {
        if let GroupFinish::Repair(target) = task {
            let first = self.group_slot(0, sim_world);
            for index in 0..first.count {
                let id = if index == 0 { first.id } else { self.group_slot(index, sim_world).id };
                self.record(Trace::Repair, &[i64::from(id.unwrap_or(u32::MAX)), i64::from(target)]);
            }
        }
        if task.acknowledge(&self.group_slot(0, sim_world)) {
            self.record(Trace::Acknowledge, &[i64::from(player)]);
        }
    }
    fn group_dropoff(&mut self, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::GroupDropoff, &[i64::from(target)]);
    }
    fn group_patrol_point(&mut self, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::GroupPatrolPoint, &[i64::from(target)]);
    }
    fn group_patrol_to(&mut self, player: u32, x: f32, y: f32, require_on_map: bool, _sim_world: &mut crate::World) {
        self.record(
            Trace::GroupPatrolTo,
            &[i64::from(player), i64::from(x.to_bits()), i64::from(y.to_bits()), i64::from(require_on_map)],
        );
    }
    fn group_move(&mut self, x: f32, y: f32, normal: bool, _sim_world: &mut crate::World) {
        self.record(Trace::GroupMove, &[i64::from(x.to_bits()), i64::from(y.to_bits()), i64::from(normal)]);
    }
    fn update_active_units(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::UpdateActive, &[]);
    }
}

/// Patrol construction precedes the previous goal's destructor. Attack
/// construction can call back into the simulation after that destructor.
#[derive(Clone, Copy)]
pub(super) enum GroupTask {
    Gather(u32),
    Dropoff(u32),
    Explore,
    Move { point: [f32; 2], forced: bool },
    Rejected([i32; 2]),
    Patrol,
    PatrolPoint(u32),
    Attack(u32),
}

impl GroupTask {
    /// Resolve saved IDs and allocate together. Attack and patrol return the
    /// staged goal to the caller for installation after this borrow.
    pub(super) fn install(
        self,
        world: &mut crate::World,
        state: &mut EeScenarioRunState,
        installed: bool,
    ) -> Option<crate::units::goal_spec::PendingGoal> {
        use crate::units::goal_spec::GoalPlan;
        use crate::units::{goal_obj::GoalSeed, group_host::GameGroups, location::EeUnitsLocationGoal, uu_cases};
        let resolve = if installed { uu_cases::scenario_unit_in } else { uu_cases::world_unit_in };
        let location = |[x, y]: [f32; 2], forced_move| {
            GoalSeed::Location(EeUnitsLocationGoal { location: [x, y, 0.], forced_move, ..Default::default() })
        };
        let (seed, action) = match self {
            Self::Gather(id) => (
                Some(GoalSeed::Gather { resource: crate::ids::UnitHandle::opt_u64(resolve(world, id)), storage: 0 }),
                Action::kActionGatherResource,
            ),
            Self::Dropoff(id) => {
                let storage = super::world_views::ScenarioUnit::PlayerBucket(id)
                    .complex_in(world)
                    .map_or(0, |(handle, _)| handle.raw_u64());
                (Some(GoalSeed::Gather { resource: 0, storage }), Action::kActionDropoffResource)
            }
            Self::Explore => (Some(GoalSeed::Explore), Action::kActionFindUnexploredArea),
            Self::Move { point, forced } => (Some(location(point, forced)), Action::kActionPrepareToMove),
            Self::Rejected(tile) => (Some(location(tile.map(|v| v as f32), true)), Action::kActionPrepareToMove),
            Self::Patrol => (None, Action::kActionMoveToNextPatrolPoint),
            Self::Attack(id) => {
                let first = group_obj::unit_at(world, state.task_group(), 0);
                let target = resolve(world, id);
                return Some(
                    GoalPlan::attack(true, UnitHandle::opt_u64(first), UnitHandle::opt_u64(target), false).stage(world),
                );
            }
            Self::PatrolPoint(id) => {
                let (unit, route) = super::world_views::ScenarioUnit::PlayerBucket(id)
                    .complex_in(world)
                    .and_then(|(handle, key)| {
                        Some((
                            handle.raw_u64(),
                            world.units().get(key)?.complex.mPatrolGroup.map_or(0, crate::ids::PatrolGroupId::to_raw),
                        ))
                    })
                    .unwrap_or_default();
                return Some(GoalPlan::patrol_route(true, route, unit).stage(world));
            }
        };
        if let Some(seed) = seed {
            state.mGroupGoal = Some(seed.insert_in(world, true).expect("a resolved scenario goal"));
        }
        group_obj::install_goal::<GameGroups<'_>>(
            world,
            state.task_group(),
            state.mGroupGoal,
            false,
            Some(action as i32),
        );
        None
    }
}

#[cfg(not(test))]
impl crate::scenario::host::EeScenarioHost<'_> {
    pub(super) fn plan_group(&mut self, task: GroupTask, sim_world: &mut crate::World) {
        let owner = self.scene.owner();
        let state = self.ctx.run_state_mut().expect("effect run");
        let mut groups = go::GameGroups::for_owner(owner);
        // A patrol point is retained before the old goal is destroyed. The
        // rejected transport group is already rebuilt without a current goal.
        if !matches!(task, GroupTask::PatrolPoint(_) | GroupTask::Rejected(_)) {
            group_obj::clear_goal(&mut groups, state.task_group(), sim_world);
        }
        if let Some(pending) = self.scene.edit(|edit| edit.install_group_task(state, task), sim_world) {
            state.mGroupGoal = Some(crate::units::goal_spec::finish(owner, pending, sim_world));
            let action = if matches!(task, GroupTask::PatrolPoint(_)) {
                group_obj::clear_goal(&mut groups, state.task_group(), sim_world);
                Action::kActionMoveToNextPatrolPoint
            } else {
                Action::kActionAttackEnemyUnit
            };
            group_obj::order_goal(
                &mut groups,
                state.task_group(),
                state.mGroupGoal,
                false,
                Some(action as i32),
                sim_world,
            );
        }
        ag::GroupAction::Plan.apply(owner, state.task_group(), sim_world);
    }
}

#[cfg(not(test))]
impl GroupOrders for crate::scenario::host::EeScenarioHost<'_> {
    fn group_slot(&mut self, index: u32, sim_world: &crate::World) -> GroupSlot {
        let group = self.ctx.run_state_mut().expect("effect run").mGroup;
        self.scene.records(|records| records.group_slot(group, index), sim_world)
    }
    fn group_keep_mobile(&mut self, sim_world: &mut crate::World) {
        ag::GroupAction::KeepMobile.apply(
            self.scene.owner(),
            self.ctx.run_state_mut().expect("effect run").task_group(),
            sim_world,
        );
    }
    fn prepare_task(&mut self, object: u32, destination: TaskDestination, sim_world: &mut crate::World) -> TaskBatch {
        let mut scan = TaskScan::new(object, destination);
        while let Some(id) = self.scene.edit(|edit| edit.prepare_task(&mut scan), sim_world) {
            if let TaskDestination::Area { unset } = destination {
                if self.assign_area(id, unset, sim_world) {
                    scan.batch.sources.push(i64::from(id));
                }
                if scan.scan.finished() {
                    break;
                }
            }
        }
        scan.batch
    }

    fn task_group(
        &mut self,
        player: u32,
        units: &[i64],
        service_idle_aircraft: bool,
        spell: Option<super::calamity_effects::CalamityIndex>,
        sim_world: &mut crate::World,
    ) {
        let state = self.ctx.run_state_mut().expect("effect run");
        let _ = assemble_group(
            self.scene,
            state,
            Members::Task { player, units, service_idle_aircraft },
            |records, state| {
                if let Some(kind) = spell {
                    records.calamities(player).collect(state, kind);
                }
                Some(())
            },
            sim_world,
        );
    }
    fn group_can_gather(&mut self, target: u32, sim_world: &crate::World) -> bool {
        let group = self.ctx.run_state_mut().expect("effect run").task_group();
        self.scene.records(
            |records| {
                can_gather(
                    |kind| records.group_worker(group, kind as u32),
                    |worker| records.saved(target).can_gather(Some(worker)),
                )
            },
            sim_world,
        )
    }
    fn group_gather(&mut self, target: u32, sim_world: &mut crate::World) {
        let [x, y] = target_tile(self.scene, target, sim_world).map_or([0; 2], |(_, tile)| tile);
        self.group_spread(x, y, sim_world);
        self.plan_group(GroupTask::Gather(target), sim_world);
    }
    fn group_attack(&mut self, target: u32, sim_world: &mut crate::World) {
        let state = self.ctx.run_state_mut().expect("effect run");
        let (unit, tile) = target_tile(self.scene, target, sim_world).unzip();
        ag::GroupAction::AroundUnit { target: unit, tile: tile.unwrap_or_default() }.apply(
            self.scene.owner(),
            state.task_group(),
            sim_world,
        );
        self.plan_group(GroupTask::Attack(target), sim_world);
    }
    fn group_spread(&mut self, x: i32, y: i32, sim_world: &mut crate::World) {
        let state = self.ctx.run_state_mut().expect("effect run");
        ag::GroupAction::AroundTile([x, y]).apply(self.scene.owner(), state.task_group(), sim_world);
    }
    fn finish_group(&mut self, player: u32, task: GroupFinish, sim_world: &mut crate::World) {
        let mut finish = Finishing::new(task);
        loop {
            let group = self.ctx.run_state_mut().expect("effect run").task_group();
            let Some(repair) = self.scene.edit(|edit| edit.finish_group(&mut finish, group, player), sim_world) else {
                break;
            };
            crate::units::cu_cargo::order_repair(
                &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
                repair.unit,
                repair.target,
                sim_world,
            );
            self.unit_action(repair.id, Action::kActionIdle as i32, sim_world);
        }
    }
    fn group_dropoff(&mut self, target: u32, sim_world: &mut crate::World) {
        let [x, y] = target_tile(self.scene, target, sim_world).map_or([0; 2], |(_, tile)| tile);
        self.group_spread(x, y, sim_world);
        self.plan_group(GroupTask::Dropoff(target), sim_world);
    }
    fn group_patrol_point(&mut self, target: u32, sim_world: &mut crate::World) {
        self.group_keep_mobile(sim_world);
        self.plan_group(GroupTask::PatrolPoint(target), sim_world);
    }
    fn group_patrol_to(&mut self, player: u32, x: f32, y: f32, require_on_map: bool, sim_world: &mut crate::World) {
        let state = self.ctx.run_state_mut().expect("effect run");
        let owner = self.scene.owner();
        let mut phase = PatrolPhase::Begin { require_on_map };
        while let Some((route, point, next)) = self.scene.edit(|edit| edit.patrol(state, phase, [x, y]), sim_world) {
            crate::units::patrol_group::game_add_point(owner, route, point[0], point[1], player, sim_world);
            phase = next;
        }
        self.plan_group(GroupTask::Patrol, sim_world);
    }
    fn group_move(&mut self, x: f32, y: f32, normal: bool, sim_world: &mut crate::World) {
        self.plan_group(GroupTask::Move { point: [x, y], forced: normal }, sim_world);
    }
    fn update_active_units(&mut self, sim_world: &mut crate::World) {
        crate::app::active::update_active_units(self.scene.owner(), sim_world);
    }
}

#[cfg(not(test))]
fn target_tile(
    scene: views::ScenarioContext<'_>,
    target: u32,
    sim_world: &crate::World,
) -> Option<(UnitHandle, [i32; 2])> {
    scene.records(|records| records.saved(target).target_tile(), sim_world)
}

// The lookup yielding the complex unit and the link used by its stats
// need not point at the same record. Resolve both before mutating either.
fn service_aircraft(world: &mut crate::World, handle: Option<UnitHandle>) {
    let Some(unit) = crate::units::rec::unit_in(world, handle) else { return };
    let Some(id) = unit.unit.mComplexUnit else { return };
    let fuel = unit.unit.mStats.and_then(|stats| world.upgrade(stats.raw() as u64)).map(|u| u.fields.mFlightTime);
    let ammo = unit.unit.mUnitClass.and_then(|class| world.class(class)).map(|c| c.fields.mAmmunition as u32);
    let Some(plane) = world.units_mut().get_mut(id) else { return };
    if let Some(fuel) = fuel {
        plane.complex.mFlightTime = fuel;
    }
    if let Some(ammo) = ammo {
        plane.complex.mAmmunition = ammo;
    }
}

// Both searches finish before the first gather check.
fn can_gather(mut find: impl FnMut(Kind) -> Option<UnitHandle>, mut can: impl FnMut(UnitHandle) -> bool) -> bool {
    [Kind::kUnitKindCitizen, Kind::kUnitKindNavalCitizen].map(&mut find).into_iter().flatten().any(&mut can)
}

fn patrol_start(start: Option<[i32; 2]>, require_on_map: bool) -> Option<[i32; 2]> {
    start.filter(|tile| !require_on_map || !tile.contains(&-10000))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerHandle;
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    use std::cell::Cell;

    #[test]
    fn object_task_enables_and_collects_sources_and_targets_in_one_borrow() {
        use super::super::lists::ScenarioElementKind::Objects;
        use super::super::world_views::TestOwner;
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
        let mut header = FakeWorld::default();
        let owner = TestOwner::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let saved = 0x0100_0007;
        let id = owner.update(|world| {
            let mut map = Box::new(crate::world::Map::new(1.));
            map.rts.mSize = 2;
            map.reserve_tiles(1);
            map.reset_grid(4);
            let (tile, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(1, 1, Some(tile));
            world.install_map(map);
            let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            let unit = world.units_mut().get_mut(id).unwrap();
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mUnitID = saved;
            unit.rts.mPlayer = Some(slot);
            unit.rts.mTile = Some(crate::ids::TilePos::new(1, 1));
            unit.unit.mHitPoints = 1;
            unit.unit.mComplexUnit = Some(id);
            unit.complex.mIsCommandable = true;
            unit.complex.mIsDisabled = true;
            let mut player = Box::new(Player::new());
            player.buckets[7].first = handle as usize;
            player.buckets[7].count = 1;
            header.rts.mNumPlayers = 2;
            header.rts.mPlayers[1] = world.name_player(&mut player).raw();
            world.set_player(slot, player);
            let store = world.scenario_mut();
            let manager = store.new_manager();
            let source = store.new_element(Objects);
            let target = store.new_element(Objects);
            let objects = store.manager_mut(manager).unwrap().lists.list_mut(Objects);
            objects.push(source);
            objects.push(target);
            store.element_mut(source).unwrap().as_object_mut().unwrap().mUnits.items = vec![saved, 0];
            store.element_mut(target).unwrap().as_object_mut().unwrap().mUnits.items = vec![saved, 0, saved];
            header.fields.mScenarioManager = manager.to_raw() as usize;
            GameSession::publish(world, WorldView::fixture(&header).fixture_records());
            id
        });
        let mut scan = TaskScan::new(0, TaskDestination::Object(1));
        assert_eq!(owner.update(|sim_world| owner.scene().edit(|edit| edit.prepare_task(&mut scan), sim_world)), None);
        owner.inspect(|world| {
            let cx = &world.units().get(id).unwrap().complex;
            assert!(cx.mIsDetachedFromAI);
            assert!(!cx.mIsDisabled);
            assert!(cx.mIsCommandable);
        });
        assert_eq!(scan.batch.sources, [i64::from(saved)]);
        assert_eq!(scan.batch.targets, [i64::from(saved); 2]);
    }

    #[test]
    fn installed_attack_and_gather_hold_the_bucket_target_without_a_header() {
        use crate::world::{group::GroupKind, Player};
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let saved = crate::ids::SavedUnitId::from_parts(slot, 7).raw();
        let mut target = Box::new(Unit::new(true));
        target.rts.mUnitID = saved;
        target.rts.mPlayer = Some(slot);
        let (_, unit) = world.units_mut().insert(target, false);
        let mut player = Box::new(Player::new());
        player.buckets[7].first = unit as usize;
        player.buckets[7].count = 1;
        world.set_player(slot, player);
        let owner = world.player_handle(slot);
        let group = group_obj::new_in(&mut world, GroupKind::Active, PlayerHandle::from_u64(owner).unwrap(), 0);
        let mut state = EeScenarioRunState::default();
        state.mGroup = Some(group);
        assert!(GroupTask::Gather(saved).install(&mut world, &mut state, true).is_none());
        assert_eq!(crate::units::gather::gather_units_in(&world, state.mGroupGoal), (unit, 0));
        world.groups_mut().get_mut(group).unwrap().units.push(UnitHandle::from_u64(unit).unwrap());
        let (goal, _) = GroupTask::Attack(saved).install(&mut world, &mut state, true).unwrap();
        assert_eq!(
            crate::units::goal_obj::GoalRecord::in_world(&world, goal).attack().target,
            crate::ids::UnitHandle::from_u64(unit)
        );
    }

    #[test]
    fn task_and_stance_register_at_opposite_sides_of_membership_changes() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
        let mut header = FakeWorld::default();
        let mut world = crate::World::new();
        let a = crate::ids::PlayerId::new(1).unwrap();
        let b = crate::ids::PlayerId::new(2).unwrap();
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let record = world.units_mut().get_mut(id).unwrap();
        record.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let saved = 0x0100_0007;
        record.rts.mUnitID = saved;
        record.rts.mPlayer = Some(a);
        record.unit.mComplexUnit = Some(id);
        for slot in [a, b] {
            let mut player = Box::new(Player::new());
            player.group_lists = Some(Default::default());
            world.set_player(slot, player);
        }
        let first = world.player_mut(a).unwrap();
        first.buckets[7].first = unit as usize;
        first.buckets[7].count = 1;
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = first.as_handle() as usize;
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());

        let mut state = EeScenarioRunState::default();
        let ids = [i64::from(saved), i64::from(saved)];
        let tasks = Members::Task { player: u32::from(a.raw()), units: &ids, service_idle_aircraft: true };
        assert_eq!(
            crate::scenario::world_views::ScenarioEdit::new(&mut world, None).group_member(&mut state, &tasks, 0),
            Some(UnitHandle::from_u64(unit))
        );
        let task = state.task_group();
        assert_eq!(world.player(a).unwrap().group_lists.as_ref().unwrap().pending, [task]);
        world.player_mut(a).unwrap().buckets[7].count = 0;
        assert_eq!(tasks.next_member(&mut world, &mut state, 1, None), Some(None));
        world.player_mut(a).unwrap().buckets[7].count = 1;

        world.goals_mut().enable_fixture_orders();
        let before = world.units().holders(id).unwrap();
        let mut install = |task: GroupTask, action: Action, world: &mut crate::World| {
            assert!(super::super::world_views::ScenarioEdit::new(world, None)
                .install_group_task(&mut state, task)
                .is_none());
            let group = world.groups().get(state.task_group()).unwrap();
            assert_eq!(group.fields.mAction, action as i32);
            assert!(!group.fields.mIsQueued && !group.fields.mMovesTogether);
            assert_eq!(group.goal, state.mGroupGoal);
            state.mGroupGoal
        };
        let gather = install(GroupTask::Gather(saved), Action::kActionGatherResource, &mut world);
        assert_eq!(crate::units::gather::gather_units_in(&world, gather), (unit, 0));
        let dropoff = install(GroupTask::Dropoff(saved), Action::kActionDropoffResource, &mut world);
        assert_eq!(crate::units::gather::gather_units_in(&world, dropoff), (0, unit));
        assert_eq!(world.units().holders(id), Some(before + 2));
        let moved =
            install(GroupTask::Move { point: [3., 5.], forced: false }, Action::kActionPrepareToMove, &mut world);
        let moved = crate::units::goal_calls::location_goal_of_in(&world, moved);
        assert_eq!(moved.location, [3., 5., 0.]);
        assert!(!moved.forced_move);
        let rejected = install(GroupTask::Rejected([8, 9]), Action::kActionPrepareToMove, &mut world);
        let moved = crate::units::goal_calls::location_goal_of_in(&world, rejected);
        assert_eq!(moved.location, [8., 9., 0.]);
        assert!(moved.forced_move);
        let existing = install(GroupTask::Explore, Action::kActionFindUnexploredArea, &mut world);
        assert_eq!(install(GroupTask::Patrol, Action::kActionMoveToNextPatrolPoint, &mut world), existing);

        world.groups_mut().get_mut(task).unwrap().units.push(UnitHandle::from_u64(unit).unwrap());
        let holders = world.units().holders(id).unwrap();
        let (goal, deferred) = GroupTask::Attack(saved).install(&mut world, &mut state, false).unwrap();
        assert!(deferred.is_none());
        let attack = crate::units::goal_obj::GoalRecord::in_world(&world, goal).attack();
        assert_eq!(
            (attack.attacker, attack.target, attack.convert),
            (crate::ids::UnitHandle::from_u64(unit), crate::ids::UnitHandle::from_u64(unit), 0)
        );
        assert_eq!(world.units().holders(id), Some(holders + 1));
        assert_ne!(Some(goal), existing);
        assert_eq!(world.groups().get(task).unwrap().goal, existing);
        // Patrol construction retains both references before the previous
        // group goal is cleared.
        let route = world.patrol_groups_mut().alloc(Default::default());
        world.units_mut().get_mut(id).unwrap().complex.mPatrolGroup = Some(route);
        let holders = world.units().holders(id).unwrap();
        let (patrol, deferred) = GroupTask::PatrolPoint(saved).install(&mut world, &mut state, false).unwrap();
        assert!(deferred.is_none());
        assert_eq!(crate::units::patrol::group_in(&world, patrol), route.to_raw());
        assert_eq!(world.units().holders(id), Some(holders + 1));
        assert_eq!(world.groups().get(task).unwrap().goal, existing);
        assert_eq!(state.mGroupGoal, existing);
        let stance = Members::Stance(saved);
        assert_eq!(stance.next_member(&mut world, &mut state, 0, None), Some(UnitHandle::from_u64(unit)));
        assert_eq!(world.player(a).unwrap().group_lists.as_ref().unwrap().pending, [task]);
        world.units_mut().get_mut(id).unwrap().rts.mPlayer = Some(b);
        assert_eq!(stance.next_member(&mut world, &mut state, 1, None), None);
        assert_eq!(world.player(b).unwrap().group_lists.as_ref().unwrap().pending, [state.task_group()]);
    }

    #[test]
    fn repair_keeps_original_count_and_rechecks_group_before_acknowledging() {
        use super::super::world_views::TestOwner;
        let owner = TestOwner::new();
        let group = owner.update(|world| {
            let group = group_obj::new_active_group(world, None);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = 18;
            let (_, handle) = world.units_mut().insert(unit, false);
            world.groups_mut().get_mut(group).unwrap().units = vec![UnitHandle::from_u64(handle).unwrap(); 2];
            group
        });
        let mut repair = Finishing::new(GroupFinish::Repair(42));
        let mut step =
            || owner.update(|sim_world| owner.scene().edit(|edit| edit.finish_group(&mut repair, group, 1), sim_world));
        let first = step().unwrap();
        assert_eq!((first.id, first.unit, first.target), (18, None, None));
        owner.update(|world| world.groups_mut().get_mut(group).unwrap().units = vec![UnitHandle::fixture(999)]);
        let second = step().unwrap();
        assert_eq!((second.id, second.unit, second.target), (u32::MAX, None, None));
        assert!(step().is_none());
        let leader = owner.inspect(|world| GroupSlot::read(world, group, 0));
        assert!(!GroupFinish::Repair(42).acknowledge(&leader));
        assert!(!GroupFinish::PatrolPoint.acknowledge(&leader));
        assert!(GroupFinish::Dropoff.acknowledge(&leader));
    }

    #[test]
    fn patrol_rechecks_the_route_and_leader_between_points() {
        use crate::units::{goal_calls, patrol, player_lists::PlayerList};
        use crate::world::{group::GroupKind, Player};
        let session = super::super::world_views::TestOwner::new();
        let a = crate::ids::PlayerId::new(1).unwrap();
        let b = crate::ids::PlayerId::new(2).unwrap();
        let mut state = EeScenarioRunState::default();
        session.update(|world| {
            world.goals_mut().enable_fixture_orders();
            for slot in [a, b] {
                let mut player = Box::new(Player::new());
                player.lists = Some(Box::default());
                world.set_player(slot, player);
            }
            let player = world.player_handle(a);
            state.mGroup =
                Some(group_obj::new_in(world, GroupKind::Active, PlayerHandle::from_u64(player).unwrap(), 0));
            for (slot, number) in [(a, 18), (b, 29)] {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.mPlayer = Some(slot);
                unit.rts.mUnitID = number;
                unit.rts.mTileX = 4;
                unit.rts.mTileY = 6;
                let (_, handle) = world.units_mut().insert(unit, false);
                world
                    .groups_mut()
                    .get_mut(state.task_group())
                    .unwrap()
                    .units
                    .push(UnitHandle::from_u64(handle).unwrap());
            }
        });
        let target = [10.75, 2.25];
        let step = |phase: PatrolPhase, state: &mut EeScenarioRunState| {
            session.update(|sim_world| session.scene().edit(|edit| edit.patrol(state, phase, target), sim_world))
        };
        let (route, at, next) = step(PatrolPhase::Begin { require_on_map: true }, &mut state).unwrap();
        assert_eq!(at, [4., 6.]);
        let replacement = session.update(|world| {
            let leader = GroupSlot::read(world, state.task_group(), 0);
            assert_eq!((leader.count, leader.id), (2, Some(18)));
            let other = goal_calls::empty_patrol_in(world, true);
            let replacement = patrol::group_in(world, other);
            let body = world.goals_mut().take_kind_state(other).unwrap();
            let previous = world.goals_mut().replace_kind_state(state.mGroupGoal, Some(body)).unwrap();
            world.goals_mut().set_kind_state(other, previous);
            replacement
        });
        assert_ne!(route, replacement);
        let (route, at, next) = step(next, &mut state).unwrap();
        assert_eq!((route, at), (replacement, target));
        session.update(|world| {
            world.groups_mut().get_mut(state.task_group()).unwrap().units.remove(0);
            let leader = GroupSlot::read(world, state.task_group(), 0);
            assert_eq!((leader.count, leader.id), (1, Some(29)));
        });
        assert!(step(next, &mut state).is_none());
        session.inspect(|world| {
            assert!(world.player(a).unwrap().lists.as_ref().unwrap()[PlayerList::Patrols].is_empty());
            assert_eq!(world.player(b).unwrap().lists.as_ref().unwrap()[PlayerList::Patrols], [replacement]);
        });
    }

    #[test]
    fn gather_searches_both_kinds_before_testing_either_and_stops_at_success() {
        for success in [1, 2, 3].map(UnitHandle::fixture) {
            let searches = Cell::new(0);
            let mut attempts = Vec::new();
            let possible = can_gather(
                |kind| {
                    let slot = searches.get();
                    let expected = [Kind::kUnitKindCitizen, Kind::kUnitKindNavalCitizen][slot];
                    assert_eq!(kind as u32, expected as u32);
                    searches.set(slot + 1);
                    UnitHandle::from_u64(slot as u64 + 1)
                },
                |worker| {
                    assert_eq!(searches.get(), 2);
                    attempts.push(worker);
                    worker == success
                },
            );
            assert_eq!(possible, success.raw() <= 2);
            assert_eq!(attempts, UnitHandle::list(if success.raw() == 1 { vec![1] } else { vec![1, 2] }));
        }
        assert!(!can_gather(|_| None, |_| panic!("empty search results must be skipped")));
    }

    #[test]
    fn only_area_patrol_rejects_an_off_map_first_member() {
        for tile in [[-10000, 4], [8, -10000]] {
            assert_eq!(patrol_start(Some(tile), true), None);
            assert_eq!(patrol_start(Some(tile), false), Some(tile));
        }
        assert_eq!(patrol_start(None, false), None);
        assert_eq!(patrol_start(Some([0, 7]), true), Some([0, 7]));
    }

    #[test]
    fn aircraft_service_uses_stats_and_class_independently_and_respects_link_generations() {
        let mut world = crate::World::new();
        let mut upgrade = UnitClassUpgrade::new(None);
        upgrade.fields.mFlightTime = 73;
        let stats = world.register_upgrade(upgrade);
        let class_id = crate::ids::ClassId::new(2);
        let mut class = UnitClass::new();
        class.fields.mAmmunition = -1;
        world.unit_classes_mut().insert(class_id, class);
        let (linked, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let mut source = Box::new(Unit::new(false));
        source.unit.mComplexUnit = Some(linked);
        source.unit.mStats = crate::ids::StatsHandle::from_raw(stats as usize);
        let (id, handle) = world.units_mut().insert(source, false);
        service_aircraft(&mut world, UnitHandle::from_u64(handle));
        assert_eq!(world.units().get(linked).unwrap().complex.mFlightTime, 73);
        world.remove_upgrade(stats);
        world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class_id);
        service_aircraft(&mut world, UnitHandle::from_u64(handle));
        let plane = &world.units().get(linked).unwrap().complex;
        assert_eq!((plane.mFlightTime, plane.mAmmunition), (73, u32::MAX));
        world.units_mut().remove(linked);
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        world.units_mut().get_mut(replacement).unwrap().complex.mAmmunition = 6;
        service_aircraft(&mut world, UnitHandle::from_u64(handle));
        assert_eq!(world.units().get(replacement).unwrap().complex.mAmmunition, 6);
    }
}
