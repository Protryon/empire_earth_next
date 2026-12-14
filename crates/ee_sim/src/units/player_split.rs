//! Legacy area iteration and player reason labels.
use super::player::{EeUnitsPlayerIo, EE_UNITS_PLAYER_REASON};
pub const EE_UNITS_PLAYER_X_FIRST_UNIT: i32 = 325;
/// unit `i[0]`'s `mNext`
pub const EE_UNITS_PLAYER_X_NEXT_UNIT: i32 = 326;
/// `gWorld.mPlayers[i[0]] == this`
pub const EE_UNITS_PLAYER_X_STRING: i32 = 340;

/// The reasons' strings (`EE_UNITS_PLAYER_REASON`'s kinds 1..6): `IDS_YOU_HAVE_ALREADY_BUILT_MAXIMUM`,
/// `IDS_YOU_HAVE_REACHED_YOUR_POP_LIMIT`, `IDS_UNIT_EXCEEDS_POP_LIMIT`, `IDS_NOT_ENOUGH_RESOURCES_FOR_CONSTRUCTION`,
/// `IDS_NOT_ENOUGH_RESOURCES_TO_RESEARCH_THIS_TECHNOLOGY`, `IDS_MAXIMUM_NUMBER_OF_IMPROVEMENTS_HAVE_BEEN`
const REASONS: [i64; 7] = [0, 23001, 23000, 10059, 10042, 10061, 10060];

/// One answer of the C++.
pub(crate) type Call<'a> = &'a mut dyn FnMut(i32, &mut EeUnitsPlayerIo) -> i64;

pub(crate) fn split(op: i32, io: &mut EeUnitsPlayerIo, f: Call) -> Option<i64> {
    if op != EE_UNITS_PLAYER_REASON {
        return None;
    }
    let mut text = EeUnitsPlayerIo::default();
    text.i[0] = REASONS[io.i[1] as usize];
    text.i[1] = io.i[0];
    f(EE_UNITS_PLAYER_X_STRING, &mut text);
    Some(0)
}
