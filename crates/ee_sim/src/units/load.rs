//! The load goals whole in Rust (RUST_PLAN R5b.4, the eighteenth round): `EEUGLoadContainer` and its two classes,
//! `EEUGLoadTransport` (`kGoalLoadTransport`: units boarding a transport) and `EEUGLoadGarrison`
//! (`kGoalLoadGarrison`: units garrisoning a building, which may then upgrade). Their state (the container, the
//! units to load, the ids between `Load` and `RepairPointers`, the destination, the two rendezvous tiles, the
//! squared loading distance; the garrison's upgrade, cost and valid flag) and every body (the constructors' tile
//! and distance work, `GetDestination`, `Step`, the triggers, `LoadUnit`, `ReplaceUnit`, `Abandon`, the copies, the
//! checksum, the texts, `Save`, `Load`, `RepairPointers`) by the goal's object. The C++ classes are gone: a load
//! goal is an `EEUGRust` of either kind (ee/EEUGRust.h) over the Rust goals' host (rust_goal.rs); the transport
//! classes' tile searches and tests, the garrison and cargo calls, the deposit, the upgrade's replacement, the tech
//! tree's upgrade lookup and the sounds stay C++ host operations.
//!
//! Determinism (RUST_PLAN 2.1): the distances are the original's `f32` expressions (`DistanceSquaredTo`: y
//! difference first, then `dx * dx + dy * dy`; `DistanceSquaredToTile`: x part first, the tile converted to `float`);
//! the transport's loading distance is `UMCeil(UMSquare((float)((double)range + (double)half_sphere)))`, `UMCeil` and
//! `UMFloor` over `lrintf`; the waiting animation's draw is the physics generator's, made where the original made it.

use crate::ids::{GoalId, UnitHandle};
use crate::units::goal_obj::GoalOrder;
use crate::units::physics::lrintf;
use crate::units::rust_goal::GoalHost;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, Held, TRIGGER_UNIT_FACING_NOT_REQUIRED};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use crate::units::rust_goal::{GoalEffect, GoalUpdate};
use crate::world::goal::GoalKind;
use std::sync::Arc;

/// `kGoalLoadTransport`, `kGoalLoadGarrison`
pub(crate) const GOAL_LOAD_TRANSPORT: u8 = 7;
pub(crate) const GOAL_LOAD_GARRISON: u8 = 12;

const ACTION_IDLE: i64 = 5000;
const ACTION_REACQUIRE_GOAL: i64 = 5001;
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
const ACTION_LOAD_INTO_CONTAINER: i64 = 12000;
const ACTION_BUMP_EXTRA_LOADABLE_UNITS: i64 = 12006;
const ACTION_GARRISON_UPGRADE: i64 = 12007;
const ACTION_WAIT_FOR_PASSENGERS: i64 = 12010;
const ACTION_WAIT_FOR_TRANSPORT: i64 = 12011;
const ACTION_CANNOT_REACH_CONTAINER: i64 = 12012;

const TRIGGER_NO_MORE_WAYPOINTS: i64 = 9006;
const TRIGGER_COMPLETED_UNIT_FACING: i64 = 9015;
const TRIGGER_GOAL_IS_LOAD_CONTAINER: i64 = 12000;
const TRIGGER_CONTAINER_IN_RANGE: i64 = 12002;
const TRIGGER_CONTAINER_IS_FULL: i64 = 12003;
const TRIGGER_CONTAINER_IS_DEAD: i64 = 12004;
const TRIGGER_CONTAINER_IS_IDLE: i64 = 12005;
const TRIGGER_NO_MORE_LOADABLE_UNITS_TO_PICK_UP: i64 = 12006;
const TRIGGER_EXTRA_LOADABLE_UNITS_BUMPED: i64 = 12008;
const TRIGGER_GARRISON_COST_MET: i64 = 12009;
const TRIGGER_GOAL_IS_LOAD_GARRISON: i64 = 12010;
const TRIGGER_HAVE_REACHED_RENDEZVOUS_POINT: i64 = 12011;
const TRIGGER_HAVE_NOT_REACHED_RENDEZVOUS_POINT: i64 = 12012;
const TRIGGER_MORE_LOADABLE_UNITS_TO_PICK_UP: i64 = 12013;
const TRIGGER_CONTAINER_HAS_LOST_GOAL: i64 = 12015;
const TRIGGER_CONTAINER_HAS_NO_MORE_WAYPOINTS: i64 = 12016;
/// the event 0x2ee7 (no registered name): the garrison's "building alive, unit dead", the transport's "transport
/// alive and carrying the unit"
const EVENT_CARRIED: i64 = 0x2ee7;

const UNIT_TYPE_CAPITOL: i64 = ee_data::known::unit::B_CAPITOL as i64;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = ee_data::known::unit::B_GRANARY_IMPROVED as i64;
/// `kSoundGarrison`, `kSoundTransportLoad`
const SOUND_GARRISON: i64 = 0x86;
const SOUND_TRANSPORT_LOAD: i64 = 0x183;
/// `LoadCargo`'s refusal
const CARGO_REFUSED: i64 = 7;
/// the save version before which one point stood for both rendezvous tiles (0.221)
const VERSION_TWO_TILES: u32 = 0xdd;
/// `EEUnitClassCast<EEUCTransport>` (rust_goal's transport kind bit)
const TRANSPORT_CLASS: i64 = 1;

type Tile = (i32, i32);

/// One load goal's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub(super) kind: u8,
    pub(super) container: Held,
    /// the units to load (each referenced once)
    pub(super) units: Vec<UnitHandle>,
    /// their saved ids, from `Load` to `RepairPointers`
    pub(super) unit_ids: Vec<u32>,
    pub(super) destination: [f32; 3],
    pub(super) container_tile: Tile,
    pub(super) unit_tile: Tile,
    pub(super) distance: f32,
    /// the garrison's
    pub(super) upgrade: i32,
    pub(super) cost: i32,
    pub(super) valid: bool,
}

impl Load {
    pub(super) fn empty(kind: u8) -> Load {
        Load {
            kind,
            container: Held::None,
            units: Vec::new(),
            unit_ids: Vec::new(),
            destination: [0.0; 3],
            container_tile: (0, 0),
            unit_tile: (0, 0),
            distance: 0.0,
            upgrade: 0,
            cost: 0,
            valid: false,
        }
    }
    pub(super) fn container(&self) -> Option<UnitHandle> {
        self.container.object()
    }
    pub(super) fn unit_tile(&self) -> [i32; 2] {
        self.unit_tile.into()
    }
    fn boarding_line(
        &self,
        unit: UnitHandle,
        mut sample: impl FnMut(UnitHandle) -> Option<([f32; 3], Tile)>,
    ) -> Option<(Tile, Tile)> {
        let Held::Object(container) = self.container else { return None };
        if !self.units.contains(&unit) {
            return None;
        }
        let (cl, to) = sample(container)?;
        let (ul, from) = sample(unit)?;
        if distance_squared(cl, ul) > self.distance {
            return None;
        }
        Some((from, to))
    }

    fn boarding_line_in(&self, world: &crate::World, unit: UnitHandle) -> Option<(Tile, Tile)> {
        self.boarding_line(unit, |handle| {
            let view = crate::world::UnitView::from_world_handle(world, handle)?;
            let rts = view.rts_fields();
            Some((view.location_in(world), (rts.mTileX, rts.mTileY)))
        })
    }

    fn garrison(&self) -> bool {
        self.kind == GOAL_LOAD_GARRISON
    }
}

/// A manifest is immutable for the lifetime of an operation. Reentrant
/// edits publish a new manifest before issuing any reference callbacks.
pub(crate) fn passengers_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> &[UnitHandle] {
    let Some(record) = world.goals().get(goal) else { return &[] };
    match (record.kind, &record.state) {
        (GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON, crate::world::GoalKind::Load(load)) => &load.units,
        _ => &[],
    }
}

fn state_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<Arc<Load>> {
    match GoalOrder::read_in(world.goals(), goal).body {
        crate::units::rust_goal::BodySnapshot::Load(state) => Some(state),
        _ => None,
    }
}

fn state_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &crate::World,
) -> Option<Arc<Load>> {
    match GoalOrder::read_for(owner, goal, sim_world).body {
        crate::units::rust_goal::BodySnapshot::Load(state) => Some(state),
        _ => None,
    }
}

fn state(host: &dyn LoadHost, goal: GoalId, sim_world: &crate::World) -> Option<Arc<Load>> {
    state_for(host.world_owner(), goal, sim_world)
}

#[cfg(test)]
fn get(goal: GoalId, sim_world: &crate::World) -> Option<Arc<Load>> {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world)
}

/// Read validity and the rendezvous tile from the same manifest.
pub(super) fn order_fields(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &crate::World,
) -> (bool, i32, i32) {
    state_for(owner, goal, sim_world).map_or((false, 0, 0), |load| (load.valid, load.unit_tile.0, load.unit_tile.1))
}

pub(crate) fn load_unit_tile(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &crate::World,
) -> [i32; 2] {
    state_for(owner, goal, sim_world).map_or([0; 2], |load| load.unit_tile())
}

pub fn load_unit_tile_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> [i32; 2] {
    state_in(world, goal).map_or([0; 2], |load| load.unit_tile())
}

pub(crate) fn is_valid(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &crate::World,
) -> bool {
    state_for(owner, goal, sim_world).is_some_and(|load| load.valid)
}

pub fn is_valid_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> bool {
    state_in(world, goal).is_some_and(|load| load.valid)
}

fn state_or(host: &dyn LoadHost, goal: GoalId, kind: u8, sim_world: &crate::World) -> Load {
    state(host, goal, sim_world).map(Arc::unwrap_or_clone).unwrap_or_else(|| Load::empty(kind))
}

fn put_for(host: &dyn LoadHost, goal: GoalId, state: Load, sim_world: &mut crate::World) {
    GoalUpdate::Manifest(Edit::Replace(state)).apply_for(host.world_owner(), goal, sim_world);
}

#[cfg(test)]
fn put(goal: GoalId, state: Load, sim_world: &mut crate::World) {
    GoalUpdate::Manifest(Edit::Replace(state)).apply_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
}

/// What a container's class answers (`mUnitClass`'s fields).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadClass {
    pub garrison_capacity: i32,
    pub transport_capacity: i32,
    pub weight: i32,
    pub garrison_technology: i32,
    pub unit_type: i64,
    pub can_garrison: bool,
    pub tile_size: i32,
    pub load_range: f32,
    pub inner_sphere: f32,
}

/// A unit's own fields the goals read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadUnit {
    pub garrison_count: i32,
    pub cargo_room: i32,
    pub hit_points: i32,
    pub disabled: bool,
    pub no_waypoints: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replacement {
    ClearGarrison,
    SamePlayer,
    OtherPlayer,
}

fn waiting_animation(draw: f32, fires_over_walls: impl FnOnce() -> bool) -> i64 {
    if draw >= 0.5 && !fires_over_walls() {
        8
    } else {
        7
    }
}

/// The world calls of the load goals (the FFI adapter; the tests' mock).
pub trait LoadHost: GoalHost {
    fn loading_action(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World)
        -> Option<LoadingAction>;

    fn restore_manifest(&mut self, goal: GoalId, kind: u8, sim_world: &mut crate::World) -> i32 {
        super::goal_obj::GoalLinks::SavedLoad(kind).run(self.world_owner(), goal, sim_world)
    }
    /// the unit's class's fields; the unit's
    fn load_class(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadClass;
    fn load_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadUnit;
    /// `mPhysicalModel.GetLocation()`'s translation
    fn unit_location(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3];
    /// Resolve both endpoints from the same manifest and unit generation.
    #[cfg(test)]
    fn boarding_line(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> Option<(Tile, Tile)> {
        super::goal_obj::read_goal(
            self.world_owner(),
            goal,
            |record| {
                let GoalKind::Load(load) = record.kind? else { return None };
                load.boarding_line_in(record.world, unit)
            },
            sim_world,
        )
    }
    /// `EEIsLineBlocked(from, to, ...)`
    fn line_blocked(&mut self, from: Tile, to: Tile, sim_world: &crate::World) -> bool;
    /// which of the transport classes the unit's class is (rust_goal's `TRANSPORT_KIND` bits)
    fn transport_kind(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64;
    /// the transport class's `CanLoad(container, unit)` (false for another class)
    fn can_load(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool;
    /// the transport class's `FindBoardingLocation(unit, container, location, out)` (`out` in and out)
    fn boarding_location(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        location: [f32; 3],
        out: &mut [f32; 3],
        sim_world: &crate::World,
    );
    /// `EEGetTilesAroundUnit(unit, container, 1, 0, 0, tiles)` then `EEPickTileNear(tiles, unit, container, 0, out)`
    fn pick_tile_near(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool;
    /// the transport class's `FindRendezvousTiles(units, container, &tiles.0, &tiles.1)` (its base class's when
    /// `base`; the tiles in and out)
    fn rendezvous_tiles(
        &mut self,
        container: Option<UnitHandle>,
        units: &[UnitHandle],
        base: bool,
        tiles: &mut [Tile; 2],
        sim_world: &crate::World,
    );
    /// the container's `AddCenterOffset(x, y)` (in and out)
    fn center_offset(&mut self, container: UnitHandle, point: &mut [f32; 2], sim_world: &mut crate::World);
    /// Class and selected upgrade after the rendezvous callback.
    fn garrison_plan(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (LoadClass, Option<(i32, bool)>);
    /// Active load order membership. When boarding, remove from the
    /// current order of the given kind instead of the active one.
    fn contains_passenger(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool;
    fn remove_passenger(
        &mut self,
        container: UnitHandle,
        unit: UnitHandle,
        current_kind: Option<u8>,
        sim_world: &mut crate::World,
    );
    /// Read the players and the optional owner's next garrison order together.
    fn replacement(
        &mut self,
        old: UnitHandle,
        new: Option<UnitHandle>,
        check_queue: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Replacement;
    fn clear_goals(&mut self, unit: UnitHandle, index: i64, sim_world: &mut crate::World);
    /// the unit's `mContainer`
    fn holder(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle>;
    /// the unit drops its resource at the container when it carries some the container takes
    fn deposit(&mut self, unit: UnitHandle, container: Option<UnitHandle>, sim_world: &mut crate::World);
    /// the container's `GarrisonUnit(unit)`, `LoadCargo(unit, 0, 0)`, `HasCargo(unit)`
    fn garrison_unit(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn load_cargo(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> i64;
    fn carried(&mut self, container: UnitHandle, unit: UnitHandle, garrison: bool, sim_world: &crate::World) -> bool;
    /// a sound at the unit (`EESoundObject::Get(id)` with the class's parameters)
    fn play_sound(&mut self, unit: UnitHandle, sound: i64, sim_world: &mut crate::World);
    /// `EEReplaceUnit(container, its player, gUnitClassTable[class])` when that class exists
    fn replace_class(&mut self, replacement: super::uu_body::Replacement, sim_world: &mut crate::World);
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32;
    /// the typed `float` file calls
    fn write_f32(&mut self, value: f32) -> i32;
    fn read_f32(&mut self, value: &mut f32) -> i32;
}

/// `UMFloor`: rounds to nearest, then steps down when that went up.
pub(crate) fn um_floor(value: f32) -> i32 {
    let result = lrintf(value);
    if (result as f32) > value {
        result.wrapping_sub(1)
    } else {
        result
    }
}

/// `UMCeil`
pub(crate) fn um_ceil(value: f32) -> i32 {
    let result = lrintf(value);
    if (result as f32) < value {
        result.wrapping_add(1)
    } else {
        result
    }
}

/// `DistanceSquaredTo`: from the container to the unit, y difference first
fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dy = a[1] - b[1];
    let dx = a[0] - b[0];
    dx * dx + dy * dy
}

/// `DistanceSquaredToTile`
fn distance_squared_to_tile(p: [f32; 3], t: Tile) -> f32 {
    let dx = p[0] - t.0 as f32;
    let dy = p[1] - t.1 as f32;
    dx * dx + dy * dy
}

// ---- the unit list (UReferenceContainer: a linear find, each unit referenced once)

pub(super) enum Edit {
    Replace(Load),
    Container { kind: u8, value: Held },
    Destination([f32; 3]),
    Add { kind: u8, unit: UnitHandle },
    Remove(UnitHandle),
    Clear,
}

impl Edit {
    pub(super) fn apply_in(self, goals: &mut crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) -> GoalEffect {
        let goal = goal.into();
        if let Some(GoalKind::Load(l)) = goals.kind_state_mut(goal) {
            if let Self::Replace(state) = self {
                *l = Arc::new(state);
                return GoalEffect::Done;
            }
            return self.update(Arc::make_mut(l));
        }
        let kind = match self {
            Self::Replace(ref state) => state.kind,
            Self::Container { kind, .. } | Self::Add { kind, .. } => kind,
            _ => return GoalEffect::Done,
        };
        let mut load = Load::empty(kind);
        let effect = self.update(&mut load);
        goals.set_kind_state(goal, GoalKind::Load(load.into()));
        effect
    }
    fn update(self, l: &mut Load) -> GoalEffect {
        match self {
            Self::Replace(state) => *l = state,
            Self::Container { value, .. } => l.container = value,
            Self::Destination(point) => l.destination = point,
            Self::Add { unit, .. } => {
                if !l.units.contains(&unit) {
                    l.units.push(unit);
                    return GoalEffect::Reference(unit);
                }
            }
            Self::Remove(unit) => {
                if let Some(at) = l.units.iter().position(|u| *u == unit) {
                    l.units.remove(at);
                    return GoalEffect::Release(unit);
                }
            }
            Self::Clear => return GoalEffect::ReleaseAll(std::mem::take(&mut l.units)),
        }
        GoalEffect::Done
    }
}

pub(super) fn apply_references(effect: GoalEffect, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    match effect {
        GoalEffect::Reference(unit) => host.reference(unit, sim_world),
        GoalEffect::Release(unit) => host.dereference(unit, sim_world),
        GoalEffect::ReleaseAll(units) => {
            for unit in units {
                host.dereference(unit, sim_world);
            }
        }
        GoalEffect::Done => {}
        GoalEffect::Restored(_) | GoalEffect::Detached(_) | GoalEffect::Final(_) | GoalEffect::Destroy(_) => {
            unreachable!("passenger edits never restore or delete the goal")
        }
    }
}

fn add_unit(goal: GoalId, kind: u8, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    apply_references(
        GoalUpdate::Manifest(Edit::Add { kind, unit }).apply_for(host.world_owner(), goal, sim_world),
        host,
        sim_world,
    );
}
fn remove_unit(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    apply_references(
        GoalUpdate::Manifest(Edit::Remove(unit)).apply_for(host.world_owner(), goal, sim_world),
        host,
        sim_world,
    );
}
fn clear_units(goal: GoalId, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    apply_references(GoalUpdate::Manifest(Edit::Clear).apply_for(host.world_owner(), goal, sim_world), host, sim_world);
}
fn has_unit_for(host: &dyn LoadHost, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
    state(host, goal, sim_world).is_some_and(|l| l.units.contains(&unit))
}
#[cfg(test)]
fn has_unit(goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).is_some_and(|l| l.units.contains(&unit))
}

fn set_container(host: &dyn LoadHost, goal: GoalId, kind: u8, value: Held, sim_world: &mut crate::World) {
    GoalUpdate::Manifest(Edit::Container { kind, value }).apply_for(host.world_owner(), goal, sim_world);
}

fn is_load(kind: u8) -> bool {
    matches!(kind, GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON)
}

pub(super) fn contains_in(world: &crate::World, goal: impl Into<Option<GoalId>>, unit: UnitHandle) -> bool {
    world
        .goals()
        .get(goal)
        .is_some_and(|g| is_load(g.kind) && matches!(&g.state,GoalKind::Load(l) if l.units.contains(&unit)))
}

/// Resolve the order and remove the passenger in the same generation.
/// Dereferencing the removed unit happens after the World borrow ends.
pub(super) struct RemovePassenger {
    pub unit: UnitHandle,
    pub current_kind: Option<u8>,
}

impl crate::units::dop_records::RecordUpdate<UnitHandle> for RemovePassenger {
    type Output = GoalEffect;
    fn apply(self, world: &mut crate::World, container: UnitHandle) -> Self::Output {
        let cx = &world.units().get_by_handle(container).expect("a unit handle").complex;
        let link = if self.current_kind.is_some() { cx.mGoalState } else { cx.mActiveGoal };
        let Some(record) = link.and_then(|id| world.goals_mut().get_mut(id)) else { return GoalEffect::Done };
        let matches = self.current_kind.map_or_else(|| is_load(record.kind), |kind| record.kind == kind);
        match &mut record.state {
            GoalKind::Load(l) if matches => Edit::Remove(self.unit).update(Arc::make_mut(l)),
            _ => GoalEffect::Done,
        }
    }
}

// ---- the capacities (the classes' virtuals)

/// `GetFreeCapacity`: the garrison's free places, the transport's cargo room.
fn free_capacity(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    let c = l.container.object();
    let unit = host.load_unit(c, sim_world);
    if l.garrison() {
        host.load_class(c, sim_world).garrison_capacity.wrapping_sub(unit.garrison_count)
    } else {
        unit.cargo_room
    }
}

/// `GetRemainingLoad`: the garrison's cost less the garrisoned, the transport's units' weights.
fn remaining_load(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    if l.garrison() {
        return l.cost.wrapping_sub(host.load_unit(l.container.object(), sim_world).garrison_count);
    }
    l.units.iter().fold(0i32, |s, u| s.wrapping_add(host.load_class(Some(*u), sim_world).weight))
}

/// `IsLoadable`: a listed unit within loading distance of the container with a clear line to it.
fn is_loadable(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &crate::World) -> bool {
    #[cfg(test)]
    return host.boarding_line(goal, unit, sim_world).is_some_and(|(from, to)| !host.line_blocked(from, to, sim_world));
    #[cfg(not(test))]
    super::goal_obj::read_goal(
        host.world_owner(),
        goal,
        |record| {
            let world = record.world;
            let Some(GoalKind::Load(load)) = record.kind else { return false };
            load.boarding_line_in(world, unit)
                .is_some_and(|(from, to)| !super::uu_adapt::blocked_in(world, from.into(), to.into()))
        },
        sim_world,
    )
}

// ---- creation

/// The garrison's `ComputeRendezvous`: the building's tile for both, the destination its entrance point.
fn garrison_rendezvous(l: &mut Load, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    let Held::Object(c) = l.container else { return };
    let (x, y) = host.unit_tile(c, sim_world);
    let mut point = [x as i32 as f32, y as i32 as f32];
    host.center_offset(c, &mut point, sim_world);
    l.container_tile = (x as i32, y as i32);
    l.unit_tile = l.container_tile;
    l.destination[0] = point[0];
    l.destination[1] = point[1];
}

/// Resolve the current building and technology together after rendezvous.
fn garrison_initialize(l: &mut Load, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    garrison_rendezvous(l, host, sim_world);
    let (class, upgrade) = host.garrison_plan(l.container.object(), sim_world);
    let d = class.tile_size as f32 * 1.2f32;
    let m = if 2.0f32 > d { 2.0f32 } else { d };
    l.distance = m * m;
    l.valid = false;
    if let Some((upgrade, available)) = upgrade {
        l.upgrade = upgrade;
        if available {
            l.cost = class.garrison_capacity;
            l.valid = true;
        }
    } else if class.unit_type == UNIT_TYPE_CAPITOL || class.unit_type == UNIT_TYPE_GRANARY_IMPROVED {
        l.upgrade = 0;
        l.valid = true;
        l.cost = class.garrison_capacity;
    }
}

/// The transport's `ComputeRendezvous`: its class picks both tiles (its base class's rule without units).
fn transport_rendezvous(l: &mut Load, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let mut tiles = [l.container_tile, l.unit_tile];
    host.rendezvous_tiles(l.container.object(), &l.units, l.units.is_empty(), &mut tiles, sim_world);
    (l.container_tile, l.unit_tile) = (tiles[0], tiles[1]);
}

/// The transport's `ComputeLoadDistance`: the load range plus half the first unit's inner sphere, squared, rounded
/// up.
fn transport_distance(l: &mut Load, mut class: impl FnMut(Option<UnitHandle>) -> LoadClass) {
    let half = match l.units.first() {
        Some(u) => class(Some(*u)).inner_sphere * 0.5f32,
        None => 0.0f32,
    };
    let range = class(l.container.object()).load_range;
    let sum = (f64::from(range) + f64::from(half)) as f32;
    l.distance = um_ceil(sum * sum) as f32;
}

/// Installing holders has no external callbacks. Publish the complete list
/// before the class chooses the rendezvous tiles, preserving the original
/// manifest snapshot across any reentrant edits during that choice.
pub(super) struct NewManifest {
    pub(super) goal: GoalId,
    load: Option<Load>,
}
impl NewManifest {
    pub(super) fn install(
        world: &mut crate::World,
        goal: GoalId,
        container: Option<UnitHandle>,
        units: &[UnitHandle],
    ) -> Self {
        let kind = world.goals().kind_id(goal).0;
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return Self { goal, load: None };
        }
        if !is_load(kind) {
            return Self { goal, load: None };
        }
        let manifest = ManifestKey { goal, kind };
        world.install(goal, Load { container: Held::of(container), ..Load::empty(kind) });
        if let Some(container) = container {
            world.retain(container);
        }
        for &unit in units {
            world.board(&manifest, unit);
        }
        Self { goal, load: state_in(world, goal).map(Arc::unwrap_or_clone) }
    }

    pub(super) fn rendezvous(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Some(load) = &mut self.load else { return };
        let table = super::rust_goal::EeUnitsGoalHost::default();
        let mut host = super::rust_goal::OpHost::with_owner(&table, owner);
        if load.garrison() {
            garrison_initialize(load, &mut host, sim_world);
        } else {
            transport_rendezvous(load, &mut host, sim_world);
        }
    }
    /// Read the two class fields after rendezvous and publish the selected
    /// tiles in that same borrow, still addressing the original generation.
    pub(super) fn publish(self, world: &mut crate::World) -> GoalId {
        let Some(mut load) = self.load else { return self.goal };
        if world.goals().get(self.goal).is_none() {
            return self.goal;
        }
        if !load.garrison() {
            transport_distance(&mut load, |unit| {
                let Some(unit) = unit else { return LoadClass::default() };
                let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
                super::rust_goal::load_class_in(world, &view)
            });
        }
        world.install(self.goal, load);
        self.goal
    }
}

/// The registered units of a load order, in the list's order.
pub(super) fn passengers_of(world: &crate::World, ids: &[u32]) -> Vec<UnitHandle> {
    super::uh_body::units_in(world, ids).into_iter().flatten().collect()
}

/// Existing orders append in command order. An absent unit takes no place in
/// the list. A stale or unrelated goal cannot acquire a holder.
pub(crate) enum AddPassengers<'a> {
    Registered(GoalId, &'a [u32]),
    Handles(GoalId, &'a [UnitHandle]),
}
impl super::goal_obj::GoalMutation for AddPassengers<'_> {
    type Pending = GoalId;
    fn prepare_in(self, world: &mut crate::World) -> GoalId {
        let resolved;
        let (goal, units) = match self {
            Self::Registered(goal, ids) => {
                resolved = passengers_of(world, ids);
                (goal, resolved.as_slice())
            }
            Self::Handles(goal, handles) => (goal, handles),
        };
        let kind = world.goals().kind_id(goal).0;
        if is_load(kind) {
            let manifest = ManifestKey { goal, kind };
            for &unit in units {
                world.board(&manifest, unit);
            }
        }
        goal
    }
}

/// The list constructors (`EEUGLoadTransport` / `EEUGLoadGarrison(container, units, arg)`; the C++ sorted the list
/// by id and dropped its duplicates): the container referenced, the units added, then the class's rendezvous and
/// distance (and the garrison's upgrade).
#[cfg(test)]
fn create(
    goal: GoalId,
    kind: u8,
    container: Option<UnitHandle>,
    units: &[UnitHandle],
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) {
    put_for(host, goal, Load { container: Held::of(container), ..Load::empty(kind) }, sim_world);
    if let Some(container) = container {
        host.reference(container, sim_world);
    }
    for u in units {
        add_unit(goal, kind, *u, host, sim_world);
    }
    let mut l = state_or(host, goal, kind, sim_world);
    if kind == GOAL_LOAD_GARRISON {
        garrison_initialize(&mut l, host, sim_world);
    } else {
        transport_rendezvous(&mut l, host, sim_world);
        transport_distance(&mut l, |unit| host.load_class(unit, sim_world));
    }
    put_for(host, goal, l, sim_world);
}

/// `Clone`: the copy constructors (the container and units referenced; the garrison's destination its container
/// tile, the transport's none).
fn clone_order(l: &Load, arg: bool, host: &mut dyn LoadHost, sim_world: &mut crate::World) -> GoalId {
    let copy = host.new_goal(l.kind, arg, sim_world);
    let mut c = Load::empty(l.kind);
    c.container = Held::of(l.container.object());
    c.distance = l.distance;
    put_for(host, copy, c, sim_world);
    if let Held::Object(container) = l.container {
        host.reference(container, sim_world);
    }
    for u in &l.units {
        add_unit(copy, l.kind, *u, host, sim_world);
    }
    let mut c = state_or(host, copy, l.kind, sim_world);
    c.container_tile = l.container_tile;
    c.unit_tile = l.unit_tile;
    if l.garrison() {
        (c.upgrade, c.cost, c.valid) = (l.upgrade, l.cost, l.valid);
        c.destination = [l.container_tile.0 as f32, l.container_tile.1 as f32, 0.0];
    }
    put_for(host, copy, c, sim_world);
    copy
}

/// The destructor: the container released, then every unit.
pub fn destroy(goal: GoalId, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    if let Some(GoalKind::Load(state)) = crate::units::goal_obj::detach_for(host.world_owner(), goal, sim_world) {
        release(&state, host, sim_world);
    }
}

pub(super) fn release(l: &Load, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    if let Held::Object(c) = l.container {
        host.dereference(c, sim_world);
    }
    for &u in &l.units {
        host.dereference(u, sim_world);
    }
}

// ---- the bodies

/// `GetDestination`: the container goes to its rendezvous tile; a unit ready to board stays where it is, another
/// goes to the transport's boarding spot (or a free tile by another container, else its rendezvous tile); the
/// unit's active group told.
fn destination(
    goal: GoalId,
    unit: UnitHandle,
    out: &mut [f32; 3],
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) {
    let Some(l) = state(host, goal, sim_world) else { return };
    let Held::Object(c) = l.container else { return };
    let transport = host.transport_kind(c, sim_world) & TRANSPORT_CLASS != 0;
    let tile = if unit == c { l.container_tile } else { l.unit_tile };
    let location = host.tile_location(i64::from(tile.0), i64::from(tile.1), sim_world);
    if unit == c {
        *out = location;
    } else if is_loadable(goal, unit, host, sim_world) && transport && host.can_load(c, unit, sim_world) {
        *out = host.unit_location(unit, sim_world);
    } else if transport {
        host.boarding_location(unit, c, location, out, sim_world);
    } else if !host.pick_tile_near(unit, c, out, sim_world) {
        *out = location;
    }
    super::rust_goal::Destination::Load(goal).reserve(host, unit, *out, sim_world);
}

/// `LoadUnit`: a listed unit leaves the container's own goal and boards (a garrison: drops its resource first;
/// refused, or the garrison's cost met: it idles), with the class's sound; true when it boarded.
fn load_unit(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) -> bool {
    let Some(l) = state(host, goal, sim_world) else { return false };
    let Held::Object(c) = l.container else { return false };
    if !l.units.contains(&unit) {
        return false;
    }
    host.remove_passenger(c, unit, Some(l.kind), sim_world);
    let boarded = if l.garrison() {
        host.deposit(unit, Some(c), sim_world);
        let refused =
            l.cost == host.load_unit(Some(c), sim_world).garrison_count || !host.garrison_unit(c, unit, sim_world);
        !(refused && host.hit_points(unit, sim_world) > 0)
    } else {
        host.load_cargo(c, unit, sim_world) != CARGO_REFUSED
    };
    if !boarded {
        host.start_action(unit, ACTION_IDLE, sim_world);
        return false;
    }
    host.play_sound(c, if l.garrison() { SOUND_GARRISON } else { SOUND_TRANSPORT_LOAD }, sim_world);
    true
}

/// The command and any successor are decided from the same manifest.
/// Replacing the building can reenter and must run after releasing it.
pub enum LoadingAction {
    Board(Tile, Tile),
    Bump(Arc<Load>),
    Unreachable(UnitHandle),
    Upgrade(super::uu_body::Replacement),
    Animate(i64),
}

impl LoadingAction {
    fn waiting(command: i64) -> bool {
        matches!(command, ACTION_REACQUIRE_GOAL | ACTION_WAIT_FOR_PASSENGERS | ACTION_WAIT_FOR_TRANSPORT)
    }

    fn prepare(
        load: Arc<Load>,
        command: i64,
        line: impl FnOnce(&Load) -> Option<(Tile, Tile)>,
        resolve: impl FnOnce(UnitHandle, i32) -> Option<super::uu_body::Replacement>,
    ) -> Option<Self> {
        match command {
            ACTION_LOAD_INTO_CONTAINER => {
                let (from, to) = line(&load)?;
                Some(Self::Board(from, to))
            }
            ACTION_BUMP_EXTRA_LOADABLE_UNITS => Some(Self::Bump(load)),
            ACTION_CANNOT_REACH_CONTAINER => load.container.object().map(Self::Unreachable),
            ACTION_GARRISON_UPGRADE if load.garrison() && load.upgrade != 0 => {
                resolve(load.container.object()?, load.upgrade).map(Self::Upgrade)
            }
            _ => None,
        }
    }

    /// Stop movement before drawing. A traced draw may change the unit's
    /// stats, so resolve the firing flag once the observer has returned.
    pub(super) fn begin(
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        use crate::world::game_hooks::DrawStep::{Done, Read, Wait};
        owner.draw_phase(
            |world, resumed| {
                if let Some((key, draw)) = resumed {
                    return Read(Self::animation(world, key, draw));
                }
                match Self::decide(world, goal, unit) {
                    Some(Err((key, wait))) => Wait(key, wait),
                    Some(Ok(action)) => Done(Some(action)),
                    None => Done(None),
                }
            },
            sim_world,
        )
    }

    fn decide(
        world: &mut crate::World,
        goal: GoalId,
        unit: UnitHandle,
    ) -> Option<Result<Self, (crate::ids::UnitId, crate::world::game_hooks::PendingDraw)>> {
        let load = state_in(world, goal)?;
        let key = world.units().id_of_handle(unit)?;
        let command = i64::from(crate::world::UnitView::from_world_id(world, key)?.command_type());
        if !Self::waiting(command) {
            return Self::prepare(
                load,
                command,
                |l| l.boarding_line_in(world, unit),
                |container, index| super::rust_goal::replacement_for(world, container, index),
            )
            .map(Ok);
        }
        let _ = super::uc_body::UnitEdit::PhysicsAction(3).apply_in(world, unit);
        if matches!(world.units().get(key)?.complex.mAnimation, 7 | 8) {
            return None;
        }
        match world.try_gameplay_draw() {
            Ok(draw) => Self::animation(world, key, draw).map(Ok),
            Err(wait) => Some(Err((key, wait))),
        }
    }

    fn animation(world: &crate::World, key: crate::ids::UnitId, draw: f32) -> Option<Self> {
        let view = crate::world::UnitView::from_world_id(world, key)?;
        Some(Self::Animate(waiting_animation(draw, || {
            view.stats().is_some_and(|s| s.upgrade().fields.mCanFireOverWalls)
        })))
    }
}

/// `Step`: apply the prepared command after releasing the manifest and unit records.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    let Some(action) = host.loading_action(goal, unit, sim_world) else { return };
    match action {
        LoadingAction::Board(from, to) => {
            if !host.line_blocked(from, to, sim_world) {
                load_unit(goal, unit, host, sim_world);
            }
        }
        LoadingAction::Bump(load) => {
            if free_capacity(&load, host, sim_world) == 0 {
                clear_units(goal, host, sim_world);
            }
        }
        LoadingAction::Unreachable(container) => {
            host.remove_passenger(container, unit, None, sim_world);
            remove_unit(goal, unit, host, sim_world);
        }
        LoadingAction::Upgrade(request) => host.replace_class(request, sim_world),
        LoadingAction::Animate(animation) => host.set_animation(unit, animation, sim_world),
    }
}

/// The base's triggers (`EEUGLoadContainer::EvaluateCondition`).
fn base_evaluate(l: &Load, unit: UnitHandle, event: i64, host: &mut dyn LoadHost, sim_world: &crate::World) -> bool {
    let c = l.container.object();
    match event {
        TRIGGER_CONTAINER_HAS_LOST_GOAL => !c.is_some_and(|c| host.contains_passenger(c, unit, sim_world)),
        TRIGGER_CONTAINER_HAS_NO_MORE_WAYPOINTS => {
            let u = host.load_unit(c, sim_world);
            u.hit_points > 0 && u.no_waypoints
        }
        TRIGGER_CONTAINER_IS_DEAD => {
            c.is_none() || {
                let u = host.load_unit(c, sim_world);
                u.hit_points <= 0 || u.disabled
            }
        }
        TRIGGER_CONTAINER_IS_FULL => free_capacity(l, host, sim_world) <= 0,
        TRIGGER_CONTAINER_IS_IDLE => {
            host.load_unit(c, sim_world).hit_points > 0
                && c.is_some_and(|c| host.unit_command(c, sim_world) == ACTION_IDLE)
        }
        TRIGGER_EXTRA_LOADABLE_UNITS_BUMPED => remaining_load(l, host, sim_world) == 0,
        TRIGGER_MORE_LOADABLE_UNITS_TO_PICK_UP => free_capacity(l, host, sim_world) > 0 && !l.units.is_empty(),
        TRIGGER_NO_MORE_LOADABLE_UNITS_TO_PICK_UP => free_capacity(l, host, sim_world) == 0 || l.units.is_empty(),
        TRIGGER_HAVE_REACHED_RENDEZVOUS_POINT | TRIGGER_HAVE_NOT_REACHED_RENDEZVOUS_POINT => {
            let tile = if Some(unit) == c { l.container_tile } else { l.unit_tile };
            let d = distance_squared_to_tile(host.unit_location(unit, sim_world), tile);
            if event == TRIGGER_HAVE_REACHED_RENDEZVOUS_POINT {
                d <= 1.0f32
            } else {
                d > 1.0f32
            }
        }
        _ => base_condition(event),
    }
}

/// `EvaluateCondition`: the class's triggers, then the base's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) -> bool {
    let Some(l) = state(host, goal, sim_world) else { return false };
    let c = l.container.object();
    if event == EVENT_CARRIED {
        return c.is_some_and(|c| host.carried(c, unit, l.garrison(), sim_world));
    }
    if l.garrison() {
        match event {
            TRIGGER_CONTAINER_IN_RANGE => {
                return !(Some(unit) == c
                    || host.load_unit(c, sim_world).hit_points <= 0
                    || !is_loadable(goal, unit, host, sim_world)
                    || !host.load_class(Some(unit), sim_world).can_garrison
                    || c.is_some_and(|c| host.unit_command(c, sim_world) == ACTION_GARRISON_UPGRADE));
            }
            TRIGGER_GARRISON_COST_MET => return l.cost == host.load_unit(c, sim_world).garrison_count,
            TRIGGER_GOAL_IS_LOAD_GARRISON | TRIGGER_GOAL_IS_LOAD_CONTAINER => return true,
            TRIGGER_COMPLETED_UNIT_FACING | TRIGGER_UNIT_FACING_NOT_REQUIRED => return true,
            TRIGGER_NO_MORE_WAYPOINTS => return false,
            _ => {}
        }
    } else {
        match event {
            TRIGGER_GOAL_IS_LOAD_CONTAINER => return true,
            TRIGGER_CONTAINER_IN_RANGE => {
                let Some(c) = c.filter(|&c| c != unit) else { return false };
                return host.load_unit(Some(c), sim_world).hit_points > 0
                    && is_loadable(goal, unit, host, sim_world)
                    && host.can_load(c, unit, sim_world);
            }
            _ => {}
        }
    }
    base_evaluate(&l, unit, event, host, sim_world)
}

/// `ReplaceUnit`: a replaced container of the same player is followed (the garrison's: unless the unit's next goal
/// is a garrison, which is cleared instead; then its rendezvous, distance and upgrade again); a replaced listed
/// unit is swapped (dropped when the new one changed player).
pub fn replace_unit(
    goal: GoalId,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    owner: Option<UnitHandle>,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) {
    let Some(l) = state(host, goal, sim_world) else { return };
    let Some(old) = old else { return };
    let container = l.container.object() == Some(old);
    let check_queue = owner.filter(|_| container && l.garrison() && owner != new);
    let same = match host.replacement(old, new, check_queue, sim_world) {
        Replacement::ClearGarrison => {
            if let Some(owner) = owner {
                host.clear_goals(owner, 1, sim_world);
            }
            return;
        }
        Replacement::SamePlayer => new,
        Replacement::OtherPlayer => None,
    };
    if container {
        if l.garrison() {
            if let Some(new) = same.filter(|&new| Some(new) != owner) {
                host.dereference(old, sim_world);
                set_container(host, goal, GOAL_LOAD_GARRISON, Held::Object(new), sim_world);
                host.reference(new, sim_world);
                let mut l = state_or(host, goal, GOAL_LOAD_GARRISON, sim_world);
                garrison_initialize(&mut l, host, sim_world);
                put_for(host, goal, l, sim_world);
            }
        } else if let Some(new) = same {
            host.dereference(old, sim_world);
            set_container(host, goal, GOAL_LOAD_TRANSPORT, Held::Object(new), sim_world);
            host.reference(new, sim_world);
        }
    }
    if has_unit_for(host, goal, old, sim_world) {
        if let Some(new) = same {
            add_unit(goal, l.kind, new, host, sim_world);
        }
        remove_unit(goal, old, host, sim_world);
    }
}

/// `Abandon`: a unit that is neither the container nor loaded leaves the container's own load goal.
fn abandon(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    let Some(l) = state(host, goal, sim_world) else { return };
    let Held::Object(c) = l.container else { return };
    if unit == c || host.holder(unit, sim_world).is_some() {
        return;
    }
    host.remove_passenger(c, unit, None, sim_world);
}

/// `Start`: the garrison starts a living unit preparing to move; the transport the base goal's start (its action).
fn start(goal: GoalId, unit: UnitHandle, host: &mut dyn LoadHost, sim_world: &mut crate::World) {
    let Some(l) = state(host, goal, sim_world) else { return };
    if !l.garrison() || host.hit_points(unit, sim_world) > 0 {
        host.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
    }
}

/// The checksum's part: the destination's bits, the unit count, the container's id, the tiles, the distance's bits
/// (the garrison's valid flag, cost and upgrade).
pub fn checksum(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) -> i64 {
    state(host, goal, sim_world).map_or(0, |l| manifest_checksum(&l, host, sim_world))
}
fn manifest_checksum(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i64 {
    checksum_of(l, |held| match held {
        Held::Object(handle) => host.unit_id(handle, sim_world),
        _ => 0,
    })
}

pub(super) fn checksum_of(l: &Load, identity: impl FnOnce(Held) -> u32) -> i64 {
    let id = identity(l.container);
    let mut sum = l.destination.iter().fold(0u32, |s, v| s.wrapping_add(v.to_bits()));
    sum = sum.wrapping_add(l.units.len() as u32);
    for v in [l.unit_tile.1, l.unit_tile.0, l.container_tile.1, l.container_tile.0] {
        sum = sum.wrapping_add(v as u32);
    }
    sum = sum.wrapping_add(id).wrapping_add(l.distance.to_bits());
    if l.garrison() {
        sum = sum.wrapping_add(u32::from(l.valid)).wrapping_add(l.cost as u32).wrapping_add(l.upgrade as u32);
    }
    i64::from(sum as i32)
}

/// The out-of-synch dump (the garrison's lines, then the base's).
pub fn dump(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let Some(l) = state(host, goal, sim_world) else { return };
    if l.garrison() {
        let g = "OUT OF SYNCH DUMP:  EEUGLoadGarrison - ";
        host.append(&format!("{g}Garrison upgrade is {}\n", l.upgrade));
        host.append(&format!("{g}Garrison Cost is {}\n", l.cost));
        host.append(&format!("{g}Is Valid is {}\n", i32::from(l.valid)));
    }
    let b = "OUT OF SYNCH DUMP:  EEUGLoadContainer - ";
    for (axis, v) in ["X", "Y", "Z"].iter().zip(l.destination) {
        host.append(&format!("{b}Actual Destination {axis}: {:6.6}\n", f64::from(v)));
    }
    host.append(&format!("{b}Loadable Unit List Size is {}\n", l.units.len()));
    let id = match l.container {
        Held::Object(c) => host.unit_id(c, sim_world),
        _ => u32::MAX,
    };
    host.append(&format!("{b}Container Unit ID is #{}\n", hex8(id)));
    host.append(&format!("{b}Container Rendevous Tile X is {}\n", l.container_tile.0));
    host.append(&format!("{b}Container Rendevous Tile Y is {}\n", l.container_tile.1));
    host.append(&format!("{b}Loadable Unit Rendevous Tile X is {}\n", l.unit_tile.0));
    host.append(&format!("{b}Loadable Unit Rendevous Tile Y is {}\n", l.unit_tile.1));
    host.append(&format!("{b}Minimum Loading Distance Squared is {:6.6}\n", f64::from(l.distance)));
}

/// `GetDebugLine`
pub fn debug_line(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let garrison = state(host, goal, sim_world).is_some_and(|l| l.garrison());
    host.append(if garrison { "Load Garrison" } else { "Load Transport" });
}

/// `GetDebugText`: the class's header, the container, the passengers, the tiles and the distance (the base's own
/// header was formatted, never appended).
pub fn debug_text(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let Some(l) = state(host, goal, sim_world) else { return };
    host.append(if l.garrison() { "Load Garrison - Part of:" } else { "Load Transport. Part of " });
    if let Held::Object(c) = l.container {
        host.append("Container: ");
        host.append_class_name(c, sim_world);
        let (x, y) = host.unit_tile(c, sim_world);
        host.append(&format!(", ({x},{y})\n"));
    }
    host.append(&format!("Passengers: {}\n", l.units.len()));
    for u in &l.units {
        host.append_class_name(*u, sim_world);
        let (x, y) = host.unit_tile(*u, sim_world);
        host.append(&format!(" at {x},{y}\n"));
    }
    host.append(&format!(
        "ContainerRendezvous:({},{})\nLoadableUnitRendezvous:({},{})\nMinLoadingDistance:{:.4}\n",
        l.container_tile.0,
        l.container_tile.1,
        l.unit_tile.0,
        l.unit_tile.1,
        f64::from(l.distance)
    ));
}

/// `U2DPoint<long>::Save`
fn save_tile(t: Tile, host: &mut dyn LoadHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.write_i32(t.0);
    if result != 0 {
        return result;
    }
    host.write_i32(t.1)
}

/// `U2DPoint<long>::Load` (the fields read so far kept)
fn load_tile(t: &mut Tile, host: &mut dyn LoadHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.read_i32(&mut t.0);
    if result != 0 {
        return result;
    }
    host.read_i32(&mut t.1)
}

/// `GE3DPoint::Save` / `GE2DPoint::Load` and `GE3DPoint::Load` (the axes read so far kept)
fn save_point(p: [f32; 3], host: &mut dyn LoadHost) -> i32 {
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

fn load_point(p: &mut [f32], host: &mut dyn LoadHost) -> i32 {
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

/// `Save`'s part after the base goal's: the container's id, the units' count and ids, the distance, the
/// destination, the two tiles (the garrison's cost, upgrade and valid flag); the first failing status.
pub fn save(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    let Some(l) = state(host, goal, sim_world) else { return 0 };
    // (the original read the container unguarded: a goal whose container was not found on load writes -1)
    let id = match l.container {
        Held::Object(c) => host.unit_id(c, sim_world),
        _ => u32::MAX,
    };
    let mut result = host.write_u32(id);
    if result != 0 {
        return result;
    }
    result = host.write_u32(l.units.len() as u32);
    if result != 0 {
        return result;
    }
    for u in &l.units {
        let id = host.unit_id(*u, sim_world);
        result = host.write_u32(id);
        if result != 0 {
            return result;
        }
    }
    result = host.write_f32(l.distance);
    if result != 0 {
        return result;
    }
    result = save_point(l.destination, host);
    if result != 0 {
        return result;
    }
    result = save_tile(l.container_tile, host);
    if result == 0 {
        result = save_tile(l.unit_tile, host);
    }
    if result != 0 || !l.garrison() {
        return result;
    }
    result = host.write_i32(l.cost);
    if result != 0 {
        return result;
    }
    result = host.write_i32(l.upgrade);
    if result == 0 {
        result = host.write_bool(l.valid);
    }
    result
}

/// `Load`'s part after the base goal's: the container's and units' ids (resolved by `repair`), the distance, and
/// before 0.221 one point for both tiles (floored) then the destination, after it the destination and the two
/// tiles (the garrison's cost, upgrade and valid flag); the first failing status.
pub fn load(
    goal: GoalId,
    kind: u8,
    major: u32,
    minor: u32,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut id = u32::MAX;
    let mut result = host.read_u32(&mut id);
    set_container(host, goal, kind, Held::Saved(id), sim_world);
    if result == 0 {
        let mut count = 0u32;
        result = host.read_u32(&mut count);
        if result == 0 {
            clear_units(goal, host, sim_world);
            let mut l = state_or(host, goal, kind, sim_world);
            for _ in 0..count {
                if result != 0 {
                    break;
                }
                let mut id = u32::MAX;
                result = host.read_u32(&mut id);
                if result == 0 {
                    l.unit_ids.push(id);
                }
            }
            if result == 0 {
                result = host.read_f32(&mut l.distance);
            }
            put_for(host, goal, l, sim_world);
        }
    }
    let mut l = state_or(host, goal, kind, sim_world);
    if major == 0 && minor < VERSION_TWO_TILES {
        if result == 0 {
            let mut point = [0.0f32; 2];
            result = load_point(&mut point, host);
            l.container_tile = (um_floor(point[0]), um_floor(point[1]));
            l.unit_tile = l.container_tile;
            if result == 0 {
                result = load_point(&mut l.destination, host);
            }
        }
    } else if result == 0 {
        result = load_point(&mut l.destination, host);
        if result == 0 {
            result = load_tile(&mut l.container_tile, host);
            if result == 0 {
                result = load_tile(&mut l.unit_tile, host);
            }
        }
    }
    if result == 0 && l.garrison() {
        result = host.read_i32(&mut l.cost);
        if result == 0 {
            result = host.read_i32(&mut l.upgrade);
            if result == 0 {
                result = host.read_bool(&mut l.valid);
            }
        }
    }
    put_for(host, goal, l, sim_world);
    result
}

/// `RepairPointers`: the container from its id (the unit's complex unit, referenced) and the units found (their
/// complex units, added); 3 and no container when it is gone. The ids are forgotten.
pub fn repair(goal: GoalId, kind: u8, host: &mut dyn LoadHost, sim_world: &mut crate::World) -> i32 {
    host.restore_manifest(goal, kind, sim_world)
}

/// New and saved manifests only acquire references. No unit destruction or callbacks
/// can occur between publishing the container and adding its passengers.
pub(super) struct ManifestKey {
    pub(super) goal: GoalId,
    pub(super) kind: u8,
}

trait ManifestLinks {
    fn resolve(&mut self, id: u32) -> Option<UnitHandle>;
    fn install(&mut self, goal: GoalId, state: Load);
    fn retain(&mut self, unit: UnitHandle);
    fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle);
}

impl ManifestLinks for crate::World {
    fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
        super::rust_goal::saved_complex(self, id)
    }
    fn install(&mut self, goal: GoalId, state: Load) {
        Edit::Replace(state).apply_in(self.goals_mut(), goal);
    }
    fn retain(&mut self, unit: UnitHandle) {
        if let Some(id) = self.units().id_of_handle(unit) {
            self.units_mut().add_holder(id);
        }
    }
    fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle) {
        if let GoalEffect::Reference(handle) =
            (Edit::Add { kind: manifest.kind, unit }).apply_in(self.goals_mut(), manifest.goal)
        {
            self.retain(handle);
        }
    }
}

impl super::goal_obj::GoalMutation for ManifestKey {
    type Pending = i32;
    fn prepare_in(self, world: &mut crate::World) -> i32 {
        let load = state_in(world, self.goal).map(Arc::unwrap_or_clone).unwrap_or_else(|| Load::empty(self.kind));
        self.link(load, world)
    }
}

impl ManifestKey {
    fn link(self, mut load: Load, links: &mut impl ManifestLinks) -> i32 {
        let ids = std::mem::take(&mut load.unit_ids);
        let Some(container) = links.resolve(load.container.saved_id()) else {
            load.container = Held::None;
            links.install(self.goal, load);
            return 3;
        };
        load.container = Held::Object(container);
        links.install(self.goal, load);
        links.retain(container);
        for id in ids {
            if let Some(unit) = links.resolve(id) {
                links.board(&self, unit);
            }
        }
        0
    }
}

pub(super) enum ManifestRead {
    Clone,
    Checksum,
    Location,
    Unit,
    Fields,
}

impl ManifestRead {
    pub(super) fn for_action(op: GoalAction) -> Option<Self> {
        Some(match op {
            GoalAction::Clone => Self::Clone,
            GoalAction::Checksum => Self::Checksum,
            GoalAction::Location => Self::Location,
            GoalAction::LoadUnitAt => Self::Unit,
            GoalAction::LoadFields => Self::Fields,
            _ => return None,
        })
    }
    pub(super) fn run(
        self,
        l: &Load,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn LoadHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match self {
            Self::Clone => {
                io.goal = Some(clone_order(l, args.copy(), host, sim_world));
                0
            }
            Self::Checksum => manifest_checksum(l, host, sim_world),
            Self::Location => {
                io.f[..3].copy_from_slice(&l.destination);
                0
            }
            Self::Unit => UnitHandle::opt_u64(l.units.get(args.index()).copied()) as i64,
            Self::Fields => {
                io.i[..6].copy_from_slice(&[
                    i64::from(l.container_tile.0),
                    i64::from(l.container_tile.1),
                    i64::from(l.unit_tile.0),
                    i64::from(l.unit_tile.1),
                    i64::from(l.valid),
                    l.units.len() as i64,
                ]);
                UnitHandle::opt_u64(l.container()) as i64
            }
        }
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
#[allow(clippy::too_many_arguments)]
pub fn body(
    op: GoalAction,
    kind: u8,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = ManifestRead::for_action(op) {
        let fallback = if op == GoalAction::Clone { GOAL_LOAD_TRANSPORT } else { kind };
        let state = state(host, goal, sim_world).unwrap_or_else(|| Load::empty(fallback).into());
        return read.run(&state, args, io, host, sim_world);
    }
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::LoadNewEmpty, _) => put_for(host, goal, Load::empty(kind), sim_world),
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),

        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),

        (GoalAction::Destination, Some(unit)) => {
            let mut out = [io.f[0], io.f[1], io.f[2]];
            destination(goal, unit, &mut out, host, sim_world);
            io.f[..3].copy_from_slice(&out);
        }
        (GoalAction::StartAction, _) => return ACTION_PREPARE_TO_MOVE,
        (GoalAction::MaxPathAttempts, _) => return 6,
        (GoalAction::Suits, _) => return 1,
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Start, Some(unit)) => start(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, kind, major, minor, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, kind, host, sim_world)),
        (GoalAction::Evaluate, Some(unit)) => return i64::from(evaluate(goal, unit, args.event(), host, sim_world)),
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, owner] = args.replace();
            replace_unit(goal, old, new, owner, host, sim_world);
        }
        (GoalAction::AddCreatedUnit | GoalAction::LoadAddUnit, Some(unit)) => {
            add_unit(goal, kind, unit, host, sim_world)
        }
        (GoalAction::Abandon, Some(unit)) => abandon(goal, unit, host, sim_world),

        // Suits: true; SetOwner: the base's (empty)
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::rust_goal::*;
    use std::collections::BTreeMap as Map;

    /// Units by handle (their class and own fields, locations, tiles), the goals of each unit and a log.
    #[derive(Default)]
    struct World {
        log: Vec<String>,
        text: String,
        file: Vec<String>,
        reads: Vec<String>,
        classes: Map<UnitHandle, LoadClass>,
        units: Map<UnitHandle, LoadUnit>,
        locations: Map<UnitHandle, [f32; 3]>,
        tiles: Map<UnitHandle, (i64, i64)>,
        commands: Map<UnitHandle, i64>,
        goals: Map<UnitHandle, (GoalId, i64)>,
        refs: Map<UnitHandle, i64>,
        transport: bool,
        can_load: bool,
        blocked: bool,
        garrison_ok: bool,
        cargo_result: i64,
        upgrade: (bool, i32, bool),
        random: ee_base::random::RandomStream,
        animation: i64,
        same_player: bool,
        queued_kind: i64,
        next_goal: u32,
    }
    const C: UnitHandle = UnitHandle::fixture(0xc00);
    const U1: UnitHandle = UnitHandle::fixture(0x100);
    const U2: UnitHandle = UnitHandle::fixture(0x200);
    const U3: UnitHandle = UnitHandle::fixture(0x300);

    impl World {
        fn boarding_sample(&mut self, handle: UnitHandle, sim_world: &crate::World) -> Option<([f32; 3], Tile)> {
            let (x, y) = self.unit_tile(handle, sim_world);
            Some((self.unit_location(handle, sim_world), (x as i32, y as i32)))
        }

        pub(crate) fn find_unit(&mut self, id: u32, _complex: bool) -> Option<UnitHandle> {
            if id == u32::MAX || id == 0x0200_0099 {
                None
            } else {
                UnitHandle::from_u64(u64::from(id & 0xff_ffff) << 8)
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
            (u.raw() >> 8) as u32 | 0x0200_0000
        }
        fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            self.tiles.get(&u).copied().unwrap_or((0, 0))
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

        fn unit_position(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            [0.0; 3]
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32 + 0.5, y as f32 + 0.5, 1.0]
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
        fn drop_path(&mut self, _u: UnitHandle) {}
        fn new_goal(&mut self, k: u8, a: bool, _sim_world: &mut crate::World) -> GoalId {
            self.log.push(format!("new goal {k} {a}"));
            self.next_goal += 1;
            GoalId::fixture(self.next_goal)
        }
        fn file_open(&mut self) -> bool {
            true
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(format!("u{v}"));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(format!("i{v}"));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(format!("b{}", u8::from(v)));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0)[1..].parse().unwrap();
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0)[1..].parse().unwrap();
            0
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = &self.reads.remove(0)[1..] == "1";
            0
        }
        fn append(&mut self, t: &str) {
            self.text.push_str(t);
        }
        fn append_class_name(&mut self, u: UnitHandle, _sim_world: &crate::World) {
            self.text.push_str(&format!("class{u:x}"));
        }
    }

    impl ManifestLinks for (&mut World, &mut crate::World) {
        fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
            self.0.find_unit(id, false)
        }
        fn install(&mut self, goal: GoalId, state: Load) {
            put_for(self.0, goal, state, self.1);
        }
        fn retain(&mut self, unit: UnitHandle) {
            self.0.reference(unit, self.1);
        }
        fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle) {
            add_unit(manifest.goal, manifest.kind, unit, self.0, self.1);
        }
    }
    impl LoadHost for World {
        fn restore_manifest(&mut self, goal: GoalId, kind: u8, sim_world: &mut crate::World) -> i32 {
            ManifestKey { goal, kind }.link(state_or(self, goal, kind, sim_world), &mut (self, sim_world))
        }
        fn load_class(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> LoadClass {
            u.and_then(|u| self.classes.get(&u)).copied().unwrap_or_default()
        }
        fn load_unit(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> LoadUnit {
            u.and_then(|u| self.units.get(&u)).copied().unwrap_or_default()
        }
        fn unit_location(&mut self, u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            self.locations.get(&u).copied().unwrap_or([0.0; 3])
        }
        fn boarding_line(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> Option<(Tile, Tile)> {
            state(self, goal, sim_world)?.boarding_line(unit, |handle| self.boarding_sample(handle, sim_world))
        }
        fn line_blocked(&mut self, f: Tile, t: Tile, _sim_world: &crate::World) -> bool {
            self.log.push(format!("line {f:?} {t:?}"));
            self.blocked
        }
        fn transport_kind(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
            i64::from(self.transport)
        }
        fn can_load(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> bool {
            self.log.push(format!("can load {c:x} {u:x}"));
            self.transport && self.can_load
        }
        fn boarding_location(
            &mut self,
            u: UnitHandle,
            c: UnitHandle,
            l: [f32; 3],
            out: &mut [f32; 3],
            _sim_world: &crate::World,
        ) {
            self.log.push(format!("boarding {u:x} {c:x} {l:?}"));
            *out = [l[0] + 1.0, l[1], l[2]];
        }
        fn pick_tile_near(
            &mut self,
            u: UnitHandle,
            c: UnitHandle,
            out: &mut [f32; 3],
            _sim_world: &crate::World,
        ) -> bool {
            self.log.push(format!("pick {u:x} {c:x}"));
            *out = [7.0, 7.0, 0.0];
            !self.blocked
        }
        fn rendezvous_tiles(
            &mut self,
            c: Option<UnitHandle>,
            units: &[UnitHandle],
            base: bool,
            tiles: &mut [Tile; 2],
            _sim_world: &crate::World,
        ) {
            let units: Vec<_> = units.iter().map(|unit| unit.raw()).collect();
            self.log.push(format!("rendezvous {c:x} {units:x?} {base}", c = UnitHandle::opt_u64(c)));
            *tiles = [(30, 31), (32, 33)];
        }
        fn center_offset(&mut self, _c: UnitHandle, p: &mut [f32; 2], _sim_world: &mut crate::World) {
            p[0] += 0.5;
            p[1] += 1.5;
        }
        fn garrison_plan(
            &mut self,
            container: Option<UnitHandle>,
            sim_world: &crate::World,
        ) -> (LoadClass, Option<(i32, bool)>) {
            let class = self.load_class(container, sim_world);
            self.log.push(format!("upgrade of {}", class.garrison_technology));
            let (node, upgrade, available) = self.upgrade;
            (class, node.then_some((upgrade, available)))
        }
        fn contains_passenger(&mut self, u: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool {
            self.log.push(format!("goal of {u:x} false"));
            self.goals.get(&u).is_some_and(|&(goal, kind)| is_load(kind as u8) && has_unit(goal, unit, sim_world))
        }
        fn remove_passenger(
            &mut self,
            u: UnitHandle,
            unit: UnitHandle,
            current_kind: Option<u8>,
            sim_world: &mut crate::World,
        ) {
            self.log.push(format!("goal of {u:x} {}", current_kind.is_some()));
            if let Some(&(goal, kind)) = self.goals.get(&u) {
                if current_kind.map_or_else(|| is_load(kind as u8), |k| i64::from(k) == kind) {
                    remove_unit(goal, unit, self, sim_world);
                }
            }
        }
        fn replacement(
            &mut self,
            _: UnitHandle,
            _: Option<UnitHandle>,
            check_queue: Option<UnitHandle>,
            _sim_world: &crate::World,
        ) -> Replacement {
            if check_queue.is_some() && self.queued_kind == i64::from(GOAL_LOAD_GARRISON) {
                Replacement::ClearGarrison
            } else if self.same_player {
                Replacement::SamePlayer
            } else {
                Replacement::OtherPlayer
            }
        }
        fn clear_goals(&mut self, u: UnitHandle, i: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("clear {u:x} {i}"));
        }
        fn holder(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> Option<UnitHandle> {
            None
        }
        fn deposit(&mut self, u: UnitHandle, c: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!("deposit {u:x} {c:x}", c = UnitHandle::opt_u64(c)));
        }
        fn garrison_unit(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> bool {
            self.log.push(format!("garrison {c:x} {u:x}"));
            self.garrison_ok
        }
        fn load_cargo(&mut self, c: UnitHandle, u: UnitHandle, _sim_world: &mut crate::World) -> i64 {
            self.log.push(format!("cargo {c:x} {u:x}"));
            self.cargo_result
        }
        fn carried(&mut self, c: UnitHandle, u: UnitHandle, garrison: bool, sim_world: &crate::World) -> bool {
            self.load_unit(Some(c), sim_world).hit_points > 0
                && if garrison { self.hit_points(u, sim_world) <= 0 } else { u == U1 }
        }
        fn play_sound(&mut self, u: UnitHandle, s: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("sound {u:x} {s:#x}"));
        }
        fn loading_action(
            &mut self,
            goal: GoalId,
            unit: UnitHandle,
            sim_world: &mut crate::World,
        ) -> Option<LoadingAction> {
            let load = state(self, goal, sim_world)?;
            let command = self.unit_command(unit, sim_world);
            if LoadingAction::waiting(command) {
                self.set_physics_action(unit, 3);
                self.log.push("read animation".into());
                return (!matches!(self.animation, 7 | 8))
                    .then(|| LoadingAction::Animate(waiting_animation(self.random.generate(), || false)));
            }
            LoadingAction::prepare(
                load,
                command,
                |l| l.boarding_line(unit, |handle| self.boarding_sample(handle, sim_world)),
                |unit, index| {
                    Some(crate::units::uu_body::Replacement {
                        unit: Some(unit),
                        class: crate::ids::UnitClassHandle::from_u64(index as u64),
                        player: 0,
                    })
                },
            )
        }
        fn replace_class(&mut self, r: crate::units::uu_body::Replacement, _sim_world: &mut crate::World) {
            self.log.push(format!(
                "replace {:x} {}",
                crate::ids::UnitHandle::opt_u64(r.unit),
                crate::ids::UnitClassHandle::opt_u64(r.class) as i32
            ));
        }
        fn hit_points(&mut self, u: UnitHandle, _sim_world: &crate::World) -> i32 {
            self.units.get(&u).map_or(0, |x| x.hit_points)
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.file.push(format!("f{v}"));
            0
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0)[1..].parse().unwrap();
            0
        }
    }

    fn world() -> World {
        let mut w = World { garrison_ok: true, animation: 3, next_goal: 0x9000, ..Default::default() };
        w.classes.insert(
            C,
            LoadClass {
                garrison_capacity: 5,
                transport_capacity: 10,
                garrison_technology: 77,
                unit_type: 0x29,
                tile_size: 3,
                load_range: 2.5,
                ..Default::default()
            },
        );
        w.units.insert(C, LoadUnit { hit_points: 100, garrison_count: 1, cargo_room: 4, ..Default::default() });
        for (u, x) in [(U1, 10.0f32), (U2, 11.0), (U3, 40.0)] {
            w.classes.insert(u, LoadClass { weight: 2, inner_sphere: 1.0, can_garrison: true, ..Default::default() });
            w.units.insert(u, LoadUnit { hit_points: 20, ..Default::default() });
            w.locations.insert(u, [x, 10.0, 0.0]);
            w.tiles.insert(u, (x as i64, 10));
        }
        w.locations.insert(C, [12.0, 10.0, 0.0]);
        w.tiles.insert(C, (12, 10));
        w
    }

    #[test]
    fn container_departure_matches_the_order_generation_and_detaches_before_release() {
        use crate::units::dop_records::RecordUpdate;
        let mut w = crate::World::new();
        let active = w.goals_mut().alloc(GOAL_LOAD_TRANSPORT, false, 0);
        let current = w.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0);
        for (id, kind) in [(active, GOAL_LOAD_TRANSPORT), (current, GOAL_LOAD_GARRISON)] {
            let mut state = Load::empty(kind);
            state.units = vec![U1, U2];
            w.goals_mut().set_kind_state(id, GoalKind::Load(state.into()));
        }
        let mut container = Box::new(crate::world::Unit::new(true));
        container.complex.mActiveGoal = Some(active);
        container.complex.mGoalState = Some(current);
        let (_, handle) = w.units_mut().insert(container, false);
        let leave = |world: &mut crate::World, current_kind| {
            RemovePassenger { unit: U1, current_kind }.apply(world, UnitHandle::from_u64(handle).unwrap())
        };
        assert!(matches!(leave(&mut w, Some(GOAL_LOAD_TRANSPORT)), GoalEffect::Done));
        assert!(contains_in(&w, current, U1));
        assert!(matches!(leave(&mut w, Some(GOAL_LOAD_GARRISON)), GoalEffect::Release(U1)));
        assert!(!contains_in(&w, current, U1));
        assert!(contains_in(&w, active, U1));
        assert!(matches!(leave(&mut w, None), GoalEffect::Release(U1)));
        assert!(matches!(leave(&mut w, None), GoalEffect::Done));
        assert!(contains_in(&w, active, U2));
        w.goals_mut().remove(active);
        let replacement = w.goals_mut().alloc(GOAL_LOAD_TRANSPORT, false, 0);
        let mut state = Load::empty(GOAL_LOAD_TRANSPORT);
        state.units.push(U1);
        w.goals_mut().set_kind_state(replacement, GoalKind::Load(state.into()));
        assert!(matches!(leave(&mut w, None), GoalEffect::Done));
        assert!(contains_in(&w, replacement, U1));
    }

    #[test]
    fn saved_manifest_retains_each_passenger_once_in_file_order() {
        use crate::units::goal_obj::GoalMutation;
        let mut world = crate::World::new();
        let mut register = |saved| {
            let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
            let unit = world.units_mut().get_mut(key).unwrap();
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mComplexUnit = Some(key);
            world.unit_ids.register(saved, UnitHandle::from_u64(handle));
            (key, handle)
        };
        let (ship_id, ship) = register(1);
        let (first_id, first) = register(2);
        let (second_id, second) = register(3);
        let kind = GOAL_LOAD_TRANSPORT;
        let goal = world.goals_mut().alloc(kind, false, 0);
        let mut load = Load::empty(kind);
        load.container = Held::Saved(1);
        load.unit_ids = vec![3, 84, 2, 3];
        world.goals_mut().set_kind_state(goal, GoalKind::Load(load.into()));
        let keys = [ship_id, first_id, second_id];
        let counts = keys.map(|id| world.units().holders(id).unwrap());
        assert_eq!(ManifestKey { goal, kind }.prepare_in(&mut world), 0);
        let load = state_in(&world, goal).unwrap();
        assert_eq!(load.container, Held::of(UnitHandle::from_u64(ship)));
        assert_eq!(load.units, UnitHandle::known([second, first]));
        assert!(load.unit_ids.is_empty());
        assert_eq!(keys.map(|id| world.units().holders(id).unwrap()), counts.map(|count| count + 1));
    }

    #[test]
    fn passenger_scan_refreshes_after_replacement_and_rejects_a_retired_goal() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_LOAD_TRANSPORT, false, 0);
        for passengers in [vec![U2, U1], vec![U3]] {
            let mut load = Load::empty(GOAL_LOAD_TRANSPORT);
            load.units = passengers.clone();
            world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Load(load.into()));
            assert_eq!(passengers_in(&world, goal), passengers);
        }
        world.goals_mut().remove(goal);
        assert!(passengers_in(&world, goal).is_empty());
    }

    #[test]
    fn load_order_reads_one_manifest_and_ignores_retired_goals() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0);
        let mut load = Load::empty(GOAL_LOAD_GARRISON);
        load.valid = true;
        load.unit_tile = (-7, 14);
        world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Load(load.into()));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| order_fields(&owner, goal, sim_world)),
            (true, -7, 14)
        );
        owner.0.lock().unwrap().goals_mut().remove(goal);
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| order_fields(&owner, goal, sim_world)),
            (false, 0, 0)
        );
    }

    #[test]
    fn manifest_edits_preserve_saved_ids_and_reference_order() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let goal = GoalId::fixture(0x5050);
        let mut initial = Load::empty(GOAL_LOAD_TRANSPORT);
        initial.unit_ids = vec![111, 222];
        put(goal, initial, sim_world);
        add_unit(goal, GOAL_LOAD_TRANSPORT, U1, &mut w, sim_world);
        add_unit(goal, GOAL_LOAD_TRANSPORT, U1, &mut w, sim_world);
        add_unit(goal, GOAL_LOAD_TRANSPORT, U2, &mut w, sim_world);
        assert_eq!(w.refs[&U1], 1);
        let original = get(goal, sim_world).unwrap();
        assert!(Arc::ptr_eq(&original, &get(goal, sim_world).unwrap()));
        remove_unit(goal, U1, &mut w, sim_world);
        assert_eq!(original.units, [U1, U2]);
        assert!(!Arc::ptr_eq(&original, &get(goal, sim_world).unwrap()));
        remove_unit(goal, U1, &mut w, sim_world);
        assert_eq!(w.refs[&U1], 0);
        assert_eq!(get(goal, sim_world).unwrap().units, vec![U2]);
        clear_units(goal, &mut w, sim_world);
        assert_eq!(w.refs[&U2], 0);
        let l = get(goal, sim_world).unwrap();
        assert!(l.units.is_empty());
        assert_eq!(l.unit_ids, vec![111, 222]);
        destroy(goal, &mut w, sim_world);
    }

    #[test]
    fn creation_of_both_kinds() {
        let sim_world = &mut crate::World::new();
        // a garrison: the entrance point, (1.2 x 3)^2, a capitol with no upgrade node is valid at its capacity
        let mut w = world();
        let g = GoalId::fixture(0x5001);
        create(g, GOAL_LOAD_GARRISON, Some(C), &[U1, U2], &mut w, sim_world);
        let l = get(g, sim_world).unwrap();
        assert_eq!((l.container_tile, l.unit_tile), ((12, 10), (12, 10)));
        assert_eq!(l.destination, [12.5, 11.5, 0.0]);
        assert_eq!(l.distance, (3.0f32 * 1.2f32) * (3.0f32 * 1.2f32));
        assert_eq!((l.valid, l.upgrade, l.cost), (true, 0, 5));
        assert_eq!((w.refs[&C], w.refs[&U1], w.refs[&U2]), (1, 1, 1));
        // the upgrade node: the class taken, valid only when available
        w.upgrade = (true, 55, false);
        let g2 = GoalId::fixture(0x5002);
        create(g2, GOAL_LOAD_GARRISON, Some(C), &[], &mut w, sim_world);
        let l = get(g2, sim_world).unwrap();
        assert_eq!((l.valid, l.upgrade, l.cost), (false, 55, 0));
        // a small building: at least 2 (2 x 2)
        w.classes.get_mut(&C).unwrap().tile_size = 1;
        w.upgrade = (true, 56, true);
        let g3 = GoalId::fixture(0x5003);
        create(g3, GOAL_LOAD_GARRISON, Some(C), &[U1], &mut w, sim_world);
        let l = get(g3, sim_world).unwrap();
        assert_eq!((l.distance, l.valid, l.upgrade, l.cost), (4.0, true, 56, 5));
        // a transport: its class's tiles, ceil((2.5 + 0.5)^2) = 9; no units: the base rule, the range alone
        let t = GoalId::fixture(0x5004);
        w.log.clear();
        create(t, GOAL_LOAD_TRANSPORT, Some(C), &[U1, U2], &mut w, sim_world);
        assert_eq!(w.log, ["rendezvous c00 [100, 200] false"]);
        let l = get(t, sim_world).unwrap();
        assert_eq!((l.container_tile, l.unit_tile, l.distance, l.destination), ((30, 31), (32, 33), 9.0, [0.0; 3]));
        let t2 = GoalId::fixture(0x5005);
        w.log.clear();
        create(t2, GOAL_LOAD_TRANSPORT, Some(C), &[], &mut w, sim_world);
        assert_eq!(w.log, ["rendezvous c00 [] true"]);
        assert_eq!(get(t2, sim_world).unwrap().distance, 7.0);
        for x in [g, g2, g3, t, t2] {
            destroy(x, &mut w, sim_world);
        }
        assert!(w.refs.values().all(|r| *r == 0));
    }

    #[test]
    fn a_garrison_order_without_a_building_has_no_meeting_point() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = GoalId::fixture(0x5001);
        create(g, GOAL_LOAD_GARRISON, None, &[], &mut w, sim_world);
        assert_eq!(*get(g, sim_world).unwrap(), Load { distance: 4.0, ..Load::empty(GOAL_LOAD_GARRISON) });
        assert!(w.refs.values().all(|r| *r == 0));
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn the_unit_list_the_copy_and_the_texts() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = GoalId::fixture(0x5101);
        create(g, GOAL_LOAD_GARRISON, Some(C), &[U1, U1, U2], &mut w, sim_world);
        assert_eq!(get(g, sim_world).unwrap().units, [U1, U2]);
        let mut io = EeUnitsGoalIo::default();
        body(GoalAction::LoadAddUnit, GOAL_LOAD_GARRISON, g, GoalArgs::Unit(Some(U3)), &mut io, &mut w, sim_world);
        assert_eq!(get(g, sim_world).unwrap().units, [U1, U2, U3]);
        assert_eq!(
            body(GoalAction::LoadUnitAt, GOAL_LOAD_GARRISON, g, GoalArgs::Index(2), &mut io, &mut w, sim_world),
            U3.raw_u64() as i64
        );
        // the base goal's answers the classes keep: Suits true (a replaced building's goal follows it), 6 attempts
        assert_eq!(
            body(GoalAction::Suits, GOAL_LOAD_GARRISON, g, GoalArgs::Unit(Some(U2)), &mut io, &mut w, sim_world),
            1
        );
        assert_eq!(
            body(GoalAction::MaxPathAttempts, GOAL_LOAD_TRANSPORT, g, GoalArgs::None, &mut io, &mut w, sim_world),
            6
        );
        assert_eq!(
            body(GoalAction::LoadFields, GOAL_LOAD_GARRISON, g, GoalArgs::None, &mut io, &mut w, sim_world),
            C.raw_u64() as i64
        );
        assert_eq!(io.i[..6], [12, 10, 12, 10, 1, 3]);
        assert_eq!(load_unit_tile(crate::units::rust_goal::TEST_GOAL_OWNER, g, sim_world), [12, 10]);
        assert!(is_valid(crate::units::rust_goal::TEST_GOAL_OWNER, g, sim_world));
        // the copy: everything referenced again, the destination the container tile
        let copy = clone_order(&get(g, sim_world).unwrap(), true, &mut w, sim_world);
        let c = get(copy, sim_world).unwrap();
        assert_eq!((c.units.len(), c.destination, c.cost, c.valid), (3, [12.0, 10.0, 0.0], 5, true));
        assert_eq!((w.refs[&C], w.refs[&U1]), (2, 2));
        // the checksum: the destination's bits, 3 units, the tiles, the id, the distance's bits, valid, cost, upgrade
        let l = get(g, sim_world).unwrap();
        let mut want = 12.5f32.to_bits().wrapping_add(11.5f32.to_bits()).wrapping_add(3);
        want = want.wrapping_add(12 + 10 + 12 + 10).wrapping_add(0x0200_000c).wrapping_add(l.distance.to_bits());
        want = want.wrapping_add(1 + 5);
        assert_eq!(checksum(g, &mut w, sim_world), i64::from(want as i32));
        w.text.clear();
        debug_line(g, &mut w, sim_world);
        debug_text(g, &mut w, sim_world);
        assert_eq!(
            w.text,
            "Load GarrisonLoad Garrison - Part of:Container: classc00, (12,10)\nPassengers: 3\nclass100 at 10,10\n\
             class200 at 11,10\nclass300 at 40,10\nContainerRendezvous:(12,10)\nLoadableUnitRendezvous:(12,10)\n\
             MinLoadingDistance:12.9600\n"
        );
        w.text.clear();
        dump(g, &mut w, sim_world);
        assert!(w.text.starts_with(
            "OUT OF SYNCH DUMP:  EEUGLoadGarrison - Garrison upgrade is 0\n\
             OUT OF SYNCH DUMP:  EEUGLoadGarrison - Garrison Cost is 5\n\
             OUT OF SYNCH DUMP:  EEUGLoadGarrison - Is Valid is 1\n\
             OUT OF SYNCH DUMP:  EEUGLoadContainer - Actual Destination X: 12.500000\n"
        ));
        assert!(w.text.contains("Container Unit ID is #0200000c\n"));
        assert!(w.text.ends_with("Minimum Loading Distance Squared is 12.960001\n"));
        destroy(g, &mut w, sim_world);
        destroy(copy, &mut w, sim_world);
        assert!(w.refs.values().all(|r| *r == 0));
    }

    #[test]
    fn steps_triggers_and_loading() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let t = GoalId::fixture(0x5201);
        w.transport = true;
        w.can_load = true;
        create(t, GOAL_LOAD_TRANSPORT, Some(C), &[U1, U2, U3], &mut w, sim_world);
        // loadable: 10 -> 12 (4 <= 9) with a clear line; U3 is too far (784)
        w.log.clear();
        assert!(is_loadable(t, U1, &mut w, sim_world));
        assert_eq!(w.log, ["line (10, 10) (12, 10)"]);
        assert!(!is_loadable(t, U3, &mut w, sim_world));
        // the triggers
        assert!(evaluate(t, U1, TRIGGER_GOAL_IS_LOAD_CONTAINER, &mut w, sim_world));
        assert!(evaluate(t, U1, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert!(!evaluate(t, C, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert!(evaluate(t, U1, EVENT_CARRIED, &mut w, sim_world));
        assert!(!evaluate(t, U2, EVENT_CARRIED, &mut w, sim_world));
        assert!(!evaluate(t, U1, TRIGGER_CONTAINER_IS_FULL, &mut w, sim_world));
        assert!(evaluate(t, U1, TRIGGER_MORE_LOADABLE_UNITS_TO_PICK_UP, &mut w, sim_world));
        assert!(!evaluate(t, U1, TRIGGER_EXTRA_LOADABLE_UNITS_BUMPED, &mut w, sim_world));
        assert!(!evaluate(t, U1, TRIGGER_CONTAINER_IS_DEAD, &mut w, sim_world));
        assert!(evaluate(t, U1, TRIGGER_CONTAINER_HAS_LOST_GOAL, &mut w, sim_world));
        w.goals.insert(C, (t, i64::from(GOAL_LOAD_TRANSPORT)));
        assert!(!evaluate(t, U1, TRIGGER_CONTAINER_HAS_LOST_GOAL, &mut w, sim_world));
        // the rendezvous: (10 - 32)^2 + (10 - 33)^2 > 1
        assert!(evaluate(t, U1, TRIGGER_HAVE_NOT_REACHED_RENDEZVOUS_POINT, &mut w, sim_world));
        assert!(evaluate(t, U1, TRIGGER_UNIT_FACING_NOT_REQUIRED, &mut w, sim_world));
        // the destinations: the container its tile; a loadable unit stays; another boards at the class's spot
        let mut out = [0.0f32; 3];
        w.log.clear();
        destination(t, C, &mut out, &mut w, sim_world);
        assert_eq!(out, [30.5, 31.5, 1.0]);
        destination(t, U1, &mut out, &mut w, sim_world);
        assert_eq!(out, [10.0, 10.0, 0.0]);
        destination(t, U3, &mut out, &mut w, sim_world);
        assert_eq!(out, [33.5, 33.5, 1.0]);
        assert_eq!(get(t, sim_world).unwrap().destination, out);
        assert_eq!(w.log.last().unwrap(), "tell 300 [33.5, 33.5, 1.0]");
        // Reject distant units before tracing. A blocked line keeps the passenger listed.
        w.commands.insert(U3, ACTION_LOAD_INTO_CONTAINER);
        w.log.clear();
        step(t, U3, &mut w, sim_world);
        assert!(w.log.is_empty());
        w.commands.insert(U1, ACTION_LOAD_INTO_CONTAINER);
        w.blocked = true;
        step(t, U1, &mut w, sim_world);
        assert_eq!(w.log, ["line (10, 10) (12, 10)"]);
        assert!(has_unit(t, U1, sim_world));
        w.blocked = false;
        // the load: the unit leaves the container's own goal, boards, the sound
        w.log.clear();
        step(t, U1, &mut w, sim_world);
        assert_eq!(w.log, ["line (10, 10) (12, 10)", "goal of c00 true", "cargo c00 100", "sound c00 0x183"]);
        assert!(!has_unit(t, U1, sim_world), "the container's goal (this one) dropped it");
        // refused: idle
        w.cargo_result = CARGO_REFUSED;
        add_unit(t, GOAL_LOAD_TRANSPORT, U1, &mut w, sim_world);
        w.goals.clear();
        w.log.clear();
        step(t, U1, &mut w, sim_world);
        assert_eq!(w.log[2..], ["cargo c00 100".to_string(), "start 100 5000".to_string()]);
        // giving up: off both goals; waiting: the animation by the draw
        w.commands.insert(U2, ACTION_CANNOT_REACH_CONTAINER);
        step(t, U2, &mut w, sim_world);
        assert!(!has_unit(t, U2, sim_world));
        w.commands.insert(U3, ACTION_WAIT_FOR_TRANSPORT);
        w.log.clear();
        w.random.set_seed(1);
        step(t, U3, &mut w, sim_world);
        assert_eq!(w.log, ["physics 300 3", "read animation", "animation 300 7"]);
        assert_eq!(w.random.seed(), ee_base::random::URandom::new(1).next_in_series());
        w.random.set_seed(8000);
        w.log.clear();
        step(t, U3, &mut w, sim_world);
        assert_eq!(w.log, ["physics 300 3", "read animation", "animation 300 8"]);
        let seed = w.random.seed();
        assert_eq!(seed, ee_base::random::URandom::new(8000).next_in_series());
        for animation in [7, 8] {
            w.animation = animation;
            w.log.clear();
            step(t, U3, &mut w, sim_world);
            assert_eq!(w.log, ["physics 300 3", "read animation"]);
            assert_eq!(w.random.seed(), seed);
        }
        // bumped when full
        w.units.get_mut(&C).unwrap().cargo_room = 0;
        w.commands.insert(U3, ACTION_BUMP_EXTRA_LOADABLE_UNITS);
        step(t, U3, &mut w, sim_world);
        assert_eq!(get(t, sim_world).unwrap().units.len(), 0);
        destroy(t, &mut w, sim_world);
        assert!(w.refs.values().all(|r| *r == 0));

        // a garrison: cost met idles; the upgrade replaces the building; its triggers
        let g = GoalId::fixture(0x5202);
        w.upgrade = (true, 61, true);
        create(g, GOAL_LOAD_GARRISON, Some(C), &[U1], &mut w, sim_world);
        w.commands.insert(U1, ACTION_LOAD_INTO_CONTAINER);
        w.log.clear();
        step(g, U1, &mut w, sim_world);
        assert_eq!(
            w.log,
            ["line (10, 10) (12, 10)", "goal of c00 true", "deposit 100 c00", "garrison c00 100", "sound c00 0x86"]
        );
        w.garrison_ok = false;
        w.log.clear();
        step(g, U1, &mut w, sim_world);
        assert_eq!(w.log[3..], ["garrison c00 100".to_string(), "start 100 5000".to_string()]);
        w.commands.insert(C, ACTION_GARRISON_UPGRADE);
        w.log.clear();
        step(g, C, &mut w, sim_world);
        assert_eq!(w.log, ["replace c00 61"]);
        assert!(!evaluate(g, U1, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world), "upgrading");
        w.commands.insert(C, 0);
        assert!(evaluate(g, U1, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert!(!evaluate(g, U1, TRIGGER_GARRISON_COST_MET, &mut w, sim_world));
        assert!(evaluate(g, U1, TRIGGER_GOAL_IS_LOAD_GARRISON, &mut w, sim_world));
        assert!(!evaluate(g, U1, TRIGGER_NO_MORE_WAYPOINTS, &mut w, sim_world));
        assert!(!evaluate(g, U1, EVENT_CARRIED, &mut w, sim_world));
        // the start: a living unit
        w.log.clear();
        start(g, U1, &mut w, sim_world);
        w.units.get_mut(&U1).unwrap().hit_points = 0;
        start(g, U1, &mut w, sim_world);
        assert_eq!(w.log, ["start 100 8000"]);
        destroy(g, &mut w, sim_world);
    }

    #[test]
    fn replacing_units() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let t = GoalId::fixture(0x5301);
        create(t, GOAL_LOAD_TRANSPORT, Some(C), &[U1, U2], &mut w, sim_world);
        // another player: the listed unit is only dropped
        replace_unit(t, Some(U1), Some(U3), None, &mut w, sim_world);
        assert_eq!(get(t, sim_world).unwrap().units, [U2]);
        w.same_player = true;
        replace_unit(t, Some(U2), Some(U1), None, &mut w, sim_world);
        assert_eq!(get(t, sim_world).unwrap().units, [U1]);
        replace_unit(t, Some(C), Some(UnitHandle::fixture(0xd00)), None, &mut w, sim_world);
        assert_eq!(get(t, sim_world).unwrap().container, Held::Object(UnitHandle::fixture(0xd00)));
        destroy(t, &mut w, sim_world);
        // the garrison: a unit whose next goal is a garrison clears it instead
        let g = GoalId::fixture(0x5302);
        create(g, GOAL_LOAD_GARRISON, Some(C), &[U1], &mut w, sim_world);
        w.queued_kind = i64::from(GOAL_LOAD_GARRISON);
        w.log.clear();
        replace_unit(g, Some(C), Some(UnitHandle::fixture(0xd00)), Some(U1), &mut w, sim_world);
        assert_eq!(w.log, ["clear 100 1"]);
        assert_eq!(get(g, sim_world).unwrap().container, Held::Object(C));
        w.queued_kind = -1;
        w.tiles.insert(UnitHandle::fixture(0xd00), (50, 60));
        replace_unit(g, Some(C), Some(UnitHandle::fixture(0xd00)), Some(U1), &mut w, sim_world);
        let l = get(g, sim_world).unwrap();
        assert_eq!((l.container, l.container_tile), (Held::Object(UnitHandle::fixture(0xd00)), (50, 60)));
        destroy(g, &mut w, sim_world);
        assert_eq!(w.refs[&C], 0);
        assert!(w.refs.values().all(|r| *r == 0));
    }

    #[test]
    fn save_load_repair_by_version() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let g = GoalId::fixture(0x5401);
        create(g, GOAL_LOAD_GARRISON, Some(C), &[U1, U2], &mut w, sim_world);
        assert_eq!(save(g, &mut w, sim_world), 0);
        assert_eq!(
            w.file,
            [
                "u33554444",
                "u2",
                "u33554433",
                "u33554434",
                "f12.960001",
                "f12.5",
                "f11.5",
                "f0",
                "i12",
                "i10",
                "i12",
                "i10",
                "i5",
                "i0",
                "b1"
            ]
        );
        let other = GoalId::fixture(0x5402);
        put(other, Load::empty(GOAL_LOAD_GARRISON), sim_world);
        w.reads = w.file.clone();
        assert_eq!(load(other, GOAL_LOAD_GARRISON, 0, 0x10c, &mut w, sim_world), 0);
        assert!(w.reads.is_empty());
        assert_eq!(repair(other, GOAL_LOAD_GARRISON, &mut w, sim_world), 0);
        let (a, b) = (get(g, sim_world).unwrap(), get(other, sim_world).unwrap());
        assert_eq!(a, b);
        // before 0.221: one point (floored) for both tiles, then the destination
        let old = GoalId::fixture(0x5403);
        put(old, Load::empty(GOAL_LOAD_TRANSPORT), sim_world);
        w.reads = ["u33554444", "u1", "u33554433", "f4", "f-2.5", "f7.25", "f1", "f2", "f3"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(load(old, GOAL_LOAD_TRANSPORT, 0, 0xdc, &mut w, sim_world), 0);
        let l = get(old, sim_world).unwrap();
        assert_eq!((l.container_tile, l.unit_tile, l.destination), ((-3, 7), (-3, 7), [1.0, 2.0, 3.0]));
        assert_eq!(l.unit_ids, [0x0200_0001]);
        // a container gone: 3, none, the ids forgotten
        let gone = GoalId::fixture(0x5404);
        put(gone, Load::empty(GOAL_LOAD_TRANSPORT), sim_world);
        w.reads =
            ["u33554585", "u0", "f1", "f0", "f0", "f0", "i0", "i0", "i0", "i0"].iter().map(|s| s.to_string()).collect();
        assert_eq!(load(gone, GOAL_LOAD_TRANSPORT, 0, 0x10c, &mut w, sim_world), 0);
        assert_eq!(repair(gone, GOAL_LOAD_TRANSPORT, &mut w, sim_world), 3);
        assert_eq!(get(gone, sim_world).unwrap().container, Held::None);
        // a short file: the failing status
        w.reads = vec!["u33554444".into()];
        assert_eq!(load(gone, GOAL_LOAD_TRANSPORT, 0, 0x10c, &mut w, sim_world), 5);
        for x in [g, other, old, gone] {
            destroy(x, &mut w, sim_world);
        }
    }
}
