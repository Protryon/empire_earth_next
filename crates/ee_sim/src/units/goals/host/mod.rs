//! Unit orders operate on separate player, group, patrol, calamity and load references.
//! Each reference is resolved by the host for one operation. Calls can run callbacks,
//! so the decision layer keeps no arena borrow across them. Live goals carry an arena
//! generation while dry runs use a local vector of simulated goals.

use crate::game_ids::EECalamityEnum;
use crate::ids::{
    CalamityClassHandle, ClassId, GoalId, PatrolGroupId, PlayerHandle, PlayerId, SavedUnitId, TechnologyId, UnitHandle,
};
#[cfg(not(test))]
use crate::unit_ids::Domains;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::ag::CommandMarker;
use crate::units::commands::{CastCheck, CastRequest, Eligibility};
use crate::units::group::RallySource;
use crate::units::hack;
#[cfg(test)]
use crate::units::players::PlayerRecord;
use crate::units::rally::RallySlot;
use crate::units::store::EeUnitRecord;
use ee_data::known;

/// A missing unit in a group command.
pub const EE_UNIT_ID_NONE: u32 = u32::MAX;

/// Group commands carry unit IDs until the host resolves them in the live world.
/// The b1c flag is passed to the goal allocator unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EeGoalSpec {
    Explore { b1c: bool },
    AttackGround { point: [f32; 3], b1c: bool },
    AttackUnit { attacker: u32, target: u32, b1c: bool, convert: bool },
    Gather { resource: u32, dropoff: u32, b1c: bool },
    Heal { target: u32, b1c: bool },
    Patrol { b1c: bool },
    PatrolRoute { route: Option<PatrolGroupId>, target: u32, b1c: bool },
    Location { point: [f32; 3], forced: bool, rotating: bool, facing: f32, group_movement: bool },
    Unload { first: u32, tile: [f32; 2], b1c: bool },
    Move { point: [f32; 2], b1c: bool },
    Cast { caster: u32, target: u32, tile: [i32; 2], technology: TechnologyId, b1c: bool },
    Build { target: u32, b1c: bool },
}

/// A carrier's load goal, which its queue keeps: a live key, or a dry run's place in its own goal list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadGoalRef(Option<GoalKey>);

impl LoadGoalRef {
    pub const MISSING: Self = Self(None);

    #[cfg(not(test))]
    fn live(goal: Option<GoalId>) -> Self {
        Self(goal.map(GoalKey::Live))
    }
    #[cfg(not(test))]
    fn id(self) -> Option<GoalId> {
        self.0.map(|goal| goal.live())
    }
    pub(super) fn simulated(index: usize) -> Self {
        Self(Some(GoalKey::Simulated(index)))
    }
    pub(super) fn index(self) -> usize {
        self.0.expect("a load goal").simulated()
    }
    pub const fn is_missing(self) -> bool {
        self.0.is_none()
    }
}

/// Dry runs address a local vector while live orders retain the entire generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupRef {
    #[default]
    Missing,
    Live(crate::ids::GroupId),
    Simulated(usize),
}

impl GroupRef {
    pub fn is_missing(self) -> bool {
        matches!(self, Self::Missing)
    }
    #[cfg(not(test))]
    pub(super) fn id(self) -> crate::ids::GroupId {
        let Self::Live(id) = self else { panic!("live group required") };
        id
    }
    pub(super) fn simulated(self) -> usize {
        match self {
            Self::Simulated(index) => index,
            Self::Missing => 0,
            Self::Live(_) => panic!("simulated group required"),
        }
    }
}

/// What a test's number stands for: a simulated group, a player or a route. 0 is none.
#[cfg(test)]
pub(crate) trait Numbered {
    fn numbered(tag: usize) -> Self;
}
#[cfg(test)]
impl Numbered for GroupRef {
    fn numbered(tag: usize) -> Self {
        if tag == 0 {
            Self::Missing
        } else {
            Self::Simulated(tag)
        }
    }
}
#[cfg(test)]
impl Numbered for Option<PlayerHandle> {
    fn numbered(tag: usize) -> Self {
        (tag != 0).then(|| PlayerHandle::fixture(tag))
    }
}
#[cfg(test)]
impl Numbered for Option<PatrolGroupId> {
    fn numbered(tag: usize) -> Self {
        (tag != 0).then(|| PatrolGroupId::from_parts(tag as u32, 1))
    }
}

/// Inserting after a path point uses its own route. Other units extend
/// the current patrol goal, if any.
pub enum PatrolTarget {
    Insert(PatrolInsert),
    Goal(Option<PatrolGroupId>),
}

pub struct PatrolInsert {
    pub unit: u32,
    pub object: Option<crate::ids::UnitHandle>,
    pub route: Option<PatrolGroupId>,
    pub sender: PlayerId,
}

/// The two destination failures displayed by boarding and unloading commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderWarning {
    Garrison,
    Unload,
}

impl OrderWarning {
    pub(super) const fn message(self) -> i32 {
        match self {
            Self::Garrison => 0x7c3a,
            Self::Unload => 0x7c3b,
        }
    }
}

/// A part may resolve to a different live carrier. Only the admission
/// check uses these traits. Taking a goal can change the movement class.
pub struct LoadCarrier {
    pub id: u32,
    pub goal: LoadGoalRef,
    pub traits: LoadTraits,
}

/// A pending goal is consumed once by an order, a queue or explicit release.
/// Live and simulated goals cannot be resolved through each other's stores.
#[derive(Debug, PartialEq, Eq)]
pub struct GoalHandle(GoalKey);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GoalKey {
    Live(GoalId),
    Simulated(usize),
}

impl GoalKey {
    #[cfg(not(test))]
    fn live(self) -> GoalId {
        let Self::Live(id) = self else { panic!("simulated goal in live order") };
        id
    }
    fn simulated(self) -> usize {
        let Self::Simulated(index) = self else { panic!("live goal in simulated order") };
        index
    }
}

impl GoalHandle {
    fn live(goal: Option<GoalId>) -> Option<Self> {
        goal.map(|id| Self(GoalKey::Live(id)))
    }

    #[cfg(not(test))]
    pub(super) fn id(&self) -> GoalId {
        self.0.live()
    }

    pub(super) fn simulated(index: usize) -> Self {
        Self(GoalKey::Simulated(index))
    }

    pub(super) fn index(&self) -> usize {
        self.0.simulated()
    }
}

/// Patrol setup, build-queue cleanup and unload checks can run between
/// constructing the goal and installing it. Other goals are created in
/// the same edit that publishes the group order.
pub enum GroupGoal {
    Create(EeGoalSpec),
    Prepared(Option<GoalHandle>),
    /// Select the attacker only after the old goal has been destroyed.
    Attack {
        selection: GroupRef,
        target: u32,
        convert: bool,
    },
}

/// A newly allocated boarding group has no old order to retire. Movement
/// clears each member's queued builds before retiring the old order.
#[derive(Clone, Copy)]
pub enum GroupStart {
    Replace,
    ResetPaths,
    Publish(Option<PlayerHandle>),
}

impl GroupGoal {
    pub(super) fn record(self, host: &mut impl Host, sim_world: &mut crate::World) -> Option<GoalHandle> {
        match self {
            Self::Create(spec) => host.goal_new(&spec, sim_world),
            Self::Prepared(goal) => goal,
            Self::Attack { selection, target, convert } => {
                let mut ids = Vec::new();
                host.group_ids(selection, &mut ids, sim_world);
                let attacker = ids.first().copied().unwrap_or(EE_UNIT_ID_NONE);
                host.goal_new(&EeGoalSpec::AttackUnit { attacker, target, convert, b1c: true }, sim_world)
            }
        }
    }
}

/// A whole selection always produces a group. Formation slots normally
/// publish only when populated. Attack orders first write the queue flag.
#[derive(Clone, Copy)]
pub enum Formation {
    Whole,
    Pending,
    Slot { slot: i32, by_speed: bool },
    Attack { slot: i32, queued: bool },
    Resource { target: u32, queued: bool },
}

impl Formation {
    pub(super) fn slot(self) -> i32 {
        match self {
            Self::Whole | Self::Pending | Self::Resource { .. } => 0,
            Self::Slot { slot, .. } | Self::Attack { slot, .. } => slot,
        }
    }

    pub(super) fn by_speed(self) -> bool {
        matches!(self, Self::Slot { by_speed: true, .. } | Self::Attack { .. })
    }

    pub(super) fn transfer(self, empty: bool) -> GroupTransfer {
        match self {
            Self::Whole => GroupTransfer::Keep,
            Self::Slot { .. } | Self::Attack { .. } if empty => GroupTransfer::Release,
            _ => GroupTransfer::Pending,
        }
    }
}

/// The initial reference remains with the command, moves to the player,
/// or is dropped for an empty formation slot.
pub(super) enum GroupTransfer {
    Keep,
    Pending,
    Release,
}

/// Resolve a group slot together with its eligibility. A dry order has its
/// own membership and passes the resolved unit on to the live records.
#[derive(Clone, Copy)]
pub enum OrderMember {
    Unit(u32),
    Slot(GroupRef, usize),
}
impl OrderMember {
    pub(super) fn resolve(self, member: impl FnOnce(GroupRef, usize) -> Option<u32>) -> Option<u32> {
        match self {
            Self::Unit(id) => Some(id),
            Self::Slot(group, index) => member(group, index),
        }
    }
}

/// A live order checks the current first worker and production limits.
/// The dry command log supplies its own worker and must not sample costs.
#[derive(Clone, Copy)]
pub enum BuildingRequest {
    Group(GroupRef),
    Preview(u32),
}
impl BuildingRequest {
    pub(super) fn first(self, group_first: impl FnOnce(GroupRef) -> Option<u32>) -> Option<u32> {
        match self {
            Self::Group(group) => group_first(group),
            Self::Preview(worker) => Some(worker),
        }
    }
    pub(super) fn blocked(class: ClassId, capitols: i32) -> bool {
        class == known::unit::B_CAPITOL && capitols != 0
    }
}

/// Membership is frozen before a command or its random draw may reenter.
pub enum GroupRead<'a> {
    Ids,
    Pick,
    Build(super::commands::BuildJob<'a>),
    Airport {
        player: Option<PlayerHandle>,
        target: Option<super::rally::AirportTarget>,
        result: &'a mut Option<(EeUnitRecord, bool)>,
    },
}

impl GroupRead<'_> {
    pub(super) fn needs_draw(&self, ids: &[u32]) -> bool {
        match self {
            Self::Ids | Self::Airport { .. } => false,
            Self::Pick => !ids.is_empty(),
            Self::Build(job) => job.index < ids.len() && job.random_farm(),
        }
    }

    pub(super) fn finish<H: Host>(
        self,
        host: &mut H,
        ids: &[u32],
        choose: impl FnOnce(&mut H, usize, &mut crate::World) -> Option<usize>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        match self {
            Self::Ids | Self::Airport { .. } => None,
            Self::Pick if ids.is_empty() => None,
            Self::Pick => ids.get(choose(host, ids.len(), sim_world)?).copied(),
            Self::Build(job) => {
                let worker = *ids.get(job.index)?;
                job.issue(host, worker, choose, sim_world)?;
                Some(worker)
            }
        }
    }
}

/// The host's calls. A group made by `active_group_new` is the body's until `pending_push` hands it to the player
/// or `group_release` drops it.
pub trait Host {
    /// A unit's record in the store (a copy: no store lock is held across a host call), None when the unit is in no
    /// player's list.
    fn unit(&mut self, id: u32, sim_world: &crate::World) -> Option<EeUnitRecord> {
        self.command_unit(id, None, sim_world).record
    }
    /// Resolve the listed record, fallback type and optional diplomacy check before any callbacks.
    fn command_unit(
        &mut self,
        id: u32,
        viewer: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> crate::units::group::CommandUnit;
    fn read_group(
        &mut self,
        group: GroupRef,
        out: &mut Vec<u32>,
        request: GroupRead<'_>,
        sim_world: &mut crate::World,
    ) -> Option<u32>;
    fn group_ids(&mut self, group: GroupRef, out: &mut Vec<u32>, sim_world: &mut crate::World) {
        self.read_group(group, out, GroupRead::Ids, sim_world);
    }
    /// Snapshot selection and decide whether a listed target can be attacked.
    fn airport_selection(
        &mut self,
        selection: GroupRef,
        player: Option<PlayerHandle>,
        target: Option<super::rally::AirportTarget>,
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<(EeUnitRecord, bool)>;
    /// Resolve the selected part and then its complex building in the player's list.
    fn rally_source(
        &mut self,
        id: SavedUnitId,
        target: Option<SavedUnitId>,
        sim_world: &crate::World,
    ) -> Option<RallySource> {
        let part = self.unit(id.raw(), sim_world).filter(|u| u.owner == u32::from(id.player_slot()))?;
        let complex = self.unit_complex_id(part.id, sim_world);
        let building = self.unit(complex, sim_world)?;
        let target = match target {
            Some(id) => Some(self.command_unit(id.raw(), building.player, sim_world).target(id.raw())?),
            None => None,
        };
        Some(RallySource { building, target })
    }
    /// Capture the post-spread order before the unload constructor may change the group.
    fn unload_goal(
        &mut self,
        group: GroupRef,
        tile: [f32; 2],
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<GoalHandle> {
        self.group_ids(group, ids, sim_world);
        let first = *ids.first()?;
        self.goal_new(&EeGoalSpec::Unload { first, tile, b1c: false }, sim_world)
    }
    /// A new goal, or None when the host builds no goal of that constructor (or a unit it names is gone).
    fn goal_new(&mut self, spec: &EeGoalSpec, sim_world: &mut crate::World) -> Option<GoalHandle>;
    /// Deletes a goal no call consumed.
    fn goal_release(&mut self, goal: GoalHandle, sim_world: &mut crate::World);
    /// `new EEActiveGroup(player)`
    fn active_group_new(&mut self, player: Option<PlayerHandle>, sim_world: &mut crate::World) -> GroupRef;
    /// Allocate, fill and transfer the initial group reference according to the order.
    fn form_group(
        &mut self,
        player: Option<PlayerHandle>,
        selection: GroupRef,
        formation: Formation,
        sim_world: &mut crate::World,
    ) -> Option<GroupRef>;
    /// `group->Dereference()`: a group nothing took
    fn group_release(&mut self, group: GroupRef, sim_world: &mut crate::World);
    /// `player->mPendingGroups.push_back(group)` (the player takes the body's reference)
    fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World);
    /// The heading of a Shift order's leg: from where the group's waiting
    /// orders end to `to`. None when nobody waits or the leg has no length.
    fn queued_heading(&mut self, _group: GroupRef, _to: [f32; 2], _sim_world: &crate::World) -> Option<f32> {
        None
    }
    /// `EEActiveGroup::KeepMobileUnits`
    fn group_keep_mobile(&mut self, group: GroupRef, sim_world: &mut crate::World);
    /// Set the action even when allocation failed. Only a successful
    /// goal assignment changes the group's queue and movement flags.
    /// Publish to the pending list when requested, then plan the first
    /// member before returning control to the caller.
    fn group_order(
        &mut self,
        group: GroupRef,
        goal: GroupGoal,
        queued: bool,
        action: EEUnitActionID,
        start: GroupStart,
        sim_world: &mut crate::World,
    );
    /// Draw exactly once for a nonempty group, using the original member order.
    fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World);
    /// `gWorld.GetMap()->GetHeight(point)` for a point at (x, y)
    fn map_height(&mut self, x: f32, y: f32, sim_world: &crate::World) -> Option<f32>;
    /// `EEActiveGroup::KeepGroundAttackers` (its test is `group::keeps_ground_attacker` over the store)
    fn group_keep_ground_attackers(&mut self, group: GroupRef, sim_world: &mut crate::World);
    /// `EESendGroupCommand(group, target (EE_UNIT_ID_NONE: NULL), player->mPlayerID, command, queue)`: the local
    /// command markers
    fn send_group_command(
        &mut self,
        group: GroupRef,
        target: u32,
        player: Option<PlayerHandle>,
        command: CommandMarker,
        queue: i32,
        sim_world: &mut crate::World,
    );
    /// `player->PlayAcknowledgement(unit)`
    fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, sim_world: &mut crate::World);
    /// The first selected unit and, for an implicit target, the closest
    /// patrol point on its nearest town's route.
    fn patrol_leader(
        &mut self,
        member: OrderMember,
        nearest: bool,
        sim_world: &crate::World,
    ) -> Option<(u32, Option<u32>)>;
    /// `unit->mPatrolGroup->AddPoint(GE2DPoint(target's tile), player->mPlayerID)`
    fn patrol_add_unit_tile(
        &mut self,
        unit: u32,
        target: u32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    );
    /// `unit->mPatrolGroup` (a route, for a goal spec's `object`)
    fn unit_patrol_group(&mut self, unit: u32, sim_world: &crate::World) -> Option<PatrolGroupId>;
    /// The listed type or the saved object's class when the unit has left its list.
    fn command_unit_type(&mut self, unit: u32, sim_world: &crate::World) -> Option<ClassId> {
        self.command_unit(unit, None, sim_world).unit_type
    }
    /// `EEActiveGroup::SpreadAroundTile(x, y)`
    fn group_spread_around_tile(&mut self, group: GroupRef, tile: [i64; 2], sim_world: &mut crate::World);
    /// `unit->mComplexUnit->AddBuildTarget(target)`, then its `has_shift_queued_build = true`
    fn unit_add_build_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World);
    /// `unit->mComplexUnit`'s `OrderRepair(target)`, `StartAction(kActionIdle)`, `mUnitClass->ActionChanged(it)`
    fn unit_order_repair(&mut self, unit: u32, target: u32, sim_world: &mut crate::World);
    /// `group->AddMember(unit->mComplexUnit->mComplexUnit, true)`
    fn group_add_member(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World);
    /// `EEActiveGroup::KeepNonCitizens` (its test is `group::keeps_non_citizen` over the store)
    fn group_keep_non_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World);
    /// `new EEPPatrolGroup`, `AddPoint(GE2DPoint(x, y), player->mPlayerID)`, `player->AddPatrolGroup(it)`, the
    /// body's reference released
    fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, sim_world: &mut crate::World);
    /// Resolve the selected unit, its type and the route before adding a point.
    fn patrol_target(
        &mut self,
        member: OrderMember,
        player: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> Option<PatrolTarget>;
    fn patrol_insert_point_at(
        &mut self,
        at: PatrolInsert,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    );
    /// `route->AddPoint(GE2DPoint(x, y), player->mPlayerID)`
    fn patrol_add_point(
        &mut self,
        route: Option<PatrolGroupId>,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    );
    /// a new patrol goal's route: `goal->mPatrolGroup->AddPoint(GE2DPoint(x, y), player->mPlayerID)`, then
    /// `player->AddPatrolGroup(goal->mPatrolGroup)`
    fn goal_patrol_add_point(
        &mut self,
        goal: &GoalHandle,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    );
    /// `EEActiveGroup::SpreadAroundUnit(target, x, y)`
    fn group_spread_around_unit(&mut self, group: GroupRef, target: u32, tile: [i64; 2], sim_world: &mut crate::World);
    /// `unit->GetComplexUnit()` as an id (EE_UNIT_ID_NONE: none), read on the object
    fn unit_complex_id(&mut self, unit: u32, sim_world: &crate::World) -> u32;
    /// EEMPathTo's point before its loop (the map's closest tile, a building the unit cannot pass): (x, y) in, the
    /// point the body uses and its height out
    fn path_to_point(
        &mut self,
        member: OrderMember,
        x: f32,
        y: f32,
        sim_world: &crate::World,
    ) -> Option<(f32, f32, f32)>;
    /// `EEActiveGroup::KeepCitizens` (its test is `group::keeps_citizen` over the store)
    fn group_keep_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World);
    /// Plan the foundations in build order. The resulting list belongs to the calling order.
    fn wall_plan(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        start: (f32, f32),
        end: (f32, f32),
        sim_world: &mut crate::World,
    ) -> Vec<Option<UnitHandle>>;
    /// `EEBuildWall(group, pieces)`
    fn wall_build(&mut self, group: GroupRef, pieces: &[Option<UnitHandle>], sim_world: &mut crate::World);
    /// `EEActiveGroup::SpreadForUnload(x, y)`
    fn group_spread_for_unload(&mut self, group: GroupRef, tile: [i64; 2], sim_world: &mut crate::World);
    /// the unit carries cargo it can unload: `(mUnitClass->IsTransport() || mUnitClass->mIsParatrooperBomber) &&
    /// complex_unit->GetNumCargoUnits() > 0`, read on the object
    fn unit_can_unload(&mut self, unit: u32, sim_world: &mut crate::World) -> bool;
    /// Select the first carrier with cargo, and assign it to the goal if present.
    fn choose_transport(&mut self, ids: &[u32], goal: Option<&GoalHandle>, sim_world: &mut crate::World)
        -> Option<u32>;
    /// `goal->CanUnloadAtDestination()` on an unload goal not yet given
    fn goal_can_unload(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> bool;
    /// First worker, technology class and capitol count, subject to production approval for a live group.
    fn building_technology(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        builder: BuildingRequest,
        sim_world: &mut crate::World,
    ) -> Option<(u32, ClassId, i32)>;
    /// `EECanPlaceOnTile(player, unit_type, x, y, false, 1)`
    fn can_place_on_tile(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        tile: [i64; 2],
        sim_world: &crate::World,
    ) -> bool;
    /// the farms `EEFindFreeFarm(unit, true, &ring)` finds from ring 1 on until it finds none, in order (unit: a
    /// complex unit's id; EE_UNIT_ID_NONE: none)
    fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, sim_world: &mut crate::World);
    /// Sort around the worker's tile, returning the same coordinates to the dry sweep.
    /// Compare built first, then
    /// paid for, then the nearer; EEMBuildUnit) or, `greater`, `EEFarmDistanceGreater` (the reverse; EEMSmartFarmers)
    fn sort_farms(&mut self, farms: &mut [u32], worker: u32, greater: bool, sim_world: &crate::World) -> (i64, i64);
    /// `unit->AddBuildTarget(target)` (a granary's farm: the shift flag is not touched)
    fn unit_add_farm_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World);
    /// `unit->OrderRepair(target)`
    fn unit_order_build(&mut self, unit: u32, target: u32, sim_world: &mut crate::World);
    /// `unit->StartAction(action)`, then `unit->mUnitClass->ActionChanged(unit)`
    fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, sim_world: &mut crate::World);
    /// Resolve the worker's gather goal and its farm's drop sites together.
    /// A farm without a usable site still has an ID for the order trace.
    fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, sim_world: &crate::World) -> u32;
    /// `target->CanTake(unit, unit->mResourceType)`
    fn can_take(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool;
    /// Non-farm orders require a positive load before checking the destination.
    fn can_drop_carried(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
        self.unit(unit, sim_world).is_some_and(|u| u.resource_amount > 0) && self.can_take(target, unit, sim_world)
    }
    /// `unit->SetGatheredResource(NULL)`
    fn unit_drop_gathered(&mut self, unit: u32, sim_world: &mut crate::World);
    /// A Shift order waits for any running goal or pending construction.
    fn prepare_shifted_work(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
        self.unit(unit, sim_world).is_some_and(|u| u.goal_kind.is_some())
    }
    /// `EEWorkFarm(farm, unit)`
    fn work_farm(&mut self, farm: u32, unit: u32, queued: bool, sim_world: &mut crate::World);
    /// `unit->SetGoal(goal, false, 0)`: the unit takes the goal
    fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, sim_world: &mut crate::World);
    /// Queue the group before retiring its goal and publishing completion.
    fn finish_pending_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World);
    /// the calamity class of the technology's node (`EECalamityManager::GetCalamityClass(node->mData->mCalamity)`):
    /// the class, its kind, its `is_cast_by_all_selected` (None: no node, or no class)
    fn calamity_of(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        sim_world: &crate::World,
    ) -> Option<(Option<CalamityClassHandle>, Option<EECalamityEnum>, bool)>;
    /// Check the target and the selected caster before issuing the order.
    fn cast_member(
        &mut self,
        player: Option<PlayerHandle>,
        request: CastRequest<OrderMember>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)>;
    /// Resolve the caster, technology and optional power requirement before dispatch.
    fn caster(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        unit: u32,
        check: CastCheck,
        sim_world: &crate::World,
    ) -> Option<Eligibility>;
    /// `unit->mPlayer` (the player object, as the bodies' player references are)
    fn unit_player(&mut self, unit: u32, sim_world: &crate::World) -> Option<PlayerHandle>;
    /// `EEActiveGroup::SplitCalamityCasters(class, player's node of the technology, target)`
    fn group_split_calamity_casters(
        &mut self,
        group: GroupRef,
        class: Option<CalamityClassHandle>,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        target: u32,
        sim_world: &mut crate::World,
    );
    /// `goal->Clone()`
    fn goal_clone(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> Option<GoalHandle>;
    /// `EEActiveGroup::RemoveUnit(unit)`
    fn group_remove_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World);
    /// `unit->ClearGoals(0)`
    fn unit_clear_goals(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `player->mActiveGroup` (null: none)
    fn player_selection(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> GroupRef;
    /// Visible or remembered target with a usable class, including the
    /// extra class restriction for aircraft.
    fn rally_attack(
        &mut self,
        target: u32,
        viewer: Option<PlayerHandle>,
        aircraft: Option<u32>,
        sim_world: &crate::World,
    ) -> bool;
    /// `unit->mStats->mMaxHitPoints`
    fn unit_max_hit_points(&mut self, unit: u32, sim_world: &crate::World) -> i32;
    /// `unit->mUnitClass->mGarrisonCapacity`
    fn unit_garrison_capacity(&mut self, unit: u32, sim_world: &crate::World) -> i32;
    /// `unit->mTileNode != NULL`
    fn unit_has_tile_node(&mut self, unit: u32, sim_world: &crate::World) -> bool;
    /// Scan until an eligible rally member. Recheck the following members after the queue callbacks.
    fn next_rally_member(
        &mut self,
        units: &mut std::vec::IntoIter<u32>,
        building_type: Option<ClassId>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)>;
    /// `unit->ClearGoalQueue(queue)`
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: RallySlot, sim_world: &mut crate::World);
    /// `unit->ClearAllGoalQueues()`
    fn unit_clear_all_goal_queues(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->QueueGoal(goal, queue)`: the unit takes the goal
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: RallySlot, sim_world: &mut crate::World);
    /// `unit->mGoalQueues[queue].ResetTimer()`, then `AddTime(ms)`
    fn unit_queue_timer(&mut self, unit: u32, queue: RallySlot, ms: i32, sim_world: &mut crate::World);
    /// `unit->mGoalState->Clone()` (the unit's active goal)
    fn unit_goal_clone(&mut self, unit: u32, sim_world: &mut crate::World) -> Option<GoalHandle>;
    /// EEMSetRallyGoal's garrison: a new load garrison goal with no units (`EEUGRust::NewLoad`); when
    /// `IsLoadGarrisonValid`, the garrison takes it (`SetGoal(goal, 0, 0)`, `StartAction(max_velocity > 0 ?
    /// PrepareToMove : PickedUpLoadableUnits)`, `ActionChanged`) and its clone comes back; else it is deleted (None)
    fn garrison_rally_load(&mut self, garrison: u32, sim_world: &mut crate::World) -> Option<GoalHandle>;
    /// A unit the store does not hold, read on the object (a selected unit already out of its list): its id, hit
    /// points, class category and type (-1: no class), command and tile; None when no unit has the id.
    fn object_record(&mut self, unit: u32, sim_world: &crate::World) -> Option<EeUnitRecord>;
    /// `unit->mUnitClass->mAirTrafficType`
    fn unit_air_traffic_type(&mut self, unit: u32, sim_world: &crate::World) -> i32;
    /// `unit->mGoalQueues[queue].Clear()` (the queue alone: not `ClearGoalQueue`)
    fn unit_queue_clear(&mut self, unit: u32, queue: RallySlot, sim_world: &mut crate::World);
    /// `unit->GetPlayer()->mAirTraffic[unit->mUnitClass->mAirTrafficType - 1]->ClearAirportQueue(unit, 0)`
    fn unit_clear_air_traffic(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->RefreshGoals()`, then `RefreshActiveGoal()`
    fn unit_refresh_goals(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->ClearBuildTargets()`
    fn unit_clear_build_targets(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->mUnitClass->ActionChanged(unit)`
    fn unit_action_changed(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->Halt()`
    fn unit_halt(&mut self, unit: u32, sim_world: &mut crate::World);
    /// What the load orders read on the object; nothing for no unit
    fn unit_load_traits(&mut self, unit: u32, sim_world: &crate::World) -> LoadTraits;
    /// Resolve the complex carrier and its current load goal in one read.
    fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier>;
    /// `goal->AddLoadUnits(units)` on a load goal
    fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], sim_world: &mut crate::World);
    /// `EEUGRust::NewLoad(kind, carrier, units, flag)` (the units sorted by id, no id twice): a goal the host keeps
    /// (the carrier takes it through `unit_take_load_goal`; an invalid garrison goal is never deleted, as the original)
    fn load_goal_new(
        &mut self,
        kind: EEUnitGoalKind,
        carrier: u32,
        units: &[u32],
        flag: bool,
        sim_world: &mut crate::World,
    ) -> LoadGoalRef;
    /// A load goal's `IsLoadGarrisonValid()` and `GetLoadUnitTile()`
    fn load_goal_fields(&mut self, goal: LoadGoalRef, sim_world: &crate::World) -> (bool, i32, i32);
    /// `goal->Clone()` of a load goal
    fn load_goal_clone(&mut self, goal: LoadGoalRef, sim_world: &mut crate::World) -> Option<GoalHandle>;
    /// `unit->SetGoal(goal, 0, 0)`: the carrier takes the new load goal
    fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, sim_world: &mut crate::World);
    /// `player->mEvents.AddEvent(U2DPoint<long>(x, y), 2, player, code, false)`
    fn order_warning(
        &mut self,
        player: Option<PlayerHandle>,
        tile: [i64; 2],
        warning: OrderWarning,
        sim_world: &mut crate::World,
    );
    /// `group->AddMember(unit, true)` (a complex unit)
    fn group_add_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World);
    /// `EEUCTransport::FilterLoadable(&units, transport, &rejected)`: the units the transport cannot take leave
    /// `units` (in order) for `rejected`
    fn transport_filter(
        &mut self,
        transport: u32,
        units: &mut Vec<u32>,
        rejected: &mut Vec<u32>,
        sim_world: &crate::World,
    );
    /// `unit->QueueResearch(technology, front)`
    fn unit_queue_research(&mut self, unit: u32, technology: TechnologyId, front: bool, sim_world: &mut crate::World);
    /// Resolve the cheat's effective class, player and optional valid footprint.
    fn hack_placement(
        &mut self,
        sender: Option<PlayerHandle>,
        request: hack::Request,
        sim_world: &crate::World,
    ) -> (Option<ClassId>, Option<hack::Placement>);
    /// The cheat's unit of the class for the player at the point's ground, facing pi (its reload cleared, its power
    /// full; the creation sound for the current player)
    fn hack_create_unit(&mut self, unit_type: ClassId, x: f32, y: f32, player: PlayerId, sim_world: &mut crate::World);
}

/// Construction commands can create foundations and complete buildings.
pub trait ConstructionHost: Host {
    /// A newly placed granary assigns its farms in the first worker's order.
    fn granary_farms(&mut self, building: u32, first: u32, farms: &mut Vec<u32>, sim_world: &mut crate::World) {
        let complex = self.unit_complex_id(building, sim_world);
        self.free_farms(complex, farms, sim_world);
        if !farms.is_empty() {
            self.sort_farms(farms, first, false, sim_world);
        }
    }
    /// `EEMakeBuilding(player, unit_type, x, y)` as an id (EE_UNIT_ID_NONE: none)
    fn make_building(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        tile: [i64; 2],
        sim_world: &mut crate::World,
    ) -> u32;
    /// The cheat's building of the class for the player at its lower left corner, built (the creation sound for the
    /// current player)
    fn hack_create_building(
        &mut self,
        unit_type: ClassId,
        tile: [i64; 2],
        player: PlayerId,
        sim_world: &mut crate::World,
    );
}

/// What the load orders ask of a unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTraits {
    /// `mUnitClass->mCanGarrison`
    pub can_garrison: bool,
    /// `mUnitClass->IsTransport()`
    pub transport: bool,
    /// `mStats->mMaxVelocity > 0.0f`
    pub moves: bool,
}

/// The sweep records patrol decisions as part of USGC. Its town hull queries
/// still run, but only the live host emits independent geometry records.
pub(super) struct GameHost<A = ()> {
    pub(super) owner: A,
    /// Only a live order host can present markers. Dry sweeps record the orders themselves.
    pub(super) markers: bool,
    pub(super) town_capture: crate::astar::area_ops::GeometryCapture,
}

impl GameHost {
    pub(super) fn orders<A>(owner: A) -> GameHost<A> {
        GameHost { owner, markers: true, town_capture: crate::astar::area_ops::GeometryCapture::TopLevel }
    }

    pub(super) fn for_sweep<A>(owner: A) -> GameHost<A> {
        GameHost { owner, markers: false, town_capture: crate::astar::area_ops::GeometryCapture::Suppressed }
    }
}

#[cfg(not(test))]
pub mod game;

#[cfg(test)]
#[path = "host_tests.rs"]
pub(crate) mod tests;
