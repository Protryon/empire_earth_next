//! The game's strings by key, and the texts mods give them.
//!
//! A string's key is its name in `ee_base::string_ids` without `IDS_`, in lower case. A mod gives texts in one UTF-8
//! file per language, `Strings/<language>.txt`, the language as the 4 hex digits of its Windows number (0409 is
//! English); the English file counts first and the game's language's over it. A line is `key = text`, where `\n` is a
//! line break and `\\` a backslash; `key #number = text` gives a new string its number. A key that no string has makes
//! a new string.
//!
//! Every player of a game must give a new string the same number, whatever language each plays in: the numbers go to
//! the keys of all of a mod's language files, in the order of the keys. A cosmetic mod, which another player may not
//! run, takes its numbers from the other end.

use crate::manifest::find_inside;
use ee_base::string_ids;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

/// English, whose texts a mod's other languages go over.
pub const ENGLISH: u16 = 0x0409;
/// A key that mods for the game without The Art of Conquest have for a string, and its key here.
const OTHER_KEYS: [(&str, &str); 1] = [("digital_age_to_nano_age", "digital_age_to_space_age")];
/// A string's number is 16 bits, and the last one means no string.
const NO_STRING: i64 = 0xffff;

/// The Windows number of a language of `data/lang`; English for one without a number here.
pub fn language_number(tag: &str) -> u16 {
    match tag {
        "cs" => 0x0405,
        "de" => 0x0407,
        "es" => 0x040a,
        "fr" => 0x040c,
        "it" => 0x0410,
        "ko" => 0x0412,
        "pl" => 0x0415,
        "pt-BR" => 0x0416,
        "ru" => 0x0419,
        "zh-CN" => 0x0804,
        "zh-TW" => 0x0404,
        _ => ENGLISH,
    }
}

/// A string a mod gave a text: a new one, or a new text for one of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModString {
    pub id: u32,
    pub key: String,
    pub text: String,
    pub is_new: bool,
}

/// The game's own text of a string, in the language it plays in.
pub type GameText = Arc<dyn Fn(u32) -> Option<String> + Send + Sync>;

#[derive(Clone)]
pub struct Strings {
    language: u16,
    game_text: GameText,
    game_ids: BTreeMap<String, i64>,
    game_keys: BTreeMap<i64, String>,
    new_ids: BTreeMap<String, i64>,
    new_keys: BTreeMap<i64, String>,
    texts: BTreeMap<i64, String>,
    /// The new strings with a cosmetic mod's number.
    cosmetic: BTreeSet<String>,
    next: i64,
    next_cosmetic: i64,
}

/// The lines of one language's file: each key's number, when it gives one, and text.
type Lines = BTreeMap<String, (Option<i64>, String)>;

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some('n')) => out.push('\n'),
            ('\\', Some('\\')) => out.push('\\'),
            _ => {
                out.push(c);
                continue;
            }
        }
        chars.next();
    }
    out
}

fn parse(bytes: &[u8], title: &str, log: &mut Vec<String>) -> Lines {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = Lines::new();
    for (at, line) in text.trim_start_matches('\u{feff}').split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let start = line.trim_start_matches([' ', '\t']);
        if start.is_empty() || start.starts_with(';') {
            continue;
        }
        let mut refuse = |why: &str| log.push(format!("{title}:{}: {why}, left out", at + 1));
        let Some((name, value)) = start.split_once('=').filter(|(name, _)| !name.trim().is_empty()) else {
            refuse("not a line \"key = text\"");
            continue;
        };
        let (key, number) = match name.split_once('#') {
            None => (name.trim(), None),
            Some((key, digits)) => match digits.trim().parse::<i64>() {
                Ok(n) if (0..NO_STRING).contains(&n) && !key.trim().is_empty() => (key.trim(), Some(n)),
                _ => {
                    refuse(&format!("not a line \"key #number = text\" (a number 0 to {})", NO_STRING - 1));
                    continue;
                }
            },
        };
        let value = unescape(value.strip_prefix(' ').unwrap_or(value));
        lines.insert(key.to_ascii_lowercase(), (number, value));
    }
    lines
}

/// The keys of the game's strings and their numbers.
fn game_ids() -> BTreeMap<String, i64> {
    let key = |name: &str| name.strip_prefix("IDS_").unwrap_or(name).to_ascii_lowercase();
    string_ids::ALL.iter().map(|(name, id)| (key(name), *id as i64)).collect()
}

/// The key of a string as it is here.
fn own_key(key: &str) -> String {
    let key = key.to_ascii_lowercase();
    OTHER_KEYS.iter().find(|(other, _)| *other == key).map_or(key, |(_, own)| own.to_string())
}

/// The number of one of the game's own strings.
pub fn game_string(key: &str) -> Option<i64> {
    game_ids().get(&own_key(key)).copied()
}

impl Strings {
    pub fn new(language: u16, game_text: GameText) -> Strings {
        let game_ids = game_ids();
        let game_keys: BTreeMap<i64, String> = game_ids.iter().map(|(k, id)| (*id, k.clone())).collect();
        Strings {
            language,
            game_text,
            next: game_keys.last_key_value().map_or(0, |(id, _)| id + 1),
            next_cosmetic: NO_STRING - 1,
            game_ids,
            game_keys,
            new_ids: BTreeMap::new(),
            new_keys: BTreeMap::new(),
            texts: BTreeMap::new(),
            cosmetic: BTreeSet::new(),
        }
    }

    pub fn find(&self, key: &str) -> Option<i64> {
        let own = own_key(key);
        self.game_ids.get(&own).or_else(|| self.new_ids.get(&own)).copied()
    }

    pub fn key(&self, id: i64) -> Option<&str> {
        self.game_keys.get(&id).or_else(|| self.new_keys.get(&id)).map(String::as_str)
    }

    /// The string's text: a mod's, else the game's own.
    pub fn text(&self, id: i64) -> Option<String> {
        self.texts.get(&id).cloned().or_else(|| (self.game_text)(u32::try_from(id).ok()?))
    }

    pub fn is_new(&self, id: i64) -> bool {
        self.new_keys.contains_key(&id)
    }

    /// The string of the key, made when there is none -> its id; None when no number is left. A key that a cosmetic
    /// mod made and a simulation mod uses takes a simulation mod's number.
    fn make(&mut self, key: &str, cosmetic: bool) -> Option<i64> {
        let key = key.to_ascii_lowercase();
        let moves = !cosmetic && self.cosmetic.contains(&key);
        if let Some(id) = self.find(&key).filter(|_| !moves) {
            return Some(id);
        }
        while self.new_keys.contains_key(&self.next) {
            self.next += 1;
        }
        while self.new_keys.contains_key(&self.next_cosmetic) {
            self.next_cosmetic -= 1;
        }
        if self.next > self.next_cosmetic {
            return None;
        }
        let id = if cosmetic { self.next_cosmetic } else { self.next };
        if cosmetic {
            self.cosmetic.insert(key.clone());
        } else {
            self.cosmetic.remove(&key);
        }
        self.new_ids.insert(key.clone(), id);
        self.new_keys.insert(id, key);
        Some(id)
    }

    /// Gives the string of the key a text -> its id; None when no number is left for a new one.
    pub fn set(&mut self, key: &str, text: &str, cosmetic: bool) -> Option<i64> {
        let id = self.make(key, cosmetic)?;
        self.texts.insert(id, text.to_string());
        Some(id)
    }

    /// The name of an upgrade into a unit, whose name is the string `unit`: the string `<the name's key>_upgrade` when
    /// a mod gives one, else a new one, made of the game's "Upgrade to %s" and the unit's name -> its id; None when no
    /// number is left.
    pub fn upgrade_name(&mut self, unit: i64, unit_type: i64) -> Option<i64> {
        let named = self.key(unit).filter(|_| unit > 0);
        let key = named.map_or_else(|| format!("unit_{unit_type}"), str::to_string) + "_upgrade";
        if let Some(id) = self.find(&key) {
            return Some(id);
        }
        let phrase =
            self.text(i64::from(string_ids::IDS_MOD_UPGRADE_TO)).unwrap_or_else(|| "Upgrade to %s".to_string());
        let name = self.text(unit).unwrap_or_default();
        self.set(&key, &phrase.replacen("%s", &name, 1), false)
    }

    /// A key's number, given by a file: kept only when nothing else has it.
    fn number(&mut self, key: &str, number: i64, title: &str, log: &mut Vec<String>) -> bool {
        if let Some(id) = self.find(key) {
            if id != number {
                log.push(format!("{title}: \"{key}\" is a string already ({id}): the number {number} is not taken"));
            }
            return true;
        }
        if let Some(other) = self.key(number) {
            log.push(format!("{title}: \"{key}\" #{number}: \"{other}\" has that number; left out"));
            return false;
        }
        self.new_ids.insert(key.to_string(), number);
        self.new_keys.insert(number, key.to_string());
        true
    }

    /// Reads the `Strings` folder under `root` (a mod's folder, or one that it uses).
    pub fn read(&mut self, root: &Path, title: &str, cosmetic: bool, log: &mut Vec<String>) {
        let Some(folder) = find_inside(root, "Strings").filter(|p| p.is_dir()) else { return };
        let mut files: BTreeMap<u16, Lines> = BTreeMap::new();
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let digits = name.strip_suffix(".txt").filter(|d| d.len() == 4);
            let Some(language) = digits.and_then(|d| u16::from_str_radix(d, 16).ok()) else { continue };
            if let Ok(bytes) = fs::read(entry.path()) {
                files.insert(language, parse(&bytes, &format!("{title}/Strings/{name}"), log));
            }
        }
        let title = format!("{title}/Strings");
        // the numbers first, so that no new string takes one that a file names
        let mut left_out = BTreeSet::new();
        let mut numbers: BTreeMap<&String, i64> = BTreeMap::new();
        for lines in files.values() {
            for (key, (number, _)) in lines {
                if let Some(n) = number {
                    numbers.entry(key).or_insert(*n);
                }
            }
        }
        if cosmetic && !numbers.is_empty() {
            log.push(format!("{title}: a cosmetic mod gives no string a number: its keys are taken without"));
            numbers.clear();
        }
        for (key, number) in numbers {
            if !self.number(key, number, &title, log) {
                left_out.insert(key.clone());
            }
        }
        let keys: BTreeSet<&String> = files.values().flat_map(BTreeMap::keys).collect();
        let mut made = 0;
        for key in keys.into_iter().filter(|k| !left_out.contains(*k)) {
            made += usize::from(self.find(key).is_none());
            let Some(id) = self.make(key, cosmetic) else {
                log.push(format!("{title}: no number is left for the new string \"{key}\", left out"));
                continue;
            };
            let text = [self.language, ENGLISH].iter().find_map(|l| files.get(l)?.get(key));
            if let Some((_, text)) = text {
                self.texts.insert(id, text.clone());
            }
        }
        log.push(format!("{title}: {} language(s), {made} new string(s)", files.len()));
    }

    /// Every string the mods gave a text, by number.
    pub fn given(&self) -> Vec<ModString> {
        let string = |(id, text): (&i64, &String)| ModString {
            id: *id as u32,
            key: self.key(*id).unwrap_or_default().to_string(),
            text: text.clone(),
            is_new: self.is_new(*id),
        };
        self.texts.iter().map(string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keys_and_escapes() {
        let mut log = Vec::new();
        let text = "\u{feff}; note\r\n Next_Graph =  two\\nlines \\\\ \\x\r\nword\r\na #70 = seventy\r\nb #x = no\r\n";
        let lines = parse(text.as_bytes(), "t", &mut log);
        assert_eq!(lines["next_graph"], (None, " two\nlines \\ \\x".to_string()));
        assert_eq!(lines["a"], (Some(70), "seventy".to_string()));
        assert_eq!(lines.len(), 2);
        assert_eq!(log.len(), 2);
        assert!(log[0].starts_with("t:3: not a line \"key = text\""), "{log:?}");
    }

    #[test]
    fn the_game_s_strings_go_by_key() {
        let mut s = Strings::new(ENGLISH, Arc::new(|_| None));
        let arial = string_ids::IDS_ARIAL as i64;
        assert_eq!((s.find("ARIAL"), s.key(arial)), (Some(arial), Some("arial")));
        assert_eq!(s.set("arial", "Other", false), Some(arial));
        assert_eq!(s.given(), [ModString { id: 1, key: "arial".into(), text: "Other".into(), is_new: false }]);
    }

    /// A new string's number is past the last of the game's: each of the game's has a key.
    #[test]
    fn every_string_of_the_game_has_a_key() {
        let last = string_ids::ALL.iter().map(|(_, id)| *id).max().unwrap();
        let text = include_str!("../../../data/lang/en/strings.csv");
        let ids = text.lines().filter_map(|l| l.split_once(',')?.0.parse::<u32>().ok()).filter(|id| *id > 33000);
        assert_eq!(ids.max(), Some(last));
    }

    #[test]
    fn an_upgrade_is_named_for_its_unit() {
        let text = |id| Some(if id == string_ids::IDS_MOD_UPGRADE_TO { "Upgrade to %s" } else { "Arial" }.to_string());
        let mut s = Strings::new(ENGLISH, Arc::new(text));
        let id = s.upgrade_name(string_ids::IDS_ARIAL as i64, 7).unwrap();
        assert_eq!((s.key(id), s.text(id).as_deref()), (Some("arial_upgrade"), Some("Upgrade to Arial")));
        assert_eq!(s.upgrade_name(string_ids::IDS_ARIAL as i64, 7), Some(id));
        let unnamed = s.upgrade_name(0, 7).unwrap();
        assert_eq!(s.key(unnamed), Some("unit_7_upgrade"));
    }

    #[test]
    fn new_strings_count_up_and_a_cosmetic_mod_s_down() {
        let mut s = Strings::new(ENGLISH, Arc::new(|_| None));
        let last = string_ids::ALL.iter().map(|(_, id)| *id as i64).max().unwrap();
        assert_eq!(s.set("zz_look", "x", true), Some(0xfffe));
        assert_eq!(s.set("zz_new", "x", false), Some(last + 1));
        assert_eq!(s.set("ZZ_look", "y", false), Some(last + 2));
        assert_eq!(s.set("zz_look", "z", true), Some(last + 2));
        assert!(s.is_new(last + 2) && !s.is_new(1));
    }

    #[test]
    fn a_number_is_taken_once() {
        let mut s = Strings::new(ENGLISH, Arc::new(|_| None));
        let mut log = Vec::new();
        assert!(!s.number("zz_a", 1, "t", &mut log));
        assert!(s.number("zz_a", 60000, "t", &mut log));
        assert!(!s.number("zz_b", 60000, "t", &mut log));
        assert!(s.number("arial", 60001, "t", &mut log));
        assert_eq!((s.find("zz_a"), s.find("zz_b"), log.len()), (Some(60000), None, 3));
    }
}
