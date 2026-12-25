//! The load goals whole in Rust (RUST_PLAN R5b.4, the eighteenth round): `EEUGLoadContainer` and its two classes,
//! `EEUGLoadTransport` (`kGoalLoadTransport`: units boarding a transport) and `EEUGLoadGarrison` (`kGoalLoadGarrison`:
//! units garrisoning a building, which may then upgrade). Their state (the container, the units to load, the ids
//! between `Load` and `RepairPointers`, the destination, the two rendezvous tiles, the squared loading distance; the
//! garrison's upgrade, cost and valid flag) and every body (the constructors' tile and distance work, `GetDestination`,
//! `Step`, the triggers, `LoadUnit`, `ReplaceUnit`, `Abandon`, the copies, the checksum, the texts, `Save`, `Load`,
//! `RepairPointers`) by the goal's object. A load goal is a goal of either kind over the goals' host (rust_goal.rs);
//! the transport classes' tile searches and tests, the garrison and cargo calls, the deposit, the upgrade's
//! replacement, the tech tree's upgrade lookup and the sounds are host operations.
//!
//! Determinism (RUST_PLAN 2.1): the distances are the original's `f32` expressions (`DistanceSquaredTo`: y
//! difference first, then `dx * dx + dy * dy`; `DistanceSquaredToTile`: x part first, the tile converted to `float`);
//! the transport's loading distance is `UMCeil(UMSquare((float)((double)range + (double)half_sphere)))`, `UMCeil` and
//! `UMFloor` over `lrintf`; the waiting animation's draw is the physics generator's, made where the original made it.

mod manifest;
mod saved;

use crate::ids::TechnologyId;
use crate::ids::{ClassId, GoalId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::EEUnitTriggerID;
use crate::units::goal_obj::GoalOrder;
use crate::units::physics::lrintf;
use crate::units::rust_goal::GoalHost;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, Held};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use crate::units::rust_goal::{GoalEffect, GoalUpdate};
use crate::world::goal::GoalKind;
use ee_data::known;
use std::sync::Arc;

#[cfg(test)]
use manifest::has_unit;
pub(crate) use manifest::AddPassengers;
use manifest::{
    add_unit, clear_units, free_capacity, garrison_initialize, has_unit_for, is_load, is_loadable, remaining_load,
    remove_unit, set_container,
};
pub(super) use manifest::{apply_references, contains_in, passengers_of, Edit, NewManifest, RemovePassenger};
#[cfg(test)]
use manifest::{transport_distance, transport_rendezvous};
use saved::ManifestLinks;
pub use saved::{checksum, debug_line, dump, load, repair, save};
pub(super) use saved::{checksum_of, ManifestKey, ManifestRead};

/// `LoadableUnitLoaded`, which scripts write for the number of `GarrisonUpgrade`: the garrison's "building alive,
/// unit dead", the transport's "transport alive and carrying the unit"
const EVENT_CARRIED: EEUnitTriggerID = EEUnitTriggerID::kTriggerGarrisonUpgrade;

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
    pub(super) kind: EEUnitGoalKind,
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
    pub(super) upgrade: Option<ClassId>,
    pub(super) cost: i32,
    pub(super) valid: bool,
}

impl Load {
    /// The unit type that the building becomes, as saves and checksums have it: 0 for none.
    pub(super) fn upgrade_number(&self) -> i32 {
        self.upgrade.map_or(0, |class| class.raw().into())
    }

    /// The unit type of a saved number, the reverse of [`Self::upgrade_number`].
    pub(super) fn upgrade_from_number(number: i32) -> Option<ClassId> {
        ClassId::from_record(number).filter(|&class| class != ClassId::default())
    }

    pub(super) fn empty(kind: EEUnitGoalKind) -> Load {
        Load {
            kind,
            container: Held::None,
            units: Vec::new(),
            unit_ids: Vec::new(),
            destination: [0.0; 3],
            container_tile: (0, 0),
            unit_tile: (0, 0),
            distance: 0.0,
            upgrade: None,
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
            Some((view.location_in(world), rts.tile_or_far().into()))
        })
    }

    fn garrison(&self) -> bool {
        self.kind == EEUnitGoalKind::kGoalLoadGarrison
    }
}

/// A manifest is immutable for the lifetime of an operation. Reentrant
/// edits publish a new manifest before issuing any reference callbacks.
pub fn passengers_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> &[UnitHandle] {
    let Some(record) = world.goals().get(goal) else { return &[] };
    match (record.kind, &record.state) {
        (
            EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison,
            crate::world::GoalKind::Load(load),
        ) => &load.units,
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

/// The tile where the container takes its passengers in.
pub fn container_tile_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> [i32; 2] {
    state_in(world, goal).map_or([0; 2], |load| load.container_tile.into())
}

/// The transport or building that the units board.
pub fn container_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<UnitHandle> {
    state_in(world, goal).and_then(|load| load.container())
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

fn state_or(host: &dyn LoadHost, goal: GoalId, kind: EEUnitGoalKind, sim_world: &crate::World) -> Load {
    state(host, goal, sim_world).map(Arc::unwrap_or_clone).unwrap_or_else(|| Load::empty(kind))
}

fn put_for(host: &dyn LoadHost, goal: GoalId, state: Load, sim_world: &mut crate::World) {
    GoalUpdate::Manifest(Edit::Replace(state)).apply_for(host.world_owner(), goal, sim_world);
}

#[cfg(test)]
fn put(goal: GoalId, state: Load, sim_world: &mut crate::World) {
    GoalUpdate::Manifest(Edit::Replace(state)).apply_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
}

/// What a container's class answers (`unit_class`'s fields).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadClass {
    pub garrison_capacity: i32,
    pub transport_capacity: i32,
    pub weight: i32,
    pub garrison_technology: TechnologyId,
    pub unit_type: ClassId,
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

    fn restore_manifest(&mut self, goal: GoalId, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> i32 {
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
    ) -> (LoadClass, Option<(Option<ClassId>, bool)>);
    /// Active load order membership. When boarding, remove from the
    /// current order of the given kind instead of the active one.
    fn contains_passenger(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool;
    fn remove_passenger(
        &mut self,
        container: UnitHandle,
        unit: UnitHandle,
        current_kind: Option<EEUnitGoalKind>,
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
    /// the unit's `container`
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
        let kind = world.goals().kind(goal);
        if let Some(kind) = kind.filter(|&kind| is_load(kind)) {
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
    kind: EEUnitGoalKind,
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
    if kind == EEUnitGoalKind::kGoalLoadGarrison {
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
        host.start_action(unit, EEUnitActionID::kActionIdle, sim_world);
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
    fn waiting(command: EEUnitActionID) -> bool {
        matches!(
            command,
            EEUnitActionID::kActionReacquireGoal
                | EEUnitActionID::kActionWaitForPassengers
                | EEUnitActionID::kActionWaitForTransport
        )
    }

    fn prepare(
        load: Arc<Load>,
        command: EEUnitActionID,
        line: impl FnOnce(&Load) -> Option<(Tile, Tile)>,
        resolve: impl FnOnce(UnitHandle, ClassId) -> Option<super::uu_body::Replacement>,
    ) -> Option<Self> {
        match command {
            EEUnitActionID::kActionLoadIntoContainer => {
                let (from, to) = line(&load)?;
                Some(Self::Board(from, to))
            }
            EEUnitActionID::kActionBumpExtraLoadableUnits => Some(Self::Bump(load)),
            EEUnitActionID::kActionCannotReachContainer => load.container.object().map(Self::Unreachable),
            EEUnitActionID::kActionGarrisonUpgrade if load.garrison() && load.upgrade.is_some() => {
                resolve(load.container.object()?, load.upgrade?).map(Self::Upgrade)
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
        let command = crate::world::UnitView::from_world_id(world, key)?.command_type();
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
        if matches!(world.units().get(key)?.complex.animation, 7 | 8) {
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
            view.stats().is_some_and(|s| s.upgrade().fields.can_fire_over_walls)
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
fn base_evaluate(
    l: &Load,
    unit: UnitHandle,
    event: EEUnitTriggerID,
    host: &mut dyn LoadHost,
    sim_world: &crate::World,
) -> bool {
    let c = l.container.object();
    match event {
        EEUnitTriggerID::kTriggerContainerHasLostGoal => {
            !c.is_some_and(|c| host.contains_passenger(c, unit, sim_world))
        }
        EEUnitTriggerID::kTriggerContainerHasNoMoreWaypoints => {
            let u = host.load_unit(c, sim_world);
            u.hit_points > 0 && u.no_waypoints
        }
        EEUnitTriggerID::kTriggerContainerIsDead => {
            c.is_none() || {
                let u = host.load_unit(c, sim_world);
                u.hit_points <= 0 || u.disabled
            }
        }
        EEUnitTriggerID::kTriggerContainerIsFull => free_capacity(l, host, sim_world) <= 0,
        EEUnitTriggerID::kTriggerContainerIsIdle => {
            host.load_unit(c, sim_world).hit_points > 0
                && c.is_some_and(|c| host.unit_command(c, sim_world) == EEUnitActionID::kActionIdle)
        }
        EEUnitTriggerID::kTriggerExtraLoadableUnitsBumped => remaining_load(l, host, sim_world) == 0,
        EEUnitTriggerID::kTriggerMoreLoadableUnitsToPickUp => {
            free_capacity(l, host, sim_world) > 0 && !l.units.is_empty()
        }
        EEUnitTriggerID::kTriggerNoMoreLoadableUnitsToPickUp => {
            free_capacity(l, host, sim_world) == 0 || l.units.is_empty()
        }
        EEUnitTriggerID::kTriggerHaveReachedRendezvousPoint
        | EEUnitTriggerID::kTriggerHaveNotReachedRendezvousPoint => {
            let tile = if Some(unit) == c { l.container_tile } else { l.unit_tile };
            let d = distance_squared_to_tile(host.unit_location(unit, sim_world), tile);
            if event == EEUnitTriggerID::kTriggerHaveReachedRendezvousPoint {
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
    event: EEUnitTriggerID,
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
            EEUnitTriggerID::kTriggerContainerInRange => {
                return !(Some(unit) == c
                    || host.load_unit(c, sim_world).hit_points <= 0
                    || !is_loadable(goal, unit, host, sim_world)
                    || !host.load_class(Some(unit), sim_world).can_garrison
                    || c.is_some_and(|c| host.unit_command(c, sim_world) == EEUnitActionID::kActionGarrisonUpgrade));
            }
            EEUnitTriggerID::kTriggerGarrisonCostMet => return l.cost == host.load_unit(c, sim_world).garrison_count,
            EEUnitTriggerID::kTriggerGoalIsLoadGarrison | EEUnitTriggerID::kTriggerGoalIsLoadContainer => return true,
            EEUnitTriggerID::kTriggerCompletedUnitFacing | EEUnitTriggerID::kTriggerUnitFacingNotRequired => {
                return true
            }
            EEUnitTriggerID::kTriggerNoMoreWaypoints => return false,
            _ => {}
        }
    } else {
        match event {
            EEUnitTriggerID::kTriggerGoalIsLoadContainer => return true,
            EEUnitTriggerID::kTriggerContainerInRange => {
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
                set_container(host, goal, EEUnitGoalKind::kGoalLoadGarrison, Held::Object(new), sim_world);
                host.reference(new, sim_world);
                let mut l = state_or(host, goal, EEUnitGoalKind::kGoalLoadGarrison, sim_world);
                garrison_initialize(&mut l, host, sim_world);
                put_for(host, goal, l, sim_world);
            }
        } else if let Some(new) = same {
            host.dereference(old, sim_world);
            set_container(host, goal, EEUnitGoalKind::kGoalLoadTransport, Held::Object(new), sim_world);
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
        host.start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
#[allow(clippy::too_many_arguments)]
pub fn body(
    op: GoalAction,
    kind: EEUnitGoalKind,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = ManifestRead::for_action(op) {
        let fallback = if op == GoalAction::Clone { EEUnitGoalKind::kGoalLoadTransport } else { kind };
        let state = state(host, goal, sim_world).unwrap_or_else(|| Load::empty(fallback).into());
        return read.run(&state, args, io, host, sim_world);
    }
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),

        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),

        (GoalAction::Destination, Some(unit)) => {
            let mut out = [io.f[0], io.f[1], io.f[2]];
            destination(goal, unit, &mut out, host, sim_world);
            io.f[..3].copy_from_slice(&out);
        }
        (GoalAction::StartAction, _) => return EEUnitActionID::kActionPrepareToMove as i64,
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
#[path = "load_tests.rs"]
mod tests;
