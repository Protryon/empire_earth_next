//! The game list and staging: listGames, hostGame, getStaging, dissolveGame, joinGame, leaveGame, kickPlayer,
//! updateSettings, updateSlot, setReady, sendGameMessage, launchGame.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use ee_lobby_api::event::{ChatEvent, LaunchEvent, RemovalReason, RemovedFromGameEvent};
use ee_lobby_api::game::{GameListQuery, KickQuery};
use ee_lobby_api::patch::merge_patch;
use ee_lobby_api::validate::limits;
use ee_lobby_api::{
    ChatLine, ChatScope, CreateGame, Event, GameChatText, GameSettings, GameSummary, Id, JoinGame, Launch, Presence,
    ProblemCode, SetReady, SlotKind, SlotPatch, Staging, UserSummary, Validate,
};
use time::OffsetDateTime;
use url::Url;

use super::store::{announce, Game, GamePlace, Games, Member, Occupant, Phase, SlotState};
use super::{files, game_ended, game_id, Params};
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Body, Valid};
use crate::events::Audience;
use crate::ids::new_id;
use crate::relay::TicketGrant;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/games", get(list_games).post(host_game))
        .route("/v1/games/{game_id}", get(get_staging).delete(dissolve_game))
        .route("/v1/games/{game_id}/players", post(join_game))
        .route("/v1/games/{game_id}/players/me", delete(leave_game))
        .route("/v1/games/{game_id}/players/{user_id}", delete(kick_player))
        .route("/v1/games/{game_id}/settings", patch(update_settings))
        .route("/v1/games/{game_id}/slots/{slot}", patch(update_slot))
        .route("/v1/games/{game_id}/ready", put(set_ready))
        .route("/v1/games/{game_id}/messages", post(send_game_message))
        .route("/v1/games/{game_id}/launch", post(launch_game))
}

fn member(caller: &Caller) -> Member {
    Member { id: caller.account.clone(), name: caller.name.clone() }
}

/// The game `id`, or `not_found`.
fn find<'a>(games: &'a Games, id: &Id) -> ApiResult<&'a Game> {
    games.games.get(id).ok_or_else(|| ProblemCode::NotFound.into())
}

fn find_mut<'a>(games: &'a mut Games, id: &Id) -> ApiResult<&'a mut Game> {
    games.games.get_mut(id).ok_or_else(|| ProblemCode::NotFound.into())
}

/// The game `id` as its host may change it: `not_found`, `forbidden` for anyone else, `game_started` once launched.
fn hosted_staging<'a>(games: &'a mut Games, id: &Id, caller: &Caller) -> ApiResult<&'a mut Game> {
    let game = find_mut(games, id)?;
    if !game.is_host(&caller.account) {
        return Err(ProblemCode::Forbidden.into());
    }
    if game.phase != Phase::Staging {
        return Err(ProblemCode::GameStarted.into());
    }
    Ok(game)
}

/// `GET /v1/games`: the listed games that match the filters, by name.
async fn list_games(
    State(state): State<AppState>,
    _caller: Caller,
    Params(query): Params<GameListQuery>,
) -> ApiResult<Json<Vec<GameSummary>>> {
    query.validate()?;
    let mut list: Vec<GameSummary> =
        state.games.read(|games| games.games.values().filter(|game| game.matches(&query)).map(Game::summary).collect());
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    Ok(Json(list))
}

/// `POST /v1/games`: a new game, its host in slot 0. An account is in one game at a time: the caller leaves (or, as
/// its host, dissolves) the game it was in.
async fn host_game(
    State(state): State<AppState>,
    caller: Caller,
    Valid(create): Valid<CreateGame>,
) -> ApiResult<(StatusCode, Json<Staging>)> {
    let id = new_id();
    let (staging, dissolved) = state.games.update(&state, |games, out| {
        let dissolved = games.leave(&caller.account, RemovalReason::HostLeft, out);
        let game = Game::new(id.clone(), member(&caller), create);
        out.place(&game.host, Some(GamePlace::Staging(id.clone())));
        announce(&game, out);
        let staging = game.staging();
        games.member_of.insert(caller.account.clone(), id.clone());
        games.games.insert(id.clone(), game);
        (staging, dissolved)
    });
    if let Some(old) = dissolved {
        game_ended(&state, &old).await;
    }
    Ok((StatusCode::CREATED, Json(staging)))
}

/// `GET /v1/games/{gameId}`: the staging room, to its members only.
async fn get_staging(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    state.games.read(|games| {
        let game = find(games, &game)?;
        if game.slot_of(&caller.account).is_none() {
            return Err(ProblemCode::Forbidden.into());
        }
        Ok(Json(game.staging()))
    })
}

/// `DELETE /v1/games/{gameId}`: the host ends the game (staging or in progress).
async fn dissolve_game(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    state.games.update(&state, |games, out| {
        if !find(games, &game)?.is_host(&caller.account) {
            return Err(ApiError::from(ProblemCode::Forbidden));
        }
        games.dissolve(&game, RemovalReason::Dissolved, out);
        Ok(())
    })?;
    game_ended(&state, &game).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Why `caller` may not join `game` (in the order a player can do something about it last).
fn join_refusal(game: &Game, caller: &Caller, join: &JoinGame) -> Option<ProblemCode> {
    if game.phase != Phase::Staging {
        return Some(ProblemCode::GameStarted);
    }
    if game.banned.contains(&caller.account) {
        return Some(ProblemCode::Banned);
    }
    if game.password.is_some() && join.password != game.password {
        return Some(ProblemCode::WrongPassword);
    }
    if join.identity != game.identity {
        return Some(ProblemCode::IdentityMismatch);
    }
    if game.free_slot(join.observer).is_none() {
        return Some(ProblemCode::GameFull);
    }
    None
}

/// `POST /v1/games/{gameId}/players`: join as a player (the first open slot) or an observer. Joining again is a
/// no-op; joining another game leaves the one the caller was in.
async fn join_game(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
    Body(join): Body<JoinGame>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    let (staging, dissolved) = state.games.update(&state, |games, out| {
        let current = find(games, &game)?;
        if current.slot_of(&caller.account).is_some() {
            return Ok((current.staging(), None));
        }
        if let Some(code) = join_refusal(current, &caller, &join) {
            return Err(ApiError::from(code));
        }
        let dissolved = games.leave(&caller.account, RemovalReason::HostLeft, out);
        let current = find_mut(games, &game)?;
        let index = current.free_slot(join.observer).ok_or(ProblemCode::GameFull)?;
        let joiner = member(&caller);
        out.place(&joiner, Some(GamePlace::Staging(game.clone())));
        let occupant = if join.observer { Occupant::Observer(joiner) } else { Occupant::Human(joiner) };
        current.slots[index] = SlotState::new(occupant);
        current.slots[index].has_files = !current.files_needed();
        games.member_of.insert(caller.account.clone(), game.clone());
        games.changed(&game, out);
        Ok((find(games, &game)?.staging(), dissolved))
    })?;
    if let Some(old) = dissolved {
        game_ended(&state, &old).await;
    }
    Ok(Json(staging))
}

/// `DELETE /v1/games/{gameId}/players/me`: leave; the host leaving dissolves the game. Not being in it is fine.
async fn leave_game(State(state): State<AppState>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let dissolved = state.games.update(&state, |games, out| {
        if find(games, &game)?.slot_of(&caller.account).is_none() {
            return Ok(None);
        }
        Ok::<_, ApiError>(games.leave(&caller.account, RemovalReason::HostLeft, out))
    })?;
    if let Some(old) = dissolved {
        game_ended(&state, &old).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /v1/games/{gameId}/players/{userId}`: the host removes a player or observer, who cannot join this game
/// again (`ban` only changes the reason they are told).
async fn kick_player(
    State(state): State<AppState>,
    caller: Caller,
    Path((game, user)): Path<(String, String)>,
    Params(query): Params<KickQuery>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let user: Id = user.parse().map_err(|_| ApiError::from(ProblemCode::NotFound))?;
    state.games.update(&state, |games, out| {
        let current = find_mut(games, &game)?;
        if !current.is_host(&caller.account) {
            return Err(ApiError::from(ProblemCode::Forbidden));
        }
        if user == caller.account {
            return Err(ApiError::with_detail(ProblemCode::Invalid, "the host leaves or dissolves instead"));
        }
        if current.slot_of(&user).is_none() {
            return Err(ProblemCode::NotFound.into());
        }
        current.banned.insert(user.clone());
        games.remove_player(&game, &user, out);
        let reason = if query.ban { RemovalReason::Banned } else { RemovalReason::Kicked };
        out.push((
            Audience::account(&user),
            Event::RemovedFromGame(RemovedFromGameEvent { game_id: game.clone(), reason }),
        ));
        games.changed(&game, out);
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PATCH /v1/games/{gameId}/settings`: the host merges a patch into the settings; every ready flag clears, and a
/// new file must be fetched again by every player but the host.
async fn update_settings(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
    Body(patch): Body<serde_json::Value>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    if !patch.is_object() {
        return Err(ApiError::with_detail(ProblemCode::Invalid, "a merge patch is a JSON object"));
    }
    state.games.update(&state, |games, out| {
        let current = hosted_staging(games, &game, &caller)?;
        let mut merged = serde_json::to_value(&current.settings).map_err(|e| ApiError::Internal(e.to_string()))?;
        merge_patch(&mut merged, &patch);
        let settings: GameSettings = serde_json::from_value(merged)
            .map_err(|error| ApiError::with_detail(ProblemCode::Invalid, error.to_string()))?;
        if settings == current.settings {
            return Ok(Json(current.staging()));
        }
        let file_changed = settings.file != current.settings.file;
        current.settings = settings;
        if file_changed {
            current.reset_files();
        }
        current.clear_ready();
        games.changed(&game, out);
        Ok(Json(find(games, &game)?.staging()))
    })
}

/// Applies `patch` to slot `index` of `game` for `caller`: the host may change any player slot (but not turn a
/// slot into a person: people join), a player only their own slot's team and colour.
fn patch_slot(game: &mut Game, caller: &Id, index: usize, patch: &SlotPatch) -> ApiResult<()> {
    if game.phase != Phase::Staging {
        return Err(ProblemCode::GameStarted.into());
    }
    let own = game.slots[index].member().is_some_and(|member| member.id == *caller);
    let host = game.is_host(caller);
    if !host && !(own && patch.is_players_own()) {
        return Err(ProblemCode::Forbidden.into());
    }
    if !game.is_player_slot(index) {
        return Err(ApiError::with_detail(ProblemCode::Invalid, "an observer seat has no settings"));
    }
    let slot = &mut game.slots[index];
    if let Some(kind) = patch.kind.filter(|&kind| kind != slot.kind()) {
        let occupant = match (kind, &slot.occupant) {
            (_, Occupant::Human(_)) => {
                return Err(ApiError::with_detail(ProblemCode::Invalid, "a player's slot changes by kicking"));
            }
            (SlotKind::Open, _) => Occupant::Open,
            (SlotKind::Closed, _) => Occupant::Closed,
            (SlotKind::Computer, _) => Occupant::Computer,
            (SlotKind::Human | SlotKind::Observer, _) => {
                return Err(ApiError::with_detail(ProblemCode::Invalid, "people take slots by joining"));
            }
        };
        *slot = SlotState::new(occupant);
    }
    let seated = matches!(slot.occupant, Occupant::Human(_) | Occupant::Computer);
    let touches_seat = patch.team.is_some() || patch.color.is_some() || patch.civilization.is_some();
    if touches_seat && !seated {
        return Err(ApiError::with_detail(ProblemCode::Invalid, "an open or closed slot has no team or colour"));
    }
    if patch.computer_difficulty.is_some() && slot.occupant != Occupant::Computer {
        return Err(ApiError::with_detail(ProblemCode::Invalid, "computerDifficulty: only for a computer"));
    }
    if let Some(team) = patch.team {
        slot.team = team;
    }
    if let Some(color) = patch.color {
        slot.color = Some(color);
    }
    if let Some(difficulty) = patch.computer_difficulty {
        slot.computer_difficulty = Some(difficulty);
    }
    if let Some(civilization) = &patch.civilization {
        slot.civilization.clone_from(civilization);
    }
    Ok(())
}

/// `PATCH /v1/games/{gameId}/slots/{slot}`.
async fn update_slot(
    State(state): State<AppState>,
    caller: Caller,
    Path((game, slot)): Path<(String, String)>,
    Body(patch): Body<SlotPatch>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    let index = slot
        .parse::<u8>()
        .ok()
        .filter(|&index| index < limits::SLOTS)
        .ok_or_else(|| ApiError::with_detail(ProblemCode::Invalid, "slot: not in 0..=15"))?;
    state.games.update(&state, |games, out| {
        let current = find_mut(games, &game)?;
        if current.slot_of(&caller.account).is_none() {
            return Err(ApiError::from(ProblemCode::Forbidden));
        }
        let before = current.staging();
        patch_slot(current, &caller.account, usize::from(index), &patch)?;
        if current.staging().slots != before.slots {
            games.changed(&game, out);
        }
        Ok(Json(find(games, &game)?.staging()))
    })
}

/// `PUT /v1/games/{gameId}/ready`: a player's (or observer's) ready flag.
async fn set_ready(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
    Body(SetReady { ready }): Body<SetReady>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    state.games.update(&state, |games, out| {
        let current = find_mut(games, &game)?;
        let index = current.slot_of(&caller.account).ok_or(ProblemCode::Forbidden)?;
        if current.phase != Phase::Staging {
            return Err(ApiError::from(ProblemCode::GameStarted));
        }
        if current.slots[index].ready != ready {
            current.slots[index].ready = ready;
            games.changed(&game, out);
        }
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /v1/games/{gameId}/messages`: chat to the game's members, or to the sender's team (team 0 is no team:
/// a team line then reaches only the sender).
async fn send_game_message(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
    Valid(chat): Valid<GameChatText>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    state.games.update(&state, |games, out| {
        let current = find(games, &game)?;
        let index = current.slot_of(&caller.account).ok_or(ProblemCode::Forbidden)?;
        let team = current.slots[index].team;
        let audience: Vec<Id> = current
            .slots
            .iter()
            .filter(|slot| !chat.team_only || (team != 0 && slot.team == team))
            .filter_map(|slot| slot.member().map(|member| member.id.clone()))
            .chain(chat.team_only.then(|| caller.account.clone()))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let presence = if current.phase == Phase::Staging { Presence::InStaging } else { Presence::InGame };
        let line = ChatLine {
            from: UserSummary {
                id: caller.account.clone(),
                name: caller.name.clone(),
                presence,
                room_id: None,
                game_id: Some(game.clone()),
            },
            text: chat.text,
            at: OffsetDateTime::now_utc(),
            scope: if chat.team_only { ChatScope::Team } else { ChatScope::Game },
        };
        out.push((
            Audience::Accounts(audience),
            Event::Chat(ChatEvent { room_id: None, game_id: Some(game.clone()), line }),
        ));
        Ok::<_, ApiError>(())
    })?;
    Ok(StatusCode::ACCEPTED)
}

/// The relay's URL for `game`: the public URL with `ws`/`wss` and the relay's path.
fn relay_url(public: &Url, game: &Id) -> ApiResult<Url> {
    let mut url = public.clone();
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    url.set_scheme(scheme).map_err(|()| ApiError::Internal(format!("no relay URL from {public}")))?;
    let base = url.path().trim_end_matches('/').to_owned();
    url.set_path(&format!("{base}/v1/games/{game}/relay"));
    url.set_query(None);
    Ok(url)
}

/// Why the host may not launch `game` yet: a player not ready, or a file missing (from the server or a member).
fn launch_refusal(game: &Game, file_stored: bool) -> Option<ApiError> {
    let unready = game.slots.iter().enumerate().any(|(index, slot)| {
        game.is_player_slot(index)
            && matches!(&slot.occupant, Occupant::Human(m) if !game.is_host(&m.id))
            && !slot.ready
    });
    if unready {
        return Some(ProblemCode::NotReady.into());
    }
    if game.files_needed() && !file_stored {
        return Some(ApiError::with_detail(ProblemCode::FilesMissing, "the file is not on the server"));
    }
    if game.slots.iter().any(|slot| slot.member().is_some() && !slot.has_files) {
        return Some(ProblemCode::FilesMissing.into());
    }
    None
}

/// `POST /v1/games/{gameId}/launch`: the host starts. Every member (the host is peer 0, then the others in slot
/// order) gets a `launch` event with its relay ticket.
async fn launch_game(State(state): State<AppState>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let file = state.games.read(|games| {
        let current = find(games, &game)?;
        if !current.is_host(&caller.account) {
            return Err(ApiError::from(ProblemCode::Forbidden));
        }
        Ok(current.file().cloned())
    })?;
    let file_stored = match &file {
        Some(file) => files::is_stored(&state, file).await?,
        None => true,
    };
    let relay = relay_url(&state.config.public_url, &game)?;
    state.games.update(&state, |games, out| {
        let current = hosted_staging(games, &game, &caller)?;
        if current.file() != file.as_ref() {
            return Err(ApiError::with_detail(ProblemCode::NotReady, "the settings changed"));
        }
        if let Some(refusal) = launch_refusal(current, file_stored) {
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
            let peer = u16::try_from(peer).map_err(|e| ApiError::Internal(e.to_string()))?;
            let ticket = state.relay.issue_ticket(TicketGrant { game: game.clone(), account: account.clone(), peer });
            let launch = Launch { game_id: game.clone(), ticket, relay: relay.clone(), peer };
            out.push((Audience::account(&account), Event::Launch(LaunchEvent { launch })));
        }
        games.changed(&game, out);
        Ok(())
    })?;
    Ok(StatusCode::ACCEPTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_urls() {
        let game: Id = "game0001".parse().unwrap();
        let url = relay_url(&Url::parse("https://lobby.example.org/").unwrap(), &game).unwrap();
        assert_eq!(url.as_str(), "wss://lobby.example.org/v1/games/game0001/relay");
        let url = relay_url(&Url::parse("http://127.0.0.1:8080/lobby/").unwrap(), &game).unwrap();
        assert_eq!(url.as_str(), "ws://127.0.0.1:8080/lobby/v1/games/game0001/relay");
    }
}
