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
    /// `EEWorkFarm(farm, unit)`
    fn work_farm(&mut self, farm: u32, unit: u32, sim_world: &mut crate::World);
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
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: i64, sim_world: &mut crate::World);
    /// `unit->ClearAllGoalQueues()`
    fn unit_clear_all_goal_queues(&mut self, unit: u32, sim_world: &mut crate::World);
    /// `unit->QueueGoal(goal, queue)`: the unit takes the goal
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: i64, sim_world: &mut crate::World);
    /// `unit->mGoalQueues[queue].ResetTimer()`, then `AddTime(ms)`
    fn unit_queue_timer(&mut self, unit: u32, queue: i64, ms: i64, sim_world: &mut crate::World);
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
    fn unit_queue_clear(&mut self, unit: u32, queue: i64, sim_world: &mut crate::World);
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
pub mod game {
    use super::*;

    use crate::units::patrol_group as pg;
    use crate::units::player::PlayerQuery;
    use crate::world::game_hooks::GameWorld;

    use crate::units::ag_host::AgGame;
    use crate::units::group_host::GameGroups;
    use crate::units::group_obj::{self as go, GroupHost};
    use crate::units::unit_queries::UnitQueries;

    impl GameHost<&dyn GameWorld> {
        /// Route decisions use the selection's current leader. Resolve both
        /// the slot and the live object before any goal or point creation.
        fn route_leader<R>(
            &self,
            member: OrderMember,
            plan: impl FnOnce(u32, crate::units::unit_queries::Target<'_>) -> R,
            sim_world: &crate::World,
        ) -> Option<R> {
            (|world: &crate::World| {
                let id = member.resolve(|group, index| member_in(world, group, index))?;
                Some(plan(id, UnitQueries::order(id).resolve(world)))
            })(sim_world)
        }

        fn collect_farms(
            &self,
            search: crate::units::grp_fwd_view::FarmSearch,
            out: &mut Vec<u32>,
            sim_world: &mut crate::World,
        ) {
            let notes = self.owner.update_in(sim_world, |world| search.collect(world, out));
            notes.publish(sim_world);
        }

        fn view_of<R>(
            &self,
            id: u32,
            f: impl FnOnce(&crate::World, &crate::world::UnitView) -> R,
            sim_world: &crate::World,
        ) -> Option<R> {
            if id == EE_UNIT_ID_NONE {
                return None;
            }
            let key = crate::units::rec::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(id));
            crate::units::rec::with_world_unit_in(
                self.owner,
                key,
                |world, id, _| crate::world::UnitView::from_world_id(world, id).as_ref().map(|u| f(world, u)),
                sim_world,
            )
            .flatten()
        }
    }

    fn selected_object(world: &crate::World, unit: u32, u: &crate::world::UnitView) -> EeUnitRecord {
        let class = u.class_in(world);
        let (x, y) = u.tile_or_far();
        EeUnitRecord {
            id: unit,
            hit_points: u.hit_points(),
            category: class.map(|c| c.category()),
            unit_type: class.map(|c| c.unit_type()),
            command: if u.is_complex() { u.command_type() } else { EEUnitActionID::kActionInvalid },
            tile_x: x,
            tile_y: y,
            goal_kind: None,
            domains: class.map_or(Domains::NONE, |c| c.domains()),
            land_building: class.is_some_and(|c| c.land_building()),
            ..EeUnitRecord::default()
        }
    }

    use crate::units::uh_body::{self as uh, game::UhGame};

    /// Freeze IDs before an order can change membership, preserving holes.
    fn member_ids(world: &crate::World, group: GroupRef, out: &mut Vec<u32>) {
        out.clear();
        let GroupRef::Live(group) = group else {
            return;
        };
        out.extend(go::members(world, group).iter().map(|&member| go::command_id(world, member)));
    }

    fn member_in(world: &crate::World, group: GroupRef, index: usize) -> Option<u32> {
        let GroupRef::Live(group) = group else {
            return None;
        };
        let &handle = go::members(world, group).get(index)?;
        Some(go::command_id(world, handle))
    }

    impl Host for GameHost<&dyn GameWorld> {
        fn command_unit(
            &mut self,
            id: u32,
            viewer: Option<PlayerHandle>,
            sim_world: &crate::World,
        ) -> crate::units::group::CommandUnit {
            sim_world.command_unit(id, viewer)
        }
        fn airport_selection(
            &mut self,
            selection: GroupRef,
            player: Option<PlayerHandle>,
            target: Option<crate::units::rally::AirportTarget>,
            ids: &mut Vec<u32>,
            sim_world: &mut crate::World,
        ) -> Option<(EeUnitRecord, bool)> {
            let mut result = None;
            self.read_group(selection, ids, GroupRead::Airport { player, target, result: &mut result }, sim_world);
            result
        }
        fn rally_source(
            &mut self,
            id: SavedUnitId,
            target: Option<SavedUnitId>,
            sim_world: &crate::World,
        ) -> Option<RallySource> {
            sim_world.rally_source(id, target)
        }
        fn unload_goal(
            &mut self,
            group: GroupRef,
            tile: [f32; 2],
            ids: &mut Vec<u32>,
            sim_world: &mut crate::World,
        ) -> Option<GoalHandle> {
            use crate::units::goal_obj::GoalMutation;
            use crate::units::goal_spec::{finish, Order};
            let prepared = self.owner.update_in(sim_world, |w| {
                member_ids(w, group, ids);
                let first = *ids.first()?;
                Order::Spec(&EeGoalSpec::Unload { first, tile, b1c: false }).prepare_in(w)
            })?;
            GoalHandle::live(Some(finish(self.owner, prepared, sim_world)))
        }
        fn read_group(
            &mut self,
            group: GroupRef,
            out: &mut Vec<u32>,
            request: GroupRead<'_>,
            sim_world: &mut crate::World,
        ) -> Option<u32> {
            let mut request = request;
            let pending = {
                let world = &*sim_world;
                member_ids(world, group, out);
                if let GroupRead::Airport { player, target, result } = &mut request {
                    let player = *player;
                    **result = target.as_ref().zip(player).and_then(|(target, player)| target.resolve(world, player));
                }
                request.needs_draw(out).then(|| world.defer_gameplay_draw())
            };
            request.finish(
                self,
                out,
                |host, len, sim_world| {
                    let draw = pending?.finish(host.owner, sim_world)?;
                    Some(ee_base::random::RandomStream::integer_from_draw(draw, 0, len as i32 - 1) as usize)
                },
                sim_world,
            )
        }
        fn goal_new(&mut self, spec: &EeGoalSpec, sim_world: &mut crate::World) -> Option<GoalHandle> {
            // SAFETY: the sweep runs on the simulation's thread holding the world (goal_spec.rs)
            GoalHandle::live(crate::units::goal_spec::new_goal_in(self.owner, spec, sim_world))
        }
        fn goal_release(&mut self, goal: GoalHandle, sim_world: &mut crate::World) {
            crate::units::goal_obj::delete_goal_in(self.owner, goal.id(), sim_world);
        }
        // SAFETY (each call below): the references are objects the host handed out (the sender, its selection, a
        // group from active_group_new) and live for the body's call
        fn active_group_new(&mut self, player: Option<PlayerHandle>, sim_world: &mut crate::World) -> GroupRef {
            GroupRef::Live(go::new(
                &mut GameGroups::for_owner(self.owner),
                crate::world::group::GroupKind::Active,
                player,
                0,
                sim_world,
            ))
        }
        fn form_group(
            &mut self,
            player: Option<PlayerHandle>,
            selection: GroupRef,
            formation: Formation,
            sim_world: &mut crate::World,
        ) -> Option<GroupRef> {
            let GroupRef::Live(selection) = selection else {
                return None;
            };
            let player = player?;
            let (group, resource) =
                go::form_group(&mut GameGroups::for_owner(self.owner), player, selection, formation, sim_world)?;
            if resource.is_some() {
                crate::units::ag::spread_around_resource(
                    &mut AgGame { owner: self.owner, markers: self.markers },
                    group,
                    resource,
                    sim_world,
                );
            }
            Some(GroupRef::Live(group))
        }
        fn group_release(&mut self, group: GroupRef, sim_world: &mut crate::World) {
            go::dereference(&mut GameGroups::for_owner(self.owner), group.id(), sim_world)
        }
        fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
            let Some(player) = player else { return };
            GameGroups::for_owner(self.owner).player_groups_push(
                player,
                crate::units::group_obj::GroupList::Pending,
                group.id(),
                sim_world,
            )
        }
        fn group_keep_mobile(&mut self, group: GroupRef, sim_world: &mut crate::World) {
            crate::units::ag::keep_mobile(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group.id(),
                sim_world,
            )
        }
        fn group_order(
            &mut self,
            group: GroupRef,
            goal: GroupGoal,
            queued: bool,
            action: EEUnitActionID,
            start: GroupStart,
            sim_world: &mut crate::World,
        ) {
            let mut game = AgGame { owner: self.owner, markers: self.markers };
            game.issue(group.id(), goal, queued, action, start, sim_world);
        }
        fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
            let Some(player) = player else { return };
            crate::units::selection::acknowledge_group(self.owner, player, group.id(), sim_world);
        }
        // SAFETY (each call below): plain values, and objects the host handed out as above; a unit id the host
        // resolves through the registry (the units a body names are alive for its call)
        fn map_height(&mut self, x: f32, y: f32, sim_world: &crate::World) -> Option<f32> {
            // The order grid is rectangular but the playable mesh is a
            // diamond. Only valid tiles own all four points for interpolation.
            if !(x.is_finite() && y.is_finite() && x >= 0. && y >= 0.) {
                return None;
            }
            crate::units::rec::MapSource::Order.read(
                self.owner,
                |_, map| {
                    let terrain = &map.terrain;
                    terrain.is_valid_tile(x as u32, y as u32).then(|| terrain.mesh_z(x, y))
                },
                sim_world,
            )?
        }
        fn group_keep_ground_attackers(&mut self, group: GroupRef, sim_world: &mut crate::World) {
            go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 1, sim_world)
        }
        fn send_group_command(
            &mut self,
            group: GroupRef,
            target: u32,
            player: Option<PlayerHandle>,
            command: CommandMarker,
            queue: i32,
            sim_world: &mut crate::World,
        ) {
            if self.markers {
                crate::units::ag_host::MarkerSource::Player { player, target, queue }.send(
                    group.id(),
                    command,
                    sim_world,
                );
            }
        }
        fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, sim_world: &mut crate::World) {
            let Some(player) = player else { return };
            crate::units::selection::Speaker::Live(unit).play(&mut GameGroups::for_owner(self.owner), player, sim_world)
        }
        fn patrol_leader(
            &mut self,
            member: OrderMember,
            nearest: bool,
            sim_world: &crate::World,
        ) -> Option<(u32, Option<u32>)> {
            self.route_leader(
                member,
                |unit, order| {
                    let point = if nearest { order.town_patrol_point(self.town_capture) } else { None };
                    (unit, point)
                },
                sim_world,
            )
        }
        fn patrol_add_unit_tile(
            &mut self,
            unit: u32,
            target: u32,
            player: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            if let Some(player) = player {
                pg::PatrolAppend::Target { unit, target }.issue(self.owner, player, sim_world)
            }
        }
        fn unit_patrol_group(&mut self, unit: u32, sim_world: &crate::World) -> Option<PatrolGroupId> {
            self.view_of(unit, |_, u| u.patrol_group_id(), sim_world).flatten()
        }
        fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], sim_world: &mut crate::World) {
            crate::units::ag::spread_around_tile(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group.id(),
                [x as i32, y as i32],
                false,
                sim_world,
            )
        }
        fn unit_add_build_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
            uh::unit_add_build_target(&mut UhGame(self.owner), unit, target, sim_world)
        }
        fn unit_order_repair(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
            uh::unit_order_repair(&mut UhGame(self.owner), unit, target, sim_world)
        }
        fn group_add_member(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
            go::CommandMember::Linked(unit).join(self.owner, group.id(), sim_world)
        }
        fn group_keep_non_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World) {
            go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 0, sim_world)
        }
        fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, sim_world: &mut crate::World) {
            if let Some(player) = player {
                uh::patrol_new_lone(&mut UhGame(self.owner), player, x, y, sim_world)
            }
        }
        fn patrol_target(
            &mut self,
            member: OrderMember,
            player: Option<PlayerHandle>,
            sim_world: &crate::World,
        ) -> Option<PatrolTarget> {
            self.route_leader(
                member,
                |unit, order| {
                    if order.world.command_unit(unit, None).unit_type == Some(known::unit::PATHPOINT) {
                        let route = order.world.command_member(unit).and_then(|u| u.patrol_group_id());
                        PatrolTarget::Insert(PatrolInsert {
                            unit,
                            object: order.handle,
                            route,
                            sender: order.sender_id(player),
                        })
                    } else {
                        PatrolTarget::Goal(order.patrol_route())
                    }
                },
                sim_world,
            )
        }
        fn patrol_insert_point_at(
            &mut self,
            at: PatrolInsert,
            x: f32,
            y: f32,
            _: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            if let Some(route) = at.route {
                pg::game_insert_at(self.owner, route, x, y, at.sender, at.object, sim_world)
            }
        }
        fn patrol_add_point(
            &mut self,
            route: Option<PatrolGroupId>,
            x: f32,
            y: f32,
            player: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            if let Some((group, player)) = route.zip(player) {
                pg::PatrolAppend::Tile { group, at: [x as i32, y as i32] }.issue(self.owner, player, sim_world)
            }
        }
        fn goal_patrol_add_point(
            &mut self,
            goal: &GoalHandle,
            x: f32,
            y: f32,
            player: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            // a goal the host created and nothing consumed yet
            if let Some(player) = player {
                uh::goal_patrol_add_point(&mut UhGame(self.owner), Some(goal.id()), x, y, player, sim_world)
            }
        }
        fn group_spread_around_unit(
            &mut self,
            group: GroupRef,
            target: u32,
            [x, y]: [i64; 2],
            sim_world: &mut crate::World,
        ) {
            let target = crate::units::ag::SpreadTarget::Live(target);
            crate::units::ag::spread_around_unit(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group.id(),
                target,
                [x as i32, y as i32],
                sim_world,
            )
        }
        fn unit_complex_id(&mut self, unit: u32, sim_world: &crate::World) -> u32 {
            // `GetComplexUnit()`: `complex_unit`
            self.view_of(unit, |world, u| u.complex_unit_in(world).map_or(EE_UNIT_ID_NONE, |c| c.id()), sim_world)
                .unwrap_or(EE_UNIT_ID_NONE)
        }
        fn path_to_point(
            &mut self,
            member: OrderMember,
            x: f32,
            y: f32,
            sim_world: &crate::World,
        ) -> Option<(f32, f32, f32)> {
            self.route_leader(member, |_, order| order.path_to_point(x, y), sim_world)
        }
        fn group_keep_citizens(&mut self, group: GroupRef, sim_world: &mut crate::World) {
            go::keep(&mut GameGroups::for_owner(self.owner), group.id(), 2, sim_world)
        }
        fn wall_plan(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            start: (f32, f32),
            end: (f32, f32),
            sim_world: &mut crate::World,
        ) -> Vec<Option<UnitHandle>> {
            let mut pieces = Vec::new();
            let Some(player) = player else { return pieces };
            crate::units::uu_ffi::plan_wall_in(
                self.owner,
                ([start.0, start.1], [end.0, end.1]),
                crate::units::uu_ffi::WallSource::Technology { player, technology },
                crate::units::uu_world::WallPlacement::Foundation,
                false,
                &mut pieces,
                sim_world,
            );
            pieces
        }
        fn wall_build(&mut self, group: GroupRef, pieces: &[Option<UnitHandle>], sim_world: &mut crate::World) {
            crate::units::uu_ffi::build_wall(self.owner, group.id(), pieces, sim_world)
        }
        fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], sim_world: &mut crate::World) {
            crate::units::ag::spread_around_tile(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group.id(),
                [x as i32, y as i32],
                true,
                sim_world,
            )
        }
        fn unit_can_unload(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
            self.choose_transport(&[unit], None, sim_world).is_some()
        }
        fn choose_transport(
            &mut self,
            ids: &[u32],
            goal: Option<&GoalHandle>,
            sim_world: &mut crate::World,
        ) -> Option<u32> {
            let (unit, assignment) = (|world: &crate::World| {
                let id = ids.iter().copied().find(|&id| crate::units::goal_spec::can_unload_in(world, id))?;
                let assignment = goal.map(|g| crate::units::goal_spec::transport_assignment(world, g.id(), id));
                Some((id, assignment))
            })(sim_world)?;
            // SetTransport can release the old transport and re-enter the world.
            if let Some((call, complex)) = assignment {
                call.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::Unit(complex), sim_world);
            }
            Some(unit)
        }
        fn goal_can_unload(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> bool {
            // SAFETY: as above
            crate::units::goal_spec::can_unload_goal_in(self.owner, goal.id(), sim_world)
        }
        fn building_technology(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            builder: BuildingRequest,
            sim_world: &mut crate::World,
        ) -> Option<(u32, ClassId, i32)> {
            use std::ops::ControlFlow::{Break, Continue};
            let player = player?;
            sim_world.prepare_update(|world| {
                let Some(unit) = builder.first(|group| member_in(world, group, 0)) else { return Break(None) };
                let Some((class, capitols)) =
                    crate::units::commands::BuildingTechnology(technology).read(world, Some(player))
                else {
                    return Break(None);
                };
                let choice = (unit, class, capitols);
                if matches!(builder, BuildingRequest::Preview(_)) {
                    return Break(Some(choice));
                }
                if BuildingRequest::blocked(class, capitols) {
                    return Break(None);
                }
                // CanProduce may initialize a computer player's population cap.
                Continue(move |world: &mut crate::World| {
                    crate::units::player_kind::can_produce_in(
                        world,
                        player,
                        (Some(technology), Some(known::unit::CITIZEN), 1),
                        true,
                        3,
                        None,
                    )
                    .then_some(choice)
                })
            })
        }
        fn can_place_on_tile(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            sim_world: &crate::World,
        ) -> bool {
            // EECanPlaceOnTile(player, type, x, y, false, true) (uu_ffi.rs)
            crate::units::uu_ffi::can_build_at(self.owner, player, unit_type, [x as i32, y as i32], true, sim_world)
        }
        fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, sim_world: &mut crate::World) {
            self.collect_farms(crate::units::grp_fwd_view::FarmSearch::Site(unit), out, sim_world)
        }
        fn sort_farms(
            &mut self,
            farms: &mut [u32],
            worker: u32,
            greater: bool,
            sim_world: &crate::World,
        ) -> (i64, i64) {
            UnitQueries::order(worker).inspect_target_for(
                self.owner,
                |order| {
                    let at = order.world.unit_record(worker).map_or((0, 0), |u| (u.tile_x, u.tile_y));
                    uh::sort_farms(order.world, farms, at.0, at.1, greater);
                    at
                },
                sim_world,
            )
        }
        fn unit_add_farm_target(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
            crate::units::cu_cargo::BuildOrder::Live { unit, target }.append(self.owner, sim_world);
        }
        fn unit_order_build(&mut self, unit: u32, target: u32, sim_world: &mut crate::World) {
            crate::units::cu_cargo::BuildOrder::Live { unit, target }
                .repair(&mut crate::units::cu_body::game::Game::for_owner(self.owner), sim_world);
        }
        fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, sim_world: &mut crate::World) {
            uh::unit_start_action(&mut UhGame(self.owner), unit, action, sim_world)
        }
        fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, sim_world: &crate::World) -> u32 {
            sites.clear();
            let mut notes = crate::units::gather_world::FarmNotes::default();
            let farm = UnitQueries::order(unit).inspect_target_for(
                self.owner,
                |order| {
                    let farm = order.load_farm();
                    if farm != EE_UNIT_ID_NONE {
                        let handles = notes.drop_sites(order.world, order.target(farm));
                        sites.extend(
                            handles
                                .iter()
                                .map(|&site| order.world.units().get_by_handle(site).map_or(0, |u| u.rts.unit_id)),
                        );
                    }
                    farm
                },
                sim_world,
            );
            notes.publish(sim_world);
            farm
        }
        fn can_take(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
            UhGame(self.owner).can_deliver(unit, target, false, sim_world)
        }
        fn can_drop_carried(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
            UhGame(self.owner).can_deliver(unit, target, true, sim_world)
        }
        fn unit_drop_gathered(&mut self, unit: u32, sim_world: &mut crate::World) {
            crate::units::cu_misc::replace_resource(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                crate::units::step::StepUnit::Live(unit),
                None,
                sim_world,
            );
        }
        fn work_farm(&mut self, farm: u32, unit: u32, sim_world: &mut crate::World) {
            crate::units::uu_body::work_farm(
                &mut crate::units::uu_body::game::Game::for_owner(self.owner),
                farm,
                unit,
                sim_world,
            );
        }
        fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, sim_world: &mut crate::World) {
            // the unit's SetGoal(goal, 0, 0) (goals.rs); the unit takes the goal
            crate::units::goals::set_order_goal(self.owner, unit, goal.id(), sim_world);
        }
        fn finish_pending_group(
            &mut self,
            player: Option<PlayerHandle>,
            group: GroupRef,
            sim_world: &mut crate::World,
        ) {
            let Some(player) = player else { return };
            GameGroups::for_owner(self.owner).end_order(group.id(), go::OrderEnd::FinishPending(player), sim_world);
        }
        fn calamity_of(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            sim_world: &crate::World,
        ) -> Option<(Option<CalamityClassHandle>, Option<EECalamityEnum>, bool)> {
            let (class, kind, all) = uh::calamity_of(&mut UhGame(self.owner), player, technology, sim_world);
            class.map(|class| (Some(class), kind, all))
        }
        fn cast_member(
            &mut self,
            player: Option<PlayerHandle>,
            request: CastRequest<OrderMember>,
            sim_world: &crate::World,
        ) -> Option<(u32, bool)> {
            (|world: &crate::World| {
                let request = request.resolve(|group, index| member_in(world, group, index))?;
                Some((request.unit, request.read(world, player)))
            })(sim_world)
        }
        fn caster(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            unit: u32,
            check: CastCheck,
            sim_world: &crate::World,
        ) -> Option<Eligibility> {
            {
                let world = sim_world;
                crate::units::commands::Caster { unit, technology, check }.read(world, player)
            }
        }
        fn unit_player(&mut self, unit: u32, sim_world: &crate::World) -> Option<PlayerHandle> {
            // the unit's player
            self.view_of(unit, |world, u| u.player_in(world).map(|p| p.key()), sim_world).flatten()
        }
        fn group_split_calamity_casters(
            &mut self,
            group: GroupRef,
            class: Option<CalamityClassHandle>,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            target: u32,
            sim_world: &mut crate::World,
        ) {
            crate::units::ag::split_calamity_casters(
                &mut AgGame { owner: self.owner, markers: self.markers },
                group.id(),
                crate::units::ag::CastOrder { player, class, technology, target },
                sim_world,
            );
        }
        fn goal_clone(&mut self, goal: &GoalHandle, sim_world: &mut crate::World) -> Option<GoalHandle> {
            // SAFETY: a goal the host created and nothing consumed
            GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal.id(), sim_world))
        }
        fn group_remove_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
            // `UnitOf(unit)->GetComplexUnit()`
            let complex = self.view_of(unit, |world, u| u.complex_key_in(world), sim_world);
            if let Some(complex) = complex.flatten() {
                go::remove_unit(&mut GameGroups::for_owner(self.owner), group.id(), complex, sim_world)
            }
        }
        fn unit_clear_goals(&mut self, unit: u32, sim_world: &mut crate::World) {
            crate::units::cu_life::clear_actor_goals(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                crate::units::step::StepUnit::Live(unit),
                0,
                sim_world,
            );
        }
        fn player_selection(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> GroupRef {
            {
                let world = sim_world;
                crate::world::PlayerView::from_world_handle(world, player).map_or(GroupRef::default(), |p| {
                    p.player().objects.active_group.map_or(GroupRef::Missing, GroupRef::Live)
                })
            }
        }
        fn rally_attack(
            &mut self,
            target: u32,
            viewer: Option<PlayerHandle>,
            aircraft: Option<u32>,
            sim_world: &crate::World,
        ) -> bool {
            UnitQueries::order(target).inspect_target_for(
                self.owner,
                |order| order.rally_attack(target, viewer, aircraft),
                sim_world,
            )
        }
        fn unit_max_hit_points(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
            self.view_of(unit, |_, u| u.stats().map_or(0, |s| s.upgrade().fields.max_hit_points), sim_world)
                .unwrap_or(0)
        }
        fn unit_garrison_capacity(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
            self.view_of(
                unit,
                |world, u| u.class_in(world).map_or(0, |c| c.unit_class().fields.garrison_capacity),
                sim_world,
            )
            .unwrap_or(0)
        }
        fn unit_has_tile_node(&mut self, unit: u32, sim_world: &crate::World) -> bool {
            self.view_of(unit, |_, u| u.has_tile_node(), sim_world).unwrap_or(false)
        }
        fn next_rally_member(
            &mut self,
            units: &mut std::vec::IntoIter<u32>,
            building_type: Option<ClassId>,
            sim_world: &crate::World,
        ) -> Option<(u32, bool)> {
            if units.len() == 0 {
                return None;
            }
            units.find_map(|unit| {
                let airplane = sim_world.rally_member(unit, building_type)?;
                if crate::units::rally::needs_rally_queue(building_type, airplane)
                    && sim_world.command_member(unit)?.goal_queue_count_in(sim_world) < 2
                {
                    return None;
                }
                Some((unit, airplane))
            })
        }
        fn unit_clear_goal_queue(&mut self, unit: u32, queue: i64, sim_world: &mut crate::World) {
            let index = queue as u32;
            let actor = crate::units::goals::QueuePass::clear_order(self.owner, unit, index as usize, sim_world);
            crate::units::cu_misc::finish_queue_clear(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                actor,
                index,
                sim_world,
            );
        }
        fn unit_clear_all_goal_queues(&mut self, unit: u32, sim_world: &mut crate::World) {
            crate::units::cu_small::clear_actor_queues(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                crate::units::goals::QueueActor::Live(unit),
                sim_world,
            );
        }
        fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: i64, sim_world: &mut crate::World) {
            crate::units::goals::queue_and_refresh(
                self.owner,
                UnitQueries::order(unit),
                crate::units::goals::QueueEntry { index: queue as i32 as usize, goal: Some(goal.id()) },
                sim_world,
            )
        }
        fn unit_queue_timer(&mut self, unit: u32, queue: i64, ms: i64, sim_world: &mut crate::World) {
            use crate::units::{
                goal_obj::GoalMutation,
                goals::{QueueCommand, TimerUpdate},
            };
            let update = TimerUpdate::Restart { delay: ms as i32 };
            (unit, QueueCommand::Timer { index: queue as usize, update }).commit_for(self.owner, sim_world);
        }
        fn unit_goal_clone(&mut self, unit: u32, sim_world: &mut crate::World) -> Option<GoalHandle> {
            // goal_state->Clone()
            let goal = self.view_of(unit, |_, u| u.goal_id(), sim_world).flatten()?;
            // SAFETY: the unit's live goal
            GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal, sim_world))
        }
        fn garrison_rally_load(&mut self, garrison: u32, sim_world: &mut crate::World) -> Option<GoalHandle> {
            GoalHandle::live(uh::garrison_rally_load(&mut UhGame(self.owner), garrison, sim_world))
        }
        fn object_record(&mut self, unit: u32, sim_world: &crate::World) -> Option<EeUnitRecord> {
            self.view_of(unit, |world, u| selected_object(world, unit, u), sim_world)
        }
        fn unit_air_traffic_type(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
            self.view_of(
                unit,
                |world, u| u.class_in(world).map_or(0, |c| c.unit_class().fields.air_traffic_type),
                sim_world,
            )
            .unwrap_or(0)
        }
        fn unit_queue_clear(&mut self, unit: u32, queue: i64, sim_world: &mut crate::World) {
            crate::units::goals::clear_order_queue(self.owner, unit, queue as usize, sim_world);
        }
        fn unit_clear_air_traffic(&mut self, unit: u32, sim_world: &mut crate::World) {
            crate::units::atc::clear_order(self.owner, unit, sim_world);
        }
        fn unit_refresh_goals(&mut self, unit: u32, sim_world: &mut crate::World) {
            use crate::units::{goal_obj::GoalMutation, goals::QueueCommand};
            (unit, QueueCommand::Refresh).commit_for(self.owner, sim_world);
        }
        fn unit_clear_build_targets(&mut self, unit: u32, sim_world: &mut crate::World) {
            use crate::units::{
                cu_world::{drain_build_targets, BuildQueueStep},
                step::StepUnit,
            };
            drain_build_targets(self.owner, StepUnit::Live(unit), BuildQueueStep::Start, sim_world);
        }
        fn unit_action_changed(&mut self, unit: u32, sim_world: &mut crate::World) {
            UnitQueries::order(unit)
                .inspect_target_for(
                    self.owner,
                    |order| crate::units::uck_kinds::ActionChange::for_unit(order.world, order.handle),
                    sim_world,
                )
                .deliver(self.owner, sim_world);
        }
        fn unit_halt(&mut self, unit: u32, sim_world: &mut crate::World) {
            use crate::units::{
                cu_world::{drain_build_targets, BuildQueueStep},
                step::StepUnit,
            };
            let handle = drain_build_targets(self.owner, StepUnit::Live(unit), BuildQueueStep::Start, sim_world);
            crate::units::cu_misc::finish_halt(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                handle,
                sim_world,
            );
        }
        fn unit_load_traits(&mut self, unit: u32, sim_world: &crate::World) -> LoadTraits {
            UnitQueries::order(unit).inspect_target_for(self.owner, |order| order.load_traits(), sim_world)
        }
        fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
            self.view_of(
                part,
                |world, unit| {
                    let id = unit.complex_unit_in(world)?.id();
                    if id == EE_UNIT_ID_NONE {
                        return None;
                    }
                    let carrier = UnitQueries::order(id).resolve(world);
                    Some(LoadCarrier {
                        id,
                        goal: LoadGoalRef::live(carrier.load_goal(kind)),
                        traits: carrier.load_traits(),
                    })
                },
                sim_world,
            )?
        }
        fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], sim_world: &mut crate::World) {
            if units.is_empty() {
                return;
            }
            let Some(goal) = goal.id() else { return };
            crate::units::goal_calls::append_load_order(
                self.owner,
                crate::units::load::AddPassengers::Registered(goal, units),
                sim_world,
            );
        }
        fn load_goal_new(
            &mut self,
            kind: EEUnitGoalKind,
            carrier: u32,
            units: &[u32],
            flag: bool,
            sim_world: &mut crate::World,
        ) -> LoadGoalRef {
            LoadGoalRef::live(Some(crate::units::goal_calls::load_order(
                self.owner, kind, flag, carrier, units, sim_world,
            )))
        }
        fn load_goal_fields(&mut self, goal: LoadGoalRef, sim_world: &crate::World) -> (bool, i32, i32) {
            crate::units::load::order_fields(self.owner, goal.id(), sim_world)
        }
        fn load_goal_clone(&mut self, goal: LoadGoalRef, sim_world: &mut crate::World) -> Option<GoalHandle> {
            // SAFETY: a live load goal the unit's queue holds
            GoalHandle::live(crate::units::goal_spec::clone_in(self.owner, goal.id(), sim_world))
        }
        fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, sim_world: &mut crate::World) {
            crate::units::goals::set_order_goal(self.owner, unit, goal.id().expect("a load goal"), sim_world);
        }
        fn order_warning(
            &mut self,
            player: Option<PlayerHandle>,
            [x, y]: [i64; 2],
            warning: OrderWarning,
            sim_world: &mut crate::World,
        ) {
            use crate::units::{player::PlayerEdit, player_events::EventBatch};
            let Some(player) = player else { return };
            let mut batch = EventBatch::message(player, (x as i32, y as i32), warning.message());
            while let Some(boundary) = PlayerEdit::run(self.owner, player, |edit| batch.advance(edit.world), sim_world)
            {
                boundary.deliver(self.owner, sim_world);
            }
        }
        fn group_add_unit(&mut self, group: GroupRef, unit: u32, sim_world: &mut crate::World) {
            go::CommandMember::Live(unit).join(self.owner, group.id(), sim_world)
        }
        fn transport_filter(
            &mut self,
            transport: u32,
            units: &mut Vec<u32>,
            rejected: &mut Vec<u32>,
            sim_world: &crate::World,
        ) {
            // the kept ids in place, the rejected as the first `gone` of a zeroed buffer as long as the units
            let (kept, out) = crate::units::ucn_noted::filter_order(self.owner, transport, units, sim_world);
            let gone = units.len() - kept.len().min(units.len());
            let mut buffer = vec![0u32; units.len()];
            for (slot, id) in buffer.iter_mut().zip(out) {
                *slot = id;
            }
            units.truncate(kept.len());
            let n = units.len();
            units.copy_from_slice(&kept[..n]);
            rejected.extend_from_slice(&buffer[..gone]);
        }
        fn unit_queue_research(
            &mut self,
            unit: u32,
            technology: TechnologyId,
            front: bool,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_cargo::queue_order(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                technology,
                front,
                sim_world,
            );
        }
        fn hack_placement(
            &mut self,
            sender: Option<PlayerHandle>,
            request: hack::Request,
            sim_world: &crate::World,
        ) -> (Option<ClassId>, Option<hack::Placement>) {
            request.read(sim_world, sender)
        }
        fn hack_create_unit(
            &mut self,
            unit_type: ClassId,
            x: f32,
            y: f32,
            player: PlayerId,
            sim_world: &mut crate::World,
        ) {
            uh::hack_create_unit(&mut UhGame(self.owner), unit_type, x, y, player, sim_world)
        }
    }

    impl crate::units::research::ResearchRead for &crate::World {
        fn research_node(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
        ) -> Option<crate::units::research::ResearchNode> {
            let world = *self;
            let node = uh::ResearchOptions(technology).read(world, player)?;
            Some(crate::units::research::ResearchNode {
                kind: node.kind,
                hero: node.hero,
                scenario: node.hero && crate::units::player::Scenario.read(world, player),
                bundeswehr: node.bundeswehr,
                makes_unit: node.makes_unit,
                epoch: node.epoch,
            })
        }
        fn research_candidate(
            &mut self,
            unit: u32,
            building_type: Option<ClassId>,
        ) -> crate::units::research::Candidate {
            let world = *self;
            world
                .command_member(unit)
                .map(|u| {
                    let complex = u.complex_unit_in(world).map_or(EE_UNIT_ID_NONE, |c| c.id());
                    let selected = world.unit_record(unit).unwrap_or_else(|| selected_object(world, unit, &u));
                    crate::units::research::Candidate::check(
                        complex,
                        Some(selected),
                        building_type,
                        || {
                            u.class_in(world).is_some_and(|c| {
                                crate::units::cls_answers::shares_research(
                                    &c.unit_class().fields,
                                    building_type.unwrap_or_default(),
                                )
                            })
                        },
                        // The fallback object record deliberately is not built.
                        || world.unit_record(complex).is_some_and(|record| record.built),
                    )
                })
                .unwrap_or(crate::units::research::Candidate { complex: EE_UNIT_ID_NONE, eligible: false })
        }
        fn unit_research_state(&mut self, unit: u32) -> (usize, Option<TechnologyId>, bool) {
            // GetBuildQueueSize(), current_research, is_disabled
            self.command_member(unit)
                .map(|u| {
                    let complex = u.complex_fields();
                    (u.build_queue_len(), complex.current_research, complex.is_disabled)
                })
                .unwrap_or_default()
        }

        fn building(&mut self, id: u32) -> Option<ClassId> {
            self.unit_record(id).filter(|u| u.owner == id >> 24 && u.hit_points > 0).and_then(|u| u.unit_type)
        }
        fn members(&mut self, selection: GroupRef, ids: &mut Vec<u32>) {
            member_ids(self, selection, ids);
        }
        fn alive(&mut self, id: u32) -> bool {
            self.unit_record(id)
                .map_or_else(|| self.command_member(id).is_some_and(|u| u.hit_points() > 0), |u| u.hit_points > 0)
        }
    }

    impl ConstructionHost for GameHost<&dyn GameWorld> {
        fn granary_farms(&mut self, building: u32, first: u32, farms: &mut Vec<u32>, sim_world: &mut crate::World) {
            self.collect_farms(crate::units::grp_fwd_view::FarmSearch::Granary { building, first }, farms, sim_world)
        }

        fn make_building(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            sim_world: &mut crate::World,
        ) -> u32 {
            let Some(player) = player else { return EE_UNIT_ID_NONE };
            let building =
                crate::units::uu_body::game::place(self.owner, player, unit_type, [x as i32, y as i32], sim_world);
            if building.is_none() {
                return EE_UNIT_ID_NONE;
            }
            UnitQueries { unit: building, class: None }.inspect_target_for(
                self.owner,
                |target| target.unit().map_or(0, |u| u.rts.unit_id),
                sim_world,
            )
        }

        fn hack_create_building(
            &mut self,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            player: PlayerId,
            sim_world: &mut crate::World,
        ) {
            uh::hack_create_building(
                &mut UhGame(self.owner),
                unit_type,
                x,
                y,
                player,
                |complex, sim_world| {
                    crate::units::cu_body::game::complete_building(self.owner, Some(complex), false, sim_world);
                },
                sim_world,
            )
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::unit_ids::EEUnitCategory;
    use std::collections::BTreeMap;

    /// A host call as the mock saw it (goals by kind)
    #[derive(Debug, PartialEq)]
    pub(crate) enum Call {
        NewGroup(Option<PlayerHandle>, GroupRef),
        Fill(GroupRef, GroupRef, i32, i32),
        Release(GroupRef),
        Pending(Option<PlayerHandle>, GroupRef),
        KeepMobile(GroupRef),
        ClearGoal(GroupRef),
        GoalNew(u32, u8),
        SetGoal(GroupRef, u8, bool),
        SetAction(GroupRef, EEUnitActionID),
        Plan(GroupRef),
        Random(i32, i32),
        Acknowledge(Option<PlayerHandle>, GroupRef, i32),
        MapHeight(u32, u32),
        KeepGround(GroupRef),
        Send(GroupRef, u32, Option<PlayerHandle>, CommandMarker, i32),
        AcknowledgeUnit(Option<PlayerHandle>, u32),
        TownPoint(u32),
        AddUnitTile(u32, u32, Option<PlayerHandle>),
        Route(u32),
        ObjectType(u32),
        Queued(GroupRef, bool),
        SpreadResource(GroupRef, u32),
        SpreadTile(GroupRef, i64, i64),
        AddBuildTarget(u32, u32),
        OrderRepair(u32, u32),
        AddMember(GroupRef, u32),
        KeepNonCitizens(GroupRef),
        LonePatrol(Option<PlayerHandle>, u32, u32),
        InsertPoint(u32, u32, u32, Option<PlayerHandle>),
        GoalRoute(u32),
        AddPoint(Option<PatrolGroupId>, u32, u32, Option<PlayerHandle>),
        GoalAddPoint(u8, u32, u32, Option<PlayerHandle>),
        SpreadUnit(GroupRef, u32, i64, i64),
        ComplexOf(u32),
        PathPoint(u32, u32, u32),
        ResetPaths(GroupRef),
        KeepCitizens(GroupRef),
        /// player, technology, the points' bits
        WallPlan(Option<PlayerHandle>, i32, [u32; 4]),
        WallBuild(GroupRef, Vec<Option<UnitHandle>>),
        SpreadUnload(GroupRef, i64, i64),
        CanUnload(u32),
        SetTransport(u8, u32),
        CanUnloadThere(u8),
        UnloadWarning(Option<PlayerHandle>, i64, i64),
        /// a location goal's facing and group movement flag
        Location(u32, u8, u8),
        TechClass(i32),
        Capitols,
        CanProduce(i32),
        CanPlace(ClassId, i64, i64),
        MakeBuilding(ClassId, i64, i64),
        FreeFarms(u32),
        SortFarms(Vec<u32>, i64, i64, bool),
        AddFarm(u32, u32),
        OrderBuild(u32, u32),
        StartAction(u32, EEUnitActionID),
        LoadFarm(u32),
        DropSites(u32),
        CanTake(u32, u32),
        DropGathered(u32),
        WorkFarm(u32, u32),
        UnitSetGoal(u32, u8),
        Finish(GroupRef),
        CalamityOf(i32),
        CanCast(u32, i32, i32, u32),
        Contains(Option<ClassId>),
        Power(u32),
        Cost,
        UnitPlayer(u32),
        Split(GroupRef, i32, u32),
        Clone(u8),
        RemoveUnit(GroupRef, u32),
        ClearGoals(u32),
        ObjectHitPoints(u32),
        /// a cast goal's integers
        Ints([i64; 3]),
        /// a goal's arguments: (constructor, unit a, unit b, the point's bits, flag a, object)
        Spec(u32, u32, u32, [u32; 3], u8, usize),
        PlayerSelection(Option<PlayerHandle>),
        SeenBy(u32, Option<PlayerHandle>),
        GhostSeen(u32),
        Attackable(u32, i64),
        Targetable(u32),
        CanAttackClass(u32, u32),
        MaxHitPoints(u32),
        GarrisonCapacity(u32),
        TileNode(u32),
        SharesRally(u32, Option<ClassId>),
        NumQueues(u32),
        ClearQueue(u32, i64),
        ClearAllQueues(u32),
        /// unit, the goal's kind, the queue
        QueueGoal(u32, u8, i64),
        QueueTimer(u32, i64, i64),
        GoalStateClone(u32),
        GarrisonLoad(u32),
        ObjectRecord(u32),
        QueueClear(u32, i64),
        ClearAirTraffic(u32),
        RefreshGoals(u32),
        ClearBuildTargets(u32),
        ActionChanged(u32),
        Halt(u32),
        /// the load orders' calls (goals by address)
        LoadGoal(u32, EEUnitGoalKind),
        AddLoadUnits(usize, Vec<u32>),
        NewLoad(EEUnitGoalKind, u32, Vec<u32>, bool),
        TakeLoadGoal(u32, usize),
        Event(Option<PlayerHandle>, i64, i64, i32),
        AddUnit(GroupRef, u32),
        Filter(u32, Vec<u32>),
        QueueResearch(u32, i32, bool),
        /// the cheat's unit (type, the point's bits, player id) and building (type, corner, player id)
        HackUnit(u16, u32, u32, i64),
        HackBuilding(u16, i64, i64, i64),
    }

    /// A host over plain values: groups as id lists (new ones at 0x1001, 0x1002, ...), goals as boxed kinds; Fill
    /// gives a group `fills[slot]`, KeepMobileUnits keeps the ids in `mobile`, the draws come from `draws` (else the
    /// low bound). Every call is logged.
    #[derive(Default)]
    pub(crate) struct MockHost {
        pub groups: BTreeMap<usize, Vec<u32>>,
        pub live: usize,
        pub calls: Vec<Call>,
        pub fills: BTreeMap<i32, Vec<u32>>,
        pub mobile: Vec<u32>,
        pub draws: Vec<i32>,
        /// the store as the mock's body reads it
        pub units: BTreeMap<u32, EeUnitRecord>,
        /// KeepGroundAttackers keeps these; the map's height; the town's patrol point; the units' routes
        pub ground: Vec<u32>,
        pub height: f32,
        pub town_point: Option<u32>,
        pub routes: BTreeMap<u32, usize>,
        pub object_types: BTreeMap<u32, ClassId>,
        /// KeepNonCitizens keeps these; the units' patrol goals' routes
        pub non_citizens: Vec<u32>,
        pub goal_routes: BTreeMap<u32, usize>,
        /// the units' complex units (absent: the unit itself)
        pub complex_of: BTreeMap<u32, u32>,
        /// Path To's point as the host adjusts it (x, y, z; None: unchanged, height 0)
        pub path_point: Option<(f32, f32, f32)>,
        /// KeepCitizens keeps these; the wall's pieces (EEPlanWall's count)
        pub citizens: Vec<u32>,
        pub wall_pieces: Vec<Option<UnitHandle>>,
        /// the units that carry cargo; whether an unload goal can unload at its destination
        pub cargo: Vec<u32>,
        pub unload_there: bool,
        /// log the goals' arguments too (Call::Spec)
        pub specs: bool,
        pub made: usize,
        /// the technologies' unit classes; the capitols; CanProduce's and EECanPlaceOnTile's answers; the new building
        pub tech_classes: BTreeMap<i32, ClassId>,
        pub capitols: i32,
        pub produce: bool,
        pub place: bool,
        pub building: u32,
        /// the free farms; the units that leave their group when given a build target or a build order
        pub free: Vec<u32>,
        pub leave_on_order: Vec<u32>,
        /// the units' load goals' farms; the farms' drop sites (absent: none); the units the target can take from
        pub load_farms: BTreeMap<u32, u32>,
        pub drop_sites: BTreeMap<u32, Vec<u32>>,
        pub takes: Vec<u32>,
        /// the calamity (class, kind, cast by all); CanCastAt's answers by unit (absent: 1); the unit types the node
        /// contains; the units' power; the class's cost; hit points read on the objects
        pub calamity: Option<(usize, Option<EECalamityEnum>, bool)>,
        pub cast_at: BTreeMap<u32, i32>,
        pub contains: Vec<ClassId>,
        pub power: BTreeMap<u32, i32>,
        pub cost: i32,
        pub object_hp: BTreeMap<u32, i32>,
        /// the players' diplomacy tables by object; the players' selections (by object)
        pub players: BTreeMap<PlayerHandle, PlayerRecord>,
        pub selections: BTreeMap<usize, usize>,
        /// the units seen, with a seen doppelganger, attackable (and attackable by a class), targetable classes
        pub seen: Vec<u32>,
        pub ghosts: Vec<u32>,
        pub attackable: Vec<u32>,
        pub targetable: Vec<u32>,
        /// the maximum hit points; the garrison capacities; the units without a tile node; the units that share a
        /// rally point; the goal queue counts (absent: 2); whether a garrison's load goal is valid
        pub max_hp: BTreeMap<u32, i32>,
        pub garrison_capacity: BTreeMap<u32, i32>,
        pub off_tiles: Vec<u32>,
        pub shares_rally: Vec<u32>,
        pub num_queues: BTreeMap<u32, usize>,
        pub garrison_valid: bool,
        /// the units read on the objects (absent from the store); the classes' air traffic types
        pub objects: BTreeMap<u32, EeUnitRecord>,
        pub air_traffic: BTreeMap<u32, i32>,
        /// the load orders: the units' class flags; the carriers' load goals (by address); the load goals' fields by
        /// address (new ones at 0x9001, ...: `new_load` gives their fields); the units a transport rejects
        pub load_traits: BTreeMap<u32, LoadTraits>,
        pub load_goals: BTreeMap<u32, usize>,
        pub load_fields: BTreeMap<usize, (bool, i32, i32)>,
        pub new_load: (bool, i32, i32),
        pub unloadable: Vec<u32>,
        /// the research order: the technologies' nodes; the buildings' (queue, research, disabled) (absent: (0,
        /// kTechNone, false)); the units sharing the research; a scenario game
        pub research_nodes: BTreeMap<i32, crate::units::research::ResearchNode>,
        pub research_states: BTreeMap<u32, (usize, Option<TechnologyId>, bool)>,
        pub shares_research: Vec<u32>,
        pub scenario: bool,
        /// the cheat: the class table's size, its classes (category, land building), the sender's cheat class, the
        /// classes' scale, the map's size (tiles 0..size on both axes)
        pub class_count: usize,
        pub classes: BTreeMap<i32, (EEUnitCategory, bool)>,
        pub hack_class: Option<ClassId>,
        pub scale: f32,
        pub map_size: i64,
    }

    impl crate::units::commands::CastChecks for MockHost {
        type Player = Option<PlayerHandle>;
        fn target_matches(&mut self, request: CastRequest) -> bool {
            let unit = request.unit;
            let [x, y] = request.tile;
            self.calls.push(Call::CanCast(unit, x, y, request.target));
            self.cast_at.get(&unit).copied().unwrap_or(1) == 0
        }
        fn eligible(
            &mut self,
            player: Option<PlayerHandle>,
            caster: crate::units::commands::Caster,
            sim_world: &crate::World,
        ) -> bool {
            self.caster(player, caster.technology, caster.unit, caster.check, sim_world)
                .is_some_and(|status| status.allowed())
        }
    }

    impl Host for MockHost {
        fn command_unit(
            &mut self,
            id: u32,
            viewer: Option<PlayerHandle>,
            _sim_world: &crate::World,
        ) -> crate::units::group::CommandUnit {
            let record = self.units.get(&id).copied();
            let hostile = record
                .and_then(|u| u.player)
                .zip(viewer)
                .is_some_and(|(u, p)| u != p && crate::units::players::hostile_to(&self.players, u, p));
            let unit_type = record.map_or_else(|| self.object_types.get(&id).copied(), |u| u.unit_type);
            crate::units::group::CommandUnit { record, hostile, unit_type }
        }
        fn read_group(
            &mut self,
            group: GroupRef,
            out: &mut Vec<u32>,
            request: GroupRead<'_>,
            sim_world: &mut crate::World,
        ) -> Option<u32> {
            out.clear();
            out.extend(self.groups.get(&(group.simulated())).into_iter().flatten());
            request.finish(self, out, |host, len, _sim_world| Some(host.random(0, len as i32 - 1) as usize), sim_world)
        }
        fn goal_new(&mut self, spec: &EeGoalSpec, _sim_world: &mut crate::World) -> Option<GoalHandle> {
            let trace = crate::units::dry::goal_trace(*spec);
            self.calls.push(Call::GoalNew(trace.constructor as u32, trace.first as u8));
            if self.specs {
                self.calls.push(Call::Spec(
                    trace.constructor as u32,
                    trace.units[0],
                    trace.units[1],
                    trace.point.map(f32::to_bits),
                    trace.first as u8,
                    trace.route.map_or(0, PatrolGroupId::slot_index),
                ));
                match *spec {
                    EeGoalSpec::Location { facing, rotating, group_movement, .. } => {
                        self.calls.push(Call::Location(facing.to_bits(), rotating as u8, group_movement as u8))
                    }
                    EeGoalSpec::Cast { tile: [x, y], technology, .. } => {
                        self.calls.push(Call::Ints([x, y, technology.raw()].map(i64::from)))
                    }
                    _ => {}
                }
            }
            let kind = trace.kind;
            self.live += 1;
            Some(GoalHandle::simulated(usize::from(kind)))
        }
        fn goal_release(&mut self, _goal: GoalHandle, _sim_world: &mut crate::World) {
            self.live -= 1;
        }
        fn active_group_new(&mut self, player: Option<PlayerHandle>, _sim_world: &mut crate::World) -> GroupRef {
            self.made += 1;
            let group = GroupRef::numbered(0x1000 + self.made);
            self.groups.insert(group.simulated(), Vec::new());
            self.calls.push(Call::NewGroup(player, group));
            group
        }
        fn form_group(
            &mut self,
            player: Option<PlayerHandle>,
            selection: GroupRef,
            formation: Formation,
            sim_world: &mut crate::World,
        ) -> Option<GroupRef> {
            let group = self.active_group_new(player, sim_world);
            let slot = formation.slot();
            let ids = self.fills.get(&slot).cloned().unwrap_or_default();
            let empty = ids.is_empty();
            self.groups.insert(group.simulated(), ids);
            self.calls.push(Call::Fill(group, selection, i32::from(formation.by_speed()), slot));
            if let Formation::Attack { queued, .. } = formation {
                self.calls.push(Call::Queued(group, queued));
            }
            match formation.transfer(empty) {
                GroupTransfer::Keep => (),
                GroupTransfer::Pending => self.pending_push(player, group, sim_world),
                GroupTransfer::Release => {
                    self.group_release(group, sim_world);
                    return None;
                }
            }
            if let Formation::Resource { target, queued } = formation {
                self.calls.push(Call::Queued(group, queued));
                if !self.mobile.is_empty() {
                    if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                        ids.retain(|id| self.mobile.contains(id));
                    }
                }
                self.calls.push(Call::SpreadResource(group, target));
            }
            Some(group)
        }
        fn group_release(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
            self.groups.remove(&(group.simulated()));
            self.calls.push(Call::Release(group));
        }
        fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
            self.calls.push(Call::Pending(player, group));
        }
        fn group_keep_mobile(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
            let mobile = self.mobile.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| mobile.contains(id));
            }
            self.calls.push(Call::KeepMobile(group));
        }
        fn group_order(
            &mut self,
            group: GroupRef,
            goal: GroupGoal,
            queued: bool,
            action: EEUnitActionID,
            start: GroupStart,
            sim_world: &mut crate::World,
        ) {
            if matches!(start, GroupStart::ResetPaths) {
                self.calls.push(Call::ResetPaths(group));
            }
            if !matches!(start, GroupStart::Publish(_)) {
                self.calls.push(Call::ClearGoal(group));
            }
            let goal = goal.record(self, sim_world);
            if let Some(goal) = goal {
                let kind = self.goal_kind(&goal);
                self.goal_release(goal, sim_world);
                self.calls.push(Call::SetGoal(group, kind, queued));
            }
            self.calls.push(Call::SetAction(group, action));
            if let GroupStart::Publish(player) = start {
                self.pending_push(player, group, sim_world);
            }
            self.calls.push(Call::Plan(group));
        }
        fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
            let count = self.groups.get(&(group.simulated())).map_or(0, Vec::len);
            if count != 0 {
                let index = self.random(0, count as i32 - 1);
                self.calls.push(Call::Acknowledge(player, group, index));
            }
        }
        fn map_height(&mut self, x: f32, y: f32, _sim_world: &crate::World) -> Option<f32> {
            self.calls.push(Call::MapHeight(x.to_bits(), y.to_bits()));
            Some(self.height)
        }
        fn group_keep_ground_attackers(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
            let ground = self.ground.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| ground.contains(id));
            }
            self.calls.push(Call::KeepGround(group));
        }
        fn send_group_command(
            &mut self,
            group: GroupRef,
            target: u32,
            player: Option<PlayerHandle>,
            command: CommandMarker,
            queue: i32,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::Send(group, target, player, command, queue));
        }
        fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::AcknowledgeUnit(player, unit));
        }
        fn patrol_leader(
            &mut self,
            member: OrderMember,
            nearest: bool,
            _sim_world: &crate::World,
        ) -> Option<(u32, Option<u32>)> {
            let unit = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
            let point = if nearest {
                self.calls.push(Call::TownPoint(unit));
                self.town_point
            } else {
                None
            };
            Some((unit, point))
        }
        fn patrol_add_unit_tile(
            &mut self,
            unit: u32,
            target: u32,
            player: Option<PlayerHandle>,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::AddUnitTile(unit, target, player));
        }
        fn unit_patrol_group(&mut self, unit: u32, _sim_world: &crate::World) -> Option<PatrolGroupId> {
            self.calls.push(Call::Route(unit));
            self.routes.get(&unit).and_then(|&route| Numbered::numbered(route))
        }
        fn command_unit_type(&mut self, unit: u32, sim_world: &crate::World) -> Option<ClassId> {
            if let Some(record) = self.unit(unit, sim_world) {
                return record.unit_type;
            }
            self.calls.push(Call::ObjectType(unit));
            self.object_types.get(&unit).copied()
        }
        fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
            self.calls.push(Call::SpreadTile(group, x, y));
        }
        fn unit_add_build_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::AddBuildTarget(unit, target));
            self.leave(unit);
        }
        fn unit_order_repair(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::OrderRepair(unit, target));
        }
        fn group_add_member(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::AddMember(group, unit));
        }
        fn group_keep_non_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
            let keep = self.non_citizens.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| keep.contains(id));
            }
            self.calls.push(Call::KeepNonCitizens(group));
        }
        fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, _sim_world: &mut crate::World) {
            self.calls.push(Call::LonePatrol(player, x.to_bits(), y.to_bits()));
        }
        fn patrol_target(
            &mut self,
            member: OrderMember,
            _: Option<PlayerHandle>,
            sim_world: &crate::World,
        ) -> Option<PatrolTarget> {
            let unit = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
            if self.command_unit_type(unit, sim_world) == Some(known::unit::PATHPOINT) {
                return Some(PatrolTarget::Insert(PatrolInsert {
                    unit,
                    object: None,
                    route: None,
                    sender: PlayerId::GAIA,
                }));
            }
            self.calls.push(Call::GoalRoute(unit));
            Some(PatrolTarget::Goal(self.goal_routes.get(&unit).and_then(|&route| Numbered::numbered(route))))
        }
        fn patrol_insert_point_at(
            &mut self,
            at: PatrolInsert,
            x: f32,
            y: f32,
            player: Option<PlayerHandle>,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::InsertPoint(at.unit, x.to_bits(), y.to_bits(), player));
        }
        fn patrol_add_point(
            &mut self,
            route: Option<PatrolGroupId>,
            x: f32,
            y: f32,
            player: Option<PlayerHandle>,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::AddPoint(route, x.to_bits(), y.to_bits(), player));
        }
        fn goal_patrol_add_point(
            &mut self,
            goal: &GoalHandle,
            x: f32,
            y: f32,
            player: Option<PlayerHandle>,
            _sim_world: &mut crate::World,
        ) {
            let kind = self.goal_kind(goal);
            self.calls.push(Call::GoalAddPoint(kind, x.to_bits(), y.to_bits(), player));
        }
        fn group_spread_around_unit(
            &mut self,
            group: GroupRef,
            target: u32,
            [x, y]: [i64; 2],
            _sim_world: &mut crate::World,
        ) {
            // the spread keeps the ids in `mobile` when it is set
            if !self.mobile.is_empty() {
                let mobile = self.mobile.clone();
                if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                    ids.retain(|id| mobile.contains(id));
                }
            }
            self.calls.push(Call::SpreadUnit(group, target, x, y));
        }
        fn unit_complex_id(&mut self, unit: u32, _sim_world: &crate::World) -> u32 {
            self.calls.push(Call::ComplexOf(unit));
            self.complex_of.get(&unit).copied().unwrap_or(unit)
        }
        fn path_to_point(
            &mut self,
            member: OrderMember,
            x: f32,
            y: f32,
            _sim_world: &crate::World,
        ) -> Option<(f32, f32, f32)> {
            let first = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
            self.calls.push(Call::PathPoint(first, x.to_bits(), y.to_bits()));
            Some(self.path_point.unwrap_or((x, y, 0.0)))
        }
        fn group_keep_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
            let keep = self.citizens.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| keep.contains(id));
            }
            self.calls.push(Call::KeepCitizens(group));
        }
        fn wall_plan(
            &mut self,
            player: Option<PlayerHandle>,
            technology: TechnologyId,
            start: (f32, f32),
            end: (f32, f32),
            _sim_world: &mut crate::World,
        ) -> Vec<Option<UnitHandle>> {
            let bits = [start.0.to_bits(), start.1.to_bits(), end.0.to_bits(), end.1.to_bits()];
            self.calls.push(Call::WallPlan(player, technology.raw(), bits));
            std::mem::take(&mut self.wall_pieces)
        }
        fn wall_build(&mut self, group: GroupRef, pieces: &[Option<UnitHandle>], _sim_world: &mut crate::World) {
            self.calls.push(Call::WallBuild(group, pieces.to_vec()));
        }
        fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
            self.calls.push(Call::SpreadUnload(group, x, y));
        }
        fn unit_can_unload(&mut self, unit: u32, _sim_world: &mut crate::World) -> bool {
            self.calls.push(Call::CanUnload(unit));
            self.cargo.contains(&unit)
        }
        fn choose_transport(
            &mut self,
            ids: &[u32],
            goal: Option<&GoalHandle>,
            sim_world: &mut crate::World,
        ) -> Option<u32> {
            let unit = ids.iter().copied().find(|&id| self.unit_can_unload(id, sim_world))?;
            if let Some(goal) = goal {
                let kind = self.goal_kind(goal);
                self.calls.push(Call::SetTransport(kind, unit));
            }
            Some(unit)
        }
        fn goal_can_unload(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> bool {
            let kind = self.goal_kind(goal);
            self.calls.push(Call::CanUnloadThere(kind));
            self.unload_there
        }
        fn building_technology(
            &mut self,
            _player: Option<PlayerHandle>,
            technology: TechnologyId,
            builder: BuildingRequest,
            _sim_world: &mut crate::World,
        ) -> Option<(u32, ClassId, i32)> {
            let first = builder.first(|group| self.groups.get(&(group.simulated()))?.first().copied())?;
            self.calls.push(Call::TechClass(technology.raw()));
            let class = self.tech_classes.get(&technology.raw()).copied()?;
            if class == known::unit::B_CAPITOL {
                self.calls.push(Call::Capitols);
            }
            if matches!(builder, BuildingRequest::Group(_)) {
                if BuildingRequest::blocked(class, self.capitols) {
                    return None;
                }
                self.calls.push(Call::CanProduce(technology.raw()));
                if !self.produce {
                    return None;
                }
            }
            Some((first, class, self.capitols))
        }
        fn can_place_on_tile(
            &mut self,
            _player: Option<PlayerHandle>,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            _sim_world: &crate::World,
        ) -> bool {
            self.calls.push(Call::CanPlace(unit_type, x, y));
            self.place
        }
        fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, _sim_world: &mut crate::World) {
            self.calls.push(Call::FreeFarms(unit));
            out.clear();
            out.extend(&self.free);
        }
        fn sort_farms(
            &mut self,
            farms: &mut [u32],
            worker: u32,
            greater: bool,
            sim_world: &crate::World,
        ) -> (i64, i64) {
            let (x, y) = self.unit(worker, sim_world).map_or((0, 0), |u| (u.tile_x, u.tile_y));
            self.calls.push(Call::SortFarms(farms.to_vec(), x, y, greater));
            if greater {
                farms.sort_by(|a, b| b.cmp(a));
            } else {
                farms.sort();
            }
            (x, y)
        }
        fn unit_add_farm_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::AddFarm(unit, target));
        }
        fn unit_order_build(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::OrderBuild(unit, target));
            self.leave(unit);
        }
        fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, _sim_world: &mut crate::World) {
            self.calls.push(Call::StartAction(unit, action));
        }
        fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, _sim_world: &crate::World) -> u32 {
            self.calls.push(Call::LoadFarm(unit));
            let farm = self.load_farms.get(&unit).copied().unwrap_or(EE_UNIT_ID_NONE);
            sites.clear();
            if farm != EE_UNIT_ID_NONE {
                self.calls.push(Call::DropSites(farm));
                sites.extend(self.drop_sites.get(&farm).into_iter().flatten());
            }
            farm
        }
        fn can_take(&mut self, target: u32, unit: u32, _sim_world: &crate::World) -> bool {
            self.calls.push(Call::CanTake(target, unit));
            self.takes.contains(&unit)
        }
        fn unit_drop_gathered(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::DropGathered(unit));
        }
        fn work_farm(&mut self, farm: u32, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::WorkFarm(farm, unit));
        }
        fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, sim_world: &mut crate::World) {
            let kind = self.goal_kind(&goal);
            self.goal_release(goal, sim_world);
            self.calls.push(Call::UnitSetGoal(unit, kind));
        }
        fn finish_pending_group(
            &mut self,
            player: Option<PlayerHandle>,
            group: GroupRef,
            sim_world: &mut crate::World,
        ) {
            self.pending_push(player, group, sim_world);
            self.calls.push(Call::Finish(group));
        }
        fn calamity_of(
            &mut self,
            _player: Option<PlayerHandle>,
            technology: TechnologyId,
            _sim_world: &crate::World,
        ) -> Option<(Option<CalamityClassHandle>, Option<EECalamityEnum>, bool)> {
            self.calls.push(Call::CalamityOf(technology.raw()));
            self.calamity.map(|(class, kind, all)| (CalamityClassHandle::from_raw(class), kind, all))
        }
        fn cast_member(
            &mut self,
            player: Option<PlayerHandle>,
            request: CastRequest<OrderMember>,
            sim_world: &crate::World,
        ) -> Option<(u32, bool)> {
            let request = request.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
            Some((request.unit, request.allowed(self, player, sim_world)))
        }
        fn caster(
            &mut self,
            _player: Option<PlayerHandle>,
            _technology: TechnologyId,
            unit: u32,
            check: CastCheck,
            sim_world: &crate::World,
        ) -> Option<Eligibility> {
            let kind = if matches!(check, CastCheck::Split(_)) {
                Some(ClassId::new(1))
            } else {
                let hp = self.unit(unit, sim_world).map_or_else(
                    || {
                        self.calls.push(Call::ObjectHitPoints(unit));
                        i64::from(self.object_hp.get(&unit).copied().unwrap_or(0))
                    },
                    |u| u.hit_points,
                );
                if hp <= 0 || matches!(check, CastCheck::RejectedTarget) {
                    return None;
                }
                self.command_unit_type(unit, sim_world)
            };
            self.calls.push(Call::Contains(kind));
            let contains = kind.is_some_and(|kind| self.contains.contains(&kind));
            let power = (contains && !matches!(check, CastCheck::All)).then(|| {
                self.calls.push(Call::Power(unit));
                self.calls.push(Call::Cost);
                (self.power.get(&unit).copied().unwrap_or(0), self.cost)
            });
            Some(Eligibility { kind, contains, power })
        }
        fn unit_player(&mut self, unit: u32, _sim_world: &crate::World) -> Option<PlayerHandle> {
            self.calls.push(Call::UnitPlayer(unit));
            Some(PlayerHandle::fixture(0x9000))
        }
        fn group_split_calamity_casters(
            &mut self,
            group: GroupRef,
            _class: Option<CalamityClassHandle>,
            _player: Option<PlayerHandle>,
            technology: TechnologyId,
            target: u32,
            _sim_world: &mut crate::World,
        ) {
            // the split keeps the ids in `mobile` when it is set
            if !self.mobile.is_empty() {
                let mobile = self.mobile.clone();
                if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                    ids.retain(|id| mobile.contains(id));
                }
            }
            self.calls.push(Call::Split(group, technology.raw(), target));
        }
        fn goal_clone(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> Option<GoalHandle> {
            let kind = self.goal_kind(goal);
            self.calls.push(Call::Clone(kind));
            self.live += 1;
            Some(GoalHandle::simulated(usize::from(kind)))
        }
        fn group_remove_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                if let Some(at) = ids.iter().position(|&id| id == unit) {
                    ids.remove(at);
                }
            }
            self.calls.push(Call::RemoveUnit(group, unit));
        }
        fn unit_clear_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::ClearGoals(unit));
        }
        fn player_selection(&mut self, player: Option<PlayerHandle>, _sim_world: &crate::World) -> GroupRef {
            self.calls.push(Call::PlayerSelection(player));
            GroupRef::numbered(self.selections.get(&PlayerHandle::opt_raw(player)).copied().unwrap_or(0))
        }
        fn airport_selection(
            &mut self,
            selection: GroupRef,
            player: Option<PlayerHandle>,
            target: Option<crate::units::rally::AirportTarget>,
            ids: &mut Vec<u32>,
            sim_world: &mut crate::World,
        ) -> Option<(EeUnitRecord, bool)> {
            ids.clear();
            if !selection.is_missing() {
                self.group_ids(selection, ids, sim_world);
            }
            let request = target?;
            let (target, hostile) = self.command_unit(request.id.raw(), player, sim_world).target(request.id.raw())?;
            let attack = hostile
                && {
                    self.calls.push(Call::SeenBy(target.id, player));
                    self.seen.contains(&target.id)
                }
                && {
                    self.calls.push(Call::Attackable(target.id, i64::from(request.damage_index)));
                    self.attackable.contains(&target.id) || request.any_visible
                };
            Some((target, attack))
        }
        fn rally_attack(
            &mut self,
            unit: u32,
            viewer: Option<PlayerHandle>,
            aircraft: Option<u32>,
            _sim_world: &crate::World,
        ) -> bool {
            self.calls.push(Call::SeenBy(unit, viewer));
            if !self.seen.contains(&unit) {
                self.calls.push(Call::GhostSeen(unit));
                if self.off_tiles.contains(&unit) || !self.ghosts.contains(&unit) {
                    return false;
                }
            }
            self.calls.push(Call::Targetable(unit));
            self.targetable.contains(&unit)
                && aircraft.is_none_or(|actor| {
                    self.calls.push(Call::CanAttackClass(actor, unit));
                    self.attackable.contains(&unit)
                })
        }
        fn unit_max_hit_points(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
            self.calls.push(Call::MaxHitPoints(unit));
            self.max_hp.get(&unit).copied().unwrap_or(0)
        }
        fn unit_garrison_capacity(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
            self.calls.push(Call::GarrisonCapacity(unit));
            self.garrison_capacity.get(&unit).copied().unwrap_or(0)
        }
        fn unit_has_tile_node(&mut self, unit: u32, _sim_world: &crate::World) -> bool {
            self.calls.push(Call::TileNode(unit));
            !self.off_tiles.contains(&unit)
        }
        fn next_rally_member(
            &mut self,
            units: &mut std::vec::IntoIter<u32>,
            building_type: Option<ClassId>,
            sim_world: &crate::World,
        ) -> Option<(u32, bool)> {
            units.find_map(|unit| {
                let selected = self.command_unit(unit, None, sim_world);
                if selected.unit_type != building_type {
                    self.calls.push(Call::SharesRally(unit, building_type));
                    if !self.shares_rally.contains(&unit) {
                        return None;
                    }
                }
                let airplane = selected.record.is_some_and(|u| u.is_airplane());
                if crate::units::rally::needs_rally_queue(building_type, airplane) {
                    self.calls.push(Call::NumQueues(unit));
                    if self.num_queues.get(&unit).copied().unwrap_or(2) < 2 {
                        return None;
                    }
                }
                Some((unit, airplane))
            })
        }
        fn unit_clear_goal_queue(&mut self, unit: u32, queue: i64, _sim_world: &mut crate::World) {
            self.calls.push(Call::ClearQueue(unit, queue));
        }
        fn unit_clear_all_goal_queues(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::ClearAllQueues(unit));
        }
        fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: i64, sim_world: &mut crate::World) {
            let kind = self.goal_kind(&goal);
            self.goal_release(goal, sim_world);
            self.calls.push(Call::QueueGoal(unit, kind, queue));
        }
        fn unit_queue_timer(&mut self, unit: u32, queue: i64, ms: i64, _sim_world: &mut crate::World) {
            self.calls.push(Call::QueueTimer(unit, queue, ms));
        }
        fn unit_goal_clone(&mut self, unit: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
            self.calls.push(Call::GoalStateClone(unit));
            let kind = self.units.get(&unit).and_then(|u| u.goal_kind).map_or(0, |kind| kind as usize);
            self.live += 1;
            Some(GoalHandle::simulated(kind))
        }
        fn garrison_rally_load(&mut self, garrison: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
            self.calls.push(Call::GarrisonLoad(garrison));
            if !self.garrison_valid {
                return None;
            }
            self.live += 1;
            Some(GoalHandle::simulated(12))
        }
        fn object_record(&mut self, unit: u32, _sim_world: &crate::World) -> Option<EeUnitRecord> {
            self.calls.push(Call::ObjectRecord(unit));
            self.objects.get(&unit).copied()
        }
        fn unit_air_traffic_type(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
            self.air_traffic.get(&unit).copied().unwrap_or(0)
        }
        fn unit_queue_clear(&mut self, unit: u32, queue: i64, _sim_world: &mut crate::World) {
            self.calls.push(Call::QueueClear(unit, queue));
        }
        fn unit_clear_air_traffic(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::ClearAirTraffic(unit));
        }
        fn unit_refresh_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::RefreshGoals(unit));
        }
        fn unit_clear_build_targets(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::ClearBuildTargets(unit));
        }
        fn unit_action_changed(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::ActionChanged(unit));
        }
        fn unit_halt(&mut self, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::Halt(unit));
        }
        fn unit_load_traits(&mut self, unit: u32, _sim_world: &crate::World) -> LoadTraits {
            self.load_traits.get(&unit).copied().unwrap_or_default()
        }
        fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
            let id = self.unit_complex_id(part, sim_world);
            if id == EE_UNIT_ID_NONE {
                return None;
            }
            self.calls.push(Call::LoadGoal(id, kind));
            let goal = self.load_goals.get(&id).map_or(LoadGoalRef::MISSING, |&at| LoadGoalRef::simulated(at));
            Some(LoadCarrier { id, goal, traits: self.unit_load_traits(id, sim_world) })
        }
        fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], _sim_world: &mut crate::World) {
            self.calls.push(Call::AddLoadUnits(goal.index(), units.to_vec()));
        }
        fn load_goal_new(
            &mut self,
            kind: EEUnitGoalKind,
            carrier: u32,
            units: &[u32],
            flag: bool,
            _sim_world: &mut crate::World,
        ) -> LoadGoalRef {
            self.calls.push(Call::NewLoad(kind, carrier, units.to_vec(), flag));
            let at = 0x9001 + self.load_fields.len();
            self.load_fields.insert(at, self.new_load);
            LoadGoalRef::simulated(at)
        }
        fn load_goal_fields(&mut self, goal: LoadGoalRef, _sim_world: &crate::World) -> (bool, i32, i32) {
            self.load_fields.get(&goal.index()).copied().unwrap_or((false, 0, 0))
        }
        fn load_goal_clone(&mut self, _goal: LoadGoalRef, _sim_world: &mut crate::World) -> Option<GoalHandle> {
            self.calls.push(Call::Clone(7));
            self.live += 1;
            Some(GoalHandle::simulated(7))
        }
        fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, _sim_world: &mut crate::World) {
            self.calls.push(Call::TakeLoadGoal(unit, goal.index()));
        }
        fn order_warning(
            &mut self,
            player: Option<PlayerHandle>,
            [x, y]: [i64; 2],
            warning: OrderWarning,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(match warning {
                OrderWarning::Unload => Call::UnloadWarning(player, x, y),
                OrderWarning::Garrison => Call::Event(player, x, y, warning.message()),
            });
        }
        fn group_add_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
            self.calls.push(Call::AddUnit(group, unit));
            self.groups.entry(group.simulated()).or_default().push(unit);
        }
        fn transport_filter(
            &mut self,
            transport: u32,
            units: &mut Vec<u32>,
            rejected: &mut Vec<u32>,
            _sim_world: &crate::World,
        ) {
            self.calls.push(Call::Filter(transport, units.clone()));
            let gone: Vec<u32> = units.iter().copied().filter(|u| self.unloadable.contains(u)).collect();
            units.retain(|u| !gone.contains(u));
            rejected.extend(gone);
        }
        fn unit_queue_research(
            &mut self,
            unit: u32,
            technology: TechnologyId,
            front: bool,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::QueueResearch(unit, technology.raw(), front));
        }
        fn hack_placement(
            &mut self,
            _sender: Option<PlayerHandle>,
            request: hack::Request,
            _sim_world: &crate::World,
        ) -> (Option<ClassId>, Option<hack::Placement>) {
            let unit_type = request.unit_type.or(self.hack_class);
            let class = unit_type.filter(|class| class.index() < self.class_count);
            let Some(&(category, building)) = class.and_then(|class| self.classes.get(&class.raw().into())) else {
                return (unit_type, None);
            };
            let placement = request.placement(category, building, |_| {
                hack::building_origin(request.center, self.scale, |x, y| {
                    (0..self.map_size).contains(&x) && (0..self.map_size).contains(&y)
                })
            });
            (unit_type, placement)
        }
        fn hack_create_unit(
            &mut self,
            unit_type: ClassId,
            x: f32,
            y: f32,
            player: PlayerId,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::HackUnit(unit_type.raw(), x.to_bits(), y.to_bits(), player.raw().into()));
        }
    }
    impl crate::units::research::ResearchRead for MockHost {
        fn research_node(
            &mut self,
            _player: Option<PlayerHandle>,
            technology: TechnologyId,
        ) -> Option<crate::units::research::ResearchNode> {
            self.research_nodes
                .get(&technology.raw())
                .map(|node| crate::units::research::ResearchNode { scenario: self.scenario, ..*node })
        }
        fn research_candidate(
            &mut self,
            unit: u32,
            building_type: Option<ClassId>,
        ) -> crate::units::research::Candidate {
            let sim_world = &mut crate::World::new();
            let complex = self.unit_complex_id(unit, sim_world);
            let selected = crate::units::rally::selected(self, unit, sim_world);
            let shares = self.shares_research.contains(&unit);
            crate::units::research::Candidate::check(
                complex,
                selected,
                building_type,
                || shares,
                || crate::units::rally::selected(self, complex, sim_world).is_some_and(|record| record.built),
            )
        }
        fn unit_research_state(&mut self, unit: u32) -> (usize, Option<TechnologyId>, bool) {
            self.research_states.get(&unit).copied().unwrap_or_default()
        }

        fn building(&mut self, id: u32) -> Option<ClassId> {
            let sim_world = &mut crate::World::new();
            crate::units::group::world_unit(self, SavedUnitId::new(id), sim_world)
                .filter(|u| u.hit_points > 0)
                .and_then(|u| u.unit_type)
        }
        fn members(&mut self, selection: GroupRef, ids: &mut Vec<u32>) {
            let sim_world = &mut crate::World::new();
            self.group_ids(selection, ids, sim_world);
        }
        fn alive(&mut self, id: u32) -> bool {
            let sim_world = &mut crate::World::new();
            crate::units::rally::selected(self, id, sim_world).is_some_and(|u| u.hit_points > 0)
        }
    }

    impl ConstructionHost for MockHost {
        fn make_building(
            &mut self,
            _player: Option<PlayerHandle>,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            _sim_world: &mut crate::World,
        ) -> u32 {
            self.calls.push(Call::MakeBuilding(unit_type, x, y));
            self.building
        }
        fn hack_create_building(
            &mut self,
            unit_type: ClassId,
            [x, y]: [i64; 2],
            player: PlayerId,
            _sim_world: &mut crate::World,
        ) {
            self.calls.push(Call::HackBuilding(unit_type.raw(), x, y, player.raw().into()));
        }
    }

    impl MockHost {
        fn random(&mut self, low: i32, high: i32) -> i32 {
            self.calls.push(Call::Random(low, high));
            if self.draws.is_empty() {
                low
            } else {
                self.draws.remove(0)
            }
        }
        fn goal_kind(&mut self, goal: &GoalHandle) -> u8 {
            goal.index() as u8
        }
        /// a unit of `leave_on_order` leaves every group (once)
        fn leave(&mut self, unit: u32) {
            if let Some(at) = self.leave_on_order.iter().position(|&id| id == unit) {
                self.leave_on_order.remove(at);
                for ids in self.groups.values_mut() {
                    ids.retain(|&id| id != unit);
                }
            }
        }
    }

    #[test]
    fn live_goals_preserve_generations_and_reject_simulated_indices() {
        let id = GoalId::from_parts(17, 4);
        let goal = GoalHandle::live(Some(id)).unwrap();
        assert_eq!(goal.0, GoalKey::Live(id));
        assert_ne!(goal, GoalHandle::simulated(17));
        assert_eq!(GoalHandle::simulated(0).index(), 0);
    }

    #[test]
    fn goals_and_groups_through_a_host() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost::default();
        host.groups.insert(0x10, vec![0x0100_0002, 0x0100_0001]);
        let mut ids = vec![7];
        host.group_ids(GroupRef::Simulated(0x10), &mut ids, sim_world);
        assert_eq!(ids, vec![0x0100_0002, 0x0100_0001]);
        host.group_ids(GroupRef::Simulated(0x20), &mut ids, sim_world);
        assert!(ids.is_empty());
        let goal = host.goal_new(&EeGoalSpec::Explore { b1c: false }, sim_world).unwrap();
        assert_eq!(host.goal_kind(&goal), 10);
        host.goal_release(goal, sim_world);
        assert_eq!(host.live, 0);
        assert!(GoalHandle::live(None).is_none());
    }
}
