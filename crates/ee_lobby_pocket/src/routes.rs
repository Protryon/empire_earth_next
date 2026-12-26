//! The routes: the lobby server's game, staging and file routes on `ee_lobby_rooms`' rules, the event stream, server
//! info, and the LAN join. Everything else answers 404 `not_found`.

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use ee_lobby_api::game::{GameListQuery, KickQuery};
use ee_lobby_api::{
    GameChatText, GameSummary, Id, JoinGame, LanJoin, LanServer, LanSession, ProblemCode, ServerInfo, SetReady,
    SlotPatch, Staging, Validate,
};
use ee_lobby_rooms::slot_index;
use time::OffsetDateTime;

use crate::auth::{Caller, Reached};
use crate::error::{ApiError, ApiResult, Body, Params, Valid};
use crate::state::Pocket;
use crate::{events, files};

/// The API version `GET /v1/info` names (the lobby server's).
const API_VERSION: &str = "1";

/// The whole pocket lobby as one router; serve it with connect info ([`crate::auth::Peer`]).
pub(crate) fn app(pocket: Pocket) -> Router {
    let body_limit = pocket.config.limits.max_body_bytes;
    let max_file_bytes = pocket.config.limits.max_file_bytes;
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/v1/info", get(info))
        .route("/v1/lan/join", post(lan_join))
        .route("/v1/session", delete(sign_out))
        .route("/v1/events", get(events::events))
        .route("/v1/games", get(list_games).post(|| async { ApiError::not_served() }))
        .route("/v1/games/{game_id}", get(get_staging).delete(dissolve_game))
        .route("/v1/games/{game_id}/players", post(join_game))
        .route("/v1/games/{game_id}/players/me", delete(leave_game))
        .route("/v1/games/{game_id}/players/{user_id}", delete(kick_player))
        .route("/v1/games/{game_id}/settings", patch(update_settings))
        .route("/v1/games/{game_id}/slots/{slot}", patch(update_slot))
        .route("/v1/games/{game_id}/ready", put(set_ready))
        .route("/v1/games/{game_id}/messages", post(send_game_message))
        .route("/v1/games/{game_id}/launch", post(launch_game))
        .layer(DefaultBodyLimit::max(body_limit))
        // Uploads stream under their own limit (`max_file_bytes`).
        .merge(files::routes(max_file_bytes).layer(DefaultBodyLimit::disable()))
        .fallback(|| async { ApiError::not_served() })
        .method_not_allowed_fallback(|| async { ApiError::not_served() })
        .with_state(pocket)
}

/// A game id from a path: one that cannot be an id names no game.
fn game_id(text: &str) -> ApiResult<Id> {
    text.parse().map_err(|_| ProblemCode::NotFound.into())
}

/// `GET /v1/info`: the game's name, and `lan` (no accounts).
async fn info(State(pocket): State<Pocket>) -> Json<ServerInfo> {
    let password_protected = pocket.summary().is_some_and(|game| game.password_protected);
    Json(ServerInfo {
        name: pocket.config.game_name.clone(),
        api_version: API_VERSION.to_owned(),
        min_client_version: "0".to_owned(),
        motd: None,
        news: Vec::new(),
        terms_of_use: None,
        terms_version: None,
        password_reset_by_email: false,
        guest_login: false,
        lan: Some(LanServer { game_id: pocket.game_id.clone(), host: pocket.host.name.clone(), password_protected }),
    })
}

/// `POST /v1/lan/join`: a session for a LAN name.
async fn lan_join(
    State(pocket): State<Pocket>,
    Reached(reached): Reached,
    Valid(join): Valid<LanJoin>,
) -> ApiResult<Json<LanSession>> {
    Ok(Json(pocket.lan_join(&join.name, join.password.as_deref(), reached)?))
}

/// `DELETE /v1/session`: the player leaves the game and the session ends (the host's ends the game).
async fn sign_out(State(pocket): State<Pocket>, caller: Caller) -> StatusCode {
    let game = pocket.game_id.clone();
    let member = caller.member.id.clone();
    let _ = pocket.update(|games, out| games.leave_game(&game, &member, out));
    pocket.end_session(&member, None);
    StatusCode::NO_CONTENT
}

/// `GET /v1/games`: the one game, if it matches.
async fn list_games(
    State(pocket): State<Pocket>,
    _caller: Caller,
    Params(query): Params<GameListQuery>,
) -> ApiResult<Json<Vec<GameSummary>>> {
    query.validate()?;
    Ok(Json(pocket.games.read(|games| games.list(&query))))
}

/// `GET /v1/games/{gameId}`: the staging room, to its members only.
async fn get_staging(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    Ok(Json(pocket.games.read(|games| games.staging_for(&game, &caller.member.id))?))
}

/// `DELETE /v1/games/{gameId}`: the host ends the game, and with it the lobby's sessions.
async fn dissolve_game(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    pocket.update(|games, out| games.dissolve_by(&game, &caller.member.id, out))?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /v1/games/{gameId}/players`: join as a player or an observer (the password and the identity must match).
async fn join_game(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
    Body(join): Body<JoinGame>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    let joined = pocket.update(|games, out| games.join(&game, caller.member, &join, out))?;
    Ok(Json(joined.staging))
}

/// `DELETE /v1/games/{gameId}/players/me`: leave (the session ends); the host leaving ends the game.
async fn leave_game(State(pocket): State<Pocket>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    pocket.update(|games, out| games.leave_game(&game, &caller.member.id, out))?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /v1/games/{gameId}/players/{userId}`: the host removes a player, whose name cannot join again.
async fn kick_player(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path((game, user)): Path<(String, String)>,
    Params(query): Params<KickQuery>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let user: Id = user.parse().map_err(|_| ApiError::from(ProblemCode::NotFound))?;
    let name = pocket.name_of(&user);
    pocket.update(|games, out| games.kick(&game, &caller.member.id, &user, query.ban, out))?;
    if let Some(name) = name {
        pocket.ban_name(&name);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `PATCH /v1/games/{gameId}/settings`: the host merges a patch into the settings.
async fn update_settings(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
    Body(patch): Body<serde_json::Value>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    Ok(Json(pocket.update(|games, out| games.update_settings(&game, &caller.member.id, &patch, out))?))
}

/// `PATCH /v1/games/{gameId}/slots/{slot}`.
async fn update_slot(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path((game, slot)): Path<(String, String)>,
    Body(patch): Body<SlotPatch>,
) -> ApiResult<Json<Staging>> {
    let game = game_id(&game)?;
    let index = slot_index(&slot)?;
    Ok(Json(pocket.update(|games, out| games.update_slot(&game, &caller.member.id, index, &patch, out))?))
}

/// `PUT /v1/games/{gameId}/ready`.
async fn set_ready(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
    Body(SetReady { ready }): Body<SetReady>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    pocket.update(|games, out| games.set_ready(&game, &caller.member.id, ready, out))?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /v1/games/{gameId}/messages`: staging chat.
async fn send_game_message(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(game): Path<String>,
    Valid(chat): Valid<GameChatText>,
) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let at = OffsetDateTime::now_utc();
    pocket.update(|games, out| games.chat(&game, &caller.member, chat, at, out))?;
    Ok(StatusCode::ACCEPTED)
}

/// `POST /v1/games/{gameId}/launch`: the host starts. Every member (the host is peer 0) gets a `launch` event with
/// the host's address as that member reached it and the game's ports.
async fn launch_game(State(pocket): State<Pocket>, caller: Caller, Path(game): Path<String>) -> ApiResult<StatusCode> {
    let game = game_id(&game)?;
    let file = pocket.games.read(|games| games.launch_file(&game, &caller.member.id))?;
    let file_stored = file.as_ref().is_none_or(|file| files::is_stored(&pocket, file));
    pocket.update(|games, out| {
        games.launch(&game, &caller.member.id, file.as_ref(), file_stored, out, |member, peer| {
            pocket.direct_launch(member, peer)
        })
    })?;
    Ok(StatusCode::ACCEPTED)
}
