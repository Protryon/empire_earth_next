//! `EEComputerPlayer`'s members in the game (AI Thread cluster round 7; were EEComputerPlayer.cpp's bodies): the
//! events the player gets (units placed, completed, taken, swapped, stranded, done with a goal, damage, flares,
//! epochs, payments), the tick (`Update` with `EECPNextUpdate`'s bookkeeping), the start, `Clear`, the load's and
//! save's C++ parts with their after-load fixups, `RepairPointers` and the deferred `RestoreManagers`, the
//! experiment timers' and resource state's save blocks, the favourite screener and the hero count. Game-owned
//! operations such as sight capture are typed callbacks. The CPEV
//! and PLCE scopes (TEST ONLY) open here in the original's places. The rules are [`super::player_ops`]. Absent from
//! a test binary.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast)]

use crate::cp::Selection;
use crate::units::player_views::TotalPopulation;

use super::fields::EeCpFields;
use super::file::SaveFile;
use super::lists::EeCpDangerZone;
use super::place_capture::{self as pc, EeCpPlaceScope};
use super::place_game::{self as pg, EeCpPlaceCtx};
use super::player_ops::{self as ops, cpev, plce, FavoriteClass};
use super::save::{self, EeCpLoaded};
use super::{LiveUnit, UnitKey};
use crate::units::player_kind as pk;
use crate::units::player_native::PlayerMutation;
use crate::units::player_save::SaveCtx as Stream;
use crate::world::view::{ClassView, PlayerView, UnitView, WorldView};

use super::placement::EeCpPlacementObj;
use super::player_world as pw;
use std::sync::Arc;

fn is_node_epoch(world: &crate::World, node: u64) -> bool {
    crate::ids::TechNodeId::from_raw(node)
        .and_then(|n| world.tech().node_data(n))
        .is_some_and(|d| (0..world.tech().epoch_count()).contains(&d.fields.mID))
}

fn ptr_mut<T>(h: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

/// Only the current call's context crosses a reentry point. A placement
/// uses a capture session, a herd uses its snapshot, and Lua carries only
/// a seat or a generational state key.
#[derive(Clone, Copy)]
pub(crate) struct Cp<'a, Context = EeCpPlaceCtx> {
    pub(crate) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(crate) ctx: Context,
}

impl<'a> Cp<'a> {
    pub(crate) fn in_world(owner: &'a dyn crate::world::game_hooks::GameWorld, player: u64) -> Cp<'a> {
        Self::with_inputs(owner, player, |_, _| ()).0
    }
    /// Read event arguments alongside the CP context, before any callbacks.
    pub(crate) fn with_inputs<R>(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: u64,
        inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
    ) -> (Self, R) {
        let (ctx, facts) = try_context_in(owner, player, inputs).expect("registered computer player");
        (Self { owner, ctx }, facts)
    }
    pub(super) fn me(&self) -> u64 {
        self.ctx.player
    }
    pub(super) fn cp_handle(&self) -> crate::ai::CpHandle {
        crate::ai::CpHandle(self.ctx.player)
    }
    pub(super) fn read_fields<R>(&self, read: impl FnOnce(&EeCpFields) -> R) -> R {
        self.select(super::Owner::Player(self.me()), |_, p| read(&p.computer().expect("computer player").fields))
            .expect("registered player")
    }
    pub(super) fn edit_fields<R>(&self, edit: impl FnOnce(&mut EeCpFields) -> R) -> R {
        self.notify(EditFields(self.me(), edit))
    }
    fn cheat_on(&self, cheat: i64) -> bool {
        self.session().switches().cheat_on(self.id(), self.ctx.lobby_options().mDifficulty, cheat as i32)
    }
    fn id(&self) -> u64 {
        self.ctx.player_id as u64
    }
    fn experiment(&self, name: &str) -> bool {
        self.session().switches().experiment(self.id(), name)
    }
    pub(crate) fn session(&self) -> &std::sync::Arc<crate::ai::Session> {
        &self.ctx.session
    }
    fn trace_on(&self) -> bool {
        crate::ai::personality::trace_on(self.session())
    }
    fn scope(&self, method: u32) -> Scope<'a> {
        Scope::open_in(&self.ctx, self.owner, method, true)
    }
    fn scope_in<'o>(&self, owner: &'o dyn crate::world::game_hooks::GameWorld, method: u32) -> Scope<'o> {
        Scope::open_in(&self.ctx, owner, method, true)
    }
    fn place_scope(&self, method: u32) -> Scope<'a> {
        Scope::open_in(&self.ctx, self.owner, method, false)
    }
    fn place_scope_in<'o>(&self, owner: &'o dyn crate::world::game_hooks::GameWorld, method: u32) -> Scope<'o> {
        Scope::open_in(&self.ctx, owner, method, false)
    }
}

/// Controller state and event inputs are selected together. Only owned
/// facts cross the recording boundary, even when the player is staged.
pub(crate) struct Recipient<'a, R> {
    pub(crate) player: u64,
    pub(crate) computer: Option<(Cp<'a>, R)>,
}

pub(crate) fn recipient<'a, R>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    target: pk::Recipient,
    inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
) -> Option<Recipient<'a, R>> {
    let (player, selected) = target.read_for(owner, |world, (handle, computer)| {
        let selected = computer.map(|p| (context_in(world, p).expect("registered computer player"), inputs(world, p)));
        (handle, selected)
    })?;
    let computer = selected.map(|(mut ctx, values)| {
        ctx.capture = ctx.session.shared.recording.active();
        (Cp { owner, ctx }, values)
    });
    Some(Recipient { player, computer })
}

impl<'a> Cp<'a> {
    pub(crate) fn controller(owner: &'a dyn crate::world::game_hooks::GameWorld, player: u64) -> Option<Self> {
        recipient(owner, pk::Recipient::Player(player), |_, _| ())?.computer.map(|(cp, ())| cp)
    }
}

/// Pointer repair needs a context only for a player using the computer overrides.
pub fn computer_context(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> Option<EeCpPlaceCtx> {
    Cp::controller(owner, player).map(|cp| cp.ctx)
}

struct EditFields<F>(u64, F);

impl<F: FnOnce(&mut EeCpFields) -> R, R> PlayerMutation for EditFields<F> {
    type Output = R;
    fn apply_in(self, world: &mut crate::World) -> R {
        crate::units::player::with_player_mut_in(world, self.0, |p| {
            (self.1)(&mut p.computer_mut().expect("computer player").fields)
        })
        .expect("registered player")
    }
}

fn try_context_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
) -> Option<(EeCpPlaceCtx, R)> {
    let (mut ctx, facts) =
        super::Owner::Player(player).read_for(owner, |world, p| Some((context_in(world, p)?, inputs(world, p))))??;
    ctx.capture = ctx.session.shared.recording.active();
    Some((ctx, facts))
}

fn context_in(world: &crate::World, player: &crate::world::Player) -> Option<EeCpPlaceCtx> {
    player.computer()?;
    Some(EeCpPlaceCtx {
        publication: crate::world::view::WorldPublication::from_world(world),
        session: player.ai_session().clone(),
        player: player.as_handle(),
        player_id: player.raw_id(),
        // Capture is queried only after the world borrow ends.
        capture: false,
    })
}

/// A CPEV or PLCE scope (TEST ONLY), closed when dropped.
struct Scope<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    s: std::cell::RefCell<Option<EeCpPlaceScope>>,
    events: bool,
}

impl<'a> Scope<'a> {
    fn open_in(
        ctx: &EeCpPlaceCtx,
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        method: u32,
        events: bool,
    ) -> Scope<'a> {
        Scope {
            owner,
            s: std::cell::RefCell::new(pc::scope_begin_in(
                owner,
                &ctx.session.shared.recording,
                ctx.player,
                method,
                events,
            )),
            events,
        }
    }
    fn close_in(mut self, owner: &dyn crate::world::game_hooks::GameWorld) {
        pc::scope_end_in(owner, self.s.get_mut().take(), self.events);
    }
    fn i(&self, w: i64) -> &Self {
        if let Some(s) = self.s.borrow_mut().as_mut() {
            s.word(w as u32);
        }
        self
    }
    fn u(&self, unit: u64) -> &Self {
        if let Some(s) = self.s.borrow_mut().as_mut() {
            s.record_unit_in(self.owner, unit);
        }
        self
    }
    fn state(&self, placement: Option<&super::placement::EeCpPlacementObj>) -> &Self {
        if let Some(s) = self.s.borrow_mut().as_mut() {
            s.record_state(placement);
        }
        self
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        pc::scope_end_in(self.owner, self.s.get_mut().take(), self.events)
    }
}

fn held_in(world: &crate::World, player: &crate::world::Player, uid: crate::ids::UnitId) -> bool {
    let id = world.units().get(uid).map_or(0, |u| u.rts.mUnitID as i32);
    let Some(key) = player.computer().and_then(|cp| cp.objects.mUnitsState) else { return false };
    world.ai_units_states().get(key).is_some_and(|state| state.held.contains(&id))
}

// ---------------------------------------------------------------------------------------------------------------
// The construction and destruction

/// Install the controller in the same edit as its reset and technology-tree binding.
pub(crate) fn construct_in(world: &mut crate::World, player: u64, warnings: &mut crate::ai::personality::Warnings) {
    let difficulty = WorldView::from_world(world).map_or(0, |v| v.lobby_options().get().mDifficulty);
    let pl = world.player_by_handle_mut(player).expect("registered player");
    let player_id = pl.raw_id();
    let session = pl.ai_session();
    let data = session.data();
    let level =
        data.rules.game_options.difficulties.get(difficulty as usize).map_or(difficulty as i32, |d| d.ai_level as i32);
    crate::ai::personality::initialize_trace(session);
    let cheat = session.resolve_switches(warnings).cheat_on(player_id as u64, difficulty, ops::CHEAT_COST as i32);
    let mut computer = Box::new(crate::world::player::ComputerPlayer::new());
    super::init::init(&mut computer.fields, &data.cp_behaviors, level, player_id, cheat);
    computer.fields.mLists = Some(Box::default());
    computer.objects.placement = Some(std::sync::Arc::new(super::placement::EeCpPlacementObj::new(player)));
    pl.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    pl.computer = Some(computer);
    pl.objects.mComputerPlayer = crate::units::player_objects::ComputerPlayerHandle::from_ptr(ptr_mut(player));
}

// ---------------------------------------------------------------------------------------------------------------
// The small members

pub fn set_citizen_percentage_in(world: &mut crate::World, player: u64, value: f32) {
    let p = world.player_by_handle_mut(player).expect("registered player");
    let f = &mut p.computer_mut().expect("computer player").fields;
    f.mCitizenPercentage = value;
    f.mIsCitizenPercentageSet = true;
}

fn clock(w: &crate::World) -> u32 {
    WorldView::from_world(w).map_or(0, |v| v.game_time() as u32)
}

pub(crate) fn set_next_attack_time_in(world: &mut crate::World, player: u64, time: u32) {
    let options = WorldView::from_world(world).map(|w| *w.game_options().get()).unwrap_or_default();
    let epochs = (options.mEpochEnd - options.mEpochStart + 1) as i32;
    let p = world.player_by_handle_mut(player).expect("registered player");
    let random = p.ai_session().shared.random.clone();
    let fields = &mut p.computer_mut().expect("computer player").fields;
    fields.set_next_attack_time(time, epochs, is_deathmatch(&options), &random);
}

/// `IsDeathmatch`: a deathmatch game (the world's game options: resources 4, not a scenario).
pub fn is_deathmatch(options: &crate::app::options_fields::EeAppOptionsFields) -> bool {
    options.mResources == 4 && !options.mIsScenarioGame
}

/// The caller has already credited the stock and the game log. Both AI
/// counters are local to this player and require no placement context.
pub(crate) fn record_income(player: &crate::world::Player, index: i32, amount: i32) {
    let session = player.ai_session();
    if crate::ai::personality::trace_on(session) {
        crate::ai::next_game::trace::ee_ai_trace_income(session, player.raw_id(), index, amount);
    }
    crate::ai::next_game::next_income_in(player, index - ops::RESOURCE_FOOD, amount);
}

/// Resolve the complete census in the current world. Human economy queries
/// record their PLECs inside this CPEV before the adjusted cap is stored.
struct RecountPopulation<'a>(&'a EeCpPlaceCtx);
impl PlayerMutation for RecountPopulation<'_> {
    type Output = i32;
    fn apply_in(self, world: &mut crate::World) -> i32 {
        let ctx = self.0;
        use super::events as ev;
        use crate::app::teams_ffi::{contains_in, count_in, has_enough_wonders_in};
        let scope = pc::event_in(world, &ctx.session.shared.recording, ctx.player, cpev::WORK_OUT_POPULATION);
        let weights = [ev::CP_BEHAVIOR_POP_OTHER, ev::CP_BEHAVIOR_POP_OWN]
            .map(|i| ctx.session.data().cp_behavior(i as usize).mFloatValue);
        let player = world.player_by_handle(ctx.player).expect("registered player");
        let fields = &player.computer().expect("computer player").fields;
        let policy = ev::PopulationPolicy::resolve(
            fields,
            crate::units::player_econ::base_population_limit(world, player),
            is_deathmatch(&ctx.game_options()),
            || {
                (0..count_in(world))
                    .any(|team| !contains_in(world, team, ctx.player_id) && has_enough_wonders_in(world, team))
            },
            || super::place_world::human_players_in(world, player_count(world)),
        );
        let cap = ev::population_cap(
            policy,
            fields,
            weights,
            |human| {
                crate::units::player_econ::game::population_in(
                    world,
                    human,
                    TotalPopulation { pending: true, garrisoned: true },
                )
            },
            || {
                ctx.session.switches().cheat_on(
                    ctx.player_id as u64,
                    ctx.lobby_options().mDifficulty,
                    ev::CP_CHEAT_POP_BAND,
                )
            },
        );
        let result = if let Some(cap) = cap {
            let player = world.player_by_handle_mut(ctx.player).expect("registered player");
            player.computer_mut().expect("computer player").fields.mPopulationCap = cap;
            cap
        } else {
            fields.mPopulationCap
        };
        if let Some(scope) = scope {
            scope.finish_event(world);
        }
        result
    }
}

fn regroup(cp: &Cp<'_>) {
    let s = cp.scope(cpev::REGROUP);
    pg::regroup_in(cp);
    s.close_in(cp.owner);
}

fn update_groups(cp: &Cp<'_>) {
    let s = cp.scope(cpev::UPDATE_GROUPS);
    pg::update_groups_in(cp);
    s.close_in(cp.owner);
}

pub fn refresh_resource_centers_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) {
    let (cp, empty) =
        Cp::with_inputs(owner, player, |_, p| p.computer().expect("computer player").fields.lists().centers.is_empty());
    if empty {
        regroup(&cp);
    } else {
        update_groups(&cp);
    }
    if cp.read_fields(|f| f.lists().centers.is_empty()) {
        regroup(&cp);
    }
}

/// Ordinary player calls honor the live kind tag even during installation and teardown.
pub(crate) enum PopulationSeat {
    Slot(usize),
    Player(u64),
    Unit(u64),
}

impl Selection for PopulationSeat {
    type Matched<'w> = &'w crate::world::Player;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        let handle = match self {
            Self::Player(handle) => handle,
            Self::Slot(index) => {
                let handle = crate::units::player_units::Roster::Slot(index).resolve(world);
                return world.player_by_handle(handle);
            }
            Self::Unit(unit) => {
                let id = crate::units::rec::unit_in(world, unit)?.rts.mPlayer?;
                // During load this may still be a staged player.
                let handle = world.player_handle(id);
                if handle == 0 {
                    return None;
                }
                handle
            }
        };
        Some(world.player_by_handle(handle).expect("live player"))
    }
}

/// Only an inactive computer without an initialized cap needs an edit.
/// Ordinary checks remain reads, including calls from player accounting.
fn computer_limit(world: &crate::World, player: &crate::world::Player) -> std::ops::ControlFlow<i32, EeCpPlaceCtx> {
    use std::ops::ControlFlow::{Break, Continue};
    let fields = &player.computer().expect("computer player").fields;
    if fields.mIgnoreOthers {
        return Break(crate::units::player_econ::base_population_limit(world, player));
    }
    if fields.mPopulationCap != 0 || fields.mActive {
        return Break(fields.mPopulationCap);
    }
    Continue(context_in(world, player).expect("registered computer player"))
}

pub(crate) fn population_limit_in(owner: &dyn crate::world::game_hooks::GameWorld, seat: PopulationSeat) -> i32 {
    use std::ops::ControlFlow::{Break, Continue};
    let decision = seat.read_for(owner, |world, p| {
        if p.is_computer() {
            computer_limit(world, p)
        } else {
            Break(crate::units::player_econ::base_population_limit(world, p))
        }
    });
    match decision {
        None => 0,
        Some(Break(limit)) => limit,
        Some(Continue(ctx)) => {
            let cp = Cp { owner, ctx };
            cp.notify(RecountPopulation(&cp.ctx))
        }
    }
}

/// Script players already have their controller. Record pending production
/// first and sample the same player's cap before scanning its centres.
pub(crate) fn strategy_population(world: &mut crate::World, me: crate::ai::CpHandle) -> (i32, i32) {
    use std::ops::ControlFlow::{Break, Continue};
    let count = crate::units::player_econ::game::population_in(
        world,
        me.0,
        TotalPopulation { pending: true, garrisoned: false },
    );
    let player = world.player_by_handle(me.0).expect("live player");
    let cap = match computer_limit(world, player) {
        Break(limit) => limit,
        Continue(ctx) => RecountPopulation(&ctx).apply_in(world),
    };
    (count, cap)
}

impl Cp<'_> {
    /// The roster pass already sampled the epoch. Emit the capture only
    /// after its World borrow ends and the incident trace has run.
    pub(crate) fn record_pending_epoch(&self, pending: i32) {
        self.scope(cpev::PENDING_EPOCH).i(i64::from(pending));
    }
}

pub fn avoids_enemies_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) -> bool {
    let (cp, r) = Cp::with_inputs(owner, player, |world, _| super::events::avoids_enemies(world, unit));
    let s = cp.scope(cpev::AVOIDS_ENEMIES);
    s.u(unit);
    s.i(r as i64);
    r
}

/// Affordability query parameters for [`can_afford_in`].
pub struct AffordQuery {
    pub node: u64,
    pub unit_type: i32,
    pub count: i32,
}

pub fn can_afford_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, query: AffordQuery) -> bool {
    let (player_id, has_tree, difficulty, session, epoch) = super::Owner::Player(player)
        .read_for(owner, |world, p| {
            let difficulty =
                crate::world::WorldView::from_world(world).map_or(0, |w| w.lobby_options().get().mDifficulty);
            (
                p.raw_id() as u64,
                p.objects.mTechnologies.is_some(),
                difficulty,
                p.ai_session().clone(),
                is_node_epoch(world, query.node),
            )
        })
        .expect("ee_sim::cp: null player handle");
    if epoch && has_tree && session.switches().cheat_on(player_id, difficulty, ops::CHEAT_EPOCHS as i32) {
        return true;
    }
    let Some(refs) = crate::units::player::refs_of(owner, player) else { return false };
    refs.base_can_afford(owner, query.node, query.unit_type, query.count)
}

/// `CanProduce`: an epoch technology always; else EEPlayer's answer, refusing a missing node or one of kind 5.
///
/// # Safety
/// As [`ee_cp_pl_set_combat_state`]; `reason` is null or a live `UWideString`.
pub fn can_produce_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    (tech, class, count): (i32, i32, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::UWideString>,
) -> bool {
    let cp = Cp::in_world(owner, player);
    can_produce(cp, (tech, class, count), check_cost, wonder_mode, reason)
}

pub(crate) fn can_produce(
    cp: Cp<'_>,
    (tech, class, count): (i32, i32, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::UWideString>,
) -> bool {
    let (owner, player) = (cp.owner, cp.me());
    let s = cp.scope(cpev::CAN_PRODUCE);
    s.i(tech as i64).i(class as i64).i(count as i64).i(check_cost as i64).i(wonder_mode as i64);
    let mut r = true;
    if !(0..15).contains(&tech) {
        r = pk::own_can_produce(owner, player, (tech, class, count), check_cost, wonder_mode, reason);
        if r {
            r = cp
                .select(super::Owner::Player(player), |w, p| pw::tech_kind(w, p, tech))
                .flatten()
                .is_some_and(|kind| kind != 5);
        }
    }
    s.i(r as i64);
    r
}

// ---------------------------------------------------------------------------------------------------------------
// The units' events

impl<Context> Cp<'_, Context> {
    pub(crate) fn select<S: Selection, R>(
        &self,
        sel: S,
        read: impl for<'w> FnOnce(&'w crate::World, S::Matched<'w>) -> R,
    ) -> Option<R> {
        sel.read_for(self.owner, read)
    }
    pub(super) fn read_unit<R>(
        &self,
        key: impl Into<UnitKey>,
        read: impl FnOnce(&crate::World, UnitView<'_>) -> R,
    ) -> Option<R> {
        self.select(LiveUnit(key.into()), read)
    }
    /// Finish the notification and collect any reaction inputs before live
    /// placement, tracing or reflexes can reenter the player.
    pub(crate) fn notify<N: PlayerMutation>(&self, notice: N) -> N::Output {
        self.owner.update(|world| notice.apply_in(world))
    }
}

enum UnitArrival<'a> {
    Placed(&'a Arc<crate::app::capture::Recording>),
    Completed,
}
struct ArrivalNotice<'a> {
    kind: UnitArrival<'a>,
    player: crate::ai::CpHandle,
    unit: u64,
}

/// Apply the notification and placement together. Adopting a completed
/// building may call back into the game, so return it to the caller.
impl PlayerMutation for ArrivalNotice<'_> {
    type Output = bool;
    fn apply_in(self, world: &mut crate::World) -> bool {
        let Self { kind, player, unit } = self;
        if unit != 0 {
            let event = match kind {
                UnitArrival::Placed(_) => 3,
                UnitArrival::Completed => 4,
            };
            crate::ai::units_bind::unit_notice(player, event, unit).apply_in(world);
        }
        match kind {
            UnitArrival::Placed(recording) => {
                let p = world.player_by_handle(player.0).expect("registered player");
                if p.computer().expect("computer player").fields.mActive {
                    ops::unit_added(world, player.0, unit, recording);
                }
                false
            }
            UnitArrival::Completed => LiveUnit(unit.into())
                .select_in(world)
                .and_then(|u| u.class_in(world))
                .is_some_and(|c| c.land_building()),
        }
    }
}

struct LoadTown(u64, [i32; 2]);

impl PlayerMutation for LoadTown {
    type Output = Option<Arc<EeCpPlacementObj>>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let cp = world.player_by_handle_mut(self.0)?.computer_mut()?;
        let placement = cp.objects.placement.as_mut()?;
        Arc::make_mut(placement).town = self.1;
        Some(placement.clone())
    }
}

pub(crate) fn unit_placed_in(cp: Cp<'_>, unit: u64) {
    let (owner, player) = (cp.owner, cp.me());
    let s = cp.scope(cpev::UNIT_PLACED);
    s.u(unit);
    pk::own_unit_placed(owner, player, unit);
    let kind = UnitArrival::Placed(&cp.session().shared.recording);
    cp.notify(ArrivalNotice { kind, player: cp.cp_handle(), unit });
}

/// Completion and airport registration use the same live player record.
/// The recording state is sampled after the world borrow has ended.
pub(crate) fn completion_context(world: &crate::World, player: u64) -> Option<EeCpPlaceCtx> {
    let (_, computer) = pk::Recipient::Player(player).select_in(world)?;
    Some(context_in(world, computer?).expect("registered computer player"))
}

pub(crate) fn unit_completed_in(owner: &dyn crate::world::game_hooks::GameWorld, mut ctx: EeCpPlaceCtx, unit: u64) {
    ctx.capture = ctx.session.shared.recording.active();
    let cp = Cp { owner, ctx };
    let (owner, player) = (cp.owner, cp.me());
    let s = cp.scope(cpev::UNIT_COMPLETED);
    s.u(unit);
    pk::own_unit_completed(owner, player, unit);
    if cp.notify(ArrivalNotice { kind: UnitArrival::Completed, player: cp.cp_handle(), unit }) {
        pg::centers_adopt_in(&cp, unit);
    }
}

pub(crate) fn unit_taken_in(cp: Cp<'_>, unit: u64, swapped: bool) {
    let (owner, player) = (cp.owner, cp.me());
    let s = cp.scope(cpev::UNIT_TAKEN);
    s.u(unit).i(swapped as i64);
    pk::own_unit_taken(owner, player, unit, swapped);
    let trace = cp.trace_on();
    if unit != 0 && !swapped {
        let notice = crate::ai::units_bind::TakenNotice { player: cp.cp_handle(), unit, trace };
        if let Some(line) = cp.notify(notice) {
            line.write();
        }
    }
    if trace && !swapped {
        crate::ai::next_game::trace_death_in(owner, cp.cp_handle(), unit);
    }
    // Resolve the class once after the trace. Recording a loss only edits
    // NextState's event list. Release the borrow before centre callbacks.
    let building = cp.read_unit(unit, |world, u| {
        let Some(class) = u.class_in(world) else { return false };
        if !swapped {
            crate::ai::next_game::next_event_add_in(
                world.player_by_handle(player).expect("registered player"),
                crate::ai::next_value::ViewEvent {
                    kind: ops::NEXT_EVENT_UNIT_LOST,
                    unit_type: class.unit_type() as i32,
                    count: 1,
                },
            );
        }
        class.land_building()
    });
    if building == Some(true) {
        pg::centers_release_in(&cp, unit);
    }
}

/// Retain only the original ordered pairs and the recipient currently
/// receiving them. Look up the next player after all callbacks for this one.
pub(crate) struct SwapNotifications {
    slots: std::ops::Range<usize>,
    pairs: Vec<(u64, u64)>,
    current: Option<SwapRecipient>,
    scope: Option<EeCpPlaceScope>,
}

struct SwapRecipient {
    player: u64,
    computer: Option<EeCpPlaceCtx>,
    remaining: std::ops::Range<usize>,
    adopt: Option<u64>,
}

impl SwapNotifications {
    pub(crate) fn new(limit: usize, swaps: Vec<[usize; 2]>) -> Self {
        let pairs = swaps.into_iter().map(|[old, new]| (old as u64, new as u64)).collect();
        Self { slots: 1..limit, pairs, current: None, scope: None }
    }

    /// A computer's event surrounds its AI notification, adoptions and
    /// base-player notification. Only the latter two need game callbacks.
    pub(crate) fn advance(&mut self, world: &mut crate::World) -> bool {
        if self.current.is_none() {
            if let Some(scope) = self.scope.take() {
                scope.finish_event(world);
            }
            let Some((player, computer)) = self.slots.find_map(|slot| pk::Recipient::Slot(slot).select_in(world))
            else {
                return false;
            };
            let computer = computer.map(|p| context_in(world, p).expect("registered computer player"));
            if let Some(ctx) = &computer {
                self.scope = pc::event_in(world, &ctx.session.shared.recording, ctx.player, cpev::UNITS_SWAPPED);
                if let Some(note) = self.scope.as_mut() {
                    note.word(self.pairs.len() as u32);
                }
                crate::ai::units_bind::swaps_notice(crate::ai::CpHandle(ctx.player), &self.pairs).apply_in(world);
            }
            self.current = Some(SwapRecipient { player, computer, remaining: 0..self.pairs.len(), adopt: None });
        }
        let recipient = self.current.as_mut().unwrap();
        if recipient.computer.is_some() {
            recipient.adopt = ops::next_drop_site(world, &self.pairs, &mut recipient.remaining);
        }
        true
    }

    pub(crate) fn deliver(&mut self, owner: &dyn crate::world::game_hooks::GameWorld) {
        let recipient = self.current.as_mut().expect("pending swap notification");
        if let Some(new) = recipient.adopt.take() {
            let mut ctx = recipient.computer.clone().expect("computer adoption");
            ctx.capture = ctx.session.shared.recording.active();
            pg::centers_adopt_in(&Cp { owner, ctx }, new);
        } else {
            pk::own_units_swapped(owner, recipient.player, &self.pairs);
            self.current = None;
        }
    }
}

pub(crate) fn unit_stranded_in(cp: Cp<'_>, unit: u64) {
    let s = cp.scope(cpev::UNIT_STRANDED);
    s.u(unit);
    cp.notify(pk::Stranded { player: cp.me(), unit });
}

/// One defender's CPEV stays open across naval orders and citizen
/// reactions. Attacker credit and alerts follow the final reaction.
pub(crate) struct DamageTaken {
    ctx: EeCpPlaceCtx,
    scope: Option<EeCpPlaceScope>,
    unit: u64,
    attacker: i32,
    building: bool,
    complex: u64,
    steps: ops::DamageSteps,
}

pub(crate) enum DamageResponse {
    Naval(crate::world::view::WorldPublication, u64),
    Trace,
    Danger(crate::world::view::WorldPublication, bool),
}

impl DamageTaken {
    pub(crate) fn begin_in(world: &mut crate::World, unit: u64, hit: (u32, i32)) -> Option<Self> {
        let (attacker, amount) = (hit.0 as i32, hit.1);
        let (player, computer) = pk::Recipient::Unit(unit).select_in(world)?;
        let Some(computer) = computer else {
            crate::units::player_body::record_damage(world, player, hit.0 as usize, amount);
            return None;
        };
        let ctx = context_in(world, computer).expect("registered computer player");
        let view = LiveUnit(unit.into()).select_in(world);
        let category = view.and_then(|u| u.class_in(world)).map_or(0, |c| c.category() as u32);
        let mut scope = pc::event_in(world, &ctx.session.shared.recording, player, cpev::DAMAGE_TAKEN);
        if let Some(record) = &mut scope {
            record.word(hit.0);
            record.word(amount as u32);
            record.word(view.map_or(0xffff_fffe, |u| u.id()));
        }
        let notice = crate::ai::units_bind::DamageNotice {
            me: crate::ai::CpHandle(player),
            attacker_player: attacker,
            amount,
            unit,
            uid: view.and_then(|u| u.unit_id()),
        };
        crate::units::player_body::record_damage(world, player, attacker as usize, amount);
        let (building, complex) = notice.apply_in(world);
        Some(Self { ctx, scope, unit, attacker, building, complex, steps: ops::damage_steps(category, attacker) })
    }

    fn enemy(
        world: &crate::World,
        me: crate::ai::CpHandle,
        attacker: i32,
    ) -> Option<(crate::world::view::WorldPublication, bool)> {
        let owner = world.player_by_handle(me.0)?;
        let view = WorldView::from_world(world)?;
        if attacker <= 0 || attacker as u64 >= view.num_players() {
            return None;
        }
        let other = view.player(attacker as usize)?;
        if other.handle() == me.0 || PlayerView::from_player(owner).enemy(other.id() as usize) == 0 {
            return None;
        }
        let publication = crate::world::view::WorldPublication::for_player(Some(PlayerView::from_player(owner)));
        Some((publication, other.player().is_human()))
    }

    pub(crate) fn advance_in(&mut self, world: &mut crate::World) -> Option<DamageResponse> {
        let me = crate::ai::CpHandle(self.ctx.player);
        let id = self.ctx.player_id as u64;
        for step in self.steps.by_ref() {
            match step {
                ops::DamageStep::Naval => {
                    if !self.ctx.session.switches().naval_flee_on(id) || self.building || self.complex == 0 {
                        continue;
                    }
                    let Some((publication, _)) = Self::enemy(world, me, self.attacker) else { continue };
                    if me.units_in(world).is_some_and(|s| !s.reflex_naval_flee) {
                        continue;
                    }
                    let last = UnitView::from_world_handle(world, self.complex)
                        .map_or(0, |u| world.units().handle_of_opt(u.last_attacker_id()));
                    return Some(DamageResponse::Naval(publication, last));
                }
                ops::DamageStep::Citizen => {
                    let p = world.player_by_handle_mut(me.0).expect("registered player");
                    p.computer_mut().expect("computer player").fields.mCitizenDamaged = true;
                    if crate::ai::personality::trace_on(&self.ctx.session) {
                        return Some(DamageResponse::Trace);
                    }
                }
                ops::DamageStep::Danger => {
                    let Some((publication, human)) = Self::enemy(world, me, self.attacker) else { continue };
                    let unit_id = UnitView::from_world_handle(world, self.complex).map(|u| u.id() as i32);
                    let Some(militia) = me.danger_response(world, unit_id) else { continue };
                    if human
                        || self.ctx.session.switches().experiment(id, "flee")
                        || self.ctx.session.switches().militia_on(id)
                    {
                        return Some(DamageResponse::Danger(publication, militia));
                    }
                }
            }
        }
        if let Some(scope) = self.scope.take() {
            scope.finish_event(world);
        }
        None
    }

    pub(crate) fn deliver(&self, owner: &dyn crate::world::game_hooks::GameWorld, response: DamageResponse) {
        let mut ctx = self.ctx.clone();
        ctx.capture = ctx.session.shared.recording.active();
        let cp = Cp { owner, ctx };
        let me = cp.cp_handle();
        match response {
            DamageResponse::Naval(publication, last) => crate::ai::next_game::reflex::ee_ai_next_naval_flee(
                &cp,
                owner,
                &publication.read_for(owner),
                me,
                self.unit,
                last,
            ),
            DamageResponse::Trace => crate::ai::next_game::trace_hit_in(owner, me, self.attacker, self.unit),
            DamageResponse::Danger(publication, militia) => crate::ai::next_game::reflex::ee_ai_next_note_danger(
                &cp,
                owner,
                &publication.read_for(owner),
                me,
                self.unit,
                self.attacker as u32,
                militia,
            ),
        }
    }
}

/// `PayImprovement`: EEPlayer's (the classic's ledger is gone since stage 6).
///
/// # Safety
/// As [`ee_cp_pl_set_combat_state`]; `class` is 0 or a live class.
pub fn pay_improvement(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, class: u64, improvement: i32) {
    let target = recipient(owner, pk::Recipient::Player(player), |world, _| {
        ClassView::from_world_handle(world, class).map_or(-1, |c| c.unit_type() as i32)
    })
    .expect("pinned recipient");
    let _scope = target.computer.map(|(cp, unit_type)| {
        let s = cp.scope(cpev::PAY_IMPROVEMENT);
        s.i(unit_type as i64).i(improvement as i64);
        s
    });
    pk::own_pay_improvement(owner, player, class, improvement);
}

pub fn pay(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, tech: u64, unit_type: i32, fraction: f32) {
    let target =
        recipient(owner, pk::Recipient::Player(player), |world, p| (is_node_epoch(world, tech), p.saved.mResourceCaps))
            .expect("pinned recipient");
    let Some((cp, (epoch, before))) = target.computer else {
        return pk::own_pay(owner, player, tech, unit_type, fraction);
    };
    if epoch && cp.cheat_on(ops::CHEAT_EPOCHS) {
        return;
    }
    if !cp.trace_on() {
        pk::own_pay(owner, player, tech, unit_type, fraction);
        return;
    }
    pk::own_pay(owner, player, tech, unit_type, fraction);
    let (cost, facts) = cp
        .select(super::Owner::Player(player), |world, owner| {
            let after = owner.saved.mResourceCaps;
            let cost: [i32; 5] = std::array::from_fn(|r| before[r + 2].wrapping_sub(after[r + 2]));
            let facts = crate::tech::tree_objects::from_handle(tech as i64)
                .and_then(|id| world.tech().node_data(id))
                .map(|data| data.fields.mUnitClass)
                .filter(|&made| made > 0)
                .and_then(|made| world.unit_classes().at(made as usize))
                .map(|class| {
                    let f = &class.fields;
                    let military = f.mIsAttackUnit || f.mIsDefenseUnit;
                    (f.mCategory, super::player_world::building(f.mCategory), military)
                });
            (cost, facts)
        })
        .expect("ee_sim::cp: null player handle");
    let kind = ops::pay_kind(epoch, facts);
    let id = cp.ctx.player_id as u32;
    if id < 64 && (0..=7).contains(&kind) && cp.experiment("spending") {
        crate::ai::next_game::trace::trace_spend(cp.session(), id, kind, &cost);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The goals

/// Capture the action and the initial roster together with the original
/// queue length. Clearing each passenger may change the live manifest.
enum IdleTransport {
    Load { goal: u64, roster: std::vec::IntoIter<crate::ids::UnitId>, changed: bool },
    RetryUnload(u64),
}

impl IdleTransport {
    fn read(world: &crate::World, owner: &crate::world::Player, unit: &UnitView<'_>) -> Option<Self> {
        let goal = unit.active_goal_handle();
        match unit.active_goal_in(world)?.0 {
            ops::GOAL_LOAD_TRANSPORT if !crate::units::load::passengers_in(world, goal).is_empty() => {
                let roster: Vec<_> =
                    PlayerView::from_player(owner).units_in(world).filter_map(|u| u.unit_id()).collect();
                Some(Self::Load { goal, roster: roster.into_iter(), changed: false })
            }
            ops::GOAL_UNLOAD_TRANSPORT if unit.complex_fields().mIsDetachedFromAI && unit.cargo_len() > 0 => {
                Some(Self::RetryUnload(goal))
            }
            _ => None,
        }
    }
}

/// Only operations that can call the game leave the unit step.
pub(crate) enum GoalCallback {
    Passenger(u64),
    ClearLoad(Option<u64>),
    RetryUnload(u64),
    Return { class: u64, berth: u64 },
    ClearGoals,
    Leave(crate::ids::GroupId),
}

impl GoalCallback {
    pub(crate) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        pending: Option<&mut GoalDone>,
    ) {
        match self {
            Self::Leave(group) => crate::units::group_obj::remove_unit(
                &mut crate::units::group_host::GameGroups::for_owner(owner),
                ptr_mut(group.to_raw()),
                unit,
            ),
            Self::Passenger(complex) => {
                pw::clear_goals(owner, complex);
                pw::start_action(owner, complex, ops::ACTION_IDLE);
            }
            Self::Return { class, berth } => {
                pending.expect("computer transport").returning = send_to_nearest_base(owner, unit, (class, berth));
            }
            Self::ClearGoals => pw::clear_goals(owner, unit),
            Self::ClearLoad(load) => {
                if let Some(g) = load {
                    if crate::units::goal_obj::invoke_in(
                        owner,
                        g,
                        crate::units::rust_goal::GoalAction::Evaluate,
                        (unit, ops::TRIGGER_AT_RENDEZVOUS as u32 as u64),
                    ) != 0
                    {
                        let mut data = crate::units::rust_goal::EeUnitsGoalIo::default();
                        crate::units::goal_obj::invoke_io_in(
                            owner,
                            g,
                            crate::units::rust_goal::GoalAction::LoadFields,
                            (0, 0),
                            &mut data,
                        );
                        let (x, y) = (data.i[0] as i32 as i64, data.i[1] as i32 as i64);
                        crate::units::cu_cargo::unload_cargo_at_tile(
                            &mut crate::units::cu_body::game::Game::for_owner(owner),
                            unit,
                            x,
                            y,
                            true,
                        );
                    }
                }
                pw::clear_goals(owner, unit);
            }
            Self::RetryUnload(g) => {
                // GetUnloadTransport(&x, &y): the goal's own fields
                let mut gio = crate::units::rust_goal::EeUnitsGoalIo::default();
                crate::units::goal_obj::invoke_io_in(
                    owner,
                    g,
                    crate::units::rust_goal::GoalAction::UnloadFields,
                    (0, 0),
                    &mut gio,
                );
                let new = crate::units::goal_calls::unload_in(owner, true, unit, [gio.i[0] as i32, gio.i[1] as i32]);
                if crate::units::goal_obj::invoke_in(
                    owner,
                    new,
                    crate::units::rust_goal::GoalAction::UnloadCanUnload,
                    (0, 0),
                ) != 0
                {
                    crate::units::goals::unit_queue_goal_in(
                        owner,
                        unit,
                        crate::units::goals::QueueEntry { index: 0, goal: new },
                    );
                }
            }
        }
    }
}

/// `SendToNearestBase`: an empty naval, helicopter or space transport to the berth of its nearest dock, airport or
/// space dock, detached from the AI.
fn nearest_base(world: &crate::World, slot: i32, uid: crate::ids::UnitId) -> Option<GoalCallback> {
    let u = UnitView::from_world_id(world, uid)?;
    // The idle action may remove or replace the original transport.
    if !pw::repairable(world, &u) || u.cargo_len() != 0 {
        return None;
    }
    let class = u.class_in(world)?;
    let base = match class.category() as u32 {
        ops::CATEGORY_NAVAL_TRANSPORT => ops::TYPE_DOCK,
        ops::CATEGORY_HELICOPTER_TRANSPORT => ops::TYPE_AIRPORT,
        ops::CATEGORY_SPACE_TRANSPORT => ops::TYPE_SPACE_DOCK,
        _ => return None,
    };
    // Like Roster::Slot use the published player list even during loading.
    let mut sorted = WorldView::from_world(world)
        .and_then(|header| header.player(slot as usize))
        .map(|owner| ops::base_tiles(world, owner, base))
        .unwrap_or_default();
    let tile = (u.rts_fields().mTileX, u.rts_fields().mTileY);
    let session = crate::units::uu_note::Session::from_world(world);
    // PlayerUnitsOfType records the unsorted ids, including an empty result.
    {
        let note = crate::units::uu_note::Note::for_session(40, Some(session));
        note.i(base.into()).i(slot.into()).ids(std::iter::empty());
        note.i(i64::from(sorted.len() as i32)).ids(sorted.iter().map(|u| u.id));
    }
    if sorted.is_empty() {
        return None;
    }
    crate::units::msvc_sort::sort_by(&mut sorted, |a, b| {
        ops::tile_distance(tile, a.tile) < ops::tile_distance(tile, b.tile)
    });
    Some(GoalCallback::Return { class: class.handle(), berth: sorted[0].handle })
}

fn send_to_nearest_base(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    berth: (u64, u64),
) -> Option<ops::ReturnToBase> {
    let point = [0.0f32; 3];
    let mut m = [[0.0f32; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    let found = crate::units::uu_ffi::dock_ship_placement_in(owner, point, berth, (false, true), &mut m);
    if found {
        let goal = crate::units::goal_calls::goal_new_location_in(
            owner,
            false,
            crate::units::location::EeUnitsLocationGoal {
                location: [m[0][3], m[1][3], m[2][3]],
                forced_move: true,
                should_face: false,
                yaw: 0.0,
                ..Default::default()
            },
        );
        let queued = crate::units::goals::append_and_set_owner_in(
            owner,
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
        );
        Some(ops::ReturnToBase { unit, queued })
    } else {
        None
    }
}

/// Keep the original generation and queue length through transport callbacks.
/// Re-read passengers, cargo and the current goals before each decision.
pub(crate) struct GoalDone {
    player: crate::ai::CpHandle,
    slot: i32,
    unit: u64,
    uid: crate::ids::UnitId,
    scope: Option<EeCpPlaceScope>,
    transport: Option<IdleTransport>,
    seek_base: bool,
    returning: Option<ops::ReturnToBase>,
    check_load: bool,
    finished: bool,
}

impl GoalDone {
    pub(crate) fn start(step: &crate::units::step::UnitStep<'_>, player: u64) -> Self {
        let world = &*step.world;
        let owner = world.player_by_handle(player).expect("registered computer player");
        let uid = step.key.expect("completed unit");
        let u = UnitView::from_world_id(world, uid).expect("completed unit");
        let transport =
            u.class_in(world).is_some_and(|c| c.unit_class().fields.is_transport()) && !held_in(world, owner, uid);
        let seek_base = transport
            && crate::units::goals::with_queue_in(world, step.handle, 0, |q| q.goals.len() == 1).unwrap_or(false);
        let action = transport.then(|| IdleTransport::read(world, owner, &u)).flatten();
        let mut scope = pc::event_in(world, &owner.ai_session().shared.recording, player, cpev::UNIT_GOAL_DONE);
        if let Some(note) = scope.as_mut() {
            note.word(u.id());
        }
        Self {
            player: crate::ai::CpHandle(player),
            slot: owner.raw_id() as i32,
            unit: step.handle,
            uid,
            scope,
            transport: action,
            seek_base,
            returning: None,
            check_load: transport,
            finished: false,
        }
    }

    pub(crate) fn advance(&mut self, world: &mut crate::World) -> Option<GoalCallback> {
        match &mut self.transport {
            Some(IdleTransport::Load { goal, roster, changed }) => {
                let passengers = crate::units::load::passengers_in(world, *goal);
                if let Some(complex) = ops::next_idle_passenger(world, roster, passengers) {
                    *changed = true;
                    return Some(GoalCallback::Passenger(complex));
                }
                let (changed, goal) = (*changed, *goal);
                self.transport = None;
                if changed {
                    let cargo = UnitView::from_world_id(world, self.uid).is_some_and(|u| u.cargo_len() > 0);
                    return Some(GoalCallback::ClearLoad(cargo.then_some(goal)));
                }
            }
            Some(IdleTransport::RetryUnload(goal)) => {
                let retry = GoalCallback::RetryUnload(*goal);
                self.transport = None;
                return Some(retry);
            }
            None => {}
        }
        if std::mem::take(&mut self.seek_base) {
            if let Some(callback) = nearest_base(world, self.slot, self.uid) {
                return Some(callback);
            }
        }
        if let Some(order) = self.returning.take() {
            order.apply_in(world);
        }
        if std::mem::take(&mut self.check_load) && ops::empty_load_goal(world, self.unit, Some(self.uid)) {
            return Some(GoalCallback::ClearGoals);
        }
        if !std::mem::replace(&mut self.finished, true)
            && !crate::units::goals::with_queue_in(world, self.unit, 0, |q| q.goals.len() > 1).unwrap_or(false)
        {
            crate::ai::units_bind::unit_notice(self.player, 5, self.unit).apply_in(world);
            let held = world.player_by_handle(self.player.0).is_some_and(|p| held_in(world, p, self.uid));
            if let Some(group) = ops::finish_idle(world, self.uid, held) {
                return Some(GoalCallback::Leave(group));
            }
        }
        if let Some(scope) = self.scope.take() {
            scope.finish_event(world);
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The epochs and the civilization

/// Reset the current epoch's SOL and resolve the reached node on the
/// same tree. The epoch walk itself calls the host outside this edit.
struct ReachEpoch {
    player: u64,
    epoch: i32,
}
struct EpochWalk {
    tree: crate::tech::nodes::BoundTree,
    node: crate::ids::TechNodeId,
}

impl PlayerMutation for ReachEpoch {
    type Output = (bool, Option<EpochWalk>);
    fn apply_in(self, w: &mut crate::World) -> Self::Output {
        if !(0..w.tech().epoch_count()).contains(&self.epoch) {
            return (false, None);
        }
        let walk = (|| {
            let tree = w.player_by_handle(self.player)?.objects.mTechnologies?;
            let loading = WorldView::from_world(w).is_some_and(|v| v.loading_saved_game());
            let tech = w.tech_mut();
            if !loading {
                let epoch = tech.tree_fields(tree).mCurrentEpoch;
                if let Some(node) = tech.tree_get(tree, epoch) {
                    tech.fields_mut(node).mCurrentSOL = 0;
                }
            }
            let id = tech.tree_get(tree, self.epoch)?;
            if !tech.node(id)?.is_epoch() {
                return None;
            }
            Some(EpochWalk { tree: crate::tech::nodes::BoundTree::of_node(w, id)?, node: id })
        })();
        (true, walk)
    }
}

fn enter_epoch_in(cp: &Cp<'_>, owner: &dyn crate::world::game_hooks::GameWorld, epoch: i32, node: Option<EpochWalk>) {
    let s = cp.scope_in(owner, cpev::ENTER_EPOCH);
    s.i(epoch as i64);
    if let Some(node) = node {
        node.tree.walk_in(owner).research_epoch_kind(node.node, 7);
    }
    for kind in [
        super::events::EE_CP_FAVORITE_LAND,
        super::events::EE_CP_FAVORITE_SEA,
        super::events::EE_CP_FAVORITE_AIR,
        super::events::EE_CP_FAVORITE_SPACE,
    ] {
        pg::choose_favorite_in(cp, kind);
    }
    pg::retire_obsolete_units_in(cp);
    s.close_in(owner);
}

pub fn epoch_reached_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, epoch: i32) {
    let cp = Cp::in_world(owner, player);
    let s = cp.scope_in(owner, cpev::EPOCH_REACHED);
    s.i(epoch as i64);
    let (real, node) = cp.notify(ReachEpoch { player, epoch });
    if real {
        enter_epoch_in(&cp, owner, epoch, node);
    }
    s.close_in(owner);
}

struct MediaEpoch(i32);
impl crate::units::player::PlayerQuery for MediaEpoch {
    type Output = Option<(ops::EpochMedia, crate::tech::node_media::NodeMedia, usize)>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        if !(0..world.tech().epoch_count()).contains(&self.0) {
            return None;
        }
        let id = world.player_by_handle(player)?.objects.mTechnologies?;
        let node = world.tech().tree_get(id, self.0).expect("the epoch's node");
        let owner = crate::tech::tree_objects::tree_owner_in(world, id);
        world.tech().tree(world.tech().fields(node).mTree?)?;
        let mut nodes = ops::EpochMedia::new(world.tech().epoch_nodes(node));
        let first = nodes.next_in(world.tech())?;
        Some((nodes, first, owner as usize))
    }
}

pub fn epoch_media(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, epoch: i32, loaded: bool) {
    use crate::units::player::PlayerQuery;
    let target = recipient(owner, pk::Recipient::Player(player), |world, _| MediaEpoch(epoch).read(world, player))
        .expect("pinned recipient");
    if let Some((_cp, Some((mut nodes, first, tree_owner)))) = target.computer {
        first.apply(owner, tree_owner, loaded);
        while nodes.has_remaining() {
            let Some(media) = crate::tech::store::with_in(owner, |store, _| nodes.next_in(store)) else { break };
            media.apply(owner, tree_owner, loaded);
        }
    }
}

struct CivilizationChoice {
    scope: Scope<'static>,
    file: Option<&'static [u8]>,
}

// ---------------------------------------------------------------------------------------------------------------
// The tick

fn trace_manager(cp: &Cp<'_>, name: &'static str) -> &'static str {
    crate::ai::trace_line::scope(cp.session(), name)
}

/// The start's trace line (the trace on): the difficulty, the personality, the cheats, the engine.
fn trace_start(ctx: &EeCpPlaceCtx, player: &crate::world::Player, entries: &[crate::ai::manifest::Entry]) {
    if !crate::ai::personality::trace_on(&ctx.session) {
        return;
    }
    let id = ctx.player_id as u64;
    let (difficulty, cheating, cost100, aggression, extra) = {
        let f = &player.computer().expect("computer player").fields;
        (f.mDifficulty, i32::from(f.mIsCheating), f.scale_cost(100), f.mComputerAggression as i32, f.mExtraResources)
    };
    let cheats = ctx.session.switches().cheats(id, ctx.lobby_options().mDifficulty);
    let extra = if cheats & ops::CHEAT_EXTRA as i32 != 0 { extra } else { 0 };
    let engine = crate::ai::next_game::engine_name_of(player);
    let entry = crate::ai::manifest::find_id(entries, &engine).map(|index| &entries[index]);
    let sees_all = entry.is_some_and(|e| e.sees_all);
    let fills = entry.is_some_and(|e| e.fills_garrison);
    let sees_all = if sees_all { " sees_all=1" } else { "" };
    let fills = if fills { " fills_garrison=1" } else { "" };
    let exp = ctx.session.switches().experiment_names(id);
    let mut text = format!(
        "difficulty={difficulty} personality={} cheats={} cheating={cheating} cost100={cost100} extra={extra} aggression={aggression} demand={} exp={} engine=",
        String::from_utf8_lossy(&ctx.session.switches().rule(id).id),
        crate::ai::switches::cheat_names(cheats),
        i32::from(ctx.session.switches().demand_split_on(id)),
        exp.to_string_lossy(),
    )
    .into_bytes();
    text.extend_from_slice(&engine);
    text.extend_from_slice(sees_all.as_bytes());
    text.extend_from_slice(fills.as_bytes());
    let view = Some(PlayerView::from_player(player));
    let time = crate::world::view::WorldPublication::for_player(view).read().view().map_or(0, |v| v.game_time() as u32);
    crate::ai::trace_line::TraceSample::from_player(time, view).write(None, b"start", &text);
}

/// Owned facts captured when the schedule selects an active seat.
pub(crate) struct ScheduledPlayer {
    ctx: EeCpPlaceCtx,
    starting: bool,
    observer: bool,
}

impl ScheduledPlayer {
    pub(crate) fn active_in(world: &crate::World, player: u64) -> Option<Self> {
        if player == 0 {
            return None;
        }
        let p = world.player_by_handle(player).expect("registered player");
        let fields = &p.computer().expect("computer player").fields;
        fields.mActive.then(|| Self {
            ctx: context_in(world, p).expect("computer player"),
            starting: !fields.mIsStarted,
            observer: p.rts.mObserverMode,
        })
    }
}

/// The first update may need a game or user file. Keep the capture scope
/// open across that load, without retaining any World references.
pub(crate) struct Update<'t> {
    strategy: Option<crate::ai::next_game::Strategy<'t>>,
    cp: Cp<'static>,
    saved: &'static str,
    start: ops::Start,
    choice: Option<CivilizationChoice>,
    cursor: ops::TurnCursor,
    strategy_scope: Option<&'static str>,
}

impl<'t> Update<'t> {
    pub(crate) fn prepare(seat: ScheduledPlayer, scripts: crate::ai::next_game::ScriptInputs<'t>) -> Self {
        let ScheduledPlayer { mut ctx, starting, observer } = seat;
        let player = ctx.player;
        ctx.capture = ctx.session.shared.recording.active();
        let cp = Cp { owner: scripts.owner, ctx };
        let saved = trace_manager(&cp, "cp");
        pc::ee_cp_capture_thread(&cp.ctx.session.shared.recording);
        if starting {
            if !observer {
                crate::ai::next_game::ee_ai_next_prepare(cp.session(), cp.cp_handle(), scripts);
            }
            if cp.cheat_on(ops::CHEAT_REVEAL) {
                crate::units::tile_sight_host::explore_unseen_in(scripts.owner, player);
            }
        }
        Self {
            cp,
            saved,
            start: ops::Start::new(starting),
            choice: None,
            cursor: Default::default(),
            strategy_scope: None,
            strategy: None,
        }
    }

    /// Consult lobby switches outside the edit and only after the choice
    /// capture has closed.
    pub(crate) fn start_bonus(&mut self) -> Option<bool> {
        self.start.take_bonus(self.choice.is_some()).then(|| self.cp.cheat_on(ops::CHEAT_EXTRA))
    }

    /// Commit the choice before closing its capture, then the bonus and
    /// strategy bookkeeping together. Only external actions leave the edit.
    pub(crate) fn advance_in(
        &mut self,
        world: &mut crate::World,
        time: u32,
        bonus: Option<bool>,
        scripts: crate::ai::next_game::ScriptInputs<'t>,
    ) -> Option<ops::TurnAction> {
        let player = self.cp.me();
        if self.start == ops::Start::Islands {
            let p = world.player_by_handle(player).expect("registered player");
            trace_start(&self.cp.ctx, p, scripts.catalog);
            let now = clock(world);
            let p = world.player_by_handle_mut(player).expect("registered player");
            if self.start.islands(&mut p.computer_mut().expect("computer player").fields, now) {
                return Some(ops::TurnAction::InitialRegroup);
            }
        }
        if self.start == ops::Start::Select {
            self.start = ops::Start::Bonus;
            let map = (self.cp.ctx.lobby_options().mLoadType == 0).then(|| ops::CivilizationMap::read(world, player));
            return Some(ops::TurnAction::ChooseCivilization(map));
        }
        if let Some(choice) = &self.choice {
            let p = world.player_by_handle_mut(player).expect("registered player");
            if let Some(name) = choice.file {
                // Remember the choice even if the file failed to load.
                p.names.mCivilizationFile.assign_bytes(name);
            }
            return Some(ops::TurnAction::Civilization(ops::civ_hash(&p.names.mCivilizationFile.bytes_vec())));
        }
        if let Some(p) = self.cursor.begin_in(world, player, bonus) {
            self.strategy_scope = Some(trace_manager(&self.cp, "next"));
            crate::ai::next_game::ensure_next_state(p);
        }
        let action = self.cursor.next_in(world, player, time);
        if let Some(ops::TurnAction::Engine { population }) = action {
            if population {
                RecountPopulation(&self.cp.ctx).apply_in(world);
                let p = world.player_by_handle_mut(player).expect("registered player");
                ops::finish_population(p, time);
            }
            if self.strategy.is_none() {
                self.strategy = crate::ai::next_game::Strategy::new(scripts, self.cp.cp_handle());
            }
            if let Some(strategy) = &mut self.strategy {
                strategy.advance_in(world, self.cp.session(), time);
            }
        } else if !matches!(action, Some(ops::TurnAction::Regroup)) {
            // A missing placement or technology tree skips the engine entirely.
            if let Some(outer) = self.strategy_scope.take() {
                trace_manager(&self.cp, outer);
            }
        }
        action
    }

    /// The driver releases the World before capture, Lua, or any unit action.
    pub(crate) fn dispatch(
        &mut self,
        action: ops::TurnAction,
        time: u32,
        scripts: crate::ai::next_game::ScriptInputs<'_>,
    ) -> Option<&'static [u8]> {
        let cp = &self.cp;
        match action {
            ops::TurnAction::InitialRegroup => regroup(cp),
            ops::TurnAction::ChooseCivilization(map) => {
                let map = map?;
                let scope = cp.scope_in(scripts.owner, cpev::CHOOSE_CIVILIZATION);
                let file = pg::choose_civilization_in(cp, map.epoch, map.waterless, map.space);
                self.choice = Some(CivilizationChoice { scope, file });
                return file;
            }
            ops::TurnAction::Civilization(hash) => {
                let scope = self.choice.take().expect("pending civilization").scope;
                scope.i(hash as i32 as i64);
                scope.close_in(scripts.owner);
            }
            ops::TurnAction::Regroup => update_groups(cp),
            ops::TurnAction::Engine { .. } => {
                if let Some(strategy) = &mut self.strategy {
                    if !strategy.issue(cp) {
                        return None;
                    }
                    self.strategy.take().expect("completed strategy").finish(cp.session(), time, scripts);
                }
                self.cursor.finish_engine();
                trace_manager(cp, self.strategy_scope.take().expect("strategy scope"));
            }
            ops::TurnAction::Kill(unit) => {
                crate::units::unit_calls::game::kill_for(scripts.owner, unit, true, false, false)
            }
            ops::TurnAction::Release(unit) => crate::units::cu_fwd_view::release_unit_ref_in(scripts.owner, unit),
        }
        None
    }

    pub(crate) fn finish(self) {
        trace_manager(&self.cp, self.saved);
    }
}

pub(crate) fn clear_in(cp: Cp<'_>) {
    let (owner, player) = (cp.owner, cp.me());
    pk::own_clear(owner, player);
    pg::centers_delete_in(&cp);
    cp.notify(ops::ClearAfterCenters { player, recording: &cp.session().shared.recording });
}

// ---------------------------------------------------------------------------------------------------------------
// RepairPointers and the deferred restores

/// A load's pending computer managers. The pass owns the queue and consumes
/// it before any of the corresponding players can be released.
#[derive(Default)]
pub struct DeferredManagers(Vec<(u64, i32)>);

impl DeferredManagers {
    pub fn restore_in(self, owner: &dyn crate::world::game_hooks::GameWorld, version: (u32, u32)) {
        for (player, result) in self.0 {
            restore_managers(&Cp::in_world(owner, player), version, result);
        }
    }
}

/// A deferred restore resolves the player again once all towns are available.
pub fn repair_managers_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    ctx: EeCpPlaceCtx,
    version: (u32, u32),
    result: i32,
    deferred: Option<&mut DeferredManagers>,
) -> i32 {
    let player = ctx.player;
    let cp = Cp { owner, ctx };
    if let Some(queue) = deferred {
        queue.0.push((player, result));
        result
    } else {
        restore_managers(&cp, version, result)
    }
}

/// Restore always succeeds, including when placement is absent. Complete
/// PLCE before sampling the attack clock, then release the world before
/// repairing the first resource centre.
struct RestoreCenters<'a>(&'a EeCpPlaceCtx);
impl PlayerMutation for RestoreCenters<'_> {
    type Output = Vec<u64>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let ctx = self.0;
        let scope = pc::placement_in(world, &ctx.session.shared.recording, ctx.player, plce::RESTORE);
        let player = world.player_by_handle(ctx.player).expect("registered player");
        let center = player.computer().expect("computer player").objects.placement.as_ref().map(|p| p.town);
        let sites = center.map(|town| pg::restored_sites(world, ctx, town));
        let player = world.player_by_handle_mut(ctx.player).expect("registered player");
        let placement = &mut player.computer_mut().expect("computer player").objects.placement;
        if let (Some(p), Some(sites)) = (placement.as_mut(), sites) {
            Arc::make_mut(p).restore_sites(sites);
        }
        if let Some(mut scope) = scope {
            scope.word(0);
            scope.finish_placement(placement.as_deref());
        }
        let now = clock(world);
        let p = world.player_by_handle_mut(ctx.player).expect("registered player");
        let f = &mut p.computer_mut().expect("computer player").fields;
        f.rebase_attack_time(now);
        f.lists().handles().collect()
    }
}

struct RestoreRoster {
    player: u64,
    seed: u32,
    version: (u32, u32),
}

impl PlayerMutation for RestoreRoster {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let p = world.player_by_handle_mut(self.player).expect("registered player");
        p.computer_mut().expect("computer player").fields.mSeed = self.seed as _;
        let p = world.player_by_handle(self.player).expect("registered player");
        let stranded = PlayerView::from_player(p)
            .units_in(world)
            .filter_map(|u| {
                let c = u.class_in(world);
                ops::stranded(
                    u.tile_xy().0 as i32,
                    u.complex_unit_handle_in(world) != 0,
                    u.tile_in(world).map(|t| t.terrain_type()),
                    c.map_or(0, |c| c.unit_type()) as u32,
                    c.map_or(0, |c| c.domains()),
                    c.is_some_and(|c| c.unit_class().fields.mIsProjectile),
                    || pw::can_move_on(world, &u, ops::TERRAIN_CLIFF as i32),
                )
                .then(|| u.handle())
            })
            .collect();
        crate::units::player_lists::append_stranded(world, self.player, stranded);
        let p = world.player_by_handle_mut(self.player).expect("registered player");
        p.computer_mut().expect("computer player").fields.old_expansion_timers(self.version.0, self.version.1);
    }
}

/// If a class disappeared, favorite selection can enter gameplay. Resume
/// the roster walk after the replacement choices in that case.
struct RestoreFavorites {
    success: bool,
    roster: RestoreRoster,
}
impl PlayerMutation for RestoreFavorites {
    type Output = Option<RestoreRoster>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let now = clock(world);
        let p = world.player_by_handle_mut(self.roster.player).expect("registered player");
        let f = &mut p.computer_mut().expect("computer player").fields;
        f.finish_center_restore(now, self.success);
        let favorites = [f.mFavoriteAirType, f.mFavoriteLandType, f.mFavoriteSeaType, f.mFavoriteSpaceType];
        if favorites.into_iter().any(|ty| super::place_world::SiteClass(ty as i32).select_in(world).is_none()) {
            return Some(self.roster);
        }
        self.roster.apply_in(world);
        None
    }
}

fn restore_managers(cp: &Cp<'_>, (major, minor): (u32, u32), result: i32) -> i32 {
    let s = cp.scope(cpev::RESTORE_MANAGERS);
    s.i(major as i64).i(minor as i64).i(result as i64);
    let mut r = result;
    if r == 0 {
        let centers = cp.notify(RestoreCenters(&cp.ctx));
        r = pg::centers_restore_in(cp, (major, minor), &centers);
    }
    let roster = RestoreRoster { player: cp.me(), seed: cp.ctx.player_id % 10, version: (major, minor) };
    if let Some(roster) = cp.notify(RestoreFavorites { success: r == 0, roster }) {
        pg::restore_favorites_in(cp);
        cp.notify(roster);
    }
    s.i(r as i64);
    r
}

// ---------------------------------------------------------------------------------------------------------------
// The load and the save

/// `new EECPPlacement(player)` into `placement`: no town centre tile, a new Rust placement.
/// `EECPPlacement::Load` and `Save`: the town centre tile (U2DPoint's own: x, then y while the result is 0; 4 when
/// the file is closed), in its PLCE scope (TEST ONLY: a load records the result and the state after, a save the state
/// before and the result).
fn placement_file(c: &mut SaveCtx<'_>, file: &mut SaveFile, load: bool) -> i32 {
    let s = c.cp.place_scope_in(c.owner, if load { plce::LOAD } else { plce::SAVE });
    if !load {
        s.state(c.placement.as_deref());
    }
    let mut result = 4;
    if ee_base::fs::FileHandle::from_raw(c.file as usize).is_open() {
        let mut tile = save::Sections::town_tile(c);
        result = save::town_section(file, &mut tile, load);
        if load {
            save::Sections::set_town_tile(c, tile);
        }
    }
    s.i(i64::from(result));
    if load {
        s.state(c.placement.as_deref());
    }
    s.close_in(c.owner);
    result
}

/// The save's callback context: the player and its file.
struct SaveCtx<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    cp: Cp<'a>,
    placement: Option<Arc<EeCpPlacementObj>>,
    file: u64,
    major: u32,
    minor: u32,
}

impl save::Sections for SaveCtx<'_> {
    fn load_placement(&mut self, file: &mut SaveFile) -> i32 {
        placement_file(self, file, true)
    }
    fn save_placement(&mut self, file: &mut SaveFile) -> i32 {
        placement_file(self, file, false)
    }
    fn town_tile(&self) -> [i32; 2] {
        self.placement.as_ref().map_or([0; 2], |p| p.town)
    }
    fn set_town_tile(&mut self, tile: [i32; 2]) {
        self.placement = None;
        self.placement = self.cp.notify(LoadTown(self.cp.me(), tile));
    }
    fn load_center(&mut self, file: &mut SaveFile) -> i32 {
        pg::center_load_in(&self.cp, file, (self.major, self.minor))
    }
    fn save_center(&mut self, file: &mut SaveFile, index: usize) -> i32 {
        pg::center_save_at_in(&self.cp, index, file, (self.major, self.minor))
    }
}

fn file_snapshot(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
) -> (u32, EeCpFields, Option<Arc<EeCpPlacementObj>>) {
    super::Owner::Player(player)
        .read_for(owner, |world, p| {
            let cp = p.computer().expect("computer player");
            (clock(world), cp.fields.clone(), cp.objects.placement.clone())
        })
        .expect("registered player")
}

/// Controller captured before transferring the base player. The computer
/// block uses the same controller even if a nested load changes the roster.
pub struct ComputerArchive<'a> {
    cp: Cp<'a>,
    player: u64,
    archive: crate::units::player_save::SaveFile,
}

impl<'a> ComputerArchive<'a> {
    pub fn capture(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: u64,
        archive: crate::units::player_save::SaveFile,
    ) -> Option<Self> {
        let cp = Cp::controller(owner, player)?;
        Some(Self { cp, player, archive })
    }

    pub fn save(self, r: i32) -> i32 {
        let Self { cp, player, archive } = self;
        let owner = cp.owner;
        let crate::units::player_save::SaveFile { major, minor, file, .. } = archive;
        let (now, snapshot, placement) = file_snapshot(owner, player);
        let mut stream = Stream(file);
        let mut c = SaveCtx { owner, cp, placement, file: file as u64, major, minor };
        let mut sf = SaveFile::new(&mut stream);
        save::save(&mut c, &mut sf, &snapshot, major, minor, now, r)
    }

    /// Load the computer block after the player. The favourites, history and running values are
    /// put back at the first tick (the load's EnterEpoch picks new favourites after this).
    pub fn load(self, r: i32) -> i32 {
        let Self { cp, player, archive } = self;
        let owner = cp.owner;
        let crate::units::player_save::SaveFile { major, minor, file, .. } = archive;
        let mut stream = Stream(file);
        let mut loaded = EeCpLoaded::default();
        let mut sf = SaveFile::new(&mut stream);
        // File operations call the live placement and centre handlers. Never borrow
        // the world across them, and retain their changes even on a partial load.
        let (_, mut snapshot, placement) = file_snapshot(owner, player);
        let mut c = SaveCtx { owner, cp, placement, file: file as u64, major, minor };
        let r = save::load(&mut c, &mut sf, &mut snapshot, major, minor, r, &mut loaded);
        let change = save::LoadedPlayer { player, snapshot, loaded, live: save::has_live_state(major, minor) };
        let pending = c.cp.notify(change);
        pending.enqueue();
        r
    }
}

/// Pending work to apply on the first tick after loading a computer player's state.
pub enum LoadedCpBlock {
    Timers,
    Claims(Vec<Vec<EeCpDangerZone>>),
}

/// Applies loaded danger zones to live computer players on the first tick after load.
pub fn apply_loaded_zones(w: &mut crate::World, zones: Vec<Vec<EeCpDangerZone>>) {
    for (p, z) in zones.into_iter().enumerate() {
        if let Some(pid) = crate::ids::PlayerId::from_index(p) {
            if let Some(cp) = w.computer_player_mut(pid) {
                cp.fields.lists_mut().zones = z;
            }
        }
    }
}

/// Persist experiment timers without changing the active timers on load.
pub fn experiment_timers(world: &mut crate::World, file: u64, load: bool) -> (i32, Option<LoadedCpBlock>) {
    let mut stream = Stream(file as usize);
    let mut sf = SaveFile::new(&mut stream);
    if !load {
        return (super::timers::save_timers(&mut sf, &world.cp_timers.running), None);
    }
    let (r, t) = super::timers::load_timers(&mut sf);
    if let Some(t) = t {
        world.cp_timers.loaded = Some(t);
    }
    (r, (r == 0).then_some(LoadedCpBlock::Timers))
}

/// Resource claims and danger zones share a block and are applied together.
pub fn resource_state(world: &mut crate::World, file: u64, load: bool) -> (i32, Option<LoadedCpBlock>) {
    let mut stream = Stream(file as usize);
    let mut sf = SaveFile::new(&mut stream);
    if !load {
        let running = world.cp_timers.running;
        let n = player_count(world);
        let r = super::timers::save_resource_state(&mut sf, &running, n, |index| {
            crate::ids::PlayerId::new(index as u8)
                .and_then(|pid| world.computer_player(pid))
                .map_or(&[], |cp| cp.fields.lists().zones.as_slice())
        });
        return (r, None);
    }
    let mut zones = Vec::new();
    let (r, claims) = super::timers::load_resource_state(&mut sf, &mut zones);
    if claims.is_some() {
        world.cp_timers.claims = claims;
    }
    (r, (r == 0).then_some(LoadedCpBlock::Claims(zones)))
}

/// The runtime RTS player count, which may differ from occupied simulation slots during load.
pub(super) fn player_count(world: &crate::World) -> u32 {
    WorldView::from_world(world).map_or(0, |w| w.num_players() as u32)
}

// ---------------------------------------------------------------------------------------------------------------
// The favourite screener and the hero count

/// `EEAIFOFavoriteUnitScreener`: resolve the player's class and builder
/// technologies in slot order. Only the subsequent obsolescence walks and
/// the recorded count of existing builders need to re-enter the game.
pub(super) fn favorite_candidates_in(cp: &Cp<'_>, domain_kind: i32) -> Vec<(i32, i32)> {
    struct Candidate {
        kind: i32,
        unit_type: i32,
        node_obsolete: bool,
        first: i32,
        builder: Option<bool>,
        eligible: bool,
    }

    let candidates = cp
        .select(super::Owner::Player(cp.me()), |w, player| {
            let mut candidates = Vec::new();
            let Some(tree) = player.objects.mTechnologies else { return candidates };
            let tech = w.tech();
            let epoch = tech.tree(tree).map_or(0, |t| t.mCurrentEpoch);
            let epoch = if (0..tech.epoch_count()).contains(&epoch) { epoch } else { 0 };
            for (_, class) in w.classes() {
                let f = &class.fields;
                if !f.mIsEnabled {
                    continue;
                }
                let facts = FavoriteClass {
                    epoch: f.mEpoch,
                    max_velocity: f.mMaxVelocity,
                    attack: f.mAttack,
                    category: f.mCategory,
                    domains: f.mDomains,
                    ai_kind: f.mAIKind,
                    calamity_powers: f.mHasCalamityPowers,
                    conversion_rate: f.mConversionRate,
                    priest: f.is_priest(),
                    ammo_type: f.mAmmoType,
                    medic: f.mIsMedic,
                    transport: f.is_transport(),
                    family: f.mFamily,
                    flies_over: crate::units::cls_dispatch::flies_over(f.mCategory as usize, f.mDomains),
                    unit_type: f.mUnitType,
                };
                if !ops::screen_class(&facts, epoch, 0) {
                    continue;
                }
                let domain = ops::domain(&facts);
                let kind = match domain {
                    ops::Domain::Air => super::events::EE_CP_FAVORITE_AIR,
                    ops::Domain::Sea => super::events::EE_CP_FAVORITE_SEA,
                    ops::Domain::Space => super::events::EE_CP_FAVORITE_SPACE,
                    ops::Domain::Land => super::events::EE_CP_FAVORITE_LAND,
                };
                if domain_kind != kind {
                    continue;
                }
                let Some(node) = tech.tree_get(tree, f.mTechnology as i32) else { continue };
                let first = tech.node_data(node).map_or(0, |data| data.unit_class(0));
                let builder = usize::try_from(first)
                    .ok()
                    .and_then(|index| w.unit_classes().at(index))
                    .and_then(|b| tech.tree_get(tree, b.fields.mTechnology as i32))
                    .map(|id| tech.is_obsolete(id) || tech.fields(id).mScenEditorObsoleted);
                let eligible = ops::is_favorite(&facts, domain, |set| {
                    let set = set as i32 as usize;
                    (!crate::app::unit_sets::is_empty_in(w, set))
                        .then(|| crate::app::unit_sets::contains_in(w, set, facts.unit_type))
                });
                candidates.push(Candidate {
                    kind: f.mAIKind as i32,
                    unit_type: f.mUnitType as i32,
                    node_obsolete: tech.is_obsolete(node) || tech.fields(node).mScenEditorObsoleted,
                    first,
                    builder,
                    eligible,
                });
            }
            candidates
        })
        .unwrap_or_default();

    candidates
        .into_iter()
        .filter_map(|c| {
            // Even a class excluded by its unit set still performs the original
            // technology checks and, if applicable, the PLCE count.
            if c.node_obsolete {
                return None;
            }
            let builder_obsolete = c.builder?;
            if builder_obsolete && count_own(cp, c.first) <= 0 {
                return None;
            }
            c.eligible.then_some((c.kind, c.unit_type))
        })
        .collect()
}

/// `EECPCountOwn` with its PLCE scope.
fn count_own(cp: &Cp<'_>, unit_type: i32) -> i32 {
    let s = cp.place_scope(plce::COUNT_OWN);
    s.i(unit_type as i64);
    let r = pg::count_own_in(cp, unit_type);
    s.i(r as i64);
    r
}

pub fn hero_count_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    by_class: bool,
    requests: bool,
) -> i32 {
    super::Owner::Player(player).read_for(owner, |w, owner| count_heroes_in(w, owner, by_class, requests)).unwrap_or(0)
}

fn count_heroes_in(w: &crate::World, owner: &crate::world::Player, by_class: bool, requests: bool) -> i32 {
    let hero = |class: i64| {
        class > 0
            && u16::try_from(class)
                .ok()
                .and_then(|id| w.class(crate::ids::ClassId::new(id)))
                .is_some_and(|c| c.fields.mAIKind == ops::AI_KIND_HERO)
    };
    let makes_hero = |tech: i64| {
        owner
            .objects
            .mTechnologies
            .and_then(|tree| w.tech().tree_get(tree, tech as i32))
            .and_then(|id| w.tech().node_data(id))
            .is_some_and(|d| hero(i64::from(d.fields.mUnitClass)))
    };
    // The total is additive. Count each matching class once per live unit
    // while walking the list, and query only the buildings' actual queues.
    let mut count = 0i32;
    for unit in PlayerView::from_player(owner).units_in(w) {
        if by_class
            && unit.class_in(w).is_some_and(|c| {
                ops::hero_walk_counts(
                    unit.complex_unit_handle_in(w) != 0,
                    unit.hit_points() as i32,
                    c.category() as u32,
                    c.unit_type() as u32,
                ) && hero(c.unit_type() as i64)
            })
        {
            count = count.wrapping_add(1);
        }
        if !requests {
            continue;
        }
        let Some(builder) = unit.complex_unit_in(w) else { continue };
        if !builder.class_in(w).is_some_and(|k| k.land_building()) {
            continue;
        }
        let current = builder.current_research();
        if current != ops::TECH_NONE as i64 && makes_hero(current) {
            count = count.wrapping_add(1);
        }
        for i in (0..builder.build_queue_len()).rev() {
            if builder.build_queue_technology(i).is_some_and(makes_hero) {
                count = count.wrapping_add(1);
            }
        }
    }
    count
}
