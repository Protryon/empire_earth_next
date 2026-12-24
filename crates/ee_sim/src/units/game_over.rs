//! Match results in player order. A departure edits the teams immediately.
//! Observers can consume the departure and chat notices between advances, but
//! advancing without presenting either notice makes the same state changes.

use super::player_rest::{GameResult, ResultChange};
use crate::app::teams_ffi;
use crate::ids::PlayerHandle;
use crate::ids::{PlayerId, ScenarioManagerId};
use crate::world::{PlayerView, WorldView};
use crate::World;

/// Match settings and clock at the result phase of one tick.
#[derive(Clone, Copy)]
pub struct VictoryInput {
    pub enabled: bool,
    pub cinematic: bool,
    pub scenario: bool,
    pub num_players: u32,
    pub local: Option<PlayerId>,
    pub wonders: u32,
    pub time_ms: u32,
}

impl From<WorldView<'_>> for VictoryInput {
    fn from(view: WorldView<'_>) -> Self {
        Self {
            enabled: view.victory_enabled(),
            cinematic: view.in_cinematic(),
            scenario: view.game_options().get().mIsScenarioGame,
            num_players: view.num_players() as u32,
            local: PlayerId::from_index(view.current_player_index() as usize),
            wonders: view.wonders_to_win() as u32,
            time_ms: view.game_time() as u32,
        }
    }
}

impl VictoryInput {
    fn local(&self, slot: u32) -> bool {
        self.local.is_some_and(|id| id.index() == slot as usize)
    }

    fn departure(&self, slot: u32, state: i32) -> super::player_diplomacy::Departure {
        super::player_diplomacy::Departure::Finished {
            won: state == WON,
            local: self.local(slot),
            scenario: self.scenario,
            time: self.time_ms,
        }
    }
}

/// A resignation removes the player before the loss is announced. The
/// connected driver publishes that departure before resuming the result.
#[must_use]
pub struct Resignation {
    sender: PlayerHandle,
    local: bool,
    pub departed: Option<(u32, PlayerHandle)>,
}

impl Resignation {
    /// An AI resigns its own installed seat on every simulation peer. This
    /// uses the ordinary departure and result phases without borrowing a
    /// network slot or depending on the local player's identity.
    #[cfg(not(test))]
    pub(crate) fn computer(world: &mut World, sender: PlayerHandle) -> Option<Self> {
        world.player_by_handle(sender)?.computer()?;
        let input = WorldView::header_of(world).map(VictoryInput::from).unwrap_or(VictoryInput {
            enabled: false,
            cinematic: false,
            scenario: false,
            num_players: 0,
            local: None,
            wonders: 0,
            time_ms: world.saved_physics().mGameTime as u32,
        });
        Self::begin(world, sender, input)
    }

    pub(crate) fn begin(world: &mut World, sender: PlayerHandle, input: VictoryInput) -> Option<Self> {
        let source = world.player_by_handle(sender)?;
        if source.rts.mObserverMode {
            return None;
        }
        let slot = source.rts.mPlayerID;
        let occupant = player(world, slot)?.key();
        let departed = input.departure(slot, LOST).record(world, occupant, slot).then_some((slot, occupant));
        Some(Self { sender, local: input.local(slot), departed })
    }

    /// Publish the departure before resolving the result. A resignation
    /// keeps the original sender even if the network slot has changed.
    pub fn result(self) -> (PlayerHandle, SeatResult) {
        (self.sender, SeatResult::set(self.sender, LOST))
    }

    pub(crate) fn finish_offline(self, world: &mut World) {
        if let Some(message) = GameResult::prepare_for(world, self.sender, LOST, self.local) {
            message.store(world);
        }
    }
}

/// A migration addresses a seat, unlike a resignation. Resolve the
/// occupant again after departure and after any chat delivery.
#[derive(Clone, Copy)]
pub struct Migration {
    pub seat: u8,
    pub slot: u8,
}

impl Migration {
    /// Replay has no callbacks between removal, result and slot release.
    pub(crate) fn replay(self, world: &mut World, input: VictoryInput) {
        if self.begin(world).is_none() {
            return;
        }
        let seat = u32::from(self.seat);
        let handle = player(world, seat).expect("active migration seat").key();
        input.departure(seat, LOST).record(world, handle, seat);
        if let Some(loss) = GameResult::prepare_for(world, handle, LOST, input.local(seat)) {
            loss.store(world);
        }
        world.player_by_handle_mut(handle).expect("departed player").rts.mSlot = self.slot;
    }

    /// Ordinary transfers and dropped observers only change the slot.
    /// For an active loss, let the driver publish departure before chat.
    pub fn begin(self, world: &mut World) -> Option<SeatResult> {
        let occupant = player(world, self.seat.into())?;
        if self.slot == u8::MAX && !occupant.observer() {
            return Some(SeatResult::Dropped(self.seat));
        }
        let handle = occupant.key();
        world.player_by_handle_mut(handle)?.rts.mSlot = self.slot;
        None
    }
}

/// A chat output is the only reason to yield between announcing a
/// result and storing it. A dropped seat also releases its network slot.
#[must_use]
pub enum SeatResult {
    Dropped(u8),
    Change { change: ResultChange, drop_seat: Option<u8> },
}

impl SeatResult {
    pub fn set(player: PlayerHandle, state: i32) -> Self {
        Self::Change { change: ResultChange::Request { player, state }, drop_seat: None }
    }

    pub fn advance(self, world: &mut World) -> Option<Self> {
        let (change, drop_seat) = match self {
            Self::Dropped(seat) => {
                let handle = player(world, seat.into())?.key();
                (ResultChange::Request { player: handle, state: LOST }, Some(seat))
            }
            Self::Change { change, drop_seat } => (change, drop_seat),
        };
        if let Some(message) = change.advance(world) {
            return Some(Self::Change { change: ResultChange::Announced(message), drop_seat });
        }
        if let Some(seat) = drop_seat {
            let handle = player(world, seat.into())?.key();
            world.player_by_handle_mut(handle)?.rts.mSlot = u8::MAX;
        }
        None
    }
}

/// Session settings for a standalone match. The installed roster and clock
/// are sampled after scenario effects, so a sparse roster retains its slot IDs.
#[derive(Clone, Copy)]
pub struct OfflineVictory {
    pub manager: ScenarioManagerId,
    pub enabled: bool,
    pub cinematic: bool,
    pub scenario: bool,
    pub local: Option<PlayerId>,
    pub wonders: u32,
}

impl World {
    pub(crate) fn bind_offline_round(&mut self, victory: Option<OfflineVictory>) {
        self.standalone_cinematic = victory.filter(|v| v.cinematic).map(|v| v.manager);
    }
}

impl OfflineVictory {
    pub(crate) fn input(self, world: &World) -> VictoryInput {
        VictoryInput {
            enabled: self.enabled,
            cinematic: self.cinematic,
            scenario: self.scenario,
            num_players: world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1),
            local: self.local,
            wonders: self.wonders,
            time_ms: world.saved_physics().mGameTime as u32,
        }
    }

    pub fn before(self, world: &World) -> BeforeScenario {
        BeforeScenario::read(world, self.manager, self.cinematic)
    }

    /// A scripted result commits the announcement before departure, unlike
    /// the ordinary victory sweep. Return whether the seat left its team.
    pub fn player_result(self, world: &mut World, id: PlayerId, won: bool) -> bool {
        let slot = u32::from(id.raw());
        let Some(p) = player(world, slot).filter(|p| slot != 0 && !p.observer()) else { return false };
        let handle = p.key();
        let input = self.input(world);
        let state = if won { WON } else { LOST };
        if let Some(message) = GameResult::prepare_for(world, handle, state, input.local(slot)) {
            message.store(world);
        }
        input.departure(slot, state).record(world, handle, slot)
    }

    /// Use the post-effect settings here, including any cinematic change.
    pub fn resolve(self, world: &mut World, before: BeforeScenario) -> i64 {
        before.after(self.manager, self.input(world)).resolve_offline(world)
    }
}

fn player(world: &World, slot: u32) -> Option<PlayerView<'_>> {
    // Published slots may still point at a staged player while loading.
    if let Some(view) = WorldView::from_world(world) {
        return view.player(slot as usize);
    }
    PlayerView::from_slot_in(world, PlayerId::from_index(slot as usize)?)
}

fn can_train(world: &World, p: PlayerView<'_>) -> bool {
    let Some(node) = p
        .player()
        .objects
        .mTechnologies
        .and_then(|tree| world.tech().tree_get(tree, crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32))
    else {
        return true;
    };
    let unit_type = crate::unit_ids::EEUnitTypeID::kUnitTypeCitizen as i32;
    // Always use the base price, including for a computer with a free epoch.
    #[cfg(not(test))]
    {
        super::player_econ::game::affordable(
            world,
            Some(p.key()),
            crate::cp::player_game::AffordQuery { node: Some(node), unit_type, count: 1 },
        )
    }
    #[cfg(test)]
    {
        use super::player::{AffordQuote, PlayerQuery};
        AffordQuote { node: Some(node), unit_class: unit_type, count: 1 }.read(world, Some(p.key())).1
    }
}

fn can_recover(world: &World, p: PlayerView<'_>) -> bool {
    const TOWN_CENTER: u64 = ee_data::known::unit::B_TOWN_CENTER as u64;
    const CAPITOL: u64 = ee_data::known::unit::B_CAPITOL as u64;
    // A recording has the price before the roster walk, even when a soldier survives. Else only a town centre asks.
    let mut train = world.shared.recording.active().then(|| can_train(world, p));
    p.units_in(world).filter_map(|u| u.complex_unit_in(world)).any(|u| {
        if u.hit_points() <= 0 || world.units().key_of_opt(u.previous_part_id()).is_some() {
            return false;
        }
        let Some(class) = u.class_in(world) else { return false };
        if !class.vital() || class.category() == crate::unit_ids::EEUnitCategory::kUnitCategoryNavalCitizen {
            return false;
        }
        !super::player_views::land_building(&class)
            || (u.is_built()
                && matches!(class.unit_type(), TOWN_CENTER | CAPITOL)
                && *train.get_or_insert_with(|| can_train(world, p)))
    })
}

/// The countdown's winning entry, sorted by time and then by player.
pub fn winning_entry(mut entries: Vec<(u32, u32)>, needed: u32) -> (u32, u32) {
    entries.sort();
    entries[needed as usize - 1]
}

pub fn seconds_left(victory_time: i32, game_time: u32, built: u32) -> u32 {
    let left = (victory_time as u32).wrapping_sub(game_time.wrapping_sub(built) / 1000) as i32;
    left.max(0) as u32
}

/// Team, winning player and time remaining, in original team order.
pub fn wonder_countdowns(world: &World, needed: u32, time_ms: u32) -> Vec<(usize, u32, u32)> {
    if needed == 0 {
        return Vec::new();
    }
    let limit = world.data.entry(ee_data::world_constants::EEWorldConstant::kWorldWonderVictoryTime as u32).long_value;
    teams_ffi::snapshot_with_wonders(world, needed)
        .standings
        .into_iter()
        .filter_map(|team| {
            let (built, winner) = winning_entry(team.wonders, needed);
            player(world, winner)?;
            Some((team.team_index, winner, seconds_left(limit, time_ms, built)))
        })
        .collect()
}

/// Only the presence of a visible result matters before scenario callbacks.
/// A cinematic hides that result, so ending the cinematic can expose a win.
#[must_use]
pub struct BeforeScenario {
    had_result: bool,
}

impl BeforeScenario {
    pub fn read(world: &World, manager: ScenarioManagerId, cinematic: bool) -> Self {
        Self { had_result: !cinematic && scenario_result(world, manager) != 0 }
    }

    /// The scenario may have changed the manager or started a cinematic.
    /// Resolve the post-callback state during the next simulation advance.
    pub fn after(self, manager: ScenarioManagerId, input: VictoryInput) -> VictoryCheck {
        let mut check = VictoryCheck::new(input);
        if !input.cinematic {
            check.phase = Phase::Scenario { manager, had_result: self.had_result };
        }
        check
    }
}

fn scenario_result(world: &World, manager: ScenarioManagerId) -> i32 {
    world.scenario().manager(manager).expect("live scenario manager").fields.mGameResult
}

#[derive(Clone, Copy)]
enum Phase {
    Scenario { manager: ScenarioManagerId, had_result: bool },
    Standings,
    Check(u32),
    Count { slot: u32, active: bool },
    Winners,
    Remaining(u32),
    BeginEnd,
    EndPlayers(u32),
    ClearTeams,
    StopClock,
    Done,
}

pub enum VictoryEvent<'a> {
    Departed {
        slot: u32,
        player: PlayerHandle,
    },
    Announcement {
        slot: u32,
        message: &'a GameResult,
    },
    /// Start the end-of-game presentation before the final player sweep.
    BeginEnd,
    /// Persist the campaign and update local controls before clearing teams.
    LocalResult,
    /// The server pauses after the team clear and before the terminal clock.
    PauseServer,
    /// The scenario result, or zero when the match continues or is hidden by a cinematic.
    Complete(i64),
}

pub struct VictoryCheck {
    input: VictoryInput,
    phase: Phase,
    manager: Option<ScenarioManagerId>,
    human: bool,
    result: i32,
    winners: std::collections::VecDeque<u32>,
    pending: Option<(u32, i32)>,
    announcement: Option<GameResult>,
}

const WON: i32 = 1;
const LOST: i32 = 2;

impl VictoryCheck {
    pub fn new(input: VictoryInput) -> Self {
        Self {
            input,
            phase: if input.cinematic { Phase::Done } else { Phase::Standings },
            manager: None,
            human: false,
            result: 0,
            winners: Default::default(),
            pending: None,
            announcement: None,
        }
    }

    /// An explicit end-game command bypasses scenario and victory checks.
    pub fn forced(input: VictoryInput, victory: bool) -> Self {
        let mut check = Self::new(input);
        check.phase = Phase::BeginEnd;
        check.result = if victory { WON } else { LOST };
        check
    }

    fn defeated(&self, world: &World, p: PlayerView<'_>) -> bool {
        self.input.enabled
            && (p.player().saved.mEndOfGameCount <= 0
                || (world.data.rules.game_options.defeat_without_recovery
                    && !self.input.scenario
                    && p.player().saved.mGameResult == 0
                    && !can_recover(world, p)))
    }

    fn depart(&mut self, world: &mut World, slot: u32, state: i32) -> Option<PlayerHandle> {
        let handle = player(world, slot)?.key();
        self.pending = Some((slot, state));
        self.input.departure(slot, state).record(world, handle, slot).then_some(handle)
    }

    /// Drive the same result transitions without external presentation.
    /// Resuming after an announcement still commits the player's result
    /// before the next seat is checked.
    pub fn resolve_offline(mut self, world: &mut World) -> i64 {
        loop {
            if let VictoryEvent::Complete(result) = self.advance(world) {
                return result;
            }
        }
    }

    /// Each notification is delivered outside the world borrow. On resumption
    /// commit the announced result before checking the next seat.
    pub fn advance(&mut self, world: &mut World) -> VictoryEvent<'_> {
        if let Some(message) = self.announcement.take() {
            message.store(world);
        }
        loop {
            if let Some((slot, state)) = self.pending.take() {
                if let Some(handle) = player(world, slot).map(|p| p.key()) {
                    if let Some(message) = GameResult::prepare_for(world, handle, state, self.input.local(slot)) {
                        return VictoryEvent::Announcement { slot, message: self.announcement.insert(message) };
                    }
                }
            }
            let (slot, state) = match self.phase {
                Phase::Scenario { manager, had_result } => {
                    self.result = scenario_result(world, manager);
                    self.phase = if self.result == 0 {
                        self.manager = Some(manager);
                        Phase::Standings
                    } else if had_result {
                        Phase::Done
                    } else {
                        Phase::BeginEnd
                    };
                    continue;
                }
                Phase::Standings => {
                    if self.input.enabled {
                        for (team, _, seconds) in wonder_countdowns(world, self.input.wonders, self.input.time_ms) {
                            if seconds == 0 {
                                self.winners.extend(teams_ffi::players_in(world, team));
                            }
                        }
                    }
                    if self.winners.is_empty() {
                        self.phase = Phase::Check(1);
                    } else {
                        self.result = 2;
                        self.phase = Phase::Winners;
                    }
                    continue;
                }
                Phase::Check(slot) if slot < self.input.num_players => {
                    let p = player(world, slot);
                    let active = p.as_ref().is_some_and(|p| !p.observer());
                    self.phase = Phase::Count { slot, active };
                    if !active || !p.is_some_and(|p| self.defeated(world, p)) {
                        continue;
                    }
                    (slot, LOST)
                }
                Phase::Count { slot, active } => {
                    if let Some(p) = player(world, slot) {
                        self.human |= active && p.player().is_human();
                        if p.player().saved.mGameResult == 1 {
                            self.result = 2;
                        }
                    }
                    self.phase = Phase::Check(slot + 1);
                    continue;
                }
                Phase::Check(_) => {
                    if self.result == 0 {
                        if !self.human && !world.defeat_guard.computer_match {
                            self.result = 1;
                        } else if self.input.enabled && teams_ffi::count_in(world) == 1 {
                            self.result = 2;
                            self.winners.extend(teams_ffi::players_in(world, 0));
                        } else {
                            self.phase = Phase::Done;
                            continue;
                        }
                    }
                    self.phase = Phase::Winners;
                    continue;
                }
                Phase::Winners => {
                    let Some(slot) = self.winners.pop_front() else {
                        self.phase = Phase::Remaining(1);
                        continue;
                    };
                    (slot, WON)
                }
                Phase::Remaining(slot) if slot < self.input.num_players => {
                    self.phase = Phase::Remaining(slot + 1);
                    (slot, self.result)
                }
                Phase::Remaining(_) => {
                    // Commit the match result only after ordinary victory has
                    // resolved every player's ordered removal and announcement.
                    self.phase = if let Some(manager) = self.manager {
                        // The departure callbacks may have replaced the published manager.
                        let manager = crate::scenario::entry::current_manager_in(world).unwrap_or(manager);
                        world.scenario_mut().manager_mut(manager).expect("live scenario manager").fields.mGameResult =
                            self.result;
                        Phase::BeginEnd
                    } else {
                        Phase::Done
                    };
                    continue;
                }
                Phase::BeginEnd => {
                    self.phase = Phase::EndPlayers(1);
                    return VictoryEvent::BeginEnd;
                }
                Phase::EndPlayers(slot) if slot < self.input.num_players => {
                    self.phase = Phase::EndPlayers(slot + 1);
                    if player(world, slot).is_none_or(|p| p.observer()) {
                        continue;
                    }
                    (slot, if self.result == WON { WON } else { LOST })
                }
                Phase::EndPlayers(_) => {
                    self.phase = Phase::ClearTeams;
                    return VictoryEvent::LocalResult;
                }
                Phase::ClearTeams => {
                    teams_ffi::clear_in(world);
                    self.phase = Phase::StopClock;
                    return VictoryEvent::PauseServer;
                }
                Phase::StopClock => {
                    world.finish_match();
                    self.phase = Phase::Done;
                    continue;
                }
                Phase::Done => return VictoryEvent::Complete(i64::from(self.result)),
            };
            // Only the team and fallback passes preserve an already decided seat.
            // Explicit scenario endings process every remaining active player.
            if matches!(self.phase, Phase::Winners | Phase::Remaining(_))
                && player(world, slot).is_none_or(|p| p.player().saved.mGameResult != 0)
            {
                continue;
            }
            if let Some(player) = self.depart(world, slot, state) {
                return VictoryEvent::Departed { slot, player };
            }
        }
    }
}

#[cfg(test)]
#[path = "game_over_tests.rs"]
mod tests;
