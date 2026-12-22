//! What a client call can fail with.

use std::fmt;

use ee_lobby_api::{ConfigError, Problem, ProblemCode, ValidationError};

/// Why a call failed.
#[derive(Debug)]
pub enum ClientError {
    /// No lobby server is configured (`lobby.server` is empty: LAN only).
    NotConfigured,
    /// The `lobby` settings are refused, or the extra CA cannot be read.
    Config(String),
    /// The call needs a session and the client has none (sign in first).
    NotSignedIn,
    /// The request breaks the spec's limits; it was not sent.
    Invalid(ValidationError),
    /// The server refused with a problem (RFC 9457); its `code` names the reason.
    Problem(Problem),
    /// The connection or the request failed (DNS, TLS, timeout, a dropped connection).
    Transport(reqwest::Error),
    /// The server answered with a status the operation does not define, without a problem body.
    Status(u16),
    /// The server's answer could not be read as the operation's response.
    Body(String),
    /// The task running the call ended before it answered (the runtime shut down).
    Cancelled,
}

impl ClientError {
    /// The problem's code, when the server refused with one.
    pub fn code(&self) -> Option<ProblemCode> {
        match self {
            Self::Problem(problem) => Some(problem.code),
            _ => None,
        }
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConfigured => f.write_str("no lobby server is configured"),
            Self::Config(error) => write!(f, "lobby settings: {error}"),
            Self::NotSignedIn => f.write_str("not signed in"),
            Self::Invalid(error) => write!(f, "invalid request: {error}"),
            Self::Problem(problem) => match &problem.detail {
                Some(detail) => write!(f, "{} ({}): {detail}", problem.title, problem.code.as_str()),
                None => write!(f, "{} ({})", problem.title, problem.code.as_str()),
            },
            Self::Transport(error) => write!(f, "connection: {error}"),
            Self::Status(status) => write!(f, "unexpected HTTP status {status}"),
            Self::Body(error) => write!(f, "unexpected response: {error}"),
            Self::Cancelled => f.write_str("the request was cancelled"),
        }
    }
}

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            Self::Invalid(error) => Some(error),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for ClientError {
    fn from(error: reqwest::Error) -> Self {
        Self::Transport(error)
    }
}

impl From<ValidationError> for ClientError {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(error)
    }
}

impl From<ConfigError> for ClientError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error.to_string())
    }
}

impl From<Problem> for ClientError {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}
