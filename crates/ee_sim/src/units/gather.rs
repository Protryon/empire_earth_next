//! The gather goal whole in Rust (RUST_PLAN R5b.4, the nineteenth round): `EEUGGather`'s state (the waiting area,
//! the destination, the resource and the storage, the gathering and waiting flags) and every body (the constructor's
//! destination, `GetDestination`'s searches, `Step` and its command handlers, the triggers, `PathTaken`, the copies,
//! the checksum, the texts, `Save`, `Load`, `RepairPointers`, `ReplaceUnit`) by the goal's object. The C++ class is
//! gone: a gather goal is an `EEUGRust` of kind `kGoalGather` (ee/EEUGRust.h) over the Rust goals' host
//! (rust_goal.rs). The world's own work stays C++ host operations: the resource spot, free tile, farm tile, gather
//! spot and gather room searches, the citizen class's resource and storage searches, the gathering itself (`Work`),
//! the gather animations and effects, the hunt, the next tree of a forest, the settlements to build, the naval search,
//! the reach tests, the path length.
//!
//! Reentrancy: a host call may come back into this goal (the settlements' search sets the storage through the goal's
//! accessor), so every body reads and writes the record around its host calls instead of holding a copy across them.

use crate::ids::{GoalId, UnitHandle};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use ee_base::math::types::Ge3DPoint;

use super::world_save::SavedTarget;
use crate::units::build::BuildHost;
use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::load::um_floor;
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, Held};
use crate::world::goal::GoalKind;

/// `kGoalGather`
pub const GOAL_GATHER: u8 = 6;

const ACTION_ADD_RESOURCE_TO_STORAGE: i64 = 4005;
pub(super) const ACTION_FIND_NEW_RESOURCE: i64 = 4006;
const ACTION_FIND_NEW_STORAGE: i64 = 4007;
const ACTION_FIND_STORAGE: i64 = 4021;
const ACTION_GATHER_RESOURCE: i64 = 4004;
pub(super) const ACTION_MOVE_TO_WAITING_AREA: i64 = 4023;
const ACTION_NOTIFY_WAITING_CITIZEN: i64 = 4024;
const ACTION_WAIT_FOR_OPEN_POSITION: i64 = 4026;
const ACTION_FIND_FARM: i64 = 4029;
const ACTION_IDLE: i64 = 5000;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const ACTION_MOVE_TO_STORAGE: i64 = 8009;

const TRIGGER_BLOCKED_BY_WALL: i64 = 2042;
const TRIGGER_RESOURCE_CAPACITY_FILLED: i64 = 4003;
const TRIGGER_RESOURCE_CAPACITY_EMPTY: i64 = 4005;
const TRIGGER_NEW_RESOURCE_FOUND: i64 = 4006;
const TRIGGER_RESOURCE_DEPLETED: i64 = 4008;
const TRIGGER_RESOURCE_IN_RANGE: i64 = 4009;
const TRIGGER_STORAGE_IN_RANGE: i64 = 4010;
const TRIGGER_STORAGE_FOUND: i64 = 4011;
const TRIGGER_STORAGE_DESTROYED: i64 = 4020;
const TRIGGER_RESOURCE_ACCESSIBLE: i64 = 4026;
const TRIGGER_WAITING_AREA_IN_RANGE: i64 = 4027;
const TRIGGER_RESOURCE_TARGET_IS_TREE: i64 = 4028;
const TRIGGER_OPEN_POSITION_AVAILABLE: i64 = 4029;
const TRIGGER_IM_A_FARMER: i64 = 4034;
const TRIGGER_FARM_NOT_FOUND: i64 = 4035;
const TRIGGER_CAN_USE_THIS_TILE_AS_WAITING_AREA: i64 = 4038;
const TRIGGER_GOAL_IS_RESOURCE: i64 = 5007;
const TRIGGER_GOAL_IS_STORAGE: i64 = 5008;
const TRIGGER_GOAL_IS_WAITING_AREA: i64 = 5019;
const TRIGGER_CANNOT_PATH_TO_TARGET: i64 = 8011;

const RESOURCE_WOOD: i32 = 3;
const UNIT_TYPE_FARM: i32 = ee_data::known::unit::B_FARM;
const UNIT_TYPE_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
const UNIT_TYPE_GRANARY_IMPROVED: i32 = ee_data::known::unit::B_GRANARY_IMPROVED;
const FAMILY_ANIMAL: i32 = 0x11;
const FAMILY_FISH: i32 = 0x12;
const CATEGORY_LAND_CITIZEN: i32 = 6;
const CATEGORY_NAVAL_CITIZEN: i32 = 0x16;
/// the squared distance from the resource's centre within which a gatherer stops waiting (0x4475a0)
const WAIT_RANGE_SQUARED: f32 = 36.0;
/// the path length `EEGetPathLengthTo` reports for no path (0x447598)
const NO_PATH_DISTANCE: f32 = 10000.0;
/// the save version from which a resource out of the world is saved as its id (`EESaveHasGhostResources`: 0.272)
const VERSION_GHOST_RESOURCES: u32 = 272;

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
        GoalKind::Gather(g) if g.resource.object() == Some(resource) && goal.kind == GOAL_GATHER => Some(id),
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
pub fn resource_type_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> u64 {
    let Some(GoalKind::Gather(gather)) = world.goals().kind_state(goal) else { return 0 };
    world.units().get_by_handle(gather.handles().0).map_or(0, |resource| resource.unit.mResourceType as u64)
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
        if let Some(active) = world.units().get_by_handle(unit).and_then(|u| u.complex.mActiveGoal) {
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
    pub unit_type: i32,
    pub hit_points: i32,
    pub resource_type: i32,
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
        let (x, y) = u.tile_xy();
        Self {
            valid: u.valid(),
            disabled: u.is_complex() && u.complex_fields().mIsDisabled,
            unit_type: u.class_in(world).map_or(0, |c| c.unit_type() as i32),
            hit_points: u.hit_points() as i32,
            resource_type: u.resource_type() as i32,
            resource_amount: u.resource_amount() as i32,
            carry_amount: u.stats().map_or(0, |s| s.upgrade().fields.mCarryAmount),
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
        kind: i32,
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
        command: u32,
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
            let point = world.map().and_then(|m| m.tile_location(u.rts.mTileX, u.rts.mTileY)).unwrap_or_default();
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
        let farm = g.resource.object().filter(|&r| host.build_unit(Some(r), sim_world).unit_type == UNIT_TYPE_FARM);
        if let Some(r) = farm {
            let s = g.storage.object();
            let st = host.build_unit(s, sim_world).unit_type;
            let near = s.filter(|_| st == UNIT_TYPE_GRANARY_IMPROVED || st == UNIT_TYPE_GRANARY).unwrap_or(unit);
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
                if u.resource_type != RESOURCE_WOOD && !u.moving {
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
    if let Some(r) = r.filter(|_| ru.family == FAMILY_ANIMAL || ru.family == FAMILY_FISH) {
        if !host.hunt(unit, (goal, r), sim_world) {
            host.start_action(unit, ACTION_MOVE_TO_RESOURCE, sim_world);
        }
        return;
    }
    let resource = Stop::ReadResource.apply(goal, unit, host, sim_world);
    if !find_spot_at(goal, unit, resource, host, sim_world) {
        host.start_action(unit, ACTION_IDLE, sim_world);
        return;
    }
    let r = state(host, goal, sim_world).resource.object();
    let ru = host.build_unit(r, sim_world);
    let half = ru.tile_size as f32 * 0.5;
    let x = ru.tile_x as f32 + half;
    let y = ru.tile_y as f32 + half;
    if host.gather_room(unit, r, Some(Arrival { goal, center: [x, y] }), sim_world) {
        host.start_action(unit, ACTION_MOVE_TO_RESOURCE, sim_world);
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
        command @ (ACTION_FIND_NEW_STORAGE | ACTION_FIND_STORAGE) => {
            // FindStorage
            if let Some(found) = host.storage_search(unit, command as u32, sim_world) {
                set_storage(goal, None, host, sim_world);
                if found.is_some() {
                    set_storage(goal, found, host, sim_world);
                }
            }
        }
        ACTION_FIND_NEW_RESOURCE => {
            let r = state(host, goal, sim_world).resource.object();
            let kind = if r.is_some() {
                host.build_unit(r, sim_world).resource_type
            } else {
                let worker = host.build_unit(Some(unit), sim_world);
                // A newly launched fishing boat has never carried a resource.
                if worker.category == CATEGORY_NAVAL_CITIZEN && worker.human {
                    super::world::RESOURCE_FOOD
                } else {
                    worker.resource_type
                }
            };
            let next = host.next_resource(unit, r, kind, &[], sim_world);
            set_resource(goal, next, host, sim_world);
            if next.is_none() && kind == super::world::RESOURCE_FOOD {
                let scout = super::goals::WorkerOrder::ScoutFish { worker: unit, goal };
                if scout.assign(host.world_owner(), sim_world) {
                    host.start_action(unit, super::explore::ACTION_FIND_UNEXPLORED_AREA, sim_world);
                }
            }
        }
        ACTION_ADD_RESOURCE_TO_STORAGE => {
            let s = state(host, goal, sim_world).storage.object();
            host.deposit_load(unit, s, sim_world);
            host.reset_path_attempts(goal, sim_world);
        }
        ACTION_GATHER_RESOURCE => {
            if let Some(r) = state(host, goal, sim_world).resource.object() {
                host.begin_gathering(unit, r, sim_world);
            }
        }
        ACTION_MOVE_TO_WAITING_AREA => arrive(goal, unit, host, sim_world),
        ACTION_MOVE_TO_STORAGE => {
            // BuildFarms
            let r = Stop::ReadResource.apply(goal, unit, host, sim_world);
            if host.build_unit(r, sim_world).unit_type != UNIT_TYPE_FARM {
                host.build_farms(unit, goal, sim_world);
            }
            Edit::ReturnToStorage.apply_for(host, goal, sim_world);
        }
        ACTION_MOVE_TO_RESOURCE => {
            // GatherNextTree
            let r = state(host, goal, sim_world).resource.object();
            let found = host.next_tree(unit, r, sim_world);
            if found.is_some() {
                set_resource(goal, found, host, sim_world);
            }
            Stop::Resume.apply(goal, unit, host, sim_world);
        }
        ACTION_FIND_FARM => {
            let r = state(host, goal, sim_world).resource.object();
            host.next_farm(unit, r, sim_world);
        }
        ACTION_WAIT_FOR_OPEN_POSITION => {
            // SearchNavalResource
            let (code, found) = host.naval_search(unit, goal, sim_world);
            match code {
                0 => host.start_action(unit, ACTION_IDLE, sim_world),
                1 => {
                    set_resource(goal, found, host, sim_world);
                    host.start_action(unit, ACTION_MOVE_TO_WAITING_AREA, sim_world);
                }
                3 => Edit::Finish.apply_for(host, goal, sim_world),
                _ => {}
            }
        }
        ACTION_NOTIFY_WAITING_CITIZEN => {
            // FinishGathering
            let r = state(host, goal, sim_world).resource.object();
            let ru = host.build_unit(r, sim_world);
            if ru.resource_type != RESOURCE_WOOD && ru.family != FAMILY_ANIMAL {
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
    event: i64,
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
        event: i64,
        mut read: impl FnMut(UnitHandle) -> GatherUnit,
    ) -> Option<bool> {
        let (r, s) = (self.resource.object(), self.storage.object());
        Some(match event {
            TRIGGER_RESOURCE_CAPACITY_FILLED => {
                let u = read(unit);
                u.resource_amount >= u.carry_amount
            }
            TRIGGER_RESOURCE_CAPACITY_EMPTY => read(unit).resource_amount == 0,
            TRIGGER_NEW_RESOURCE_FOUND => r.is_some(),
            TRIGGER_RESOURCE_DEPLETED => r.is_none_or(|r| {
                let u = read(r);
                !u.valid || u.resource_amount == 0
            }),
            TRIGGER_STORAGE_FOUND => s.is_some(),
            TRIGGER_STORAGE_DESTROYED => s.is_none_or(|s| {
                let u = read(s);
                !u.valid || u.hit_points == 0 || u.disabled
            }),
            TRIGGER_RESOURCE_TARGET_IS_TREE => r.is_some_and(|r| read(r).resource_type == RESOURCE_WOOD),
            TRIGGER_IM_A_FARMER => r.is_some_and(|r| read(r).unit_type == UNIT_TYPE_FARM),
            TRIGGER_FARM_NOT_FOUND => true,
            TRIGGER_GOAL_IS_RESOURCE => self.gathering,
            TRIGGER_GOAL_IS_STORAGE => !self.gathering && !self.waiting,
            TRIGGER_GOAL_IS_WAITING_AREA => self.waiting,
            TRIGGER_BLOCKED_BY_WALL
            | TRIGGER_RESOURCE_IN_RANGE
            | TRIGGER_STORAGE_IN_RANGE
            | TRIGGER_RESOURCE_ACCESSIBLE
            | TRIGGER_WAITING_AREA_IN_RANGE
            | TRIGGER_OPEN_POSITION_AVAILABLE
            | TRIGGER_CAN_USE_THIS_TILE_AS_WAITING_AREA
            | TRIGGER_CANNOT_PATH_TO_TARGET => return None,
            _ => base_condition(event),
        })
    }

    pub(super) fn known_answer(&self, world: &crate::World, unit: &crate::world::Unit, event: i64) -> Option<bool> {
        if event == TRIGGER_RESOURCE_IN_RANGE {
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
    event: i64,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> bool {
    if let Some(answer) = g.read_answer(unit, event, |handle| host.gather_unit(Some(handle), sim_world)) {
        return answer;
    }
    let (r, s) = (g.resource.object(), g.storage.object());
    match event {
        TRIGGER_BLOCKED_BY_WALL => {
            let target = if g.gathering { r } else { s };
            target.is_some_and(|target| host.line_to_unit_blocked(unit, target, sim_world))
        }
        TRIGGER_RESOURCE_IN_RANGE => {
            r.is_some_and(|r| host.gather_unit(Some(r), sim_world).valid && host.at_resource(unit, r, sim_world))
        }
        TRIGGER_STORAGE_IN_RANGE => {
            s.is_some_and(|s| host.gather_unit(Some(s), sim_world).valid && host.at_storage(unit, s, sim_world))
        }
        TRIGGER_RESOURCE_ACCESSIBLE => host.accessible(unit, r, sim_world),
        TRIGGER_WAITING_AREA_IN_RANGE => {
            let (x, y) = host.unit_tile(unit, sim_world);
            x == i64::from(um_floor(g.waiting_area[0])) && y == i64::from(um_floor(g.waiting_area[1]))
        }
        TRIGGER_OPEN_POSITION_AVAILABLE => host.gather_room(unit, r, None, sim_world),
        TRIGGER_CAN_USE_THIS_TILE_AS_WAITING_AREA => host.at_resource_spot(unit, r, sim_world),
        TRIGGER_CANNOT_PATH_TO_TARGET => {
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
fn start_action(g: Gather) -> i64 {
    if g.resource != Held::None {
        ACTION_MOVE_TO_WAITING_AREA
    } else if g.storage != Held::None {
        ACTION_MOVE_TO_STORAGE
    } else {
        ACTION_FIND_NEW_RESOURCE
    }
}

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

fn id_or(unit: Held, none: u32, host: &mut dyn GatherHost, sim_world: &crate::World) -> u32 {
    match unit {
        Held::Object(u) => host.unit_id(u, sim_world),
        _ => none,
    }
}

/// The checksum after the base goal's: the waiting area's and destination's bits, the ids, the flags.
pub fn checksum(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) -> i64 {
    checksum_of(state(host, goal, sim_world), |held| id_or(held, 0, host, sim_world))
}

pub(super) fn checksum_of(g: Gather, mut id: impl FnMut(Held) -> u32) -> i64 {
    let mut sum = 0i32;
    for v in g.waiting_area.iter().chain(g.destination.iter()) {
        sum = sum.wrapping_add(bits(*v));
    }
    sum = sum.wrapping_add(id(g.resource) as i32);
    sum = sum.wrapping_add(id(g.storage) as i32);
    sum = sum.wrapping_add(i32::from(g.waiting)).wrapping_add(i32::from(g.gathering));
    i64::from(sum)
}

/// The out-of-synch dump.
pub fn dump(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) {
    let g = state(host, goal, sim_world);
    let p = "OUT OF SYNCH DUMP:  EEUGGather - ";
    for (name, point) in [("Waiting Area", g.waiting_area), ("Actual Destination", g.destination)] {
        for (axis, v) in ["X", "Y", "Z"].iter().zip(point) {
            host.append(&format!("{p}{name} {axis}: {:6.6}\n", f64::from(v)));
        }
    }
    let r = id_or(g.resource, u32::MAX, host, sim_world);
    host.append(&format!("{p}Resource Target ID: #{}\n", hex8(r)));
    let s = id_or(g.storage, u32::MAX, host, sim_world);
    host.append(&format!("{p}Storage Target ID: #{}\n", hex8(s)));
    host.append(&format!("{p}Gathering Flag {}\n", i32::from(g.gathering)));
    host.append(&format!("{p}Waiting Flag {}\n", i32::from(g.waiting)));
}

/// `GetDebugLine`: "gather" or "dropoff", the resource's id and tile (its type and amount when gathering).
pub fn debug_line(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) {
    let g = state(host, goal, sim_world);
    host.append(if g.gathering { "gather" } else { "dropoff" });
    if let Held::Object(r) = g.resource {
        let id = host.unit_id(r, sim_world) & 0xff_ffff;
        let u = host.build_unit(Some(r), sim_world);
        if g.gathering {
            host.append(&format!(
                "(uid {id}, at {},{}, type {}, amount {})",
                u.tile_x, u.tile_y, u.resource_type, u.resource_amount
            ));
        } else {
            host.append(&format!("(uid {id}, at {},{})", u.tile_x, u.tile_y));
        }
    }
    host.append(":");
}

/// `GetDebugText`: "Gathering" or "Dropping Off", the resource's name and tile (its type and amount when gathering).
pub fn debug_text(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) {
    let g = state(host, goal, sim_world);
    host.append(if g.gathering { "Gathering\n" } else { "Dropping Off\n" });
    if let Held::Object(r) = g.resource {
        let u = host.build_unit(Some(r), sim_world);
        host.append("Unit: ");
        host.append_class_name(r, sim_world);
        if g.gathering {
            host.append(&format!(
                " at ({},{})\nType:{}\nAmount:{}\n",
                u.tile_x, u.tile_y, u.resource_type, u.resource_amount
            ));
        } else {
            host.append(&format!(" at ({},{})\n", u.tile_x, u.tile_y));
        }
    }
}

fn save_point(p: [f32; 3], host: &mut dyn GatherHost) -> i32 {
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

fn load_point(p: &mut [f32; 3], host: &mut dyn GatherHost) -> i32 {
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

/// `Save`'s part after the base goal's: the resource's and storage's ids (-1 out of the world before 0.272), the
/// gathering flag, the waiting area, the waiting flag, the destination; the first failing status.
pub fn save(goal: GoalId, major: u32, minor: u32, host: &mut dyn GatherHost, sim_world: &crate::World) -> i32 {
    let g = state(host, goal, sim_world);
    let ghosts = major > 0 || minor >= VERSION_GHOST_RESOURCES;
    let mut ids = [u32::MAX; 2];
    for (k, unit) in [g.resource, g.storage].into_iter().enumerate() {
        if let Held::Object(u) = unit {
            if host.unit_valid(u, sim_world) || ghosts {
                ids[k] = host.unit_id(u, sim_world);
            }
        }
    }
    let mut result = host.write_u32(ids[0]);
    if result != 0 {
        return result;
    }
    result = host.write_u32(ids[1]);
    if result != 0 {
        return result;
    }
    result = host.write_bool(g.gathering);
    if result != 0 {
        return result;
    }
    result = save_point(g.waiting_area, host);
    if result != 0 {
        return result;
    }
    result = host.write_bool(g.waiting);
    if result == 0 {
        result = save_point(g.destination, host);
    }
    result
}

/// `Load`'s part after the base goal's (the ids resolved by `repair`).
pub fn load(goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, host, sim_world)
}

pub(super) fn load_state(mut g: Gather, goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) -> i32 {
    let mut id = 0u32;
    let mut result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    g.resource = Held::Saved(id);
    put_for(host, goal, g, sim_world);
    result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    g.storage = Held::Saved(id);
    put_for(host, goal, g, sim_world);
    result = host.read_bool(&mut g.gathering);
    if result == 0 {
        result = load_point(&mut g.waiting_area, host);
    }
    if result == 0 {
        result = host.read_bool(&mut g.waiting);
        if result == 0 {
            result = load_point(&mut g.destination, host);
        }
    }
    put_for(host, goal, g, sim_world);
    result
}

/// `RepairPointers`: the resource and the storage from their ids (or their loaded ghosts), referenced; 3 when one is
/// gone (a missing resource leaves the storage cleared).
pub fn repair(goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) -> i32 {
    let g = state(host, goal, sim_world);
    let mut result = 0;
    let id = g.resource.saved_id();
    if id != u32::MAX {
        let r = host.restore_target(goal, SavedTarget::Resource(id), sim_world);
        if let Some(r) = r {
            host.reference(r, sim_world);
        } else {
            result = 3;
        }
    } else {
        Edit::NoResource.apply_for(host, goal, sim_world);
    }
    let id = g.storage.saved_id();
    if result == 0 && id != u32::MAX {
        let s = host.restore_target(goal, SavedTarget::Storage(id), sim_world);
        if let Some(s) = s {
            host.reference(s, sim_world);
        } else {
            result = 3;
        }
    } else {
        Edit::Storage(Held::None).apply_for(host, goal, sim_world);
    }
    result
}

/// `Start`: to the waiting area with a resource, else idle.
fn start(g: Gather, unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    let action = if g.resource.object().is_some() { ACTION_MOVE_TO_WAITING_AREA } else { ACTION_IDLE };
    host.start_action(unit, action, sim_world);
}

/// `Suits`: citizens only
fn suits(unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &crate::World) -> bool {
    let category = host.build_unit(Some(unit), sim_world).category;
    category == CATEGORY_LAND_CITIZEN || category == CATEGORY_NAVAL_CITIZEN
}

/// Only operations whose state is read *before* the first host call may
/// take their snapshot when resolving the kind. Step and serialization,
/// for example, must still read the live state after their callbacks.
pub(super) enum GatherRead {
    Clone,
    Evaluate,
    Fields,
    Work,
    Start,
    StartAction,
    Location,
}

impl GatherRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Evaluate => Self::Evaluate,
            GoalAction::GatherFields => Self::Fields,
            GoalAction::Work => Self::Work,
            GoalAction::Start => Self::Start,
            GoalAction::StartAction => Self::StartAction,
            GoalAction::Location => Self::Location,
            _ => return None,
        })
    }

    pub(super) fn run(
        self,
        g: Gather,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn GatherHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match (self, args.unit()) {
            (Self::Clone, _) => {
                let copy = host.new_goal(GOAL_GATHER, args.copy(), sim_world);
                create(copy, g.resource.object(), g.storage.object(), host, sim_world);
                Edit::CopyMotion(g).apply_for(host, copy, sim_world);
                io.goal = Some(copy);
            }
            (Self::Evaluate, Some(unit)) => return i64::from(evaluate_state(g, unit, args.event(), host, sim_world)),
            (Self::Fields, _) => {
                io.i[0] = UnitHandle::opt_u64(g.storage.object()) as i64;
                io.i[1] = i64::from(g.gathering);
                io.i[2] = i64::from(g.waiting);
                io.f[..3].copy_from_slice(&g.destination);
                return UnitHandle::opt_u64(g.resource.object()) as i64;
            }
            (Self::Work, Some(unit)) => {
                if let Some(r) = g.resource.object() {
                    host.gather_work(unit, Some(r), sim_world);
                }
            }
            (Self::Start, Some(unit)) => start(g, unit, host, sim_world),
            (Self::StartAction, _) => return start_action(g),
            (Self::Evaluate | Self::Work | Self::Start, None) => {}
            (Self::Location, _) => io.f[..3].copy_from_slice(&location(g)),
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
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = GatherRead::for_action(op) {
        return read.run(state(host, goal, sim_world), args, io, host, sim_world);
    }
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::NewGather, _) => {
            let (resource, storage) = args.units();
            create(goal, resource, storage, host, sim_world);
        }
        (GoalAction::GatherNewEmpty, _) => put_for(host, goal, Gather::empty(), sim_world),
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),
        (GoalAction::Destination, Some(unit)) => {
            let mut out = [io.f[0], io.f[1], io.f[2]];
            destination(goal, unit, &mut out, host, sim_world);
            io.f[..3].copy_from_slice(&out);
        }
        (GoalAction::MaxPathAttempts, _) => return 3,
        (GoalAction::Suits, Some(unit)) => return i64::from(suits(unit, host, sim_world)),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::PathTaken, Some(unit)) => host.path_taken(goal, unit, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, major, minor, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, host, sim_world)),
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, _] = args.replace();
            replace_unit(goal, old, new, host, sim_world);
        }
        (GoalAction::GatherSetResource, unit) => set_resource(goal, unit, host, sim_world),
        (GoalAction::GatherSetStorage, unit) => set_storage(goal, unit, host, sim_world),
        (GoalAction::GatherFindSpot, Some(unit)) => return i64::from(find_gather_spot(goal, unit, host, sim_world)),
        // SetOwner, Abandon, AddCreatedUnit: the base's (empty)
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::build::tests::{world, World, B, P, W};
    use crate::units::rust_goal::*;

    fn change(goal: GoalId, f: impl FnOnce(&mut Gather), sim_world: &mut crate::World) {
        let mut g = get(goal, sim_world);
        f(&mut g);
        put(goal, g, sim_world);
    }

    const R: UnitHandle = UnitHandle::fixture(0x300);
    const R2: UnitHandle = UnitHandle::fixture(0x400);
    const S2: UnitHandle = UnitHandle::fixture(0x500);

    #[test]
    fn stopping_reads_the_current_resource_and_resuming_preserves_its_replacement() {
        use crate::units::goal_obj::GoalMutation;
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let gather = Gather { resource: Held::Object(R), waiting: true, ..Gather::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.units_mut().get_mut(key).unwrap().complex.mCurrentPhysicsAction = 6;
        assert_eq!((Stop::ReadResource, goal, UnitHandle::from_u64(unit).unwrap()).prepare_in(&mut world), Some(R));
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 0);
        assert_eq!(state_in(&world, goal), gather);
        let replacement = Gather { resource: Held::Object(R2), ..gather };
        world.goals_mut().set_kind_state(goal, GoalKind::Gather(replacement));
        world.units_mut().get_mut(key).unwrap().complex.mCurrentPhysicsAction = 4;
        (Stop::Resume, goal, UnitHandle::from_u64(unit).unwrap()).prepare_in(&mut world);
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 0);
        assert_eq!(state_in(&world, goal), Gather { waiting: false, gathering: true, ..replacement });
    }

    #[test]
    fn path_activation_uses_the_last_waypoint_on_the_worker() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let gather = Gather { waiting: true, waiting_area: [3., 4., 2.], ..Gather::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.waypoints = Some(Box::<crate::units::waypoints::EeUnitsWaypoints>::default());
        let (key, unit) = world.units_mut().insert(worker, true);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        for (point, reached) in [([3., 4., 0.], true), ([3., 6., 0.], false)] {
            session.0.lock().unwrap().units_mut().get_mut(key).unwrap().waypoints.as_mut().unwrap().add(point, [0.; 3]);
            host.path_taken(goal, UnitHandle::from_u64(unit).unwrap(), &mut session.0.lock().unwrap());
            assert_eq!(session.0.lock().unwrap().goals().get(goal).unwrap().is_active, reached);
        }
    }

    #[test]
    fn reservation_updates_the_original_gather_goal_even_if_the_unit_has_left_its_group() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let gather = Gather { resource: Held::Object(R), ..Gather::empty() };
        world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
        let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        let point = [5.5, 7.5, 1.0];
        Destination::Gather(goal).reserve(
            &mut host,
            UnitHandle::from_u64(unit).unwrap(),
            point,
            &mut session.0.lock().unwrap(),
        );
        assert_eq!(
            host.world_owner().update(|sim_world| state_for(host.world_owner(), goal, sim_world)),
            Gather { destination: point, ..gather }
        );
    }

    #[test]
    fn finishing_after_reentry_resets_the_active_path_and_preserves_the_original_order_links() {
        use crate::units::dop_records::RecordUpdate;
        let mut world = crate::World::new();
        let gather = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let next = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        for id in [gather, next] {
            let g = world.goals_mut().get_mut(id).unwrap();
            g.path_attempts = 5;
            g.state = GoalKind::Gather(Gather {
                resource: Held::Object(R2),
                gathering: true,
                waiting: true,
                ..Gather::empty()
            });
        }
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.mActiveGoal = Some(next);
        let (_, unit) = world.units_mut().insert(u, false);
        ResetPath(Some(gather)).apply(&mut world, UnitHandle::from_u64(unit).unwrap());
        let original = world.goals().get(gather).unwrap();
        assert_eq!(original.path_attempts, 5);
        assert!(matches!(&original.state,GoalKind::Gather(g) if g.resource==Held::Object(R2)&&g.waiting&&!g.gathering));
        let active = world.goals().get(next).unwrap();
        assert_eq!(active.path_attempts, 0);
        assert!(matches!(&active.state,GoalKind::Gather(g) if g.gathering));
        world.goals_mut().remove(gather);
        ResetPath(Some(gather)).apply(&mut world, UnitHandle::from_u64(unit).unwrap());
        assert!(world.goals().get(gather).is_none());
    }

    #[test]
    fn resource_lookup_is_scoped_to_the_goal_arena() {
        let mut world = crate::World::new();
        let id = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let goal = id;
        assert_eq!(resource_of_in(&world, goal), None);
        for (resource, expected) in [(Held::Saved(42), None), (Held::Object(R), Some(R)), (Held::None, None)] {
            let gather = Gather { resource, ..Gather::empty() };
            world.goals_mut().set_kind_state(goal, GoalKind::Gather(gather));
            assert_eq!(resource_of_in(&world, goal), expected);
            assert_eq!(resource_of_in(&crate::World::new(), goal), None);
        }
        world.goals_mut().remove(id);
        assert_eq!(resource_of_in(&world, goal), None);
    }

    fn knob(w: &World, name: &str) -> i64 {
        w.knobs.get(name).copied().unwrap_or(0)
    }

    impl GatherHost for World {
        fn change_link(
            &mut self,
            goal: GoalId,
            link: GatherLink,
            new: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            if let GatherLink::ReplaceStorage(old) = link {
                let s = state(self, goal, sim_world).storage.object();
                let Some(old) = old.filter(|_| s == old) else { return };
                if self.build_unit(new, sim_world).player == self.build_unit(s, sim_world).player {
                    let new = new.expect("the replacement");
                    Edit::Storage(Held::Object(new)).apply_for(self, goal, sim_world);
                    self.reference(new, sim_world);
                } else {
                    Edit::Storage(Held::None).apply_for(self, goal, sim_world);
                }
                self.dereference(old, sim_world);
                return;
            }
            let g = state(self, goal, sim_world);
            let (old, edit) = match link {
                GatherLink::Resource => (g.resource.object(), Edit::Resource(Held::of(new))),
                _ => (g.storage.object(), Edit::Storage(Held::of(new))),
            };
            if let Some(old) = old {
                self.dereference(old, sim_world);
            }
            edit.apply_for(self, goal, sim_world);
            if let Some(new) = new {
                self.reference(new, sim_world);
            }
        }
        fn install_gather(
            &mut self,
            goal: GoalId,
            resource: Option<UnitHandle>,
            storage: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            let mut g = Gather::empty();
            g.resource = Held::of(resource);
            g.storage = Held::of(storage);
            put_for(self, goal, g, sim_world);
            for unit in [resource, storage].into_iter().flatten() {
                self.reference(unit, sim_world);
            }
            if let Some(at) = resource.or(storage) {
                let (x, y) = self.unit_tile(at, sim_world);
                let d = self.tile_location(x, y, sim_world);
                Edit::InitialPoint(d).apply_for(self, goal, sim_world);
            }
        }

        fn farm_tile(&mut self, f: UnitHandle, n: UnitHandle, _sim_world: &crate::World) -> (i32, i32) {
            self.log.push(format!("farm tile {f:x} {n:x}"));
            (7, 8)
        }
        fn resource_spot(
            &mut self,
            _u: UnitHandle,
            r: UnitHandle,
            out: &mut [f32; 3],
            _sim_world: &crate::World,
        ) -> bool {
            if knob(self, "spot") as u64 == r.raw_u64() {
                *out = [1.0, 2.0, 3.0];
                return true;
            }
            false
        }
        fn next_resource(
            &mut self,
            _u: UnitHandle,
            r: Option<UnitHandle>,
            k: i32,
            passed: &[UnitHandle],
            _sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            self.log.push(format!("next resource {r:x} {k} {}", passed.len(), r = UnitHandle::opt_u64(r)));
            UnitHandle::from_u64(knob(self, "next") as u64)
        }
        fn find_storage(&mut self, _u: UnitHandle, n: bool, _sim_world: &mut crate::World) -> Option<UnitHandle> {
            self.log.push(format!("find storage {n}"));
            UnitHandle::from_u64(knob(self, "storage") as u64)
        }
        fn free_tile(&mut self, _u: UnitHandle, s: UnitHandle, out: &mut [f32; 3], _sim_world: &crate::World) -> bool {
            if knob(self, "free") as u64 == s.raw_u64() {
                *out = [4.0, 5.0, 6.0];
                return true;
            }
            false
        }
        fn tile_height(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> f32 {
            2.5
        }
        fn at_resource_spot(&mut self, _u: UnitHandle, _r: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
            true
        }
        fn next_farm(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("next farm {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
        }
        fn storage_search(
            &mut self,
            _u: UnitHandle,
            _command: u32,
            _sim_world: &mut crate::World,
        ) -> Option<Option<UnitHandle>> {
            match knob(self, "search") {
                -1 => None,
                s => Some(UnitHandle::from_u64(s as u64)),
            }
        }
        fn gather_spot(
            &mut self,
            _u: UnitHandle,
            _r: Option<UnitHandle>,
            _sim_world: &crate::World,
        ) -> Option<[f32; 3]> {
            (knob(self, "gather spot") != 0).then_some([30.5, 40.5, 1.0])
        }
        fn begin_gathering(&mut self, u: UnitHandle, r: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("begin {u:x} {r:x}"));
        }
        fn deposit_load(&mut self, u: UnitHandle, s: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("deposit load {u:x} {s:x}", s = UnitHandle::opt_u64(s)));
        }
        fn next_tree(
            &mut self,
            _u: UnitHandle,
            _r: Option<UnitHandle>,
            _sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            UnitHandle::from_u64(knob(self, "tree") as u64)
        }
        fn build_farms(&mut self, u: UnitHandle, g: GoalId, sim_world: &mut crate::World) {
            self.log.push(format!("build farms {u:x}"));
            // the C++ sets the storage through the goal's accessor
            set_storage(g, Some(S2), self, sim_world);
        }
        fn hunt(&mut self, unit: UnitHandle, (goal, r): (GoalId, UnitHandle), sim_world: &mut crate::World) -> bool {
            crate::units::rust_goal::GoalHost::set_physics_action(self, unit, 0);
            let a = self.goal_arg(goal, sim_world);
            self.log.push(format!("hunt {r:x} {a}"));
            knob(self, "hunt") != 0
        }
        fn set_gathered(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("gathered {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
        }
        fn gather_room(
            &mut self,
            u: UnitHandle,
            _r: Option<UnitHandle>,
            arrival: Option<Arrival>,
            sim_world: &mut crate::World,
        ) -> bool {
            if arrival.is_some() {
                self.set_gathered(u, None, sim_world);
            }
            let room = knob(self, "room") != 0;
            let Some(arrival) = arrival else { return room };
            if room && arrival.near(self.unit(u).location, get(arrival.goal, sim_world).waiting_area) {
                return true;
            }
            Edit::Wait.apply(arrival.goal, sim_world);
            false
        }
        fn path_taken(&mut self, goal: GoalId, _unit: UnitHandle, sim_world: &mut crate::World) {
            let active = match get(goal, sim_world).path_end([30.5, 40.5, 0.0], |_| false) {
                PathEnd::Active(flag) => flag,
                PathEnd::Resource(_) => true,
            };
            self.log.push(format!("active {active}"));
        }
        fn restore_target(
            &mut self,
            goal: GoalId,
            target: SavedTarget,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            let (id, c) = target.request();
            let live = self.find_unit(id, c);
            let handle = if live.is_some() {
                live
            } else if id == 0x0100_0004 && !c {
                Some(R2)
            } else {
                None
            };
            target.link(handle).apply_for(self, goal, sim_world);
            handle
        }
        fn at_resource(&mut self, _u: UnitHandle, _r: UnitHandle, _sim_world: &mut crate::World) -> bool {
            true
        }
        fn at_storage(&mut self, _u: UnitHandle, _s: UnitHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn line_to_unit_blocked(&mut self, _u: UnitHandle, t: UnitHandle, _sim_world: &crate::World) -> bool {
            t == B
        }
        fn accessible(&mut self, _u: UnitHandle, _r: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
            true
        }
        fn path_length(&mut self, _u: UnitHandle, t: (i32, i32), _sim_world: &mut crate::World) -> f32 {
            if t == (5, 6) {
                10000.0
            } else {
                3.0
            }
        }
        fn gather_work(&mut self, u: UnitHandle, r: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("work {u:x} {r:x}", r = UnitHandle::opt_u64(r)));
        }
        fn naval_search(
            &mut self,
            _u: UnitHandle,
            _goal: GoalId,
            _sim_world: &mut crate::World,
        ) -> (i64, Option<UnitHandle>) {
            (knob(self, "naval"), Some(R2))
        }
        fn reset_active_path(&mut self, u: UnitHandle, finished: Option<GoalId>, sim_world: &mut crate::World) {
            self.log.push(format!("reset path {u:x}"));
            if let Some(goal) = finished {
                Edit::Finish.apply(goal, sim_world);
            }
        }
    }

    /// The house B as the storage, a stone mine R at (5, 6) of size 2 with 40 left.
    fn gather_world() -> World {
        let mut w = world();
        *w.unit(R) = EeUnitsBuildUnit {
            complex: Some(R),
            tile_size: 2,
            category: 3,
            tile_x: 5,
            tile_y: 6,
            resource_type: 4,
            resource_amount: 40,
            valid: true,
            ..Default::default()
        };
        *w.unit(R2) =
            EeUnitsBuildUnit { complex: Some(R2), tile_x: 9, tile_y: 9, resource_type: 3, ..Default::default() };
        *w.unit(S2) = EeUnitsBuildUnit { complex: Some(S2), player: Some(P), ..Default::default() };
        w
    }

    fn goal(w: &mut World, sim_world: &mut crate::World) -> GoalId {
        let g = w.fresh_goal();
        create(g, Some(R), Some(B), w, sim_world);
        g
    }

    #[test]
    fn last_resource_release_keeps_old_link_until_resume() {
        use crate::units::goal_obj::GoalMutation;
        let mut w = crate::World::new();
        let goal = w.goals_mut().alloc(GOAL_GATHER, false, 0);
        let (_, old) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let (key, next) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let before = w.units().holders(key).unwrap();
        Edit::Resource(Held::of(UnitHandle::from_u64(old))).apply_in(w.goals_mut(), goal);
        let change = ChangeLink { goal, link: GatherLink::Resource, unit: UnitHandle::from_u64(next), resumed: false };
        assert_eq!(change.prepare_in(&mut w).unwrap().unit, crate::ids::UnitHandle::from_u64(old));
        assert_eq!(state_in(&w, goal).handles(), (UnitHandle::from_u64(old), None));
        assert_eq!(w.units().holders(key), Some(before));
        Edit::Wait.apply_in(w.goals_mut(), goal);
        assert!(ChangeLink { resumed: true, ..change }.prepare_in(&mut w).is_none());
        assert_eq!(state_in(&w, goal).handles(), (UnitHandle::from_u64(next), None));
        assert!(state_in(&w, goal).waiting);
        assert_eq!(w.units().holders(key), Some(before + 1));
    }

    #[test]
    fn initial_gather_retains_both_roles_and_uses_the_active_tile() {
        use crate::units::goal_obj::GoalMutation;
        let mut w = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.terrain.create_flat_mesh(8, 8);
        map.rts.mSize = 16;
        map.reserve_tiles(1);
        map.reset_grid(16 * 16);
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(8, 8, Some(slot));
        w.install_map(map);
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mTileX = 8;
        u.rts.mTileY = 8;
        let (key, unit) = w.units_mut().insert(u, false);
        let before = w.units().holders(key).unwrap();
        for (resource, inc) in [(0, 1), (unit, 3)] {
            let goal = w.goals_mut().alloc(GOAL_GATHER, false, 0);
            NewGather { goal, resource: UnitHandle::from_u64(resource), storage: UnitHandle::from_u64(unit) }
                .prepare_in(&mut w);
            let Some(GoalKind::Gather(g)) = w.goals().kind_state(goal) else { panic!("missing gather") };
            assert_eq!(g.handles(), (UnitHandle::from_u64(resource), UnitHandle::from_u64(unit)));
            assert_eq!(g.destination, [8.5, 8.5, 0.]);
            assert_eq!(g.waiting_area, g.destination);
            assert_eq!(w.units().holders(key), Some(before + inc));
        }
    }

    #[test]
    fn creation_copy_texts_and_checksum() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        let s = get(g, sim_world);
        assert_eq!((s.resource, s.storage), (Held::Object(R), Held::Object(B)));
        assert_eq!((s.destination, s.waiting_area), ([5.0, 6.0, 0.0], [5.0, 6.0, 0.0]));
        assert_eq!((w.refs[&R], w.refs[&B]), (1, 1));
        change(g, |s| s.gathering = true, sim_world);
        let mut io = EeUnitsGoalIo::default();
        body(GoalAction::Clone, g, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
        let copy = io.goal.unwrap();
        assert_eq!(get(copy, sim_world), get(g, sim_world));
        assert_eq!(w.refs[&R], 2);
        debug_line(g, &mut w, sim_world);
        assert_eq!(w.text, "gather(uid 3, at 5,6, type 4, amount 40):");
        w.text.clear();
        debug_text(g, &mut w, sim_world);
        assert_eq!(w.text, "Gathering\nUnit: House at (5,6)\nType:4\nAmount:40\n");
        w.text.clear();
        dump(g, &mut w, sim_world);
        assert!(w.text.starts_with("OUT OF SYNCH DUMP:  EEUGGather - Waiting Area X: 5.000000\n"));
        assert!(w.text.contains("Resource Target ID: #01000003\n"));
        assert!(w.text.contains("Storage Target ID: #01000001\n"));
        let expected = (5.0f32.to_bits() as i32)
            .wrapping_mul(2)
            .wrapping_add((6.0f32.to_bits() as i32).wrapping_mul(2))
            .wrapping_add(0x0100_0003 + 0x0100_0001 + 1);
        assert_eq!(checksum(g, &mut w, sim_world), i64::from(expected));
        assert_eq!(start_action(get(g, sim_world)), ACTION_MOVE_TO_WAITING_AREA);
        destroy(copy, &mut w, sim_world);
        destroy(g, &mut w, sim_world);
        assert_eq!((w.refs[&R], w.refs[&B]), (0, 0));
    }

    #[test]
    fn live_gather_field_edits_preserve_previous_updates() {
        let sim_world = &mut crate::World::new();
        let goal = crate::units::goal_obj::goal_new(GOAL_GATHER, false, sim_world);
        Edit::Resource(Held::Object(R)).apply(goal, sim_world);
        Edit::Storage(Held::Object(B)).apply(goal, sim_world);
        assert_eq!(gather_units(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world), (Some(R), Some(B)));
        put(goal, Gather::empty(), sim_world);
        assert_eq!(gather_units(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world), (None, None));
        crate::units::goal_obj::dealloc(goal, sim_world);
    }

    #[test]
    fn path_end_checks_only_the_current_destination() {
        let mut g = Gather {
            waiting: true,
            waiting_area: [1., 1., 5.],
            gathering: true,
            resource: Held::Object(R),
            storage: Held::Object(B),
            ..Gather::empty()
        };
        assert!(matches!(g.path_end([1., 1., 0.], |_| unreachable!()), PathEnd::Active(true)));
        assert!(matches!(g.path_end([1., 1., 4.], |_| unreachable!()), PathEnd::Active(false)));
        g.waiting = false;
        assert!(matches!(g.path_end([1.; 3], |_| unreachable!()), PathEnd::Resource(R)));
        g.resource = Held::None;
        assert!(matches!(g.path_end([1.; 3], |_| unreachable!()), PathEnd::Active(false)));
        g.gathering = false;
        assert!(matches!(g.path_end([1.; 3], |storage| storage == B), PathEnd::Active(true)));
    }

    #[test]
    fn early_gather_reads_preserve_fields_and_exclude_callback_first_operations() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        let mut io = EeUnitsGoalIo::default();
        assert_eq!(body(GoalAction::GatherFields, g, GoalArgs::None, &mut io, &mut w, sim_world), R.raw_u64() as i64);
        assert_eq!(&io.i[..3], &[B.raw_u64() as i64, 0, 0]);
        assert_eq!(&io.f[..3], &get(g, sim_world).destination);
        assert_eq!(
            body(GoalAction::Evaluate, g, GoalArgs::Event(Some(W), TRIGGER_STORAGE_FOUND), &mut io, &mut w, sim_world),
            1
        );
        for action in [GoalAction::Step, GoalAction::PathTaken, GoalAction::Load, GoalAction::Save] {
            assert!(GatherRead::for_action(action).is_none());
        }
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn steps() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        w.commands.insert(W, ACTION_FIND_STORAGE);
        w.knobs.insert("search", -1);
        step(g, W, &mut w, sim_world);
        assert_eq!(get(g, sim_world).storage, Held::Object(B));
        w.knobs.insert("search", S2.raw_u64() as i64);
        step(g, W, &mut w, sim_world);
        assert_eq!(get(g, sim_world).storage, Held::Object(S2));
        assert_eq!((w.refs[&B], w.refs[&S2]), (0, 1));
        w.commands.insert(W, ACTION_FIND_NEW_RESOURCE);
        w.knobs.insert("next", R2.raw_u64() as i64);
        step(g, W, &mut w, sim_world);
        assert_eq!(get(g, sim_world).resource, Held::Object(R2));
        assert_eq!(w.log.last().unwrap(), "next resource 300 4 0");
        w.log.clear();
        w.commands.insert(W, ACTION_MOVE_TO_STORAGE);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["physics 200 0", "build farms 200"]);
        w.commands.insert(W, ACTION_MOVE_TO_RESOURCE);
        w.knobs.insert("tree", R.raw_u64() as i64);
        step(g, W, &mut w, sim_world);
        let s = get(g, sim_world);
        assert_eq!((s.resource, s.gathering, s.waiting), (Held::Object(R), true, false));
        w.log.clear();
        w.commands.insert(W, ACTION_WAIT_FOR_OPEN_POSITION);
        w.knobs.insert("naval", 3);
        step(g, W, &mut w, sim_world);
        assert!(!get(g, sim_world).gathering);
        w.knobs.insert("naval", 0);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["start 200 5000"]);
        w.log.clear();
        w.commands.insert(W, ACTION_NOTIFY_WAITING_CITIZEN);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["gathered 200 0", "reset path 200"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn approaching_a_farm_rechecks_the_waiting_area_after_release() {
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(3);
        let mut fields = crate::world::UnitClass::new();
        fields.fields.mUnitType = UNIT_TYPE_FARM as u32;
        world.unit_classes_mut().insert(class, fields);
        let mut farm = Box::new(crate::world::Unit::new(false));
        farm.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        farm.unit.mUnitClass = Some(class);
        let (_, r) = world.units_mut().insert(farm, false);
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (_, unit) = world.units_mut().insert(worker, true);
        let goal = world.goals_mut().alloc(GOAL_GATHER, false, 0);
        let arrival = Arrival { goal, center: [12., 0.] };
        Edit::WaitingArea([30., 0., 0.]).apply_in(world.goals_mut(), goal);
        crate::units::step::UnitStep::for_tick(&mut world, unit).acquire_resource(crate::ids::UnitHandle::from_u64(r));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &owner);
        // A trigger sees this worker using the only slot. Arrival drops its
        // own claim before checking the same farm.
        assert!(!host.gather_room(
            UnitHandle::from_u64(unit).unwrap(),
            UnitHandle::from_u64(r),
            None,
            &mut owner.0.lock().unwrap()
        ));
        assert!(host.gather_room(
            UnitHandle::from_u64(unit).unwrap(),
            UnitHandle::from_u64(r),
            Some(arrival),
            &mut owner.0.lock().unwrap()
        ));
        let mut world = owner.0.into_inner().unwrap();
        assert_eq!(world.units_mut().resource_users(r), 0);
        assert!(world.units().get_by_handle(unit).unwrap().complex.mGatheredResource.is_none());
        Edit::WaitingArea([15., 0., 0.]).apply_in(world.goals_mut(), goal);
        assert!(!arrival.approach(&mut world, UnitHandle::from_u64(unit).unwrap(), UnitHandle::from_u64(r)));
        assert!(state_in(&world, goal).waiting);
    }

    #[test]
    fn arriving_at_the_resource() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        w.commands.insert(W, ACTION_MOVE_TO_WAITING_AREA);
        // no gather spot: idle
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["physics 200 0", "start 200 5000"]);
        w.log.clear();
        // a spot and room; the gatherer at (9.5, 20.5) is 14 tiles off the mine's centre (6, 7), nearer than the spot
        w.knobs.insert("gather spot", 1);
        w.knobs.insert("room", 1);
        step(g, W, &mut w, sim_world);
        assert_eq!(get(g, sim_world).waiting_area, [30.5, 40.5, 1.0]);
        assert_eq!(w.log, ["physics 200 0", "gathered 200 0", "start 200 8008"]);
        w.log.clear();
        // no room: it waits
        w.knobs.insert("room", 0);
        step(g, W, &mut w, sim_world);
        assert!(get(g, sim_world).waiting && !get(g, sim_world).gathering);
        assert_eq!(location(get(g, sim_world)), [5.0, 6.0, 0.0]);
        // an animal is hunted
        w.log.clear();
        w.unit(R).family = FAMILY_ANIMAL;
        w.knobs.insert("hunt", 1);
        step(g, W, &mut w, sim_world);
        assert_eq!(w.log, ["physics 200 0", "hunt 300 true"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn destinations() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        // dropping off: the free tile by the storage
        w.knobs.insert("free", B.raw_u64() as i64);
        let mut out = [0.0; 3];
        destination(g, W, &mut out, &mut w, sim_world);
        assert_eq!(out, [4.0, 5.0, 6.0]);
        assert_eq!(get(g, sim_world).destination, out);
        // gathering wood with no spot: the next resource, which has one
        change(g, |s| s.gathering = true, sim_world);
        w.unit(R).resource_type = RESOURCE_WOOD;
        w.knobs.insert("next", R2.raw_u64() as i64);
        w.knobs.insert("spot", R2.raw_u64() as i64);
        destination(g, W, &mut out, &mut w, sim_world);
        assert_eq!(out, [1.0, 2.0, 3.0]);
        assert_eq!(get(g, sim_world).resource, Held::Object(R2));
        // a farm: the tile nearest the gatherer
        w.unit(R2).unit_type = UNIT_TYPE_FARM;
        destination(g, W, &mut out, &mut w, sim_world);
        assert_eq!(out, [7.5, 8.5, 3.0]);
        assert!(w.log.contains(&"farm tile 400 200".to_string()));
        // nothing: the gatherer's tile at its height
        change(
            g,
            |s| {
                s.gathering = false;
                s.storage = Held::None;
            },
            sim_world,
        );
        destination(g, W, &mut out, &mut w, sim_world);
        assert_eq!(out, [9.0, 20.0, 2.5]);
        change(g, |s| s.storage = Held::Object(B), sim_world);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn triggers_and_the_path() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        assert!(evaluate(g, W, TRIGGER_BLOCKED_BY_WALL, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_RESOURCE_CAPACITY_EMPTY, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_RESOURCE_CAPACITY_FILLED, &mut w, sim_world));
        assert!(!evaluate(g, W, TRIGGER_RESOURCE_DEPLETED, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_RESOURCE_IN_RANGE, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_STORAGE_FOUND, &mut w, sim_world));
        assert!(!evaluate(g, W, TRIGGER_STORAGE_DESTROYED, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_GOAL_IS_STORAGE, &mut w, sim_world));
        assert!(!evaluate(g, W, TRIGGER_CANNOT_PATH_TO_TARGET, &mut w, sim_world));
        change(g, |s| s.gathering = true, sim_world);
        assert!(evaluate(g, W, TRIGGER_CANNOT_PATH_TO_TARGET, &mut w, sim_world));
        assert!(evaluate(g, W, TRIGGER_UNIT_FACING_NOT_REQUIRED, &mut w, sim_world));
        w.path_taken(g, W, sim_world);
        change(
            g,
            |s| {
                s.gathering = false;
                s.waiting = true;
                s.waiting_area = [30.5, 40.5, 2.0];
            },
            sim_world,
        );
        w.path_taken(g, W, sim_world);
        change(g, |s| s.waiting = false, sim_world);
        w.path_taken(g, W, sim_world);
        assert_eq!(w.log, ["active true", "active true", "active false"]);
        // the storage taken over by another player: dropped
        replace_unit(g, Some(B), Some(S2), &mut w, sim_world);
        assert_eq!(get(g, sim_world).storage, Held::Object(S2));
        w.unit(R2).player = Some(crate::ids::PlayerHandle::fixture(0x51));
        replace_unit(g, Some(S2), Some(R2), &mut w, sim_world);
        assert_eq!(get(g, sim_world).storage, Held::None);
        assert_eq!((w.refs[&B], w.refs[&S2]), (0, 0));
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn save_load_and_repair() {
        let sim_world = &mut crate::World::new();
        let mut w = gather_world();
        let g = goal(&mut w, sim_world);
        assert_eq!(save(g, 0, 272, &mut w, sim_world), 0);
        assert_eq!(w.file, ["u1000003", "u1000001", "b0", "f5", "f6", "f0", "b0", "f5", "f6", "f0"]);
        destroy(g, &mut w, sim_world);
        // the resource gone from the world: its loaded ghost; the storage found
        let l = w.fresh_goal();
        put(l, Gather::empty(), sim_world);
        let f = |v: f32| i64::from(v.to_bits());
        w.reads = vec![0x0100_0004, 0x0100_0001, 1, f(1.0), f(2.0), f(3.0), 0, f(4.0), f(5.0), f(6.0)];
        assert_eq!(load(l, &mut w, sim_world), 0);
        assert_eq!(repair(l, &mut w, sim_world), 0);
        let s = get(l, sim_world);
        assert_eq!((s.resource, s.storage, s.gathering), (Held::Object(R2), Held::Object(B), true));
        assert_eq!((s.waiting_area, s.destination), ([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]));
        destroy(l, &mut w, sim_world);
        // no resource saved: the flags cleared, the storage kept
        let l = w.fresh_goal();
        put(l, Gather::empty(), sim_world);
        w.reads = vec![i64::from(u32::MAX), 0x0100_0001, 1, 0, 0, 0, 1, 0, 0, 0];
        assert_eq!(load(l, &mut w, sim_world), 0);
        assert_eq!(repair(l, &mut w, sim_world), 0);
        let s = get(l, sim_world);
        assert_eq!((s.resource, s.storage, s.gathering, s.waiting), (Held::None, Held::Object(B), false, false));
        destroy(l, &mut w, sim_world);
        assert_eq!(w.refs[&B], 0);
    }

    #[test]
    fn a_farmer_knows_its_farm_in_range_once_it_has_turned_to_it() {
        use crate::world::{Map, Unit, UnitClass};
        let mut world = crate::World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 12;
        map.reserve_tiles(1);
        map.reset_grid(144);
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(6, 6, Some(slot));
        let class = crate::ids::ClassId::new(1);
        let mut farm_class = UnitClass::new();
        farm_class.fields.mUnitType = UNIT_TYPE_FARM as _;
        world.unit_classes_mut().insert(class, farm_class);
        let [(worker, _), (farm, handle)] = [None, Some(class)].map(|class| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            [unit.rts.mTileX, unit.rts.mTileY] = [6, 6];
            unit.rts.mIsValid = true;
            unit.unit.mUnitClass = class;
            world.units_mut().insert(unit, true)
        });
        let m = &mut world.units_mut().get_mut(worker).unwrap().physical_model.location.m;
        [m[0][3], m[1][3]] = [6.25, 6.75];
        let resource = UnitHandle::from_u64(handle).unwrap();
        map.tile_mut(6, 6).unwrap().add_unit_raw(resource);
        world.install_map(map);
        world.set_standalone_rate(1, 1.);
        let gather = Gather { resource: Held::Object(resource), ..Gather::empty() };
        let known = |world: &crate::World, gather: Gather| {
            gather.known_answer(world, world.units().get(worker).unwrap(), TRIGGER_RESOURCE_IN_RANGE)
        };
        assert_eq!(known(&world, gather), None, "it has yet to turn");
        world.units_mut().get_mut(worker).unwrap().turn([0.25, -0.25]);
        assert_eq!(known(&world, gather), Some(true));
        world.units_mut().get_mut(worker).unwrap().rts.mTileX = 5;
        assert_eq!(known(&world, gather), Some(false), "off the farm");
        world.units_mut().get_mut(worker).unwrap().rts.mTileX = 6;
        world.units_mut().get_mut(farm).unwrap().rts.mIsValid = false;
        assert_eq!(known(&world, gather), Some(false), "the farm is gone");
        assert_eq!(known(&world, Gather::empty()), Some(false));
    }
}
