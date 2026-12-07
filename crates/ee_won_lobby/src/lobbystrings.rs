//! The lobby's texts for an outside UI (the iced screens): the `String:` and `CodeString:` entries of the lobby's
//! resource files (`Data/WONLobby Resources/_LobbyResource.cfg`, `_GameResource.cfg`, `_WONStatus.cfg`; the
//! translations are in `src/Empire Earth/Language/WONLobby/<lang>`), by the ids the old GUI's `.cfg` screens and
//! its code use: the resource block and the entry's name (`ServerListCtrl`, `JoinGame`).
//!
//! The files are read once, the first time a text is asked for (UTF-16 with a byte order mark, as the game's
//! data has them, or UTF-8).

use std::collections::HashMap;
use std::sync::OnceLock;

/// The resource files, in the order a name is looked up.
const FILES: [&str; 3] = ["_LobbyResource.cfg", "_GameResource.cfg", "_WONStatus.cfg"];
/// Their folder below the data root.
const FOLDER: &str = "Data/WONLobby Resources";

/// One language's lobby texts: `(resource, name)` to the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyStrings {
    texts: HashMap<(String, String), String>,
}

impl LobbyStrings {
    /// The `String:` and `CodeString:` entries of one resource file's text (an entry seen again keeps its first
    /// text, as a later file's entry does not replace an earlier file's).
    pub fn parse(&mut self, source: &str) {
        let mut resource = String::new();
        for line in source.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("Resource ") {
                resource = rest.split_whitespace().next().unwrap_or("").to_owned();
                continue;
            }
            let Some(entry) = line.strip_prefix("CodeString:").or_else(|| line.strip_prefix("String:")) else {
                continue;
            };
            let entry = entry.trim_start();
            let Some(name_end) = entry.find(char::is_whitespace) else { continue };
            let (name, value) = entry.split_at(name_end);
            let Some(text) = quoted(value.trim_start()) else { continue };
            self.texts.entry((resource.clone(), name.to_owned())).or_insert(text);
        }
    }

    /// The text of `name` in `resource` (None: no such entry).
    pub fn get(&self, resource: &str, name: &str) -> Option<&str> {
        self.texts.get(&(resource.to_owned(), name.to_owned())).map(String::as_str)
    }

    /// The number of texts.
    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

/// The text of a quoted value (`"..."`, `\"` and `\\` escaped); None without one.
fn quoted(value: &str) -> Option<String> {
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
}

/// A resource file's bytes as text: UTF-16 LE or BE with a byte order mark, else UTF-8 (a UTF-8 mark dropped).
pub fn decode(bytes: &[u8]) -> String {
    let units = |be: bool| -> String {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&p| if be { u16::from_be_bytes(p) } else { u16::from_le_bytes(p) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => units(false),
        [0xfe, 0xff, ..] => units(true),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The installed language's lobby texts (read from the data folder once; empty when the files are missing).
pub fn strings() -> &'static LobbyStrings {
    static STRINGS: OnceLock<LobbyStrings> = OnceLock::new();
    STRINGS.get_or_init(|| {
        let mut s = LobbyStrings::default();
        for file in FILES {
            if let Ok(bytes) = std::fs::read(format!("{FOLDER}/{file}")) {
                s.parse(&decode(&bytes));
            }
        }
        s
    })
}

/// The text of `name` in `resource`, from the installed language; the id (`resource.name`) when it has none.
pub fn text(resource: &str, name: &str) -> String {
    strings().get(resource, name).map_or_else(|| format!("{resource}.{name}"), str::to_owned)
}

/// A text with its `<s1>`, `<s2>` ... markers replaced by `args` in order.
pub fn fill(text: &str, args: &[&str]) -> String {
    let mut out = text.to_owned();
    for (i, arg) in args.iter().enumerate() {
        out = out.replace(&format!("<s{}>", i + 1), arg);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN_LOBBY: &str = include_str!("../../../src/Empire Earth/Language/WONLobby/en/_LobbyResource.cfg");
    const EN_GAME: &str = include_str!("../../../src/Empire Earth/Language/WONLobby/en/_GameResource.cfg");
    const DE_LOBBY: &str = include_str!("../../../src/Empire Earth/Language/WONLobby/de/_LobbyResource.cfg");

    #[test]
    fn entries_are_read_by_resource_and_name() {
        let mut s = LobbyStrings::default();
        s.parse(EN_LOBBY);
        s.parse(EN_GAME);
        assert_eq!(s.get("ServerListCtrl", "JoinGame"), Some("Join Game"));
        assert_eq!(s.get("ServerListCtrl", "ListSummary"), Some("Games: <s1> (<s2>)"));
        assert_eq!(s.get("GameStagingCtrl", "NotReady"), Some("Not Ready"));
        assert_eq!(s.get("GameOptionsCtrl", "MapSize3"), Some("Medium"));
        assert_eq!(s.get("ServerListCtrl", "Add"), Some("(Add \""));
        assert_eq!(s.get("ServerListCtrl", "Nothing"), None);
        assert!(s.len() > 300);
    }

    #[test]
    fn a_translation_has_the_same_ids() {
        let mut de = LobbyStrings::default();
        de.parse(DE_LOBBY);
        let mut en = LobbyStrings::default();
        en.parse(EN_LOBBY);
        let join = de.get("ServerListCtrl", "JoinGame").expect("the German Join Game");
        assert_ne!(join, en.get("ServerListCtrl", "JoinGame").unwrap());
    }

    #[test]
    fn utf16_files_decode() {
        let text = "Resource A\n{\n\tCodeString: B \"Ç\"\n}\n";
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let mut s = LobbyStrings::default();
        s.parse(&decode(&bytes));
        assert_eq!(s.get("A", "B"), Some("Ç"));
        assert_eq!(decode(b"\xef\xbb\xbfab"), "ab");
    }

    #[test]
    fn markers_fill_in_order() {
        assert_eq!(fill("Games: <s1> (<s2>)", &["3", "LAN"]), "Games: 3 (LAN)");
        assert_eq!(fill("no markers", &["x"]), "no markers");
    }

    #[test]
    fn a_missing_text_shows_its_id() {
        assert_eq!(text("NoSuchResource", "NoSuchName"), "NoSuchResource.NoSuchName");
    }
}
