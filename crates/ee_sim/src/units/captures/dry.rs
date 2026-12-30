//! TEST ONLY: the dry host (the units' lane, round 2; it was C++, `EEUnitHost.cpp`'s `sDry` branches). Each
//! sweep case owns a fresh dry host. Every group command body used by `ffi::unit_order`
//! runs over `DryHost` instead of the game's host: every call logs what it would do and answers without changing the
//! world (no group, goal, draw, order or effect: groups are plain unit lists, a goal a record of its arguments, a draw a
//! counter), so a body's decisions over the live world can be recorded at any point of a game without changing it. The
//! reads (the map's height, the nearest town's patrol point, a route, a unit's type) are the game host's; Fill takes the
//! selection's units by the store's test (`group::fill_members`), the keeps test the objects as the originals did (the
//! store's keep tests are compared with the objects': a disagreement counts as a mismatch); the spreads keep the group
//! as it is (logged). The group command sweep (group_sweep.rs) writes the log as its USGC record, the gate
//! of the bodies (tools/sim_capture.py), so every word below is the C++ dry host's, in its order.

use crate::ids::{ClassId, PlayerHandle, PlayerId, SavedUnitId, TechnologyId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::ag::CommandMarker;
use crate::units::commands::{CastCheck, CastRequest, Eligibility};
use crate::units::hack;
use crate::units::host::LoadTraits;
use crate::units::host::{
    EeGoalSpec, Formation, GoalHandle, GroupGoal, GroupRef, GroupStart, GroupTransfer, Host, LoadGoalRef, OrderWarning,
};
use crate::units::host::{LoadCarrier, OrderMember, PatrolInsert, PatrolTarget, EE_UNIT_ID_NONE};
use crate::units::rally::RallySlot;
use ee_data::known;

/// USGC output fields. Constructor numbers are recorded for comparisons only.
pub(super) struct GoalTrace {
    pub constructor: DryConstructor,
    #[cfg(test)]
    pub kind: u8,
    pub units: [u32; 2],
    pub point: [f32; 3],
    pub first: bool,
    second: bool,
    pub route: Option<crate::ids::PatrolGroupId>,
}
pub(super) fn goal_trace(spec: EeGoalSpec) -> GoalTrace {
    use EeGoalSpec::*;
    let base = |constructor, _kind: u8, first| GoalTrace {
        constructor,
        #[cfg(test)]
        kind: _kind,
        first,
        second: false,
        units: [EE_UNIT_ID_NONE; 2],
        point: [0.; 3],
        route: None,
    };
    match spec {
        Explore { b1c } => base(DryConstructor::Explore, 10, b1c),
        AttackGround { point, b1c } => GoalTrace { point, ..base(DryConstructor::AttackGround, 3, b1c) },
        AttackUnit { attacker, target, b1c, convert } => {
            GoalTrace { units: [attacker, target], second: convert, ..base(DryConstructor::AttackUnit, 2, b1c) }
        }
        Gather { resource, dropoff, b1c } => {
            GoalTrace { units: [resource, dropoff], ..base(DryConstructor::Gather, 6, b1c) }
        }
        Heal { target, b1c } => GoalTrace { units: [target, EE_UNIT_ID_NONE], ..base(DryConstructor::Heal, 15, b1c) },
        Patrol { b1c } => base(DryConstructor::Patrol, 9, b1c),
        PatrolRoute { route, target, b1c } => {
            GoalTrace { route, units: [target, EE_UNIT_ID_NONE], ..base(DryConstructor::PatrolRoute, 9, b1c) }
        }
        Location { point, forced, rotating, .. } => {
            GoalTrace { point, second: rotating, ..base(DryConstructor::Location, 1, forced) }
        }
        Unload { first, tile: [x, y], b1c } => {
            GoalTrace { units: [first, EE_UNIT_ID_NONE], point: [x, y, 0.], ..base(DryConstructor::Unload, 8, b1c) }
        }
        Move { point: [x, y], b1c } => GoalTrace {
            point: [x, y, 0.],
            ..base(if b1c { DryConstructor::ForcedMove } else { DryConstructor::Move }, 1, false)
        },
        Cast { caster, target, b1c, .. } => {
            GoalTrace { units: [caster, target], ..base(DryConstructor::Cast, 11, b1c) }
        }
        Build { target, b1c } => GoalTrace { units: [target, EE_UNIT_ID_NONE], ..base(DryConstructor::Build, 4, b1c) },
    }
}

/// The log's events with their numbers in the USGC record, each followed by the words named here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DryEvent {
    /// tag
    NewGroup = 1,
    /// tag, selection tag, sort, slot, the count, the ids
    Fill = 2,
    /// tag
    Release = 3,
    /// player id, tag
    Pending = 4,
    /// tag, the count, the ids kept
    KeepMobile = 5,
    /// tag, the count, the ids kept
    KeepGround = 6,
    /// tag
    ClearGoal = 7,
    /// constructor, unit a, unit b, the point's three bits, flag a, flag b, the route (2 words), made
    LogGoalNew = 8,
    /// constructor
    LogGoalRelease = 9,
    /// tag, constructor, queued
    SetGoal = 10,
    /// tag, action
    SetAction = 11,
    /// tag
    Plan = 12,
    /// low, high, the answer
    Random = 13,
    /// player id, tag, index, the unit at it
    Acknowledge = 14,
    /// x, y, the height (bits)
    MapHeight = 15,
    /// tag, target, player id, command, queue
    SendCommand = 16,
    /// player id, unit
    AcknowledgeUnit = 17,
    /// unit, found, the point
    TownPoint = 18,
    /// unit, target, player id, the target's tile x, y
    AddUnitTile = 19,
    /// unit, the route (2 words)
    Route = 20,
    // 21 is free
    /// tag, queued
    Queued = 22,
    /// tag, target
    SpreadResource = 23,
    /// tag, x, y
    SpreadTile = 24,
    /// unit, target
    AddBuildTarget = 25,
    /// unit, target
    OrderRepair = 26,
    /// tag, unit
    AddMember = 27,
    /// tag, the count, the ids kept
    KeepNonCitizens = 28,
    /// player id, x, y
    LonePatrol = 29,
    /// unit, player id, x, y
    InsertPoint = 30,
    /// unit, the route (2 words)
    LogGoalRoute = 31,
    /// the route (2 words), player id, x, y
    AddPoint = 32,
    /// constructor, player id, x, y
    LogGoalAddPoint = 33,
    /// tag, target, x, y
    SpreadUnit = 34,
    /// unit, its complex unit
    ComplexOf = 35,
    /// unit, x, y in, x, y out, the height (bits)
    PathPoint = 36,
    /// tag
    ResetPaths = 37,
    /// tag, the count, the ids kept
    KeepCitizens = 38,
    /// player id, technology, the start's and end's bits (the dry plan makes 2 pieces)
    WallPlan = 39,
    /// tag
    WallBuild = 40,
    /// no words
    WallRelease = 41,
    /// tag, x, y
    SpreadUnload = 42,
    /// unit, the answer
    CanUnload = 43,
    /// constructor, unit
    SetTransport = 44,
    /// constructor (the dry answer: yes)
    CanUnloadThere = 45,
    /// player id, x, y
    UnloadWarning = 46,
    /// player id, technology, found, the class
    TechClass = 47,
    /// player id, the count
    Capitols = 48,
    /// player id, technology (the dry answer: yes, not asked)
    CanProduce = 49,
    /// player id, unit type, x, y, the real answer (the dry answer: yes)
    CanPlace = 50,
    /// player id, unit type, x, y (the dry building: DRY_BUILDING)
    MakeBuilding = 51,
    /// unit, the count, the ids (a unit the dry host does not know: two dry farms)
    FreeFarms = 52,
    /// x, y, greater, the count, the ids before, the ids after
    SortFarms = 53,
    /// unit, target
    AddFarm = 54,
    /// unit, target
    OrderBuild = 55,
    /// unit, action
    StartAction = 56,
    /// unit, the farm
    LoadFarm = 57,
    /// farm, found, the count, the ids
    DropSites = 58,
    /// target, unit, the answer
    CanTake = 59,
    /// unit
    DropGathered = 60,
    /// farm, unit
    WorkFarm = 61,
    /// unit, constructor
    UnitSetGoal = 62,
    /// tag
    Finish = 63,
    /// player id, technology, found, class enum, cast by all
    CalamityOf = 64,
    /// unit, x, y, target (the dry answer: 0, it can; not asked)
    CanCast = 65,
    /// player id, technology, unit type, the answer
    Contains = 66,
    /// unit, its power
    Power = 67,
    /// the cost
    Cost = 68,
    /// unit, its player's id
    UnitPlayer = 69,
    /// tag, technology, target, the count, the ids kept
    Split = 70,
    /// constructor
    Clone = 71,
    /// tag, unit
    RemoveUnit = 72,
    /// unit
    ClearGoals = 73,
    /// player id
    PlayerSelection = 74,
    /// unit, queue
    ClearQueue = 75,
    /// unit
    ClearAllQueues = 76,
    /// unit, constructor, queue
    QueueGoal = 77,
    /// unit, queue, ms
    QueueTimer = 78,
    /// unit, its goal's kind
    LogGoalStateClone = 79,
    /// garrison (the dry answer: valid)
    GarrisonLoad = 80,
    /// unit, queue
    QueueClear = 81,
    /// unit, its air traffic type
    ClearAirTraffic = 82,
    /// unit
    RefreshGoals = 83,
    /// unit
    ClearBuildTargets = 84,
    /// unit
    LogActionChanged = 85,
    /// unit
    Halt = 86,
    /// unit, kind, found
    LoadGoal = 87,
    /// constructor, the count, the ids
    AddLoadUnits = 88,
    /// kind, carrier, flag, the count, the ids
    NewLoad = 89,
    /// constructor, valid, the tile x, y
    LoadFields = 90,
    /// player id, x, y, code
    Event = 91,
    /// tag, unit
    AddUnit = 92,
    /// transport, the count kept, the ids, the count rejected, the ids
    Filter = 93,
    /// unit, technology, front
    QueueResearch = 94,
    /// unit type, x, y (bits), player id
    HackUnit = 95,
    /// unit type, x, y, player id
    HackBuilding = 96,
}

/// The constructor of a dry goal, with its number in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DryConstructor {
    Explore = 1,
    AttackGround = 2,
    AttackUnit = 3,
    Gather = 4,
    Heal = 5,
    Patrol = 6,
    PatrolRoute = 7,
    Location = 8,
    Unload = 9,
    Move = 10,
    ForcedMove = 11,
    Cast = 12,
    Build = 13,
    /// a clone of a unit's active goal
    GoalState = 0x101,
    /// the garrison's load goal
    GarrisonLoad = 0x102,
    /// a carrier's load goal (the real one, read through)
    OldLoad = 0x103,
    /// a load goal the dry host made
    NewLoad = 0x104,
}

/// The dry building (`EEMakeBuilding` makes none) and the two dry farms (ids no unit has).
const DRY_BUILDING: u32 = 0x7e00_0002;
const DRY_FARMS: [u32; 2] = [0x7e00_0004, 0x7e00_0003];

#[derive(Clone, Copy)]
struct DryGoal {
    constructor: DryConstructor,
    /// a load goal's carrier
    unit: u32,
    /// a carrier's real load goal (its reads are made on it; null: none)
    real: LoadGoalRef,
}

/// One sweep case owns the dry groups, goals, draws and log. Only reads reach the game.
pub(super) struct DryHost<'s, G: SweepReads> {
    inputs: &'s G::Inputs,
    game: G,
    /// the dry groups' units (ids; EE_UNIT_ID_NONE for a unit no id resolves), by tag (0: the sweep's selection)
    groups: Vec<Vec<u32>>,
    goals: Vec<DryGoal>,
    log: Vec<u32>,
    mismatches: u32,
    draws: u32,
}

fn bits(v: f32) -> u32 {
    v.to_bits()
}

/// A group as the bodies hold it: its tag + 1 (never dereferenced: every group call is the dry host's).
fn group_ref(tag: usize) -> GroupRef {
    GroupRef::Simulated(tag + 1)
}

fn tag(group: GroupRef) -> usize {
    group.simulated() - 1
}

/// `EEGroup::RemoveUnit` over a dry group: its first place.
fn remove_first(units: &mut Vec<u32>, unit: u32) {
    if let Some(i) = units.iter().position(|&u| u == unit) {
        units.remove(i);
    }
}

use super::{group::MemberFilter, store::EeUnitRecord};
use std::collections::BTreeMap;

/// All command cases share one selection generation. The listing and live
/// registry have different lifetimes and must be sampled independently.
#[derive(Default)]
pub(super) struct SweepInputs {
    players: BTreeMap<PlayerHandle, u32>,
    rows: BTreeMap<u32, EeUnitRecord>,
    live: BTreeMap<u32, Member>,
    routes: BTreeMap<crate::ids::PatrolGroupId, [u32; 2]>,
}

struct Member {
    tile: (i64, i64),
    goal: Option<EEUnitGoalKind>,
    mobile: bool,
    ground: bool,
    citizen: bool,
    other: bool,
}

impl Member {
    fn read(world: &crate::World, id: u32) -> Option<Self> {
        let order = super::unit_queries::UnitQueries::order(id).resolve(world);
        order.handle?;
        let unit = order.unit();
        let mobile = unit.is_some_and(|u| {
            if !u.complex.is_commandable || u.unit.hit_points <= 0 {
                return false;
            }
            let stats = u.unit.stats.and_then(|stats| world.upgrade(stats));
            stats.is_some_and(|stats| stats.fields.max_velocity != 0.0)
                || u.unit
                    .unit_class
                    .and_then(|class| world.class(class))
                    .is_some_and(|class| class.fields.unit_type == known::unit::B_AIRPORT)
        });
        Some(Self {
            mobile,
            tile: unit.map_or((0, 0), |u| u.rts.tile_or_far().map(i64::from).into()),
            goal: unit.and_then(|u| u.complex.goal_state).and_then(|g| world.goals().kind(g)),
            ground: MemberFilter::GroundAttackers.matches_object(world, id),
            citizen: MemberFilter::Citizens.matches_object(world, id),
            other: MemberFilter::NonCitizens.matches_object(world, id),
        })
    }
}

impl SweepInputs {
    pub(super) fn read(world: &crate::World, selection: impl Iterator<Item = u32>) -> Self {
        let rows = selection.filter_map(|id| world.unit_record(id).map(|row| (id, row))).collect();
        let live = world.unit_ids.live_ids().filter_map(|id| Member::read(world, id).map(|m| (id, m))).collect();
        let routes = world
            .patrol_groups()
            .iter()
            .map(|(id, route)| {
                let points = route.points();
                let first = points
                    .first()
                    .and_then(|&handle| world.units().get_by_handle(handle))
                    .map_or(EE_UNIT_ID_NONE, |unit| unit.rts.unit_id);
                (id, [points.len() as u32 + 1, first])
            })
            .collect();
        // Use installed slots, as PlayerView::from_world_handle does.
        // A staged player is not visible to the command log yet.
        let players = world.players().map(|(_, player)| (player.handle(), player.raw_id())).collect();
        Self { players, rows, live, routes }
    }
    fn filter(&self, units: &mut Vec<u32>, compare: Option<MemberFilter>) -> u32 {
        let Some(filter) = compare else {
            units.retain(|id| self.live.get(id).is_some_and(|m| m.mobile));
            return 0;
        };
        filter.retain(units, |id| {
            let object = self.live.get(&id).is_some_and(|m| match filter {
                MemberFilter::GroundAttackers => m.ground,
                MemberFilter::Citizens => m.citizen,
                MemberFilter::NonCitizens => m.other,
            });
            (self.rows.get(&id).copied(), object)
        })
    }
    pub(super) fn route_words(&self, route: Option<crate::ids::PatrolGroupId>) -> [u32; 2] {
        route
            .and_then(|route| self.routes.get(&route))
            .copied()
            .unwrap_or([u32::from(route.is_some()), EE_UNIT_ID_NONE])
    }
}

impl super::store::UnitView for &SweepInputs {
    fn unit(&mut self, id: u32) -> Option<&EeUnitRecord> {
        self.rows.get(&id)
    }
}

/// A case borrows the sweep inputs, while keeping the game host available
/// for live gameplay operations that cannot run under a world borrow.
pub(super) trait SweepReads: Host {
    type Inputs;
    fn fill_members(&self, inputs: &Self::Inputs, ids: &[u32], slot: i64) -> Vec<u32>;
    fn resolved(&self, inputs: &Self::Inputs, unit: u32) -> u32;
    fn pid(&self, inputs: &Self::Inputs, player: Option<PlayerHandle>) -> u32;
    fn filter_members(&self, inputs: &Self::Inputs, units: &mut Vec<u32>, compare: Option<MemberFilter>) -> u32;
    fn goal_state_kind(&self, inputs: &Self::Inputs, id: u32) -> Option<EEUnitGoalKind>;
    fn tile(&self, inputs: &Self::Inputs, id: u32) -> (i64, i64);
    fn route_words(&self, inputs: &Self::Inputs, route: Option<crate::ids::PatrolGroupId>) -> [u32; 2];
}

#[cfg(not(test))]
impl SweepReads for crate::units::host::GameHost<&dyn crate::world::game_hooks::GameWorld> {
    type Inputs = SweepInputs;
    fn fill_members(&self, inputs: &Self::Inputs, ids: &[u32], slot: i64) -> Vec<u32> {
        let mut taken = Vec::with_capacity(ids.len());
        let mut rows = inputs;
        super::group::fill_members(&mut rows, ids, slot, &mut taken);
        taken
    }
    fn resolved(&self, inputs: &Self::Inputs, unit: u32) -> u32 {
        if inputs.live.contains_key(&unit) {
            unit
        } else {
            EE_UNIT_ID_NONE
        }
    }
    fn pid(&self, inputs: &Self::Inputs, player: Option<PlayerHandle>) -> u32 {
        player.and_then(|player| inputs.players.get(&player)).copied().unwrap_or(0)
    }
    fn filter_members(&self, inputs: &Self::Inputs, units: &mut Vec<u32>, compare: Option<MemberFilter>) -> u32 {
        inputs.filter(units, compare)
    }
    fn goal_state_kind(&self, inputs: &Self::Inputs, id: u32) -> Option<EEUnitGoalKind> {
        inputs.live.get(&id)?.goal
    }
    fn tile(&self, inputs: &Self::Inputs, id: u32) -> (i64, i64) {
        inputs.live.get(&id).map_or((0, 0), |m| m.tile)
    }
    fn route_words(&self, inputs: &Self::Inputs, route: Option<crate::ids::PatrolGroupId>) -> [u32; 2] {
        inputs.route_words(route)
    }
}

#[cfg(test)]
impl SweepReads for crate::units::host::tests::MockHost {
    type Inputs = ();
    fn fill_members(&self, _: &Self::Inputs, ids: &[u32], slot: i64) -> Vec<u32> {
        crate::units::ffi::fill_members(ids, slot)
    }
    // The mock host has no live unit registry.
    fn resolved(&self, _: &Self::Inputs, _unit: u32) -> u32 {
        EE_UNIT_ID_NONE
    }
    fn pid(&self, _: &Self::Inputs, player: Option<PlayerHandle>) -> u32 {
        PlayerHandle::opt_u64(player) as u32
    }
    fn filter_members(
        &self,
        _: &Self::Inputs,
        units: &mut Vec<u32>,
        compare: Option<crate::units::group::MemberFilter>,
    ) -> u32 {
        let Some(filter) = compare else { return 0 };
        let object = !matches!(filter, crate::units::group::MemberFilter::Citizens);
        filter.retain(units, |id| (self.units.get(&id).copied(), object))
    }
    fn goal_state_kind(&self, _: &Self::Inputs, _id: u32) -> Option<EEUnitGoalKind> {
        None
    }
    fn tile(&self, _: &Self::Inputs, id: u32) -> (i64, i64) {
        (i64::from(id), i64::from(id) + 1)
    }
    fn route_words(&self, _: &Self::Inputs, route: Option<crate::ids::PatrolGroupId>) -> [u32; 2] {
        if route.is_none() {
            [0, crate::units::host::EE_UNIT_ID_NONE]
        } else {
            [1, crate::units::host::EE_UNIT_ID_NONE]
        }
    }
}

impl<'s, G: SweepReads> DryHost<'s, G> {
    fn can_produce(&mut self, player: Option<PlayerHandle>, technology: TechnologyId) -> bool {
        // yes without asking (so the sweep reaches the rest of the body; CanProduce's cost reads are the tech
        // capture's TCST records, which the sweep must not add)
        self.log(DryEvent::CanProduce, &[self.game.pid(self.inputs, player), technology.raw() as u32]);
        true
    }
    fn random(&mut self, low: i32, high: i32) -> i32 {
        // no draw: the answers walk the range
        let answer = if high >= low {
            let draw = self.draws;
            self.draws = self.draws.wrapping_add(1);
            low.wrapping_add((draw % (high.wrapping_sub(low).wrapping_add(1) as u32)) as i32)
        } else {
            low
        };
        self.log(DryEvent::Random, &[low as u32, high as u32, answer as u32]);
        answer
    }
    pub(super) fn new(game: G, units: &[u32], inputs: &'s G::Inputs) -> Self {
        Self { game, inputs, groups: vec![units.to_vec()], goals: Vec::new(), log: Vec::new(), mismatches: 0, draws: 0 }
    }

    /// A research sweep has no gameplay callbacks. Run every decision in
    /// the capture driver's borrow and log the same actions as a live order.
    pub(super) fn research(
        &mut self,
        #[cfg(test)] records: &mut impl super::research::ResearchRead,
        player: Option<PlayerHandle>,
        building: SavedUnitId,
        technology: TechnologyId,
        five: bool,
        sim_world: &mut crate::World,
    ) {
        let selection = super::research::Selection::Ids(std::mem::take(&mut self.groups[0]));
        let mut order = super::research::Research::new(player, selection, building, technology, five);
        while let Some(queue) = order.next(
            #[cfg(test)]
            records,
            #[cfg(not(test))]
            &mut &*sim_world,
            |unit, complex| self.log(DryEvent::ComplexOf, &[unit, complex]),
        ) {
            queue.issue(self, technology, sim_world);
        }
    }

    /// Group zero always holds the sweep's selection.
    pub(super) fn selection(&self) -> GroupRef {
        group_ref(0)
    }

    pub(super) fn finish(self) -> (Vec<u32>, u32) {
        (self.log, self.mismatches)
    }

    fn log(&mut self, event: DryEvent, words: &[u32]) {
        self.log.push(event as u32);
        self.words(words);
    }

    /// More words of the event logged last.
    fn words(&mut self, words: &[u32]) {
        self.log.extend_from_slice(words);
    }

    fn log_ids(log: &mut Vec<u32>, ids: &[u32]) {
        log.push(ids.len() as u32);
        log.extend_from_slice(ids);
    }

    fn log_route(&mut self, route: Option<crate::ids::PatrolGroupId>) {
        self.words(&self.game.route_words(self.inputs, route));
    }

    fn log_group(&mut self, event: DryEvent, group: GroupRef) {
        self.log(event, &[tag(group) as u32]);
        Self::log_ids(&mut self.log, &self.groups[tag(group)]);
    }

    fn new_goal(&mut self, goal: DryGoal) -> usize {
        self.goals.push(goal);
        self.goals.len() - 1
    }

    fn goal_of(&self, index: usize) -> DryGoal {
        self.goals[index]
    }

    fn load_goal(&self, goal: LoadGoalRef) -> DryGoal {
        self.goals[goal.index()]
    }

    fn handle(&mut self, goal: DryGoal) -> GoalHandle {
        GoalHandle::simulated(self.new_goal(goal))
    }

    fn keep(&mut self, group: GroupRef, event: DryEvent, filter: crate::units::group::MemberFilter) {
        self.mismatches += self.game.filter_members(self.inputs, &mut self.groups[tag(group)], Some(filter));
        self.log_group(event, group);
    }
}

impl<G: SweepReads> crate::units::commands::CastChecks for DryHost<'_, G> {
    type Player = Option<PlayerHandle>;
    fn target_matches(&mut self, request: CastRequest) -> bool {
        let unit = request.unit;
        let [x, y] = request.tile;
        // The dry sweep records the attempted cast without emitting a CCAS record.
        self.log(DryEvent::CanCast, &[unit, x as u32, y as u32, request.target]);
        true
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

impl<G: SweepReads> Host for DryHost<'_, G> {
    fn command_unit(
        &mut self,
        id: u32,
        viewer: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> crate::units::group::CommandUnit {
        self.game.command_unit(id, viewer, sim_world)
    }
    fn read_group(
        &mut self,
        group: GroupRef,
        out: &mut Vec<u32>,
        request: super::host::GroupRead<'_>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        out.clone_from(&self.groups[tag(group)]);
        request.finish(self, out, |host, len, _sim_world| Some(host.random(0, len as i32 - 1) as usize), sim_world)
    }
    fn goal_new(&mut self, spec: &EeGoalSpec, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        use EeGoalSpec::*;
        let made = match *spec {
            AttackUnit { target, .. }
            | Heal { target, .. }
            | Build { target, .. }
            | Cast { caster: target, .. }
            | Unload { first: target, .. } => self.game.resolved(self.inputs, target) != EE_UNIT_ID_NONE,
            _ => true,
        };
        let trace = goal_trace(*spec);
        let [x, y, z] = trace.point.map(bits);
        self.log(
            DryEvent::LogGoalNew,
            &[
                trace.constructor as u32,
                trace.units[0],
                trace.units[1],
                x,
                y,
                z,
                u32::from(trace.first),
                u32::from(trace.second),
            ],
        );
        match *spec {
            Location { facing, group_movement, .. } => self.words(&[bits(facing), u32::from(group_movement)]),
            Cast { tile: [x, y], technology, .. } => self.words(&[x as u32, y as u32, technology.raw() as u32]),
            _ => {}
        }
        self.log_route(trace.route);
        self.words(&[u32::from(made)]);
        made.then(|| self.handle(DryGoal { constructor: trace.constructor, unit: 0, real: LoadGoalRef::MISSING }))
    }
    fn goal_release(&mut self, goal: GoalHandle, _sim_world: &mut crate::World) {
        self.log(DryEvent::LogGoalRelease, &[self.goal_of(goal.index()).constructor as u32]);
    }
    fn active_group_new(&mut self, _player: Option<PlayerHandle>, _sim_world: &mut crate::World) -> GroupRef {
        self.groups.push(Vec::new());
        let t = self.groups.len() - 1;
        self.log(DryEvent::NewGroup, &[t as u32]);
        group_ref(t)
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
        let sort = formation.by_speed();
        // EEActiveGroup::Fill: the units the store's test takes, in the selection's order (the dry host sorts neither
        // the selection nor the group: the sort is logged)
        let from = &self.groups[tag(selection)];
        let taken = self.game.fill_members(self.inputs, from, i64::from(slot));
        self.groups[tag(group)] = taken.iter().map(|&k| from[k as usize]).collect();
        self.log(DryEvent::Fill, &[tag(group) as u32, tag(selection) as u32, sort as u32, slot as u32]);
        Self::log_ids(&mut self.log, &self.groups[tag(group)]);
        if let Formation::Attack { queued, .. } = formation {
            self.log(DryEvent::Queued, &[tag(group) as u32, u32::from(queued)]);
        }
        match formation.transfer(taken.is_empty()) {
            GroupTransfer::Keep => (),
            GroupTransfer::Pending => self.pending_push(player, group, sim_world),
            GroupTransfer::Release => {
                self.group_release(group, sim_world);
                return None;
            }
        }
        if let Formation::Resource { target, queued } = formation {
            self.log(DryEvent::Queued, &[tag(group) as u32, u32::from(queued)]);
            self.log(DryEvent::SpreadResource, &[tag(group) as u32, target]);
        }
        Some(group)
    }
    fn group_release(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.log(DryEvent::Release, &[tag(group) as u32]);
    }
    fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        self.log(DryEvent::Pending, &[self.game.pid(self.inputs, player), tag(group) as u32]);
    }
    fn group_keep_mobile(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.game.filter_members(self.inputs, &mut self.groups[tag(group)], None);
        self.log_group(DryEvent::KeepMobile, group);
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
            self.log(DryEvent::ResetPaths, &[tag(group) as u32]);
        }
        if !matches!(start, GroupStart::Publish(_)) {
            self.log(DryEvent::ClearGoal, &[tag(group) as u32]);
        }
        let goal = goal.record(self, sim_world);
        if let Some(goal) = goal {
            self.log(
                DryEvent::SetGoal,
                &[tag(group) as u32, self.goal_of(goal.index()).constructor as u32, u32::from(queued)],
            );
        }
        self.log(DryEvent::SetAction, &[tag(group) as u32, action as u32]);
        if let GroupStart::Publish(player) = start {
            self.pending_push(player, group, sim_world);
        }
        self.log(DryEvent::Plan, &[tag(group) as u32]);
    }
    fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        let count = self.groups[tag(group)].len();
        if count == 0 {
            return;
        }
        let index = self.random(0, count as i32 - 1);
        let units = &self.groups[tag(group)];
        let unit = usize::try_from(index).ok().and_then(|i| units.get(i).copied()).unwrap_or(EE_UNIT_ID_NONE);
        self.log(DryEvent::Acknowledge, &[self.game.pid(self.inputs, player), tag(group) as u32, index as u32, unit]);
    }
    fn map_height(&mut self, x: f32, y: f32, sim_world: &crate::World) -> Option<f32> {
        let h = self.game.map_height(x, y, sim_world)?;
        self.log(DryEvent::MapHeight, &[bits(x), bits(y), bits(h)]);
        Some(h)
    }
    fn group_keep_ground_attackers(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, DryEvent::KeepGround, crate::units::group::MemberFilter::GroundAttackers);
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
        self.log(
            DryEvent::SendCommand,
            &[tag(group) as u32, target, self.game.pid(self.inputs, player), command.effect(), queue as u32],
        );
    }
    fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::AcknowledgeUnit, &[self.game.pid(self.inputs, player), unit]);
    }
    fn patrol_leader(
        &mut self,
        member: OrderMember,
        nearest: bool,
        sim_world: &crate::World,
    ) -> Option<(u32, Option<u32>)> {
        let id = member.resolve(|group, index| self.groups[tag(group)].get(index).copied())?;
        let (unit, point) = self.game.patrol_leader(OrderMember::Unit(id), nearest, sim_world)?;
        if nearest {
            self.log(DryEvent::TownPoint, &[unit, u32::from(point.is_some()), point.unwrap_or(EE_UNIT_ID_NONE)]);
        }
        Some((unit, point))
    }
    fn patrol_add_unit_tile(
        &mut self,
        unit: u32,
        target: u32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        let (x, y) = self.game.tile(self.inputs, target);
        self.log(
            DryEvent::AddUnitTile,
            &[unit, target, self.game.pid(self.inputs, player), bits(x as f32), bits(y as f32)],
        );
    }
    fn unit_patrol_group(&mut self, unit: u32, sim_world: &crate::World) -> Option<crate::ids::PatrolGroupId> {
        let route = self.game.unit_patrol_group(unit, sim_world);
        self.log(DryEvent::Route, &[unit]);
        self.log_route(route);
        route
    }
    fn command_unit_type(&mut self, unit: u32, sim_world: &crate::World) -> Option<ClassId> {
        self.game.command_unit_type(unit, sim_world)
    }
    fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.log(DryEvent::SpreadTile, &[tag(group) as u32, x as u32, y as u32]);
    }
    fn unit_add_build_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::AddBuildTarget, &[unit, target]);
    }
    fn unit_order_repair(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::OrderRepair, &[unit, target]);
    }
    fn group_add_member(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::AddMember, &[tag(group) as u32, unit]);
    }
    fn group_keep_non_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, DryEvent::KeepNonCitizens, crate::units::group::MemberFilter::NonCitizens);
    }
    fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, _sim_world: &mut crate::World) {
        self.log(DryEvent::LonePatrol, &[self.game.pid(self.inputs, player), bits(x), bits(y)]);
    }
    fn patrol_target(
        &mut self,
        member: OrderMember,
        player: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> Option<PatrolTarget> {
        let unit = member.resolve(|group, index| self.groups[tag(group)].get(index).copied())?;
        let target = self.game.patrol_target(OrderMember::Unit(unit), player, sim_world)?;
        if let PatrolTarget::Goal(route) = &target {
            self.log(DryEvent::LogGoalRoute, &[unit]);
            self.log_route(*route);
        }
        Some(target)
    }
    fn patrol_insert_point_at(
        &mut self,
        at: PatrolInsert,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log(DryEvent::InsertPoint, &[at.unit, self.game.pid(self.inputs, player), bits(x), bits(y)]);
    }
    fn patrol_add_point(
        &mut self,
        route: Option<crate::ids::PatrolGroupId>,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log(DryEvent::AddPoint, &[]);
        self.log_route(route);
        self.words(&[self.game.pid(self.inputs, player), bits(x), bits(y)]);
    }
    fn goal_patrol_add_point(
        &mut self,
        goal: &GoalHandle,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log(
            DryEvent::LogGoalAddPoint,
            &[self.goal_of(goal.index()).constructor as u32, self.game.pid(self.inputs, player), bits(x), bits(y)],
        );
    }
    fn group_spread_around_unit(
        &mut self,
        group: GroupRef,
        target: u32,
        [x, y]: [i64; 2],
        _sim_world: &mut crate::World,
    ) {
        self.log(DryEvent::SpreadUnit, &[tag(group) as u32, target, x as u32, y as u32]);
    }
    fn unit_complex_id(&mut self, unit: u32, sim_world: &crate::World) -> u32 {
        let id = self.game.unit_complex_id(unit, sim_world);
        self.log(DryEvent::ComplexOf, &[unit, id]);
        id
    }
    fn path_to_point(
        &mut self,
        member: OrderMember,
        x: f32,
        y: f32,
        sim_world: &crate::World,
    ) -> Option<(f32, f32, f32)> {
        let first = member.resolve(|group, index| self.groups[tag(group)].get(index).copied())?;
        let (nx, ny, z) = self.game.path_to_point(OrderMember::Unit(first), x, y, sim_world)?;
        self.log(DryEvent::PathPoint, &[first, bits(x), bits(y), bits(nx), bits(ny), bits(z)]);
        Some((nx, ny, z))
    }
    fn group_keep_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, DryEvent::KeepCitizens, crate::units::group::MemberFilter::Citizens);
    }
    fn wall_plan(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        start: (f32, f32),
        end: (f32, f32),
        _sim_world: &mut crate::World,
    ) -> Vec<Option<UnitHandle>> {
        self.log(
            DryEvent::WallPlan,
            &[
                self.game.pid(self.inputs, player),
                technology.raw() as u32,
                bits(start.0),
                bits(start.1),
                bits(end.0),
                bits(end.1),
            ],
        );
        // the dry plan's pieces (never read: the dry build only logs)
        vec![None; 2]
    }
    fn wall_build(&mut self, group: GroupRef, _pieces: &[Option<UnitHandle>], _sim_world: &mut crate::World) {
        self.log(DryEvent::WallBuild, &[tag(group) as u32]);
        // The dry plan always yields two pieces. Preserve the historical end-of-plan trace.
        self.log(DryEvent::WallRelease, &[]);
    }
    fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.log(DryEvent::SpreadUnload, &[tag(group) as u32, x as u32, y as u32]);
    }
    fn unit_can_unload(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
        let r = self.game.unit_can_unload(unit, sim_world);
        self.log(DryEvent::CanUnload, &[unit, u32::from(r)]);
        r
    }
    fn choose_transport(
        &mut self,
        ids: &[u32],
        goal: Option<&GoalHandle>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        let unit = ids.iter().copied().find(|&id| self.unit_can_unload(id, sim_world))?;
        if let Some(goal) = goal {
            self.log(DryEvent::SetTransport, &[self.goal_of(goal.index()).constructor as u32, unit]);
        }
        Some(unit)
    }
    fn goal_can_unload(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> bool {
        self.log(DryEvent::CanUnloadThere, &[self.goal_of(goal.index()).constructor as u32]);
        true
    }
    fn building_technology(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        builder: super::host::BuildingRequest,
        sim_world: &mut crate::World,
    ) -> Option<(u32, ClassId, i32)> {
        use super::host::BuildingRequest;
        let unit = builder.first(|group| self.groups[tag(group)].first().copied())?;
        let choice = self.game.building_technology(player, technology, BuildingRequest::Preview(unit), sim_world);
        let pid = self.game.pid(self.inputs, player);
        self.log(
            DryEvent::TechClass,
            &[
                pid,
                technology.raw() as u32,
                u32::from(choice.is_some()),
                choice.map_or(u32::MAX, |(_, class, _)| class.raw().into()),
            ],
        );
        if let Some((_, known::unit::B_CAPITOL, n)) = choice {
            self.log(DryEvent::Capitols, &[pid, n as u32]);
        }
        let (_, class, capitols) = choice?;
        if matches!(builder, BuildingRequest::Group(_))
            && (BuildingRequest::blocked(class, capitols) || !self.can_produce(player, technology))
        {
            return None;
        }
        choice
    }
    fn can_place_on_tile(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        sim_world: &crate::World,
    ) -> bool {
        let r = self.game.can_place_on_tile(player, unit_type, [x, y], sim_world);
        self.log(
            DryEvent::CanPlace,
            &[self.game.pid(self.inputs, player), unit_type.raw() as u32, x as u32, y as u32, u32::from(r)],
        );
        true
    }
    fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, sim_world: &mut crate::World) {
        // a unit the dry host does not know (the dry building's complex unit): its two dry farms
        if self.game.resolved(self.inputs, unit) != EE_UNIT_ID_NONE {
            self.game.free_farms(unit, out, sim_world);
        } else {
            *out = DRY_FARMS.to_vec();
        }
        self.log(DryEvent::FreeFarms, &[unit]);
        Self::log_ids(&mut self.log, out);
    }
    fn sort_farms(&mut self, farms: &mut [u32], worker: u32, greater: bool, sim_world: &crate::World) -> (i64, i64) {
        let before = farms.to_vec();
        let (x, y) = self.game.sort_farms(farms, worker, greater, sim_world);
        self.log(DryEvent::SortFarms, &[x as u32, y as u32, u32::from(greater)]);
        Self::log_ids(&mut self.log, &before);
        self.words(farms);
        (x, y)
    }
    fn unit_add_farm_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::AddFarm, &[unit, target]);
    }
    fn unit_order_build(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::OrderBuild, &[unit, target]);
    }
    fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.log(DryEvent::StartAction, &[unit, action as u32]);
    }
    fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, sim_world: &crate::World) -> u32 {
        let farm = self.game.farm_route(unit, sites, sim_world);
        self.log(DryEvent::LoadFarm, &[unit, farm]);
        if farm != EE_UNIT_ID_NONE {
            self.log(DryEvent::DropSites, &[farm, u32::from(!sites.is_empty())]);
            Self::log_ids(&mut self.log, sites);
        }
        farm
    }
    fn can_take(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
        let r = self.game.can_take(target, unit, sim_world);
        self.log(DryEvent::CanTake, &[target, unit, u32::from(r)]);
        r
    }
    fn unit_drop_gathered(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::DropGathered, &[unit]);
    }
    fn work_farm(&mut self, farm: u32, unit: u32, queued: bool, _sim_world: &mut crate::World) {
        if queued {
            self.log(DryEvent::WorkFarm, &[farm, unit, 1]);
        } else {
            self.log(DryEvent::WorkFarm, &[farm, unit]);
        }
    }
    fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, _sim_world: &mut crate::World) {
        self.log(DryEvent::UnitSetGoal, &[unit, self.goal_of(goal.index()).constructor as u32]);
    }
    fn finish_pending_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        self.pending_push(player, group, sim_world);
        self.log(DryEvent::Finish, &[tag(group) as u32]);
    }
    fn calamity_of(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        sim_world: &crate::World,
    ) -> Option<(Option<crate::ids::CalamityClassHandle>, Option<crate::game_ids::EECalamityEnum>, bool)> {
        let c = self.game.calamity_of(player, technology, sim_world);
        let (kind, all) = c.map_or((None, false), |(_, kind, all)| (kind, all));
        self.log(
            DryEvent::CalamityOf,
            &[
                self.game.pid(self.inputs, player),
                technology.raw() as u32,
                u32::from(c.is_some()),
                crate::tech::calamity_class::kind_number(kind) as u32,
                u32::from(all),
            ],
        );
        c
    }
    fn cast_member(
        &mut self,
        player: Option<PlayerHandle>,
        request: CastRequest<super::host::OrderMember>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        let request = request.resolve(|group, index| self.groups[tag(group)].get(index).copied())?;
        Some((request.unit, request.allowed(self, player, sim_world)))
    }
    fn caster(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        unit: u32,
        check: CastCheck,
        sim_world: &crate::World,
    ) -> Option<Eligibility> {
        let result = self.game.caster(player, technology, unit, check, sim_world)?;
        self.log(
            DryEvent::Contains,
            &[
                self.game.pid(self.inputs, player),
                technology.raw() as u32,
                result.kind.map_or(u32::MAX, |kind| kind.raw().into()),
                u32::from(result.contains),
            ],
        );
        if let Some((p, c)) = result.power {
            self.log(DryEvent::Power, &[unit, p as u32]);
            self.log(DryEvent::Cost, &[c as u32]);
        }
        Some(result)
    }
    fn unit_player(&mut self, unit: u32, sim_world: &crate::World) -> Option<PlayerHandle> {
        let p = self.game.unit_player(unit, sim_world);
        self.log(DryEvent::UnitPlayer, &[unit, self.game.pid(self.inputs, p)]);
        p
    }
    fn group_split_calamity_casters(
        &mut self,
        group: GroupRef,
        class: Option<crate::ids::CalamityClassHandle>,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        target: u32,
        sim_world: &mut crate::World,
    ) {
        // the keep test on the objects (the units that cannot cast leave; the attack group they would form is not
        // made: logged)
        let units = &mut self.groups[tag(group)];
        let mut i = 0;
        while i < units.len() {
            let u = units[i];
            if self
                .game
                .caster(player, technology, u, CastCheck::Split(class), sim_world)
                .is_some_and(|status| status.allowed())
            {
                i += 1;
            } else {
                remove_first(units, u);
            }
        }
        self.log(DryEvent::Split, &[tag(group) as u32, technology.raw() as u32, target]);
        Self::log_ids(&mut self.log, &self.groups[tag(group)]);
    }
    fn goal_clone(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let g = self.goal_of(goal.index());
        let h = self.handle(g);
        self.log(DryEvent::Clone, &[g.constructor as u32]);
        Some(h)
    }
    fn group_remove_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::RemoveUnit, &[tag(group) as u32, unit]);
        let units = &mut self.groups[tag(group)];
        remove_first(units, self.game.resolved(self.inputs, unit));
    }
    fn unit_clear_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::ClearGoals, &[unit]);
    }
    fn player_selection(&mut self, player: Option<PlayerHandle>, _sim_world: &crate::World) -> GroupRef {
        self.log(DryEvent::PlayerSelection, &[self.game.pid(self.inputs, player)]);
        group_ref(0) // the sweep's selection
    }
    fn airport_selection(
        &mut self,
        selection: GroupRef,
        player: Option<PlayerHandle>,
        target: Option<crate::units::rally::AirportTarget>,
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<(crate::units::store::EeUnitRecord, bool)> {
        ids.clear();
        if !selection.is_missing() {
            self.group_ids(selection, ids, sim_world);
        }
        // The sweep owns selection order. Only the target is live.
        self.game.airport_selection(GroupRef::Missing, player, target, &mut Vec::new(), sim_world)
    }
    fn rally_attack(
        &mut self,
        target: u32,
        viewer: Option<PlayerHandle>,
        aircraft: Option<u32>,
        sim_world: &crate::World,
    ) -> bool {
        self.game.rally_attack(target, viewer, aircraft, sim_world)
    }
    fn unit_max_hit_points(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.game.unit_max_hit_points(unit, sim_world)
    }
    fn unit_garrison_capacity(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.game.unit_garrison_capacity(unit, sim_world)
    }
    fn unit_has_tile_node(&mut self, unit: u32, sim_world: &crate::World) -> bool {
        self.game.unit_has_tile_node(unit, sim_world)
    }
    fn next_rally_member(
        &mut self,
        units: &mut std::vec::IntoIter<u32>,
        building_type: Option<ClassId>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        self.game.next_rally_member(units, building_type, sim_world)
    }
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: RallySlot, _sim_world: &mut crate::World) {
        self.log(DryEvent::ClearQueue, &[unit, queue.record()]);
    }
    fn unit_clear_all_goal_queues(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::ClearAllQueues, &[unit]);
    }
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: RallySlot, _sim_world: &mut crate::World) {
        self.log(DryEvent::QueueGoal, &[unit, self.goal_of(goal.index()).constructor as u32, queue.record()]);
    }
    fn unit_queue_timer(&mut self, unit: u32, queue: RallySlot, ms: i32, _sim_world: &mut crate::World) {
        self.log(DryEvent::QueueTimer, &[unit, queue.record(), ms as u32]);
    }
    fn unit_goal_clone(&mut self, unit: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let kind = self.game.goal_state_kind(self.inputs, unit);
        let h = self.handle(DryGoal { constructor: DryConstructor::GoalState, unit: 0, real: LoadGoalRef::MISSING });
        self.log(DryEvent::LogGoalStateClone, &[unit, kind.map_or(0, |kind| kind as u32)]);
        Some(h)
    }
    fn garrison_rally_load(&mut self, garrison: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        // valid (the load goal is not made: a goal is a world change)
        let h = self.handle(DryGoal { constructor: DryConstructor::GarrisonLoad, unit: 0, real: LoadGoalRef::MISSING });
        self.log(DryEvent::GarrisonLoad, &[garrison]);
        Some(h)
    }
    fn object_record(&mut self, unit: u32, sim_world: &crate::World) -> Option<crate::units::store::EeUnitRecord> {
        self.game.object_record(unit, sim_world)
    }
    fn unit_air_traffic_type(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.game.unit_air_traffic_type(unit, sim_world)
    }
    fn unit_queue_clear(&mut self, unit: u32, queue: RallySlot, _sim_world: &mut crate::World) {
        self.log(DryEvent::QueueClear, &[unit, queue.record()]);
    }
    fn unit_clear_air_traffic(&mut self, unit: u32, sim_world: &mut crate::World) {
        let t = self.game.unit_air_traffic_type(unit, sim_world);
        self.log(DryEvent::ClearAirTraffic, &[unit, t as u32]);
    }
    fn unit_refresh_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::RefreshGoals, &[unit]);
    }
    fn unit_clear_build_targets(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::ClearBuildTargets, &[unit]);
    }
    fn unit_action_changed(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::LogActionChanged, &[unit]);
    }
    fn unit_halt(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::Halt, &[unit]);
    }
    fn unit_load_traits(&mut self, unit: u32, sim_world: &crate::World) -> LoadTraits {
        self.game.unit_load_traits(unit, sim_world)
    }
    fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
        let carrier = self.game.load_carrier(part, kind, sim_world);
        self.log(DryEvent::ComplexOf, &[part, carrier.as_ref().map_or(EE_UNIT_ID_NONE, |c| c.id)]);
        let mut carrier = carrier?;
        let real = carrier.goal;
        self.log(DryEvent::LoadGoal, &[carrier.id, kind as u32, u32::from(!real.is_missing())]);
        if !real.is_missing() {
            carrier.goal = LoadGoalRef::simulated(self.new_goal(DryGoal {
                constructor: DryConstructor::OldLoad,
                unit: carrier.id,
                real,
            }));
        }
        Some(carrier)
    }
    fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], _sim_world: &mut crate::World) {
        self.log(DryEvent::AddLoadUnits, &[self.load_goal(goal).constructor as u32]);
        Self::log_ids(&mut self.log, units);
    }
    fn load_goal_new(
        &mut self,
        kind: EEUnitGoalKind,
        carrier: u32,
        units: &[u32],
        flag: bool,
        _sim_world: &mut crate::World,
    ) -> LoadGoalRef {
        self.log(DryEvent::NewLoad, &[kind as u32, carrier, u32::from(flag)]);
        Self::log_ids(&mut self.log, units);
        LoadGoalRef::simulated(self.new_goal(DryGoal {
            constructor: DryConstructor::NewLoad,
            unit: carrier,
            real: LoadGoalRef::MISSING,
        }))
    }
    fn load_goal_fields(&mut self, goal: LoadGoalRef, sim_world: &crate::World) -> (bool, i32, i32) {
        // a load goal the dry host made is valid for an even carrier id and its tile is the carrier's
        let g = self.load_goal(goal);
        let (valid, x, y) = if g.real.is_missing() {
            let (x, y) = self.game.tile(self.inputs, g.unit);
            (g.unit & 1 == 0, x as i32, y as i32)
        } else {
            self.game.load_goal_fields(g.real, sim_world)
        };
        self.log(DryEvent::LoadFields, &[g.constructor as u32, u32::from(valid), x as u32, y as u32]);
        (valid, x, y)
    }
    fn load_goal_clone(&mut self, goal: LoadGoalRef, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let g = self.load_goal(goal);
        let h = self.handle(g);
        self.log(DryEvent::Clone, &[g.constructor as u32]);
        Some(h)
    }
    fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, _sim_world: &mut crate::World) {
        self.log(DryEvent::UnitSetGoal, &[unit, self.load_goal(goal).constructor as u32]);
    }
    fn order_warning(
        &mut self,
        player: Option<PlayerHandle>,
        [x, y]: [i64; 2],
        warning: OrderWarning,
        _sim_world: &mut crate::World,
    ) {
        let pid = self.game.pid(self.inputs, player);
        match warning {
            OrderWarning::Unload => self.log(DryEvent::UnloadWarning, &[pid, x as u32, y as u32]),
            OrderWarning::Garrison => self.log(DryEvent::Event, &[pid, x as u32, y as u32, warning.message() as u32]),
        }
    }
    fn group_add_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(DryEvent::AddUnit, &[tag(group) as u32, unit]);
        let units = &mut self.groups[tag(group)];
        units.push(self.game.resolved(self.inputs, unit));
    }
    fn transport_filter(
        &mut self,
        transport: u32,
        units: &mut Vec<u32>,
        rejected: &mut Vec<u32>,
        sim_world: &crate::World,
    ) {
        let first = rejected.len();
        self.game.transport_filter(transport, units, rejected, sim_world);
        self.log(DryEvent::Filter, &[transport]);
        Self::log_ids(&mut self.log, units);
        Self::log_ids(&mut self.log, &rejected[first..]);
    }
    fn unit_queue_research(&mut self, unit: u32, technology: TechnologyId, front: bool, _sim_world: &mut crate::World) {
        self.log(DryEvent::QueueResearch, &[unit, technology.raw() as u32, u32::from(front)]);
    }
    fn hack_placement(
        &mut self,
        sender: Option<PlayerHandle>,
        request: hack::Request,
        sim_world: &crate::World,
    ) -> (Option<ClassId>, Option<hack::Placement>) {
        self.game.hack_placement(sender, request, sim_world)
    }
    fn hack_create_unit(
        &mut self,
        unit_type: ClassId,
        x: f32,
        y: f32,
        player: PlayerId,
        _sim_world: &mut crate::World,
    ) {
        self.log(DryEvent::HackUnit, &[unit_type.raw().into(), bits(x), bits(y), player.raw().into()]);
    }
}

impl<G: SweepReads> crate::units::host::ConstructionHost for DryHost<'_, G> {
    fn make_building(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        _sim_world: &mut crate::World,
    ) -> u32 {
        self.log(
            DryEvent::MakeBuilding,
            &[self.game.pid(self.inputs, player), unit_type.raw() as u32, x as u32, y as u32],
        );
        DRY_BUILDING
    }
    fn hack_create_building(
        &mut self,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        player: PlayerId,
        _sim_world: &mut crate::World,
    ) {
        self.log(DryEvent::HackBuilding, &[unit_type.raw().into(), x as u32, y as u32, player.raw().into()]);
    }
}

#[cfg(test)]
#[path = "dry_tests.rs"]
mod tests;
