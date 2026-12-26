//! Lobby text by resource and name. The installed catalog overlays English at first use.

#[cfg(not(target_os = "unknown"))]
use ee_base::util::strings as language;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One language's lobby texts: `(resource, name)` to the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyStrings {
    texts: HashMap<(String, String), String>,
}

impl LobbyStrings {
    /// The text of `name` in `resource` (None: no such entry).
    pub fn get(&self, resource: &str, name: &str) -> Option<&str> {
        self.texts.get(&(resource.to_owned(), name.to_owned())).map(String::as_str)
    }

    /// The epochs' names in their order, for `Epoch1`.. (the random choice stays after them).
    fn set_epochs(&mut self, names: &[String]) {
        const EPOCHS: std::ops::RangeInclusive<usize> = 1..=OWN_EPOCHS + 1;
        let key = |n: usize| ("GameOptionsCtrl".to_owned(), format!("Epoch{n}"));
        let own = EPOCHS.map(|n| self.texts.remove(&key(n))).last().flatten();
        let all = names.iter().cloned().chain(own).enumerate();
        self.texts.extend(all.map(|(at, name)| (key(at + 1), name)));
    }

    /// The map sizes' names in their order, for `MapSize1`..
    fn set_map_sizes(&mut self, names: &[String]) {
        let key = |n: usize| ("GameOptionsCtrl".to_owned(), format!("MapSize{n}"));
        self.texts.retain(|k, _| !(1..=OWN_MAP_SIZES).any(|n| *k == key(n)));
        self.texts.extend(names.iter().cloned().zip(1..).map(|(name, n)| (key(n), name)));
    }

    /// The number of texts.
    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

/// The epochs lobby.csv names, before the random choice.
const OWN_EPOCHS: usize = 15;

/// The map sizes lobby.csv names.
const OWN_MAP_SIZES: usize = 6;

/// The names of the map sizes when mods changed the game options.
static MOD_MAP_SIZES: OnceLock<Vec<String>> = OnceLock::new();

/// Names the map sizes of the loaded rules, when mods changed these: before the first text is asked for.
pub fn set_map_sizes(names: Vec<String>) {
    let _ = MOD_MAP_SIZES.set(names);
}

/// The number of map sizes with a name.
pub fn map_sizes() -> usize {
    MOD_MAP_SIZES.get().map_or(OWN_MAP_SIZES, Vec::len)
}

/// The names of the epochs when mods changed them.
static MOD_EPOCHS: OnceLock<Vec<String>> = OnceLock::new();

/// Names the epochs of the loaded tables, when mods changed them: before the first text is asked for.
pub fn set_epochs(names: Vec<String>) {
    let _ = MOD_EPOCHS.set(names);
}

fn read_lobby(source: impl std::io::Read) -> Result<LobbyStrings, String> {
    let mut reader = csv::Reader::from_reader(source);
    if reader.headers().map_err(|e| e.to_string())?.iter().ne(["resource", "key", "text"]) {
        return Err("expected resource,key,text".into());
    }
    let mut entries = LobbyStrings::default();
    for row in reader.deserialize::<(String, String, String)>() {
        let (resource, key, text) = row.map_err(|e| e.to_string())?;
        if resource.is_empty()
            || key.is_empty()
            || text.contains('\0')
            || entries.texts.insert((resource, key), text).is_some()
        {
            return Err("invalid or duplicate lobby entry".into());
        }
    }
    Ok(entries)
}

#[cfg(not(target_os = "unknown"))]
pub(crate) fn load_lobby(root: &std::path::Path, tag: &str) -> LobbyStrings {
    let mut s = LobbyStrings::default();
    for name in std::iter::once("en").chain((tag != "en").then_some(tag)) {
        let file = root.join(name).join("lobby.csv");
        if name != "en" && !file.exists() {
            continue;
        }
        match std::fs::File::open(&file).map_err(|e| e.to_string()).and_then(read_lobby) {
            Ok(rows) => s.texts.extend(rows.texts),
            Err(e) => eprintln!("{}: {e}", file.display()),
        }
    }
    s
}

#[cfg(target_os = "unknown")]
static TRANSLATION: OnceLock<LobbyStrings> = OnceLock::new();

/// The browser host delivers the active translation with the other menu assets.
#[cfg(target_os = "unknown")]
pub fn install_translation(table: &[u8]) -> Result<(), String> {
    TRANSLATION.set(read_lobby(table)?).map_err(|_| "Lobby language already loaded".to_owned())
}

pub fn strings() -> &'static LobbyStrings {
    static STRINGS: OnceLock<LobbyStrings> = OnceLock::new();
    STRINGS.get_or_init(|| {
        #[cfg(not(target_os = "unknown"))]
        let mut strings = load_lobby(language::language_root(), language::active_tag());
        #[cfg(target_os = "unknown")]
        let mut strings =
            read_lobby(&include_bytes!("../../../../data/lang/en/lobby.csv")[..]).expect("English lobby strings");
        #[cfg(target_os = "unknown")]
        if let Some(extra) = TRANSLATION.get() {
            strings.texts.extend(extra.texts.clone());
        }
        if let Some(names) = MOD_EPOCHS.get() {
            strings.set_epochs(names);
        }
        if let Some(names) = MOD_MAP_SIZES.get() {
            strings.set_map_sizes(names);
        }
        strings
    })
}

/// The text of `name` in `resource`, from the installed language; the id (`resource.name`) when it has none.
pub fn text(resource: &str, name: &str) -> String {
    strings().get(resource, name).map_or_else(|| format!("{resource}.{name}"), str::to_owned)
}

/// Expand only marks in the installed text. User names and comments are literal,
/// even when they contain strings that look like links or color codes.
pub fn chat_line(template: &str, [l1, l2, l3]: [&str; 3], [s1, s2]: [&str; 2]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(stripped) = after.strip_prefix('<') {
            out.push('<');
            rest = stripped;
            continue;
        }
        let Some(end) = after.find('>') else {
            out.push_str(&rest[start..]);
            return out;
        };
        match &after[..end] {
            "l1" => out.push_str(l1),
            "l2" => out.push_str(l2),
            "l3" => out.push_str(l3),
            "s1" => out.push_str(s1),
            "s2" => out.push_str(s2),
            _ => {}
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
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

    #[test]
    fn installed_lobby_uses_translations_and_english_fallback() {
        let root = language::language_root();
        let en = load_lobby(root, "en");
        assert_eq!(en.get("ServerListCtrl", "JoinGame"), Some("Join Game"));
        assert_eq!(load_lobby(root, "unknown"), en);
        let de = load_lobby(root, "de");
        assert_ne!(de.get("ServerListCtrl", "JoinGame"), en.get("ServerListCtrl", "JoinGame"));
        for lang in language::languages() {
            let path = root.join(&lang.tag).join("lobby.csv");
            let translation = read_lobby(std::fs::File::open(&path).unwrap()).unwrap();
            for key in en.texts.keys() {
                assert!(translation.texts.contains_key(key), "{}: {key:?}", lang.tag);
            }
        }
    }

    #[test]
    fn entries_are_read_by_resource_and_name() {
        let s = strings();
        assert_eq!(s.get("ServerListCtrl", "JoinGame"), Some("Join Game"));
        assert_eq!(s.get("ServerListCtrl", "ListSummary"), Some("Games: <s1> (<s2>)"));
        assert_eq!(s.get("GameStagingCtrl", "NotReady"), Some("Not Ready"));
        assert_eq!(s.get("GameOptionsCtrl", "MapSize3"), Some("Medium"));
        assert_eq!(s.get("ServerListCtrl", "Add"), Some("(Add \""));
        assert_eq!(s.get("ServerListCtrl", "Nothing"), None);
        assert!(s.len() > 300);
    }

    #[test]
    fn mods_epochs_take_the_place_of_the_games() {
        let en = load_lobby(language::language_root(), "en");
        for count in [2, 14, 17] {
            let names: Vec<String> = (0..count).map(|n| format!("age {n}")).collect();
            let mut s = en.clone();
            s.set_epochs(&names);
            let epoch = |n: usize| s.get("GameOptionsCtrl", &format!("Epoch{n}"));
            assert_eq!((epoch(1), epoch(count)), (Some("age 0"), names.last().map(String::as_str)));
            assert_eq!((epoch(count + 1), epoch(count + 2)), (Some("Random Epoch"), None));
            assert_eq!(s.len() + OWN_EPOCHS, en.len() + count);
        }
    }

    #[test]
    fn mods_name_the_map_sizes() {
        for tag in ["en", "de"] {
            let mut s = load_lobby(language::language_root(), tag);
            let size = |s: &LobbyStrings, n: usize| s.get("GameOptionsCtrl", &format!("MapSize{n}")).map(str::to_owned);
            assert_eq!((size(&s, OWN_MAP_SIZES).is_some(), size(&s, OWN_MAP_SIZES + 1)), (true, None));
            for count in [2, OWN_MAP_SIZES, OWN_MAP_SIZES + 2] {
                let names: Vec<String> = (1..=count).map(|n| format!("size {n}")).collect();
                s.set_map_sizes(&names);
                let shown: Vec<String> = (1..).map_while(|n| size(&s, n)).collect();
                assert_eq!(shown, names);
            }
        }
    }

    #[test]
    fn a_translation_has_the_same_ids() {
        let de = load_lobby(language::language_root(), "de");
        let en = strings();
        let join = de.get("ServerListCtrl", "JoinGame").expect("the German Join Game");
        assert_ne!(join, en.get("ServerListCtrl", "JoinGame").unwrap());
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

    #[test]
    fn getting_started_description_is_complete() {
        let s = strings();
        assert_eq!(
            s.get("GettingStartedCtrl", "DescText"),
            Some(
                "Welcome to Sierra.com. If you want to play on the LAN or connect directly, \
                 hit the 'Other Multiplayer' button.  If you need more help, hit the 'help' button."
            )
        );
    }
}
