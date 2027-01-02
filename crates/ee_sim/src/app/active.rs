//! The world's active unit lists as one object (`EEWorld`'s `mActivateQueue`, `mDeactivateQueue`, `mActiveUnits`
//! and, through [`crate::units::order`], `mUpdateUnits`): the queues of units to start and stop stepping, the set of
//! the stepped units, and the moves between them (`ActivateUnit`, `DeactivateUnit`, `UpdateActiveUnits`,
//! `RebuildActiveUnits`, `Clear`'s and a load's). Units are their handle ids (`EEUnitHandleID`: the unit's id).
//!
//! The active set, update order and queues each own references. Transfers
//! borrow the World until a final release needs to run a destructor.
//!
//! Determinism: vectors in the deques' order and a `BTreeSet` (`std::map`'s order by id); nothing hashes.

#[cfg(test)]
use crate::ids::ClassId;
use ee_data::known;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{PlayerHandle, UnitHandle, UnitHandleKey};
use crate::units::order::UpdateOrder;
use crate::world::outputs::UnitSwap;

/// Unit lists tracked by the tick and persisted in save order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepList {
    Update,
    Activate,
    Deactivate,
}

impl StepList {
    pub const SAVE_ORDER: [Self; 3] = [Self::Update, Self::Activate, Self::Deactivate];

    pub(super) fn ids<'a>(self, lists: &'a ActiveLists, order: &'a UpdateOrder) -> &'a [u32] {
        match self {
            Self::Update => order.ids(),
            Self::Activate => &lists.activate,
            Self::Deactivate => &lists.deactivate,
        }
    }
}

/// The queues and the stepped set.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct ActiveLists {
    /// Each pair holds both unit references until the physics flush.
    swaps: Vec<[UnitHandle; 2]>,
    /// `mActivateQueue` (each entry holds a reference)
    pub activate: Vec<u32>,
    /// The units those entries hold. While a load replaces a game, an ID alone can name a unit of either.
    activating: BTreeMap<u32, UnitHandle>,
    /// `mDeactivateQueue` (each entry holds a reference)
    pub deactivate: Vec<u32>,
    /// Waiting deactivations before assignment of an RTS id. Each holds its unit alive.
    unborn: Vec<UnitHandle>,
    /// Ordered (unit, creator) pairs. Each entry holds its unit alive until flush.
    pub(crate) placements: Vec<(crate::ids::UnitHandle, Option<crate::ids::UnitHandle>)>,
    /// `mActiveUnits`' keys (each holds a reference, as does its entry in the stepped list)
    pub active: BTreeSet<u32>,
}

impl ActiveLists {
    /// StepList omits work that still holds addresses instead of roster IDs.
    pub(crate) fn has_pending_handles(&self) -> bool {
        !self.swaps.is_empty() || !self.unborn.is_empty() || !self.placements.is_empty()
    }

    fn activate(&mut self, id: u32) -> bool {
        if self.activate.contains(&id) {
            return false;
        }
        self.activate.push(id);
        true
    }

    fn deactivate(&mut self, id: u32) -> bool {
        if self.deactivate.contains(&id) {
            return false;
        }
        self.deactivate.push(id);
        true
    }

    /// Even after assignment of an id, the waiting queue keeps its reference
    /// until it drains at the start of the tick.
    pub(super) fn deactivate_unit(&mut self, unit: UnitHandle, id: u32) -> bool {
        if self.unborn.contains(&unit) {
            return false;
        }
        if id == u32::MAX {
            self.unborn.push(unit);
            true
        } else {
            self.deactivate(id)
        }
    }
}

/// The earliest matching pair determines the role, even when a unit is
/// replaced twice before the world flushes.
fn classify(
    swaps: &[[UnitHandle; 2]],
    unit: UnitHandle,
    facts: impl Fn(UnitHandle) -> (Option<PlayerHandle>, bool),
) -> i32 {
    let Some(&[old, new]) = swaps.iter().find(|pair| pair.contains(&unit)) else { return 0 };
    let (from, was_citizen) = facts(old);
    let (to, citizen) = facts(new);
    let kind = match (from == to, was_citizen, citizen) {
        (false, _, _) => 2,
        (true, true, false) => 5,
        (true, false, true) => 6,
        _ => 1,
    };
    if old == unit {
        kind
    } else {
        kind + 2
    }
}

/// Resolve the first matching replacement in the caller's unit snapshot.
/// Keep staged player handles in comparisons during load and conversion.
pub(crate) fn swap_kind(w: &crate::World, unit: impl UnitHandleKey) -> i32 {
    let Some(unit) = unit.key().filter(|&unit| w.units().get_by_handle(unit).is_some()) else { return 0 };
    classify(&w.active_lists.swaps, unit, |handle| {
        let u = w.units().get_by_handle(handle).expect("referenced swap unit");
        (u.rts.player.and_then(|id| w.player_key(id)), u.complex.is_citizen)
    })
}

impl ActiveLists {
    fn start(&mut self, order: &mut UpdateOrder, id: u32) {
        order.push(id);
        self.active.insert(id);
    }

    pub const fn new() -> Self {
        ActiveLists {
            swaps: Vec::new(),
            activate: Vec::new(),
            activating: BTreeMap::new(),
            deactivate: Vec::new(),
            unborn: Vec::new(),
            placements: Vec::new(),
            active: BTreeSet::new(),
        }
    }
}

/// Rebuild the stepping order after the old queues have released their references.
/// Walking the placement chain and retaining units never dispatches callbacks.
fn start_placed(world: &mut crate::World) {
    start_where(world, |_, _| true);
}

/// A game steps each living unit on its map, or has queued it. Start those that a saved game has in no list, and say
/// how many. Such saves were made in tests of the scenario editor in which nothing moved: the editor's last load took
/// effect at the test's first tick and put its own, older lists back.
pub(crate) fn start_forgotten(world: &mut crate::World) -> usize {
    start_where(world, |world, unit| {
        let (lists, id) = (&world.active_lists, unit.rts.unit_id);
        unit.unit.hit_points > 0
            && !lists.active.contains(&id)
            && !lists.activate.contains(&id)
            && !lists.deactivate.contains(&id)
    })
}

fn start_where(world: &mut crate::World, wanted: impl Fn(&crate::World, &crate::world::Unit) -> bool) -> usize {
    fn candidate(world: &crate::World, unit: &crate::world::Unit) -> Option<(crate::ids::UnitId, u32)> {
        let key = unit.unit.complex_unit?;
        let cx = world.units().get(key)?;
        if cx.complex.previous_part.is_some()
            || cx.rts.tile_xy.is_none()
            || world.class(cx.unit.unit_class?)?.fields.unit_type == known::unit::PATHPOINT
            || (world.class(unit.unit.unit_class?)?.fields.is_inactive && cx.unit.hit_points > 0)
        {
            return None;
        }
        Some((key, cx.rts.unit_id))
    }
    let mut started = 0;
    let mut next = world.units().chain_first;
    while let Some(unit) = next.and_then(|key| world.units().get(key)) {
        next = unit.tile_node.and_then(|link| world.units().id_of_handle(link.next));
        if let Some((key, id)) = candidate(world, unit).filter(|_| wanted(world, unit)) {
            world.active_lists.start(&mut world.update_order, id);
            // The stepped list and active set each hold a reference.
            world.units_mut().add_holder(key);
            world.units_mut().add_holder(key);
            started += 1;
        }
    }
    started
}

/// Active lists borrow a World or an isolated pair of lists for tests.
pub enum Lists<'a> {
    /// Borrowed directly from an already-locked [`crate::World`].
    InWorld(&'a RefCell<&'a mut crate::World>),
    /// A test's own lists (no global `World` touched).
    Local { lists: &'a RefCell<ActiveLists>, order: &'a RefCell<UpdateOrder> },
}

pub(crate) struct Roster<'a> {
    pub(crate) units: &'a mut crate::world::unit::Units,
    pub(crate) classes: &'a crate::world::UnitClassTable,
}

// The published roster can include staged players. A standalone simulation
// uses its installed slots and can have gaps in that range.
pub(crate) fn player_limit(world: &crate::World) -> usize {
    crate::world::WorldView::from_world(world)
        .map_or_else(|| world.players().last().map_or(0, |(id, _)| id.index() + 1), |view| view.num_players() as usize)
}

pub(crate) fn player_at(world: &crate::World, index: usize) -> Option<crate::ids::PlayerHandle> {
    if let Some(view) = crate::world::WorldView::from_world(world) {
        return view.player(index).map(|p| p.key());
    }
    world.player(crate::ids::PlayerId::from_index(index)?).map(crate::world::Player::handle)
}

/// Commit pending simulation work in physics order. Resolve each slot again
/// after callbacks. Placements and removals share the initial player count,
/// while swap notification uses the roster as it stands after births.
#[cfg(not(test))]
pub fn flush_world(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
    Phase::placement(true).run(owner, None, None, sim_world);
}

/// Deliver swaps to the installed round only. The game path instead reads
/// the current published manager after each camera notification.
#[cfg(not(test))]
pub fn flush_scenario(
    owner: &dyn crate::world::game_hooks::GameWorld,
    manager: crate::ids::ScenarioManagerId,
    sim_world: &mut crate::World,
) {
    Phase::placement(true).run(owner, Some(manager), None, sim_world);
}

#[cfg(not(test))]
pub(crate) fn finish_tick(
    owner: &dyn crate::world::game_hooks::GameWorld,
    manager: Option<crate::ids::ScenarioManagerId>,
    clock: &crate::units::physics_save::SessionClock,
    end_ms: u32,
    sim_world: &mut crate::World,
) -> bool {
    Phase::placement(true).run(owner, manager, Some((clock, end_ms)), sim_world)
}

/// Keep all swaps visible to swap-kind queries until the last release.
/// Camera delivery precedes scenario ID replacement. Effects delivery
/// follows it, before either holder can be released.
#[derive(Default)]
struct SwapCursor {
    installed: Option<crate::ids::ScenarioManagerId>,
    index: usize,
    pending: Option<UnitSwap>,
    releases: Option<std::array::IntoIter<UnitHandle, 2>>,
}

enum SwapStep {
    Camera,
    Release([UnitHandle; 2]),
    Done,
}

impl SwapCursor {
    /// Deliver both notifications before dropping either reference. Only a
    /// final release needs to leave this borrow and dispatch a destructor.
    fn resume(&mut self, world: &mut crate::World) -> DrainStep {
        if let Some(releases) = &mut self.releases {
            for handle in releases {
                if let Some(last) = release(world, handle, 1) {
                    return DrainStep::Destroy(last);
                }
            }
            self.releases = None;
        }
        match self.advance(world) {
            SwapStep::Camera => DrainStep::Deliver,
            SwapStep::Release(pair) => {
                self.releases = Some(pair.into_iter());
                DrainStep::Deliver
            }
            SwapStep::Done => DrainStep::Done,
        }
    }

    fn advance(&mut self, world: &mut crate::World) -> SwapStep {
        if let Some(pair) = self.pending.take() {
            let manager = self.installed.or_else(|| crate::scenario::entry::current_manager_in(world));
            world.finish_unit_swap(pair, manager);
            self.index += 1;
            return SwapStep::Release(pair.handles(world).expect("held swap units"));
        }
        let Some(&[old, new]) = world.active_lists.swaps.get(self.index) else {
            world.active_lists.swaps.clear();
            return SwapStep::Done;
        };
        self.pending = Some(world.begin_unit_swap(old, new));
        SwapStep::Camera
    }
}

/// Each queue is detached at the point it is first visited. A destructor
/// may append to a later queue or replace a unit before the next ID is
/// resolved. The iterators own their remaining work across those calls.
#[derive(Default)]
struct Transfers {
    unborn: Option<std::vec::IntoIter<UnitHandle>>,
    activate: Option<std::vec::IntoIter<u32>>,
    deactivate: Option<std::vec::IntoIter<u32>>,
}

/// Replacement pairs still held by the world, in notification order.
pub(crate) fn queued_swaps(world: &crate::World) -> &[[UnitHandle; 2]] {
    &world.active_lists.swaps
}

/// Capture only the notification batch. Each recipient is looked up again
/// when its turn arrives, and the live queue can grow during notification.
fn swap_notifications(world: &crate::World) -> (usize, Vec<[UnitHandle; 2]>) {
    let swaps = &world.active_lists.swaps;
    if swaps.is_empty() {
        return (0, Vec::new());
    }
    (player_limit(world), swaps.clone())
}

#[derive(Debug, PartialEq)]
pub struct LastHolder {
    handle: UnitHandle,
    generation: crate::ids::UnitId,
}

#[cfg(not(test))]
impl LastHolder {
    /// Run destruction only after leaving the edit that found the last reference.
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        owner.release_generation(Some(self.handle), self.generation, sim_world);
    }
}

/// A final reference stays live until the driver dispatches destruction.
/// Normal decrements can finish directly on this borrow.
fn release(world: &mut crate::World, handle: impl UnitHandleKey, count: usize) -> Option<LastHolder> {
    let handle = handle.key()?;
    let generation = world.units().id_of_handle(handle)?;
    for _ in 0..count {
        if world.units_mut().release_holder(generation)? == 0 {
            return Some(LastHolder { handle, generation });
        }
    }
    None
}

fn held(world: &crate::World, id: u32) -> Option<UnitHandle> {
    world.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Held)
}

impl Transfers {
    fn births(&mut self, world: &mut crate::World, transfer: bool) -> Option<LastHolder> {
        let waiting = self.unborn.get_or_insert_with(|| std::mem::take(&mut world.active_lists.unborn).into_iter());
        for handle in waiting {
            if transfer {
                let Some(unit) = world.units().get_by_handle(handle) else { continue };
                let id = unit.rts.unit_id;
                if id != u32::MAX && world.active_lists.deactivate(id) {
                    continue;
                }
            }
            if let Some(last) = release(world, handle, 1) {
                return Some(last);
            }
        }
        None
    }

    /// Start and stop units under one exclusive World borrow. Insertion
    /// retains the set and update list. Every entry gives up its queue
    /// holder, including a duplicate activation or an inactive removal.
    fn tick(&mut self, world: &mut crate::World) -> Option<LastHolder> {
        if let Some(last) = self.births(world, true) {
            return Some(last);
        }
        let starts = self.activate.get_or_insert_with(|| {
            world.active_lists.activating.clear();
            std::mem::take(&mut world.active_lists.activate).into_iter()
        });
        for id in starts {
            let handle = held(world, id);
            if world.active_lists.active.insert(id) {
                world.update_order.push(id);
                if let Some(key) = world.units().id_of_handle(handle) {
                    world.units_mut().add_holder(key);
                    world.units_mut().add_holder(key);
                }
            }
            if let Some(last) = release(world, handle, 1) {
                return Some(last);
            }
        }
        let stops =
            self.deactivate.get_or_insert_with(|| std::mem::take(&mut world.active_lists.deactivate).into_iter());
        for id in stops {
            let stopped = world.active_lists.active.contains(&id) && world.update_order.erase(id);
            if stopped {
                world.active_lists.active.remove(&id);
            }
            let handle = held(world, id);
            if let Some(last) = release(world, handle, if stopped { 3 } else { 1 }) {
                return Some(last);
            }
        }
        None
    }
}

/// A clear takes both pending queues before the first release. Detach the
/// order only after unborn releases, then the set after the order releases.
#[derive(Default)]
struct ClearLists {
    pending: Transfers,
    order: Option<std::vec::IntoIter<u32>>,
    set: Option<std::collections::btree_set::IntoIter<u32>>,
}

fn release_ids(world: &mut crate::World, ids: &mut impl Iterator<Item = u32>) -> Option<LastHolder> {
    for id in ids {
        let handle = held(world, id);
        if let Some(last) = release(world, handle, 1) {
            return Some(last);
        }
    }
    None
}

impl ClearLists {
    fn resume(&mut self, world: &mut crate::World) -> Option<LastHolder> {
        let starts =
            self.pending.activate.get_or_insert_with(|| std::mem::take(&mut world.active_lists.activate).into_iter());
        let stops = self
            .pending
            .deactivate
            .get_or_insert_with(|| std::mem::take(&mut world.active_lists.deactivate).into_iter());
        for id in starts {
            let queued = world.active_lists.activating.remove(&id);
            let handle = queued.or_else(|| held(world, id));
            if let Some(last) = release(world, handle, 1) {
                return Some(last);
            }
        }
        if let Some(last) = release_ids(world, stops) {
            return Some(last);
        }
        if let Some(last) = self.pending.births(world, false) {
            return Some(last);
        }
        let order = self.order.get_or_insert_with(|| world.update_order.take_ids().into_iter());
        if let Some(last) = release_ids(world, order) {
            return Some(last);
        }
        let set = self.set.get_or_insert_with(|| std::mem::take(&mut world.active_lists.active).into_iter());
        release_ids(world, set)
    }
}

/// Release the detached queue in order. Only a final holder can trigger
/// destruction, and placements queued by that destructor belong to a later batch.
fn release_placements(
    world: &mut crate::World,
    queued: &mut impl Iterator<Item = crate::units::placement::QueuedPlacement>,
) -> DrainStep {
    queued.find_map(|(unit, _)| release(world, unit, 1)).into()
}

#[cfg(not(test))]
pub(crate) fn flush_placements(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
    Phase::placement(false).run(owner, None, None, sim_world);
}

#[cfg(not(test))]
pub(crate) fn drain_roster(
    owner: &dyn crate::world::game_hooks::GameWorld,
    walk: crate::units::player_roster::RosterWalk,
    sim_world: &mut crate::World,
) {
    Phase::Roster(walk).run(owner, None, None, sim_world);
}

#[cfg(not(test))]
use crate::units::{
    physics_tick::{PhysicsTick, TickStart},
    tick_driver::{StandaloneTimers, TimerSample},
};

#[cfg(not(test))]
type TurnData = std::sync::Arc<ee_data::tables::SimulationData>;

#[cfg(not(test))]
pub(crate) struct AdmittedTurn {
    pub(crate) timing: PhysicsTick,
    pub(crate) data: TurnData,
    pub(crate) civilization_enabled: bool,
    pub(crate) timers: TimerSample,
}

enum DrainStep {
    #[cfg(not(test))]
    Draw(TickStart, TurnData),
    #[cfg(not(test))]
    NotifyRoster,
    #[cfg(not(test))]
    NotifySwaps,
    #[cfg(not(test))]
    Place(crate::units::placement::PlacedUnit),
    Deliver,
    Destroy(LastHolder),
    Done,
}

impl From<Option<LastHolder>> for DrainStep {
    fn from(last: Option<LastHolder>) -> Self {
        last.map_or(Self::Done, Self::Destroy)
    }
}

/// A server installed the round and projectile store before load repairs.
/// Direct stepping must install them here, including on an idle turn.
#[cfg(not(test))]
pub(crate) enum TurnSetup<'a> {
    Live,
    Direct(Option<crate::units::game_over::OfflineVictory>),
    Server(Option<&'a mut f32>),
}

#[cfg(not(test))]
impl TurnSetup<'_> {
    fn prepare(&mut self, world: &mut crate::World) {
        match self {
            Self::Live => {}
            Self::Direct(victory) => {
                world.bind_offline_round(*victory);
                world.start_offline_projectiles();
            }
            Self::Server(speed) => {
                // An idle batch can still change the scenario rate.
                if let (Some(target), Some(value)) = (speed.take(), world.standalone_speed()) {
                    *target = value;
                }
            }
        }
    }
}

#[cfg(not(test))]
enum Phase<'a> {
    Placement {
        physics: bool,
        batch: Option<crate::units::placement::PlacementBatch>,
        releasing: Option<std::vec::IntoIter<crate::units::placement::QueuedPlacement>>,
    },
    Roster(crate::units::player_roster::RosterWalk),
    Additions(crate::units::player_roster::RosterWalk, usize),
    Births(Transfers, usize),
    Notifications(Box<crate::cp::player_game::SwapNotifications>, usize),
    Swaps(SwapCursor, usize),
    Start {
        start_ms: u32,
        setup: TurnSetup<'a>,
        activation: Option<Activation<'a>>,
        resumed: Option<(TickStart, f32, TurnData)>,
    },
    Tick(Transfers, Option<Activation<'a>>),
    Civilization(Activation<'a>),
}

#[cfg(not(test))]
impl Phase<'_> {
    fn placement(physics: bool) -> Self {
        Self::Placement { physics, batch: None, releasing: None }
    }

    /// Keep the initial roster limit through removal. Only swap recipients
    /// use the later limit sampled after births. Cross a phase boundary in
    /// the same borrow unless it has left output for the driver.
    fn advance(&mut self, world: &mut crate::World, installed: Option<crate::ids::ScenarioManagerId>) -> DrainStep {
        use crate::units::placement::{take_queued, PlacementBatch};
        use crate::units::player_roster::RosterWalk;
        loop {
            *self = match self {
                Self::Placement { physics, batch, releasing } => {
                    let batch = batch.get_or_insert_with(|| PlacementBatch::start(world, *physics));
                    if releasing.is_none() {
                        if let Some(entry) = batch.place_next(world) {
                            return DrainStep::Place(entry);
                        }
                    }
                    let queue = releasing.get_or_insert_with(|| take_queued(world).into_iter());
                    if let DrainStep::Destroy(last) = release_placements(world, queue) {
                        return DrainStep::Destroy(last);
                    }
                    if !*physics {
                        return DrainStep::Done;
                    }
                    Self::Additions(RosterWalk::additions(batch.players), batch.players)
                }
                Self::Roster(walk) => {
                    return if walk.advance(world) { DrainStep::NotifyRoster } else { DrainStep::Done }
                }
                Self::Additions(walk, players) => {
                    if walk.advance(world) {
                        return DrainStep::NotifyRoster;
                    }
                    Self::Births(Transfers::default(), *players)
                }
                Self::Births(pending, players) => {
                    if let Some(last) = pending.births(world, true) {
                        return DrainStep::Destroy(last);
                    }
                    let (limit, swaps) = swap_notifications(world);
                    if swaps.is_empty() {
                        Self::Roster(RosterWalk::removals(*players))
                    } else {
                        let notices = crate::cp::player_game::SwapNotifications::new(limit, swaps);
                        Self::Notifications(Box::new(notices), *players)
                    }
                }
                Self::Notifications(notices, players) => {
                    if notices.advance(world) {
                        return DrainStep::NotifySwaps;
                    }
                    Self::Swaps(SwapCursor { installed, ..Default::default() }, *players)
                }
                Self::Swaps(cursor, players) => match cursor.resume(world) {
                    DrainStep::Done => Self::Roster(RosterWalk::removals(*players)),
                    action => return action,
                },
                Self::Start { start_ms, setup, activation, resumed } => {
                    let session = activation.as_ref().expect("pending activation").session;
                    if !std::ptr::eq(session, world.shared.as_ref()) {
                        return DrainStep::Done;
                    }
                    let (start, draw, data) = if let Some(resumed) = resumed.take() {
                        resumed
                    } else {
                        setup.prepare(world);
                        let Some(start) = world.start_physics_tick() else { return DrainStep::Done };
                        // Clock publication precedes every draw. Only external
                        // delivery can replace the rules or change current debt.
                        let data = world.data().clone();
                        let Some(draw) = world.draw_before_delivery() else {
                            return DrainStep::Draw(start, data);
                        };
                        (start, draw, data)
                    };
                    let Some(timing) = world.consume_physics_tick(start, *start_ms, draw) else {
                        return DrainStep::Done;
                    };
                    let finish = activation.take().expect("admission runs once");
                    *finish.turn = Some(AdmittedTurn {
                        timing,
                        data,
                        civilization_enabled: false,
                        timers: TimerSample::default(),
                    });
                    Self::Tick(Transfers::default(), Some(finish))
                }
                Self::Tick(pending, check) => {
                    if check.as_ref().is_some_and(|c| !std::ptr::eq(c.session, world.shared.as_ref())) {
                        return DrainStep::Done;
                    }
                    if let Some(last) = pending.tick(world) {
                        return DrainStep::Destroy(last);
                    }
                    let Some(mut check) = check.take() else { return DrainStep::Done };
                    if let Some(inputs) = check.inputs.take() {
                        let turn = check.turn.as_mut().expect("admitted tick");
                        turn.timers = inputs.consume(world, &turn.data);
                        return DrainStep::Done;
                    }
                    Self::Civilization(check)
                }
                Self::Civilization(check) => {
                    // Destructors and delivery can change both the clock and seat.
                    // Resolve the original session only after the last release.
                    if std::ptr::eq(check.session, world.shared.as_ref()) {
                        check.turn.as_mut().expect("admitted tick").civilization_enabled =
                            world.saved_physics().civ_timer_runs;
                    }
                    return DrainStep::Done;
                }
            };
            if world.has_outputs() {
                return DrainStep::Deliver;
            }
        }
    }

    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        installed: Option<crate::ids::ScenarioManagerId>,
        completion: Option<(&crate::units::physics_save::SessionClock, u32)>,
        sim_world: &mut crate::World,
    ) -> bool {
        let mut started = false;
        let mut drained = false;
        loop {
            let step = (|world: &mut crate::World| {
                // A callback can retire the round between any two edits.
                // Never drain a replacement arena or charge it an old tick.
                if completion.is_some_and(|(clock, _)| !std::ptr::eq(clock, world.shared.clock.as_ref())) {
                    return DrainStep::Done;
                }
                if !drained {
                    let step = self.advance(world, installed);
                    if !matches!(step, DrainStep::Done) {
                        return step;
                    }
                    // A delivery can set the start flag. Let it finish before
                    // consuming the flag, without replaying roster removals.
                    if completion.is_some() && world.has_outputs() {
                        drained = true;
                        return DrainStep::Deliver;
                    }
                }
                started = completion.is_some_and(|(_, end)| world.finish_physics_tick(end));
                DrainStep::Done
            })(sim_world);
            if !matches!(step, DrainStep::Done) {
                owner.flush_outputs_in(sim_world);
            }
            match step {
                DrainStep::Draw(start, data) => {
                    let Self::Start { activation: Some(check), resumed, .. } = &mut self else { unreachable!() };
                    let Some(draw) = owner.draw_after_delivery(check.session, sim_world) else { return started };
                    *resumed = Some((start, draw, data));
                }
                DrainStep::NotifyRoster => {
                    let (Self::Roster(walk) | Self::Additions(walk, _)) = &mut self else { unreachable!() };
                    walk.deliver(owner, sim_world);
                }
                DrainStep::NotifySwaps => {
                    let Self::Notifications(notices, _) = &mut self else { unreachable!() };
                    notices.deliver(owner, sim_world);
                }
                DrainStep::Place(entry) => crate::units::placement::place_entry(owner, entry, sim_world),
                DrainStep::Destroy(last) => last.finish(owner, sim_world),
                DrainStep::Deliver => continue,
                DrainStep::Done => return started,
            }
        }
    }
}

#[cfg(not(test))]
pub fn update_active_units(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
    Phase::Tick(Transfers::default(), None).run(owner, None, None, sim_world);
}

#[cfg(not(test))]
struct Activation<'a> {
    session: &'a crate::world::game_hooks::SharedWorld,
    turn: &'a mut Option<AdmittedTurn>,
    inputs: Option<StandaloneTimers>,
}

#[cfg(not(test))]
pub(crate) fn needs_civilization(player: &crate::world::Player) -> bool {
    !player.saved.civilization_chosen && !player.rts.observer_mode
}

/// Standalone ticks have a stable local seat and no output sink. The live
/// game resolves its viewer after delivering the final activation outputs.
#[cfg(not(test))]
pub(crate) fn activate_for_turn(
    owner: &dyn crate::world::game_hooks::GameWorld,
    session: &crate::world::game_hooks::SharedWorld,
    start_ms: u32,
    inputs: Option<StandaloneTimers>,
    setup: TurnSetup<'_>,
) -> Option<AdmittedTurn> {
    let mut turn = None;
    let activation = Some(Activation { session, turn: &mut turn, inputs });
    use crate::world::game_hooks::Access;
    let host: &dyn crate::world::game_hooks::TickHost = match owner.access(std::panic::Location::caller()) {
        Access::Connected(host) => host,
        Access::Standalone(store) => store,
        _ => return None,
    };
    let mut phase = Phase::Start { start_ms, setup, activation, resumed: None };
    // Tick admission can suspend before consuming the debt. Publish the
    // clock and any queued output before invoking the random observer.
    let mut destroy: Option<LastHolder> = None;
    loop {
        let advance = |world: &mut crate::World| {
            if let Some(last) = destroy.take() {
                last.finish(owner, world);
            }
            phase.advance(world, None)
        };
        match host.edit(advance) {
            DrainStep::Done => break,
            DrainStep::Deliver => continue,
            DrainStep::Destroy(last) => destroy = Some(last),
            DrainStep::Draw(start, data) => {
                let value = host.edit(|world| std::ptr::eq(session, world.shared.as_ref()).then(|| world.draw()))?;
                let Phase::Start { resumed, .. } = &mut phase else { unreachable!() };
                *resumed = Some((start, value, data));
            }
            _ => unreachable!("admission processes only the active list"),
        }
    }
    turn
}

/// Drain the old references before optionally rebuilding the active set.
/// Resolve the placement chain only after the last destructor returns.
#[derive(Default)]
pub struct ActiveReset {
    clear: ClearLists,
    finish: AfterClear,
}

#[derive(Default)]
enum AfterClear {
    #[default]
    ResetBudget,
    Rebuild,
    Done,
}

impl ActiveReset {
    pub fn rebuild() -> Self {
        Self { finish: AfterClear::Rebuild, ..Self::default() }
    }

    pub fn advance(&mut self, world: &mut crate::World) -> Option<LastHolder> {
        if let Some(last) = self.clear.resume(world) {
            return Some(last);
        }
        match std::mem::replace(&mut self.finish, AfterClear::Done) {
            // Only a world clear resets the budget, after the last destructor.
            AfterClear::ResetBudget => world.collision_settings.reset_unit(),
            AfterClear::Rebuild => start_placed(world),
            AfterClear::Done => {}
        }
        None
    }
}

impl crate::World {
    /// Hold both generations until every swap recipient has been notified.
    /// A repeated generation owns two references. Reject a stale pair
    /// before either count changes.
    pub fn queue_unit_swap(&mut self, pair: UnitSwap) -> bool {
        let Some([old, new]) = pair.handles(self) else {
            return false;
        };
        for id in [pair.old, pair.new] {
            self.units_mut().add_holder(id).expect("resolved swap generation");
        }
        self.active_lists.swaps.push([old, new]);
        true
    }
}

impl<'a> Lists<'a> {
    /// The registry, pending lists and update order belong to the same World.
    fn with_lists<R>(&self, f: impl FnOnce(&mut ActiveLists, &mut UpdateOrder, Option<Roster<'_>>) -> R) -> R {
        match self {
            Lists::InWorld(w) => w.borrow_mut().with_active_lists(f),
            Lists::Local { lists, order } => f(&mut lists.borrow_mut(), &mut order.borrow_mut(), None),
        }
    }

    /// `ActivateUnit` after its checks: queued unless already queued -> true when queued (the C++ takes a reference).
    pub fn activate(&self, id: u32) -> bool {
        self.with_lists(|lists, _, _| lists.activate(id))
    }

    /// Queue a known id. A waiting unit's reference transfers on insertion.
    pub fn deactivate(&self, id: u32) -> bool {
        self.with_lists(|lists, _, _| lists.deactivate(id))
    }

    /// Validate the class, enqueue and retain the same generation before
    /// releasing the roster. Path points never step. Unassigned units may
    /// wait for deactivation only.
    pub(crate) fn queue_unit(&self, handle: impl UnitHandleKey, activate: bool) {
        self.with_lists(|lists, _, roster| {
            let Some(roster) = roster else { return };
            let Some(handle) = handle.key() else { return };
            let Some(key) = roster.units.id_of_handle(handle) else { return };
            let Some(unit) = roster.units.get(key) else { return };
            let Some(class) = unit.unit.unit_class.and_then(|id| roster.classes.get(id)) else { return };
            if class.fields.unit_type == known::unit::PATHPOINT {
                return;
            }
            let id = unit.rts.unit_id;
            let queued =
                if activate { id != u32::MAX && lists.activate(id) } else { lists.deactivate_unit(handle, id) };
            if queued {
                roster.units.add_holder(key);
                if let Some(unit) = roster.units.key_of(key).filter(|_| activate) {
                    lists.activating.insert(id, unit);
                }
            }
        });
    }

    /// Drain in insertion order, releasing the list borrow before any final dereference.
    pub fn take_unborn(&self) -> Vec<UnitHandle> {
        self.with_lists(|lists, _, _| std::mem::take(&mut lists.unborn))
    }

    /// A unit stepped from now (`RebuildActiveUnits`' walk): the stepped list's back and the set (the C++ takes two
    /// references).
    pub fn start(&self, id: u32) {
        self.with_lists(|l, o, _| l.start(o, id));
    }

    /// Copy the list in save and dump order.
    pub fn list(&self, which: StepList) -> Vec<u32> {
        self.with_lists(|lists, order, _| which.ids(lists, order).to_vec())
    }

    /// The tick visits each position without copying the entire list.
    pub fn at(&self, which: StepList, index: usize) -> Option<u32> {
        self.with_lists(|lists, order, _| which.ids(lists, order).get(index).copied())
    }

    /// The list `which` replaced (a load's saved order; the references are the load's own moves).
    pub fn set_list(&self, which: StepList, ids: &[u32]) {
        self.with_lists(|l, o, _| match which {
            StepList::Update => o.reset(ids),
            StepList::Activate => {
                l.activate = ids.to_vec();
                l.activating.clear();
            }
            StepList::Deactivate => l.deactivate = ids.to_vec(),
        });
    }

    /// A unit in the set or out of it (a load's moves).
    pub fn set_active(&self, id: u32, on: bool) {
        self.with_lists(|l, _, _| {
            if on {
                l.active.insert(id);
            } else {
                l.active.remove(&id);
            }
        });
    }
}

#[cfg(test)]
mod swap_tests {
    use super::*;

    #[test]
    fn a_removed_handle_is_not_classified_against_the_reused_slot() {
        let mut world = crate::World::new();
        let (id, old) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (_, new) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.active_lists.swaps.push([old, new]);
        assert_eq!(swap_kind(&world, old), 1);
        assert_eq!(swap_kind(&world, new), 3);
        let removed = world.units_mut().remove(id).unwrap();
        let (_, replacement) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        assert_eq!(swap_kind(&world, old), 0);
        assert_eq!(swap_kind(&world, replacement), 0);
        drop(removed);
    }

    #[test]
    fn first_pair_wins_and_owner_change_precedes_citizen_change() {
        let facts = |unit: UnitHandle| ((unit.raw() == 3).then(|| PlayerHandle::fixture(1)), unit.raw() == 1);
        let classify = |pairs: &[[usize; 2]], unit, facts| {
            let pairs: Vec<_> = pairs.iter().map(|pair| pair.map(UnitHandle::fixture)).collect();
            classify(&pairs, UnitHandle::fixture(unit), facts)
        };
        let pairs = [[1, 2], [2, 3]];
        assert_eq!(classify(&pairs, 1, facts), 5);
        assert_eq!(classify(&pairs, 2, facts), 7);
        assert_eq!(classify(&pairs, 3, facts), 4);
        assert_eq!(classify(&pairs, 4, facts), 0);
        assert_eq!(classify(&[[2, 1]], 1, facts), 8);
        assert_eq!(classify(&[[2, 1]], 2, facts), 6);
        assert_eq!(classify(&[[1, 3]], 1, facts), 2);
        assert_eq!(classify(&[[2, 4]], 2, facts), 1);
        assert_eq!(classify(&[[2, 4]], 4, facts), 3);
    }

    #[test]
    fn rebuild_steps_in_placement_order_and_retains_only_eligible_units() {
        use crate::world::{unit::RtsUnitLink, Unit, UnitClass};
        let mut world = crate::World::new();
        let mut keys = Vec::new();
        let mut next = None;
        // Insertion order and id order both differ from the desired stepping order.
        for id in 1..=6 {
            let class = crate::ids::ClassId::new(id);
            let mut record = UnitClass::new();
            record.fields.is_inactive = matches!(id, 2 | 3);
            record.fields.unit_type = if id == 4 { ClassId::new(0xdf) } else { ClassId::new(1) };
            world.unit_classes_mut().insert(class, record);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.unit_id = id as u32;
            unit.rts.tile_xy = (id != 5).then_some([1, 0]);
            unit.unit.hit_points = if id == 3 { 0 } else { 1 };
            unit.unit.unit_class = Some(class);
            unit.tile_node = Some(RtsUnitLink { next, prev: None });
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            world.units_mut().chain_first = Some(key);
            next = Some(handle);
            keys.push(key);
        }
        world.collision_settings.set_unit(7);
        let mut reset = ActiveReset::rebuild();
        let old = install(&mut world, 99, 1);
        world.active_lists.activate.push(99);
        assert_eq!(reset.advance(&mut world).unwrap().generation, old);
        assert!(world.update_order.ids().is_empty());
        world.units_mut().remove(old).unwrap();
        assert!(reset.advance(&mut world).is_none());
        assert!(reset.advance(&mut world).is_none());
        assert_eq!(world.collision_settings.unit(), 7);
        assert_eq!(StepList::Update.ids(&world.active_lists, &world.update_order), [6, 3, 1]);
        assert_eq!(world.active_lists.active, BTreeSet::from([1, 3, 6]));
        let holders: Vec<_> = keys.into_iter().map(|key| world.units().holders(key).unwrap()).collect();
        assert_eq!(holders, [3, 1, 3, 1, 1, 3]);
    }

    fn install(world: &mut crate::World, id: u32, holders: u32) -> crate::ids::UnitId {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = id;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.unit_ids.register(id, Some(handle));
        assert!(world.units_mut().set_holders(key, holders));
        key
    }

    #[test]
    fn reset_forgets_queued_handles_and_records_before_unit_id_reuse() {
        use crate::app::active_ffi::{active_list_in, active_set_list_in, set_active_in};

        let mut world = crate::World::new();
        let id = 0x0100_0007;
        let key = install(&mut world, id, 1);
        let object = world.units().key_of(key).unwrap();
        crate::units::us_fill::insert(&mut world, object, Some((1, None)));
        assert!(world.unit_store.contains(id));
        for list in StepList::SAVE_ORDER {
            active_set_list_in(&mut world, list, &[id]);
        }
        set_active_in(&mut world, id, true);
        assert!(world.queue_unit_swap(UnitSwap { old: key, new: key }));
        world.active_lists.placements.push((object, None));
        assert!(world.active_lists.has_pending_handles());

        world.clear();
        let replacement = install(&mut world, id, 1);
        assert!(world.unit_store.is_empty());
        for list in StepList::SAVE_ORDER {
            assert!(active_list_in(&world, list).is_empty());
        }
        assert_eq!(world.active_lists, ActiveLists::new());
        assert_eq!(world.units().holders(replacement), Some(1));
    }

    #[test]
    fn placement_release_stops_at_the_last_holder_and_leaves_reentrant_work_queued() {
        let mut world = crate::World::new();
        let [a, b, c] = [1, 2, 3].map(|id| install(&mut world, id, 2));
        let [first, last, next] = [a, b, c].map(|id| world.units().key_of(id).unwrap());
        world.active_lists.placements = vec![(first, None), (last, None), (last, Some(first)), (next, None)];
        assert!(world.active_lists.has_pending_handles());
        let mut batch = crate::units::placement::take_queued(&mut world).into_iter();
        assert!(!world.active_lists.has_pending_handles());
        let DrainStep::Destroy(held) = release_placements(&mut world, &mut batch) else {
            panic!("missing final release")
        };
        assert_eq!(held.generation, b);
        assert_eq!(world.units().holders(a), Some(1));
        assert_eq!(world.units().holders(c), Some(2));
        world.active_lists.placements.push((first, Some(next)));
        assert!(matches!(release_placements(&mut world, &mut batch), DrainStep::Done));
        assert_eq!(world.units().holders(c), Some(1));
        assert_eq!(world.active_lists.placements, [(first, Some(next))]);
    }

    #[test]
    fn tick_transfers_queue_references_and_preserves_order() {
        let mut world = crate::World::new();
        let [a, b, c] = [7, 3, 9].map(|id| install(&mut world, id, 2));
        assert!(world.active_lists.activate(7));
        assert!(world.active_lists.activate(3));
        assert!(!world.active_lists.activate(7));
        assert!(Transfers::default().tick(&mut world).is_none());
        assert_eq!(world.update_order.ids(), &[7, 3]);
        assert_eq!(world.units().holders(a), Some(3));
        assert_eq!(world.units().holders(b), Some(3));

        world.units_mut().add_holder(a);
        world.active_lists.activate(7);
        assert!(Transfers::default().tick(&mut world).is_none());
        assert_eq!(world.units().holders(a), Some(3));
        assert_eq!(world.update_order.ids(), &[7, 3]);

        world.units_mut().add_holder(a);
        assert!(world.active_lists.deactivate(7));
        assert!(world.active_lists.deactivate(9));
        assert!(!world.active_lists.deactivate(9));
        assert!(Transfers::default().tick(&mut world).is_none());
        assert_eq!(world.update_order.ids(), &[3]);
        assert_eq!(world.active_lists.active, BTreeSet::from([3]));
        assert_eq!([a, b, c].map(|id| world.units().holders(id)), [Some(1), Some(3), Some(1)]);
    }

    #[test]
    fn final_release_resumes_with_current_ids_and_defers_new_deactivations() {
        let mut world = crate::World::new();
        let first = install(&mut world, 5, 3);
        let old = install(&mut world, 6, 2);
        world.active_lists.start(&mut world.update_order, 5);
        world.active_lists.deactivate.extend([5, 6]);
        let mut pending = Transfers::default();
        let last = pending.tick(&mut world).unwrap();
        assert_eq!(last.generation, first);
        assert_eq!(world.units().holders(first), Some(1));
        assert!(world.update_order.ids().is_empty());
        // A destructor can replace the next slot and schedule further work.
        world.units_mut().remove(first).unwrap();
        let replacement = install(&mut world, 6, 2);
        world.active_lists.deactivate.push(8);
        assert!(pending.tick(&mut world).is_none());
        assert_eq!(world.units().holders(old), Some(2));
        assert_eq!(world.units().holders(replacement), Some(1));
        assert_eq!(world.active_lists.deactivate, [8]);
    }

    #[test]
    fn clear_drains_pending_then_unborn_then_order_then_sorted_set() {
        let mut world = crate::World::new();
        let keys = [5, 6, 7, 20, 10].map(|id| install(&mut world, id, 1));
        world.active_lists.activate.push(5);
        world.active_lists.deactivate.push(6);
        world.active_lists.unborn.push(world.units().key_of(keys[2]).unwrap());
        world.update_order.reset(&[20, 10]);
        world.active_lists.active.extend([10, 20]);
        world.collision_settings.set_unit(42);
        world.collision_settings.cycle_flags();
        let mut clear = ActiveReset::default();
        let mut log = vec![];
        while let Some(last) = clear.advance(&mut world) {
            assert_eq!(world.collision_settings.unit(), 42);
            log.push(world.units().get(last.generation).unwrap().rts.unit_id);
            if log.len() == 1 {
                world.active_lists.deactivate.push(8);
            }
        }
        assert_eq!(world.collision_settings.unit(), 2000);
        assert_eq!(world.collision_settings.flags(), 0);
        assert_eq!(log, [5, 6, 7, 20, 10, 10, 20]);
        assert_eq!(world.active_lists.deactivate, [8]);
        assert!(world.active_lists.activate.is_empty());
        assert!(world.update_order.ids().is_empty());
        assert!(world.active_lists.active.is_empty());
    }

    #[test]
    fn born_transfer_rechecks_ids_after_release_and_defers_new_entries() {
        let mut world = crate::World::new();
        let units = [u32::MAX, u32::MAX, 8].map(|id| {
            let mut unit = crate::world::Unit::new(true);
            unit.rts.unit_id = id;
            world.units_mut().insert(Box::new(unit), false).1
        });
        world.active_lists.unborn.extend(units);
        let mut pending = Transfers::default();
        let first = pending.births(&mut world, true).unwrap();
        assert_eq!(first.handle, units[0]);
        world.units_mut().get_by_handle_mut(units[1]).unwrap().rts.unit_id = 8;
        world.active_lists.unborn.push(first.handle);
        let last = pending.births(&mut world, true).unwrap();
        assert_eq!(last.handle, units[2]);
        assert!(pending.births(&mut world, true).is_none());
        assert_eq!(world.active_lists.unborn, [units[0]]);
        assert_eq!(world.active_lists.deactivate, [8]);
    }

    #[test]
    fn standalone_physics_resolves_sparse_slots_again_after_replacement() {
        use crate::ids::PlayerId;
        let mut world = crate::World::new();
        let slot = PlayerId::new(3).unwrap();
        assert_eq!(player_limit(&world), 0);
        world.set_player(slot, Box::default());
        assert_eq!(player_limit(&world), 4);
        assert_eq!(player_at(&world, 2), None);
        let previous = player_at(&world, 3).unwrap();
        let old = world.set_player(slot, Box::default()).unwrap();
        assert_eq!(old.handle(), previous);
        assert_ne!(player_at(&world, 3).unwrap(), previous);
    }

    #[test]
    fn a_queued_swap_retains_every_occurrence_in_the_same_arena() {
        let mut w = crate::World::new();
        let (key, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        assert!(w.queue_unit_swap(UnitSwap { old: key, new: key }));
        assert_eq!(w.units().holders(key), Some(3));
        w.set_player(crate::ids::PlayerId::new(3).unwrap(), Box::default());
        let (limit, batch) = swap_notifications(&w);
        assert_eq!(limit, 4);
        assert_eq!(batch, [[handle; 2]]);
        let mut cursor = SwapCursor::default();
        let mut world = w;
        assert!(matches!(cursor.advance(&mut world), SwapStep::Camera));
        let SwapStep::Release(handles) = cursor.advance(&mut world) else { panic!("release") };
        assert_eq!(handles, [handle; 2]);
        assert_eq!(world.units_mut().release_holder(key), Some(2));
        assert_eq!(world.units_mut().release_holder(key), Some(1));
        assert!(matches!(cursor.advance(&mut world), SwapStep::Done));
        assert!(world.active_lists.swaps.is_empty());
    }

    #[test]
    fn swap_destruction_pauses_between_holders_after_both_notifications() {
        use crate::world::outputs::Output;
        let mut w = crate::World::new();
        let [(old, a), (new, b)] =
            [(); 2].map(|_| w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
        w.active_lists.swaps.push([a, b]);
        w.units_mut().set_holders(new, 2);
        let mut cursor = SwapCursor::default();
        assert!(matches!(cursor.resume(&mut w), DrainStep::Deliver));
        assert!(matches!(&w.take_outputs().unwrap()[..], [Output::SwapCamera(_)]));
        assert!(matches!(cursor.resume(&mut w), DrainStep::Deliver));
        assert!(matches!(&w.take_outputs().unwrap()[..], [Output::SwapEffects(_)]));
        let DrainStep::Destroy(last) = cursor.resume(&mut w) else { panic!("old holder") };
        assert_eq!(last, LastHolder { handle: a, generation: old });
        assert_eq!(w.units().holders(new), Some(2));
        assert_eq!(w.active_lists.swaps.len(), 1);
        w.units_mut().remove(old).unwrap();
        assert!(matches!(cursor.resume(&mut w), DrainStep::Done));
        assert_eq!(w.units().holders(new), Some(1));
        assert!(w.active_lists.swaps.is_empty());
    }

    #[test]
    fn notifications_and_unit_releases_may_enqueue_during_flush() {
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let ids = [0; 4].map(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
        let [a, b, c, d] = ids.map(|(_, handle)| handle);
        let [first, second, third, fourth] = ids.map(|(key, _)| key);
        assert!(world.queue_unit_swap(UnitSwap { old: first, new: second }));
        let (_, batch) = swap_notifications(&world);
        assert!(world.queue_unit_swap(UnitSwap { old: second, new: third }));
        assert_eq!(batch, [[a, b]]);
        let mut cursor = SwapCursor::default();
        for expected in [[a, b], [b, c], [c, d]] {
            assert!(matches!(cursor.advance(&mut world), SwapStep::Camera));
            assert!(matches!(&world.take_outputs().unwrap()[..], [Output::SwapCamera(_)]));
            let SwapStep::Release(handles) = cursor.advance(&mut world) else { panic!("release") };
            assert_eq!(handles, expected);
            assert!(matches!(&world.take_outputs().unwrap()[..], [Output::SwapEffects(_)]));
            for handle in handles {
                let key = world.units().id_of_handle(handle).unwrap();
                world.units_mut().release_holder(key);
            }
            assert!(!world.active_lists.swaps.is_empty());
            if handles[1] == c {
                assert!(world.queue_unit_swap(UnitSwap { old: third, new: fourth }));
            }
        }
        assert!(matches!(cursor.advance(&mut world), SwapStep::Done));
        assert!(world.active_lists.swaps.is_empty());
        for (key, _) in ids {
            assert_eq!(world.units().holders(key), Some(1));
        }
    }
}
