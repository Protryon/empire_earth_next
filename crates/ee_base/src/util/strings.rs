//! Runtime game text. A catalog lives for the process lifetime so borrowed strings stay valid
//! even after the user selects a different language for the next launch.

use crate::plat_core::{config, path};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug)]
pub struct Language {
    pub tag: String,
    pub name: String,
    pub english_name: Option<String>,
    pub langid: u16,
}

#[derive(serde::Deserialize)]
struct Metadata {
    name: String,
    english_name: Option<String>,
    langid: u16,
}

/// Why the game text cannot be loaded.
#[derive(Debug)]
pub enum LanguageError {
    /// The folder of the game's files is not known.
    DataRoot(std::io::Error),
    /// This file or folder cannot be read.
    Read(PathBuf, std::io::Error),
    /// This file is not a CSV table of strings.
    Table(PathBuf, csv::Error),
    /// The folder has no English pack, the one every other falls back to.
    NoEnglish(PathBuf),
    /// The table's columns are not `id` and `text`.
    Header(PathBuf),
    /// This string is empty, has a NUL, or is there twice.
    String(PathBuf, u16),
    /// The table has no strings.
    Empty(PathBuf),
    /// The language was chosen before.
    AlreadyInitialized,
}

impl fmt::Display for LanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LanguageError::DataRoot(e) => e.fmt(f),
            LanguageError::Read(at, e) => write!(f, "{}: {e}", at.display()),
            LanguageError::Table(at, e) => write!(f, "{}: {e}", at.display()),
            LanguageError::NoEnglish(at) => write!(f, "Missing English language pack in {}", at.display()),
            LanguageError::Header(at) => write!(f, "{}: expected id,text", at.display()),
            LanguageError::String(at, id) => write!(f, "{}: invalid or duplicate string {id}", at.display()),
            LanguageError::Empty(at) => write!(f, "{}: empty catalog", at.display()),
            LanguageError::AlreadyInitialized => f.write_str("Language already initialized"),
        }
    }
}

impl std::error::Error for LanguageError {}

struct Catalog {
    root: PathBuf,
    languages: Vec<Language>,
    active: usize,
    strings: BTreeMap<u16, String>,
}

fn discover(root: &Path) -> Result<Vec<Language>, LanguageError> {
    let mut languages = Vec::new();
    let unread = |e| LanguageError::Read(root.to_path_buf(), e);
    for entry in fs::read_dir(root).map_err(unread)? {
        let entry = entry.map_err(unread)?;
        let Ok(tag) = entry.file_name().into_string() else { continue };
        if tag.len() >= 64
            || !tag.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || !entry.path().join("strings.csv").is_file()
        {
            continue;
        }
        let file = entry.path().join("language.yaml");
        match fs::read(&file).ok().and_then(|bytes| crate::yaml::from_slice(&bytes).ok()) {
            Some(Metadata { name, english_name, langid }) if !name.trim().is_empty() && langid != 0 => {
                languages.push(Language { tag, name, english_name, langid })
            }
            _ => eprintln!("Ignoring invalid language metadata in {}", file.display()),
        }
    }
    languages.sort_by(|a, b| (a.tag != "en", &a.tag).cmp(&(b.tag != "en", &b.tag)));
    if languages.first().is_none_or(|l| l.tag != "en") {
        return Err(LanguageError::NoEnglish(root.to_path_buf()));
    }
    Ok(languages)
}

/// Read one pack without fallback. Invalid packs are rejected as a whole.
pub fn read_language_strings(dir: &Path) -> Result<BTreeMap<u16, String>, LanguageError> {
    let file = dir.join("strings.csv");
    let unread = |e| LanguageError::Table(file.clone(), e);
    let mut reader = csv::Reader::from_path(&file).map_err(unread)?;
    if reader.headers().map_err(unread)?.iter().ne(["id", "text"]) {
        return Err(LanguageError::Header(file));
    }
    let mut rows = BTreeMap::new();
    for row in reader.deserialize::<(u16, String)>() {
        let (id, text) = row.map_err(unread)?;
        if text.is_empty() || text.contains('\0') || rows.insert(id, text).is_some() {
            return Err(LanguageError::String(file, id));
        }
    }
    if rows.is_empty() {
        return Err(LanguageError::Empty(file));
    }
    Ok(rows)
}

impl Catalog {
    fn load(root: PathBuf, requested: &str) -> Result<Self, LanguageError> {
        let languages = discover(&root)?;
        let mut strings = read_language_strings(&root.join("en"))?;
        let mut active = 0;
        match languages.iter().position(|l| l.tag.eq_ignore_ascii_case(requested)) {
            Some(0) => (),
            Some(index) => match read_language_strings(&root.join(&languages[index].tag)) {
                Ok(rows) => {
                    strings.extend(rows);
                    active = index;
                }
                Err(e) => eprintln!("{e}. Using English."),
            },
            None => eprintln!("Unknown language {requested:?}. Using English."),
        }
        Ok(Self { root, languages, active, strings })
    }
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

fn preference() -> String {
    config::get_string(b"", b"language", 64).and_then(|v| String::from_utf8(v).ok()).unwrap_or_else(|| "en".into())
}

/// Run before creating the UI, including its locale, fonts and cached lobby text.
pub fn initialize_language() -> Result<(), LanguageError> {
    let root = path::native_data_root().map_err(LanguageError::DataRoot)?.join("Data/lang");
    let catalog = Catalog::load(root, &preference())?;
    CATALOG.set(catalog).map_err(|_| LanguageError::AlreadyInitialized)
}

fn catalog() -> &'static Catalog {
    // Standalone library users (including other crates' unit tests) have no game startup or installed Data tree.
    static STANDALONE: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get().unwrap_or_else(|| {
        STANDALONE.get_or_init(|| {
            Catalog::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/lang"), "en")
                .expect("checkout language data")
        })
    })
}

pub fn language_root() -> &'static Path {
    &catalog().root
}
pub fn languages() -> &'static [Language] {
    &catalog().languages
}
pub fn active_language() -> usize {
    catalog().active
}

pub fn preferred_language() -> usize {
    let tag = preference();
    languages().iter().position(|l| l.tag.eq_ignore_ascii_case(&tag)).unwrap_or(active_language())
}

pub fn save_language(index: usize) -> bool {
    languages().get(index).is_some_and(|l| config::save_restart_preference(b"language", l.tag.as_bytes()))
}

/// The strings the mods gave a text, in front of the catalog's.
static ADDED: OnceLock<BTreeMap<u16, String>> = OnceLock::new();

/// Set once, when the mods have run.
pub fn add_strings(strings: BTreeMap<u16, String>) {
    let _ = ADDED.set(strings);
}

pub fn resource_string(id: u16) -> Option<&'static str> {
    let added = ADDED.get().and_then(|strings| strings.get(&id));
    added.or_else(|| catalog().strings.get(&id)).map(String::as_str)
}

pub fn resource_strings_language() -> u16 {
    languages()[active_language()].langid
}

/// The legacy 4,500-byte buffer includes its closing NUL.
pub fn resource_string_for_get(id: u16) -> Option<Vec<u8>> {
    let text = resource_string(id)?;
    let mut out = text.as_bytes()[..text.floor_char_boundary(4499)].to_vec();
    out.push(0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_matches_the_original_table() {
        assert_eq!(catalog().strings.range(..=33180).count(), 3776);
        // The scenario editor's undo and redo are gone. With their two words the table is the original's.
        let mut table = catalog().strings.clone();
        for (id, text) in [(20506, "UNDO"), (20507, "REDO")] {
            assert_eq!(table.insert(id, text.into()), None);
        }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (&id, text) in table.range(..=33180) {
            for b in id.to_le_bytes().into_iter().chain(text.bytes()).chain([0]) {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        assert_eq!(h, 0x01e7_0e77_a32c_ccd2);
        assert_eq!(resource_strings_language(), 0x409);
        assert_eq!(resource_string(8556), Some("The player\u{2019}s current game status"));
        assert_eq!(resource_string_for_get(7), None);
        for (&id, text) in &catalog().strings {
            let bytes = resource_string_for_get(id).unwrap();
            assert_eq!(bytes.last(), Some(&0));
            assert_eq!(&bytes[..bytes.len() - 1], &text.as_bytes()[..text.len().min(4499)]);
        }
    }

    #[test]
    fn shipped_packs_overlay_english() {
        for (index, lang) in languages().iter().enumerate() {
            let pack = Catalog::load(language_root().into(), &lang.tag).unwrap();
            assert_eq!(pack.active, index);
            let translated = read_language_strings(&language_root().join(&lang.tag)).unwrap();
            for id in catalog().strings.keys() {
                assert_eq!(Some(&pack.strings[id]), translated.get(id), "{}: {id}", lang.tag);
            }
            assert!(pack.strings.len() >= catalog().strings.len());
            if lang.tag == "de" {
                assert_eq!(pack.strings[&33181], "Sprache");
            }
            if lang.tag == "zh-CN" {
                assert_ne!(pack.strings[&32835], catalog().strings[&32835]);
            }
        }
        assert_eq!(Catalog::load(language_root().into(), "../en").unwrap().active, 0);
    }
}
