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
use ee_data::known;

/// USGC output fields. Constructor numbers are recorded for comparisons only.
pub(super) struct GoalTrace {
    pub tag: u32,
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
    let base = |tag, _kind: u8, first| GoalTrace {
        tag,
        #[cfg(test)]
        kind: _kind,
        first,
        second: false,
        units: [EE_UNIT_ID_NONE; 2],
        point: [0.; 3],
        route: None,
    };
    match spec {
        Explore { b1c } => base(1, 10, b1c),
        AttackGround { point, b1c } => GoalTrace { point, ..base(2, 3, b1c) },
        AttackUnit { attacker, target, b1c, convert } => {
            GoalTrace { units: [attacker, target], second: convert, ..base(3, 2, b1c) }
        }
        Gather { resource, dropoff, b1c } => GoalTrace { units: [resource, dropoff], ..base(4, 6, b1c) },
        Heal { target, b1c } => GoalTrace { units: [target, EE_UNIT_ID_NONE], ..base(5, 15, b1c) },
        Patrol { b1c } => base(6, 9, b1c),
        PatrolRoute { route, target, b1c } => GoalTrace { route, units: [target, EE_UNIT_ID_NONE], ..base(7, 9, b1c) },
        Location { point, forced, rotating, .. } => GoalTrace { point, second: rotating, ..base(8, 1, forced) },
        Unload { first, tile: [x, y], b1c } => {
            GoalTrace { units: [first, EE_UNIT_ID_NONE], point: [x, y, 0.], ..base(9, 8, b1c) }
        }
        Move { point: [x, y], b1c } => GoalTrace { point: [x, y, 0.], ..base(if b1c { 11 } else { 10 }, 1, false) },
        Cast { caster, target, b1c, .. } => GoalTrace { units: [caster, target], ..base(12, 11, b1c) },
        Build { target, b1c } => GoalTrace { units: [target, EE_UNIT_ID_NONE], ..base(13, 4, b1c) },
    }
}

// the log's events (the words after each code are its values)
const NEW_GROUP: u32 = 1; // tag
const FILL: u32 = 2; // tag, selection tag, sort, slot, the count, the ids
const RELEASE: u32 = 3; // tag
const PENDING: u32 = 4; // player id, tag
const KEEP_MOBILE: u32 = 5; // tag, the count, the ids kept
const KEEP_GROUND: u32 = 6; // tag, the count, the ids kept
const CLEAR_GOAL: u32 = 7; // tag
const LOG_GOAL_NEW: u32 = 8; // ctor, unit a, unit b, the point's three bits, flag a, flag b, the route (2 words), made
const LOG_GOAL_RELEASE: u32 = 9; // ctor
const SET_GOAL: u32 = 10; // tag, ctor, queued
const SET_ACTION: u32 = 11; // tag, action
const PLAN: u32 = 12; // tag
const RANDOM: u32 = 13; // low, high, the answer
const ACKNOWLEDGE: u32 = 14; // player id, tag, index, the unit at it
const MAP_HEIGHT: u32 = 15; // x, y, the height (bits)
const SEND_COMMAND: u32 = 16; // tag, target, player id, command, queue
const ACKNOWLEDGE_UNIT: u32 = 17; // player id, unit
const TOWN_POINT: u32 = 18; // unit, found, the point
const ADD_UNIT_TILE: u32 = 19; // unit, target, player id, the target's tile x, y
const ROUTE: u32 = 20; // unit, the route (2 words)
                       // 21: a unit's type (never logged)
const QUEUED: u32 = 22; // tag, queued
const SPREAD_RESOURCE: u32 = 23; // tag, target
const SPREAD_TILE: u32 = 24; // tag, x, y
const ADD_BUILD_TARGET: u32 = 25; // unit, target
const ORDER_REPAIR: u32 = 26; // unit, target
const ADD_MEMBER: u32 = 27; // tag, unit
const KEEP_NON_CITIZENS: u32 = 28; // tag, the count, the ids kept
const LONE_PATROL: u32 = 29; // player id, x, y
const INSERT_POINT: u32 = 30; // unit, player id, x, y
const LOG_GOAL_ROUTE: u32 = 31; // unit, the route (2 words)
const ADD_POINT: u32 = 32; // the route (2 words), player id, x, y
const LOG_GOAL_ADD_POINT: u32 = 33; // ctor, player id, x, y
const SPREAD_UNIT: u32 = 34; // tag, target, x, y
const COMPLEX_OF: u32 = 35; // unit, its complex unit
const PATH_POINT: u32 = 36; // unit, x, y in, x, y out, the height (bits)
const RESET_PATHS: u32 = 37; // tag
const KEEP_CITIZENS: u32 = 38; // tag, the count, the ids kept
const WALL_PLAN: u32 = 39; // player id, technology, the start's and end's bits (the dry plan makes 2 pieces)
const WALL_BUILD: u32 = 40; // tag
const WALL_RELEASE: u32 = 41; // -
const SPREAD_UNLOAD: u32 = 42; // tag, x, y
const CAN_UNLOAD: u32 = 43; // unit, the answer
const SET_TRANSPORT: u32 = 44; // ctor, unit
const CAN_UNLOAD_THERE: u32 = 45; // ctor (the dry answer: yes)
const UNLOAD_WARNING: u32 = 46; // player id, x, y
const TECH_CLASS: u32 = 47; // player id, technology, found, the class
const CAPITOLS: u32 = 48; // player id, the count
const CAN_PRODUCE: u32 = 49; // player id, technology (the dry answer: yes, not asked)
const CAN_PLACE: u32 = 50; // player id, unit type, x, y, the real answer (the dry answer: yes)
const MAKE_BUILDING: u32 = 51; // player id, unit type, x, y (the dry building: DRY_BUILDING)
const FREE_FARMS: u32 = 52; // unit, the count, the ids (a unit the dry host does not know: two dry farms)
const SORT_FARMS: u32 = 53; // x, y, greater, the count, the ids before, the ids after
const ADD_FARM: u32 = 54; // unit, target
const ORDER_BUILD: u32 = 55; // unit, target
const START_ACTION: u32 = 56; // unit, action
const LOAD_FARM: u32 = 57; // unit, the farm
const DROP_SITES: u32 = 58; // farm, found, the count, the ids
const CAN_TAKE: u32 = 59; // target, unit, the answer
const DROP_GATHERED: u32 = 60; // unit
const WORK_FARM: u32 = 61; // farm, unit
const UNIT_SET_GOAL: u32 = 62; // unit, ctor
const FINISH: u32 = 63; // tag
const CALAMITY_OF: u32 = 64; // player id, technology, found, class enum, cast by all
const CAN_CAST: u32 = 65; // unit, x, y, target (the dry answer: 0, it can; not asked)
const CONTAINS: u32 = 66; // player id, technology, unit type, the answer
const POWER: u32 = 67; // unit, its power
const COST: u32 = 68; // the cost
const UNIT_PLAYER: u32 = 69; // unit, its player's id
const SPLIT: u32 = 70; // tag, technology, target, the count, the ids kept
const CLONE: u32 = 71; // ctor
const REMOVE_UNIT: u32 = 72; // tag, unit
const CLEAR_GOALS: u32 = 73; // unit
const PLAYER_SELECTION: u32 = 74; // player id
const CLEAR_QUEUE: u32 = 75; // unit, queue
const CLEAR_ALL_QUEUES: u32 = 76; // unit
const QUEUE_GOAL: u32 = 77; // unit, ctor, queue
const QUEUE_TIMER: u32 = 78; // unit, queue, ms
const LOG_GOAL_STATE_CLONE: u32 = 79; // unit, its goal's kind
const GARRISON_LOAD: u32 = 80; // garrison (the dry answer: valid)
const QUEUE_CLEAR: u32 = 81; // unit, queue
const CLEAR_AIR_TRAFFIC: u32 = 82; // unit, its air traffic type
const REFRESH_GOALS: u32 = 83; // unit
const CLEAR_BUILD_TARGETS: u32 = 84; // unit
const LOG_ACTION_CHANGED: u32 = 85; // unit
const HALT: u32 = 86; // unit
const LOAD_GOAL: u32 = 87; // unit, kind, found
const ADD_LOAD_UNITS: u32 = 88; // ctor, the count, the ids
const NEW_LOAD: u32 = 89; // kind, carrier, flag, the count, the ids
const LOAD_FIELDS: u32 = 90; // ctor, valid, the tile x, y
const EVENT: u32 = 91; // player id, x, y, code
const ADD_UNIT: u32 = 92; // tag, unit
const FILTER: u32 = 93; // transport, the count kept, the ids, the count rejected, the ids
const QUEUE_RESEARCH: u32 = 94; // unit, technology, front
const HACK_UNIT: u32 = 95; // unit type, x, y (bits), player id
const HACK_BUILDING: u32 = 96; // unit type, x, y, player id

/// The dry goals made without a goal spec: a unit's active goal's clone, the garrison's load goal; a carrier's load
/// goal (the real one, read through) and a load goal the dry host made.
const CTOR_GOAL_STATE: u32 = 0x101;
const CTOR_GARRISON_LOAD: u32 = 0x102;
const CTOR_OLD_LOAD: u32 = 0x103;
const CTOR_NEW_LOAD: u32 = 0x104;
/// The dry building (`EEMakeBuilding` makes none) and the two dry farms (ids no unit has).
const DRY_BUILDING: u32 = 0x7e00_0002;
const DRY_FARMS: [u32; 2] = [0x7e00_0004, 0x7e00_0003];

#[derive(Clone, Copy)]
struct DryGoal {
    ctor: u32,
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
            tile: unit.map_or((0, 0), |u| (i64::from(u.rts.tile_x), i64::from(u.rts.tile_y))),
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
        self.log(&[CAN_PRODUCE, self.game.pid(self.inputs, player), technology.raw() as u32]);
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
        self.log(&[RANDOM, low as u32, high as u32, answer as u32]);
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
            |unit, complex| self.log(&[COMPLEX_OF, unit, complex]),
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

    fn log(&mut self, words: &[u32]) {
        self.log.extend_from_slice(words);
    }

    fn log_ids(log: &mut Vec<u32>, ids: &[u32]) {
        log.push(ids.len() as u32);
        log.extend_from_slice(ids);
    }

    fn log_route(&mut self, route: Option<crate::ids::PatrolGroupId>) {
        self.log(&self.game.route_words(self.inputs, route));
    }

    fn log_group(&mut self, code: u32, group: GroupRef) {
        self.log(&[code, tag(group) as u32]);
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

    fn keep(&mut self, group: GroupRef, code: u32, filter: crate::units::group::MemberFilter) {
        self.mismatches += self.game.filter_members(self.inputs, &mut self.groups[tag(group)], Some(filter));
        self.log_group(code, group);
    }
}

impl<G: SweepReads> crate::units::commands::CastChecks for DryHost<'_, G> {
    type Player = Option<PlayerHandle>;
    fn target_matches(&mut self, request: CastRequest) -> bool {
        let unit = request.unit;
        let [x, y] = request.tile;
        // The dry sweep records the attempted cast without emitting a CCAS record.
        self.log(&[CAN_CAST, unit, x as u32, y as u32, request.target]);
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
        self.log(&[
            LOG_GOAL_NEW,
            trace.tag,
            trace.units[0],
            trace.units[1],
            x,
            y,
            z,
            u32::from(trace.first),
            u32::from(trace.second),
        ]);
        match *spec {
            Location { facing, group_movement, .. } => self.log(&[bits(facing), u32::from(group_movement)]),
            Cast { tile: [x, y], technology, .. } => self.log(&[x as u32, y as u32, technology.raw() as u32]),
            _ => {}
        }
        self.log_route(trace.route);
        self.log(&[u32::from(made)]);
        made.then(|| self.handle(DryGoal { ctor: trace.tag, unit: 0, real: LoadGoalRef::MISSING }))
    }
    fn goal_release(&mut self, goal: GoalHandle, _sim_world: &mut crate::World) {
        self.log(&[LOG_GOAL_RELEASE, self.goal_of(goal.index()).ctor]);
    }
    fn active_group_new(&mut self, _player: Option<PlayerHandle>, _sim_world: &mut crate::World) -> GroupRef {
        self.groups.push(Vec::new());
        let t = self.groups.len() - 1;
        self.log(&[NEW_GROUP, t as u32]);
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
        self.log(&[FILL, tag(group) as u32, tag(selection) as u32, sort as u32, slot as u32]);
        Self::log_ids(&mut self.log, &self.groups[tag(group)]);
        if let Formation::Attack { queued, .. } = formation {
            self.log(&[QUEUED, tag(group) as u32, u32::from(queued)]);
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
            self.log(&[QUEUED, tag(group) as u32, u32::from(queued)]);
            self.log(&[SPREAD_RESOURCE, tag(group) as u32, target]);
        }
        Some(group)
    }
    fn group_release(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.log(&[RELEASE, tag(group) as u32]);
    }
    fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        self.log(&[PENDING, self.game.pid(self.inputs, player), tag(group) as u32]);
    }
    fn group_keep_mobile(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.game.filter_members(self.inputs, &mut self.groups[tag(group)], None);
        self.log_group(KEEP_MOBILE, group);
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
            self.log(&[RESET_PATHS, tag(group) as u32]);
        }
        if !matches!(start, GroupStart::Publish(_)) {
            self.log(&[CLEAR_GOAL, tag(group) as u32]);
        }
        let goal = goal.record(self, sim_world);
        if let Some(goal) = goal {
            self.log(&[SET_GOAL, tag(group) as u32, self.goal_of(goal.index()).ctor, u32::from(queued)]);
        }
        self.log(&[SET_ACTION, tag(group) as u32, action as u32]);
        if let GroupStart::Publish(player) = start {
            self.pending_push(player, group, sim_world);
        }
        self.log(&[PLAN, tag(group) as u32]);
    }
    fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        let count = self.groups[tag(group)].len();
        if count == 0 {
            return;
        }
        let index = self.random(0, count as i32 - 1);
        let units = &self.groups[tag(group)];
        let unit = usize::try_from(index).ok().and_then(|i| units.get(i).copied()).unwrap_or(EE_UNIT_ID_NONE);
        self.log(&[ACKNOWLEDGE, self.game.pid(self.inputs, player), tag(group) as u32, index as u32, unit]);
    }
    fn map_height(&mut self, x: f32, y: f32, sim_world: &crate::World) -> Option<f32> {
        let h = self.game.map_height(x, y, sim_world)?;
        self.log(&[MAP_HEIGHT, bits(x), bits(y), bits(h)]);
        Some(h)
    }
    fn group_keep_ground_attackers(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, KEEP_GROUND, crate::units::group::MemberFilter::GroundAttackers);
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
        self.log(&[
            SEND_COMMAND,
            tag(group) as u32,
            target,
            self.game.pid(self.inputs, player),
            command.effect(),
            queue as u32,
        ]);
    }
    fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[ACKNOWLEDGE_UNIT, self.game.pid(self.inputs, player), unit]);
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
            self.log(&[TOWN_POINT, unit, u32::from(point.is_some()), point.unwrap_or(EE_UNIT_ID_NONE)]);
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
        self.log(&[ADD_UNIT_TILE, unit, target, self.game.pid(self.inputs, player), bits(x as f32), bits(y as f32)]);
    }
    fn unit_patrol_group(&mut self, unit: u32, sim_world: &crate::World) -> Option<crate::ids::PatrolGroupId> {
        let route = self.game.unit_patrol_group(unit, sim_world);
        self.log(&[ROUTE, unit]);
        self.log_route(route);
        route
    }
    fn command_unit_type(&mut self, unit: u32, sim_world: &crate::World) -> Option<ClassId> {
        self.game.command_unit_type(unit, sim_world)
    }
    fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.log(&[SPREAD_TILE, tag(group) as u32, x as u32, y as u32]);
    }
    fn unit_add_build_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(&[ADD_BUILD_TARGET, unit, target]);
    }
    fn unit_order_repair(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(&[ORDER_REPAIR, unit, target]);
    }
    fn group_add_member(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[ADD_MEMBER, tag(group) as u32, unit]);
    }
    fn group_keep_non_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, KEEP_NON_CITIZENS, crate::units::group::MemberFilter::NonCitizens);
    }
    fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, _sim_world: &mut crate::World) {
        self.log(&[LONE_PATROL, self.game.pid(self.inputs, player), bits(x), bits(y)]);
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
            self.log(&[LOG_GOAL_ROUTE, unit]);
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
        self.log(&[INSERT_POINT, at.unit, self.game.pid(self.inputs, player), bits(x), bits(y)]);
    }
    fn patrol_add_point(
        &mut self,
        route: Option<crate::ids::PatrolGroupId>,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log(&[ADD_POINT]);
        self.log_route(route);
        self.log(&[self.game.pid(self.inputs, player), bits(x), bits(y)]);
    }
    fn goal_patrol_add_point(
        &mut self,
        goal: &GoalHandle,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log(&[
            LOG_GOAL_ADD_POINT,
            self.goal_of(goal.index()).ctor,
            self.game.pid(self.inputs, player),
            bits(x),
            bits(y),
        ]);
    }
    fn group_spread_around_unit(
        &mut self,
        group: GroupRef,
        target: u32,
        [x, y]: [i64; 2],
        _sim_world: &mut crate::World,
    ) {
        self.log(&[SPREAD_UNIT, tag(group) as u32, target, x as u32, y as u32]);
    }
    fn unit_complex_id(&mut self, unit: u32, sim_world: &crate::World) -> u32 {
        let id = self.game.unit_complex_id(unit, sim_world);
        self.log(&[COMPLEX_OF, unit, id]);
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
        self.log(&[PATH_POINT, first, bits(x), bits(y), bits(nx), bits(ny), bits(z)]);
        Some((nx, ny, z))
    }
    fn group_keep_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.keep(group, KEEP_CITIZENS, crate::units::group::MemberFilter::Citizens);
    }
    fn wall_plan(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        start: (f32, f32),
        end: (f32, f32),
        _sim_world: &mut crate::World,
    ) -> Vec<Option<UnitHandle>> {
        self.log(&[
            WALL_PLAN,
            self.game.pid(self.inputs, player),
            technology.raw() as u32,
            bits(start.0),
            bits(start.1),
            bits(end.0),
            bits(end.1),
        ]);
        // the dry plan's pieces (never read: the dry build only logs)
        vec![None; 2]
    }
    fn wall_build(&mut self, group: GroupRef, _pieces: &[Option<UnitHandle>], _sim_world: &mut crate::World) {
        self.log(&[WALL_BUILD, tag(group) as u32]);
        // The dry plan always yields two pieces. Preserve the historical end-of-plan trace.
        self.log(&[WALL_RELEASE]);
    }
    fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.log(&[SPREAD_UNLOAD, tag(group) as u32, x as u32, y as u32]);
    }
    fn unit_can_unload(&mut self, unit: u32, sim_world: &mut crate::World) -> bool {
        let r = self.game.unit_can_unload(unit, sim_world);
        self.log(&[CAN_UNLOAD, unit, u32::from(r)]);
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
            self.log(&[SET_TRANSPORT, self.goal_of(goal.index()).ctor, unit]);
        }
        Some(unit)
    }
    fn goal_can_unload(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> bool {
        self.log(&[CAN_UNLOAD_THERE, self.goal_of(goal.index()).ctor]);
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
        self.log(&[
            TECH_CLASS,
            pid,
            technology.raw() as u32,
            u32::from(choice.is_some()),
            choice.map_or(u32::MAX, |(_, class, _)| class.raw().into()),
        ]);
        if let Some((_, known::unit::B_CAPITOL, n)) = choice {
            self.log(&[CAPITOLS, pid, n as u32]);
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
        self.log(&[
            CAN_PLACE,
            self.game.pid(self.inputs, player),
            unit_type.raw() as u32,
            x as u32,
            y as u32,
            u32::from(r),
        ]);
        true
    }
    fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, sim_world: &mut crate::World) {
        // a unit the dry host does not know (the dry building's complex unit): its two dry farms
        if self.game.resolved(self.inputs, unit) != EE_UNIT_ID_NONE {
            self.game.free_farms(unit, out, sim_world);
        } else {
            *out = DRY_FARMS.to_vec();
        }
        self.log(&[FREE_FARMS, unit]);
        Self::log_ids(&mut self.log, out);
    }
    fn sort_farms(&mut self, farms: &mut [u32], worker: u32, greater: bool, sim_world: &crate::World) -> (i64, i64) {
        let before = farms.to_vec();
        let (x, y) = self.game.sort_farms(farms, worker, greater, sim_world);
        self.log(&[SORT_FARMS, x as u32, y as u32, u32::from(greater)]);
        Self::log_ids(&mut self.log, &before);
        self.log(farms);
        (x, y)
    }
    fn unit_add_farm_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(&[ADD_FARM, unit, target]);
    }
    fn unit_order_build(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.log(&[ORDER_BUILD, unit, target]);
    }
    fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.log(&[START_ACTION, unit, action as u32]);
    }
    fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, sim_world: &crate::World) -> u32 {
        let farm = self.game.farm_route(unit, sites, sim_world);
        self.log(&[LOAD_FARM, unit, farm]);
        if farm != EE_UNIT_ID_NONE {
            self.log(&[DROP_SITES, farm, u32::from(!sites.is_empty())]);
            Self::log_ids(&mut self.log, sites);
        }
        farm
    }
    fn can_take(&mut self, target: u32, unit: u32, sim_world: &crate::World) -> bool {
        let r = self.game.can_take(target, unit, sim_world);
        self.log(&[CAN_TAKE, target, unit, u32::from(r)]);
        r
    }
    fn unit_drop_gathered(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[DROP_GATHERED, unit]);
    }
    fn work_farm(&mut self, farm: u32, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[WORK_FARM, farm, unit]);
    }
    fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, _sim_world: &mut crate::World) {
        self.log(&[UNIT_SET_GOAL, unit, self.goal_of(goal.index()).ctor]);
    }
    fn finish_pending_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        self.pending_push(player, group, sim_world);
        self.log(&[FINISH, tag(group) as u32]);
    }
    fn calamity_of(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        sim_world: &crate::World,
    ) -> Option<(Option<crate::ids::CalamityClassHandle>, Option<crate::game_ids::EECalamityEnum>, bool)> {
        let c = self.game.calamity_of(player, technology, sim_world);
        let (kind, all) = c.map_or((None, false), |(_, kind, all)| (kind, all));
        self.log(&[
            CALAMITY_OF,
            self.game.pid(self.inputs, player),
            technology.raw() as u32,
            u32::from(c.is_some()),
            crate::tech::calamity_class::kind_number(kind) as u32,
            u32::from(all),
        ]);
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
        self.log(&[
            CONTAINS,
            self.game.pid(self.inputs, player),
            technology.raw() as u32,
            result.kind.map_or(u32::MAX, |kind| kind.raw().into()),
            u32::from(result.contains),
        ]);
        if let Some((p, c)) = result.power {
            self.log(&[POWER, unit, p as u32]);
            self.log(&[COST, c as u32]);
        }
        Some(result)
    }
    fn unit_player(&mut self, unit: u32, sim_world: &crate::World) -> Option<PlayerHandle> {
        let p = self.game.unit_player(unit, sim_world);
        self.log(&[UNIT_PLAYER, unit, self.game.pid(self.inputs, p)]);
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
        self.log(&[SPLIT, tag(group) as u32, technology.raw() as u32, target]);
        Self::log_ids(&mut self.log, &self.groups[tag(group)]);
    }
    fn goal_clone(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let g = self.goal_of(goal.index());
        let h = self.handle(g);
        self.log(&[CLONE, g.ctor]);
        Some(h)
    }
    fn group_remove_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[REMOVE_UNIT, tag(group) as u32, unit]);
        let units = &mut self.groups[tag(group)];
        remove_first(units, self.game.resolved(self.inputs, unit));
    }
    fn unit_clear_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[CLEAR_GOALS, unit]);
    }
    fn player_selection(&mut self, player: Option<PlayerHandle>, _sim_world: &crate::World) -> GroupRef {
        self.log(&[PLAYER_SELECTION, self.game.pid(self.inputs, player)]);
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
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: i64, _sim_world: &mut crate::World) {
        self.log(&[CLEAR_QUEUE, unit, queue as u32]);
    }
    fn unit_clear_all_goal_queues(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[CLEAR_ALL_QUEUES, unit]);
    }
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: i64, _sim_world: &mut crate::World) {
        self.log(&[QUEUE_GOAL, unit, self.goal_of(goal.index()).ctor, queue as u32]);
    }
    fn unit_queue_timer(&mut self, unit: u32, queue: i64, ms: i64, _sim_world: &mut crate::World) {
        self.log(&[QUEUE_TIMER, unit, queue as u32, ms as u32]);
    }
    fn unit_goal_clone(&mut self, unit: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let kind = self.game.goal_state_kind(self.inputs, unit);
        let h = self.handle(DryGoal { ctor: CTOR_GOAL_STATE, unit: 0, real: LoadGoalRef::MISSING });
        self.log(&[LOG_GOAL_STATE_CLONE, unit, kind.map_or(0, |kind| kind as u32)]);
        Some(h)
    }
    fn garrison_rally_load(&mut self, garrison: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        // valid (the load goal is not made: a goal is a world change)
        let h = self.handle(DryGoal { ctor: CTOR_GARRISON_LOAD, unit: 0, real: LoadGoalRef::MISSING });
        self.log(&[GARRISON_LOAD, garrison]);
        Some(h)
    }
    fn object_record(&mut self, unit: u32, sim_world: &crate::World) -> Option<crate::units::store::EeUnitRecord> {
        self.game.object_record(unit, sim_world)
    }
    fn unit_air_traffic_type(&mut self, unit: u32, sim_world: &crate::World) -> i32 {
        self.game.unit_air_traffic_type(unit, sim_world)
    }
    fn unit_queue_clear(&mut self, unit: u32, queue: i64, _sim_world: &mut crate::World) {
        self.log(&[QUEUE_CLEAR, unit, queue as u32]);
    }
    fn unit_clear_air_traffic(&mut self, unit: u32, sim_world: &mut crate::World) {
        let t = self.game.unit_air_traffic_type(unit, sim_world);
        self.log(&[CLEAR_AIR_TRAFFIC, unit, t as u32]);
    }
    fn unit_refresh_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[REFRESH_GOALS, unit]);
    }
    fn unit_clear_build_targets(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[CLEAR_BUILD_TARGETS, unit]);
    }
    fn unit_action_changed(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[LOG_ACTION_CHANGED, unit]);
    }
    fn unit_halt(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[HALT, unit]);
    }
    fn unit_load_traits(&mut self, unit: u32, sim_world: &crate::World) -> LoadTraits {
        self.game.unit_load_traits(unit, sim_world)
    }
    fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
        let carrier = self.game.load_carrier(part, kind, sim_world);
        self.log(&[COMPLEX_OF, part, carrier.as_ref().map_or(EE_UNIT_ID_NONE, |c| c.id)]);
        let mut carrier = carrier?;
        let real = carrier.goal;
        self.log(&[LOAD_GOAL, carrier.id, kind as u32, u32::from(!real.is_missing())]);
        if !real.is_missing() {
            carrier.goal =
                LoadGoalRef::simulated(self.new_goal(DryGoal { ctor: CTOR_OLD_LOAD, unit: carrier.id, real }));
        }
        Some(carrier)
    }
    fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], _sim_world: &mut crate::World) {
        self.log(&[ADD_LOAD_UNITS, self.load_goal(goal).ctor]);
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
        self.log(&[NEW_LOAD, kind as u32, carrier, u32::from(flag)]);
        Self::log_ids(&mut self.log, units);
        LoadGoalRef::simulated(self.new_goal(DryGoal {
            ctor: CTOR_NEW_LOAD,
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
        self.log(&[LOAD_FIELDS, g.ctor, u32::from(valid), x as u32, y as u32]);
        (valid, x, y)
    }
    fn load_goal_clone(&mut self, goal: LoadGoalRef, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let g = self.load_goal(goal);
        let h = self.handle(g);
        self.log(&[CLONE, g.ctor]);
        Some(h)
    }
    fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, _sim_world: &mut crate::World) {
        self.log(&[UNIT_SET_GOAL, unit, self.load_goal(goal).ctor]);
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
            OrderWarning::Unload => self.log(&[UNLOAD_WARNING, pid, x as u32, y as u32]),
            OrderWarning::Garrison => self.log(&[EVENT, pid, x as u32, y as u32, warning.message() as u32]),
        }
    }
    fn group_add_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.log(&[ADD_UNIT, tag(group) as u32, unit]);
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
        self.log(&[FILTER, transport]);
        Self::log_ids(&mut self.log, units);
        Self::log_ids(&mut self.log, &rejected[first..]);
    }
    fn unit_queue_research(&mut self, unit: u32, technology: TechnologyId, front: bool, _sim_world: &mut crate::World) {
        self.log(&[QUEUE_RESEARCH, unit, technology.raw() as u32, u32::from(front)]);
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
        self.log(&[HACK_UNIT, unit_type.raw().into(), bits(x), bits(y), player.raw().into()]);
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
        self.log(&[MAKE_BUILDING, self.game.pid(self.inputs, player), unit_type.raw() as u32, x as u32, y as u32]);
        DRY_BUILDING
    }
    fn hack_create_building(
        &mut self,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        player: PlayerId,
        _sim_world: &mut crate::World,
    ) {
        self.log(&[HACK_BUILDING, unit_type.raw().into(), x as u32, y as u32, player.raw().into()]);
    }
}

#[cfg(test)]
#[path = "dry_tests.rs"]
mod tests;
