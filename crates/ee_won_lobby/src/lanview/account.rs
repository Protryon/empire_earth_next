//! Forward the form values to AccountLogic. The account flow owns validation of the server
//! response, terms, status dialogs and the eventual transition to the Internet lobby.

use crate::lobbyevt::{self, EeWonLobbyEvtField as Field, EeWonLobbyEvtKind as Kind};
use crate::lobbyids::{
    LobbyEvent_CreateAccount, LobbyEvent_GetLostPassword, LobbyEvent_GetLostUserName, LobbyEvent_Login,
};
use crate::logics::{EeWonLogicCall, HeldEvent};

/// The two assistance panels select different AccountLogic events and text encodings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountHelp {
    Password,
    Username,
}

impl AccountHelp {
    pub fn open(self) {
        if super::on_login_screen() {
            crate::gameprv::ee_won_lobby_show_login_page(match self {
                Self::Password => 2,
                Self::Username => 3,
            });
        }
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
    fn event_type(&self) -> (i32, Kind) {
        match self {
            Self::Help(AccountHelp::Password, _) => (LobbyEvent_GetLostPassword, Kind::GetLostPassword),
            Self::Help(AccountHelp::Username, _) => (LobbyEvent_GetLostUserName, Kind::GetLostUserName),
            Self::Login { .. } => (LobbyEvent_Login, Kind::Login),
            Self::Create { .. } => (LobbyEvent_CreateAccount, Kind::CreateAccount),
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
    let Some(account) = crate::lobbyprv::account() else { return };
    let (ty, kind) = request.event_type();
    let held = HeldEvent::new(crate::ctlgame::new_event(ty, kind, &[]));
    if lobbyevt::with_shell_mut(held.raw(), |event| request.fill(event)).is_some() {
        account.call(EeWonLogicCall::AcctEvent, held.raw(), ty as isize, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let h = lobbyevt::ee_won_lobbyevt_new(request.event_type().1, &[], None);
            lobbyevt::with_handle_mut(h, |e| request.fill(e)).unwrap();
            assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, field), bytes);
            lobbyevt::ee_won_lobbyevt_free(h);
        }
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
        assert_eq!(ty, LobbyEvent_CreateAccount);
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
        assert_eq!(ty, LobbyEvent_Login);
        let h = lobbyevt::ee_won_lobbyevt_new(kind, &[], None);
        lobbyevt::with_handle_mut(h, |e| request.fill(e)).unwrap();
        assert_eq!(lobbyevt::ee_won_lobbyevt_bytes(h, Field::Password), wide("example"));
        assert_eq!(lobbyevt::ee_won_lobbyevt_get(h, Field::Remember), 1);
        lobbyevt::ee_won_lobbyevt_free(h);
    }
}
