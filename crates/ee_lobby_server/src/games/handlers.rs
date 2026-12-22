//! The game list and staging: listGames, hostGame, getStaging, dissolveGame, joinGame, leaveGame, kickPlayer,
//! updateSettings, updateSlot, setReady, sendGameMessage, launchGame. The rules are `ee_lobby_rooms`'; these parse
//! the request, call them and answer.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use ee_lobby_api::game::{GameListQuery, KickQuery};
use ee_lobby_api::{
    CreateGame, GameChatText, GameSummary, Id, JoinGame, Launch, LaunchRoute, ProblemCode, SetReady, SlotPatch,
    Staging, Validate,
};
use ee_lobby_rooms::{slot_index, Member};
use time::OffsetDateTime;
use url::Url;

use super::{files, game_ended, game_id, Params};
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Body, Valid};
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

/// `GET /v1/games`: the listed games that match the filters, by name.
async fn list_games(
    State(state): State<AppState>,
    _caller: Caller,
    Params(query): Params<GameListQuery>,
) -> ApiResult<Json<Vec<GameSummary>>> {
    query.validate()?;
    Ok(Json(state.games.read(|games| games.list(&query))))
}

/// `POST /v1/games`: a new game, its host in slot 0. An account is in one game at a time: the caller leaves (or, as
/// its host, dissolves) the game it was in.
async fn host_game(
    State(state): State<AppState>,
    caller: Caller,
    Valid(create): Valid<CreateGame>,
) -> ApiResult<(StatusCode, Json<Staging>)> {
    let id = new_id();
    let hosted = state.games.update(&state, |games, out| games.host(id, member(&caller), create, out));
    if let Some(old) = hosted.dissolved {
        game_ended(&state, &old).await;
    }
    Ok((StatusCode::CREATED, Json(hosted.staging)))
}

/// `GET /v1/games/{gameId}`: the staging room, to its members only.
async fn get_staging(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    Ok(Json(state.games.read(|games| games.staging_for(&game, &caller.account))?))
}

/// `DELETE /v1/games/{gameId}`: the host ends the game (staging or in progress).
async fn dissolve_game(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    state.games.update(&state, |games, out| games.dissolve_by(&game, &caller.account, out))?;
    game_ended(&state, &game).await;
    Ok(StatusCode::NO_CONTENT)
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
    let joined = state.games.update(&state, |games, out| games.join(&game, member(&caller), &join, out))?;
    if let Some(old) = joined.dissolved {
        game_ended(&state, &old).await;
    }
    Ok(Json(joined.staging))
}

/// `DELETE /v1/games/{gameId}/players/me`: leave; the host leaving dissolves the game. Not being in it is fine.
async fn leave_game(State(state): State<AppState>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let dissolved = state.games.update(&state, |games, out| games.leave_game(&game, &caller.account, out))?;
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
    state.games.update(&state, |games, out| games.kick(&game, &caller.account, &user, query.ban, out))?;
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
    let staging =
        state.games.update(&state, |games, out| games.update_settings(&game, &caller.account, &patch, out))?;
    Ok(Json(staging))
}

/// `PATCH /v1/games/{gameId}/slots/{slot}`.
async fn update_slot(
    State(state): State<AppState>,
    caller: Caller,
    Path((game, slot)): Path<(String, String)>,
    Body(patch): Body<SlotPatch>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    let index = slot_index(&slot)?;
    let staging =
        state.games.update(&state, |games, out| games.update_slot(&game, &caller.account, index, &patch, out))?;
    Ok(Json(staging))
}

/// `PUT /v1/games/{gameId}/ready`: a player's (or observer's) ready flag.
async fn set_ready(
    State(state): State<AppState>,
    caller: Caller,
    Path(game): Path<String>,
    Body(SetReady { ready }): Body<SetReady>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    state.games.update(&state, |games, out| games.set_ready(&game, &caller.account, ready, out))?;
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
    let at = OffsetDateTime::now_utc();
    state.games.update(&state, |games, out| games.chat(&game, &member(&caller), chat, at, out))?;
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

/// `POST /v1/games/{gameId}/launch`: the host starts. Every member (the host is peer 0, then the others in slot
/// order) gets a `launch` event with its relay ticket.
async fn launch_game(State(state): State<AppState>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let file = state.games.read(|games| games.launch_file(&game, &caller.account))?;
    let file_stored = match &file {
        Some(file) => files::is_stored(&state, file).await?,
        None => true,
    };
    let relay = relay_url(&state.config.public_url, &game)?;
    state.games.update(&state, |games, out| {
        games.launch(&game, &caller.account, file.as_ref(), file_stored, out, |account, peer| {
            let ticket = state.relay.issue_ticket(TicketGrant { game: game.clone(), account: account.clone(), peer });
            Launch { game_id: game.clone(), peer, route: LaunchRoute::Relay { ticket, relay: relay.clone() } }
        })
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
