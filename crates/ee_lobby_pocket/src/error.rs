//! Refusals as RFC 9457 problem details, and the request extractors that turn bad input into one (as the lobby
//! server answers them).

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use ee_lobby_api::problem::PROBLEM_MEDIA_TYPE;
use ee_lobby_api::{Problem, ProblemCode, Validate, ValidationError};
use ee_lobby_rooms::RoomError;
use serde::de::DeserializeOwned;

/// Why a request failed: a refusal the client can explain, or a fault (a bare 500).
#[derive(Debug)]
pub(crate) enum ApiError {
    Problem(Problem),
    Internal(String),
}

pub(crate) type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn with_detail(code: ProblemCode, detail: impl Into<String>) -> Self {
        Self::Problem(Problem::new(code).with_detail(detail))
    }

    /// What a LAN pocket lobby does not serve.
    pub fn not_served() -> Self {
        Self::with_detail(ProblemCode::NotFound, "not served by a LAN game's lobby")
    }
}

impl From<ProblemCode> for ApiError {
    fn from(code: ProblemCode) -> Self {
        Self::Problem(Problem::new(code))
    }
}

impl From<ValidationError> for ApiError {
    fn from(error: ValidationError) -> Self {
        Self::Problem(error.into())
    }
}

impl From<RoomError> for ApiError {
    fn from(error: RoomError) -> Self {
        match error {
            RoomError::Refused(problem) => Self::Problem(problem),
            RoomError::Internal(message) => Self::Internal(message),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Problem(problem) => {
                let status = StatusCode::from_u16(problem.status).unwrap_or(StatusCode::BAD_REQUEST);
                let body = serde_json::to_vec(&problem).expect("a problem serializes");
                (status, [(header::CONTENT_TYPE, PROBLEM_MEDIA_TYPE)], body).into_response()
            }
            // The spec's problem codes are all the client's own; a fault is a 500 with its text.
            Self::Internal(message) => (StatusCode::INTERNAL_SERVER_ERROR, message).into_response(),
        }
    }
}

/// A JSON body: malformed JSON or a wrong shape is `invalid` (422), one over the body limit `too_large` (413).
pub(crate) struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(json_rejection(rejection)),
        }
    }
}

/// A JSON body that also passes its [`Validate`] constraints.
pub(crate) struct Valid<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Validate> FromRequest<S> for Valid<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Body(value) = Body::<T>::from_request(request, state).await?;
        value.validate()?;
        Ok(Self(value))
    }
}

fn json_rejection(rejection: JsonRejection) -> ApiError {
    match rejection {
        JsonRejection::BytesRejection(_) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            ProblemCode::TooLarge.into()
        }
        other => ApiError::with_detail(ProblemCode::Invalid, other.body_text()),
    }
}

/// Query parameters: a malformed query is `invalid` (422).
pub(crate) struct Params<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for Params<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(value)) => Ok(Self(value)),
            Err(rejection) => Err(ApiError::with_detail(ProblemCode::Invalid, rejection.body_text())),
        }
    }
}
