//! The per-unit Lua interface's state (`EECPUnitsState`, EECPNextUnits.cpp before; docs/Ai/AI_LUA_UNITS.md): the
//! held set, the events, the swap forwarding, the enemy memory, the reflex switches, the per-step limits, the danger
//! layers (threat, lost, influence) and the route over their cells, and the save block's state. The world owns
//! each state. The computer player holds a generational key in `EEComputerPlayer::mUnitsState`.
//!
//! Everything here is plain data and arithmetic: the game's reads come in as arguments (`units_game.rs` reads them
//! through the world views). Values keep the C++'s `long` (`c_long`: 32 bits on Windows), and the containers keep the
//! C++'s orders: `std::set`/`std::map` are `BTreeSet`/`BTreeMap` (the same key order), the vectors stay vectors.

mod danger;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString};

use crate::ai::units_events::{Happened, Report};
use crate::ai::units_lua::EeAiUnitsSortEntry;
use crate::ai::units_save::{
    self, EeAiUnitsLimits, EeAiUnitsMark, EeAiUnitsRemembered, UnitEventKind, UnitsEvent, UnitsSave,
};
use crate::cp::Selection;
use crate::ids::{ClassId, MapHandle, PathRequestId, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::player::PlayerMutation;
use crate::units::uu_tiles::Tile;

/// The danger layers' and the route's cell (tiles).
pub const DANGER_CELL: i32 = 4;
/// The lost layer remembers a bad trade this long (Age of AI's 20 minutes).
pub const LOST_MS: i32 = 1_200_000;
/// (minute, cell) records of the lost layer.
pub const MAX_TRADES: usize = 1024;
/// The influence layer's spread (cells).
pub const INFLUENCE_SPREAD: i32 = 3;
pub const MAX_EVENTS: usize = 512;
pub const MAX_REMEMBERED: usize = 4000;
/// The micro step's period (game ms).
pub const MICRO_MS: i32 = 250;
pub const MICRO_BUDGET: i64 = 300_000;
pub const MICRO_NONE: i32 = i32::MAX;

/// A changed micro deadline and whether to run the script on this tick.
/// Preserve the original cadence across a late tick without replaying missed calls.
pub(super) fn micro_step(previous: i32, now: i32) -> Option<(i32, bool)> {
    if previous == MICRO_NONE {
        return None;
    }
    let mut deadline = if previous < 0 { now.wrapping_add(MICRO_MS) } else { previous };
    if now < deadline {
        return (deadline != previous).then_some((deadline, false));
    }
    while deadline <= now {
        deadline += MICRO_MS;
    }
    Some((deadline, true))
}

/// The VM may restore or replace its per-unit state during script entry.
/// Carry only the player and pending deadline between scheduler borrows.
pub(super) struct MicroDeadline {
    pub player: super::CpHandle,
    pub time: i32,
    pub due: bool,
}

impl MicroDeadline {
    /// Commit before invoking a due script. When it isn't due, or the VM
    /// has no micro entry, the scheduler can keep scanning the same World.
    pub fn apply(self, world: &mut crate::World) -> Option<super::CpHandle> {
        if let Some(key) = self.player.units_key(world) {
            if let Some(state) = world.ai_units_states_mut().get_mut(key) {
                state.micro_next = self.time;
            }
        }
        self.due.then_some(self.player)
    }
}

/// A swap's forwarding entry lives 10 minutes.
pub const FORWARD_MS: i32 = 600_000;

/// The enemy memory's entry (`Remembered`, AI_LUA_UNITS §2.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Remembered {
    pub player: i32,
    pub unit_type: ClassId,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub seen: i32,
    pub building: i32,
}

/// The remembered unit's class upgrade, in the units the threat map uses.
#[derive(Clone, Copy)]
pub(super) struct EnemyAttack {
    pub attack: i32,
    pub range: i32,
}

// A carcass can remain in the combat grid for gathering. Its attack stat survives
// and its search timer can be zero, just like an active attacker.
pub(super) fn active_threat(hp: i64, attack: f32, search_timer: i32) -> bool {
    hp > 0 && attack != 0.0 && search_timer <= 60_000
}

/// What the receiving player knows about a single hit. Off-map hits
/// still count towards the pending attack report.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub unit: i32,
    pub attacker_player: i32,
    pub amount: i32,
    /// Own loss for the danger layer, zero for a hit from an animal or ally.
    pub lost: i32,
    /// The attacker's unit ID, if visible.
    pub attacker: Option<i32>,
    pub citizen: bool,
    pub tile: Option<Tile>,
}

/// Hit points exchanged in one danger cell during one game minute.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Trade {
    pub lost: i32,
    pub dealt: i32,
}

/// `ai.mark`: the script's own danger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DangerMark {
    pub tile: Tile,
    pub radius: i32,
    pub value: i32,
    pub until: i32,
}

/// Generational arena key for a computer player's [`UnitsState`] (`EEComputerPlayer::mUnitsState`).
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct UnitsStateId {
    index: u32,
    gen: u32,
}

impl Selection for UnitsStateId {
    type Matched<'w> = &'w UnitsState;

    fn select_in(self, world: &crate::World) -> Option<&UnitsState> {
        world.ai_units_states().get(self)
    }
}

/// Editing Lua scratch data never grants the caller a mutable World.
pub(super) struct EditState<F>(pub UnitsStateId, pub F);

impl<F: FnOnce(&mut UnitsState) -> R, R> PlayerMutation for EditState<F> {
    type Output = R;

    fn apply_in(self, w: &mut crate::World) -> R {
        (self.1)(w.ai_units_states_mut().get_mut(self.0).expect("live UnitsState"))
    }
}

/// Collect into the script's buffers while following immutable world links.
/// The state is restored before any Lua operations or host calls.
pub(super) struct ScanState<F>(pub UnitsStateId, pub F);

impl<F: FnOnce(&crate::World, &mut UnitsState) -> R, R> PlayerMutation for ScanState<F> {
    type Output = R;

    fn apply_in(self, w: &mut crate::World) -> R {
        self.0.scan(w, self.1)
    }
}

pub(super) struct ListUnits<F>(pub UnitsStateId, pub F);

impl<F: FnOnce(&crate::World, &UnitsState, &mut Vec<EeAiUnitsSortEntry>) -> R, R> PlayerMutation for ListUnits<F> {
    type Output = R;

    fn apply_in(self, w: &mut crate::World) -> R {
        self.0.list(w, self.1)
    }
}

pub(super) struct TakeRoute(pub UnitsStateId, pub i64);

impl PlayerMutation for TakeRoute {
    type Output = ();
    fn apply_in(self, w: &mut crate::World) {
        self.0.take_route(w, self.1);
    }
}

/// Freeze only the number of ordered IDs. Group callbacks can swap a unit,
/// remove it or change the selected group before the next member is visited.
pub(super) struct CommandSelection {
    key: UnitsStateId,
    pending: Option<crate::ids::UnitId>,
    remaining: Option<std::ops::Range<usize>>,
    take: bool,
}

impl CommandSelection {
    pub(super) fn new(key: UnitsStateId, take: bool) -> Self {
        Self { key, pending: None, remaining: None, take }
    }

    pub(super) fn next_in(
        &mut self,
        world: &mut crate::World,
        resolve: impl Fn(&crate::World, &UnitsState, i32) -> Option<crate::ids::UnitId>,
    ) -> Option<crate::ids::UnitHandle> {
        // Hold a member only after the group's add callback has returned.
        if let Some(id) = self.pending.take() {
            self.key.set_held(world, id, true);
        }
        if self.remaining.as_ref().is_some_and(std::ops::Range::is_empty) {
            return None;
        }
        let st = self.key.select_in(world).expect("live UnitsState");
        let remaining = self.remaining.get_or_insert(0..st.ids2.len());
        for index in remaining {
            let Some(unit) = resolve(world, st, st.ids2[index]) else { continue };
            let Some(handle) = world.units().key_of(unit) else { continue };
            self.pending = self.take.then_some(unit);
            return Some(handle);
        }
        None
    }
}

pub(super) struct UpdateHeld<F> {
    pub key: UnitsStateId,
    pub count: usize,
    pub take: bool,
    pub select: F,
}

impl<F: Fn(&crate::World, &UnitsState, usize) -> Option<crate::ids::UnitId>> PlayerMutation for UpdateHeld<F> {
    type Output = i32;

    fn apply_in(self, w: &mut crate::World) -> i32 {
        let mut handled = 0;
        for i in 0..self.count {
            let state = self.key.select_in(w).expect("live UnitsState");
            let Some(unit) = (self.select)(w, state, i) else { continue };
            self.key.set_held(w, unit, self.take);
            handled += 1;
        }
        handled
    }
}

impl crate::cp::objects::EeCpObjects {
    /// Resolve the script's generation alongside the player's next-engine state.
    pub(super) fn units_state<'w>(&self, world: &'w crate::World) -> Option<&'w UnitsState> {
        self.units_state?.select_in(world)
    }
}

/// A player reset must retain its units until the old interpreter closes.
/// Destruction releases list contents, then units, before closing the interpreter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retirement {
    Reset,
    Destroy,
}

impl Retirement {
    pub(super) fn detach(self, me: super::CpHandle, world: &mut crate::World) -> Option<DetachedVm> {
        fn computer(world: &mut crate::World, me: super::CpHandle) -> &mut crate::world::ComputerPlayer {
            world.player_by_handle_mut(me.0).expect("registered player").computer_mut().expect("computer player")
        }
        if self == Self::Destroy {
            computer(world, me).fields.lists = None;
            me.remove_units(world);
        }
        computer(world, me).objects.strategy.take().map(DetachedVm)
    }
}

/// Destruction first drains live lists, then closes the VM. Reset keeps
/// the units available to Lua until the VM has finished running finalizers.
pub(crate) enum RetirePlayer {
    Delete,
    Kills(Vec<u32>),
    Centers {
        remaining: std::vec::IntoIter<crate::cp::lists::CpCenter>,
        current: Option<crate::cp::lists::CpCenter>,
        index: usize,
    },
    Detach(Retirement),
    Release(Retirement),
}

pub(crate) struct DetachedVm(super::next_state::LiveNext);

impl DetachedVm {
    /// Finalizers may call back into the game after the roster edit ends.
    pub(crate) fn close(self) {
        drop(self.0);
    }
}

pub(crate) enum Pause {
    ReleaseUnit(Option<UnitHandle>),
    Close(DetachedVm),
}

#[derive(Default)]
pub(crate) struct Released {
    pub computer: Option<Box<crate::world::ComputerPlayer>>,
    pub units: Option<UnitsState>,
}

impl RetirePlayer {
    pub(crate) fn advance(
        &mut self,
        world: &mut crate::World,
        me: super::CpHandle,
    ) -> Option<std::ops::ControlFlow<Released, Pause>> {
        use crate::units::player_kind::EeUnitsPlayerKindTag::Plain;
        use std::ops::ControlFlow::{Break, Continue};
        if matches!(self, Self::Delete) {
            let player = world.player_by_handle_mut(me.0)?;
            if !player.is_computer() {
                player.kind.kind = Plain;
                return Some(Break(Released::default()));
            }
            let cp = player.computer_mut().expect("computer player");
            *self = Self::Kills(std::mem::take(&mut cp.fields.lists_mut().kill));
        }
        let resolve = |world: &crate::World, id: u32| {
            if id == crate::cp::lists::EE_CP_LISTS_NONE {
                None
            } else {
                crate::units::ffi::UnitLookup::Live.resolve_in(world, id)
            }
        };
        if let Self::Kills(kill) = self {
            // Each final release can alter later IDs and the live centre list.
            while let Some(id) = kill.pop() {
                let unit = resolve(world, id);
                if unit.is_some() {
                    return Some(Continue(Pause::ReleaseUnit(unit)));
                }
            }
            let player = world.player_by_handle_mut(me.0).expect("registered player");
            let cp = player.computer_mut().expect("computer player");
            let centers = std::mem::take(&mut cp.fields.lists_mut().centers);
            *self = Self::Centers { remaining: centers.into_iter(), current: None, index: 0 };
        }
        if let Self::Centers { remaining, current, index } = self {
            loop {
                if let Some(&id) = current.as_ref().and_then(|c| c.units.get(*index)) {
                    *index += 1;
                    return Some(Continue(Pause::ReleaseUnit(resolve(world, id))));
                }
                *current = remaining.next();
                if current.is_none() {
                    break;
                }
                *index = 0;
            }
            *self = Self::Detach(Retirement::Destroy);
        }
        if let Self::Detach(reason) = *self {
            let vm = reason.detach(me, world);
            *self = Self::Release(reason);
            if let Some(vm) = vm {
                return Some(Continue(Pause::Close(vm)));
            }
        }
        let Self::Release(reason) = *self else { unreachable!() };
        let mut released = Released::default();
        match reason {
            Retirement::Reset => released.units = me.remove_units(world),
            Retirement::Destroy => {
                let player = world.player_by_handle_mut(me.0).expect("registered player");
                released.computer = player.computer.take();
                player.kind.kind = Plain;
            }
        }
        Some(Break(released))
    }
}

impl super::CpHandle {
    /// State lookup, including players under construction before slot assignment.
    pub(super) fn units_key(self, world: &crate::World) -> Option<UnitsStateId> {
        world
            .player_by_handle(self.0)
            .expect("ee_sim::cp: null player handle")
            .computer()
            .expect("ee_sim::cp: player is not a computer player")
            .objects
            .units_state
    }

    /// Resolve the player's generation in the same world as the queried unit.
    pub(crate) fn units_in(self, world: &crate::World) -> Option<&UnitsState> {
        world.ai_units_states().get(self.units_key(world)?)
    }

    pub(super) fn held_for_reflex(self, world: &crate::World, id: i32) -> bool {
        self.units_in(world).is_some_and(|s| s.reflex_held && s.held.contains(&id))
    }

    /// None suppresses the response. Otherwise the flag says whether the
    /// personality may choose militia instead of a danger zone.
    pub(crate) fn danger_response(self, world: &crate::World, unit: Option<i32>) -> Option<bool> {
        let Some(state) = self.units_in(world) else { return Some(true) };
        let held = unit.is_some_and(|id| state.held.contains(&id));
        (state.reflex_danger && (!held || state.reflex_held)).then_some(state.reflex_militia)
    }

    /// Install the arena entry and its key in the same exclusive world borrow.
    pub(super) fn ensure_units(self, world: &mut crate::World) -> UnitsStateId {
        if let Some(key) = self.units_key(world) {
            return key;
        }
        let key = world.ai_units_states_mut().insert(UnitsState::default());
        world.player_by_handle_mut(self.0).unwrap().computer_mut().unwrap().objects.units_state = Some(key);
        key
    }

    /// Drop this script’s route references in the same world as its generational state.
    pub(super) fn remove_units(self, world: &mut crate::World) -> Option<UnitsState> {
        let key = world
            .player_by_handle_mut(self.0)
            .expect("ee_sim::cp: null player handle")
            .computer_mut()
            .expect("ee_sim::cp: player is not a computer player")
            .objects
            .units_state
            .take()?;
        let mut state = world.ai_units_states_mut().remove(key)?;
        release_routes(world, std::mem::take(&mut state.routes));
        Some(state)
    }
}

/// Take a plain-data copy for Lua before charging the script budget. The
/// live queue must remain untouched if charging or writing the table raises.
pub(super) struct BindingEntry<'a> {
    pub player: super::CpHandle,
    pub input: BindingInput<'a>,
}

pub(super) enum BindingInput<'a> {
    Open,
    InstalledOrderMap(&'a mut Option<MapHandle>),
    Call,
    DirectCommand { admitted: bool },
    Reflex(&'a mut [bool; 4]),
    Events(&'a mut Vec<UnitsEvent>),
    Ids(&'a [i32]),
}

impl PlayerMutation for BindingEntry<'_> {
    type Output = (UnitsStateId, usize);

    fn apply_in(self, w: &mut crate::World) -> Self::Output {
        let key = self.player.ensure_units(w);
        let state = w.ai_units_states_mut().get_mut(key).expect("live UnitsState");
        let n = match self.input {
            BindingInput::Open => return (key, 0),
            BindingInput::InstalledOrderMap(out) => {
                *out = crate::units::rec::MapSource::Order.select(w).and_then(|map| map.key());
                return (key, 0);
            }
            BindingInput::Call => 0,
            BindingInput::DirectCommand { admitted } => {
                if admitted {
                    state.ids2.clear();
                }
                0
            }
            BindingInput::Reflex(out) => {
                *out = [state.reflex_naval_flee, state.reflex_danger, state.reflex_militia, state.reflex_held];
                0
            }
            BindingInput::Events(out) => {
                out.clear();
                out.extend(state.events.iter().copied().map(UnitsEvent::from));
                out.len()
            }
            BindingInput::Ids(ids) => {
                state.ids.clear();
                state.ids.extend_from_slice(ids);
                ids.len()
            }
        };
        state.used = true;
        (key, n)
    }
}

/// Opening an admitted query and evaluating it share one world. Invalid
/// arguments and budget refusal still register the attempted binding.
pub(super) struct BindingQuery<Q> {
    pub player: super::CpHandle,
    pub query: Option<Q>,
}

impl<Q: PlayerMutation> PlayerMutation for BindingQuery<Q> {
    type Output = Option<Q::Output>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        BindingEntry { player: self.player, input: BindingInput::Call }.apply_in(world);
        self.query.map(|query| query.apply_in(world))
    }
}

#[cfg(not(test))]
pub(super) struct LoadUnits<'a>(pub super::CpHandle, pub &'a [u8]);

#[cfg(not(test))]
impl crate::units::player::PlayerMutation for LoadUnits<'_> {
    type Output = bool;
    fn apply_in(self, w: &mut crate::World) -> bool {
        let key = self.0.ensure_units(w);
        w.ai_units_states_mut().get_mut(key).expect("live UnitsState").load(self.1)
    }
}

/// Find the next active seat without caching references across a script.
pub(super) fn next_seat(
    world: &crate::World,
    slots: &mut std::ops::Range<u8>,
) -> Option<(super::CpHandle, UnitsStateId)> {
    slots.find_map(|slot| {
        let player = world.player(crate::ids::PlayerId::new(slot)?)?;
        let cp = player.computer()?;
        if !cp.objects.has_strategy() || !cp.fields.active {
            return None;
        }
        let key = cp.objects.units_state?;
        world.ai_units_states().get(key)?;
        Some((super::CpHandle(player.handle()), key))
    })
}

fn remembered_alive(world: &crate::World, id: i32) -> bool {
    if id <= 0 {
        return false;
    }
    super::next_scan::roster_unit(world, id)
        .is_some_and(|u| u.valid() && u.hit_points() > 0 && u.class_in(world).is_some())
}

fn release_routes(world: &mut crate::World, routes: BTreeMap<i64, PathRequestId>) {
    for handle in routes.into_values() {
        crate::astar::request::release_in(world, handle);
    }
}

impl UnitsState {
    pub(super) fn route_length(&self, world: &crate::World, handle: i64) -> i64 {
        let Some(request) = self.routes.get(&handle) else { return -2 };
        world.path_requests.get(*request).filter(|q| q.r.done).map_or(-1, |q| q.path.len() as i64)
    }
}

impl UnitsStateId {
    /// Keep this generation reserved during a pure world query. The closure
    /// can inspect the unit and class arenas, but cannot replace the slot.
    pub(super) fn scan<R>(self, world: &mut crate::World, f: impl FnOnce(&crate::World, &mut UnitsState) -> R) -> R {
        let mut state = std::mem::take(world.ai_units_states_mut().get_mut(self).expect("live UnitsState"));
        let value = f(world, &mut state);
        *world.ai_units_states_mut().get_mut(self).expect("reserved UnitsState") = state;
        value
    }

    /// A script's list of units: `f` reads the World, this state in it, and fills the state's reused list.
    pub(super) fn list<R>(
        self,
        world: &mut crate::World,
        f: impl FnOnce(&crate::World, &UnitsState, &mut Vec<EeAiUnitsSortEntry>) -> R,
    ) -> R {
        let state = world.ai_units_states_mut().get_mut(self).expect("live UnitsState");
        state.used = true;
        let mut sorted = std::mem::take(&mut state.sorted);
        sorted.clear();
        let value = f(world, world.ai_units_states().get(self).expect("live UnitsState"), &mut sorted);
        world.ai_units_states_mut().get_mut(self).expect("live UnitsState").sorted = sorted;
        value
    }

    pub(super) fn clear_routes(self, world: &mut crate::World) {
        let state = world.ai_units_states_mut().get_mut(self).expect("live UnitsState");
        let old = std::mem::take(&mut state.routes);
        release_routes(world, old);
    }

    pub(super) fn take_route(self, world: &mut crate::World, handle: i64) {
        let state = world.ai_units_states_mut().get_mut(self).expect("live UnitsState");
        state.tiles.clear();
        let Some(request) = state.routes.remove(&handle) else { return };
        self.scan(world, |world, state| {
            if let Some(q) = world.path_requests.get(request) {
                state.tiles.extend(q.path.iter().map(|&[x, y]| (x, y)));
            }
        });
        crate::astar::request::release_in(world, request);
    }

    /// Update the script's held set and the engine's detachment together.
    /// Buildings change ownership in the script only.
    pub(super) fn set_held(self, world: &mut crate::World, id: crate::ids::UnitId, take: bool) {
        let Some(unit) = world.units().get(id) else { return };
        let saved = unit.rts.unit_id as i32;
        let class = unit.unit.unit_class;
        let held = &mut world.ai_units_states_mut().get_mut(self).expect("live UnitsState").held;
        let changed = if take { held.insert(saved) } else { held.remove(&saved) };
        if !changed
            || class
                .and_then(|k| world.class(k))
                .is_some_and(|c| crate::units::cls_dispatch::is_building(c.fields.category))
        {
            return;
        }
        let Some(unit) = world.units_mut().get_mut(id) else { return };
        if unit.rts.object_kind.is_complex() {
            if take {
                crate::cp::player_ops::detach_unit(&mut unit.complex);
            } else {
                unit.complex.is_detached_from_ai = false;
            }
        }
    }

    pub const fn to_raw(self) -> u64 {
        ((self.gen as u64) << 32) | (self.index as u64)
    }

    pub const fn from_raw(raw: u64) -> Option<Self> {
        let gen = (raw >> 32) as u32;
        if gen == 0 {
            None
        } else {
            Some(Self { index: raw as u32, gen })
        }
    }
}

impl crate::ids::ArenaKey for UnitsStateId {
    fn from_parts(index: u32, gen: u32) -> Self {
        Self { index, gen }
    }

    fn index(self) -> u32 {
        self.index
    }

    fn gen(self) -> u32 {
        self.gen
    }
}

/// The state (`EECPUnitsState`).
#[derive(Debug)]
pub struct UnitsState {
    pub held: BTreeSet<i32>,
    pub(super) events: Vec<Report>,
    pub dropped: i32,
    /// unit -> its index in `events` (one attacked event per delivery)
    pub(super) attacked_at: BTreeMap<i32, usize>,
    /// old id -> (new id, game ms)
    pub forward: BTreeMap<i32, (i32, i32)>,
    pub memory: BTreeMap<i32, Remembered>,
    pub memory_ms: i32,
    pub memory_next: i32,
    pub reflex_naval_flee: bool,
    pub reflex_danger: bool,
    /// the engine's citizen militia (EECPRMMilitia); off when the script fights its own
    pub reflex_militia: bool,
    /// the militia and the danger zones act on the script's held citizens too (lib/verbs.lua)
    pub reflex_held: bool,
    /// a binding was called (the save's shadow step cannot replay commands)
    pub used: bool,
    /// -1: not started; 0x7fffffff: the script has no micro
    pub micro_next: i32,
    pub orders_this_step: i32,
    pub unit_orders_this_step: i32,
    /// the game ms of the counters above
    pub step_stamp: i32,
    /// the threat layer (AI_LUA_UNITS §4.4): DANGER_CELL cells, rebuilt every game second
    pub threat: Vec<i32>,
    pub danger_w: i32,
    pub danger_h: i32,
    /// own citizens hurt: (x + y * 65536, game ms), 2 minutes
    pub hurt: Vec<(i32, i32)>,
    pub marks: Vec<DangerMark>,
    /// the lost layer (§4.4): (minute, cell) -> (lost, dealt), 20 minutes
    pub(super) trades: BTreeMap<(i32, i32), Trade>,
    pub lost: Vec<i32>,
    /// own strength less the remembered enemies', spread over INFLUENCE_SPREAD cells
    pub influence: Vec<i32>,
    // the route's scratch
    g: Vec<i32>,
    from: Vec<i32>,
    open: Vec<u8>,
    // the bindings' scratch (members: a Lua error never skips a destructor)
    pub ids: Vec<i32>,
    pub ids2: Vec<i32>,
    pub sorted: Vec<EeAiUnitsSortEntry>,
    pub names: BTreeMap<i32, CString>,
    /// tiles as (x, y) (the continent and wall bindings: units_more.rs), the water sites (distance, y, x)
    pub tiles: Vec<(i32, i32)>,
    pub sites: Vec<(i32, i32, i32)>,
    /// ai.wall_route releases the previous request before submitting another.
    /// The checkpoint stores the last handle and any result still owed to Lua.
    pub routes: BTreeMap<i64, PathRequestId>,
    pub next_route: i32,
}

impl Default for UnitsState {
    fn default() -> Self {
        UnitsState {
            held: BTreeSet::new(),
            events: Vec::new(),
            dropped: 0,
            attacked_at: BTreeMap::new(),
            forward: BTreeMap::new(),
            memory: BTreeMap::new(),
            memory_ms: 180_000,
            memory_next: 0,
            reflex_naval_flee: true,
            reflex_danger: true,
            reflex_militia: true,
            reflex_held: false,
            used: false,
            micro_next: -1,
            orders_this_step: 0,
            unit_orders_this_step: 0,
            step_stamp: -1,
            threat: Vec::new(),
            danger_w: 0,
            danger_h: 0,
            hurt: Vec::new(),
            marks: Vec::new(),
            trades: BTreeMap::new(),
            lost: Vec::new(),
            influence: Vec::new(),
            g: Vec::new(),
            from: Vec::new(),
            open: Vec::new(),
            ids: Vec::new(),
            ids2: Vec::new(),
            sorted: Vec::new(),
            names: BTreeMap::new(),
            tiles: Vec::new(),
            sites: Vec::new(),
            routes: BTreeMap::new(),
            next_route: 0,
        }
    }
}

/// Whole tiles from a signed, 32-bit squared distance. A negative
/// wrapped square gave zero in the original search. Counting up to the
/// next square can overflow for large coordinates supplied by Lua.
pub(super) fn whole_tiles(distance_squared: i32) -> i32 {
    distance_squared.max(0).isqrt()
}

/// Extra movement cost per point of danger in the cell being entered.
/// A length query ignores both layers.
#[derive(Clone, Copy, Default)]
pub(super) struct RouteCosts {
    pub threat: i32,
    pub lost: i32,
}

/// A layer as an optional string argument names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Threat,
    Lost,
    Influence,
}

impl UnitsState {
    /// Expire mobile contacts or remove a visible empty site. A building
    /// remains known until its tile is seen again, regardless of its age.
    pub(super) fn forget(&mut self, world: &crate::World, now: i32, mut seen: impl FnMut(i32, i32) -> bool) {
        let ttl = self.memory_ms;
        self.memory.retain(|&id, r| {
            if r.seen == now {
                return true;
            }
            let visible = seen(r.x, r.y);
            if r.building != 0 {
                !visible
            } else {
                now - r.seen <= ttl && (!visible || remembered_alive(world, id))
            }
        });
    }

    /// Sort by distance and then id. A negative limit returns every match.
    pub fn sort_results(&mut self, limit: i32) -> usize {
        self.sorted.sort();
        let n = self.sorted.len();
        usize::try_from(limit).map_or(n, |cap| n.min(cap))
    }

    /// Copy just the ids for the next Lua writes so no borrow spans the calls.
    pub fn copy_result_ids(&self, start: usize, ids: &mut [i32]) {
        let end = start + ids.len();
        for (dst, entry) in ids.iter_mut().zip(&self.sorted[start..end]) {
            *dst = entry.id;
        }
    }

    /// Copy a contiguous wall prefix without retaining any scratch across Lua calls.
    pub(super) fn copy_tiles(&self, start: usize, out: &mut [(i32, i32)]) -> (usize, bool) {
        let rest = &self.tiles[start..];
        let n = out.len().min(rest.len());
        out[..n].copy_from_slice(&rest[..n]);
        (n, n < rest.len())
    }

    /// `EECPUnitsForward`: a swapped unit's id followed (8 steps at most).
    pub fn forward_id(&self, mut id: i32) -> i32 {
        for _ in 0..8 {
            match self.forward.get(&id) {
                Some(&(new, _)) => id = new,
                None => break,
            }
        }
        id
    }

    /// `EECPUnitsEventAdd`.
    pub(super) fn event_add(&mut self, unit: i32, what: Happened, time: i32) {
        if self.events.len() >= MAX_EVENTS {
            self.dropped += 1;
            return;
        }
        self.events.push(Report { unit, what, time });
    }

    /// `EECPUnitsOnDamage` coalesces reports per unit but counts each loss
    /// in the cell and minute of the hit.
    pub(super) fn on_damage(&mut self, hit: Hit, now: i32) {
        let Hit { unit: id, attacker_player, amount, lost, attacker, citizen, tile } = hit;
        self.trade(tile, Trade { lost, dealt: 0 }, now);
        let pending = self.attacked_at.get(&id).and_then(|&at| self.events.get_mut(at)).filter(|e| e.unit == id);
        if let Some(Report { what: Happened::Attacked { attacker: seen, player, damage }, time, .. }) = pending {
            *damage = damage.wrapping_add(amount);
            *seen = attacker.or(*seen);
            *player = attacker_player;
            *time = now;
            return;
        }
        self.attacked_at.insert(id, self.events.len());
        self.event_add(id, Happened::Attacked { attacker, player: attacker_player, damage: amount }, now);
        let Some([x, y]) = tile else { return };
        if citizen && attacker_player > 0 && self.hurt.len() < 256 {
            self.hurt.push((x + y * 65536, now));
        }
    }

    /// Apply swaps that involve this seat in notification order, then expire stale forwards.
    pub(crate) fn on_swaps(&mut self, swaps: Vec<(i32, i32, bool, ClassId)>, now: i32) {
        for (old, new, new_mine, new_type) in swaps {
            self.forward.insert(old, (new, now));
            if self.held.remove(&old) && new_mine {
                self.held.insert(new);
            }
            self.event_add(old, Happened::Swapped { new, unit_type: new_type }, now);
        }
        self.forward.retain(|_, v| now.wrapping_sub(v.1) <= FORWARD_MS);
    }

    /// `EECPUnitsWithinLimits` (AI_LUA_UNITS §3.4).
    pub fn within_limits(&mut self, units: i32, now: i32) -> bool {
        if self.step_stamp != now {
            self.step_stamp = now;
            self.orders_this_step = 0;
            self.unit_orders_this_step = 0;
        }
        if self.orders_this_step + 1 > 400 || self.unit_orders_this_step + units > 4000 {
            return false;
        }
        self.orders_this_step += 1;
        self.unit_orders_this_step += units;
        true
    }

    /// The block's state (`EECPUnitsSaveState`).
    pub fn to_save(&self) -> UnitsSave {
        UnitsSave {
            version: 0,
            held: self.held.iter().copied().collect(),
            events: self.events.iter().copied().map(UnitsEvent::from).collect(),
            forward: self.forward.iter().map(|(&k, &(a, b))| [k, a, b]).collect(),
            memory: self
                .memory
                .iter()
                .map(|(&id, r)| EeAiUnitsRemembered {
                    id,
                    player: r.player,
                    unit_type: r.unit_type.raw().into(),
                    x: r.x,
                    y: r.y,
                    hit_points: r.hp,
                    seen: r.seen,
                    building: r.building,
                })
                .collect(),
            memory_ms: self.memory_ms,
            memory_next: self.memory_next,
            reflex_naval_flee: self.reflex_naval_flee,
            reflex_danger: self.reflex_danger,
            micro_next: self.micro_next,
            hurt: self.hurt.iter().map(|&(a, b)| [a, b]).collect(),
            marks: self
                .marks
                .iter()
                .map(|m| EeAiUnitsMark { x: m.tile[0], y: m.tile[1], r: m.radius, value: m.value, until: m.until })
                .collect(),
            trades: self.trades.iter().map(|(&(m, c), t)| [m, c, t.lost, t.dealt]).collect(),
            reflex_militia: self.reflex_militia,
            reflex_held: self.reflex_held,
        }
    }

    /// The "EENU" block (`EECPUnitsSaveState`).
    pub fn save(&self) -> Vec<u8> {
        units_save::encode(&self.to_save())
    }

    /// The state from a block (`EECPUnitsLoadState`; false: not one, the state is then as it was): the counts past
    /// the limits, or an event of no kind, refuse it. The layers rebuild at the next game second.
    pub fn load(&mut self, bytes: &[u8]) -> bool {
        let limits = EeAiUnitsLimits {
            max_events: MAX_EVENTS as i32,
            max_remembered: MAX_REMEMBERED as i32,
            max_trades: MAX_TRADES as i32,
        };
        let Some(v) = units_save::decode(bytes, &limits) else {
            return false;
        };
        self.held = v.held.iter().copied().collect();
        self.events.clear();
        self.attacked_at.clear();
        for e in v.events {
            if e.kind == UnitEventKind::Attacked {
                self.attacked_at.insert(e.unit, self.events.len()); // a later hit adds to it
            }
            self.events.push(e.into());
        }
        self.forward = v.forward.iter().map(|f| (f[0], (f[1], f[2]))).collect();
        self.memory = v
            .memory
            .iter()
            .map(|m| {
                (
                    m.id,
                    Remembered {
                        player: m.player,
                        unit_type: ClassId::from_saved(m.unit_type),
                        x: m.x,
                        y: m.y,
                        hp: m.hit_points,
                        seen: m.seen,
                        building: m.building,
                    },
                )
            })
            .collect();
        self.memory_ms = v.memory_ms;
        self.memory_next = v.memory_next;
        self.reflex_naval_flee = v.reflex_naval_flee;
        self.reflex_danger = v.reflex_danger;
        self.reflex_militia = v.reflex_militia; // (a version 1-3 block: the defaults, militia on and held off)
        self.reflex_held = v.reflex_held;
        self.micro_next = v.micro_next;
        self.hurt = v.hurt.iter().map(|h| (h[0], h[1])).collect();
        self.marks = v
            .marks
            .iter()
            .map(|m| DangerMark { tile: [m.x, m.y], radius: m.r, value: m.value, until: m.until })
            .collect();
        self.trades = v.trades.iter().map(|&[m, c, lost, dealt]| ((m, c), Trade { lost, dealt })).collect();
        self.lost.clear();
        self.influence.clear();
        self.threat.clear();
        self.danger_w = 0;
        self.danger_h = 0; // rebuilt at the next game second
        true
    }
}

/// What a unit does by its goal, as the scripts read it: idle without a goal, "other" while it still has one that is
/// gone (`Some(None)`).
pub(crate) fn goal_word(goal: Option<Option<EEUnitGoalKind>>) -> &'static CStr {
    let Some(goal) = goal else { return c"idle" };
    match goal {
        Some(EEUnitGoalKind::kGoalLocation) => c"move",
        Some(EEUnitGoalKind::kGoalAttackUnit) => c"attack",
        Some(EEUnitGoalKind::kGoalAttackGround) => c"attack_ground",
        Some(EEUnitGoalKind::kGoalBuildRepair) => c"build",
        Some(EEUnitGoalKind::kGoalGather) => c"gather",
        Some(EEUnitGoalKind::kGoalLoadTransport) => c"load",
        Some(EEUnitGoalKind::kGoalUnloadTransport) => c"unload",
        Some(EEUnitGoalKind::kGoalPatrol) => c"patrol",
        Some(EEUnitGoalKind::kGoalExplore) => c"explore",
        Some(EEUnitGoalKind::kGoalCastCalamity) => c"cast",
        Some(EEUnitGoalKind::kGoalLoadGarrison) => c"garrison",
        Some(EEUnitGoalKind::kGoalHealUnit) => c"heal",
        None => c"other",
    }
}

#[cfg(test)]
mod tests;
