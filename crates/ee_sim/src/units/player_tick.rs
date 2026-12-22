//! The player's tick and reset over its saved record: `EEPlayer::UpdatePlayer` (0x56be3f) and the record's part of
//! `EEPlayer::Reset` (0x565813).
//!
//! The player tick validates the selections, then processes the herds and
//! the end of a herd in state 0xb, the air traffic and the events (one operation), the queued improvements' timers
//! (each entry's count down, the instant build's cap, the improvement applied when it runs out, the next one
//! started or the entry erased) and the wonders' healing (the timer in the record, the heal amount from the world
//! table and the epoch, each healed unit's hit points capped at its maximum). The queued improvements are the
//! record's Rust queue (player.rs), walked here in key order; the improvement application may change the queue.
//! Queue advancement, healing, health writes and activation run on a borrowed World.
//!
//! [`reset`] sets the record's fields as `Reset` did, in two parts around the events' clear (the trade, refunds and
//! vital buildings were zeroed after it).
//!
//! Determinism: the original's `float` operations in order (the timers less the tick as `float`, the heal product
//! `(epoch / step) * factor * amount` in `float`, truncated as `cvttss2si`), its `long` sums wrapping, no random
//! draw.

use crate::units::player_save::EeUnitsPlayerSaved;
use std::ops::Bound::{Excluded, Unbounded};

/// `kPlayerHealInterval` (ms)
pub const EE_UNITS_PLAYER_HEAL_INTERVAL: f32 = 10000.0;

/// A list entry and its live area fields captured together. The index can
/// resolve to a different herd after an update, so re-read it before killing.
pub struct HerdTick<T> {
    pub due: Option<T>,
    /// Snapshot only the terminal roster. Killing any member can reenter the simulation.
    pub ended_members: Option<Vec<u64>>,
}

/// x86's `cvttss2si`: the truncation, the integer indefinite (`i32::MIN`) for NaN and out of range.
fn truncate(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

/// The wonders' heal amount: `amount + (long)((epoch / step) * factor * amount)`.
pub fn heal_amount(amount: i32, epoch: i32, step: i32, factor: f32) -> i32 {
    let product = epoch.wrapping_div(step) as f32 * factor * amount as f32;
    amount.wrapping_add(truncate(product))
}

/// Timer requests. Advancement can finish under the current borrow unless
/// earlier outputs must be delivered or the current selection needs a refresh.
enum TimerAction {
    Apply { key: u32, improvement: u32 },
    Advance(u32),
    RefreshGroup(super::player_econ::QueueRefresh),
    Refresh { notice: crate::world::ui_posts::IconRefresh, unit: crate::ids::UnitId, heal: i32 },
}

enum Resume {
    Start,
    Applied(u32),
    Flushed(u32),
    Advanced { key: u32, remove: bool },
    Refreshed { unit: crate::ids::UnitId, heal: i32 },
}

impl TimerAction {
    fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        sim_world: &mut crate::World,
    ) -> Resume {
        match self {
            Self::Apply { key, improvement } => {
                #[cfg(not(test))]
                if let Some(refs) = super::player::refs_of(owner, player) {
                    refs.apply_improvement(key as i32, improvement as i32, false, sim_world);
                }
                #[cfg(test)]
                let _ = improvement;
                Resume::Applied(key)
            }
            Self::Advance(key) => Resume::Flushed(key),
            Self::RefreshGroup(notice) => {
                Resume::Advanced { key: notice.deliver(owner, player, sim_world), remove: false }
            }
            Self::Refresh { notice, unit, heal } => {
                notice.deliver();
                Resume::Refreshed { unit, heal }
            }
        }
    }
}

impl PlayerTick {
    /// Count down each key once. Resolve the installed slot again after
    /// every callback, including when the caller's handle is staged.
    fn timers(self, w: &mut crate::World, player: u64, resume: Resume) -> Option<TimerAction> {
        let after = match resume {
            Resume::Start => None,
            Resume::Flushed(key) => return Some(TimerAction::Advance(key)),
            Resume::Applied(key) => {
                let entry = w
                    .player_id_of_addr(player as usize)
                    .and_then(|id| w.player_mut(id))
                    .and_then(|p| p.fields.mQueued.map.get_mut(&key));
                if let Some((timer, list)) = entry {
                    if !list.is_empty() {
                        list.remove(0);
                    }
                    *timer = 0.0;
                }
                // Advance even when apply removed the entry or player.
                return Some(TimerAction::Advance(key));
            }
            Resume::Advanced { key, remove } => Some((key, remove)),
            Resume::Refreshed { unit, heal } => return heal_units(w, player, Some(unit), heal),
        };
        let slot = w.player_id_of_addr(player as usize)?;
        let p = w.player_mut(slot)?;
        if let Some((key, true)) = after {
            p.fields.mQueued.map.remove(&key);
        }
        let after = after.map(|(key, _)| key);
        let instant = p.fields.mInstantBuild;
        for (&key, (timer, list)) in p.fields.mQueued.map.range_mut((after.map_or(Unbounded, Excluded), Unbounded)) {
            if *timer == 0.0 {
                return Some(TimerAction::Advance(key));
            }
            *timer -= self.elapsed;
            if instant && *timer > 1.0 {
                *timer = 1.0;
            }
            if *timer > 0.0 {
                continue;
            }
            if let Some(&improvement) = list.first() {
                return Some(TimerAction::Apply { key, improvement });
            }
            *timer = 0.0;
            return Some(TimerAction::Advance(key));
        }
        if !p.fields.mHealsUnits {
            return None;
        }
        let time = p.saved.mHealTimer - self.tick_ms.max(0) as f32;
        if time <= 0.0 {
            // The caller supplies the epoch even if a different player
            // occupies its slot. Sample amount once for the entire sweep.
            use ee_data::world_constants::EEWorldConstant as W;
            let epoch = w
                .player_by_handle(player)
                .and_then(|owner| owner.objects.mTechnologies)
                .map_or(0, |tree| w.tech().tree_fields(tree).mCurrentEpoch);
            let amount = w.data.entry(W::kWorldWonderHealAmount as u32).mLongValue;
            let step = w.data.entry(W::kWorldWonderHealEpochStep as u32).mLongValue;
            let factor = w.data.entry(W::kWorldWonderHealEpochFactor as u32).mFloatValue;
            heal_units(w, player, None, heal_amount(amount, epoch, step, factor))
        } else {
            p.saved.mHealTimer = time;
            None
        }
    }
}

/// Resolve the previous generation and the current set after a selection
/// refresh. The timer restarts only after the last callback has returned.
fn heal_units(
    w: &mut crate::World,
    player: u64,
    previous: Option<crate::ids::UnitId>,
    heal: i32,
) -> Option<TimerAction> {
    if let Some(p) = w.player_by_handle(player) {
        let set = p.objects.mHealedUnitSet.raw() as u64;
        let mut link = match previous {
            Some(id) => w.units().get(id).and_then(|u| u.rts.mNext),
            None => w.units().id_of_handle(p.objects.mFirstUnit.raw() as u64),
        };
        while let Some(id) = link {
            let Some(u) = w.units().get(id) else { break };
            link = u.rts.mNext;
            let points = u.unit.mHitPoints;
            if points <= 0 {
                continue;
            }
            let Some(c) = u.unit.mUnitClass.and_then(|id| w.class(id)) else { continue };
            if !crate::app::unit_sets::contains_handle_in(w, set, c.fields.mUnitType) {
                continue;
            }
            let max = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).map_or(0, |s| s.fields.mMaxHitPoints);
            let value = points.wrapping_add(heal).min(max);
            let handle = u.as_handle();
            if let Some(notice) = super::eu_body::set_points_in(w, handle, i64::from(value)) {
                return Some(TimerAction::Refresh { notice, unit: id, heal });
            }
        }
    }
    let slot = w.player_id_of_addr(player as usize)?;
    w.player_mut(slot)?.saved.mHealTimer = EE_UNITS_PLAYER_HEAL_INTERVAL;
    None
}

/// The counters reset after clearing player events.
pub fn reset_trade_and_buildings(r: &mut EeUnitsPlayerSaved) {
    r.mResourceTrade = [0; 5];
    r.mInsuranceRefunds = [0; 5];
    r.mNumVitalBuildings = 0;
}
/// Initial reset before clearing player events. Every other player starts as an enemy.
pub fn reset(r: &mut EeUnitsPlayerSaved, player_id: u32) {
    // port (the player lane, round 2; a deliberate change): all seven words, where the original set 2..6 and left 0
    // and 1 (never written) holding the memory the player was made in, which `EEPlayer::GetChecksum` sums
    r.mResourceCaps = [0; 7];
    for (player, enemy) in r.mEnemies.iter_mut().enumerate() {
        *enemy = u32::from(player_id != player as u32);
    }
    r.mHighGroundBonus = 0.0;
    r.mPopulationCount = 0;
    r.mEndOfGameCount = 0;
    r.mPopLimit = 0;
    r.mNumCapitols = 0;
    r.mSharedLOS = true;
    r.mChatType = 1;
    r.mGameResult = 0;
    r.mHealTimer = 0.0;
    r.mDisconnected = false;
    r.mCivilizationLocked = false;
    r.mCivilizationChosen = false;
    r.mCivUpgradesPurchased = false;
    r.mFreeUnitCounter = 0;
    r.mFreeUnitInterval = 1;
    r.mTributes = [0; 10];
    r.mSendChatMessage = [true; 17];
    r.mCombatState = 0;
    r.mScenarioVariables = [0; 10];
}

/// Clock values fixed for one physics tick. No physics borrow spans a player callback.
#[derive(Clone, Copy)]
pub struct PlayerTick {
    pub game_time: u32,
    pub tick_ms: i32,
    pub elapsed: f32,
}

#[derive(Clone, Copy)]
pub(crate) enum ViewedUnits {
    Begin(u32),
    AfterUnview,
}

impl super::player::PlayerQuery for ViewedUnits {
    type Output = (bool, bool);
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let player = world.player_by_handle(player);
        if let Self::Begin(time) = self {
            crate::app::player_capture::capture_player_state(&world.shared.recording, player, time);
        }
        let Some(p) = player else { return (false, false) };
        let alone = |unit: usize| {
            crate::units::rec::unit_id_in(world, unit as u64).and_then(|id| world.units().holders(id)) == Some(1)
        };
        (alone(p.objects.mViewedUnit.raw()), alone(p.objects.mSelectedViewedUnit.raw()))
    }
}

/// State consumed after each callback. No player, herd or unit reference
/// survives a callback, even when its slot in the roster stays the same.
enum PlayerResume {
    Start,
    Unviewed(u64),
    Validate(u64),
    HerdUpdated { player: u64, index: usize, write: Option<Box<crate::astar::objects::HerdWrite>> },
    HerdKilled { player: u64, index: usize },
    Growing { player: u64, index: usize, herd: Box<crate::astar::objects::HerdSnapshot> },
    Events(u64),
    Timers(u64, Resume),
}

enum PlayerAction {
    Unview,
    Unselect,
    Group(super::group_obj::GroupAction),
    UpdateHerd {
        index: usize,
        herd: Box<crate::astar::objects::HerdSnapshot>,
    },
    KillHerd {
        index: usize,
        members: Vec<u64>,
    },
    ReleaseGrowth {
        index: usize,
        herd: Box<crate::astar::objects::HerdSnapshot>,
        release: Box<super::cu_records::FinalRelease>,
    },
    Traffic(Option<Box<super::atc::PendingTraffic>>),
    Event(Box<super::player_events::EventBoundary>),
    Timer(TimerAction),
}

struct PlayerSweep<'a> {
    tick: PlayerTick,
    roster: Option<crate::world::WorldView<'a>>,
    slots: std::ops::Range<usize>,
    events: Option<super::player_events::EventBatch>,
    validation: Option<super::group_obj::GroupValidation>,
}

impl<'a> PlayerSweep<'a> {
    fn new(tick: PlayerTick, roster: Option<crate::world::WorldView<'a>>) -> Self {
        let count = roster.map_or(crate::ids::PlayerId::MAX_SLOTS, |view| view.num_players() as usize);
        Self { tick, roster, slots: 0..count, events: None, validation: None }
    }

    /// Skip missing slots and inactive herds inside the current borrow. The
    /// next player's capture follows the previous player's final timer edit.
    fn advance(&mut self, world: &mut crate::World, resume: PlayerResume) -> Option<(u64, PlayerAction)> {
        use super::player::PlayerQuery;
        match resume {
            PlayerResume::Start => super::tick::begin_unit_tick(world),
            PlayerResume::Unviewed(player) => {
                let unselect = ViewedUnits::AfterUnview.read(world, player).1;
                return Some((player, self.validate(world, player, unselect)));
            }
            PlayerResume::Validate(player) => return Some((player, self.validate(world, player, false))),
            PlayerResume::Growing { player, index, herd } => return Some((player, self.grow(world, index, herd))),
            PlayerResume::HerdUpdated { player, index, write } => {
                if let Some(change) = write {
                    change.publish(world);
                }
                return Some((player, self.herds_or_traffic(world, player, Some((index, true)))));
            }
            PlayerResume::HerdKilled { player, index } => {
                return Some((player, self.herds_or_traffic(world, player, Some((index, false)))));
            }
            PlayerResume::Events(player) | PlayerResume::Timers(player, _) => {
                let resume = if let PlayerResume::Timers(_, state) = resume {
                    state
                } else {
                    let batch = self
                        .events
                        .get_or_insert_with(|| super::player_events::EventBatch::tick(player, self.tick.elapsed));
                    if let Some(boundary) = batch.advance(world) {
                        return Some((player, PlayerAction::Event(Box::new(boundary))));
                    }
                    self.events = None;
                    Resume::Start
                };
                // A standalone store may keep buffered outputs until the end
                // of the tick. Only cross this boundary once per timer walk.
                let needs_flush = !matches!(resume, Resume::Flushed(_)) && world.has_outputs();
                let mut resume = resume;
                while let Some(timer) = self.tick.timers(world, player, resume) {
                    let TimerAction::Advance(key) = timer else { return Some((player, PlayerAction::Timer(timer))) };
                    // Publish any prior events before sampling the new queue.
                    // Flushed resumes directly at this key, without subtracting
                    // elapsed time or removing the applied head a second time.
                    if needs_flush {
                        return Some((player, PlayerAction::Timer(timer)));
                    }
                    match super::player_econ::advance_queue(world, player, key) {
                        Ok(remove) => resume = Resume::Advanced { key, remove },
                        Err(notice) => return Some((player, PlayerAction::Timer(TimerAction::RefreshGroup(notice)))),
                    }
                }
            }
        }
        let player = self.slots.find_map(|i| match self.roster {
            Some(view) => view.player_handle(i),
            None => world.player(crate::ids::PlayerId::from_index(i)?).map(|p| p.as_handle()),
        })?;
        let (unview, unselect) = ViewedUnits::Begin(self.tick.game_time).read(world, player);
        Some((player, if unview { PlayerAction::Unview } else { self.validate(world, player, unselect) }))
    }

    /// Unselecting may replace the saved slots. Capture them only after
    /// that callback, then check each member in the current world.
    fn validate(&mut self, world: &mut crate::World, player: u64, unselect: bool) -> PlayerAction {
        if unselect {
            return PlayerAction::Unselect;
        }
        let validation = self.validation.get_or_insert_with(|| super::group_obj::GroupValidation::begin(world, player));
        if let Some(action) = validation.advance(world) {
            return PlayerAction::Group(action);
        }
        self.validation = None;
        self.herds_or_traffic(world, player, None)
    }

    fn herds_or_traffic(&self, world: &mut crate::World, player: u64, position: Option<(usize, bool)>) -> PlayerAction {
        let lists = world.player_by_handle(player).and_then(|p| p.lists.as_deref());
        let herds = lists.map(|l| l[super::player_lists::PlayerList::Herds].as_slice());
        let (end, recheck) = position.unwrap_or_else(|| (herds.expect("live player for mLists").len(), false));
        match self.herds(world, herds.unwrap_or_default(), end, recheck) {
            Some(PlayerAction::UpdateHerd { index, herd }) => self.grow(world, index, herd),
            Some(action) => action,
            None => PlayerAction::Traffic(super::atc::PendingTraffic::begin(world, player)),
        }
    }

    fn grow(
        &self,
        world: &mut crate::World,
        index: usize,
        mut herd: Box<crate::astar::objects::HerdSnapshot>,
    ) -> PlayerAction {
        match herd.grow(world, self.tick.game_time) {
            Some(release) => PlayerAction::ReleaseGrowth { index, herd, release: Box::new(release) },
            None => PlayerAction::UpdateHerd { index, herd },
        }
    }

    /// Process the original slots backwards. A due herd can change its
    /// membership or be replaced, so inspect its slot again before killing.
    fn herds(&self, world: &crate::World, herds: &[u64], end: usize, recheck: bool) -> Option<PlayerAction> {
        let current = recheck.then_some(end);
        for index in current.into_iter().chain((0..end).rev()) {
            let Some(&handle) = herds.get(index) else { continue };
            let time = (Some(index) != current).then_some(self.tick.game_time);
            let Some(entry) = crate::astar::objects::HerdSnapshot::inspect(world, handle, time) else { continue };
            if let Some(herd) = entry.due {
                return Some(PlayerAction::UpdateHerd { index, herd: Box::new(herd) });
            }
            if let Some(members) = entry.ended_members {
                return Some(PlayerAction::KillHerd { index, members });
            }
        }
        None
    }
}

#[cfg(not(test))]
impl PlayerTick {
    fn run_action(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        action: PlayerAction,
        sim_world: &mut crate::World,
    ) -> PlayerResume {
        use super::group_host::GameGroups;
        match action {
            PlayerAction::Unview => {
                super::selection::update_selection(&mut GameGroups::for_owner(owner), player, 0, true, sim_world);
                PlayerResume::Unviewed(player)
            }
            PlayerAction::Unselect => {
                super::player_body::set_selected_viewed_unit(&mut GameGroups::for_owner(owner), player, 0, sim_world);
                PlayerResume::Validate(player)
            }
            PlayerAction::Group(action) => {
                action.deliver(&mut GameGroups::for_owner(owner), sim_world);
                PlayerResume::Validate(player)
            }
            PlayerAction::ReleaseGrowth { index, herd, release } => {
                release.finish(owner, sim_world);
                PlayerResume::Growing { player, index, herd }
            }
            PlayerAction::UpdateHerd { index, herd } => {
                let write = crate::cp::herd_game::update(owner, *herd, self.game_time, sim_world);
                PlayerResume::HerdUpdated { player, index, write }
            }
            PlayerAction::KillHerd { index, members } => {
                super::player_rest::kill_herd_units(
                    &mut super::player_rest::game::Game(owner),
                    &members,
                    false,
                    sim_world,
                );
                PlayerResume::HerdKilled { player, index }
            }
            PlayerAction::Traffic(pending) => {
                if let Some(traffic) = pending {
                    traffic.finish(owner, sim_world);
                }
                PlayerResume::Events(player)
            }
            PlayerAction::Event(boundary) => {
                boundary.deliver(owner, sim_world);
                PlayerResume::Events(player)
            }
            PlayerAction::Timer(timer) => PlayerResume::Timers(player, timer.deliver(owner, player, sim_world)),
        }
    }
}

#[cfg(not(test))]
pub use sweep::{UnitPhase, UnitUpdates};

#[cfg(not(test))]
mod sweep {
    use super::{PlayerAction, PlayerResume, PlayerSweep};
    use crate::app::capture::Recording;
    use crate::units::{
        ai, notes,
        rec::UnitRef,
        tick::{UnitSweep, UnitTurn},
        uck_kinds,
        update::Read,
        update_steps::{ClassAction, Sequence},
    };
    use crate::world::game_hooks::GameWorld;
    use std::ops::ControlFlow;

    struct ActiveAi {
        id: u32,
        unit: UnitRef,
        step: ai::AiStep,
    }

    impl ActiveAi {
        fn begin(id: u32, unit: UnitRef) -> Self {
            Self { id, unit, step: ai::AiStep::new() }
        }

        fn advance(&mut self, world: &mut crate::World, answer: Option<ai::Answer>) -> Work {
            match self.step.tick(world, self.unit, answer) {
                ControlFlow::Continue(effect) => Work::Effect(effect),
                ControlFlow::Break(class) => Work::Class(self.id, class),
            }
        }
    }

    enum Work {
        Begin,
        Player(u64, Box<PlayerAction>),
        Unit(u32, UnitRef, UnitTurn),
        Effect(ai::Effect),
        Class(u32, Option<uck_kinds::ClassUpdate>),
        Sequence(ClassAction),
    }

    enum Resume {
        Player(PlayerResume),
        Ai(Option<ai::Answer>),
        Sequence(Read),
        NextUnit,
    }

    pub struct UnitUpdates<'a> {
        roster: Option<crate::world::WorldView<'a>>,
        players: Option<PlayerSweep<'a>>,
        units: UnitSweep,
        /// The unit whose AI is running. It stays here between the phases.
        ai: Option<ActiveAi>,
        /// The unit whose class update is running, kept the same way.
        class: Option<(u32, Sequence)>,
        recording: &'a Recording,
        trace: Option<ee_base::random::UnitTrace>,
        work: Option<Work>,
        resume: Resume,
    }

    /// The driver supplies one exclusive world borrow per phase. The only
    /// values retained between phases are the sweep cursors and pending work.
    #[must_use]
    pub struct UnitPhase<'s, 'a> {
        sweep: &'s mut UnitUpdates<'a>,
    }

    impl UnitPhase<'_, '_> {
        pub fn prepare(self, world: &mut crate::World) {
            let sweep = self.sweep;
            assert!(std::ptr::eq(sweep.recording, world.shared.recording.as_ref()), "foreign unit recording");
            if matches!(sweep.resume, Resume::Player(PlayerResume::Start)) {
                sweep.trace = world.shared.random.trace_units();
            }
            match std::mem::replace(&mut sweep.resume, Resume::NextUnit) {
                Resume::Player(state) => {
                    // Sample timing and the roster in the first edit, after any
                    // shift notification. Keep both through later player callbacks.
                    let players = sweep.players.get_or_insert_with(|| {
                        PlayerSweep::new(world.saved_physics().player_tick(), sweep.roster.take())
                    });
                    if let Some((player, action)) = players.advance(world, state) {
                        sweep.work = Some(Work::Player(player, Box::new(action)));
                        return;
                    }
                }
                Resume::Ai(answer) => {
                    let active = sweep.ai.as_mut().expect("a unit thinking");
                    sweep.work = Some(active.advance(world, answer));
                    return;
                }
                Resume::Sequence(read) => {
                    let (_, sequence) = sweep.class.as_ref().expect("a unit updating");
                    sweep.work = Some(Work::Sequence(sequence.prepare(world, read)));
                    return;
                }
                Resume::NextUnit => {}
            }
            let Some((id, unit, turn)) = sweep.units.next(world) else { return };
            // A pending player notification can replace this registration.
            // Keep the sampled handle across delivery in that case. Otherwise
            // begin AI while the world that resolved this slot is still borrowed.
            sweep.work = Some(match turn {
                UnitTurn::Ai if !world.has_outputs() => {
                    if let Some(trace) = &sweep.trace {
                        trace.set_unit(id);
                    }
                    sweep.ai.insert(ActiveAi::begin(id, unit)).advance(world, None)
                }
                _ => Work::Unit(id, unit, turn),
            });
        }
    }

    impl<'a> UnitUpdates<'a> {
        pub fn new(roster: Option<crate::world::WorldView<'a>>, recording: &'a Recording) -> Self {
            Self {
                roster,
                players: None,
                units: UnitSweep::default(),
                ai: None,
                class: None,
                resume: Resume::NextUnit,
                recording,
                trace: None,
                work: Some(Work::Begin),
            }
        }

        /// Release the arena before every callback, including between a
        /// condition and the next evaluation of the live script.
        pub fn run(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<UnitPhase<'_, 'a>> {
            self.resume = match self.work.take()? {
                Work::Begin => Resume::Player(PlayerResume::Start),
                Work::Player(player, action) => {
                    let tick = self.players.as_ref().expect("a started sweep").tick;
                    Resume::Player(tick.run_action(owner, player, *action, sim_world))
                }
                Work::Unit(id, unit, turn) => {
                    if let Some(trace) = &self.trace {
                        trace.set_unit(if unit.handle == 0 { 0 } else { id });
                    }
                    match turn {
                        UnitTurn::Ai => {
                            self.ai = Some(ActiveAi::begin(id, unit));
                            Resume::Ai(None)
                        }
                        UnitTurn::Class(class) => self.start_class(owner, id, class, sim_world)?,
                    }
                }
                Work::Effect(effect) => {
                    let unit = self.ai.as_ref().expect("a unit thinking").unit.handle;
                    Resume::Ai(effect.deliver(owner, unit, sim_world))
                }
                Work::Class(id, class) => self.start_class(owner, id, class, sim_world)?,
                Work::Sequence(action) => {
                    let (id, sequence) = self.class.as_ref().expect("a unit updating");
                    match sequence.run(owner, action, sim_world) {
                        Some(read) => Resume::Sequence(read),
                        None => {
                            let id = *id;
                            self.class = None;
                            self.commit_unit(id)?
                        }
                    }
                }
            };
            Some(UnitPhase { sweep: self })
        }

        fn start_class(
            &mut self,
            owner: &dyn GameWorld,
            id: u32,
            class: Option<uck_kinds::ClassUpdate>,
            sim_world: &mut crate::World,
        ) -> Option<Resume> {
            if let Some(sequence) = class.and_then(|update| uck_kinds::game::run_update(owner, update, sim_world)) {
                self.class = Some((id, sequence));
                return Some(Resume::Sequence(Read::Begin));
            }
            self.commit_unit(id)
        }

        fn commit_unit(&self, id: u32) -> Option<Resume> {
            notes::ee_units_note_update_commit(id, self.recording);
            (!self.units.finished()).then_some(Resume::NextUnit)
        }

        /// Sample the admitted tick after the final unit callback. A staged
        /// session may have saved ticks even before publishing its clock.
        pub fn finish(mut self, ticks: u32) -> Result<(), crate::app::capture::Divergence> {
            drop(self.trace.take());
            notes::ee_units_note_step_commit(ticks, self.recording);
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "player_tick_tests.rs"]
mod tests;
