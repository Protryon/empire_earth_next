//! Match results in player order. A departure edits the teams immediately.
//! Observers can consume the departure and chat notices between advances, but
//! advancing without presenting either notice makes the same state changes.

use super::player_rest::{GameResult, ResultChange};
use crate::app::teams_ffi;
use crate::ids::{PlayerHandle, PlayerId, ScenarioManagerId};
use crate::world::{PlayerView, UnitView, WorldView};
use crate::World;
use ee_data::known;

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
            scenario: view.game_options().get().is_scenario_game,
            num_players: view.num_players() as u32,
            local: PlayerId::from_index(view.current_player_index() as usize),
            wonders: view.wonders_to_win() as u32,
            time_ms: view.game_time() as u32,
        }
    }
}

impl VictoryInput {
    fn is_local(&self, id: PlayerId) -> bool {
        self.local == Some(id)
    }

    /// The seat after this one, until the match has no more.
    fn after(&self, id: PlayerId) -> Option<PlayerId> {
        PlayerId::from_index(id.index() + 1).filter(|next| next.index() < self.num_players as usize)
    }

    fn departure(&self, id: PlayerId, state: i32) -> super::player_diplomacy::Departure {
        super::player_diplomacy::Departure::Finished {
            won: state == WON,
            local: self.is_local(id),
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
    pub departed: Option<(PlayerId, PlayerHandle)>,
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
            time_ms: world.saved_physics().game_time as u32,
        });
        Self::begin(world, sender, input)
    }

    pub(crate) fn begin(world: &mut World, sender: PlayerHandle, input: VictoryInput) -> Option<Self> {
        let source = world.player_by_handle(sender)?;
        if source.rts.observer_mode {
            return None;
        }
        let id = source.rts.player_id;
        let occupant = player(world, id)?.key();
        let departed = input.departure(id, LOST).record(world, occupant, id).then_some((id, occupant));
        Some(Self { sender, local: input.is_local(id), departed })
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
    pub seat: PlayerId,
    pub slot: u8,
}

impl Migration {
    /// Replay has no callbacks between removal, result and slot release.
    pub(crate) fn replay(self, world: &mut World, input: VictoryInput) {
        if self.begin(world).is_none() {
            return;
        }
        let handle = player(world, self.seat).expect("active migration seat").key();
        input.departure(self.seat, LOST).record(world, handle, self.seat);
        if let Some(loss) = GameResult::prepare_for(world, handle, LOST, input.is_local(self.seat)) {
            loss.store(world);
        }
        world.player_by_handle_mut(handle).expect("departed player").rts.slot = self.slot;
    }

    /// Ordinary transfers and dropped observers only change the slot.
    /// For an active loss, let the driver publish departure before chat.
    pub fn begin(self, world: &mut World) -> Option<SeatResult> {
        let occupant = player(world, self.seat)?;
        if self.slot == u8::MAX && !occupant.observer() {
            return Some(SeatResult::Dropped(self.seat));
        }
        let handle = occupant.key();
        world.player_by_handle_mut(handle)?.rts.slot = self.slot;
        None
    }
}

/// A chat output is the only reason to yield between announcing a
/// result and storing it. A dropped seat also releases its network slot.
#[must_use]
pub enum SeatResult {
    Dropped(PlayerId),
    Change { change: ResultChange, drop_seat: Option<PlayerId> },
}

impl SeatResult {
    pub fn set(player: PlayerHandle, state: i32) -> Self {
        Self::Change { change: ResultChange::Request { player, state }, drop_seat: None }
    }

    pub fn advance(self, world: &mut World) -> Option<Self> {
        let (change, drop_seat) = match self {
            Self::Dropped(seat) => {
                let handle = player(world, seat)?.key();
                (ResultChange::Request { player: handle, state: LOST }, Some(seat))
            }
            Self::Change { change, drop_seat } => (change, drop_seat),
        };
        if let Some(message) = change.advance(world) {
            return Some(Self::Change { change: ResultChange::Announced(message), drop_seat });
        }
        if let Some(seat) = drop_seat {
            let handle = player(world, seat)?.key();
            world.player_by_handle_mut(handle)?.rts.slot = u8::MAX;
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
    /// The scenario whose cinematic the rounds to come play, if any.
    pub fn bind_offline_round(&mut self, victory: Option<OfflineVictory>) {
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
            time_ms: world.saved_physics().game_time as u32,
        }
    }

    pub fn before(self, world: &World) -> BeforeScenario {
        BeforeScenario::read(world, self.manager, self.cinematic)
    }

    /// A scripted result commits the announcement before departure, unlike
    /// the ordinary victory sweep. Return whether the seat left its team.
    pub fn player_result(self, world: &mut World, id: PlayerId, won: bool) -> bool {
        let Some(p) = player(world, id).filter(|p| id != PlayerId::GAIA && !p.observer()) else { return false };
        let handle = p.key();
        let input = self.input(world);
        let state = if won { WON } else { LOST };
        if let Some(message) = GameResult::prepare_for(world, handle, state, input.is_local(id)) {
            message.store(world);
        }
        input.departure(id, state).record(world, handle, id)
    }

    /// Use the post-effect settings here, including any cinematic change.
    pub fn resolve(self, world: &mut World, before: BeforeScenario) -> i64 {
        before.after(self.manager, self.input(world)).resolve_offline(world)
    }
}

fn player(world: &World, id: PlayerId) -> Option<PlayerView<'_>> {
    // Published slots may still point at a staged player while loading.
    if let Some(view) = WorldView::from_world(world) {
        return view.player(id.index());
    }
    PlayerView::from_slot_in(world, id)
}

fn players_of_team(world: &World, team: usize) -> impl Iterator<Item = PlayerId> + '_ {
    teams_ffi::players_in(world, team).iter().copied()
}

fn can_train(world: &World, p: PlayerView<'_>) -> bool {
    let Some(node) = p.player().objects.technologies.and_then(|tree| world.tech().tree_get(tree, known::tech::CITIZEN))
    else {
        return true;
    };
    let unit_type = known::unit::CITIZEN;
    // Always use the base price, including for a computer with a free epoch.
    #[cfg(not(test))]
    {
        super::player_econ::game::affordable(
            world,
            Some(p.key()),
            crate::cp::player_game::AffordQuery { node: Some(node), unit_type: Some(unit_type), count: 1 },
        )
    }
    #[cfg(test)]
    {
        use super::player::{AffordQuote, PlayerQuery};
        AffordQuote { node: Some(node), unit_class: Some(unit_type), count: 1 }.read(world, Some(p.key())).1
    }
}

fn can_recover(world: &World, p: PlayerView<'_>) -> bool {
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
                && matches!(class.unit_type(), known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL)
                && (trains_citizen(&u) || *train.get_or_insert_with(|| can_train(world, p))))
    })
}

/// Whether a citizen is in production or queued here: it is paid for already, so it saves its player as surely as the
/// price of a new one does.
fn trains_citizen(u: &UnitView<'_>) -> bool {
    let citizen = Some(known::tech::CITIZEN);
    u.current_research() == citizen || (0..u.build_queue_len()).any(|i| u.build_queue_technology(i) == citizen)
}

/// The countdown's winning entry, sorted by time and then by player.
/// The team keeps its original slot even when an earlier team has too few wonders.
#[derive(Debug, PartialEq, Eq)]
pub struct WonderCountdown {
    pub team_index: usize,
    pub player: PlayerId,
    pub seconds: u32,
}

impl teams_ffi::Wonder {
    fn seconds_left(self, limit: i32, now_ms: u32) -> u32 {
        // The recorded clock wraps at 32 bits. Only whole seconds count.
        let elapsed = now_ms.wrapping_sub(self.built_ms) / 1000;
        limit.wrapping_sub(elapsed as i32).max(0) as u32
    }
}

/// The HUD and victory check see the same eligible teams in match order.
pub fn wonder_countdowns(world: &World, needed: u32, time_ms: u32) -> impl Iterator<Item = WonderCountdown> + '_ {
    let limit = if needed == 0 {
        0
    } else {
        world.data.entry(ee_data::world_constants::EEWorldConstant::kWorldWonderVictoryTime as u32).long_value
    };
    teams_ffi::standings_in(world, needed as usize).filter_map(move |(team_index, wonder)| {
        player(world, wonder.player)?;
        Some(WonderCountdown { team_index, player: wonder.player, seconds: wonder.seconds_left(limit, time_ms) })
    })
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
    world.scenario().manager(manager).expect("live scenario manager").fields.game_result
}

#[derive(Clone, Copy)]
enum Phase {
    Scenario {
        manager: ScenarioManagerId,
        had_result: bool,
    },
    Standings,
    /// The next seat of a pass, none at its end.
    Check(Option<PlayerId>),
    Count {
        id: PlayerId,
        active: bool,
    },
    Winners,
    Remaining(Option<PlayerId>),
    BeginEnd,
    EndPlayers(Option<PlayerId>),
    ClearTeams,
    StopClock,
    Done,
}

pub enum VictoryEvent<'a> {
    Departed {
        id: PlayerId,
        player: PlayerHandle,
    },
    Announcement {
        id: PlayerId,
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
    winners: std::collections::VecDeque<PlayerId>,
    pending: Option<(PlayerId, i32)>,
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
            && (p.player().saved.end_of_game_count <= 0
                || (world.data.rules.game_options.defeat_without_recovery
                    && !self.input.scenario
                    && p.player().saved.game_result == 0
                    && !can_recover(world, p)))
    }

    fn depart(&mut self, world: &mut World, id: PlayerId, state: i32) -> Option<PlayerHandle> {
        let handle = player(world, id)?.key();
        self.pending = Some((id, state));
        self.input.departure(id, state).record(world, handle, id).then_some(handle)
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
            if let Some((id, state)) = self.pending.take() {
                if let Some(handle) = player(world, id).map(|p| p.key()) {
                    if let Some(message) = GameResult::prepare_for(world, handle, state, self.input.is_local(id)) {
                        return VictoryEvent::Announcement { id, message: self.announcement.insert(message) };
                    }
                }
            }
            let (id, state) = match self.phase {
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
                        for countdown in wonder_countdowns(world, self.input.wonders, self.input.time_ms) {
                            if countdown.seconds == 0 {
                                self.winners.extend(players_of_team(world, countdown.team_index));
                            }
                        }
                    }
                    if self.winners.is_empty() {
                        self.phase = Phase::Check(self.input.after(PlayerId::GAIA));
                    } else {
                        self.result = 2;
                        self.phase = Phase::Winners;
                    }
                    continue;
                }
                Phase::Check(Some(id)) => {
                    let p = player(world, id);
                    let active = p.as_ref().is_some_and(|p| !p.observer());
                    self.phase = Phase::Count { id, active };
                    if !active || !p.is_some_and(|p| self.defeated(world, p)) {
                        continue;
                    }
                    (id, LOST)
                }
                Phase::Count { id, active } => {
                    if let Some(p) = player(world, id) {
                        self.human |= active && p.player().is_human();
                        if p.player().saved.game_result == 1 {
                            self.result = 2;
                        }
                    }
                    self.phase = Phase::Check(self.input.after(id));
                    continue;
                }
                Phase::Check(None) => {
                    if self.result == 0 {
                        if !self.human && !world.defeat_guard.computer_match {
                            self.result = 1;
                        } else if self.input.enabled && teams_ffi::count_in(world) == 1 {
                            self.result = 2;
                            self.winners.extend(players_of_team(world, 0));
                        } else {
                            self.phase = Phase::Done;
                            continue;
                        }
                    }
                    self.phase = Phase::Winners;
                    continue;
                }
                Phase::Winners => {
                    let Some(id) = self.winners.pop_front() else {
                        self.phase = Phase::Remaining(self.input.after(PlayerId::GAIA));
                        continue;
                    };
                    (id, WON)
                }
                Phase::Remaining(Some(id)) => {
                    self.phase = Phase::Remaining(self.input.after(id));
                    (id, self.result)
                }
                Phase::Remaining(None) => {
                    // Commit the match result only after ordinary victory has
                    // resolved every player's ordered removal and announcement.
                    self.phase = if let Some(manager) = self.manager {
                        // The departure callbacks may have replaced the published manager.
                        let manager = crate::scenario::entry::current_manager_in(world).unwrap_or(manager);
                        world.scenario_mut().manager_mut(manager).expect("live scenario manager").fields.game_result =
                            self.result;
                        Phase::BeginEnd
                    } else {
                        Phase::Done
                    };
                    continue;
                }
                Phase::BeginEnd => {
                    self.phase = Phase::EndPlayers(self.input.after(PlayerId::GAIA));
                    return VictoryEvent::BeginEnd;
                }
                Phase::EndPlayers(Some(id)) => {
                    self.phase = Phase::EndPlayers(self.input.after(id));
                    if player(world, id).is_none_or(|p| p.observer()) {
                        continue;
                    }
                    (id, if self.result == WON { WON } else { LOST })
                }
                Phase::EndPlayers(None) => {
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
                && player(world, id).is_none_or(|p| p.player().saved.game_result != 0)
            {
                continue;
            }
            if let Some(player) = self.depart(world, id, state) {
                return VictoryEvent::Departed { id, player };
            }
        }
    }
}

#[cfg(test)]
#[path = "game_over_tests.rs"]
mod tests;
