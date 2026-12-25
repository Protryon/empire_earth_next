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

mod admission;
mod micro;
mod orders;
mod places;
mod reads;
mod routes;
mod table;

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
use crate::ai::units_events::{is_building, Event, Notice, Notification};
use crate::ai::units_lua::{self, EeAiUnitsFilter, EeAiUnitsSortEntry, MAX_IDS};
use crate::ai::units_save::UnitEventKind;
use crate::ai::units_state::*;
use crate::ai::CpHandle;
use crate::message_ids::GameMessageKind;
use crate::world::{view::Header, ClassView, PlayerView, StatsView, TileView, UnitView, WorldRead, WorldView};
use ee_base::math::um;

use admission::{
    begin, begin_selection, done, ids_len, order_tiles, point_arg, result, run, trace_cmd, valid_order_point, Test,
    BAD_ARGUMENT, CANNOT_AFFORD, CANNOT_DO, CANNOT_PLACE, COST_COMMAND, LIMIT, NOT_SEEN, OK, UNEXPLORED,
};
pub(super) use micro::MicroScan;
pub(crate) use micro::{on_dealt_in, on_taken_in, swaps_notice, unit_notice, DamageNotice};
use orders::{
    class_arg, installed_land_class, installed_pack, lua_attack, lua_attack_ground, lua_build, lua_cancel, lua_cast,
    lua_delete, lua_dropoff, lua_explore, lua_farm, lua_formation, lua_garrison, lua_gather, lua_heal, lua_load,
    lua_lock, lua_move, lua_pack, lua_patrol, lua_rally, lua_repair, lua_replant, lua_research, lua_stance, lua_stop,
    lua_train, lua_unload,
};
#[cfg(test)]
use orders::{plain, queue, tech_by_name};
#[cfg(test)]
use places::tile_size;
use places::{
    lua_drop_site, lua_enemy_force, lua_find_site, lua_player_file, lua_shore, lua_test_town, lua_wall, NOT_IN_EPOCH,
};
use reads::{
    lua_events, lua_get, lua_map, lua_me, lua_memory, lua_players, lua_reach, lua_resources, lua_seen, lua_strength,
    lua_test_tile, lua_tile, lua_time, lua_unit, lua_units,
};
#[cfg(test)]
use reads::{record, Record};
#[cfg(test)]
use routes::route;
use routes::{lua_danger, lua_danger_box, lua_gatherers, lua_mark, lua_path_len, lua_route};
use table::{Traced, Untraced, UNITS_FUNCTIONS, UNITS_FUNCTION_COUNT};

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
        (shared || (u.tile_xy().is_some() && u.tile_in(world).is_some_and(|tile| self.tile_seen(&tile))))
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
        let tile = || u.tile_xy().and_then(|_| u.tile_in(world));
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
    if c.family() == known::family::ANIMAL {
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
    goal_word(goal().map(|(kind, _)| kind))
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
            if !(u.hit_points() > 0) || contained(world, &c) || projectile_class(class) {
                continue;
            }
            let Some([x, y]) = u.rts_fields().tile_xy else { continue };
            if !u.tile_in(world).is_some_and(|t| tile_seen(me, &t)) {
                continue;
            }
            let id = u.id() as i32;
            if !s.memory.contains_key(&id) && s.memory.len() >= MAX_REMEMBERED {
                continue;
            }
            let r = s.memory.entry(id).or_default();
            r.player = p as i32;
            r.unit_type = class.map(|c| c.unit_type()).unwrap_or_default();
            r.x = x;
            r.y = y;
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
    world.class(r.unit_type)?;
    if r.player <= 0 || r.player as u64 >= players {
        return None;
    }
    let owner = installed_player(world, r.player as usize)?;
    let h = *owner.player().objects.upgrades.get(r.unit_type.index())?;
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
        let Some([x, y]) = u.rts_fields().tile_xy else { continue };
        if !(u.hit_points() > 0)
            || u.tile_in(world).is_none()
            || u.stats().is_none()
            || projectile_class(u.class_in(world))
        {
            continue;
        }
        let v = strength(&u);
        if v > 0 {
            s.influence_add(x, y, v);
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

use crate::units::player::PlayerMutation;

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

/// `EECPUnitsPasses` -> the sort key (the squared distance with near, else 0)
fn passes(
    u: &UnitView<'_>,
    f: &EeAiUnitsFilter<'_>,
    class: Option<ClassView<'_>>,
    on_map: impl FnOnce() -> bool,
) -> Option<i64> {
    if !f.unit_type.takes(class.map(|c| c.unit_type())) {
        return None;
    }
    if let Some(cat) = f.category {
        if cat != class.map_or(c"soldier", |c| category_class(&c, u.resource_amount() > 0)) {
            return None;
        }
    }
    let d = if f.has_near {
        let (x, y) = u.tile_or_far();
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
use actor;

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
