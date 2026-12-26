//! Localized cheat names and chat input shared by both game clients.
//! Parsing is separate from simulation authorization and execution.
use ee_base::plat_core::utf8;
use std::collections::BTreeMap;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Goto([f32; 2]),
    Find(u32),
    Code(i32),
}

/// The cheat table (`mCodes`, `mIsSinglePlayerOnly`).
#[derive(Debug, Default)]
pub struct Codes {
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

impl Codes {
    /// `Init`: every cheat's lowered text with its code, and whether it is single-player only.
    pub fn new(mut string: impl FnMut(u32) -> Vec<u8>) -> Self {
        let mut t = Codes::default();
        for (id, code, single) in TABLE {
            let text = lower(&string(id));
            t.codes.entry(text).or_insert(code);
            t.single_player.entry(code).or_insert(single);
        }
        t
    }

    /// `LookUp`: the code of a lowered text, 0 when unknown or single-player only in a multiplayer game.
    pub fn look_up(&self, multiplayer: impl FnOnce() -> bool, text: &[u8]) -> i32 {
        let code = self.codes.get(text).copied().unwrap_or(0);
        if code != 0 && self.single_player.get(&code).is_none_or(|&s| s) && multiplayer() {
            return 0;
        }
        code
    }

    /// `ParseCheatCode`: "goto x y" and "find [player] id" move the camera (code 0); otherwise a trailing number is
    /// the parameter (`parameter` untouched when none) and the rest, lowered, is looked up.
    pub fn parse(&self, text: &[u8], parameter: &mut i32, multiplayer: impl FnOnce() -> bool) -> Input {
        let tokens: Vec<&[u8]> = text.split(|&c| c == b' ').filter(|t| !t.is_empty()).collect();
        if text.starts_with(b"goto") {
            if tokens.len() == 3 {
                return Input::Goto([atof(tokens[1]), atof(tokens[2])]);
            }
            Input::Code(0)
        } else if text.starts_with(b"find") {
            if tokens.len() >= 2 {
                let mut id = u32::MAX;
                if tokens.len() == 2 {
                    id = atoi(tokens[1]) as u32;
                } else if tokens.len() == 3 {
                    id = (atoi(tokens[1]).wrapping_shl(24)).wrapping_add(atoi(tokens[2])) as u32;
                }
                if id != u32::MAX {
                    return Input::Find(id);
                }
            }
            Input::Code(0)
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
            Input::Code(self.look_up(multiplayer, &lower(&z)))
        }
    }

    /// `ListCheatCodes`: the codes in the chat log, up to five a line after the "Cheat:" title.
    pub fn list(mut string: impl FnMut(u32) -> Vec<u8>) -> [Vec<u8>; 6] {
        let title = string(IDS_INGAME_CHEAT);
        LIST.map(|row| {
            let mut line = title.clone();
            for (i, id) in row.into_iter().enumerate() {
                if i > 0 {
                    line.extend_from_slice(b"     ");
                }
                if id != 0 {
                    line.extend(string(id));
                }
            }
            line
        })
    }
}
