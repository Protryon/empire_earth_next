//! The airports' and rally points' orders (RUST_PLAN R5b.4, the game messages lane, round 1):
//! `EEMSetAirportCommand::Execute`, `EEMSetRallyGoal::Execute`, `EEMClearAirportCommands::Execute` and
//! `EEMStopActiveGroup::Execute` over the store and host calls
//! (`src/Empire Earth/Units/EEUnitHost.cpp`). The C++ `Execute` hands the sender, its selection (the airport order)
//! or the building's id (the rally point) and the message's members; the bodies read the units' plain state from the
//! store, the players' diplomacy tables from `players`, and make every world call (goals, queues, actions, the
//! command markers) through the host. The class reads the store does not hold (visibility, the damage table, the
//! garrison capacity, the maximum hit points, the rally point's sharing, the queue count) are host reads.
//!
//! Determinism: the goals are created, cloned and queued in the original's order (each `Clone` makes a goal id).

use crate::ids::{ClassId, PlayerHandle, SavedUnitId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::ag::CommandMarker;
use crate::units::group::unit_type;
use crate::units::host::{EeGoalSpec, GoalHandle, GroupRef, Host, EE_UNIT_ID_NONE};
use crate::units::store::EeUnitRecord;
use ee_data::known;

/// Goal queue in an order, separate from the controller's takeoff and
/// landing lists. The same slot can have a different role at a navy yard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RallySlot(u8);

impl RallySlot {
    pub(super) const ACTIVE: Self = Self(0);
    pub(super) const RALLY: Self = Self(1);
    pub(super) const NAVY_AIR: Self = Self(2);
    pub(super) const FIGHTERS: Self = Self(1);
    pub(super) const BOMBERS: Self = Self(2);
    pub(super) const OTHER_AIRCRAFT: Self = Self(3);
    pub(super) const PARATROOPERS: Self = Self(4);
    const AIRPORT: [Self; 5] = [Self::ACTIVE, Self::FIGHTERS, Self::BOMBERS, Self::OTHER_AIRCRAFT, Self::PARATROOPERS];

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub(super) fn record(self) -> u32 {
        u32::from(self.0)
    }
}

/// Unrecognized commands still perform targeting and temporary goal
/// creation. Dropping them at the message boundary would skip goal IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AirportOrder {
    Assign { slot: RallySlot, restart: bool },
    All,
    Drop,
    Unknown,
}

impl AirportOrder {
    fn from_record(command: i32) -> Self {
        let slot = match command {
            8 | 14 => RallySlot::FIGHTERS,
            9 | 13 => RallySlot::BOMBERS,
            10 | 12 => RallySlot::OTHER_AIRCRAFT,
            15 => return Self::All,
            20 => return Self::Drop,
            _ => return Self::Unknown,
        };
        Self::Assign { slot, restart: command >= 12 }
    }

    fn target(self, id: SavedUnitId) -> AirportTarget {
        AirportTarget {
            id,
            damage_index: if matches!(self, Self::Assign { slot: RallySlot::FIGHTERS, .. }) { 0xc } else { 0 },
            any_visible: self == Self::All,
        }
    }
}

/// Timed airport orders restart the queue for sixty seconds.
const QUEUE_TIME_MS: i32 = 60_000;

/// The location goal both bodies make: `new EEUGLocation(GE2DPoint(x, y), true, true, false, 0.0f, false, 0)`.
fn location_goal(host: &mut impl Host, x: f32, y: f32, sim_world: &mut crate::World) -> Option<GoalHandle> {
    let spec = EeGoalSpec::Move { point: [x, y], b1c: true };
    host.goal_new(&spec, sim_world)
}

/// The attack goal's copy for one airport (`EEAttackUnitCast(theGoal->Clone())`) and the goal a queue takes: the
/// copy once, else a new clone.
fn take(
    host: &mut impl Host,
    copy: &mut Option<GoalHandle>,
    goal: &GoalHandle,
    sim_world: &mut crate::World,
) -> Option<GoalHandle> {
    match copy.take() {
        Some(c) => Some(c),
        None => host.goal_clone(goal, sim_world),
    }
}

fn queue(host: &mut impl Host, unit: u32, goal: Option<GoalHandle>, queue: RallySlot, sim_world: &mut crate::World) {
    if let Some(g) = goal {
        host.unit_queue_goal(unit, g, queue, sim_world);
    }
}

fn timer(host: &mut impl Host, unit: u32, q: RallySlot, sim_world: &mut crate::World) {
    host.unit_queue_timer(unit, q, QUEUE_TIME_MS, sim_world);
}

/// An attack order tests the damage row only for a visible enemy. Command
/// 15 permits attacking even when the damage table would refuse the target.
pub struct AirportTarget {
    pub id: SavedUnitId,
    pub damage_index: i32,
    pub any_visible: bool,
}

impl AirportTarget {
    pub(super) fn resolve(&self, world: &crate::World, viewer: PlayerHandle) -> Option<(EeUnitRecord, bool)> {
        let (target, hostile) = world.command_unit(self.id.raw(), Some(viewer)).target(self.id.raw())?;
        let attack = hostile && {
            let order = super::unit_queries::UnitQueries::order(target.id).resolve(world);
            crate::combat::leaves::seen_by_in(world, order.handle, Some(Some(viewer)), true)
                && (order.attackable(self.damage_index) || self.any_visible)
        };
        Some((target, attack))
    }
}

#[test]
fn timed_airport_orders_use_the_same_queues_and_damage_rows_as_direct_orders() {
    let enemy = SavedUnitId::new(0x0200_0001);
    for (direct, timed, index, damage) in [(8, 14, 1, 12), (9, 13, 2, 0), (10, 12, 3, 0)] {
        for (command, restart) in [(direct, false), (timed, true)] {
            let order = AirportOrder::from_record(command);
            let AirportOrder::Assign { slot, restart: timer } = order else { panic!("expected single queue") };
            assert_eq!((slot.index(), timer), (index, restart));
            let target = order.target(enemy);
            assert_eq!((target.damage_index, target.any_visible), (damage, false));
        }
    }
    for raw in [i32::MIN, 0, 7, 11, 16, 19, 21, i32::MAX] {
        assert_eq!(AirportOrder::from_record(raw), AirportOrder::Unknown);
    }
}

#[test]
fn airport_override_still_requires_a_listed_enemy() {
    use crate::units::players::PlayerRecord;
    let mut world = crate::World::new();
    let mut target = PlayerRecord { id: crate::ids::RecordedPlayer::from_record(2), ..Default::default() };
    target.enemies[1] = 1;
    world.unit_players.set(PlayerHandle::fixture(22), target);
    world.unit_players.set(
        PlayerHandle::fixture(11),
        PlayerRecord { id: crate::ids::RecordedPlayer::from_record(1), ..Default::default() },
    );
    let mut order = AirportTarget { id: SavedUnitId::new(0x0200_0001), damage_index: 0, any_visible: true };
    assert!(order.resolve(&world, PlayerHandle::fixture(11)).is_none());
    let target =
        EeUnitRecord { id: order.id.raw(), owner: 2, player: Some(PlayerHandle::fixture(22)), ..Default::default() };
    crate::units::store::stage(&mut world, target);
    assert!(order.resolve(&world, PlayerHandle::fixture(11)).unwrap().1);
    assert!(!order.resolve(&world, PlayerHandle::fixture(22)).unwrap().1);
    order.any_visible = false;
    assert!(!order.resolve(&world, PlayerHandle::fixture(11)).unwrap().1);
}

/// `EEMSetAirportCommand::Execute`: the sender's selected airports get an order for their aircraft. The goal is an
/// attack on the target (a unit of a player at war with the sender that the sender sees and whose class can be
/// attacked: the damage table's row 0xc for the commands 8 and 0xe, else 0; command 0xf attacks any such unit) made
/// with the selection's first unit as the attacker (else the target's complex unit), or a move to the point; a
/// target id no unit has gives no goal. Each airport of the selection then takes a clone (an attack's own copy
/// first) in the queue(s) the command picks: 10/12 queue 3, 9/13 queue 2, 8/14 queue 1 (12-14 restart the queue's
/// 60 s timer), 15 all four (3 with the copy, then 2, 1, 4; the four timers restart), 20 a new move in queue 4;
/// unqueued orders clear the queue(s) first. The goal is deleted at the end.
#[allow(clippy::too_many_arguments)]
pub fn set_airport_command(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    x: f32,
    y: f32,
    command: i32,
    target: Option<SavedUnitId>,
    queued: bool,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    let named = target.is_some();
    let order = AirportOrder::from_record(command);
    let request = target.map(|id| order.target(id));
    let target = host.airport_selection(selection, player, request, &mut ids, sim_world);
    let first = ids.first().copied();
    let mut goal: Option<GoalHandle> = None;
    let mut attack = false;
    let mut found = true;
    if named {
        match target {
            None => found = false,
            Some((target, can_attack)) => {
                if can_attack {
                    let attacker = match first {
                        Some(id) => id,
                        None => host.unit_complex_id(target.id, sim_world),
                    };
                    let spec = EeGoalSpec::AttackUnit { attacker, target: target.id, convert: false, b1c: true };
                    goal = host.goal_new(&spec, sim_world);
                    attack = true;
                }
            }
        }
    }
    if found && !attack {
        goal = location_goal(host, x, y, sim_world);
    }
    if !selection.is_missing() {
        for &unit in &ids {
            if unit_type(host, unit, sim_world) != Some(known::unit::B_AIRPORT) {
                continue;
            }
            let Some(g) = goal.as_ref() else { continue };
            let mut copy = if attack { host.goal_clone(g, sim_world) } else { None };
            match order {
                AirportOrder::Assign { slot: q, restart } => {
                    if !queued {
                        host.unit_clear_goal_queue(unit, q, sim_world);
                    }
                    let t = take(host, &mut copy, g, sim_world);
                    queue(host, unit, t, q, sim_world);
                    if restart {
                        timer(host, unit, q, sim_world);
                    }
                }
                AirportOrder::All => {
                    if !queued {
                        host.unit_clear_all_goal_queues(unit, sim_world);
                    }
                    // each queue owns its own goal: the attack copy goes to the first one only
                    let t = take(host, &mut copy, g, sim_world);
                    queue(host, unit, t, RallySlot::OTHER_AIRCRAFT, sim_world);
                    for q in [RallySlot::BOMBERS, RallySlot::FIGHTERS, RallySlot::PARATROOPERS] {
                        let c = host.goal_clone(g, sim_world);
                        queue(host, unit, c, q, sim_world);
                    }
                    for q in
                        [RallySlot::PARATROOPERS, RallySlot::OTHER_AIRCRAFT, RallySlot::BOMBERS, RallySlot::FIGHTERS]
                    {
                        timer(host, unit, q, sim_world);
                    }
                }
                AirportOrder::Drop => {
                    if !queued {
                        host.unit_clear_goal_queue(unit, RallySlot::PARATROOPERS, sim_world);
                    }
                    let m = location_goal(host, x, y, sim_world);
                    queue(host, unit, m, RallySlot::PARATROOPERS, sim_world);
                }
                AirportOrder::Unknown => {}
            }
            if let Some(c) = copy {
                host.goal_release(c, sim_world);
            }
        }
    }
    if let Some(g) = goal {
        host.goal_release(g, sim_world);
    }
}

/// What the rally point's target gives: the goal (none for a cleared rally point), the command marker and its
/// target, whether the rally point is cleared.
struct Rally {
    goal: Option<GoalHandle>,
    has_goal: bool,
    command: Option<CommandMarker>,
    target: u32,
    clear: bool,
}

/// The rally goal for a target (`EEMSetRallyGoal::Execute` up to its `issue` label): None when the body returns
/// before issuing (no goal, not cleared).
#[allow(clippy::too_many_arguments)]
fn rally_goal(
    host: &mut impl Host,
    building: &EeUnitRecord,
    owner: Option<PlayerHandle>,
    x: f32,
    y: f32,
    target: &EeUnitRecord,
    hostile: bool,
    sim_world: &mut crate::World,
) -> Option<Rally> {
    let mut rally = Rally { goal: None, has_goal: false, command: None, target: EE_UNIT_ID_NONE, clear: false };
    // a resource left that is not a living citizen: fish, a resource off the tiles, or one of the owner's built
    // units (a farm)
    if target.resource_amount > 0
        && !(matches!(
            target.category,
            Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        ) && target.hit_points > 0)
        && (target.family == ee_data::known::family::FISH
            || !host.unit_has_tile_node(target.id, sim_world)
            || ({
                let complex = host.unit_complex_id(target.id, sim_world);
                host.unit(complex, sim_world).is_some_and(|c| c.built)
            } && target.player == building.player))
    {
        let spec = EeGoalSpec::Gather { resource: target.id, dropoff: EE_UNIT_ID_NONE, b1c: true };
        rally.goal = host.goal_new(&spec, sim_world);
        rally.has_goal = true;
        rally.command = Some(CommandMarker::Target);
        rally.target = target.id;
        return Some(rally);
    }
    let location = |sim_world: &mut crate::World, host: &mut _, mut rally: Rally| {
        rally.goal = location_goal(host, x, y, sim_world);
        rally.has_goal = true;
        rally.command = Some(CommandMarker::Move);
        Some(rally)
    };
    if target.player != building.player {
        if !hostile {
            return location(sim_world, host, rally);
        }
        let aircraft = building.is_airplane().then_some(building.id);
        if host.rally_attack(target.id, owner, aircraft, sim_world) {
            let spec = EeGoalSpec::AttackUnit { attacker: building.id, target: target.id, convert: false, b1c: true };
            rally.goal = host.goal_new(&spec, sim_world);
            rally.has_goal = true;
            rally.command = Some(CommandMarker::Attack);
            rally.target = target.id;
            return Some(rally);
        }
        return location(sim_world, host, rally);
    }
    let goal = if target.unit_type == Some(known::unit::B_FARM)
        || (target.land_building && target.hit_points < i64::from(host.unit_max_hit_points(target.id, sim_world)))
    {
        let spec = EeGoalSpec::Build { target: target.id, b1c: true };
        host.goal_new(&spec, sim_world)
    } else if target.unit_type == Some(known::unit::PATHPOINT) {
        let complex = host.unit_complex_id(target.id, sim_world);
        let route = host.unit_patrol_group(complex, sim_world);
        let spec = EeGoalSpec::PatrolRoute { route, target: complex, b1c: true };
        host.goal_new(&spec, sim_world)
    } else if host.unit_garrison_capacity(target.id, sim_world) > 0
        && host.unit_has_tile_node(target.id, sim_world)
        && target.hit_points > 0
    {
        let garrison = host.unit_complex_id(target.id, sim_world);
        if host.unit(garrison, sim_world).is_some_and(|g| g.goal_kind == Some(EEUnitGoalKind::kGoalLoadGarrison)) {
            host.unit_goal_clone(garrison, sim_world)
        } else {
            // a new load goal the garrison takes; its clone is the rally goal (an invalid one gives none: return)
            rally.goal = host.garrison_rally_load(garrison, sim_world);
            rally.goal.as_ref()?;
            rally.has_goal = true;
            rally.command = Some(CommandMarker::Target);
            rally.target = target.id;
            return Some(rally);
        }
    } else if target.id == building.id {
        rally.clear = true;
        rally.command = Some(CommandMarker::Target);
        rally.target = target.id;
        return Some(rally);
    } else {
        return location(sim_world, host, rally);
    };
    // the goal is listed even when none was made (the original pushes the NULL and clones it)
    rally.goal = goal;
    rally.has_goal = true;
    rally.command = Some(CommandMarker::Target);
    rally.target = target.id;
    Some(rally)
}

/// `EEMSetRallyGoal::Execute`: the rally point of the building (`building`, its complex unit) and of the
/// building owner's selected units of its type (or sharing its rally point). The target gives the goal: a resource
/// to gather (0xba), an enemy the owner sees (or whose doppelganger is on its tile) that the building can attack
/// (0xb9; aircraft only a class they can attack), a farm or damaged land building to work or repair, a path point's
/// route to patrol, a garrison to enter (its load goal's clone; a new load goal the garrison takes first), the
/// building itself (the rally point cleared), else a move to the point (0xb8). Airports queue it in queues 3, 2, 1
/// and 4, navy yards in 1, 0 and 2 (both clear all queues unqueued), aircraft in 0 and 1 and take off (idle) or
/// prepare to move, the others in queue 1 (none without a second queue); then the marker and the sender's
/// acknowledgement of the selection's first unit. The goal is deleted at the end.
#[allow(clippy::too_many_arguments)]
pub fn set_rally_goal(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    building: SavedUnitId,
    x: f32,
    y: f32,
    target: Option<SavedUnitId>,
    queued: bool,
    sim_world: &mut crate::World,
) {
    let Some(source) = host.rally_source(building, target, sim_world) else {
        return;
    };
    let building = source.building;
    let owner = building.player;
    let rally = if let Some((target, hostile)) = source.target {
        rally_goal(host, &building, owner, x, y, &target, hostile, sim_world)
    } else {
        let goal = location_goal(host, x, y, sim_world);
        Some(Rally { goal, has_goal: true, command: Some(CommandMarker::Move), target: EE_UNIT_ID_NONE, clear: false })
    };
    let Some(mut rally) = rally else { return };
    if !rally.has_goal && !rally.clear {
        return;
    }
    // the goals' list: the one goal (cleared: none)
    let listed = rally.has_goal && !rally.clear;
    let building_type = building.unit_type;
    let selection = host.player_selection(owner, sim_world);
    if !selection.is_missing() {
        let mut ids = Vec::new();
        host.group_ids(selection, &mut ids, sim_world);
        let first = ids.first().copied().unwrap_or(EE_UNIT_ID_NONE);
        let mut members = ids.into_iter();
        while let Some((unit, airplane)) = host.next_rally_member(&mut members, building_type, sim_world) {
            if building_type == Some(known::unit::B_AIRPORT) {
                if !queued {
                    host.unit_clear_all_goal_queues(unit, sim_world);
                }
                if listed {
                    for q in
                        [RallySlot::OTHER_AIRCRAFT, RallySlot::BOMBERS, RallySlot::FIGHTERS, RallySlot::PARATROOPERS]
                    {
                        clone_into(host, unit, rally.goal.as_ref(), q, sim_world);
                    }
                }
            } else if building_type == Some(known::unit::B_NAVY_YARD) {
                if !queued {
                    host.unit_clear_all_goal_queues(unit, sim_world);
                }
                if listed {
                    for q in [RallySlot::RALLY, RallySlot::ACTIVE, RallySlot::NAVY_AIR] {
                        clone_into(host, unit, rally.goal.as_ref(), q, sim_world);
                    }
                }
            } else if airplane {
                if !queued {
                    host.unit_clear_goal_queue(unit, RallySlot::ACTIVE, sim_world);
                    host.unit_clear_goal_queue(unit, RallySlot::RALLY, sim_world);
                }
                if listed {
                    clone_into(host, unit, rally.goal.as_ref(), RallySlot::ACTIVE, sim_world);
                    clone_into(host, unit, rally.goal.as_ref(), RallySlot::RALLY, sim_world);
                    let command = host.unit(unit, sim_world).map_or(EEUnitActionID::kActionInvalid, |u| u.command);
                    let action = if command == EEUnitActionID::kActionIdle {
                        EEUnitActionID::kActionTakeoff
                    } else {
                        EEUnitActionID::kActionPrepareToMove
                    };
                    host.unit_start_action(unit, action, sim_world);
                }
            } else {
                if !queued || rally.clear {
                    host.unit_clear_goal_queue(unit, RallySlot::RALLY, sim_world);
                }
                if listed {
                    clone_into(host, unit, rally.goal.as_ref(), RallySlot::RALLY, sim_world);
                }
            }
        }
        if let Some(command) = rally.command {
            host.send_group_command(selection, rally.target, player, command, 1, sim_world);
            host.acknowledge_unit(player, first, sim_world);
        }
    }
    if let Some(g) = rally.goal.take() {
        host.goal_release(g, sim_world);
    }
}

/// Ordinary rally points need queue 1. A single-queue ship has no rally
/// queue. Airports, navy yards and aircraft use their own queue rules.
pub(super) fn needs_rally_queue(building_type: Option<ClassId>, airplane: bool) -> bool {
    !matches!(building_type, Some(known::unit::B_AIRPORT | known::unit::B_NAVY_YARD)) && !airplane
}

/// `unit->QueueGoal(goal->Clone(), queue)` (a listed goal that was never made is not queued)
fn clone_into(host: &mut impl Host, unit: u32, goal: Option<&GoalHandle>, q: RallySlot, sim_world: &mut crate::World) {
    if let Some(g) = goal {
        let c = host.goal_clone(g, sim_world);
        queue(host, unit, c, q, sim_world);
    }
}

/// A selected unit's plain state: the store's record, else (a unit already out of its list) the object's.
pub(crate) fn selected(host: &mut impl Host, id: u32, sim_world: &crate::World) -> Option<EeUnitRecord> {
    match host.unit(id, sim_world) {
        Some(unit) => Some(unit),
        None => host.object_record(id, sim_world),
    }
}

/// `EEMClearAirportCommands::Execute`: each unit of the sender's selection (null: none) has its orders cleared: an
/// airport its five queues, a naval or space building with air traffic its queues 0 and 1, a navy yard its queues
/// 0 and 2 (each then opens: Airport Open, and its air traffic controller's queue for it is cleared), an aircraft
/// its queue 1; then every unit refreshes its goals. The queues are cleared alone (`mGoalQueues[i].Clear()`).
pub fn clear_airport_commands(host: &mut impl Host, selection: GroupRef, sim_world: &mut crate::World) {
    if selection.is_missing() {
        return;
    }
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    for &unit in &ids {
        let (category, unit_type, airplane) =
            selected(host, unit, sim_world).map_or((None, None, false), |u| (u.category, u.unit_type, u.is_airplane()));
        let queues: &[RallySlot] = if unit_type == Some(known::unit::B_AIRPORT) {
            &RallySlot::AIRPORT
        } else if matches!(
            category,
            Some(EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding)
        ) && host.unit_air_traffic_type(unit, sim_world) != 0
        {
            &[RallySlot::ACTIVE, RallySlot::RALLY]
        } else if unit_type == Some(known::unit::B_NAVY_YARD) {
            &[RallySlot::ACTIVE, RallySlot::NAVY_AIR]
        } else {
            &[]
        };
        if !queues.is_empty() {
            for &q in queues {
                host.unit_queue_clear(unit, q, sim_world);
            }
            host.unit_start_action(unit, EEUnitActionID::kActionAirportOpen, sim_world);
            host.unit_clear_air_traffic(unit, sim_world);
        } else if airplane {
            host.unit_queue_clear(unit, RallySlot::RALLY, sim_world);
        }
        host.unit_refresh_goals(unit, sim_world);
    }
}

/// An aircraft's command that keeps it as it is when stopped (taking off, taxiing, climbing, flying on, circling,
/// waiting for or requesting landing, holding, landing, descending, braking, boarding, searching): from
/// `kActionTakeoff` to `kActionCircleAirtrafficController`, but not `kActionFly`.
fn airborne(command: EEUnitActionID) -> bool {
    use EEUnitActionID::*;
    command != kActionFly && (kActionTakeoff..=kActionCircleAirtrafficController).contains(&command)
}

/// `EEMStopActiveGroup::Execute`: when the sender's selection has a first unit, each of its living units stops: an
/// aircraft clears its build targets, its queue 0 (`ClearGoalQueue`) and its goals, and unless it is airborne
/// (`airborne`) takes a move to its own tile (`new EEUGLocation(tile x, tile y, 0, false, true, false, 0, false,
/// false)`) and prepares to move; then its class hears of the action. Any other unit halts. A null selection does
/// nothing (the original read through it).
pub fn stop_active_group(host: &mut impl Host, selection: GroupRef, sim_world: &mut crate::World) {
    if selection.is_missing() {
        return;
    }
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    if ids.first().is_none_or(|&id| id == EE_UNIT_ID_NONE) {
        return;
    }
    for &unit in &ids {
        let Some(record) = selected(host, unit, sim_world) else { continue };
        if record.hit_points <= 0 {
            continue;
        }
        if !record.is_airplane() {
            host.unit_halt(unit, sim_world);
            continue;
        }
        host.unit_clear_build_targets(unit, sim_world);
        host.unit_clear_goal_queue(unit, RallySlot::ACTIVE, sim_world);
        host.unit_clear_goals(unit, sim_world);
        if !airborne(record.command) {
            let spec = EeGoalSpec::Move { point: [record.tile_x as f32, record.tile_y as f32], b1c: false };
            if let Some(goal) = host.goal_new(&spec, sim_world) {
                host.unit_set_goal(unit, goal, sim_world);
            }
            // StartAction(PrepareToMove), then the class's ActionChanged
            host.unit_start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
        } else {
            host.unit_action_changed(unit, sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::host::tests::{Call, MockHost};
    use crate::units::kinds::ObjectKind;
    use crate::units::players::PlayerRecord;

    const P: usize = 0x500;
    const Q: usize = 0x600;
    const S: usize = 0x10;

    fn r<T: crate::units::host::Numbered>(tag: usize) -> T {
        T::numbered(tag)
    }

    fn unit(id: u32, player: usize, unit_type: ClassId, category: EEUnitCategory) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: id >> 24,
            player: r(player),
            object_kind: ObjectKind::ComplexUnit,
            unit_type: Some(unit_type),
            category: Some(category),
            hit_points: 100,
            built: true,
            goal_kind: None,
            ..Default::default()
        }
    }

    fn host() -> MockHost {
        let mut h = MockHost::default();
        h.players.insert(
            PlayerHandle::fixture(P),
            PlayerRecord { id: crate::ids::RecordedPlayer::from_record(1), ..Default::default() },
        );
        let mut enemy = PlayerRecord { id: crate::ids::RecordedPlayer::from_record(2), ..Default::default() };
        enemy.enemies[1] = 1;
        h.players.insert(PlayerHandle::fixture(Q), enemy);
        h
    }

    fn queues(h: &MockHost) -> Vec<(u32, u8, i64)> {
        h.calls
            .iter()
            .filter_map(|c| match c {
                Call::QueueGoal(u, k, q) => Some((*u, *k, *q)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn airport_attack_goes_to_every_queue_with_the_copy_first() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let airport = 0x0100_0001;
        let plane = 0x0100_0002;
        let enemy = 0x0200_0001;
        h.units.insert(airport, unit(airport, P, known::unit::B_AIRPORT, EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(plane, unit(plane, P, ClassId::new(0x100), EEUnitCategory::kUnitCategoryAirplane));
        h.units.insert(enemy, unit(enemy, Q, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        h.groups.insert(S, vec![airport, plane]);
        h.seen.push(enemy);
        h.attackable.push(enemy);
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 15, Some(SavedUnitId::new(enemy)), false, sim_world);
        assert_eq!(queues(&h), vec![(airport, 2, 3), (airport, 2, 2), (airport, 2, 1), (airport, 2, 4)]);
        assert!(h.calls.contains(&Call::ClearAllQueues(airport)));
        let timers: Vec<_> =
            h.calls.iter().filter(|c| matches!(c, Call::QueueTimer(..))).map(|c| format!("{c:?}")).collect();
        assert_eq!(timers.len(), 4);
        assert!(h.calls.contains(&Call::Attackable(enemy, 0)));
        assert_eq!(h.live, 0);
    }

    #[test]
    fn airport_moves_when_the_target_is_not_an_enemy_and_gives_nothing_for_an_unknown_id() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let airport = 0x0100_0001;
        let own = 0x0100_0003;
        h.units.insert(airport, unit(airport, P, known::unit::B_AIRPORT, EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(own, unit(own, P, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        h.groups.insert(S, vec![airport]);
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 12, Some(SavedUnitId::new(own)), true, sim_world);
        assert_eq!(queues(&h), vec![(airport, 1, 3)]);
        assert!(h.calls.contains(&Call::QueueTimer(airport, 3, 60000)));
        assert!(!h.calls.contains(&Call::ClearQueue(airport, 3)));
        h.calls.clear();
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 12, Some(SavedUnitId::new(0x0300_0009)), false, sim_world);
        assert!(queues(&h).is_empty());
        // command 20: a new move in queue 4; the shared move goal is deleted
        h.calls.clear();
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 20, None, false, sim_world);
        assert_eq!(queues(&h), vec![(airport, 1, 4)]);
        assert!(h.calls.contains(&Call::ClearQueue(airport, 4)));
        // no selection
        set_airport_command(&mut h, r(P), r(0), 3.0, 4.0, 8, None, false, sim_world);
        assert_eq!(h.live, 0);
    }

    #[test]
    fn airport_attack_of_an_unseen_enemy_moves_and_damage_row_follows_the_command() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let airport = 0x0100_0001;
        let enemy = 0x0200_0001;
        h.units.insert(airport, unit(airport, P, known::unit::B_AIRPORT, EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(enemy, unit(enemy, Q, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        h.groups.insert(S, vec![airport]);
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 8, Some(SavedUnitId::new(enemy)), false, sim_world);
        assert_eq!(queues(&h), vec![(airport, 1, 1)]);
        h.seen.push(enemy);
        h.calls.clear();
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 8, Some(SavedUnitId::new(enemy)), false, sim_world);
        assert!(h.calls.contains(&Call::Attackable(enemy, 0xc)));
        assert_eq!(queues(&h), vec![(airport, 1, 1)]);
        h.calls.clear();
        // 0xf (15) attacks a seen enemy whatever the damage table says, in all four queues
        set_airport_command(&mut h, r(P), r(S), 3.0, 4.0, 0xf, Some(SavedUnitId::new(enemy)), false, sim_world);
        assert_eq!(queues(&h), vec![(airport, 2, 3), (airport, 2, 2), (airport, 2, 1), (airport, 2, 4)]);
        assert_eq!(h.live, 0);
    }

    #[test]
    fn rally_point_by_target() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let barracks = 0x0100_0001;
        let soldier = 0x0100_0002;
        let tree = 0x0000_0005;
        let enemy = 0x0200_0001;
        h.units.insert(barracks, unit(barracks, P, ClassId::new(0x30), EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(soldier, unit(soldier, P, ClassId::new(0x30), EEUnitCategory::kUnitCategoryBuilding19));
        let mut t = unit(tree, 0, ClassId::new(0x99), EEUnitCategory::kUnitCategorySpaceship);
        t.resource_amount = 50;
        h.units.insert(tree, t);
        // gaia's tree, not the owner's: gathered when it is off the tiles
        h.off_tiles.push(tree);
        h.units.insert(enemy, unit(enemy, Q, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        h.groups.insert(S, vec![barracks, soldier]);
        h.selections.insert(PlayerHandle::fixture(P), S);
        // a resource: gather, target marker
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(barracks),
            1.0,
            2.0,
            Some(SavedUnitId::new(tree)),
            false,
            sim_world,
        );
        assert_eq!(queues(&h), vec![(barracks, 6, 1), (soldier, 6, 1)]);
        assert!(h.calls.contains(&Call::Send(r(S), tree, r(P), CommandMarker::Target, 1)));
        assert!(h.calls.contains(&Call::AcknowledgeUnit(r(P), barracks)));
        // an enemy seen and targetable: attack
        h.calls.clear();
        h.seen.push(enemy);
        h.targetable.push(enemy);
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(barracks),
            1.0,
            2.0,
            Some(SavedUnitId::new(enemy)),
            true,
            sim_world,
        );
        assert_eq!(queues(&h), vec![(barracks, 2, 1), (soldier, 2, 1)]);
        assert!(!h.calls.contains(&Call::ClearQueue(barracks, 1)));
        // the building itself: cleared
        h.calls.clear();
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(barracks),
            1.0,
            2.0,
            Some(SavedUnitId::new(barracks)),
            true,
            sim_world,
        );
        assert!(queues(&h).is_empty());
        assert!(h.calls.contains(&Call::ClearQueue(barracks, 1)));
        assert!(h.calls.contains(&Call::Send(r(S), barracks, r(P), CommandMarker::Target, 1)));
        // no target: move
        h.calls.clear();
        set_rally_goal(&mut h, r(P), SavedUnitId::new(barracks), 1.0, 2.0, None, false, sim_world);
        assert_eq!(queues(&h), vec![(barracks, 1, 1), (soldier, 1, 1)]);
        assert!(h.calls.contains(&Call::Send(r(S), EE_UNIT_ID_NONE, r(P), CommandMarker::Move, 1)));
        // an unknown target, an unknown building: nothing
        h.calls.clear();
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(barracks),
            1.0,
            2.0,
            Some(SavedUnitId::new(0x0300_0001)),
            false,
            sim_world,
        );
        set_rally_goal(&mut h, r(P), SavedUnitId::new(0x0100_0077), 1.0, 2.0, None, false, sim_world);
        assert!(queues(&h).is_empty());
        assert_eq!(h.live, 0);
    }

    #[test]
    fn rally_point_at_an_unseen_enemy_in_a_carrier_moves() {
        let sim_world = &mut crate::World::new();
        // the enemy is inside a carrier: unseen, off the tiles; the ghost test answers "not seen" (the original read
        // the NULL tile) and the rally point is a move, not an attack
        let mut h = host();
        let barracks = 0x0100_0001;
        let pilot = 0x0200_0003;
        h.units.insert(barracks, unit(barracks, P, ClassId::new(0x30), EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(pilot, unit(pilot, Q, ClassId::new(0x10), EEUnitCategory::kUnitCategoryAirplane));
        h.off_tiles.push(pilot);
        h.ghosts.push(pilot);
        h.targetable.push(pilot);
        h.groups.insert(S, vec![barracks]);
        h.selections.insert(PlayerHandle::fixture(P), S);
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(barracks),
            1.0,
            2.0,
            Some(SavedUnitId::new(pilot)),
            false,
            sim_world,
        );
        assert!(h.calls.contains(&Call::SeenBy(pilot, r(P))));
        assert!(h.calls.contains(&Call::GhostSeen(pilot)));
        assert_eq!(queues(&h), vec![(barracks, 1, 1)]);
        assert!(h.calls.contains(&Call::Send(r(S), EE_UNIT_ID_NONE, r(P), CommandMarker::Move, 1)));
        assert_eq!(h.live, 0);
    }

    #[test]
    fn rally_point_garrison_and_airport_and_aircraft() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let airport = 0x0100_0001;
        let plane = 0x0100_0002;
        let tower = 0x0100_0003;
        h.units.insert(airport, unit(airport, P, known::unit::B_AIRPORT, EEUnitCategory::kUnitCategoryBuilding19));
        let mut p = unit(plane, P, ClassId::new(0x101), EEUnitCategory::kUnitCategoryAirplane);
        p.command = EEUnitActionID::kActionIdle;
        h.units.insert(plane, p);
        h.units.insert(tower, unit(tower, P, ClassId::new(0x31), EEUnitCategory::kUnitCategoryBuilding19));
        h.groups.insert(S, vec![airport, plane]);
        h.selections.insert(PlayerHandle::fixture(P), S);
        h.shares_rally.push(plane);
        h.garrison_capacity.insert(tower, 5);
        // an invalid load goal: nothing issued
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(airport),
            1.0,
            2.0,
            Some(SavedUnitId::new(tower)),
            false,
            sim_world,
        );
        assert!(queues(&h).is_empty());
        assert!(!h.calls.iter().any(|c| matches!(c, Call::Send(..))));
        // a valid one: the clone in the four queues of the airport and of the aircraft sharing its rally point (the
        // building's type picks the queues)
        h.garrison_valid = true;
        h.calls.clear();
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(airport),
            1.0,
            2.0,
            Some(SavedUnitId::new(tower)),
            false,
            sim_world,
        );
        let four = |u| [(u, 12, 3), (u, 12, 2), (u, 12, 1), (u, 12, 4)];
        assert_eq!(queues(&h), [four(airport), four(plane)].concat());
        // a carrier's rally point: the aircraft's queues 0 and 1, take off from idle
        let carrier = 0x0100_0004;
        h.units.insert(carrier, unit(carrier, P, ClassId::new(0x60), EEUnitCategory::kUnitCategoryProjectile));
        h.groups.insert(S, vec![carrier, plane]);
        h.calls.clear();
        set_rally_goal(&mut h, r(P), SavedUnitId::new(carrier), 1.0, 2.0, None, false, sim_world);
        assert_eq!(queues(&h), vec![(carrier, 1, 1), (plane, 1, 0), (plane, 1, 1)]);
        assert!(h.calls.contains(&Call::StartAction(plane, EEUnitActionID::kActionTakeoff)));
        h.groups.insert(S, vec![airport, plane]);
        // the tower already loading: its goal's clone
        h.units.get_mut(&tower).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalLoadGarrison);
        h.calls.clear();
        set_rally_goal(
            &mut h,
            r(P),
            SavedUnitId::new(airport),
            1.0,
            2.0,
            Some(SavedUnitId::new(tower)),
            true,
            sim_world,
        );
        assert!(h.calls.contains(&Call::GoalStateClone(tower)));
        assert!(!h.calls.contains(&Call::GarrisonLoad(tower)));
        assert_eq!(h.live, 0);
    }

    #[test]
    fn rally_point_repairs_a_damaged_building_and_skips_single_queue_units() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let dock = 0x0100_0001;
        let ship = 0x0100_0002;
        let house = 0x0100_0003;
        h.units.insert(dock, unit(dock, P, ClassId::new(0x50), EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(ship, unit(ship, P, ClassId::new(0x50), EEUnitCategory::kUnitCategoryProjectile));
        let mut b = unit(house, P, ClassId::new(0x33), EEUnitCategory::kUnitCategoryBuilding19);
        b.land_building = true;
        b.hit_points = 10;
        h.units.insert(house, b);
        h.max_hp.insert(house, 100);
        h.num_queues.insert(ship, 1);
        h.groups.insert(S, vec![dock, ship]);
        h.selections.insert(PlayerHandle::fixture(P), S);
        set_rally_goal(&mut h, r(P), SavedUnitId::new(dock), 1.0, 2.0, Some(SavedUnitId::new(house)), false, sim_world);
        assert_eq!(queues(&h), vec![(dock, 4, 1)]);
        assert!(h.calls.contains(&Call::MaxHitPoints(house)));
        assert_eq!(h.live, 0);
    }

    #[test]
    fn clearing_airport_commands_by_kind() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let airport = 0x0100_0001;
        let carrier = 0x0100_0002;
        let yard = 0x0100_0003;
        let plane = 0x0100_0004;
        let soldier = 0x0100_0005;
        h.units.insert(airport, unit(airport, P, known::unit::B_AIRPORT, EEUnitCategory::kUnitCategoryBuilding19));
        h.units.insert(carrier, unit(carrier, P, ClassId::new(0x77), EEUnitCategory::kUnitCategoryNavalBuilding));
        h.units.insert(yard, unit(yard, P, known::unit::B_NAVY_YARD, EEUnitCategory::kUnitCategoryNavalBuilding));
        h.units.insert(plane, unit(plane, P, ClassId::new(0x101), EEUnitCategory::kUnitCategoryAirplane));
        h.objects.insert(soldier, unit(soldier, P, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        h.air_traffic.insert(carrier, 2);
        h.groups.insert(S, vec![airport, carrier, yard, plane, soldier]);
        clear_airport_commands(&mut h, r(S), sim_world);
        use Call::*;
        assert_eq!(
            h.calls,
            vec![
                QueueClear(airport, 0),
                QueueClear(airport, 1),
                QueueClear(airport, 2),
                QueueClear(airport, 3),
                QueueClear(airport, 4),
                StartAction(airport, EEUnitActionID::kActionAirportOpen),
                ClearAirTraffic(airport),
                RefreshGoals(airport),
                QueueClear(carrier, 0),
                QueueClear(carrier, 1),
                StartAction(carrier, EEUnitActionID::kActionAirportOpen),
                ClearAirTraffic(carrier),
                RefreshGoals(carrier),
                QueueClear(yard, 0),
                QueueClear(yard, 2),
                StartAction(yard, EEUnitActionID::kActionAirportOpen),
                ClearAirTraffic(yard),
                RefreshGoals(yard),
                QueueClear(plane, 1),
                RefreshGoals(plane),
                ObjectRecord(soldier),
                RefreshGoals(soldier),
            ]
        );
        h.calls.clear();
        clear_airport_commands(&mut h, r(0), sim_world);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn stopping_the_selection() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        let flying = 0x0100_0001;
        let landing = 0x0100_0002;
        let soldier = 0x0100_0003;
        let dead = 0x0100_0004;
        let mut f = unit(flying, P, ClassId::new(0x101), EEUnitCategory::kUnitCategoryAirplane);
        f.command = EEUnitActionID::kActionFly;
        f.tile_x = 7;
        f.tile_y = 9;
        h.units.insert(flying, f);
        let mut l = unit(landing, P, ClassId::new(0x101), EEUnitCategory::kUnitCategoryPlanetSpaceship);
        l.command = EEUnitActionID::kActionLand;
        h.units.insert(landing, l);
        h.units.insert(soldier, unit(soldier, P, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource));
        let mut d = unit(dead, P, ClassId::new(0x10), EEUnitCategory::kUnitCategoryResource);
        d.hit_points = 0;
        h.units.insert(dead, d);
        h.groups.insert(S, vec![flying, landing, soldier, dead]);
        h.specs = true;
        stop_active_group(&mut h, r(S), sim_world);
        use Call::*;
        let seven = 7.0f32.to_bits();
        let nine = 9.0f32.to_bits();
        assert_eq!(
            h.calls,
            vec![
                ClearBuildTargets(flying),
                ClearQueue(flying, 0),
                ClearGoals(flying),
                GoalNew(10, 0),
                Spec(10, EE_UNIT_ID_NONE, EE_UNIT_ID_NONE, [seven, nine, 0], 0, 0),
                UnitSetGoal(flying, 1),
                StartAction(flying, EEUnitActionID::kActionPrepareToMove),
                ClearBuildTargets(landing),
                ClearQueue(landing, 0),
                ClearGoals(landing),
                ActionChanged(landing),
                Halt(soldier),
            ]
        );
        use EEUnitActionID::*;
        for command in [kActionTakeoff, kActionTaxi, kActionContinueToClimb, kActionContinueToFly] {
            assert!(airborne(command), "{command:?}");
        }
        assert!(airborne(kActionCircleAirtrafficController));
        for command in [kActionInvalid, kActionFly, kActionSendParatrooperPlaneOffMap, kActionIdle] {
            assert!(!airborne(command), "{command:?}");
        }
        h.calls.clear();
        h.groups.insert(S, vec![]);
        stop_active_group(&mut h, r(S), sim_world);
        stop_active_group(&mut h, r(0), sim_world);
        assert!(h.calls.is_empty());
        assert_eq!(h.live, 0);
    }
}
