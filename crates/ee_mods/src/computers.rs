//! The computer players that a mod adds: its `Data/ai`, laid out as the game's own: `ais.json` with their entries, and
//! their Lua scripts. They run where the game's own do (`ee_sim::ai`), not in this crate's states: here the files are
//! read, once, and checked against those that are there already.

use crate::media::{data_folder, entries};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "ais.json";

/// What a mod has in `Data/ai`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Computers {
    /// The mod's folder, for messages.
    pub folder: String,
    /// The text of its ais.json.
    pub manifest: Vec<u8>,
    /// Its scripts by their names below `Data/ai`, in lower case (`mine/main.lua`).
    pub scripts: BTreeMap<String, Vec<u8>>,
}

/// The scripts below a folder by name in lower case, and ais.json; what else is there is told in `log`.
fn files(folder: &Path, below: &str, out: &mut BTreeMap<String, PathBuf>, log: &mut Vec<String>) {
    for (file, path) in entries(folder) {
        let name = format!("{below}{}", file.to_ascii_lowercase());
        // (what `require` can name: 96 letters, digits and _ with its folders)
        let is_module = |stem: &str| {
            !stem.is_empty() && stem.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') && name.len() <= 100
        };
        if path.is_dir() && is_module(&file) {
            files(&path, &format!("{name}/"), out, log);
        } else if name == MANIFEST || file.to_ascii_lowercase().strip_suffix(".lua").is_some_and(is_module) {
            out.insert(name, path);
        } else {
            log.push(format!("Data/ai/{name}: not a file the game reads"));
        }
    }
}

/// The names of the scripts in the game's own folder.
pub(crate) fn own_scripts(folder: Option<&Path>) -> Vec<String> {
    let mut found = BTreeMap::new();
    if let Some(folder) = folder {
        files(folder, "", &mut found, &mut Vec::new());
    }
    found.into_keys().filter(|name| name != MANIFEST).collect()
}

/// Reads the computer players of a mod's `folders` (its own, then those it uses on top, which win). None: it adds
/// none. `there` holds the scripts of the game and of the mods before: a mod may not replace one, so an AI plays the
/// same whichever mods run beside it.
pub(crate) fn read(
    title: &str,
    folders: &[PathBuf],
    cosmetic: bool,
    there: &[String],
    log: &mut Vec<String>,
) -> Result<Option<Computers>, String> {
    let mut found = BTreeMap::new();
    for data in folders.iter().filter_map(|f| data_folder(f)) {
        for (_, path) in
            entries(&data).into_iter().filter(|(name, path)| name.eq_ignore_ascii_case("ai") && path.is_dir())
        {
            files(&path, "", &mut found, log);
        }
    }
    if found.is_empty() {
        return Ok(None);
    }
    if cosmetic {
        return Err("it is a cosmetic mod and adds computer players (kind = simulation in its mod.ini)".to_string());
    }
    if let Some(name) = found.keys().find(|name| there.contains(name)) {
        return Err(format!(
            "its Data/ai/{name}: the game or a mod before it has that script; a mod's go in a folder of its own"
        ));
    }
    let mut computers = Computers { folder: title.to_string(), ..Default::default() };
    for (name, path) in found {
        let text = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if name == MANIFEST {
            computers.manifest = text;
        } else {
            computers.scripts.insert(name, text);
        }
    }
    if computers.manifest.is_empty() {
        return Err(format!("its Data/ai has no {MANIFEST}, which lists its computer players"));
    }
    log.push(format!("{} script(s) of computer players", computers.scripts.len()));
    Ok(Some(computers))
}

impl Computers {
    /// The bytes that tell these from others, for the sum that every player of a game must share.
    pub fn identity(&self) -> Vec<u8> {
        let files = self.scripts.iter().map(|(name, text)| (name.as_str(), text));
        let mut bytes = Vec::new();
        for (name, text) in files.chain([(MANIFEST, &self.manifest)]) {
            bytes.extend([name.as_bytes(), &[0xff], text, &[0xff]].concat());
        }
        bytes
    }
}
