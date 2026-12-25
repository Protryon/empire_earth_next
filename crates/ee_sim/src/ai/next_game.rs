//! The next engine in the game (EECPNext.cpp, EECPNextLua.cpp, EECPNextView.cpp, EECPNextArmy.cpp before; lane A,
//! round 3): the tick after the computer player's own bookkeeping, the army's scan and its scouting memory, the
//! view, the gather safety's tests, the strategy step on the script's Lua state, the orders, the save of the state
//! block, the micro step and the citizens' losses trace.
//!
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![allow(clippy::too_many_arguments)]

use super::next_scan::{living, Scan};
use super::units_bind::{CommandSeat, Seat};
use crate::astar::cm_query::PathRegion;
use crate::cp::player_game::Cp;
use crate::cp::Selection;
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::PlayerId;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::player::PlayerMutation;
use ee_data::known;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString};

use crate::ai::personality::{trace_hash_on, trace_on};
use crate::ai::CpHandle;
use crate::ai::Session;
use std::rc::Rc;
use std::sync::Arc;

use crate::ai::lua_host::{self, Config, Input, LuaHost};
use crate::ai::lua_value::{self, OwnedKey, Value};
use crate::ai::next_save;
use crate::ai::next_save::StrategyEvent;
use crate::ai::next_state::*;
use crate::ai::next_value::{self, ClassCost, Enemy, Site, Soldiers, StepView, Threat, View};
use crate::world::view::WorldPublication;
use crate::world::{ClassView, PlayerView, UnitView, WorldRead, WorldView};
use ee_base::math::um;

#[derive(Clone, Copy)]
enum VmSource<'a> {
    Game(&'static dyn crate::world::game_hooks::GameWorld),
    Standalone(&'a Rc<crate::world::game_hooks::WorldStore>),
}

impl VmSource<'_> {
    fn binding(self) -> lua_host::BindingOwner {
        match self {
            Self::Game(owner) => lua_host::BindingOwner::Game(owner),
            Self::Standalone(store) => lua_host::BindingOwner::Standalone(Rc::downgrade(store)),
        }
    }
}

/// Script inputs supplied by the caller at the start of a physics tick.
/// Saved games persist the AI id and script, and resolve capabilities again on open.
#[derive(Clone, Copy)]
pub struct ScriptInputs<'a> {
    pub(crate) owner: &'a dyn crate::world::game_hooks::GameWorld,
    source: VmSource<'a>,
    installed_time: Option<i32>,
    pub catalog: &'a [crate::ai::manifest::Entry],
    world: &'a WorldRead<'a>,
}

impl<'a> ScriptInputs<'a> {
    /// Gameplay interpreters retain a publication identity.
    /// Neither a temporary read token nor a borrowed record may escape.
    pub(crate) fn new(
        owner: &'static dyn crate::world::game_hooks::GameWorld,
        token: &'a WorldRead<'a>,
        catalog: &'a [crate::ai::manifest::Entry],
    ) -> Self {
        Self { owner, source: VmSource::Game(owner), installed_time: None, catalog, world: token }
    }

    pub(crate) fn standalone(
        store: &'a Rc<crate::world::game_hooks::WorldStore>,
        world: &'a WorldRead<'a>,
        catalog: &'a [crate::ai::manifest::Entry],
    ) -> Self {
        Self { owner: store.as_ref(), source: VmSource::Standalone(store), installed_time: None, catalog, world }
    }
}

/// `EECPNextGetState`: computer player `me`'s next state, made when missing.
pub(crate) fn ensure_next_state(player: &mut crate::world::Player) {
    LiveNext::ensure_in(&mut player.computer_mut().expect("computer player").objects);
}

/// One edit of the player's current strategy between two script calls. An
/// interpreter it displaces is returned, to close outside the world edit.
fn edit_state<R>(host: &dyn TickHost, me: CpHandle, edit: impl FnOnce(&mut NextState) -> R) -> R {
    host.edit(|world| LiveNext::for_player(world, me).1.apply(edit))
}

fn store_lua(host: &dyn TickHost, me: CpHandle, lua: LuaHost) {
    drop(edit_state(host, me, |s| s.lua.replace(lua)));
}

/// The host back to its seat after a turn.
fn end_turn(session: &Session, host: &dyn TickHost, me: CpHandle, mut lua: LuaHost) {
    if session.inputs().reload && edit_state(host, me, |s| s.park(&mut lua)) {
        drop(lua);
    } else {
        store_lua(host, me, lua);
    }
}

pub fn engine_ai_in(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    sim_world: &crate::World,
) -> Vec<u8> {
    LiveNext::existing_in(sim_world, me).map(|state| state.apply(|s| s.ai.clone())).unwrap_or_default()
}

pub(super) fn capabilities_of(player: &crate::world::Player) -> Option<Capabilities> {
    LiveNext::existing(&player.computer().expect("computer player").objects)?.apply(|s| s.capabilities)
}

pub fn engine_name_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    sim_world: &crate::World,
) -> Vec<u8> {
    display_engine(engine_ai_in(owner, me, sim_world))
}

/// port: a computer player's AI id (empty: none yet), as the Diplomacy screen shows it.
pub fn engine_ai_of(player: &crate::world::Player) -> Vec<u8> {
    let Some(cp) = player.computer() else { return Vec::new() };
    LiveNext::existing(&cp.objects).map(|state| state.apply(|s| s.ai.clone())).unwrap_or_default()
}

pub(crate) fn engine_name_of(player: &crate::world::Player) -> Vec<u8> {
    let ai = LiveNext::existing(&player.computer().expect("computer player").objects)
        .map(|state| state.apply(|s| s.ai.clone()))
        .unwrap_or_default();
    display_engine(ai)
}

fn display_engine(ai: Vec<u8>) -> Vec<u8> {
    if ai.is_empty() {
        b"none".to_vec()
    } else {
        ai
    }
}

#[path = "next_host.rs"]
pub mod next_host;

/// A C string for the host (cut at an interior NUL, as `c_str()` reads it).
fn cstr(b: &[u8]) -> CString {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    CString::new(&b[..end]).unwrap_or_default()
}

/// Emit under the supplied manager or the current manager of this player.
fn trace_line(sample: TraceSample, manager: Option<&'static str>, event: &str, text: &[u8]) -> bool {
    sample.write(manager, cstr(event.as_bytes()).as_bytes(), cstr(text).as_bytes())
}

/// The binding trace's output (`ESDebugOut("%s", text)`).
pub(crate) fn debug_out(text: &CStr) {
    ee_base::error::debug_out(text.to_bytes());
}

fn trace(sample: TraceSample, manager: Option<&'static str>, event: &str, text: &str) {
    trace_line(sample, manager, event, text.as_bytes());
}

const NEXT: Option<&'static str> = Some("next");

use super::trace_line::{scope, TraceSample};
use super::trace_stats::{with_losses, Defenders, Incident, RAID_RADIUS};
use crate::world::game_hooks::TickHost;

fn sample(host: &dyn TickHost, me: CpHandle) -> TraceSample {
    host.edit(|world| TraceSample::capture(world, me))
}

struct AssignAi<'a>(CpHandle, &'a [u8]);

impl PlayerMutation for AssignAi<'_> {
    type Output = ();

    fn apply_in(self, world: &mut crate::World) {
        LiveNext::for_player(world, self.0).1.apply(|state| state.assign_ai(self.1));
    }
}

fn class_name(session: &crate::ai::Session, t: i32) -> Vec<u8> {
    crate::ai::names_db::class_name(session, i64::from(t))
}

// ---------------------------------------------------------------------------------------------------------------
// The game's reads

/// `kNextSiteDangerRange`, `kNextTowerRange`, `kNextHuntMax`, `kNextHomeRange`, `kNextDropReach`,
/// `kNextDropSlack`, `kNextWoodSlack`, `kNextPatchPlaces`, `kNextHuntRange`, `kNextRouteStep`, `kNextRouteMargin`,
/// `kNextBuildHome`
const SITE_DANGER_RANGE: i32 = 12;
const TOWER_RANGE: i32 = 8;
const HUNT_MAX: i32 = 30;
const HOME_RANGE: i32 = 20;
const DROP_REACH: i32 = 3;
const DROP_SLACK: i32 = 1;
const WOOD_SLACK: i32 = 2;
const PATCH_PLACES: i32 = 6;
const HUNT_RANGE: i32 = 24;
const ROUTE_STEP: i32 = 2;
const ROUTE_MARGIN: i32 = 1;
const BUILD_HOME: i32 = 20;

/// `EEUnitClass::IsBuilding`
fn is_building(c: &ClassView<'_>) -> bool {
    crate::units::cls_dispatch::is_building(c.category())
}

/// `EEUnitClass::IsLandBuilding`
fn is_land_building(c: &ClassView<'_>) -> bool {
    crate::units::cls_dispatch::is_land_building(c.category())
}

/// `EEUnitClass::IsDropSite`
fn is_drop_site(c: &ClassView<'_>) -> bool {
    let t = c.unit_type();
    t == known::unit::X_MECH_ZEUS_PROTOTYPE
        || (is_land_building(c)
            && t != known::unit::B_FARM
            && t != known::unit::B_DOCK
            && t != known::unit::B_NAVY_YARD
            && (ResourceType::ANY..=ResourceType::IRON).contains(&class_resource(c)))
}

fn is_tower(c: &ClassView<'_>) -> bool {
    c.unit_class().fields.is_tower
}

fn domains(c: &ClassView<'_>) -> Domains {
    c.domains()
}

fn tile_size(c: &ClassView<'_>) -> i32 {
    c.tile_size() as i32
}

fn class_resource(c: &ClassView<'_>) -> ResourceType {
    c.unit_class().fields.resource_type
}

fn attack(u: &UnitView<'_>) -> Option<f32> {
    u.stats().map(|s| s.upgrade().fields.attack)
}

fn armed(u: &UnitView<'_>) -> bool {
    attack(u).is_some_and(|a| a != 0.0)
}

fn hp(u: &UnitView<'_>) -> i32 {
    u.hit_points() as i32
}

/// The tile to measure from: far from everything while the unit is off the map.
fn xy(u: &UnitView<'_>) -> (i32, i32) {
    u.rts_fields().tile_or_far().into()
}

/// hit points x attack (`EECPNextStrength`, as EECPArmyThreat weighs an army)
fn strength(u: &UnitView<'_>) -> i32 {
    hp(u).wrapping_mul(um::lrintf(attack(u).unwrap_or(0.0)) as i32)
}

/// Called after resolving the complex unit and checking its hit points.
fn soldier_class(u: &UnitView<'_>, c: &ClassView<'_>) -> bool {
    armed(u)
        && !is_building(c)
        && matches!(c.category(), EEUnitCategory::kUnitCategoryLand | EEUnitCategory::kUnitCategoryLandMilitaryHero)
}

/// `EECPNextResourceLeft`: some left, on the map
fn resource_left(world: &crate::World, u: &UnitView<'_>) -> bool {
    u.resource_amount() > 0 && u.tile_in(world).is_some() && u.tile_xy().is_some()
}

/// `EECPNextShootRange`: the range in tiles of a building that shoots (0: it does not)
fn shoot_range(u: Option<&UnitView<'_>>) -> i32 {
    let Some(u) = u else { return 0 };
    let Some(st) = u.stats() else { return 0 };
    let a: f32 = st.upgrade().fields.attack;
    if hp(u) <= 0 || a == 0.0 {
        return 0;
    }
    let r = um::lrintf(st.range()) as i32;
    if r > 0 {
        r
    } else {
        1
    }
}

// Strategy updates also own a session reference. Lua calls use the same
// validated player and world views without carrying an Arc across Lua.
struct G<'t> {
    session: Arc<Session>,
    game: Seat<'t>,
}

impl<'t> std::ops::Deref for G<'t> {
    type Target = Seat<'t>;

    fn deref(&self) -> &Self::Target {
        &self.game
    }
}

impl<'t> Seat<'t> {
    /// The placement can exist before a town centre has been chosen.
    fn town_tile(&self) -> Option<(i32, i32)> {
        self.me.player().computer()?.objects.placement.as_ref()?.town.map(Into::into)
    }

    fn in_danger(&self, x: i32, y: i32) -> bool {
        self.me
            .player()
            .computer()
            .expect("computer player")
            .fields
            .lists()
            .in_danger_range([x, y], reflex::DANGER_RANGE)
    }

    pub(super) fn mining_limit(&self) -> i32 {
        let m: i32 = self.me.player().fields.mining_limit;
        if m > 0 {
            m
        } else {
            1
        }
    }
}

impl<'t> G<'t> {
    fn for_seat(t: &'t WorldRead<'t>, me_handle: CpHandle, world: &'t crate::World) -> Option<Self> {
        let game = Seat::from_world(t, me_handle, world)?;
        Some(Self { session: game.me.player().ai_session().clone(), game })
    }

    fn id(&self) -> PlayerId {
        self.me.player_id()
    }
}
impl<'t> Seat<'t> {
    fn is_me(&self, p: &PlayerView<'_>) -> bool {
        p.key() == self.me.key()
    }
    /// `EETile::IsSeenBy`
    fn seen_for_strategy(&self, tile: &crate::world::TileView<'_>) -> bool {
        tile.visibility(self.me.player_id().index()) > 1 || self.me.sees_all()
    }
    /// `EETile::IsVisibleTo`
    fn visible(&self, tile: &crate::world::TileView<'_>) -> bool {
        tile.visibility(self.me.player_id().index()) > 0 || self.me.sees_all()
    }
    fn unit_seen(&self, u: &UnitView<'_>) -> bool {
        u.tile().is_some_and(|t| self.seen_for_strategy(&t))
    }
    fn players(&self, world: &crate::World) -> u64 {
        self.t.view_in(world).map_or(crate::ids::PlayerId::MAX_SLOTS as u64, |v| v.num_players())
    }
    pub(super) fn game_time_in(&self, world: &crate::World) -> u32 {
        self.t.view_in(world).map_or_else(|| world.saved_physics().game_time as u32, |v| v.game_time() as u32)
    }
    fn player_in<'w>(&self, world: &'w crate::World, slot: u64) -> Option<PlayerView<'w>>
    where
        't: 'w,
    {
        match self.t.view_in(world) {
            Some(_) => WorldView::from_world(world)?.player(slot as usize),
            None => PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot as usize)?),
        }
    }
    fn map_in<'w>(&self, world: &'w crate::World) -> Option<crate::world::MapView<'w>>
    where
        't: 'w,
    {
        match self.t.view_in(world) {
            Some(_) => WorldView::from_world(world)?.map(),
            None => crate::world::MapView::from_world(world),
        }
    }
}
impl<'t> G<'t> {
    fn tree(&self) -> Option<crate::ids::TechTreeId> {
        self.me.tech_tree_id()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The state of a player

/// Sets the computer player's AI id (making its next state when missing).
pub fn next_state_set_ai(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    ai: &[u8],
    sim_world: &mut crate::World,
) {
    Cp { owner, ctx: me }.notify(AssignAi(me, ai), sim_world);
}

/// `EECPNextIncome`: a resource index 0..4 got `amount`.
pub(crate) fn next_income_in(player: &crate::world::Player, index: i32, amount: i32) {
    if let Some(state) = LiveNext::existing(&player.computer().expect("computer player").objects) {
        state.apply(|s| s.income(index, amount));
    }
}

/// `EECPNextEventAdd`.
pub(crate) fn next_event_add_in(player: &crate::world::Player, event: StrategyEvent) {
    if let Some(state) = LiveNext::existing(&player.computer().expect("computer player").objects) {
        state.apply(|s| s.event_add(event));
    }
}

pub(super) fn record_tribute(world: &mut crate::World, me: CpHandle, sender: PlayerId, amount: i32) {
    let (_, objects) = me.select_in(world).expect("registered computer player");
    if let Some(state) = LiveNext::existing(objects) {
        let event = StrategyEvent::tribute(sender, amount);
        state.apply(|s| s.event_add(event));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The gather safety (EECPNextView.cpp's)

fn tower_look(world: &crate::World) -> impl FnMut(i32) -> (i32, Option<i32>) + '_ {
    move |id| {
        let u = super::next_scan::roster_unit(world, id);
        let range = shoot_range(u.as_ref());
        let half = u.as_ref().map(|u| u.class_in(world).map_or(0, |c| tile_size(&c) / 2));
        (range, half)
    }
}

/// `EECPNextSiteThreat`
fn site_threat(world: &crate::World, s: &NextState, x: i32, y: i32, now_only: bool) -> (i32, i32) {
    let mut unit = s.threat_near(x, y, now_only);
    let mut kind = if unit != 0 { BLOCKED_ENEMY_NEAR } else { BLOCKED_NONE };
    if unit == 0 && !now_only {
        unit = s.tower_at(x, y, TOWER_MARGIN, &mut tower_look(world));
        if unit != 0 {
            kind = BLOCKED_TOWER;
        }
    }
    (unit, kind)
}

/// `EECPNextRouteTower`
fn route_tower(world: &crate::World, g: &Seat<'_>, s: &NextState, x: i32, y: i32) -> i32 {
    if s.towers.is_empty() && s.seen.is_empty() {
        return 0;
    }
    let Some((tx, ty)) = g.town_tile() else { return 0 };
    let length = isqrt(d2(x, y, tx, ty));
    let mut d = ROUTE_STEP;
    while d < length {
        let px = tx.wrapping_add(x.wrapping_sub(tx).wrapping_mul(d) / length);
        let py = ty.wrapping_add(y.wrapping_sub(ty).wrapping_mul(d) / length);
        let tower = s.tower_at(px, py, ROUTE_MARGIN, &mut tower_look(world));
        if tower != 0 {
            return tower;
        }
        d += ROUTE_STEP;
    }
    0
}

/// `EECPNextBuildUnsafe`
fn build_unsafe(world: &crate::World, g: &Seat<'_>, s: &NextState, x: i32, y: i32) -> i32 {
    if s.tower_at(x, y, TOWER_MARGIN, &mut tower_look(world)) != 0 || route_tower(world, g, s, x, y) != 0 {
        return BLOCKED_TOWER;
    }
    if let Some((tx, ty)) = g.town_tile() {
        if d2(x, y, tx, ty) <= (BUILD_HOME * BUILD_HOME) as i64 {
            return BLOCKED_NONE;
        }
    }
    let (unit, kind) = site_threat(world, s, x, y, false);
    if unit != 0 {
        return kind;
    }
    if g.in_danger(x, y) {
        return BLOCKED_DANGER;
    }
    BLOCKED_NONE
}

/// `EECPNextSiteBlocked` -> (the reason, the unit id that causes it)
fn site_blocked(world: &crate::World, g: &Seat<'_>, s: &NextState, u: &UnitView<'_>) -> (i32, i32) {
    if !u.tile_in(world).is_some_and(|t| g.visible(&t)) {
        return (BLOCKED_UNEXPLORED, 0);
    }
    let (x, y) = xy(u);
    let home = s.is_home(u.id() as i32);
    let (cause, kind) = site_threat(world, s, x, y, home);
    if cause != 0 {
        return (kind, cause);
    }
    if home {
        return (BLOCKED_NONE, 0);
    }
    let cause = route_tower(world, g, s, x, y);
    if cause != 0 {
        return (BLOCKED_TOWER, cause);
    }
    if g.in_danger(x, y) {
        return (BLOCKED_DANGER, 0);
    }
    for j in 0..g.players(world) {
        let Some(o) = g.player_in(world, j) else { continue };
        if g.is_me(&o) || o.enemy(g.me.player_id().index()) != 0 {
            continue;
        }
        let Some((px, py)) = next_host::area_hull(world, o.key(), [x, y]) else {
            continue;
        };
        let dx = px.wrapping_sub(x) as i64;
        let dy = py.wrapping_sub(y) as i64;
        if dx * dx + dy * dy <= 100 {
            return (BLOCKED_AREA, 0);
        }
    }
    (BLOCKED_NONE, 0)
}

/// Count each living land citizen once per roster, keyed by its live gather target.
/// The counts are discarded before the next script order can change the goals.
#[derive(Default)]
pub(super) struct Assignments(BTreeMap<UnitHandle, i32>);

impl Assignments {
    pub(super) fn collect(world: &crate::World, me: PlayerView<'_>) -> Self {
        let mut counts = Self::default();
        for (u, c) in living(world, me) {
            if u.class_in(world).is_some_and(|k| k.category() == EEUnitCategory::kUnitCategoryLandCitizen)
                && c.active_goal_in(world).is_some_and(|(kind, _)| kind == Some(EEUnitGoalKind::kGoalGather))
            {
                let Some(resource) = crate::units::gather::resource_of_in(world, c.active_goal_id()) else { continue };
                if world.units().get_by_handle(resource).is_some() {
                    counts.add(resource);
                }
            }
        }
        counts
    }

    /// What [`Self::count`] and [`Self::has_room`] of this one resource need: a forage bush shares its patch's room.
    pub(super) fn for_resource(world: &crate::World, me: PlayerView<'_>, resource: UnitHandle) -> Self {
        let mut counts = Self::default();
        let Some(unit) = UnitView::from_world_handle(world, resource) else { return counts };
        if unit.class_in(world).is_some_and(|k| k.unit_type() == known::unit::RES_FORAGE_BUSH) {
            return Self::collect(world, me);
        }
        // The goals lie side by side in memory, the units do not. Often no goal names the resource.
        let goals: Vec<_> = crate::units::gather::goals_for(world, resource).collect();
        if goals.is_empty() {
            return counts;
        }
        for (u, c) in living(world, me) {
            if c.active_goal_id().is_some_and(|goal| goals.contains(&goal))
                && u.class_in(world).is_some_and(|k| k.category() == EEUnitCategory::kUnitCategoryLandCitizen)
            {
                counts.add(resource);
            }
        }
        counts
    }

    fn add(&mut self, handle: UnitHandle) {
        *self.0.entry(handle).or_default() += 1;
    }

    pub(super) fn count(&self, resource: UnitHandle) -> i32 {
        self.0.get(&resource).copied().unwrap_or(0)
    }

    pub(super) fn has_room(&self, world: &mut crate::World, me: CpHandle, limit: i32, resource: UnitHandle) -> bool {
        let (users, kind) = crate::units::gather_world::workers_and_type(world, Some(resource));
        if users >= limit || self.count(resource) >= limit {
            return false;
        }
        if kind != Some(known::unit::RES_FORAGE_BUSH) {
            return true;
        }
        // Only the first resource centre holding this patch counts.
        let Some(center) = me.centers(world).find(|c| c.units.contains(&resource)) else { return true };
        let mut patch = 0;
        for handle in center.units {
            let class = UnitView::from_world_handle(world, handle).and_then(|u| u.class_in(world));
            if class.is_some_and(|k| k.unit_type() == known::unit::RES_FORAGE_BUSH) {
                patch += self.count(handle);
            }
        }
        patch < PATCH_PLACES
    }
}

/// `EECPNextReadyDrops`: the player's finished drop sites (food: granaries too), x, y (the centre tile) and half
/// the size
#[derive(Default)]
struct Drops {
    regular: Vec<i32>,
    food: Vec<i32>,
}

fn ready_drops(world: &crate::World, me: PlayerView<'_>) -> Drops {
    let mut out = Drops::default();
    for (u, complex) in living(world, me) {
        let Some(c) = u.class_in(world) else { continue };
        let t = c.unit_type();
        if t != known::unit::B_TOWN_CENTER
            && t != known::unit::B_CAPITOL
            && t != known::unit::B_SETTLEMENT
            && t != known::unit::B_GRANARY
        {
            continue;
        }
        if !complex.is_built() || u.tile_in(world).is_none() {
            continue;
        }
        let half = tile_size(&c) / 2;
        let (x, y) = xy(&u);
        let entry = [x.wrapping_add(half), y.wrapping_add(half), half];
        out.food.extend_from_slice(&entry);
        if t != known::unit::B_GRANARY {
            out.regular.extend_from_slice(&entry);
        }
    }
    out
}

/// The resource section and its trace use the same ordered centres and
/// finished drop sites. Any placement captures happen after this read.
fn resources_in(
    world: &crate::World,
    player: PlayerView<'_>,
    me: CpHandle,
) -> (Drops, Vec<crate::ai::next_resources::Center>) {
    (ready_drops(world, player), me.centers(world).collect())
}

/// `EECPNextDropIn`
fn drop_in(drops: &[i32], x: i32, y: i32, slack: i32) -> bool {
    drops.as_chunks::<3>().0.iter().any(|d| {
        let reach = DROP_REACH + slack + d[2];
        d2(x, y, d[0], d[1]) <= (reach as i64) * (reach as i64)
    })
}

/// `EECPNextUpdateHome`
fn update_home(world: &crate::World, me: CpHandle, town: Option<(i32, i32)>, s: &mut NextState) {
    let Some((tx, ty)) = town else {
        s.home.clear();
        return;
    };
    const WANTED: [bool; 5] = [true, false, true, true, true];
    let mut found: [Vec<(i64, i32)>; 5] = Default::default();
    for center in me.centers(world) {
        for h in center.units {
            let Some(u) = UnitView::from_world_handle(world, h) else { continue };
            let r = u.resource_type().stock_index();
            if !(0..5).contains(&r)
                || !WANTED[r as usize]
                || u.resource_amount() <= 0
                || u.tile_in(world).is_none()
                || u.tile_xy().is_none()
            {
                continue;
            }
            if r == 0 && u.class_in(world).map(|c| c.unit_type()) != Some(known::unit::RES_FORAGE_BUSH) {
                continue;
            }
            let (x, y) = xy(&u);
            let d = d2(x, y, tx, ty);
            if d <= (HOME_RANGE * HOME_RANGE) as i64 {
                found[r as usize].push((d, u.id() as i32));
            }
        }
    }
    s.set_home(found);
}

// ---------------------------------------------------------------------------------------------------------------
// The forests by the town

/// `EECPNextSortForests`
fn sort_forests(now: u32, s: &mut NextState, town: (i32, i32), forests: &next_host::Forests<'_>) {
    if !s.forests.is_empty()
        && s.forests_x == town.0
        && s.forests_y == town.1
        && now >= s.forests_time
        && now - s.forests_time < 60000
    {
        return;
    }
    s.forests.clear();
    s.forests_x = town.0;
    s.forests_y = town.1;
    s.forests_time = now;
    let mut order: Vec<(i64, u16)> = Vec::new();
    for i in 0..forests.len() {
        let Some(id) = forests.id(i) else { continue };
        let (px, py) = forests.point(i as u16, town.0, town.1, true);
        order.push((d2(px, py, town.0, town.1), id));
    }
    order.sort_by_key(|o| o.0); // stable
    s.forests.extend(order.iter().map(|o| o.1));
}

/// `EECPNextTreeAt`
fn tree_at<'w>(
    world: &'w crate::World,
    map: crate::world::MapView<'w>,
    x: i32,
    y: i32,
    with_wood: bool,
) -> Option<UnitView<'w>> {
    let tile = map.tile(x as i64, y as i64)?;
    tile.units_in(world).flatten().find(|u| {
        u.class_in(world).is_some_and(|c| class_resource(&c) == ResourceType::WOOD)
            && (!with_wood || u.resource_amount() > 0)
    })
}

/// `EECPNextForestTarget`
fn forest_target<'w>(
    world: &'w crate::World,
    map: crate::world::MapView<'w>,
    now: u32,
    center: (i32, i32),
    s: &mut NextState,
) -> Option<UnitView<'w>> {
    let forests = next_host::Forests::new(world);
    sort_forests(now, s, center, &forests);
    for &id in &s.forests {
        if forests.id(id as usize).is_none() {
            continue;
        }
        let (px, py) = forests.point(id, center.0, center.1, false);
        if let Some(t) = tree_at(world, map, px, py, false) {
            return Some(t);
        }
    }
    None
}

/// `EECPNextWoodTarget`
fn wood_target<'t>(
    world: &'t crate::World,
    map: crate::world::MapView<'t>,
    me: PlayerView<'t>,
    s: &NextState,
    town: (i32, i32),
    first: Option<UnitView<'t>>,
) -> Option<UnitView<'t>> {
    let drops = ready_drops(world, me).regular;
    if let Some(t) = first {
        let (x, y) = xy(&t);
        if drop_in(&drops, x, y, WOOD_SLACK) {
            return Some(t);
        }
    }
    let mut order: Vec<(i64, usize)> =
        (0..drops.len() / 3).map(|k| (d2(drops[3 * k], drops[3 * k + 1], town.0, town.1), 3 * k)).collect();
    order.sort();
    let forests = next_host::Forests::new(world);
    for &(_, d) in &order {
        let (dx, dy) = (drops[d], drops[d + 1]);
        let reach = DROP_REACH + WOOD_SLACK + drops[d + 2];
        let mut best: Option<UnitView<'t>> = None;
        let mut best_d = 0i64;
        for &id in &s.forests {
            if forests.id(id as usize).is_none() {
                continue;
            }
            let (px, py) = forests.point(id, dx, dy, false);
            let dist = d2(px, py, dx, dy);
            if dist > (reach as i64) * (reach as i64) || (best.is_some() && dist >= best_d) {
                continue;
            }
            if let Some(u) = tree_at(world, map, px, py, true) {
                best = Some(u);
                best_d = dist;
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------
// The army's scan (EECPNextArmy.cpp's)

/// `EECPNextScan`: what the player sees now and remembers
fn scan(world: &crate::World, g: &Seat<'_>, s: &mut NextState, now: i32) {
    let me = g.me;
    let seen = |tile: crate::world::TileView<'_>| tile.visibility(me.player_id().index()) > 1 || me.sees_all();
    s.scan_begin();
    let mut army = [(0i64, 0i64, 0 as i32); 64];
    for p in 1..g.players(world).min(64) {
        let Some(o) = g.player_in(world, p) else { continue };
        if o.key() == me.key() || me.enemy(o.id() as usize) == 0 || o.observer() {
            continue;
        }
        for (u, c) in living(world, o) {
            if !u.tile_in(world).is_some_and(seen)
                || u.stats().is_none()
                || world.units().key_of_opt(c.complex_fields().container).is_some()
            {
                continue;
            }
            let Some(k) = u.class_in(world) else { continue };
            let kind = if is_building(&k) {
                if is_tower(&k) {
                    Some(SeenKind::Tower)
                } else if !k.wall() {
                    Some(SeenKind::Building)
                } else {
                    None
                }
            } else if k.category() == EEUnitCategory::kUnitCategoryLandCitizen {
                Some(SeenKind::Citizen)
            } else if k.category() == EEUnitCategory::kUnitCategoryNavalCitizen {
                Some(SeenKind::Boat)
            } else if soldier_class(&u, &k) {
                Some(SeenKind::Soldier)
            } else if domains(&k).has(Domains::SEA) && armed(&u) {
                Some(SeenKind::Ship)
            } else {
                None
            };
            let Some(kind) = kind else { continue };
            let (x, y) = xy(&u);
            let seen = Seen {
                unit: u.id() as i32,
                player: p as i32,
                x,
                y,
                kind,
                hit_points: hp(&u),
                strength: if matches!(kind, SeenKind::Soldier | SeenKind::Tower | SeenKind::Ship) {
                    strength(&u)
                } else {
                    0
                },
                continent: if matches!(kind, SeenKind::Soldier | SeenKind::Citizen) {
                    crate::astar::world_view::search_terrain(world)
                        .map_or(0, |cm| cm.unit_region_id_in(world, Some(u.key()), PathRegion::LandMass))
                } else {
                    0
                },
            };
            s.seen.push(seen);
            match kind {
                SeenKind::Soldier => {
                    let a = &mut army[p as usize];
                    a.0 += x as i64;
                    a.1 += y as i64;
                    a.2 += 1;
                }
                SeenKind::Citizen | SeenKind::Boat => s.note_gatherer(p as i32, x, y, now),
                SeenKind::Tower => s.note_tower(p as i32, x, y, now, seen.unit),
                SeenKind::Building | SeenKind::Ship => {}
            }
        }
    }
    s.scan_end(now, &army, &mut |x, y| g.map_in(world).and_then(|m| m.tile(x as i64, y as i64)).is_none_or(seen));
}

/// `EECPNextArmyView`: the free soldiers and the enemies' army fields
fn army_view(world: &crate::World, me: PlayerView<'_>, s: &NextState, v: &mut View) {
    let key = me.player().computer().and_then(|cp| cp.objects.units_state);
    v.free_soldiers = 0;
    v.free_strength = 0;
    for (u, _) in living(world, me) {
        if !u.class_in(world).is_some_and(|k| soldier_class(&u, &k)) {
            continue;
        }
        let held =
            key.and_then(|key| world.ai_units_states().get(key)).is_some_and(|s| s.held.contains(&(u.id() as i32)));
        if !held {
            v.free_soldiers += 1;
            v.free_strength = v.free_strength.wrapping_add(strength(&u));
        }
    }
    for e in v.enemies.iter_mut() {
        let p = e.player;
        e.towers = s.towers_of(p);
        let in_range = p > 0 && p < 64;
        e.citizens_seen = if in_range { s.seen_citizens[p as usize] } else { 0 };
        e.citizen_x = -1;
        e.citizen_y = -1;
        if let Some((x, y)) = s.best_spot(p, None) {
            e.citizen_x = x;
            e.citizen_y = y;
        }
        e.army_x = if in_range { s.army_x[p as usize] } else { -1 };
        e.army_y = if in_range { s.army_y[p as usize] } else { -1 };
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The view (EECPNextBuildView)

struct Place {
    x: i32,
    y: i32,
    reach: i32,
    strength: i32,
}

/// Owned inputs needed after the player lists have been released.
struct Roster {
    assignments: Assignments,
    built: BTreeMap<ClassId, i32>,
    in_production: BTreeMap<ClassId, i32>,
    drops: Vec<Place>,
    food_drops: Vec<Place>,
    towers: Vec<Place>,
    enemy_soldiers: Vec<Place>,
}

/// Compare the player's queues, gather goals and military with every visible
/// enemy under one borrow. No unit, class or technology link escapes the walk.
fn roster(world: &crate::World, g: &Seat<'_>, town: Option<(i32, i32)>, s: &mut NextState, v: &mut View) -> Roster {
    let me = g.me;
    let tree = me.tech_tree_id();
    let now = v.time as u32;
    let (town_x, town_y) = (v.town_x, v.town_y);
    // the player's own units: citizens, boats, buildings, soldiers, drop sites and towers
    let mut assignments = Assignments::default();
    let mut buildings: BTreeMap<ClassId, next_value::Buildings> = BTreeMap::new();
    let mut soldiers: BTreeMap<ClassId, Soldiers> = BTreeMap::new();
    let mut in_production: BTreeMap<ClassId, i32> = BTreeMap::new();
    let mut built: BTreeMap<ClassId, i32> = BTreeMap::new();
    let (mut drops, mut food_drops, mut towers) = (Vec::new(), Vec::new(), Vec::new());
    // Reuse the ordinary roster scan only while a traced raid is waiting
    // for help. Keep positions out of the script view and saved state.
    let waiting = trace_on(&world.ai_session)
        && with_losses(world, me.player_id(), v.time, |l| l.incidents.iter().any(|i| i.waiting(v.time)));
    let mut guards = Vec::new();
    for (u, c) in living(world, me) {
        let Some(k) = u.class_in(world) else { continue };
        // Resolve the queue against the same store as the building. Epoch
        // advances occupy a queue slot but never count toward unit totals.
        if let Some(tree) = tree.filter(|_| is_building(&k) && c.is_built()) {
            let store = world.tech();
            for entry in &c.complex_fields().build_queue {
                let id = entry.technology;
                if world.tech().is_epoch_id(id) {
                    continue;
                }
                let data = store.tree_get(tree, id).and_then(|node| store.node_data(node));
                if let Some(made) = data.filter(|data| data.fields.makes_unit).and_then(|data| data.fields.unit_class) {
                    *in_production.entry(made).or_default() += 1;
                }
            }
        }

        let t = k.unit_type();
        let category = k.category();
        if category == EEUnitCategory::kUnitCategoryLandCitizen {
            v.citizens += 1;
            let goal = c.active_goal_in(world);
            let target = super::next_scan::citizen_target(world, &c);
            let hunting = target.and_then(|t| t.class_in(world)).is_some_and(|k| k.family() == known::family::ANIMAL);
            let resource = target.filter(|_| goal.is_some_and(|g| g.0 == Some(EEUnitGoalKind::kGoalGather)));
            if let Some(target) = resource {
                assignments.add(target.key());
            }
            let r = match &resource {
                Some(r) => r.resource_type().stock_index(),
                None if hunting => 0,
                None => -1,
            };
            if (0..5).contains(&r) {
                v.gatherers[r as usize] += 1;
            } else if goal.is_none() {
                v.idle += 1;
            }
            if hunting {
                v.hunters += 1;
            }
        } else if category == EEUnitCategory::kUnitCategoryNavalCitizen {
            v.boats += 1;
        }
        if is_building(&k) {
            let e = buildings.entry(t).or_default();
            e.unit_type = t;
            if c.is_built() {
                e.finished += 1;
                *built.entry(t).or_default() += 1;
                let queue = c.build_queue_len() as i32;
                if queue > 0 {
                    e.busy += 1;
                }
                e.queue += queue;
            } else {
                e.unfinished += 1;
            }
            let half = tile_size(&k) / 2;
            let (x, y) = xy(&u);
            let place = || Place { x: x.wrapping_add(half), y: y.wrapping_add(half), reach: half, strength: 0 };
            let ut = k.unit_type();
            if matches!(ut, known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL | known::unit::B_SETTLEMENT) {
                drops.push(place());
                food_drops.push(place());
            } else if ut == known::unit::B_GRANARY {
                food_drops.push(place());
            }
            if is_tower(&k) {
                towers.push(place());
            }
        } else if soldier_class(&u, &k) {
            if waiting && world.units().key_of_opt(c.complex_fields().container).is_none() {
                guards.extend(u.rts_fields().tile_xy);
            }
            let e = soldiers.entry(t).or_default();
            e.unit_type = t;
            e.count += 1;
            e.strength = e.strength.wrapping_add(strength(&u));
            v.army_count += 1;
            v.army_strength = v.army_strength.wrapping_add(strength(&u));
        }
    }
    if !guards.is_empty() {
        with_losses(world, me.player_id(), v.time, |l| {
            for incident in &mut l.incidents {
                incident.observe(v.time, &guards);
            }
        });
    }
    v.buildings = buildings.into_values().collect();
    v.soldiers = soldiers.into_values().collect();

    // other players' units the player sees now: the threats near the town, the scouting
    let mut threats: BTreeMap<i32, Threat> = BTreeMap::new();
    let mut enemy_soldiers = Vec::new();
    let range = v.claim_range;
    for p in 1..g.players(world).min(64) {
        let Some(o) = g.player_in(world, p) else { continue };
        if o.key() == me.key() || me.enemy(o.id() as usize) == 0 || o.observer() {
            continue;
        }
        let (mut seen, mut seen_strength) = (0 as i32, 0 as i32);
        let mut any = false;
        for (u, _) in living(world, o) {
            if !u.tile_in(world).is_some_and(|tile| tile.visibility(me.player_id().index()) > 1 || me.sees_all()) {
                continue;
            }
            any = true;
            let class = u.class_in(world);
            let t = class.map(|c| c.unit_type());
            let (x, y) = xy(&u);
            if matches!(t, Some(known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL)) {
                s.seen_town_x[p as usize] = x;
                s.seen_town_y[p as usize] = y;
            }
            if !class.is_some_and(|k| soldier_class(&u, &k)) {
                continue;
            }
            let st = strength(&u);
            seen += 1;
            seen_strength = seen_strength.wrapping_add(st);
            enemy_soldiers.push(Place { x, y, reach: 0, strength: st });
            if town.is_none() {
                continue;
            }
            let dd = d2(x, y, town_x, town_y);
            if dd > (range as i64) * (range as i64) {
                continue;
            }
            let th = threats.entry(p as i32).or_default();
            let distance = isqrt(dd);
            if th.count == 0 || distance < th.distance {
                th.x = x;
                th.y = y;
                th.distance = distance;
            }
            th.player = p as i32;
            th.count += 1;
            th.strength = th.strength.wrapping_add(st);
        }
        if any {
            s.last_seen[p as usize] = now;
        }
        if seen > 0 {
            s.seen_army[p as usize] = seen;
            s.seen_strength[p as usize] = seen_strength;
        }
        let epoch = o.tech_tree_in(world).map_or(0, |tree| tree.current_epoch() as i32);
        v.enemies.push(Enemy {
            player: p as i32,
            epoch,
            era: world.tech().era_number(epoch),
            seen_army: s.seen_army[p as usize],
            seen_strength: s.seen_strength[p as usize],
            last_seen: s.last_seen[p as usize] as i32,
            town_x: s.seen_town_x[p as usize],
            town_y: s.seen_town_y[p as usize],
            ..Default::default()
        });
    }
    for th in threats.into_values() {
        v.threat_strength = v.threat_strength.wrapping_add(th.strength);
        v.threats.push(th);
    }

    Roster { assignments, built, in_production, drops, food_drops, towers, enemy_soldiers }
}

use crate::ai::units_bind::tech_ops::Price;

/// Only owned roster facts survive a placement query or a TCST callback.
/// Resolve live unit and technology handles afresh in each World edit.
struct ViewInputs {
    epochs: i32,
    pending: Option<TechnologyId>,
    town: Option<(i32, i32)>,
    tree: Option<crate::ids::TechTreeId>,
    saved: &'static str,
    roster: Roster,
    ready: Drops,
    centers: Vec<crate::ai::next_resources::Center>,
}

struct ViewPrices {
    first: Option<Price>,
    second: Option<Price>,
    missing: Option<i32>,
    candidates: Vec<(Price, ClassCost)>,
}

impl ViewPrices {
    fn record(self, v: &mut View) {
        let Self { first, second, missing, candidates } = self;
        if let Some(p) = first {
            v.next_epoch_cost = p.paid();
        }
        if let Some(n) = missing {
            v.sol_missing = n;
        }
        if let Some(p) = second {
            v.epoch2_cost = p.paid();
        }
        for (price, mut cost) in candidates {
            cost.cost = price.paid();
            v.costs.push(cost);
        }
    }
}

impl ViewInputs {
    /// Visit centres in order, including the fallback tile search and its
    /// capture before the next centre or price query.
    fn sites_in(&self, world: &crate::World, g: &G<'_>, s: &NextState, v: &mut View, limit: i32) {
        let town = self.town;
        let (town_x, town_y) = (v.town_x, v.town_y);
        let Roster { assignments, drops, food_drops, towers, enemy_soldiers, .. } = &self.roster;
        let Drops { regular: ready, food: ready_food } = &self.ready;
        let centers = &self.centers;
        while let Some(center) = centers.get(v.sites.len()) {
            let k = v.sites.len();
            let units: Vec<UnitView<'_>> =
                center.units.iter().filter_map(|&h| UnitView::from_world_handle(world, h)).collect();
            let mut site = Site { index: k as i32, resource: -1, x: -1, y: -1, ..Default::default() };
            site.id = if let Some(u) = units.first() {
                u.id() as i32
            } else if let Some(u) = UnitView::from_world_handle(world, center.main) {
                -(u.id() as i32)
            } else {
                -(k as i32) - 1
            };
            let mut counts = [0 as i32; 5];
            for u in &units {
                let r = u.resource_type().stock_index();
                if resource_left(world, u) && (0..5).contains(&r) {
                    counts[r as usize] += 1;
                    if s.is_home(u.id() as i32) {
                        site.home = 1;
                    }
                }
            }
            site.holds = counts;
            for r in 0..5 {
                if counts[r] > 0 && (site.resource < 0 || counts[r] > counts[site.resource as usize]) {
                    site.resource = r as i32;
                }
            }
            site.claimed = i32::from(center.active);
            if site.resource >= 0 {
                for u in &units {
                    if !resource_left(world, u) || u.resource_type().stock_index() != site.resource {
                        continue;
                    }
                    if site.units == 0 {
                        (site.x, site.y) = xy(u);
                        site.patch =
                            (u.class_in(world).map(|c| c.unit_type()) == Some(known::unit::RES_FORAGE_BUSH)) as i32;
                        (site.blocked, site.cause) = site_blocked(world, g, s, u);
                    }
                    site.units += 1;
                    site.amount = site.amount.wrapping_add(u.resource_amount() as i32);
                    site.workers += assignments.count(u.key());
                }
                site.capacity = site.units.wrapping_mul(limit);
                if site.patch != 0 && site.capacity > PATCH_PLACES {
                    site.capacity = PATCH_PLACES;
                }
                site.room = (site.capacity - site.workers).max(0);
            } else {
                let t = crate::cp::place_game::strategy_center(world, g.me_handle.0, k);
                site.x = t[0];
                site.y = t[1];
            }
            if site.x >= 0 && site.y >= 0 {
                if let Some(map) = g.map_in(world) {
                    site.explored = map.tile(site.x as i64, site.y as i64).is_some_and(|t| g.visible(&t)) as i32;
                }
            }
            for u in &units {
                let r = u.resource_type().stock_index();
                if !resource_left(world, u) || !(0..5).contains(&r) {
                    continue;
                }
                let r = r as usize;
                let (ux, uy) = xy(u);
                if site.ready[r] == 0 && drop_in(if r == 0 { ready_food } else { ready }, ux, uy, DROP_SLACK) {
                    site.ready[r] = 1;
                }
                let list = if r == 0 { food_drops } else { drops };
                for d in list {
                    if site.drop[r] != 0 {
                        break;
                    }
                    let reach = DROP_REACH + DROP_SLACK + d.reach;
                    if d2(ux, uy, d.x, d.y) <= (reach as i64) * (reach as i64) {
                        site.drop[r] = 1;
                    }
                }
            }
            site.distance = if town.is_some() { isqrt(d2(site.x, site.y, town_x, town_y)) } else { 0 };
            let list = if site.resource == 0 { food_drops } else { drops };
            for d in list {
                if site.has_drop != 0 {
                    break;
                }
                let reach = DROP_REACH + d.reach;
                site.has_drop = (d2(site.x, site.y, d.x, d.y) <= (reach as i64) * (reach as i64)) as i32;
            }
            for t in towers {
                if site.has_tower != 0 {
                    break;
                }
                site.has_tower = (d2(site.x, site.y, t.x, t.y) <= (TOWER_RANGE * TOWER_RANGE) as i64) as i32;
            }
            for e in enemy_soldiers {
                if d2(site.x, site.y, e.x, e.y) <= (SITE_DANGER_RANGE * SITE_DANGER_RANGE) as i64 {
                    site.danger = site.danger.wrapping_add(e.strength);
                }
            }
            if g.in_danger(site.x, site.y) {
                site.danger += 1;
            }
            v.site_units.push(units.iter().filter(|u| resource_left(world, u)).map(|u| u.id() as i32).collect());
            v.sites.push(site);
        }
    }

    /// Resolve all producer and epoch prices after the final uninterrupted
    /// site scan.
    fn prices_in(&self, world: &crate::World, me: CpHandle, current: i32, epoch_end: i32) -> Option<ViewPrices> {
        let tr = self.tree?;
        let epochs = self.epochs;
        let Roster { built, in_production, .. } = &self.roster;
        let player = world.player_by_handle(me.0).expect("registered computer player");
        let store = world.tech();
        let tree = store.tree_fields(tr);
        let next = current + 1;
        let count = tree.epochs().len() as i64;
        let (first, second) = if next < epochs && i64::from(next) < count && current < epoch_end {
            let second = if next + 1 < epochs && i64::from(next + 1) < count && next < epoch_end {
                tree.epoch(i64::from(next) + 1)
            } else {
                None
            };
            (tree.epoch(i64::from(next)), second)
        } else {
            (None, None)
        };
        let price = |id| {
            let node = store.tree_get(tr, store.node_data(id)?.fields.id)?;
            Some(Price::prepare(world, player, node, Some(known::unit::B_TOWN_CENTER)))
        };
        let missing = first.map(|id| {
            let f = store.fields(id);
            ((i64::from(f.required_sol) - i64::from(f.current_sol)) as i32).max(0)
        });
        let first = first.and_then(price);
        let second = second.and_then(price);
        let mut candidates = Vec::new();
        for (c, node) in world.available_units(player, tr) {
            let Some(class) = ClassView::from_world(world, c) else { continue };
            let Some(data) = store.node_data(node) else { continue };
            let cf = &class.unit_class().fields;
            let producers = data.unit_classes();
            let cost = ClassCost {
                unit_type: c,
                building: is_building(&class) as i32,
                military: crate::ai::military::military_class(
                    class.category(),
                    class.unit_type(),
                    cf.max_velocity,
                    cf.is_projectile,
                ) as i32,
                producer: producers.first().copied(),
                producers: producers.iter().filter_map(|&p| built.get(&p)).sum(),
                in_production: in_production.get(&c).copied().unwrap_or(0),
                counts_toward_epoch: data.fields.counts_toward_epoch as i32,
                ..Default::default()
            };
            candidates.push((Price::prepare(world, player, node, Some(c)), cost));
        }

        Some(ViewPrices { first, second, missing, candidates })
    }

    fn finish_in(&self, world: &crate::World, g: &G<'_>, s: &mut NextState, v: &mut View) {
        let town = self.town;
        let (town_x, town_y) = (v.town_x, v.town_y);
        // §8.35: the game near the town, the hunters, and the forest edge the wood gatherers go to
        v.wood_x = -1;
        v.wood_y = -1;
        if let (Some(_), Some(gaia)) = (town, g.player_in(world, 0)) {
            let reach = next_value::CLAIM_RANGE.max(HUNT_RANGE);
            // the units on the tiles around the town: an animal stands on one tile, so in one region
            let regions = g.map_in(world).and_then(|map| map.unit_regions_ref());
            let near = regions
                .into_iter()
                .flat_map(|r| r.under([town_x - reach, town_y - reach, town_x + reach, town_y + reach]));
            let game = near.filter_map(|unit| UnitView::from_world_handle(world, unit)).filter(|a| {
                // the unit's own fields first, then its class and tile
                let (x, y) = xy(a);
                a.resource_type() == ResourceType::FOOD
                    && a.resource_amount() > 0
                    && hp(a) > 0
                    && a.player_in(world).is_some_and(|p| p.key() == gaia.key())
                    && d2(x, y, town_x, town_y) <= (reach as i64) * (reach as i64)
                    && a.class_in(world).is_some_and(|c| c.family() == known::family::ANIMAL)
                    && attack(a).unwrap_or(0.0) == 0.0
                    && a.tile_in(world).is_some_and(|t| g.visible(&t))
                    && site_blocked(world, g, s, a).0 <= BLOCKED_UNEXPLORED
            });
            v.hunt = game.take(HUNT_MAX as usize).count() as i32;
        }
        if let (Some(town), Some(map)) = (town, g.map_in(world)) {
            let first = forest_target(world, map, g.game_time_in(world), town, s);
            v.wood_ready = wood_target(world, map, g.me, s, town, first).is_some() as i32;
            if let Some(t) = first {
                if t.tile_in(world).is_some() {
                    (v.wood_x, v.wood_y) = xy(&t);
                    v.wood_distance = isqrt(d2(v.wood_x, v.wood_y, town_x, town_y));
                    for d in &self.roster.drops {
                        if v.wood_drop != 0 {
                            break;
                        }
                        let reach = DROP_REACH + d.reach;
                        v.wood_drop = (d2(v.wood_x, v.wood_y, d.x, d.y) <= (reach as i64) * (reach as i64)) as i32;
                    }
                }
            }
        }

        v.events.clone_from(&s.events);
        army_view(world, g.me, s, v);
    }
}

/// The turn owns strategy progress between callbacks. Only script inputs
/// and the admitted player identity survive a pause, never a World borrow.
pub(crate) struct Strategy<'t> {
    catalog: &'t [crate::ai::manifest::Entry],
    progress: ViewProgress,
    owner: &'t dyn crate::world::game_hooks::GameWorld,
    token: &'t WorldRead<'t>,
    me: CpHandle,
    id: PlayerId,
    begin: bool,
    view: View,
    inputs: Option<ViewInputs>,
    epoch_end: i32,
    limit: Option<i32>,
    priced: bool,
    next: Option<std::ops::ControlFlow<ViewPrices, Step>>,
}

enum Step {
    Flee(reflex::Flight),
    Population { epochs: i32 },
    TraceEvents,
    TraceView(u32),
    Done,
}

enum ViewProgress {
    Scan,
    Commit,
    Plan,
    Ready(ScriptTurn),
}

impl<'t> Strategy<'t> {
    pub(crate) fn new(scripts: ScriptInputs<'t>, me: CpHandle, world: &crate::World) -> Option<Self> {
        if matches!(scripts.source, VmSource::Game(_)) {
            scripts.world.view_in(world)?;
        }
        let id = PlayerView::from_world_handle(world, me.0)?.player_id();
        Some(Self {
            catalog: scripts.catalog,
            progress: ViewProgress::Scan,
            id,
            owner: scripts.owner,
            token: scripts.world,
            me,
            begin: true,
            view: View::default(),
            inputs: None,
            epoch_end: 0,
            limit: None,
            priced: false,
            next: None,
        })
    }

    /// Start in the same edit as the classic player's bookkeeping. Resolve
    /// the strategy state afresh on every continuation after a callback.
    pub(crate) fn advance_in(&mut self, world: &mut crate::World, session: &Session, time: u32) {
        use std::ops::ControlFlow::{Break, Continue};
        let me = self.me;
        let v = &mut self.view;
        debug_assert!(self.next.is_none());
        // Resume after incident tracing. Capture the epoch sampled with the
        // roster, then read stock and population before visiting any sites.
        if let Some(facts) = self.inputs.as_ref().filter(|_| self.limit.is_none()) {
            crate::cp::player_game::record_pending_epoch(world, session, me, facts.pending);
            v.advancing = i32::from(facts.pending.is_some());
            let caps: [i32; 7] = world.player_by_handle(me.0).expect("registered player").saved.resource_caps;
            v.stock.copy_from_slice(&ResourceType::STOCKED.map(|r| caps[r.index()]));
            (v.population, v.population_cap) = crate::cp::player_game::strategy_population(world, me);
            self.limit = Some(G::for_seat(self.token, me, world).expect("registered player").mining_limit());
        }
        if self.inputs.is_none() && std::mem::take(&mut self.begin) {
            let now = self
                .token
                .view_in(world)
                .map_or_else(|| world.saved_physics().game_time as u32, |v| v.game_time() as u32);
            let zones = me.begin_strategy(world, time, now);
            let g = &G::for_seat(self.token, me, world).expect("registered player");
            if let Some(flight) = reflex::flight_in(world, g, zones) {
                self.next = Some(Continue(Step::Flee(flight)));
                return;
            }
        }
        let (_, state, world) = LiveNext::for_player(world, me);
        self.next = Some(state.apply(|s| {
            if let Some(facts) = &self.inputs {
                let g = &G::for_seat(self.token, me, world).expect("registered player");
                if matches!(self.progress, ViewProgress::Scan) {
                    if !self.priced {
                        facts.sites_in(world, g, s, v, self.limit.expect("population counted"));
                        if let Some(prices) = facts.prices_in(world, me, v.epoch, self.epoch_end) {
                            return Break(prices);
                        }
                    }
                    facts.finish_in(world, g, s, v);
                    self.progress = ViewProgress::Commit;
                    // Tracing sites can look up units. Release the world and
                    // finish event traces before discarding the live events.
                    if trace_on(session) && (!v.events.is_empty() || v.time as u32 % 60000 < 1000) {
                        return Continue(Step::TraceEvents);
                    }
                }
                if matches!(self.progress, ViewProgress::Commit) {
                    s.events.clear();
                    s.ring_step();
                    self.progress = ViewProgress::Plan;
                    if trace_on(session) && time % 30000 < 1000 {
                        return Continue(Step::TraceView(time));
                    }
                }
                // The view sampled its ID before captures. Reuse the current
                // controller, taking the interpreter out before any Lua call.
                let plan = s.plan_script(session, self.id, world.ai_game_seed, self.catalog);
                self.progress = ViewProgress::Ready(ScriptTurn::prepare(s, plan));
                return Continue(Step::Done);
            }
            let g = &G::for_seat(self.token, me, world).expect("registered player");
            let saved = scope(world, "next");
            let tree = g.tree();
            let now = g.game_time_in(world);
            let town = g.town_tile();
            v.time = now as i32;
            (v.town_x, v.town_y) = town.unwrap_or((-1, -1));
            v.claim_range = next_value::CLAIM_RANGE;
            scan(world, g, s, now as i32);
            s.update_threats(now as i32);
            update_home(world, me, town, s);
            let store = world.tech();
            let current = tree.and_then(|id| store.tree(id)).map_or(0, |t| t.current_epoch as i32);
            let own = roster(world, g, town, s, v);
            let (drops, centers) = resources_in(world, g.me, me);
            v.epoch_start = s.epoch_start as i32;
            v.income = std::array::from_fn(|i| s.income_last(i));
            v.income_total = s.income_total;
            v.epoch = current;
            v.era = store.era_number(current);
            v.epoch_count = store.epoch_count();
            let epochs = store.epoch_count();
            if g.t.header().is_none() {
                self.epoch_end = world.standalone_options.as_ref().map_or_else(
                    || tree.and_then(|id| store.tree(id)).expect("admitted strategy tree").end_epoch,
                    |options| options.epoch_end,
                );
            }
            let pending = crate::cp::events::pending_epoch(world, g.me.player());
            self.inputs = Some(ViewInputs { town, tree, saved, epochs, pending, roster: own, ready: drops, centers });
            Continue(Step::Population { epochs })
        }));
    }

    /// Complete one external action after the scheduler has left World.
    /// The engine may start Lua only when the final army scan is ready.
    pub(crate) fn issue(&mut self, cp: &crate::cp::player_game::Cp<'_>, sim_world: &mut crate::World) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        let next = self.next.take().expect("advanced strategy");
        let me = self.me;
        let v = &mut self.view;
        if let Continue(Step::Flee(flight)) = next {
            flight.issue(self.owner, me, sim_world);
            return false;
        }
        let g = &G::for_seat(self.token, me, sim_world).expect("registered player");
        match next {
            Continue(Step::Flee(_)) => unreachable!(),
            Continue(Step::Population { epochs }) => {
                trace_incidents(sim_world, me, g.id(), v.time);
                if let Some(view) = g.t.view_in(sim_world) {
                    self.epoch_end = view.game_options().get().epoch_end;
                }
                v.player = g.id().raw().into();
                v.last_epoch = self.epoch_end.min(epochs - 1);
            }
            Break(prices) => {
                prices.record(v);
                self.priced = true;
            }
            Continue(Step::TraceEvents) => {
                if v.time as u32 % 60000 < 1000
                    && g.session.switches_for(cp.ctx.data.clone()).experiment(g.id(), "sitetrace")
                {
                    trace_sites(sim_world, g, v);
                }
                trace_events(sim_world, &g.session, me, v);
            }
            Continue(Step::TraceView(time)) => trace_view(sim_world, &g.session, me, time, v),
            Continue(Step::Done) => return true,
        }

        false
    }

    /// The caller closes the trace scope after sampling this turn's activity.
    pub(crate) fn finish(self, session: &Arc<Session>, scripts: ScriptInputs<'_>, host: &dyn TickHost) -> &'static str {
        let Self { me, id, view, inputs, progress, .. } = self;
        let ViewProgress::Ready(turn) = progress else { unreachable!("unprepared strategy") };
        let saved = inputs.expect("completed strategy").saved;
        strategy_step(session, me, id, view, scripts, turn, host);
        saved
    }
}

/// TEST ONLY (EE_AI_EXP sitetrace): one line a minute for each site the gatherers would pass over but for being out
/// of sight
fn trace_sites(world: &crate::World, g: &G<'_>, v: &View) {
    const REASONS: [&str; 6] = ["ok", "unexplored", "enemy_near", "danger", "area", "tower"];
    const NAMES: [&str; 5] = ["food", "wood", "stone", "gold", "iron"];
    for site in &v.sites {
        if site.resource < 0 || site.blocked < BLOCKED_ENEMY_NEAR || site.blocked > BLOCKED_TOWER {
            continue;
        }
        let head = format!(
            "site={} res={} d={} claimed={} home={} blocked={}",
            site.index + 1,
            NAMES[site.resource as usize],
            site.distance,
            site.claimed,
            site.home,
            REASONS[site.blocked as usize]
        );
        let cause = if site.cause != 0 {
            UnitView::from_world_key(world, crate::world::unit::UnitKey::PlayerBucket(site.cause as u32))
        } else {
            None
        };
        let Some((c, k, owner)) = cause.and_then(|c| Some((c, c.class_in(world)?, c.player_in(world)?))) else {
            trace(TraceSample::capture(world, g.me_handle), None, "next.sitecheck", &format!("{head} cause=-"));
            continue;
        };
        let (cx, cy) = xy(&c);
        trace(
            TraceSample::capture(world, g.me_handle),
            None,
            "next.sitecheck",
            &format!(
                "{head} cause={} owner=p{} cat={} cd={} seen={}",
                String::from_utf8_lossy(&class_name(&g.session, k.unit_type().raw() as i32)),
                owner.id(),
                k.category() as u32,
                isqrt(d2(site.x, site.y, cx, cy)),
                g.unit_seen(&c) as i32
            ),
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The citizens' losses (the AI trace only: nothing here is read by the game)

const DOING: [&str; 14] = [
    "idle", "forage", "hunt", "fish", "farm", "food", "wood", "stone", "gold", "iron", "build", "fight", "move",
    "other",
];

/// `EECPNextDoing`: what a complex unit is doing
fn doing(world: &crate::World, c: &UnitView<'_>) -> i32 {
    let Some((kind, _)) = c.active_goal_in(world) else { return 0 };
    match kind {
        Some(EEUnitGoalKind::kGoalGather) => {
            let Some(r) = super::next_scan::citizen_target(world, c) else { return 13 };
            match r.resource_type() {
                ResourceType::FOOD => {
                    let k = r.class_in(world);
                    let t = k.as_ref().map(|k| k.unit_type());
                    let f = k.as_ref().map(|k| k.family());
                    if t == Some(known::unit::RES_FORAGE_BUSH) {
                        1
                    } else if f == Some(known::family::ANIMAL) {
                        2
                    } else if f == Some(known::family::FISH) || t == Some(known::unit::RES_FISH) {
                        3
                    } else if matches!(t, Some(known::unit::B_FARM | known::unit::B_ROBOTIC_FARM)) {
                        4
                    } else {
                        5
                    }
                }
                ResourceType::WOOD => 6,
                ResourceType::STONE => 7,
                ResourceType::GOLD => 8,
                ResourceType::IRON => 9,
                _ => 13,
            }
        }
        Some(EEUnitGoalKind::kGoalAttackUnit) => {
            let animal = super::next_scan::citizen_target(world, c)
                .and_then(|t| t.class_in(world))
                .is_some_and(|k| k.family() == known::family::ANIMAL);
            if animal {
                2
            } else {
                11
            }
        }
        Some(EEUnitGoalKind::kGoalBuildRepair) => 10,
        Some(EEUnitGoalKind::kGoalLocation) => 12,
        _ => 13,
    }
}

struct LossFacts {
    foes: i32,
    st: i32,
    animals: i32,
    defenders: Defenders,
    tower: i32,
    drop: i32,
    doing: i32,
    killer: (i32, i32, i32, char),
}

fn killer_in(world: &crate::World, c: &UnitView<'_>, x: i32, y: i32) -> (i32, i32, i32, char) {
    let killer = c.last_attacker_id().and_then(|id| UnitView::from_world_id(world, id));
    let (mut kp, mut kc, mut kd, mut kind) = (-1 as i32, -1 as i32, -1 as i32, '-');
    if let Some((k, kclass)) = killer.as_ref().and_then(|k| Some((k, k.class_in(world)?))) {
        kp = k.player_in(world).map_or(-1, |p| p.id() as i32);
        kc = kclass.unit_type().raw() as i32;
        if let Some([kx, ky]) = k.rts_fields().tile_xy {
            kd = isqrt(d2(kx, ky, x, y));
        }
        kind = if kp == 0 {
            'a'
        } else if is_building(&kclass) {
            if is_tower(&kclass) {
                't'
            } else {
                'b'
            }
        } else if kclass.category() == EEUnitCategory::kUnitCategoryLandCitizen {
            'c'
        } else if k.complex_key_in(world).is_some() && hp(k) > 0 && soldier_class(k, &kclass) {
            's'
        } else if domains(&kclass).has(Domains::SEA) {
            'n'
        } else {
            'o'
        };
    }
    (kp, kc, kd, kind)
}

/// `EECPNextAround`: the foes round a tile, the own soldiers, the nearest own built tower and drop site
fn around(
    world: &crate::World,
    roster: crate::world::view::ArenaView<'_>,
    me: PlayerView<'_>,
    citizen: &UnitView<'_>,
    x: i32,
    y: i32,
    death: bool,
) -> LossFacts {
    let killer = if death { killer_in(world, citizen, x, y) } else { (-1, -1, -1, '-') };
    let (mut foes, mut st, mut animals) = (0 as i32, 0 as i32, 0 as i32);
    let mut defenders = Defenders::default();
    let (mut tower, mut drop) = (-1 as i32, -1 as i32);
    let r2 = i64::from(RAID_RADIUS).pow(2);
    for p in 0..roster.num_players().min(64) {
        let Some(o) = roster.player(p as usize) else { continue };
        let is_own = me.key() == o.key();
        if !is_own && p > 0 && me.enemy(o.id() as usize) == 0 {
            continue;
        }
        for (u, c) in living(world, o) {
            if u.stats().is_none() || world.units().key_of_opt(c.complex_fields().container).is_some() {
                continue;
            }
            let Some([ux, uy]) = u.rts_fields().tile_xy else { continue };
            let dd = d2(ux, uy, x, y);
            let Some(k) = u.class_in(world) else { continue };
            if is_own {
                if is_building(&k) && c.is_built() {
                    let distance = isqrt(dd);
                    if is_tower(&k) && armed(&u) && (tower < 0 || distance < tower) {
                        tower = distance;
                    }
                    if is_drop_site(&k) && (drop < 0 || distance < drop) {
                        drop = distance;
                    }
                } else if soldier_class(&u, &k) && x >= 0 && y >= 0 {
                    defenders.include(dd, u.id(), k.unit_type());
                }
                continue;
            }
            if p == 0 {
                if armed(&u) && k.family() == known::family::ANIMAL && dd <= 16 {
                    animals += 1;
                }
                continue;
            }
            if dd > r2 {
                continue;
            }
            if soldier_class(&u, &k)
                || (is_building(&k) && is_tower(&k) && armed(&u))
                || (domains(&k).has(Domains::SEA)
                    && armed(&u)
                    && !is_building(&k)
                    && k.category() != EEUnitCategory::kUnitCategoryNavalCitizen)
            {
                foes += 1;
                st = st.wrapping_add(strength(&u));
            }
        }
    }
    LossFacts { foes, st, animals, defenders, tower, drop, doing: doing(world, citizen), killer }
}

fn town_distance(player: PlayerView<'_>, x: i32, y: i32) -> i32 {
    let Some(town) = player.player().computer().and_then(|c| c.objects.placement.as_ref()) else { return -1 };
    town.town.map_or(-1, |[tx, ty]| isqrt(d2(x, y, tx, ty)))
}

/// Hit bookkeeping never enters a callback. Read the live roster and unit
/// links while the damage notification still owns this world.
pub(crate) fn trace_hit_in(world: &crate::World, me: CpHandle, attacker: i32, unit: UnitHandle) {
    let Some((player, objects)) = me.select_in(world) else { return };
    let id = player.player_id();
    let session = player.ai_session();
    if !trace_on(session) || LiveNext::existing(objects).is_none() {
        return;
    }
    let me = PlayerView::from_player(player);
    let Some(roster) = WorldView::from_world(world) else { return };
    let Some(u) = UnitView::from_world_handle(world, unit) else { return };
    let Some(c) = u.complex_unit_in(world) else { return };
    if u.class_in(world).map(|k| k.category()) != Some(EEUnitCategory::kUnitCategoryLandCitizen) {
        return;
    }
    let Some([x, y]) = u.rts_fields().tile_xy else { return };
    let now = roster.game_time() as i32;
    let unit_id = u.id() as i32;
    // (the reset first, then the scan of the world, as the C++)
    with_losses(world, id, now, |_| ());
    let LossFacts { foes, st, defenders, tower, doing: what, .. } = around(world, roster, me, &c, x, y, false);
    let distance = town_distance(me, x, y);
    with_losses(world, id, now, |l| {
        let k = match l.incidents.iter().position(|i| now - i.last <= 30000 && near(i.x, i.y, x, y, 20)) {
            Some(k) => k,
            None => {
                l.next_id += 1;
                l.incidents.push(Incident {
                    id: l.next_id,
                    x,
                    y,
                    distance,
                    start: now,
                    attacker,
                    guard0: defenders.distance(),
                    own0: defenders.nearby,
                    tower0: tower,
                    guard_at: (defenders.nearby > 0).then_some(now),
                    ..Default::default()
                });
                l.incidents.len() - 1
            }
        };
        let inc = &mut l.incidents[k];
        inc.last = now;
        inc.hits += 1;
        inc.foes = inc.foes.max(foes);
        inc.foe_strength = inc.foe_strength.max(st);
        let inc_id = inc.id;
        let hit = l.hits.entry(unit_id).or_default();
        if hit.last == 0 || now - hit.last > 30000 {
            hit.first = now;
            hit.what = what;
        }
        hit.last = now;
        hit.incident = inc_id;
    });
}

/// The accompanying trace sample is written after the owner's edit.
fn citizen_death(
    world: &crate::World,
    roster: crate::world::view::ArenaView<'_>,
    me: PlayerView<'_>,
    u: &UnitView<'_>,
    c: &UnitView<'_>,
    boat: bool,
    epoch: i32,
) -> String {
    let id = me.player_id();
    let session = me.player().ai_session();
    let now = roster.game_time() as i32;
    with_losses(world, id, now, |_| ());
    let (x, y) = xy(u);
    let LossFacts { foes, st, animals, defenders, tower, drop, doing: now_doing, killer: (kp, kc, kd, kind) } =
        around(world, roster, me, c, x, y, true);
    let distance = town_distance(me, x, y);
    let unit_id = u.id() as i32;
    let (what, hit_ms, inc_id, inc_ms) = with_losses(world, id, now, |l| {
        let (mut what, mut hit_ms, mut inc_id, mut inc_ms) = (now_doing, -1 as i32, 0 as i32, -1 as i32);
        if let Some(h) = l.hits.remove(&unit_id) {
            what = h.what;
            hit_ms = now - h.first;
            inc_id = h.incident;
        }
        for i in l.incidents.iter_mut() {
            if i.id == inc_id {
                i.lost += 1;
                inc_ms = now - i.start;
            }
        }
        (what, hit_ms, inc_id, inc_ms)
    });
    let kname = if kc >= 0 { String::from_utf8_lossy(&class_name(session, kc)).into_owned() } else { "-".to_string() };
    let guard = defenders.label(|class| String::from_utf8_lossy(&class_name(session, class.raw().into())).into_owned());
    let own = defenders.nearby;
    format!(
        "unit={} x={x} y={y} d={distance} epoch={epoch} killer={kp}:{kname}:{kind} kd={kd} doing={} now={} \
             hit={hit_ms} inc={inc_id} inc_ms={inc_ms} foes={foes}/{st} animals={animals} own={own} guard={guard} \
             tower={tower} drop={drop} id={unit_id}",
        if boat { "boat" } else { "citizen" },
        DOING.get(what as usize).unwrap_or(&"?"),
        DOING.get(now_doing as usize).unwrap_or(&"?"),
    )
}

/// `EECPNextTraceIncidents`: each step (trace on), an incident with no hit for 30 s is closed
fn trace_incidents(world: &crate::World, me: CpHandle, id: PlayerId, now: i32) {
    if !trace_on(&world.ai_session) {
        return;
    }
    let lines = with_losses(world, id, now, |l| {
        let mut lines = Vec::new();
        let mut k = l.incidents.len();
        while k > 0 {
            k -= 1;
            let i = l.incidents[k];
            if now - i.last <= 30000 {
                continue;
            }
            lines.push(format!(
                "id={} x={} y={} d={} start={} ms={} hits={} lost={} foes={}/{} attacker={} guard0={} own0={} \
                 tower0={} guard_ms={}",
                i.id,
                i.x,
                i.y,
                i.distance,
                i.start,
                i.last - i.start,
                i.hits,
                i.lost,
                i.foes,
                i.foe_strength,
                i.attacker,
                i.guard0,
                i.own0,
                i.tower0,
                i.guard_at.map_or(-1, |at| at - i.start)
            ));
            l.incidents.remove(k);
        }
        l.hits.retain(|_, h| now - h.last <= 120000);
        lines
    });
    for line in lines {
        trace(TraceSample::capture(world, me), None, "next.raid", &line);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The strategy (EECPNextLua.cpp's)

const STATUS_NO_FILE: u32 = 3;
const STATUS_BAD_VALUE: u32 = 8;

/// print(...) from a script: a next.print trace line
fn print(owner: &dyn crate::world::game_hooks::GameWorld, me: CpHandle, text: &CStr) {
    use crate::world::game_hooks::Access;
    let sampled = match owner.access(std::panic::Location::caller()) {
        Access::Connected(host) => sample(host, me),
        Access::Standalone(store) => sample(store, me),
        Access::StandaloneVm(weak) => {
            let Some(store) = weak.upgrade() else { return };
            sample(store.as_ref(), me)
        }
        Access::ScriptCommand(command) => sample(command.store(), me),
        #[cfg(feature = "test-world")]
        Access::Fixture => owner.inspect(|world| TraceSample::capture(world, me)),
    };
    trace_line(sampled, None, "next.print", &next_value::one_line(text.to_bytes()));
}

fn status_text(status: u32) -> String {
    lua_host::status_name(status).to_string_lossy().replace(' ', "_")
}

/// `EECPNextError`: a failed call: a next.error line in the AI trace and the game log; EE-SIM also writes it to
/// stderr. The seat issues no orders this step; the reflexes go on.
fn error(session: &Session, sample: TraceSample, what: &str, status: u32, message: &[u8]) {
    let status = status_text(status);
    let message = next_value::one_line(message);
    let message =
        String::from_utf8_lossy(&message[..message.iter().position(|&c| c == 0).unwrap_or(message.len())]).into_owned();
    let (t, id) = (sample.time, sample.id);
    if !sample.write(NEXT, b"next.error", format!("in={what} status={status} msg={message}").as_bytes()) {
        let mut line = format!("EE-AI {t} p{id} next next.error in={what} status={status} msg={message}\n");
        truncate(&mut line, 699);
        let c = cstr(line.as_bytes());
        session.log.line(c.to_bytes());
    }
    if let Some(stream) = session.log.diagnostics() {
        stream.write(&[format!("SIM next.error p{id} t={t} in={what} status={status} msg={message}\n").as_bytes()]);
    }
}

/// A script's failure, counted in its strategy and reported.
fn script_error(session: &Session, host: &dyn TickHost, me: CpHandle, what: &str, status: u32, message: &[u8]) {
    edit_state(host, me, |s| s.errors += 1);
    error(session, sample(host, me), what, status, message);
}

/// Whether the player's script has used the per-unit Lua interface.
fn units_api_used(world: &crate::World, me: CpHandle) -> bool {
    crate::cp::Selection::select_in(me, world)
        .and_then(|(_, objects)| objects.units_state(world))
        .is_some_and(|s| s.used)
}

/// A `String` cut to at most `n` bytes (as snprintf's buffer cuts it; on a byte boundary, the text is bytes)
fn truncate(s: &mut String, n: usize) {
    if s.len() > n {
        let mut b = std::mem::take(s).into_bytes();
        b.truncate(n);
        *s = String::from_utf8_lossy(&b).into_owned();
    }
}

fn engine_log(session: &Session, text: &str) {
    crate::ai::manifest::write_engine_log(&session.log, text.as_bytes(), ee_base::error::debug_out);
}

fn new_host(
    session: &Arc<Session>,
    seed: u64,
    me: CpHandle,
    scripts: Option<(ScriptInputs<'_>, WorldPublication)>,
) -> LuaHost {
    let source = session.clone();
    let (scripts, publication) = scripts.unzip();
    let config = Config {
        session: session.clone(),
        seed,
        memory_limit: 32 << 20,
        budget: 2_000_000,
        read: Some(Box::new(move |path: &str| source.module(path))),
        write: scripts.map(|_| {
            Arc::new(move |owner: Option<&lua_host::BindingOwner>, text: &CStr| {
                print(owner.expect("a gameplay script prints in its World").owner(), me, text)
            }) as lua_host::WriteFn
        }),
        check_memory: false, // only at the steps `NextState::memory_check_due` names
        world: publication,
        open: scripts.map(|_| (crate::ai::units_bind::ai_units_open as lua_host::OpenFn, me)),
    };
    LuaHost::new(config, scripts.map(|s| s.source.binding()).as_ref())
}

fn last_error(h: &LuaHost) -> (u32, Vec<u8>) {
    (h.status() as u32, h.error().to_vec())
}

/// `EECPNextOpen`: the Lua state, made and loaded at the first step (a loaded game gets its memory back here)
///
/// No `&mut NextState` reference lives across a Lua call: the script's top level and its steps call the bindings,
/// which reach the state again (the gather safety's tests).
fn open(
    session: &Arc<Session>,
    me: CpHandle,
    seed: u64,
    scripts: ScriptInputs<'_>,
    script: &[u8],
    host: &dyn TickHost,
) -> bool {
    let publication = host.edit(|world| WorldPublication::of_token(scripts.world, world));
    let mut lua = new_host(session, seed, me, Some((scripts, publication)));
    let owner = &scripts.source.binding();
    lua.set_installed_time(scripts.installed_time);
    let module = cstr(script);
    let name = String::from_utf8_lossy(script);
    if !lua.load(Some(owner), Some(&module), false) {
        let (st, e) = last_error(&lua);
        store_lua(host, me, lua);
        script_error(session, host, me, "load", st, &e);
        return false;
    }
    let restore =
        edit_state(host, me, |s| std::mem::take(&mut s.restore).then(|| std::mem::take(&mut s.restore_bytes)));
    if let Some(bytes) = restore {
        if !lua.restore_memory(Some(owner), &bytes) {
            let (st, e) = last_error(&lua);
            store_lua(host, me, lua);
            script_error(session, host, me, "restore", st, &e);
            return false;
        }
        drop(edit_state(host, me, |s| {
            s.started = true;
            s.lua.replace(lua)
        }));
        trace(sample(host, me), NEXT, "next.script", &format!("name={name} restored=1"));
    } else {
        store_lua(host, me, lua);
        trace(sample(host, me), NEXT, "next.script", &format!("name={name}"));
    }
    true
}

/// A borrowed scan decides which interpreter to open. Only owned script
/// bytes or a diagnostic cross the boundary to Lua and engine logging.
enum ScriptStart {
    Missing(String),
    Open { id: PlayerId, script: Vec<u8>, seed: u64 },
}

impl ScriptStart {
    fn plan(
        world: &crate::World,
        state: &mut NextState,
        id: PlayerId,
        catalog: &[crate::ai::manifest::Entry],
    ) -> Option<Self> {
        match state.plan_script(world.ai_session(), id, world.ai_game_seed, catalog) {
            ScriptPlan::Missing => {
                state.failed = true;
                Some(Self::Missing(format!(
                    "p{}: the AI '{}' is not in Data/ai/ais.json: the seat stands idle",
                    id.raw(),
                    String::from_utf8_lossy(&state.ai)
                )))
            }
            ScriptPlan::Ready | ScriptPlan::Failed => None,
            ScriptPlan::Open { script, seed } => Some(Self::Open { id, script, seed }),
        }
    }

    fn issue(self, session: &Arc<Session>, me: CpHandle, scripts: ScriptInputs<'_>, host: &dyn TickHost) -> bool {
        let saved = host.edit(|world| scope(world, "next"));
        let ok = match self {
            Self::Missing(text) => {
                engine_log(session, &text);
                false
            }
            Self::Open { id, script, seed } => {
                let loaded = open(session, me, seed, scripts, &script, host);
                if !loaded {
                    let message = edit_state(host, me, |s| {
                        s.failed = true;
                        format!(
                            "p{}: the AI '{}' (script {}) did not load: the seat stands idle",
                            id.raw(),
                            String::from_utf8_lossy(&s.ai),
                            String::from_utf8_lossy(&s.script)
                        )
                    });
                    engine_log(session, &message);
                }
                loaded
            }
        };
        host.edit(|world| scope(world, saved));
        ok
    }
}

fn value_text(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    lua_value::to_text(v, &mut out);
    out
}

/// TEST ONLY (EE_AI_BINDING_TRACE): the step's view and orders
fn trace_step(session: &Session, id: PlayerId, what: &str, step: &StepView, orders: &Value) {
    if !crate::ai::binding_trace::binding_trace_on(session) {
        return;
    }
    let (v, o) = (value_text(&step.to_value()), value_text(orders));
    crate::ai::binding_trace::trace_step(session, id.raw().into(), what, &v, &o);
}

fn run_orders(host: &dyn TickHost, session: &Session, me: CpHandle, orders: &Value, what: &str) {
    match next_value::run_orders(orders) {
        Err(m) => script_error(session, host, me, what, STATUS_BAD_VALUE, m.as_bytes()),
        Ok((lines, results)) => {
            for (event, text) in lines {
                trace(sample(host, me), None, event, &text);
            }
            edit_state(host, me, |s| s.results.extend(results));
        }
    }
}

/// Owned inputs for one strategy step. A VM can invoke arbitrary bindings
/// during execution or destruction, so neither happens in the arena edit.
struct StepInputs {
    lua: LuaHost,
    started: bool,
    check_memory: bool,
    results: Vec<next_save::OrderResult>,
}

impl StepInputs {
    fn take(s: &mut NextState) -> Self {
        Self {
            lua: s.lua.take().expect("ready strategy"),
            started: std::mem::replace(&mut s.started, true),
            check_memory: s.memory_check_due(),
            results: std::mem::take(&mut s.results),
        }
    }
}

enum ScriptTurn {
    Missing(String),
    Failed,
    Ready(StepInputs),
    Open { script: Vec<u8>, seed: u64 },
}

impl ScriptTurn {
    fn prepare(s: &mut NextState, plan: ScriptPlan) -> Self {
        match plan {
            ScriptPlan::Missing => {
                s.failed = true;
                s.errors += 1;
                Self::Missing(format!("the AI '{}' is not in Data/ai/ais.json", String::from_utf8_lossy(&s.ai)))
            }
            ScriptPlan::Failed => Self::Failed,
            ScriptPlan::Ready => Self::Ready(StepInputs::take(s)),
            ScriptPlan::Open { script, seed } => Self::Open { script, seed },
        }
    }
}

/// `EECPNextStrategyStep`
fn strategy_step(
    session: &Arc<Session>,
    me: CpHandle,
    id: PlayerId,
    view: View,
    scripts: ScriptInputs<'_>,
    turn: ScriptTurn,
    host: &dyn TickHost,
) {
    let StepInputs { mut lua, started, check_memory, results } = match turn {
        ScriptTurn::Missing(message) => {
            error(session, sample(host, me), "load", STATUS_NO_FILE, message.as_bytes());
            return;
        }
        ScriptTurn::Failed => return,
        ScriptTurn::Ready(step) => step,
        ScriptTurn::Open { script, seed } if open(session, me, seed, scripts, &script, host) => {
            let Some(step) = edit_state(host, me, |s| s.lua.is_some().then(|| StepInputs::take(s))) else {
                return;
            };
            step
        }
        ScriptTurn::Open { .. } => {
            edit_state(host, me, |s| s.failed = true);
            return;
        }
    };
    let owner = &scripts.source.binding();
    lua.set_installed_time(scripts.installed_time);
    let step = Rc::new(StepView { view, results, session: lua.session() });
    let input = Input::View(step.clone());
    let mut orders = Value::Nil;
    let mut found = false;
    if !started {
        if !(lua.entry(Some(owner), c"init", true, &input, 0, &mut orders, &mut found) && lua.check_memory()) {
            let (st, e) = last_error(&lua);
            script_error(session, host, me, "init", st, &e);
        } else {
            trace_step(session, id, "init", &step, &orders);
            run_orders(host, session, me, &orders, "init");
        }
    }
    let ok = lua.entry(Some(owner), c"step", false, &input, 0, &mut orders, &mut found);
    if !ok {
        let (st, e) = last_error(&lua);
        end_turn(session, host, me, lua);
        script_error(session, host, me, "step", st, &e);
        return;
    }
    if (check_memory || trace_hash_on(session)) && !lua.check_memory() {
        let (st, mut e) = last_error(&lua);
        if check_memory {
            let since = format!(" (put there since the last good check; every {MEMORY_CHECK_STEPS}th step is checked)");
            e.extend_from_slice(since.as_bytes());
            end_turn(session, host, me, lua);
            script_error(session, host, me, "memory", st, &e);
            return;
        }
        // The trace names the step at once, but fails nothing: only one machine may be tracing.
        error(session, sample(host, me), "memory", st, &e);
    }
    end_turn(session, host, me, lua);
    let has_shadow = edit_state(host, me, |s| s.shadow.is_some());
    trace_step(session, id, "step", &step, &orders);
    if has_shadow {
        shadow_step(me, &input, &orders, host);
    }
    run_orders(host, session, me, &orders, "step");
}

/// TEST ONLY: the shadow's step on the live step's view: the orders and the memory after it must equal the live ones
fn shadow_step(me: CpHandle, view: &Input, orders: &Value, host: &dyn TickHost) {
    // Take the shadow and the units' state in one read. Close the shadow only
    // after it, since even dropping an interpreter can run Lua.
    let Some((mut shadow, used)) = host.edit(|world| {
        let shadow = LiveNext::existing_in(world, me)?.apply(|s| s.shadow.take())?;
        Some((shadow, units_api_used(world, me)))
    }) else {
        return;
    };
    if used {
        trace(sample(host, me), None, "next.savecheck", "step skipped=units_api");
        return;
    }
    let mut theirs = Value::Nil;
    let mut found = false;
    let (mut live, mut restored) = (Vec::new(), Vec::new());
    let ok = shadow.entry(None, c"step", false, view, 0, &mut theirs, &mut found)
        && shadow.save_memory(&mut restored)
        && edit_state(host, me, |s| s.lua.take()).is_some_and(|mut lua| {
            let saved = lua.save_memory(&mut live);
            store_lua(host, me, lua);
            saved
        });
    let same = |b: bool| if b { "same" } else { "DIFFERENT" };
    trace(
        sample(host, me),
        None,
        "next.savecheck",
        &format!(
            "step orders={} memory={} hash={:08x}/{:08x}",
            same(ok && lua_value::equal(&theirs, orders)),
            same(ok && live == restored),
            fnv32(&live),
            fnv32(&restored)
        ),
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The tick (EECPNextUpdate after the computer player's bookkeeping)

fn trace_events(world: &crate::World, session: &Session, me: CpHandle, view: &View) {
    if trace_on(session) {
        for e in &view.events {
            trace_line(
                TraceSample::capture(world, me),
                None,
                "next.event",
                format!("kind={} cls={} n={}", e.kind().name().unwrap_or(c"?").to_string_lossy(), e.subject(), e.count)
                    .as_bytes(),
            );
        }
    }
}

fn trace_view(world: &crate::World, session: &Session, me: CpHandle, time: u32, view: &View) {
    if time % 30000 < 1000 && trace_on(session) {
        let v = view;
        let r = |a: &[i32; 5]| format!("{}/{}/{}/{}/{}", a[0], a[1], a[2], a[3], a[4]);
        trace_line(
            TraceSample::capture(world, me),
            None,
            "next.view",
            format!(
                "epoch={} sol={} adv={} cit={} idle={} boats={} army={}/{} threat={} sites={} claim={} gat={} want={} \
                 inc={} res={}",
                v.epoch,
                v.sol_missing,
                v.advancing,
                v.citizens,
                v.idle,
                v.boats,
                v.army_count,
                v.army_strength,
                v.threat_strength,
                v.sites.len(),
                v.claim_range,
                r(&v.gatherers),
                r(&v.wanted),
                r(&v.income),
                r(&v.reserve)
            )
            .as_bytes(),
        );
    }
    if trace_on(session) && time % 60000 < 1000 {
        // the claimed sites: index:resource:units:room:workers:distance:drop:tower:danger
        let mut sites = String::new();
        let mut count = 0;
        for site in &view.sites {
            if sites.len() >= 160 {
                break;
            }
            if site.claimed == 0 || site.units == 0 {
                continue;
            }
            sites.push_str(&format!(
                " {}:{}:{}:{}:{}:{}:{}:{}:{}",
                site.index,
                site.resource,
                site.units,
                site.room,
                site.workers,
                site.distance,
                site.has_drop,
                site.has_tower,
                site.danger
            ));
            count += 1;
        }
        truncate(&mut sites, 199);
        trace_line(TraceSample::capture(world, me), None, "next.sites", format!("claimed={count}{sites}").as_bytes());
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The save (EEPPlayerHelper, from version 0.252; the block's format is next_save.rs's)

/// TEST ONLY (EE_AI_SAVE_CHECK=1): what a load of these bytes would resume with; the shadow the next step runs
fn save_check(world: &crate::World, me: CpHandle, s: &LiveNext, bytes: &[u8]) {
    let session = &world.ai_session;
    if !session.inputs().save_check {
        return;
    }
    let decoded = next_save::decode(bytes, next_value::MAX_ORDERS);
    let mut copy = NextState::default();
    let mut again = Vec::new();
    let ok = decoded.is_some();
    if let Some(d) = decoded {
        copy.from_save(d);
        again = next_save::encode(&copy.to_save(&copy.restore_bytes));
    }
    let mut restored = false;
    drop(s.apply(|s| s.shadow.take()));
    if ok && copy.restore {
        let mut shadow = new_host(session, 0, me, None);
        let module = cstr(&copy.script);
        restored = shadow.load(None, Some(&module), false) && shadow.restore_memory(None, &copy.restore_bytes);
        if restored {
            drop(s.apply(|s| s.shadow.replace(shadow)));
        } else {
            let (st, e) = last_error(&shadow);
            s.apply(|s| s.errors += 1);
            error(session, TraceSample::capture(world, me), "savecheck", st, &e);
        }
    }
    trace(
        TraceSample::capture(world, me),
        None,
        "next.savecheck",
        &format!("state={} restored={}", if ok && again == bytes { "same" } else { "DIFFERENT" }, restored as i32),
    );
}

/// `EECPNextSaveState`: the state's bytes appended to `out` (nothing without a state) -> false when the script's
/// memory could not be saved (logged; the rest of the block is written).
pub fn next_save(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    out: &mut Vec<u8>,
    sim_world: &crate::World,
) -> bool {
    save_strategy(owner, me, out, None, sim_world)
}

/// Capture the optional manifest ID from the same state as the strategy.
/// The legacy strategy chunk only contains the latter.
pub(crate) fn save_strategy(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    out: &mut Vec<u8>,
    engine: Option<&mut Vec<u8>>,
    sim_world: &crate::World,
) -> bool {
    let Some(state) = LiveNext::existing_in(sim_world, me) else {
        return true;
    };
    let (mut memory, save) = state.apply(|s| {
        if let Some(engine) = engine {
            engine.clone_from(&s.ai);
        }
        if s.restore {
            (s.restore_bytes.clone(), false)
        } else {
            (Vec::new(), s.started && !s.failed)
        }
    });
    let mut ok = true;
    if save {
        // The interpreter leaves its cell while it runs, as for every other call.
        if let Some(mut lua) = state.apply(|s| s.lua.take()) {
            let failure = (!lua.save_memory(&mut memory)).then(|| last_error(&lua));
            drop(state.apply(|s| s.lua.replace(lua)));
            if let Some((st, e)) = failure {
                state.apply(|s| s.errors += 1);
                error(&sim_world.ai_session, TraceSample::capture(sim_world, me), "save", st, &e);
                memory.clear();
                ok = false;
            }
        }
    }
    let bytes = state.apply(|s| next_save::encode(&s.to_save(&memory)));
    out.extend_from_slice(&bytes);
    trace(
        TraceSample::capture(sim_world, me),
        NEXT,
        "next.save",
        &format!("bytes={} memory={} hash={:08x}", bytes.len(), memory.len(), fnv32(&memory)),
    );
    save_check(sim_world, me, state, &bytes);
    ok
}

/// Delay debug and log output until the caller releases the player borrow.
#[must_use]
pub(crate) struct StrategyLoad {
    player: CpHandle,
    message: String,
}

impl StrategyLoad {
    fn restore(player: CpHandle, s: &mut NextState, decoded: next_save::NextSave, bytes: usize) -> Self {
        s.from_save(decoded);
        let message = format!(
            "bytes={} memory={} hash={:08x} script={}",
            bytes,
            s.restore_bytes.len(),
            fnv32(&s.restore_bytes),
            String::from_utf8_lossy(&s.script)
        );
        Self { player, message }
    }

    pub(crate) fn report(self, host: &dyn TickHost) {
        trace(sample(host, self.player), NEXT, "next.load", &self.message);
    }
}

/// Native staging runs before any script input or Lua binding is available.
pub(crate) fn install_unstarted(world: &mut crate::World, player: CpHandle, state: NextState) {
    assert!(state.lua.is_none());
    drop(LiveNext::for_player(world, player).1.apply(|fresh| std::mem::replace(fresh, state)));
}

/// A partial candidate may have only some seats linked. A running
/// session can also have active interpreters. In both cases return the
/// allocated records to their owner for closure outside the world edit.
pub(crate) fn detach_native_strategies(world: &mut crate::World) -> Vec<super::units_state::DetachedVm> {
    use super::units_state::Retirement;
    let seats: Vec<_> = world
        .players()
        .filter(|(_, seat)| seat.computer().is_some_and(|cp| cp.objects.has_strategy()))
        .map(|(_, seat)| CpHandle(seat.handle()))
        .collect();
    seats.into_iter().filter_map(|seat| Retirement::Reset.detach(seat, world)).collect()
}

/// A standalone checkpoint requires a new controller. No displaced interpreter
/// can run a finalizer under the roster edit.
pub(crate) fn install_strategy(
    world: &mut crate::World,
    player: CpHandle,
    engine: &[u8],
    decoded: next_save::NextSave,
    bytes: usize,
) -> StrategyLoad {
    LiveNext::for_player(world, player).1.apply(|s| {
        assert!(s.lua.is_none(), "checkpoint requires a fresh controller");
        s.assign_ai(engine);
        StrategyLoad::restore(player, s, decoded, bytes)
    })
}

/// `EECPNextLoadState`: the state from its bytes (made when missing) -> false when they are not a block.
pub fn next_load(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    bytes: &[u8],
    sim_world: &mut crate::World,
) -> bool {
    if bytes.is_empty() {
        return true;
    }
    let Some(d) = next_save::decode(bytes, next_value::MAX_ORDERS) else { return false };
    let (displaced, load) =
        LiveNext::for_player(sim_world, me).1.apply(|s| (s.lua.take(), StrategyLoad::restore(me, s, d, bytes.len())));
    drop(displaced);
    trace(TraceSample::capture(sim_world, me), NEXT, "next.load", &load.message);
    true
}

// ---------------------------------------------------------------------------------------------------------------
// The micro step (EECPUnitsMicroTick)

use crate::ai::units_state::{MicroDeadline, MICRO_BUDGET, MICRO_NONE};

/// Run only after the scheduler commits the next deadline and releases the World.
fn micro_script(
    owner: &lua_host::BindingOwner,
    time: u32,
    cp: CpHandle,
    mut lua: LuaHost,
) -> (LuaHost, Result<Option<MicroDeadline>, MicroError>) {
    let arg = Input::Value(Rc::new(Value::Map(vec![(OwnedKey::Name("time"), Value::Int(time as i64))])));
    let mut result = Value::Nil;
    let mut found = false;
    let ok = lua.entry(Some(owner), c"micro", true, &arg, MICRO_BUDGET, &mut result, &mut found);
    let outcome = if ok {
        Ok((!found).then_some(MicroDeadline { player: cp, time: MICRO_NONE, due: false }))
    } else {
        let (status, message) = last_error(&lua);
        Err(MicroError { player: cp, status, message })
    };
    (lua, outcome)
}

struct MicroError {
    player: CpHandle,
    status: u32,
    message: Vec<u8>,
}

impl MicroError {
    fn report(self, session: &Session, host: &dyn TickHost) {
        let Self { player: cp, status: st, message: e } = self;
        let status = status_text(st);
        let msg = String::from_utf8_lossy(&e[..e.iter().position(|&c| c == 0).unwrap_or(e.len())]).replace('\n', "|");
        let sim = session.log.diagnostics();
        let trace = trace_on(session);
        if trace || sim.is_some() {
            let sample = sample(host, cp);
            let (time, id) = (sample.time, sample.id);
            if trace {
                sample.write(NEXT, b"next.error", format!("in=micro status={status} msg={msg}").as_bytes());
            }
            if let Some(stream) = sim {
                stream
                    .write(&[format!("SIM next.error p{id} t={time} in=micro status={status} msg={msg}\n").as_bytes()]);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
/// A staged game seat still waits for publication. An admitted standalone
/// seat uses its own threat and tower history, just like the Lua site query.
pub(crate) fn next_site_threat(world: &mut crate::World, me: CpHandle, [x, y]: [i32; 2]) -> bool {
    let (slot, state, world) = LiveNext::for_player(world, me);
    let Some(roster) = crate::ai::MatchRoster::current(world) else { return false };
    let admitted = match roster {
        crate::ai::MatchRoster::Published(_) => {
            let player = PlayerView::from_world_handle(world, me.0);
            WorldPublication::for_player(player).view_in(world).is_some()
        }
        crate::ai::MatchRoster::Installed(_) => roster.player(slot.index()).is_some_and(|p| p.key() == me.0),
    };
    admitted && state.apply(|s| site_threat(world, s, x, y, false).0 != 0)
}

pub(super) enum SiteTarget {
    Resource(i32),
    Building([i32; 2]),
}

/// Validate the resource before creating any strategy state.
pub(super) struct SiteCheck<'t>(pub CommandSeat<'t>, pub SiteTarget);

impl crate::units::player::PlayerMutation for SiteCheck<'_> {
    type Output = i32;
    fn apply_in(self, world: &mut crate::World) -> i32 {
        let Self(ref actor, target) = self;
        let Some(g) = actor.read_in(world) else { return BLOCKED_UNEXPLORED };
        // A micro-only installation can omit the danger lists. Never
        // send workers into a site whose safety cannot be established.
        if g.t.header().is_none() && g.me.player().computer().is_none_or(|cp| cp.fields.lists.is_none()) {
            return BLOCKED_UNEXPLORED;
        }
        match target {
            SiteTarget::Resource(id) => {
                if id <= 0 {
                    return BLOCKED_UNEXPLORED;
                }
                let Some(unit) = super::next_scan::roster_unit(world, id)
                    .filter(|u| u.valid() && u.tile_pos().is_some())
                    .and_then(|u| u.unit_id())
                else {
                    return BLOCKED_UNEXPLORED;
                };
                let (_, state, world) = LiveNext::for_player(world, g.me_handle);
                let g = &actor.read_in(world).expect("validated actor");
                let unit = UnitView::from_world_id(world, unit).expect("validated resource");
                state.apply(|s| site_blocked(world, g, s, &unit).0)
            }
            SiteTarget::Building([x, y]) => {
                let (_, state, world) = LiveNext::for_player(world, g.me_handle);
                let g = &actor.read_in(world).expect("validated actor");
                state.apply(|s| build_unsafe(world, g, s, x, y))
            }
        }
    }
}

pub(super) struct NearbyEnemy<'t>(pub CommandSeat<'t>, pub [i32; 2]);

impl crate::units::player::PlayerMutation for NearbyEnemy<'_> {
    type Output = bool;
    fn apply_in(self, world: &mut crate::World) -> bool {
        let Self(ref actor, [x, y]) = self;
        let Some(g) = actor.read_in(world) else { return false };
        if g.map_in(world).is_none() {
            return false;
        }
        let (_, state, shared) = LiveNext::for_player(world, g.me_handle);
        let remembered = state.apply(|s| {
            (!s.capabilities.is_some_and(|c| c.sees_all)).then(|| site_threat(shared, s, x, y, false).0 != 0)
        });
        remembered.unwrap_or_else(|| crate::ai::units_bind::world_ops::enemy_near_all(world, actor, x, y))
    }
}

// the reflexes (EECPReflexes.cpp before)
#[path = "next_reflex.rs"]
pub mod reflex;

// the stats lines, the losses' counters, the profile, the sim hash, the out-of-synch checksum and its dump
// (EECPTrace.cpp before)
#[path = "next_trace.rs"]
pub mod trace;

// the computer players' schedule: collected after a game is set up, one Update per interval (EEArtificialIntelligence.cpp
// before)
#[path = "next_schedule.rs"]
pub mod schedule;
