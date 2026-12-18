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
    /// The port's own text: English and German.
    Port { en: &'static str, de: &'static str },
}

/// The message of `code`.
pub const fn source(code: ProblemCode) -> Source {
    use ProblemCode as P;
    use Source::*;
    match code {
        P::BadCredentials => Lobby("WONStatus", "BadPassword"),
        P::NameTaken => Lobby("WONStatus", "UserExists"),
        P::WeakPassword => PasswordRule,
        P::TermsNotAccepted => Port {
            en: "You must accept the terms of use to create an account.",
            de: "Um ein Konto anzulegen, müssen Sie die Nutzungsbedingungen akzeptieren.",
        },
        P::ClientTooOld => Lobby("WONStatus", "OutOfDate"),
        P::Unauthorized => Lobby("WONStatus", "NotAuthorized"),
        P::Forbidden => Lobby("WONStatus", "NotAllowed"),
        P::NotFound => Port { en: "It is no longer on the server.", de: "Es ist nicht mehr auf dem Server." },
        P::WrongPassword => Lobby("LobbyGameStatus", "InvalidPassword"),
        P::Banned => Lobby("WONStatus", "ClientBanned"),
        P::GameFull => Lobby("LobbyGameStatus", "GameFull"),
        P::GameStarted => Lobby("LobbyGameStatus", "GameInProgress"),
        P::IdentityMismatch => Lobby("EELobbyGameStatus", "InvalidVersion"),
        P::NotReady => Port { en: "Not every player is ready.", de: "Nicht alle Spieler sind bereit." },
        P::FilesMissing => Port {
            en: "A player does not have the game's files yet.",
            de: "Einem Spieler fehlen noch die Dateien des Spiels.",
        },
        P::TooLarge => {
            Port { en: "The file is too large for the server.", de: "Die Datei ist zu groß für den Server." }
        }
        P::EmailTaken => Port {
            en: "That email address is already used by another account.",
            de: "Diese E-Mail-Adresse wird bereits von einem anderen Konto verwendet.",
        },
        P::BadToken => Port {
            en: "This link is invalid or has expired. Please request a new one.",
            de: "Dieser Link ist ungültig oder abgelaufen. Bitte fordern Sie einen neuen an.",
        },
        P::MailUnavailable => Port {
            en: "This server cannot send email. Please contact its administrator.",
            de: "Dieser Server kann keine E-Mails senden. Bitte wenden Sie sich an den Administrator.",
        },
        P::RateLimited => Port {
            en: "Too many requests. Please wait a moment.",
            de: "Zu viele Anfragen. Bitte warten Sie einen Moment.",
        },
        P::Invalid => {
            Port { en: "The server did not accept the request.", de: "Der Server hat die Anfrage nicht angenommen." }
        }
        P::NotInSavedGame => Lobby("EELobbyGameStatus", "NotInSavedGame"),
    }
}

/// The message of `code` in `language` (a lobby translation folder's name: `en`, `de`, ...), the lobby strings read
/// through `lookup` (resource, name). A missing lobby string falls back to the code's English title.
pub fn text(code: ProblemCode, language: &str, lookup: impl Fn(&str, &str) -> Option<String>) -> String {
    match source(code) {
        Source::Lobby(resource, name) => lookup(resource, name).unwrap_or_else(|| code.title().to_owned()),
        Source::PasswordRule => minimum_length(language, limits::PASSWORD_MIN),
        Source::Port { en, de } => if language == "de" { de } else { en }.to_owned(),
    }
}

/// The old translations use different limits, sometimes spelled out in words.
fn minimum_length(language: &str, n: usize) -> String {
    match language {
        "de" => format!("(Muss mindestens {n} Zeichen lang sein.)"),
        "es" => format!("(Debe tener al menos {n} caracteres)"),
        "fr" => format!("(Au moins {n} caractères)"),
        "it" => format!("(Almeno {n} caratteri)"),
        "ko" => format!("(최소 {n}자)"),
        "pl" => format!("(Minimum {n} zn.)"),
        "pt-BR" => format!("(Mínimo de {n} caracteres)"),
        "ru" => format!("(Минимальная длина — {n})"),
        "zh-TW" => format!("(至少 {n} 個字元)"),
        "zh-CN" => format!("(至少 {n} 个字符)"),
        _ => format!("(Must be at least {n} characters long)"),
    }
}

/// The service login has no WON help button. Use the actual navigation label
/// from the installed resources and the same limits as the account validator.
pub(super) fn service_hints(language: &str, texts: &mut super::super::lobby_internet::Texts) {
    let button = &texts.other_multiplayer;
    texts.getting_started_desc = match language {
        "de" => format!("Wählen Sie „{button}“ für LAN-Spiele oder eine Direktverbindung."),
        "es" => format!("Para jugar en LAN o conectarte directamente, elige «{button}»."),
        "fr" => format!("Pour jouer en réseau local ou en connexion directe, choisissez « {button} »."),
        "it" => format!("Per giocare in LAN o connetterti direttamente, scegli «{button}»."),
        "ko" => format!("LAN 게임이나 직접 연결을 하려면 ‘{button}’ 버튼을 누르세요."),
        "pl" => format!("Aby grać w sieci LAN lub połączyć się bezpośrednio, wybierz „{button}”."),
        "pt-BR" => format!("Para jogar em LAN ou conectar-se diretamente, selecione “{button}”."),
        "ru" => format!("Для игры по локальной сети или прямого подключения выберите «{button}»."),
        "zh-TW" => format!("若要在區域網路上遊玩或直接連線，請選擇「{button}」。"),
        "zh-CN" => format!("若要在局域网中游戏或直接连接，请选择“{button}”。"),
        _ => format!("To play on a LAN or connect directly, choose '{button}'."),
    };
    texts.username_desc = minimum_length(language, limits::ACCOUNT_NAME_MIN);
    texts.password_desc = minimum_length(language, limits::PASSWORD_MIN);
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
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/Empire Earth/Language/WONLobby/");
        let mut s = LobbyStrings::default();
        for file in ["_LobbyResource.cfg", "_GameResource.cfg", "_WONStatus.cfg"] {
            let bytes = std::fs::read(format!("{root}{language}/{file}")).expect("the lobby's translation");
            s.parse(&crate::lobby::strings::decode(&bytes));
        }
        s
    }

    #[test]
    fn service_hints_follow_the_installed_button_and_limits_in_each_translation() {
        for language in ["de", "en", "es", "fr", "it", "ko", "pl", "pt-BR", "ru", "zh-TW"] {
            let s = strings(language);
            let mut t = super::super::super::lobby_internet::Texts::read(|r, n| s.get(r, n).map(str::to_owned));
            service_hints(language, &mut t);
            let button = s.get("LoginStatusCtrl", "OtherMultiplayer").unwrap();
            assert!(!button.is_empty() && t.getting_started_desc.contains(button), "{language}");
            assert!(t.username_desc.contains(&limits::ACCOUNT_NAME_MIN.to_string()));
            assert_eq!(t.password_desc, text(ProblemCode::WeakPassword, language, |_, _| None));
            assert!(t.password_desc.contains(&limits::PASSWORD_MIN.to_string()));
        }
    }

    #[test]
    fn every_code_has_a_translated_message_in_english_and_german() {
        for language in ["en", "de"] {
            let s = strings(language);
            for code in ProblemCode::ALL {
                if let Source::Lobby(resource, name) = source(code) {
                    assert!(s.get(resource, name).is_some(), "{language}: {code:?} -> {resource}.{name}");
                }
                let message = text(code, language, |r, n| s.get(r, n).map(str::to_owned));
                assert!(!message.is_empty() && !message.contains('<'), "{language}: {code:?}: {message}");
            }
        }
    }

    #[test]
    fn the_messages_are_the_lobbys_own_where_one_fits() {
        let s = strings("en");
        let en = |code| text(code, "en", |r, n| s.get(r, n).map(str::to_owned));
        assert_eq!(en(ProblemCode::BadCredentials), "The password is incorrect.");
        assert_eq!(en(ProblemCode::NameTaken), "That login name already exists.");
        assert_eq!(en(ProblemCode::GameFull), "The game is full.");
        assert_eq!(en(ProblemCode::GameStarted), "The game is already in progress.");
        assert_eq!(en(ProblemCode::WrongPassword), "The password is invalid.");
        assert_eq!(en(ProblemCode::IdentityMismatch), "Your game version does not match the host's version.");
        assert_eq!(en(ProblemCode::WeakPassword), "(Must be at least 8 characters long)");
        assert_eq!(en(ProblemCode::RateLimited), "Too many requests. Please wait a moment.");
        let de = strings("de");
        let de = |code| text(code, "de", |r, n| de.get(r, n).map(str::to_owned));
        assert_eq!(de(ProblemCode::GameFull), "Das Spiel ist komplett.");
        assert_eq!(de(ProblemCode::WeakPassword), "(Muss mindestens 8 Zeichen lang sein.)");
        assert_eq!(de(ProblemCode::NotReady), "Nicht alle Spieler sind bereit.");
    }

    #[test]
    fn missing_strings_fall_back_to_the_codes_title() {
        for code in ProblemCode::ALL {
            let message = text(code, "fr", |_, _| None);
            assert!(!message.is_empty(), "{code:?}");
        }
        assert_eq!(text(ProblemCode::Banned, "en", |_, _| None), "Banned");
        assert_eq!(title(|_, _| None), "Error.");
    }
}
