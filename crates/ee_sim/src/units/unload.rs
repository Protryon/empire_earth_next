//! The unload transport goal whole in Rust (RUST_PLAN R5b.4, the seventeenth round): `EEUGUnloadTransport`'s state
//! (the transport, the tile where it stops, the first cargo tile, the unload tile, the squared unload range) and
//! every body (the constructor's tile search, `Start`, `Step`'s unload, the triggers, `SetTransport`, `ReplaceUnit`,
//! `Suits`, the copy, the checksum, the texts, `Save`, `Load`, `RepairPointers`) by the goal's object. The C++ class
//! is gone. Resolve the carrier and its cargo together before handing tile searches or
//! cargo changes to the unit class. The class may change the carrier during the call.
//!
//! Determinism (RUST_PLAN 2.1): `UMSquare` is one `f32` product; the range test is `U2DPoint::DistanceToSquaredF`
//! (`(float)(dx * dx) + (float)(dy * dy)` of 32-bit wrapping products).

use super::dop_repair::Version;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::goal_obj::GoalOrder;
use crate::units::rust_goal::GoalHost;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, Held};
use crate::units::rust_goal::{BodySnapshot, GoalAction, GoalArgs, GoalUpdate};
use crate::world::goal::GoalKind;

/// `kActionPrepareToMove`, `kActionUnloadTransport`, `kActionIdle`
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
const ACTION_UNLOAD_TRANSPORT: i64 = 12001;
const ACTION_IDLE: i64 = 5000;
/// the triggers the goal answers
const TRIGGER_GOAL_IS_UNLOAD_TRANSPORT: i64 = 12001;
const TRIGGER_CONTAINER_IN_RANGE: i64 = 12002;
/// `kUnitTypeTeleporter`, `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`
pub(super) const UNIT_TYPE_TELEPORTER: i64 = ee_data::known::unit::B_TELEPORTER as i64;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
/// a tile off the map
const TILE_NONE: i32 = -10000;
/// the save version up to which the first cargo and stopping tiles are not saved (0.218)
const VERSION_TILES: u32 = 0xda;
/// the transport's classes (`EEUnitClassCast<EEUCTransport>`, `<EEUCAirplane>`)
pub const TRANSPORT_CLASS: i64 = 1;
pub const AIRPLANE_CLASS: i64 = 2;

type Tile = (i32, i32);

/// One unload goal's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unload {
    pub(super) transport: Held,
    pub(super) unload: Tile,
    pub(super) first: Tile,
    pub(super) destination: Tile,
    pub(super) range: f32,
}

impl Unload {
    pub(super) fn transport(&self) -> Option<UnitHandle> {
        self.transport.object()
    }

    pub(super) fn destination(&self) -> Tile {
        self.destination
    }
}

pub(super) const EMPTY: Unload =
    Unload { transport: Held::None, unload: (0, 0), first: (0, 0), destination: (0, 0), range: 0.0 };

trait UnloadState {
    fn get(&mut self, goal: GoalId, sim_world: &crate::World) -> Unload;
    fn put(&mut self, goal: GoalId, state: Unload, sim_world: &mut crate::World);
    fn take(&mut self, goal: GoalId, sim_world: &mut crate::World) -> Option<Unload>;
    fn repair(&mut self, goal: GoalId, version: Version, sim_world: &mut crate::World) -> i32;
}

impl UnloadState for crate::World {
    fn repair(&mut self, goal: GoalId, version: Version, _sim_world: &mut crate::World) -> i32 {
        restore(self, goal, None, version)
    }
    fn get(&mut self, goal: GoalId, _sim_world: &crate::World) -> Unload {
        match self.goals().kind_state(goal) {
            Some(GoalKind::Unload(u)) => *u,
            _ => EMPTY,
        }
    }
    fn put(&mut self, goal: GoalId, state: Unload, _sim_world: &mut crate::World) {
        self.goals_mut().set_kind_state(goal, GoalKind::Unload(state));
    }
    fn take(&mut self, goal: GoalId, _sim_world: &mut crate::World) -> Option<Unload> {
        match self.goals_mut().take_kind_state(goal) {
            Some(GoalKind::Unload(u)) => Some(u),
            _ => None,
        }
    }
}

/// Consume the state copied while resolving the caller's order. The step
/// command callback must run before fetching the transport, so that path
/// starts without a snapshot. Any second read after a callback is live.
struct UnloadOrder<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    snapshot: Option<Unload>,
}

impl UnloadState for UnloadOrder<'_> {
    fn repair(&mut self, goal: GoalId, version: Version, sim_world: &mut crate::World) -> i32 {
        super::goal_obj::GoalLinks::SavedUnload { snapshot: self.snapshot.take(), version }
            .run(self.owner, goal, sim_world)
    }
    fn get(&mut self, goal: GoalId, sim_world: &crate::World) -> Unload {
        if let Some(state) = self.snapshot.take() {
            return state;
        }
        match GoalOrder::read_for(self.owner, goal, sim_world).body {
            BodySnapshot::Unload(u) => u,
            _ => EMPTY,
        }
    }

    fn put(&mut self, goal: GoalId, state: Unload, sim_world: &mut crate::World) {
        GoalUpdate::Unload(state).apply_for(self.owner, goal, sim_world);
    }
    fn take(&mut self, goal: GoalId, sim_world: &mut crate::World) -> Option<Unload> {
        match crate::units::goal_obj::detach_for(self.owner, goal, sim_world) {
            Some(GoalKind::Unload(u)) => Some(u),
            _ => None,
        }
    }
}

/// A single read of the carrier before a class call. Re-read after the call:
/// cargo and even the carrier's class can change during delivery.
#[derive(Clone, Copy)]
pub struct Carrier {
    pub unit: UnitHandle,
    pub class: Option<UnitClassHandle>,
    pub kind: i64,
    pub teleporter: bool,
    pub(super) unloading: super::ucx_transports::UnloadPlan,
    pub tile: Tile,
    pub range: f32,
    pub count: u32,
    pub first: Option<UnitHandle>,
}

impl Carrier {
    fn range_squared(self) -> f32 {
        self.range * self.range
    }
    fn in_range(self, order: &Unload) -> bool {
        if self.teleporter {
            return true;
        }
        let dx = self.tile.0.wrapping_sub(order.destination.0);
        let dy = self.tile.1.wrapping_sub(order.destination.1);
        (dx.wrapping_mul(dx) as f32) + (dy.wrapping_mul(dy) as f32) <= order.range
    }
}

#[derive(PartialEq, Debug)]
pub enum Departure {
    Empty,
    Recalculate,
    Ready,
}

impl Departure {
    pub(super) fn loaded(first_category: Option<i64>) -> Self {
        if matches!(first_category, Some(CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)) {
            Self::Recalculate
        } else {
            Self::Ready
        }
    }
}

pub trait UnloadHost: GoalHost {
    fn carrier(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Carrier;
    /// Computer players recalculate the stop for a citizen in the first cargo slot.
    fn departure(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Departure;
    /// the transport class's `CanUnloadAt(unit, x, y)`, else `EEIsTileFree(unit, x, y)`
    fn can_unload_at(&mut self, unit: Option<UnitHandle>, tile: Tile, sim_world: &crate::World) -> bool;
    /// the transport's (else the airplane's) class's `FindUnloadTiles(unit, &destination, &unload, &first, &tile)`
    /// (each tile in and out)
    fn find_unload_tiles(&mut self, unit: Option<UnitHandle>, tiles: &mut [Tile; 4], sim_world: &mut crate::World);
    /// the transport class's `CanUnloadNear(unit, its cargo 0, &unload, &first, &destination)` (each tile in and out)
    fn can_unload_near(&mut self, carrier: Carrier, tiles: &mut [Tile; 3], sim_world: &mut crate::World) -> bool;
    fn same_player(&mut self, unit: UnitHandle, other: UnitHandle, sim_world: &crate::World) -> bool;
    /// `mHitPoints`; `StartAction(a)` alone (no `ActionChanged`)
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32;
    fn start_action_only(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World);
    /// the airplane class's `FireShot(unit)`, the transport class's `UnloadAt(unit, x, y)`
    fn fire_cargo(&mut self, carrier: Carrier, sim_world: &mut crate::World);
    fn unload_at(&mut self, carrier: Carrier, tile: Tile, sim_world: &mut crate::World) -> Carrier;
    /// the unload sound at the unit (the space sound when `space`)
    fn unload_sound(&mut self, unit: UnitHandle, space: bool, sim_world: &mut crate::World);
}

/// Whether the transport can unload at the unload tile.
fn can_unload_at_destination(u: &Unload, host: &mut dyn UnloadHost, sim_world: &crate::World) -> bool {
    host.can_unload_at(u.transport(), u.destination, sim_world)
}

/// `FindUnloadTiles`: when the transport can unload there, its class finds the stopping tile, the first cargo tile
/// and the final unload tile.
fn find_unload_tiles(u: &mut Unload, host: &mut dyn UnloadHost, sim_world: &mut crate::World) {
    if !can_unload_at_destination(u, host, sim_world) {
        return;
    }
    let mut tiles = [u.destination, u.unload, u.first, (0, 0)];
    host.find_unload_tiles(u.transport.object(), &mut tiles, sim_world);
    (u.destination, u.unload, u.first) = (tiles[0], tiles[1], tiles[2]);
    u.destination = tiles[3];
}

/// A loaded carrier may reenter through its class's tile search. Keep the
/// goal body unpublished until that search returns, as in the constructor.
pub(super) fn prepare_in(
    world: &mut crate::World,
    (goal, transport): (GoalId, UnitHandle),
    tile: [i32; 2],
) -> Option<Unload> {
    let _ = super::step::UnitStep::for_tick(world, transport).retain();
    let view = crate::world::UnitView::from_world_handle(world, transport).expect("a unit handle");
    let carrier = super::rust_goal::carrier_in(world, transport, &view);
    let order = Unload::for_carrier(carrier, tile.into());
    if carrier.count > 0 {
        Some(order)
    } else {
        world.goals_mut().set_kind_state(goal, GoalKind::Unload(order));
        None
    }
}

impl Unload {
    fn for_carrier(carrier: Carrier, destination: Tile) -> Self {
        Self { transport: Held::Object(carrier.unit), destination, range: carrier.range_squared(), ..EMPTY }
    }

    pub(super) fn finish_placement(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) {
        let table = super::rust_goal::EeUnitsGoalHost::default();
        let mut host = super::rust_goal::OpHost::with_owner(&table, owner);
        find_unload_tiles(&mut self, &mut host, sim_world);
        UnloadOrder { owner, snapshot: None }.put(goal, self, sim_world);
    }
}

/// `EEUGUnloadTransport(transport, x, y, arg)`: the transport referenced, its range; the unload tiles found when it
/// carries cargo.
fn create(
    state: &mut impl UnloadState,
    goal: GoalId,
    transport: UnitHandle,
    x: i32,
    y: i32,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) {
    host.reference(transport, sim_world);
    let carrier = host.carrier(transport, sim_world);
    let mut u = Unload::for_carrier(carrier, (x, y));
    if carrier.count > 0 {
        find_unload_tiles(&mut u, host, sim_world);
    }
    state.put(goal, u, sim_world);
}

/// `EEUGUnloadTransport(inArg)`: no transport, every tile (0, 0), range 0.
fn create_empty(state: &mut impl UnloadState, goal: GoalId, sim_world: &mut crate::World) {
    state.put(goal, EMPTY, sim_world);
}

/// The destructor: the transport released.
fn destroy(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &mut crate::World) {
    let Some(u) = state.take(goal, sim_world) else { return };
    release(u, host, sim_world);
}

pub(super) fn release(u: Unload, host: &mut dyn UnloadHost, sim_world: &mut crate::World) {
    if let Held::Object(t) = u.transport {
        host.dereference(t, sim_world);
    }
}

/// The transport (0: none), the unload tile.
fn fields(state: &mut impl UnloadState, goal: GoalId, sim_world: &crate::World) -> (Option<UnitHandle>, Tile) {
    let u = state.get(goal, sim_world);
    (u.transport(), u.destination)
}

/// `Start`: a transport with cargo and an unload tile set starts moving; a computer player's transport carrying
/// citizens first finds its unload tiles again.
fn start(
    state: &mut impl UnloadState,
    goal: GoalId,
    unit: UnitHandle,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) {
    let mut u = state.get(goal, sim_world);
    if u.destination.0 == TILE_NONE || u.destination.1 == TILE_NONE || u.transport.object() != Some(unit) {
        return;
    }
    match host.departure(unit, sim_world) {
        Departure::Empty => return,
        Departure::Ready => {}
        Departure::Recalculate => {
            find_unload_tiles(&mut u, host, sim_world);
            u.range = host.carrier(unit, sim_world).range_squared();
            state.put(goal, u, sim_world);
        }
    }
    host.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
}

/// The teleporter uses gSpaceUnloadSoundID, fixed at 498.
pub(super) fn sound_id(space: bool) -> i64 {
    if space {
        498
    } else {
        0x184
    }
}

/// `Unload`: the cargo dropped (an airplane fires it, a transport unloads at the tile); the unload sound when any
/// cargo left.
fn unload(u: &Unload, host: &mut dyn UnloadHost, sim_world: &mut crate::World) {
    let Held::Object(t) = u.transport else { return };
    let before = host.carrier(t, sim_world);
    let after = if before.kind & AIRPLANE_CLASS != 0 {
        host.fire_cargo(before, sim_world);
        host.carrier(t, sim_world)
    } else {
        host.unload_at(before, u.destination, sim_world)
    };
    if before.count == after.count {
        return;
    }
    let space = before.kind & TRANSPORT_CLASS != 0 && after.teleporter;
    host.unload_sound(t, space, sim_world);
}

/// `Step`: the unload on the unload-transport action.
fn step(
    state: &mut impl UnloadState,
    goal: GoalId,
    unit: UnitHandle,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) {
    if host.unit_command(unit, sim_world) == ACTION_UNLOAD_TRANSPORT {
        unload(&state.get(goal, sim_world), host, sim_world);
    }
}

/// `EvaluateCondition`: the goal is an unload; the transport in range with cargo and, for a transport class that
/// is not a teleporter, a place to unload near the tile.
fn evaluate(
    state: &mut impl UnloadState,
    goal: GoalId,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) -> bool {
    let mut u = state.get(goal, sim_world);
    match event {
        TRIGGER_GOAL_IS_UNLOAD_TRANSPORT => true,
        TRIGGER_CONTAINER_IN_RANGE => {
            // (the original read the transport's class unguarded: a goal whose transport was not found on load)
            let Held::Object(t) = u.transport else { return false };
            let carrier = host.carrier(t, sim_world);
            let in_range = carrier.in_range(&u) && carrier.count > 0;
            if carrier.kind & TRANSPORT_CLASS != 0 && !carrier.teleporter {
                if !in_range {
                    return false;
                }
                let mut tiles = [u.unload, u.first, u.destination];
                let near = host.can_unload_near(carrier, &mut tiles, sim_world);
                (u.unload, u.first, u.destination) = (tiles[0], tiles[1], tiles[2]);
                state.put(goal, u, sim_world);
                return near;
            }
            let _ = unit;
            in_range
        }
        _ => base_condition(event),
    }
}

/// `SetTransport`: another transport, the reference moved, its range taken.
fn set_transport(
    state: &mut impl UnloadState,
    goal: GoalId,
    transport: UnitHandle,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) {
    let mut u = state.get(goal, sim_world);
    if let Held::Object(old) = u.transport {
        host.dereference(old, sim_world);
    }
    u.transport = Held::Object(transport);
    u.range = host.carrier(transport, sim_world).range_squared();
    state.put(goal, u, sim_world);
    host.reference(transport, sim_world);
}

/// `ReplaceUnit`: a replaced transport of the same player is followed (the reference moved, its range taken); one
/// that changed player and is alive goes idle.
fn replace_unit(
    state: &mut impl UnloadState,
    goal: GoalId,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) {
    let mut u = state.get(goal, sim_world);
    let Some(old) = old.filter(|&old| u.transport.object() == Some(old)) else { return };
    if let Some(new) = new.filter(|&new| host.same_player(new, old, sim_world)) {
        host.dereference(old, sim_world);
        u.transport = Held::Object(new);
        u.range = host.carrier(new, sim_world).range_squared();
        state.put(goal, u, sim_world);
        host.reference(new, sim_world);
    } else if host.hit_points(old, sim_world) > 0 {
        host.start_action_only(old, ACTION_IDLE, sim_world);
    }
}

/// The checksum's part: the transport's id, the three tiles, the range's bits.
fn checksum(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &crate::World) -> i64 {
    checksum_of(state.get(goal, sim_world), |held| match held {
        Held::Object(handle) => host.unit_id(handle, sim_world),
        _ => 0,
    })
}

pub(super) fn checksum_of(u: Unload, identity: impl FnOnce(Held) -> u32) -> i64 {
    let id = identity(u.transport);
    let sum = [u.destination.1, u.destination.0, u.first.1, u.first.0, u.unload.1, u.unload.0]
        .iter()
        .fold(id, |s, v| s.wrapping_add(*v as u32))
        .wrapping_add(u.range.to_bits());
    i64::from(sum as i32)
}

/// The out-of-synch dump.
fn dump(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &crate::World) {
    let u = state.get(goal, sim_world);
    let id = match u.transport {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGUnloadTransport - Transport ID #{}\n", hex8(id)));
    host.append(&format!(
        "OUT OF SYNCH DUMP:  EEUGUnloadTransport - Transport Destination ({}, {})\n",
        u.unload.0, u.unload.1
    ));
    host.append(&format!(
        "OUT OF SYNCH DUMP:  EEUGUnloadTransport - First Cargo Tile ({}, {})\n",
        u.first.0, u.first.1
    ));
    host.append(&format!(
        "OUT OF SYNCH DUMP:  EEUGUnloadTransport - Unload Tile ({}, {})\n",
        u.destination.0, u.destination.1
    ));
    host.append(&format!(
        "OUT OF SYNCH DUMP:  EEUGUnloadTransport - Unload Range Squared {:6.6}\n",
        f64::from(u.range)
    ));
}

/// `GetDebugLine`: "unloadtransport (transport id ..., pointx ... pointy ...):".
fn debug_line(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &crate::World) {
    let u = state.get(goal, sim_world);
    let id = match u.transport {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    } & 0xff_ffff;
    host.append("unloadtransport");
    host.append(&format!(" (transport id {id}, pointx {} pointy {}):", u.destination.0, u.destination.1));
}

/// `GetDebugText`: "UnLoad Transport", the transport's class name and the unload tile.
fn debug_text(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &crate::World) {
    let u = state.get(goal, sim_world);
    host.append("UnLoad Transport\n Transport:");
    if let Held::Object(t) = u.transport {
        host.append_class_name(t, sim_world);
    }
    host.append(&format!("  at({},{}):", u.destination.0, u.destination.1));
}

/// `U2DPoint<long>::Save`
fn save_tile(t: Tile, host: &mut dyn UnloadHost) -> i32 {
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
fn load_tile(t: &mut Tile, host: &mut dyn UnloadHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.read_i32(&mut t.0);
    if result != 0 {
        return result;
    }
    host.read_i32(&mut t.1)
}

/// `Save`'s part after the base goal's: the transport's id (-1: none), the unload tile, the first cargo tile, the
/// stopping tile; the first failing status.
fn save(state: &mut impl UnloadState, goal: GoalId, host: &mut dyn UnloadHost, sim_world: &crate::World) -> i32 {
    let u = state.get(goal, sim_world);
    let id = match u.transport {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    let mut result = host.write_u32(id);
    if result == 0 {
        result = host.write_i32(u.destination.0);
        if result == 0 {
            result = host.write_i32(u.destination.1);
            if result == 0 {
                result = save_tile(u.first, host);
            }
            if result == 0 {
                result = save_tile(u.unload, host);
            }
        }
    }
    result
}

/// `Load`'s part after the base goal's: the transport's id (resolved by `repair`), the unload tile and, after
/// version 0.218, the first cargo and stopping tiles; the first failing status.
fn load(
    state: &mut impl UnloadState,
    goal: GoalId,
    major: u32,
    minor: u32,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut u = state.get(goal, sim_world);
    let mut id = u32::MAX;
    let mut result = host.read_u32(&mut id);
    u.transport = Held::Saved(id);
    if result == 0 {
        result = host.read_i32(&mut u.destination.0);
        if result == 0 {
            result = host.read_i32(&mut u.destination.1);
        }
    }
    if !(major == 0 && minor <= VERSION_TILES) && result == 0 {
        result = load_tile(&mut u.first, host);
        if result == 0 {
            result = load_tile(&mut u.unload, host);
        }
    }
    state.put(goal, u, sim_world);
    result
}

/// `RepairPointers`: the transport from its id (the unit's complex unit, referenced) and its range; saves up to
/// 0.218 take the unload tile for all three tiles; 0.
pub(super) fn restore(world: &mut crate::World, goal: GoalId, snapshot: Option<Unload>, version: Version) -> i32 {
    let order = snapshot.unwrap_or_else(|| match world.goals().kind_state(goal) {
        Some(GoalKind::Unload(order)) => *order,
        _ => EMPTY,
    });
    let carrier = super::rust_goal::restore_carrier_in(world, order.transport.saved_id());
    world.goals_mut().set_kind_state(goal, GoalKind::Unload(repaired(order, carrier, version)));
    0
}

fn repaired(mut u: Unload, carrier: Option<Carrier>, Version { major, minor }: Version) -> Unload {
    if let Some(carrier) = carrier {
        u.transport = Held::Object(carrier.unit);
        u.range = carrier.range_squared();
        if major == 0 && minor <= VERSION_TILES {
            u.first = u.destination;
            u.unload = u.destination;
        }
    } else {
        u.transport = Held::None;
    }
    u
}

struct BodyReq {
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
}

fn body_with(
    state: &mut impl UnloadState,
    req: BodyReq,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) -> i64 {
    use crate::units::rust_goal::*;
    let BodyReq { op, goal, args } = req;
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::NewUnload, Some(unit)) => {
            create(state, goal, unit, io.i[0] as i32, io.i[1] as i32, host, sim_world)
        }
        (GoalAction::UnloadNewEmpty, _) => create_empty(state, goal, sim_world),
        (GoalAction::Destroy, _) => destroy(state, goal, host, sim_world),
        (GoalAction::Clone, _) => {
            let u = state.get(goal, sim_world);
            let copy = host.new_goal(GOAL_UNLOAD_TRANSPORT, args.copy(), sim_world);
            if let Held::Object(transport) = u.transport {
                create(state, copy, transport, u.destination.0, u.destination.1, host, sim_world);
            }
            io.goal = Some(copy);
        }
        (GoalAction::Checksum, _) => return checksum(state, goal, host, sim_world),
        (GoalAction::Dump, _) => dump(state, goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(state, goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(state, goal, host, sim_world),
        (GoalAction::Location | GoalAction::Destination, _) => {
            let u = state.get(goal, sim_world);
            // the destination is where the transport stops (no group is told), the location the unload tile
            let (x, y) = if op == GoalAction::Destination { u.unload } else { u.destination };
            let p = host.tile_location(i64::from(x), i64::from(y), sim_world);
            io.f[..3].copy_from_slice(&p);
        }
        (GoalAction::StartAction, _) => return ACTION_PREPARE_TO_MOVE,
        (GoalAction::MaxPathAttempts, _) => return 9,
        (GoalAction::Step, Some(unit)) => step(state, goal, unit, host, sim_world),
        (GoalAction::Start, Some(unit)) => start(state, goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(state, goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(state, goal, major, minor, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(state.repair(goal, Version { major, minor }, sim_world)),
        (GoalAction::Evaluate, Some(unit)) => {
            return i64::from(evaluate(state, goal, unit, args.event(), host, sim_world))
        }
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, _] = args.replace();
            replace_unit(state, goal, old, new, host, sim_world);
        }
        (GoalAction::Suits, unit) => {
            return i64::from(state.get(goal, sim_world).transport.object().is_some() && unit.is_some())
        }
        (GoalAction::UnloadSetTransport, Some(unit)) => set_transport(state, goal, unit, host, sim_world),
        (GoalAction::UnloadCanUnload, _) => {
            return i64::from(can_unload_at_destination(&state.get(goal, sim_world), host, sim_world))
        }
        (GoalAction::UnloadForgetTransport, _) => {
            let mut u = state.get(goal, sim_world);
            u.transport = Held::None;
            state.put(goal, u, sim_world);
        }
        (GoalAction::UnloadSetDestination, _) => {
            let mut u = state.get(goal, sim_world);
            u.destination = (io.i[0] as i32, io.i[1] as i32);
            find_unload_tiles(&mut u, host, sim_world);
            state.put(goal, u, sim_world);
        }
        (GoalAction::UnloadFields, _) => {
            let (t, (x, y)) = fields(state, goal, sim_world);
            io.i[0] = i64::from(x);
            io.i[1] = i64::from(y);
            return UnitHandle::opt_u64(t) as i64;
        }
        // SetOwner: the original's is empty
        _ => {}
    }
    0
}

pub(super) fn body_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn UnloadHost,
    sim_world: &mut crate::World,
) -> i64 {
    body_with(&mut UnloadOrder { owner, snapshot: None }, BodyReq { op, goal, args }, io, host, sim_world)
}

impl Unload {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        op: GoalAction,
        goal: GoalId,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn UnloadHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        body_with(&mut UnloadOrder { owner, snapshot: Some(self) }, BodyReq { op, goal, args }, io, host, sim_world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::rust_goal::*;

    /// A transport (its tile, cargo, class) and a log of the world calls.
    #[derive(Default)]
    struct World {
        log: Vec<String>,
        text: String,
        command: i64,
        file: Vec<i64>,
        reads: Vec<i64>,
        tile: (i64, i64),
        cargo: u32,
        /// the cargo after an unload
        cargo_after: u32,
        category: i64,
        kind: i64,
        class_type: i64,
        range: f32,
        free: bool,
        near: bool,
        human: bool,
        same_player: bool,
        hp: i32,
    }
    const T: UnitHandle = UnitHandle::fixture(0x7700);
    const OTHER: UnitHandle = UnitHandle::fixture(0x8800);

    impl World {
        pub(crate) fn find_unit(&mut self, id: u32, complex: bool) -> Option<UnitHandle> {
            self.log.push(format!("find {id:x} {complex}"));
            if id == u32::MAX {
                None
            } else {
                UnitHandle::from_u64(u64::from(id) << 8)
            }
        }
    }

    impl GoalHost for World {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            crate::units::rust_goal::TEST_GOAL_OWNER
        }
        fn reference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("ref {o:x}"));
        }
        fn dereference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("deref {o:x}"));
        }
        fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
            (u.raw() >> 8) as u32 | 0x0100_0000
        }
        fn unit_tile(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            self.tile
        }
        fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            true
        }
        fn unit_command(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
            self.command
        }
        fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {}
        fn start_action(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start {u:x} {a}"));
        }

        fn unit_position(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            [0.0; 3]
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32, y as f32, 3.0]
        }
        fn tell_group(&mut self, _u: UnitHandle, _p: [f32; 3]) {
            self.log.push("tell".into());
        }
        fn set_physics_action(&mut self, _u: UnitHandle, _a: i64) {}
        fn set_animation(&mut self, _u: UnitHandle, _a: i64, _sim_world: &mut crate::World) {}
        fn drop_path(&mut self, _u: UnitHandle) {}
        fn new_goal(&mut self, k: u8, a: bool, _sim_world: &mut crate::World) -> GoalId {
            self.log.push(format!("new goal {k} {a}"));
            GoalId::fixture(0x0a10_0f00)
        }
        fn file_open(&mut self) -> bool {
            true
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) as u32;
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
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
        fn append_class_name(&mut self, u: UnitHandle, _sim_world: &crate::World) {
            self.text.push_str(&format!("class of {u:x}"));
        }
    }

    fn repair(state: &mut crate::World, goal: GoalId, version: Version, host: &mut World) -> i32 {
        let order = match state.goals().kind_state(goal) {
            Some(GoalKind::Unload(u)) => *u,
            _ => EMPTY,
        };
        let unit = host.find_unit(order.transport.saved_id(), false);
        let carrier = (unit.is_some()).then(|| {
            host.reference(unit.unwrap(), state);
            host.carrier(unit.unwrap(), state)
        });
        state.goals_mut().set_kind_state(goal, GoalKind::Unload(repaired(order, carrier, version)));
        0
    }

    impl UnloadHost for World {
        fn carrier(&mut self, unit: UnitHandle, _sim_world: &crate::World) -> Carrier {
            Carrier {
                unit,
                class: None,
                kind: self.kind,
                teleporter: self.class_type == UNIT_TYPE_TELEPORTER,
                unloading: super::super::ucx_transports::UnloadPlan::Transport { tower: false },
                tile: (self.tile.0 as i32, self.tile.1 as i32),
                range: self.range,
                count: self.cargo,
                first: None,
            }
        }
        fn departure(&mut self, _: UnitHandle, _sim_world: &crate::World) -> Departure {
            if self.cargo == 0 {
                Departure::Empty
            } else {
                Departure::loaded((!self.human).then_some(self.category))
            }
        }
        fn can_unload_at(&mut self, _u: Option<UnitHandle>, t: Tile, _sim_world: &crate::World) -> bool {
            self.log.push(format!("can unload at {t:?}"));
            self.free
        }
        fn find_unload_tiles(&mut self, _u: Option<UnitHandle>, tiles: &mut [Tile; 4], _sim_world: &mut crate::World) {
            self.log.push(format!("find tiles {tiles:?}"));
            tiles[1] = (tiles[0].0 - 1, tiles[0].1);
            tiles[2] = (tiles[0].0 - 2, tiles[0].1);
            tiles[3] = (tiles[0].0 + 1, tiles[0].1);
        }
        fn can_unload_near(&mut self, _: Carrier, tiles: &mut [Tile; 3], _sim_world: &mut crate::World) -> bool {
            self.log.push(format!("near {tiles:?}"));
            tiles[2].1 += 1;
            self.near
        }
        fn same_player(&mut self, _u: UnitHandle, _o: UnitHandle, _sim_world: &crate::World) -> bool {
            self.same_player
        }
        fn hit_points(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i32 {
            self.hp
        }
        fn start_action_only(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start only {u:x} {a}"));
        }
        fn fire_cargo(&mut self, carrier: Carrier, _sim_world: &mut crate::World) {
            let u = carrier.unit;
            self.log.push(format!("fire {u:x}"));
            self.cargo = self.cargo_after;
        }
        fn unload_at(&mut self, carrier: Carrier, t: Tile, sim_world: &mut crate::World) -> Carrier {
            let u = carrier.unit;
            self.log.push(format!("unload {u:x} {t:?}"));
            self.cargo = self.cargo_after;
            self.carrier(u, sim_world)
        }
        fn unload_sound(&mut self, u: UnitHandle, space: bool, _sim_world: &mut crate::World) {
            self.log.push(format!("sound {u:x} {space}"));
        }
    }

    #[test]
    fn supplied_transport_answers_queries_without_reopening_the_arena() {
        let sim_world = &mut crate::World::new();
        let mut host = world();
        let mut io = EeUnitsGoalIo::default();
        let order = Unload { transport: Held::Object(UnitHandle::fixture(89)), destination: (-9, 18), ..EMPTY };
        assert_eq!(
            order.run_in(
                crate::units::rust_goal::TEST_GOAL_OWNER,
                GoalAction::UnloadFields,
                GoalId::fixture(1),
                GoalArgs::None,
                &mut io,
                &mut host,
                sim_world
            ),
            89
        );
        assert_eq!(io.i[..2], [-9, 18]);
    }

    fn world() -> World {
        World { range: 3.0, cargo: 2, cargo_after: 0, kind: TRANSPORT_CLASS, free: true, hp: 1, ..Default::default() }
    }

    #[test]
    fn creation_finds_the_tiles_and_the_unload_drops_the_cargo() {
        let sim_world = &mut crate::World::new();
        let mut sim = crate::World::new();
        let goal = GoalId::fixture(0x0a10_0001);
        let mut w = world();
        create(&mut sim, goal, T, 10, 20, &mut w, sim_world);
        assert_eq!(w.log, ["ref 7700", "can unload at (10, 20)", "find tiles [(10, 20), (0, 0), (0, 0), (0, 0)]"]);
        let u = sim.get(goal, sim_world);
        assert_eq!((u.destination, u.unload, u.first, u.range), ((11, 20), (9, 20), (8, 20), 9.0));
        // no cargo: no search; a tile it cannot unload at: no search either
        let bare = GoalId::fixture(0x0a10_0002);
        w.cargo = 0;
        w.log.clear();
        create(&mut sim, bare, T, 10, 20, &mut w, sim_world);
        assert_eq!(w.log, ["ref 7700"]);
        // the unload: a transport unloads at the tile, the sound when cargo left (the space sound for a teleporter)
        w.cargo = 2;
        w.command = ACTION_UNLOAD_TRANSPORT;
        w.log.clear();
        step(&mut sim, goal, T, &mut w, sim_world);
        assert_eq!(w.log, ["unload 7700 (11, 20)", "sound 7700 false"]);
        w.cargo = 2;
        w.class_type = UNIT_TYPE_TELEPORTER;
        w.log.clear();
        step(&mut sim, goal, T, &mut w, sim_world);
        assert_eq!(w.log, ["unload 7700 (11, 20)", "sound 7700 true"]);
        // an airplane fires its cargo; nothing left the transport: no sound
        w.kind = AIRPLANE_CLASS;
        w.cargo = 2;
        w.cargo_after = 2;
        w.log.clear();
        step(&mut sim, goal, T, &mut w, sim_world);
        assert_eq!(w.log, ["fire 7700"]);
        // another action: nothing
        w.command = 1;
        w.log.clear();
        step(&mut sim, goal, T, &mut w, sim_world);
        assert!(w.log.is_empty());
        destroy(&mut sim, goal, &mut w, sim_world);
        destroy(&mut sim, bare, &mut w, sim_world);
    }

    #[test]
    fn the_triggers_and_the_start() {
        let sim_world = &mut crate::World::new();
        let mut sim = crate::World::new();
        let goal = GoalId::fixture(0x0a10_0003);
        let mut w = world();
        w.cargo = 0;
        create(&mut sim, goal, T, 10, 20, &mut w, sim_world);
        assert!(evaluate(&mut sim, goal, T, TRIGGER_GOAL_IS_UNLOAD_TRANSPORT, &mut w, sim_world));
        // in range: (dx 1)^2 + (dy 1)^2 = 2 <= 9, with cargo, a place near: the tiles updated
        w.tile = (11, 21);
        w.cargo = 1;
        w.near = true;
        w.log.clear();
        assert!(evaluate(&mut sim, goal, T, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert_eq!(w.log, ["near [(0, 0), (0, 0), (10, 20)]"]);
        assert_eq!(fields(&mut sim, goal, sim_world).1, (10, 21));
        // out of range (3^2 + 0 = 9 <= 9 is in; 4^2 is not): false without asking the class
        w.tile = (14, 21);
        w.log.clear();
        assert!(!evaluate(&mut sim, goal, T, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert!(w.log.is_empty());
        // a teleporter is always in range and asks nothing; no cargo: false
        w.class_type = UNIT_TYPE_TELEPORTER;
        assert!(evaluate(&mut sim, goal, T, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        w.cargo = 0;
        assert!(!evaluate(&mut sim, goal, T, TRIGGER_CONTAINER_IN_RANGE, &mut w, sim_world));
        assert!(evaluate(&mut sim, goal, T, TRIGGER_UNIT_FACING_NOT_REQUIRED, &mut w, sim_world));
        // the start: a human's transport with cargo moves; a computer's carrying citizens searches the tiles again
        w.cargo = 1;
        w.human = true;
        w.log.clear();
        start(&mut sim, goal, T, &mut w, sim_world);
        assert_eq!(w.log, ["start 7700 8000"]);
        w.human = false;
        w.category = CATEGORY_LAND_CITIZEN;
        w.log.clear();
        start(&mut sim, goal, T, &mut w, sim_world);
        assert_eq!(
            w.log,
            ["can unload at (10, 21)", "find tiles [(10, 21), (0, 0), (0, 0), (0, 0)]", "start 7700 8000"]
        );
        // another unit, no cargo or no tile: nothing
        w.log.clear();
        start(&mut sim, goal, OTHER, &mut w, sim_world);
        w.cargo = 0;
        start(&mut sim, goal, T, &mut w, sim_world);
        assert!(w.log.is_empty());
        destroy(&mut sim, goal, &mut w, sim_world);
    }

    #[test]
    fn transport_changes_copy_texts() {
        let sim_world = &mut crate::World::new();
        let mut sim = crate::World::new();
        let goal = GoalId::fixture(0x0a10_0004);
        let mut w = world();
        w.cargo = 0;
        create(&mut sim, goal, T, -4, 5, &mut w, sim_world);
        w.log.clear();
        w.range = 2.0;
        set_transport(&mut sim, goal, OTHER, &mut w, sim_world);
        assert_eq!(w.log, ["deref 7700", "ref 8800"]);
        assert_eq!(sim.get(goal, sim_world).range, 4.0);
        // a replaced transport of the same player is followed; of another, alive, it idles
        w.log.clear();
        replace_unit(&mut sim, goal, Some(T), Some(UnitHandle::fixture(0x9900)), &mut w, sim_world);
        assert!(w.log.is_empty());
        w.same_player = true;
        replace_unit(&mut sim, goal, Some(OTHER), Some(T), &mut w, sim_world);
        assert_eq!(w.log, ["deref 8800", "ref 7700"]);
        w.same_player = false;
        w.log.clear();
        replace_unit(&mut sim, goal, Some(T), Some(OTHER), &mut w, sim_world);
        assert_eq!(w.log, ["start only 7700 5000"]);
        w.hp = 0;
        w.log.clear();
        replace_unit(&mut sim, goal, Some(T), Some(OTHER), &mut w, sim_world);
        assert!(w.log.is_empty());
        let mut io = EeUnitsGoalIo::default();
        w.log.clear();
        body_with(
            &mut sim,
            BodyReq { op: GoalAction::Clone, goal, args: GoalArgs::Copy(true) },
            &mut io,
            &mut w,
            sim_world,
        );
        let copy = io.goal.unwrap();
        assert_eq!(w.log, ["new goal 8 true", "ref 7700"]);
        assert_eq!(fields(&mut sim, copy, sim_world), (Some(T), (-4, 5)));
        // forgotten: no release at the destructor
        let lone = GoalId::fixture(0x0a10_0009);
        create(&mut sim, lone, T, 1, 1, &mut w, sim_world);
        body_with(
            &mut sim,
            BodyReq { op: GoalAction::UnloadForgetTransport, goal: lone, args: GoalArgs::None },
            &mut io,
            &mut w,
            sim_world,
        );
        w.log.clear();
        destroy(&mut sim, lone, &mut w, sim_world);
        assert!(w.log.is_empty());
        // a new unload tile: the tiles searched for it
        w.log.clear();
        io.i[..2].copy_from_slice(&[6, 7]);
        body_with(
            &mut sim,
            BodyReq { op: GoalAction::UnloadSetDestination, goal: copy, args: GoalArgs::None },
            &mut io,
            &mut w,
            sim_world,
        );
        assert_eq!(w.log, ["can unload at (6, 7)", "find tiles [(6, 7), (0, 0), (0, 0), (0, 0)]"]);
        assert_eq!(fields(&mut sim, copy, sim_world).1, (7, 7));
        assert_eq!(
            body_with(
                &mut sim,
                BodyReq { op: GoalAction::Suits, goal, args: GoalArgs::Unit(Some(UnitHandle::fixture(0x5))) },
                &mut io,
                &mut w,
                sim_world
            ),
            1
        );
        assert_eq!(
            body_with(
                &mut sim,
                BodyReq { op: GoalAction::Suits, goal, args: GoalArgs::None },
                &mut io,
                &mut w,
                sim_world
            ),
            0
        );
        assert_eq!(
            body_with(
                &mut sim,
                BodyReq { op: GoalAction::MaxPathAttempts, goal, args: GoalArgs::None },
                &mut io,
                &mut w,
                sim_world
            ),
            9
        );
        assert_eq!(
            body_with(
                &mut sim,
                BodyReq { op: GoalAction::StartAction, goal, args: GoalArgs::None },
                &mut io,
                &mut w,
                sim_world
            ),
            8000
        );
        // the destination: the stopping tile, no group told; the location: the unload tile
        w.log.clear();
        body_with(
            &mut sim,
            BodyReq { op: GoalAction::Destination, goal, args: GoalArgs::Unit(Some(T)) },
            &mut io,
            &mut w,
            sim_world,
        );
        assert_eq!(io.f[..3], [0.0, 0.0, 3.0]);
        body_with(
            &mut sim,
            BodyReq { op: GoalAction::Location, goal, args: GoalArgs::None },
            &mut io,
            &mut w,
            sim_world,
        );
        assert_eq!(io.f[..3], [-4.0, 5.0, 3.0]);
        assert!(w.log.is_empty());
        // the checksum: id + the tiles + the range's bits
        assert_eq!(
            checksum(&mut sim, goal, &mut w, sim_world),
            i64::from((0x0100_0077u32 - 4 + 5).wrapping_add(4.0f32.to_bits()) as i32)
        );
        dump(&mut sim, goal, &mut w, sim_world);
        assert_eq!(
            w.text,
            "OUT OF SYNCH DUMP:  EEUGUnloadTransport - Transport ID #01000077\n\
             OUT OF SYNCH DUMP:  EEUGUnloadTransport - Transport Destination (0, 0)\n\
             OUT OF SYNCH DUMP:  EEUGUnloadTransport - First Cargo Tile (0, 0)\n\
             OUT OF SYNCH DUMP:  EEUGUnloadTransport - Unload Tile (-4, 5)\n\
             OUT OF SYNCH DUMP:  EEUGUnloadTransport - Unload Range Squared 4.000000\n"
        );
        w.text.clear();
        debug_line(&mut sim, goal, &mut w, sim_world);
        debug_text(&mut sim, goal, &mut w, sim_world);
        assert_eq!(
            w.text,
            "unloadtransport (transport id 119, pointx -4 pointy 5):UnLoad Transport\n Transport:class of 7700  at(-4,5):"
        );
        destroy(&mut sim, goal, &mut w, sim_world);
        destroy(&mut sim, copy, &mut w, sim_world);
    }

    #[test]
    fn save_load_repair_by_version() {
        let sim_world = &mut crate::World::new();
        let mut sim = crate::World::new();
        let goal = GoalId::fixture(0x0a10_0005);
        let mut w = world();
        create(&mut sim, goal, T, 10, 20, &mut w, sim_world);
        assert_eq!(save(&mut sim, goal, &mut w, sim_world), 0);
        assert_eq!(w.file, [0x0100_0077, 11, 20, 8, 20, 9, 20]);
        let other = GoalId::fixture(0x0a10_0006);
        create_empty(&mut sim, other, sim_world);
        w.reads = w.file.clone();
        assert_eq!(load(&mut sim, other, 0, 0x10c, &mut w, sim_world), 0);
        w.log.clear();
        w.range = 2.5;
        assert_eq!(repair(&mut sim, other, Version { major: 0, minor: 0x10c }, &mut w), 0);
        assert_eq!(w.log, ["find 1000077 false", "ref 100007700"]);
        let u = sim.get(other, sim_world);
        assert_eq!((u.destination, u.first, u.unload, u.range), ((11, 20), (8, 20), (9, 20), 6.25));
        // an old save (0.218): no tiles read; the repair takes the unload tile for all three
        let old = GoalId::fixture(0x0a10_0007);
        create_empty(&mut sim, old, sim_world);
        w.reads = vec![0x77, 3, 4, 99];
        assert_eq!(load(&mut sim, old, 0, 0xda, &mut w, sim_world), 0);
        assert_eq!(w.reads, [99]);
        repair(&mut sim, old, Version { major: 0, minor: 0xda }, &mut w);
        let u = sim.get(old, sim_world);
        assert_eq!((u.destination, u.first, u.unload), ((3, 4), (3, 4), (3, 4)));
        // a transport gone: none, 0; a short file: the failing status
        let gone = GoalId::fixture(0x0a10_0008);
        create_empty(&mut sim, gone, sim_world);
        w.reads = vec![0xffff_ffff, 1, 2, 3, 4, 5, 6];
        load(&mut sim, gone, 0, 0x10c, &mut w, sim_world);
        assert_eq!(repair(&mut sim, gone, Version { major: 0, minor: 0x10c }, &mut w), 0);
        assert_eq!(fields(&mut sim, gone, sim_world).0, None);
        w.reads = vec![0x77, 1];
        assert_eq!(load(&mut sim, gone, 0, 0x10c, &mut w, sim_world), 5);
        // no transport: the id saved as -1
        w.file.clear();
        create_empty(&mut sim, gone, sim_world);
        save(&mut sim, gone, &mut w, sim_world);
        assert_eq!(w.file[0], 0xffff_ffff);
        for g in [goal, other, old, gone] {
            destroy(&mut sim, g, &mut w, sim_world);
        }
    }
}
