//! Accounts and sessions: `POST /v1/accounts`, `GET`/`PATCH`/`DELETE /v1/accounts/me`, `POST`/`DELETE /v1/session`,
//! and the mailed tokens: `POST /v1/email-verifications`, `POST /v1/accounts/me/verification-mail`,
//! `POST /v1/password-resets`, `POST /v1/password-resets/confirmations`.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::tagged::tagged_union_schema;
use crate::validate::{check_account_name, check_email, check_password, Validate, ValidationError};
use crate::Id;

/// A new account (the terms of use must be accepted).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccount {
    #[schema(min_length = 3, max_length = 16, pattern = "^[A-Za-z0-9_ .-]+$")]
    pub name: String,
    #[schema(min_length = 8, max_length = 128, write_only)]
    pub password: String,
    /// Required and unique (without regard to case); verified by mail when the server sends mail.
    #[schema(format = Email, max_length = 254)]
    pub email: String,
    /// The `ServerInfo.termsVersion` the player accepted.
    pub accept_terms_version: u32,
}

impl Validate for CreateAccount {
    fn validate(&self) -> Result<(), ValidationError> {
        check_account_name("name", &self.name)?;
        check_password("password", &self.password)?;
        check_email("email", &self.email)
    }
}

/// A change of the password or of the email; either needs the current password. The email can change, not be
/// removed; a new one is unverified until confirmed.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, write_only)]
    pub current_password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, min_length = 8, max_length = 128, write_only)]
    pub new_password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, format = Email, max_length = 254)]
    pub email: Option<String>,
}

impl Validate for UpdateAccount {
    fn validate(&self) -> Result<(), ValidationError> {
        if let Some(password) = &self.new_password {
            check_password("newPassword", password)?;
        }
        self.email.as_deref().map_or(Ok(()), |email| check_email("email", email))
    }
}

/// The signed-in account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: Id,
    pub name: String,
    pub email: String,
    /// Whether the owner confirmed the email (always false on a server that sends no mail, unless an admin set it).
    pub email_verified: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created: OffsetDateTime,
}

/// `DELETE /v1/accounts/me`: the account's current password, to delete it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAccount {
    #[schema(write_only)]
    pub password: String,
}

/// `POST /v1/email-verifications`: the token from a verification mail.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VerifyEmail {
    #[schema(write_only)]
    pub token: String,
}

/// `POST /v1/password-resets`: mail a reset token to the account with this email, if there is one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RequestPasswordReset {
    #[schema(format = Email, max_length = 254)]
    pub email: String,
}

impl Validate for RequestPasswordReset {
    fn validate(&self) -> Result<(), ValidationError> {
        check_email("email", &self.email)
    }
}

/// `POST /v1/password-resets/confirmations`: the token from a reset mail and the new password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResetPassword {
    #[schema(write_only)]
    pub token: String,
    #[schema(min_length = 8, max_length = 128, write_only)]
    pub new_password: String,
}

impl Validate for ResetPassword {
    fn validate(&self) -> Result<(), ValidationError> {
        check_password("newPassword", &self.new_password)
    }
}

/// `POST /v1/session`: sign in with a password, or refresh with a refresh token (tagged by `grant`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "grant", rename_all = "snake_case")]
pub enum SignIn {
    Password(PasswordGrant),
    Refresh(RefreshGrant),
}

tagged_union_schema!(SignIn, "SignIn", "grant", "Sign in with a password, or refresh with a refresh token.", {
    "password" => PasswordGrant,
    "refresh" => RefreshGrant,
});

impl SignIn {
    /// The client's version (the server refuses one older than `ServerInfo.minClientVersion`).
    pub fn client_version(&self) -> &str {
        match self {
            Self::Password(grant) => &grant.client_version,
            Self::Refresh(grant) => &grant.client_version,
        }
    }
}

/// Sign in with the account's name and password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordGrant {
    pub name: String,
    #[schema(write_only)]
    pub password: String,
    pub client_version: String,
}

/// A new session from a refresh token (it rotates: the old one stops working).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefreshGrant {
    #[schema(write_only)]
    pub refresh_token: String,
    pub client_version: String,
}

/// Optional Internet guest login. An empty name asks the server to choose one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GuestLogin {
    pub name: String,
}

/// The server marks the display name and supplies a temporary identity.
/// No password, refresh token or mail address is required for the session.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuestSession {
    pub access_token: String,
    pub expires_in: u32,
    pub account: Account,
}

/// A signed-in session.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub access_token: String,
    /// Seconds.
    pub expires_in: u32,
    /// Rotates on every refresh.
    pub refresh_token: String,
    pub account: Account,
}

/// Secrets stay out of logs: the request and session types print their secrets as `***`.
macro_rules! redacted_debug {
    ($type:ty, $($field:ident: $secret:expr),+ $(,)?) => {
        impl std::fmt::Debug for $type {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($type))$(.field(stringify!($field), &$secret(&self.$field)))+.finish()
            }
        }
    };
}

fn shown<T: std::fmt::Debug>(value: &T) -> &T {
    value
}

fn secret<T>(_: &T) -> &'static str {
    "***"
}

redacted_debug!(CreateAccount, name: shown, password: secret, email: shown, accept_terms_version: shown);
redacted_debug!(UpdateAccount, current_password: secret, new_password: secret, email: shown);
redacted_debug!(PasswordGrant, name: shown, password: secret, client_version: shown);
redacted_debug!(DeleteAccount, password: secret);
redacted_debug!(VerifyEmail, token: secret);
redacted_debug!(RequestPasswordReset, email: shown);
redacted_debug!(ResetPassword, token: secret, new_password: secret);
redacted_debug!(RefreshGrant, refresh_token: secret, client_version: shown);
redacted_debug!(GuestSession, access_token: secret, expires_in: shown, account: shown);
redacted_debug!(Session, access_token: secret, expires_in: shown, refresh_token: secret, account: shown);

impl std::fmt::Debug for SignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password(grant) => grant.fmt(f),
            Self::Refresh(grant) => grant.fmt(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Violation;
    use serde_json::json;

    fn account() -> CreateAccount {
        CreateAccount {
            name: "Max".to_owned(),
            password: "correct horse".to_owned(),
            email: "max@example.org".to_owned(),
            accept_terms_version: 1,
        }
    }

    #[test]
    fn sign_in_is_tagged_by_grant() {
        let password = json!({"grant": "password", "name": "Max", "password": "pw", "clientVersion": "0.1.0"});
        let request: SignIn = serde_json::from_value(password.clone()).unwrap();
        assert!(matches!(&request, SignIn::Password(grant) if grant.name == "Max"));
        assert_eq!(request.client_version(), "0.1.0");
        assert_eq!(serde_json::to_value(&request).unwrap(), password);

        let refresh = json!({"grant": "refresh", "refreshToken": "r1", "clientVersion": "0.1.0"});
        let request: SignIn = serde_json::from_value(refresh.clone()).unwrap();
        assert!(matches!(&request, SignIn::Refresh(grant) if grant.refresh_token == "r1"));
        assert_eq!(serde_json::to_value(&request).unwrap(), refresh);

        assert!(serde_json::from_value::<SignIn>(json!({"grant": "guest", "clientVersion": "0.1.0"})).is_err());
        assert!(serde_json::from_value::<SignIn>(json!({"name": "Max", "password": "pw"})).is_err());
    }

    #[test]
    fn create_account_validates() {
        assert_eq!(account().validate(), Ok(()));
        let mut bad = account();
        bad.name = "x".to_owned();
        assert_eq!(bad.validate().unwrap_err().field, "name");
        let mut bad = account();
        bad.password = "short".to_owned();
        assert_eq!(bad.validate().unwrap_err().violation, Violation::TooShort { min: 8 });
        let mut bad = account();
        bad.email = "nobody".to_owned();
        assert_eq!(bad.validate().unwrap_err().field, "email");
    }

    #[test]
    fn create_account_json() {
        let json =
            json!({"name": "Max", "password": "correct horse", "email": "max@example.org", "acceptTermsVersion": 1});
        assert_eq!(serde_json::to_value(account()).unwrap(), json);
        assert_eq!(serde_json::from_value::<CreateAccount>(json).unwrap(), account());
        // the email is required
        let missing = json!({"name": "Max", "password": "correct horse", "acceptTermsVersion": 1});
        assert!(serde_json::from_value::<CreateAccount>(missing).is_err());
    }

    #[test]
    fn update_account_changes_but_never_removes_the_email() {
        let change: UpdateAccount = serde_json::from_value(json!({"email": "new@example.org"})).unwrap();
        assert_eq!(change.email.as_deref(), Some("new@example.org"));
        assert_eq!(serde_json::to_value(&change).unwrap(), json!({"email": "new@example.org"}));
        let keep: UpdateAccount =
            serde_json::from_value(json!({"currentPassword": "a", "newPassword": "bbbbbbbb"})).unwrap();
        assert_eq!(keep.email, None);
        assert_eq!(keep.validate(), Ok(()));
        // null removes nothing: it is the same as a missing field
        let null: UpdateAccount = serde_json::from_value(json!({"email": null})).unwrap();
        assert_eq!(null.email, None);
        let bad = UpdateAccount { new_password: Some("b".to_owned()), ..Default::default() };
        assert_eq!(bad.validate().unwrap_err().field, "newPassword");
        let bad = UpdateAccount { email: Some("nobody".to_owned()), ..Default::default() };
        assert_eq!(bad.validate().unwrap_err().field, "email");
    }

    #[test]
    fn accounts_and_sessions_round_trip() {
        let session = json!({"accessToken": "a", "expiresIn": 900, "refreshToken": "r",
            "account": {"id": "user_0001", "name": "Max", "email": "max@example.org", "emailVerified": false,
                        "created": "2026-12-09T10:00:00Z"}});
        let parsed: Session = serde_json::from_value(session.clone()).unwrap();
        assert_eq!((parsed.account.email.as_str(), parsed.account.email_verified), ("max@example.org", false));
        assert_eq!(serde_json::to_value(&parsed).unwrap(), session);
    }

    #[test]
    fn mailed_token_requests() {
        let reset: ResetPassword =
            serde_json::from_value(json!({"token": "r-secret", "newPassword": "battery staple"})).unwrap();
        assert_eq!(reset.validate(), Ok(()));
        let short = ResetPassword { new_password: "short".to_owned(), ..reset.clone() };
        assert_eq!(short.validate().unwrap_err().field, "newPassword");
        let request = RequestPasswordReset { email: "nobody".to_owned() };
        assert_eq!(request.validate().unwrap_err().field, "email");
        let delete = DeleteAccount { password: "d-secret".to_owned() };
        let text = format!("{reset:?} {:?} {delete:?}", VerifyEmail { token: "v-secret".to_owned() });
        assert!(!text.contains("battery") && !text.contains("secret"), "{text}");
    }

    #[test]
    fn secrets_stay_out_of_debug() {
        let text = format!("{:?}", account());
        assert!(text.contains("Max") && !text.contains("correct horse"), "{text}");
        let grant = SignIn::Refresh(RefreshGrant { refresh_token: "r-secret".to_owned(), client_version: "1".into() });
        assert!(!format!("{grant:?}").contains("r-secret"));
    }
}
