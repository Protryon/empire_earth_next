//! The per-unit Lua interface in the game (EECPNextUnits.cpp before; docs/Ai/AI_LUA_UNITS.md): the game's hooks, the
//! enemy memory and the danger layers' rebuild, and the `ai.*` bindings that read the world (queries, the danger
//! layers, the route, the held set). Absent from a test binary (`units_state.rs` holds the tested logic).
//!
//! Every binding makes the Lua calls the C++ made, in its order (the same tables, the same sizes, the same fields
//! in the same order: the trace golden, tools/ai_binding_golden.py, holds them). A Lua error (a charge over the
//! budget, an allocation refused) longjmps out of a binding: nothing here owns a destructor across a Lua call.
//! The VM retains the read token and scratch.
#![cfg(not(test))]
#![allow(clippy::missing_safety_doc)] // each function's contract is its doc's "Safety:"
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::cp::player_game::Cp;
use crate::cp::Selection;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{MapHandle, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use ee_data::known;
use std::ffi::{c_int, CStr, CString};

use crate::ai::lua_api::*;
use crate::ai::names_db::class_at;
use crate::ai::units_command::{message, Execution, Message as EeAiUnitsMessage, Value as V};
use crate::ai::units_events::{is_building, Event, Notice, Notification, NO_TILE};
use crate::ai::units_lua::{self, EeAiUnitsFilter, EeAiUnitsSortEntry, MAX_IDS};
use crate::ai::units_state::*;
use crate::ai::CpHandle;
use crate::message_ids::EEMessageID;
use crate::world::{view::Header, ClassView, PlayerView, StatsView, TileView, UnitView, WorldRead, WorldView};
use ee_base::math::um;

// ---------------------------------------------------------------------------------------------------------------
// The host

// (17..20, the teams: ee_sim app teams_ffi.rs, read directly)

/// What a unit's record needs beyond the views: its goal's place and target, its home
/// base, the terrain it crosses, its stance.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeAiUnitsFacts {
    /// a goal state (then `tx`, `ty`: `GetGoalLocation`, floored)
    pub has_goal: bool,
    pub tx: i32,
    pub ty: i32,
    /// a gather goal: the resource kind it carries (0..4; -1 none or not a gather goal)
    pub gathers: i32,
    /// a gather goal waiting for room (`IsGatherWaiting() && current_physics_action != 0`)
    pub waiting: bool,
    /// a build goal stalled (`kActionWaitForBuildSiteToClear`, the target unbuilt, `IsBuildSiteTaken`)
    pub stalled: bool,
    /// the goal's target unit id (gathered, built or attacked; valid; 0: none)
    pub target: i32,
    /// `home_base`'s id when valid (0: none)
    pub home_base: i32,
    /// not a building and its class moves (`GetMaxVelocity() > 0`): then the two terrain flags
    pub moves: bool,
    pub crosses_forest: bool,
    pub crosses_cliff: bool,
    /// the behaviour's index in `EEUnitBehavior::sTable` (-1: none)
    pub stance: i32,
    /// `garrison_count`
    pub garrisoned: i32,
    /// The outer unit's script ownership and the complex unit's container.
    held: bool,
    inside: Option<i32>,
}

impl EeAiUnitsFacts {
    /// The record before it is filled: no goal, no gathers (-1), no stance (-1).
    pub fn reset(&mut self) {
        *self = EeAiUnitsFacts { gathers: -1, stance: -1, ..Default::default() };
    }
}

use crate::ai::units_area::Areas;

fn class_by_name(l: LuaCtx<'_>, state: StateRef, name: &CStr) -> i32 {
    let key = crate::ai::names_db::class_key(&crate::ai::lua_host::session(l), name.to_bytes());
    let Ok(index) = usize::try_from(key) else { return -1 };
    state.read(|world, _| if world.unit_classes().at(index).is_some() { key as i32 } else { -1 })
}

fn trace(sample: super::trace_line::TraceSample, event: &CStr, text: &str) {
    let text = CString::new(text).unwrap_or_default();
    sample.write(Some("next"), event.to_bytes(), text.as_bytes());
}

/// A binding can keep a read-only owner and a generation across Lua
/// calls. It cannot retain an editable player context.
#[derive(Clone, Copy)]
struct StateRef<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    token: &'a WorldRead<'static>,
    ctx: UnitsStateId,
}

/// A concrete owner for just the Rust part of a mutating binding.
/// Release it before result pushes, Lua argument reads or budget checks.
struct CommandState<'a, C = UnitsStateId> {
    source: Cp<'a, C>,
    script: Option<crate::world::game_hooks::ScriptCommand>,
}

impl<'a, C: Copy> CommandState<'a, C> {
    fn new(token: &WorldRead<'_>, owner: &'a dyn crate::world::game_hooks::GameWorld, ctx: C) -> Self {
        Self { source: Cp { owner, ctx }, script: token.script_command(owner) }
    }

    // Lua errors can longjmp. Call only with fully parsed arguments and
    // finish dispatch before pushing any Lua results or charging the VM.
    #[track_caller]
    fn execute<R>(&self, run: impl FnOnce(&mut crate::World) -> R) -> R {
        use crate::world::game_hooks::Access;
        let at = std::panic::Location::caller();
        match self.state().owner.access(at) {
            Access::Connected(host) => (host as &dyn crate::world::game_hooks::TickHost).edit_at(at, run),
            Access::ScriptCommand(command) => command.store().write_at(at, run),
            Access::Standalone(store) => store.write_at(at, run),
            Access::StandaloneVm(_) => unreachable!("command requires a live script token"),
            #[cfg(feature = "test-world")]
            Access::Fixture => unreachable!("Lua requires a session"),
        }
    }

    #[track_caller]
    fn query<R>(&self, read: impl FnOnce(&crate::World) -> R) -> R {
        use crate::world::game_hooks::Access;
        let at = std::panic::Location::caller();
        match self.state().owner.access(at) {
            Access::Connected(host) => host.inspect(at, read),
            Access::Standalone(store) => store.read_at(at, read),
            Access::ScriptCommand(command) => command.store().read_at(at, read),
            Access::StandaloneVm(_) => unreachable!("query requires a live script token"),
            #[cfg(feature = "test-world")]
            Access::Fixture => unreachable!("Lua requires a session"),
        }
    }

    fn submit<N: PlayerMutation>(&self, notice: N) -> N::Output {
        self.execute(|world| notice.apply_in(world))
    }

    fn state(&self) -> Cp<'_, C> {
        let owner: &dyn crate::world::game_hooks::GameWorld = match &self.script {
            Some(command) => command,
            None => self.source.owner,
        };
        Cp { owner, ctx: self.source.ctx }
    }
}

impl<'a> StateRef<'a> {
    fn command(self) -> CommandState<'a> {
        CommandState::new(self.token, self.owner, self.ctx)
    }

    /// Resolve the Lua upvalue once. Further changes target this exact
    /// state generation, even if a callback later replaces the player.
    fn enter(l: LuaCtx<'a>, player: CpHandle, input: BindingInput<'_>) -> (Self, usize) {
        let (owner, token) = (l.owner(), l.token());
        let (ctx, n) = CommandState::new(token, owner, player).submit(BindingEntry { player, input });
        (Self { ctx, owner, token }, n)
    }

    /// The Lua arguments are plain IDs. Stage them and mark the call used
    /// in one borrow after Lua reads and before any budget check.
    fn with_ids(l: LuaCtx<'a>, player: CpHandle) -> (Self, usize) {
        let mut ids = [0; MAX_IDS];
        let (n, _) = units_lua::read_ids(l, 1, &mut ids);
        StateRef::enter(l, player, BindingInput::Ids(&ids[..n]))
    }

    fn of(l: LuaCtx<'a>, me: CpHandle) -> Self {
        StateRef::enter(l, me, BindingInput::Open).0
    }

    /// Snapshot the admitted standalone grid when opening the binding. A
    /// published null map during loading still takes precedence.
    fn on_order_map(l: LuaCtx<'a>, input: BindingWorld<'_>) -> (Self, Option<MapHandle>) {
        if input.header.is_some() || !l.standalone() {
            let state = Self::of(l, input.player);
            return (state, state.read(|world, _| input.map_in(world)));
        }
        let mut map = None;
        let (state, _) = Self::enter(l, input.player, BindingInput::InstalledOrderMap(&mut map));
        (state, map)
    }

    /// A Lua budget error can longjmp, so release World before charging.
    fn charged(l: LuaCtx<'a>, me: CpHandle, amount: i64) -> Self {
        let state = StateRef::enter(l, me, BindingInput::Call).0;
        l.charge(amount);
        state
    }

    /// Trade, tribute, and diplomacy do not take a selection. Keep the
    /// previous one on budget failure, but clear it before reading arguments.
    fn direct_command(l: LuaCtx<'a>, player: CpHandle) -> Self {
        let admitted = crate::ai::lua_host::debit(l, COST_COMMAND);
        let (state, _) = Self::enter(l, player, BindingInput::DirectCommand { admitted });
        if !admitted {
            crate::ai::lua_host::over_budget(l);
        }
        state
    }

    /// For bindings with plain scalar arguments only. Never run a Lua
    /// getter or raise a budget error while the command owns the world.
    fn charged_query<Q: PlayerMutation>(
        l: LuaCtx<'a>,
        player: CpHandle,
        amount: i64,
        prepare: impl FnOnce() -> Option<Q>,
    ) -> Option<Q::Output> {
        let admitted = crate::ai::lua_host::debit(l, amount);
        let query = if admitted { prepare() } else { None };
        let result = CommandState::new(l.token(), l.owner(), player).submit(BindingQuery { player, query });
        if !admitted {
            crate::ai::lua_host::over_budget(l);
        }
        result
    }

    fn with<R>(&self, f: impl FnOnce(&UnitsState) -> R) -> R {
        self.read(|_, st| f(st))
    }

    /// A scan can read its player state and the world in one consistent borrow.
    /// No Lua API or host calls are allowed in this scope.
    fn read<R>(&self, f: impl FnOnce(&crate::World, &UnitsState) -> R) -> R {
        self.command().query(|world| self.read_in(f, world))
    }

    fn read_in<R>(&self, f: impl FnOnce(&crate::World, &UnitsState) -> R, world: &crate::World) -> R {
        self.ctx.read_for(self.owner, f, world).expect("live UnitsState")
    }

    fn scan<R>(self, f: impl FnOnce(&crate::World, &mut UnitsState) -> R) -> R {
        self.command().submit(ScanState(self.ctx, f))
    }

    fn list<R>(self, f: impl FnOnce(&crate::World, &UnitsState, &mut Vec<EeAiUnitsSortEntry>) -> R) -> R {
        self.command().submit(ListUnits(self.ctx, f))
    }

    fn with_mut<R>(&self, f: impl FnOnce(&mut UnitsState) -> R) -> R {
        self.command().submit(EditState(self.ctx, f))
    }
}

/// Fixed-size stack copy of a NUL-terminated C string (`Copy`, no `Drop`, safe across Lua `longjmp`).
#[derive(Clone, Copy)]
struct StackCStr {
    buf: [u8; 256],
    len: usize,
}

impl StackCStr {
    fn from_cstr(c: &CStr) -> Self {
        let bytes = c.to_bytes();
        let len = bytes.len().min(255);
        let mut buf = [0u8; 256];
        buf[..len].copy_from_slice(&bytes[..len]);
        Self { buf, len }
    }

    fn as_cstr(&self) -> &CStr {
        CStr::from_bytes_with_nul(&self.buf[..=self.len]).unwrap_or(c"")
    }
}

/// Copy cached text in the read that found the unit. Only a cache miss
/// needs another world edit, after Lua accepts the charge and the table.
struct TypeName {
    id: i32,
    cached: Option<StackCStr>,
}

impl TypeName {
    fn read(state: &UnitsState, id: i32) -> Self {
        Self { id, cached: state.names.get(&id).map(|v| StackCStr::from_cstr(v.as_c_str())) }
    }

    fn resolve(self, l: LuaCtx<'_>, s: StateRef) -> StackCStr {
        if let Some(name) = self.cached {
            return name;
        }
        let bytes = crate::ai::names_db::class_name(&crate::ai::lua_host::session(l), i64::from(self.id));
        let name = CString::new(&bytes[..bytes.len().min(1023)]).unwrap_or_default();
        s.with_mut(|st| StackCStr::from_cstr(st.names.entry(self.id).or_insert(name).as_c_str()))
    }
}

fn set_type_str(l: LuaCtx<'_>, s: StateRef, key: &CStr, unit_type: i32) {
    let name = s.with(|st| TypeName::read(st, unit_type)).resolve(l, s);
    set_str(l, key, name.as_cstr());
}

// ---------------------------------------------------------------------------------------------------------------
// The game's reads (EECPNextUnits.cpp's unit helpers)

const FAMILY_ANIMAL: u64 = 0x11;
const RESOURCE_KINDS: [&CStr; 5] = [c"food", c"wood", c"stone", c"gold", c"iron"];

/// All world queries in a Lua call share the simulation thread's read token.
/// Only the token, roster header and actor identity cross into a callback.
/// Reentrant calls resolve arena records using their own world borrow.
#[derive(Clone, Copy)]
pub(super) struct BindingWorld<'t> {
    owner: &'t dyn crate::world::game_hooks::GameWorld,
    token: &'t WorldRead<'t>,
    header: Option<Header>,
    player: CpHandle,
}

impl<'t> BindingWorld<'t> {
    pub(super) fn new(
        owner: &'t dyn crate::world::game_hooks::GameWorld,
        token: &'t WorldRead<'t>,
        player: CpHandle,
    ) -> Self {
        Self { owner, token, header: token.header(), player }
    }

    /// The published roster in the World of this query.
    fn view(self, world: &crate::World) -> Option<WorldView<'_>> {
        self.header.map(|header| header.of(world))
    }

    fn map_in(self, world: &crate::World) -> Option<MapHandle> {
        self.view(world)?.map_handle()
    }

    /// Published slots can still refer to staged players. Only fall back to
    /// the installed arena when the session has no published roster.
    fn slot_in<'w>(self, world: &'w crate::World, slot: usize) -> Option<PlayerView<'w>> {
        match self.view(world) {
            Some(view) if (slot as u64) < view.num_players() => {
                PlayerView::from_world_handle(world, view.player_key(slot)?)
            }
            Some(_) => None,
            None => installed_player(world, slot),
        }
    }

    fn players_in<'w>(
        self,
        world: &'w crate::World,
    ) -> [Option<PlayerView<'w>>; crate::world::view::EE_WORLD_PLAYER_SLOTS] {
        std::array::from_fn(|slot| if slot == 0 { None } else { self.slot_in(world, slot) })
    }

    fn time(self, l: LuaCtx<'_>) -> i32 {
        match self.header {
            Some(header) => CommandState::new(self.token, self.owner, self.player)
                .query(|world| header.of(world).game_time() as i32),
            None if l.standalone() => crate::ai::lua_host::installed_time(l),
            None => 0,
        }
    }

    // Replay admission checked the installed computer and the VM's player
    // binding. No RTS header is needed to read that player's own records.
    fn actor(self, l: LuaCtx<'_>) -> Option<Actor> {
        self.command_seat(l).map(|seat| seat.me)
    }

    fn command_seat(self, l: LuaCtx<'_>) -> Option<CommandSeat<'t>> {
        if self.header.is_none() && !l.standalone() {
            return None;
        }
        CommandState::new(self.token, self.owner, self.player).query(|world| {
            let me = PlayerView::from_world_handle(world, self.player.0)?;
            Some(CommandSeat { owner: self.owner, t: self.token, me_handle: self.player, me: Actor::capture(me) })
        })
    }
}

/// Lua can mutate the world between queries. Keep scalar values and identity
/// here, and resolve live records only inside the next arena borrow.
#[derive(Clone, Copy)]
struct Actor {
    handle: PlayerHandle,
    id: u32,
    sees_all: bool,
    tree: Option<crate::ids::TechTreeId>,
    enemies: [bool; crate::world::view::EE_WORLD_PLAYER_SLOTS],
    mining_limit: i32,
    caps: [i32; 7],
    test_spawn: bool,
}
impl Actor {
    fn capture(p: PlayerView<'_>) -> Self {
        Self {
            handle: p.key(),
            id: p.id(),
            sees_all: p.sees_all(),
            tree: p.tech_tree_id(),
            enemies: std::array::from_fn(|i| p.enemy(i) != 0),
            mining_limit: p.player().fields.mining_limit,
            caps: p.player().saved.resource_caps,
            test_spawn: p.player().ai_session().inputs().test_spawn,
        }
    }
    fn key(&self) -> PlayerHandle {
        self.handle
    }
    fn id(&self) -> u32 {
        self.id
    }
    fn sees_all(&self) -> bool {
        self.sees_all
    }
    fn tech_tree_id(&self) -> Option<crate::ids::TechTreeId> {
        self.tree
    }
    fn capabilities(&self, world: &crate::World) -> Option<crate::ai::next_state::Capabilities> {
        crate::ai::next_game::capabilities_of(self.view(world)?.player())
    }
    fn view<'w>(&self, world: &'w crate::World) -> Option<PlayerView<'w>> {
        PlayerView::from_world_handle(world, self.handle)
    }
    fn units_in<'w>(&self, world: &'w crate::World) -> impl Iterator<Item = UnitView<'w>> + 'w {
        self.view(world).into_iter().flat_map(move |p| p.units_in(world))
    }
    fn allied(&self, p: &PlayerView<'_>) -> bool {
        self.handle == p.key() || !self.enemies.get(p.id() as usize).copied().unwrap_or(false)
    }
    fn tile_seen(&self, tile: &TileView<'_>) -> bool {
        tile.visibility(self.id as usize) > 1 || self.sees_all
    }
}

pub(super) struct CommandSeat<'t> {
    owner: &'t dyn crate::world::game_hooks::GameWorld,
    pub(super) t: &'t WorldRead<'t>,
    me: Actor,
    pub(super) me_handle: CpHandle,
}

impl<'t> CommandSeat<'t> {
    pub(super) fn read_in<'w>(&self, world: &'w crate::World) -> Option<Seat<'w>>
    where
        't: 'w,
    {
        Seat::from_world(self.t, self.me_handle, world)
    }
    pub(super) fn world_owner(&self) -> &'t dyn crate::world::game_hooks::GameWorld {
        self.owner
    }
    fn is_ally(&self, p: &PlayerView<'_>) -> bool {
        self.me.allied(p)
    }
    fn game_time_in(&self, world: &crate::World) -> u32 {
        self.t.view_in(world).map_or_else(|| world.saved_physics().game_time as u32, |v| v.game_time() as u32)
    }
    fn mining_limit(&self) -> i32 {
        self.me.mining_limit.max(1)
    }
}

/// A live computer player and its validated read context. Borrow the arena
/// for roster and map queries when no game header has been published.
pub(super) struct Seat<'t> {
    pub(super) t: &'t WorldRead<'t>,
    pub(super) me: PlayerView<'t>,
    pub(super) me_handle: CpHandle,
}

impl<'t> Seat<'t> {
    pub(super) fn from_world(t: &'t WorldRead<'t>, me_handle: CpHandle, world: &'t crate::World) -> Option<Self> {
        Some(Self { t, me: PlayerView::from_world_handle(world, me_handle.0)?, me_handle })
    }

    /// Published games can expose a staged seat whose controller link
    /// differs from its kind. Installed matches own the controller kind.
    pub(super) fn human_controller(&self, player: &PlayerView<'_>) -> bool {
        if self.t.header().is_some() {
            player.player().objects.human_player.is_some()
        } else {
            player.player().is_human()
        }
    }
}

impl<'t> CommandSeat<'t> {
    fn gaia_in<'w>(&self, world: &'w crate::World) -> Option<PlayerView<'w>> {
        match self.t.view_in(world) {
            Some(view) => PlayerView::from_world_handle(world, view.player_key(0)?),
            None => installed_player(world, 0),
        }
    }

    fn tile_seen(&self, tile: &TileView<'_>) -> bool {
        self.me.tile_seen(tile)
    }

    fn tile_explored(&self, tile: &TileView<'_>) -> bool {
        tile.visibility(self.me.id() as usize) > 0 || self.me.sees_all()
    }

    /// Recheck the attacker after goal callbacks. Friendly units are
    /// always known, enemies only while their current tile is seen.
    fn visible_attacker_in(
        &self,
        world: &crate::World,
        id: crate::ids::UnitId,
        gaia: Option<PlayerHandle>,
    ) -> Option<i32> {
        let u = UnitView::from_world_id(world, id)?;
        if u.hit_points() <= 0 {
            return None;
        }
        let shared =
            u.player_in(world).is_some_and(|p| p.key() == self.me.key() || (Some(p.key()) != gaia && self.is_ally(&p)));
        (shared || (u.tile_xy().0 != NO_TILE && u.tile_in(world).is_some_and(|tile| self.tile_seen(&tile))))
            .then(|| u.id() as i32)
    }

    /// `EECPUnitsIsResource`
    fn is_resource(&self, u: &UnitView<'_>, owner: Option<PlayerView<'_>>, gaia: Option<PlayerHandle>) -> bool {
        let r = u.resource_type().stock_index();
        (0..5).contains(&r) && u.resource_amount() > 0 && owner.is_none_or(|p| Some(p.key()) == gaia)
    }
}

/// A validated unit and the neutral player from the same roster scan.
struct KnownUnit<'t> {
    unit: UnitView<'t>,
    gaia: Option<PlayerHandle>,
}

impl<'t> CommandSeat<'t> {
    fn lookup_in<'w>(&self, world: &'w crate::World, id: i32) -> Option<UnitView<'w>> {
        if id <= 0 {
            return None;
        }
        let handle = if self.t.header().is_some() {
            crate::units::uu_cases::world_unit_in(world, id as u32)?
        } else {
            crate::netmsg::bodies::linked_unit(world, id as u32)?
        };
        UnitView::from_world_handle(world, handle)
    }

    fn alive_in<'w>(&self, world: &'w crate::World, id: i32) -> Option<UnitView<'w>> {
        self.lookup_in(world, id).filter(|u| u.valid() && u.hit_points() > 0 && u.class_in(world).is_some())
    }

    fn pending_in<'w>(&self, world: &'w crate::World, id: i32) -> Option<UnitView<'w>> {
        let me = self.me.view(world)?;
        (0..me.pending_units_len())
            .filter_map(|i| UnitView::from_world_handle(world, me.pending_unit_key(i)))
            .find(|u| u.id() as i32 == id)
    }

    /// Resolve ownership against the same state that forwarded a swapped id.
    fn own_in<'w>(&self, world: &'w crate::World, state: &UnitsState, id: i32) -> Option<UnitView<'w>> {
        let id = state.forward_id(id);
        let unit = self.alive_in(world, id).or_else(|| self.pending_in(world, id))?;
        if unit.player_in(world).map(|p| p.key()) != Some(self.me.key()) || unit.class_in(world).is_none() {
            return None;
        }
        unit.complex_unit_in(world)
    }
    /// `EECPUnitsKnown`: a unit the player may know of
    fn known_in<'w>(&self, world: &'w crate::World, state: &UnitsState, id: i32) -> Option<KnownUnit<'w>> {
        let gaia = self.gaia_in(world).map(|p| p.key());
        let forwarded = state.forward_id(id);
        let live = self.alive_in(world, forwarded);
        let u = if let Some(unit) = live {
            unit
        } else {
            if let Some(p) = self.pending_in(world, forwarded) {
                if p.class_in(world).is_some() && p.complex_key_in(world).is_some() {
                    return Some(KnownUnit { unit: p, gaia }); // The player's own foundation may still lack an owner.
                }
            }
            // A worked mine can have zero hit points. Use the original id.
            self.lookup_in(world, id).filter(|u| u.valid())?
        };
        let class = u.class_in(world)?;
        let owner = u.player_in(world);
        let tile = || (u.tile_xy().0 != NO_TILE).then(|| u.tile_in(world)).flatten();
        if self.is_resource(&u, owner, gaia) {
            return tile().is_some_and(|t| self.tile_explored(&t)).then_some(KnownUnit { unit: u, gaia });
        }
        if live.is_none() || projectile_class(Some(class)) {
            return None;
        }
        let mine = owner.is_some_and(|p| p.key() == self.me.key());
        if !mine && u.complex_unit_in(world).is_some_and(|c| contained(world, &c)) {
            return None;
        }
        let ally = owner.is_some_and(|p| Some(p.key()) != gaia && self.is_ally(&p));
        (mine || ally || tile().is_some_and(|t| self.tile_seen(&t))).then_some(KnownUnit { unit: u, gaia })
    }
}

fn projectile_class(class: Option<ClassView<'_>>) -> bool {
    class.is_some_and(|c| {
        matches!(
            c.category(),
            EEUnitCategory::kUnitCategoryProjectile
                | EEUnitCategory::kUnitCategoryBomb
                | EEUnitCategory::kUnitCategoryMissile
                | EEUnitCategory::kUnitCategoryTorpedo
        )
    })
}

fn contained(world: &crate::World, unit: &UnitView<'_>) -> bool {
    unit.complex_fields().container.is_some_and(|id| world.units().get(id).is_some())
}

/// `EECPUnitsCategoryClass`
fn category_class(c: &ClassView<'_>, has_resource: bool) -> &'static CStr {
    match c.category() {
        EEUnitCategory::kUnitCategoryProjectile
        | EEUnitCategory::kUnitCategoryBomb
        | EEUnitCategory::kUnitCategoryMissile
        | EEUnitCategory::kUnitCategoryTorpedo => return c"projectile",
        EEUnitCategory::kUnitCategoryLandCitizen => return c"citizen",
        EEUnitCategory::kUnitCategoryNavalCitizen => return c"boat",
        EEUnitCategory::kUnitCategoryResource => return c"resource",
        EEUnitCategory::kUnitCategoryAmbient => return if has_resource { c"resource" } else { c"ambient" },
        EEUnitCategory::kUnitCategoryAirplane | EEUnitCategory::kUnitCategoryHelicopter => return c"air",
        EEUnitCategory::kUnitCategoryNaval | EEUnitCategory::kUnitCategorySubmergedNaval => return c"ship",
        EEUnitCategory::kUnitCategoryLandTransport
        | EEUnitCategory::kUnitCategoryHelicopterTransport
        | EEUnitCategory::kUnitCategoryNavalTransport
        | EEUnitCategory::kUnitCategorySpaceTransport => return c"transport",
        EEUnitCategory::kUnitCategoryLandPriest
        | EEUnitCategory::kUnitCategoryNavalPriest
        | EEUnitCategory::kUnitCategoryHelicopterPriest
        | EEUnitCategory::kUnitCategoryBuildingPriest => return c"priest",
        EEUnitCategory::kUnitCategoryLandMilitaryHero => return c"hero",
        EEUnitCategory::kUnitCategorySeaAnimal | EEUnitCategory::kUnitCategoryAirAnimal => return c"animal",
        _ => {}
    }
    if is_building(c) {
        return c"building";
    }
    if c.family() == FAMILY_ANIMAL {
        return c"animal";
    }
    c"soldier"
}

fn attack_of(st: &StatsView<'_>) -> f32 {
    st.upgrade().fields.attack
}

/// `EECPUnitsArmed`
fn armed(u: &UnitView<'_>) -> bool {
    u.stats().is_some_and(|s| attack_of(&s) != 0.0)
}

/// `EECPUnitsStrength`: hit points x attack
fn strength(u: &UnitView<'_>) -> i32 {
    match u.stats() {
        Some(st) => (u.hit_points() as i32).wrapping_mul(um::lrintf(attack_of(&st)) as i32),
        None => 0,
    }
}

/// `EECPUnitsAction` of a complex unit
fn action(
    c: &UnitView<'_>,
    inside: bool,
    class: Option<ClassView<'_>>,
    goal: impl FnOnce() -> Option<(Option<EEUnitGoalKind>, u32)>,
) -> &'static CStr {
    if inside {
        return c"inside";
    }
    if class.is_some_and(|k| is_building(&k)) {
        if !c.is_built() {
            return c"unbuilt";
        }
        return if c.current_research().is_some() { c"produce" } else { c"idle" };
    }
    match goal() {
        None => c"idle",
        Some((kind, _)) => match kind {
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
            // a goal that is gone
            None => c"other",
        },
    }
}

fn centi(v: f32) -> i32 {
    um::floor(v * 100.0) as i32
}

// ---------------------------------------------------------------------------------------------------------------
// The state's work for the game

fn tile_seen(me: &PlayerView<'_>, tile: &TileView<'_>) -> bool {
    tile.visibility(me.id() as usize) > 1 || me.sees_all()
}

fn installed_player(world: &crate::World, slot: usize) -> Option<PlayerView<'_>> {
    PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?)
}

/// `EECPUnitsRemember`: what the player sees of its enemies (every game second)
fn remember(world: &crate::World, me: &PlayerView<'_>, s: &mut UnitsState, now: i32, n: u64) {
    for p in 1..n {
        let Some(other) = installed_player(world, p as usize) else { continue };
        if other.key() == me.key() || me.enemy(other.id() as usize) == 0 {
            continue;
        }
        for u in other.units_in(world) {
            let Some(c) = u.complex_unit_in(world) else { continue };
            let class = u.class_in(world);
            if !(u.hit_points() > 0) || contained(world, &c) || projectile_class(class) || u.tile_xy().0 == NO_TILE {
                continue;
            }
            if !u.tile_in(world).is_some_and(|t| tile_seen(me, &t)) {
                continue;
            }
            let id = u.id() as i32;
            if !s.memory.contains_key(&id) && s.memory.len() >= MAX_REMEMBERED {
                continue;
            }
            let (x, y) = u.tile_xy();
            let r = s.memory.entry(id).or_default();
            r.player = p as i32;
            r.unit_type = class.map_or(0, |c| c.unit_type().raw() as i32);
            r.x = x as i32;
            r.y = y as i32;
            r.hp = u.hit_points() as i32;
            r.seen = now;
            r.building = class.is_some_and(|c| is_building(&c)) as i32;
        }
    }
}

/// Check the runtime ID bucket in the same World used for the visibility pass.
fn forget(
    world: &crate::World,
    map: Option<crate::world::MapView<'_>>,
    me: &PlayerView<'_>,
    s: &mut UnitsState,
    now: i32,
) {
    s.forget(world, now, |x, y| {
        x >= 0 && y >= 0 && map.and_then(|m| m.tile(x as i64, y as i64)).is_some_and(|t| tile_seen(me, &t))
    });
}

/// The player `p`'s upgrade of class `t`'s attack (rounded) and floored range, if it has one
fn upgrade_attack_range(world: &crate::World, r: &Remembered, players: u64) -> Option<(i32, i32)> {
    world.unit_classes().handle_at(usize::try_from(r.unit_type).ok()?)?;
    if r.player <= 0 || r.player as u64 >= players {
        return None;
    }
    let owner = installed_player(world, r.player as usize)?;
    let h = *owner.player().objects.upgrades.get(r.unit_type as usize)?;
    let st = StatsView::from_world_handle(world, h)?;
    Some((um::lrintf(attack_of(&st)) as i32, um::floor(st.range()) as i32))
}

fn installed_extent(world: &crate::World) -> (i32, i32) {
    let Some(map) = world.map() else { return (0, 0) };
    let size = host_ops::map_size(world, true);
    // A restored map can precede its path manager. Use the saved
    // playable extent, or the tile grid for a square fixture.
    if size != (0, 0) {
        size
    } else if map.rts.l195614 > 0 && map.rts.l195610 > 0 {
        (map.rts.l195614, map.rts.l195610)
    } else {
        (map.rts.size, map.rts.size)
    }
}

/// Allocate only grids supported by installed terrain. The scalar dimensions
/// are also visible to Lua during map setup, before the tiles are installed.
fn installed_danger_size(world: &crate::World) -> (i32, i32) {
    checked_danger_size(world, installed_extent(world))
}

fn checked_danger_size(world: &crate::World, (w, h): (i32, i32)) -> (i32, i32) {
    let Some(map) = world.map() else { return (0, 0) };
    if w <= 0
        || h <= 0
        || w > i32::MAX - DANGER_CELL
        || h > i32::MAX - DANGER_CELL
        || i64::from(w) * i64::from(h) > map.grid_len() as i64
    {
        return (0, 0);
    }
    (w, h)
}

/// `EECPUnitsDangerBuild`: the threat layer from what the player sees and remembers and where its citizens were
/// hurt, the lost layer, the influence layer
fn danger_build(
    world: &crate::World,
    players: u64,
    me: &PlayerView<'_>,
    s: &mut UnitsState,
    size: (i32, i32),
    now: i32,
) {
    let (w, h) = size;
    s.danger_begin(w, h);
    let memory: Vec<_> = s
        .memory
        .values()
        .filter_map(|r| {
            let (attack, range) = upgrade_attack_range(world, r, players)?;
            Some((*r, attack, range))
        })
        .collect();
    for &(ref r, attack, range) in &memory {
        s.danger_remembered(r, attack, range, now);
    }
    s.danger_spots_and_lost(now);
    for u in me.units_in(world) {
        if !(u.hit_points() > 0)
            || u.tile_xy().0 == NO_TILE
            || u.tile_in(world).is_none()
            || u.stats().is_none()
            || projectile_class(u.class_in(world))
        {
            continue;
        }
        let v = strength(&u);
        if v > 0 {
            let (x, y) = u.tile_xy();
            s.influence_add(x as i32, y as i32, v);
        }
    }
    for (r, attack, _) in memory {
        s.influence_remembered(&r, attack, now);
    }
}

impl StateRef<'_> {
    /// No callbacks occur while updating script ownership. A duplicate unit
    /// still counts toward the Lua result, but only transitions detach it.
    fn update_held(
        self,
        count: usize,
        take: bool,
        select: impl Fn(&crate::World, &UnitsState, usize) -> Option<crate::ids::UnitId>,
    ) -> i32 {
        self.command().submit(UpdateHeld { key: self.ctx, count, take, select })
    }
}

// --------------------------------------------------------------------------------------------------------------- The
// state's hooks and accessors

/// Scan only up to the next call into Lua. Inactive and not-yet-due
/// players need no separate World access. Keep no player or state reference
/// across calls, since a script can affect subsequent seats.
#[derive(Default)]
pub(super) struct MicroScan {
    slots: Option<std::ops::Range<u8>>,
    size: (i32, i32),
}

impl MicroScan {
    pub(super) fn next(&mut self, world: &mut crate::World, now: i32, installed: bool) -> Option<MicroDeadline> {
        let slots = self.slots.get_or_insert_with(|| {
            // Sample both dimensions and the roster on the first seat.
            self.size = if installed { installed_danger_size(world) } else { host_ops::map_size(world, true) };
            let count = if installed {
                crate::ids::PlayerId::MAX_SLOTS as u64
            } else {
                WorldView::from_world(world).map_or(0, |view| view.num_players())
            };
            1..count.min(64) as u8
        });
        loop {
            let (me, key) = next_seat(world, slots)?;
            let state = world.ai_units_states_mut().get_mut(key)?;
            let micro = state.micro_next;
            if now >= state.memory_next {
                state.memory_next = now + 1000;
                key.scan(world, |world, state| {
                    let Some(player) = PlayerView::from_world_handle(world, me.0) else { return };
                    let (players, time, map) = if installed {
                        (crate::ids::PlayerId::MAX_SLOTS as u64, now, crate::world::MapView::from_world(world))
                    } else {
                        let Some(view) = WorldView::from_world(world) else { return };
                        (view.num_players().min(64), view.game_time() as i32, view.map())
                    };
                    remember(world, &player, state, time, players);
                    forget(world, map, &player, state, time);
                    let size = if map.is_some() { self.size } else { (0, 0) };
                    danger_build(world, players, &player, state, size, time);
                });
            }
            if let Some((deadline, due)) = micro_step(micro, now) {
                return Some(MicroDeadline { player: me, time: deadline, due });
            }
        }
    }
}

use crate::units::player::PlayerMutation;

/// Transfer held IDs before the player updates its resource centres.
pub(crate) fn swaps_notice(me: CpHandle, swaps: &[(UnitHandle, UnitHandle)]) -> impl PlayerMutation<Output = ()> + '_ {
    Notification::To(me, Event::Swaps(swaps))
}

/// The damaged unit may have disappeared during the player's damage callback.
/// Always record the hit, but only react to the original unit's generation.
pub(crate) struct DamageNotice {
    pub me: CpHandle,
    pub attacker_player: i32,
    pub amount: i32,
    pub unit: UnitHandle,
    pub uid: Option<crate::ids::UnitId>,
}

impl PlayerMutation for DamageNotice {
    type Output = (bool, Option<UnitHandle>);

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let hit = Notice::Damage { attacker_player: self.attacker_player, amount: self.amount, lost: 0 };
        Notification::To(self.me, Event::Unit(self.unit, hit)).apply_in(world);
        let Some(u) = self.uid.and_then(|id| UnitView::from_world_id(world, id)) else { return (false, None) };
        let building = u.class_in(world).is_some_and(|c| c.land_building());
        let complex = u.complex_key_in(world);
        if building {
            let player = world.player_by_handle_mut(self.me.0).expect("registered player");
            player.computer_mut().expect("computer player").fields.building_damaged = true;
        }
        (building, complex)
    }
}

/// `EECPUnitsOnDealt`: credit the attacking player for damage to an enemy unit.
pub(crate) fn on_dealt_in(world: &mut crate::World, attacker: crate::ids::PlayerId, amount: i32, victim: UnitHandle) {
    Notification::Dealt { attacker, amount, victim }.apply_in(world);
}

/// Placed, completed (buildings only) and idle (held only).
pub(crate) fn unit_notice(me: CpHandle, ev_kind: i32, unit: UnitHandle) -> impl PlayerMutation<Output = ()> {
    Notification::To(me, Event::Unit(unit, Notice::Status(ev_kind)))
}

/// `EECPUnitsOnTaken`: the complex unit `unit` left the player (not a swap): died or converted.
pub(crate) fn on_taken_in(world: &mut crate::World, player: CpHandle, unit: UnitHandle) {
    Notification::To(player, Event::Unit(unit, Notice::Taken)).apply_in(world);
}

// ---------------------------------------------------------------------------------------------------------------
// The bindings

// the costs in instruction equivalents (AI_LUA_UNITS §2.1)
const COST_CALL: i64 = 200;
const COST_ID: i64 = 20;
const COST_SCAN: i64 = 5;
const COST_RECORD: i64 = 300;
const COST_FIELD: i64 = 15;
const COST_TILE: i64 = 50;

fn me_of(l: LuaCtx<'_>) -> CpHandle {
    CpHandle(PlayerHandle::from_u64(l.to_integer(lua_upvalueindex(1)) as u64).expect("the seat of this interpreter"))
}

/// `EECPUnitsCharge`: the state's used flag, then the charge (it may raise)
fn charge(l: LuaCtx<'_>, s: StateRef, amount: i64) {
    s.with_mut(|st| st.used = true);
    l.charge(amount);
}

fn set_int(l: LuaCtx<'_>, key: &CStr, v: i32) {
    units_lua::set_int(l, key, v);
}
fn set_str(l: LuaCtx<'_>, key: &CStr, v: &CStr) {
    units_lua::set_str(l, key, v);
}
fn set_bool(l: LuaCtx<'_>, key: &CStr, v: bool) {
    units_lua::set_bool(l, key, v);
}
fn int(v: i32) -> Scalar<'static> {
    Scalar::Int(v as i64)
}
fn text(v: &CStr) -> Scalar<'_> {
    Scalar::Str(v.to_bytes())
}
fn opt_bool(l: LuaCtx<'_>, table: i32, key: &CStr, default: bool) -> bool {
    units_lua::opt_bool(l, table, key, default)
}
fn opt_int(l: LuaCtx<'_>, table: i32, key: &CStr, out: &mut i32) -> bool {
    units_lua::opt_int(l, table, key, out)
}
fn is_int(l: LuaCtx<'_>, i: i32) -> bool {
    l.is_integer(i)
}
fn int_at(l: LuaCtx<'_>, i: i32) -> i32 {
    l.to_integer(i) as i32
}
fn scan_cost(tested: i64, found: usize) -> i64 {
    COST_CALL + tested * COST_SCAN + found as i64 * COST_ID
}

/// Keep the vector out of Lua calls (which can longjmp) and borrow the
/// state once per batch of plain ids, never while writing to Lua.
fn push_sorted(l: LuaCtx<'_>, s: StateRef, cost: i64, limit: i32) {
    l.charge(cost);
    let n = s.with_mut(|st| st.sort_results(limit));
    l.create_table(n as i32, 0);
    let mut ids = [0; 64];
    for start in (0..n).step_by(ids.len()) {
        let count = ids.len().min(n - start);
        s.with(|st| st.copy_result_ids(start, &mut ids[..count]));
        for (k, &id) in ids[..count].iter().enumerate() {
            l.push_integer(id as i64);
            l.raw_seti(-2, (start + k + 1) as i64);
        }
    }
}

fn read_filter<'a>(l: LuaCtx<'a>, s: StateRef, table: i32) -> EeAiUnitsFilter<'a> {
    let mut f = EeAiUnitsFilter::default();
    units_lua::read_filter(l, table, &mut f, |name| class_by_name(l, s, name));
    f
}

/// `EECPUnitsTypeMatch`
fn type_match(f: &EeAiUnitsFilter<'_>, t: i32) -> bool {
    if f.kind_type == -1 {
        return true;
    }
    if f.kind_type != -3 {
        return t == f.kind_type;
    }
    f.types[..f.type_count.clamp(0, 16) as usize].contains(&t)
}

/// `EECPUnitsPasses` -> the sort key (the squared distance with near, else 0)
fn passes(
    u: &UnitView<'_>,
    f: &EeAiUnitsFilter<'_>,
    class: Option<ClassView<'_>>,
    on_map: impl FnOnce() -> bool,
) -> Option<i64> {
    let t = class.map_or(-1, |c| c.unit_type().raw() as i32);
    if !type_match(f, t) {
        return None;
    }
    if let Some(cat) = f.category {
        if cat != class.map_or(c"soldier", |c| category_class(&c, u.resource_amount() > 0)) {
            return None;
        }
    }
    let d = if f.has_near {
        let (x, y) = u.tile_xy();
        let d = d2(x as i32, y as i32, f.x, f.y);
        if d > f.r.wrapping_mul(f.r) || !on_map() {
            return None;
        }
        d as i64
    } else {
        0
    };
    (f.armed < 0 || i32::from(armed(u)) == f.armed).then_some(d)
}

// Preserve the original uncharged Open when a binding has no player.
macro_rules! actor {
    ($l:expr, $input:ident, $me:ident) => {
        let Some($me) = $input.actor($l) else {
            StateRef::of($l, $input.player);
            $l.push_nil();
            return 1;
        };
    };
}

/// `ai.me()`
fn lua_me(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    l.push_integer(input.actor(l).map_or(0, |me| i64::from(me.id())));
    1
}

/// `ai.time()`
fn lua_time(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    l.push_integer(input.time(l) as i64);
    1
}

/// `ai.players()`
fn lua_players(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let me = g.me;
    let s = StateRef::charged(l, input.player, COST_CALL + 16 * COST_RECORD / 10);
    l.new_table();
    let mut n: i64 = 0;
    use crate::app::teams_ffi::Allies;
    let (players, present, allies, alive, teams) = s.read(|world, _| {
        let players = input.players_in(world);
        let present = players.map(|p| p.is_some());
        let allies =
            players.map(|p| p.filter(|p| !p.observer()).map(|p| Allies::read(&world.teams, p.id(), &present, 0)));
        let alive = players.map(|p| p.is_some_and(|p| p.first_unit_in(world).is_some()));
        let teams = allies.iter().flatten().any(|page| page.more).then(|| world.teams.clone());
        let seat = g.read_in(world).expect("registered player");
        let players = players.map(|p| {
            p.map(|other| {
                (
                    other.id() as i32,
                    other.key() == me.key(),
                    me.allied(&other),
                    other.enemy(me.id() as usize) != 0,
                    seat.human_controller(&other),
                    l.copy_bytes(other.player().names.name.bytes()),
                    other.color(),
                )
            })
        });
        (players, present, allies, alive, teams)
    });
    // Overflow pages belong to this call only. A later diplomacy order can
    // change the roster before the same Lua turn queries players again.
    let extended = teams.is_some();
    crate::ai::lua_host::stage_player_teams(l, teams);
    for ((player, list), alive) in players.into_iter().zip(allies).zip(alive) {
        let (Some(other), Some(mut page)) = (player, list) else { continue };
        let (oid, mine, ally, hostile, human, name, color) = other;
        l.new_table();
        set_int(l, c"id", oid);
        set_bool(l, c"me", mine);
        set_bool(l, c"ally", !mine && ally);
        set_bool(l, c"enemy", !ally);
        set_bool(l, c"hostile", !mine && hostile);
        l.new_table();
        let mut na = 0;
        loop {
            for slot in page.slots.into_iter().take_while(|&id| id != 0) {
                l.push_integer(i64::from(slot));
                na += 1;
                l.raw_seti(-2, na);
            }
            if !page.more {
                break;
            }
            page = crate::ai::lua_host::player_allies(l, oid as u32, &present, na as usize);
        }
        l.set_field(-2, c"allies");
        set_bool(l, c"alive", alive);
        set_bool(l, c"human", human);
        // the displayed name (the persona's, the human's, the engine's; "" when none): what a line's {them} fills with
        l.push_bytes(if name.contains(&0) { b"" } else { name });
        l.set_field(-2, c"name");
        // the player's colour as the UI draws it (0..255; personas.lua keeps them distinct)
        set_int(l, c"color_r", (color[0] * 255.0 + 0.5) as i32);
        set_int(l, c"color_g", (color[1] * 255.0 + 0.5) as i32);
        set_int(l, c"color_b", (color[2] * 255.0 + 0.5) as i32);
        n += 1;
        l.raw_seti(-2, n);
    }
    if extended {
        crate::ai::lua_host::stage_player_teams(l, None);
    }
    1
}

/// `ai.map()`
fn lua_map(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::charged(l, input.player, COST_CALL);
    l.new_table();
    let (w, h) = s.read(|world, _| {
        if input.header.is_some() || !l.standalone() {
            return host_ops::map_size(world, input.map_in(world).is_some());
        }
        installed_extent(world)
    });
    set_int(l, c"width", w);
    set_int(l, c"height", h);
    1
}

/// `ai.units(filter)`
fn lua_units(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut tested: i64 = 0;
    let len = s.list(|world, st, sorted| {
        for u in me.units_in(world) {
            tested += 1;
            // The filter's type or category turns most units away, before their other records are read.
            let class = u.class_in(world);
            let Some(key) = passes(&u, &f, class, || u.tile_xy().0 != NO_TILE && u.tile_in(world).is_some()) else {
                continue;
            };
            if !(u.hit_points() > 0) || !u.valid() || projectile_class(class) {
                continue;
            }
            let Some(c) = u.complex_unit_in(world) else { continue };
            let activity = (f.idle >= 0 || f.action.is_some())
                .then(|| action(&c, contained(world, &c), c.class_in(world), || c.goal_in(world)));
            if f.idle >= 0 && (activity == Some(c"idle")) as c_int != f.idle {
                continue;
            }
            if f.built >= 0 && c.is_built() as c_int != f.built {
                continue;
            }
            if let Some(held) = f.held {
                if (held == c"lua") != st.held.contains(&(u.id() as i32)) {
                    continue;
                }
            }
            if let Some(act) = f.action {
                if Some(act) != activity {
                    continue;
                }
            }
            sorted.push(EeAiUnitsSortEntry { key, id: u.id() as i32 });
        }
        sorted.len()
    });
    push_sorted(l, s, scan_cost(tested, len), f.limit);
    1
}

/// `ai.seen(filter)`
fn lua_seen(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut tested: i64 = 0;
    let len = s.list(|world, _, sorted| {
        let players =
            input.view(world).map_or(crate::ids::PlayerId::MAX_SLOTS as u64, |view| view.num_players().min(64));
        let gaia = match input.view(world) {
            Some(view) => view.in_arena(world).player(0),
            None => installed_player(world, 0),
        }
        .map(|player| player.key());
        for p in 1..players {
            let Some(other) = installed_player(world, p as usize) else { continue };
            if other.key() == me.key() || (f.player >= 0 && p as i32 != f.player) {
                continue;
            }
            if f.enemy >= 0 && (!me.allied(&other)) as c_int != f.enemy {
                continue;
            }
            for u in other.units_in(world) {
                tested += 1;
                let class = u.class_in(world);
                let tile = || (u.tile_xy().0 != NO_TILE).then(|| u.tile_in(world)).flatten();
                let Some(key) = passes(&u, &f, class, || tile().is_some()) else { continue };
                if !(u.hit_points() > 0) || projectile_class(class) {
                    continue;
                }
                let Some(c) = u.complex_unit_in(world) else { continue };
                if contained(world, &c) {
                    continue;
                }
                let shared = u
                    .player_in(world)
                    .is_some_and(|owner| owner.key() == me.key() || (Some(owner.key()) != gaia && me.allied(&owner)));
                if !shared && !tile().is_some_and(|t| me.tile_seen(&t)) {
                    continue;
                }
                sorted.push(EeAiUnitsSortEntry { key, id: u.id() as i32 });
            }
        }
        sorted.len()
    });
    push_sorted(l, s, scan_cost(tested, len), f.limit);
    1
}

struct ResourceList<'a, 't> {
    state: UnitsStateId,
    game: &'a CommandSeat<'t>,
    filter: EeAiUnitsFilter<'a>,
    room: bool,
}

impl PlayerMutation for ResourceList<'_, '_> {
    type Output = (i64, usize);

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Self { state, game: g, filter: f, room } = self;
        let mut sorted =
            std::mem::take(&mut world.ai_units_states_mut().get_mut(state).expect("live UnitsState").sorted);
        sorted.clear();
        let mut tested = 0;
        if let Some(gaia) = g.gaia_in(world) {
            let counts = room
                .then(|| super::next_game::Assignments::collect(world, g.me.view(world).expect("registered player")));
            let mut scan = crate::ai::next_scan::Scan::new(&gaia);
            let gaia = Some(gaia.key());
            while let Some(u) = (&mut scan).select_in(world).and_then(|mut walk| walk.next()) {
                tested += 1;
                if !g.is_resource(&u, u.player_in(world), gaia)
                    || u.tile_xy().0 == NO_TILE
                    || !u.tile_in(world).is_some_and(|tile| g.tile_explored(&tile))
                    || (f.kind >= 0 && u.resource_type().stock_index() != f.kind)
                {
                    continue;
                }
                let Some(key) = passes(&u, &f, u.class_in(world), || true) else { continue };
                let (handle, id) = (u.key(), u.id() as i32);
                if counts.as_ref().is_some_and(|a| !a.has_room(world, g.me_handle, g.mining_limit(), handle)) {
                    continue;
                }
                sorted.push(EeAiUnitsSortEntry { key, id });
            }
        }
        let st = world.ai_units_states_mut().get_mut(state).expect("live UnitsState");
        st.sorted = sorted;
        st.used = true;
        (tested, st.sorted.len())
    }
}

/// A resource's assigned workers, and whether it has room for another.
fn resource_workers(world: &mut crate::World, g: &CommandSeat<'_>, resource: UnitHandle) -> (i32, bool) {
    let me = g.me.view(world).expect("registered player");
    let counts = super::next_game::Assignments::for_resource(world, me, resource);
    (counts.count(resource), counts.has_room(world, g.me_handle, g.mining_limit(), resource))
}

/// `ai.resources(filter)`
fn lua_resources(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let s = StateRef::of(l, input.player);
    let filter = read_filter(l, s, 1);
    let limit = filter.limit;
    let room = opt_bool(l, 1, c"has_room", false);
    let (tested, len) = s.command().submit(ResourceList { state: s.ctx, game: &g, filter, room });
    push_sorted(l, s, scan_cost(tested, len), limit);
    1
}

/// Scalar results may cross Lua calls. Goal callbacks resolve their unit
/// again because a callback may change the owning arena.
struct UnitReport {
    handle: UnitHandle,
    id: i32,
    tile: (i64, i64),
    gaia: Option<PlayerHandle>,
    hp: i32,
    stats: Option<[i32; 5]>,
    armed: bool,
    resource_kind: usize,
    amount: i32,
    player: i32,
    type_name: TypeName,
    category: &'static CStr,
    resource: bool,
    complex: Option<ComplexReport>,
}

struct ComplexReport {
    handle: UnitHandle,
    position: [i32; 2],
    power: Option<(i32, i32)>,
    built: bool,
    building: bool,
    pending: bool,
    action: &'static CStr,
    relation: Relation,
}

enum Relation {
    Own,
    Ally,
    Other,
}

impl<'t> CommandSeat<'t> {
    fn report_in(&self, world: &crate::World, state: &UnitsState, id: i32) -> Option<UnitReport> {
        let record = self.known_in(world, state, id)?;
        let u = &record.unit;
        let owner = u.player_in(world);
        let class = u.class_in(world)?;
        let resource = self.is_resource(u, owner, record.gaia);
        let stats = (!resource).then(|| u.stats()).flatten();
        let complex = u.complex_unit_in(world).map(|c| {
            let relation = match owner {
                Some(p) if p.key() == self.me.key() => Relation::Own,
                None if self.pending_in(world, u.id() as i32).is_some() => Relation::Own,
                Some(p) if Some(p.key()) != record.gaia && self.is_ally(&p) => Relation::Ally,
                _ => Relation::Other,
            };
            let class = c.class_in(world);
            let building = class.is_some_and(|k| is_building(&k));
            let pending = building && !c.is_built() && (u.tile_xy().0 == NO_TILE || u.tile_in(world).is_none());
            let action = action(&c, contained(world, &c), class, || c.goal_in(world));
            let at = c.location();
            let power = stats.as_ref().and_then(|st| {
                let maximum = st.power() as i32;
                (maximum > 0 && matches!(relation, Relation::Own)).then(|| (c.power() as i32, maximum))
            });
            ComplexReport {
                handle: c.key(),
                position: [centi(at[0]), centi(at[1])],
                power,
                built: c.is_built(),
                building,
                pending,
                action,
                relation,
            }
        });
        Some(UnitReport {
            player: owner.map_or(0, |p| p.id() as i32),
            type_name: TypeName::read(state, class.unit_type().raw() as i32),
            category: category_class(&class, u.resource_amount() > 0),
            resource,
            complex,
            handle: u.key(),
            id: u.id() as i32,
            tile: u.tile_xy(),
            gaia: record.gaia,
            hp: u.hit_points() as i32,
            stats: stats.map(|st| {
                [
                    st.max_hit_points() as i32,
                    um::lrintf(attack_of(&st)) as i32,
                    centi(st.range()),
                    centi(st.upgrade().fields.line_of_sight),
                    centi(st.upgrade().fields.max_velocity),
                ]
            }),
            armed: !resource && armed(u),
            resource_kind: if resource { u.resource_type().stock_index() as usize } else { 0 },
            amount: u.resource_amount() as i32,
        })
    }
}

macro_rules! unit_fields {
    ($($name:ident $key:literal),* $(,)?) => {
        /// A unit record's fields, in the order the script's table is filled.
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Field {
            $($name),*
        }
        impl Field {
            const ALL: &[(Field, &CStr)] = &[$((Field::$name, $key)),*];
        }
    };
}

unit_fields! {
    Id c"id", Type c"type", Category c"category", Player c"player", X c"x", Y c"y", Px c"px", Py c"py",
    Kind c"kind", Amount c"amount", Untapped c"untapped", Workers c"workers", HasRoom c"has_room",
    Hp c"hp", HpMax c"hp_max", Attack c"attack", Range c"range", Sight c"sight", Speed c"speed", Armed c"armed",
    Built c"built", Pending c"pending", Action c"action", Tx c"tx", Ty c"ty", Gathers c"gathers",
    Waiting c"waiting", Stalled c"stalled", Target c"target", Inside c"inside", Base c"base",
    CrossesForest c"crosses_forest", CrossesCliff c"crosses_cliff", Cargo c"cargo", Garrisoned c"garrisoned",
    Queue c"queue", Producing c"producing", Queued c"queued", Stance c"stance", Held c"held",
    Power c"power", PowerMax c"power_max", Attacker c"attacker",
}

/// A set of record fields.
#[derive(Clone, Copy, Default)]
struct Fields(u64);

impl Fields {
    const EVERY: Self = Self(u64::MAX);

    fn add(&mut self, field: Field) {
        self.0 |= 1 << field as u32;
    }
    fn has(self, field: Field) -> bool {
        self.0 & (1 << field as u32) != 0
    }
}

/// A unit's record before it goes to Lua: plain values, so an error raised by a push leaves nothing behind.
struct Record {
    values: [Option<Scalar<'static>>; Field::ALL.len()],
    type_name: Option<StackCStr>,
    /// the complex unit and the length of its build queue ([`Field::Queued`], when it is not empty)
    queue: (Option<UnitHandle>, usize),
}

impl Record {
    fn set(&mut self, field: Field, value: Scalar<'static>) {
        self.values[field as usize] = Some(value);
    }
    fn int(&mut self, field: Field, value: i32) {
        self.set(field, int(value));
    }
    fn flag(&mut self, field: Field, value: bool) {
        self.set(field, Scalar::Bool(value));
    }
    fn text(&mut self, field: Field, value: &'static CStr) {
        self.set(field, text(value));
    }

    fn scalar(&self, field: Field) -> Option<Scalar<'_>> {
        match field {
            Field::Type => self.type_name.as_ref().map(|name| text(name.as_cstr())),
            _ => self.values[field as usize],
        }
    }

    fn push_queue(&self, l: LuaCtx<'_>, s: StateRef) {
        let (handle, n) = self.queue;
        l.create_table(n as c_int, 0);
        for k in 0..n {
            l.push_integer(
                s.read(|w, _| UnitView::from_world_handle(w, handle)?.build_queue_technology(k))
                    .map_or(0, |id| id.raw().into()),
            );
            l.raw_seti(-2, k as i64 + 1);
        }
    }

    /// The record as a table.
    fn push(&self, l: LuaCtx<'_>, s: StateRef) {
        let set = |fields: &[(Field, &'static CStr)]| {
            let mut present = [(c"", Scalar::Bool(false)); Field::ALL.len()];
            let mut n = 0;
            for &(field, key) in fields {
                if let Some(value) = self.scalar(field) {
                    present[n] = (key, value);
                    n += 1;
                }
            }
            l.set_fields(&present[..n]);
        };
        let (before, after) = Field::ALL.split_at(Field::Queued as usize);
        l.create_table(0, 24);
        set(before);
        if self.queue.1 > 0 {
            self.push_queue(l, s);
            l.set_field(-2, c"queued");
        }
        set(after);
    }

    /// One field's value (nil: not in the record).
    fn push_field(&self, l: LuaCtx<'_>, s: StateRef, field: Field) {
        if field == Field::Queued && self.queue.1 > 0 {
            return self.push_queue(l, s);
        }
        match self.scalar(field) {
            None => l.push_nil(),
            Some(Scalar::Bool(b)) => l.push_boolean(b),
            Some(Scalar::Int(n)) => l.push_integer(n),
            Some(Scalar::Str(t)) => l.push_bytes(t),
        }
    }
}

/// `EECPUnitsPushRecord`: one unit's record (the fields by what the player may know: AI_LUA_UNITS §2.3). The
/// fields that cost a search are left out when they are not `wanted`. The goal is asked for its place all the same:
/// it may run its own logic.
fn record(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, report: UnitReport, wanted: Fields) -> Record {
    let mut r = Record { values: [None; Field::ALL.len()], type_name: None, queue: (None, 0) };
    r.int(Field::Id, report.id);
    if wanted.has(Field::Type) {
        r.type_name = Some(report.type_name.resolve(l, s));
    }
    r.text(Field::Category, report.category);
    r.int(Field::Player, report.player);
    let (x, y) = report.tile;
    r.int(Field::X, x as i32);
    r.int(Field::Y, y as i32);
    if let Some(c) = &report.complex {
        let at = c.position;
        r.int(Field::Px, at[0]);
        r.int(Field::Py, at[1]);
    }
    if report.resource {
        r.text(Field::Kind, RESOURCE_KINDS[report.resource_kind]);
        r.int(Field::Amount, report.amount);
        // a resource's hit points stand at 1 until it is first gathered from
        r.flag(Field::Untapped, report.hp > 0);
        if wanted.has(Field::Workers) || wanted.has(Field::HasRoom) {
            let (workers, room) = s.command().execute(|world| resource_workers(world, g, report.handle));
            r.int(Field::Workers, workers);
            r.flag(Field::HasRoom, room);
        }
        return r;
    }
    r.int(Field::Hp, report.hp);
    if let Some([hp, attack, range, sight, speed]) = report.stats {
        r.int(Field::HpMax, hp);
        r.int(Field::Attack, attack);
        r.int(Field::Range, range);
        r.int(Field::Sight, sight);
        r.int(Field::Speed, speed);
    }
    r.flag(Field::Armed, report.armed);
    let Some(ComplexReport { handle, position: _, power, built, building, pending, action: mut act, relation }) =
        report.complex
    else {
        return r;
    };
    r.flag(Field::Built, built);
    if pending {
        r.flag(Field::Pending, true); // a foundation the builders have not reached (ai.build's id)
    }
    let own = matches!(relation, Relation::Own);
    if matches!(relation, Relation::Other) {
        // what a human sees of another player's unit: moving, attacking or standing
        if act != c"move" && act != c"attack" && act != c"idle" {
            act = c"busy";
        }
        r.text(Field::Action, act);
        return r;
    }
    r.text(Field::Action, act);
    let mut f = EeAiUnitsFacts::default();
    let attacker = s
        .command()
        .execute(|sim_world| host_ops::facts(s, g, report.gaia, own.then_some(report.id), handle, &mut f, sim_world));
    if f.has_goal {
        r.int(Field::Tx, f.tx);
        r.int(Field::Ty, f.ty);
        if f.gathers >= 0 {
            r.text(Field::Gathers, RESOURCE_KINDS[f.gathers as usize]);
        }
        if f.waiting {
            r.flag(Field::Waiting, true);
        }
        if f.stalled {
            r.flag(Field::Stalled, true);
        }
        if f.target != 0 {
            r.int(Field::Target, f.target);
        }
    }
    if let Some(container) = f.inside {
        r.int(Field::Inside, container);
    }
    if own && f.home_base != 0 {
        r.int(Field::Base, f.home_base);
    }
    if f.moves {
        if f.crosses_forest {
            r.flag(Field::CrossesForest, true);
        }
        if f.crosses_cliff {
            r.flag(Field::CrossesCliff, true);
        }
    }
    let Some((cargo, research, n)) = s.read(|world, _| {
        let c = UnitView::from_world_handle(world, handle)?;
        Some((c.cargo_len() as i32, c.current_research(), c.build_queue_len()))
    }) else {
        return r;
    };
    r.int(Field::Cargo, cargo);
    r.int(Field::Garrisoned, f.garrisoned);
    if building {
        r.int(Field::Queue, n as i32 + i32::from(research.is_some()));
        if let Some(research) = research {
            r.int(Field::Producing, research.raw());
        }
        r.queue = (Some(handle), n);
    }
    r.int(Field::Stance, f.stance);
    if own {
        r.text(Field::Held, if f.held { c"lua" } else { c"engine" });
        if let Some((current, maximum)) = power {
            r.int(Field::Power, current);
            r.int(Field::PowerMax, maximum);
        }
        if let Some(attacker) = attacker {
            r.int(Field::Attacker, attacker);
        }
    }
    r
}

/// `ai.unit(id)`
fn lua_unit(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_RECORD);
    let Some(g) = input.command_seat(l) else {
        l.push_nil();
        return 1;
    };
    if !is_int(l, 1) {
        l.push_nil();
        return 1;
    }
    let id = int_at(l, 1);
    match s.read(|world, state| g.report_in(world, state, id)) {
        None => l.push_nil(),
        Some(u) => record(l, &g, s, u, Fields::EVERY).push(l, s),
    }
    1
}

/// The record's field a script names at `index`.
fn field_at(l: LuaCtx<'_>, index: i32) -> Option<Field> {
    if l.type_of(index) != LUA_TSTRING {
        return None;
    }
    let name = l.to_bytes(index)?;
    Field::ALL.iter().find(|(_, key)| key.to_bytes() == name).map(|&(field, _)| field)
}

/// `ai.get(ids, fields)` -> {field = {values...}}; a unit not known: nil in each
fn lua_get(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let (s, n) = StateRef::with_ids(l, input.player);
    let fields = if l.type_of(2) == LUA_TTABLE { l.raw_len(2) as i32 } else { 0 };
    l.charge(COST_CALL + n as i64 * (fields as i64 * COST_FIELD + COST_ID));
    l.new_table(); // the result
    let result = l.get_top();
    for f in 1..=fields {
        l.raw_geti(2, f as i64);
        l.new_table();
        l.set_table(result);
    }
    // the fields' columns stay on the stack, for as many fields as a record has
    let mut names = [None; Field::ALL.len()];
    let mut wanted = Fields::default();
    let known = (fields as usize).min(names.len());
    l.check_stack_msg(known as i32, c"the fields");
    for (f, name) in names[..known].iter_mut().enumerate() {
        l.raw_geti(2, f as i64 + 1);
        *name = field_at(l, -1);
        l.get_table(result);
    }
    for f in 1..=fields {
        l.raw_geti(2, f as i64);
        if let Some(field) = field_at(l, -1) {
            wanted.add(field);
        }
        l.pop(1);
    }
    for k in 0..n {
        let Some(u) = s.read(|world, st| g.report_in(world, st, st.ids[k])) else { continue };
        let record = record(l, &g, s, u, wanted);
        let put = |field: Option<Field>, column: i32| {
            match field {
                Some(field) => record.push_field(l, s, field),
                None => l.push_nil(),
            }
            l.raw_seti(column, k as i64 + 1);
        };
        for (f, &field) in names[..known].iter().enumerate() {
            put(field, result + 1 + f as i32);
        }
        for f in known as i32 + 1..=fields {
            l.raw_geti(2, f as i64);
            let field = field_at(l, -1);
            l.get_table(result);
            put(field, l.get_top());
            l.pop(1);
        }
    }
    l.set_top(result);
    1
}

/// `ai.memory(filter)`: the enemy memory
fn lua_memory(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut since: i32 = 0;
    opt_int(l, 1, c"since", &mut since);
    let mut buildings: c_int = -1;
    if l.type_of(1) == LUA_TTABLE {
        l.get_field(1, c"buildings");
        if !l.is_nil(-1) {
            buildings = (l.to_boolean(-1)) as c_int;
        }
        l.pop(1);
    }
    let (n, mem_len) = s.scan(|world, st| {
        st.sorted.clear();
        // A contact can be hidden or dead. Use the saved type and the
        // observer's ai.class data, never a live lookup behind the fog.
        let observer = if f.armed >= 0 { me.view(world) } else { None };
        for (&id, r) in &st.memory {
            if (f.player >= 0 && r.player != f.player)
                || !type_match(&f, r.unit_type)
                || r.seen < since
                || (buildings >= 0 && r.building != buildings as i32)
            {
                continue;
            }
            if f.armed >= 0 {
                let stats = observer
                    .as_ref()
                    .and_then(|p| p.player().objects.upgrades.get(r.unit_type as usize))
                    .and_then(|&upgrade| StatsView::from_world_handle(world, upgrade));
                if stats.is_none_or(|st| i32::from(attack_of(&st) != 0.0) != f.armed) {
                    continue;
                }
            }
            if let Some(cat) = f.category {
                let class = class_at(world, r.unit_type);
                match class {
                    Some(c) if cat == category_class(&c, false) => {}
                    _ => continue,
                }
            }
            let mut key: i64 = 0;
            if f.has_near {
                let d = d2(r.x, r.y, f.x, f.y);
                if d > f.r.wrapping_mul(f.r) {
                    continue;
                }
                key = d as i64;
            }
            st.sorted.push(EeAiUnitsSortEntry { key, id });
        }
        st.sorted.sort();
        let mut n = st.sorted.len() as i32;
        if f.limit >= 0 && n > f.limit {
            n = f.limit;
        }
        st.used = true;
        (n, st.memory.len() as i64)
    });
    l.charge(COST_CALL + mem_len * COST_SCAN + n as i64 * COST_RECORD / 3);
    l.create_table(n as c_int, 0);
    for k in 0..n as usize {
        let (id, r, name) = s.with(|st| {
            let id = st.sorted[k].id;
            let record = st.memory.get(&id).copied().unwrap_or_default();
            (id, record, TypeName::read(st, record.unit_type))
        });
        l.create_table(0, 8);
        set_int(l, c"id", id);
        set_int(l, c"player", r.player);
        set_str(l, c"type", name.resolve(l, s).as_cstr());
        set_int(l, c"x", r.x);
        set_int(l, c"y", r.y);
        set_int(l, c"hp", r.hp);
        set_int(l, c"seen", r.seen);
        set_bool(l, c"building", r.building != 0);
        l.raw_seti(-2, k as i64 + 1);
    }
    1
}

/// `ai.tile(x, y)`
fn lua_tile(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    tile_info(l, input, false)
}

/// Test fixtures need the exact terrain at the other town before either army appears.
/// Like test_town, return nil outside a simulator session with test spawning enabled.
fn lua_test_tile(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    tile_info(l, input, true)
}

fn tile_info(l: LuaCtx<'_>, input: BindingWorld<'_>, test: bool) -> i32 {
    actor!(l, input, me);
    let s = StateRef::charged(l, input.player, COST_TILE);
    if (test && !me.test_spawn) || !is_int(l, 1) || !is_int(l, 2) {
        l.push_nil();
        return 1;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    // The tile and its path regions must describe the same grid. Release
    // it before allocating the Lua table, even on an unexplored tile.
    let snapshot = s.read(|world, _| {
        let map = match input.view(world) {
            Some(view) => view.in_arena(world).map()?,
            None => crate::world::MapView::from_world(world)?,
        };
        let tile = map.tile(i64::from(x), i64::from(y))?;
        let explored = test || tile.visibility(me.id() as usize) > 0 || me.sees_all();
        let details = explored.then(|| {
            let regions =
                Areas::in_world(world).map_or([0, 0], |a| [false, true].map(|sea| i32::from(a.region(x, y, sea))));
            (regions, tile.terrain_type().raw())
        });
        Some((me.tile_seen(&tile), details))
    });
    let Some((visible, details)) = snapshot else {
        l.push_nil();
        return 1;
    };
    l.create_table(0, 6);
    set_bool(l, c"explored", details.is_some());
    set_bool(l, c"visible", visible);
    if let Some(([land, sea], terrain)) = details {
        set_int(l, c"continent", land);
        set_int(l, c"sea", sea);
        set_int(l, c"terrain", terrain);
    }
    1
}

/// `ai.events()`: the events since the last call
fn lua_events(l: LuaCtx<'_>) -> i32 {
    let me_handle = me_of(l);
    let mut events = [UnitsEvent::default(); MAX_EVENTS];
    let (s, n) = StateRef::enter(l, me_handle, BindingInput::Events(&mut events));
    l.charge(COST_CALL + n as i64 * COST_ID * 3);
    l.create_table(n as c_int, 0);
    for (k, e) in events[..n].iter().enumerate() {
        l.create_table(0, 6);
        set_str(l, c"kind", EVENT_NAMES[e.kind.clamp(0, 10) as usize]);
        set_int(l, c"unit", e.unit);
        set_int(l, c"time", e.time);
        match e.kind {
            EV_ATTACKED => {
                if e.other != 0 {
                    set_int(l, c"attacker", e.other);
                }
                set_int(l, c"player", e.unit_type);
                set_int(l, c"damage", e.amount);
            }
            EV_DIED | EV_CONVERTED => {
                if e.other != 0 {
                    set_int(l, c"killer", e.other);
                }
                if e.unit_type >= 0 {
                    set_type_str(l, s, c"type", e.unit_type);
                }
            }
            EV_ATTACK_PLAYER | EV_DEFEND_PLAYER => set_int(l, c"player", e.other),
            EV_FLARE => {
                set_int(l, c"player", e.other);
                set_int(l, c"x", e.unit_type);
                set_int(l, c"y", e.amount);
            }
            EV_SWAPPED => {
                set_int(l, c"new", e.other);
                set_type_str(l, s, c"type", e.unit_type);
            }
            _ => {
                if e.unit_type >= 0 {
                    set_type_str(l, s, c"type", e.unit_type);
                }
            }
        }
        l.raw_seti(-2, k as i64 + 1);
    }
    let dropped = s.with_mut(|st| {
        st.events.clear();
        st.attacked_at.clear();
        std::mem::replace(&mut st.dropped, 0)
    });
    if dropped > 0 {
        trace(
            s.read(|w, _| super::trace_line::TraceSample::capture(w, me_handle)),
            c"next.events",
            &format!("dropped={dropped} (at most {MAX_EVENTS} between deliveries)"),
        );
    }
    1
}

/// `ai.reach(x1, y1, x2, y2)`: both tiles on one land mass (a tile on none takes its nearest within 3)
fn lua_reach(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::charged(l, me_of(l), COST_TILE * 2);
    for i in 1..=4 {
        if !is_int(l, i) {
            l.push_boolean(false);
            return 1;
        }
    }
    let args = [1, 2, 3, 4].map(|i| int_at(l, i));
    let ok = s.read(|world, _| Areas::in_world(world).is_some_and(|a| a.connected(args, false).is_some()));
    l.push_boolean(ok);
    1
}

/// `ai.strength(ids)`: hit points x attack of the units the player may know of
fn lua_strength(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let (s, n) = StateRef::with_ids(l, input.player);
    l.charge(COST_CALL + n as i64 * COST_FIELD);
    let sum: i64 = s.read(|world, st| {
        st.ids[..n].iter().filter_map(|&id| g.known_in(world, st, id)).map(|u| i64::from(strength(&u.unit))).sum()
    });
    l.push_integer(sum as i64);
    1
}

fn hold(l: LuaCtx<'_>, input: BindingWorld<'_>, take_it: bool) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let _work = !take_it && opt_bool(l, 2, c"gather", false);
    let (s, n_ids) = StateRef::with_ids(l, input.player);
    l.charge(COST_CALL + n_ids as i64 * COST_ID);
    let n = s.update_held(n_ids, take_it, |world, state, k| g.own_in(world, state, state.ids[k])?.unit_id());
    l.push_integer(n as i64);
    1
}

/// `ai.take(ids)`
fn lua_take(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    hold(l, input, true)
}

/// `ai.release(ids)`
fn lua_release(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    hold(l, input, false)
}

/// `ai.reflex{naval_flee, danger, militia, held, memory_ms}`
fn lua_reflex(l: LuaCtx<'_>) -> i32 {
    let mut defaults = [false; 4];
    let (s, _) = StateRef::enter(l, me_of(l), BindingInput::Reflex(&mut defaults));
    l.charge(COST_CALL);
    let [nf, dg, ml, hd] = defaults;
    let nf = opt_bool(l, 1, c"naval_flee", nf);
    let dg = opt_bool(l, 1, c"danger", dg);
    let ml = opt_bool(l, 1, c"militia", ml);
    let hd = opt_bool(l, 1, c"held", hd);
    let mut ms: i32 = 0;
    let set_ms = opt_int(l, 1, c"memory_ms", &mut ms) && (0..=3_600_000).contains(&ms);
    s.with_mut(|st| {
        st.reflex_naval_flee = nf;
        st.reflex_danger = dg;
        st.reflex_militia = ml;
        st.reflex_held = hd;
        if set_ms {
            st.memory_ms = ms;
        }
    });
    0
}

/// `ai.config{memory_ms}` -> memory_ms (30 s to 30 minutes)
fn lua_config(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::charged(l, me_of(l), COST_CALL);
    let mut v: i32 = 0;
    let has = opt_int(l, 1, c"memory_ms", &mut v);
    let cur = s.with_mut(|st| {
        if has {
            st.memory_ms = v.clamp(30000, 1_800_000);
        }
        st.memory_ms as i64
    });
    l.push_integer(cur);
    1
}

/// The layer an optional string argument names (None: unknown)
fn layer_arg(l: LuaCtx<'_>, index: i32) -> Option<Layer> {
    match units_lua::layer_arg(l, index) {
        0 => Some(Layer::Threat),
        1 => Some(Layer::Lost),
        2 => Some(Layer::Influence),
        _ => None,
    }
}

/// `ai.danger(x, y[, layer])`
fn lua_danger(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::charged(l, me_of(l), COST_TILE);
    let layer = layer_arg(l, 3);
    match layer {
        Some(layer) if is_int(l, 1) && is_int(l, 2) => {
            let (x, y) = (int_at(l, 1), int_at(l, 2));
            l.push_integer(s.with(|st| st.layer_at(layer, x, y) as i64))
        }
        _ => l.push_integer(0),
    }
    1
}

/// `ai.danger_box(x1, y1, x2, y2[, layer])` -> the highest and the summed value of the cells over the box
fn lua_danger_box(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::of(l, me_of(l));
    let result = layer_arg(l, 5).and_then(|layer| {
        if !(1..=4).all(|i| is_int(l, i)) {
            return None;
        }
        let bounds = [1, 2, 3, 4].map(|i| int_at(l, i));
        s.with_mut(|st| st.scan_danger(layer, bounds))
    });
    let Some((max, sum, cells)) = result else {
        l.push_integer(0);
        l.push_integer(0);
        return 2;
    };
    l.charge(COST_CALL + cells as i64 * COST_SCAN);
    l.push_integer(max as i64);
    l.push_integer(sum as i64);
    2
}

/// `ai.mark(x, y, r, value, ms)`: the script's own danger (at most 64)
fn lua_mark(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::charged(l, input.player, COST_CALL);
    for i in 1..=5 {
        if !is_int(l, i) {
            l.push_boolean(false);
            return 1;
        }
    }
    let (r, ms) = (l.to_integer(3), l.to_integer(5));
    if !(0..=40).contains(&r) || ms <= 0 || ms > 3_600_000 {
        l.push_boolean(false);
        return 1;
    }
    let (x, y, value) = (int_at(l, 1), int_at(l, 2), int_at(l, 4).clamp(0, 30000));
    let now = input.time(l);
    let accepted = s.with_mut(|st| {
        if st.marks.len() >= 64 {
            return false;
        }
        st.mark(DangerMark { x, y, r: r as i32, value, until: now + ms as i32 });
        true
    });
    l.push_boolean(accepted);
    1
}

/// `EECPUnitsRouteArgs`: the tiles at 1-4 and the options at `opts` -> (x1, y1, x2, y2, avoid, avoid_lost, sea)
fn route_args(l: LuaCtx<'_>, opts: i32, g: &CommandSeat<'_>, s: StateRef) -> Option<[i32; 7]> {
    for i in 1..=4 {
        if !is_int(l, i) {
            return None;
        }
    }
    let (x1, y1, x2, y2) = (int_at(l, 1), int_at(l, 2), int_at(l, 3), int_at(l, 4));
    let mut avoid: i32 = 4;
    let mut avoid_lost: i32 = 0;
    opt_int(l, opts, c"avoid", &mut avoid);
    opt_int(l, opts, c"avoid_lost", &mut avoid_lost);
    let avoid = avoid.clamp(0, 100);
    let avoid_lost = avoid_lost.clamp(0, 100);
    let sea = opt_bool(l, opts, c"sea", false);
    s.scan(|world, st| {
        let published = g.t.view_in(world);
        let map = match published {
            Some(view) => view.in_arena(world).map()?,
            None => crate::world::MapView::from_world(world)?,
        };
        let ok = |x: i32, y: i32| x >= 0 && y >= 0 && map.tile(i64::from(x), i64::from(y)).is_some();
        if !ok(x1, y1) || !ok(x2, y2) {
            return None;
        }
        if st.danger_w <= 0 {
            let (size, players) = match published {
                Some(view) => (host_ops::map_size(world, true), view.num_players()),
                None => (installed_danger_size(world), crate::ids::PlayerId::MAX_SLOTS as u64),
            };
            danger_build(
                world,
                players,
                &g.me.view(world).expect("registered player"),
                st,
                size,
                g.game_time_in(world) as i32,
            );
        }
        // Mark only valid requests, before the first Lua charge can raise.
        st.used = true;
        Some([x1, y1, x2, y2, avoid, avoid_lost, sea as i32])
    })
}

fn route(s: StateRef, a: &[i32; 7], avoid: i32, avoid_lost: i32) -> (Option<i32>, i32) {
    s.scan(|world, st| {
        let Some(areas) = Areas::in_world(world) else { return (None, 0) };
        let sea = a[6] != 0;
        let Some(area) = areas.connected([a[0], a[1], a[2], a[3]], sea) else { return (None, 0) };
        let (found, expanded) =
            st.cell_route(a[0], a[1], a[2], a[3], avoid, avoid_lost, |cx, cy| areas.cell_open(cx, cy, sea, area));
        (found.then(|| st.g[*st.ids.last().expect("successful route") as usize]), expanded)
    })
}

/// `ai.route(x1, y1, x2, y2, {avoid, avoid_lost, sea})` -> waypoints and the cost; nil: no way
fn lua_route(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(a) = route_args(l, 5, &g, s) else { return 0 };
    l.charge(5000);
    let (cost, expanded) = route(s, &a, a[4], a[5]);
    l.charge(expanded as i64 * 10);
    let Some(cost) = cost else { return 0 };
    // A failed expansion charge leaves the old selection intact. Only
    // plain stack values cross the Lua allocations that publish the route.
    let (w, cells, n) = s.with_mut(UnitsState::route_corners);
    l.create_table(n as c_int + 1, 0);
    let corners = cells[..n]
        .iter()
        .map(|cell| ((cell % w) * DANGER_CELL + DANGER_CELL / 2, (cell / w) * DANGER_CELL + DANGER_CELL / 2));
    for (k, (x, y)) in corners.chain([(a[2], a[3])]).enumerate() {
        l.create_table(2, 0);
        l.push_integer(x as i64);
        l.raw_seti(-2, 1);
        l.push_integer(y as i64);
        l.raw_seti(-2, 2);
        l.raw_seti(-2, k as i64 + 1);
    }
    l.push_integer(i64::from(cost));
    2
}

/// `ai.path_len(x1, y1, x2, y2, {sea})` -> the way's length in tiles over the cells (no danger), nil: none
fn lua_path_len(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(a) = route_args(l, 5, &g, s) else { return 0 };
    l.charge(2000);
    let (cost, expanded) = route(s, &a, 0, 0);
    l.charge(expanded as i64 * 10);
    let Some(cost) = cost else { return 0 };
    let len = cost * DANGER_CELL / 10;
    let dx = (a[0] - a[2]).abs();
    let dy = (a[1] - a[3]).abs();
    let straight = dx.max(dy);
    l.push_integer((if len < straight { straight } else { len }) as i64);
    1
}

/// `ai.gatherers()` -> {[resource id] = n}: the own living citizens and boats whose gather goal is that resource
fn lua_gatherers(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let (tested, len) = s.scan(|world, st| {
        let mut counts: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
        let mut tested: i64 = 0;
        for u in me.units_in(world) {
            tested += 1;
            let Some(c) = u.complex_unit_in(world) else { continue };
            let k = c.class_in(world).map(|class| class.category());
            if u.hit_points() <= 0
                || !matches!(
                    k,
                    Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
                )
            {
                continue;
            }
            if c.goal_in(world).is_none_or(|(kind, _)| kind != Some(EEUnitGoalKind::kGoalGather)) {
                continue;
            }
            let target = crate::units::gather::resource_of_in(world, c.goal_id());
            let id = UnitView::from_world_handle(world, target)
                .filter(|unit| unit.valid())
                .map_or(0, |unit| unit.id() as i32);
            if id != 0 {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
        st.sorted.clear();
        st.sorted.extend(counts.into_iter().map(|(id, n)| EeAiUnitsSortEntry { key: i64::from(n), id }));
        st.used = true;
        (tested, st.sorted.len())
    });
    l.charge(scan_cost(tested, len));
    l.create_table(0, len as c_int);
    for k in 0..len {
        let e = s.with(|st| st.sorted[k]);
        l.push_integer(e.key as i64);
        l.raw_seti(-2, e.id as i64);
    }
    1
}

// ---------------------------------------------------------------------------------------------------------------
// The commands: a human's messages run on the computer player's selection (AI_LUA_UNITS §3)

fn is_transport(class: &ClassView<'_>) -> bool {
    matches!(
        class.category(),
        EEUnitCategory::kUnitCategoryLandTransport
            | EEUnitCategory::kUnitCategoryHelicopterTransport
            | EEUnitCategory::kUnitCategoryNavalTransport
            | EEUnitCategory::kUnitCategorySpaceTransport
            | EEUnitCategory::kUnitCategoryFortress
    )
}

// the refusal reasons (`CmdReason`; units_lua.rs REASON_NAMES)
const OK: i32 = 0;
const BAD_ARGUMENT: i32 = 1;
const NOT_OWN: i32 = 2;
const NOT_SEEN: i32 = 3;
const UNEXPLORED: i32 = 4;
const CANNOT_PLACE: i32 = 5;
const CANNOT_AFFORD: i32 = 6;
const CANNOT_DO: i32 = 7;
const LIMIT: i32 = 8;
const REASON_TEXT: [&str; 11] = [
    "none",
    "bad_argument",
    "not_own",
    "not_seen",
    "unexplored",
    "cannot_place",
    "cannot_afford",
    "cannot_do",
    "limit",
    "full",
    "not_in_epoch",
];
const COST_COMMAND: i64 = 300;
const COST_ORDERED: i64 = 100;
const FAMILY_ICBM: u64 = 0x37;

fn result(l: LuaCtx<'_>, reason: i32, count: i32, id: i32) -> i32 {
    units_lua::push_result(l, reason, (count, id))
}

fn stats_velocity(c: &UnitView<'_>) -> Option<f32> {
    c.stats().map(|s| s.upgrade().fields.max_velocity)
}

#[derive(Clone, Copy)]
enum Test {
    Any,
    Pack(bool),
    Explore,
    Mobile,
    CanAttack,
    AttackGround,
    Citizen,
    Building,
    Gate,
}

fn passes_test(world: &crate::World, c: &UnitView<'_>, class: Option<ClassView<'_>>, t: Test) -> bool {
    let mobile = || !class.is_some_and(|k| is_building(&k)) && stats_velocity(c).is_some_and(|v| v > 0.0);
    match t {
        Test::Any | Test::Pack(_) => true,
        Test::Mobile | Test::Explore => mobile(),
        Test::CanAttack | Test::AttackGround => {
            // A missile base can also attack while holding its ICBM.
            mobile()
                || armed(c)
                || (0..c.cargo_len()).any(|i| {
                    c.cargo_id(i)
                        .and_then(|id| UnitView::from_world_id(world, id))
                        .and_then(|cargo| cargo.class_in(world))
                        .is_some_and(|k| k.family() == FAMILY_ICBM)
                })
        }
        Test::Citizen => class.is_some_and(|k| {
            matches!(k.category(), EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        }),
        Test::Building => class.is_some_and(|k| is_building(&k)) && c.is_built(),
        Test::Gate => {
            use crate::units::kinds::{class_kinds_of, ClassKinds};
            class.is_some_and(|k| class_kinds_of(k.category()).is(ClassKinds::GATE))
        }
    }
}

/// Filter the live roster, reuse the selection buffer and reserve the
/// step's order budget together. A partial match still admits the order.
fn admit(g: &CommandSeat<'_>, s: StateRef, inside: bool, test: Test) -> Result<(), i32> {
    s.scan(|world, st| {
        st.ids2.clear();
        let mut reason = OK;
        for &id in &st.ids {
            let unit = g.own_in(world, st, id).map(|c| (c, c.class_in(world)));
            let Some((c, class)) = unit.filter(|(_, class)| !projectile_class(*class)) else {
                if reason == OK {
                    reason = NOT_OWN;
                }
                continue;
            };
            // Direct attacks validate visibility before the target registry.
            // Keep the existing diagnostic order for bucket-only actors.
            if (!matches!(test, Test::Gate | Test::CanAttack)
                && g.t.header().is_none()
                && world.unit_store.object_of(c.id() as u32) != Some(c.key()))
                || c.complex_fields().is_disabled
                || (!inside && (contained(world, &c) || c.tile_xy().0 == NO_TILE))
                || !passes_test(world, &c, class, test)
            {
                if reason == OK {
                    reason = CANNOT_DO;
                }
                continue;
            }
            let cid = c.id() as i32;
            if !st.ids2.contains(&cid) {
                st.ids2.push(cid);
            }
        }
        if st.ids2.is_empty() {
            return Err(if reason == OK { BAD_ARGUMENT } else { reason });
        }
        if !st.within_limits(st.ids2.len() as i32, g.game_time_in(world) as i32) {
            return Err(LIMIT);
        }
        if g.t.header().is_none() {
            match test {
                Test::Explore if world.path_manager.is_none() => return Err(CANNOT_DO),
                Test::Pack(on) if !installed_pack(world, g.me.key(), &st.ids2, on) => return Err(CANNOT_DO),
                _ => {}
            }
        }
        Ok(())
    })
}

/// `EECPUnitsTraceCmd`: the `next.cmd` line (the FNV-1a of the units' ids)
fn trace_cmd(g: &CommandSeat<'_>, s: StateRef, verb: &str, reason: i32, count: i32, a: i32, b: i32) {
    if !s.read(|w, _| g.me.view(w).is_some_and(|p| crate::ai::personality::trace_on(p.player().ai_session()))) {
        return;
    }
    let (hash, first, now, members) = s.read(|world, st| {
        let mut hash: u32 = 2166136261;
        for &id in &st.ids2 {
            hash = (hash ^ id as u32).wrapping_mul(16777619);
        }
        let now = if g.t.header().is_none() { world.saved_physics().game_time as u32 } else { 0 };
        // A receipt alone identifies only the first worker. Capture the
        // admitted group (which can be smaller than the Lua request).
        let group = reason == OK
            && count > 1
            && count as usize == st.ids2.len()
            && matches!(verb, "move" | "attack" | "stop" | "gather" | "build" | "repair" | "wall" | "garrison")
            && st.ids2.iter().any(|&id| {
                g.own_in(world, st, id)
                    .and_then(|u| u.class_in(world))
                    .is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryLandCitizen)
            });
        (hash, st.ids2.first().copied().unwrap_or(0), now, group.then(|| st.ids2.clone()))
    });
    let text = format!(
        "{verb} n={count} a={a} b={b} ids={:08x} first={} result={} reason={}",
        hash as u64 & 0xffff_ffff,
        first,
        if reason == OK { "ok" } else { "refused" },
        REASON_TEXT[reason as usize]
    );
    let sample = || {
        s.read(|w, _| {
            super::trace_line::TraceSample::from_player(
                w,
                g.t.view_in(w).map_or(now, |v| v.game_time() as u32),
                g.me.view(w),
            )
        })
    };
    if let Some(ids) = members {
        for list in super::trace_line::member_lists(&ids) {
            let part = format!("{verb} ids={hash:08x} units={list}");
            sample().write(Some("next"), b"next.members", part.as_bytes());
        }
    }
    sample().write(Some("next"), b"next.cmd", text.as_bytes());
}

/// `EECPUnitsRun`: the message run for the player on the units of `ids2` (the selection), which it takes
fn run(g: &CommandSeat<'_>, s: StateRef, m: &EeAiUnitsMessage, take_them: bool) {
    s.command().execute(|sim_world| case_ops::exec(g, s, m, Some(CommandSelection::new(s.ctx, take_them)), sim_world));
}

/// Only the plain ID array crosses Lua reads. Publish the input and
/// used flag before charging. A budget error must leave the old selection intact.
fn begin<'a>(l: LuaCtx<'a>, g: &CommandSeat<'_>, inside: bool, test: Test, verb: &str) -> Result<StateRef<'a>, i32> {
    let (s, count) = StateRef::with_ids(l, g.me_handle);
    l.charge(COST_COMMAND + count as i64 * COST_ORDERED);
    if let Err(reason) = admit(g, s, inside, test) {
        trace_cmd(g, s, verb, reason, 0, 0, 0);
        return Err(result(l, reason, 0, 0));
    }
    Ok(s)
}

fn point_arg(l: LuaCtx<'_>) -> Option<(i32, i32)> {
    if !is_int(l, 2) || !is_int(l, 3) {
        return None;
    }
    let (x, y) = (int_at(l, 2), int_at(l, 3));
    (x >= 0 && y >= 0).then_some((x, y))
}

// Terrain orders sample the mesh. The installed rectangular grid can
// include cells outside the playable diamond.
fn valid_order_point(world: &crate::World, g: &CommandSeat<'_>, (x, y): (i32, i32)) -> bool {
    order_tiles(world, g, &[(x, y)]).is_some()
        && (g.t.header().is_some() || world.map().is_some_and(|m| m.terrain.is_valid_tile(x as u32, y as u32)))
}

fn ids_len(s: StateRef) -> i32 {
    s.with(|st| st.ids2.len() as i32)
}

/// The usual end: the trace line, then ok with the units' count
fn done(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, verb: &str, a: i32, b: i32) -> i32 {
    let n = ids_len(s);
    trace_cmd(g, s, verb, OK, n, a, b);
    result(l, OK, n, 0)
}

fn begin_selection<'a, 't>(
    l: LuaCtx<'a>,
    input: BindingWorld<'t>,
    test: Test,
    verb: &str,
) -> Result<(CommandSeat<'t>, StateRef<'a>), i32> {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return Err(result(l, BAD_ARGUMENT, 0, 0));
    };
    let state = begin(l, &g, false, test, verb)?;
    Ok((g, state))
}

fn order_tiles(world: &crate::World, g: &CommandSeat<'_>, tiles: &[(i32, i32)]) -> Option<MapHandle> {
    let map = match g.t.view_in(world) {
        Some(view) => view.in_arena(world).map()?,
        None => crate::world::MapView::from_map(crate::units::rec::MapSource::Order.select(world)?),
    };
    for &(x, y) in tiles {
        map.tile(i64::from(x), i64::from(y))?;
    }
    map.key()
}

/// `ai.move(ids, x, y, {queue, forced, formation})`
fn lua_move(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "move") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l) else { return result(l, BAD_ARGUMENT, 0, 0) };
    // A valid grid tile alone cannot service a route.
    match s.read(|world, _| {
        order_tiles(world, &g, &[(x, y)])?;
        Some(g.t.header().is_some() || world.path_manager.is_some())
    }) {
        None => return result(l, BAD_ARGUMENT, 0, 0),
        Some(false) => {
            trace_cmd(&g, s, "move", CANNOT_DO, 0, x, y);
            return result(l, CANNOT_DO, 0, 0);
        }
        Some(true) => {}
    }
    let queue = opt_bool(l, 4, c"queue", false);
    let forced = opt_bool(l, 4, c"forced", false);
    let formation = opt_bool(l, 4, c"formation", false);
    let m = message(
        EEMessageID::kMessagePathTo,
        Execution::Selection,
        &[
            V::F(0.0),
            V::F(x as f32 + 0.5),
            V::F(y as f32 + 0.5),
            V::I(forced as i64),
            V::I(0),
            V::I(queue as i64),
            V::I(formation as i64),
        ],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "move", x, y)
}

/// `ai.attack(ids, target, {queue})`: the target seen now, or a building the player remembers
fn lua_attack(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::CanAttack, "attack") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let (id, reason) = s.read(|world, st| {
        let id = raw.map_or(0, |raw| st.forward_id(raw));
        let Some(target) = g.alive_in(world, id) else { return (id, BAD_ARGUMENT) };
        let gaia = g.gaia_in(world).map(|p| p.key());
        if let Some(p) = target.player_in(world) {
            if p.key() == g.me.key() || (Some(p.key()) != gaia && g.is_ally(&p)) {
                return (id, BAD_ARGUMENT);
            }
        }
        let seen = target.tile_xy().0 != NO_TILE && target.tile_in(world).is_some_and(|tile| g.tile_seen(&tile));
        if !seen && st.memory.get(&id).is_none_or(|r| r.building == 0) {
            return (id, NOT_SEEN);
        }
        // An installed order must resolve the same target in the group
        // command roster as it did in the player's bucket. Check this only
        // after visibility, so hidden targets cannot reveal registration.
        if input.header.is_none() && world.unit_store.object_of(id as u32) != Some(target.key()) {
            return (id, BAD_ARGUMENT);
        }
        (id, OK)
    });
    if reason != OK {
        if reason == NOT_SEEN {
            trace_cmd(&g, s, "attack", NOT_SEEN, 0, id, 0);
        }
        return result(l, reason, 0, 0);
    }
    let queue = opt_bool(l, 3, c"queue", false);
    run(
        &g,
        s,
        &message(
            EEMessageID::kMessageAttackUnit,
            Execution::Selection,
            &[V::I(id as i64), V::I(queue as i64), V::I(0)],
        ),
        true,
    );
    // A short-lived attack can start and finish between movement samples.
    // Include the selected units only in diagnostic path replays. Keep
    // each line under the 639-byte trace limit even for a full selection.
    if !queue {
        let ids = s.read(|world, st| {
            let player = g.me.view(world)?;
            let session = player.player().ai_session();
            (super::personality::trace_on(session) && session.inputs().path_trace).then(|| st.ids2.clone())
        });
        if let Some(ids) = ids {
            for members in super::trace_line::member_lists(&ids) {
                s.read(|world, _| {
                    super::trace_line::TraceSample::from_player(
                        world,
                        g.t.view_in(world).map_or(world.saved_physics().game_time as u32, |v| v.game_time() as u32),
                        g.me.view(world),
                    )
                })
                .write(Some("next"), b"path.attack", members.as_bytes());
            }
        }
    }
    done(l, &g, s, "attack", id, 0)
}

/// `ai.attack_ground(ids, x, y)`
fn lua_attack_ground(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::AttackGround, "attack_ground") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l).filter(|&point| s.read(|world, _| valid_order_point(world, &g, point))) else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    run(
        &g,
        s,
        &message(
            EEMessageID::kMessageAttackGround,
            Execution::Selection,
            &[V::F(x as f32 + 0.5), V::F(y as f32 + 0.5)],
        ),
        true,
    );
    done(l, &g, s, "attack_ground", x, y)
}

/// `ai.gather(ids, resource, {queue})`: a resource on an explored tile with some left
fn lua_gather(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "gather") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let id = if is_int(l, 2) { int_at(l, 2) } else { 0 };
    let reason = s.read(|world, _| {
        let Some(target) = g.lookup_in(world, id).filter(|u| u.valid() && u.resource_amount() > 0) else {
            return BAD_ARGUMENT;
        };
        if target.tile_xy().0 == NO_TILE || !target.tile_in(world).is_some_and(|tile| g.tile_explored(&tile)) {
            return UNEXPLORED;
        }
        if input.header.is_none() && !crate::units::uu::installed_harvest_target(world, id as u32, target) {
            return BAD_ARGUMENT;
        }
        OK
    });
    if reason != OK {
        if reason == UNEXPLORED {
            trace_cmd(&g, s, "gather", reason, 0, id, 0);
        }
        return result(l, reason, 0, 0);
    }
    let queue = opt_bool(l, 3, c"queue", false);
    run(
        &g,
        s,
        &message(EEMessageID::kMessageGatherResource, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)]),
        true,
    );
    done(l, &g, s, "gather", id, 0)
}

/// Claim the newest building or the first pending foundation before
/// releasing the roster used to verify its ownership.
struct ClaimFoundation<'a, 't> {
    game: &'a CommandSeat<'t>,
    state: UnitsStateId,
    unit_type: i32,
    tile: [i32; 2],
    above: i32,
}

impl PlayerMutation for ClaimFoundation<'_, '_> {
    type Output = i32;

    fn apply_in(self, world: &mut crate::World) -> i32 {
        let Self { game: g, state, unit_type, tile: [x, y], above } = self;
        let script = state.select_in(world).expect("live UnitsState");
        let mut best = 0;
        for u in g.me.units_in(world) {
            let (ux, uy) = u.tile_xy();
            let id = u.id() as i32;
            if u.class_in(world).map_or(-1, |c| c.unit_type().raw() as i32) == unit_type
                && ux == x as i64
                && uy == y as i64
                && id > above
                && id > best
            {
                best = id;
            }
        }
        let mut k = 0;
        let me = g.me.view(world).expect("registered player");
        while best == 0 && k < me.pending_units_len() {
            // A null pending slot ends the search.
            let Some(u) = UnitView::from_world_handle(world, me.pending_unit_key(k)) else { break };
            let (ux, uy) = u.tile_xy();
            if u.class_in(world).is_some_and(|c| ClassId::from_record(unit_type) == Some(c.unit_type()))
                && ux == x as i64
                && uy == y as i64
            {
                best = u.id() as i32;
            }
            k += 1;
        }
        if best != 0 {
            if let Some(id) = g.own_in(world, script, best).and_then(|c| c.unit_id()) {
                state.set_held(world, id, true);
            }
        }
        best
    }
}

fn class_arg(l: LuaCtx<'_>, s: StateRef, i: i32) -> i32 {
    units_lua::class_arg(l, i, |name| class_by_name(l, s, name))
}

/// `ai.build(ids, type, x, y, {queue})` -> ..., the foundation's id: the citizens build it (it is the script's)
fn lua_build(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "build") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let unit_type = class_arg(l, s, 2);
    if !is_int(l, 3) || !is_int(l, 4) {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let (x, y) = (int_at(l, 3), int_at(l, 4));
    // The builder tests the base decision, including for a computer.
    let offer = s.command().execute(|sim_world| {
        crate::units::player::PlayerEdit::run(
            s.command().state().owner,
            g.me_handle.0,
            |edit| {
                let class = class_at(edit.world, unit_type).filter(|c| is_building(c) || host_ops::land_building(c))?;
                let player = edit.world.player_by_handle(g.me_handle.0);
                let tech = edit.world.technology_of(player, class.unit_class());
                let approved = crate::units::player_econ::game::approved_production(
                    edit.world,
                    Some(g.me_handle.0),
                    (tech, known::unit::CITIZEN.raw().into(), 1),
                    true,
                    3,
                    None,
                );
                Some((tech, approved.is_some()))
            },
            sim_world,
        )
    });
    let Some((tech, approved)) = offer else { return result(l, BAD_ARGUMENT, 0, 0) };
    if !approved {
        trace_cmd(&g, s, "build", CANNOT_AFFORD, 0, unit_type, x);
        return result(l, CANNOT_AFFORD, 0, 0);
    }
    if !s.command().query(|sim_world| host_ops::can_place(g.world_owner(), g.me_handle, unit_type, x, y, sim_world)) {
        trace_cmd(&g, s, "build", CANNOT_PLACE, 0, unit_type, x);
        return result(l, CANNOT_PLACE, 0, 0);
    }
    let before = s.read(|world, _| g.me.units_in(world).map(|u| u.id() as i32).fold(0, i32::max));
    let queue = opt_bool(l, 5, c"queue", false);
    run(
        &g,
        s,
        &message(
            EEMessageID::kMessageBuildUnit,
            Execution::Selection,
            &[V::P(x as f32, y as f32), V::I(TechnologyId::to_record(tech).into()), V::I(queue as i64)],
        ),
        true,
    );
    let new = s.command().submit(ClaimFoundation { game: &g, state: s.ctx, unit_type, tile: [x, y], above: before });
    let n = ids_len(s);
    let reason = if new != 0 { OK } else { CANNOT_PLACE };
    trace_cmd(&g, s, "build", reason, n, unit_type, new);
    result(l, reason, if new != 0 { n } else { 0 }, new)
}

/// `ai.repair(ids, target)` and `ai.heal(ids, target)`: an own or allied unit
fn repair_heal(l: LuaCtx<'_>, input: BindingWorld<'_>, heal: bool) -> i32 {
    let verb = if heal { "heal" } else { "repair" };
    let (g, s) = match begin_selection(l, input, if heal { Test::Any } else { Test::Citizen }, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some(id) = s.read(|world, state| {
        let id = state.forward_id(raw?);
        let target = g.alive_in(world, id)?;
        if !g.is_ally(&target.player_in(world)?) {
            return None;
        }
        (input.header.is_some() || world.unit_store.object_of(id as u32) == Some(target.key())).then_some(id)
    }) else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let m = if heal {
        message(EEMessageID::kMessageHealUnit, Execution::Selection, &[V::I(id as i64)])
    } else {
        let queue = opt_bool(l, 3, c"queue", false);
        message(EEMessageID::kMessageRepairUnit, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)])
    };
    run(&g, s, &m, true);
    done(l, &g, s, verb, id, 0)
}

/// `ai.repair(ids, target)`
fn lua_repair(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    repair_heal(l, input, false)
}

/// `ai.heal(ids, target)`
fn lua_heal(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    repair_heal(l, input, true)
}

/// `ai.garrison(ids, building)` / `ai.load(ids, transport)`
fn load_into(l: LuaCtx<'_>, input: BindingWorld<'_>, garrison: bool) -> i32 {
    let verb = if garrison { "garrison" } else { "load" };
    let (g, s) = match begin_selection(l, input, Test::Any, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some((id, into, before)) = s.scan(|world, state| {
        let id = state.forward_id(raw?);
        let carrier = g.own_in(world, state, id)?;
        let class = carrier.class_in(world)?;
        if !(if garrison { class.unit_class().fields.garrison_capacity > 0 } else { is_transport(&class) }) {
            return None;
        }
        // Boarding resolves a live container by saved ID after the selection
        // is installed. Reject stale links before detaching passengers.
        if input.header.is_none()
            && (world.unit_store.object_of(id as u32) != Some(carrier.key())
                || !carrier.has_tile_node()
                || carrier.tile_in(world).is_none()
                || (!garrison && crate::units::rec::order_terrain(world).is_none()))
        {
            return None;
        }
        state.ids2.retain(|&k| k != id);
        Some((id, carrier.unit_id()?, carrier.cargo_len() as i32))
    }) else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let kind = if garrison { EEMessageID::kMessageLoadGarrison } else { EEMessageID::kMessageLoadTransport };
    run(&g, s, &message(kind, Execution::Selection, &[V::I(id as i64), V::I(-1), V::I(0)]), true);
    s.update_held(1, true, |_, _, _| Some(into));
    done(l, &g, s, verb, id, before)
}

/// `ai.garrison(ids, building)`
fn lua_garrison(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    load_into(l, input, true)
}

/// `ai.load(ids, transport)`
fn lua_load(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    load_into(l, input, false)
}

/// `ai.unload(containers, x, y)`
fn lua_unload(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "unload") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l) else { return result(l, BAD_ARGUMENT, 0, 0) };
    let first = s.read(|world, st| {
        if !valid_order_point(world, &g, (x, y)) {
            return Err(BAD_ARGUMENT);
        }
        if input.header.is_none() && crate::units::rec::order_terrain(world).is_none() {
            return Err(CANNOT_DO);
        }
        Ok(i64::from(st.ids2[0]))
    });
    let first = match first {
        Ok(id) => id,
        Err(reason) => return result(l, reason, 0, 0),
    };
    run(
        &g,
        s,
        &message(
            EEMessageID::kMessageUnloadTransport,
            Execution::Selection,
            &[V::I(first), V::I(x as i64), V::I(y as i64)],
        ),
        true,
    );
    done(l, &g, s, "unload", x, y)
}

// Read each side of the message loop as one snapshot. Executing the
// order can change both the active selection and production queues.
fn queued_at(g: &CommandSeat<'_>, s: StateRef) -> (i64, i32) {
    s.read(|world, state| {
        let mut first = 0;
        let mut count = 0;
        for (index, &id) in state.ids2.iter().enumerate() {
            if let Some(c) = g.own_in(world, state, id) {
                if index == 0 {
                    first = c.id() as i64;
                }
                count += c.build_queue_len() as i32 + i32::from(c.current_research().is_some());
            }
        }
        (first, count)
    })
}

fn tech_by_name(l: LuaCtx<'_>, i: i32) -> i32 {
    l.to_cstr(i)
        .map_or(-1, |s| crate::ai::names_db::tech_by_name(&crate::ai::lua_host::session(l), s.to_bytes()) as i32)
}

/// `ai.train(buildings, type, n)` / `ai.research(buildings, tech)`: the queue of the least busy of the buildings
fn queue(l: LuaCtx<'_>, input: BindingWorld<'_>, train: bool) -> i32 {
    let verb = if train { "train" } else { "research" };
    let (g, s) = match begin_selection(l, input, Test::Building, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let mut tech: i32 = -1;
    if train {
        let ty = class_arg(l, s, 2);
        tech = s.read(|w, _| {
            let player = w.player_by_handle(g.me_handle.0);
            class_at(w, ty).map_or(-1, |c| TechnologyId::to_record(w.technology_of(player, c.unit_class())))
        });
    } else if l.type_of(2) == LUA_TSTRING {
        tech = tech_by_name(l, 2);
    } else if is_int(l, 2) {
        tech = int_at(l, 2);
    }
    let n = if is_int(l, 3) { int_at(l, 3) } else { 1 };
    if tech < 0 || !(1..=5).contains(&n) {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    // one building of the same type at a time: the message queues at the selected buildings of the clicked one's type
    let (first, before) = queued_at(&g, s);
    for _ in 0..n {
        run(
            &g,
            s,
            &message(
                EEMessageID::kMessageResearchTechnology,
                Execution::Selection,
                &[V::I(first), V::I(tech as i64), V::I(0)],
            ),
            false,
        );
    }
    let queued = queued_at(&g, s).1 - before;
    let reason = if queued > 0 { OK } else { CANNOT_AFFORD };
    trace_cmd(&g, s, verb, reason, queued, tech, n);
    result(l, reason, queued.max(0), 0)
}

/// `ai.train(buildings, type, n)`
fn lua_train(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    queue(l, input, true)
}

/// `ai.research(buildings, tech)`
fn lua_research(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    queue(l, input, false)
}

/// `ai.stance(ids, n)`: the behaviour table's index
fn lua_stance(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "stance") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if !is_int(l, 2) || l.to_integer(2) < 0 {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let index = l.to_integer(2) as u32 as usize;
    if !s.read(|w, _| index < w.data.behavior_count() && w.data.behavior_handle(index) != 0) {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let n = int_at(l, 2);
    run(&g, s, &message(EEMessageID::kMessageSetUnitBehavior, Execution::Selection, &[V::I(n as i64)]), true);
    done(l, &g, s, "stance", n, 0)
}

/// `ai.stop(ids)`, `ai.explore(ids)`, `ai.delete(ids)`
fn plain(l: LuaCtx<'_>, input: BindingWorld<'_>, verb: &'static str) -> i32 {
    let (inside, test, msg, take_them) = match verb {
        "stop" => (false, Test::Any, EEMessageID::kMessageStopActiveGroup, true),
        "explore" => (false, Test::Explore, EEMessageID::kMessageExplore, true),
        _ => (true, Test::Any, EEMessageID::kMessageKillUnit, false),
    };
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let s = match begin(l, &g, inside, test, verb) {
        Ok(state) => state,
        Err(n) => return n,
    };
    let m = if msg == EEMessageID::kMessageKillUnit {
        message(msg, Execution::Selection, &[V::I(1)])
    } else {
        message(msg, Execution::Selection, &[])
    };
    run(&g, s, &m, take_them);
    done(l, &g, s, verb, 0, 0)
}

/// `ai.stop(ids)`
fn lua_stop(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "stop")
}

/// `ai.explore(ids)`
fn lua_explore(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "explore")
}

/// `ai.delete(ids)`
fn lua_delete(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "delete")
}

enum TargetCommand {
    Rally,
    Cast(i32),
}

struct OrderTarget {
    first: i64,
    count: i32,
    target: i32,
    x: i32,
    y: i32,
}

/// Read plain Lua arguments first, then resolve the spell, selected actor
/// and destination together. Technology refusal precedes visibility refusal.
fn place_or_unit(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, order: TargetCommand) -> Result<OrderTarget, i32> {
    let index = match order {
        TargetCommand::Rally => 2,
        TargetCommand::Cast(_) => 3,
    };
    if !is_int(l, index) {
        return Err(BAD_ARGUMENT);
    }
    let raw = int_at(l, index);
    let second = is_int(l, index + 1).then(|| int_at(l, index + 1));
    s.read(|world, state| {
        let installed = g.t.header().is_none();
        if let TargetCommand::Cast(tech) = order {
            if tech < 0 {
                return Err(BAD_ARGUMENT);
            }
            let node =
                tech_ops::player_node_in(world, &g.me.view(world).expect("registered player"), TechnologyId::new(tech))
                    .ok_or(BAD_ARGUMENT)?;
            if installed {
                let data = world.tech().node_data(node).ok_or(BAD_ARGUMENT)?;
                let class = crate::tech::calamity_class::ClassKey::Index(data.fields.calamity);
                if world.calamity_classes.class(class).is_none_or(|c| c.handle.is_none()) {
                    return Err(BAD_ARGUMENT);
                }
            }
        }
        let (target, x, y) = if let Some(y) = second {
            if (installed || matches!(order, TargetCommand::Rally))
                && (raw < 0 || y < 0 || order_tiles(world, g, &[(raw, y)]).is_none())
            {
                return Err(BAD_ARGUMENT);
            }
            (-1, raw, y)
        } else {
            let u = g.known_in(world, state, raw).ok_or(NOT_SEEN)?.unit;
            if installed && world.unit_store.object_of(u.id()) != Some(u.key()) {
                return Err(BAD_ARGUMENT);
            }
            let (x, y) = u.tile_xy();
            (u.id() as i32, x as i32, y as i32)
        };
        Ok(OrderTarget { first: i64::from(state.ids2[0]), count: state.ids2.len() as i32, target, x, y })
    })
}

/// `ai.rally(buildings, x, y)` or `ai.rally(buildings, target)`
fn lua_rally(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Building, "rally") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let OrderTarget { first, count: n, target, x, y } = match place_or_unit(l, &g, s, TargetCommand::Rally) {
        Ok(v) => v,
        Err(r) => return result(l, r, 0, 0),
    };
    // The named building selects the type within the group.
    let m = message(
        EEMessageID::kMessageSetRallyGoal,
        Execution::Selection,
        &[V::P(x as f32 + 0.5, y as f32 + 0.5), V::I(target as i64), V::I(first), V::I(0)],
    );
    run(&g, s, &m, false);
    trace_cmd(&g, s, "rally", OK, n, x, y);
    result(l, OK, n, 0)
}

/// `ai.cancel(buildings, type or tech)`: one of it out of their queues
fn lua_cancel(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Building, "cancel") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let class = (l.type_of(2) == LUA_TSTRING).then(|| class_arg(l, s, 2));
    let (first, selected) = s.read(|world, state| {
        let player = world.player_by_handle(g.me_handle.0);
        let class = class.and_then(|ty| class_at(world, ty));
        let tech = class.map(|c| TechnologyId::to_record(world.technology_of(player, c.unit_class())));
        (i64::from(state.ids2[0]), tech)
    });
    let tech = if class.is_some() {
        selected.unwrap_or_else(|| tech_by_name(l, 2))
    } else if is_int(l, 2) {
        int_at(l, 2)
    } else {
        -1
    };
    if tech < 0 {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let m = message(
        EEMessageID::kMessageRemoveTechnology,
        Execution::Selection,
        &[V::I(first), V::I(tech as i64), V::I(0), V::I(0)],
    );
    run(&g, s, &m, false);
    done(l, &g, s, "cancel", tech, 0)
}

/// `ai.formation(ids, kind)`
fn lua_formation(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "formation") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if !is_int(l, 2) || !(0..=16).contains(&l.to_integer(2)) {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let k = int_at(l, 2);
    run(&g, s, &message(EEMessageID::kMessageChangeFormation, Execution::Selection, &[V::I(k as i64), V::I(1)]), true);
    done(l, &g, s, "formation", k, 0)
}

/// The packed and deployed forms of a mobile land unit both use the
/// single-tile constructor. Require real per-player stats for the health copy.
fn installed_land_class(world: &crate::World, owner: &crate::world::Player, class: &crate::world::UnitClass) -> bool {
    use crate::unit_ids::EEUnitCategory as Category;
    let c = &class.fields;
    class.id() == c.unit_type
        && c.is_complex == 1
        && c.tile_size == 1
        && c.domains == Domains::LAND
        && [
            Category::kUnitCategoryLand,
            Category::kUnitCategoryLandCitizen,
            Category::kUnitCategoryLandMilitaryHero,
            Category::kUnitCategoryLandPriest,
        ]
        .contains(&c.category)
        && crate::scenario::create::installed_class(world, owner, class)
}

fn installed_pack(world: &crate::World, player: PlayerHandle, ids: &[i32], pack: bool) -> bool {
    let Some(owner) = world.player_by_handle(player) else { return false };
    let Some(seat) = crate::ids::PlayerId::from_index(owner.rts.player_id as usize) else { return false };
    let Some(map) = world.map() else { return false };
    let mut count = 0;
    for &id in ids {
        let Some(handle) = world.unit_store.object_of(id as u32) else { return false };
        let Some(unit) = world.units().get_by_handle(handle) else { return false };
        if unit.complex.is_packed == pack {
            continue;
        }
        let Some(class) = unit.unit.unit_class.and_then(|id| world.class(id)) else { return false };
        let Some(next) = class.links.packed_class.and_then(|id| world.class(id)) else { continue };
        let Some(tile) = unit.rts.tile else { return false };
        let x = i32::from(tile.x);
        let y = i32::from(tile.y);
        if unit.rts.player != Some(seat)
            || unit.unit.complex_unit.and_then(|id| world.units().key_of(id)) != Some(handle)
            || unit.complex.previous_part.is_some()
            || unit.complex.next_part.is_some()
            || unit.complex.is_foundation
            || !unit.complex.cargo.is_empty()
            || !unit.complex.held_units.is_empty()
            || unit.rts.tile_x != x
            || unit.rts.tile_y != y
            || !map.terrain.is_valid_tile(tile.x.into(), tile.y.into())
            || !map.tile(x.into(), y.into()).is_some_and(|t| t.has_unit(handle))
            || !installed_land_class(world, owner, class)
            || !installed_land_class(world, owner, next)
            || unit.unit.stats.map(Some) != owner.objects.upgrades.get(class.id().index()).copied()
        {
            return false;
        }
        count += 1;
    }
    count > 0 && crate::scenario::create::installed_roster(world, seat, owner, count)
}

/// `ai.pack(ids, on)` and `ai.lock(ids, on)`
fn switch(l: LuaCtx<'_>, input: BindingWorld<'_>, lock: bool) -> i32 {
    let verb = if lock { "lock" } else { "pack" };
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let on = l.to_boolean(2);
    let s = match begin(l, &g, false, if lock { Test::Gate } else { Test::Pack(on) }, verb) {
        Ok(state) => state,
        Err(n) => return n,
    };
    let msg = if lock { EEMessageID::kMessageLockUnlock } else { EEMessageID::kMessagePackUnpack };
    run(&g, s, &message(msg, Execution::Selection, &[V::I(on as i64)]), !lock);
    done(l, &g, s, verb, l.to_boolean(2) as i32, 0)
}

/// `ai.pack(ids, on)`
fn lua_pack(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    switch(l, input, false)
}

/// `ai.lock(ids, on)`
fn lua_lock(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    switch(l, input, true)
}

/// `ai.dropoff(ids, building)` and `ai.farm(ids, granary or farm, {queue})`
fn to_building(l: LuaCtx<'_>, input: BindingWorld<'_>, farm: bool) -> i32 {
    let verb = if farm { "farm" } else { "dropoff" };
    let (g, s) = match begin_selection(l, input, Test::Citizen, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some(id) = s.read(|world, state| {
        let id = raw.map_or(0, |id| state.forward_id(id));
        let target = g.own_in(world, state, id)?;
        // Farmers can help finish an unbuilt target. Dropoff requires
        // finished storage. Both issue orders against the same registry.
        if !farm && !target.is_built() {
            return None;
        }
        (input.header.is_some() || crate::units::uu::installed_harvest_target(world, id as u32, target)).then_some(id)
    }) else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let m = if farm {
        let queue = opt_bool(l, 3, c"queue", false);
        message(EEMessageID::kMessageSmartFarmers, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)])
    } else {
        message(EEMessageID::kMessageDropoffResource, Execution::Selection, &[V::I(id as i64)])
    };
    run(&g, s, &m, true);
    done(l, &g, s, verb, id, 0)
}

/// `ai.dropoff(ids, building)`
fn lua_dropoff(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    to_building(l, input, false)
}

/// `ai.farm(ids, granary or farm, {queue})`
fn lua_farm(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    to_building(l, input, true)
}

/// `ai.replant(granary)` -> ok: the granary's missing field foundations laid again
fn lua_replant(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else { return result(l, BAD_ARGUMENT, 0, 0) };
    let raw = is_int(l, 1).then(|| int_at(l, 1));
    let Some((id, allowed)) = s.scan(|world, st| {
        let id = st.forward_id(raw?);
        let c = g.own_in(world, st, id)?;
        let k = c.class_in(world)?.unit_type();
        if !c.is_built() || !c.has_tile_node() || !matches!(k, known::unit::B_GRANARY | known::unit::B_GRANARY_IMPROVED)
        {
            return None;
        }
        if input.header.is_none()
            && (world.unit_store.object_of(id as u32) != Some(c.key())
                || !crate::units::uc_create::FarmPlot::installed(world, Some(c.key()), Some(g.me.key())))
        {
            return None;
        }
        st.ids2.clear();
        st.ids2.push(id);
        Some((id, st.within_limits(1, g.game_time_in(world) as i32)))
    }) else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    if !allowed {
        return result(l, LIMIT, 0, 0);
    }
    s.command().execute(|sim_world| {
        case_ops::exec(
            &g,
            s,
            &message(EEMessageID::kMessageReplantFarms, Execution::AsIs, &[V::I(id as i64)]),
            None,
            sim_world,
        )
    });
    trace_cmd(&g, s, "replant", OK, 1, id, 0);
    result(l, OK, 1, 0)
}

/// `ai.cast(ids, tech, target)` / `ai.cast(ids, tech, x, y)`: a power or calamity by the first caster that can
fn lua_cast(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "cast") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let tech = if l.type_of(2) == LUA_TSTRING {
        tech_by_name(l, 2)
    } else if is_int(l, 2) {
        int_at(l, 2)
    } else {
        -1
    };
    let OrderTarget { first, target, x, y, .. } = match place_or_unit(l, &g, s, TargetCommand::Cast(tech)) {
        Ok(v) => v,
        Err(r) => return result(l, r, 0, 0),
    };
    let m = message(
        EEMessageID::kMessageCastCalamity,
        Execution::Selection,
        &[V::I(first), V::I(target as i64), V::I(x as i64), V::I(y as i64), V::I(tech as i64)],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "cast", tech, target)
}

/// `ai.patrol(ids, {{x, y}, ...})`: the mobile units patrol through 2..8 points
fn lua_patrol(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "patrol") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if l.type_of(2) != LUA_TTABLE {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let n = l.raw_len(2) as i32;
    if !(2..=8).contains(&n) {
        return result(l, BAD_ARGUMENT, 0, 0);
    }
    let mut buffer = [(0, 0); 8];
    let points = &mut buffer[..n as usize];
    for (k, point) in points.iter_mut().enumerate() {
        l.raw_geti(2, k as i64 + 1);
        if l.type_of(-1) != LUA_TTABLE {
            l.pop(1);
            return result(l, BAD_ARGUMENT, 0, 0);
        }
        l.raw_geti(-1, 1);
        l.raw_geti(-2, 2);
        let ok = is_int(l, -2) && is_int(l, -1);
        if ok {
            *point = (int_at(l, -2), int_at(l, -1));
        }
        l.pop(3);
        if !ok {
            return result(l, BAD_ARGUMENT, 0, 0);
        }
    }
    let reason = s.read(|world, state| {
        if order_tiles(world, &g, points).is_none() {
            return BAD_ARGUMENT;
        }
        if input.header.is_some() {
            return OK;
        }
        let Some(map) = world.map() else { return BAD_ARGUMENT };
        if points.iter().any(|&(x, y)| !map.terrain.is_valid_tile(x as u32, y as u32)) {
            return BAD_ARGUMENT;
        }
        let Some(seat) = crate::ids::PlayerId::from_index(g.me.id() as usize) else { return CANNOT_DO };
        let capacity = crate::units::group::patrol_slots(world, &state.ids2) * n as u32;
        if !crate::scenario::create::installed_path_points(world, seat, capacity) {
            return CANNOT_DO;
        }
        OK
    });
    if reason != OK {
        return result(l, reason, 0, 0);
    }
    for &(x, y) in points.iter() {
        run(
            &g,
            s,
            &message(EEMessageID::kMessageAddPatrolPoint, Execution::Selection, &[V::P(x as f32, y as f32)]),
            true,
        );
    }
    let first = points[0].0 * 10000 + points[0].1;
    done(l, &g, s, "patrol", n, first)
}

const NOT_IN_EPOCH: i32 = 10;

/// `ai.wall(ids, type, x1, y1, x2, y2)`: the citizens lay a straight wall of the class between the two tiles, as a
/// human's drag does (EEPlanWall); n = the citizens sent
fn lua_wall(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "wall") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    // the class: "wall" (or nil) is the epoch's wall as the classic wall manager takes it (GetWallClass)
    let named = l.type_of(2) == LUA_TNIL || (l.type_of(2) == LUA_TSTRING && l.str_eq(2, c"wall"));
    // Read Lua before borrowing the seat. A named class still records PLCE
    // even when one of the supplied coordinates turns out to be invalid.
    let explicit = (!named || g.me.tech_tree_id().is_none()).then(|| class_arg(l, s, 2));
    let tiles = (3..=6).all(|i| is_int(l, i)).then(|| [(int_at(l, 3), int_at(l, 4)), (int_at(l, 5), int_at(l, 6))]);
    let plan = s.read(|world, _| {
        let unit_type =
            explicit.unwrap_or_else(|| world_ops::epoch_class(world, &g, world_ops::Fortification::Wall).raw().into());
        let class = class_at(world, unit_type).filter(|c| c.wall())?;
        let tech = world.technology_of(world.player_by_handle(g.me_handle.0), class.unit_class());
        let tiles = tiles?;
        order_tiles(world, &g, &tiles)?;
        // EEPlanWall pays for individual pieces. A wall technology does
        // not need to be available through ordinary production.
        let affordable = tech
            .and_then(|id| tech_ops::player_node_in(world, &g.me.view(world).expect("registered player"), id))
            .map(|node| {
                let player = world.player_by_handle(g.me_handle.0).expect("wall builder");
                let query = crate::cp::player_game::AffordQuery {
                    node: Some(node),
                    unit_type: known::unit::CITIZEN.raw().into(),
                    count: 1,
                };
                crate::cp::player_game::free_epoch(world, player, query.node)
                    || crate::units::player_econ::game::affordable(world, Some(g.me_handle.0), query)
            });
        Some((unit_type, tech, tiles, affordable))
    });
    let Some((unit_type, tech, [(x1, y1), (x2, y2)], affordable)) = plan else {
        return result(l, BAD_ARGUMENT, 0, 0);
    };
    let Some(affordable) = affordable else {
        trace_cmd(&g, s, "wall", NOT_IN_EPOCH, 0, unit_type, 0);
        return result(l, NOT_IN_EPOCH, 0, 0);
    };
    if !affordable {
        trace_cmd(&g, s, "wall", CANNOT_AFFORD, 0, unit_type, x1);
        return result(l, CANNOT_AFFORD, 0, 0);
    }
    let me_id = g.me.id() as i64;
    let m = message(
        EEMessageID::kMessageBuildWall,
        Execution::Selection,
        &[
            V::P(x1 as f32, y1 as f32),
            V::P(x2 as f32, y2 as f32),
            V::I(TechnologyId::to_record(tech).into()),
            V::I(me_id),
        ],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "wall", unit_type, x1 * 10000 + y1)
}

// ---------------------------------------------------------------------------------------------------------------
// The searches over the player's units, the map and the classic's information cheat

const FAMILY_BUILDING: u64 = 3;

fn tile_size(c: &ClassView<'_>) -> i32 {
    c.tile_size() as i32
}

/// `ai.drop_site(x, y[, kind])` -> the id of the player's nearest finished drop site for the resource kind ("food":
/// a granary too), its tile distance and its centre x, y; nil when it has none
fn lua_drop_site(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, 500);
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let Some(me) = input.actor(l) else { return 0 };
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let food = l.type_of(3) == LUA_TSTRING && l.str_eq(3, c"food");
    let mut best = None;
    s.read(|world, _| {
        for u in me.units_in(world) {
            let Some(class) = u.class_in(world) else { continue };
            let k = class.unit_type();
            if k != known::unit::B_TOWN_CENTER
                && k != known::unit::B_CAPITOL
                && k != known::unit::B_SETTLEMENT
                && !(food && k == known::unit::B_GRANARY)
            {
                continue;
            }
            if !u.complex_unit_in(world).is_some_and(|c| c.is_built())
                || !(u.hit_points() > 0)
                || u.tile_xy().0 == NO_TILE
                || u.tile_in(world).is_none()
            {
                continue;
            }
            let half = tile_size(&class) / 2;
            let (ux, uy) = u.tile_xy();
            let d = d2(ux as i32 + half, uy as i32 + half, x, y);
            let better = match &best {
                None => true,
                Some((id, bd, _, _, _)) => d < *bd || (d == *bd && u.id() < *id),
            };
            if better {
                best = Some((u.id(), d, half, ux, uy));
            }
        }
    });
    let Some((id, d, half, bx, by)) = best else { return 0 };
    l.push_integer(id as i64);
    l.push_integer(isqrt_up(d) as i64);
    l.push_integer((bx as i32 + half) as i64);
    l.push_integer((by as i32 + half) as i64);
    4
}

/// `ai.enemy_force(player, x, y, r)` -> n, hp, attack: the player's land soldiers within r tiles, seen or not;
/// only for an AI that "sees_all"
fn lua_enemy_force(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !s.read(|world, _| g.me.capabilities(world).is_some_and(|e| e.sees_all)) || !(1..=4).all(|i| is_int(l, i)) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let (x, y, r) = (int_at(l, 2), int_at(l, 3), int_at(l, 4));
    let (mut n, mut hp, mut attack, mut scanned): (i32, i32, i32, i64) = (0, 0, 0, 0);
    let Some(()) = s.read(|world, _| {
        let other = input.slot_in(world, slot)?;
        for u in other.units_in(world) {
            scanned += 1;
            let Some(st) = u.stats() else { continue };
            let Some(class) = u.class_in(world) else { continue };
            if u.complex_key_in(world).is_none() || !(u.hit_points() > 0) || attack_of(&st) == 0.0 {
                continue;
            }
            if crate::units::player_views::land_building(&class) {
                continue;
            }
            let k = class.category();
            if k != EEUnitCategory::kUnitCategoryLand && k != EEUnitCategory::kUnitCategoryLandMilitaryHero {
                continue;
            }
            let (ux, uy) = u.tile_xy();
            let (dx, dy) = (ux as i32 - x, uy as i32 - y);
            if dx * dx + dy * dy > r * r {
                continue;
            }
            n += 1;
            hp += u.hit_points() as i32;
            attack += um::lrintf(attack_of(&st)) as i32;
        }
        Some(())
    }) else {
        return 0;
    };
    l.charge(scanned * COST_SCAN);
    l.push_integer(n as i64);
    l.push_integer(hp as i64);
    l.push_integer(attack as i64);
    3
}

/// `ai.player_file(player)` -> {gatherers, types, military, strength}: the classic's intelligence file of a player
/// (every unit alive, seen or not); only for an AI that "sees_all"
fn lua_player_file(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !s.read(|world, _| g.me.capabilities(world).is_some_and(|e| e.sees_all)) || !is_int(l, 1) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let (mut gatherers, mut scanned): (i32, i64) = (0, 0);
    let mut count = [0 as i32; 4];
    let mut strength = [0 as i32; 4]; // land, sea, air, space
    let Some(n_types) = s.scan(|world, st| {
        let other = input.slot_in(world, slot)?;
        let mut types = std::collections::BTreeMap::<i32, i32>::new();
        for u in other.units_in(world) {
            scanned += 1;
            let Some(c) = u.class_in(world) else { continue };
            if !(u.hit_points() > 0) {
                continue;
            }
            let k = c.category();
            if k == EEUnitCategory::kUnitCategoryLandCitizen || k == EEUnitCategory::kUnitCategoryNavalCitizen {
                gatherers += 1;
                continue;
            }
            if c.family() == FAMILY_BUILDING || c.family() == FAMILY_ANIMAL {
                continue;
            }
            *types.entry(c.unit_type().raw() as i32).or_insert(0) += 1;
            let f = &c.unit_class().fields;
            if !(f.attack > 0) && !f.has_calamity_powers && !f.is_medic && f.conversion_rate == 0.0 {
                continue;
            }
            let domains: Domains = f.domains;
            let d = if domains.has(Domains::AIR) {
                2
            } else if domains.has(Domains::SEA) {
                1
            } else if domains.has(Domains::SPACE) {
                3
            } else {
                0
            };
            count[d] += 1;
            strength[d] += f.influence;
        }
        st.sorted.clear();
        st.sorted.extend(types.into_iter().map(|(k, n)| EeAiUnitsSortEntry { key: n as i64, id: k }));
        Some(st.sorted.len())
    }) else {
        return 0;
    };
    l.charge(scanned * COST_SCAN + n_types as i64 * COST_FIELD);
    const DOMAINS: [&CStr; 4] = [c"land", c"sea", c"air", c"space"];
    l.create_table(0, 4);
    set_int(l, c"gatherers", gatherers);
    l.create_table(0, n_types as c_int);
    for k in 0..n_types {
        let (key, name) = s.with(|st| {
            let e = st.sorted[k];
            (e.key, TypeName::read(st, e.id))
        });
        let name = name.resolve(l, s);
        l.push_integer(key as i64);
        l.set_field(-2, name.as_cstr());
    }
    l.set_field(-2, c"types");
    l.create_table(0, 4);
    for d in 0..4 {
        set_int(l, DOMAINS[d], count[d]);
    }
    l.set_field(-2, c"military");
    l.create_table(0, 4);
    for d in 0..4 {
        set_int(l, DOMAINS[d], strength[d]);
    }
    l.set_field(-2, c"strength");
    1
}

/// TEST ONLY (EE_AI_TEST_SPAWN=1): `ai.test_town(player)` -> x, y of the player's first town centre or capitol
/// (fog ignored); off: nil
fn lua_test_town(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_CALL);
    let Some(g) = input.command_seat(l) else { return 0 };
    if !g.me.test_spawn || !is_int(l, 1) {
        return 0;
    }
    let Ok(slot) = usize::try_from(l.to_integer(1)) else { return 0 };
    let point = s.read(|world, _| {
        let p = input.slot_in(world, slot)?;
        p.units_in(world).find_map(|u| {
            let c = u.class_in(world)?;
            if (c.unit_type() == known::unit::B_TOWN_CENTER || c.unit_type() == known::unit::B_CAPITOL)
                && u.hit_points() > 0
            {
                let half = tile_size(&c) / 2;
                let (x, y) = u.tile_xy();
                return Some((x as i32 + half, y as i32 + half));
            }
            None
        })
    });
    if let Some((x, y)) = point {
        l.push_integer(i64::from(x));
        l.push_integer(i64::from(y));
        return 2;
    }
    0
}

/// `ai.find_site(type, x, y, {min, max, safe, margin, far, farms})` searches explored rings.
/// Granaries can prefer the site with the most usable plots, breaking ties in search order.
fn lua_find_site(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let (s, map) = StateRef::on_order_map(l, input);
    let Some(g) = input.command_seat(l) else { return 0 };
    let unit_type = class_arg(l, s, 1);
    let Some(class) = ClassId::from_record(unit_type) else { return 0 };
    let Some(size) = s.read(|world, _| class_at(world, unit_type).map(|c| tile_size(&c))) else { return 0 };
    let Some(handle) = map else { return 0 };
    if !is_int(l, 2) || !is_int(l, 3) {
        return 0;
    }
    let (x, y) = (int_at(l, 2), int_at(l, 3));
    let (mut min, mut max): (i32, i32) = (0, 12);
    opt_int(l, 4, c"min", &mut min);
    opt_int(l, 4, c"max", &mut max);
    let min = min.max(0);
    let max = max.min(30);
    if min > max {
        charge(l, s, COST_CALL);
        return 0;
    }
    let safe = opt_bool(l, 4, c"safe", false);
    // margin: the footprint grown by a tile on every side is free as well; far: the rings from max inward
    let margin = opt_bool(l, 4, c"margin", false);
    let far = opt_bool(l, 4, c"far", false);
    let farms =
        matches!(class, known::unit::B_GRANARY | known::unit::B_GRANARY_IMPROVED) && opt_bool(l, 4, c"farms", false);
    let cost = if farms {
        48
    } else if margin {
        6
    } else {
        4
    };
    charge(l, s, COST_CALL + ((2 * max + 1) * (2 * max + 1)) as i64 * cost);
    let found = s.read(|world, state| {
        use crate::units::uu_ffi::{block_takes_at, can_place_unit_on_tile_in, PlaceTileCheck};
        let map = crate::world::MapView::from_world_handle(world, handle)?;
        let explored = |x, y| map.tile(i64::from(x), i64::from(y)).is_some_and(|t| g.tile_explored(&t));
        // Reject disconnected islands during ranking. Otherwise a single
        // perfect site across water can hide every reachable alternative.
        let land = if farms {
            if !explored(x, y) {
                return None;
            }
            let areas = Areas::in_world(world)?;
            let start = areas.area_near(x, y, false);
            if start == 0 {
                return None;
            }
            Some((areas, start))
        } else {
            None
        };
        let mut best = None;
        let mut most = 0;
        for k in min..=max {
            let r = if far { max - (k - min) } else { k };
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let (tx, ty) = (x.wrapping_add(dx), y.wrapping_add(dy));
                    if tx < 0 || ty < 0 || !explored(tx, ty) || (safe && state.layer_at(Layer::Threat, tx, ty) > 0) {
                        continue;
                    }
                    if let Some((areas, start)) = &land {
                        let pad = i32::from(margin);
                        let extent = -pad..size + pad;
                        if areas.area_near(tx, ty, false) != *start
                            || !extent.clone().all(|dy| extent.clone().all(|dx| explored(tx + dx, ty + dy)))
                        {
                            continue;
                        }
                    }
                    let req = PlaceTileCheck {
                        player: Some(me_handle.0),
                        unit: None,
                        unit_type: class,
                        tile: [tx, ty],
                        skip_player_checks: false,
                        ignore_owner: true,
                    };
                    // Generic placement permits inland docks whose production
                    // can never launch. The dock check takes the center of the
                    // 2x2 footprint, while Lua build orders take its origin.
                    if class == known::unit::B_SPACE_DOCK
                        && !crate::units::uu_cloak::space_dock_site_open(
                            &mut &*world,
                            tx + 1,
                            ty + 1,
                            Some(me_handle.0),
                        )
                    {
                        continue;
                    }
                    if !can_place_unit_on_tile_in(world, req).0 {
                        continue;
                    }
                    if margin || farms {
                        let pad = i32::from(margin);
                        let at = [tx - pad, ty - pad];
                        if !block_takes_at(world, Some(me_handle.0), class, at, [size + 2 * pad; 2]) {
                            continue;
                        }
                    }
                    if !farms {
                        return Some((tx, ty, 0));
                    }
                    let count =
                        crate::units::uc_create::FarmPlot::available(world, Some(me_handle.0), [tx, ty], explored);
                    if count > most {
                        most = count;
                        best = Some((tx, ty, count));
                        if count == 8 {
                            return best;
                        }
                    }
                }
            }
        }
        best
    });
    let Some((fx, fy, plots)) = found else { return 0 };
    l.push_integer(fx as i64);
    l.push_integer(fy as i64);
    if farms {
        l.push_integer(plots as i64);
        return 3;
    }
    2
}

/// `ai.shore(x, y, {sea, land, max})` -> x, y, sea, land: the nearest explored land tile, ring by ring, that
/// touches water (of the water body `sea` when given) and lies on the land mass `land` when given
fn lua_shore(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (s, map) = StateRef::on_order_map(l, input);
    let Some(me) = input.actor(l) else { return 0 };
    let Some(map) = map else { return 0 };
    if !is_int(l, 1) || !is_int(l, 2) {
        return 0;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    let (mut sea, mut land, mut max): (i32, i32, i32) = (0, 0, 20);
    opt_int(l, 3, c"sea", &mut sea);
    opt_int(l, 3, c"land", &mut land);
    opt_int(l, 3, c"max", &mut max);
    let max = max.clamp(0, 40);
    charge(l, s, COST_CALL + ((2 * max + 1) * (2 * max + 1)) as i64 * 6);
    let visibility = (me.id() as usize, me.sees_all());
    let Some(found) = s.read(|world, _| Areas::in_world(world)?.shore(map, visibility, [x, y], [sea, land], max))
    else {
        return 0;
    };
    for value in found {
        l.push_integer(i64::from(value));
    }
    4
}

// ---------------------------------------------------------------------------------------------------------------
// The registration (EECPUnitsOpen before; lane A, round 3): the `ai` table's functions in the C++ table's order (the
// table's layout in Lua is unchanged), each a closure over the computer player (an integer upvalue)

#[derive(Clone, Copy)]
enum Binding {
    Local(fn(LuaCtx<'_>) -> i32),
    World(fn(LuaCtx<'_>, BindingWorld<'_>) -> i32),
}

impl Binding {
    fn call(self, l: LuaCtx<'_>) -> i32 {
        crate::ai::lua_host::with_bindings(l, |l, token| match self {
            Self::Local(f) => f(l),
            Self::World(f) => f(l, BindingWorld::new(l.owner(), token, me_of(l))),
        })
    }
}

const UNITS_FUNCTION_COUNT: usize = 101;

static UNITS_FUNCTIONS: [(&CStr, Binding); UNITS_FUNCTION_COUNT] = [
    (c"me", Binding::World(lua_me)),
    (c"time", Binding::World(lua_time)),
    (c"players", Binding::World(lua_players)),
    (c"map", Binding::World(lua_map)),
    (c"units", Binding::World(lua_units)),
    (c"unit", Binding::World(lua_unit)),
    (c"get", Binding::World(lua_get)),
    (c"seen", Binding::World(lua_seen)),
    (c"memory", Binding::World(lua_memory)),
    (c"resources", Binding::World(lua_resources)),
    (c"tile", Binding::World(lua_tile)),
    (c"class", Binding::World(more::lua_class)),
    (c"can_hurt", Binding::World(more::lua_can_hurt)),
    (c"wonders", Binding::World(more::lua_wonders)),
    (c"events", Binding::Local(lua_events)),
    (c"can_place", Binding::World(more::lua_can_place)),
    (c"reach", Binding::Local(lua_reach)),
    (c"strength", Binding::World(lua_strength)),
    (c"move", Binding::World(lua_move)),
    (c"attack", Binding::World(lua_attack)),
    (c"attack_ground", Binding::World(lua_attack_ground)),
    (c"gather", Binding::World(lua_gather)),
    (c"build", Binding::World(lua_build)),
    (c"repair", Binding::World(lua_repair)),
    (c"garrison", Binding::World(lua_garrison)),
    (c"load", Binding::World(lua_load)),
    (c"unload", Binding::World(lua_unload)),
    (c"train", Binding::World(lua_train)),
    (c"research", Binding::World(lua_research)),
    (c"stance", Binding::World(lua_stance)),
    (c"stop", Binding::World(lua_stop)),
    (c"explore", Binding::World(lua_explore)),
    (c"delete", Binding::World(lua_delete)),
    (c"take", Binding::World(lua_take)),
    (c"release", Binding::World(lua_release)),
    (c"reflex", Binding::Local(lua_reflex)),
    (c"test_spawn", Binding::World(more::lua_test_spawn)),
    (c"test_town", Binding::World(lua_test_town)),
    (c"danger", Binding::Local(lua_danger)),
    (c"danger_box", Binding::Local(lua_danger_box)),
    (c"mark", Binding::World(lua_mark)),
    (c"route", Binding::World(lua_route)),
    (c"find_site", Binding::World(lua_find_site)),
    (c"heal", Binding::World(lua_heal)),
    (c"rally", Binding::World(lua_rally)),
    (c"cancel", Binding::World(lua_cancel)),
    (c"improve", Binding::World(more::lua_improve)),
    (c"improve_cost", Binding::World(more::lua_improve_cost)),
    (c"formation", Binding::World(lua_formation)),
    (c"pack", Binding::World(lua_pack)),
    (c"dropoff", Binding::World(lua_dropoff)),
    (c"farm", Binding::World(lua_farm)),
    (c"cast", Binding::World(lua_cast)),
    (c"replant", Binding::World(lua_replant)),
    (c"path_len", Binding::World(lua_path_len)),
    (c"drop_site", Binding::World(lua_drop_site)),
    (c"shore", Binding::World(lua_shore)),
    (c"water_sites", Binding::World(more::lua_water_sites)),
    (c"area", Binding::World(more::lua_area)),
    (c"garrison_fill", Binding::World(more::lua_garrison_fill)),
    (c"enemy_force", Binding::World(lua_enemy_force)),
    (c"player_file", Binding::World(lua_player_file)),
    (c"area_point", Binding::Local(more::lua_area_point)),
    (c"forest_point", Binding::World(more::lua_forest_point)),
    (c"hill_point", Binding::World(more::lua_hill_point)),
    (c"choke_point", Binding::World(more::lua_choke_point)),
    (c"wall_path", Binding::World(more::lua_wall_path)),
    (c"wall_route", Binding::World(more::lua_wall_route)),
    (c"wall_route_result", Binding::World(more::lua_wall_route_result)),
    (c"wall_line", Binding::Local(more::lua_wall_line)),
    (c"wall_stretches", Binding::World(more::lua_wall_stretches)),
    (c"enemy_near", Binding::World(more::lua_enemy_near)),
    (c"unexplored", Binding::World(more::lua_unexplored)),
    (c"config", Binding::Local(lua_config)),
    (c"used", Binding::Local(more::lua_used)),
    (c"wall", Binding::World(lua_wall)),
    (c"gate", Binding::World(more::lua_gate)),
    (c"lock", Binding::World(lua_lock)),
    (c"tribute", Binding::World(more::lua_tribute)),
    (c"trade", Binding::World(more::lua_trade)),
    (c"diplomacy", Binding::World(more::lua_diplomacy)),
    (c"resign", Binding::World(more::lua_resign)),
    (c"patrol", Binding::World(lua_patrol)),
    (c"tuning", Binding::World(more::lua_tuning)),
    (c"techs", Binding::World(more::lua_techs)),
    (c"epoch", Binding::World(more::lua_epoch)),
    (c"gatherers", Binding::World(lua_gatherers)),
    (c"place", Binding::World(more::lua_place)),
    (c"site_blocked", Binding::World(more::lua_site_blocked)),
    (c"build_unsafe", Binding::World(more::lua_build_unsafe)),
    (c"request_help", Binding::World(more::lua_request_help)),
    (c"llm", Binding::World(more::lua_llm)),
    (c"say", Binding::Local(more::unsupported_identity)),
    (c"chat", Binding::Local(more::lua_chat)),
    (c"name", Binding::Local(more::unsupported_identity)),
    (c"color", Binding::Local(more::unsupported_identity)),
    (c"civ", Binding::Local(more::unsupported_identity)),
    (c"difficulty", Binding::World(more::lua_difficulty)), // port
    (c"tech_allowed", Binding::World(more::lua_tech_allowed)),
    (c"test_tile", Binding::World(lua_test_tile)),
    (c"stock", Binding::World(more::lua_stock)),
];

struct Untraced<const K: usize>;
impl<const K: usize> Callback for Untraced<K> {
    fn invoke(l: Context<'_>) -> i32 {
        let (_, f) = UNITS_FUNCTIONS[K];
        f.call(LuaCtx::new(l)) as c_int
    }
}

/// TEST ONLY (EE_AI_BINDING_TRACE, binding_trace.rs): each binding's arguments and results, the port's golden
struct Traced<const K: usize>;
impl<const K: usize> Callback for Traced<K> {
    fn invoke(l: Context<'_>) -> i32 {
        let ctx = LuaCtx::new(l);
        let (name, f) = UNITS_FUNCTIONS[K];
        let session = crate::ai::lua_host::session(ctx);
        crate::ai::binding_trace::trace_enter(&session, ctx, name);
        drop(session);
        let n = f.call(ctx) as c_int;
        crate::ai::binding_trace::trace_leave(&crate::ai::lua_host::session(ctx), ctx, name, n);
        n
    }
}

/// The ai.* functions (`EECPLuaConfig::mOpen`: the `ai` table on top of the stack; the context is the
/// EEComputerPlayer). Makes the player's per-unit state.
pub(crate) fn ai_units_open(l: LuaCtx<'_>, player: CpHandle) {
    crate::ai::lua_host::with_bindings(l, |l, _| {
        StateRef::of(l, player);
    });
    let session = crate::ai::lua_host::session(l);
    let trace = crate::ai::binding_trace::binding_trace_on(&session);
    drop(session);
    // Specialize by binding index without holding a borrow across a Lua budget error.
    macro_rules! dispatch_table {
        ($($k:literal),* $(,)?) => {
            if trace {
                &const { [$(Function::new::<Traced<$k>>(),)*] }
            } else {
                &const { [$(Function::new::<Untraced<$k>>(),)*] }
            }
        };
    }
    let functions: &[Function; UNITS_FUNCTION_COUNT] = dispatch_table!(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
        30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57,
        58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85,
        86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100
    );
    for (k, &(name, _)) in UNITS_FUNCTIONS.iter().enumerate() {
        l.push_integer(player.0.raw_u64() as i64);
        l.push_cclosure(functions[k], 1);
        l.set_field(-2, name);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The save (EECPUnitsSave, EECPUnitsLoad before; lane A, round 3): "EENU" (units_save.rs), saved with the computer
// player from version 0.254

/// `EECPUnitsSave`: the player's per-unit state's bytes appended to `out` (nothing without a
/// state); TEST ONLY with EE_AI_SAVE_CHECK=1, a `next.savecheck units=` line (the bytes decode into a fresh state
/// that encodes to the same bytes).
pub fn units_save(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    out: &mut Vec<u8>,
    sim_world: &crate::World,
) {
    let snapshot = me.read_for(
        owner,
        |world, (player, objects)| {
            let s = objects.units_state(world)?;
            let check = player.ai_session().inputs().save_check.then_some((
                s.held.len(),
                s.events.len(),
                s.memory.len(),
                s.trades.len(),
            ));
            Some((s.save(), check))
        },
        sim_world,
    );
    let Some(Some((bytes, check))) = snapshot else {
        return;
    };
    out.extend_from_slice(&bytes);
    let Some((held, events, memory, trades)) = check else {
        return;
    };
    let mut copy = UnitsState::default();
    let same = copy.load(&bytes) && copy.save() == bytes;
    trace(
        super::trace_line::TraceSample::capture(sim_world, me),
        c"next.savecheck",
        &format!(
            "units={} bytes={} held={} events={} memory={} trades={}",
            if same { "same" } else { "DIFFERENT" },
            bytes.len(),
            held,
            events,
            memory,
            trades
        ),
    );
}

/// `EECPUnitsLoad`: the per-unit state from its bytes (made when missing; empty: none) -> false when they are not
/// a block.
pub fn units_load(world: &mut crate::World, me: CpHandle, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    LoadUnits(me, bytes).apply_in(world)
}

/// Persist the last sampled danger layers alongside the per-unit state.
#[path = "units_checkpoint.rs"]
pub mod checkpoint;

// the rest of the bindings (lane A round 2)
#[path = "units_more.rs"]
pub mod more;

// the host's operations whose bodies are Rust (AI Thread cluster round 7; were EECPNextUnits.cpp's)
#[path = "units_host.rs"]
pub mod host_ops;

// the host's operations whose bodies are Rust (AI Thread cluster round 8; were EECPNextUnits.cpp's)
#[path = "units_world.rs"]
pub mod world_ops;

// the host's operations whose bodies are Rust (AI Thread cluster round 9; were EECPNextUnits.cpp's)
#[path = "units_cases.rs"]
pub mod case_ops;

// the host's tech tree operations (player/tech lane round 3; were EECPNextUnits.cpp's)
#[path = "units_tech.rs"]
pub(crate) mod tech_ops;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_whose_goal_is_gone_is_not_idle() {
        let mut world = crate::World::new();
        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let goal = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalPatrol, false, 0);
        let doing = |world: &crate::World| {
            let unit = UnitView::from_world_id(world, id).unwrap();
            action(&unit, false, None, || unit.goal_in(world))
        };
        assert_eq!(doing(&world), c"idle");
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(goal);
        assert_eq!(doing(&world), c"patrol");
        crate::units::goal_obj::dealloc_in(&mut world, goal);
        assert_eq!(doing(&world), c"other");
    }
}
