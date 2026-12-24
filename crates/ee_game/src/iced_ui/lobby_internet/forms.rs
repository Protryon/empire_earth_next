//! The login form, the forms of a new account and a new room, and what each must hold before it is sent.

use super::*;

/// Why a form cannot be sent (its text: [`Texts::error`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormError {
    /// a room without a name
    NameRequired,
    /// a password-protected room without a password
    PasswordRequired,
    UsernameLength,
    UsernameCharacters,
    PasswordLength,
    PasswordMismatch,
    Email,
    Birthdate,
}

/// Form state for Account Login.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginForm {
    pub username: String,
    pub password: String,
    pub remember_password: bool,
    pub error: Option<FormError>,
}

impl LoginForm {
    /// The form for a session: the remembered user's name.
    pub(super) fn for_session(snapshot: &LobbyInternetSnapshot) -> Self {
        Self { username: snapshot.username.clone(), ..Default::default() }
    }
}

/// Form state for Account Creation (`CreateAccountCtrl.cfg`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateAccountForm {
    pub username: String,
    pub password: String,
    pub confirm_password: String,
    pub email: String,
    pub birth_month: String,
    pub birth_day: String,
    pub birth_year: String,
    pub newsletter: bool,
    pub tou_accepted: bool,
    pub error: Option<FormError>,
    /// the rules the form is checked by (the snapshot's)
    pub rules: AccountRules,
}

/// Which service's account rules the create account form checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountRules {
    /// WON's: 2 to 24 of `A-Z a-z 0-9 _ -`, a password of 4 to 32, a birth date and the newsletter.
    #[default]
    Won,
    /// The lobby service's (`ee_lobby_api::validate`): 3 to 16 of `A-Z a-z 0-9 _ . - space`, a password of 8 to
    /// 128, an email (required); no birth date, no newsletter.
    Lobby,
}

/// Form state for Create Room modal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateRoomForm {
    pub name: String,
    pub password_protected: bool,
    pub password: String,
    pub error: Option<FormError>,
}

/// Creating a room requires a non-empty room name, and a non-empty password when password protection is enabled.
pub fn check_name_and_password(name: &str, password_required: bool, password: &str) -> Result<(), FormError> {
    if name.trim().is_empty() {
        return Err(FormError::NameRequired);
    }
    if password_required && password.trim().is_empty() {
        return Err(FormError::PasswordRequired);
    }
    Ok(())
}

/// The shortest user name and password (`CreateAccountCtrl.UsernameDesc`, `.PasswordDesc`).
const MIN_USERNAME: usize = 2;

const MIN_PASSWORD: usize = 4;

/// Validates Login credentials.
pub fn validate_login(username: &str, password: &str) -> Result<(), FormError> {
    let user = username.trim();
    if user.chars().count() < MIN_USERNAME {
        return Err(FormError::UsernameLength);
    }
    if user.chars().any(char::is_whitespace) {
        return Err(FormError::UsernameCharacters);
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(FormError::PasswordLength);
    }
    Ok(())
}

impl CreateAccountForm {
    pub(super) fn username_error(&self) -> Option<FormError> {
        let user = self.username.trim();
        if self.rules == AccountRules::Lobby {
            use ee_lobby_api::validate::{check_account_name, Violation};
            return match check_account_name("name", user) {
                Ok(()) => None,
                Err(e) if matches!(e.violation, Violation::Pattern(_)) => Some(FormError::UsernameCharacters),
                Err(_) => Some(FormError::UsernameLength),
            };
        }
        if user.chars().count() < MIN_USERNAME || user.len() > 24 {
            Some(FormError::UsernameLength)
        } else if !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            Some(FormError::UsernameCharacters)
        } else {
            None
        }
    }

    pub(super) fn valid_password_length(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return ee_lobby_api::validate::check_password("password", &self.password).is_ok();
        }
        self.password.chars().count() >= MIN_PASSWORD && self.password.len() <= 32
    }

    pub(super) fn valid_email(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return ee_lobby_api::validate::check_email("email", self.email.trim()).is_ok();
        }
        self.email.trim().split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        })
    }

    fn valid_birth_date(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return true;
        }
        crate::lobby::types::is_valid_birth_date(
            self.birth_month.parse().unwrap_or_default(),
            self.birth_day.parse().unwrap_or_default(),
            self.birth_year.parse().unwrap_or_default(),
        )
    }

    pub(super) fn displayed_error(&self) -> Option<FormError> {
        // An incomplete date has MM/DD/YYYY prompts. Once all three parts have
        // been entered, explain a disabled Create button without requiring a submit.
        let date_entered = !self.birth_month.is_empty() && !self.birth_day.is_empty() && self.birth_year.len() == 4;
        self.error.or_else(|| (date_entered && !self.valid_birth_date()).then_some(FormError::Birthdate))
    }
}

/// Validate the editable fields. AccountLogic asks for terms after submission and resumes on acceptance.
pub fn validate_create_account(form: &CreateAccountForm) -> Result<(), FormError> {
    if let Some(err) = form.username_error() {
        return Err(err);
    }
    if !form.valid_password_length() {
        return Err(FormError::PasswordLength);
    }
    if form.password != form.confirm_password {
        return Err(FormError::PasswordMismatch);
    }
    if !form.valid_email() {
        return Err(FormError::Email);
    }
    if !form.valid_birth_date() {
        return Err(FormError::Birthdate);
    }
    Ok(())
}
