//! Forward the form values to AccountLogic. The account flow owns validation of the server
//! response, terms, status dialogs and the eventual transition to the Internet lobby.

use crate::lobbyevt::{self, EeWonLobbyEvtField as Field, EeWonLobbyEvtKind as Kind, HeldEvent};
use crate::logics::EeWonLogicCall;
use crate::logics::{
    LOBBY_EVENT_CREATE_ACCOUNT, LOBBY_EVENT_LOGIN, LOBBY_EVENT_LOST_PASSWORD, LOBBY_EVENT_LOST_USER_NAME,
};

/// The login name selector uses the persisted map order and initially highlights the
/// most recently used name. Neither passwords nor internal user records leave persistence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginNames {
    pub names: Vec<String>,
    pub selected: Option<usize>,
}

pub fn login_names() -> LoginNames {
    if super::on_login_screen() {
        crate::persistobj::login_names()
    } else {
        LoginNames::default()
    }
}

/// The two assistance panels select different AccountLogic events and text encodings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountHelp {
    Password,
    Username,
}

#[derive(Clone, Copy)]
pub(super) enum AccountPanel {
    Create = 1,
    Password,
    Username,
}

pub(super) fn show_panel(panel: AccountPanel) {
    if super::on_login_screen() {
        if let Some(account) = crate::lobbyprv::account() {
            account.call(EeWonLogicCall::AcctControl, panel as isize, 0, 0);
        }
    }
}

impl AccountHelp {
    pub fn open(self) {
        show_panel(match self {
            Self::Password => AccountPanel::Password,
            Self::Username => AccountPanel::Username,
        });
    }

    pub fn valid(self, input: &str) -> bool {
        match self {
            Self::Password => input.trim().chars().count() >= 2,
            Self::Username => crate::account_validation::is_valid_email(input.trim().as_bytes()),
        }
    }
}

pub enum AccountRequest<'a> {
    Help(AccountHelp, &'a str),
    Login { username: &'a str, password: &'a str, remember: bool },
    Create { username: &'a str, password: &'a str, email: &'a str, month: u8, day: u8, year: u16, newsletter: bool },
}

fn wide(value: &str) -> Vec<u8> {
    if ee_won_core::guistring::WCHAR == 2 {
        value.encode_utf16().flat_map(u16::to_ne_bytes).collect()
    } else {
        value.chars().flat_map(|c| (c as u32).to_ne_bytes()).collect()
    }
}

impl AccountRequest<'_> {
    fn event_type(&self) -> (isize, Kind) {
        match self {
            Self::Help(AccountHelp::Password, _) => (LOBBY_EVENT_LOST_PASSWORD, Kind::GetLostPassword),
            Self::Help(AccountHelp::Username, _) => (LOBBY_EVENT_LOST_USER_NAME, Kind::GetLostUserName),
            Self::Login { .. } => (LOBBY_EVENT_LOGIN, Kind::Login),
            Self::Create { .. } => (LOBBY_EVENT_CREATE_ACCOUNT, Kind::CreateAccount),
        }
    }

    fn fill(&self, event: &mut lobbyevt::EeWonLobbyEvt) {
        let (username, password) = match *self {
            Self::Help(AccountHelp::Password, name) => {
                event.set_bytes(Field::UserName, &wide(name.trim()));
                return;
            }
            Self::Help(AccountHelp::Username, mail) => {
                event.set_bytes(
                    Field::Email,
                    &ee_won_core::text::WonText::from_utf16(&mail.trim().encode_utf16().collect::<Vec<_>>()).narrow(),
                );
                return;
            }
            Self::Login { username, password, remember } => {
                event.set(Field::Remember, remember.into());
                (username, password)
            }
            Self::Create { username, password, email, month, day, year, newsletter } => {
                event.set_bytes(
                    Field::Email,
                    &ee_won_core::text::WonText::from_utf16(&email.encode_utf16().collect::<Vec<_>>()).narrow(),
                );
                event.set(Field::Month, month.into());
                event.set(Field::Day, day.into());
                event.set(Field::Year, year as isize);
                event.set(Field::Newsletter, newsletter.into());
                (username, password)
            }
        };
        event.set_bytes(Field::UserName, &wide(username));
        event.set_bytes(Field::Password, &wide(password));
    }
}

impl AccountRequest<'_> {
    fn allowed(&self, page: crate::gameprv::LoginPage) -> bool {
        use crate::gameprv::LoginPage::*;
        match *self {
            Self::Login { .. } => true,
            Self::Create { .. } => page == CreateAccount,
            Self::Help(kind, input) => {
                kind.valid(input)
                    && matches!(
                        (kind, page),
                        (AccountHelp::Password, LostPassword) | (AccountHelp::Username, LostUsername)
                    )
            }
        }
    }
}

pub fn submit_account(request: AccountRequest<'_>) {
    if !super::on_login_screen() || !request.allowed(crate::gameprv::login_page()) {
        return;
    }
    if matches!(request, AccountRequest::Login { .. }) && !crate::gameprv::login_enabled() {
        return;
    }
    let Some(account) = crate::lobbyprv::account() else { return };
    let (ty, kind) = request.event_type();
    let held = HeldEvent::create(kind, &[]);
    if lobbyevt::with_shell_mut(held.raw(), |event| request.fill(event)).is_some() {
        account.call(EeWonLogicCall::AcctEvent, held.raw(), ty, 0);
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

pub fn account_profile() -> AccountProfile {
    crate::gameprv::account_profile()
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

/// The original form allows a query regardless of any unfinished edits.
pub fn request_profile(current: &str, update: Option<&ProfileUpdate>) {
    if !super::on_internet_screen() || !crate::gameprv::allow_profile_request(current) {
        return;
    }
    let Some(account) = crate::lobbyprv::account() else { return };
    let Some(update) = update else {
        account.call(EeWonLogicCall::AcctEvent, 0, 100040, 0);
        return;
    };
    if !update.valid_password() || !update.valid_email() {
        return;
    }
    let text = |value: &str| {
        crate::lobbytext::GuiText::new(&ee_won_core::text::WonText::from_utf16(
            &value.encode_utf16().collect::<Vec<_>>(),
        ))
    };
    let email = text(&update.email);
    let password = text(&update.password);
    let ty = crate::logics::LOBBY_EVENT_UPDATE_ACCOUNT;
    let held = HeldEvent::create(Kind::UpdateAccount, &[email.data(), password.data(), update.newsletter.into()]);
    account.call(EeWonLogicCall::AcctEvent, held.raw(), ty, 0);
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
    fn help_uses_the_current_panel_and_its_event_encoding() {
        use crate::gameprv::LoginPage::*;
        for (kind, input, page, field, bytes) in [
            (AccountHelp::Password, "Māra", LostPassword, Field::UserName, wide("Māra")),
            (AccountHelp::Username, "a@example.org", LostUsername, Field::Email, b"a@example.org".to_vec()),
        ] {
            let request = AccountRequest::Help(kind, input);
            assert!(request.allowed(page));
            assert!(!request.allowed(Announcements));
            assert!(!AccountRequest::Help(kind, " ").allowed(page));
            let (event_id, event) = request.event_type();
            assert_eq!(event_id, if kind == AccountHelp::Password { 100018 } else { 100019 });
            let h = lobbyevt::ee_won_lobbyevt_new(event, &[], None);
            lobbyevt::with_handle_mut(h, |e| request.fill(e)).unwrap();
            assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, field), bytes);
            lobbyevt::ee_won_lobbyevt_free(h);
        }
    }

    #[test]
    fn a_pending_request_outlives_submission_and_expires_with_its_last_waiter() {
        let held = HeldEvent::create(Kind::Login, &[]);
        let id = held.raw();
        let request = AccountRequest::Login { username: "Player", password: "example", remember: true };
        lobbyevt::with_shell_mut(id, |e| request.fill(e)).unwrap();
        let terms = HeldEvent::retain(id).expect("terms dialog");
        drop(held);
        let status = HeldEvent::retain(id).expect("status dialog");
        drop(terms);
        assert_eq!(lobbyevt::shell_bytes(status.raw(), Field::UserName), wide("Player"));
        drop(status);
        assert!(HeldEvent::retain(id).is_none());
        assert!(lobbyevt::of(id).is_none());
    }

    #[test]
    fn account_fields_are_owned_until_the_logic_finishes() {
        let request = AccountRequest::Create {
            username: "Māra",
            password: "example",
            email: "a@example.org",
            month: 9,
            day: 23,
            year: 1985,
            newsletter: true,
        };
        let (ty, kind) = request.event_type();
        let h = lobbyevt::ee_won_lobbyevt_new(kind, &[], None);
        assert_eq!(ty, 100010);
        lobbyevt::with_handle_mut(h, |e| request.fill(e)).unwrap();
        assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, Field::UserName), wide("Māra"));
        assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, Field::Email), b"a@example.org");
        for (field, value) in [(Field::Month, 9), (Field::Day, 23), (Field::Year, 1985), (Field::Newsletter, 1)] {
            assert_eq!(lobbyevt::ee_won_lobbyevt_get(h, field), value);
        }
        lobbyevt::ee_won_lobbyevt_free(h);
    }

    #[test]
    fn login_values_are_wide_and_remember_is_explicit() {
        let request = AccountRequest::Login { username: "Player", password: "example", remember: true };
        let (ty, kind) = request.event_type();
        assert_eq!(ty, 100035);
        let h = lobbyevt::ee_won_lobbyevt_new(kind, &[], None);
        lobbyevt::with_handle_mut(h, |e| request.fill(e)).unwrap();
        assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, Field::Password), wide("example"));
        assert_eq!(lobbyevt::ee_won_lobbyevt_get(h, Field::Remember), 1);
        lobbyevt::ee_won_lobbyevt_free(h);
    }
}
