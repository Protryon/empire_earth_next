//! A civilization file read and applied, and a player's upgrade request granted, in Rust (the civilization builder
//! lane, round 2): `EELoadCivilization`'s bytes (0x280840: the legacy binary form, its (category << 6) | level ids
//! converted, or the keyed text the builder writes), `EEApplyCivilizationFile` (0x2806e7: the AI's premade
//! civilizations, the campaign's, the player resets') and `EECBRequestUpgrades` (0x280a05: the server's grant of a
//! player's request, or the chat line refusing it).
//!
//! Discovery and localization supply an owned civilization before gameplay starts.
//! The server validates requests separately over the incoming message snapshot.

use crate::tech::civ::{self, EeTechCivUpgrade, CIV_OK};

/// `kErrorFailed`: a keyed text the game cannot read
pub(crate) const CIV_FAILED: i32 = 9;

/// What a civilization file's bytes give (`EELoadCivilization` after the file opened).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CivFile {
    pub result: i32,
    /// the name, when the file sets it (the caller's name is kept otherwise)
    pub name: Option<Vec<u8>>,
    /// the upgrades read, appended to the caller's
    pub upgrades: Vec<EeTechCivUpgrade>,
    /// a keyed text's problem, shown to the player
    pub error: Option<Vec<u8>>,
}

/// Whether bytes are a keyed text (`eedata` or a comment first) rather than the legacy binary form.
pub fn is_keyed(bytes: &[u8]) -> bool {
    bytes.len() >= 6 && (bytes.starts_with(b"eedata") || bytes[0] == b'#')
}

/// A civilization file's bytes: `file` its name (`<name>.civ`, the keyed text's messages' place).
pub fn read_file(tables: &civ::CivTables, rules: &ee_data::rules::Rules, bytes: &[u8], file: &[u8]) -> CivFile {
    if is_keyed(bytes) {
        return read_keyed(tables, rules, bytes, file);
    }
    let mut out = CivFile::default();
    let mut r = civ::Reader::new(bytes);
    let length = match r.u32() {
        Ok(n) => n,
        Err(e) => {
            out.result = e;
            return out;
        }
    };
    if length == 0 {
        out.name = Some(Vec::new());
    } else {
        // the original's 0x200-byte buffer, zeroed, then the name's bytes (a name read short is not set)
        let mut name = vec![0u8; length as usize];
        if r.bytes(&mut name) == CIV_OK {
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            name.truncate(end);
            out.name = Some(name);
        }
    }
    let count = match r.u32() {
        Ok(n) => n,
        Err(e) => {
            out.result = e;
            return out;
        }
    };
    for _ in 0..count {
        match r.u32() {
            Ok(legacy) => out.upgrades.push(civ::from_legacy(legacy)),
            Err(e) => {
                out.result = e;
                break;
            }
        }
    }
    out
}

/// A keyed text (`EEReadKeyedCivilization`): the name, then each key as an upgrade until one is not.
fn read_keyed(tables: &civ::CivTables, rules: &ee_data::rules::Rules, bytes: &[u8], file: &[u8]) -> CivFile {
    let mut out = CivFile::default();
    match ee_data::ffi::civ_read(bytes, file) {
        Ok((name, keys)) => {
            out.name = Some(name.split(|&b| b == 0).next().unwrap_or(&[]).to_vec());
            for (key, line) in keys {
                match tables.find_upgrade_key(rules, &key) {
                    Some(u) => out.upgrades.push(u),
                    None => {
                        let mut e = file.to_vec();
                        e.extend_from_slice(b" line ");
                        e.extend_from_slice(line.to_string().as_bytes());
                        e.extend_from_slice(b": '");
                        e.extend_from_slice(&key);
                        e.extend_from_slice(b"' is not an upgrade (<dbcivilization id>.<civbuilder attribute id>)");
                        out.error = Some(e);
                        break;
                    }
                }
            }
        }
        Err(e) => out.error = Some(e),
    }
    if out.error.is_some() {
        out.result = CIV_FAILED;
    }
    out
}

/// A resolved file or an offline AI choice. The name is already localized.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Civilization {
    pub name: Vec<u8>,
    pub upgrades: Vec<EeTechCivUpgrade>,
}

impl Civilization {
    /// Game files take the premade name by filename even if the checksum
    /// differs. User files keep their own name.
    pub fn premade_name(&self, tables: &civ::CivTables, file: &[u8], characters: u32) -> Option<i32> {
        let (_, id) = tables.match_file(file, &self.name, characters, &self.upgrades);
        (id != 0).then_some(id)
    }
}

pub trait UpgradeRequest {
    fn can_buy(&mut self) -> bool;
    fn purchased(&mut self) -> bool;
    fn accepts_custom(&mut self) -> bool;
    fn details(&self) -> (&[u8], u32, &[EeTechCivUpgrade]);
    fn can_afford_all(&mut self) -> bool;
    fn grant(&mut self, name_id: i32);
    fn refuse(&mut self);
}

/// `EECBRequestUpgrades` validated against the supplied civilization catalog.
pub fn request_upgrades_in(h: &mut impl UpgradeRequest, tables: &civ::CivTables) -> bool {
    let allowed = !h.can_buy() || !h.purchased();
    let mut name_id = 0;
    let valid = h.accepts_custom() || {
        let (text, characters, upgrades) = h.details();
        let file = text.split(|&b| b == 0).next().unwrap_or_default();
        let (matches, id) = tables.match_file(file, text, characters, upgrades);
        name_id = id;
        matches
    };
    if allowed && valid && h.can_afford_all() {
        h.grant(name_id);
        true
    } else {
        h.refuse();
        false
    }
}

/// `EECBRequestUpgrades` validated against `owner`'s civilization catalog after releasing its borrow.
pub fn request_upgrades_for(owner: &dyn crate::world::game_hooks::GameWorld, h: &mut impl UpgradeRequest) -> bool {
    let tables = civ::catalog_in(owner);
    request_upgrades_in(h, &tables)
}

/// `EECBRequestUpgrades`: a player's request granted when allowed (one purchase when the options limit it), valid
/// (a premade civilization unless custom ones are allowed, a scenario or the editor) and affordable; otherwise
/// refused. The host's name is the requested civilization's (the premade test reads it as the file's too).
#[cfg(test)]
pub fn request_upgrades(h: &mut impl UpgradeRequest) -> bool {
    let tables = civ::catalog();
    request_upgrades_in(h, &tables)
}
