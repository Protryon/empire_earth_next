//! A civilization file read and applied, and a player's upgrade request granted, in Rust (the civilization builder
//! lane, round 2): `EELoadCivilization`'s bytes (0x280840: the legacy binary form, its (category << 6) | level ids
//! converted, or the keyed text the builder writes), `EEApplyCivilizationFile` (0x2806e7: the AI's premade
//! civilizations, the campaign's, the player resets') and `EECBRequestUpgrades` (0x280a05: the server's grant of a
//! player's request, or the chat line refusing it).
//!
//! Discovery and localization supply an owned civilization before gameplay starts.
//! The server validates requests separately over the incoming message snapshot.

use crate::tech::civ::{self, EeTechCivUpgrade};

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
    // a name read short is not set, and the count is read from the same place
    if let Ok(name) = r.take(length as usize) {
        out.name = Some(ee_base::ustring::until_nul(name).to_vec());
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
    match ee_data::civ_text::civ_read(bytes, file) {
        Ok((name, keys)) => {
            out.name = Some(ee_base::ustring::until_nul(&name).to_vec());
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

/// The current game's options decide whether a premade file is mandatory.
/// Budget checks use the lobby options, which may differ in the editor.
#[derive(Clone, Copy, Debug, Default)]
pub struct RequestOptions {
    pub allow_custom: bool,
    pub scenario: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RequestRules {
    pub game: Option<RequestOptions>,
    pub editor: bool,
    pub lobby_custom: bool,
}

/// The original network string and ordered upgrades. Validate the entire
/// choice against one roster, catalog and purchase history. The caller
/// sends the approval (including the localized name ID) or refusal chat
/// after releasing the borrow. Only a later approval spends the points.
pub struct UpgradeRequest<'a> {
    pub name: &'a [u8],
    pub upgrades: &'a [EeTechCivUpgrade],
}

impl UpgradeRequest<'_> {
    pub fn validate(
        self,
        world: &crate::World,
        requester: Option<crate::ids::PlayerHandle>,
        local: Option<crate::ids::PlayerHandle>,
        rules: RequestRules,
    ) -> Result<i32, crate::units::player_objects::CivRefusal> {
        let refuse = || {
            crate::units::player_objects::CivRefusal::snapshot(
                world,
                crate::ids::PlayerHandle::opt_u64(requester),
                crate::ids::PlayerHandle::opt_u64(local),
            )
        };
        let player = world.player_by_handle(requester).ok_or_else(refuse)?;
        let game = rules.game.unwrap_or_default();
        let unrestricted = rules.editor || game.scenario;
        if rules.game.is_some() && !unrestricted && player.saved.mCivUpgradesPurchased {
            return Err(refuse());
        }
        let tables = world.tech().civ_tables();
        let name_id = if unrestricted || game.allow_custom {
            0
        } else {
            let file = ee_base::ustring::until_nul(self.name);
            let characters = ee_base::plat_core::utf8::char_len(self.name) as u32;
            let (matches, id) = tables.match_file(file, self.name, characters, self.upgrades);
            if !matches {
                return Err(refuse());
            }
            id
        };
        let allow_custom = crate::world::WorldView::from_world(world)
            .map_or(rules.lobby_custom, |view| view.lobby_options().get().mAllowCustomCivs);
        let civ = &player.civilization;
        if !super::civilization::ee_tech_civ_can_afford_all(
            tables,
            civ.mPurchasedUpgrades.as_slice(),
            self.upgrades,
            civ.mAvailablePoints,
            allow_custom,
        ) {
            return Err(refuse());
        }
        Ok(name_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> CivFile {
        let rules = ee_data::rules::Rules::default();
        read_file(&civ::CivTables::default(), &rules, bytes, b"a.civ")
    }

    #[test]
    fn a_legacy_name_ends_at_its_nul() {
        let file = read(b"\x05\0\0\0Ro\0me\x01\0\0\0\x41\0\0\0");
        assert_eq!((file.result, file.name), (0, Some(b"Ro".to_vec())));
        assert_eq!(file.upgrades, [civ::from_legacy(0x41)]);
        assert_eq!(read(b"\0\0\0\0\0\0\0\0").name, Some(Vec::new()));
    }

    /// The name's bytes are not there: no name, and the count is read where the name would have begun.
    #[test]
    fn a_name_longer_than_the_file_is_not_set() {
        let file = read(b"\xff\xff\xff\xff\x01\0\0\0\x41\0\0\0");
        assert_eq!((file.result, file.name), (0, None));
        assert_eq!(file.upgrades, [civ::from_legacy(0x41)]);
        assert_ne!(read(b"\xff\xff\xff\xff").result, 0);
    }
}
