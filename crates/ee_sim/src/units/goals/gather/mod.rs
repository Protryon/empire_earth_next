//! The gather goal whole in Rust (RUST_PLAN R5b.4, the nineteenth round): `EEUGGather`'s state (the waiting area, the
//! destination, the resource and the storage, the gathering and waiting flags) and every body (the constructor's
//! destination, `GetDestination`'s searches, `Step` and its command handlers, the triggers, `PathTaken`, the copies,
//! the checksum, the texts, `Save`, `Load`, `RepairPointers`, `ReplaceUnit`) by the goal's object. A gather goal is a
//! goal of kind `kGoalGather` over the goals' host (rust_goal.rs). The world's own work is the host's operations: the
//! resource spot, free tile, farm tile, gather spot and gather room searches, the citizen class's resource and storage
//! searches, the gathering itself (`Work`), the gather animations and effects, the hunt, the next tree of a forest, the
//! settlements to build, the naval search, the reach tests, the path length.
//!
//! Reentrancy: a host call may come back into this goal (the settlements' search sets the storage through the goal's
//! accessor), so every body reads and writes the record around its host calls instead of holding a copy across them.

mod saved;

use crate::game_ids::ResourceType;
use crate::ids::{ClassId, GoalId, UnitHandle};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{EEUnitCategory, EEUnitTriggerID};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use ee_base::math::types::Ge3DPoint;
use ee_data::known;

use super::world_save::SavedTarget;
use crate::units::build::BuildHost;
use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, Held};
use crate::world::goal::GoalKind;
use ee_base::math::um::indefinite::floor as um_floor;

use saved::suits;
pub use saved::{checksum, debug_line, dump, load, repair, save};
pub(super) use saved::{checksum_of, load_state, GatherRead};
/// the squared distance from the resource's centre within which a gatherer stops waiting (0x4475a0)
const WAIT_RANGE_SQUARED: f32 = 36.0;
/// the path length `EEGetPathLengthTo` reports for no path (0x447598)
const NO_PATH_DISTANCE: f32 = 10000.0;

impl super::step::UnitStep<'_> {
    fn fishing_action(&self, goal: Option<GoalId>) -> Option<EEUnitActionID> {
        let goal = goal?;
        let (worker, class) = super::rec::unit_and_class_in(self.world, self.handle)?;
        if class?.fields.category != EEUnitCategory::kUnitCategoryNavalCitizen
            || !worker.rts.is_valid
            || worker.rts.is_queued_for_delete
            || worker.complex.is_disabled
            || worker.complex.container.is_some()
            || worker.complex.goal_state != Some(goal)
            || !self.world.player(worker.rts.player?)?.is_human()
        {
            return None;
        }
        let queue = worker.owned_goal_queue(0)?;
        if queue.goal(0) != Some(Some(goal)) {
            return None;
        }
        let action = match self.world.goals().kind_state(goal)? {
            GoalKind::Gather(_) if worker.unit.resource_amount > 0 => EEUnitActionID::kActionFindNewStorage,
            GoalKind::Gather(_) => EEUnitActionID::kActionFindNewResource,
            GoalKind::Explore(search) if search.fishing => EEUnitActionID::kActionFindUnexploredArea,
            _ => return None,
        };
        // Idle retires only the current job and starts the next Shift
        // order. Clearing the whole queue here would discard that order.
        Some(if queue.len() > 1 { EEUnitActionID::kActionIdle } else { action })
    }

    pub(in crate::units) fn clear_blocked_route(&mut self) {
        self.drop_path();
        if let Some(worker) = self.key.and_then(|key| self.world.units_mut().get_mut(key)) {
            worker.complex.collision_state = 0;
            worker.complex.has_arrived = false;
        }
    }

    /// A repeated collision ends this route. Keep the path-attempt limit
    /// intact while trying to recover immediately.
    pub(super) fn retry_fishing(&mut self, goal: Option<GoalId>) -> Option<EEUnitActionID> {
        let action = self.fishing_action(goal)?;
        self.clear_blocked_route();
        Some(action)
    }

    /// A short path or exhausted route budget would normally retire this
    /// job. Use the gather goal's saved inactive flag and clock to wait
    /// for traffic to clear. Do not keep a separate order across Stop.
    pub(super) fn defer_fishing(&mut self) -> bool {
        let Some(worker) = self.world.units().get_by_handle(self.handle) else { return false };
        let Some(goal) = worker.complex.goal_state else { return false };
        if !worker.complex.is_citizen
            || !matches!(
                self.fishing_action(Some(goal)),
                Some(EEUnitActionID::kActionFindNewResource | EEUnitActionID::kActionFindNewStorage)
            )
        {
            return false;
        }
        if let Some(motion) = self.motion() {
            motion.stop_for_collision();
        }
        self.clear_blocked_route();
        let now = self.world.game_time_ms();
        let order = self.world.goals_mut().get_mut(goal).expect("current gather goal");
        order.is_active = false;
        order.start_time = now;
        true
    }

    /// Called only for an inactive gather goal. Other workers retire it as
    /// usual. A Shift follow-up also takes priority during the delay.
    pub(super) fn resume_gather(&mut self, goal: Option<GoalId>, now: u32) -> Option<EEUnitActionID> {
        const RETRY_MS: u32 = 3000;
        let action = self.fishing_action(goal).unwrap_or(EEUnitActionID::kActionIdle);
        if action != EEUnitActionID::kActionIdle {
            let order = self.world.goals_mut().get_mut(goal)?;
            if now.wrapping_sub(order.start_time) < RETRY_MS {
                return None;
            }
            order.is_active = true;
            order.path_attempts = 0;
        }
        Some(action)
    }
}

/// One gather goal's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gather {
    pub(super) waiting_area: [f32; 3],
    pub(super) destination: [f32; 3],
    pub(super) resource: Held,
    pub(super) storage: Held,
    pub(super) gathering: bool,
    pub(super) waiting: bool,
}

impl Gather {
    pub(super) fn handles(&self) -> (Option<UnitHandle>, Option<UnitHandle>) {
        (self.resource.object(), self.storage.object())
    }

    pub(super) fn empty() -> Gather {
        Gather {
            waiting_area: [0.0; 3],
            destination: [0.0; 3],
            resource: Held::None,
            storage: Held::None,
            gathering: false,
            waiting: false,
        }
    }
}

/// Live resource of a gather goal in the caller's world. Saved ids do not
/// refer to live units until pointer repair has completed.
pub(crate) fn resource_of_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<UnitHandle> {
    match world.goals().kind_state(goal) {
        Some(GoalKind::Gather(g)) => g.resource.object(),
        _ => None,
    }
}

/// Every gather goal for `resource`, a unit's active one or not.
pub(crate) fn goals_for(world: &crate::World, resource: UnitHandle) -> impl Iterator<Item = GoalId> + '_ {
    world.goals().iter().filter_map(move |(id, goal)| match &goal.state {
        GoalKind::Gather(g) if g.resource.object() == Some(resource) && goal.kind == EEUnitGoalKind::kGoalGather => {
            Some(id)
        }
        _ => None,
    })
}

/// Resource and storage handles from one goal snapshot in `world`.
pub fn gather_units_in(
    world: &crate::World,
    goal: impl Into<Option<GoalId>>,
) -> (Option<UnitHandle>, Option<UnitHandle>) {
    state_in(world, goal).handles()
}

/// Resource and storage handles from one goal snapshot.
pub fn gather_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    sim_world: &crate::World,
) -> (Option<UnitHandle>, Option<UnitHandle>) {
    state_for(owner, goal, sim_world).handles()
}

/// Resource kind for the game log while walking the owning player's units.
pub fn resource_type_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> ResourceType {
    let Some(GoalKind::Gather(gather)) = world.goals().kind_state(goal) else { return ResourceType::NONE };
    world.units().get_by_handle(gather.handles().0).map_or(ResourceType::NONE, |resource| resource.unit.resource_type)
}

pub(super) fn state_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Gather {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_in(world.goals(), goal).body {
        BodySnapshot::Gather(state) => state,
        _ => Gather::empty(),
    }
}

fn state_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &crate::World) -> Gather {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_for(owner, goal, sim_world).body {
        BodySnapshot::Gather(state) => state,
        _ => Gather::empty(),
    }
}

fn state(host: &dyn GatherHost, goal: GoalId, sim_world: &crate::World) -> Gather {
    state_for(host.world_owner(), goal, sim_world)
}

#[cfg(test)]
fn get(goal: GoalId, sim_world: &crate::World) -> Gather {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world)
}

fn put_for(host: &dyn GatherHost, goal: GoalId, state: Gather, sim_world: &mut crate::World) {
    Edit::Replace(state).apply_for(host, goal, sim_world);
}

#[cfg(test)]
fn put(goal: GoalId, state: Gather, sim_world: &mut crate::World) {
    Edit::Replace(state).apply_owner(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
}

/// Apply only the fields owned by the current step. A preceding host call
/// can change the links or waiting area while the step is in progress.
pub(super) enum Edit {
    Replace(Gather),
    Resource(Held),
    Storage(Held),
    InitialPoint([f32; 3]),
    Destination([f32; 3]),
    WaitingArea([f32; 3]),
    Wait,
    ReturnToStorage,
    Resume,
    Finish,
    NoResource,
    CopyMotion(Gather),
}

impl Edit {
    #[cfg(test)]
    fn apply(self, goal: GoalId, sim_world: &mut crate::World) {
        self.apply_owner(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
    }

    fn apply_for(self, host: &dyn GatherHost, goal: GoalId, sim_world: &mut crate::World) {
        self.apply_owner(host.world_owner(), goal, sim_world);
    }

    fn apply_owner(self, owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &mut crate::World) {
        GoalUpdate::Gather(self).apply_for(owner, goal, sim_world);
    }

    pub(super) fn apply_in(self, goals: &mut crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) {
        let goal = goal.into();
        if let Some(GoalKind::Gather(g)) = goals.kind_state_mut(goal) {
            self.update(g);
        } else {
            let mut g = Gather::empty();
            self.update(&mut g);
            goals.set_kind_state(goal, GoalKind::Gather(g));
        }
    }

    fn update(self, g: &mut Gather) {
        match self {
            Self::Replace(state) => *g = state,
            Self::Resource(r) => g.resource = r,
            Self::Storage(s) => g.storage = s,
            Self::InitialPoint(d) => {
                g.destination = d;
                g.waiting_area = d;
            }
            Self::Destination(d) => g.destination = d,
            Self::WaitingArea(p) => g.waiting_area = p,
            Self::Wait => {
                g.gathering = false;
                g.waiting = true;
            }
            Self::ReturnToStorage => {
                g.gathering = false;
                g.waiting = false;
            }
            Self::Resume => {
                g.gathering = true;
                g.waiting = false;
            }
            Self::Finish => g.gathering = false,
            Self::NoResource => {
                g.resource = Held::None;
                g.waiting = false;
                g.gathering = false;
            }
            Self::CopyMotion(source) => {
                g.gathering = source.gathering;
                g.waiting = source.waiting;
                g.destination = source.destination;
                g.waiting_area = source.waiting_area;
            }
        }
    }
}

/// Finish the specified gather order, but reset attempts on the unit's
/// current active order. A host call can leave them on different goals.
pub(super) struct ResetPath(pub Option<GoalId>);
impl crate::units::dop_records::RecordUpdate<UnitHandle> for ResetPath {
    type Output = ();
    fn apply(self, world: &mut crate::World, unit: UnitHandle) {
        if let Some(active) = world.units().get_by_handle(unit).and_then(|u| u.complex.active_goal) {
            crate::units::goal_obj::update_attempts(world.goals_mut(), active, 0, None, false);
        }
        if let Some(goal) = self.0 {
            Edit::Finish.apply_in(world.goals_mut(), goal);
        }
    }
}

fn forget(host: &dyn GatherHost, goal: GoalId, sim_world: &mut crate::World) -> Gather {
    match detach_for(host.world_owner(), goal, sim_world) {
        Some(GoalKind::Gather(g)) => g,
        _ => Gather::empty(),
    }
}

/// A gather point uses the resource footprint only during active gathering.
#[cfg(not(test))]
pub(super) fn active_resource_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<UnitHandle> {
    let state = state_in(world, goal);
    state.resource.object().filter(|_| state.gathering)
}

/// The fields of a worker, resource or storage that the gather triggers read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GatherUnit {
    pub valid: bool,
    pub disabled: bool,
    pub unit_type: ClassId,
    pub hit_points: i32,
    pub resource_type: ResourceType,
    pub resource_amount: i32,
    pub carry_amount: i32,
    pub tile_x: i32,
    pub tile_y: i32,
}

impl From<super::rust_goal::EeUnitsBuildUnit> for GatherUnit {
    fn from(u: super::rust_goal::EeUnitsBuildUnit) -> Self {
        Self {
            valid: u.valid,
            disabled: u.disabled,
            unit_type: u.unit_type,
            hit_points: u.hit_points,
            resource_type: u.resource_type,
            resource_amount: u.resource_amount,
            carry_amount: u.carry_amount,
            tile_x: u.tile_x,
            tile_y: u.tile_y,
        }
    }
}

impl GatherUnit {
    pub(super) fn read(world: &crate::World, u: &crate::world::UnitView<'_>) -> Self {
        let (x, y) = u.tile_or_far();
        Self {
            valid: u.valid(),
            disabled: u.is_complex() && u.complex_fields().is_disabled,
            unit_type: u.class_in(world).map(|c| c.unit_type()).unwrap_or_default(),
            hit_points: u.hit_points() as i32,
            resource_type: u.resource_type(),
            resource_amount: u.resource_amount() as i32,
            carry_amount: u.stats().map_or(0, |s| s.upgrade().fields.carry_amount),
            tile_x: x as i32,
            tile_y: y as i32,
        }
    }
}

/// What the gatherer's search results and world calls are (the FFI adapter; the tests' mock).
pub trait GatherHost: BuildHost {
    /// What the triggers read of a unit (zeros for 0).
    fn gather_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GatherUnit {
        self.build_unit(unit, sim_world).into()
    }
    fn change_link(&mut self, goal: GoalId, link: GatherLink, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        use super::goal_obj::GoalMutation;
        let mut change = ChangeLink { goal, link, unit, resumed: false };
        loop {
            let Some(last) = change.commit_for(self.world_owner(), sim_world) else { return };
            #[cfg(not(test))]
            last.finish(self.world_owner(), sim_world);
            #[cfg(test)]
            self.dereference(last.unit.expect("the released unit"), sim_world);
            if matches!(link, GatherLink::ReplaceStorage(_)) {
                return;
            }
            change.resumed = true;
        }
    }
    fn install_gather(
        &mut self,
        goal: GoalId,
        resource: Option<UnitHandle>,
        storage: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use super::goal_obj::GoalMutation;
        NewGather { goal, resource, storage }.commit_for(self.world_owner(), sim_world);
    }
    /// the farm's footprint tile nearest `near` (the storage's tile or the gatherer's: `EETileDistanceLess`)
    fn farm_tile(&mut self, farm: UnitHandle, near: UnitHandle, sim_world: &crate::World) -> (i32, i32);
    /// `EEFindResourceSpot(unit, resource, out)` (`out` in and out)
    fn resource_spot(
        &mut self,
        unit: UnitHandle,
        resource: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool;
    /// the citizen class's `FindNextResource(unit, resource, type, &passed)`
    fn next_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        kind: ResourceType,
        passed: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    /// the citizen class's `FindStorage(unit, new)`
    fn find_storage(&mut self, unit: UnitHandle, new: bool, sim_world: &mut crate::World) -> Option<UnitHandle>;
    /// `EEFindNextFreeTile(unit, storage, out)` (`out` in and out)
    fn free_tile(
        &mut self,
        unit: UnitHandle,
        storage: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool;
    /// the height of the unit's tile
    fn tile_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32;
    /// `IsAtResourceSpot`: within 4 tiles of the resource, on one of its spots with room to stand
    fn at_resource_spot(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    /// `SendToNextFarm`: the first free farm around the farm's drop sites worked
    fn next_farm(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World);
    /// `FindStorage`'s search: the fire effect released; an AI that orders a settlement for the gatherer instead
    /// (`None`); else the storage found (0: none)
    fn storage_search(
        &mut self,
        unit: UnitHandle,
        command: EEUnitActionID,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>>;
    /// `FindGatherSpot`'s search: a waiting area by the resource
    fn gather_spot(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]>;
    /// `BeginGathering`'s animation, effect, facing, work timer and stop
    fn begin_gathering(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World);
    /// `EEDepositLoad(unit, storage)`
    fn deposit_load(&mut self, unit: UnitHandle, storage: Option<UnitHandle>, sim_world: &mut crate::World);
    /// `GatherNextTree`'s world part: a carried load of another type dropped; for a tree with no free spot the
    /// first gatherable tree of its forest on the line from a nearby drop site (0: none), else the gathered
    /// resource set (but for animals)
    fn next_tree(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    /// `BuildFarms`' search: a build goal for each unfinished own settlement or town centre in sight, each set as
    /// the goal's storage (through the goal's accessor)
    fn build_farms(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World);
    /// Clear movement on arrival and try to hunt a living animal using the current goal flag.
    fn hunt(&mut self, unit: UnitHandle, goal_and_resource: (GoalId, UnitHandle), sim_world: &mut crate::World)
        -> bool;
    /// the unit's `SetGatheredResource(resource)`
    fn set_gathered(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World);
    /// Release any existing claim on arrival before looking for room.
    fn gather_room(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        arrival: Option<Arrival>,
        sim_world: &mut crate::World,
    ) -> bool;
    /// Resolve the last waypoint and destination together, then publish the active flag.
    fn path_taken(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World);
    /// Resolve and install the link before its reference callback.
    fn restore_target(
        &mut self,
        goal: GoalId,
        target: SavedTarget,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::goal_obj::GoalMutation;
        use super::world_save::{RestoreTarget, TargetRestore};
        let link = RestoreTarget { goal: Some(goal), target };
        let owner = self.world_owner();
        match link.commit_for(owner, sim_world) {
            TargetRestore::Installed(handle) => handle,
            TargetRestore::Create(init) => {
                #[cfg(not(test))]
                {
                    use super::dop_records::RecordUpdate;
                    let unit = super::u12a_small::game::create_unit(owner, sim_world);
                    (link, init).commit_in(owner, unit, sim_world)
                }
                #[cfg(test)]
                {
                    let _ = init;
                    target.link(None).apply_owner(owner, goal, sim_world);
                    None
                }
            }
        }
    }
    /// `IsAtResource` (the gatherer faces it), `IsAtStorage`
    fn at_resource(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn at_storage(&mut self, unit: UnitHandle, storage: UnitHandle, sim_world: &crate::World) -> bool;
    /// `EEIsLineToUnitBlocked(unit, target, ...)`
    fn line_to_unit_blocked(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &crate::World) -> bool;
    /// the resource-accessible trigger (the terrain, the continent, the gather point)
    fn accessible(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    /// `EEGetPathLengthTo(unit, tile, 0x10, false)`
    fn path_length(&mut self, unit: UnitHandle, tile: (i32, i32), sim_world: &mut crate::World) -> f32;
    /// `Work`: one gathering tick
    fn gather_work(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World);
    /// `SearchNavalResource`'s world part: 0 idle, 1 another fish (the result), 2 nothing, 3 waits facing it
    fn naval_search(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (i64, Option<UnitHandle>);
    /// the unit's active goal's `SetPathAttempts(0)`
    fn reset_active_path(&mut self, unit: UnitHandle, finished: Option<GoalId>, sim_world: &mut crate::World);
}

#[derive(Clone, Copy)]
pub enum GatherLink {
    Resource,
    Storage,
    ReplaceStorage(Option<UnitHandle>),
}

#[derive(Clone, Copy)]
struct ChangeLink {
    goal: GoalId,
    link: GatherLink,
    unit: Option<UnitHandle>,
    resumed: bool,
}

impl super::goal_obj::GoalMutation for ChangeLink {
    type Pending = Option<super::cu_records::FinalRelease>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::cu_records::FinalRelease;
        use super::step::UnitStep;
        let Self { goal, link, mut unit, resumed } = self;
        let mut release_after = None;
        if !resumed {
            let g = state_in(world, goal);
            let old = match link {
                GatherLink::Resource => g.resource.object(),
                GatherLink::Storage | GatherLink::ReplaceStorage(_) => g.storage.object(),
            };
            if let GatherLink::ReplaceStorage(expected) = link {
                if old.is_none() || old != expected {
                    return None;
                }
                let player = |handle: Option<UnitHandle>| {
                    let view = crate::world::UnitView::from_world_handle(world, handle?).expect("a unit handle");
                    Some(view.player_in(world)?.key())
                };
                if player(unit) != player(old) {
                    unit = None;
                }
                // ReplaceUnit publishes and retains the replacement before releasing the old storage.
                release_after = old;
            } else if old.is_some() {
                // SetResource and SetStorage let the old unit see its link during destruction.
                if let Some(last) = FinalRelease::take(world, old) {
                    return Some(last);
                }
            }
        }
        let edit = match link {
            GatherLink::Resource => Edit::Resource(Held::of(unit)),
            _ => Edit::Storage(Held::of(unit)),
        };
        edit.apply_in(world.goals_mut(), goal);
        if let Some(unit) = unit {
            UnitStep::for_tick(world, unit).retain();
        }
        FinalRelease::take(world, Some(release_after?))
    }
}

fn set_resource(goal: GoalId, unit: Option<UnitHandle>, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    host.change_link(goal, GatherLink::Resource, unit, sim_world);
}

fn set_storage(goal: GoalId, unit: Option<UnitHandle>, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    host.change_link(goal, GatherLink::Storage, unit, sim_world);
}

/// `EEUGGather(inResource, inStorage, inArg)`: both referenced, the destination at the resource's tile (else the
/// storage's), the waiting area there.
pub fn create(
    goal: GoalId,
    resource: Option<UnitHandle>,
    storage: Option<UnitHandle>,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) {
    host.install_gather(goal, resource, storage, sim_world);
}

/// Both links are retained independently, even if they name the same
/// unit. Neither retain can re-enter, so initialize the waiting area
/// before releasing the arena.
pub(super) struct NewGather {
    pub(super) goal: GoalId,
    pub(super) resource: Option<UnitHandle>,
    pub(super) storage: Option<UnitHandle>,
}
impl super::goal_obj::GoalMutation for NewGather {
    type Pending = ();
    fn prepare_in(self, world: &mut crate::World) {
        let Self { goal, resource, storage } = self;
        let g = Gather { resource: Held::of(resource), storage: Held::of(storage), ..Gather::empty() };
        Edit::Replace(g).apply_in(world.goals_mut(), goal);
        let mut origin = None;
        for handle in [resource, storage].into_iter().flatten() {
            let mut step = super::step::UnitStep::for_tick(world, handle);
            let key = step.retain();
            if origin.is_none() {
                origin = Some(key.expect("a unit handle"));
            }
        }
        if let Some(key) = origin {
            let u = world.units().get(key).expect("a retained gather target");
            let [x, y] = u.rts.tile_or_far();
            let point = world.map().and_then(|m| m.tile_location(x, y)).unwrap_or_default();
            Edit::InitialPoint(point).apply_in(world.goals_mut(), goal);
        }
    }
}

fn destroy(goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    let g = forget(host, goal, sim_world);
    release(g, host, sim_world);
}

pub(super) fn release(g: Gather, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    if let Held::Object(r) = g.resource {
        host.dereference(r, sim_world);
    }
    if let Held::Object(s) = g.storage {
        host.dereference(s, sim_world);
    }
}

/// `GetDestination`: the waiting area, the farm tile nearest the granary (or gatherer), a spot by the resource
/// (wood and moving animals pass to the next one), a free tile by a storage (trying others); the group told.
fn destination(
    goal: GoalId,
    unit: UnitHandle,
    out: &mut [f32; 3],
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) {
    let g = state(host, goal, sim_world);
    let mut destination = super::rust_goal::Destination::GroupOnly;
    if g.waiting {
        *out = g.waiting_area;
    } else if g.gathering && g.resource != Held::None {
        let farm =
            g.resource.object().filter(|&r| host.build_unit(Some(r), sim_world).unit_type == known::unit::B_FARM);
        if let Some(r) = farm {
            let s = g.storage.object();
            let st = host.build_unit(s, sim_world).unit_type;
            let near =
                s.filter(|_| st == known::unit::B_GRANARY_IMPROVED || st == known::unit::B_GRANARY).unwrap_or(unit);
            let (x, y) = host.farm_tile(r, near, sim_world);
            out[0] = x as f32 + 0.5;
            out[1] = y as f32 + 0.5;
        } else {
            let mut passed: Vec<UnitHandle> = Vec::new();
            while let Some(r) = state(host, goal, sim_world).resource.object() {
                if host.resource_spot(unit, r, out, sim_world) {
                    break;
                }
                let u = host.build_unit(Some(r), sim_world);
                if u.resource_type != ResourceType::WOOD && !u.moving {
                    break;
                }
                passed.push(r);
                let next = host.next_resource(unit, Some(r), u.resource_type, &passed, sim_world);
                set_resource(goal, next, host, sim_world);
            }
        }
        destination = super::rust_goal::Destination::Gather(goal);
    } else if g.storage != Held::None {
        let mut passed: Vec<UnitHandle> = Vec::new();
        while let Some(s) = state(host, goal, sim_world).storage.object() {
            if host.free_tile(unit, s, out, sim_world) || passed.contains(&s) {
                break;
            }
            passed.push(s);
            let next = host.find_storage(unit, true, sim_world);
            set_storage(goal, next, host, sim_world);
        }
        destination = super::rust_goal::Destination::Gather(goal);
    } else {
        let (x, y) = host.unit_tile(unit, sim_world);
        *out = [x as f32, y as f32, host.tile_height(unit, sim_world)];
    }
    destination.reserve(host, unit, *out, sim_world);
}

/// `FindGatherSpot`: a waiting area by the resource (true when found).
pub fn find_gather_spot(
    goal: GoalId,
    unit: UnitHandle,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> bool {
    let resource = state(host, goal, sim_world).resource.object();
    find_spot_at(goal, unit, resource, host, sim_world)
}

fn find_spot_at(
    goal: GoalId,
    unit: UnitHandle,
    r: Option<UnitHandle>,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> bool {
    match host.gather_spot(unit, r, sim_world) {
        Some(p) => {
            Edit::WaitingArea(p).apply_for(host, goal, sim_world);
            true
        }
        None => false,
    }
}

/// Stop and take the next goal decision together. The following search
/// can change the resource, so do not reuse this handle after that call.
enum Stop {
    ReadResource,
    Resume,
}

impl super::goal_obj::GoalMutation for (Stop, GoalId, UnitHandle) {
    type Pending = Option<UnitHandle>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (transition, goal, unit) = self;
        super::uc_body::UnitEdit::PhysicsAction(0).apply_in(world, unit);
        match transition {
            Stop::ReadResource => state_in(world, goal).resource.object(),
            Stop::Resume => {
                Edit::Resume.apply_in(world.goals_mut(), goal);
                None
            }
        }
    }
}

impl Stop {
    fn apply(
        self,
        goal: GoalId,
        unit: UnitHandle,
        host: &mut dyn GatherHost,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::goal_obj::GoalMutation;
        #[cfg(test)]
        host.set_physics_action(unit, 0);
        (self, goal, unit).commit_for(host.world_owner(), sim_world)
    }
}

/// `ArriveAtResource`: at the waiting area (not for trees): hunts a living animal, else moves in when the resource
/// has room and the gatherer is within 6 tiles or nearer than the waiting area; otherwise waits (idles with no
/// gather spot).
fn arrive(goal: GoalId, unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    let r = state(host, goal, sim_world).resource.object();
    let ru = host.build_unit(r, sim_world);
    if ru.is_tree {
        return;
    }
    if let Some(r) = r.filter(|_| ru.family == known::family::ANIMAL || ru.family == known::family::FISH) {
        if !host.hunt(unit, (goal, r), sim_world) {
            host.start_action(unit, EEUnitActionID::kActionMoveToResource, sim_world);
        }
        return;
    }
    let resource = Stop::ReadResource.apply(goal, unit, host, sim_world);
    if !find_spot_at(goal, unit, resource, host, sim_world) {
        host.start_action(unit, EEUnitActionID::kActionIdle, sim_world);
        return;
    }
    let r = state(host, goal, sim_world).resource.object();
    let ru = host.build_unit(r, sim_world);
    let half = ru.tile_size as f32 * 0.5;
    let x = ru.tile_x as f32 + half;
    let y = ru.tile_y as f32 + half;
    if host.gather_room(unit, r, Some(Arrival { goal, center: [x, y] }), sim_world) {
        host.start_action(unit, EEUnitActionID::kActionMoveToResource, sim_world);
    }
}

/// The centre belongs to the resource selected before the reference
/// change. Read the worker and waiting area only after it returns.
#[derive(Clone, Copy)]
pub struct Arrival {
    goal: GoalId,
    center: [f32; 2],
}

impl Arrival {
    fn near(self, at: [f32; 3], waiting: [f32; 3]) -> bool {
        let [x, y] = self.center;
        let distance = |point: [f32; 3]| {
            let dy = point[1] - y;
            let dx = point[0] - x;
            dx * dx + dy * dy
        };
        let here = distance(at);
        here <= WAIT_RANGE_SQUARED || here < distance(waiting)
    }

    pub(super) fn approach(self, world: &mut crate::World, worker: UnitHandle, resource: Option<UnitHandle>) -> bool {
        let u = crate::world::UnitView::from_world_handle(world, worker).expect("a unit handle");
        let at = if u.is_complex() { u.location() } else { [0.; 3] };
        if super::step::UnitStep::for_tick(world, resource).has_gather_room(worker)
            && self.near(at, state_in(world, self.goal).waiting_area)
        {
            return true;
        }
        Edit::Wait.apply_in(world.goals_mut(), self.goal);
        false
    }
}

/// `Step`: the current command's handler.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    match host.unit_command(unit, sim_world) {
        command @ (EEUnitActionID::kActionFindNewStorage | EEUnitActionID::kActionFindStorage) => {
            // FindStorage
            if let Some(found) = host.storage_search(unit, command, sim_world) {
                set_storage(goal, None, host, sim_world);
                if found.is_some() {
                    set_storage(goal, found, host, sim_world);
                }
            }
        }
        EEUnitActionID::kActionFindNewResource => {
            let r = state(host, goal, sim_world).resource.object();
            let kind = if r.is_some() {
                host.build_unit(r, sim_world).resource_type
            } else {
                let worker = host.build_unit(Some(unit), sim_world);
                // A newly launched fishing boat has never carried a resource.
                if worker.category == EEUnitCategory::kUnitCategoryNavalCitizen && worker.human {
                    ResourceType::FOOD
                } else {
                    worker.resource_type
                }
            };
            let next = host.next_resource(unit, r, kind, &[], sim_world);
            set_resource(goal, next, host, sim_world);
            if next.is_none() && kind == ResourceType::FOOD {
                let scout = super::goals::WorkerOrder::ScoutFish { worker: unit, goal };
                if scout.assign(host.world_owner(), sim_world) {
                    host.start_action(unit, EEUnitActionID::kActionFindUnexploredArea, sim_world);
                }
            }
        }
        EEUnitActionID::kActionAddResourceToStorage => {
            let s = state(host, goal, sim_world).storage.object();
            host.deposit_load(unit, s, sim_world);
            host.reset_path_attempts(goal, sim_world);
        }
        EEUnitActionID::kActionGatherResource => {
            if let Some(r) = state(host, goal, sim_world).resource.object() {
                host.begin_gathering(unit, r, sim_world);
            }
        }
        EEUnitActionID::kActionMoveToWaitingArea => arrive(goal, unit, host, sim_world),
        EEUnitActionID::kActionMoveToStorage => {
            // BuildFarms
            let r = Stop::ReadResource.apply(goal, unit, host, sim_world);
            if host.build_unit(r, sim_world).unit_type != known::unit::B_FARM {
                host.build_farms(unit, goal, sim_world);
            }
            Edit::ReturnToStorage.apply_for(host, goal, sim_world);
        }
        EEUnitActionID::kActionMoveToResource => {
            // GatherNextTree
            let r = state(host, goal, sim_world).resource.object();
            let found = host.next_tree(unit, r, sim_world);
            if found.is_some() {
                set_resource(goal, found, host, sim_world);
            }
            Stop::Resume.apply(goal, unit, host, sim_world);
        }
        EEUnitActionID::kActionFindFarm => {
            let r = state(host, goal, sim_world).resource.object();
            host.next_farm(unit, r, sim_world);
        }
        EEUnitActionID::kActionWaitForOpenPosition => {
            // SearchNavalResource
            let (code, found) = host.naval_search(unit, goal, sim_world);
            match code {
                0 => host.start_action(unit, EEUnitActionID::kActionIdle, sim_world),
                1 => {
                    set_resource(goal, found, host, sim_world);
                    host.start_action(unit, EEUnitActionID::kActionMoveToWaitingArea, sim_world);
                }
                3 => Edit::Finish.apply_for(host, goal, sim_world),
                _ => {}
            }
        }
        EEUnitActionID::kActionNotifyWaitingCitizen => {
            // FinishGathering
            let r = state(host, goal, sim_world).resource.object();
            let ru = host.build_unit(r, sim_world);
            if ru.resource_type != ResourceType::WOOD && ru.family != known::family::ANIMAL {
                host.set_gathered(unit, None, sim_world);
            }
            host.reset_active_path(unit, Some(goal), sim_world);
        }
        _ => {}
    }
}

/// The resource reach check records a utility call and runs after the path and goal borrow ends.
pub(super) enum PathEnd {
    Active(bool),
    Resource(UnitHandle),
}

impl Gather {
    pub(super) fn path_end(self, w: [f32; 3], storage_reach: impl FnOnce(UnitHandle) -> bool) -> PathEnd {
        let active = if self.waiting {
            let mut target = self.waiting_area;
            if w[2] == 0.0 {
                target[2] = 0.0;
            }
            let p = Ge3DPoint { x: w[0], y: w[1], z: w[2] };
            p.distance_to_squared(Ge3DPoint { x: target[0], y: target[1], z: target[2] }) < 1.0
        } else if self.gathering {
            if let Some(resource) = self.resource.object() {
                return PathEnd::Resource(resource);
            }
            false
        } else {
            self.storage.object().is_some_and(storage_reach)
        };
        PathEnd::Active(active)
    }
}

/// `EvaluateCondition`: the gather triggers; others the base goal's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: EEUnitTriggerID,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> bool {
    evaluate_state(state(host, goal, sim_world), unit, event, host, sim_world)
}

impl Gather {
    /// The answers that need only the goal and the fields of the units it names.
    fn read_answer(
        &self,
        unit: UnitHandle,
        event: EEUnitTriggerID,
        mut read: impl FnMut(UnitHandle) -> GatherUnit,
    ) -> Option<bool> {
        let (r, s) = (self.resource.object(), self.storage.object());
        Some(match event {
            EEUnitTriggerID::kTriggerResourceCapacityFilled => {
                let u = read(unit);
                u.resource_amount >= u.carry_amount
            }
            EEUnitTriggerID::kTriggerResourceCapacityEmpty => read(unit).resource_amount == 0,
            EEUnitTriggerID::kTriggerNewResourceFound => r.is_some(),
            EEUnitTriggerID::kTriggerResourceDepleted => r.is_none_or(|r| {
                let u = read(r);
                !u.valid || u.resource_amount == 0
            }),
            EEUnitTriggerID::kTriggerStorageFound => s.is_some(),
            EEUnitTriggerID::kTriggerStorageDestroyed => s.is_none_or(|s| {
                let u = read(s);
                !u.valid || u.hit_points == 0 || u.disabled
            }),
            EEUnitTriggerID::kTriggerResourceTargetIsTree => {
                r.is_some_and(|r| read(r).resource_type == ResourceType::WOOD)
            }
            EEUnitTriggerID::kTriggerImAFarmer => r.is_some_and(|r| read(r).unit_type == known::unit::B_FARM),
            EEUnitTriggerID::kTriggerFarmNotFound => true,
            EEUnitTriggerID::kTriggerGoalIsResource => self.gathering,
            EEUnitTriggerID::kTriggerGoalIsStorage => !self.gathering && !self.waiting,
            EEUnitTriggerID::kTriggerGoalIsWaitingArea => self.waiting,
            EEUnitTriggerID::kTriggerBlockedByWall
            | EEUnitTriggerID::kTriggerResourceInRange
            | EEUnitTriggerID::kTriggerStorageInRange
            | EEUnitTriggerID::kTriggerResourceAccessible
            | EEUnitTriggerID::kTriggerWaitingAreaInRange
            | EEUnitTriggerID::kTriggerOpenPositionAvailable
            | EEUnitTriggerID::kTriggerCanUseThisTileAsWaitingArea
            | EEUnitTriggerID::kTriggerCannotPathToTarget => return None,
            _ => base_condition(event),
        })
    }

    pub(super) fn known_answer(
        &self,
        world: &crate::World,
        unit: &crate::world::Unit,
        event: EEUnitTriggerID,
    ) -> Option<bool> {
        if event == EEUnitTriggerID::kTriggerResourceInRange {
            return self.known_reach(world, unit);
        }
        self.read_answer(unit.key().expect("a live unit"), event, |handle| {
            let view = crate::world::UnitView::from_world_handle(world, handle).expect("a unit handle");
            GatherUnit::read(world, &view)
        })
    }

    /// Whether the resource is in range. `None` when the worker has yet to turn to it, and in a recording, which
    /// notes the reach.
    fn known_reach(&self, world: &crate::World, unit: &crate::world::Unit) -> Option<bool> {
        use crate::world::UnitView;
        if world.shared.recording.active() {
            return None;
        }
        let Some(resource) = self.resource.object() else { return Some(false) };
        let worker = UnitView::from_world_handle(world, unit.key()).expect("a live unit");
        let valid = UnitView::from_world_handle(world, resource).expect("a unit handle").valid();
        if !valid || !super::rust_goal::resource_in_reach(world, &worker, resource) {
            return Some(false);
        }
        let settled =
            super::rust_goal::is_naval_citizen(world, &worker) || super::cu_more::faces_target(world, unit, resource);
        settled.then_some(true)
    }
}

fn evaluate_state(
    g: Gather,
    unit: UnitHandle,
    event: EEUnitTriggerID,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> bool {
    if let Some(answer) = g.read_answer(unit, event, |handle| host.gather_unit(Some(handle), sim_world)) {
        return answer;
    }
    let (r, s) = (g.resource.object(), g.storage.object());
    match event {
        EEUnitTriggerID::kTriggerBlockedByWall => {
            let target = if g.gathering { r } else { s };
            target.is_some_and(|target| host.line_to_unit_blocked(unit, target, sim_world))
        }
        EEUnitTriggerID::kTriggerResourceInRange => {
            r.is_some_and(|r| host.gather_unit(Some(r), sim_world).valid && host.at_resource(unit, r, sim_world))
        }
        EEUnitTriggerID::kTriggerStorageInRange => {
            s.is_some_and(|s| host.gather_unit(Some(s), sim_world).valid && host.at_storage(unit, s, sim_world))
        }
        EEUnitTriggerID::kTriggerResourceAccessible => host.accessible(unit, r, sim_world),
        EEUnitTriggerID::kTriggerWaitingAreaInRange => {
            let (x, y) = host.unit_tile(unit, sim_world);
            x == i64::from(um_floor(g.waiting_area[0])) && y == i64::from(um_floor(g.waiting_area[1]))
        }
        EEUnitTriggerID::kTriggerOpenPositionAvailable => host.gather_room(unit, r, None, sim_world),
        EEUnitTriggerID::kTriggerCanUseThisTileAsWaitingArea => host.at_resource_spot(unit, r, sim_world),
        EEUnitTriggerID::kTriggerCannotPathToTarget => {
            let tile = if g.gathering && r.is_some() {
                let u = host.gather_unit(r, sim_world);
                (u.tile_x, u.tile_y)
            } else if !g.gathering && s.is_some() {
                let u = host.gather_unit(s, sim_world);
                (u.tile_x, u.tile_y)
            } else if g.waiting {
                (um_floor(g.waiting_area[0]), um_floor(g.waiting_area[1]))
            } else {
                return false;
            };
            host.path_length(unit, tile, sim_world) == NO_PATH_DISTANCE
        }
        _ => unreachable!("answered from the records"),
    }
}

/// `ReplaceUnit`: the storage replaced by the new unit when the same player owns it, else dropped.
fn replace_unit(
    goal: GoalId,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) {
    host.change_link(goal, GatherLink::ReplaceStorage(old), new, sim_world);
}

/// `GetGoalLocation`: the waiting area while waiting with no current target, else the destination.
pub(super) fn location(g: Gather) -> [f32; 3] {
    let target = (g.gathering && g.resource != Held::None) || (!g.gathering && g.storage != Held::None);
    if !target && g.waiting {
        g.waiting_area
    } else {
        g.destination
    }
}

/// `GetStartAction`
fn start_action(g: Gather) -> EEUnitActionID {
    if g.resource != Held::None {
        EEUnitActionID::kActionMoveToWaitingArea
    } else if g.storage != Held::None {
        EEUnitActionID::kActionMoveToStorage
    } else {
        EEUnitActionID::kActionFindNewResource
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = GatherRead::for_action(op) {
        return read.run(state(host, goal, sim_world), args, io, host, sim_world);
    }
    let version = args.version();
    match (op, args.unit()) {
        (GoalAction::NewGather, _) => {
            let (resource, storage) = args.units();
            create(goal, resource, storage, host, sim_world);
        }
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::Destination, Some(unit)) => {
            let mut out = [io.f[0], io.f[1], io.f[2]];
            destination(goal, unit, &mut out, host, sim_world);
            io.f[..3].copy_from_slice(&out);
        }
        (GoalAction::MaxPathAttempts, _) => return 3,
        (GoalAction::Suits, Some(unit)) => return i64::from(suits(unit, host, sim_world)),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::PathTaken, Some(unit)) => host.path_taken(goal, unit, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, version, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, host, sim_world)),
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, _] = args.replace();
            replace_unit(goal, old, new, host, sim_world);
        }
        (GoalAction::GatherSetStorage, unit) => set_storage(goal, unit, host, sim_world),
        (GoalAction::GatherFindSpot, Some(unit)) => return i64::from(find_gather_spot(goal, unit, host, sim_world)),
        // SetOwner, Abandon, AddCreatedUnit: the base's (empty)
        _ => {}
    }
    0
}

#[cfg(test)]
#[path = "gather_tests.rs"]
mod tests;
