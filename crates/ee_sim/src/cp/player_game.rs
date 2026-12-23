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

#[cfg(not(test))]
use crate::ai::trace_line::scope;
use crate::cp::Selection;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle};
use crate::units::player_econ::PopulationRules;
use crate::units::player_views::TotalPopulation;

use super::fields::EeCpFields;
use super::file::SaveFile;
use super::lists::EeCpDangerZone;
use super::place_capture::{self as pc, EeCpPlaceScope};
use super::place_game::{self as pg, EeCpPlaceCtx};
use super::player_ops::{self as ops, cpev, plce};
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

/// Only the current call's context crosses a reentry point. A placement
/// uses a capture session, a herd uses its snapshot, and Lua carries only
/// a seat or a generational state key.
#[derive(Clone, Copy)]
pub(crate) struct Cp<'a, Context = EeCpPlaceCtx> {
    pub(crate) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(crate) ctx: Context,
}

impl<'a> Cp<'a> {
    pub(crate) fn in_world(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        sim_world: &crate::World,
    ) -> Cp<'a> {
        Self::with_inputs(owner, player, |_, _| (), sim_world).0
    }
    /// Read event arguments alongside the CP context, before any callbacks.
    pub(crate) fn with_inputs<R>(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
        sim_world: &crate::World,
    ) -> (Self, R) {
        let (ctx, facts) = try_context_in(owner, player, inputs, sim_world).expect("registered computer player");
        (Self { owner, ctx }, facts)
    }
    pub(super) fn me(&self) -> PlayerHandle {
        self.ctx.player
    }
    pub(super) fn cp_handle(&self) -> crate::ai::CpHandle {
        crate::ai::CpHandle(self.ctx.player)
    }
    pub(crate) fn session(&self) -> &std::sync::Arc<crate::ai::Session> {
        &self.ctx.session
    }
    fn trace_on(&self) -> bool {
        crate::ai::personality::trace_on(self.session())
    }
    fn scope(&self, method: u32, sim_world: &crate::World) -> Scope<'a> {
        Scope::open_in(&self.ctx, self.owner, method, true, None, sim_world)
    }
    fn scope_in<'o>(
        &self,
        owner: &'o dyn crate::world::game_hooks::GameWorld,
        method: u32,
        sim_world: &crate::World,
    ) -> Scope<'o> {
        Scope::open_in(&self.ctx, owner, method, true, None, sim_world)
    }
    fn place_scope_in<'o>(
        &self,
        owner: &'o dyn crate::world::game_hooks::GameWorld,
        method: u32,
        sim_world: &crate::World,
    ) -> Scope<'o> {
        Scope::open_in(&self.ctx, owner, method, false, None, sim_world)
    }
}

/// Controller state and event inputs are selected together. Only owned
/// facts cross the recording boundary, even when the player is staged.
pub(crate) struct Recipient<'a, R> {
    pub(crate) player: Option<PlayerHandle>,
    pub(crate) computer: Option<(Cp<'a>, R)>,
}

pub(crate) fn recipient<'a, R>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    target: pk::Recipient,
    inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
    sim_world: &crate::World,
) -> Option<Recipient<'a, R>> {
    let (player, selected) = target.read_for(
        owner,
        |world, (handle, computer)| {
            let selected =
                computer.map(|p| (controller(world, p).expect("registered computer player"), inputs(world, p)));
            (handle, selected)
        },
        sim_world,
    )?;
    let computer = selected.map(|(mut ctx, values)| {
        ctx.capture = ctx.session.recording.active();
        (Cp { owner, ctx }, values)
    });
    Some(Recipient { player, computer })
}

impl<'a> Cp<'a> {
    pub(crate) fn controller(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        sim_world: &crate::World,
    ) -> Option<Self> {
        recipient(owner, pk::Recipient::Player(Some(player)), |_, _| (), sim_world)?.computer.map(|(cp, ())| cp)
    }
}

fn try_context_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    inputs: impl FnOnce(&crate::World, &crate::world::Player) -> R,
    sim_world: &crate::World,
) -> Option<(EeCpPlaceCtx, R)> {
    let (mut ctx, facts) = super::Owner::Player(player).read_for(
        owner,
        |world, p| Some((controller(world, p)?, inputs(world, p))),
        sim_world,
    )??;
    ctx.capture = ctx.session.recording.active();
    Some((ctx, facts))
}

pub(super) fn controller(world: &crate::World, player: &crate::world::Player) -> Option<EeCpPlaceCtx> {
    player.computer()?;
    Some(EeCpPlaceCtx {
        data: world.data().clone(),
        session: player.ai_session().clone(),
        player: player.handle(),
        player_id: player.raw_id(),
        // Capture is queried only after the world borrow ends.
        capture: false,
    })
}

/// A CPEV or PLCE scope (TEST ONLY), closed when dropped.
struct Scope<'a> {
    // held for the scope's length (no callback reads it any more)
    #[allow(dead_code)]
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
        unit: Option<u64>,
        sim_world: &crate::World,
    ) -> Scope<'a> {
        Scope {
            owner,
            s: std::cell::RefCell::new(pc::scope_begin_in(
                owner,
                &ctx.session.recording,
                ctx.player,
                method,
                events,
                unit,
                sim_world,
            )),
            events,
        }
    }
    fn event(world: &crate::World, cp: &Cp<'a>, method: u32) -> Self {
        let event = pc::event_in(world, &cp.session().recording, cp.me(), method);
        Self { owner: cp.owner, s: std::cell::RefCell::new(event), events: true }
    }
    fn finish_event(mut self, world: &crate::World) {
        if let Some(event) = self.s.get_mut().take() {
            event.finish_event(world);
        }
    }
    fn close_in(mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &crate::World) {
        pc::scope_end_in(owner, self.s.get_mut().take(), self.events, sim_world);
    }
    fn i(&self, w: i64) -> &Self {
        if let Some(s) = self.s.borrow_mut().as_mut() {
            s.word(w as u32);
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
        // Closing takes the World. Only a panic may leave a scope open.
        debug_assert!(self.s.get_mut().is_none() || std::thread::panicking(), "a capture scope was not closed");
    }
}

fn held_in(world: &crate::World, player: &crate::world::Player, uid: crate::ids::UnitId) -> bool {
    let id = world.units().get(uid).map_or(0, |u| u.rts.mUnitID as i32);
    let Some(key) = player.computer().and_then(|cp| cp.objects.mUnitsState) else { return false };
    world.ai_units_states().get(key).is_some_and(|state| state.held.contains(&id))
}

// ---------------------------------------------------------------------------------------------------------------
// The construction and destruction

pub(crate) fn lobby_difficulty(world: &crate::World) -> u32 {
    WorldView::from_world(world).map_or_else(
        || world.population_rules.map_or(0, |rules| rules.lobby_difficulty),
        |view| view.lobby_options().get().mDifficulty,
    )
}

/// port: the difficulty of a computer player's rules (its cheats): its own (crate::cp::difficulty), else the game's.
fn rules_difficulty(world: &crate::World, player: &crate::world::Player) -> u32 {
    super::difficulty::own(player).map_or_else(|| lobby_difficulty(world), u32::from)
}

/// Install the controller in the same edit as its reset and technology-tree binding.
pub(crate) fn construct_in(
    world: &mut crate::World,
    player: PlayerHandle,
    warnings: &mut crate::ai::personality::Warnings,
) {
    let difficulty = lobby_difficulty(world);
    construct_at_difficulty(world, player, warnings, difficulty);
}

pub(crate) fn construct_at_difficulty(
    world: &mut crate::World,
    player: PlayerHandle,
    warnings: &mut crate::ai::personality::Warnings,
    difficulty: u32,
) {
    let data = world.data().clone();
    let pl = world.player_by_handle_mut(player).expect("registered player");
    let player_id = pl.raw_id();
    let session = pl.ai_session();
    let level = super::init::ai_level(&data.rules, difficulty);
    crate::ai::personality::initialize_trace(session);
    let cheat =
        session.resolve_switches(data.clone(), warnings).cheat_on(player_id as u64, difficulty, ops::CHEAT_COST as i32);
    let mut computer = Box::new(crate::world::player::ComputerPlayer::new());
    super::init::init(&mut computer.fields, &data.cp_behaviors, level, player_id, cheat);
    computer.fields.mLists = Some(Box::default());
    computer.objects.placement = Some(std::sync::Arc::new(super::placement::EeCpPlacementObj::new(player)));
    pl.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    pl.computer = Some(computer);
    pl.objects.mComputerPlayer = crate::units::player_objects::ComputerPlayerHandle::from_raw(player.raw());
}

// ---------------------------------------------------------------------------------------------------------------
// The small members

pub fn set_citizen_percentage_in(world: &mut crate::World, player: PlayerHandle, value: f32) {
    let p = world.player_by_handle_mut(player).expect("registered player");
    let f = &mut p.computer_mut().expect("computer player").fields;
    f.mCitizenPercentage = value;
    f.mIsCitizenPercentageSet = true;
}

fn clock(w: &crate::World) -> u32 {
    w.game_time_ms()
}

pub use crate::app::options_fields::is_deathmatch;

/// The caller has already credited the stock and the game log. Both AI
/// counters are local to this player and require no placement context.
pub(crate) fn record_income(world: &crate::World, player: &crate::world::Player, index: i32, amount: i32) {
    let session = player.ai_session();
    if crate::ai::personality::trace_on(session) {
        crate::ai::next_game::trace::ee_ai_trace_income(world, player.raw_id(), index, amount);
    }
    crate::ai::next_game::next_income_in(player, index - ops::RESOURCE_FOOD, amount);
}

fn rival_has_wonders(world: &crate::World, player_id: u32, rules: Option<PopulationRules>) -> bool {
    use crate::app::teams_ffi::{contains_in, count_in, has_enough_wonders_in, meets_wonder_goal};
    (0..count_in(world)).any(|team| {
        !contains_in(world, team, player_id)
            && rules.map_or_else(
                || has_enough_wonders_in(world, team),
                |r| meets_wonder_goal(world, team, r.wonders_to_win),
            )
    })
}

fn population_weights(data: &ee_data::tables::SimulationData) -> [f32; 2] {
    use super::events as ev;
    [ev::CP_BEHAVIOR_POP_OTHER, ev::CP_BEHAVIOR_POP_OWN].map(|i| data.cp_behavior(i as usize).mFloatValue)
}

/// An inactive computer can need the database weights on its first census.
/// Reject a missing controller or unloaded weights before a scenario draw.
pub(crate) fn can_recount(world: &crate::World, player: &crate::world::Player, rules: PopulationRules) -> bool {
    if !player.is_computer() {
        return true;
    }
    let Some(computer) = player.computer() else { return false };
    let f = &computer.fields;
    if f.mIgnoreOthers
        || f.mActive
        || f.mPopulationCap != 0
        || rules.deathmatch
        || rival_has_wonders(world, player.raw_id(), Some(rules))
    {
        return true;
    }
    let [other, own] = population_weights(world.data());
    (other + own).is_finite() && other + own != 0.
}

/// Resolve the complete census in the current world. Human economy queries
/// record their PLECs inside this CPEV before the adjusted cap is stored.
struct RecountPopulation<'a>(&'a EeCpPlaceCtx, Option<PopulationRules>);
impl PlayerMutation for RecountPopulation<'_> {
    type Output = i32;
    fn apply_in(self, world: &mut crate::World) -> i32 {
        let Self(ctx, rules) = self;
        let rules = rules.or_else(|| {
            if WorldView::from_world(world).is_some() {
                return None;
            }
            let mut inputs = world.population_rules?;
            if let Some(options) = &world.standalone_options {
                inputs.deathmatch = is_deathmatch(options);
            }
            Some(inputs)
        });
        use super::events as ev;
        let scope = pc::event_in(world, &ctx.session.recording, ctx.player, cpev::WORK_OUT_POPULATION);
        let weights = population_weights(world.data());
        let player = world.player_by_handle(ctx.player).expect("registered player");
        let fields = &player.computer().expect("computer player").fields;
        let policy = ev::PopulationPolicy::resolve(
            fields,
            population_base(world, player, rules),
            rules.map_or_else(
                || {
                    WorldView::from_world(world).map_or_else(
                        || world.standalone_options.as_ref().is_some_and(is_deathmatch),
                        |view| is_deathmatch(view.game_options().get()),
                    )
                },
                |r| r.deathmatch,
            ),
            || rival_has_wonders(world, ctx.player_id, rules),
            || {
                super::place_world::human_players_in(
                    world,
                    if rules.is_some() { crate::ids::PlayerId::MAX_SLOTS as u32 } else { player_count(world) },
                )
            },
        );
        let cap = ev::population_cap(
            policy,
            fields,
            weights,
            |human| {
                crate::units::player_econ::game::population_in(
                    world,
                    Some(human),
                    TotalPopulation { pending: true, garrisoned: true },
                )
            },
            || {
                ctx.session.switches_for(world.data().clone()).cheat_on(
                    ctx.player_id as u64,
                    super::difficulty::own(player)
                        .map(u32::from)
                        .unwrap_or_else(|| rules.map_or_else(|| lobby_difficulty(world), |r| r.lobby_difficulty)),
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

/// Nature, placement and the final event digest use the same world.
/// Grouping only adds holders. It never releases an existing centre.
fn group_resources_in(world: &mut crate::World, ctx: &EeCpPlaceCtx, rebuild: bool) {
    let method = if rebuild { cpev::REGROUP } else { cpev::UPDATE_GROUPS };
    let recording = &ctx.session.recording;
    let event = pc::event_in(world, recording, ctx.player, method);
    let player = world.player_by_handle(ctx.player).expect("registered player");
    if let Some(resources) = pg::group_resources(world, player, ctx.capture) {
        pg::apply_groups(world, ctx, resources, rebuild);
    }
    if let Some(scope) = event {
        scope.finish_event(world);
    }
}

pub fn refresh_resource_centers_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    owner.update_in(sim_world, |world| {
        let p = super::Owner::Player(player).select_in(world).expect("registered player");
        let mut ctx = controller(world, p).expect("computer player");
        ctx.capture = ctx.session.recording.active();
        let empty = p.computer().expect("computer player").fields.lists().centers.is_empty();
        group_resources_in(world, &ctx, empty);
        // Retry at most once, after the previous event closes.
        let p = world.player_by_handle(player).expect("registered player");
        if p.computer().expect("computer player").fields.lists().centers.is_empty() {
            group_resources_in(world, &ctx, true);
        }
    });
}

/// Ordinary player calls honor the live kind tag even during installation and teardown.
#[derive(Clone, Copy)]
pub(crate) enum PopulationSeat {
    Installed { slot: crate::ids::PlayerId, rules: PopulationRules },
    Player(u64),
}

impl PopulationSeat {
    /// Resolve the live kind and, if needed, initialize the cap under the same
    /// borrow. Published player handles can refer to staged records, while a
    /// standalone trigger must use its own roster and validated match rules.
    pub(crate) fn limit(self, world: &mut crate::World) -> i32 {
        use std::ops::ControlFlow::{Break, Continue};
        let (player, rules) = match self {
            Self::Player(handle) => (world.player_by_handle(handle).expect("live player"), None),
            Self::Installed { slot, rules } => {
                let Some(player) = world.player(slot) else { return 0 };
                (player, Some(rules))
            }
        };
        if !player.is_computer() {
            return population_base(world, player, rules);
        }
        match computer_limit(world, player, rules) {
            Break(limit) => limit,
            Continue(ctx) => RecountPopulation(&ctx, rules).apply_in(world),
        }
    }
}

fn population_base(world: &crate::World, player: &crate::world::Player, rules: Option<PopulationRules>) -> i32 {
    rules.map_or_else(|| crate::units::player_econ::base_population_limit(world, player), |r| r.limit_for(player))
}

/// Only an inactive computer without an initialized cap needs an edit.
/// Ordinary checks remain reads, including calls from player accounting.
fn computer_limit(
    world: &crate::World,
    player: &crate::world::Player,
    rules: Option<PopulationRules>,
) -> std::ops::ControlFlow<i32, EeCpPlaceCtx> {
    use std::ops::ControlFlow::{Break, Continue};
    let fields = &player.computer().expect("computer player").fields;
    if fields.mIgnoreOthers {
        return Break(population_base(world, player, rules));
    }
    if fields.mPopulationCap != 0 || fields.mActive {
        return Break(fields.mPopulationCap);
    }
    Continue(controller(world, player).expect("registered computer player"))
}

/// Population available for production, including a computer player's cap.
/// The first census of an inactive computer may initialize its saved cap.
pub fn production_limit(world: &mut crate::World, player: impl crate::ids::PlayerKey) -> i32 {
    PopulationSeat::Player(PlayerHandle::opt_u64(player.key())).limit(world)
}

/// Script players already have their controller. Record pending production
/// first and sample the same player's cap before scanning its centres.
pub(crate) fn strategy_population(world: &mut crate::World, me: crate::ai::CpHandle) -> (i32, i32) {
    use std::ops::ControlFlow::{Break, Continue};
    let count = crate::units::player_econ::game::population_in(
        world,
        Some(me.0),
        TotalPopulation { pending: true, garrisoned: false },
    );
    let player = world.player_by_handle(me.0).expect("live player");
    let cap = match computer_limit(world, player, None) {
        Break(limit) => limit,
        Continue(ctx) => RecountPopulation(&ctx, None).apply_in(world),
    };
    (count, cap)
}

/// Preserve the pending epoch selected before the incident trace. Only the
/// installed player identity and final capture digest are sampled here.
pub(crate) fn record_pending_epoch(
    world: &crate::World,
    session: &crate::ai::Session,
    me: crate::ai::CpHandle,
    pending: i32,
) {
    if let Some(mut scope) = pc::event_in(world, &session.recording, me.0, cpev::PENDING_EPOCH) {
        scope.word(pending as u32);
        scope.finish_event(world);
    }
}

pub(crate) fn avoids_enemies_in(world: &crate::World, player: &crate::world::Player, unit: u64) -> bool {
    player.computer().expect("computer player");
    let result = super::events::avoids_enemies(world, unit);
    if let Some(mut scope) = pc::event_in(world, &player.ai_session().recording, player.handle(), cpev::AVOIDS_ENEMIES)
    {
        scope.word(super::LiveUnit(unit.into()).select_in(world).map_or(0xffff_fffe, |u| u.id()));
        scope.word(u32::from(result));
        scope.finish_event(world);
    }
    result
}

/// Inputs to a player affordability check.
pub struct AffordQuery {
    pub node: u64,
    pub unit_type: i32,
    pub count: i32,
}

pub(crate) fn free_epoch(world: &crate::World, player: &crate::world::Player, node: u64) -> bool {
    if player.objects.mTechnologies.is_none() || !is_node_epoch(world, node) {
        return false;
    }
    let difficulty = rules_difficulty(world, player);
    player.ai_session().switches_for(world.data().clone()).cheat_on(
        player.raw_id() as u64,
        difficulty,
        ops::CHEAT_EPOCHS as i32,
    )
}

/// The computer accepts epoch technologies unconditionally, then applies
/// the kind restriction after the ordinary production decision is recorded.
pub(crate) fn can_produce_in(
    world: &mut crate::World,
    player: PlayerHandle,
    (tech, class, count): (i32, i32, i32),
    check_cost: bool,
    wonder_mode: i32,
    reason: Option<&mut ee_base::ustring::ByteText>,
) -> bool {
    let buyer = world.player_by_handle(player).expect("computer player");
    let mut scope = pc::event_in(world, &buyer.ai_session().recording, player, cpev::CAN_PRODUCE);
    if let Some(s) = &mut scope {
        for argument in [tech, class, count, i32::from(check_cost), wonder_mode] {
            s.word(argument as u32);
        }
    }
    let allowed = (0..15).contains(&tech)
        || crate::units::player_econ::game::approved_production(
            world,
            Some(player),
            (tech, class, count),
            check_cost,
            wonder_mode,
            reason,
        )
        .is_some_and(|kind| kind != 5);
    if let Some(mut scope) = scope {
        scope.word(u32::from(allowed));
        scope.finish_event(world);
    }
    allowed
}

// ---------------------------------------------------------------------------------------------------------------
// The units' events

impl<Context> Cp<'_, Context> {
    pub(super) fn read_unit<R>(
        &self,
        key: impl Into<UnitKey>,
        read: impl FnOnce(&crate::World, UnitView<'_>) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        LiveUnit(key.into()).read_for(self.owner, read, sim_world)
    }
    /// Finish the notification and collect any reaction inputs before live
    /// placement, tracing or reflexes can reenter the player.
    pub(crate) fn notify<N: PlayerMutation>(&self, notice: N, sim_world: &mut crate::World) -> N::Output {
        self.owner.update_in(sim_world, |world| notice.apply_in(world))
    }
}

enum UnitArrival<'a> {
    Placed(&'a Arc<crate::app::capture::Recording>),
    Completed(&'a EeCpPlaceCtx),
}
struct ArrivalNotice<'a> {
    kind: UnitArrival<'a>,
    player: crate::ai::CpHandle,
    unit: u64,
}

/// Apply the notification and placement together. Adopting a completed
/// building may call back into the game, so return it to the caller.
impl PlayerMutation for ArrivalNotice<'_> {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Self { kind, player, unit } = self;
        if unit != 0 {
            let event = match kind {
                UnitArrival::Placed(_) => 3,
                UnitArrival::Completed(_) => 4,
            };
            crate::ai::units_bind::unit_notice(player, event, unit).apply_in(world);
        }
        match kind {
            UnitArrival::Placed(recording) => {
                let p = world.player_by_handle(player.0).expect("registered player");
                if p.computer().expect("computer player").fields.mActive {
                    ops::unit_added(world, player.0, unit, recording);
                }
            }
            UnitArrival::Completed(ctx) => {
                if LiveUnit(unit.into())
                    .select_in(world)
                    .and_then(|u| u.class_in(world))
                    .is_some_and(|c| c.land_building())
                {
                    let centers = ops::building_centers(world, player.0);
                    pg::centers_adopt_in(world, ctx, &centers, unit);
                }
            }
        }
    }
}

struct LoadTown(PlayerHandle, [i32; 2]);

impl PlayerMutation for LoadTown {
    type Output = Option<Arc<EeCpPlacementObj>>;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let cp = world.player_by_handle_mut(self.0)?.computer_mut()?;
        let placement = cp.objects.placement.as_mut()?;
        Arc::make_mut(placement).town = self.1;
        Some(placement.clone())
    }
}

/// The same town and deferred first-tick edits as ComputerArchive::load.
/// Centres still refer to saved units and must wait for unit resolution.
#[cfg(not(test))]
pub(crate) fn stage_current(
    world: &mut crate::World,
    player: PlayerHandle,
    town: [i32; 2],
    fields: &EeCpFields,
    loaded: EeCpLoaded,
) -> Result<(), &'static str> {
    let mut snapshot =
        world.player_by_handle(player).and_then(|p| p.computer()).ok_or("missing native computer")?.fields.clone();
    if fields.mLists.is_none() || !loaded.favorites_ok || !loaded.running {
        return Err("incomplete native computer block");
    }
    save::overlay_current(&mut snapshot, fields);
    LoadTown(player, town).apply_in(world).ok_or("missing native computer placement")?;
    save::LoadedPlayer { player, snapshot, loaded, live: true }.apply_in(world);
    Ok(())
}

pub(crate) fn unit_placed_in(cp: Cp<'_>, unit: crate::ids::UnitHandle, sim_world: &mut crate::World) {
    let (owner, player) = (cp.owner, cp.me());
    let scope = Scope::open_in(&cp.ctx, owner, cpev::UNIT_PLACED, true, Some(unit.raw_u64()), sim_world);
    pk::own_unit_placed(owner, player, unit, sim_world);
    let kind = UnitArrival::Placed(&cp.session().recording);
    cp.notify(ArrivalNotice { kind, player: cp.cp_handle(), unit: unit.raw_u64() }, sim_world);
    scope.finish_event(sim_world);
}

/// Both unit completion and roster repair pin the active controller in
/// the first edit, before any callbacks can replace it.
pub(crate) fn computer_context(world: &crate::World, player: PlayerHandle) -> Option<EeCpPlaceCtx> {
    let (_, computer) = pk::Recipient::Player(Some(player)).select_in(world)?;
    Some(controller(world, computer?).expect("registered computer player"))
}

pub(crate) fn unit_completed_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    mut ctx: EeCpPlaceCtx,
    unit: crate::ids::UnitHandle,
    sim_world: &mut crate::World,
) {
    ctx.capture = ctx.session.recording.active();
    let cp = Cp { owner, ctx };
    let (owner, player) = (cp.owner, cp.me());
    let scope = Scope::open_in(&cp.ctx, owner, cpev::UNIT_COMPLETED, true, Some(unit.raw_u64()), sim_world);
    pk::own_unit_completed(owner, player, unit, sim_world);
    cp.notify(
        ArrivalNotice { kind: UnitArrival::Completed(&cp.ctx), player: cp.cp_handle(), unit: unit.raw_u64() },
        sim_world,
    );
    scope.finish_event(sim_world);
}

#[derive(Clone, Copy)]
enum Departure {
    Swap,
    Taken,
    Trace,
    AfterTrace,
}

struct UnitDeparture<'a> {
    ctx: &'a EeCpPlaceCtx,
    unit: u64,
    phase: Departure,
    releases: Option<pg::CenterReleases>,
}

impl PlayerMutation for &mut UnitDeparture<'_> {
    type Output = std::ops::ControlFlow<Option<crate::units::FinalRelease>, crate::ai::next_game::trace::DeathTrace>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        use std::ops::ControlFlow::{Break, Continue};
        let (player, unit, phase) = (crate::ai::CpHandle(self.ctx.player), self.unit, self.phase);
        if let Some(releases) = &mut self.releases {
            return Break(releases.advance(world, self.ctx, unit));
        }
        if matches!(phase, Departure::Taken | Departure::Trace) && unit != 0 {
            crate::ai::units_bind::on_taken_in(world, player, unit);
        }
        // Only tracing interrupts the loss. Re-resolve the class after the
        // trace and sample the list before releasing any building references.
        if matches!(phase, Departure::Trace) && unit != 0 {
            if let Some(trace) = crate::ai::next_game::trace::unit_lost(world, player, unit) {
                return Continue(trace);
            }
        }
        let Some(class) = LiveUnit(unit.into()).select_in(world).and_then(|u| u.class_in(world)) else {
            return Break(None);
        };
        if !matches!(phase, Departure::Swap) {
            crate::ai::next_game::next_event_add_in(
                world.player_by_handle(player.0).expect("registered player"),
                crate::ai::next_value::ViewEvent {
                    kind: ops::NEXT_EVENT_UNIT_LOST,
                    unit_type: class.unit_type() as i32,
                    count: 1,
                },
            );
        }
        if !class.land_building() {
            return Break(None);
        }
        let centers = ops::building_centers(world, player.0);
        let releases = self.releases.insert(pg::CenterReleases::new(centers));
        Break(releases.advance(world, self.ctx, unit))
    }
}

pub(crate) fn unit_taken_in(cp: Cp<'_>, unit: crate::ids::UnitHandle, swapped: bool, sim_world: &mut crate::World) {
    let (owner, player) = (cp.owner, cp.me());
    let s = Scope::open_in(&cp.ctx, owner, cpev::UNIT_TAKEN, true, Some(unit.raw_u64()), sim_world);
    s.i(swapped as i64);
    pk::own_unit_taken(owner, player, unit, swapped, sim_world);
    let phase = if swapped {
        Departure::Swap
    } else if cp.trace_on() {
        Departure::Trace
    } else {
        Departure::Taken
    };
    let mut departure = UnitDeparture { ctx: &cp.ctx, unit: unit.raw_u64(), phase, releases: None };
    loop {
        match cp.notify(&mut departure, sim_world) {
            std::ops::ControlFlow::Break(None) => break,
            std::ops::ControlFlow::Break(Some(last)) => last.finish(owner, sim_world),
            std::ops::ControlFlow::Continue(trace) => {
                trace.write();
                departure.phase = Departure::AfterTrace;
            }
        }
    }
    s.finish_event(sim_world);
}

/// Each roster scan and its adoptions finish before the base-player
/// callback, which can change the next recipient.
pub(crate) struct SwapNotifications {
    slots: std::ops::Range<usize>,
    pairs: Vec<(u64, u64)>,
    current: Option<PlayerHandle>,
    scope: Option<EeCpPlaceScope>,
}

impl SwapNotifications {
    pub(crate) fn new(limit: usize, swaps: Vec<[usize; 2]>) -> Self {
        let pairs = swaps.into_iter().map(|[old, new]| (old as u64, new as u64)).collect();
        Self { slots: 1..limit, pairs, current: None, scope: None }
    }

    pub(crate) fn advance(&mut self, world: &mut crate::World) -> bool {
        if let Some(scope) = self.scope.take() {
            scope.finish_event(world);
        }
        let Some((player, computer)) = self.slots.find_map(|slot| pk::Recipient::Slot(slot).select_in(world)) else {
            return false;
        };
        if let Some(computer) = computer {
            let mut ctx = controller(world, computer).expect("registered computer player");
            self.scope = pc::event_in(world, &ctx.session.recording, ctx.player, cpev::UNITS_SWAPPED);
            if let Some(note) = self.scope.as_mut() {
                note.word(self.pairs.len() as u32);
            }
            crate::ai::units_bind::swaps_notice(crate::ai::CpHandle(ctx.player), &self.pairs).apply_in(world);
            ctx.capture = ctx.session.recording.active();
            let mut remaining = 0..self.pairs.len();
            while let Some((new, centers)) = ops::next_drop_site(world, ctx.player, &self.pairs, &mut remaining) {
                pg::centers_adopt_in(world, &ctx, &centers, new);
            }
        }
        self.current = player;
        true
    }

    pub(crate) fn deliver(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let player = self.current.take().expect("pending swap notification");
        pk::own_units_swapped(owner, player, &self.pairs, sim_world);
    }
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
    Naval(crate::world::view::WorldPublication, crate::ai::next_game::reflex::NavalFlight),
    Danger(crate::world::view::WorldPublication, bool),
}

impl DamageTaken {
    pub(crate) fn begin_in(world: &mut crate::World, unit: u64, hit: (u32, i32)) -> Option<Self> {
        let (attacker, amount) = (hit.0 as i32, hit.1);
        let (player, computer) = pk::Recipient::Unit(unit).select_in(world)?;
        let Some(computer) = computer else {
            if let Some(player) = player {
                crate::units::player_body::record_damage(world, player, hit.0 as usize, amount);
            }
            return None;
        };
        let ctx = controller(world, computer).expect("registered computer player");
        let player = ctx.player;
        let view = LiveUnit(unit.into()).select_in(world);
        let category = view.and_then(|u| u.class_in(world)).map_or(0, |c| c.category() as u32);
        let mut scope = pc::event_in(world, &ctx.session.recording, player, cpev::DAMAGE_TAKEN);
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

    pub(crate) fn advance_in(&mut self, world: &mut crate::World) -> Option<DamageResponse> {
        let me = crate::ai::CpHandle(self.ctx.player);
        let id = self.ctx.player_id as u64;
        for step in self.steps.by_ref() {
            match step {
                ops::DamageStep::Naval => {
                    if !self.ctx.session.switches_for(world.data().clone()).naval_flee_on(id)
                        || self.building
                        || self.complex == 0
                    {
                        continue;
                    }
                    let Some((publication, _)) = crate::ai::next_game::reflex::enemy(world, me, self.attacker) else {
                        continue;
                    };
                    if me.units_in(world).is_some_and(|s| !s.reflex_naval_flee) {
                        continue;
                    }
                    if let Some(flight) =
                        crate::ai::next_game::reflex::naval_flight_in(world, me, self.unit, self.complex)
                    {
                        return Some(DamageResponse::Naval(publication, flight));
                    }
                }
                ops::DamageStep::Citizen => {
                    let p = world.player_by_handle_mut(me.0).expect("registered player");
                    p.computer_mut().expect("computer player").fields.mCitizenDamaged = true;
                    if crate::ai::personality::trace_on(&self.ctx.session) {
                        crate::ai::next_game::trace_hit_in(world, me, self.attacker, self.unit);
                    }
                }
                ops::DamageStep::Danger => {
                    let Some((publication, human)) = crate::ai::next_game::reflex::enemy(world, me, self.attacker)
                    else {
                        continue;
                    };
                    let unit_id = UnitView::from_world_handle(world, self.complex).map(|u| u.id() as i32);
                    let Some(militia) = me.danger_response(world, unit_id) else { continue };
                    if human
                        || self.ctx.session.switches_for(world.data().clone()).experiment(id, "flee")
                        || self.ctx.session.switches_for(world.data().clone()).militia_on(id)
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

    pub(crate) fn deliver(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        response: DamageResponse,
        sim_world: &mut crate::World,
    ) {
        let mut ctx = self.ctx.clone();
        ctx.capture = ctx.session.recording.active();
        let cp = Cp { owner, ctx };
        let me = cp.cp_handle();
        match response {
            DamageResponse::Naval(publication, flight) => crate::ai::next_game::reflex::ee_ai_next_naval_flee(
                &cp,
                &publication.read_for(owner),
                me,
                flight,
                sim_world,
            ),
            DamageResponse::Danger(publication, militia) => crate::ai::next_game::reflex::ee_ai_next_note_danger(
                &cp,
                &publication.read_for(owner),
                me,
                self.unit,
                self.attacker as u32,
                militia,
                sim_world,
            ),
        }
    }
}

/// Keep only the balances when spending traces are enabled. The actual
/// debits include cost scaling and payments made with the other metal.
struct Spending {
    owner: super::Owner,
    before: [i32; 7],
}

impl Spending {
    fn start(world: &crate::World, buyer: &crate::world::Player) -> Option<Self> {
        let id = buyer.raw_id();
        let session = buyer.ai_session();
        (id < 64
            && crate::ai::personality::trace_on(session)
            && session.switches_for(world.data().clone()).experiment(u64::from(id), "spending"))
        .then(|| Self { owner: super::Owner::Player(buyer.handle()), before: buyer.saved.mResourceCaps })
    }

    fn finish(self, world: &crate::World, kind: i32) {
        let buyer = self.owner.select_in(world).expect("payment owner");
        let after = buyer.saved.mResourceCaps;
        let cost = std::array::from_fn(|r| self.before[r + 2].wrapping_sub(after[r + 2]));
        crate::ai::next_game::trace::trace_spend(world, buyer.raw_id(), kind, &cost);
    }
}

/// The payment notification closes before the purchased improvement is queued.
/// Event capture and the game log can each be enabled independently.
pub(crate) struct ImprovementPayment {
    capture: Option<EeCpPlaceScope>,
    spending: Option<Spending>,
}

impl ImprovementPayment {
    pub(crate) fn finish_event(self, world: &crate::World) {
        if let Some(spending) = self.spending {
            spending.finish(world, 6); // improve in the spending report
        }
        if let Some(capture) = self.capture {
            capture.finish_event(world);
        }
    }
}

pub(crate) fn improvement_scope(
    world: &crate::World,
    player: PlayerHandle,
    class: UnitClassHandle,
    index: i32,
) -> Option<ImprovementPayment> {
    let buyer = world.player_by_handle(player).filter(|p| p.is_computer())?;
    let mut capture = pc::event_in(world, &buyer.ai_session().recording, player, cpev::PAY_IMPROVEMENT);
    if let Some(scope) = &mut capture {
        let unit_type = ClassView::from_world_handle(world, class).map_or(-1, |c| c.unit_type() as i32);
        scope.word(unit_type as u32);
        scope.word(index as u32);
    }
    Some(ImprovementPayment { capture, spending: Spending::start(world, buyer) })
}

/// A payment cannot invoke a controller callback. Resolve the override,
/// settle the ledger and account for the actual spending in one edit.
pub(crate) fn pay_in(world: &mut crate::World, player: PlayerHandle, tech: u64, unit_type: i32, fraction: f32) {
    let trace = if let Some(buyer) = world.player_by_handle(player).filter(|p| p.is_computer()) {
        let epoch = is_node_epoch(world, tech);
        let id = buyer.raw_id();
        let session = buyer.ai_session();
        if epoch
            && session.switches_for(world.data().clone()).cheat_on(
                u64::from(id),
                rules_difficulty(world, buyer),
                ops::CHEAT_EPOCHS as i32,
            )
        {
            return;
        }
        Spending::start(world, buyer).map(|payment| (payment, epoch))
    } else {
        None
    };
    crate::units::player_econ::game::pay_in(world, player, tech, unit_type, fraction);
    let Some((payment, epoch)) = trace else { return };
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
    payment.finish(world, ops::pay_kind(epoch, facts));
}

// ---------------------------------------------------------------------------------------------------------------
// The goals

/// Capture the action and the initial roster together with the original
/// queue length. Clearing each passenger may change the live manifest.
enum IdleTransport {
    Load { goal: GoalId, roster: std::vec::IntoIter<crate::ids::UnitId>, changed: bool },
    RetryUnload(GoalId),
}

impl IdleTransport {
    fn read(world: &crate::World, owner: &crate::world::Player, unit: &UnitView<'_>) -> Option<Self> {
        let goal = unit.active_goal_id()?;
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
    ClearLoad(Option<GoalId>),
    RetryUnload(GoalId),
    Return { goal: GoalId },
    ClearGoals,
    Leave(crate::ids::GroupId),
}

impl GoalCallback {
    pub(crate) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        pending: Option<&mut GoalDone>,
        sim_world: &mut crate::World,
    ) {
        match self {
            Self::Leave(group) => {
                let Some(unit) = crate::ids::UnitHandle::from_u64(unit) else { return };
                crate::units::group_obj::remove_unit(
                    &mut crate::units::group_host::GameGroups::for_owner(owner),
                    group,
                    unit,
                    sim_world,
                )
            }
            Self::Passenger(complex) => {
                pw::clear_goals(owner, complex, sim_world);
                pw::start_action(owner, complex, ops::ACTION_IDLE, sim_world);
            }
            Self::Return { goal } => {
                let queued = crate::units::goals::append_and_set_owner_in(
                    owner,
                    unit,
                    crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
                    sim_world,
                );
                pending.expect("computer transport").returning = Some(ops::ReturnToBase { unit, queued });
            }
            Self::ClearGoals => pw::clear_goals(owner, unit, sim_world),
            Self::ClearLoad(load) => {
                if let Some(g) = load {
                    if crate::units::goal_obj::invoke_in(
                        owner,
                        g,
                        crate::units::rust_goal::GoalAction::Evaluate,
                        crate::units::rust_goal::GoalArgs::Event(
                            crate::ids::UnitHandle::from_u64(unit),
                            ops::TRIGGER_AT_RENDEZVOUS as u32 as i64,
                        ),
                        sim_world,
                    ) != 0
                    {
                        let mut data = crate::units::rust_goal::EeUnitsGoalIo::default();
                        crate::units::goal_obj::invoke_io_in(
                            owner,
                            g,
                            crate::units::rust_goal::GoalAction::LoadFields,
                            crate::units::rust_goal::GoalArgs::None,
                            &mut data,
                            sim_world,
                        );
                        let (x, y) = (data.i[0] as i32 as i64, data.i[1] as i32 as i64);
                        crate::units::cu_cargo::unload_cargo_at_tile(
                            &mut crate::units::cu_body::game::Game::for_owner(owner),
                            crate::ids::UnitHandle::from_u64(unit),
                            x,
                            y,
                            true,
                            sim_world,
                        );
                    }
                }
                pw::clear_goals(owner, unit, sim_world);
            }
            Self::RetryUnload(g) => {
                // GetUnloadTransport(&x, &y): the goal's own fields
                let mut gio = crate::units::rust_goal::EeUnitsGoalIo::default();
                crate::units::goal_obj::invoke_io_in(
                    owner,
                    g,
                    crate::units::rust_goal::GoalAction::UnloadFields,
                    crate::units::rust_goal::GoalArgs::None,
                    &mut gio,
                    sim_world,
                );
                let new = crate::units::goal_calls::unload_in(
                    owner,
                    true,
                    unit,
                    [gio.i[0] as i32, gio.i[1] as i32],
                    sim_world,
                );
                if crate::units::goal_obj::invoke_in(
                    owner,
                    new,
                    crate::units::rust_goal::GoalAction::UnloadCanUnload,
                    crate::units::rust_goal::GoalArgs::None,
                    sim_world,
                ) != 0
                {
                    crate::units::goals::unit_queue_goal_in(
                        owner,
                        unit,
                        crate::units::goals::QueueEntry { index: 0, goal: Some(new) },
                        sim_world,
                    );
                }
            }
        }
    }
}

/// `SendToNearestBase`: an empty naval, helicopter or space transport to the berth of its nearest dock, airport or
/// space dock, detached from the AI.
fn nearest_base(world: &mut crate::World, slot: i32, uid: crate::ids::UnitId) -> Option<GoalCallback> {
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
    let mut sorted = ops::base_tiles(world, slot as usize, base);
    let tile = (u.rts_fields().mTileX, u.rts_fields().mTileY);
    // PlayerUnitsOfType records the unsorted ids, including an empty result.
    {
        let note = crate::units::uu_note::Note::begin(world, 40);
        note.i(base.into()).i(slot.into()).ids(std::iter::empty());
        note.i(i64::from(sorted.len() as i32)).ids(sorted.iter().map(|u| u.id));
    }
    if sorted.is_empty() {
        return None;
    }
    crate::units::msvc_sort::sort_by(&mut sorted, |a, b| {
        ops::tile_distance(tile, a.tile) < ops::tile_distance(tile, b.tile)
    });
    // The berth and its placement must refer to the same roster. Only
    // assigning the goal owner can call back into unit logic.
    let berth = (Some(class.handle()), crate::ids::UnitHandle::from_u64(sorted[0].handle));
    let mut m = [[0.0f32; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    if !crate::units::uu_ffi::dock_ship_placement_in(world, [0.0; 3], berth, (false, true), &mut m) {
        return None;
    }
    let goal = crate::units::goal_obj::GoalSeed::Location(crate::units::location::EeUnitsLocationGoal {
        location: [m[0][3], m[1][3], m[2][3]],
        forced_move: true,
        ..Default::default()
    })
    .insert_in(world, false)
    .expect("a location needs no targets");
    Some(GoalCallback::Return { goal })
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
    pub(crate) fn start(step: &crate::units::step::UnitStep<'_>, player: PlayerHandle) -> Self {
        let world = &*step.world;
        let owner = world.player_by_handle(player).expect("registered computer player");
        let uid = step.key.expect("completed unit");
        let u = UnitView::from_world_id(world, uid).expect("completed unit");
        let transport =
            u.class_in(world).is_some_and(|c| c.unit_class().fields.is_transport()) && !held_in(world, owner, uid);
        let seek_base = transport
            && crate::units::goals::with_queue_in(world, crate::ids::UnitHandle::opt_u64(step.handle), 0, |q| {
                q.goals.len() == 1
            })
            .unwrap_or(false);
        let action = transport.then(|| IdleTransport::read(world, owner, &u)).flatten();
        let mut scope = pc::event_in(world, &owner.ai_session().recording, player, cpev::UNIT_GOAL_DONE);
        if let Some(note) = scope.as_mut() {
            note.word(u.id());
        }
        Self {
            player: crate::ai::CpHandle(player),
            slot: owner.raw_id() as i32,
            unit: crate::ids::UnitHandle::opt_u64(step.handle),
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

/// Keep the original player and capture across the epoch walk. The tree
/// and current SOL are resolved before the first reentrant notification.
pub(crate) struct EpochReached {
    ctx: EeCpPlaceCtx,
    epoch: i32,
    node: Option<EpochWalk>,
    scope: Option<EeCpPlaceScope>,
}
pub(crate) struct EpochComplete {
    player: PlayerHandle,
    scope: Option<EeCpPlaceScope>,
}
struct EpochWalk {
    tree: crate::tech::nodes::BoundTree,
    node: crate::ids::TechNodeId,
}

impl EpochReached {
    pub(crate) fn begin(world: &mut crate::World, player: PlayerHandle, epoch: i32) -> Option<Self> {
        let selected = world.player_by_handle(player).filter(|p| p.is_computer())?;
        let tree = selected.objects.mTechnologies;
        let ctx = controller(world, selected).expect("registered computer player");
        let mut scope = pc::event_in(world, &ctx.session.recording, player, cpev::EPOCH_REACHED);
        if let Some(s) = &mut scope {
            s.word(epoch as u32);
        }
        if !world.tech().is_epoch_id(epoch) {
            if let Some(s) = scope {
                s.finish_event(world);
            }
            return None;
        }
        let node = (|| {
            let tree = tree?;
            let loading = WorldView::from_world(world).map_or(world.native_restore, |v| v.loading_saved_game());
            let tech = world.tech_mut();
            if !loading {
                let current = tech.tree_fields(tree).mCurrentEpoch;
                if let Some(node) = tech.tree_get(tree, current) {
                    tech.fields_mut(node).mCurrentSOL = 0;
                }
            }
            let id = tech.tree_get(tree, epoch)?;
            if !tech.node(id)?.is_epoch() {
                return None;
            }
            Some(EpochWalk { tree: crate::tech::nodes::BoundTree::of_node(world, id)?, node: id })
        })();
        Some(Self { ctx, epoch, node, scope })
    }

    pub(crate) fn enter(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> EpochComplete {
        let mut guard = Scope { owner, s: std::cell::RefCell::new(self.scope), events: true };
        self.ctx.capture = self.ctx.session.recording.active();
        let cp = Cp { owner, ctx: self.ctx };
        let s = cp.scope_in(owner, cpev::ENTER_EPOCH, sim_world);
        s.i(self.epoch as i64);
        if let Some(node) = self.node {
            node.tree.walk_in(owner).research_epoch_kind(node.node, 7, sim_world);
        }
        choose_favorites(&cp, None, sim_world);
        s.close_in(owner, sim_world);
        EpochComplete { player: cp.me(), scope: guard.s.get_mut().take() }
    }
}

impl EpochComplete {
    pub(crate) fn finish(self, world: &crate::World) -> PlayerHandle {
        if let Some(s) = self.scope {
            s.finish_event(world);
        }
        self.player
    }
}

struct CivilizationChoice<'t> {
    scope: Scope<'t>,
    file: Option<super::events::CivilizationFile>,
}

// ---------------------------------------------------------------------------------------------------------------
// The tick

/// The start's trace line (the trace on): the difficulty, the personality, the cheats, the engine.
fn trace_start(
    world: &crate::World,
    ctx: &EeCpPlaceCtx,
    player: &crate::world::Player,
    entries: &[crate::ai::manifest::Entry],
) {
    if !crate::ai::personality::trace_on(&ctx.session) {
        return;
    }
    let id = ctx.player_id as u64;
    let (difficulty, cheating, cost100, aggression, extra) = {
        let f = &player.computer().expect("computer player").fields;
        (f.mDifficulty, i32::from(f.mIsCheating), f.scale_cost(100), f.mComputerAggression as i32, f.mExtraResources)
    };
    let settings = ctx.session.switches_for(world.data().clone());
    let cheats = settings.cheats(id, rules_difficulty(world, player));
    let extra = if cheats & ops::CHEAT_EXTRA as i32 != 0 { extra } else { 0 };
    let engine = crate::ai::next_game::engine_name_of(player);
    let entry = crate::ai::manifest::find_id(entries, &engine).map(|index| &entries[index]);
    let sees_all = entry.is_some_and(|e| e.sees_all);
    let fills = entry.is_some_and(|e| e.fills_garrison);
    let sees_all = if sees_all { " sees_all=1" } else { "" };
    let fills = if fills { " fills_garrison=1" } else { "" };
    let exp = settings.experiment_names(id);
    let mut text = format!(
        "difficulty={difficulty} personality={} cheats={} cheating={cheating} cost100={cost100} extra={extra} aggression={aggression} demand={} exp={} engine=",
        String::from_utf8_lossy(&settings.rule(id).id),
        crate::ai::switches::cheat_names(cheats),
        i32::from(settings.demand_split_on(id)),
        exp.to_string_lossy(),
    )
    .into_bytes();
    text.extend_from_slice(&engine);
    text.extend_from_slice(sees_all.as_bytes());
    text.extend_from_slice(fills.as_bytes());
    let view = Some(PlayerView::from_player(player));
    let time = clock(world);
    crate::ai::trace_line::TraceSample::from_player(world, time, view).write(None, b"start", &text);
}

/// Owned facts captured when the schedule selects an active seat.
pub(crate) struct ScheduledPlayer {
    ctx: EeCpPlaceCtx,
    starting: bool,
    observer: bool,
}

impl ScheduledPlayer {
    pub(crate) fn starts_script(&self) -> bool {
        self.starting && !self.observer
    }

    pub(crate) fn active_in(world: &crate::World, player: PlayerHandle) -> Option<Self> {
        let p = world.player_by_handle(player).expect("registered player");
        let fields = &p.computer().expect("computer player").fields;
        fields.mActive.then(|| Self {
            ctx: controller(world, p).expect("computer player"),
            starting: !fields.mIsStarted,
            observer: p.rts.mObserverMode,
        })
    }
}

/// The first update may need a game or user file. Keep the capture scope
/// open across that load, without retaining any World references.
pub(crate) struct Update<'t> {
    strategy: Option<crate::ai::next_game::Strategy<'t>>,
    cp: Cp<'t>,
    saved: &'static str,
    start: ops::Start,
    choice: Option<CivilizationChoice<'t>>,
    cursor: ops::TurnCursor,
    strategy_scope: Option<&'static str>,
}

pub(crate) enum TurnPause {
    Civilization(super::events::CivilizationFile),
    Activity { saved: &'static str },
}

impl<'t> Update<'t> {
    pub(crate) fn prepare(
        seat: ScheduledPlayer,
        scripts: crate::ai::next_game::ScriptInputs<'t>,
        host: &dyn crate::world::game_hooks::TickHost,
    ) -> Self {
        let ScheduledPlayer { mut ctx, starting, .. } = seat;
        ctx.capture = ctx.session.recording.active();
        let cp = Cp { owner: scripts.owner, ctx };
        let saved = host.edit(|world| {
            pc::ee_cp_capture_thread(world);
            scope(world, "cp")
        });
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

    /// Commit the choice before closing its capture, then the bonus and
    /// strategy bookkeeping together. Only external actions leave the edit.
    pub(crate) fn advance_in(
        &mut self,
        world: &mut crate::World,
        time: u32,
        scripts: crate::ai::next_game::ScriptInputs<'t>,
    ) -> Option<ops::TurnAction> {
        let player = self.cp.me();
        let cheat = |world: &crate::World, mask: i64| {
            self.cp.session().switches_for(world.data().clone()).cheat_on(
                u64::from(self.cp.ctx.player_id),
                world.player_by_handle(player).map_or_else(|| lobby_difficulty(world), |p| rules_difficulty(world, p)),
                mask as i32,
            )
        };
        if self.start == ops::Start::Islands {
            if cheat(world, ops::CHEAT_REVEAL) {
                crate::units::tile_sight_host::explore_unseen(world, player.raw_u64());
            }
            let p = world.player_by_handle(player).expect("registered player");
            trace_start(world, &self.cp.ctx, p, scripts.catalog);
            let now = clock(world);
            let p = world.player_by_handle_mut(player).expect("registered player");
            if self.start.islands(&mut p.computer_mut().expect("computer player").fields, now) {
                group_resources_in(world, &self.cp.ctx, true);
            }
        }
        if self.start == ops::Start::Select {
            self.start = ops::Start::Bonus;
            if let Some(map) = ops::CivilizationMap::for_new_game(world, player) {
                let scope = Scope::event(world, &self.cp, cpev::CHOOSE_CIVILIZATION);
                // Keep the normal random draw even when the lobby names
                // a premade opponent for a playtest comparison.
                let draw = super::events::choose_civilization(world, map.epoch, map.waterless, map.space);
                let file = world
                    .player_by_handle_mut(player)
                    .and_then(|p| p.computer_mut())
                    .and_then(|cp| cp.starting_civilization.take())
                    .or(draw);
                self.choice = Some(CivilizationChoice { scope, file: file.clone() });
                if let Some(path) = file {
                    return Some(ops::TurnAction::Civilization(path));
                }
            }
        }
        // A file load may change the player. Resolve it again before recording
        // the selected name, then close CPEV before the resource grant.
        if let Some(CivilizationChoice { scope, file }) = self.choice.take() {
            let p = world.player_by_handle_mut(player).expect("registered player");
            scope.i(i64::from(ops::commit_civilization(p, file.as_deref()) as i32));
            scope.finish_event(world);
        }
        let bonus = self.start.take_bonus().then(|| cheat(world, ops::CHEAT_EXTRA));
        if let Some(p) = self.cursor.begin_in(world, player, bonus) {
            crate::ai::next_game::ensure_next_state(p);
            self.strategy_scope = Some(scope(world, "next"));
        }
        let action = loop {
            match self.cursor.next_in(world, player, time) {
                Some(ops::TurnAction::Regroup) => group_resources_in(world, &self.cp.ctx, false),
                action => break action,
            }
        };
        if let Some(ops::TurnAction::Engine { population }) = action {
            if population {
                RecountPopulation(&self.cp.ctx, None).apply_in(world);
                let p = world.player_by_handle_mut(player).expect("registered player");
                ops::finish_population(p, time);
            }
            if self.strategy.is_none() {
                self.strategy = crate::ai::next_game::Strategy::new(scripts, self.cp.cp_handle(), world);
            }
            if let Some(strategy) = &mut self.strategy {
                strategy.advance_in(world, self.cp.session(), time);
            }
        } else {
            // A missing placement or technology tree skips the engine entirely.
            if let Some(outer) = self.strategy_scope.take() {
                scope(world, outer);
            }
        }
        action
    }

    /// The driver releases the World before capture, Lua, or any unit action.
    pub(crate) fn dispatch(
        &mut self,
        action: ops::TurnAction,
        scripts: crate::ai::next_game::ScriptInputs<'_>,
        host: &dyn crate::world::game_hooks::TickHost,
    ) -> Option<TurnPause> {
        let cp = &self.cp;
        match action {
            ops::TurnAction::Civilization(path) => return Some(TurnPause::Civilization(path)),
            ops::TurnAction::Regroup => unreachable!("grouping finishes in the current world edit"),
            ops::TurnAction::Engine { .. } => {
                if let Some(strategy) = &mut self.strategy {
                    if !host.edit(|world| strategy.issue(cp, world)) {
                        return None;
                    }
                    let saved = self.strategy.take().expect("completed strategy").finish(cp.session(), scripts, host);
                    if crate::ai::personality::trace_on(cp.session()) {
                        return Some(TurnPause::Activity { saved });
                    }
                    host.edit(|world| scope(world, saved));
                }
                host.edit(|world| self.finish_engine(world));
            }
            ops::TurnAction::Kill(unit) => host.edit(|world| {
                crate::units::unit_calls::game::kill_for(
                    scripts.owner,
                    crate::ids::UnitHandle::from_u64(unit),
                    true,
                    false,
                    false,
                    world,
                )
            }),
            ops::TurnAction::Release(unit) => host.edit(|world| {
                crate::units::cu_fwd_view::release_unit_ref_in(
                    scripts.owner,
                    crate::ids::UnitHandle::from_u64(unit),
                    world,
                )
            }),
        }
        None
    }

    pub(crate) fn finish_engine(&mut self, world: &crate::World) {
        self.cursor.finish_engine();
        scope(world, self.strategy_scope.take().expect("strategy scope"));
    }

    pub(crate) fn finish(self, world: &crate::World) {
        scope(world, self.saved);
    }
}

pub(crate) fn clear_in(cp: Cp<'_>, sim_world: &mut crate::World) {
    let (owner, player) = (cp.owner, cp.me());
    pk::own_clear(owner, player, sim_world);
    pg::clear_centers_and_placement(&cp, sim_world);
}

// ---------------------------------------------------------------------------------------------------------------
// RepairPointers and the deferred restores

/// Publish the restored placement before rebasing the attack timer. Each
/// centre's restore record then precedes any favourite selection.
fn restore_centers(world: &mut crate::World, ctx: &EeCpPlaceCtx, roster: &RestoreRoster) -> i32 {
    let scope = pc::placement_in(world, &ctx.session.recording, ctx.player, plce::RESTORE);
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
        scope.record_state(placement.as_deref());
        scope.finish_placement(world);
    }
    let now = clock(world);
    let p = world.player_by_handle_mut(ctx.player).expect("registered player");
    let f = &mut p.computer_mut().expect("computer player").fields;
    f.rebase_attack_time(now);
    match roster.links {
        ManagerLinks::Live => super::resource_center::restore_all(world, ctx.player, roster.version),
        // NativeComputer::stage_centers has validated, deduplicated and
        // retained the members and main building. Never retain them twice.
        ManagerLinks::Staged => 0,
    }
}

enum ManagerLinks {
    Live,
    Staged,
}

struct RestoreRoster {
    links: ManagerLinks,
    player: PlayerHandle,
    seed: u32,
    version: (u32, u32),
}

impl RestoreRoster {
    fn new(ctx: &EeCpPlaceCtx, version: (u32, u32), links: ManagerLinks) -> Self {
        Self { player: ctx.player, seed: ctx.player_id % 10, version, links }
    }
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
                let (x, y) = u.tile_xy();
                let terrain = match self.links {
                    ManagerLinks::Live => u.tile_in(world).map(|t| t.terrain_type()),
                    // The private arena has saved coordinates, but no
                    // intrusive tile links until placement completes.
                    ManagerLinks::Staged => world.map()?.tile(x, y).map(|t| i64::from(t.terrain_type())),
                };
                ops::stranded(
                    self.version,
                    x as i32,
                    u.complex_unit_handle_in(world) != 0,
                    terrain,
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

/// A domain can need two draws. Publish its choice and scan the next
/// domains on re-entry, sampling the current epoch for each history row.
struct FavoritePass<'a> {
    ctx: &'a EeCpPlaceCtx,
    choices: super::favorites::Favorites,
    selected: Option<u32>,
    restore: Option<RestoreRoster>,
    restore_centers: bool,
    retirements: Vec<u64>,
    result: i32,
}

impl PlayerMutation for &mut FavoritePass<'_> {
    type Output = Option<super::favorites::Lines>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        if std::mem::take(&mut self.restore_centers) {
            if self.result == 0 {
                self.result = restore_centers(world, self.ctx, self.restore.as_ref().expect("restore roster"));
            }
            let now = clock(world);
            let player = world.player_by_handle_mut(self.ctx.player).expect("registered player");
            player.computer_mut().expect("computer player").fields.finish_center_restore(now, self.result == 0);
        }
        let next = self.choices.advance(world, self.ctx.player, self.selected.take());
        if next.is_none() {
            if let Some(roster) = self.restore.take() {
                roster.apply_in(world);
            } else {
                self.retirements = super::events::retirement_targets(world, self.ctx.player, self.ctx.player_id);
            }
        }
        next
    }
}

impl<'a> FavoritePass<'a> {
    fn new(ctx: &'a EeCpPlaceCtx, load: Option<(i32, RestoreRoster)>) -> Self {
        let (result, restore) = load.unzip();
        Self {
            ctx,
            choices: super::favorites::Favorites::new(restore.is_some()),
            selected: None,
            restore_centers: restore.is_some(),
            retirements: Vec::new(),
            restore,
            result: result.unwrap_or_default(),
        }
    }
}

/// Run the same ordered restores on the unpublished candidate. No callbacks
/// can intervene between a favorite screen, its two draws and publication.
pub(crate) fn stage_managers(
    world: &mut crate::World,
    slot: crate::ids::PlayerId,
    version: (u32, u32),
) -> Result<(), &'static str> {
    let ctx = world.player(slot).and_then(|p| controller(world, p)).ok_or("missing native manager owner")?;
    let roster = RestoreRoster::new(&ctx, version, ManagerLinks::Staged);
    let mut pass = FavoritePass::new(&ctx, Some((0, roster)));
    while let Some(lines) = (&mut pass).apply_in(world) {
        pass.selected = Some(lines.draw(world));
    }
    if pass.result != 0 {
        return Err("native manager restore failed");
    }
    Ok(())
}

fn choose_favorites(cp: &Cp<'_>, load: Option<(i32, RestoreRoster)>, sim_world: &mut crate::World) -> i32 {
    let mut pass = FavoritePass::new(&cp.ctx, load);
    while let Some(lines) = cp.notify(&mut pass, sim_world) {
        pass.selected = Some(lines.draw(sim_world));
    }
    for unit in pass.retirements.into_iter().rev() {
        crate::units::unit_calls::game::kill_for(
            cp.owner,
            crate::ids::UnitHandle::from_u64(unit),
            true,
            false,
            false,
            sim_world,
        );
    }
    pass.result
}

pub(crate) fn restore_managers(
    cp: &Cp<'_>,
    (major, minor): (u32, u32),
    result: i32,
    sim_world: &mut crate::World,
) -> i32 {
    let s = cp.scope(cpev::RESTORE_MANAGERS, sim_world);
    s.i(major as i64).i(minor as i64).i(result as i64);
    let roster = RestoreRoster::new(&cp.ctx, (major, minor), ManagerLinks::Live);
    let r = choose_favorites(cp, Some((result, roster)), sim_world);
    s.i(r as i64);
    s.finish_event(sim_world);
    r
}

// ---------------------------------------------------------------------------------------------------------------
// The load and the save

/// `new EECPPlacement(player)` into `placement`: no town centre tile, a new Rust placement.
/// `EECPPlacement::Load` and `Save`: the town centre tile (U2DPoint's own: x, then y while the result is 0; 4 when
/// the file is closed), in its PLCE scope (TEST ONLY: a load records the result and the state after, a save the state
/// before and the result).
fn placement_file(c: &mut SaveCtx<'_>, file: &mut SaveFile, load: bool, sim_world: &mut crate::World) -> i32 {
    let s = c.cp.place_scope_in(c.owner, if load { plce::LOAD } else { plce::SAVE }, sim_world);
    if !load {
        s.state(c.placement.as_deref());
    }
    let mut result = 4;
    if c.file.is_open() {
        let mut tile = save::Sections::town_tile(c);
        result = save::town_section(file, &mut tile, load);
        if load {
            save::Sections::set_town_tile(c, tile, sim_world);
        }
    }
    s.i(i64::from(result));
    if load {
        s.state(c.placement.as_deref());
    }
    s.close_in(c.owner, sim_world);
    result
}

/// The save's callback context: the player and its file.
struct SaveCtx<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    cp: Cp<'a>,
    placement: Option<Arc<EeCpPlacementObj>>,
    file: ee_base::fs::FileHandle,
    major: u32,
    minor: u32,
}

impl save::Sections for SaveCtx<'_> {
    fn load_placement(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32 {
        placement_file(self, file, true, sim_world)
    }
    fn save_placement(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32 {
        placement_file(self, file, false, sim_world)
    }
    fn town_tile(&self) -> [i32; 2] {
        self.placement.as_ref().map_or([0; 2], |p| p.town)
    }
    fn set_town_tile(&mut self, tile: [i32; 2], sim_world: &mut crate::World) {
        self.placement = None;
        self.placement = self.cp.notify(LoadTown(self.cp.me(), tile), sim_world);
    }
    fn load_center(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32 {
        pg::center_load_in(&self.cp, file, (self.major, self.minor), sim_world)
    }
    fn save_center(&mut self, file: &mut SaveFile, index: usize, sim_world: &mut crate::World) -> i32 {
        pg::center_save_at_in(&self.cp, index, file, (self.major, self.minor), sim_world)
    }
}

fn file_snapshot(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &crate::World,
) -> (u32, EeCpFields, Option<Arc<EeCpPlacementObj>>) {
    super::Owner::Player(player)
        .read_for(
            owner,
            |world, p| {
                let cp = p.computer().expect("computer player");
                (clock(world), cp.fields.clone(), cp.objects.placement.clone())
            },
            sim_world,
        )
        .expect("registered player")
}

/// Controller captured before transferring the base player. The computer
/// block uses the same controller even if a nested load changes the roster.
pub struct ComputerArchive<'a> {
    cp: Cp<'a>,
    player: PlayerHandle,
    archive: crate::units::player_save::SaveFile,
}

impl<'a> ComputerArchive<'a> {
    pub fn capture(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        archive: crate::units::player_save::SaveFile,
        sim_world: &crate::World,
    ) -> Option<Self> {
        let cp = Cp::controller(owner, player, sim_world)?;
        Some(Self { cp, player, archive })
    }

    pub fn save(self, r: i32, sim_world: &mut crate::World) -> i32 {
        let Self { cp, player, archive } = self;
        let owner = cp.owner;
        let crate::units::player_save::SaveFile { major, minor, file, .. } = archive;
        let (now, snapshot, placement) = file_snapshot(owner, player, sim_world);
        let mut stream = Stream(file);
        let mut c = SaveCtx { owner, cp, placement, file, major, minor };
        let mut sf = SaveFile::new(&mut stream);
        save::save(&mut c, &mut sf, &snapshot, major, minor, now, r, sim_world)
    }

    /// Load the computer block after the player. The favourites, history and running values are
    /// put back at the first tick (the load's EnterEpoch picks new favourites after this).
    pub fn load(self, r: i32, sim_world: &mut crate::World) -> i32 {
        let Self { cp, player, archive } = self;
        let owner = cp.owner;
        let crate::units::player_save::SaveFile { major, minor, file, .. } = archive;
        let mut stream = Stream(file);
        let mut loaded = EeCpLoaded::default();
        let mut sf = SaveFile::new(&mut stream);
        // File operations call the live placement and centre handlers. Never borrow
        // the world across them, and retain their changes even on a partial load.
        let (_, mut snapshot, placement) = file_snapshot(owner, player, sim_world);
        let mut c = SaveCtx { owner, cp, placement, file, major, minor };
        let r = save::load(&mut c, &mut sf, &mut snapshot, major, minor, r, &mut loaded, sim_world);
        let change = save::LoadedPlayer { player, snapshot, loaded, live: save::has_live_state(major, minor) };
        c.cp.notify(change, sim_world);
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
pub fn experiment_timers(
    world: &mut crate::World,
    file: ee_base::fs::FileHandle,
    load: bool,
) -> (i32, Option<LoadedCpBlock>) {
    let mut stream = Stream(file);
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
pub fn resource_state(
    world: &mut crate::World,
    file: ee_base::fs::FileHandle,
    load: bool,
) -> (i32, Option<LoadedCpBlock>) {
    let mut stream = Stream(file);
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
// The hero count

pub(crate) fn count_heroes_in(w: &crate::World, owner: &crate::world::Player, by_class: bool, requests: bool) -> i32 {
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
