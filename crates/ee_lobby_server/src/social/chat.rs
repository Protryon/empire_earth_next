//! Room chat and whispers: rate limited per account, filtered by the recipients' ignore lists, never stored.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use ee_lobby_api::event::ChatEvent;
use ee_lobby_api::lobby::{ChatLine, ChatScope};
use ee_lobby_api::{ChatText, Event, Id, ProblemCode};
use time::OffsetDateTime;

use super::{account_name, path_id, social};
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Valid};
use crate::events::Audience;
use crate::state::AppState;

fn rate_limit(state: &AppState, caller: &Caller) -> ApiResult<()> {
    if social(state).take_chat_token(&caller.account) {
        Ok(())
    } else {
        Err(ProblemCode::RateLimited.into())
    }
}

/// Of `recipients`, those who ignore `sender`.
async fn ignoring(state: &AppState, sender: &Id, recipients: &[Id]) -> ApiResult<Vec<Id>> {
    let ids: Vec<&str> = recipients.iter().map(Id::as_str).collect();
    let rows: Vec<String> =
        sqlx::query_scalar("SELECT account_id FROM ignored WHERE ignored_id = $1 AND account_id = ANY($2)")
            .bind(sender.as_str())
            .bind(&ids)
            .fetch_all(&state.db)
            .await?;
    Ok(rows.into_iter().filter_map(|id| id.parse().ok()).collect())
}

/// `POST /v1/rooms/{roomId}/messages`: to every member (the sender too) but those who ignore the sender.
/// `forbidden` unless the sender is a member.
pub async fn room_message(
    State(state): State<AppState>,
    caller: Caller,
    Path(room): Path<String>,
    Valid(body): Valid<ChatText>,
) -> ApiResult<StatusCode> {
    let room = path_id(&room)?;
    let (members, from) = social(&state).room_audience(&caller.account, &room)?;
    rate_limit(&state, &caller)?;
    let ignoring = ignoring(&state, &caller.account, &members).await?;
    let audience: Vec<Id> = members.into_iter().filter(|member| !ignoring.contains(member)).collect();
    let line = ChatLine { from, text: body.text, at: OffsetDateTime::now_utc(), scope: ChatScope::Room };
    state
        .events
        .publish(Audience::Accounts(audience), Event::Chat(ChatEvent { room_id: Some(room), game_id: None, line }));
    Ok(StatusCode::ACCEPTED)
}

/// `POST /v1/users/{userId}/messages`: a whisper. `not_found` for an unknown or absent user, `forbidden` to
/// oneself; dropped without a word when the target ignores the sender.
pub async fn whisper(
    State(state): State<AppState>,
    caller: Caller,
    Path(target): Path<String>,
    Valid(body): Valid<ChatText>,
) -> ApiResult<StatusCode> {
    let target = path_id(&target)?;
    if target == caller.account {
        return Err(ApiError::with_detail(ProblemCode::Forbidden, "a whisper to oneself"));
    }
    rate_limit(&state, &caller)?;
    account_name(&state, &target).await?;
    let social = social(&state);
    if !social.is_present(&target) {
        return Err(ApiError::with_detail(ProblemCode::NotFound, "not online"));
    }
    if !ignoring(&state, &caller.account, std::slice::from_ref(&target)).await?.is_empty() {
        return Ok(StatusCode::ACCEPTED);
    }
    let from = social.summary(&caller.account, &caller.name);
    let line = ChatLine { from, text: body.text, at: OffsetDateTime::now_utc(), scope: ChatScope::Whisper };
    state.events.publish(Audience::account(&target), Event::Chat(ChatEvent { room_id: None, game_id: None, line }));
    Ok(StatusCode::ACCEPTED)
}
