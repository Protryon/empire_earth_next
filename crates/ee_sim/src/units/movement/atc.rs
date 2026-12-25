//! `EEAirTrafficControl` whole (0x54e839..0x551c28; RUST_PLAN R5b.4, the thirtieth round): one per player and air
//! traffic type, the airports its planes are routed to, each with a landing and a takeoff queue, and the player's air
//! cargo totals. Each control lives in the World's ATC arena. Each airport and queued
//! plane holds one unit reference while listed. Load and save are in atc_save.rs.
//!
//! Killing or rerouting a plane can reenter its controller. No borrow of a controller
//! survives a call to the units. Walk its queues by index and recheck their lengths.
//!
//! Kept quirks: `QueueRequest` refuses every non-zero kind while the used cargo is over the maximum; an airport's
//! room counts a landing plane not yet inside and a departing one still inside; `ClearAirportQueue` matches the
//! families of kinds 1-3 and only idle planes; `UpdateLandings` stops at the first plane that landed or died and
//! never lets a landing block the takeoffs (the original's always-false test); a lost airport's departing planes
//! low outside it die, its landing ones go to the nearest airport with room or die. The candidates' sort is stable
//! (the original's `std::sort` sorted its few candidates by insertion, which keeps equal distances in order).

use super::player::PlayerMutation;
use crate::ids::FamilyId;
use crate::ids::{AtcId, PlayerHandle, SavedUnitId, UnitHandle, UnitId};
use crate::unit_ids::EEUnitActionID;
use crate::world::game_hooks::GameWorld;
use ee_base::math::types::GeTransformation;
use ee_data::known;
use std::collections::VecDeque;

/// Allocates a new `EeUnitsAtc` in [`World`](crate::world::World)'s ATC arena and returns its id.
#[cfg(test)]
pub(crate) fn alloc_atc(state: EeUnitsAtc) -> AtcId {
    crate::world::game_hooks::with_world_mut(|w| w.atcs_mut().insert(state))
}

/// Borrows the live `EeUnitsAtc` `id` (None when it is gone).
#[cfg(test)]
pub(super) fn with_atc<R>(id: AtcId, f: impl FnOnce(&EeUnitsAtc) -> R) -> Option<R> {
    crate::world::game_hooks::with_world(|w| w.atcs().get(id).map(f))
}

/// Traffic types are one-based. The player may still be in a staging
/// slot during construction or teardown, so resolve its published handle.
pub(super) fn controller(world: &crate::World, unit: &crate::world::Unit, kind: i64) -> Option<AtcId> {
    let player = world.player_by_handle(world.player_key(unit.rts.player?))?;
    let index = usize::try_from(kind.checked_sub(1)?).ok()?;
    *player.objects.air_traffic.get(index)?
}

/// Resolve a single slot and the aircraft's container together. Setting a
/// home can change both, so the next slot needs a new snapshot.
pub(super) fn airport_slot(
    world: &crate::World,
    control: AtcId,
    index: u32,
    aircraft: UnitHandle,
) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
    let slot = world.atcs().get(control)?.slots.get(index as usize)?;
    let container = world.units().get_by_handle(aircraft).and_then(|u| u.complex.container);
    let key = |id: Option<UnitId>| world.units().key_of(id?);
    Some((key(slot.airport.live()), key(container)))
}

/// A complex unit in a control's lists. A load only knows its saved ID. `RepairPointers` binds it to the arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    Saved(SavedUnitId),
    Live(UnitId),
}

impl Listed {
    /// The unit, absent until the control is repaired.
    pub fn live(self) -> Option<UnitId> {
        match self {
            Self::Live(unit) => Some(unit),
            Self::Saved(_) => None,
        }
    }
    fn saved(self) -> Option<SavedUnitId> {
        match self {
            Self::Saved(id) => Some(id),
            Self::Live(_) => None,
        }
    }
}

impl From<UnitId> for Listed {
    fn from(unit: UnitId) -> Self {
        Self::Live(unit)
    }
}

impl From<SavedUnitId> for Listed {
    fn from(id: SavedUnitId) -> Self {
        Self::Saved(id)
    }
}

/// Only one means landing. Other saved values go in the departure queue,
/// but only zero can request a departure while cargo exceeds capacity.
/// Preserve all bits for saves, checksums and the signed diagnostic dump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestKind(u32);

impl RequestKind {
    pub const TAKEOFF: Self = Self(0);
    pub const LANDING: Self = Self(1);

    pub const fn from_saved(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn saved(self) -> u32 {
        self.0
    }
}

/// One queued plane and its request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub unit: Listed,
    pub kind: RequestKind,
}

impl Item {
    pub fn new(unit: impl Into<Listed>, kind: RequestKind) -> Self {
        Self { unit: unit.into(), kind }
    }
}

/// One airport with its queues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub landing: VecDeque<Item>,
    pub takeoff: VecDeque<Item>,
    pub airport: Listed,
}

impl Slot {
    /// Both queues are read-only while accounting for the airport's
    /// cargo. Resolve a plane's weight only when it changes the balance.
    pub(super) fn room(&self, mut free: i32, in_cargo: impl Fn(UnitId) -> bool, weight: impl Fn(UnitId) -> i32) -> i32 {
        for plane in self.landing.iter().filter_map(|item| item.unit.live()) {
            if !in_cargo(plane) {
                free = free.wrapping_sub(weight(plane));
            }
        }
        for plane in self.takeoff.iter().filter_map(|item| item.unit.live()) {
            if in_cargo(plane) {
                free = free.wrapping_add(weight(plane));
            }
        }
        free
    }
    pub fn new(airport: impl Into<Listed>) -> Slot {
        Slot { landing: VecDeque::new(), takeoff: VecDeque::new(), airport: airport.into() }
    }
}

/// The class's state (`mSlots`, `mMaxCargo`, `mUsedCargo`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsAtc {
    pub slots: Vec<Slot>,
    pub max_cargo: i32,
    pub used_cargo: i32,
}

impl EeUnitsAtc {
    fn remove_item(&mut self, s: usize, takeoff: bool, i: usize) {
        if let Some(slot) = self.slots.get_mut(s) {
            let q = if takeoff { &mut slot.takeoff } else { &mut slot.landing };
            q.remove(i);
        }
    }
}

/// A candidate airport for a reroute (`EEATCCandidate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub airport: UnitId,
    pub distance: f32,
    pub free: i32,
}

// the families and the command `ClearAirportQueue` tests (ee/EEUnitKind.h, ee/EEUnit.h)

/// Queue decisions access only the supplied simulation records. The live
/// implementation must not reenter the controller or invoke a unit action.
pub trait PlaneRecords {
    fn capacity(&self, world: &crate::World, unit: UnitId) -> i32;
    fn tile(&self, world: &crate::World, unit: UnitId) -> (i64, i64);
    fn home_base(&self, world: &crate::World, unit: UnitId) -> Option<UnitId>;
    fn in_container(&self, world: &crate::World, unit: UnitId) -> bool;
    fn position(&self, world: &crate::World, unit: UnitId) -> [f32; 3];
    fn location(&self, world: &crate::World, unit: UnitId) -> GeTransformation {
        let [x, y, z] = self.position(world, unit);
        let mut t = GeTransformation::default();
        t.m[0][3] = x;
        t.m[1][3] = y;
        t.m[2][3] = z;
        t
    }
    fn traffic_type(&self, world: &crate::World, unit: UnitId) -> i64;
    fn cruise_altitude(&self, world: &crate::World, unit: UnitId) -> f32;
    fn hit_points(&self, world: &crate::World, unit: UnitId) -> i32;
    fn command_type(&self, world: &crate::World, unit: UnitId) -> EEUnitActionID;
    fn family(&self, world: &crate::World, unit: UnitId) -> FamilyId;
    fn is_aircraft(&self, world: &crate::World, unit: UnitId) -> bool;
    fn unit_id(&self, world: &crate::World, unit: UnitId) -> u32;
    fn weight(&self, world: &crate::World, unit: UnitId) -> i32;
    fn slot_room(&self, world: &crate::World, slot: &Slot) -> i32;
    /// Clear the matching passenger after a plane's last reference callback.
    fn release_exiting(&mut self, world: &mut crate::World, airport: UnitId, plane: UnitId);
    /// Revocation also applies to dying planes and never grants clearance.
    fn set_clearance(&mut self, units: &mut crate::world::Units, unit: UnitId, requested: bool) -> bool;
    fn reference(&mut self, world: &mut crate::World, unit: UnitId);
    fn resolve(&self, world: &crate::World, id: SavedUnitId) -> Option<UnitId>;
}

/// The state behind its generational [`AtcId`] handle: each access a fresh borrow that ends before the next host call.
#[derive(Clone, Copy)]
pub struct AtcRef(AtcId);

impl AtcRef {
    /// The control `id`.
    pub fn new(id: AtcId) -> Self {
        Self(id)
    }
    /// The control's id.
    pub fn id(self) -> AtcId {
        self.0
    }
    #[cfg(test)]
    pub(crate) fn with<R>(self, f: impl FnOnce(&mut EeUnitsAtc) -> R) -> R {
        crate::world::game_hooks::with_world_mut(|w| f(self.control_mut(w)))
    }
    fn control(self, world: &crate::World) -> &EeUnitsAtc {
        world.atcs().get(self.0).expect("live AtcId")
    }
    fn control_mut(self, world: &mut crate::World) -> &mut EeUnitsAtc {
        world.atcs_mut().get_mut(self.0).expect("live AtcId")
    }
    #[cfg(test)]
    fn slot_count(self) -> usize {
        self.with(|a| a.slots.len())
    }
}

pub(super) struct RestoreControl(pub AtcId, pub EeUnitsAtc);
impl PlayerMutation for RestoreControl {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        *AtcRef(self.0).control_mut(world) = self.1;
    }
}

use super::atc_views::{self, Planes};
use std::ops::ControlFlow::{self, Break, Continue};

/// All reads and ordinary reference increments stay in the borrowed phase.
/// A release may destroy the unit. Return to the driver before dispatching it.
struct Traffic<'w, R> {
    world: &'w mut crate::World,
    control: AtcRef,
    planes: &'w mut R,
}

#[derive(Debug, PartialEq)]
enum Action {
    Release(UnitId),
    Kill { unit: UnitId, complex: bool },
    Reroute(UnitId, UnitId),
}

trait Phase {
    type Output;
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action, Self::Output>;
}

/// `u->mPlayer->mAirTraffic[u->mUnitClass->mAirTrafficType - 1]` (None for no control).
pub(crate) fn air_traffic(u: &crate::world::UnitView<'_>) -> Option<crate::ids::AtcId> {
    let kind: i32 = u.class()?.unit_class().fields.air_traffic_type;
    let atc = u.player()?.player().objects.air_traffic;
    usize::try_from(kind as i64 - 1).ok().and_then(|i| atc.get(i).copied()).flatten()
}

enum Controller {
    Known(AtcRef),
    Aircraft(UnitHandle),
    Airport { unit: UnitHandle, traffic: Option<i64> },
}

impl From<AtcRef> for Controller {
    fn from(control: AtcRef) -> Self {
        Self::Known(control)
    }
}

impl Controller {
    /// Select once with the first queue edit. Releasing a plane may change
    /// its home before resuming, but the pending item belongs to this queue.
    fn resolve(&mut self, world: &crate::World) -> Option<AtcRef> {
        let control = match *self {
            Self::Known(control) => return Some(control),
            Self::Aircraft(plane) => {
                let aircraft = crate::world::UnitView::from_world_handle(world, plane)?;
                AtcRef(air_traffic(&aircraft)?)
            }
            Self::Airport { unit, traffic } => {
                let record = world.units().get_by_handle(unit)?;
                let kind = match traffic {
                    Some(kind) => kind,
                    None => i64::from(world.class(record.unit.unit_class?)?.fields.air_traffic_type),
                };
                AtcRef(controller(world, record, kind)?)
            }
        };
        *self = Self::Known(control);
        Some(control)
    }
}

/// A callback can change the queue, the airport, or a later controller.
/// Resume the same cursor only after releasing the borrow for delivery.
trait TrafficJob {
    type Output;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Action, Self::Output>;

    /// A retained holder needs no callback. Continue in this borrow until
    /// teardown, an order or a kill can change the queue under the cursor.
    fn drain(&mut self, world: &mut crate::World) -> ControlFlow<Delivery, Self::Output> {
        use super::cu_records::Release;
        loop {
            match self.advance(world) {
                Continue(result) => return Continue(result),
                Break(Action::Release(unit)) => {
                    let step = super::step::UnitStep::retained(world, unit);
                    match step.release(|_, _| ()) {
                        None | Some(Release::Retained(())) => continue,
                        Some(last) => return Break(Delivery::Last(unit, last)),
                    }
                }
                Break(Action::Kill { unit, complex }) => return Break(Delivery::Kill { unit, complex }),
                Break(Action::Reroute(plane, target)) => return Break(Delivery::Reroute(plane, target)),
            }
        }
    }

    fn drive(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Self::Output {
        use super::eu_more::{OwnedGame, UnitRecords};
        let mut game = OwnedGame { owner };
        loop {
            match game.records(|world| self.drain(world), sim_world) {
                Continue(result) => return result,
                Break(action) => action.deliver(owner, sim_world),
            }
        }
    }
}

struct OneController<P> {
    source: Controller,
    phase: P,
}

impl<P: Phase> TrafficJob for OneController<P>
where
    P::Output: Default,
{
    type Output = P::Output;

    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Action, P::Output> {
        let Some(control) = self.source.resolve(world) else { return Continue(P::Output::default()) };
        self.phase.advance(&mut Traffic { world, control, planes: &mut Planes })
    }
}

fn run<P: Phase>(
    owner: &dyn GameWorld,
    control: impl Into<Controller>,
    phase: P,
    sim_world: &mut crate::World,
) -> P::Output
where
    P::Output: Default,
{
    OneController { source: control.into(), phase }.drive(owner, sim_world)
}

enum Delivery {
    Last(UnitId, super::cu_records::Release<()>),
    Kill { unit: UnitId, complex: bool },
    Reroute(UnitId, UnitId),
}
impl Delivery {
    fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Last(unit, last) => {
                #[cfg(not(test))]
                {
                    let handle = sim_world.units().key_of(unit);
                    super::cu_fwd_view::finish_release(owner, handle, last, sim_world);
                }
                #[cfg(test)]
                let _ = (unit, last);
            }
            Self::Kill { unit, complex } => atc_views::kill(owner, unit, complex, sim_world),
            Self::Reroute(plane, target) => atc_views::reroute(owner, plane, target, sim_world),
        }
    }
}

/// A controller keeps its generation across callbacks. Resolve the next
/// controller from the current player only after finishing this one.
struct PlayerTraffic<P> {
    player: super::player::PlayerLookup,
    phases: [P; super::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC],
    index: usize,
    active: Option<AtcRef>,
}

impl<P> PlayerTraffic<P> {
    fn new(
        player: super::player::PlayerLookup,
        phases: [P; super::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC],
    ) -> Self {
        Self { player, phases, index: 0, active: None }
    }
}

impl<P: Phase<Output = ()>> TrafficJob for PlayerTraffic<P> {
    type Output = ();

    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Action> {
        while let Some(phase) = self.phases.get_mut(self.index) {
            if self.active.is_none() {
                self.active =
                    super::player::with_player_in(world, self.player, |pl| pl.objects.air_traffic[self.index])
                        .flatten()
                        .map(AtcRef);
            }
            if let Some(control) = self.active {
                phase.advance(&mut Traffic { world, control, planes: &mut Planes })?;
                self.active = None;
            }
            self.index += 1;
        }
        Continue(())
    }
}

pub fn add_cargo_weight(world: &mut crate::World, p: AtcRef, weight: i32) {
    let a = p.control_mut(world);
    a.used_cargo = a.used_cargo.wrapping_add(weight);
}

impl<R: PlaneRecords> Traffic<'_, R> {
    fn atc(&self) -> &EeUnitsAtc {
        self.control.control(self.world)
    }
    fn atc_mut(&mut self) -> &mut EeUnitsAtc {
        self.control.control_mut(self.world)
    }
    fn airport(&self, s: usize) -> Option<UnitId> {
        self.atc().slots.get(s)?.airport.live()
    }
    fn find(&self, airport: UnitId) -> Option<usize> {
        self.atc().slots.iter().position(|slot| slot.airport.live() == Some(airport))
    }
    fn item(&self, s: usize, takeoff: bool, i: usize) -> Option<UnitId> {
        self.listed(s, takeoff, i)?.live()
    }
    fn listed(&self, s: usize, takeoff: bool, i: usize) -> Option<Listed> {
        let slot = self.atc().slots.get(s)?;
        let queue = if takeoff { &slot.takeoff } else { &slot.landing };
        queue.get(i).map(|item| item.unit)
    }
    fn remove_weight(&mut self, unit: UnitId) {
        let weight = self.planes.weight(self.world, unit);
        let a = self.atc_mut();
        a.used_cargo = a.used_cargo.wrapping_sub(weight);
    }
    fn add_airport(&mut self, airport: UnitId) {
        self.planes.reference(self.world, airport);
        self.atc_mut().slots.push(Slot::new(airport));
        let capacity = self.planes.capacity(self.world, airport);
        let a = self.atc_mut();
        a.max_cargo = a.max_cargo.wrapping_add(capacity);
    }
    fn kill(&self, unit: UnitId) -> Action {
        let complex = crate::world::UnitView::from_world_id(self.world, unit).is_some_and(|u| u.is_complex());
        Action::Kill { unit, complex }
    }
    fn grant(&mut self, plane: UnitId, requested: bool) -> bool {
        self.planes.set_clearance(self.world.units_mut(), plane, requested)
    }

    /// Restoring an ID takes a holder without running a destructor or invoking
    /// a plane action. Keep the entire load in one arena generation.
    fn repair(&mut self) {
        let mut s = 0;
        while let Some(listed) = self.atc().slots.get(s).map(|slot| slot.airport) {
            let Some(airport) = self.bind(listed) else {
                self.atc_mut().slots.remove(s);
                continue;
            };
            self.atc_mut().slots[s].airport = airport.into();
            self.planes.reference(self.world, airport);
            for takeoff in [false, true] {
                let mut i = 0;
                while let Some(listed) = self.listed(s, takeoff, i) {
                    if let Some(unit) = self.bind(listed) {
                        self.replace(s, takeoff, i, unit);
                        i += 1;
                    } else {
                        self.atc_mut().remove_item(s, takeoff, i);
                    }
                }
            }
            s += 1;
        }
    }
    /// Only a freshly loaded entry still needs its unit.
    fn bind(&self, listed: Listed) -> Option<UnitId> {
        self.planes.resolve(self.world, listed.saved()?)
    }
    fn replace(&mut self, s: usize, takeoff: bool, i: usize, unit: UnitId) {
        let slot = &mut self.atc_mut().slots[s];
        let queue = if takeoff { &mut slot.takeoff } else { &mut slot.landing };
        queue[i].unit = unit.into();
        self.planes.reference(self.world, unit);
    }
}

/// A queue scan visits landings first. Removals resume at the same index;
/// replacements advance after retaining the replacement generation.
#[derive(Clone, Copy)]
enum Selection {
    Dead,
    All,
    Remove(UnitId),
    Replace(UnitId, UnitId),
}

struct Sweep {
    slot: usize,
    takeoff: bool,
    index: usize,
    selected: Selection,
    released: Option<UnitId>,
}

impl Sweep {
    fn new(slot: usize, selected: Selection) -> Self {
        Self { slot, takeoff: false, index: 0, selected, released: None }
    }
}
impl Phase for Sweep {
    type Output = ();
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
        if let Some(plane) = self.released.take() {
            if let Selection::Replace(_, new) = self.selected {
                t.replace(self.slot, self.takeoff, self.index, new);
                self.index += 1;
            } else {
                if matches!(self.selected, Selection::All | Selection::Remove(_)) {
                    t.grant(plane, false);
                }
                t.atc_mut().remove_item(self.slot, self.takeoff, self.index);
            }
        }
        loop {
            while let Some(plane) = t.item(self.slot, self.takeoff, self.index) {
                let selected = match self.selected {
                    Selection::Dead => t.planes.hit_points(t.world, plane) <= 0,
                    Selection::All => true,
                    Selection::Remove(unit) => plane == unit,
                    Selection::Replace(old, _) => plane == old,
                };
                if selected {
                    self.released = Some(plane);
                    return Break(Action::Release(plane));
                }
                self.index += 1;
            }
            if self.takeoff {
                return Continue(());
            }
            self.takeoff = true;
            self.index = 0;
        }
    }
}

/// `QueueRequest`'s answer over the cargo maximum or for an airport the control does not list.
pub(super) const REFUSED: i32 = 3;

struct Request {
    airport: UnitId,
    unit: UnitId,
    kind: Option<RequestKind>,
    previous: Option<Sweep>,
}

impl Request {
    fn new(airport: UnitId, unit: UnitId, kind: Option<RequestKind>) -> Self {
        Self { airport, unit, kind, previous: None }
    }
}

impl Phase for Request {
    type Output = i32;
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action, i32> {
        if self.previous.is_none() {
            if self.kind.is_some_and(|kind| kind != RequestKind::TAKEOFF) && t.atc().used_cargo > t.atc().max_cargo {
                return Continue(REFUSED);
            }
            let Some(slot) = t.find(self.airport) else { return Continue(REFUSED) };
            self.previous = Some(Sweep::new(slot, Selection::Remove(self.unit)));
        }
        let previous = self.previous.as_mut().unwrap();
        previous.advance(t)?;
        let Some(kind) = self.kind else { return Continue(0) };
        let s = previous.slot;
        let item = Item::new(self.unit, kind);
        if kind == RequestKind::LANDING {
            let weight = t.planes.weight(t.world, self.unit);
            if t.planes.slot_room(t.world, &t.atc().slots[s]).wrapping_sub(weight) < 0 {
                return Continue(7);
            }
            t.atc_mut().slots[s].landing.push_back(item);
        } else {
            t.atc_mut().slots[s].takeoff.push_back(item);
        }
        t.grant(self.unit, false);
        t.planes.reference(t.world, self.unit);
        Continue(0)
    }
}

/// Unit goal queues select which idle aircraft lose takeoff clearance.
#[derive(Clone, Copy)]
pub(super) enum DepartureFilter {
    All,
    Fighters,
    Bombers,
    AtomicBombers,
    None,
}

impl From<i32> for DepartureFilter {
    fn from(index: i32) -> Self {
        match index {
            0 => Self::All,
            1 => Self::Fighters,
            2 => Self::Bombers,
            3 => Self::AtomicBombers,
            _ => Self::None,
        }
    }
}

/// Takeoff cancellation revokes clearance before release. Clearing an idle
/// departure also clears the passenger that is still leaving after release.
enum Cancel {
    First(UnitId),
    Idle { airport: UnitId, filter: DepartureFilter },
}
struct Departures {
    mode: Cancel,
    pending: Option<(usize, usize, UnitId)>,
}
impl Phase for Departures {
    type Output = bool;
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action, bool> {
        let resumed = self.pending.is_some();
        let (s, start) = if let Some((s, i, unit)) = self.pending.take() {
            if let Cancel::Idle { airport, .. } = self.mode {
                t.planes.release_exiting(t.world, airport, unit);
            }
            t.atc_mut().remove_item(s, true, i);
            if matches!(self.mode, Cancel::First(_)) {
                return Continue(true);
            }
            (s, i)
        } else {
            match self.mode {
                Cancel::First(unit) => {
                    let Some((s, i)) = t.atc().slots.iter().enumerate().find_map(|(s, slot)| {
                        slot.takeoff.iter().position(|item| item.unit.live() == Some(unit)).map(|i| (s, i))
                    }) else {
                        return Continue(false);
                    };
                    (s, i)
                }
                Cancel::Idle { airport, .. } => {
                    let Some(s) = t.find(airport) else { return Continue(false) };
                    (s, 0)
                }
            }
        };
        let mut i = start;
        while let Some(unit) = t.item(s, true, i) {
            if let Cancel::Idle { filter, .. } = self.mode {
                let matched = match filter {
                    DepartureFilter::All => true,
                    DepartureFilter::Fighters => {
                        matches!(t.planes.family(t.world, unit), known::family::AIRCRAFT | known::family::SPACE_FIGHTER)
                    }
                    DepartureFilter::Bombers => t.planes.family(t.world, unit) == known::family::BOMBER,
                    DepartureFilter::AtomicBombers => t.planes.family(t.world, unit) == known::family::ATOMIC_BOMBER,
                    DepartureFilter::None => false,
                };
                if !matched || t.planes.command_type(t.world, unit) != EEUnitActionID::kActionIdle {
                    i += 1;
                    continue;
                }
            }
            t.grant(unit, false);
            self.pending = Some((s, i, unit));
            return Break(Action::Release(unit));
        }
        Continue(resumed)
    }
}

/// Snapshot the queues alongside the groups. No file I/O runs under the borrow.
fn dump(world: &crate::World, p: AtcRef, planes: &impl PlaneRecords, lines: &mut Vec<String>) {
    let a = p.control(world);
    lines.push(format!("EEAirTrafficControl::DumpOOSInformation - The max cargo weight is {}\n", a.max_cargo));
    lines.push(format!("EEAirTrafficControl::DumpOOSInformation - The used cargo weight is {}\n", a.used_cargo));
    let unit_id = |listed: Listed| listed.live().map_or(0, |unit| planes.unit_id(world, unit));
    for (s, slot) in a.slots.iter().enumerate() {
        let id = unit_id(slot.airport);
        lines.push(format!("EEAirTrafficControl::DumpOOSInformation - The Airport {s} ID is #{id:08x}\n"));
        for (name, queue) in [("Landing", &slot.landing), ("Takeoff", &slot.takeoff)] {
            for (i, item) in queue.iter().enumerate() {
                let id = unit_id(item.unit);
                lines.push(format!("EEAirTrafficControl::DumpOOSInformation - The {name} Request {i} has a unit ID of #{id:08x} with a request of {}\n",item.kind.saved() as i32));
            }
        }
    }
}

struct Swaps<'a> {
    remaining: &'a [(Option<UnitId>, Option<UnitId>)],
    sweep: Option<Sweep>,
}
impl Phase for Swaps<'_> {
    type Output = ();
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
        loop {
            if let Some(sweep) = &mut self.sweep {
                sweep.advance(t)?;
                let next = sweep.slot + 1;
                if next < t.atc().slots.len() {
                    *sweep = Sweep::new(next, sweep.selected);
                    continue;
                }
                self.sweep = None;
            }
            let Some((&(old, new), rest)) = self.remaining.split_first() else { return Continue(()) };
            self.remaining = rest;
            let [old, new] = [old, new].map(|unit| unit.filter(|&unit| t.planes.is_aircraft(t.world, unit)));
            if let Some(old) = old {
                t.remove_weight(old);
            }
            if let Some(new) = new {
                let weight = t.planes.weight(t.world, new);
                add_cargo_weight(t.world, t.control, weight);
            }
            if let Some(old) = old.filter(|_| !t.atc().slots.is_empty()) {
                let selected = new.map_or(Selection::Remove(old), |new| Selection::Replace(old, new));
                self.sweep = Some(Sweep::new(0, selected));
            }
        }
    }
}

fn first_with_room(candidates: &[Candidate], needed: i32) -> Option<UnitId> {
    candidates.iter().find(|c| c.free >= needed).map(|c| c.airport)
}

/// A lost airport keeps its original reference through all callbacks.
/// The candidate ranking is computed once after releasing dead planes.
enum Loss {
    Dead(Sweep),
    Route { found: Vec<Candidate>, takeoff: bool, index: usize },
    Empty(Sweep),
    Drop,
}
struct LostAirport {
    slot: usize,
    airport: UnitId,
    phase: Loss,
}
impl Phase for LostAirport {
    type Output = ();
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
        let s = self.slot;
        loop {
            match &mut self.phase {
                Loss::Dead(sweep) => {
                    sweep.advance(t)?;
                    let capacity = t.planes.capacity(t.world, self.airport);
                    let a = t.atc_mut();
                    a.max_cargo = a.max_cargo.wrapping_sub(capacity);
                    let airport = t.airport(s).expect("airport slot");
                    let found = t.atc().candidates_in(t.world, t.planes, airport);
                    self.phase = Loss::Route { found, takeoff: true, index: 0 };
                }
                Loss::Route { found, takeoff, index } => {
                    while let Some(unit) = t.item(s, *takeoff, *index) {
                        *index += 1;
                        if *takeoff {
                            let z = t.planes.location(t.world, unit).m[2][3];
                            if z < t.planes.cruise_altitude(t.world, unit) * 0.35f32
                                && !t.planes.in_container(t.world, unit)
                                && t.planes.hit_points(t.world, unit) > 0
                            {
                                return Break(t.kill(unit));
                            }
                        } else if t.planes.hit_points(t.world, unit) > 0 {
                            let needed = t.planes.weight(t.world, unit);
                            return Break(match first_with_room(found, needed) {
                                Some(target) => Action::Reroute(unit, target),
                                None => t.kill(unit),
                            });
                        }
                    }
                    if *takeoff {
                        *takeoff = false;
                        *index = 0;
                    } else {
                        self.phase = Loss::Empty(Sweep::new(s, Selection::All));
                    }
                }
                Loss::Empty(sweep) => {
                    sweep.advance(t)?;
                    self.phase = Loss::Drop;
                    return Break(Action::Release(self.airport));
                }
                Loss::Drop => {
                    if s < t.atc().slots.len() {
                        t.atc_mut().slots.remove(s);
                    }
                    return Continue(());
                }
            }
        }
    }
}

#[derive(Default)]
struct Landings {
    slot: usize,
    index: usize,
    removing: bool,
    divert: Option<Request>,
}
impl Phase for Landings {
    type Output = bool;
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action, bool> {
        let s = self.slot;
        if self.removing {
            t.atc_mut().remove_item(s, false, self.index);
            return Continue(true);
        }
        loop {
            if let Some(request) = self.divert.as_mut() {
                let result = request.advance(t)?;
                let unit = request.unit;
                let target = request.airport;
                self.divert = None;
                self.index += 1;
                return Break(if result == 0 { Action::Reroute(unit, target) } else { t.kill(unit) });
            }
            let Some(unit) = t.item(s, false, self.index) else { return Continue(false) };
            let weight = t.planes.weight(t.world, unit);
            if !t.grant(unit, true) || t.planes.in_container(t.world, unit) {
                self.removing = true;
                return Break(Action::Release(unit));
            }
            let slot = &t.atc().slots[s];
            if t.planes.slot_room(t.world, slot) < weight.wrapping_neg() {
                let airport = slot.airport.live().expect("airport slot");
                let found = t.atc().candidates_in(t.world, t.planes, airport);
                if let Some(target) = first_with_room(&found, weight) {
                    self.divert = Some(Request::new(target, unit, Some(RequestKind::LANDING)));
                    continue;
                }
                self.index += 1;
                return Break(t.kill(unit));
            }
            self.index += 1;
        }
    }
}

#[derive(Default)]
struct Takeoffs {
    slot: usize,
    released: Option<UnitId>,
}
impl Phase for Takeoffs {
    type Output = bool;
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action, bool> {
        let s = self.slot;
        let removed = self.released.is_some();
        if let Some(unit) = self.released.take() {
            t.grant(unit, false);
            t.atc_mut().remove_item(s, true, 0);
        }
        let Some(unit) = t.item(s, true, 0) else { return Continue(removed) };
        if t.grant(unit, true) && !takeoff_done(t.world, t.planes, t.airport(s).expect("airport slot"), unit) {
            return Continue(false);
        }
        self.released = Some(unit);
        Break(Action::Release(unit))
    }
}

#[derive(Default)]
enum Turn {
    #[default]
    Check,
    Land(Landings),
    Depart(Takeoffs),
    Lost(LostAirport),
}

/// Scan live slots in order. Removing a lost airport shifts the following
/// slot into its place. A normal tick always grants landings before takeoffs.
#[derive(Default)]
struct Airports {
    slot: usize,
    remove: Option<UnitId>,
    turn: Turn,
}
impl Phase for Airports {
    type Output = ();
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
        loop {
            let slot = self.slot;
            match &mut self.turn {
                Turn::Check => {
                    let Some(airport) = t.airport(slot) else { return Continue(()) };
                    if self.remove.is_some_and(|target| airport != target) {
                        self.slot += 1;
                    } else if self.remove.is_some() || t.planes.hit_points(t.world, airport) <= 0 {
                        self.turn = Turn::Lost(LostAirport {
                            slot,
                            airport,
                            phase: Loss::Dead(Sweep::new(slot, Selection::Dead)),
                        });
                    } else {
                        self.turn = Turn::Land(Landings { slot, ..Default::default() });
                    }
                }
                Turn::Land(landings) => {
                    landings.advance(t)?;
                    self.turn = Turn::Depart(Takeoffs { slot, ..Default::default() });
                }
                Turn::Depart(takeoffs) => {
                    takeoffs.advance(t)?;
                    self.slot += 1;
                    self.turn = Turn::Check;
                }
                Turn::Lost(loss) => {
                    loss.advance(t)?;
                    self.turn = Turn::Check;
                }
            }
        }
    }
}

/// Teardown releases departures first. The queues stay visible until all
/// their callbacks have returned, then the airport itself is released.
struct ReleaseSlot {
    slot: usize,
    takeoff: bool,
    index: usize,
    done: bool,
}
impl ReleaseSlot {
    fn new(slot: usize) -> Self {
        Self { slot, takeoff: true, index: 0, done: false }
    }
}
impl Phase for ReleaseSlot {
    type Output = ();
    fn advance(&mut self, t: &mut Traffic<'_, impl PlaneRecords>) -> ControlFlow<Action> {
        if self.done {
            return Continue(());
        }
        loop {
            if let Some(plane) = t.item(self.slot, self.takeoff, self.index) {
                self.index += 1;
                return Break(Action::Release(plane));
            }
            if !self.takeoff {
                break;
            }
            self.takeoff = false;
            self.index = 0;
        }
        let slot = &mut t.atc_mut().slots[self.slot];
        slot.landing.clear();
        slot.takeoff.clear();
        self.done = true;
        match slot.airport {
            Listed::Live(airport) => Break(Action::Release(airport)),
            // An unrepaired load never retained its units.
            Listed::Saved(_) => Continue(()),
        }
    }
}
/// `GetFreeCargoWeight` (0x54eaf7): the airport's room, -1 when it is not listed.
pub fn free_cargo_weight(world: &crate::World, p: AtcRef, h: &(impl PlaneRecords + ?Sized), airport: UnitId) -> i32 {
    let mut slots = p.control(world).slots.iter();
    slots.find(|s| s.airport.live() == Some(airport)).map_or(-1, |slot| h.slot_room(world, slot))
}

impl EeUnitsAtc {
    fn candidates_in(&self, world: &crate::World, h: &(impl PlaneRecords + ?Sized), airport: UnitId) -> Vec<Candidate> {
        let mut out = Vec::new();
        for slot in &self.slots {
            let free = h.slot_room(world, slot);
            let Some(other) = slot.airport.live() else { continue };
            if free > 0 && airport != other {
                let distance = tile_distance_squared(h.tile(world, airport), h.tile(world, other));
                out.push(Candidate { airport: other, distance, free });
            }
        }
        out.sort_by(|x, y| {
            if x.distance < y.distance {
                std::cmp::Ordering::Less
            } else if y.distance < x.distance {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        out
    }
}

/// `EEUnit::GetTileDistanceSquared` (0x54f455): `(float)(dx * dx + dy * dy)` over the tiles.
fn tile_distance_squared((ax, ay): (i64, i64), (bx, by): (i64, i64)) -> f32 {
    let dy = (ay as i32).wrapping_sub(by as i32);
    let dx = (ax as i32).wrapping_sub(bx as i32);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
}

impl EeUnitsAtc {
    /// Sum the cargo totals, airport IDs and each queued plane's ID plus request.
    fn checksum_with(&self, id: impl Fn(Listed) -> u32) -> u32 {
        let mut sum = (self.used_cargo as u32).wrapping_add(self.max_cargo as u32);
        for slot in &self.slots {
            sum = sum.wrapping_add(id(slot.airport));
            for item in slot.landing.iter().chain(&slot.takeoff) {
                sum = sum.wrapping_add(id(item.unit)).wrapping_add(item.kind.saved());
            }
        }
        sum
    }

    pub(super) fn checksum(&self, world: &crate::World) -> u32 {
        self.checksum_with(|listed| {
            listed
                .live()
                .and_then(|unit| world.units().get(unit))
                .filter(|unit| unit.rts.object_kind.is_complex())
                .map_or(0, |unit| unit.rts.unit_id)
        })
    }
}

impl EeUnitsAtc {
    /// The airport's takeoff queue length.
    pub(super) fn queue_length(&self, airport: UnitId) -> u32 {
        self.slots.iter().find(|s| s.airport.live() == Some(airport)).map_or(0, |slot| slot.takeoff.len() as u32)
    }
}

#[derive(Clone, Copy)]
pub enum AirportQueue {
    Takeoff,
    Landing,
}

/// Position in the requested queue at the plane's home airport, or -1.
pub fn queue_position(
    world: &crate::World,
    p: AtcRef,
    h: &(impl PlaneRecords + ?Sized),
    unit: UnitId,
    queue: AirportQueue,
) -> i32 {
    let a = p.control(world);
    let Some(home) = h.home_base(world, unit) else { return -1 };
    for slot in &a.slots {
        if slot.airport.live() != Some(home) {
            continue;
        }
        let q = match queue {
            AirportQueue::Takeoff => &slot.takeoff,
            AirportQueue::Landing => &slot.landing,
        };
        if let Some(i) = q.iter().position(|item| item.unit.live() == Some(unit)) {
            return i as i32;
        }
    }
    -1
}

/// `IsTakeOffDone` (0x54f6e9): outside the airport and, for air traffic type 1, at 5% of the cruise altitude above
/// it, else more than sqrt(6) away.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the original's: a NaN height or distance counts as done
fn takeoff_done(world: &crate::World, h: &(impl PlaneRecords + ?Sized), airport: UnitId, unit: UnitId) -> bool {
    let away = if h.traffic_type(world, unit) == 1 {
        let z = h.location(world, unit).m[2][3];
        let cruise = h.cruise_altitude(world, unit);
        let base = h.location(world, airport).m[2][3];
        !(z < cruise * 0.05f32 + base)
    } else {
        let at = h.location(world, airport);
        let plane = h.location(world, unit);
        !(at.distance_squared_to(&plane) <= 6.0f32)
    };
    away && !h.in_container(world, unit)
}

/// `FindNearestAirport` (0x55014c): the nearest other airport with room for the plane, or none (also with the used
/// cargo over the maximum).
pub fn find_nearest_airport(
    world: &crate::World,
    p: AtcRef,
    h: &(impl PlaneRecords + ?Sized),
    unit: UnitId,
) -> Option<UnitId> {
    let a = p.control(world);
    let needed = h.weight(world, unit);
    if a.used_cargo > a.max_cargo {
        return None;
    }
    first_with_room(&a.candidates_in(world, h, unit), needed)
}

/// Older queue fixtures keep their records in the test World's arena.
#[cfg(test)]
pub(crate) struct Fixture;
#[cfg(test)]
impl GameWorld for Fixture {
    fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        crate::world::game_hooks::with_world(f);
    }
    fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        crate::world::game_hooks::with_world_mut(f);
    }
}

/// Allocate all traffic types in index order. Nothing can reenter the player
/// until its technology setup has finished installing the new controls.
pub(super) fn initialize_player(world: &mut crate::World, player: PlayerHandle) {
    let controls = std::array::from_fn(|_| Some(world.atcs_mut().insert(EeUnitsAtc::default())));
    if let Some(player) = world.player_by_handle_mut(player) {
        player.objects.air_traffic = controls;
    }
}

/// Keep the original controller's generation across airport callbacks.
/// Look up its owner together with the first slot. Only clear the player's
/// link once the last callback has finished releasing the controller.
struct RetireControl {
    player: PlayerHandle,
    index: usize,
    controller: Option<AtcId>,
    slot: usize,
}

impl super::player::PlayerMutation for &mut RetireControl {
    type Output = Option<AtcId>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let id = match self.controller {
            Some(id) => id,
            None => world.player_by_handle(self.player)?.objects.air_traffic[self.index]?,
        };
        if let Some(control) = world.atcs().get(id) {
            if self.slot < control.slots.len() {
                self.controller = Some(id);
                return Some(id);
            }
            world.atcs_mut().remove(id);
        }
        if let Some(player) = world.player_by_handle_mut(self.player) {
            player.objects.air_traffic[self.index] = None;
        }
        None
    }
}

/// Deleting an airport can release a unit's last reference. Empty slots
/// and controls can be retired immediately without leaving the world.
pub(super) struct RetireTraffic(RetireControl);
pub(super) struct AirportRelease {
    controller: AtcRef,
    slot: usize,
}

impl AirportRelease {
    pub(super) fn release(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        run(owner, self.controller, ReleaseSlot::new(self.slot), sim_world);
    }
}

impl RetireTraffic {
    pub(super) fn new(player: PlayerHandle) -> Self {
        Self(RetireControl { player, index: 0, controller: None, slot: 0 })
    }
    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<AirportRelease> {
        let state = &mut self.0;
        while state.index < super::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC {
            if let Some(id) = state.apply_in(world) {
                let slot = state.slot;
                state.slot += 1;
                return Some(AirportRelease { controller: AtcRef(id), slot });
            }
            state.index += 1;
            state.controller = None;
            state.slot = 0;
        }
        None
    }
}

// ---- internal methods over the live units

#[cfg(not(test))]
pub(super) fn register_plane_weight(world: &mut crate::World, unit: UnitHandle) {
    let Some(unit) = world.units().id_of_handle(unit) else { return };
    if let Some(id) = crate::world::UnitView::from_world_id(world, unit).as_ref().and_then(super::uc_view::air_traffic)
    {
        let weight = super::atc_views::plane_weight(world, unit);
        add_cargo_weight(world, AtcRef(id), weight);
    }
}
/// Losing an airport may reroute or kill planes. Resume the selected
/// controller after each delivery and clear collisions only at the end.
struct TrafficLoss {
    unit: UnitHandle,
    airport: Option<OneController<Airports>>,
}

impl TrafficLoss {
    fn begin(&self, world: &mut crate::World) -> Option<OneController<Airports>> {
        let id = world.units().id_of_handle(self.unit)?;
        let (unit, class) = super::rec::unit_and_class_in(world, self.unit)?;
        let class = class?;
        let control = AtcRef(controller(world, unit, i64::from(class.fields.air_traffic_type))?);
        if !class.fields.is_air_base() {
            Traffic { world, control, planes: &mut Planes }.remove_weight(id);
            return None;
        }
        Some(OneController {
            source: Controller::Known(control),
            phase: Airports { remove: Some(id), ..Default::default() },
        })
    }
}

impl TrafficJob for TrafficLoss {
    type Output = ();
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Action> {
        if self.airport.is_none() {
            self.airport = self.begin(world);
        }
        if let Some(queue) = &mut self.airport {
            queue.advance(world)?;
        }
        use super::cu_records::{Change, Field};
        Change::Field(Field::ClearCollision).apply(world, Some(self.unit));
        Continue(())
    }
}

pub(super) fn lose_unit(owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
    TrafficLoss { unit, airport: None }.drive(owner, sim_world);
}

#[derive(Clone, Copy)]
pub(crate) struct Airport {
    pub(crate) control: AtcId,
    unit: UnitId,
}

impl Airport {
    /// Traffic type belongs to the part. The complex unit owns the air base.
    pub(crate) fn resolve(world: &crate::World, handle: UnitHandle) -> Option<Self> {
        let unit = world.units().get_by_handle(handle)?;
        let kind = world.class(unit.unit.unit_class?)?.fields.air_traffic_type as usize;
        let id = unit.unit.complex_unit?;
        let complex = world.units().get(id)?;
        if !world.class(complex.unit.unit_class?)?.fields.is_air_base() {
            return None;
        }
        let control = (*world.player(complex.rts.player?)?.objects.air_traffic.get(kind.checked_sub(1)?)?)?;
        Some(Self { control, unit: id })
    }

    pub(crate) fn register(self, world: &mut crate::World) {
        if world.units().contains(self.unit) {
            add_airport_in(world, self.control, self.unit);
        }
    }

    pub(crate) fn remove(self, owner: &dyn GameWorld, world: &mut crate::World) {
        if world.units().contains(self.unit) {
            airport_removed(owner, self.control, self.unit, world);
        }
    }
}

/// Register an airport while its controller and unit generation are still borrowed.
/// Taking a reference and accounting for capacity cannot dispatch unit callbacks.
pub(crate) fn add_airport_in(world: &mut crate::World, p: AtcId, airport: UnitId) {
    Traffic { world, control: AtcRef(p), planes: &mut Planes }.add_airport(airport);
}
pub fn host_queue_request(
    owner: &dyn GameWorld,
    p: AtcId,
    airport: UnitId,
    unit: UnitId,
    kind: RequestKind,
    sim_world: &mut crate::World,
) -> i32 {
    run(owner, AtcRef(p), Request::new(airport, unit, Some(kind)), sim_world)
}
pub(super) fn airport_room(world: &crate::World, p: AtcId, airport: UnitId) -> i32 {
    free_cargo_weight(world, AtcRef(p), &Planes, airport)
}
#[cfg(not(test))]
pub(super) fn cancel_takeoff(owner: &dyn GameWorld, aircraft: UnitHandle, sim_world: &mut crate::World) {
    let Some(unit) = sim_world.units().id_of_handle(aircraft) else { return };
    run(owner, Controller::Aircraft(aircraft), Departures { mode: Cancel::First(unit), pending: None }, sim_world);
}
#[cfg(not(test))]
pub(super) fn clear_airport_queue(
    owner: &dyn GameWorld,
    unit: UnitHandle,
    filter: DepartureFilter,
    sim_world: &mut crate::World,
) {
    let Some(airport) = sim_world.units().id_of_handle(unit) else { return };
    run(
        owner,
        Controller::Airport { unit, traffic: None },
        Departures { mode: Cancel::Idle { airport, filter }, pending: None },
        sim_world,
    );
}

#[cfg(not(test))]
pub(super) fn remove_airport(owner: &dyn GameWorld, unit: UnitHandle, traffic: i64, sim_world: &mut crate::World) {
    let Some(airport) = sim_world.units().id_of_handle(unit) else { return };
    run(
        owner,
        Controller::Airport { unit, traffic: Some(traffic) },
        Airports { remove: Some(airport), ..Default::default() },
        sim_world,
    );
}

/// The command supplies a live registry ID. Keep the exact controller and
/// airport selected by the first edit across callbacks, even if the ID is reused.
struct ClearOrder {
    id: u32,
    queue: Option<OneController<Departures>>,
}
impl ClearOrder {
    fn select(&self, world: &crate::World) -> Option<OneController<Departures>> {
        let order = super::unit_queries::UnitQueries::order(self.id).resolve(world);
        let class = order.unit()?.unit.unit_class.and_then(|id| world.class(id));
        // An unclassified airport historically uses the first control.
        let index = class.map_or(1, |class| class.fields.air_traffic_type as usize).checked_sub(1)?;
        let control = (*order.owner()?.objects.air_traffic.get(index)?)?;
        let airport = world.units().id_of_handle(order.handle)?;
        Some(OneController {
            source: Controller::Known(AtcRef(control)),
            phase: Departures { mode: Cancel::Idle { airport, filter: DepartureFilter::All }, pending: None },
        })
    }
}
impl TrafficJob for ClearOrder {
    type Output = bool;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Action, bool> {
        if self.queue.is_none() {
            self.queue = self.select(world);
        }
        self.queue.as_mut().map_or(Continue(false), |q| q.advance(world))
    }
}

#[cfg(not(test))]
pub(super) fn clear_order(owner: &dyn GameWorld, id: u32, sim_world: &mut crate::World) {
    ClearOrder { id, queue: None }.drive(owner, sim_world);
}
pub(super) fn request_queued(world: &crate::World, p: AtcId, plane: UnitId) -> bool {
    let control = AtcRef(p);
    queue_position(world, control, &Planes, plane, AirportQueue::Landing) >= 0
        || queue_position(world, control, &Planes, plane, AirportQueue::Takeoff) >= 0
}
pub fn host_remove_plane(owner: &dyn GameWorld, p: AtcId, airport: UnitId, unit: UnitId, sim_world: &mut crate::World) {
    run(owner, AtcRef(p), Request::new(airport, unit, None), sim_world);
}
/// A native candidate owns fresh controls, but no published player table.
/// Check the complete set of saved IDs before taking the first holder.
/// Unlike live repair, a missing airport or queued aircraft rejects the
/// archive instead of silently removing the corresponding entry.
pub(super) fn restore_native(
    world: &mut crate::World,
    player: PlayerHandle,
    saved: &[EeUnitsAtc; crate::units::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC],
) -> Result<(), &'static str> {
    let controls = world.player_by_handle(player).ok_or("missing native air traffic owner")?.objects.air_traffic;
    for (control, records) in controls.into_iter().zip(saved) {
        let current = control.and_then(|id| world.atcs().get(id)).ok_or("missing native air traffic control")?;
        if !current.slots.is_empty() {
            return Err("native air traffic already installed");
        }
        for slot in &records.slots {
            let queued = slot.landing.iter().chain(&slot.takeoff).map(|item| item.unit);
            for listed in std::iter::once(slot.airport).chain(queued) {
                let saved_id = listed.saved().ok_or("invalid native air traffic ID")?;
                if Planes.resolve(world, saved_id).is_none() {
                    return Err("unresolved native air traffic unit");
                }
            }
        }
    }
    for (control, records) in controls.into_iter().zip(saved) {
        RestoreControl(control.expect("checked air traffic control"), records.clone()).apply_in(world);
    }
    repair_player(world, player);
    Ok(())
}

/// Pointer repair only retains units. No callback can change the controls.
pub(super) fn repair_player(world: &mut crate::World, player: PlayerHandle) {
    let Some(pl) = world.player_by_handle(player) else { return };
    for id in pl.objects.air_traffic.into_iter().flatten() {
        Traffic { world, control: AtcRef(id), planes: &mut Planes }.repair();
    }
}
pub(super) fn nearest_airport(world: &crate::World, p: AtcId, unit: UnitId) -> Option<UnitId> {
    find_nearest_airport(world, AtcRef(p), &Planes, unit)
}
/// Carry the exact queue position past a callback. A player whose traffic
/// runs entirely in the sweep's world borrow needs no continuation.
pub(super) struct PendingTraffic {
    job: PlayerTraffic<Airports>,
    callback: Delivery,
}
impl PendingTraffic {
    pub(super) fn begin(world: &mut crate::World, player: PlayerHandle) -> Option<Box<Self>> {
        let mut job =
            PlayerTraffic::<Airports>::new(super::player::PlayerLookup::SlotOf(Some(player)), Default::default());
        let callback = job.drain(world).break_value()?;
        Some(Box::new(Self { job, callback }))
    }

    pub(super) fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        let Self { mut job, callback } = self;
        callback.deliver(owner, sim_world);
        job.drive(owner, sim_world);
    }
}

// ---- the entry points

/// `RemoveAirport(airport)` (the airport is gone)
pub fn airport_removed(owner: &dyn GameWorld, p: AtcId, airport: UnitId, sim_world: &mut crate::World) {
    run(owner, AtcRef(p), Airports { remove: Some(airport), ..Default::default() }, sim_world);
}
/// Air traffic in the player's out-of-sync report, in controller slot order.
pub fn dump_player(world: &crate::World, player: PlayerHandle) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(p) = world.player_by_handle(player) {
        for control in p.objects.air_traffic.into_iter().flatten() {
            dump(world, AtcRef(control), &Planes, &mut lines);
        }
    }
    lines
}
/// `ReplaceUnits`: (old, new) pairs (the physics' `EEPUnitSwap`s)
pub(super) fn replace_player_units(
    owner: &dyn GameWorld,
    player: PlayerHandle,
    swaps: &[(UnitHandle, UnitHandle)],
    sim_world: &mut crate::World,
) {
    let units = sim_world.units();
    let swaps: Vec<_> = swaps.iter().map(|&(old, new)| (units.id_of_handle(old), units.id_of_handle(new))).collect();
    let phases = std::array::from_fn(|_| Swaps { remaining: &swaps, sweep: None });
    PlayerTraffic::new(player.into(), phases).drive(owner, sim_world);
}

impl EeUnitsAtc {
    /// The number of airports.
    pub fn slot_count(&self) -> u32 {
        self.slots.len() as u32
    }
}

#[cfg(test)]
#[path = "atc_tests.rs"]
mod tests;
