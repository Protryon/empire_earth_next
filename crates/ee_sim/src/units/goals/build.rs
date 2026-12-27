//! Construction and repair goals. Amounts and timers run directly against
//! the current records. Payment, effects and foundation changes may reenter,
//! so each subsequent phase resolves its own inputs.
//!
//! Determinism (RUST_PLAN 2.1): the amounts are the original's `f32` expressions, `UMCeil` and `UMFloatToLong` over
//! `lrintf`; the visible-site test is `GE3DPoint::DistanceToSquared` (ee_ge's).

#[path = "build_saved.rs"]
mod saved;
#[path = "build_site_check.rs"]
mod site_check;
#[path = "build_steps.rs"]
mod steps;
#[path = "build_work.rs"]
mod work;

use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{GoalId, PlayerHandle, TechNodeId, UnitClassHandle, UnitHandle};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{EEUnitCategory, EEUnitTriggerID};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use ee_base::math::types::Ge3DPoint;
use ee_data::known;
use ee_data::unit_roles::Role;

use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsBuildUnit, EeUnitsGoalIo, GoalHost, Held};
use crate::world::goal::GoalKind;
use crate::world::ui_posts::IconRefresh;
use ee_base::math::um::indefinite::{ceil as um_ceil, floor as um_floor, lrintf};

pub(super) use saved::load_state;
pub use saved::{checksum, debug_line, dump, load, repair, save};
pub(super) use site_check::is_site_trigger;
#[cfg(test)]
use site_check::SiteAnswer;
pub use site_check::{evaluate, SiteCheck};
pub use steps::{step, BuildAction, BuildStep, FoundationRefund, RefundPrice};
use work::{abandon, start, WorkEffect};
pub use work::{work, Foundation, WorkPause, WorkPhase, WorkReceipt};

/// The worker counter depends on the minor word alone, even in a later major version.
const VERSION_WORKER_COUNT: u32 = 0x4c;

/// One build/repair goal's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub(super) location: [f32; 3],
    pub(super) center: [f32; 3],
    pub(super) player: Option<PlayerHandle>,
    pub(super) target: Held,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) node: Option<TechNodeId>,
    pub(super) technology: Option<TechnologyId>,
    pub(super) target_type: ClassId,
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
            node: None,
            technology: None,
            target_type: ClassId::default(),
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
    let (EEUnitGoalKind::kGoalBuildRepair, GoalKind::Build(build)) = (goal.kind, &goal.state) else { return None };
    crate::world::UnitView::from_world_handle(world, build.target()?)
}

pub fn technology_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<TechnologyId> {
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
        super::player_events::EventBatch::site(world, player, b.target.object(), b.repair)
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
) -> (ClassId, Option<UnitClassHandle>) {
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
            crate::world::ClassView::from_world_handle(world, state.class).map_or(0, |c| c.unit_type().raw() as i32);
        let node = state.node.map_or(0, |id| super::tech_cases::node_info(world, id).0.raw());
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
    node: Option<TechNodeId>,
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
    fn payment_due(&self, world: &crate::World, hit_points: i32, paid: bool) -> bool {
        world.type_has_role(Role::Farm, self.target_type) && hit_points == 1 && !paid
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
        let paid = building.is_complex() && building.complex_fields().is_paid_for;
        if !self.payment_due(world, building.hit_points() as i32, paid) {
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
        let users = if fields.unit_type == known::unit::B_FARM { world.units_mut().resource_users(unit) } else { 0 };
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
        let complex = row.rts.object_kind.is_complex();
        self.apply(&mut row.complex.num_builders, complex);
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
    fn restore_build(&mut self, goal: GoalId, version: SaveVersion, sim_world: &mut crate::World) -> i32 {
        super::goal_obj::GoalLinks::SavedBuild(version).run(self.world_owner(), goal, sim_world)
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
    fn complete_building(&mut self, worker: UnitHandle, outer: UnitHandle, target_type: ClassId);
    /// the unit's `PlayEffect`, `SetProductionTime`, `SetWorkTimer`, `FaceTarget`
    fn play_effect(&mut self, unit: UnitHandle, effect: Option<TechnologyId>, sim_world: &mut crate::World);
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
    fn foundation_started(&mut self, site: (Option<UnitHandle>, UnitHandle), node: Option<TechNodeId>);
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
    fn node(&self, player: Option<PlayerHandle>, technology: TechnologyId) -> Option<TechNodeId>;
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
    fn node(&self, player: Option<PlayerHandle>, technology: TechnologyId) -> Option<TechNodeId> {
        super::rust_goal::building_node_in(self, player, technology)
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
        self.node = self.technology.and_then(|id| links.node(self.player, id));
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
            b.repair = u.tile_node && built && u.unit_type != known::unit::B_FARM;
        }
        b
    }
    fn repair_links(&mut self, links: &mut impl BuildingLinks, version: SaveVersion) -> i32 {
        let id = self.target.saved_id();
        let target = if id == u32::MAX { None } else { links.saved_site(id) };
        self.target = Held::of(target);
        if let Some(target) = target {
            let u = links.site_fields(target, true);
            self.player = u.player;
            self.bind(links, u, !version.has(SaveFeature::LiveState));
        }
        if version.minor <= VERSION_WORKER_COUNT {
            self.worker_counted = false;
        }
        if target.is_some() && self.technology.is_some() {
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
pub(super) fn restore(world: &mut crate::World, goal: GoalId, version: SaveVersion) -> i32 {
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
    let building = records.fields(Some(complex));
    let linked = building.next.is_some();
    let Some(part) = (if linked { records.attack_part(worker, complex) } else { Some(complex) }) else { return false };
    if linked && building.unit_type == known::unit::B_AIRPORT {
        // The attack part can be a runway even beside the terminal. A worker
        // between the two must leave the site before it waits for clearance.
        return (records.in_work_reach(worker, complex) || records.in_work_reach(worker, part))
            && records.beside(worker, (building.unit_class, complex));
    }
    if !records.in_work_reach(worker, part) {
        return false;
    }
    let target = records.fields(Some(part));
    target.has_role(Role::Farm) || records.beside(worker, (target.unit_class, part))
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
        if let Some(plan) = site.new_building {
            let player = plan.finish(host.world_owner(), sim_world).player;
            super::cu_body::game::complete_researched(host.world_owner(), (player, Some(outer)), sim_world);
        }
        let end = super::tech_cases::ResearchChange::FinishProduction { technology: None };
        if end.run(host.world_owner(), unit, sim_world).expect("a unit handle") != Some(goal) {
            return false;
        }
        let mut parts = FinishParts { outer, goal, current: Some(outer) };
        while let Some(next) = (&mut parts).commit_for(host.world_owner(), sim_world) {
            match next {
                PartCallback::Selected(ui) => ui.deliver(sim_world),
                PartCallback::Gather => host.start_action(outer, EEUnitActionID::kActionGatherResource, sim_world),
            }
        }
        true
    }
}

struct ReadySite {
    outer: UnitHandle,
    new_building: Option<super::tech_cases::CompletionPlan>,
}

impl ReadySite {
    fn read(record: super::goal_obj::GoalRecord<'_>, worker: UnitHandle) -> Option<Self> {
        let Some(GoalKind::Build(state)) = record.kind else { return None };
        let world = record.world;
        let target = crate::world::UnitView::from_world_handle(world, state.target.object()?).expect("a unit handle");
        let outer = super::rust_goal::work_outer_in(world, &target)?;
        let maximum = outer.stats().map_or(0, |s| s.upgrade().fields.max_hit_points);
        if (outer.hit_points() as i32) < maximum {
            return None;
        }
        let new_building = (!(outer.is_complex() && outer.is_built()))
            .then(|| super::tech_cases::Completion::Building(outer.key()).plan(world, worker).unwrap_or_default());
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
                if let Some(ui) = maximum.and_then(|points| super::eu_body::set_points_in(world, Some(part), points)) {
                    self.current = Some(part);
                    return Some(PartCallback::Selected(ui));
                }
            }
            if crate::world::UnitView::from_world_handle(world, self.outer)
                .expect("a unit handle")
                .class_in(world)
                .is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryMiningBuilding)
            {
                return Some(PartCallback::Gather);
            }
        }
        let mut state = state_in(world, self.goal);
        if state.worker_counted {
            let row = world.units_mut().get_by_handle_mut(self.outer).expect("a unit handle");
            let complex = row.rts.object_kind.is_complex();
            BuilderChange::Leave.apply(&mut row.complex.num_builders, complex);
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
    host.play_effect(unit, None, sim_world);
    if !host.finish_production(unit, goal) {
        return false;
    }
    host.fill_parts(outer);
    if host.build_unit(Some(outer), sim_world).category == EEUnitCategory::kUnitCategoryMiningBuilding {
        host.start_action(outer, EEUnitActionID::kActionGatherResource, sim_world);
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
    fn command(&mut self, worker: UnitHandle) -> EEUnitActionID;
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
    fn pay(&mut self, player: Option<PlayerHandle>, node: Option<TechNodeId>, fraction: f32);
    fn set_hit_points(&mut self, unit: UnitHandle, hit_points: i32) -> Option<IconRefresh>;
    fn can_produce(&mut self, target: Option<UnitHandle>, outer: Option<UnitHandle>) -> bool;
    fn fields(&mut self, unit: Option<UnitHandle>) -> EeUnitsBuildUnit;
    fn build_time(&self, node: Option<TechNodeId>) -> i32;
    fn timer(&mut self, worker: UnitHandle, time: i32);
    fn production(&mut self, worker: UnitHandle, time: i32);
    fn stop_for_work(&mut self, worker: UnitHandle, building: bool);
}

impl Construction for crate::World {
    fn refund(&mut self, refund: FoundationRefund) -> BuildAction {
        let player = super::rec::unit_in(self, refund.worker).and_then(|u| self.player_key(u.rts.player?));
        if let Some((player, (resource, amount))) = player.zip(refund.credit) {
            super::player_kind::add_resource_in(self, player, resource, amount);
        }
        // One resource after the other, the first without a credit yet.
        let paid = refund.credit.map(|(paid, _)| paid);
        let next = ResourceType::STOCKED.iter().position(|&r| Some(r) == paid).map_or(0, |i| i + 1);
        let Some(&resource) = ResourceType::STOCKED.get(next) else {
            return refund.destination(self);
        };
        let pricing = crate::tech::pricing::PreparedCost::in_world(self, refund.node, Some(known::unit::CITIZEN));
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
        super::ucn_noted::surrounding_tiles_in(self, (site.0, Some(site.1)), &mut tiles, 1, false);
        let worker = self.units().get_by_handle(worker).expect("a live worker");
        tiles.contains(&worker.rts.tile_or_far())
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
    fn command(&mut self, worker: UnitHandle) -> EEUnitActionID {
        crate::world::UnitView::from_world_handle(self, worker).expect("a unit handle").command_type()
    }
    fn reset_physics(&mut self, worker: UnitHandle) {
        if let Some(u) = self.units_mut().get_by_handle_mut(worker) {
            u.complex.current_physics_action = 0;
        }
    }
    fn build(&self, goal: GoalId) -> Build {
        state_in(self, goal)
    }
    fn other_goal_queued(&self, worker: UnitHandle, goal: GoalId) -> bool {
        other_goal_queued(self, worker, goal)
    }
    fn farm_users(&mut self, farm: Option<UnitHandle>) -> u32 {
        self.units_mut().resource_users(farm)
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
            let player = super::rec::unit_in(self, worker).and_then(|u| self.player_key(u.rts.player?));
            player.is_some() && super::player_econ::game::can_repair_in(self, player, (outer, worker), amount as u32)
        }
        #[cfg(test)]
        {
            let _ = (outer, worker, amount);
            false
        }
    }
    fn pay(&mut self, player: Option<PlayerHandle>, node: Option<TechNodeId>, fraction: f32) {
        #[cfg(not(test))]
        if let Some(player) = player {
            crate::cp::player_game::pay_in(self, player, node, Some(known::unit::CITIZEN), fraction);
        }
        #[cfg(test)]
        let _ = (player, node, fraction);
    }
    fn set_hit_points(&mut self, unit: UnitHandle, hit_points: i32) -> Option<IconRefresh> {
        super::eu_body::set_points_in(self, Some(unit), i64::from(hit_points))
    }
    fn can_produce(&mut self, target: Option<UnitHandle>, outer: Option<UnitHandle>) -> bool {
        #[cfg(not(test))]
        {
            let Some(player) = super::rec::unit_in(self, target).and_then(|u| self.player_key(u.rts.player?)) else {
                return false;
            };
            let technology = super::rec::unit_and_class_in(self, outer).and_then(|(_, c)| c);
            let technology = technology
                .map_or(Some(TechnologyId::of_epoch(0)), |c| self.technology_of(self.player_by_handle(player), c));
            super::player_kind::can_produce_in(self, player, (technology, Some(known::unit::CITIZEN), 1), true, 3, None)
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
    fn build_time(&self, node: Option<TechNodeId>) -> i32 {
        node.map_or(0, |id| super::tech_cases::node_info(self, id).2)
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
    Begin { target: Option<UnitHandle>, complex: Option<UnitHandle>, node: Option<TechNodeId> },
    Tick { outer: Option<UnitHandle>, paid_work: Option<Option<TechNodeId>> },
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

/// `Suits`: citizens only
fn suits(unit: UnitHandle, host: &mut dyn BuildHost, sim_world: &crate::World) -> bool {
    let category = host.build_unit(Some(unit), sim_world).category;
    category == EEUnitCategory::kUnitCategoryLandCitizen || category == EEUnitCategory::kUnitCategoryNavalCitizen
}

/// These operations consume the current body immediately. None can read
/// the goal after first invoking a callback.
pub(super) enum BuildRead {
    Clone,
    Location,
    Destination,
}
impl BuildRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Location => Self::Location,
            GoalAction::Destination => Self::Destination,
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
                let copy = host.new_goal(EEUnitGoalKind::kGoalBuildRepair, args.copy(), sim_world);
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
    let version = args.version();
    match (op, args.unit()) {
        (GoalAction::NewBuild, _) => {
            let (player, building) = args.site();
            create(goal, player, building, host, sim_world);
        }
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::StartAction, _) => return EEUnitActionID::kActionMoveToRepairSite as i64,
        (GoalAction::MaxPathAttempts, _) => return 3,
        (GoalAction::Suits, Some(unit)) => return i64::from(suits(unit, host, sim_world)),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Work, Some(unit)) => work(goal, unit, host, sim_world),
        (GoalAction::Start, Some(unit)) => start(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, version, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, version, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, version, host, sim_world)),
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
#[path = "build_tests.rs"]
pub(crate) mod tests;
