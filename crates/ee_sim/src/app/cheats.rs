//! `EECheatCodes` (src/Empire Earth/Empire Earth/EECheatCodes.cpp): the cheat table built from the string
//! resources, the chat line's parse ("goto x y", "find [player] id", a code with a trailing number), the lookup,
//! the code list for the chat log and `ApplyCheatCode` dispatch. The game supplies text and camera commands.
//! Accepted actions run against the simulation session.
//!
//! Texts are the game's UTF-8 bytes (D6); lowering and the character steps are ee_plat_core's `PlatMbs*`, as the
//! C++ called them.

use crate::game_ids::ResourceType;
use crate::ids::PlayerId;
use ee_base::plat_core::utf8;
use std::collections::BTreeMap;
#[cfg(not(test))]
mod actions;
#[cfg(not(test))]
pub use actions::CheatOutput;

/// The string resources' ids (ee/EEStringIDs.h).
const IDS_HEADSHOT: u32 = 30622;
const IDS_SOMEBODY_SET_UP_US_BOMB: u32 = 30623;
const IDS_COLUMBUS: u32 = 30624;
const IDS_ASUS_DRIVERS: u32 = 30625;
const IDS_ATM: u32 = 30626;
const IDS_YOU_SAID_WOOD: u32 = 30627;
const IDS_ROCK_ROLL: u32 = 30628;
const IDS_CREATINE: u32 = 30629;
const IDS_ALL_YOUR_BASE_ARE_BELONG_TO_US: u32 = 30631;
const IDS_BAM: u32 = 30632;
const IDS_BRAINSTORM: u32 = 30633;
const IDS_BOSTON_FOOD_SUCKS: u32 = 30635;
const IDS_BOSTON_RENT: u32 = 30636;
const IDS_UH_SMOKE: u32 = 30637;
const IDS_SLIMFAST: u32 = 30638;
const IDS_MINE_YOUR_OWN_BUSINESS: u32 = 30639;
const IDS_GIRLYMAN: u32 = 30640;
const IDS_BIG_DIG: u32 = 30642;
const IDS_MY_NAME_IS_METHOS: u32 = 30643;
const IDS_QUOTABLE_PATELLA: u32 = 30644;
const IDS_DISPLAY_CHEATS: u32 = 30645;
const IDS_I_HAVE_POWER: u32 = 30667;
const IDS_COFFEE_TRAIN: u32 = 30668;
const IDS_AHHHCOOL: u32 = 30669;
const IDS_FRIENDLY_SKIES: u32 = 30670;
const IDS_INGAME_CHEAT: u32 = 30671;

/// `Init`'s table: each cheat's string, its code and whether it is single-player only, in the original's order
/// (`atm` twice: the map keeps the first).
const TABLE: [(u32, i32, bool); 26] = [
    (IDS_HEADSHOT, 1, true),
    (IDS_SOMEBODY_SET_UP_US_BOMB, 2, true),
    (IDS_COLUMBUS, 3, false),
    (IDS_ASUS_DRIVERS, 4, false),
    (IDS_ATM, 5, false),
    (IDS_BOSTON_FOOD_SUCKS, 6, false),
    (IDS_YOU_SAID_WOOD, 7, false),
    (IDS_ATM, 5, false),
    (IDS_ROCK_ROLL, 8, false),
    (IDS_CREATINE, 9, false),
    (IDS_ALL_YOUR_BASE_ARE_BELONG_TO_US, 0xb, false),
    (IDS_BAM, 0xc, false),
    (IDS_BRAINSTORM, 0xd, false),
    (IDS_BOSTON_RENT, 0xe, false),
    (IDS_UH_SMOKE, 0xf, false),
    (IDS_SLIMFAST, 0x10, false),
    (IDS_MINE_YOUR_OWN_BUSINESS, 0x11, false),
    (IDS_GIRLYMAN, 0x12, false),
    (IDS_BIG_DIG, 0x14, false),
    (IDS_MY_NAME_IS_METHOS, 0x15, false),
    (IDS_QUOTABLE_PATELLA, 0x16, false),
    (IDS_DISPLAY_CHEATS, 0x17, false),
    (IDS_I_HAVE_POWER, 0x18, false),
    (IDS_COFFEE_TRAIN, 0x19, false),
    (IDS_AHHHCOOL, 0x1a, false),
    (IDS_FRIENDLY_SKIES, 0x1b, false),
];

/// `ListCheatCodes`' lines: up to five strings each (0: an empty slot).
const LIST: [[u32; 5]; 6] = [
    [IDS_HEADSHOT, IDS_SOMEBODY_SET_UP_US_BOMB, IDS_COLUMBUS, IDS_ASUS_DRIVERS, IDS_ATM],
    [IDS_BOSTON_FOOD_SUCKS, IDS_YOU_SAID_WOOD, IDS_ATM, IDS_ROCK_ROLL, IDS_CREATINE],
    [0, IDS_ALL_YOUR_BASE_ARE_BELONG_TO_US, IDS_BAM, IDS_BRAINSTORM, IDS_BOSTON_RENT],
    [IDS_UH_SMOKE, IDS_SLIMFAST, IDS_MINE_YOUR_OWN_BUSINESS, IDS_GIRLYMAN, 0],
    [IDS_BIG_DIG, IDS_MY_NAME_IS_METHOS, IDS_QUOTABLE_PATELLA, IDS_DISPLAY_CHEATS, 0],
    [IDS_I_HAVE_POWER, IDS_COFFEE_TRAIN, IDS_AHHHCOOL, IDS_FRIENDLY_SKIES, 0],
];

/// `all your base`' and `my name is methos`' order.
const ALL: [ResourceType; 5] =
    [ResourceType::STONE, ResourceType::GOLD, ResourceType::WOOD, ResourceType::FOOD, ResourceType::IRON];

/// A decoded action for one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheatAction {
    /// `RevealMap`: every unit of the player killed (`all` false: the local player's selection and viewed unit
    /// spared)
    Kill {
        all: bool,
    },
    /// `ExploreMap`, `MakeWorldVisible` (the local player only: a message), `ResearchAll`
    Explore,
    MakeVisible,
    ResearchAll,
    /// `AdvanceEpoch(epoch)` (the epoch's checks are the C++'s)
    AdvanceEpoch(i32),
    RestorePower,
    Heal,
    Refuel,
    /// `ToggleInstantBuild`
    ToggleInstantBuild,
    /// `SetPhysicsFlagForPlayer` (`win`: the game ends as a victory when the player is the local one) and
    /// `ClearPhysicsFlagForPlayer` (as a defeat)
    EndGame {
        win: bool,
    },
    /// `AddResource(resource, amount)`, `ClearResource(resource)`
    AddResource(ResourceType, i32),
    ClearResource(ResourceType),
}

/// Application services used by the cheat decoder.
pub trait CheatHost {
    /// `gResource->GetString(id)`'s bytes
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// `gCommunications->GetIsMultiplayerSession()`
    fn multiplayer(&mut self) -> bool;
    /// `gUserInterface->AddChatLogEntry(line, 0)`
    fn chat(&mut self, line: &[u8]);
    /// "goto": the camera to the map's closest tile of (x, y), when there is a map and a tile
    fn goto(&mut self, x: f32, y: f32, sim_world: &mut crate::World);
    /// "find": the camera to the unit's tile, when there is such a unit
    fn find(&mut self, id: u32, sim_world: &mut crate::World);
}

/// The cheat table (`mCodes`, `mIsSinglePlayerOnly`).
#[derive(Debug, Default)]
pub struct EeAppCheats {
    codes: BTreeMap<Vec<u8>, i32>,
    single_player: BTreeMap<i32, bool>,
}

/// `PlatMbsLwr` of a text.
fn lower(text: &[u8]) -> Vec<u8> {
    let mut z = text.to_vec();
    let end = z.iter().position(|&b| b == 0).unwrap_or(z.len());
    utf8::map_in_place(&mut z[..end], utf8::fold);
    z
}

/// C's `atoi`: leading white space, a sign, the digits (wrapping).
fn atoi(text: &[u8]) -> i32 {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = i < text.len() && text[i] == b'-';
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        i += 1;
    }
    let mut v: i32 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((text[i] - b'0') as i32);
        i += 1;
    }
    if negative {
        v.wrapping_neg()
    } else {
        v
    }
}

/// C's `atof` then `(float)`: leading white space, then the longest decimal number (sign, digits, a point, an
/// exponent), "inf"/"infinity"/"nan" in any case; 0 when none.
fn atof(text: &[u8]) -> f32 {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let rest = &text[i..];
    let sign_len = usize::from(rest.first().is_some_and(|&c| c == b'-' || c == b'+'));
    let word = rest[sign_len..].to_ascii_lowercase();
    let negative = sign_len == 1 && rest[0] == b'-';
    if word.starts_with(b"inf") || word.starts_with(b"nan") {
        let v = if word.starts_with(b"inf") { f64::INFINITY } else { f64::NAN };
        return (if negative { -v } else { v }) as f32;
    }
    let mut end = sign_len;
    let digits = |from: usize| rest[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let whole = digits(end);
    end += whole;
    let mut fraction = 0;
    if rest.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return 0.0;
    }
    if matches!(rest.get(end), Some(b'e' | b'E')) {
        let mut e = end + 1;
        if matches!(rest.get(e), Some(b'-' | b'+')) {
            e += 1;
        }
        let n = digits(e);
        if n > 0 {
            end = e + n;
        }
    }
    let mut s = String::from_utf8_lossy(&rest[..end]).into_owned();
    if s.ends_with('.') {
        s.push('0');
    }
    s.parse::<f64>().unwrap_or(0.0) as f32
}

impl EeAppCheats {
    /// `Init`: every cheat's lowered text with its code, and whether it is single-player only.
    pub fn new(h: &mut impl CheatHost) -> Self {
        let mut t = EeAppCheats::default();
        for (id, code, single) in TABLE {
            let text = lower(&h.string(id));
            t.codes.entry(text).or_insert(code);
            t.single_player.entry(code).or_insert(single);
        }
        t
    }

    /// `LookUp`: the code of a lowered text, 0 when unknown or single-player only in a multiplayer game.
    pub fn look_up(&self, h: &mut impl CheatHost, text: &[u8]) -> i32 {
        let code = self.codes.get(text).copied().unwrap_or(0);
        if code != 0 && self.single_player.get(&code).is_none_or(|&s| s) && h.multiplayer() {
            return 0;
        }
        code
    }

    /// `ParseCheatCode`: "goto x y" and "find [player] id" move the camera (code 0); otherwise a trailing number is
    /// the parameter (`parameter` untouched when none) and the rest, lowered, is looked up.
    pub fn parse(
        &self,
        h: &mut impl CheatHost,
        text: &[u8],
        code: &mut i32,
        parameter: &mut i32,
        sim_world: &mut crate::World,
    ) {
        let tokens: Vec<&[u8]> = text.split(|&c| c == b' ').filter(|t| !t.is_empty()).collect();
        if text.starts_with(b"goto") {
            if tokens.len() == 3 {
                h.goto(atof(tokens[1]), atof(tokens[2]), sim_world);
            }
            *code = 0;
        } else if text.starts_with(b"find") {
            if tokens.len() >= 2 {
                let mut id = u32::MAX;
                if tokens.len() == 2 {
                    id = atoi(tokens[1]) as u32;
                } else if tokens.len() == 3 {
                    id = (atoi(tokens[1]).wrapping_shl(24)).wrapping_add(atoi(tokens[2])) as u32;
                }
                if id != u32::MAX {
                    h.find(id, sim_world);
                }
            }
            *code = 0;
        } else {
            let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
            let mut z = text[..end].to_vec();
            let length = utf8::char_len(&z);
            if length > 1 {
                let mut last = utf8::bytes_of_chars(&z, length - 2);
                let tail = &z[last..];
                *parameter = atoi(tail);
                if *parameter != 0 || tail == b" 0" {
                    if *parameter as u32 > 9 && last > 0 {
                        last = utf8::prev(&z, last);
                    }
                    z.truncate(last);
                }
            }
            *code = self.look_up(h, &lower(&z));
        }
    }

    /// `ListCheatCodes`: the codes in the chat log, up to five a line after the "Cheat:" title.
    pub fn list(&self, h: &mut impl CheatHost) {
        let title = h.string(IDS_INGAME_CHEAT);
        for row in LIST {
            let mut line = title.clone();
            for (i, id) in row.into_iter().enumerate() {
                if i > 0 {
                    line.extend_from_slice(b"     ");
                }
                if id != 0 {
                    line.extend(h.string(id));
                }
            }
            h.chat(&line);
        }
    }
}

/// A parsed invocation, after resolving the sender's network slot.
/// The kill command can name a different player in its parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheatCall {
    pub code: i32,
    pub player: PlayerId,
    pub parameter: i32,
}

/// An admitted code can issue several actions. Pause at a local output
/// so a visibility message is sent before the next action runs.
pub struct CheatPlan {
    player: PlayerId,
    actions: std::vec::IntoIter<CheatAction>,
    list: bool,
}

impl CheatPlan {
    pub fn decode(call: CheatCall, enabled: bool, count: u32) -> Option<Self> {
        use CheatAction::*;
        let CheatCall { code, mut player, parameter } = call;
        if !enabled || (code != 1 && code != 0x17 && u32::from(player.raw()) >= count) {
            return None;
        }
        let resources = || ALL.map(|r| AddResource(r, 100000));
        let actions = match code {
            1 => {
                // With eleven or more players, a direct slot has priority
                // over the alternate form that adds ten to the slot.
                let target = parameter as u32;
                let all = target < count;
                let slot = if all { target } else { target.checked_sub(10)? };
                if slot >= count {
                    return None;
                }
                player = PlayerId::from_index(slot as usize)?;
                vec![Kill { all }]
            }
            2 => vec![EndGame { win: true }],
            3 => vec![Explore],
            4 => vec![MakeVisible],
            5 => vec![AddResource(ResourceType::GOLD, 1000)],
            7 => vec![AddResource(ResourceType::WOOD, 1000)],
            6 => vec![AddResource(ResourceType::FOOD, 1000)],
            8 => vec![AddResource(ResourceType::STONE, 1000)],
            9 => vec![AddResource(ResourceType::IRON, 1000)],
            0xb => resources().to_vec(),
            0xc => vec![AdvanceEpoch(parameter.wrapping_sub(1))],
            0xd => vec![ToggleInstantBuild],
            0xe => vec![ClearResource(ResourceType::GOLD)],
            0xf => vec![ClearResource(ResourceType::WOOD)],
            0x10 => vec![ClearResource(ResourceType::FOOD)],
            0x11 => vec![ClearResource(ResourceType::STONE)],
            0x12 => vec![ClearResource(ResourceType::IRON)],
            0x14 => ALL.map(ClearResource).to_vec(),
            0x15 => {
                let mut actions = resources().to_vec();
                actions.extend([Explore, MakeVisible, ToggleInstantBuild, ResearchAll]);
                actions
            }
            0x16 => vec![ResearchAll],
            0x17 => Vec::new(),
            0x1a => vec![EndGame { win: false }],
            0x18 => vec![RestorePower],
            0x19 => vec![Heal],
            0x1b => vec![Refuel],
            _ => return None,
        };
        Some(Self { player, actions: actions.into_iter(), list: code == 0x17 })
    }

    #[cfg(test)]
    pub(super) fn into_parts(self) -> (u32, Vec<CheatAction>, bool) {
        (self.player.raw().into(), self.actions.collect(), self.list)
    }

    #[cfg(not(test))]
    pub fn advance(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<CheatOutput> {
        if std::mem::take(&mut self.list) {
            return Some(CheatOutput::List);
        }
        self.actions.find_map(|action| action.apply(owner, self.player, sim_world))
    }
}
