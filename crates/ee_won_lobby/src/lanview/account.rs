//! The account forms' values the Internet screens show (the lobby service's controller fills them; WON's
//! AccountLogic is gone): the saved login names, the help panels' checks, the profile and its edits.

/// The login name selector uses the persisted map order and initially highlights the
/// most recently used name. Neither passwords nor internal user records leave persistence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginNames {
    pub names: Vec<String>,
    pub selected: Option<usize>,
}

/// The two assistance panels (the lost password's user name, the lost user name's address).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountHelp {
    Password,
    Username,
}

impl AccountHelp {
    pub fn valid(self, input: &str) -> bool {
        match self {
            Self::Password => input.trim().chars().count() >= 2,
            Self::Username => crate::account_validation::is_valid_email(input.trim().as_bytes()),
        }
    }
}

/// Latest reply from the account server. The revision changes even when two
/// queries return the same values, so either can replace a local draft.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountProfile {
    pub email: String,
    pub newsletter: bool,
    pub revision: u64,
    pub password_error: bool,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ProfileUpdate {
    pub password: String,
    pub email: String,
    pub newsletter: bool,
}

impl std::fmt::Debug for ProfileUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileUpdate").finish_non_exhaustive()
    }
}

impl ProfileUpdate {
    pub fn valid_password(&self) -> bool {
        self.password.is_empty() || (4..=65).contains(&self.password.chars().count())
    }
    pub fn valid_email(&self) -> bool {
        self.email.is_empty()
            || (self.email.chars().count() <= 256 && crate::account_validation::is_valid_email(self.email.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_changes_allow_blank_fields_and_validate_edits() {
        let mut update = ProfileUpdate::default();
        assert!(update.valid_password() && update.valid_email());
        update.password = "123".into();
        update.email = "bad".into();
        assert!(!update.valid_password() && !update.valid_email());
        update.password.push('4');
        update.email = "a@b.c".into();
        assert!(update.valid_password() && update.valid_email());
        assert!(!format!("{update:?}").contains(&update.password));
    }

    #[test]
    fn help_checks_its_input() {
        assert!(!AccountHelp::Password.valid(" a "));
        assert!(AccountHelp::Password.valid("ab"));
        assert!(AccountHelp::Username.valid("a@b.c"));
        assert!(!AccountHelp::Username.valid("nope"));
    }
}
