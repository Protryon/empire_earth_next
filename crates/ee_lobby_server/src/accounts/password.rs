//! Password hashing: argon2id with the crate's default parameters, run off the async runtime (a hash takes tens of
//! milliseconds of CPU).

use std::sync::LazyLock;

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;

use crate::error::{ApiError, ApiResult};

/// A hash no password matches, verified against when a sign-in names no account, so that an unknown name costs
/// about as long as a wrong password.
static DUMMY_HASH: LazyLock<Option<String>> = LazyLock::new(|| {
    Argon2::default().hash_password(b"no account has this password").ok().map(|hash| hash.to_string())
});

/// The PHC string (`$argon2id$v=19$...`) of `password` with a new random salt.
pub async fn hash(password: String) -> ApiResult<String> {
    blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|error| ApiError::Internal(format!("argon2 hash: {error}")))
    })
    .await
}

/// Whether `password` matches the stored `hash`; `None` checks against the dummy hash and is always false.
pub async fn verify(password: String, hash: Option<String>) -> ApiResult<bool> {
    blocking(move || {
        let matched = match hash.as_deref().or(DUMMY_HASH.as_deref()) {
            Some(stored) => Argon2::default().verify_password(password.as_bytes(), stored).is_ok(),
            None => false,
        };
        Ok(matched && hash.is_some())
    })
    .await
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> ApiResult<T> + Send + 'static) -> ApiResult<T> {
    tokio::task::spawn_blocking(work).await.map_err(|error| ApiError::Internal(format!("password task: {error}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_verify() {
        let stored = hash("correct horse".to_owned()).await.unwrap();
        assert!(stored.starts_with("$argon2id$"));
        assert!(verify("correct horse".to_owned(), Some(stored.clone())).await.unwrap());
        assert!(!verify("wrong horse".to_owned(), Some(stored)).await.unwrap());
        assert!(!verify("no account has this password".to_owned(), None).await.unwrap());
        // a stored value that is not a PHC string never matches
        assert!(!verify("test".to_owned(), Some("test".to_owned())).await.unwrap());
    }
}
