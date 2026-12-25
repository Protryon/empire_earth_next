//! Resolve saved complex unit references in simulation order. World leases
//! must end before a goal repair, media lookup or action can re-enter the game.

use crate::ids::TechnologyId;
use crate::ids::{BehaviorId, GoalId, UnitHandle, UnitId};
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind as Goal;
use crate::units::dop_records::{RecordUpdate, UnitEdit};
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsProductionEntry};
use crate::world::Unit;

const TECH_LIMIT: i32 = 200000;
const PHYSICS_ACTION_REPAIRED: u32 = 3;

#[derive(Copy, Clone)]
pub(super) struct Version {
    pub(super) major: u32,
    pub(super) minor: u32,
}

pub(super) struct BeginRepair(pub (u32, u32));

pub struct PendingRepair {
    pub(super) unit: UnitHandle,
    version: Version,
    phase: RepairPhase,
}

enum RepairPhase {
    StartIdle,
    Classless,
    Goals,
}

impl RecordUpdate for BeginRepair {
    type Output = Option<PendingRepair>;

    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let record = super::rec::unit_in(world, unit)?;
        if !record.rts.object_kind.is_complex() {
            return None;
        }
        let saved_empty = record.pending_load_refs().is_some_and(|refs| refs.no_command);
        let phase = if !saved_empty && record.complex.command.is_none() && record.unit.unit_class.is_some() {
            RepairPhase::StartIdle
        } else {
            RestoreLinks.apply(world, unit)
        };
        let (major, minor) = self.0;
        Some(PendingRepair { unit, version: Version { major, minor }, phase })
    }
}

/// Starting an idle action can change the unit. Recheck its class and
/// resolve saved citizens and cargo only after that action returns.
struct RestoreLinks;
impl RecordUpdate for RestoreLinks {
    type Output = RepairPhase;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> RepairPhase {
        let Some(record) = super::rec::unit_mut_in(world, unit) else { return RepairPhase::Classless };
        if record.unit.unit_class.is_none() {
            UnitEdit::ClearClassless.apply(record);
            RepairPhase::Classless
        } else {
            links::CitizensAndCargo.apply(world, unit);
            RepairPhase::Goals
        }
    }
}

pub(super) fn clear_classless(u: &mut Unit) {
    UnitEdit::ClearCitizens.apply(u);
    UnitEdit::ClearCargo.apply(u);
    let c = &mut u.complex;
    c.patrol_group = None;
    c.current_research = None;
    c.build_queue.clear();
    c.previous_part = None;
    c.next_part = None;
    c.home_base = None;
    c.container = None;
    c.gathered_resource = None;
    c.last_resource = None;
    c.last_attacker = None;
    c.owner = None;
    c.mine = None;
    c.holder = None;
    c.behavior = None;
    c.herd = None;
    c.held_units.fill(None);
}

/// The caller snapshots the queue before technology checks and commits it
/// once afterwards. A nested repair can never clear the outer list.
fn repair_build_queue(
    mut queue: Vec<EeUnitsProductionEntry>,
    mut exists: impl FnMut(TechnologyId) -> bool,
) -> Vec<EeUnitsProductionEntry> {
    queue.retain(|entry| entry.technology.raw() < TECH_LIMIT && exists(entry.technology));
    queue
}

/// The saved resource slots contain no live holders to release. Restore
/// gathering before resolving the attacker, which may need a ghost constructor.
struct AfterGoals {
    status: i32,
    allow_ghosts: bool,
}

impl RecordUpdate for AfterGoals {
    type Output = (bool, std::ops::ControlFlow<super::world_save::GhostInit, bool>);

    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        super::dop_records::RestorePatrol(self.status).apply(world, unit);
        let missing_transport = links::Parts.apply(world, unit);
        if let Some(key) = world.units().id_of_handle(unit) {
            repair_research_in(world, key);
        }
        links::Resource::Gathered.apply(world, unit);
        let references = links::References { allow_ghosts: self.allow_ghosts }.apply(world, unit);
        (missing_transport, references)
    }
}

/// The current task, its class and the queue refer to one player's
/// technology tree. No media or action callback runs until repair ends.
pub(super) fn repair_research_in(world: &mut crate::World, key: UnitId) {
    use super::tech_cases::repair_technology;
    let Some(record) = world.units_mut().get_mut(key) else { return };
    let current = record.complex.current_research;
    let class = record.unit.unit_class;
    let owner = record.rts.player;
    let queue = std::mem::take(&mut record.complex.build_queue);
    let player = owner.and_then(|id| world.player_key(id));
    let building =
        class.and_then(|id| world.class(id)).is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.category));
    // Special production actions at and above TECH_LIMIT can be current,
    // but the pending build queue contains only technology orders.
    let mut repaired = |tech, building| player.is_some_and(|player| repair_technology(world, player, tech, building));
    let clear = current.is_none_or(|tech| tech.raw() < TECH_LIMIT && !repaired(tech, building));
    let queue = repair_build_queue(queue, |tech| repaired(tech, true));
    let record = world.units_mut().get_mut(key).expect("queue repair retains its unit");
    if clear {
        record.complex.current_research = None;
        record.complex.production_time = 0;
    }
    record.complex.build_queue = queue;
}

#[test]
fn research_repair_clears_missing_tasks_without_touching_a_second_world() {
    fn setup() -> (crate::World, UnitId) {
        let mut world = crate::World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.complex.current_research = Some(TechnologyId::new(42));
        unit.complex.production_time = 44;
        unit.complex.build_queue.push(super::cu_records::production_entry(TechnologyId::new(42), 0));
        let (key, _) = world.units_mut().insert(unit, true);
        (world, key)
    }
    let (mut first, unit) = setup();
    let (second, other) = setup();
    repair_research_in(&mut first, unit);
    let repaired = &first.units().get(unit).unwrap().complex;
    assert_eq!((repaired.current_research, repaired.production_time), (None, 0));
    assert!(repaired.build_queue.is_empty());
    let retained = &second.units().get(other).unwrap().complex;
    assert_eq!((retained.current_research, retained.production_time), (Some(TechnologyId::new(42)), 44));
    assert_eq!(retained.build_queue.len(), 1);
}

pub(super) fn resize_turrets(c: &mut EeUnitsComplexUnitFields, parts: usize) {
    if c.num_turret_angles as i64 != parts as i64 {
        // The serialized count is retained. Only the angle storage is adapted.
        c.turret_angles.truncate(c.num_turret_angles as u32 as usize);
        c.turret_angles.resize(parts, 0.);
    }
}

fn carries(carrier: &Unit, passenger: UnitId, id: u32) -> bool {
    carrier.complex.cargo.contains(&Some(passenger))
        || carrier.pending_load_refs().is_some_and(|refs| refs.cargo.contains(&id))
}

/// The research that the save interrupted: its graphics can load.
fn research_post(world: &crate::World, unit: UnitHandle) -> Option<crate::world::preload::PreloadPost> {
    let tech = super::rec::unit_in(world, unit)?.complex.current_research;
    tech.map(|tech| crate::world::preload::PreloadPost::read(world, Some(unit), tech))
}

fn repair_wonder(
    world: &crate::World,
    handle: UnitHandle,
    version: Version,
) -> Option<super::player_units::wonders::Pending> {
    let (unit, class) = super::rec::unit_and_class_in(world, handle)?;
    let tech = class.and_then(|c| c.fields.technology);
    let kind = unit
        .rts
        .player
        .and_then(|id| world.player(id))
        .and_then(|p| p.objects.technologies)
        .and_then(|tree| world.tech().tree_get(tree, tech?))
        .and_then(|node| world.tech().node_data(node))
        .and_then(|n| n.fields.kind());
    let loading = wonder_timer(version, kind, unit.unit.hit_points, unit.complex.is_built)?;
    let player = unit.rts.player.and_then(|id| world.player_key(id)).expect("a player host");
    Some(super::player_units::wonders::Pending::added(player, handle, loading))
}

fn wonder_timer(version: Version, kind: Option<EETechKind>, hp: i32, built: bool) -> Option<bool> {
    (kind == Some(EETechKind::kTechKindWonder) && hp > 0 && built)
        .then_some(!(version.major == 0 && version.minor < 0xe2))
}

#[cfg(not(test))]
pub(super) fn restored_behavior(
    world: &crate::World,
    unit: &Unit,
    class: Option<&crate::world::UnitClass>,
    (major, minor): (u32, u32),
) -> Option<BehaviorId> {
    let index = unit.pending_load_refs().map_or(0, |p| p.behavior);
    behavior(Version { major, minor }, index, unit.complex.behavior, class.and_then(|c| c.links.behavior), |i| {
        crate::world::unit_fields::behavior_id_from_index(world, i)
    })
}

fn behavior(
    version: Version,
    index: u32,
    current: Option<BehaviorId>,
    class: Option<BehaviorId>,
    lookup: impl Fn(usize) -> Option<BehaviorId>,
) -> Option<BehaviorId> {
    let restored = match index {
        3 | 4 if !crate::save_versions::EESaveHasLiveState(version.major, version.minor) => None,
        0..8 => lookup(index as usize),
        _ => current.filter(|id| (0..8).any(|k| lookup(k) == Some(*id))),
    };
    restored.or(class).or_else(|| lookup(5))
}

/// Repair may replace a goal in place or change its kind. Inspect the
/// resulting record only after the dispatch returns. None of these link
/// fixes invokes media, goal destruction, or unit callbacks.
#[derive(Clone, Copy)]
pub(super) struct Repaired {
    goal: Option<GoalId>,
    version: Version,
    classed: bool,
    primary: bool,
    success: bool,
}

#[derive(Debug, PartialEq)]
enum FollowUp {
    RestoreAttacker,
    Repatrol,
    CheckWaypoint,
    ResumeBuild,
    None,
}

impl Repaired {
    /// The native staging pass requires a class and rejects failed repairs.
    pub(super) fn native(goal: Option<GoalId>, (major, minor): (u32, u32), primary: bool) -> Self {
        Self { goal, version: Version { major, minor }, classed: true, primary, success: true }
    }

    fn follow_up(self, kind: Goal) -> FollowUp {
        if self.success && kind == Goal::kGoalAttackUnit && self.version.major == 0 && self.version.minor < 0xe0 {
            FollowUp::RestoreAttacker
        } else if !self.classed {
            FollowUp::None
        } else if !self.success && kind == Goal::kGoalPatrol {
            FollowUp::Repatrol
        } else if kind == Goal::kGoalLocation {
            FollowUp::CheckWaypoint
        } else if self.success && self.primary && kind == Goal::kGoalBuildRepair {
            FollowUp::ResumeBuild
        } else {
            FollowUp::None
        }
    }
}

impl RecordUpdate for Repaired {
    type Output = bool;

    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> bool {
        use crate::world::GoalKind;
        let goal = self.goal;
        let Some(record) = world.goals().get(goal) else {
            return false;
        };
        match self.follow_up(record.kind) {
            FollowUp::RestoreAttacker => {
                let mut attack = match &record.state {
                    GoalKind::AttackUnit(a) => *a,
                    _ => Default::default(),
                };
                let unit = Some(unit);
                if attack.attacker != unit {
                    attack.attacker = unit;
                    world.goals_mut().set_kind_state(goal, GoalKind::AttackUnit(attack));
                }
            }
            FollowUp::Repatrol => super::player_rest::add_to_repatrol(world, unit),
            FollowUp::CheckWaypoint => return super::goal_calls::location_goal_of_in(world, goal).auto_waypoint,
            FollowUp::ResumeBuild => {
                let tech = super::build::technology_in(world, goal);
                if let Some(u) = super::rec::unit_mut_in(world, unit) {
                    UnitEdit::CurrentResearch(tech).apply(u);
                }
            }
            FollowUp::None => {}
        }
        false
    }
}

/// The active queue can change during every goal callback. Keep only
/// positions across calls, including the failure flag for the current queue.
struct GoalRepairs {
    version: Version,
    phase: RepairPhase,
    queue: usize,
    index: usize,
    failed: bool,
    status: i32,
    auto: bool,
}

impl GoalRepairs {
    fn new(version: Version, phase: RepairPhase) -> Self {
        Self { version, phase, queue: 0, index: 0, failed: false, status: 0, auto: false }
    }
    fn repaired(
        &mut self,
        world: &mut crate::World,
        unit: UnitHandle,
        RepairResult { goal, status }: RepairResult,
        classed: bool,
    ) {
        self.status = status;
        self.failed |= status != 0;
        self.auto = Repaired { goal, version: self.version, classed, primary: self.queue == 0, success: status == 0 }
            .apply(world, unit);
        self.index += 1;
    }
}

struct RepairResult {
    goal: Option<GoalId>,
    status: i32,
}

enum Returned {
    Start,
    Goal { goal: Option<GoalId>, status: i32 },
    Cleared(usize),
    Idled,
}

enum GoalWork {
    Repair(Option<GoalId>, super::goal_obj::GoalCall),
    Clear(usize),
    Idle,
    Classless,
    Ready { missing_transport: bool, references: std::ops::ControlFlow<super::world_save::GhostInit, bool> },
}

impl RecordUpdate for (&mut GoalRepairs, Returned) {
    type Output = GoalWork;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let (walk, returned) = self;
        if matches!(walk.phase, RepairPhase::StartIdle) {
            walk.phase = RestoreLinks.apply(world, unit);
        }
        let classed = matches!(walk.phase, RepairPhase::Goals);
        match returned {
            Returned::Goal { goal, status } => {
                walk.repaired(world, unit, RepairResult { goal, status }, classed);
            }
            Returned::Cleared(0)
                if classed
                    && super::rec::unit_in(world, unit).is_some_and(|u| u.unit.unit_class.is_some())
                    && crate::world::UnitView::from_world_handle(world, unit)
                        .map_or(crate::unit_ids::EEUnitActionID::kActionInvalid, |u| u.command_type())
                        != crate::unit_ids::EEUnitActionID::kActionDying =>
            {
                return GoalWork::Idle;
            }
            Returned::Idled => {
                if let Some(u) = super::rec::unit_mut_in(world, unit) {
                    if u.complex.current_physics_action != PHYSICS_ACTION_REPAIRED {
                        UnitEdit::PhysicsAction(PHYSICS_ACTION_REPAIRED).apply(u);
                    }
                }
            }
            Returned::Start | Returned::Cleared(_) => {}
        }
        // A removed queue still needs its failure cleanup. Check the queue
        // count only at the boundary between queues, as in the save reader.
        loop {
            let record = super::rec::unit_in(world, unit);
            if walk.index == 0 && record.is_none_or(|u| walk.queue >= u.goal_queue_count()) {
                break;
            }
            if let Some(goal) = record.and_then(|u| u.owned_goal_queue(walk.queue)?.goal(walk.index)) {
                if let Some(status) = super::goal_obj::GoalLinks::repair_queued(world, goal, walk.version) {
                    walk.repaired(world, unit, RepairResult { goal, status }, classed);
                    continue;
                }
                let call = super::goal_obj::GoalCall::from_record(
                    goal,
                    super::rust_goal::GoalAction::Repair,
                    world.goals().get(goal),
                );
                return GoalWork::Repair(goal, call);
            }
            let queue = walk.queue;
            walk.queue += 1;
            walk.index = 0;
            if std::mem::take(&mut walk.failed) {
                return GoalWork::Clear(queue);
            }
        }
        if !classed {
            return GoalWork::Classless;
        }
        let allow_ghosts = crate::save_versions::EESaveHasGhosts(walk.version.major, walk.version.minor);
        let (missing_transport, references) = AfterGoals { status: walk.status, allow_ghosts }.apply(world, unit);
        GoalWork::Ready { missing_transport, references }
    }
}

/// Snapshot the saved count before the first install, but read the goal
/// queue after the last effect callback. A goal destructor may change both
/// the following goal and the unit class used for the final repairs.
enum RepairTail {
    Live(crate::units::cu_world::UnitEffects, Option<u32>),
    Expired(Option<crate::tech::area_records::AreaLinks>),
    Trim(usize),
}

enum TailWork {
    Effects(crate::units::cu_world::EffectWork),
    Pop,
}

/// A newly decoded unit has no old generated references. Its only
/// trimmable goals are locations, whose teardown has no external work.
pub(super) fn stage_effects(
    world: &mut crate::World,
    unit: UnitHandle,
    (major, minor): (u32, u32),
    auto: bool,
) -> Result<(), &'static str> {
    use super::cu_world::EffectWork;
    let version = Version { major, minor };
    let mut tail = RepairTail::begin(world, unit, version);
    while let Some(work) = tail.advance(world, unit, version, auto) {
        match work {
            TailWork::Effects(EffectWork::Install(owner, template)) => {
                let owner = owner.ok_or("missing native effect owner")?;
                crate::tech::area_records::AreaRecords::stage_generated(world, owner, template.variant)?;
            }
            TailWork::Effects(EffectWork::Release(_)) => return Err("occupied native generated list"),
            TailWork::Pop => super::goals::pop_restored_waypoint(world, unit)?,
        }
    }
    Ok(())
}

impl RepairTail {
    fn begin(world: &mut crate::World, unit: UnitHandle, version: Version) -> Self {
        use crate::tech::{area_effect::UnitEffectList, area_records::AreaLinks};
        let record = world.units().get_by_handle(unit).expect("live effect owner");
        if record.unit.hit_points < 1 {
            return Self::Expired(AreaLinks::clear_unit(world, unit, UnitEffectList::Generated));
        }
        let saved = crate::save_versions::EESaveHasRunningState(version.major, version.minor)
            .then_some(record.complex.num_area_effects);
        Self::Live(crate::units::cu_world::UnitEffects::rebuild(Some(unit)), saved)
    }

    fn advance(
        &mut self,
        world: &mut crate::World,
        unit: UnitHandle,
        version: Version,
        auto: bool,
    ) -> Option<TailWork> {
        use crate::units::{cu_world::EffectWork, dop_records::RecordEdit, goals};
        if !matches!(self, Self::Trim(_)) {
            let edit = match self {
                Self::Live(effects, saved) => {
                    if let Some(work) = effects.advance(world) {
                        return Some(TailWork::Effects(work));
                    }
                    saved.map(UnitEdit::AreaEffects)
                }
                Self::Expired(links) => {
                    if let Some(links) = links.take() {
                        return Some(TailWork::Effects(EffectWork::Release(links)));
                    }
                    Some(UnitEdit::ClearReleasedEffects)
                }
                Self::Trim(_) => unreachable!(),
            };
            if let Some(edit) = edit {
                RecordEdit::Unit(edit).apply(world, unit);
            }
            goals::refresh_both_in(world, unit);
            let count = if auto { goals::with_queue_in(world, unit, 0, |q| q.len()).unwrap_or(0) } else { 0 };
            *self = Self::Trim(count);
        }
        let Self::Trim(remaining) = self else { unreachable!() };
        if *remaining > 0
            && goals::with_queue_in(world, unit, 0, |q| {
                q.goals.last().is_some_and(|&goal| goals::auto_waypoint_in(world.goals(), goal))
            }) == Some(true)
        {
            *remaining -= 1;
            return Some(TailWork::Pop);
        }
        Self::finish(world, unit, version);
        None
    }

    fn finish(world: &mut crate::World, unit: UnitHandle, version: Version) {
        use crate::units::{dop_records::RecordEdit, rec};
        let Some((u, class)) = rec::unit_and_class_in(world, unit) else {
            return;
        };
        let rot = class.map_or(0, |c| c.fields.rotting_time);
        if rot < u.complex.rotting_away_time {
            RecordEdit::Unit(UnitEdit::RottingTime(rot)).apply(world, unit);
        }
        if version.major == 0 && version.minor <= 0xca {
            RecordEdit::ClassDeletability.apply(world, unit);
        }
        let Some((u, class)) = rec::unit_and_class_in(world, unit) else {
            return;
        };
        if class.is_some_and(|c| {
            matches!(
                c.fields.category,
                EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
            )
        }) && crate::world::UnitView::from_world_handle(world, unit)
            .is_some_and(|u| u.command_type() == crate::unit_ids::EEUnitActionID::kActionResourcesRotting)
            && u.unit.resource_amount != 0
        {
            RecordEdit::Unit(UnitEdit::Resource(0)).apply(world, unit);
        }
    }
}

#[cfg(not(test))]
pub(crate) mod game;
pub(super) mod links;
#[cfg(test)]
#[path = "dop_repair_tests.rs"]
mod tests;
