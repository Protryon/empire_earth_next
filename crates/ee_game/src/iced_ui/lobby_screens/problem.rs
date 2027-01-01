//! Account guidance and refusal messages for the Internet lobby. Service rules
//! and available actions differ from the original WON screens.

use ee_lobby_api::{validate::limits, ProblemCode};

/// Where a code's message comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A lobby string: its resource and name.
    Lobby(&'static str, &'static str),
    /// The password rule's description, its length the service's.
    PasswordRule,
}

/// The message of `code`.
pub const fn source(code: ProblemCode) -> Source {
    use ProblemCode as P;
    use Source::*;
    match code {
        P::BadCredentials => Lobby("WONStatus", "BadPassword"),
        P::NameTaken => Lobby("WONStatus", "UserExists"),
        P::WeakPassword => PasswordRule,
        P::TermsNotAccepted => Lobby("Service", "TermsNotAccepted"),
        P::ClientTooOld => Lobby("WONStatus", "OutOfDate"),
        P::Unauthorized => Lobby("WONStatus", "NotAuthorized"),
        P::Forbidden => Lobby("WONStatus", "NotAllowed"),
        P::NotFound => Lobby("Service", "NotFound"),
        P::WrongPassword => Lobby("LobbyGameStatus", "InvalidPassword"),
        P::Banned => Lobby("WONStatus", "ClientBanned"),
        P::GameFull => Lobby("LobbyGameStatus", "GameFull"),
        P::GameStarted => Lobby("LobbyGameStatus", "GameInProgress"),
        P::IdentityMismatch => Lobby("EELobbyGameStatus", "InvalidVersion"),
        P::ModsMismatch => Lobby("EELobbyGameStatus", "ModsMismatch"),
        P::NotReady => Lobby("Service", "NotReady"),
        P::FilesMissing => Lobby("Service", "FilesMissing"),
        P::TooLarge => Lobby("Service", "TooLarge"),
        P::EmailTaken => Lobby("Service", "EmailTaken"),
        P::BadToken => Lobby("Service", "BadToken"),
        P::MailUnavailable => Lobby("Service", "MailUnavailable"),
        P::RateLimited => Lobby("Service", "RateLimited"),
        P::Invalid => Lobby("Service", "Invalid"),
        P::NotInSavedGame => Lobby("EELobbyGameStatus", "NotInSavedGame"),
    }
}

/// A missing lobby string falls back to the code's English title.
pub fn text(code: ProblemCode, lookup: impl Fn(&str, &str) -> Option<String>) -> String {
    match source(code) {
        Source::Lobby(resource, name) => lookup(resource, name),
        Source::PasswordRule => {
            lookup("Service", "MinimumLength").map(|rule| rule.replace("<s1>", &limits::PASSWORD_MIN.to_string()))
        }
    }
    .unwrap_or_else(|| code.title().to_owned())
}

/// Use the installed button label and the same limits as the account validator.
pub(super) fn service_hints(
    lookup: impl Fn(&str, &str) -> Option<String>,
    texts: &mut super::super::lobby_internet::Texts,
) {
    if let Some(hint) = lookup("Service", "GettingStarted") {
        texts.getting_started_desc = hint.replace("<s1>", &texts.other_multiplayer);
    }
    if let Some(rule) = lookup("Service", "MinimumLength") {
        texts.username_desc = rule.replace("<s1>", &limits::ACCOUNT_NAME_MIN.to_string());
        texts.password_desc = rule.replace("<s1>", &limits::PASSWORD_MIN.to_string());
    }
}

/// The title of the message box a refusal shows in (`RoutingLogic.Error`, "Error.").
pub fn title(lookup: impl Fn(&str, &str) -> Option<String>) -> String {
    lookup("RoutingLogic", "Error").unwrap_or_else(|| "Error.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::strings::LobbyStrings;

    /// The checked-in translation's lobby strings.
    fn strings(language: &str) -> LobbyStrings {
        crate::lobby::strings::load_lobby(ee_base::util::strings::language_root(), language)
    }

    #[test]
    fn service_hints_follow_the_installed_button_and_limits_in_each_translation() {
        for language in ["cs", "de", "en", "es", "fr", "it", "ko", "pl", "pt-BR", "ru", "zh-CN", "zh-TW"] {
            let s = strings(language);
            let mut t = super::super::super::lobby_internet::Texts::read(|r, n| s.get(r, n).map(str::to_owned));
            service_hints(|r, n| s.get(r, n).map(str::to_owned), &mut t);
            let button = s.get("LoginStatusCtrl", "OtherMultiplayer").unwrap();
            assert!(!button.is_empty() && t.getting_started_desc.contains(button), "{language}");
            assert!(t.username_desc.contains(&limits::ACCOUNT_NAME_MIN.to_string()));
            assert_eq!(t.password_desc, text(ProblemCode::WeakPassword, |r, n| s.get(r, n).map(str::to_owned)));
            assert!(t.password_desc.contains(&limits::PASSWORD_MIN.to_string()));
        }
    }

    #[test]
    fn every_code_has_a_translated_message() {
        for pack in ee_base::util::strings::languages() {
            let language = &pack.tag;
            let s = strings(language);
            for code in ProblemCode::ALL {
                if let Source::Lobby(resource, name) = source(code) {
                    assert!(s.get(resource, name).is_some(), "{language}: {code:?} -> {resource}.{name}");
                }
                let message = text(code, |r, n| s.get(r, n).map(str::to_owned));
                assert!(!message.is_empty() && !message.contains('<'), "{language}: {code:?}: {message}");
            }
        }
    }

    #[test]
    fn the_messages_are_the_lobbys_own_where_one_fits() {
        let s = strings("en");
        let en = |code| text(code, |r, n| s.get(r, n).map(str::to_owned));
        assert_eq!(en(ProblemCode::BadCredentials), "The password is incorrect.");
        assert_eq!(en(ProblemCode::NameTaken), "That login name already exists.");
        assert_eq!(en(ProblemCode::GameFull), "The game is full.");
        assert_eq!(en(ProblemCode::GameStarted), "The game is already in progress.");
        assert_eq!(en(ProblemCode::WrongPassword), "The password is invalid.");
        assert_eq!(en(ProblemCode::IdentityMismatch), "Your game version does not match the host's version.");
        assert!(en(ProblemCode::ModsMismatch).starts_with("Your mods do not match the host's."));
        assert_eq!(en(ProblemCode::WeakPassword), "(Must be at least 8 characters long)");
        assert_eq!(en(ProblemCode::RateLimited), "Too many requests. Please wait a moment.");
        let de = strings("de");
        let de = |code| text(code, |r, n| de.get(r, n).map(str::to_owned));
        assert_eq!(de(ProblemCode::GameFull), "Das Spiel ist komplett.");
        assert_eq!(de(ProblemCode::WeakPassword), "(Muss mindestens 8 Zeichen lang sein.)");
        assert_eq!(de(ProblemCode::NotReady), "Nicht alle Spieler sind bereit.");
    }

    #[test]
    fn missing_strings_fall_back_to_the_codes_title() {
        for code in ProblemCode::ALL {
            let message = text(code, |_, _| None);
            assert!(!message.is_empty(), "{code:?}");
        }
        assert_eq!(text(ProblemCode::Banned, |_, _| None), "Banned");
        assert_eq!(title(|_, _| None), "Error.");
    }
}
