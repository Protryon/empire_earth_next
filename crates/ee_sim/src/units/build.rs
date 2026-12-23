//! Construction and repair goals. Amounts and timers run directly against
//! the current records. Payment, effects and foundation changes may reenter,
//! so each subsequent phase resolves its own inputs.
//!
//! Determinism (RUST_PLAN 2.1): the amounts are the original's `f32` expressions, `UMCeil` and `UMFloatToLong` over
//! `lrintf`; the visible-site test is `GE3DPoint::DistanceToSquared` (ee_ge's).

use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use ee_base::math::types::Ge3DPoint;

use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::load::{um_ceil, um_floor};
use crate::units::physics::lrintf;
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsBuildUnit, EeUnitsGoalIo, GoalHost, Held};
use crate::world::goal::GoalKind;
use crate::world::ui_posts::IconRefresh;

/// `kGoalBuildRepair`
pub const GOAL_BUILD_REPAIR: u8 = 4;
/// `kTechNone`
const TECH_NONE: i32 = 100_000;

const ACTION_REPAIR_BUILDING: i64 = 4002;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const ACTION_WAIT_FOR_BUILD_SITE_TO_CLEAR: i64 = 4012;
const ACTION_CONVERT_TO_LOCATION_GOAL: i64 = 4019;
const ACTION_TASK_SMART_CITIZEN: i64 = 4028;
const ACTION_INSUFFICIENT_RESOURCES: i64 = 4030;
const ACTION_CHANGE_TARGET_FOR_SPECIAL_REPAIR: i64 = 4031;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const ACTION_MOVE_TO_REPAIR_SITE: i64 = 8017;
const ACTION_CLOSED: i32 = 15001;

const TRIGGER_BUILDING_DESTROYED: i64 = 2001;
pub(super) const TRIGGER_BUILDING_REPAIRED: i64 = 4001;
const TRIGGER_REPAIR_SITE_IN_RANGE: i64 = 4014;
const TRIGGER_BUILD_SITE_CLEAR: i64 = 4021;
const TRIGGER_BUILD_SITE_VISIBLE: i64 = 4022;
const TRIGGER_BUILD_SITE_VALID: i64 = 4023;
const TRIGGER_BUILDING_NOT_PAID_FOR: i64 = 4030;
const TRIGGER_GOAL_IS_BUILD: i64 = 4031;
const TRIGGER_CANNOT_AFFORD_REPAIR: i64 = 4036;
const TRIGGER_REPAIR_IS_SPECIAL_UNIT: i64 = 4037;

const UNIT_TYPE_FARM: i32 = ee_data::known::unit::B_FARM;
const UNIT_TYPE_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
const UNIT_TYPE_GRANARY_IMPROVED: i32 = ee_data::known::unit::B_GRANARY_IMPROVED;
const UNIT_TYPE_ROBOTIC_FARM: i32 = ee_data::known::unit::B_ROBOTIC_FARM;
const CATEGORY_LAND_CITIZEN: i32 = 6;
const CATEGORY_NAVAL_CITIZEN: i32 = 0x16;
const CATEGORY_MINING_BUILDING: i32 = 0x18;
const CATEGORY_GATE: i32 = 0x19;
/// the save version from which the goal keeps its own site (`EESaveHasLiveState`: 0.254)
const VERSION_LIVE_STATE: u32 = 254;
/// the saves up to which the builder-counted flag is cleared on load (0.76)
const VERSION_WORKER_COUNT: u32 = 0x4c;

/// `EESaveHasLiveState`
pub fn save_has_live_state(major: u32, minor: u32) -> bool {
    major > 0 || minor >= VERSION_LIVE_STATE
}

/// One build/repair goal's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub(super) location: [f32; 3],
    pub(super) center: [f32; 3],
    pub(super) player: Option<PlayerHandle>,
    pub(super) target: Held,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) node: u64,
    pub(super) technology: i32,
    pub(super) target_type: i32,
    pub(super) scale: i32,
    pub(super) first_tick_amount: i32,
    pub(super) worker_counted: bool,
    pub(super) first_tick_adjusted: bool,
    pub(super) repair: bool,
}

impl Build {
    pub(super) fn target(&self) -> Option<UnitHandle> {
        self.target.object()
    }

    /// `EEUGBuildRepair(inArg)`: no player, building or class, no technology
    pub(super) fn empty() -> Build {
        Build {
            location: [0.0; 3],
            center: [0.0; 3],
            player: None,
            target: Held::None,
            class: None,
            node: 0,
            technology: TECH_NONE,
            target_type: 0,
            scale: 0,
            first_tick_amount: 0,
            worker_counted: false,
            first_tick_adjusted: false,
            repair: false,
        }
    }

    /// `SetTargetLocation`: the site (z 0) and its centre (the location plus half the size)
    fn set_location(&mut self, x: f32, y: f32) {
        self.location = [x, y, 0.0];
        let half = self.scale as f32 * 0.5;
        self.center[0] = self.location[0] + half;
        self.center[1] = self.location[1] + half;
    }
}

pub(crate) fn active_target_in<'w>(
    world: &'w crate::World,
    worker: &crate::world::UnitView<'_>,
) -> Option<crate::world::UnitView<'w>> {
    let goal = world.goals().get(worker.active_goal_id()?)?;
    let (GOAL_BUILD_REPAIR, GoalKind::Build(build)) = (goal.kind, &goal.state) else { return None };
    crate::world::UnitView::from_world_handle(world, build.target()?)
}

pub fn technology_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> i32 {
    state_in(world, goal).technology
}

fn state_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Build {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_in(world.goals(), goal).body {
        BodySnapshot::Build(state) => state,
        _ => Build::empty(),
    }
}

pub(super) fn site_events(world: &crate::World, goal: impl Into<Option<GoalId>>) -> super::player_events::EventBatch {
    let b = state_in(world, goal);
    b.player.map_or_else(Default::default, |player| {
        super::player_events::EventBatch::site(world, player, UnitHandle::opt_u64(b.target.object()), b.repair)
    })
}

fn state_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &crate::World) -> Build {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_for(owner, goal, sim_world).body {
        BodySnapshot::Build(state) => state,
        _ => Build::empty(),
    }
}

fn state(host: &dyn BuildHost, goal: GoalId, sim_world: &crate::World) -> Build {
    state_for(host.world_owner(), goal, sim_world)
}

#[cfg(test)]
fn get(goal: GoalId, sim_world: &crate::World) -> Build {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world)
}

/// `GetBuildTargetType()` and `GetBuildTargetClass()` (its handle) of a build/repair goal (zeros for another goal)
pub fn target_type_and_class_in(
    world: &crate::World,
    goal: impl Into<Option<GoalId>>,
) -> (i32, Option<UnitClassHandle>) {
    let s = state_in(world, goal);
    (s.target_type, s.class)
}

fn put_for(host: &dyn BuildHost, goal: GoalId, state: Build, sim_world: &mut crate::World) {
    GoalUpdate::Build(state).apply_for(host.world_owner(), goal, sim_world);
}

#[cfg(test)]
fn put(goal: GoalId, state: Build, sim_world: &mut crate::World) {
    GoalUpdate::Build(state).apply_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
}

/// Initial facts for one build tick. Re-read changes after work callbacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkSite {
    pub outer: Option<UnitHandle>,
    pub max_hit_points: i32,
    pub can_work: bool,
}

/// The checksum and the diagnostic dump use the same identifiers. An absent
/// target contributes zero to the checksum and all ones to the dump.
pub struct BuildIdentity {
    state: Build,
    player: i32,
    target: Option<u32>,
    class_type: i32,
    node: i32,
}

impl BuildIdentity {
    pub(super) fn read(record: super::goal_obj::GoalRecord<'_>) -> Self {
        let world = record.world;
        let state = match record.kind {
            Some(GoalKind::Build(state)) => *state,
            _ => Build::empty(),
        };
        let player = crate::world::PlayerView::from_world_handle(world, state.player).map_or(0, |p| p.id() as i32);
        let target = match state.target {
            Held::Object(t) => Some(crate::world::UnitView::from_world_handle(world, t).expect("a unit handle").id()),
            _ => None,
        };
        let class_type =
            crate::world::ClassView::from_world_handle(world, state.class).map_or(0, |c| c.unit_type() as i32);
        let node =
            crate::ids::TechNodeId::from_raw(state.node).map_or(0, |id| super::tech_cases::node_info(world, id).0);
        Self { state, player, target, class_type, node }
    }
}

pub struct WorkTick {
    pub(super) goal: GoalId,
    pub(super) worker: UnitHandle,
}

struct PreparedWork {
    target: UnitHandle,
    outer: Option<UnitHandle>,
    max: i32,
    work: Option<WorkCredit>,
}

struct WorkCredit {
    amount: i32,
    node: u64,
    repair: bool,
    payer: Option<PlayerHandle>,
}

impl WorkTick {
    fn prepare_in(self, world: &mut crate::World) -> Option<PreparedWork> {
        let Self { goal, worker } = self;
        let initial = state_in(world, goal);
        let Held::Object(target) = initial.target else { return None };
        let view = crate::world::UnitView::from_world_handle(world, target).expect("a unit handle");
        let site = super::rust_goal::work_site_in(world, &view);
        let outer = site.outer;
        let work = site.can_work.then(|| {
            if !initial.worker_counted {
                BuilderChange::Join.update(world, outer);
            }
            let mut state = initial;
            let amount = BuildAmount { worker, preview: false }.compute(&mut state, world);
            GoalUpdate::Build(state).apply_in(world.goals_mut(), goal);
            let payer = state.prepare_payment(world, worker, outer);
            WorkCredit { amount, node: state.node, repair: state.repair, payer }
        });
        Some(PreparedWork { target, outer, max: site.max_hit_points, work })
    }
}

impl Build {
    fn payment_due(&self, hit_points: i32, paid: bool) -> bool {
        matches!(self.target_type, UNIT_TYPE_FARM | UNIT_TYPE_ROBOTIC_FARM) && hit_points == 1 && !paid
    }

    /// Mark a new farm as paid before payment can reenter work.
    fn prepare_payment(
        &self,
        world: &mut crate::World,
        worker: UnitHandle,
        outer: Option<UnitHandle>,
    ) -> Option<PlayerHandle> {
        use super::cu_records::{Change, Field};
        let building = crate::world::UnitView::from_world_handle(world, outer?)?;
        if !self
            .payment_due(building.hit_points() as i32, building.is_complex() && building.complex_fields().mIsPaidFor)
        {
            return None;
        }
        let player =
            crate::world::UnitView::from_world_handle(world, worker).and_then(|u| u.player_in(world)).map(|p| p.key());
        Change::Field(Field::Paid).apply(world, outer);
        player
    }
}

pub(super) struct ResourceSite(pub Option<UnitHandle>);
impl super::goal_obj::GoalMutation for ResourceSite {
    type Pending = (EeUnitsBuildUnit, u32);
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let unit = self.0;
        let fields = unit.map_or_else(EeUnitsBuildUnit::default, |unit| {
            let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
            super::rust_goal::build_unit_in(world, &view, false)
        });
        let users = if fields.unit_type == UNIT_TYPE_FARM {
            world.units_mut().resource_users(UnitHandle::opt_u64(unit))
        } else {
            0
        };
        (fields, users)
    }
}

/// A builder starts work or leaves a previously counted site.
pub enum BuilderChange {
    Join,
    Leave,
}
impl BuilderChange {
    pub(super) fn update(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        let Some(row) = world.units_mut().get_by_handle_mut(unit) else {
            assert!(unit.is_none() || matches!(self, Self::Join), "a unit handle");
            return;
        };
        let complex = row.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT;
        self.apply(&mut row.complex.mNumBuilders, complex);
    }

    /// Only complex units expose their builder count. Joining always
    /// increments the destination, but leaving cannot take it below zero.
    pub(super) fn apply(self, count: &mut i32, complex: bool) -> i32 {
        let delta = match self {
            Self::Join => 1,
            Self::Leave if complex && *count > 0 => -1,
            Self::Leave => 0,
        };
        *count = count.wrapping_add(delta);
        delta
    }
}

/// The ordering player can differ from the target owner for allied repairs.
pub struct BuildSite {
    pub player: Option<PlayerHandle>,
    pub target: Option<UnitHandle>,
}

pub trait BuildHost: GoalHost {
    /// a unit's fields the goals read (zeros for 0)
    fn build_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsBuildUnit;
    fn create_build(&mut self, goal: GoalId, site: BuildSite, sim_world: &mut crate::World) {
        super::goal_obj::GoalLinks::Build(site).run(self.world_owner(), goal, sim_world);
    }
    fn restore_build(&mut self, goal: GoalId, version: (u32, u32), sim_world: &mut crate::World) -> i32 {
        let (major, minor) = version;
        super::goal_obj::GoalLinks::SavedBuild { major, minor }.run(self.world_owner(), goal, sim_world)
    }
    fn check_site(&mut self, check: SiteCheck, sim_world: &mut crate::World) -> bool {
        use super::goal_obj::GoalMutation;
        check.commit_for(self.world_owner(), sim_world).finish(self, sim_world)
    }
    fn advance_work(&mut self, phase: WorkPhase, sim_world: &mut crate::World) -> Option<WorkPause> {
        use super::goal_obj::GoalMutation;
        phase.commit_for(self.world_owner(), sim_world)
    }
    fn schedule(&mut self, worker: UnitHandle, schedule: BuildSchedule, sim_world: &mut crate::World) {
        let _ = self.advance_work(WorkPhase::Schedule { worker, schedule }, sim_world);
    }
    fn identity(&mut self, goal: GoalId, sim_world: &crate::World) -> BuildIdentity;
    #[cfg(test)]
    fn count_builder(&mut self, unit: UnitHandle, change: BuilderChange);
    /// the unbuilt building finished by the worker's player (research, built, the space wall's energy wall, the
    /// AI's gates, the local sound, the panel), `target_type` the goal's building's class type
    #[cfg(test)]
    fn complete_building(&mut self, worker: UnitHandle, outer: UnitHandle, target_type: i32);
    /// the unit's `PlayEffect`, `SetProductionTime`, `SetWorkTimer`, `FaceTarget`
    fn play_effect(&mut self, unit: UnitHandle, effect: i32, sim_world: &mut crate::World);
    #[cfg(test)]
    fn finish_production(&mut self, unit: UnitHandle, goal: GoalId) -> bool;
    fn face_target(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World);
    /// the building's other parts at full hit points
    #[cfg(test)]
    fn fill_parts(&mut self, outer: UnitHandle);
    /// `EEFindNextFreeTile(unit, target, out)`
    fn next_free_tile(
        &mut self,
        unit: UnitHandle,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]>;
    /// Destroy the foundation before pricing the refund against the current worker.
    fn remove_foundation(&mut self, outer: UnitHandle, sim_world: &mut crate::World);
    /// the unit's goal: a forced move to the point (`new EEUGLocation(&point, false, true, false, 0, false, false)`)
    fn location_goal(&mut self, unit: UnitHandle, point: [f32; 3], sim_world: &mut crate::World);
    /// the static helpers of `FindNextWork`: help build nearby, tend the next farm, gather near the building
    fn help_build_nearby(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World);
    fn tend_next_farm(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World);
    fn gather_near(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World);
    /// the player's event at the building's tile (the repair's text or the build's)
    fn build_event(&mut self, goal: GoalId, sim_world: &mut crate::World);
    /// the computer player's build manager: `BuildingAbandoned(target)`
    fn abandon_building(&mut self, unit: UnitHandle, target: Option<UnitHandle>);
    fn prepare_step(&mut self, step: BuildStep, sim_world: &mut crate::World) -> Option<BuildAction> {
        use super::goal_obj::GoalMutation;
        step.commit_for(self.world_owner(), sim_world)
    }
    /// Replace the worker's front order with a fresh gather goal.
    fn assign_gather(
        &mut self,
        worker: UnitHandle,
        resource: Option<UnitHandle>,
        storage: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    /// the unit's `SetGoal(goal, queue, flag)`
    fn set_goal(&mut self, unit: UnitHandle, goal: GoalId, queue: i32, flag: i32, sim_world: &mut crate::World);
    /// the unit's player's `GetNearestConstructionSite(unit)`
    fn nearest_site(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle>;
    /// `EEStepAsideFromSite` on the building's tile
    fn clear_site(&mut self, target: UnitHandle, sim_world: &mut crate::World);
    /// the unit's player is the player or not its enemy
    fn friendly(&mut self, player: Option<PlayerHandle>, unit: UnitHandle, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    /// a foundation become a building site: the technology determines the wonder notice and sound, the media, the parts at 2
    /// hit points and finished, the building's part finished
    fn foundation_started(&mut self, site: (Option<UnitHandle>, UnitHandle), node: u64);
    /// the goal's `GetB1C()`
    fn goal_arg(&mut self, goal: GoalId, sim_world: &crate::World) -> bool;
    /// the unit drops its resource at the building when it carries some the building takes
    fn deposit(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World);
    /// the typed `float` file calls
    fn write_f32(&mut self, value: f32) -> i32;
    fn read_f32(&mut self, value: &mut f32) -> i32;
}

/// A unit's outermost part (the first of its linked parts; the unit itself without a complex unit).
#[cfg(test)]
fn outermost(target: Option<UnitHandle>, host: &mut dyn BuildHost, sim_world: &crate::World) -> Option<UnitHandle> {
    host.build_unit(target, sim_world).first.or(target)
}

/// Construction may walk linked parts. Repair uses only the target's
/// already resolved class, player, tile and complex unit, since its other
/// links can still contain saved IDs.
trait BuildingLinks {
    fn site_fields(&mut self, target: UnitHandle, basic: bool) -> EeUnitsBuildUnit;
    fn retain_site(&mut self, target: UnitHandle);
    fn saved_site(&mut self, id: u32) -> Option<UnitHandle>;
    fn node(&self, player: Option<PlayerHandle>, technology: i32) -> u64;
    fn location(&mut self, complex: UnitHandle) -> [f32; 3];
}

impl BuildingLinks for crate::World {
    fn site_fields(&mut self, target: UnitHandle, basic: bool) -> EeUnitsBuildUnit {
        let view = crate::world::UnitView::from_world_handle(self, target).expect("a building handle");
        super::rust_goal::build_unit_in(self, &view, basic)
    }
    fn retain_site(&mut self, target: UnitHandle) {
        super::step::UnitStep::for_tick(self, target).retain();
    }
    fn saved_site(&mut self, id: u32) -> Option<UnitHandle> {
        super::goal_obj::retain_saved(self, id, super::ffi::UnitLookup::Held)
    }
    fn node(&self, player: Option<PlayerHandle>, technology: i32) -> u64 {
        super::rust_goal::building_node_in(self, player, technology).map_or(0, crate::ids::TechNodeId::to_raw)
    }
    fn location(&mut self, complex: UnitHandle) -> [f32; 3] {
        super::unit_geom::position_of_in(self, complex)
    }
}

impl Build {
    fn bind(&mut self, links: &mut impl BuildingLinks, u: EeUnitsBuildUnit, locate: bool) {
        self.class = u.unit_class;
        self.target_type = u.unit_type;
        self.technology = u.table_technology;
        self.node = links.node(self.player, self.technology);
        self.scale = u.tile_size;
        if locate {
            if let Some(complex) = u.complex {
                let [x, y, _] = links.location(complex);
                self.set_location(x, y);
            } else {
                self.set_location(u.tile_x as f32 + 0.5, u.tile_y as f32 + 0.5);
            }
        }
    }
    fn at_site(links: &mut impl BuildingLinks, BuildSite { player, target }: BuildSite) -> Self {
        let mut b = Self { player, ..Self::empty() };
        if let Some(target) = target {
            let first = links.site_fields(target, false).first.unwrap_or(target);
            b.target = Held::Object(first);
            links.retain_site(first);
            let u = links.site_fields(first, false);
            b.bind(links, u, true);
            let built = u.complex.is_some_and(|complex| links.site_fields(complex, false).built);
            b.repair = u.tile_node && built && u.unit_type != UNIT_TYPE_FARM;
        }
        b
    }
    fn repair_links(&mut self, links: &mut impl BuildingLinks, (major, minor): (u32, u32)) -> i32 {
        let id = self.target.saved_id();
        let target = if id == u32::MAX { None } else { links.saved_site(id) };
        self.target = Held::of(target);
        if let Some(target) = target {
            let u = links.site_fields(target, true);
            self.player = u.player;
            self.bind(links, u, !save_has_live_state(major, minor));
        }
        if minor <= VERSION_WORKER_COUNT {
            self.worker_counted = false;
        }
        if target.is_some() && self.technology != TECH_NONE {
            0
        } else {
            3
        }
    }
}

pub(super) fn install(world: &mut crate::World, goal: GoalId, site: BuildSite) {
    let build = Build::at_site(world, site);
    GoalUpdate::Build(build).apply_in(world.goals_mut(), goal);
}
pub(super) fn restore(world: &mut crate::World, goal: GoalId, version: (u32, u32)) -> i32 {
    let mut b = state_in(world, goal);
    let result = b.repair_links(world, version);
    GoalUpdate::Build(b).apply_in(world.goals_mut(), goal);
    result
}

pub fn create(
    goal: GoalId,
    player: Option<PlayerHandle>,
    target: Option<UnitHandle>,
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) {
    host.create_build(goal, BuildSite { player, target }, sim_world);
}

/// The destructor: the builder uncounted, the building released.
fn destroy(goal: GoalId, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let detached = detach_for(host.world_owner(), goal, sim_world);
    // Synthetic fixture handles belong to the mock, not the unit arena.
    #[cfg(test)]
    if let Some(GoalKind::Build(state)) = detached {
        if let Held::Object(t) = state.target {
            if state.worker_counted {
                host.count_builder(t, BuilderChange::Leave);
            }
            host.dereference(t, sim_world);
        }
    }
    #[cfg(not(test))]
    let _ = detached;
}

impl Build {
    pub(super) fn release_in(self, world: &mut crate::World) -> Option<super::FinalRelease> {
        let Held::Object(target) = self.target else { return None };
        if self.worker_counted {
            BuilderChange::Leave.update(world, Some(target));
        }
        super::FinalRelease::take(world, Some(target))
    }
}

/// Multi-part buildings use the closest attack part. Farms need work
/// reach alone. Other buildings also require a neighboring worker tile.
fn at_build_site(b: &Build, worker: UnitHandle, records: &mut impl Construction) -> bool {
    let Held::Object(site) = b.target else { return false };
    let Some(complex) = records.fields(Some(site)).complex else { return false };
    let linked = records.fields(Some(complex)).next.is_some();
    let Some(part) = (if linked { records.attack_part(worker, complex) } else { Some(complex) }) else { return false };
    if !records.in_work_reach(worker, part) {
        return false;
    }
    let target = records.fields(Some(part));
    matches!(target.unit_type, UNIT_TYPE_FARM | UNIT_TYPE_ROBOTIC_FARM)
        || records.beside(worker, (target.unit_class, part))
}

/// `FinishBuilding`: at full hit points an unbuilt building is completed; when this is the unit's goal the other
/// parts are filled, a mine starts gathering and the builder is uncounted (true).
#[cfg(not(test))]
fn finish_building(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> bool {
    let check =
        super::goal_obj::read_goal(host.world_owner(), goal, |record| BuildingCheck::read(record, unit), sim_world);
    check.finish(goal, unit, host, sim_world)
}

#[cfg(not(test))]
pub(super) struct BuildingCheck {
    missing: bool,
    site: Option<ReadySite>,
}

#[cfg(not(test))]
impl BuildingCheck {
    pub(super) fn read(record: super::goal_obj::GoalRecord<'_>, unit: UnitHandle) -> Self {
        let present = matches!(record.kind, Some(GoalKind::Build(b)) if b.target.object().is_some());
        Self { missing: !present, site: ReadySite::read(record, unit) }
    }

    pub(super) fn finish(
        self,
        goal: GoalId,
        unit: UnitHandle,
        host: &mut dyn BuildHost,
        sim_world: &mut crate::World,
    ) -> bool {
        use super::goal_obj::GoalMutation;
        let Some(site) = self.site else { return self.missing };
        let outer = site.outer;
        if let Some((target_type, plan)) = site.new_building {
            let player = plan.finish(host.world_owner(), sim_world).player;
            super::cu_body::game::complete_researched(
                host.world_owner(),
                (crate::ids::PlayerHandle::from_u64(player), Some(outer)),
                target_type,
                sim_world,
            );
        }
        let end = super::tech_cases::ResearchChange::FinishProduction { technology: None };
        if end.run(host.world_owner(), unit.raw_u64(), sim_world).expect("a unit handle") != Some(goal) {
            return false;
        }
        let mut parts = FinishParts { outer, goal, current: Some(outer) };
        while let Some(next) = (&mut parts).commit_for(host.world_owner(), sim_world) {
            match next {
                PartCallback::Selected(ui) => ui.deliver(sim_world),
                PartCallback::Gather => host.start_action(outer, ACTION_GATHER_RESOURCE, sim_world),
            }
        }
        true
    }
}

struct ReadySite {
    outer: UnitHandle,
    new_building: Option<(i32, super::tech_cases::CompletionPlan)>,
}

impl ReadySite {
    fn read(record: super::goal_obj::GoalRecord<'_>, worker: UnitHandle) -> Option<Self> {
        let Some(GoalKind::Build(state)) = record.kind else { return None };
        let world = record.world;
        let target = crate::world::UnitView::from_world_handle(world, state.target.object()?).expect("a unit handle");
        let outer = super::rust_goal::work_outer_in(world, &target)?;
        let maximum = outer.stats().map_or(0, |s| s.upgrade().fields.mMaxHitPoints);
        if (outer.hit_points() as i32) < maximum {
            return None;
        }
        let new_building = (!(outer.is_complex() && outer.is_built())).then(|| {
            let kind = target.class_in(world).map_or(0, |c| c.unit_type() as i32);
            let plan = super::tech_cases::Completion::Building(outer.handle())
                .plan(world, worker.raw_u64())
                .unwrap_or_default();
            (kind, plan)
        });
        Some(Self { outer: outer.key(), new_building })
    }
}

/// A selected part's UI callback can change its next link. Starting a mine
/// can also replace the goal, so only release the builder after it returns.
struct FinishParts {
    outer: UnitHandle,
    goal: GoalId,
    current: Option<UnitHandle>,
}

enum PartCallback {
    Selected(IconRefresh),
    Gather,
}

impl super::goal_obj::GoalMutation for &mut FinishParts {
    type Pending = Option<PartCallback>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        if let Some(mut current) = self.current.take() {
            while let Some((part, maximum)) = super::goal_split::next_part_health(world, current) {
                current = part;
                if let Some(ui) =
                    maximum.and_then(|points| super::eu_body::set_points_in(world, part.raw_u64(), points))
                {
                    self.current = Some(part);
                    return Some(PartCallback::Selected(ui));
                }
            }
            if crate::world::UnitView::from_world_handle(world, self.outer)
                .expect("a unit handle")
                .class_in(world)
                .is_some_and(|c| c.category() as i32 == CATEGORY_MINING_BUILDING)
            {
                return Some(PartCallback::Gather);
            }
        }
        let mut state = state_in(world, self.goal);
        if state.worker_counted {
            let row = world.units_mut().get_by_handle_mut(self.outer).expect("a unit handle");
            let complex = row.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT;
            BuilderChange::Leave.apply(&mut row.complex.mNumBuilders, complex);
            state.worker_counted = false;
            GoalUpdate::Build(state).apply_in(world.goals_mut(), self.goal);
        }
        None
    }
}

#[cfg(test)]
fn finish_building(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> bool {
    let mut b = state(host, goal, sim_world);
    let t = b.target.object();
    if t.is_none() {
        return true;
    }
    let outer = outermost(host.build_unit(t, sim_world).complex, host, sim_world);
    let o = host.build_unit(outer, sim_world);
    let Some(outer) = outer.filter(|_| o.hit_points >= o.max_hit_points) else { return false };
    if !o.built {
        let target_type = host.build_unit(t, sim_world).unit_type;
        host.complete_building(unit, outer, target_type);
    }
    host.play_effect(unit, TECH_NONE, sim_world);
    if !host.finish_production(unit, goal) {
        return false;
    }
    host.fill_parts(outer);
    if host.build_unit(Some(outer), sim_world).category == CATEGORY_MINING_BUILDING {
        host.start_action(outer, ACTION_GATHER_RESOURCE, sim_world);
    }
    b = state(host, goal, sim_world);
    if b.worker_counted {
        host.count_builder(outer, BuilderChange::Leave);
        b.worker_counted = false;
        put_for(host, goal, b, sim_world);
    }
    true
}

/// `GetDestination`: the next free tile around the building (kept as the site), else its position, the unit's
/// group told; without a building the site, else where the unit stands.
fn destination(
    mut b: Build,
    goal: GoalId,
    unit: UnitHandle,
    out: &mut [f32; 3],
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) {
    if let Held::Object(t) = b.target {
        let complex = host.build_unit(Some(t), sim_world).complex;
        let destination = if let Some(p) = host.next_free_tile(unit, complex, sim_world) {
            *out = p;
            b.set_location(p[0], p[1]);
            super::rust_goal::Destination::Build { goal, state: b }
        } else {
            *out = host.unit_position(complex.expect("a building's complex unit"), sim_world);
            super::rust_goal::Destination::GroupOnly
        };
        destination.reserve(host, unit, *out, sim_world);
    } else if b.location[0] > 0.0 {
        *out = b.location;
    } else {
        *out = host.unit_position(unit, sim_world);
    }
}

/// Reads and writes within one construction phase. Production uses the
/// borrowed World. The test fixture logs the same timer writes in order.
trait Construction {
    fn refund(&mut self, refund: FoundationRefund) -> BuildAction;
    fn attack_part(&self, worker: UnitHandle, complex: UnitHandle) -> Option<UnitHandle>;
    fn in_work_reach(&self, worker: UnitHandle, part: UnitHandle) -> bool;
    fn beside(&mut self, worker: UnitHandle, site: (Option<UnitClassHandle>, UnitHandle)) -> bool;
    fn gate_side_part(&self, target: UnitHandle) -> bool;
    fn footprint_clear(&self, site: &Build) -> bool;
    fn site_free(&self, site: &Build) -> bool;
    fn command(&mut self, worker: UnitHandle) -> i64;
    fn reset_physics(&mut self, worker: UnitHandle);
    fn build(&self, goal: GoalId) -> Build;
    fn other_goal_queued(&self, worker: UnitHandle, goal: GoalId) -> bool;
    fn farm_users(&mut self, farm: Option<UnitHandle>) -> u32;
    #[cfg(not(test))]
    fn prepare_part(&mut self, part: Foundation, receipt: &WorkReceipt) -> WorkEffect;
    #[cfg(test)]
    fn prepare_part(&mut self, Foundation::Start(target): Foundation, _receipt: &WorkReceipt) -> WorkEffect {
        WorkEffect::Foundation(target)
    }
    fn begin_work(&mut self, tick: WorkTick) -> Option<PreparedWork>;
    fn can_afford_repair(&mut self, site: (Option<UnitHandle>, UnitHandle), amount: i32) -> bool;
    fn pay(&mut self, player: Option<PlayerHandle>, node: u64, fraction: f32);
    fn set_hit_points(&mut self, unit: UnitHandle, hit_points: i32) -> Option<IconRefresh>;
    fn can_produce(&mut self, target: Option<UnitHandle>, outer: Option<UnitHandle>) -> bool;
    fn fields(&mut self, unit: Option<UnitHandle>) -> EeUnitsBuildUnit;
    fn build_time(&self, node: u64) -> i32;
    fn timer(&mut self, worker: UnitHandle, time: i32);
    fn production(&mut self, worker: UnitHandle, time: i32);
    fn stop_for_work(&mut self, worker: UnitHandle, building: bool);
}

impl Construction for crate::World {
    fn refund(&mut self, refund: FoundationRefund) -> BuildAction {
        let player = super::rec::unit_in(self, refund.worker).and_then(|u| self.player_key(u.rts.mPlayer?));
        if let Some((player, (resource, amount))) = player.zip(refund.credit) {
            super::player_kind::add_resource_in(self, player, resource, amount);
        }
        let resource = refund.credit.map_or(2, |(index, _)| index + 1);
        if resource == 7 {
            return refund.destination(self);
        }
        let pricing =
            crate::tech::pricing::PreparedCost::in_world(self, refund.node, ee_data::known::unit::CITIZEN as _);
        let computer =
            self.player_by_handle(player).and_then(|p| p.computer.as_deref()).map(|cp| cp.fields.cost_scale());
        BuildAction::Price(RefundPrice { refund, resource, pricing, computer })
    }

    fn attack_part(&self, worker: UnitHandle, complex: UnitHandle) -> Option<UnitHandle> {
        super::uu_spots::attack_part_in(self, Some(worker), Some(complex))
    }
    fn in_work_reach(&self, worker: UnitHandle, part: UnitHandle) -> bool {
        crate::combat::cg_query::cgq_in_work_reach(self, Some(worker), Some(part))
    }
    #[cfg(not(test))]
    fn beside(&mut self, worker: UnitHandle, site: (Option<UnitClassHandle>, UnitHandle)) -> bool {
        let mut tiles = Vec::new();
        super::ucn_noted::surrounding_tiles_in(self, (site.0, site.1.raw_u64()), &mut tiles, 1, false);
        let worker = self.units().get_by_handle(worker).expect("a live worker");
        tiles.contains(&[worker.rts.mTileX, worker.rts.mTileY])
    }
    #[cfg(test)]
    fn beside(&mut self, _worker: UnitHandle, _site: (Option<UnitClassHandle>, UnitHandle)) -> bool {
        false
    }
    fn gate_side_part(&self, target: UnitHandle) -> bool {
        crate::world::UnitView::from_world_handle(self, target)
            .and_then(|view| crate::combat::reads::side_part_in(self, &view))
            .unwrap_or(false)
    }
    fn footprint_clear(&self, site: &Build) -> bool {
        super::world::footprint_clear(
            &mut super::uu_cases::View(self),
            site.target.object(),
            site.player,
            site.target_type,
            self,
        )
    }
    fn site_free(&self, site: &Build) -> bool {
        super::world::site_free(
            &mut super::uu_cases::View(self),
            site.target.object(),
            site.player,
            site.target_type,
            self,
        )
    }
    fn command(&mut self, worker: UnitHandle) -> i64 {
        i64::from(crate::world::UnitView::from_world_handle(self, worker).expect("a unit handle").command_type())
    }
    fn reset_physics(&mut self, worker: UnitHandle) {
        if let Some(u) = self.units_mut().get_by_handle_mut(worker) {
            u.complex.mCurrentPhysicsAction = 0;
        }
    }
    fn build(&self, goal: GoalId) -> Build {
        state_in(self, goal)
    }
    fn other_goal_queued(&self, worker: UnitHandle, goal: GoalId) -> bool {
        other_goal_queued(self, worker, goal)
    }
    fn farm_users(&mut self, farm: Option<UnitHandle>) -> u32 {
        self.units_mut().resource_users(UnitHandle::opt_u64(farm))
    }
    #[cfg(not(test))]
    fn prepare_part(&mut self, part: Foundation, receipt: &WorkReceipt) -> WorkEffect {
        WorkEffect::Foundation(part.prepare(self, receipt.outer, receipt.node))
    }
    fn begin_work(&mut self, tick: WorkTick) -> Option<PreparedWork> {
        tick.prepare_in(self)
    }
    fn can_afford_repair(&mut self, (outer, worker): (Option<UnitHandle>, UnitHandle), amount: i32) -> bool {
        #[cfg(not(test))]
        {
            let player = super::rec::unit_in(self, worker).and_then(|u| self.player_key(u.rts.mPlayer?));
            player.is_some()
                && super::player_econ::game::can_repair_in(
                    self,
                    player,
                    (UnitHandle::opt_u64(outer), worker.raw_u64()),
                    amount as u32,
                )
        }
        #[cfg(test)]
        {
            let _ = (outer, worker, amount);
            false
        }
    }
    fn pay(&mut self, player: Option<PlayerHandle>, node: u64, fraction: f32) {
        #[cfg(not(test))]
        if let Some(player) = player {
            crate::cp::player_game::pay_in(self, player, crate::ids::TechNodeId::from_raw(node), 0x20, fraction);
        }
        #[cfg(test)]
        let _ = (player, node, fraction);
    }
    fn set_hit_points(&mut self, unit: UnitHandle, hit_points: i32) -> Option<IconRefresh> {
        super::eu_body::set_points_in(self, unit.raw_u64(), i64::from(hit_points))
    }
    fn can_produce(&mut self, target: Option<UnitHandle>, outer: Option<UnitHandle>) -> bool {
        #[cfg(not(test))]
        {
            let Some(player) = super::rec::unit_in(self, target).and_then(|u| self.player_key(u.rts.mPlayer?)) else {
                return false;
            };
            let technology = super::rec::unit_and_class_in(self, outer).and_then(|(_, c)| c);
            let technology = technology.map_or(0, |c| self.technology_of(self.player_by_handle(player), c));
            super::player_kind::can_produce_in(
                self,
                player,
                (technology, ee_data::known::unit::CITIZEN as _, 1),
                true,
                3,
                None,
            )
        }
        #[cfg(test)]
        {
            let _ = (target, outer);
            false
        }
    }
    fn stop_for_work(&mut self, worker: UnitHandle, building: bool) {
        let mut step = super::step::UnitStep::for_tick(self, worker);
        if building {
            step.drop_path();
        }
        step.halt_goal(if building { 6 } else { 3 });
    }
    fn fields(&mut self, unit: Option<UnitHandle>) -> EeUnitsBuildUnit {
        let Some(unit) = unit else { return EeUnitsBuildUnit::default() };
        let view = crate::world::UnitView::from_world_handle(self, unit).expect("a unit handle");
        super::rust_goal::build_unit_in(self, &view, false)
    }
    fn build_time(&self, node: u64) -> i32 {
        crate::ids::TechNodeId::from_raw(node).map_or(0, |id| super::tech_cases::node_info(self, id).2)
    }
    fn timer(&mut self, worker: UnitHandle, time: i32) {
        let _ = super::uc_body::UnitEdit::WorkTimer(time).apply_in(self, worker);
    }
    fn production(&mut self, worker: UnitHandle, time: i32) {
        let _ = super::uc_body::UnitEdit::ProductionTime(time).apply_in(self, worker);
    }
}

struct BuildAmount {
    worker: UnitHandle,
    preview: bool,
}

impl BuildAmount {
    /// A preview records the amount without counting another builder.
    /// Correct the second tick with the amount stored by the first.
    fn compute(&self, b: &mut Build, records: &mut impl Construction) -> i32 {
        let preview = self.preview;
        let target = records.fields(b.target.object());
        let complex = records.fields(target.complex);
        let outer = if complex.first.is_none() || complex.first == target.complex {
            complex
        } else {
            records.fields(complex.first)
        };
        let max = outer.max_hit_points;
        let mut workers = outer.builders;
        if preview && workers < 2 {
            workers = 1;
        }
        let w = records.fields(Some(self.worker));
        let mut amount = if !w.instant_build {
            if outer.built {
                let a = um_ceil((w.repair_rate as f32 * 0.01) * max as f32);
                um_ceil(3.0 / (workers as f32 + 2.0) * a as f32)
            } else {
                let count = workers as f32;
                let factor = target.build_time_scale;
                let maximum = max as f32;
                let build_time = records.build_time(b.node);
                let rate = maximum / ((build_time as f32 * factor) * (3.0 / (count + 2.0)));
                um_ceil(w.work_rate as f32 * rate / count).min(max)
            }
        } else {
            max.wrapping_sub(outer.hit_points)
        };
        amount = amount.max(1);
        amount = amount.min(max.wrapping_sub(outer.hit_points));
        if !b.worker_counted {
            if !preview {
                b.first_tick_adjusted = false;
                b.worker_counted = true;
            }
            b.first_tick_amount = amount;
        } else if !b.first_tick_adjusted && !preview {
            amount = amount.wrapping_mul(2).wrapping_sub(b.first_tick_amount);
            b.first_tick_adjusted = true;
        }
        amount
    }
}

/// Beginning a cycle sets the work timer before the production time. At
/// the end of a tick only successful work updates production, then all
/// workers reset their timer from the post-payment records.
pub enum BuildSchedule {
    WaitForSite,
    Begin { target: Option<UnitHandle>, complex: Option<UnitHandle>, node: u64 },
    Tick { outer: Option<UnitHandle>, paid_work: Option<u64> },
}

impl BuildSchedule {
    fn apply(self, worker: UnitHandle, records: &mut impl Construction) {
        match self {
            Self::WaitForSite => records.stop_for_work(worker, false),
            Self::Begin { target, complex, node } => {
                let w = records.fields(Some(worker));
                let built = records.fields(complex).built;
                records.timer(worker, if built { 1000 } else { w.work_rate });
                let u = records.fields(target);
                let max = u.max_hit_points;
                let time = if !w.instant_build {
                    let build_time = records.build_time(node);
                    lrintf(build_time as f32 * (max.wrapping_sub(u.hit_points) as f32 / max as f32))
                } else {
                    1
                };
                records.production(worker, time);
                records.stop_for_work(worker, true);
            }
            Self::Tick { outer, paid_work } => {
                let building = records.fields(outer);
                let worker_fields = if !building.built || paid_work.is_some() {
                    records.fields(Some(worker))
                } else {
                    EeUnitsBuildUnit::default()
                };
                if let Some(node) = paid_work {
                    let max = building.max_hit_points;
                    let remaining = if !worker_fields.instant_build {
                        let speed = building.build_time_scale;
                        let cost = records.build_time(node);
                        lrintf((max.wrapping_sub(building.hit_points) as f32 / max as f32) * (cost as f32 * speed))
                    } else {
                        1
                    };
                    records.production(worker, remaining);
                }
                records.timer(worker, if building.built { 1000 } else { worker_fields.work_rate });
            }
        }
    }
}

/// `ReplaceUnit`: a building replaced by another unit is followed, dropped when the new one is an enemy's.
pub fn replace_unit(
    goal: GoalId,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) {
    let mut b = state(host, goal, sim_world);
    let Held::Object(t) = b.target else { return };
    let Some(complex) = host.build_unit(Some(t), sim_world).complex.filter(|&complex| Some(complex) == old) else {
        return;
    };
    host.dereference(complex, sim_world);
    let new = new.filter(|&new| host.friendly(b.player, new, sim_world));
    if let Some(new) = new {
        host.reference(new, sim_world);
    }
    b.target = Held::of(new);
    put_for(host, goal, b, sim_world);
}

/// The citizen's own order and automatic waypoints do not block the next job.
pub(super) fn other_goal_queued(world: &crate::World, worker: UnitHandle, goal: GoalId) -> bool {
    super::rec::unit_in(world, worker).and_then(|u| u.owned_goal_queue(0)).is_some_and(|queue| {
        queue.goals.iter().any(|&other| other != Some(goal) && !super::goals::auto_waypoint_in(world.goals(), other))
    })
}

/// A price is sampled before the cost trace. Credit the live worker's
/// player afterwards. The last credit shares the destination read.
pub struct FoundationRefund {
    outer: UnitHandle,
    worker: UnitHandle,
    node: crate::ids::TechNodeId,
    point: [f32; 3],
    credit: Option<(i32, i32)>,
}

impl FoundationRefund {
    fn destination(self, records: &mut impl Construction) -> BuildAction {
        let point = if self.point[0] <= 0.0 { records.fields(Some(self.outer)).location } else { self.point };
        BuildAction::Location { outer: Some(self.outer), cancel: None, point }
    }
}

pub struct RefundPrice {
    refund: FoundationRefund,
    resource: i32,
    pricing: crate::tech::pricing::PreparedCost,
    computer: Option<crate::cp::player::CostScale>,
}

impl RefundPrice {
    fn finish(mut self, world: &crate::World) -> BuildStep {
        let cost = self.pricing.resource(world, self.resource, 1.);
        self.refund.credit = Some((self.resource, self.computer.map_or(cost, |scale| scale.apply(cost))));
        BuildStep::Refund(self.refund)
    }
}

pub enum BuildStep {
    Refund(FoundationRefund),
    Command(WorkTick),
    ClearSite(GoalId),
    Animated { worker: UnitHandle, target: Option<UnitHandle>, complex: Option<UnitHandle>, node: u64 },
}

pub enum BuildAction {
    Price(RefundPrice),
    Gate { complex: UnitHandle, part: Option<UnitHandle> },
    Resources,
    Wait,
    Clear(UnitHandle),
    Begin { target: Option<UnitHandle>, complex: Option<UnitHandle>, node: u64, effect: i32 },
    Deposit { complex: UnitHandle, schedule: BuildSchedule },
    Location { outer: Option<UnitHandle>, cancel: Option<u64>, point: [f32; 3] },
    Gather(UnitHandle),
    Tend { target: Option<UnitHandle>, deposit: bool },
    Wall,
    Drop(UnitHandle),
    Help(UnitHandle),
}

impl super::goal_obj::GoalMutation for BuildStep {
    type Pending = Option<BuildAction>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        self.advance(world)
    }
}

impl BuildStep {
    /// A shift-queued build only falls through to the smart task for a farm.
    /// Count users after queue checks, since the lookup can insert a zero entry.
    fn next_work(records: &mut impl Construction, tick: WorkTick) -> Option<BuildAction> {
        let worker = records.fields(Some(tick.worker));
        if !worker.human || records.other_goal_queued(tick.worker, tick.goal) {
            return None;
        }
        let Held::Object(unit) = records.build(tick.goal).target else { return None };
        let site = records.fields(Some(unit));
        let target = site.complex;
        if site.unit_type == UNIT_TYPE_FARM {
            if (records.farm_users(Some(unit)) as i32) < 1 {
                Some(BuildAction::Gather(unit))
            } else {
                Some(BuildAction::Tend { target, deposit: false })
            }
        } else if worker.shift_queued_build {
            None
        } else if matches!(site.unit_type, UNIT_TYPE_GRANARY_IMPROVED | UNIT_TYPE_GRANARY | UNIT_TYPE_ROBOTIC_FARM) {
            Some(BuildAction::Tend { target, deposit: true })
        } else if site.wall && !site.tower {
            Some(BuildAction::Wall)
        } else {
            let drop_site = target.filter(|_| site.drop_site);
            Some(drop_site.map_or(BuildAction::Help(unit), BuildAction::Drop))
        }
    }

    fn advance(self, records: &mut impl Construction) -> Option<BuildAction> {
        let tick = match self {
            Self::Refund(refund) => return Some(records.refund(refund)),
            Self::Command(tick) => tick,
            Self::ClearSite(goal) => {
                let target = records.build(goal).target.object();
                let u = records.fields(target);
                return (!matches!(u.unit_type, UNIT_TYPE_FARM | UNIT_TYPE_ROBOTIC_FARM) && u.tile && u.valid)
                    .then(|| target.map(BuildAction::Clear))
                    .flatten();
            }
            Self::Animated { worker, target, complex, node } => {
                let site = records.fields(complex);
                let schedule = BuildSchedule::Begin { target, complex, node };
                if let Some(complex) = complex.filter(|_| site.hit_points > 0 && site.built) {
                    return Some(BuildAction::Deposit { complex, schedule });
                }
                schedule.apply(worker, records);
                return None;
            }
        };
        match records.command(tick.worker) {
            ACTION_MOVE_TO_REPAIR_SITE => {
                records.reset_physics(tick.worker);
                None
            }
            ACTION_CHANGE_TARGET_FOR_SPECIAL_REPAIR => {
                let target = records.build(tick.goal).target.object();
                let u = records.fields(target);
                let complex = u.complex.filter(|_| u.category == CATEGORY_GATE)?;
                Some(BuildAction::Gate { complex, part: records.attack_part(tick.worker, complex) })
            }
            ACTION_INSUFFICIENT_RESOURCES => Some(BuildAction::Resources),
            ACTION_TASK_SMART_CITIZEN => Self::next_work(records, tick),
            ACTION_CONVERT_TO_LOCATION_GOAL => {
                let b = records.build(tick.goal);
                let complex = records.fields(b.target.object()).complex;
                let c = records.fields(complex);
                let outer = c.first.or(complex);
                let site = if outer == complex { c } else { records.fields(outer) };
                let cancel = (site.foundation && site.hit_points > 0).then_some(b.node);
                let point = if cancel.is_none() && b.location[0] <= 0.0 { site.location } else { b.location };
                Some(BuildAction::Location { outer, cancel, point })
            }
            ACTION_WAIT_FOR_BUILD_SITE_TO_CLEAR => {
                BuildSchedule::WaitForSite.apply(tick.worker, records);
                Some(BuildAction::Wait)
            }
            ACTION_REPAIR_BUILDING => {
                let b = records.build(tick.goal);
                let target = b.target.object();
                let complex = records.fields(target).complex;
                Some(BuildAction::Begin { target, complex, node: b.node, effect: b.technology })
            }
            _ => None,
        }
    }
}

/// Only callbacks run outside the build step. Recheck the site after animation
/// and compute the production time from the post-deposit records.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let mut next = BuildStep::Command(WorkTick { goal, worker: unit });
    while let Some(action) = host.prepare_step(next, sim_world) {
        match action {
            BuildAction::Gate { complex, part } => {
                replace_unit(goal, Some(complex), part, host, sim_world);
            }
            BuildAction::Resources => host.build_event(goal, sim_world),
            BuildAction::Wait => {
                host.set_animation(unit, 7, sim_world);
                next = BuildStep::ClearSite(goal);
                continue;
            }
            BuildAction::Clear(target) => host.clear_site(target, sim_world),
            BuildAction::Begin { target, complex, node, effect } => {
                host.play_effect(unit, effect, sim_world);
                host.face_target(unit, target, sim_world);
                host.set_animation(unit, 1, sim_world);
                next = BuildStep::Animated { worker: unit, target, complex, node };
                continue;
            }
            BuildAction::Deposit { complex, schedule } => {
                host.deposit(unit, Some(complex), sim_world);
                host.schedule(unit, schedule, sim_world);
            }
            BuildAction::Location { outer, cancel, point } => {
                if let Some((node, outer)) = cancel.zip(outer) {
                    host.remove_foundation(outer, sim_world);
                    let node = crate::ids::TechNodeId::from_raw(node).expect("a live tech node");
                    next = BuildStep::Refund(FoundationRefund { outer, worker: unit, node, point, credit: None });
                    continue;
                }
                host.location_goal(unit, point, sim_world);
            }
            BuildAction::Price(price) => {
                next = price.finish(sim_world);
                continue;
            }
            BuildAction::Gather(resource) => {
                host.assign_gather(unit, Some(resource), None, sim_world);
                host.start_action(unit, ACTION_MOVE_TO_RESOURCE, sim_world);
            }
            BuildAction::Tend { target, deposit } => {
                if deposit {
                    host.deposit(unit, target, sim_world);
                }
                host.tend_next_farm(unit, target, sim_world);
            }
            BuildAction::Wall => {
                let site = host.nearest_site(unit, sim_world);
                if site.is_some() {
                    let player = host.build_unit(site, sim_world).player;
                    let copy = host.new_goal(GOAL_BUILD_REPAIR, false, sim_world);
                    create(copy, player, site, host, sim_world);
                    host.set_goal(unit, copy, 0, 0, sim_world);
                    host.start_action(unit, ACTION_MOVE_TO_REPAIR_SITE, sim_world);
                }
            }
            BuildAction::Drop(target) => {
                host.deposit(unit, Some(target), sim_world);
                if host.goal_arg(goal, sim_world) {
                    host.gather_near(unit, target, sim_world);
                }
            }
            BuildAction::Help(target) => host.help_build_nearby(unit, target, sim_world),
        }
        break;
    }
}

/// Resolve the build record and its related site/worker fields together.
/// Publish a preview before asking the player's economy about affordability.
pub struct SiteCheck {
    goal: GoalId,
    worker: UnitHandle,
    condition: SiteCondition,
}
enum SiteCondition {
    InRange,
    GateOpen,
    Clear,
    Valid,
    Destroyed,
    NotPaid,
    IsBuild,
    RepairCost,
    Visible,
}
enum SiteAnswer {
    Clear(UnitHandle),
    Ready(bool),
    Repair { outer: Option<UnitHandle>, amount: i32 },
}

/// Orders issued to obstructing units can change goals. Release the World
/// before dispatching them, retaining the result of the original check.
pub(crate) enum SiteResult {
    Ready(bool),
    Clear(UnitHandle),
}
impl SiteResult {
    fn finish(self, host: &mut (impl BuildHost + ?Sized), sim_world: &mut crate::World) -> bool {
        match self {
            Self::Ready(value) => value,
            Self::Clear(target) => {
                host.clear_site(target, sim_world);
                false
            }
        }
    }
}

impl super::goal_obj::GoalMutation for SiteCheck {
    type Pending = SiteResult;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let mut b = state_in(world, self.goal);
        let answer = self.test(&mut b, world);
        if matches!(answer, SiteAnswer::Repair { .. }) {
            GoalUpdate::Build(b).apply_in(world.goals_mut(), self.goal);
        }
        answer.resolve(self.worker, world)
    }
}

impl SiteAnswer {
    fn resolve(self, worker: UnitHandle, records: &mut impl Construction) -> SiteResult {
        match self {
            Self::Ready(value) => SiteResult::Ready(value),
            Self::Clear(target) => SiteResult::Clear(target),
            Self::Repair { outer, amount } => SiteResult::Ready(!records.can_afford_repair((outer, worker), amount)),
        }
    }
}

impl SiteCheck {
    fn test(&self, b: &mut Build, records: &mut impl Construction) -> SiteAnswer {
        let t = b.target.object();
        let unit = self.worker;
        SiteAnswer::Ready(match self.condition {
            SiteCondition::InRange => at_build_site(b, unit, records),
            SiteCondition::GateOpen => {
                let u = records.fields(t);
                u.category == CATEGORY_GATE
                    && !u.complex.is_some_and(|gate| records.gate_side_part(gate))
                    && records.fields(u.complex).command != ACTION_CLOSED
            }
            SiteCondition::Clear => {
                let clear = records.footprint_clear(b);
                if let Some(site) = t.filter(|_| !clear) {
                    if !matches!(records.fields(t).unit_type, UNIT_TYPE_FARM | UNIT_TYPE_ROBOTIC_FARM) {
                        return SiteAnswer::Clear(site);
                    }
                }
                clear
            }
            SiteCondition::Valid => records.site_free(b),
            SiteCondition::Destroyed => t.is_none() || records.fields(t).hit_points == 0,
            SiteCondition::NotPaid => {
                if t.is_none() {
                    return SiteAnswer::Ready(false);
                }
                let site = records.fields(t);
                let outer = site.first.or(t);
                !site.paid_for && !records.can_produce(t, outer)
            }
            SiteCondition::IsBuild => {
                !b.repair || matches!(records.fields(t).unit_type, UNIT_TYPE_GRANARY_IMPROVED | UNIT_TYPE_GRANARY)
            }
            SiteCondition::RepairCost => {
                if !b.repair {
                    return SiteAnswer::Ready(false);
                }
                let outer = records.fields(t).first.or(t);
                let amount = BuildAmount { worker: unit, preview: true }.compute(b, records);
                return SiteAnswer::Repair { outer, amount };
            }
            SiteCondition::Visible => {
                if t.is_none() {
                    return SiteAnswer::Ready(false);
                }
                let w = records.fields(Some(unit));
                let scale = records.fields(t).tile_size;
                let mut range = w.line_of_sight * w.line_of_sight;
                range += scale as f32;
                let p = Ge3DPoint { x: w.location[0], y: w.location[1], z: w.location[2] };
                let c = Ge3DPoint { x: b.center[0], y: b.center[1], z: b.center[2] };
                p.distance_to_squared(c) <= range
            }
        })
    }
}

/// The triggers that ask about the building site. The others are the base goal's.
pub(super) fn is_site_trigger(event: i64) -> bool {
    matches!(
        event,
        TRIGGER_BUILDING_REPAIRED
            | TRIGGER_REPAIR_SITE_IN_RANGE
            | TRIGGER_REPAIR_IS_SPECIAL_UNIT
            | TRIGGER_BUILD_SITE_CLEAR
            | TRIGGER_BUILD_SITE_VALID
            | TRIGGER_BUILDING_DESTROYED
            | TRIGGER_BUILDING_NOT_PAID_FOR
            | TRIGGER_GOAL_IS_BUILD
            | TRIGGER_CANNOT_AFFORD_REPAIR
            | TRIGGER_BUILD_SITE_VISIBLE
    )
}

/// `EvaluateCondition`: the build/repair triggers; others the base goal's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) -> bool {
    let condition = match event {
        TRIGGER_BUILDING_REPAIRED => return finish_building(goal, unit, host, sim_world),
        TRIGGER_REPAIR_SITE_IN_RANGE => SiteCondition::InRange,
        TRIGGER_REPAIR_IS_SPECIAL_UNIT => SiteCondition::GateOpen,
        TRIGGER_BUILD_SITE_CLEAR => SiteCondition::Clear,
        TRIGGER_BUILD_SITE_VALID => SiteCondition::Valid,
        TRIGGER_BUILDING_DESTROYED => SiteCondition::Destroyed,
        TRIGGER_BUILDING_NOT_PAID_FOR => SiteCondition::NotPaid,
        TRIGGER_GOAL_IS_BUILD => SiteCondition::IsBuild,
        TRIGGER_CANNOT_AFFORD_REPAIR => SiteCondition::RepairCost,
        TRIGGER_BUILD_SITE_VISIBLE => SiteCondition::Visible,
        _ => return base_condition(event),
    };
    host.check_site(SiteCheck { goal, worker: unit, condition }, sim_world)
}

pub enum WorkPhase {
    Begin(WorkTick),
    Finish(WorkReceipt),
    Foundation(WorkReceipt, Foundation),
    Schedule { worker: UnitHandle, schedule: BuildSchedule },
}

pub struct WorkReceipt {
    worker: UnitHandle,
    outer: Option<UnitHandle>,
    node: u64,
    repair: Option<(i32, i32)>,
}

pub enum Foundation {
    Start(UnitHandle),
    #[cfg(not(test))]
    Next(UnitHandle),
    #[cfg(not(test))]
    AfterWonder(UnitHandle),
    #[cfg(not(test))]
    AfterSelection(UnitHandle),
}

pub struct WorkPause {
    receipt: WorkReceipt,
    effect: WorkEffect,
}

enum WorkEffect {
    Selection(IconRefresh, Option<Foundation>),
    #[cfg(not(test))]
    Foundation(super::goal_view::FoundationEffect),
    #[cfg(test)]
    Foundation(UnitHandle),
}

impl WorkPause {
    fn resume(self, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> WorkPhase {
        let receipt = self.receipt;
        let next = match self.effect {
            WorkEffect::Selection(ui, next) => {
                ui.deliver(sim_world);
                next
            }
            #[cfg(not(test))]
            WorkEffect::Foundation(effect) => effect.run(host.world_owner(), receipt.outer, sim_world),
            #[cfg(test)]
            WorkEffect::Foundation(target) => {
                host.foundation_started((receipt.outer, target), receipt.node);
                None
            }
        };
        match next {
            Some(part) => WorkPhase::Foundation(receipt, part),
            None => WorkPhase::Finish(receipt),
        }
    }
}

impl WorkReceipt {
    fn finish(self, records: &mut impl Construction) {
        // A foundation callback can change the payer and the remaining work.
        if let Some((amount, max)) = self.repair {
            let player = records.fields(self.outer).player;
            records.pay(player, self.node, amount as f32 / max as f32);
        }
        BuildSchedule::Tick { outer: self.outer, paid_work: Some(self.node) }.apply(self.worker, records);
    }
}

impl super::goal_obj::GoalMutation for WorkPhase {
    type Pending = Option<WorkPause>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        self.advance(world)
    }
}

impl WorkPhase {
    fn advance(self, records: &mut impl Construction) -> Option<WorkPause> {
        let tick = match self {
            Self::Begin(tick) => tick,
            Self::Foundation(receipt, part) => {
                let effect = records.prepare_part(part, &receipt);
                return Some(WorkPause { receipt, effect });
            }
            Self::Finish(receipt) => {
                receipt.finish(records);
                return None;
            }
            Self::Schedule { worker, schedule } => {
                schedule.apply(worker, records);
                return None;
            }
        };
        let worker = tick.worker;
        let PreparedWork { target, outer, max, work } = records.begin_work(tick)?;
        let approved = work.filter(|credit| {
            if let Some(player) = credit.payer {
                records.pay(Some(player), credit.node, 1.0);
            }
            !credit.repair || records.can_afford_repair((outer, worker), credit.amount)
        });
        let Some(WorkCredit { amount, node, repair, .. }) = approved else {
            BuildSchedule::Tick { outer, paid_work: None }.apply(worker, records);
            return None;
        };
        let building = records.fields(outer);
        let points = building.hit_points.wrapping_add(amount).min(max);
        let notice = outer.and_then(|outer| records.set_hit_points(outer, points));
        let foundation = (building.foundation && points > 1).then_some(Foundation::Start(target));
        let receipt = WorkReceipt { worker, outer, node, repair: repair.then_some((amount, max)) };
        if let Some(ui) = notice {
            return Some(WorkPause { receipt, effect: WorkEffect::Selection(ui, foundation) });
        }
        if let Some(part) = foundation {
            let effect = records.prepare_part(part, &receipt);
            return Some(WorkPause { receipt, effect });
        }
        receipt.finish(records);
        None
    }
}

/// Commit the work and both timers together unless a notification or a
/// foundation transition must run before repair payment and scheduling.
pub fn work(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let mut phase = WorkPhase::Begin(WorkTick { goal, worker: unit });
    while let Some(pause) = host.advance_work(phase, sim_world) {
        phase = pause.resume(host, sim_world);
    }
}

/// `Abandon`: the computer player's build manager told of its unbuilt building.
fn abandon(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &crate::World) {
    let t = state(host, goal, sim_world).target.object();
    if !host.build_unit(Some(unit), sim_world).computer || t.is_none() {
        return;
    }
    let complex = host.build_unit(t, sim_world).complex;
    if !host.build_unit(complex, sim_world).built {
        host.abandon_building(unit, complex);
    }
}

/// `Start`: to the site, or to the next job without a building.
fn start(goal: GoalId, unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &mut crate::World) {
    let action = if state(host, goal, sim_world).target == Held::None {
        ACTION_TASK_SMART_CITIZEN
    } else {
        ACTION_MOVE_TO_REPAIR_SITE
    };
    host.start_action(unit, action, sim_world);
}

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

/// The checksum after the base goal's: the site's bits, the player, the building, class and technology ids, the
/// size, the first tick's amount and the flags.
pub fn checksum(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) -> i64 {
    host.identity(goal, sim_world).checksum()
}

impl BuildIdentity {
    pub(super) fn checksum(self) -> i64 {
        let BuildIdentity { state: b, player, target, class_type, node } = self;
        let target = target.unwrap_or(0) as i32;
        let mut sum = bits(b.location[0]);
        for v in [b.location[1], b.location[2], b.center[0]] {
            sum = sum.wrapping_add(bits(v));
        }
        sum = sum.wrapping_add(bits(b.center[1]).wrapping_add(player));
        for v in [
            target,
            b.technology,
            b.target_type,
            b.scale,
            b.first_tick_amount,
            class_type,
            i32::from(b.worker_counted),
            i32::from(b.first_tick_adjusted),
            i32::from(b.repair),
            node,
        ] {
            sum = sum.wrapping_add(v);
        }
        i64::from(sum)
    }

    pub(super) fn dump(self, host: &mut dyn BuildHost) {
        let BuildIdentity { state: b, player, target, class_type, node } = self;
        let g = "OUT OF SYNCH DUMP:  EEUGBuildRepair";
        let [x, y, z] = b.location.map(f64::from);
        host.append(&format!("{g} Target Location ({x:6.6}, {y:6.6}, {z:6.6})\n"));
        let [x, y, z] = b.center.map(f64::from);
        host.append(&format!("{g} Target Center ({x:6.6}, {y:6.6}, {z:6.6})\n"));
        host.append(&format!("{g} Player Number {player}\n"));
        let id = target.unwrap_or(u32::MAX);
        host.append(&format!("{g} Target Unit ID #{}\n", hex8(id)));
        host.append(&format!("{g} Target Class {class_type}\n"));
        host.append(&format!("{g} Target Tech Tree Node ID {node}\n"));
        host.append(&format!("{g} Target Tech Tree ID {}\n", b.technology));
        host.append(&format!("{g} Target Type {}\n", b.target_type));
        host.append(&format!("{g} Target Scale {}\n", b.scale));
        host.append(&format!("{g} Amount added to First Tick {}\n", b.first_tick_amount));
        host.append(&format!("{g} Construction Worker Count Incremented Flag Value {}\n", i32::from(b.worker_counted)));
        host.append(&format!("{g} First Tick Adjustment Made Flag Value {}\n", i32::from(b.first_tick_adjusted)));
        host.append(&format!("{g} Is Repair Flag Value {}\n", i32::from(b.repair)));
    }
}

/// The out-of-synch dump.
pub fn dump(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) {
    host.identity(goal, sim_world).dump(host);
}

fn flag(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

/// `GetDebugLine`: the site's tile, the building's type and the builder-counted flag.
pub fn debug_line(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) {
    let b = state(host, goal, sim_world);
    host.append(&format!(
        "build at {},{}, obj {} ({}):",
        um_floor(b.location[0]),
        um_floor(b.location[1]),
        b.target_type,
        flag(b.worker_counted)
    ));
}

/// `GetDebugText`: the site's tile, the building's name and the builder-counted flag.
pub fn debug_text(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) {
    let b = state(host, goal, sim_world);
    host.append(&format!("BuildRepair: at {},{}\nObject:", um_floor(b.location[0]), um_floor(b.location[1])));
    match b.target {
        Held::Object(t) => host.append_class_name(t, sim_world),
        _ => host.append("None"),
    }
    host.append(&format!("\nConstructionWorkerCountIncremented:{}\n", flag(b.worker_counted)));
}

fn save_point(p: [f32; 3], host: &mut dyn BuildHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p {
        let result = host.write_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

fn load_point(p: &mut [f32; 3], host: &mut dyn BuildHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p.iter_mut() {
        let result = host.read_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

/// `Save`'s part after the base goal's: the building's id (-1 once gone), the flags, the first tick's amount, the
/// repair flag and, from 0.254, the site and its centre; the first failing status.
pub fn save(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &crate::World) -> i32 {
    let b = state(host, goal, sim_world);
    let id = match b.target {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    let mut result = host.write_u32(id);
    if result != 0 {
        return result;
    }
    result = host.write_bool(b.worker_counted);
    if result != 0 {
        return result;
    }
    result = host.write_bool(b.first_tick_adjusted);
    if result != 0 {
        return result;
    }
    result = host.write_i32(b.first_tick_amount);
    if result == 0 {
        result = host.write_bool(b.repair);
    }
    if result == 0 && save_has_live_state(major, minor) {
        result = save_point(b.location, host);
        if result == 0 {
            result = save_point(b.center, host);
        }
    }
    result
}

/// `Load`'s part after the base goal's (the building's id resolved by `repair`).
pub fn load(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, (major, minor), host, sim_world)
}

pub(super) fn load_state(
    mut b: Build,
    goal: GoalId,
    (major, minor): (u32, u32),
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut id = 0u32;
    let mut result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    b.target = Held::Saved(id);
    put_for(host, goal, b, sim_world);
    result = host.read_bool(&mut b.worker_counted);
    if result == 0 {
        result = host.read_bool(&mut b.first_tick_adjusted);
    }
    if result == 0 {
        result = host.read_i32(&mut b.first_tick_amount);
        if result == 0 {
            result = host.read_bool(&mut b.repair);
        }
        if result == 0 && save_has_live_state(major, minor) {
            result = load_point(&mut b.location, host);
            if result == 0 {
                result = load_point(&mut b.center, host);
            }
        }
    }
    put_for(host, goal, b, sim_world);
    result
}

/// `RepairPointers`: the building from its id (referenced) and its player, class, technology, node, size and (before
/// 0.254) site; 3 when the building or its technology is missing. Saves up to 0.76 clear the builder-counted flag.
pub fn repair(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> i32 {
    host.restore_build(goal, (major, minor), sim_world)
}

/// `Suits`: citizens only
fn suits(unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &crate::World) -> bool {
    let category = host.build_unit(Some(unit), sim_world).category;
    category == CATEGORY_LAND_CITIZEN || category == CATEGORY_NAVAL_CITIZEN
}

/// These operations consume the current body immediately. None can read
/// the goal after first invoking a callback.
pub(super) enum BuildRead {
    Clone,
    Location,
    Destination,
    BuildFields,
}
impl BuildRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Location => Self::Location,
            GoalAction::Destination => Self::Destination,
            GoalAction::BuildFields => Self::BuildFields,
            _ => return None,
        })
    }

    pub(super) fn run(
        self,
        s: Build,
        goal: GoalId,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn BuildHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match self {
            Self::Clone => {
                let copy = host.new_goal(GOAL_BUILD_REPAIR, args.copy(), sim_world);
                create(copy, s.player, s.target.object(), host, sim_world);
                io.goal = Some(copy);
            }
            Self::Location => io.f[..3].copy_from_slice(&s.location),
            Self::Destination => {
                let mut out = [io.f[0], io.f[1], io.f[2]];
                if let Some(unit) = args.unit() {
                    destination(s, goal, unit, &mut out, host, sim_world);
                }
                io.f[..3].copy_from_slice(&out);
            }
            Self::BuildFields => {
                io.i[0] = i64::from(s.target_type);
                io.i[1] = i64::from(s.technology);
                io.i[2] = s.node as i64;
                io.i[3] = UnitClassHandle::opt_u64(s.class) as i64;
                return UnitHandle::opt_u64(s.target.object()) as i64;
            }
        }
        0
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = BuildRead::for_action(op) {
        return read.run(state(host, goal, sim_world), goal, args, io, host, sim_world);
    }
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::NewBuild, _) => {
            let (player, building) = args.site();
            create(goal, player, building, host, sim_world);
        }
        (GoalAction::BuildNewEmpty, _) => put_for(host, goal, Build::empty(), sim_world),
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),
        (GoalAction::StartAction, _) => return ACTION_MOVE_TO_REPAIR_SITE,
        (GoalAction::MaxPathAttempts, _) => return 3,
        (GoalAction::Suits, Some(unit)) => return i64::from(suits(unit, host, sim_world)),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Work, Some(unit)) => work(goal, unit, host, sim_world),
        (GoalAction::Start, Some(unit)) => start(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, major, minor, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, major, minor, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, major, minor, host, sim_world)),
        (GoalAction::Evaluate, Some(unit)) => return i64::from(evaluate(goal, unit, args.event(), host, sim_world)),
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, _] = args.replace();
            replace_unit(goal, old, new, host, sim_world);
        }
        (GoalAction::Abandon, Some(unit)) => abandon(goal, unit, host, sim_world),
        // SetOwner, AddCreatedUnit: the base's (empty)
        _ => {}
    }
    0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ids::UnitHandleKey;
    use crate::units::rust_goal::*;
    use std::collections::BTreeMap as Map;

    /// Units by handle, the goals' nodes, a log of the world calls and the file.
    #[derive(Default)]
    pub(crate) struct World {
        goal_count: u32,
        pub(crate) log: Vec<String>,
        pub(crate) text: String,
        pub(crate) file: Vec<String>,
        pub(crate) reads: Vec<i64>,
        pub(crate) units: Map<u64, EeUnitsBuildUnit>,
        pub(crate) refs: Map<UnitHandle, i64>,
        pub(crate) commands: Map<UnitHandle, i64>,
        pub(crate) positions: Map<UnitHandle, [f32; 3]>,
        pub(crate) free_tile: Option<[f32; 3]>,
        pub(crate) surrounding: Vec<(i32, i32)>,
        pub(crate) work_reach: bool,
        pub(crate) afford: bool,
        pub(crate) cinematic: bool,
        pub(crate) friendly: bool,
        pub(crate) clear: bool,
        pub(crate) queued: bool,
        pub(crate) users: i32,
        pub(crate) goal_state: Option<GoalId>,
        /// the gather mock's answers by name
        pub(crate) naval_random: ee_base::random::RandomStream,
        pub(crate) knobs: Map<&'static str, i64>,
        /// the world searches' answers (world.rs): the units in any radius, the footprint's tiles and units, the
        /// blocking and movable units by tile, the tile standing by unit
        pub(crate) radius_units: Vec<UnitHandle>,
        pub(crate) footprint: Vec<(i32, i32)>,
        pub(crate) footprint_units: Vec<UnitHandle>,
        pub(crate) blocking: Map<(i32, i32), Vec<UnitHandle>>,
        pub(crate) movable: Map<(i32, i32), Vec<UnitHandle>>,
        pub(crate) standing: Map<UnitHandle, i32>,
    }

    pub(crate) const P: PlayerHandle = PlayerHandle::fixture(0x50);
    pub(crate) const NODE: u64 = 0x60;
    pub(crate) const CLASS: UnitClassHandle = UnitClassHandle::fixture(0x70);
    pub(crate) const B: UnitHandle = UnitHandle::fixture(0x100);
    pub(crate) const W: UnitHandle = UnitHandle::fixture(0x200);

    impl World {
        fn technology(&self, node: u64) -> (i32, i32, i32) {
            if node == NODE {
                (77, 3, 40)
            } else {
                (0, 0, 0)
            }
        }
        /// Synthetic goal handles belong to this test's mock world.
        pub(crate) fn fresh_goal(&mut self) -> GoalId {
            let goal = GoalId::fixture(0x9000 + self.goal_count * 0x10);
            self.goal_count += 1;
            goal
        }

        pub(crate) fn unit(&mut self, u: impl UnitHandleKey) -> &mut EeUnitsBuildUnit {
            self.units.entry(UnitHandle::opt_u64(u.key())).or_default()
        }
    }

    impl World {
        pub(crate) fn find_unit(&mut self, id: u32, _complex: bool) -> Option<UnitHandle> {
            if id == 0x0100_0001 {
                Some(B)
            } else {
                None
            }
        }
    }

    impl GoalHost for World {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            crate::units::rust_goal::TEST_GOAL_OWNER
        }
        fn reference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            *self.refs.entry(o).or_default() += 1;
        }
        fn dereference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            *self.refs.entry(o).or_default() -= 1;
        }
        fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
            (u.raw() >> 8) as u32 | 0x0100_0000
        }
        fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            let x = self.unit(u);
            (i64::from(x.tile_x), i64::from(x.tile_y))
        }
        fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            true
        }
        fn unit_command(&mut self, u: UnitHandle, _sim_world: &crate::World) -> i64 {
            self.commands.get(&u).copied().unwrap_or(0)
        }
        fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {}
        fn start_action(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start {u:x} {a}"));
        }

        fn unit_position(&mut self, u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            self.positions.get(&u).copied().unwrap_or([0.0; 3])
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32, y as f32, 0.0]
        }
        fn tell_group(&mut self, u: UnitHandle, p: [f32; 3]) {
            self.log.push(format!("tell {u:x} {p:?}"));
        }
        fn set_physics_action(&mut self, u: UnitHandle, a: i64) {
            self.log.push(format!("physics {u:x} {a}"));
        }
        fn set_animation(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("animation {u:x} {a}"));
        }
        fn drop_path(&mut self, u: UnitHandle) {
            self.log.push(format!("drop path {u:x}"));
        }
        fn new_goal(&mut self, kind: u8, arg: bool, _sim_world: &mut crate::World) -> GoalId {
            self.log.push(format!("new goal {kind} {arg}"));
            self.fresh_goal()
        }
        fn file_open(&mut self) -> bool {
            true
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(format!("u{v:x}"));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(format!("i{v}"));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(format!("b{}", i32::from(v)));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            *v = self.reads.remove(0) as u32;
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            *v = self.reads.remove(0) as i32;
            0
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            *v = self.reads.remove(0) != 0;
            0
        }
        fn append(&mut self, t: &str) {
            self.text.push_str(t);
        }
        fn append_class_name(&mut self, _u: UnitHandle, _sim_world: &crate::World) {
            self.text.push_str("House");
        }
    }

    fn build_amount(
        goal: GoalId,
        worker: UnitHandle,
        preview: bool,
        host: &mut World,
        sim_world: &mut crate::World,
    ) -> i32 {
        let mut state = get(goal, sim_world);
        let amount = BuildAmount { worker, preview }.compute(&mut state, &mut Fixture { host, arena: sim_world });
        put(goal, state, sim_world);
        amount
    }

    struct Fixture<'a> {
        host: &'a mut World,
        arena: &'a mut crate::World,
    }
    impl Construction for Fixture<'_> {
        fn refund(&mut self, refund: FoundationRefund) -> BuildAction {
            self.host.log.push(format!("refund {:x} {:x}", refund.worker, refund.node.to_raw()));
            refund.destination(self)
        }
        fn attack_part(&self, _worker: UnitHandle, complex: UnitHandle) -> Option<UnitHandle> {
            Some(complex)
        }
        fn in_work_reach(&self, _worker: UnitHandle, _part: UnitHandle) -> bool {
            self.host.work_reach
        }
        fn beside(&mut self, worker: UnitHandle, _site: (Option<UnitClassHandle>, UnitHandle)) -> bool {
            let worker = *self.host.unit(worker.raw_u64());
            self.host.surrounding.contains(&(worker.tile_x, worker.tile_y))
        }
        fn gate_side_part(&self, _target: UnitHandle) -> bool {
            false
        }
        fn footprint_clear(&self, _site: &Build) -> bool {
            self.host.clear
        }
        fn site_free(&self, _site: &Build) -> bool {
            self.host.clear
        }
        fn command(&mut self, worker: UnitHandle) -> i64 {
            self.host.unit_command(worker, self.arena)
        }
        fn reset_physics(&mut self, worker: UnitHandle) {
            self.host.set_physics_action(worker, 0);
        }
        fn build(&self, goal: GoalId) -> Build {
            get(goal, self.arena)
        }
        fn other_goal_queued(&self, _worker: UnitHandle, _goal: GoalId) -> bool {
            self.host.queued
        }
        fn farm_users(&mut self, _farm: Option<UnitHandle>) -> u32 {
            self.host.users as u32
        }
        fn begin_work(&mut self, tick: WorkTick) -> Option<PreparedWork> {
            let WorkTick { goal, worker } = tick;
            let initial = get(goal, self.arena);
            let Held::Object(target) = initial.target else { return None };
            let outer = outermost(self.host.build_unit(Some(target), self.arena).complex, self.host, self.arena);
            let o = self.host.build_unit(outer, self.arena);
            let max = o.max_hit_points;
            let work = (o.hit_points < max && !self.host.cinematic).then(|| {
                if !initial.worker_counted {
                    self.host.count_builder(outer.unwrap(), BuilderChange::Join);
                }
                let amount = build_amount(goal, worker, false, self.host, self.arena);
                let state = get(goal, self.arena);
                let payer = state.payment_due(o.hit_points, o.paid_for).then(|| {
                    self.host.unit(outer).paid_for = true;
                    self.host.log.push(format!("paid {:x}", outer.unwrap()));
                    self.host.build_unit(Some(worker), self.arena).player
                });
                let payer = payer.flatten();
                WorkCredit { amount, node: state.node, repair: state.repair, payer }
            });
            Some(PreparedWork { target, outer, max, work })
        }
        fn pay(&mut self, p: Option<PlayerHandle>, n: u64, f: f32) {
            self.host.log.push(format!("pay {p:x} {n:x} {f}", p = PlayerHandle::opt_u64(p)));
        }
        fn set_hit_points(&mut self, u: UnitHandle, h: i32) -> Option<IconRefresh> {
            self.host.unit(u.raw_u64()).hit_points = h;
            self.host.log.push(format!("hit points {u:x} {h}"));
            None
        }
        fn can_afford_repair(&mut self, _site: (Option<UnitHandle>, UnitHandle), a: i32) -> bool {
            self.host.log.push(format!("afford {a}"));
            self.host.afford
        }

        fn can_produce(&mut self, _target: Option<UnitHandle>, _outer: Option<UnitHandle>) -> bool {
            false
        }
        fn stop_for_work(&mut self, worker: UnitHandle, building: bool) {
            if building {
                self.host.drop_path(worker);
            }
            let action = if building { 6 } else { 3 };
            self.host.log.push(format!("halt {worker:x} {action}"));
        }
        fn fields(&mut self, unit: Option<UnitHandle>) -> EeUnitsBuildUnit {
            self.host.build_unit(unit, self.arena)
        }
        fn build_time(&self, node: u64) -> i32 {
            self.host.technology(node).2
        }
        fn timer(&mut self, u: UnitHandle, t: i32) {
            self.host.log.push(format!("timer {u:x} {t}"));
        }
        fn production(&mut self, u: UnitHandle, t: i32) {
            self.host.log.push(format!("production {u:x} {t}"));
        }
    }

    impl BuildingLinks for Fixture<'_> {
        fn site_fields(&mut self, target: UnitHandle, _basic: bool) -> EeUnitsBuildUnit {
            self.host.build_unit(Some(target), self.arena)
        }
        fn retain_site(&mut self, target: UnitHandle) {
            self.host.reference(target, self.arena);
        }
        fn saved_site(&mut self, id: u32) -> Option<UnitHandle> {
            let unit = self.host.find_unit(id, false);
            if let Some(unit) = unit {
                self.host.reference(unit, self.arena);
            }
            unit
        }
        fn node(&self, _player: Option<PlayerHandle>, technology: i32) -> u64 {
            if technology == TECH_NONE {
                0
            } else {
                NODE
            }
        }
        fn location(&mut self, complex: UnitHandle) -> [f32; 3] {
            self.host.unit_position(complex, self.arena)
        }
    }

    impl BuildHost for World {
        fn build_unit(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsBuildUnit {
            if u.is_none() {
                return EeUnitsBuildUnit::default();
            }
            *self.unit(u)
        }
        fn create_build(&mut self, goal: GoalId, site: BuildSite, sim_world: &mut crate::World) {
            let build = Build::at_site(&mut Fixture { host: self, arena: sim_world }, site);
            put(goal, build, sim_world);
        }
        fn restore_build(&mut self, goal: GoalId, version: (u32, u32), sim_world: &mut crate::World) -> i32 {
            let mut b = get(goal, sim_world);
            let result = b.repair_links(&mut Fixture { host: self, arena: sim_world }, version);
            put(goal, b, sim_world);
            result
        }
        fn check_site(&mut self, check: SiteCheck, sim_world: &mut crate::World) -> bool {
            let mut b = get(check.goal, sim_world);
            let answer = check.test(&mut b, &mut Fixture { host: self, arena: sim_world });
            if matches!(answer, SiteAnswer::Repair { .. }) {
                put(check.goal, b, sim_world);
            }
            answer.resolve(check.worker, &mut Fixture { host: self, arena: sim_world }).finish(self, sim_world)
        }
        fn advance_work(&mut self, phase: WorkPhase, sim_world: &mut crate::World) -> Option<WorkPause> {
            phase.advance(&mut Fixture { host: self, arena: sim_world })
        }
        fn identity(&mut self, goal: GoalId, sim_world: &crate::World) -> BuildIdentity {
            let state = get(goal, sim_world);
            let target = match state.target {
                Held::Object(t) => Some(self.unit_id(t, sim_world)),
                _ => None,
            };
            BuildIdentity {
                state,
                player: if state.player == Some(P) { 2 } else { 0 },
                target,
                class_type: if state.class == Some(CLASS) { 11 } else { 0 },
                node: self.technology(state.node).0,
            }
        }
        fn count_builder(&mut self, u: UnitHandle, change: BuilderChange) {
            let d = change.apply(&mut self.unit(u).builders, true);
            if d != 0 {
                self.log.push(format!("builders {u:x} {d}"));
            }
        }
        fn complete_building(&mut self, w: UnitHandle, o: UnitHandle, t: i32) {
            self.unit(o).built = true;
            self.log.push(format!("complete {w:x} {o:x} {t}"));
        }
        fn play_effect(&mut self, u: UnitHandle, e: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("effect {u:x} {e}"));
        }
        fn finish_production(&mut self, u: UnitHandle, goal: GoalId) -> bool {
            self.log.push(format!("production {u:x} 0"));
            self.goal_state == Some(goal)
        }
        fn face_target(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("face {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
        }
        fn fill_parts(&mut self, o: UnitHandle) {
            self.log.push(format!("fill {o:x}"));
        }
        fn next_free_tile(
            &mut self,
            _u: UnitHandle,
            _t: Option<UnitHandle>,
            _sim_world: &crate::World,
        ) -> Option<[f32; 3]> {
            self.free_tile
        }
        fn remove_foundation(&mut self, outer: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("cancel {outer:x}"));
        }
        fn location_goal(&mut self, u: UnitHandle, p: [f32; 3], _sim_world: &mut crate::World) {
            self.log.push(format!("location goal {u:x} {p:?}"));
        }
        fn help_build_nearby(&mut self, u: UnitHandle, t: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("help {u:x} {t:x}"));
        }
        fn tend_next_farm(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("tend {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
        }
        fn gather_near(&mut self, u: UnitHandle, t: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("gather near {u:x} {t:x}"));
        }
        fn build_event(&mut self, goal: GoalId, sim_world: &mut crate::World) {
            let b = state(self, goal, sim_world);
            let (p, t, r) = (b.player, b.target.object(), b.repair);
            self.log.push(format!("event {:x} {:x} {r}", PlayerHandle::opt_u64(p), UnitHandle::opt_u64(t)));
        }
        fn abandon_building(&mut self, u: UnitHandle, t: Option<UnitHandle>) {
            self.log.push(format!("abandoned {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
        }
        fn prepare_step(&mut self, step: BuildStep, sim_world: &mut crate::World) -> Option<BuildAction> {
            step.advance(&mut Fixture { host: self, arena: sim_world })
        }
        fn assign_gather(
            &mut self,
            worker: UnitHandle,
            r: Option<UnitHandle>,
            s: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            self.log.push(format!(
                "new gather {r:x} {s:x} false",
                r = UnitHandle::opt_u64(r),
                s = UnitHandle::opt_u64(s)
            ));
            self.set_goal(worker, GoalId::fixture(0x7777), 0, 0, sim_world);
        }
        fn set_goal(&mut self, u: UnitHandle, g: GoalId, q: i32, f: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("set goal {u:x} {:x} {q} {f}", g.index()));
        }
        fn nearest_site(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> Option<UnitHandle> {
            None
        }
        fn clear_site(&mut self, t: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("clear site {t:x}"));
        }
        fn friendly(&mut self, _p: Option<PlayerHandle>, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            self.friendly
        }
        fn foundation_started(&mut self, (o, t): (Option<UnitHandle>, UnitHandle), node: u64) {
            let w = self.technology(node).1 == 4;
            self.unit(o).foundation = false;
            self.log.push(format!("foundation {o:x} {t:x} {w}", o = UnitHandle::opt_u64(o)));
        }
        fn goal_arg(&mut self, _g: GoalId, _sim_world: &crate::World) -> bool {
            true
        }
        fn deposit(&mut self, u: UnitHandle, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("deposit {u:x} {t:x}", t = UnitHandle::opt_u64(t)));
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.file.push(format!("f{v}"));
            0
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            *v = f32::from_bits(self.reads.remove(0) as u32);
            0
        }
    }

    /// A house at (10, 20) of size 2, 100 of 400 hit points, unbuilt; a citizen worker.
    pub(crate) fn world() -> World {
        let mut w = World { work_reach: true, afford: true, friendly: true, ..Default::default() };
        *w.unit(B) = EeUnitsBuildUnit {
            complex: Some(B),
            unit_class: Some(CLASS),
            player: Some(P),
            first: Some(B),
            unit_type: 11,
            tile_size: 2,
            category: 3,
            table_technology: 500,
            hit_points: 100,
            max_hit_points: 400,
            tile_x: 10,
            tile_y: 20,
            build_time_scale: 1.0,
            tile_node: true,
            tile: true,
            valid: true,
            paid_for: true,
            ..Default::default()
        };
        *w.unit(W) = EeUnitsBuildUnit {
            complex: Some(W),
            player: Some(P),
            first: Some(W),
            category: CATEGORY_LAND_CITIZEN,
            tile_x: 9,
            tile_y: 20,
            repair_rate: 2,
            work_rate: 1000,
            line_of_sight: 4.0,
            location: [9.5, 20.5, 0.0],
            human: true,
            ..Default::default()
        };
        w.positions.insert(B, [10.5, 20.5, 0.0]);
        w
    }

    fn goal(w: &mut World, sim_world: &mut crate::World) -> GoalId {
        let g = w.fresh_goal();
        create(g, Some(P), Some(B), w, sim_world);
        g
    }

    #[test]
    fn build_goal_records_the_workers_current_owner_during_allocation() {
        use super::super::goal_obj::GoalSeed;
        let mut world = crate::World::new();
        let id = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(id, Box::new(crate::world::Player::new()));
        let (key, worker) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.goals_mut().enable_fixture_orders();
        let worker = UnitHandle::from_u64(worker).unwrap();
        let mut site = Box::new(crate::world::Unit::new(false));
        site.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        let target = UnitHandle::from_u64(world.units_mut().insert(site, false).1).unwrap();
        let new_order =
            |world: &mut crate::World| GoalSeed::BuildByWorker { worker, target }.insert_in(world, true).unwrap();
        let missing = new_order(&mut world);
        assert_eq!(state_in(&world, missing).player, None);
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(id);
        let goal = new_order(&mut world);
        assert_eq!(state_in(&world, goal).player, world.player_key(id));
        assert_eq!(world.goals().kind_id(goal).0, crate::units::build::GOAL_BUILD_REPAIR);
    }

    #[test]
    fn construction_and_legacy_repair_bind_the_site_before_returning() {
        use crate::units::goal_obj::{GoalLinks, GoalMutation, GoalSeed};
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let class = crate::ids::ClassId::new(2);
        let mut building = crate::world::UnitClass::new();
        building.fields.mUnitType = 2;
        building.fields.mTechnology = 71;
        building.fields.mTileSize = 4;
        world.unit_classes_mut().insert(class, building);
        let mut site = Box::new(crate::world::Unit::new(false));
        site.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        site.rts.mTileX = 3;
        site.rts.mTileY = 6;
        site.unit.mUnitClass = Some(class);
        let (key, target) = world.units_mut().insert(site, false);
        world.unit_ids.register(10, target as usize);
        let goal = GoalSeed::Build { player: None, target: UnitHandle::from_u64(target) }
            .insert_in(&mut world, false)
            .unwrap();
        let b = state_in(&world, goal);
        assert_eq!((b.target, b.technology, b.scale), (Held::of(UnitHandle::from_u64(target)), 71, 4));
        assert_eq!(b.location, [3.5, 6.5, 0.]);
        assert_eq!(world.units().holders(key), Some(2));
        assert!(world.unit_ids.unregister(10, target as usize));
        for minor in [76, 254] {
            let goal = GoalSeed::Bare(GOAL_BUILD_REPAIR).insert_in(&mut world, false).unwrap();
            let saved =
                Build { target: Held::Saved(10), worker_counted: true, location: [20., 30., 1.], ..Build::empty() };
            world.goals_mut().set_kind_state(goal, GoalKind::Build(saved));
            assert_eq!((goal, GoalLinks::SavedBuild { major: 0, minor }).prepare_in(&mut world), 0);
            let restored = state_in(&world, goal);
            assert_eq!(restored.target, Held::of(UnitHandle::from_u64(target)));
            assert_eq!(restored.worker_counted, minor > 76);
            assert_eq!(restored.location, if minor == 76 { b.location } else { saved.location });
        }
        assert_eq!(world.units().holders(key), Some(4));
    }

    #[test]
    fn retirement_releases_builders_immediately_but_keeps_the_base_for_a_final_holder() {
        use crate::units::goal_obj::GoalMutation;
        use crate::units::rust_goal::GoalEffect;
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut site = Box::new(crate::world::Unit::new(true));
        site.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        site.complex.mNumBuilders = 2;
        let (key, target) = world.units_mut().insert(site, true);
        world.units_mut().add_holder(key);
        let mut goal = || {
            let id = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 1);
            let state = Build {
                worker_counted: true,
                target: Held::Object(UnitHandle::from_u64(target).unwrap()),
                ..Build::empty()
            };
            world.goals_mut().set_kind_state(id, GoalKind::Build(state));
            id
        };
        let first = goal();
        let second = goal();
        assert!(matches!((Some(first), GoalUpdate::Delete).prepare_in(&mut world), GoalEffect::Done));
        assert!(world.goals().get(first).is_none());
        assert_eq!(world.units().get(key).unwrap().complex.mNumBuilders, 1);
        assert_eq!(world.units().holders(key), Some(1));
        let GoalEffect::Final(release) = (Some(second), GoalUpdate::Delete).prepare_in(&mut world) else {
            panic!("last holder must yield to unit teardown")
        };
        assert_eq!(release.unit, crate::ids::UnitHandle::from_u64(target));
        assert!(matches!(world.goals().get(second).unwrap().state, GoalKind::Empty));
        assert_eq!(world.units().get(key).unwrap().complex.mNumBuilders, 0);
        // LastDereference keeps the final holder visible through model cleanup.
        assert_eq!(world.units().holders(key), Some(1));
        let crate::units::cu_records::Release::Complex(model) = release.release else {
            panic!("a complex building must release its model first");
        };
        let mut step = crate::units::step::UnitStep::for_tick(&mut world, target);
        let cleared = crate::units::cu_small::ModelPlacement::cleared();
        assert_eq!(model.finish_free_node(&mut step, cleared, true), Ok(true));
        assert_eq!(world.units().holders(key), Some(0));
    }

    #[test]
    fn creation_copy_and_texts() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        let b = get(g, sim_world);
        assert_eq!(b.target, Held::Object(B));
        assert_eq!(b.location, [10.5, 20.5, 0.0]);
        assert_eq!(b.center, [11.5, 21.5, 0.0]);
        assert_eq!((b.technology, b.target_type, b.scale, b.node, b.repair), (500, 11, 2, NODE, false));
        assert_eq!(w.refs[&B], 1);
        // a built building is repaired (never a farm)
        w.unit(B).built = true;
        let r = w.fresh_goal();
        create(r, Some(P), Some(B), &mut w, sim_world);
        assert!(get(r, sim_world).repair);
        destroy(r, &mut w, sim_world);
        let mut io = EeUnitsGoalIo::default();
        body(GoalAction::Clone, g, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
        let copy = io.goal.unwrap();
        assert_eq!(get(copy, sim_world).target, Held::Object(B));
        assert_eq!(w.refs[&B], 2);
        debug_line(g, &mut w, sim_world);
        assert_eq!(w.text, "build at 10,20, obj 11 (false):");
        w.text.clear();
        debug_text(g, &mut w, sim_world);
        assert_eq!(w.text, "BuildRepair: at 10,20\nObject:House\nConstructionWorkerCountIncremented:false\n");
        w.text.clear();
        dump(g, &mut w, sim_world);
        assert!(w
            .text
            .starts_with("OUT OF SYNCH DUMP:  EEUGBuildRepair Target Location (10.500000, 20.500000, 0.000000)\n"));
        assert!(w.text.contains("EEUGBuildRepair Target Unit ID #01000001\n"));
        assert!(w.text.contains("EEUGBuildRepair Target Tech Tree Node ID 77\n"));
        let expected = (10.5f32.to_bits() as i32)
            .wrapping_add(20.5f32.to_bits() as i32)
            .wrapping_add(11.5f32.to_bits() as i32)
            .wrapping_add(21.5f32.to_bits() as i32)
            .wrapping_add(2 + 0x0100_0001 + 500 + 11 + 2 + 11 + 77);
        assert_eq!(checksum(g, &mut w, sim_world), i64::from(expected));
        destroy(copy, &mut w, sim_world);
        destroy(g, &mut w, sim_world);
        assert_eq!(w.refs[&B], 0);
    }

    #[test]
    fn foundation_refunds_resolve_each_credit_owner_and_finish_at_the_latest_site() {
        use crate::units::goal_obj::GoalMutation;
        let mut world = crate::World::new();
        let [first, second] = [1, 2].map(|slot| crate::ids::PlayerId::new(slot).unwrap());
        for id in [first, second] {
            world.set_player(id, Box::new(crate::world::Player::new()));
        }
        let mut site = Box::new(crate::world::Unit::new(true));
        site.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (site_id, outer) = world.units_mut().insert(site, false);
        let mut builder = Box::new(crate::world::Unit::new(true));
        builder.rts.mPlayer = Some(first);
        let (key, worker) = world.units_mut().insert(builder, false);
        let tech = world.tech_mut();
        let node = tech.new_node(false);
        let data = tech.new_data();
        let tree = tech.new_tree();
        tech.fields_mut(node).mTree = Some(tree);
        tech.fields_mut(node).mData = Some(data);
        tech.data_mut(data).unwrap().fields.mCosts = [0, 0, 10, 20, 30, 40, 50];
        let mut next = BuildStep::Refund(FoundationRefund {
            outer: UnitHandle::from_u64(outer).unwrap(),
            worker: UnitHandle::from_u64(worker).unwrap(),
            node,
            credit: None,
            point: [0.; 3],
        });
        for resource in 2..7 {
            let Some(BuildAction::Price(quote)) = next.prepare_in(&mut world) else { panic!("expected price") };
            assert_eq!(quote.resource, resource);
            next = quote.finish(&world);
            if resource == 2 {
                world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(second);
                world.tech_mut().data_mut(data).unwrap().fields.mCosts[3] = 25;
            }
        }
        world.units_mut().get_mut(site_id).unwrap().physical_model.location.m[0][3] = 22.;
        let Some(BuildAction::Location { point, cancel: None, .. }) = next.prepare_in(&mut world) else {
            panic!("expected destination")
        };
        assert_eq!(point[0], 22.);
        assert_eq!(&world.player(first).unwrap().saved.mResourceCaps[2..7], &[0; 5]);
        assert_eq!(&world.player(second).unwrap().saved.mResourceCaps[2..7], &[10, 25, 30, 40, 50]);
    }

    #[test]
    fn a_cinematic_pauses_building_but_still_schedules_the_next_tick() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        w.log.clear();
        w.cinematic = true;
        work(g, W, &mut w, sim_world);
        assert_eq!(w.unit(B).hit_points, 100);
        assert!(!get(g, sim_world).worker_counted);
        assert_eq!(w.log, ["timer 200 1000"]);
        w.cinematic = false;
        work(g, W, &mut w, sim_world);
        assert_eq!(w.unit(B).hit_points, 400);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn work_ticks_and_the_first_tick_correction() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        // 400 hp over 40 s, factor 1, 1 builder: 400 / (40 * 1) = 10 a second, the work rate 1000: 10000 -> 400 max
        work(g, W, &mut w, sim_world);
        assert_eq!(w.unit(B).builders, 1);
        assert!(get(g, sim_world).worker_counted);
        let first = get(g, sim_world).first_tick_amount;
        // rate = 400 / (40 * (3 / 3)) = 10; ceil(1000 * 10 / 1) = 10000, capped by max 400, then by the 300 missing
        assert_eq!(first, 300);
        assert_eq!(w.unit(B).hit_points, 400);
        assert!(w.log.contains(&"production 200 0".to_string()));
        assert!(w.log.contains(&"timer 200 1000".to_string()));
        // a second worker's preview leaves the counting alone
        w.unit(B).hit_points = 200;
        let amount = build_amount(g, W, true, &mut w, sim_world);
        assert!(get(g, sim_world).worker_counted && !get(g, sim_world).first_tick_adjusted);
        assert_eq!(amount, 200);
        // the second real tick is corrected by the first's
        let amount = build_amount(g, W, false, &mut w, sim_world);
        assert_eq!(amount, 200 * 2 - 300);
        assert!(get(g, sim_world).first_tick_adjusted);
        destroy(g, &mut w, sim_world);
        assert_eq!(w.unit(B).builders, 0);
    }

    #[test]
    fn a_repair_preview_and_tick_use_the_linked_building_and_live_worker() {
        use super::super::rust_goal::{EeUnitsGoalHost, OpHost};
        use crate::world::{Unit, UnitClassUpgrade};
        let mut world = crate::World::new();
        let mut insert = |health, repair, rate| {
            let mut stats = UnitClassUpgrade::new(None);
            stats.fields.mMaxHitPoints = 400;
            stats.fields.mRepairRate = repair;
            stats.fields.mWorkRate = rate;
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mHitPoints = health;
            unit.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
            world.units_mut().insert(unit, false)
        };
        let (worker_id, worker) = insert(20, 2, 650);
        let (id, outer) = insert(100, 0, 0);
        let (target_id, target) = insert(400, 0, 0);
        let building = world.units_mut().get_mut(id).unwrap();
        building.unit.mComplexUnit = Some(id);
        building.complex.mIsBuilt = true;
        building.complex.mNumBuilders = 1;
        world.units_mut().get_mut(target_id).unwrap().unit.mComplexUnit = Some(id);
        let goal = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let b = Build { target: Held::Object(UnitHandle::from_u64(target).unwrap()), repair: true, ..Build::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Build(b));
        let worker_view = crate::world::UnitView::from_world_id(&world, worker_id).unwrap();
        assert!(active_target_in(&world, &worker_view).is_none());
        world.units_mut().get_mut(worker_id).unwrap().complex.mActiveGoal = Some(goal);
        let worker_view = crate::world::UnitView::from_world_id(&world, worker_id).unwrap();
        assert_eq!(active_target_in(&world, &worker_view).unwrap().handle(), target);
        assert!(active_target_in(&crate::World::new(), &worker_view).is_none());
        world.units_mut().get_mut(worker_id).unwrap().complex.mActiveGoal = None;
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        assert!(evaluate(
            goal,
            UnitHandle::from_u64(worker).unwrap(),
            TRIGGER_CANNOT_AFFORD_REPAIR,
            &mut host,
            &mut session.0.lock().unwrap()
        ));
        assert_eq!(state(&host, goal, &session.0.lock().unwrap()).first_tick_amount, 8);
        assert!(!state(&host, goal, &session.0.lock().unwrap()).worker_counted);
        host.world_owner().update(|world| {
            world.units_mut().get_mut(id).unwrap().complex.mNumBuilders = 0;
        });
        let tick = host
            .world_owner()
            .update(|world| WorkTick { goal, worker: UnitHandle::from_u64(worker).unwrap() }.prepare_in(world))
            .unwrap();
        assert_eq!(
            (tick.target, tick.outer, tick.max),
            (UnitHandle::from_u64(target).unwrap(), UnitHandle::from_u64(outer), 400)
        );
        let credit = tick.work.unwrap();
        assert_eq!((credit.amount, credit.payer, credit.repair), (8, None, true));
        assert!(state(&host, goal, &session.0.lock().unwrap()).worker_counted);
        work(goal, UnitHandle::from_u64(worker).unwrap(), &mut host, &mut session.0.lock().unwrap());
        host.world_owner().inspect(|world| {
            assert_eq!(world.units().get(id).unwrap().complex.mNumBuilders, 1);
            assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 100);
            assert_eq!(world.units().get(worker_id).unwrap().complex.mWorkTimer, 1000);
        });
        // Keep the same worker and site but switch to an already paid build.
        // No callbacks are due and both timers must commit with the hit points.
        host.world_owner().update(|world| {
            let mut build = state_in(world, goal);
            build.repair = false;
            GoalUpdate::Build(build).apply_in(world.goals_mut(), goal);
            let builder = &mut world.units_mut().get_mut(worker_id).unwrap().complex;
            builder.mWorkTimer = 0;
            builder.mProductionTime = 37;
            assert!(WorkPhase::Begin(WorkTick { goal, worker: UnitHandle::from_u64(worker).unwrap() })
                .advance(world)
                .is_none());
            let builder = &world.units().get(worker_id).unwrap().complex;
            assert_eq!((builder.mWorkTimer, builder.mProductionTime), (1000, 0));
            assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 108);
        });
        host.schedule(
            UnitHandle::from_u64(worker).unwrap(),
            BuildSchedule::WaitForSite,
            &mut session.0.lock().unwrap(),
        );
        host.world_owner().inspect(|world| {
            assert_eq!(world.units().get(worker_id).unwrap().complex.mCurrentPhysicsAction, 3);
        });
        host.schedule(
            UnitHandle::from_u64(worker).unwrap(),
            BuildSchedule::Begin {
                target: UnitHandle::from_u64(target),
                complex: UnitHandle::from_u64(outer),
                node: 0,
            },
            &mut session.0.lock().unwrap(),
        );
        host.world_owner().update(|world| {
            assert_eq!(world.units().get(worker_id).unwrap().complex.mCurrentPhysicsAction, 6);
            let builder = &mut world.units_mut().get_mut(worker_id).unwrap().complex;
            assert_eq!(builder.mWorkTimer, 1000);
            builder.mProductionTime = 37;
            let building = world.units_mut().get_mut(id).unwrap();
            building.complex.mIsBuilt = false;
        });
        host.schedule(
            UnitHandle::from_u64(worker).unwrap(),
            BuildSchedule::Tick { outer: UnitHandle::from_u64(outer), paid_work: None },
            &mut session.0.lock().unwrap(),
        );
        host.world_owner().inspect(|world| {
            let builder = &world.units().get(worker_id).unwrap().complex;
            assert_eq!((builder.mWorkTimer, builder.mProductionTime), (650, 37));
        });
    }

    #[test]
    fn farm_payment_is_committed_before_reentry_and_uses_the_live_worker_owner() {
        let mut world = crate::World::new();
        let player_id = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 7;
        let player_handle = world.name_player(&mut player);
        world.set_player(player_id, player);
        let mut builder = Box::new(crate::world::Unit::new(true));
        builder.rts.mPlayer = Some(player_id);
        let (_, worker) = world.units_mut().insert(builder, false);
        let mut farm = Box::new(crate::world::Unit::new(true));
        farm.rts.mUnitID = 62;
        farm.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        farm.unit.mHitPoints = 1;
        let (_, outer) = world.units_mut().insert(farm, true);
        let goal = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let state = Build {
            target_type: UNIT_TYPE_FARM,
            target: Held::Object(UnitHandle::from_u64(outer).unwrap()),
            player: Some(player_handle),
            ..Build::empty()
        };
        world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Build(state));
        let identity = BuildIdentity::read(crate::units::goal_obj::GoalRecord::in_world(&world, goal));
        assert_eq!((identity.player, identity.target, identity.class_type, identity.node), (7, Some(62), 0, 0));
        assert_eq!(
            state.prepare_payment(&mut world, UnitHandle::from_u64(worker).unwrap(), UnitHandle::from_u64(outer)),
            Some(player_handle)
        );
        assert!(world.units().get_by_handle(outer).unwrap().complex.mIsPaidFor);
        assert_eq!(
            state.prepare_payment(&mut world, UnitHandle::from_u64(worker).unwrap(), UnitHandle::from_u64(outer)),
            None
        );
    }

    #[test]
    fn finish_uses_the_workers_player_and_rechecks_the_goal_after_starting_a_mine() {
        use crate::units::goal_obj::{GoalMutation, GoalRecord};
        let mut world = crate::World::new();
        let pid = crate::ids::PlayerId::new(2).unwrap();
        world.set_player(pid, Box::new(crate::world::Player::new()));
        let mut builder = Box::new(crate::world::Unit::new(true));
        builder.rts.mPlayer = Some(pid);
        let (_, worker) = world.units_mut().insert(builder, false);
        let key = crate::ids::ClassId::new(10);
        let mut mine = crate::world::UnitClass::new();
        mine.fields.mCategory = CATEGORY_MINING_BUILDING as u32;
        mine.fields.mUnitType = 10;
        world.unit_classes_mut().insert(key, mine);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxHitPoints = 250;
        let mut part = Box::new(crate::world::Unit::new(true));
        part.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        part.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        part.unit.mUnitClass = Some(key);
        let (part_key, target) = world.units_mut().insert(part, false);
        let mut mine = Box::new(crate::world::Unit::new(true));
        mine.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        mine.unit.mUnitClass = Some(key);
        mine.complex.mNextPart = Some(part_key);
        mine.complex.mNumBuilders = 1;
        mine.unit.mHitPoints = -1;
        let (id, outer) = world.units_mut().insert(mine, false);
        world.units_mut().get_mut(part_key).unwrap().unit.mComplexUnit = Some(id);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let goal = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let mut state = Build {
            target: Held::Object(UnitHandle::from_u64(target).unwrap()),
            worker_counted: true,
            ..Build::empty()
        };
        world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
        assert!(ReadySite::read(GoalRecord::in_world(&world, goal), UnitHandle::from_u64(worker).unwrap()).is_none());
        world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 1;
        let site = ReadySite::read(GoalRecord::in_world(&world, goal), UnitHandle::from_u64(worker).unwrap()).unwrap();
        assert_eq!(site.outer, UnitHandle::from_u64(outer).unwrap());
        let (kind, plan) = site.new_building.unwrap();
        assert_eq!((kind, plan.player), (10, world.player_handle(pid)));
        let mut parts = FinishParts {
            goal,
            outer: UnitHandle::from_u64(outer).unwrap(),
            current: Some(UnitHandle::from_u64(outer).unwrap()),
        };
        match (&mut parts).prepare_in(&mut world) {
            Some(PartCallback::Gather) => {}
            Some(PartCallback::Selected(ui)) => panic!("unexpected UI post {ui:?}"),
            None => panic!("mine should gather"),
        }
        assert_eq!(world.units().get(part_key).unwrap().unit.mHitPoints, 250);
        assert_eq!(world.units().get(id).unwrap().complex.mNumBuilders, 1);
        state.worker_counted = false;
        world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
        assert!((&mut parts).prepare_in(&mut world).is_none());
        assert_eq!(world.units().get(id).unwrap().complex.mNumBuilders, 1);
        state.worker_counted = true;
        world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
        assert!((&mut parts).prepare_in(&mut world).is_none());
        assert_eq!(world.units().get(id).unwrap().complex.mNumBuilders, 0);
        assert!(!state_in(&world, goal).worker_counted);
    }

    #[test]
    fn checksum_uses_the_build_target_at_preparation_time() {
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut building = Box::new(crate::world::Unit::new(true));
        building.rts.mUnitID = 62;
        let (key, outer) = world.units_mut().insert(building, true);
        let goal = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let state = Build { target: Held::Object(UnitHandle::from_u64(outer).unwrap()), ..Build::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Build(state));
        let expected = i64::from(TECH_NONE + 62);
        let (_, _, prepared) =
            crate::units::goal_obj::GoalRecord::in_world(&world, goal).prepare(Some(goal), GoalAction::Checksum);
        world.units_mut().get_mut(key).unwrap().rts.mUnitID = 22;
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        assert_eq!(
            (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| prepared.invoke_in(
                &session,
                GoalArgs::None,
                sim_world
            )),
            expected
        );
        assert_eq!(
            (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                crate::units::goal_obj::invoke_in(&session, goal, GoalAction::Checksum, GoalArgs::None, sim_world)
            }),
            expected - 40
        );
    }

    #[test]
    fn foundation_resume_charges_the_current_owner_and_refreshes_the_worker_timer() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.unit(B).built = true;
        w.unit(B).foundation = true;
        let g = goal(&mut w, sim_world);
        w.log.clear();
        let pause = w.advance_work(WorkPhase::Begin(WorkTick { goal: g, worker: W }), sim_world).unwrap();
        assert!(matches!(&pause.effect, WorkEffect::Foundation(target) if *target == B));
        assert_eq!(w.unit(B).hit_points, 108);
        assert!(!w
            .log
            .iter()
            .any(|line| line.starts_with("pay ") || line.starts_with("timer ") || line.starts_with("production ")));
        let resume = pause.resume(&mut w, sim_world);
        w.unit(B).player = Some(PlayerHandle::fixture(0x91));
        w.unit(B).built = false;
        w.unit(W).work_rate = 713;
        let start = w.log.len();
        assert!(w.advance_work(resume, sim_world).is_none());
        assert_eq!(w.log[start], format!("pay 91 60 {}", 8.0f32 / 400.0));
        assert!(w.log[start + 1].starts_with("production 200 "));
        assert_eq!(w.log[start + 2], "timer 200 713");
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn repairs_pay_and_foundations_start() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.unit(B).built = true;
        let g = goal(&mut w, sim_world);
        assert!(get(g, sim_world).repair);
        // repair: ceil(2 * 0.01 * 400) = 8; ceil(3 / (1 + 2) * 8) with this builder counted = 8
        work(g, W, &mut w, sim_world);
        assert!(w.log.contains(&"afford 8".to_string()));
        assert_eq!(w.unit(B).hit_points, 108);
        assert!(w.log.contains(&format!("pay 50 60 {}", 8.0f32 / 400.0)));
        destroy(g, &mut w, sim_world);
        // a foundation at 1 hit point of a farm: paid for, started
        let mut w = world();
        let u = w.unit(B);
        u.unit_type = UNIT_TYPE_FARM;
        u.hit_points = 1;
        u.paid_for = false;
        u.foundation = true;
        let g = goal(&mut w, sim_world);
        work(g, W, &mut w, sim_world);
        let i = w.log.iter().position(|l| l == "paid 100").unwrap();
        assert_eq!(w.log[i + 1], "pay 50 60 1");
        assert!(w.log.contains(&"foundation 100 100 false".to_string()));
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn animation_can_complete_a_site_and_deposit_can_change_the_remaining_work() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        w.commands.insert(W, ACTION_REPAIR_BUILDING);
        let command = BuildStep::Command(WorkTick { goal: g, worker: W });
        let Some(BuildAction::Begin { target, complex, node, .. }) = w.prepare_step(command, sim_world) else {
            panic!("expected building animation");
        };
        assert!(w.log.is_empty());
        w.unit(B).built = true;
        let animated = BuildStep::Animated { worker: W, target, complex, node };
        let Some(BuildAction::Deposit { complex, schedule }) = w.prepare_step(animated, sim_world) else {
            panic!("a completed building must accept the worker's load before scheduling");
        };
        assert_eq!(complex, B);
        assert!(w.log.is_empty());
        w.unit(B).hit_points = 300;
        w.schedule(W, schedule, sim_world);
        assert_eq!(w.log, ["timer 200 1000", "production 200 10", "drop path 200", "halt 200 6"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn steps_and_triggers() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        w.commands.insert(W, ACTION_REPAIR_BUILDING);
        step(g, W, &mut w, sim_world);
        assert_eq!(
            w.log,
            [
                "effect 200 500",
                "face 200 100",
                "animation 200 1",
                "timer 200 1000",
                // 40 * (300 / 400)
                "production 200 30",
                "drop path 200",
                "halt 200 6"
            ]
        );
        w.log.clear();
        w.commands.insert(W, ACTION_WAIT_FOR_BUILD_SITE_TO_CLEAR);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["halt 200 3", "animation 200 7", "clear site 100"]);
        w.log.clear();
        w.commands.insert(W, ACTION_TASK_SMART_CITIZEN);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["help 200 100"]);
        w.log.clear();
        w.queued = true;
        step(g, W, &mut w, sim_world);
        assert!(w.log.is_empty());
        w.commands.insert(W, ACTION_CONVERT_TO_LOCATION_GOAL);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["location goal 200 [10.5, 20.5, 0.0]"]);
        w.log.clear();
        // triggers
        assert!(!evaluate(g, W, TRIGGER_BUILDING_DESTROYED, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_GOAL_IS_BUILD, &mut w, sim_world));
        w.surrounding = vec![(9, 20)];
        assert!(evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
        w.surrounding = vec![(9, 21)];
        assert!(!evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
        // within 4 * 4 + 2 of the centre (11.5, 21.5): 4 + 1 = 5
        assert!(evaluate(g, W, TRIGGER_BUILD_SITE_VISIBLE, &mut w, sim_world));
        assert!(!evaluate(g, W, TRIGGER_BUILD_SITE_CLEAR, &mut w, sim_world));
        assert_eq!(w.log, ["clear site 100"]);
        assert!(evaluate(g, W, TRIGGER_UNIT_FACING_NOT_REQUIRED, &mut w, sim_world));
        // not finished yet
        assert!(!evaluate(g, W, TRIGGER_BUILDING_REPAIRED, &mut w, sim_world));
        w.unit(B).hit_points = 400;
        w.goal_state = Some(g);
        w.log.clear();
        assert!(evaluate(g, W, TRIGGER_BUILDING_REPAIRED, &mut w, sim_world));
        assert_eq!(w.log, ["complete 200 100 11", "effect 200 100000", "production 200 0", "fill 100"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn farm_repair_needs_reach_but_not_an_adjacent_tile() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        w.surrounding.clear();
        assert!(!evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
        for kind in [UNIT_TYPE_FARM, UNIT_TYPE_ROBOTIC_FARM] {
            w.unit(B).unit_type = kind;
            w.work_reach = true;
            assert!(evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
            w.work_reach = false;
            assert!(!evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
        }
        destroy(g, &mut w, sim_world);
        assert!(evaluate(g, W, TRIGGER_BUILDING_REPAIRED, &mut w, sim_world));
        assert!(!evaluate(g, W, TRIGGER_REPAIR_SITE_IN_RANGE, &mut w, sim_world));
    }

    #[test]
    fn gate_checks_follow_the_complex_and_blocked_farms_do_not_send_clear_orders() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        let gate = 0x300;
        w.unit(B).category = CATEGORY_GATE;
        w.unit(B).complex = UnitHandle::from_u64(gate);
        w.unit(gate).command = ACTION_CLOSED;
        assert!(!evaluate(g, W, TRIGGER_REPAIR_IS_SPECIAL_UNIT, &mut w, sim_world));
        w.unit(gate).command = 0;
        assert!(evaluate(g, W, TRIGGER_REPAIR_IS_SPECIAL_UNIT, &mut w, sim_world));
        w.log.clear();
        for kind in [UNIT_TYPE_FARM, UNIT_TYPE_ROBOTIC_FARM] {
            w.unit(B).unit_type = kind;
            assert!(!evaluate(g, W, TRIGGER_BUILD_SITE_CLEAR, &mut w, sim_world));
        }
        assert!(w.log.is_empty());
        assert!(!evaluate(g, W, TRIGGER_BUILD_SITE_VALID, &mut w, sim_world));
        w.clear = true;
        assert!(evaluate(g, W, TRIGGER_BUILD_SITE_VALID, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_BUILD_SITE_CLEAR, &mut w, sim_world));
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn replacing_the_building_and_next_work() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        let n = UnitHandle::fixture(0x300);
        *w.unit(n) = EeUnitsBuildUnit { complex: Some(n), ..Default::default() };
        replace_unit(g, Some(B), Some(n), &mut w, sim_world);
        assert_eq!(get(g, sim_world).target, Held::Object(n));
        assert_eq!((w.refs[&B], w.refs[&n]), (0, 1));
        w.friendly = false;
        replace_unit(g, Some(n), Some(B), &mut w, sim_world);
        assert_eq!(get(g, sim_world).target, Held::None);
        destroy(g, &mut w, sim_world);
        // a farm nobody works: a gather goal
        let mut w = world();
        w.unit(B).unit_type = UNIT_TYPE_FARM;
        let g = goal(&mut w, sim_world);
        w.commands.insert(W, ACTION_TASK_SMART_CITIZEN);
        w.unit(W).shift_queued_build = true;
        w.queued = true;
        step(g, W, &mut w, sim_world);
        assert!(w.log.is_empty());
        w.queued = false;
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["new gather 100 0 false", "set goal 200 7777 0 0", "start 200 8008"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn save_load_and_repair() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = goal(&mut w, sim_world);
        assert_eq!(save(g, 0, 254, &mut w, sim_world), 0);
        assert_eq!(w.file, ["u1000001", "b0", "b0", "i0", "b0", "f10.5", "f20.5", "f0", "f11.5", "f21.5", "f0"]);
        w.file.clear();
        assert_eq!(save(g, 0, 253, &mut w, sim_world), 0);
        assert_eq!(w.file.len(), 5);
        destroy(g, &mut w, sim_world);
        // a 0.253 save: the site from the building's position
        let l = w.fresh_goal();
        put(l, Build::empty(), sim_world);
        w.reads = vec![0x0100_0001, 1, 0, 5, 0];
        assert_eq!(load(l, 0, 253, &mut w, sim_world), 0);
        assert_eq!(get(l, sim_world).target, Held::Saved(0x0100_0001));
        assert_eq!(repair(l, 0, 253, &mut w, sim_world), 0);
        let b = get(l, sim_world);
        assert_eq!((b.target, b.player, b.node, b.first_tick_amount), (Held::Object(B), Some(P), NODE, 5));
        assert!(b.worker_counted);
        assert_eq!(b.location, [10.5, 20.5, 0.0]);
        destroy(l, &mut w, sim_world);
        // a 0.254 save keeps the saved site; an old one (0.76) clears the count; a gone building: 3
        let l = w.fresh_goal();
        put(l, Build::empty(), sim_world);
        let f = |v: f32| i64::from(v.to_bits());
        w.reads = vec![0x0100_0001, 1, 0, 5, 0, f(3.0), f(4.0), f(0.0), f(4.0), f(5.0), f(0.0)];
        assert_eq!(load(l, 0, 254, &mut w, sim_world), 0);
        assert_eq!(repair(l, 0, 254, &mut w, sim_world), 0);
        assert_eq!(get(l, sim_world).location, [3.0, 4.0, 0.0]);
        destroy(l, &mut w, sim_world);
        let l = w.fresh_goal();
        put(l, Build::empty(), sim_world);
        w.reads = vec![0x0100_0099, 1, 0, 5, 0];
        assert_eq!(load(l, 0, 0x4c, &mut w, sim_world), 0);
        assert_eq!(repair(l, 0, 0x4c, &mut w, sim_world), 3);
        assert_eq!((get(l, sim_world).target, get(l, sim_world).worker_counted), (Held::None, false));
        destroy(l, &mut w, sim_world);
    }
}
