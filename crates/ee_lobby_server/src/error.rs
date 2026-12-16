//! Refusals as RFC 9457 problem details, and the request-body extractor that turns bad JSON into one.

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use ee_lobby_api::problem::PROBLEM_MEDIA_TYPE;
use ee_lobby_api::{Problem, ProblemCode, Validate, ValidationError};
use serde::de::DeserializeOwned;

/// Why a request failed: a refusal the client can explain, or a server fault (logged, answered 500).
#[derive(Debug)]
pub enum ApiError {
    Problem(Problem),
    Internal(String),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    /// A refusal with a detail.
    pub fn with_detail(code: ProblemCode, detail: impl Into<String>) -> Self {
        Self::Problem(Problem::new(code).with_detail(detail))
    }
}

impl From<ProblemCode> for ApiError {
    fn from(code: ProblemCode) -> Self {
        Self::Problem(Problem::new(code))
    }
}

impl From<Problem> for ApiError {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

impl From<ValidationError> for ApiError {
    fn from(error: ValidationError) -> Self {
        Self::Problem(error.into())
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(format!("database: {error}"))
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
            Self::Internal(message) => {
                tracing::error!(%message, "internal error");
                // The spec's problem codes are all the client's own; a fault is a bare 500.
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
}

/// A JSON body: malformed JSON or a wrong shape is `invalid` (422).
pub struct Body<T>(pub T);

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
pub struct Valid<T>(pub T);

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
