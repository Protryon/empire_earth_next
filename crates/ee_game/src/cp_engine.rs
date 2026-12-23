//! The computer player's engine per computer seat and the AI manifest (`ee/EECPEngine.h`; docs/Ai/AI_LUA_PLAN.md §5 S0,
//! "AI manifest"), whole in Rust since the game's leaves round 1 (EECPEngine.cpp): the manifest's files (EE_AI_SCRIPTS's
//! folder, TEST ONLY, before Data\ai), its read once per process (the document's checks are ee_sim ai manifest.rs),
//! the lobby's choices, EE_AI_ENGINE's overrides (TEST ONLY), the resolve of random (ee_sim ai seat.rs), the AI
//! folder's hash and the engine's log lines. The seats' own state (EEComputerPlayer::mEngine, the next state's AI id)
//! stays with the computer player (EECPNext.cpp).

use std::sync::OnceLock;
mod modules;
pub(crate) use modules::lua_modules;

use ee_sim::ai::json;
use ee_sim::ai::manifest::{self, Entry};
use ee_sim::ai::seat;

/// `EEComputerPlayer::mEngine`: the engine a computer player plays with.
/// cbindgen:enum-class=false
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types, clippy::enum_variant_names)]
pub enum EECPEngineKind {
    kEECPEngineClassic = 0,
    kEECPEngineNext = 1,
}

/// Stored choices (`EEGameOptionsPlayer::mEngine`): 0 classic, 1 random, 2 + k the manifest's entry k.
/// Menu positions can differ when an entry is hidden or backs Classic.
/// cbindgen:enum-class=false
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types, clippy::enum_variant_names)]
pub enum EECPEngineChoice {
    kEECPChoiceClassic = 0,
}
/// The lobby's engine choice of the classic (`EEGameOptionsPlayer::mEngine` 0; 2 + k: the manifest's entry k).
pub const CHOICE_CLASSIC: u64 = EECPEngineChoice::kEECPChoiceClassic as u64;
const CHOICE_RANDOM: u64 = 1;
const CHOICE_FIRST_AI: u64 = 2;
/// The manifest's entries past this are not offered to the resolve (`kEECPMaxAIs`).
const MAX_AIS: usize = 64;

// ---- the platform: the game's file paths, folder walk, environment

/// The game's path form in the system's (`EECPAINative`: `\` as `/` off Windows), NUL ended.
#[cfg(test)]
fn native(path: &[u8]) -> Vec<u8> {
    let mut p: Vec<u8> = path.iter().map(|&c| if cfg!(windows) || c != b'\\' { c } else { b'/' }).collect();
    p.push(0);
    p
}

/// Resolve a game path to a native `PathBuf` (case-insensitive via `resolve_path` on Unix).
fn resolve_native(path: &[u8]) -> Option<std::path::PathBuf> {
    ee_base::plat_core::path::native_path(path).ok()
}

/// `EECPAIReadFile`: the whole file in binary mode (None: it does not open or a read fails).
fn read_file(path: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(resolve_native(path)?).ok()
}

/// `EECPAIFileExists`
fn file_exists(path: &[u8]) -> bool {
    resolve_native(path).is_some_and(|p| std::fs::File::open(p).is_ok())
}

/// The process environment variable's value.
fn env(name: &str) -> Option<Vec<u8>> {
    let value = std::env::var_os(name)?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(value.into_vec())
    }
    #[cfg(windows)]
    {
        Some(value.to_string_lossy().into_owned().into_bytes())
    }
}

/// EE_AI_SCRIPTS's folder with a trailing separator (empty: unset).
fn override_folder() -> &'static [u8] {
    static DIR: OnceLock<Vec<u8>> = OnceLock::new();
    DIR.get_or_init(|| match env("EE_AI_SCRIPTS") {
        Some(mut d) if !d.is_empty() => {
            if !matches!(d.last(), Some(b'\\' | b'/')) {
                d.push(b'\\');
            }
            d
        }
        _ => Vec::new(),
    })
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

// ---- the log

/// `EECPEngineLog`'s line of an already formatted text (`%s`: up to its first NUL, cut at 899 bytes as the C++'s
/// 900-byte buffer): "EE-AI engine <text>" to the debug output, the game log when one is open, EE-SIM's stderr.
pub fn log(output: &ee_sim::world::game_log::GameLog, text: &[u8]) {
    ee_sim::ai::manifest::write_engine_log(output, text, |_line| {
        #[cfg(not(test))]
        ee_base::error::debug_out(_line);
    });
}

// ---- the manifest

/// The relative path of a script module (`.` as folders, `.lua`).
fn script_path(module: &[u8]) -> Vec<u8> {
    let mut p: Vec<u8> = module.iter().map(|&c| if c == b'.' { b'\\' } else { c }).collect();
    p.extend_from_slice(b".lua");
    p
}

/// `EECPAIScriptExists`: the script's file is in EE_AI_SCRIPTS's folder or Data\ai.
fn script_exists(module: &[u8]) -> bool {
    let rel = script_path(module);
    let o = override_folder();
    (!o.is_empty() && file_exists(&cat(&[o, &rel]))) || file_exists(&cat(&[b"Data\\ai\\", &rel]))
}

/// The summary line's list of ids ("none" when empty; "(not random)" after an AI the lobby's Random skips).
pub fn id_list(entries: &[Entry]) -> Vec<u8> {
    let mut ids = Vec::new();
    for a in entries {
        if !ids.is_empty() {
            ids.push(b',');
        }
        ids.extend_from_slice(&a.id);
        if !a.random {
            ids.extend_from_slice(b"(not random)");
        }
    }
    if ids.is_empty() {
        ids.extend_from_slice(b"none");
    }
    ids
}

/// The game's own entries, then those of the mods: a choice's number (2 + k) stays what it is without them.
/// -> the entries, and how many are the game's own.
fn read_manifests(output: &ee_sim::world::game_log::GameLog, mods: &[ee_mods::Computers]) -> (Vec<Entry>, usize) {
    let mut entries = read_manifest(output);
    let own = entries.len();
    let in_mod = |module: &[u8]| {
        let name = format!("{}.lua", String::from_utf8_lossy(module).replace('.', "/").to_ascii_lowercase());
        mods.iter().any(|m| m.scripts.contains_key(&name))
    };
    for added in mods {
        let path = format!("Mods/{}/Data/ai/ais.json", added.folder);
        let document = json::parse(&added.manifest, serde_json::from_slice);
        let m = manifest::read(document, path.as_bytes(), &mut |module| in_mod(module) || script_exists(module));
        m.log.iter().for_each(|line| log(output, line));
        for ai in m.entries {
            if manifest::find_id(&entries, &ai.id).is_some() || entries.len() == MAX_AIS {
                log(
                    output,
                    &cat(&[path.as_bytes(), b": the id '", &ai.id, b"' is taken, or the list is full: skipped"]),
                );
                continue;
            }
            log(output, &cat(&[path.as_bytes(), b": adds ", &ai.id]));
            // (the lobby's Classic is the game's)
            entries.push(Entry { classic: false, ..ai });
        }
    }
    (entries, own)
}

fn read_manifest(output: &ee_sim::world::game_log::GameLog) -> Vec<Entry> {
    let o = override_folder();
    let (path, text) = match (!o.is_empty()).then(|| read_file(&cat(&[o, b"ais.json"]))).flatten() {
        Some(t) => (cat(&[o, b"ais.json"]), t),
        None => match read_file(b"Data\\ai\\ais.json") {
            Some(t) => (b"Data\\ai\\ais.json".to_vec(), t),
            None => {
                log(output, b"no Data/ai/ais.json: the lobby offers only classic and random");
                return Vec::new();
            }
        },
    };
    let m = manifest::read(json::parse(&text, serde_json::from_slice), &path, &mut |module| script_exists(module));
    for l in &m.log {
        log(output, l);
    }
    if !m.listed {
        return m.entries; // (the document is not a manifest: logged)
    }
    let count = m.entries.len().to_string();
    let hash = format!("{:08x}", folder_hash());
    let line = cat(&[
        cs(&path),
        b": ",
        count.as_bytes(),
        b" AIs (",
        cs(&id_list(&m.entries)),
        b") folder hash ",
        hash.as_bytes(),
    ]);
    log(output, &line);
    m.entries
}

/// A text as `%s` prints it: up to its first NUL.
fn cs(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&c| c == 0).unwrap_or(text.len())]
}

/// Keep the parsed records themselves for the lifetime of the process, and how many are the game's own.
static AIS: OnceLock<(Vec<Entry>, usize)> = OnceLock::new();

/// Called after the data root is selected, before the lobby can request AI choices.
pub(crate) fn load_manifest(output: &ee_sim::world::game_log::GameLog) {
    AIS.get_or_init(|| read_manifests(output, &crate::mods::active().computers));
}

fn all() -> &'static (Vec<Entry>, usize) {
    #[cfg(test)]
    load_manifest(&Default::default());
    AIS.get().expect("AI manifest initialized at startup")
}

pub(crate) fn ais() -> &'static [Entry] {
    &all().0
}

/// The entries that mods added.
pub(crate) fn ais_of_mods() -> &'static [Entry] {
    let (entries, own) = all();
    &entries[*own..]
}

/// `EECPClassicAI`: the manifest's first AI marked "classic".
pub fn classic() -> Option<usize> {
    ais().iter().position(|a| a.classic)
}

/// `EECPAIByChoice`: choice 0 the "classic" AI, 2 + k the entry k; None for random or out of range.
pub fn by_choice(choice: u64) -> Option<usize> {
    if choice == CHOICE_CLASSIC {
        return classic();
    }
    let k = choice.checked_sub(CHOICE_FIRST_AI)? as usize;
    (k < ais().len()).then_some(k)
}

/// `EECPAIByID`
pub fn by_id(id: &[u8]) -> Option<usize> {
    manifest::find_id(ais(), id)
}

/// port: the lobby choice that plays AI `id` (the classic: 0; another: 2 + its entry); None for an id not listed.
pub fn choice_of(id: &[u8]) -> Option<u64> {
    let k = by_id(id)?;
    Some(if Some(k) == classic() { CHOICE_CLASSIC } else { CHOICE_FIRST_AI + k as u64 })
}

/// Safe manifest entry lookup by index.
pub fn entry_at(k: usize) -> Option<&'static Entry> {
    ais().get(k)
}

/// Safe manifest entry lookup by id.
pub fn entry_by_id(id: &[u8]) -> Option<&'static Entry> {
    by_id(id).and_then(entry_at)
}

/// Safe manifest entry lookup by lobby choice.
pub fn entry_by_choice(choice: u64) -> Option<&'static Entry> {
    by_choice(choice).and_then(entry_at)
}

/// Safe manifest entry for the "classic" AI.
pub fn classic_entry() -> Option<&'static Entry> {
    classic().and_then(entry_at)
}

/// Single-player and scenario menus share a list of stored choices. Keep the manifest order
/// intact so removing an option from the menu never changes the AI in a saved game.
pub(crate) struct EngineMenu {
    pub(crate) choices: Vec<u32>,
    classic_alias: Option<u32>,
}

impl EngineMenu {
    pub(crate) fn new(entries: &[Entry]) -> Self {
        let classic = entries.iter().position(|a| a.classic);
        let stored = |k: usize| (CHOICE_FIRST_AI + k as u64) as u32;
        let mut choices = vec![CHOICE_CLASSIC as u32, CHOICE_RANDOM as u32];
        for (k, ai) in entries.iter().enumerate() {
            if Some(k) != classic && !ai.hidden {
                choices.push(stored(k));
            }
        }
        Self { choices, classic_alias: classic.map(stored) }
    }

    /// EE-SIM drives the setup controls by stored number, including explicitly requested
    /// benchmark AIs. Its headless lobby must keep those numbers as line indices.
    fn simulator(entries: &[Entry]) -> Self {
        Self { choices: (0..CHOICE_FIRST_AI as u32 + entries.len() as u32).collect(), classic_alias: None }
    }

    pub(crate) fn index(&self, choice: u32) -> Option<usize> {
        if Some(choice) == self.classic_alias {
            return Some(0);
        }
        self.choices.iter().position(|&c| c == choice)
    }
}

pub(crate) fn engine_menu() -> &'static EngineMenu {
    static MENU: OnceLock<EngineMenu> = OnceLock::new();
    MENU.get_or_init(|| {
        if ee_base::plat_core::sim::SIM_MODE.get() {
            EngineMenu::simulator(ais())
        } else {
            EngineMenu::new(ais())
        }
    })
}

/// port: the AIs the LAN lobby's player menu offers ([`lobby_menu`] of the manifest).
pub fn lobby_ais() -> Vec<(u64, &'static Entry)> {
    lobby_menu(ais(), classic())
}

/// port: the entries with "lobby_difficulties", each with its lobby choice: the classic first (choice 0, the lobby's
/// Computer), then the others by name. The menu's order is its own: the choices (2 + k, saved with the game options of
/// saved games and scenarios) keep the manifest's.
fn lobby_menu(entries: &[Entry], classic: Option<usize>) -> Vec<(u64, &Entry)> {
    let mut others: Vec<usize> = (0..entries.len()).filter(|&k| Some(k) != classic).collect();
    others.sort_by_cached_key(|&k| entries[k].name.to_ascii_lowercase());
    classic
        .into_iter()
        .chain(others)
        .map(|k| (if Some(k) == classic { CHOICE_CLASSIC } else { CHOICE_FIRST_AI + k as u64 }, &entries[k]))
        .filter(|(_, ai)| !ai.hidden && !ai.lobby_difficulties.is_empty())
        .collect()
}

/// `EECPEngineChoiceText`'s AI branch: the manifest entry a choice names, its lobby text (the id when it has none).
pub fn choice_name(choice: u64) -> Option<Vec<u8>> {
    by_choice(choice).and_then(|k| ais().get(k)).map(|e| e.name.clone())
}

/// `EECPChoiceByName`: classic and random need no manifest (it is read at its first use).
pub fn choice_by_name(name: &[u8]) -> i64 {
    let choice = seat::choice_by_name(name, &[]);
    if choice == CHOICE_CLASSIC as i64 || choice == CHOICE_RANDOM as i64 {
        return choice;
    }
    let ids: Vec<&[u8]> = ais().iter().map(|a| a.id.as_slice()).collect();
    seat::choice_by_name(name, &ids)
}

/// `EECPEngineChoiceCount`: 2 + the manifest's entries.
pub fn ee_cp_engine_choice_count() -> u64 {
    CHOICE_FIRST_AI + ais().len() as u64
}

/// The manifest's AI ids in order (EE-SIM's list of ids).
pub fn engine_ids() -> Vec<String> {
    ais().iter().map(|e| String::from_utf8_lossy(&e.id).into_owned()).collect()
}

// ---- the folder's hash

/// FNV-1a 32 of `data` from `h`; `skip_cr` drops carriage returns (the same scripts written on Windows and elsewhere
/// hash alike).
pub fn hash_bytes(mut h: u32, data: &[u8], skip_cr: bool) -> u32 {
    for &c in data {
        if skip_cr && c == b'\r' {
            continue;
        }
        h ^= u32::from(c);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// Every ais.json (the root's) and *.lua under `folder` (game form, trailing backslash), relative paths with `\`.
fn list_files(folder: &[u8], relative: &[u8], depth: u32, out: &mut Vec<Vec<u8>>) {
    if depth > 8 {
        return;
    }
    let Some(dir_path) = resolve_native(&cat(&[folder, relative])) else { return };
    let Ok(entries) = std::fs::read_dir(dir_path) else { return };
    for entry in entries.flatten() {
        let os_name = entry.file_name();
        #[cfg(unix)]
        let name: Vec<u8> = {
            use std::os::unix::ffi::OsStrExt;
            os_name.as_bytes().to_vec()
        };
        #[cfg(windows)]
        let name: Vec<u8> = os_name.to_string_lossy().into_owned().into_bytes();
        if name == b"." || name == b".." {
            continue;
        }
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if is_dir {
            list_files(folder, &cat(&[relative, &name, b"\\"]), depth + 1, out);
        } else {
            let lower = name.to_ascii_lowercase();
            let lua = lower.len() > 4 && lower.ends_with(b".lua");
            if lua || (relative.is_empty() && lower == b"ais.json") {
                out.push(cat(&[relative, &name]));
            }
        }
    }
}

/// The files' hash order: (the relative path with `/` and in lower case, the path), sorted.
pub fn hash_order(files: Vec<Vec<u8>>) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut keyed: Vec<(Vec<u8>, Vec<u8>)> = files
        .into_iter()
        .map(|f| (f.iter().map(|&c| if c == b'\\' { b'/' } else { c.to_ascii_lowercase() }).collect(), f))
        .collect();
    keyed.sort();
    keyed
}

fn hash_folder(folder: &[u8], mut h: u32) -> u32 {
    let mut files = Vec::new();
    list_files(folder, b"", 0, &mut files);
    for (key, path) in hash_order(files) {
        let Some(text) = read_file(&cat(&[folder, &path])) else { continue };
        let mut k = key.clone();
        k.push(0);
        h = hash_bytes(h, &k, false);
        h = hash_bytes(h, &text, true);
    }
    h
}

/// `EECPAIFolderHash`: ais.json and every .lua of Data\ai, then of EE_AI_SCRIPTS's folder (part of the checksum a
/// joiner must match), once.
pub fn folder_hash() -> u32 {
    static HASH: OnceLock<u32> = OnceLock::new();
    *HASH.get_or_init(|| {
        let h = hash_folder(b"Data\\ai\\", 2_166_136_261);
        let o = override_folder();
        if o.is_empty() {
            h
        } else {
            hash_folder(o, h)
        }
    })
}

/// `EECPAIFolderHash`
pub fn ee_cp_engine_folder_hash() -> u32 {
    folder_hash()
}

// ---- the resolve

/// EE_AI_ENGINE (TEST ONLY): the choices in turn by player id from player 1 (empty: unset); an unknown name is logged
/// and skipped.
fn overrides(output: &ee_sim::world::game_log::GameLog) -> &'static [i64] {
    static CHOICES: OnceLock<Vec<i64>> = OnceLock::new();
    CHOICES.get_or_init(|| {
        let mut out = Vec::new();
        let Some(value) = env("EE_AI_ENGINE").filter(|v| !v.is_empty()) else { return out };
        for name in value.split(|&c| c == b',') {
            let choice = choice_by_name(name);
            if choice >= 0 {
                out.push(choice);
            } else {
                log(output, &cat(&[b"EE_AI_ENGINE: unknown engine '", name, b"' ignored"]));
            }
        }
        out
    })
}

/// `EECPEngineResolve`: the choice a computer player of lobby slot `slot` plays with (seat.rs).
pub fn ee_cp_engine_resolve(
    output: &ee_sim::world::game_log::GameLog,
    choice: u64,
    seed: u64,
    slot: u64,
    player_id: u64,
) -> u64 {
    let o = overrides(output);
    let random: Vec<bool> = ais().iter().take(MAX_AIS).map(|a| a.random).collect();
    seat::resolve(choice, seed, slot, player_id, o, &random)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, random: bool) -> Entry {
        Entry { id: id.as_bytes().to_vec(), random, ..Default::default() }
    }

    #[test]
    fn saved_ai_ids_match_whole_manifest_ids() {
        use ee_sim::ai::manifest::find_id;
        let entries = [entry("boom", false), entry("boom_2", true)];
        assert_eq!(find_id(&entries, b"boom_2"), Some(1));
        assert_eq!(find_id(&entries, b"boom"), Some(0));
        assert_eq!(find_id(&entries, b"boom\0suffix"), None);
        assert_eq!(find_id(&entries, b"BOOM"), None);
        assert_eq!(find_id(&entries, b""), None);
    }

    #[test]
    fn the_summary_lists_ids_and_marks_the_unrandom() {
        assert_eq!(id_list(&[]), b"none");
        assert_eq!(id_list(&[entry("boom", true), entry("classic_lua", false)]), b"boom,classic_lua(not random)");
    }

    #[test]
    fn scripts_are_lua_files_under_folders() {
        assert_eq!(script_path(b"lib.boom"), b"lib\\boom.lua");
        assert_eq!(native(b"Data\\ai\\x")[..9], if cfg!(windows) { *b"Data\\ai\\x" } else { *b"Data/ai/x" });
    }

    #[test]
    fn the_hash_is_fnv1a_without_carriage_returns() {
        assert_eq!(hash_bytes(2_166_136_261, b"", false), 2_166_136_261);
        assert_eq!(hash_bytes(2_166_136_261, b"a", false), 0xe40c_292c);
        assert_eq!(hash_bytes(2_166_136_261, b"a\r", true), 0xe40c_292c);
        assert_ne!(hash_bytes(2_166_136_261, b"a\r", false), 0xe40c_292c);
    }

    #[test]
    fn files_hash_in_lower_case_slash_order() {
        let order = hash_order(vec![b"b.lua".to_vec(), b"Lib\\A.lua".to_vec(), b"ais.json".to_vec()]);
        let keys: Vec<&[u8]> = order.iter().map(|(k, _)| k.as_slice()).collect();
        assert_eq!(keys, [&b"ais.json"[..], b"b.lua", b"lib/a.lua"]);
        assert_eq!(order[2].1, b"Lib\\A.lua");
    }

    #[test]
    fn shipped_ai_choices_keep_saved_ids_and_random_uses_both_visible_ais() {
        let bytes = include_bytes!("../../../data/ai/ais.json");
        let m = manifest::read(json::parse(bytes, serde_json::from_slice), b"ais.json", &mut |_| true);
        assert!(m.log.is_empty(), "{:?}", m.log);
        let menu = EngineMenu::new(&m.entries);
        assert_eq!(menu.choices, [0, 1, 3]);
        let simulator = EngineMenu::simulator(&m.entries);
        assert_eq!(simulator.choices, [0, 1, 2, 3, 4]);
        assert_eq!(simulator.index(4), Some(4));
        assert_eq!(menu.index(4), Some(0));
        assert_eq!(menu.index(2), None);
        assert_eq!(manifest::find_id(&m.entries, b"boom"), Some(0));
        let classic = m.entries.iter().position(|ai| ai.classic);
        let lobby = lobby_menu(&m.entries, classic);
        let names: Vec<_> = lobby.iter().map(|(choice, ai)| (*choice, ai.id.as_slice())).collect();
        assert_eq!(names, [(0, &b"classic_lua"[..]), (3, b"ageofai")]);
        let random: Vec<_> = m.entries.iter().map(|ai| ai.random).collect();
        let picked: std::collections::BTreeSet<_> =
            (0..64).map(|seed| seat::resolve(CHOICE_RANDOM, seed, 1, 1, &[], &random)).collect();
        assert_eq!(picked, [0, 3].into_iter().collect());
        for choice in 2..=4 {
            assert_eq!(seat::resolve(choice, 1, 1, 1, &[], &random), choice);
        }
    }

    #[test]
    fn a_mods_computers_follow_the_games_own_and_replace_none() {
        let output = ee_sim::world::game_log::GameLog::default();
        let own = read_manifest(&output);
        let mine = |manifest: &str| ee_mods::Computers {
            folder: "Mine".into(),
            manifest: manifest.into(),
            scripts: [("mine/main.lua".to_string(), b"return {}".to_vec())].into(),
        };
        let first = mine(
            r#"{"ais":[{"id":"mine","script":"mine.Main","classic":true,"lobby_difficulties":["hard"]},
                {"id":"mine","script":"mine.main"},{"id":"lost","script":"mine.lost"}]}"#,
        );
        let again = mine(r#"{"ais":[{"id":"mine","script":"mine.main"},{"id":"other","script":"mine.main"}]}"#);
        let (all, count) = read_manifests(&output, &[first, again, mine("not a manifest")]);
        assert_eq!((&all[..own.len()], count), (&own[..], own.len()));
        let added: Vec<_> = all[own.len()..].iter().map(|ai| (&ai.id[..], ai.classic)).collect();
        assert_eq!(added, [(&b"mine"[..], false), (b"other", false)]);
    }

    #[test]
    fn a_hidden_entry_keeps_its_slot_even_between_modded_ais() {
        let bytes = br#"{"ais":[{"id":"a","script":"a"},
                     {"id":"old","script":"old","hidden":true,"random":true,"lobby_difficulties":["hard"]},
                     {"id":"b","script":"b"}]}"#;
        let m = manifest::read(json::parse(bytes, serde_json::from_slice), b"ais.json", &mut |_| true);
        assert!(m.log.is_empty());
        assert_eq!(EngineMenu::new(&m.entries).choices, [0, 1, 2, 4]);
        assert!(!m.entries[1].random);
        assert!(lobby_menu(&m.entries, None).is_empty());
    }

    #[test]
    fn the_lobby_menu_has_the_classic_first_then_the_others_by_name() {
        let ai = |id: &[u8], name: &[u8], difficulties: &[&[u8]]| Entry {
            id: id.to_vec(),
            name: name.to_vec(),
            lobby_difficulties: difficulties.iter().map(|d| d.to_vec()).collect(),
            ..Entry::default()
        };
        let entries = [
            ai(b"boom", b"Boom", &[b"easy"]),
            ai(b"ageofai", b"Age of AI", &[b"hard"]),
            ai(b"classic_lua", b"Classic (Lua)", &[b"easy", b"medium", b"hard"]),
            ai(b"hidden", b"Aardvark", &[]),
        ];
        let menu: Vec<(u64, &[u8])> =
            lobby_menu(&entries, Some(2)).into_iter().map(|(choice, e)| (choice, e.id.as_slice())).collect();
        assert_eq!(menu, [(0, &b"classic_lua"[..]), (3, b"ageofai"), (2, b"boom")]);
        assert_eq!(lobby_menu(&entries, None).len(), 3, "no classic: the classic's entry by its name");
    }

    #[test]
    fn classic_and_random_need_no_manifest() {
        assert_eq!(choice_by_name(b"classic"), 0);
        assert_eq!(choice_by_name(b"random"), 1);
    }
}
