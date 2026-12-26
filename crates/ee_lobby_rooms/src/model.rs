//! The games in memory: each game's staging room (slots, settings, bans) and which game each member is in.
//!
//! The model is typed ([`Occupant`]); the API's [`Staging`] and [`GameSummary`] are rendered from it. Every mutation
//! bumps the game's revision. Nothing here publishes: changes collect events in an [`Outbox`], which the host
//! publishes while it still holds the games' lock, so every stream sees a game's revisions in order.

use std::collections::{HashMap, HashSet};

use ee_lobby_api::event::{GameListedEvent, GameUnlistedEvent, RemovalReason, RemovedFromGameEvent, StagingEvent};
use ee_lobby_api::validate::limits;
use ee_lobby_api::{
    CreateGame, Event, GameSettings, GameStatus, GameSummary, Id, Identity, Presence, Sha256, SkillLevel, Slot,
    SlotKind, Staging, UserSummary,
};

use crate::outbox::{Audience, Outbox};

/// A person in a game: an id and a name, whoever issued them (a server account, or a LAN name the pocket lobby
/// minted an id for).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Member {
    pub id: Id,
    pub name: String,
}

/// Who holds a slot. Player slots are `0..max_players`; the seats after them, up to [`limits::SLOTS`], are for
/// observers, and a free observer seat ([`Occupant::Open`] there) is not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Occupant {
    Open,
    Closed,
    Human(Member),
    Computer,
    Observer(Member),
    /// A seat a saved game keeps for its player of this name ([`Game::saved_seats`]): only that player joins it.
    Reserved(String),
}

/// One slot's state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SlotState {
    pub occupant: Occupant,
    pub computer_difficulty: Option<u8>,
    /// port: a computer's AI (the game's engine choice; [`ee_lobby_api::game::Slot::computer_engine`])
    pub computer_engine: Option<u8>,
    pub team: u8,
    pub color: Option<u8>,
    pub civilization: Option<String>,
    /// A human's or an observer's ready flag (computers are always ready).
    pub ready: bool,
    /// Whether a human or an observer has the game's file (always, when the game names none).
    pub has_files: bool,
    /// A saved game's seat taken by its player: the name it is kept for again when the player leaves.
    pub reserved: Option<String>,
    /// port: the starting citizens the host set (none: the default).
    pub starting_citizens: Option<u8>,
}

impl SlotState {
    /// A slot held by `occupant`, with nothing set.
    pub fn new(occupant: Occupant) -> Self {
        Self {
            occupant,
            computer_difficulty: None,
            computer_engine: None,
            team: 0,
            color: None,
            civilization: None,
            ready: false,
            has_files: false,
            reserved: None,
            starting_citizens: None,
        }
    }

    /// The member in this slot, if a person holds it.
    pub fn member(&self) -> Option<&Member> {
        match &self.occupant {
            Occupant::Human(member) | Occupant::Observer(member) => Some(member),
            _ => None,
        }
    }

    pub fn kind(&self) -> SlotKind {
        match self.occupant {
            Occupant::Open => SlotKind::Open,
            Occupant::Closed => SlotKind::Closed,
            Occupant::Human(_) => SlotKind::Human,
            Occupant::Computer => SlotKind::Computer,
            Occupant::Observer(_) => SlotKind::Observer,
            Occupant::Reserved(_) => SlotKind::Reserved,
        }
    }

    /// The saved game's player a reserved seat is kept for, or the reserved seat's player who took it.
    pub fn reserved_name(&self) -> Option<&str> {
        match &self.occupant {
            Occupant::Reserved(name) => Some(name),
            _ => self.reserved.as_deref(),
        }
    }
}

/// Where a game is: in staging, or launched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Phase {
    Staging,
    InProgress,
}

/// A listed game.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Game {
    pub id: Id,
    pub name: String,
    pub password: Option<String>,
    pub max_players: u8,
    pub skill: Option<SkillLevel>,
    pub room_id: Option<Id>,
    pub identity: Identity,
    pub settings: GameSettings,
    pub host: Member,
    /// [`limits::SLOTS`] slots: players first, then observer seats.
    pub slots: Vec<SlotState>,
    pub phase: Phase,
    pub revision: u64,
    /// Accounts kicked or banned from this game: they cannot join it again.
    pub banned: HashSet<Id>,
}

impl Game {
    /// A new game in staging, its host in slot 0.
    pub fn new(id: Id, host: Member, create: CreateGame) -> Self {
        let mut slots: Vec<SlotState> = (0..limits::SLOTS).map(|_| SlotState::new(Occupant::Open)).collect();
        slots[0] = SlotState { has_files: true, ..SlotState::new(Occupant::Human(host.clone())) };
        Self {
            id,
            name: create.name,
            password: create.password.filter(|password| !password.is_empty()),
            max_players: create.max_players,
            skill: create.skill,
            room_id: create.room_id,
            identity: create.identity,
            settings: create.settings,
            host,
            slots,
            phase: Phase::Staging,
            revision: 1,
            banned: HashSet::new(),
        }
    }

    pub fn is_player_slot(&self, index: usize) -> bool {
        index < usize::from(self.max_players)
    }

    pub fn is_host(&self, id: &Id) -> bool {
        self.host.id == *id
    }

    /// The slot index of member `id`, if it is in this game.
    pub fn slot_of(&self, id: &Id) -> Option<usize> {
        self.slots.iter().position(|slot| slot.member().is_some_and(|member| member.id == *id))
    }

    /// Every member of the game (players and observers), in slot order.
    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.slots.iter().filter_map(SlotState::member)
    }

    pub fn member_ids(&self) -> Vec<Id> {
        self.members().map(|member| member.id.clone()).collect()
    }

    pub fn status(&self) -> GameStatus {
        match self.phase {
            Phase::InProgress => GameStatus::InProgress,
            Phase::Staging if self.free_slot(false).is_none() && !self.has_reserved_seat() => GameStatus::Full,
            Phase::Staging => GameStatus::Open,
        }
    }

    /// Whether a saved game keeps a player seat for a player who has not joined.
    pub fn has_reserved_seat(&self) -> bool {
        self.slots[..usize::from(self.max_players)].iter().any(|slot| matches!(slot.occupant, Occupant::Reserved(_)))
    }

    /// The first open player slot, or (for an observer) the first free observer seat.
    pub fn free_slot(&self, observer: bool) -> Option<usize> {
        let range =
            if observer { usize::from(self.max_players)..self.slots.len() } else { 0..usize::from(self.max_players) };
        range.into_iter().find(|&index| self.slots[index].occupant == Occupant::Open)
    }

    fn presence(&self) -> Presence {
        match self.phase {
            Phase::Staging => Presence::InStaging,
            Phase::InProgress => Presence::InGame,
        }
    }

    fn user(&self, member: &Member) -> UserSummary {
        UserSummary {
            id: member.id.clone(),
            name: member.name.clone(),
            presence: self.presence(),
            room_id: None,
            game_id: Some(self.id.clone()),
        }
    }

    /// Whether a player that joins now has the game's files already (true when the game names none).
    pub fn files_needed(&self) -> bool {
        self.settings.file.is_some()
    }

    /// Whether the game plays a saved game (its file named): its players join only into the seats it keeps for
    /// their names ([`Occupant::Reserved`]), as the original lobby's saved games.
    pub fn saved_seats(&self) -> bool {
        self.settings.mode == Some(ee_lobby_api::GameMode::SavedGame) && self.settings.file.is_some()
    }

    /// The reserved player seat kept for `name` (names compare case-insensitively).
    pub fn reserved_seat(&self, name: &str) -> Option<usize> {
        (0..usize::from(self.max_players)).find(
            |&index| matches!(&self.slots[index].occupant, Occupant::Reserved(kept) if kept.eq_ignore_ascii_case(name)),
        )
    }

    /// Not a saved game any more: its reserved seats open, and its players keep no seat.
    pub fn release_reserved(&mut self) {
        if self.saved_seats() {
            return;
        }
        for slot in &mut self.slots {
            slot.reserved = None;
            if matches!(slot.occupant, Occupant::Reserved(_)) {
                *slot = SlotState::new(Occupant::Open);
            }
        }
    }

    pub fn summary(&self) -> GameSummary {
        let players = self.slots.iter().filter(|slot| matches!(slot.occupant, Occupant::Human(_))).count();
        GameSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            host: self.user(&self.host),
            players: u8::try_from(players).unwrap_or(u8::MAX),
            max_players: self.max_players,
            status: self.status(),
            password_protected: self.password.is_some(),
            skill: self.skill,
            room_id: self.room_id.clone(),
            relay_rtt_ms: None,
            identity: Some(self.identity.clone()),
        }
    }

    pub fn staging(&self) -> Staging {
        let slots = self
            .slots
            .iter()
            .enumerate()
            .filter(|(index, slot)| self.is_player_slot(*index) || slot.occupant != Occupant::Open)
            .map(|(index, slot)| self.render_slot(index, slot))
            .collect();
        Staging { game: self.summary(), slots, settings: self.settings.clone(), revision: self.revision }
    }

    fn render_slot(&self, index: usize, slot: &SlotState) -> Slot {
        let computer = slot.occupant == Occupant::Computer;
        Slot {
            index: u8::try_from(index).unwrap_or(u8::MAX),
            kind: slot.kind(),
            user: slot.member().map(|member| self.user(member)),
            computer_difficulty: slot.computer_difficulty.filter(|_| computer),
            computer_engine: slot.computer_engine.filter(|_| computer),
            team: slot.team,
            color: slot.color,
            civilization: slot.civilization.clone(),
            ready: computer || (slot.member().is_some() && slot.ready),
            has_files: computer || (slot.member().is_some() && slot.has_files),
            reserved_name: slot.reserved_name().map(str::to_owned),
            starting_citizens: slot.starting_citizens,
        }
    }

    /// Clears every ready flag (the settings changed).
    pub fn clear_ready(&mut self) {
        for slot in &mut self.slots {
            slot.ready = false;
        }
    }

    /// The game names `file` now: who has it is known again only for the host.
    pub fn reset_files(&mut self) {
        let needed = self.files_needed();
        let host = self.host.id.clone();
        for slot in &mut self.slots {
            slot.has_files = !needed || slot.member().is_some_and(|member| member.id == host);
        }
    }

    /// The file the game names, if any.
    pub fn file(&self) -> Option<&Sha256> {
        self.settings.file.as_ref()
    }

    pub fn matches(&self, query: &ee_lobby_api::game::GameListQuery) -> bool {
        query.status.is_none_or(|status| status == self.status())
            && query.room_id.as_ref().is_none_or(|room| self.room_id.as_ref() == Some(room))
            && query.q.as_ref().is_none_or(|text| self.name.to_lowercase().contains(&text.to_lowercase()))
    }
}

/// Every listed game, and the game each member is in (one at a time).
#[derive(Debug, Default)]
pub struct Games {
    pub games: HashMap<Id, Game>,
    pub member_of: HashMap<Id, Id>,
}

impl Games {
    /// The changed game's new state: `staging` to its members, `game_listed` to everyone. Bumps the revision.
    pub fn changed(&mut self, game: &Id, out: &mut Outbox) {
        let Some(game) = self.games.get_mut(game) else { return };
        game.revision += 1;
        announce(game, out);
    }

    /// Removes member `id` from whatever game it is in. A host leaving dissolves the game with `host_reason`; a
    /// player leaving frees their slot. Returns the dissolved game's id, if one was.
    pub fn leave(&mut self, id: &Id, host_reason: RemovalReason, out: &mut Outbox) -> Option<Id> {
        let game_id = self.member_of.get(id)?.clone();
        let game = self.games.get_mut(&game_id)?;
        if game.is_host(id) {
            self.dissolve(&game_id, host_reason, out);
            return Some(game_id);
        }
        self.remove_player(&game_id, id, out);
        self.changed(&game_id, out);
        None
    }

    /// Takes member `id` out of its slot in `game` (no events but its presence).
    pub fn remove_player(&mut self, game: &Id, id: &Id, out: &mut Outbox) {
        self.member_of.remove(id);
        let Some(game) = self.games.get_mut(game) else { return };
        if let Some(index) = game.slot_of(id) {
            let slot = std::mem::replace(&mut game.slots[index], SlotState::new(Occupant::Open));
            if let Some(member) = slot.member() {
                out.place(member, None);
            }
            // a saved game's seat is kept for its player again, with its team and colour
            if let Some(name) = slot.reserved.clone().filter(|_| game.saved_seats()) {
                game.slots[index] = SlotState { occupant: Occupant::Reserved(name), reserved: None, ..slot };
                game.slots[index].ready = false;
                game.slots[index].has_files = false;
            }
        }
    }

    /// Ends `game`: its other members get `removed_from_game` with `reason`, everyone `game_unlisted`.
    pub fn dissolve(&mut self, game_id: &Id, reason: RemovalReason, out: &mut Outbox) {
        let Some(game) = self.games.remove(game_id) else { return };
        let mut others = Vec::new();
        for member in game.members() {
            self.member_of.remove(&member.id);
            out.place(member, None);
            if !game.is_host(&member.id) {
                others.push(member.id.clone());
            }
        }
        if !others.is_empty() {
            out.push((
                Audience::Accounts(others),
                Event::RemovedFromGame(RemovedFromGameEvent { game_id: game_id.clone(), reason }),
            ));
        }
        out.push((Audience::Everyone, Event::GameUnlisted(GameUnlistedEvent { game_id: game_id.clone() })));
    }

    /// The files the live games name (kept when files are pruned).
    pub fn named_files(&self) -> Vec<String> {
        self.games.values().filter_map(|game| game.file().map(|file| file.as_str().to_owned())).collect()
    }
}

/// Publishes `game`'s state: `staging` to its members, `game_listed` to everyone.
pub fn announce(game: &Game, out: &mut Outbox) {
    out.push((Audience::Accounts(game.member_ids()), Event::Staging(StagingEvent { staging: game.staging() })));
    out.push((Audience::Everyone, Event::GameListed(GameListedEvent { game: game.summary() })));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> Id {
        text.parse().unwrap()
    }

    fn game(max_players: u8) -> Game {
        let create = CreateGame {
            name: "Test Game".into(),
            password: Some(String::new()),
            max_players,
            skill: None,
            room_id: None,
            identity: Identity { build: "b".into(), data: "d".into(), mods: None },
            settings: GameSettings::default(),
        };
        Game::new(id("game0001"), Member { id: id("host0001"), name: "host".into() }, create)
    }

    #[test]
    fn a_new_game_shows_its_player_slots_only() {
        let game = game(4);
        let staging = game.staging();
        assert_eq!(staging.slots.len(), 4);
        assert_eq!(staging.slots[0].kind, SlotKind::Human);
        assert!(staging.slots[0].has_files);
        assert!(!staging.game.password_protected, "an empty password is none");
        assert_eq!((staging.game.players, staging.game.status), (1, GameStatus::Open));
    }

    #[test]
    fn closed_slots_make_a_game_full_and_observers_show() {
        let mut game = game(2);
        game.slots[1].occupant = Occupant::Closed;
        assert_eq!(game.status(), GameStatus::Full);
        assert_eq!(game.free_slot(true), Some(2));
        game.slots[2] = SlotState::new(Occupant::Observer(Member { id: id("watch001"), name: "w".into() }));
        let staging = game.staging();
        assert_eq!(staging.slots.iter().map(|slot| slot.index).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(game.slot_of(&id("watch001")), Some(2));
    }

    #[test]
    fn list_filters() {
        let game = game(2);
        let query =
            |status, q: &str| ee_lobby_api::game::GameListQuery { status, room_id: None, q: Some(q.to_owned()) };
        assert!(game.matches(&query(None, "test")));
        assert!(game.matches(&query(Some(GameStatus::Open), "GAME")));
        assert!(!game.matches(&query(Some(GameStatus::Full), "")));
        assert!(!game.matches(&query(None, "other")));
    }
}
