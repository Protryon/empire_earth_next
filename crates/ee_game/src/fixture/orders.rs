//! The fixture's orders (TEST ONLY). "<seq> order <form> <kind>" gives an order to a group of the local player's
//! units through the real input path, then judges every unit of the group by the original's rule once the physics
//! has executed the order's message. The group commands' bodies (rust/crates/ee_sim/src/units group.rs) are reached
//! by no capture game (EE-SIM's human idles), so this is the only run of their world calls in a played game.
//!
//! Kinds:
//!   0 gather         up to four citizens; a right click on a resource of the world player in view that a citizen of
//!                    the group can gather -> EEMGatherResource. With none in view, the group first walks (EEMPathTo)
//!                    to the nearest one it could gather until the player sees it, the camera is centred on it and the
//!                    view scanned again (note "scouting" meanwhile; "scout-unseen" / "scout-no-pick" when that fails);
//!   1 repair         up to four citizens; one of the player's built land buildings in view is damaged first (its hit
//!                    points set to half its maximum under the world's write lock: there is no game message for it); a
//!                    right click on it -> EEMRepairUnit;
//!   2 repair-queued  as 1 with Shift held around the click. With none of the player's buildings in view, the camera
//!                    is first centred on one of them (the town centre, else the capitol, else the first built one;
//!                    note "home" meanwhile, "homed" through the verdict; "home-no-pick" when the new view shows none);
//!   3 patrol         up to six mobile units (other than citizens when the player has some); the Patrol button
//!                    clicked -> EEMPatrol(-1), the nearest town's patrol route;
//!   4 attack-ground  up to four units whose class can attack the ground; the Attack Ground button, then a left click
//!                    on a seen point beyond the first unit's minimum range -> EEMAttackGround;
//!   5 move           up to six mobile units; a right click on open ground in view with no unit under it -> EEMPathTo.
//! The group is selected with EEMSelectTheseUnits (as the unit icon bar sends it), queued as a UI action; the order
//! goes through the platform's events, the game form's mode, EEAMouseClick or the status button, as a player's input
//! does. The target and the click points are found with the game's own picker over a grid of the game view, under the
//! world's read lock.
//!
//! The verdict: the physics' message hook (EEPhysics::DrainInput, the world's write lock held) sees the order's
//! message before and after it executes. Before: the sender's active group and each unit's state the rule reads.
//! After, each unit by the original's rule:
//!   gather   (target T with resources left) a commandable, living citizen: a Gather goal on T when the continents let
//!            it reach T's tile (its current goal; the last of its queue when queued and it had a goal), else a
//!            Location goal at T's tile; other units: skip;
//!   repair   (T in the world) a commandable, living citizen: T first in its build queue (queued: T in its queue);
//!   patrol   (the first unit's nearest town has a patrol route with a point P) a commandable, living mobile unit that
//!            can patrol: a Patrol goal on P's route; one that cannot: a Location goal at P; a transport in a
//!            container: skip; an immobile unit: its goal unchanged; no route: every goal unchanged;
//!   attack   a commandable, living unit that can attack the ground: an Attack Ground goal at the message's point.
//!            After the verdict the polls watch whether the units get there and attack it;
//!   move     a commandable, living unit with a movement domain: a Location goal; immobile ones: skip. The polls watch
//!            where the units are.
//! A click that gives no message within 10 s is retried once (note "retry", then "retried"); "no-message" when the
//! second click gives none either ("retry-no-pick" when the new view has no target). "mouse-suspended": the window is
//! without the focus, so the game would never see the click.
//! Every poll writes "order seq <s> kind <k> phase <p> type <t> target <id> point <x> <y> queued <q> units <n> ok <n>
//! bad <n> skip <n> note <word>" (phase 1 choosing, 2 the input sent, 3 judged, 9 refused) and per unit
//! "orderunit <seq> <id> <ok|bad|skip> <expected> <found>"; for attack-ground "orderattacking <seq> <n>
//! <shots>", the units seen firing at the ordered point or reloading there so far and the shots seen on their way to it;
//! for attack-ground and move per unit "orderwatch <seq> <id> <x> <y> <action>", where it is and what it does. A unit's
//! goal here is its order, not a waypoint that stands before it ([`order_goal`]).

use crate::hud::command_panel::Command;
use crate::sim_world::MessagePhase;
use ee_data::known;
use ee_sim::unit_ids::{Domains, EEUnitCategory};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use ee_sim::ids::{ClassId, GoalId, PatrolGroupId, UnitHandle};
use ee_sim::message_ids::GameMessageKind;
use ee_sim::unit_ids::EEUnitActionID as Action;
use ee_sim::world::{Header, PlayerView, UnitView, WorldRead, WorldView};

use super::game::{self, Goal, Message};
use super::host;

/// The harness writes these numbers to test.command and reads them back
/// from ui-state. Repair and queued repair wait for the same game message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OrderKind {
    Gather = 0,
    Repair = 1,
    RepairQueued = 2,
    Patrol = 3,
    AttackGround = 4,
    Move = 5,
}

impl OrderKind {
    fn parse(number: u64) -> Option<Self> {
        Some(match number {
            0 => Self::Gather,
            1 => Self::Repair,
            2 => Self::RepairQueued,
            3 => Self::Patrol,
            4 => Self::AttackGround,
            5 => Self::Move,
            _ => return None,
        })
    }

    fn message(self) -> GameMessageKind {
        match self {
            Self::Gather => GameMessageKind::GatherResource,
            Self::Repair | Self::RepairQueued => GameMessageKind::RepairUnit,
            Self::Patrol => GameMessageKind::Patrol,
            Self::AttackGround => GameMessageKind::AttackGround,
            Self::Move => GameMessageKind::PathTo,
        }
    }

    fn targeted(self) -> bool {
        matches!(self, Self::Gather | Self::Repair | Self::RepairQueued)
    }

    fn button(self) -> Option<Command> {
        match self {
            Self::Patrol => Some(Command::Patrol),
            Self::AttackGround => Some(Command::AttackGround),
            Self::Gather | Self::Repair | Self::RepairQueued | Self::Move => None,
        }
    }
}

impl std::fmt::Display for OrderKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (*self as u8).fmt(f)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Choosing,
    Waiting,
    Executing,
    Judged,
    Refused,
}

impl Phase {
    fn pending(self) -> bool {
        matches!(self, Self::Waiting | Self::Executing)
    }

    /// The harness sees the same phase on both sides of the before hook.
    fn number(self) -> u8 {
        match self {
            Self::Choosing => 1,
            Self::Waiting | Self::Executing => 2,
            Self::Judged => 3,
            Self::Refused => 9,
        }
    }
}

/// A unit's state before the message, as the rule reads it.
#[derive(Clone, Debug, Default)]
struct OrderUnit {
    id: i64,
    /// the current goal (compared by address: "unchanged")
    goal: Option<GoalId>,
    had_goal: bool,
    /// its current goal gathered the target already
    gathering_target: bool,
    verdict: String,
    expected: String,
    found: String,
}

#[derive(Clone, Debug)]
struct OrderState {
    running: bool,
    seq: u64,
    kind: OrderKind,
    phase: Phase,
    note: String,
    kind_type: Option<GameMessageKind>,
    target: i64,
    x: f32,
    y: f32,
    queued: i32,
    route_point: i64,
    route: Option<PatrolGroupId>,
    units: Vec<OrderUnit>,
    others: String,
    /// the units seen firing at the ordered point, or reloading there (attack-ground)
    attacking: BTreeSet<i64>,
    /// the shots seen on their way to the ordered point (attack-ground)
    shots: BTreeSet<i64>,
    /// attack-ground's or move's units by now: "<id> <x> <y> <action>"
    now: Vec<String>,
}

impl OrderState {
    fn new(seq: u64, kind: OrderKind) -> OrderState {
        OrderState {
            running: true,
            seq,
            kind,
            phase: Phase::Choosing,
            note: String::new(),
            kind_type: None,
            target: -1,
            x: 0.0,
            y: 0.0,
            queued: 0,
            route_point: -1,
            route: None,
            units: Vec::new(),
            others: String::new(),
            attacking: BTreeSet::new(),
            shots: BTreeSet::new(),
            now: Vec::new(),
        }
    }
    fn note(&self) -> &str {
        if self.note.is_empty() {
            "-"
        } else {
            &self.note
        }
    }
}

/// The worker and the physics hook share one order in this game. An
/// ordinary game never allocates an order record.
#[derive(Default)]
pub(crate) struct Orders {
    current: Mutex<Option<Box<OrderState>>>,
}

/// Keep the worker's exclusive claim through its final diagnostic, even
/// when a refusal ends its work early. The last verdict remains readable.
struct Running<'a>(&'a Orders);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.active(|state| state.running = false);
    }
}

impl Orders {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Box<OrderState>>> {
        self.current.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn begin(&self, seq: u64, kind: OrderKind) -> Option<Running<'_>> {
        let mut current = self.lock();
        if current.as_ref().is_some_and(|s| s.running) {
            return None;
        }
        *current = Some(Box::new(OrderState::new(seq, kind)));
        Some(Running(self))
    }

    fn active<T>(&self, visit: impl FnOnce(&mut OrderState) -> T) -> T {
        visit(self.lock().as_deref_mut().expect("the order started before its worker"))
    }

    fn note(&self, note: &str) {
        self.active(|s| s.note = note.to_string());
    }

    fn refuse(&self, note: &str) {
        self.active(|s| {
            s.phase = Phase::Refused;
            s.note = note.into();
        });
    }

    /// The order lines for ui-state. Release the lock before formatting.
    pub(super) fn snapshot(&self) -> String {
        let state = self.lock().as_deref().filter(|s| s.seq != 0).cloned();
        state.as_ref().map(snapshot_of).unwrap_or_default()
    }
}

// ---- reads (the world's lock held by the caller)

// Keep GetUnit's player-list lookup separate from the arena read. Fixture
// IDs are not necessarily registered in the active-unit list.
fn order_key(id: i64, sim_world: &ee_sim::World) -> crate::gamecpp::records::UnitKey {
    crate::gamecpp::records::UnitKey::of(crate::gamecpp::map::unit_by_id(id as u32, sim_world))
}

fn is_own_complex(world: &ee_sim::World, unit: &ee_sim::world::unit::Unit) -> bool {
    unit.unit.complex_unit.and_then(|id| world.units().get(id)).is_some_and(|cx| std::ptr::eq(cx, unit))
}

fn unit_by_id(id: i64, world: &ee_sim::World) -> Option<UnitView<'_>> {
    UnitView::from_world_handle(world, crate::gamecpp::map::unit_by_id(id as u32, world))
}
fn own_complex(id: i64, world: &ee_sim::World) -> Option<UnitView<'_>> {
    unit_by_id(id, world).filter(|u| u.complex_key() == Some(u.key()))
}

/// The goal a unit works on (`mActiveGoal`). A far way puts location goals of its own in front of the order, one per
/// map sector (`EEPathManager::RequestUnitPaths`); these are passed over, as the original's `RefreshActiveGoal` does.
fn order_goal(u: &UnitView) -> Option<GoalId> {
    u.active_goal_id().or(u.goal_id())
}

fn category(u: &UnitView) -> Option<EEUnitCategory> {
    u.class().map(|c| c.category())
}

fn unit_type(u: &UnitView) -> Option<ClassId> {
    u.class().map(|c| c.unit_type())
}

fn is_citizen(u: &UnitView) -> bool {
    matches!(category(u), Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen))
}

fn is_living(u: &UnitView) -> bool {
    u.valid() && u.hit_points() > 0
}

fn is_transport_in_container(u: &UnitView) -> bool {
    matches!(category(u), Some(EEUnitCategory::kUnitCategoryAirplane | EEUnitCategory::kUnitCategoryPlanetSpaceship))
        && u.container_key().is_some()
}

fn is_mobile(u: &UnitView) -> bool {
    let velocity: f32 = u.stats().map_or(0.0, |s| s.upgrade().fields.max_velocity);
    velocity != 0.0 || unit_type(u) == Some(known::unit::B_AIRPORT)
}

fn can_attack_ground(u: &UnitView) -> bool {
    u.class().is_some_and(|c| c.unit_class().fields.can_attack_ground)
}

fn max_hit_points(u: &UnitView) -> i64 {
    u.stats().map_or(0, |s| s.max_hit_points())
}

/// EEActiveGroup::IsInFormationSlot for some slot 1..5
fn in_some_slot(u: &UnitView) -> bool {
    u.class().is_some_and(|c| {
        let domains: Domains = c.unit_class().fields.domains;
        domains.has(Domains::AIR | Domains::LAND | Domains::SEA | Domains::SPACE) || c.land_building()
    })
}

fn id_of(t: &WorldRead, handle: Option<UnitHandle>) -> i64 {
    t.with_unit(handle, |u| i64::from(u.id())).unwrap_or(-1)
}

fn point(x: f32, y: f32) -> String {
    format!("{x:.3},{y:.3}")
}

fn goal(
    fixture_owner: &crate::sim_world::WorldCell,
    goal: Option<GoalId>,
    sim_world: &mut ee_sim::World,
) -> Option<Goal> {
    Some(game::goal(fixture_owner, goal?, sim_world))
}

/// A goal as "<kind>:<its target>" (none: "none").
fn goal_text(
    fixture_owner: &crate::sim_world::WorldCell,
    handle: Option<GoalId>,
    sim_world: &mut ee_sim::World,
) -> String {
    let Some(g) = goal(fixture_owner, handle, sim_world) else { return "none".into() };
    let id = |unit: Option<UnitHandle>| unit.map_or(-1, |unit| crate::gamecpp::unit_id(unit, sim_world));
    match g {
        Goal::Gather(unit) => format!("gather:{}", id(unit)),
        Goal::Location([x, y]) => format!("location:{}", point(x, y)),
        Goal::Attack(unit) => format!("attack:{}", id(unit)),
        Goal::Ground([x, y]) => format!("ground:{}", point(x, y)),
        Goal::Patrol { to, .. } => format!("patrol:{}", id(to)),
        Goal::Build => "build".into(),
        Goal::Explore => "explore".into(),
        Goal::Other(kind) => format!("{}:-", kind.map_or(0, |kind| kind as i64)),
    }
}

fn queue_text(unit: UnitHandle, sim_world: &ee_sim::World) -> String {
    let queue = game::build_queue(unit, sim_world);
    if queue.is_empty() {
        return "queue:-".into();
    }
    let ids: Vec<String> =
        queue.iter().take(4).map(|&h| id_of(&WorldRead::borrowed(sim_world), h).to_string()).collect();
    format!("queue:{}", ids.join(","))
}

// ---- the verdicts (the physics thread, the world's write lock held)

fn judge(row: &mut OrderUnit, ok: bool, expected: String, found: String) {
    row.verdict = if ok { "ok" } else { "bad" }.into();
    row.expected = expected;
    row.found = found;
}

fn skip(row: &mut OrderUnit, why: &str, found: String) {
    row.verdict = "skip".into();
    row.expected = why.into();
    row.found = found;
}

fn judge_unchanged(
    fixture_owner: &crate::sim_world::WorldCell,
    row: &mut OrderUnit,
    goal_handle: Option<GoalId>,
    sim_world: &mut ee_sim::World,
) {
    let ok = goal_handle == row.goal;
    let (expected, found) = (
        format!("unchanged:{}", goal_text(fixture_owner, row.goal, sim_world)),
        goal_text(fixture_owner, goal_handle, sim_world),
    );
    judge(row, ok, expected, found);
}

fn judge_gather(fixture_owner: &crate::sim_world::WorldCell, s: &mut OrderState, sim_world: &mut ee_sim::World) {
    let target = unit_by_id(s.target, sim_world).map(|u| (u.key(), u.tile_or_far()));
    let (no_resource, queued_order) = (s.note == "no-resource", s.queued != 0);
    let target_id = s.target;
    for row in &mut s.units {
        let Some((handle, goal_handle, worker)) = own_complex(row.id, sim_world)
            .map(|u| (u.key(), order_goal(&u), is_living(&u) && is_citizen(&u) && u.commandable()))
        else {
            skip(row, "gone", "-".into());
            continue;
        };
        let found = goal_text(fixture_owner, goal_handle, sim_world);
        let Some(target) = target.filter(|_| !no_resource) else {
            judge_unchanged(fixture_owner, row, goal_handle, sim_world);
            continue;
        };
        if !worker {
            skip(row, "not-a-commandable-living-citizen", found);
            continue;
        }
        let (x, y) = target.1;
        let queued = queued_order && row.had_goal && !row.gathering_target;
        let ordered_goal = if queued { game::last_queued(handle, sim_world) } else { goal_handle };
        let got = goal_text(fixture_owner, ordered_goal, sim_world);
        let g = goal(fixture_owner, ordered_goal, sim_world);
        if game::can_get_to(handle, (x, y), sim_world) {
            let ok = g == Some(Goal::Gather(Some(target.0)));
            judge(row, ok, format!("gather:{target_id}"), got);
        } else {
            let ok = g == Some(Goal::Location([x as f32, y as f32]));
            judge(row, ok, format!("location:{}", point(x as f32, y as f32)), got);
        }
    }
}

fn judge_repair(fixture_owner: &crate::sim_world::WorldCell, s: &mut OrderState, sim_world: &mut ee_sim::World) {
    let target = unit_by_id(s.target, sim_world).map(|u| u.key());
    let (queued, target_id) = (s.queued != 0, s.target);
    for row in &mut s.units {
        let Some((handle, goal_handle, worker)) = own_complex(row.id, sim_world)
            .map(|u| (u.key(), order_goal(&u), is_living(&u) && is_citizen(&u) && u.commandable()))
        else {
            skip(row, "gone", "-".into());
            continue;
        };
        let Some(target) = target else {
            judge_unchanged(fixture_owner, row, goal_handle, sim_world);
            continue;
        };
        let found = queue_text(handle, sim_world);
        if !worker {
            skip(row, "not-a-commandable-living-citizen", found);
            continue;
        }
        let queue = game::build_queue(handle, sim_world);
        if queued {
            let ok = queue.contains(&Some(target));
            judge(row, ok, format!("queue-has:{target_id}"), found);
        } else {
            let ok = queue.first() == Some(&Some(target));
            judge(row, ok, format!("queue-first:{target_id}"), found);
        }
    }
}

fn judge_patrol(fixture_owner: &crate::sim_world::WorldCell, s: &mut OrderState, sim_world: &mut ee_sim::World) {
    let point_unit =
        if s.route_point >= 0 { own_complex(s.route_point, sim_world).map(|u| u.location()) } else { None };
    let (route, route_point) = (s.route, s.route_point);
    for row in &mut s.units {
        let Some((handle, goal_handle, path_point, taken, mobile, transport, can_patrol, detached)) =
            own_complex(row.id, sim_world).map(|u| {
                (
                    u.key(),
                    order_goal(&u),
                    unit_type(&u) == Some(known::unit::PATHPOINT),
                    is_living(&u) && in_some_slot(&u),
                    u.commandable() && is_mobile(&u),
                    is_transport_in_container(&u),
                    u.class().is_some_and(|c| c.unit_class().fields.can_patrol),
                    u.complex_fields().is_detached_from_ai,
                )
            })
        else {
            skip(row, "gone", "-".into());
            continue;
        };
        let found = goal_text(fixture_owner, goal_handle, sim_world);
        let Some(p) = point_unit.filter(|_| !path_point) else {
            judge_unchanged(fixture_owner, row, goal_handle, sim_world);
            continue;
        };
        if !taken {
            skip(row, "not-taken", found);
            continue;
        }
        if !mobile {
            judge_unchanged(fixture_owner, row, goal_handle, sim_world);
            continue;
        }
        if transport {
            skip(row, "transport-in-container", found);
            continue;
        }
        let g = goal(fixture_owner, goal_handle, sim_world);
        if !can_patrol && (!detached || !game::asks_for_patrol_points(handle, sim_world)) {
            let [x, y, _] = p;
            let ok = g == Some(Goal::Location([x, y]));
            judge(row, ok, format!("location:{}", point(x, y)), found);
        } else {
            let ok = matches!(g, Some(Goal::Patrol { route: on, .. }) if on == route);
            judge(row, ok, format!("patrol-route-of:{route_point}"), found);
        }
    }
}

fn judge_attack_ground(fixture_owner: &crate::sim_world::WorldCell, s: &mut OrderState, sim_world: &mut ee_sim::World) {
    let (x, y) = (s.x, s.y);
    for row in &mut s.units {
        let Some((goal_handle, taken, attacker, transport)) = own_complex(row.id, sim_world).map(|u| {
            (
                order_goal(&u),
                is_living(&u) && in_some_slot(&u),
                can_attack_ground(&u) && u.commandable(),
                is_transport_in_container(&u),
            )
        }) else {
            skip(row, "gone", "-".into());
            continue;
        };
        let found = goal_text(fixture_owner, goal_handle, sim_world);
        if !taken {
            skip(row, "not-taken", found);
            continue;
        }
        if !attacker {
            judge_unchanged(fixture_owner, row, goal_handle, sim_world);
            continue;
        }
        if transport {
            skip(row, "transport-in-container", found);
            continue;
        }
        let ok = goal(fixture_owner, goal_handle, sim_world) == Some(Goal::Ground([x, y]));
        judge(row, ok, format!("ground:{}", point(x, y)), found);
    }
}

fn judge_move(fixture_owner: &crate::sim_world::WorldCell, s: &mut OrderState, sim_world: &mut ee_sim::World) {
    for row in &mut s.units {
        let Some((goal_handle, living_mobile)) = own_complex(row.id, sim_world).map(|u| {
            (order_goal(&u), is_living(&u) && u.commandable() && is_mobile(&u) && !is_transport_in_container(&u))
        }) else {
            skip(row, "gone", "-".into());
            continue;
        };
        let found = goal_text(fixture_owner, goal_handle, sim_world);
        if !living_mobile {
            skip(row, "not-a-commandable-living-mobile-unit", found);
            continue;
        }
        let ok = matches!(goal(fixture_owner, goal_handle, sim_world), Some(Goal::Location(_)));
        judge(row, ok, "location".into(), found);
    }
}

/// The physics thread calls this with the world's write lock held. Only
/// messages from the local player can satisfy the order.
pub(super) fn message(
    fixture_owner: &crate::sim_world::WorldCell,
    msg: &crate::lle::nemsg::NetMessage,
    local: bool,
    phase: MessagePhase,
    sim_world: &mut ee_sim::World,
) {
    use crate::gamecpp::mrecord::field;
    let kind = crate::lle::nemsg::message_type(msg);
    let mut state = fixture_owner.fixture_orders.lock();
    let Some(s) = state.as_deref_mut() else { return };
    if !s.phase.pending() || !local {
        return;
    }
    if kind.game() != s.kind_type {
        if phase == MessagePhase::Before && s.others.len() < 200 {
            s.others.push_str(&format!(" {}", kind.byte()));
        }
        return;
    }
    let number = |index| i64::from(i32::from_le_bytes(field(msg, index)));
    let float = |index| f32::from_le_bytes(field(msg, index));
    if phase == MessagePhase::Before {
        s.phase = Phase::Executing;
        s.units.clear();
        match s.kind {
            OrderKind::Gather | OrderKind::Repair | OrderKind::RepairQueued => {
                s.target = number(1); // the target, queued
                s.queued = i32::from(field::<1>(msg, 2)[0] != 0);
            }
            OrderKind::Patrol => s.target = number(1),
            OrderKind::AttackGround => {
                s.x = float(1); // x, y
                s.y = float(2);
            }
            OrderKind::Move => {}
        }
        let target =
            if s.target >= 0 { unit_by_id(s.target, sim_world).map(|u| (u.key(), u.resource_amount())) } else { None };
        if s.kind == OrderKind::Gather && target.is_some_and(|u| u.1 <= 0) {
            s.note = "no-resource".into();
        }
        let group = game::active_group(sim_world);
        for &h in group.iter().flatten() {
            let Some((id, g)) = UnitView::from_world_handle(sim_world, h).map(|u| (i64::from(u.id()), order_goal(&u)))
            else {
                continue;
            };
            let gathering =
                target.is_some_and(|tu| goal(fixture_owner, g, sim_world) == Some(Goal::Gather(Some(tu.0))));
            let row =
                OrderUnit { id, goal: g, had_goal: g.is_some(), gathering_target: gathering, ..Default::default() };
            if !s.units.iter().any(|r| r.id == row.id) {
                s.units.push(row);
            }
        }
        let first = group.as_ref().and_then(|g| g.first().copied());
        if let Some(first) = first.filter(|_| s.kind == OrderKind::Patrol && s.target == -1) {
            // EEMPatrol(-1): the first unit's nearest town's route
            let nearest = game::nearest_route(fixture_owner, first, sim_world);
            if let Some((point, route)) = nearest.filter(|nearest| nearest.0 >= 0) {
                s.route_point = point;
                s.route = route;
            }
            if s.route_point < 0 {
                s.note = "no-route".into();
            }
        }
        return;
    }
    if s.phase != Phase::Executing {
        return;
    }
    match s.kind {
        OrderKind::Gather => judge_gather(fixture_owner, s, sim_world),
        OrderKind::Repair | OrderKind::RepairQueued => judge_repair(fixture_owner, s, sim_world),
        OrderKind::Patrol => judge_patrol(fixture_owner, s, sim_world),
        OrderKind::AttackGround => judge_attack_ground(fixture_owner, s, sim_world),
        OrderKind::Move => judge_move(fixture_owner, s, sim_world),
    }
    s.route = None; // never used after this
    s.phase = Phase::Judged;
}

// ---- the input (the order's own thread, without the World)

fn pointer(owner: &crate::sim_world::WorldCell, x: f32, y: f32) {
    game::mouse_set(owner, x, y);
    host::ui_update();
}

/// A press and release of a mouse button (1 left, 3 right) at (x, y), Shift held around it when asked.
fn click(fixture_owner: &crate::sim_world::WorldCell, x: f32, y: f32, button: i64, shift: bool) {
    const LEFT_SHIFT: i64 = 0x2a; // DIK_LSHIFT

    // Let the UI acquire the world between the press and release.
    fixture_owner.command(|_| pointer(fixture_owner, x, y));
    host::sleep_ms(300);
    if shift {
        host::input(host::EE_FIXTURE_KEY_DOWN, LEFT_SHIFT);
        host::sleep_ms(150);
    }
    host::mouse_button(button, true);
    host::sleep_ms(200);
    host::mouse_button(button, false);
    host::sleep_ms(300);
    if shift {
        host::input(host::EE_FIXTURE_KEY_UP, LEFT_SHIFT);
    }
}

fn diag(text: &str) {
    host::stderr(&format!("TEST UI order diag {text}\n"));
}

/// The camera's focus and target (tiles).
fn camera_text(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> String {
    let c = game::camera(fixture_owner, sim_world).unwrap_or_default();
    format!("camera {:.2},{:.2} target {:.2},{:.2}", c.focus[0], c.focus[1], c.end[0], c.end[1])
}

type Point = (f32, f32);

/// Every grid point (12 pixels apart) of the game view where the picker finds each unit, in scan order (`prefer`:
/// PickUnit's resource preference, as the click will pass it); the points with no unit in the second list.
fn scan(
    fixture_owner: &crate::sim_world::WorldCell,
    prefer: bool,
    sim_world: &mut ee_sim::World,
) -> (BTreeMap<i64, Vec<Point>>, Vec<Point>) {
    let view = game::view_rect(fixture_owner);
    let mut points: BTreeMap<i64, Vec<Point>> = BTreeMap::new();
    let mut empty = Vec::new();
    let step = 12.0f32;
    let mut y = view.top + 24.0;
    while y < view.bottom - 24.0 {
        let mut x = view.left + 24.0;
        while x < view.right - 24.0 {
            match game::pick(fixture_owner, (x, y), prefer, sim_world) {
                None => empty.push((x, y)),
                Some(id) => points.entry(id).or_default().push((x, y)),
            }
            x += step;
        }
        y += step;
    }
    (points, empty)
}

/// A unit's grid points ordered for the click: nearest their centroid first (the first point a scan meets is the
/// edge of the unit's hit area, where a pixel of motion changes what a click there picks).
pub fn click_order(points: &[Point]) -> Vec<Point> {
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for p in points {
        cx += p.0;
        cy += p.1;
    }
    cx /= points.len() as f32;
    cy /= points.len() as f32;
    let mut order: Vec<(f32, usize)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (dx, dy) = (p.0 - cx, p.1 - cy);
            (dx * dx + dy * dy, i)
        })
        .collect();
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    order.iter().map(|&(_, i)| points[i]).collect()
}

/// The local player's selected group (the UI's) equals `ids` (as sets).
fn selected(worker: &'static crate::sim_world::WorldCell, ids: &[i64]) -> bool {
    let group = {
        let _scope = crate::sim_world::WorldScope::read_session(worker);
        worker.inspect(std::panic::Location::caller(), |world| {
            let token = WorldRead::borrowed(world);
            let mut group = Vec::new();
            if let Some(g) =
                WorldView::from_world(world).and_then(|w| w.current_player()).and_then(|p| p.selected_group(&token))
            {
                for i in 0..g.len() {
                    if let Some(unit) = g.unit_key(i) {
                        group.push(id_of(&token, Some(unit)));
                    }
                }
            }
            group
        })
    };
    let (mut group, mut wanted) = (group, ids.to_vec());
    group.sort_unstable();
    wanted.sort_unstable();
    group == wanted
}

#[derive(Clone, Debug)]
struct OrderPlan {
    units: Vec<i64>,
    /// the target's point (gather, repair, move) or the ground point (attack)
    click: Point,
    /// the click points to try, best first
    candidates: Vec<Point>,
    target: i64,
    /// repair: the building to damage
    damage: i64,
    refusal: Option<&'static str>,
    /// gather with nothing in view: the nearest resource the group can gather, and its tile
    scout: i64,
    scout_at: (i64, i64),
    /// repair with none of the player's buildings in view: one of them, and its tile
    home: i64,
    home_at: (i64, i64),
}

impl Default for OrderPlan {
    fn default() -> OrderPlan {
        OrderPlan {
            units: Vec::new(),
            click: (0.0, 0.0),
            candidates: Vec::new(),
            target: -1,
            damage: -1,
            refusal: None,
            scout: -1,
            scout_at: (0, 0),
            home: -1,
            home_at: (0, 0),
        }
    }
}

// Order probes can call back into the simulation. Release the list borrow first.
fn player_unit_ids(p: &PlayerView, sim_world: &ee_sim::World) -> Vec<i64> {
    let mut ids = Vec::new();
    crate::gamecpp::records::visit_player_units(p, |_, u| ids.push(i64::from(u.id())), sim_world);
    ids
}

/// Repair: a building the repair could target were it in view, into `plan.home`: the town centre first, else the
/// capitol, else the first one in the player's list.
fn home_building(player: &PlayerView, plan: &mut OrderPlan, sim_world: &ee_sim::World) {
    let mut rank = 3;
    for id in player_unit_ids(player, sim_world) {
        let Some(u) = own_complex(id, sim_world) else { continue };
        if !u.class().is_some_and(|c| c.land_building()) || !u.is_built() || !is_living(&u) || max_hit_points(&u) < 2 {
            continue;
        }
        let Some(at) = u.tile_xy() else { continue };
        let unit_rank = match unit_type(&u) {
            Some(known::unit::B_TOWN_CENTER) => 0,
            Some(known::unit::B_CAPITOL) => 1,
            _ => 2,
        };
        if unit_rank >= rank {
            continue;
        }
        rank = unit_rank;
        plan.home = i64::from(u.id());
        plan.home_at = at;
    }
}

fn can_gather(worker: UnitHandle, unit: &UnitView, tile: (i64, i64), visible: bool, world: &ee_sim::World) -> bool {
    ee_sim::units::eu_body::gather_class_in(world, (Some(worker), Some(unit.key())), tile, (visible, false)).is_some()
}

fn seen_by(scope: &crate::sim_world::WorldScope, unit: &UnitView, player: &PlayerView, world: &ee_sim::World) -> bool {
    scope.owner.is_some_and(|owner| {
        ee_sim::combat::cg_query::is_seen_by_for(owner, Some(unit.key()), Some(player.key()), true, world)
    })
}

/// Gather: the world player's resource nearest `worker` that it could gather were its tile in view and that it can
/// reach, into `plan.scout`.
fn scout_target(header: Header, worker: (UnitHandle, (i64, i64)), plan: &mut OrderPlan, sim_world: &mut ee_sim::World) {
    let mut best = -1i64;
    let Some(nature) = header.of(sim_world).in_arena(sim_world).player(0) else { return };
    let (wx, wy) = worker.1;
    let mut targets = Vec::new();
    crate::gamecpp::records::visit_player_units(&nature, |_, u| targets.extend(u.unit_id()), sim_world);
    for id in targets {
        let Some(u) = UnitView::from_world_id(sim_world, id) else { continue };
        let Some((x, y)) = u.tile_xy() else { continue };
        let target_id = i64::from(u.id());
        if !u.valid()
            || u.resource_amount() <= 0
            || u.class().map(|c| c.family()).unwrap_or_default() == known::family::ANIMAL
            || !can_gather(worker.0, &u, (x, y), true, sim_world)
            || !game::can_get_to(worker.0, (x, y), sim_world)
        {
            continue;
        }
        let (dx, dy) = (x - wx, y - wy);
        let distance = dx * dx + dy * dy;
        if best >= 0 && distance >= best {
            continue;
        }
        best = distance;
        plan.scout = target_id;
        plan.scout_at = (x, y);
    }
}

/// Chooses the units, the target and the click point (the world's read lock held).
fn choose(
    fixture_owner: &crate::sim_world::WorldCell,
    scope: &crate::sim_world::WorldScope,
    kind: OrderKind,
    plan: &mut OrderPlan,
    sim_world: &mut ee_sim::World,
) {
    let Some(world) = scope.header() else { return };
    let Some(player) = world.of(sim_world).in_arena(sim_world).current_player() else {
        plan.refusal = Some("no-player");
        return;
    };
    let (mut citizens, mut mobile, mut others, mut ground) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for id in player_unit_ids(&player, sim_world) {
        let Some(u) = own_complex(id, sim_world) else { continue };
        if !is_living(&u)
            || !u.is_built()
            || !u.commandable()
            || unit_type(&u) == Some(known::unit::PATHPOINT)
            || u.tile_xy().is_none()
        {
            continue;
        }
        if !is_mobile(&u) {
            continue;
        }
        let id = i64::from(u.id());
        mobile.push(id);
        if is_citizen(&u) {
            citizens.push(id);
        } else {
            others.push(id);
        }
        if can_attack_ground(&u) {
            ground.push(id);
        }
    }
    let (group, limit) = match kind {
        OrderKind::Patrol | OrderKind::Move => (if others.is_empty() { &mobile } else { &others }, 6),
        OrderKind::AttackGround => (&ground, 4),
        OrderKind::Gather | OrderKind::Repair | OrderKind::RepairQueued => (&citizens, 4),
    };
    plan.units.extend(group.iter().take(limit));
    if plan.units.is_empty() {
        plan.refusal = Some("no-unit");
        return;
    }
    if kind == OrderKind::Patrol {
        return;
    }
    let (points, empty) = scan(fixture_owner, kind.targeted(), sim_world);
    let Some(player) = world.of(sim_world).in_arena(sim_world).current_player() else {
        plan.refusal = Some("no-player");
        return;
    };
    if kind == OrderKind::Gather {
        let Some(worker) = own_complex(plan.units[0], sim_world).map(|u| (u.key(), u.tile_or_far())) else { return };
        for (&id, at) in &points {
            let Some(u) = unit_by_id(id, sim_world) else { continue };
            let owner = u.player();
            if owner.map(|p| p.key()) == Some(player.key())
                || owner.map_or(0, |p| p.id()) != 0
                || u.resource_amount() <= 0
                || u.class().map(|c| c.family()).unwrap_or_default() == known::family::ANIMAL
                || !seen_by(scope, &u, &player, sim_world)
                || !{
                    let (x, y) = u.tile_or_far();
                    can_gather(worker.0, &u, (x, y), false, sim_world)
                }
            {
                continue;
            }
            plan.target = id;
            plan.candidates = click_order(at);
            plan.click = plan.candidates[0];
            if u.class().is_some_and(|c| c.tree()) {
                break; // a tree first, else the first resource found
            }
        }
        if plan.target < 0 {
            plan.refusal = Some("no-target");
            scout_target(world, worker, plan, sim_world);
        }
    } else if matches!(kind, OrderKind::Repair | OrderKind::RepairQueued) {
        for (&id, at) in &points {
            let Some(u) = own_complex(id, sim_world) else { continue };
            if u.player().map(|p| p.key()) != Some(player.key())
                || !u.class().is_some_and(|c| c.land_building())
                || !u.is_built()
                || !is_living(&u)
                || max_hit_points(&u) < 2
            {
                continue;
            }
            plan.target = id;
            plan.candidates = click_order(at);
            plan.click = plan.candidates[0];
            if u.hit_points() < max_hit_points(&u) {
                break; // a damaged one first
            }
        }
        if plan.target < 0 {
            plan.refusal = Some("no-target");
            home_building(&player, plan, sim_world);
        } else {
            plan.damage = plan.target;
        }
    } else {
        // attack ground, move: a point in view with no unit under it, on a tile the player sees
        let Some(first) = own_complex(plan.units[0], sim_world) else { return };
        let first_handle = first.key();
        let min: f32 = first.class().map_or(0.0, |c| c.unit_class().fields.min_range);
        for i in 0..empty.len() {
            let k = i.wrapping_mul(7919) % empty.len(); // spread over the view, not its first row
            let at = empty[k];
            let Some(ground) = game::seen_point(fixture_owner, at, sim_world) else { continue };
            if kind == OrderKind::AttackGround
                && game::distance_squared(fixture_owner, first_handle, ground, sim_world) < min * min
            {
                continue;
            }
            if plan.target < 0 {
                plan.click = at;
            }
            plan.target = 0;
            plan.candidates.push(at);
            if plan.candidates.len() >= 16 {
                break;
            }
        }
        if plan.target < 0 {
            plan.refusal = Some("no-point");
        }
        plan.target = -1;
    }
}

fn choose_locked(kind: OrderKind, worker: &'static crate::sim_world::WorldCell) -> OrderPlan {
    let mut plan = OrderPlan::default();
    worker.command(|sim_world| {
        let mut scope = crate::sim_world::WorldScope::outputs(sim_world);
        scope.owner = Some(worker);
        choose(worker, &scope, kind, &mut plan, sim_world)
    });
    plan
}

/// The camera's focus and its move's target both at tile (x, y)'s centre (EEACenterCamera's point).
fn camera_at(fixture_owner: &crate::sim_world::WorldCell, x: i64, y: i64, sim_world: &mut ee_sim::World) -> bool {
    let near = |at: &[f32]| (at[0] - (x as f32 + 0.5)).abs() < 0.05 && (at[1] - (y as f32 + 0.5)).abs() < 0.05;
    game::camera(fixture_owner, sim_world).is_some_and(|c| near(&c.focus) && near(&c.end))
}

/// The camera centred on tile (x, y), then the plan chosen from the new view: wait (at most 10 s each) for the camera
/// to reach the tile, then for two scans 250 ms apart to agree on the target and its point.
fn centre_and_choose(kind: OrderKind, (x, y): (i64, i64), worker: &'static crate::sim_world::WorldCell) -> OrderPlan {
    worker.command(|sim_world| game::center_camera((x, y), sim_world));
    let mut arrived = false;
    for _ in 0..200 {
        if arrived {
            break;
        }
        host::sleep_ms(50);
        arrived = worker.command(|sim_world| camera_at(worker, x, y, sim_world));
    }
    let mut last = OrderPlan::default();
    let mut scans = 0;
    while scans < 40 {
        host::sleep_ms(250);
        let plan = choose_locked(kind, worker);
        let same = scans > 0 && plan.target >= 0 && plan.target == last.target && plan.click == last.click;
        last = plan;
        if same {
            break;
        }
        scans += 1;
    }
    let camera = worker.command(|sim_world| camera_text(worker, sim_world));
    diag(&format!(
        "centred on {x},{y}: arrived {}; {} scans; target {} at {:.0},{:.0} ({} points); {camera}",
        i32::from(arrived),
        scans + 1,
        last.target,
        last.click.0,
        last.click.1,
        last.candidates.len()
    ));
    last
}

/// Gather with no resource in view: the group selected and sent to the nearest resource until the player sees its
/// tile (at most 60 s); then the group halted where it stands, the camera centred on the resource and the plan chosen
/// again from the new view.
fn scout(kind: OrderKind, plan: &mut OrderPlan, worker: &'static crate::sim_world::WorldCell) {
    worker.fixture_orders.note("scouting");
    let (target, (x, y)) = (plan.scout, plan.scout_at);
    let worker_id = plan.units[0];
    let units = plan.units.clone();
    worker.command(|_| game::send(Message::Select(&units)));
    let mut is_selected = false;
    for _ in 0..40 {
        if is_selected {
            break;
        }
        host::sleep_ms(150);
        is_selected = selected(worker, &units);
    }
    if is_selected {
        worker.command(|_| game::send(Message::Walk(x as f32 + 0.5, y as f32 + 0.5)));
    }
    let mut seen = false;
    for _ in 0..120 {
        if !is_selected || seen {
            break;
        }
        host::sleep_ms(500);
        seen = worker.command(|sim_world| {
            let mut scope = crate::sim_world::WorldScope::outputs(sim_world);
            scope.owner = Some(worker);
            let unit = unit_by_id(target, sim_world);
            let worker = own_complex(worker_id, sim_world);
            let player = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).current_player());
            match (unit, worker, player) {
                (Some(u), Some(w), Some(p)) => {
                    u.resource_amount() > 0
                        && seen_by(&scope, &u, &p, sim_world)
                        && can_gather(w.key(), &u, (x, y), false, sim_world)
                }
                _ => false,
            }
        });
    }
    let mut next = OrderPlan::default();
    if seen {
        let halted = select_group(&units, worker);
        if halted {
            worker.command(|_| game::send(Message::Halt));
        }
        let mut idle = false;
        for _ in 0..100 {
            if !halted || idle {
                break;
            }
            host::sleep_ms(100);
            idle = worker.command(|sim_world| {
                units.iter().all(|&id| {
                    crate::gamecpp::records::read_unit_in(
                        order_key(id, sim_world),
                        |world, u| Some(!is_own_complex(world, u) || u.complex.goal_state.is_none()),
                        sim_world,
                    )
                    .unwrap_or(true)
                })
            });
        }
        let (wx, wy) = worker.command(|sim_world| {
            crate::gamecpp::records::read_unit_in(
                order_key(worker_id, sim_world),
                |world, u| is_own_complex(world, u).then(|| u.rts.tile_or_far().map(i64::from).into()),
                sim_world,
            )
            .unwrap_or((-1, -1))
        });
        diag(&format!(
            "scout {target} at {x},{y} seen: halted {} idle {}, the worker at {wx},{wy}",
            i32::from(halted),
            i32::from(idle)
        ));
        next = centre_and_choose(kind, (x, y), worker);
    } else {
        diag(&format!("scout {target} at {x},{y}: selected {}, not seen", i32::from(is_selected)));
    }
    if !is_selected {
        next.refusal = Some("not-selected");
    } else if !seen {
        next.refusal = Some("scout-unseen"); // not a skip: the driver fails the step with this note
    } else if next.target < 0 {
        next.refusal = Some("scout-no-pick");
    }
    next.scout = -1;
    *plan = next;
    worker.fixture_orders.note("-");
}

/// Repair with none of the player's buildings in view: the camera centred on the building home_building found and the
/// plan chosen again from the new view.
fn home(kind: OrderKind, plan: &mut OrderPlan, worker: &'static crate::sim_world::WorldCell) {
    worker.fixture_orders.note("home");
    let mut next = centre_and_choose(kind, plan.home_at, worker);
    if next.target < 0 {
        next.refusal = Some("home-no-pick"); // not a skip: the driver fails the step with this note
    }
    next.home = -1;
    let homed = next.refusal.is_none();
    *plan = next;
    worker.fixture_orders.note(if homed { "homed" } else { "-" }); // kept through the verdict: the driver logs it
}

/// The group selected (EEMSelectTheseUnits unless it already is) -> whether the UI's selection matches.
fn select_group(units: &[i64], worker: &'static crate::sim_world::WorldCell) -> bool {
    if selected(worker, units) {
        return true;
    }
    worker.command(|_| game::send(Message::Select(units)));
    for _ in 0..40 {
        host::sleep_ms(150);
        if selected(worker, units) {
            return true;
        }
    }
    false
}

/// A late reply to a timed-out click must never confirm a later click.
fn marker() -> (impl FnOnce() + Send + 'static, mpsc::Receiver<()>) {
    let (reply, arrived) = mpsc::channel();
    (
        move || {
            let _ = reply.send(());
        },
        arrived,
    )
}

fn ui_round_trip() -> bool {
    let (mark, arrived) = marker();
    crate::sim_driver::sed_run::post_call(mark);
    arrived.recv_timeout(Duration::from_secs(5)).is_ok()
}

/// The index of the game form's control under the pointer (-1: none, the game view).
fn pointer_over_view(owner: &crate::sim_world::WorldCell) -> Option<i64> {
    crate::iced_ui::fixture_mouseover(owner)
}

/// The click point checked just before the click: the pointer there taken by the UI (two round trips), the game view
/// under it (not the HUD's panels), and the picker giving the target there (no unit at all for a move or the ground).
/// The plan's candidates are tried best first, then the target's points from a new scan, three rounds at most.
fn verify_click(kind: OrderKind, plan: &mut OrderPlan, worker: &'static crate::sim_world::WorldCell) -> bool {
    let targeted = kind.targeted();
    let mut candidates = plan.candidates.clone();
    let mut tried = 0;
    for round in 0..3 {
        if round > 0 {
            host::sleep_ms(500);
            candidates = if targeted {
                let (points, _) = worker.command(|sim_world| scan(worker, true, sim_world));
                points.get(&plan.target).map(|p| click_order(p)).unwrap_or_default()
            } else {
                choose_locked(kind, worker).candidates
            };
        }
        for (i, &at) in candidates.iter().take(8).enumerate() {
            tried += 1;
            worker.command(|_| pointer(worker, at.0, at.1));
            let trip = ui_round_trip() && ui_round_trip();
            let over = pointer_over_view(worker);
            let (good, pick) = worker.command(|sim_world| {
                let pick = game::pick(worker, at, targeted, sim_world);
                let good = if targeted {
                    pick == Some(plan.target)
                } else {
                    pick.is_none() && game::pick(worker, at, true, sim_world).is_none()
                };
                (good, pick.unwrap_or(-1))
            });
            if over != Some(-1) || !good {
                if i == 0 {
                    diag(&format!(
                        "click kind {kind}: {:.0},{:.0} refused: UI round trip {}, control {over:?} under the pointer, picks {pick}",
                        at.0,
                        at.1,
                        i32::from(trip)
                    ));
                }
                continue;
            }
            if tried > 1 {
                diag(&format!(
                    "click kind {kind}: point {:.0},{:.0} after {tried} tried (the first was {:.0},{:.0})",
                    at.0, at.1, plan.click.0, plan.click.1
                ));
            }
            plan.click = at;
            return true;
        }
    }
    diag(&format!(
        "click kind {kind}: no point verified ({tried} tried); target {} at {:.0},{:.0}",
        plan.target, plan.click.0, plan.click.1
    ));
    false
}

fn target_tile(id: i64, sim_world: &ee_sim::World) -> Option<(i64, i64)> {
    crate::gamecpp::records::read_unit_in(
        order_key(id, sim_world),
        |_, u| Some(u.rts.tile_xy?.map(i64::from).into()),
        sim_world,
    )
}

/// The order's input (the click on the plan's point, verified first; or the status button, then the ground point)
/// and the wait for its message's verdict (at most 10 s) -> the phase then (2: no message executed).
fn send_order(
    kind: OrderKind,
    plan: &mut OrderPlan,
    button: Point,
    worker: &'static crate::sim_world::WorldCell,
) -> Phase {
    if kind != OrderKind::Patrol && !verify_click(kind, plan, worker) && plan.target > 0 {
        // no point of the target outside the HUD: the camera centred on it, as the retry does, and the plan's point
        // chosen there
        if let Some((x, y)) = worker.command(|sim_world| target_tile(plan.target, sim_world)) {
            let next = centre_and_choose(kind, (x, y), worker);
            if next.target == plan.target {
                plan.click = next.click;
                plan.candidates = next.candidates;
                verify_click(kind, plan, worker);
            }
        }
    }
    match kind {
        OrderKind::Gather | OrderKind::Repair | OrderKind::Move => click(worker, plan.click.0, plan.click.1, 3, false),
        OrderKind::RepairQueued => click(worker, plan.click.0, plan.click.1, 3, true),
        OrderKind::Patrol => click(worker, button.0, button.1, 1, false),
        OrderKind::AttackGround => {
            click(worker, button.0, button.1, 1, false);
            host::sleep_ms(400);
            click(worker, plan.click.0, plan.click.1, 1, false);
        }
    }
    let mut phase = Phase::Waiting;
    for _ in 0..100 {
        if !phase.pending() {
            break;
        }
        host::sleep_ms(100);
        phase = worker.fixture_orders.active(|s| s.phase);
    }
    let others = worker.fixture_orders.active(|s| s.others.clone());
    diag(&format!(
        "click kind {kind}: phase {}; the local player's other messages meanwhile:{}",
        phase.number(),
        if others.is_empty() { " none" } else { &others }
    ));
    phase
}

/// TEST ONLY: the building damaged to half its maximum (no game message does it).
fn damage(id: i64, owner: &crate::sim_world::WorldCell) {
    owner.command(|sim_world| {
        let handle = crate::gamecpp::map::unit_by_id(id as u32, sim_world);
        let half = crate::gamecpp::records::read_unit_in(
            crate::gamecpp::records::UnitKey::of(handle),
            |world, u| {
                if !is_own_complex(world, u) {
                    return None;
                }
                let stats = world.upgrade(u.unit.stats);
                Some(stats.map_or(0, |s| s.fields.max_hit_points as i64) / 2)
            },
            sim_world,
        );
        if let Some(half) = half {
            crate::gamecpp::records::with_unit_mut_in(
                handle,
                |u| {
                    if i64::from(u.unit.hit_points) > half {
                        u.unit.hit_points = half as i32;
                    }
                },
                sim_world,
            );
        }
    });
}

/// The retry after a click that gave no message: the camera centred on the target's tile, the view scanned and the
/// plan chosen again, the group selected again, the button found again -> the refusal (None: ready).
fn retry_plan(
    kind: OrderKind,
    plan: &mut OrderPlan,
    button: &mut Point,
    worker: &'static crate::sim_world::WorldCell,
) -> Option<&'static str> {
    worker.fixture_orders.note("retry");
    let at = if plan.target >= 0 { worker.command(|sim_world| target_tile(plan.target, sim_world)) } else { None };
    let next = if let Some(at) = at {
        centre_and_choose(kind, at, worker)
    } else {
        host::sleep_ms(1500); // frames drawn from the new view fill the picker
        choose_locked(kind, worker)
    };
    diag(&format!(
        "retry kind {kind}: target was {} at {at:?}; new target {} at {:.0},{:.0} refusal {}",
        plan.target,
        next.target,
        next.click.0,
        next.click.1,
        next.refusal.unwrap_or("-")
    ));
    if next.refusal.is_some() {
        return Some("retry-no-pick");
    }
    if next.damage >= 0 && next.damage != plan.damage {
        damage(next.damage, worker); // as the first damage
    }
    *plan = next;
    if !select_group(&plan.units, worker) {
        return Some("not-selected");
    }
    host::sleep_ms(800); // the group panel shows the selection's buttons
    if let Some(command) = kind.button() {
        match crate::iced_ui::fixture_command_center(command) {
            Some(b) => *button = b,
            None => return Some("no-button"),
        }
    }
    worker.fixture_orders.note("retried"); // kept through the verdict: the driver logs it
    None
}

fn refused(orders: &Orders, kind: OrderKind, seq: u64, note: &str) {
    orders.refuse(note);
    host::stderr(&format!("TEST UI order-refused order control {kind} value 0 on form 0 (seq {seq}, top form 0)\n"));
}

fn run(seq: u64, kind: OrderKind, worker: &'static crate::sim_world::WorldCell) {
    // the clicks go into the mouse device, which drops them all while the window is without the focus
    if ee_base::input::system::mouse().is_some_and(|mouse| mouse.is_suspended()) {
        refused(&worker.fixture_orders, kind, seq, "mouse-suspended");
        return;
    }
    let mut plan = choose_locked(kind, worker);
    let camera = worker.command(|world| camera_text(worker, world));
    diag(&format!(
        "plan kind {kind}: units {} target {} at {:.0},{:.0} scout {} home {} refusal {}; {camera}",
        plan.units.len(),
        plan.target,
        plan.click.0,
        plan.click.1,
        plan.scout,
        plan.home,
        plan.refusal.unwrap_or("-")
    ));
    if kind == OrderKind::Gather && plan.target < 0 && plan.scout >= 0 {
        scout(kind, &mut plan, worker);
    }
    if matches!(kind, OrderKind::Repair | OrderKind::RepairQueued) && plan.target < 0 && plan.home >= 0 {
        home(kind, &mut plan, worker);
    }
    if let Some(refusal) = plan.refusal {
        refused(&worker.fixture_orders, kind, seq, refusal);
        return;
    }
    if plan.damage >= 0 {
        damage(plan.damage, worker);
    }
    worker.command(|_| game::send(Message::Select(&plan.units)));
    let mut is_selected = false;
    for _ in 0..40 {
        if is_selected {
            break;
        }
        host::sleep_ms(150);
        is_selected = selected(worker, &plan.units);
    }
    if !is_selected {
        refused(&worker.fixture_orders, kind, seq, "not-selected");
        return;
    }
    host::sleep_ms(800); // the group panel shows the selection's buttons
    let mut button = (0.0f32, 0.0f32);
    if let Some(command) = kind.button() {
        match crate::iced_ui::fixture_command_center(command) {
            Some(b) => button = b,
            None => {
                refused(&worker.fixture_orders, kind, seq, "no-button");
                return;
            }
        }
    }
    worker.fixture_orders.active(|s| {
        s.kind_type = Some(kind.message());
        s.phase = Phase::Waiting;
    });
    let mut phase = send_order(kind, &mut plan, button, worker);
    let mut retry = None;
    if phase.pending() {
        // no message: once more from a fresh view (the hook stays armed: a late message counts)
        retry = retry_plan(kind, &mut plan, &mut button, worker);
        phase = worker.fixture_orders.active(|s| s.phase);
        if phase.pending() && retry.is_none() {
            phase = send_order(kind, &mut plan, button, worker);
        }
    }
    if phase.pending() {
        worker.fixture_orders.refuse(retry.unwrap_or("no-message"));
        host::stderr(&format!(
            "TEST UI order-refused order control {kind} value 0 on form 0 (seq {seq}, top form 0)\n"
        ));
    } else {
        host::stderr(&format!("TEST UI order-done order control {kind} value 0 on form 0 (seq {seq}, top form 0)\n"));
    }
}

/// The order command (from the poll) -> its verdict; the order runs on a thread of its own.
pub fn start(
    seq: u64,
    number: u64,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> &'static str {
    let need = host::EE_FIXTURE_STATE_MOUSE | host::EE_FIXTURE_STATE_PHYSICS | host::EE_FIXTURE_STATE_LOCK;
    let Some(kind) = OrderKind::parse(number) else { return "rejected" };
    if host::state(worker, sim_world) & need != need {
        return "rejected";
    }
    let Some(running) = worker.fixture_orders.begin(seq, kind) else { return "order-busy" };
    std::thread::spawn(move || {
        run(seq, kind, worker);
        drop(running);
    });
    "order-started"
}

/// `pickselect <form> <type> 0`: a left click on the local player's own built unit of class type `wanted`
/// (0x29 the capitol, 0x23 the town centre) where the game's own picker finds it in the game view, at its grid point
/// nearest its centroid (as an order's click), through the platform's events: the game selects it as a player's click
/// does. On a thread of its own (the scan takes the world's read lock) ->
/// "pick-started", or "rejected" without a game; the thread writes "TEST UI pickselect <id> at <x> <y>" or
/// "TEST UI pickselect none" to stderr. The selection's telemetry (boxsel's "selinfo") tells what was selected.
pub fn pick_select(
    wanted: u64,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> &'static str {
    let need = host::EE_FIXTURE_STATE_MOUSE | host::EE_FIXTURE_STATE_PHYSICS | host::EE_FIXTURE_STATE_LOCK;
    if host::state(worker, sim_world) & need != need {
        return "rejected";
    }
    std::thread::spawn(move || {
        let found = worker.command(|sim_world| {
            let (points, _) = scan(worker, false, sim_world);
            points.into_iter().find_map(|(id, at)| {
                let matches = crate::gamecpp::records::read_unit_in(
                    order_key(id, sim_world),
                    |world, u| {
                        let kind = u
                            .unit
                            .unit_class
                            .and_then(|id| world.class(id))
                            .map_or(u64::MAX, |c| c.fields.unit_type.raw() as u64);
                        Some(
                            is_own_complex(world, u)
                                && kind == wanted
                                && u.complex.is_built
                                && u.rts.is_valid
                                && u.unit.hit_points > 0,
                        )
                    },
                    sim_world,
                )?;
                matches.then(|| (id, click_order(&at)[0]))
            })
        });
        match found {
            Some((id, (x, y))) => {
                host::stderr(&format!("TEST UI pickselect {id} at {x:.0} {y:.0}\n"));
                click(worker, x, y, 1, false);
            }
            None => host::stderr("TEST UI pickselect none\n"),
        }
    });
    "pick-started"
}

/// Every poll after a move or an attack-ground order was judged: where its units are and what they do. For
/// attack-ground also the units that fire at the ordered point by now, and the shots on their way there. A unit's
/// attack action lasts for one step of the simulation, so a poll finds the unit reloading (only after a shot does it
/// wait for that); a shot in the air is a unit of its own, with a ground goal.
pub fn watch(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let mut state = fixture_owner.fixture_orders.lock();
    let Some(s) = state.as_deref_mut() else { return };
    let attack = s.kind == OrderKind::AttackGround;
    if !(attack || s.kind == OrderKind::Move) || s.phase != Phase::Judged {
        return;
    }
    let (x, y) = (s.x, s.y);
    let at_point = |handle, sim_world: &mut ee_sim::World| {
        goal(fixture_owner, handle, sim_world)
            .is_some_and(|g| matches!(g, Goal::Ground([gx, gy]) if gx == x && gy == y))
    };
    let ids: Vec<i64> = s.units.iter().map(|row| row.id).collect();
    s.now.clear();
    for id in ids {
        let Some((goal, action, at)) =
            own_complex(id, sim_world).map(|u| (order_goal(&u), u.command_type(), u.location()))
        else {
            continue;
        };
        s.now.push(format!("{id} {:.2} {:.2} {action:?}", at[0], at[1]));
        let fires = matches!(action, Action::kActionAttackLocation | Action::kActionWaitForReload);
        if attack && fires && at_point(goal, sim_world) {
            s.attacking.insert(id);
        }
    }
    if !attack {
        return;
    }
    let Some(player) = WorldView::from_world(sim_world).and_then(|world| world.current_player()) else {
        return;
    };
    for id in player_unit_ids(&player, sim_world) {
        let shot = unit_by_id(id, sim_world).filter(|u| u.launcher_class_id().is_some()).map(|u| order_goal(&u));
        if shot.is_some_and(|goal| at_point(goal, sim_world)) {
            s.shots.insert(id);
        }
    }
}

fn snapshot_of(s: &OrderState) -> String {
    let (mut ok, mut bad, mut skipped) = (0, 0, 0);
    let mut units = String::new();
    for row in s.units.iter().filter(|r| !r.verdict.is_empty()) {
        ok += usize::from(row.verdict == "ok");
        bad += usize::from(row.verdict == "bad");
        skipped += usize::from(row.verdict == "skip");
        units.push_str(&format!("orderunit {} {} {} {} {}\n", s.seq, row.id, row.verdict, row.expected, row.found));
    }
    if s.kind == OrderKind::AttackGround {
        units.push_str(&format!("orderattacking {} {} {}\n", s.seq, s.attacking.len(), s.shots.len()));
    }
    for unit in &s.now {
        units.push_str(&format!("orderwatch {} {unit}\n", s.seq));
    }
    format!(
        "order seq {} kind {} phase {} type {} target {} point {:.3} {:.3} queued {} units {} ok {ok} bad {bad} skip {skipped} note {}\n{units}",
        s.seq,
        s.kind,
        s.phase.number(),
        s.kind_type.map_or(0, GameMessageKind::byte),
        if s.kind == OrderKind::Patrol { s.route_point } else { s.target },
        s.x,
        s.y,
        s.queued,
        s.units.len(),
        s.note()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_order_nearest_the_centroid_first_and_stable() {
        let points = [(0.0, 0.0), (12.0, 0.0), (24.0, 0.0), (12.0, 12.0), (0.0, 12.0)];
        // the centroid (9.6, 4.8): (12, 0) at 28.8, (12, 12) at 57.6, (0, 0) at 115.2, (0, 12) 144, (24, 0) 230.4
        assert_eq!(click_order(&points), vec![(12.0, 0.0), (12.0, 12.0), (0.0, 0.0), (0.0, 12.0), (24.0, 0.0)]);
        // equal distances keep the scan order
        assert_eq!(click_order(&[(0.0, 0.0), (2.0, 0.0)]), vec![(0.0, 0.0), (2.0, 0.0)]);
    }

    #[test]
    fn order_numbers_round_trip_and_select_the_game_message_and_button() {
        use GameMessageKind::*;
        let cases = [
            (GatherResource, None, true),
            (RepairUnit, None, true),
            (RepairUnit, None, true),
            (Patrol, Some(18), false),
            (AttackGround, Some(6), false),
            (PathTo, None, false),
        ];
        for (n, (message, button, targeted)) in cases.into_iter().enumerate() {
            let kind = OrderKind::parse(n as u64).unwrap();
            assert_eq!(kind.to_string(), n.to_string());
            assert_eq!(kind.message(), message);
            assert_eq!(kind.button().map(Command::button), button);
            assert_eq!(kind.targeted(), targeted);
        }
        for n in [6, 256, 1 << 32, u64::MAX] {
            assert_eq!(OrderKind::parse(n), None);
        }
    }

    #[test]
    fn only_in_flight_orders_can_accept_a_physics_message() {
        use Phase::*;
        let phases = [Choosing, Waiting, Executing, Judged, Refused];
        assert_eq!(phases.map(Phase::number), [1, 2, 2, 3, 9]);
        assert_eq!(phases.map(Phase::pending), [false, true, true, false, false]);
    }

    #[test]
    fn the_claim_lasts_until_the_worker_finishes_and_stays_local_to_its_game() {
        let first = Orders::default();
        let second = Orders::default();
        assert!(first.snapshot().is_empty());
        let worker = first.begin(5, OrderKind::RepairQueued).unwrap();
        first.refuse("no-unit");
        assert!(first.begin(6, OrderKind::Move).is_none());
        let other = second.begin(8, OrderKind::Patrol).unwrap();
        assert!(second.snapshot().starts_with("order seq 8 kind 3 phase 1 type 0"));
        drop(worker);
        assert!(first.snapshot().starts_with("order seq 5 kind 2 phase 9 type 0"));
        assert!(first.snapshot().ends_with("note no-unit\n"));
        let _new = first.begin(6, OrderKind::Move).unwrap();
        assert!(first.snapshot().starts_with("order seq 6 kind 5 phase 1 type 0"));
        assert!(second.begin(9, OrderKind::Gather).is_none());
        drop(other);
    }

    #[test]
    fn a_delayed_ui_reply_cannot_unblock_the_next_click() {
        let (late, abandoned) = marker();
        drop(abandoned);
        let (next, waiting) = marker();
        late();
        assert_eq!(waiting.try_recv(), Err(mpsc::TryRecvError::Empty));
        next();
        assert_eq!(waiting.try_recv(), Ok(()));
    }

    #[test]
    fn snapshot_lines() {
        let mut s = OrderState::new(7, OrderKind::Gather);
        s.phase = Phase::Judged;
        s.kind_type = Some(GameMessageKind::GatherResource);
        s.target = 29;
        s.units.push(OrderUnit {
            id: 16777217,
            verdict: "ok".into(),
            expected: "gather:29".into(),
            found: "gather:29".into(),
            ..Default::default()
        });
        s.units.push(OrderUnit { id: 16777218, ..Default::default() }); // not judged yet: not listed
        assert_eq!(
            snapshot_of(&s),
            "order seq 7 kind 0 phase 3 type 81 target 29 point 0.000 0.000 queued 0 units 2 ok 1 bad 0 skip 0 note -\n\
             orderunit 7 16777217 ok gather:29 gather:29\n"
        );
        s.kind = OrderKind::Patrol;
        s.route_point = 5;
        s.note = "no-route".into();
        assert!(snapshot_of(&s).starts_with("order seq 7 kind 3 phase 3 type 81 target 5 point"));
        assert!(snapshot_of(&s).contains("note no-route\n"));
        s.kind = OrderKind::AttackGround;
        s.attacking.insert(16777217);
        s.shots.extend([16777230, 16777231]);
        assert!(snapshot_of(&s).ends_with("orderattacking 7 1 2\n"));
        s.kind = OrderKind::Move;
        s.now.push("16777217 38.50 47.50 kActionMove".into());
        assert!(snapshot_of(&s).ends_with("\norderwatch 7 16777217 38.50 47.50 kActionMove\n"));
        assert!(!snapshot_of(&s).contains("orderattacking"));
    }

    #[test]
    fn points_as_the_c_library_prints_them() {
        assert_eq!(point(12.5, -3.0), "12.500,-3.000");
        assert_eq!(format!("{:.0}", 2.5f32), "2"); // %.0f: half to even
    }
}
