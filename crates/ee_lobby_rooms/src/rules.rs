//! The staging rules: what each request may do to the games and what it produces. A host's handler parses the
//! request, calls one of these with the caller as a [`Member`] (or its id), publishes the [`Outbox`] under the lock
//! and answers with the result or the refusal.
//!
//! The order of the checks is part of the protocol: a request that is wrong in two ways is refused for the first.

use std::collections::BTreeSet;

use ee_lobby_api::event::{ChatEvent, LaunchEvent, RemovalReason, RemovedFromGameEvent};
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::patch::merge_patch;
use ee_lobby_api::validate::limits;
use ee_lobby_api::{
    ChatLine, ChatScope, CreateGame, Event, GameChatText, GameSettings, GameSummary, Id, JoinGame, Launch, Presence,
    ProblemCode, Sha256, SlotKind, SlotPatch, Staging, UserSummary,
};
use time::OffsetDateTime;

use crate::error::{RoomError, RoomResult};
use crate::model::{announce, Game, Games, Member, Occupant, Phase, SlotState};
use crate::outbox::{Audience, GamePlace, Outbox};

/// A slot index from a path: a number in `0..limits::SLOTS`, else `invalid`.
pub fn slot_index(text: &str) -> RoomResult<u8> {
    text.parse::<u8>()
        .ok()
        .filter(|&index| index < limits::SLOTS)
        .ok_or_else(|| RoomError::with_detail(ProblemCode::Invalid, "slot: not in 0..=15"))
}

/// A join's result: the room as the joiner sees it, and the game the joiner hosted before and so dissolved (the host
/// ends what lives outside the games: its relay, its files).
#[derive(Debug, Clone)]
pub struct Joined {
    pub staging: Staging,
    pub dissolved: Option<Id>,
}

impl Game {
    /// In a new map an omitted color defaults to the seat index. A player
    /// can have claimed that color before the seat was occupied.
    fn color_owner(&self, index: usize, color: u8) -> Option<usize> {
        self.slots.iter().enumerate().position(|(i, slot)| {
            i != index
                && matches!(slot.occupant, Occupant::Human(_) | Occupant::Computer)
                && slot.color.unwrap_or(i as u8) == color
        })
    }

    fn free_color(&self, index: usize) -> Option<u8> {
        self.color_owner(index, index as u8)?;
        (0..limits::SLOTS).find(|&color| self.color_owner(index, color).is_none())
    }

    /// Why `member` may not join this game (in the order a player can do something about it last).
    pub fn join_refusal(&self, member: &Member, join: &JoinGame) -> Option<ProblemCode> {
        if self.phase != Phase::Staging {
            return Some(ProblemCode::GameStarted);
        }
        if self.banned.contains(&member.id) {
            return Some(ProblemCode::Banned);
        }
        if self.password.is_some() && join.password != self.password {
            return Some(ProblemCode::WrongPassword);
        }
        if let Some(code) = join.identity.refusal(&self.identity) {
            return Some(code);
        }
        match self.seat_for(member, join.observer) {
            Err(code) => Some(code),
            Ok(None) => Some(ProblemCode::GameFull),
            Ok(Some(_)) => None,
        }
    }

    /// The seat `member` joins into: a saved game's player joins the seat it keeps for their name
    /// (`not_in_saved_game` without one), anyone else the first open slot (`None`: the game is full).
    pub fn seat_for(&self, member: &Member, observer: bool) -> Result<Option<usize>, ProblemCode> {
        if !observer && self.saved_seats() {
            return self.reserved_seat(&member.name).map(Some).ok_or(ProblemCode::NotInSavedGame);
        }
        Ok(self.free_slot(observer))
    }

    /// Applies `patch` to slot `index` for `caller`: the host may change any player slot (but not turn a slot into a
    /// person: people join), a player only their own slot's team and colour.
    pub fn patch_slot(&mut self, caller: &Id, index: usize, patch: &SlotPatch) -> RoomResult<()> {
        if self.phase != Phase::Staging {
            return Err(ProblemCode::GameStarted.into());
        }
        let own = self.slots[index].member().is_some_and(|member| member.id == *caller);
        let host = self.is_host(caller);
        if !host && !(own && patch.is_players_own()) {
            return Err(ProblemCode::Forbidden.into());
        }
        if !self.is_player_slot(index) {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "an observer seat has no settings"));
        }
        // A combined patch may still fail after changing the occupant. Commit the whole seat together.
        let mut slot = self.slots[index].clone();
        if let Some(kind) = patch.kind.filter(|&kind| kind != slot.kind()) {
            let occupant = match (kind, &slot.occupant) {
                (_, Occupant::Human(_)) => {
                    return Err(RoomError::with_detail(ProblemCode::Invalid, "a player's slot changes by kicking"));
                }
                (SlotKind::Open, _) => Occupant::Open,
                (SlotKind::Closed, _) => Occupant::Closed,
                (SlotKind::Computer, _) => Occupant::Computer,
                (SlotKind::Reserved, _) => {
                    let name = patch.reserved_name.as_deref().map(str::trim).unwrap_or_default();
                    if name.is_empty() || name.chars().count() > limits::NAME_MAX {
                        return Err(RoomError::with_detail(ProblemCode::Invalid, "reservedName: 1 to 32 characters"));
                    }
                    Occupant::Reserved(name.to_owned())
                }
                (SlotKind::Human | SlotKind::Observer, _) => {
                    return Err(RoomError::with_detail(ProblemCode::Invalid, "people take slots by joining"));
                }
            };
            slot = SlotState::new(occupant);
        } else if let Some(name) = &patch.reserved_name {
            // a reserved seat kept for another of the saved game's players
            match &mut slot.occupant {
                Occupant::Reserved(kept) if !name.trim().is_empty() && name.chars().count() <= limits::NAME_MAX => {
                    *kept = name.trim().to_owned();
                }
                Occupant::Human(_) => slot.reserved = Some(name.trim().to_owned()).filter(|name| !name.is_empty()),
                _ => {
                    return Err(RoomError::with_detail(ProblemCode::Invalid, "reservedName: only for a reserved seat"));
                }
            }
        }
        let seated = matches!(slot.occupant, Occupant::Human(_) | Occupant::Computer | Occupant::Reserved(_));
        let touches_seat = patch.team.is_some()
            || patch.color.is_some()
            || patch.civilization.is_some()
            || patch.starting_citizens.is_some();
        if touches_seat && !seated {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "an open or closed slot has no player settings"));
        }
        if patch.computer_difficulty.is_some() && slot.occupant != Occupant::Computer {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "computerDifficulty: only for a computer"));
        }
        if patch.computer_engine.is_some() && slot.occupant != Occupant::Computer {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "computerEngine: only for a computer"));
        }
        if patch.starting_citizens.is_some_and(|citizens| !(1..=20).contains(&citizens)) {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "startingCitizens: 1 to 20"));
        }
        if let Some(team) = patch.team {
            if team > 8 {
                return Err(RoomError::with_detail(ProblemCode::Invalid, "team: 0 to 8"));
            }
            slot.team = team;
        }
        if let Some(color) = patch.color {
            if color >= limits::SLOTS {
                return Err(RoomError::with_detail(ProblemCode::Invalid, "color: 0 to 15"));
            }
            slot.color = Some(color);
        }
        if let Some(difficulty) = patch.computer_difficulty {
            slot.computer_difficulty = Some(difficulty);
        }
        if let Some(engine) = patch.computer_engine {
            slot.computer_engine = Some(engine);
        }
        if let Some(civilization) = &patch.civilization {
            slot.civilization.clone_from(civilization);
        }
        if let Some(citizens) = patch.starting_citizens {
            slot.starting_citizens = Some(citizens);
        }
        if self.settings.mode != Some(ee_lobby_api::GameMode::SavedGame)
            && matches!(slot.occupant, Occupant::Human(_) | Occupant::Computer)
        {
            if let Some(owner) = patch.color.and_then(|color| self.color_owner(index, color)) {
                if !host {
                    return Err(RoomError::with_detail(ProblemCode::Invalid, "color: already taken"));
                }
                // A host can swap two players' colors even in a full room.
                let previous = self.slots[index].color.or_else(|| self.free_color(index)).unwrap_or(index as u8);
                self.slots[owner].color = Some(previous);
            } else if slot.color.is_none() {
                slot.color = self.free_color(index);
            }
        }
        self.slots[index] = slot;
        Ok(())
    }

    /// Why the host may not launch yet: a player not ready, or a file missing (`file_stored`: whether the host's file
    /// store has the file the game names).
    pub fn launch_refusal(&self, file_stored: bool) -> Option<RoomError> {
        let unready = self.slots.iter().enumerate().any(|(index, slot)| {
            self.is_player_slot(index)
                && matches!(&slot.occupant, Occupant::Human(m) if !self.is_host(&m.id))
                && !slot.ready
        });
        if unready {
            return Some(ProblemCode::NotReady.into());
        }
        if self.has_reserved_seat() {
            return Some(RoomError::with_detail(ProblemCode::NotReady, "a saved game's player has not joined"));
        }
        if self.files_needed() && !file_stored {
            return Some(RoomError::with_detail(ProblemCode::FilesMissing, "the file is not on the server"));
        }
        if self.slots.iter().any(|slot| slot.member().is_some() && !slot.has_files) {
            return Some(ProblemCode::FilesMissing.into());
        }
        None
    }
}

impl Games {
    /// The game `id`, or `not_found`.
    pub fn find(&self, id: &Id) -> RoomResult<&Game> {
        self.games.get(id).ok_or_else(|| ProblemCode::NotFound.into())
    }

    pub fn find_mut(&mut self, id: &Id) -> RoomResult<&mut Game> {
        self.games.get_mut(id).ok_or_else(|| ProblemCode::NotFound.into())
    }

    /// The game member `id` is in, if any.
    pub fn game_of(&self, id: &Id) -> Option<&Id> {
        self.member_of.get(id)
    }

    /// The game `game` if `caller` hosts it: `not_found`, else `forbidden` for anyone else.
    pub fn hosted(&self, game: &Id, caller: &Id) -> RoomResult<&Game> {
        let found = self.find(game)?;
        if !found.is_host(caller) {
            return Err(ProblemCode::Forbidden.into());
        }
        Ok(found)
    }

    /// The game `game` as its host may change it: `not_found`, `forbidden` for anyone else, `game_started` once
    /// launched.
    pub fn hosted_staging(&mut self, game: &Id, caller: &Id) -> RoomResult<&mut Game> {
        let found = self.find_mut(game)?;
        if !found.is_host(caller) {
            return Err(ProblemCode::Forbidden.into());
        }
        if found.phase != Phase::Staging {
            return Err(ProblemCode::GameStarted.into());
        }
        Ok(found)
    }

    /// The listed games that match `query`, by name (case-insensitive), then id.
    pub fn list(&self, query: &GameListQuery) -> Vec<GameSummary> {
        let mut list: Vec<GameSummary> =
            self.games.values().filter(|game| game.matches(query)).map(Game::summary).collect();
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
        list
    }

    /// A new game `id` hosted by `host`, in slot 0. A member is in one game at a time: the host first leaves (or, as
    /// its host, dissolves) the game it was in.
    pub fn host(&mut self, id: Id, host: Member, create: CreateGame, out: &mut Outbox) -> Joined {
        let dissolved = self.leave(&host.id, RemovalReason::HostLeft, out);
        let game = Game::new(id.clone(), host, create);
        out.place(&game.host, Some(GamePlace::Staging(id.clone())));
        announce(&game, out);
        let staging = game.staging();
        self.member_of.insert(game.host.id.clone(), id.clone());
        self.games.insert(id, game);
        Joined { staging, dissolved }
    }

    /// The staging room, to its members only.
    pub fn staging_for(&self, game: &Id, caller: &Id) -> RoomResult<Staging> {
        let found = self.find(game)?;
        if found.slot_of(caller).is_none() {
            return Err(ProblemCode::Forbidden.into());
        }
        Ok(found.staging())
    }

    /// The host ends `game` (staging or in progress).
    pub fn dissolve_by(&mut self, game: &Id, caller: &Id, out: &mut Outbox) -> RoomResult<()> {
        self.hosted(game, caller)?;
        self.dissolve(game, RemovalReason::Dissolved, out);
        Ok(())
    }

    /// `joiner` joins `game` as a player (the first open slot) or an observer. Joining again is a no-op; joining
    /// another game leaves the one the joiner was in.
    pub fn join(&mut self, game: &Id, joiner: Member, join: &JoinGame, out: &mut Outbox) -> RoomResult<Joined> {
        let current = self.find(game)?;
        if current.slot_of(&joiner.id).is_some() {
            return Ok(Joined { staging: current.staging(), dissolved: None });
        }
        if let Some(code) = current.join_refusal(&joiner, join) {
            return Err(code.into());
        }
        let dissolved = self.leave(&joiner.id, RemovalReason::HostLeft, out);
        let current = self.find_mut(game)?;
        let index = current.seat_for(&joiner, join.observer)?.ok_or(ProblemCode::GameFull)?;
        out.place(&joiner, Some(GamePlace::Staging(game.clone())));
        let id = joiner.id.clone();
        let occupant = if join.observer { Occupant::Observer(joiner) } else { Occupant::Human(joiner) };
        let color = if join.observer { None } else { current.free_color(index) };
        let slot = &mut current.slots[index];
        match std::mem::replace(&mut slot.occupant, Occupant::Open) {
            // a saved game's seat keeps its team and colour, and is kept for the player again when they leave
            Occupant::Reserved(name) => {
                slot.occupant = occupant;
                slot.reserved = Some(name);
                slot.ready = false;
            }
            _ => {
                *slot = SlotState::new(occupant);
                slot.color = color;
            }
        }
        current.slots[index].has_files = !current.files_needed();
        self.member_of.insert(id, game.clone());
        self.changed(game, out);
        Ok(Joined { staging: self.find(game)?.staging(), dissolved })
    }

    /// `caller` leaves `game`; the host leaving dissolves it (its id is returned). Not being in it is fine.
    pub fn leave_game(&mut self, game: &Id, caller: &Id, out: &mut Outbox) -> RoomResult<Option<Id>> {
        // Leave can race the host dissolving this game. A late request must
        // also leave a new membership untouched if the caller already rejoined.
        if self.member_of.get(caller) != Some(game) {
            return Ok(None);
        }
        Ok(self.leave(caller, RemovalReason::HostLeft, out))
    }

    /// The host removes a player or observer, who cannot join this game again (`ban` only changes the reason they
    /// are told).
    pub fn kick(&mut self, game: &Id, caller: &Id, user: &Id, ban: bool, out: &mut Outbox) -> RoomResult<()> {
        let current = self.find_mut(game)?;
        if !current.is_host(caller) {
            return Err(ProblemCode::Forbidden.into());
        }
        if user == caller {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "the host leaves or dissolves instead"));
        }
        if current.slot_of(user).is_none() {
            return Err(ProblemCode::NotFound.into());
        }
        current.banned.insert(user.clone());
        self.remove_player(game, user, out);
        let reason = if ban { RemovalReason::Banned } else { RemovalReason::Kicked };
        out.push((
            Audience::account(user),
            Event::RemovedFromGame(RemovedFromGameEvent { game_id: game.clone(), reason }),
        ));
        self.changed(game, out);
        Ok(())
    }

    /// The host merges a JSON merge patch into the settings; every ready flag clears, and a new file must be fetched
    /// again by every player but the host. An unchanged result changes nothing.
    pub fn update_settings(
        &mut self,
        game: &Id,
        caller: &Id,
        patch: &serde_json::Value,
        out: &mut Outbox,
    ) -> RoomResult<Staging> {
        if !patch.is_object() {
            return Err(RoomError::with_detail(ProblemCode::Invalid, "a merge patch is a JSON object"));
        }
        let current = self.hosted_staging(game, caller)?;
        let mut merged =
            serde_json::to_value(&current.settings).map_err(|error| RoomError::Internal(error.to_string()))?;
        merge_patch(&mut merged, patch);
        let settings: GameSettings = serde_json::from_value(merged)
            .map_err(|error| RoomError::with_detail(ProblemCode::Invalid, error.to_string()))?;
        if settings == current.settings {
            return Ok(current.staging());
        }
        let file_changed = settings.file != current.settings.file;
        current.settings = settings;
        if file_changed {
            current.reset_files();
        }
        current.release_reserved();
        current.clear_ready();
        self.changed(game, out);
        Ok(self.find(game)?.staging())
    }

    /// A member changes slot `index` ([`Game::patch_slot`]). Only a change that shows is announced.
    pub fn update_slot(
        &mut self,
        game: &Id,
        caller: &Id,
        index: u8,
        patch: &SlotPatch,
        out: &mut Outbox,
    ) -> RoomResult<Staging> {
        let current = self.find_mut(game)?;
        if current.slot_of(caller).is_none() {
            return Err(ProblemCode::Forbidden.into());
        }
        let before = current.staging();
        current.patch_slot(caller, usize::from(index), patch)?;
        if current.staging().slots != before.slots {
            self.changed(game, out);
        }
        Ok(self.find(game)?.staging())
    }

    /// A player's (or observer's) ready flag: ready only with the game's file (`files_missing` until fetched).
    pub fn set_ready(&mut self, game: &Id, caller: &Id, ready: bool, out: &mut Outbox) -> RoomResult<()> {
        let current = self.find_mut(game)?;
        let index = current.slot_of(caller).ok_or(ProblemCode::Forbidden)?;
        if current.phase != Phase::Staging {
            return Err(ProblemCode::GameStarted.into());
        }
        if ready && !current.slots[index].has_files {
            return Err(RoomError::with_detail(ProblemCode::FilesMissing, "the game's file is not fetched yet"));
        }
        if current.slots[index].ready != ready {
            current.slots[index].ready = ready;
            self.changed(game, out);
        }
        Ok(())
    }

    /// Chat from `sender` (said `at`) to the game's members, or to the sender's team (team 0 is no team: a team line
    /// then reaches only the sender).
    pub fn chat(
        &self,
        game: &Id,
        sender: &Member,
        chat: GameChatText,
        at: OffsetDateTime,
        out: &mut Outbox,
    ) -> RoomResult<()> {
        let current = self.find(game)?;
        let index = current.slot_of(&sender.id).ok_or(ProblemCode::Forbidden)?;
        let team = current.slots[index].team;
        let audience: Vec<Id> = current
            .slots
            .iter()
            .filter(|slot| !chat.team_only || (team != 0 && slot.team == team))
            .filter_map(|slot| slot.member().map(|member| member.id.clone()))
            .chain(chat.team_only.then(|| sender.id.clone()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let presence = if current.phase == Phase::Staging { Presence::InStaging } else { Presence::InGame };
        let line = ChatLine {
            from: UserSummary {
                id: sender.id.clone(),
                name: sender.name.clone(),
                presence,
                room_id: None,
                game_id: Some(game.clone()),
            },
            text: chat.text,
            at,
            scope: if chat.team_only { ChatScope::Team } else { ChatScope::Game },
        };
        out.push((
            Audience::Accounts(audience),
            Event::Chat(ChatEvent { room_id: None, game_id: Some(game.clone()), line }),
        ));
        Ok(())
    }

    /// The first step of a launch, before the host checks its file store: the file the game names (`not_found`,
    /// `forbidden` but for the host).
    pub fn launch_file(&self, game: &Id, caller: &Id) -> RoomResult<Option<Sha256>> {
        Ok(self.hosted(game, caller)?.file().cloned())
    }

    /// The host starts `game`. `file` is what [`Games::launch_file`] returned (the settings changed since: `not_ready`)
    /// and `file_stored` whether the host's file store has it. Every member (the host is peer 0, then the others in
    /// slot order) gets a `launch` event; `launch(member, peer)` makes each one's (its ticket and route).
    pub fn launch(
        &mut self,
        game: &Id,
        caller: &Id,
        file: Option<&Sha256>,
        file_stored: bool,
        out: &mut Outbox,
        mut launch: impl FnMut(&Id, u16) -> Launch,
    ) -> RoomResult<()> {
        let current = self.hosted_staging(game, caller)?;
        if current.file() != file {
            return Err(RoomError::with_detail(ProblemCode::NotReady, "the settings changed"));
        }
        if let Some(refusal) = current.launch_refusal(file_stored) {
            return Err(refusal);
        }
        current.phase = Phase::InProgress;
        for member in current.members() {
            out.place(member, Some(GamePlace::Playing(game.clone())));
        }
        let host = current.host.id.clone();
        let others: Vec<Id> =
            current.members().map(|member| member.id.clone()).filter(|member| *member != host).collect();
        for (peer, account) in std::iter::once(host).chain(others).enumerate() {
            let peer = u16::try_from(peer).map_err(|error| RoomError::Internal(error.to_string()))?;
            let launch = launch(&account, peer);
            out.push((Audience::account(&account), Event::Launch(LaunchEvent { launch })));
        }
        self.changed(game, out);
        Ok(())
    }

    /// The host of `game` may store its file (`not_found`, `forbidden` but for the host).
    pub fn check_upload(&self, game: &Id, caller: &Id) -> RoomResult<()> {
        self.hosted(game, caller).map(|_| ())
    }

    /// Member `id` fetched the file `hash`: its slot has the game's files, if its game (in staging) names `hash`.
    pub fn mark_has_files(&mut self, id: &Id, hash: &Sha256, out: &mut Outbox) {
        let Some(game_id) = self.member_of.get(id).cloned() else { return };
        let Some(game) = self.games.get_mut(&game_id) else { return };
        if game.phase != Phase::Staging || game.file() != Some(hash) {
            return;
        }
        let Some(index) = game.slot_of(id) else { return };
        if !game.slots[index].has_files {
            game.slots[index].has_files = true;
            self.changed(&game_id, out);
        }
    }
}
