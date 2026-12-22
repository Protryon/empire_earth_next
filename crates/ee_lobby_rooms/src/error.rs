//! Why a change to a game was refused.

use ee_lobby_api::{Problem, ProblemCode};

/// A refusal the client can explain (a problem with its code), or a fault in the host (answered 500).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomError {
    Refused(Problem),
    Internal(String),
}

pub type RoomResult<T> = Result<T, RoomError>;

impl RoomError {
    /// A refusal with a detail.
    pub fn with_detail(code: ProblemCode, detail: impl Into<String>) -> Self {
        Self::Refused(Problem::new(code).with_detail(detail))
    }

    /// The refusal's code (`None` for a fault).
    pub fn code(&self) -> Option<ProblemCode> {
        match self {
            Self::Refused(problem) => Some(problem.code),
            Self::Internal(_) => None,
        }
    }
}

impl From<ProblemCode> for RoomError {
    fn from(code: ProblemCode) -> Self {
        Self::Refused(Problem::new(code))
    }
}

impl From<Problem> for RoomError {
    fn from(problem: Problem) -> Self {
        Self::Refused(problem)
    }
}

impl std::fmt::Display for RoomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(problem) => match &problem.detail {
                Some(detail) => write!(f, "{}: {detail}", problem.code.as_str()),
                None => f.write_str(problem.code.as_str()),
            },
            Self::Internal(message) => write!(f, "internal: {message}"),
        }
    }
}

impl std::error::Error for RoomError {}
