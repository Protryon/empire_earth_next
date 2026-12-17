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
        requester: u64,
        local: u64,
        rules: RequestRules,
    ) -> Result<i32, crate::units::player_objects::CivRefusal> {
        let refuse = || crate::units::player_objects::CivRefusal::snapshot(world, requester, local);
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
            let file = self.name.split(|&b| b == 0).next().unwrap_or_default();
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
