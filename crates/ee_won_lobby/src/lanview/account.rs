//! Forward the form values to AccountLogic. The account flow owns validation of the server
//! response, terms, status dialogs and the eventual transition to the Internet lobby.

use crate::lobbyevt::{self, EeWonLobbyEvtField as Field, EeWonLobbyEvtKind as Kind};
use crate::lobbyids::{LobbyEvent_CreateAccount, LobbyEvent_Login};
use crate::logics::{EeWonLogicCall, HeldEvent};

pub enum AccountRequest<'a> {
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
            Self::Login { .. } => (LobbyEvent_Login, Kind::Login),
            Self::Create { .. } => (LobbyEvent_CreateAccount, Kind::CreateAccount),
        }
    }

    fn fill(&self, event: &mut lobbyevt::EeWonLobbyEvt) {
        let (username, password) = match *self {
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

pub fn submit_account(request: AccountRequest<'_>) {
    if !super::on_login_screen()
        || matches!(request, AccountRequest::Create { .. }) != super::internet_on_create_account()
    {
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
