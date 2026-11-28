//! The EE lobby glue's field ops on the game's records (R6 WON lobby and network round 41): the options' and the
//! players' fields the glue reads and writes (ee_won_lobby gluesplit.rs maps a field to its op) were one C++ case
//! each in EELobbyGlueHost.cpp; they are answered here on `EeAppOptionsFields` and `EeAppOptionsPlayerFields`, the
//! records `EEGameOptions` and `EEGameOptionsPlayer` derive from (first and only bases, so the C++ object's address
//! is the record's). The game's options are `gWorld.mLobbyOptions` (gamecpp `LobbyOptions`); the player being made
//! is the glue host's `sEELobbyPlayer` (its `PlayerRecord` op). Bound with the game's glue host
//! ([`ee_app_won_glue_set_game_host`]); the drivers' scripted hosts still see every op.

use std::os::raw::{c_long, c_ulong};
use std::sync::atomic::{AtomicUsize, Ordering};

use ee_won_lobby::eeglue::{EeWonEeGlueHostFn, EeWonEeGlueOp as Op};
use ee_won_lobby::gluesplit::Out;

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::gamecpp::{rec, O};

/// `gWorld.mLobbyOptions`' record.
fn lobby<'a>() -> &'a mut EeAppOptionsFields {
    // SAFETY: the world's member, alive for the process
    unsafe { &mut *rec(O::LobbyOptions, 0) }
}

/// `sEELobbyPlayer`'s record (the player being made).
fn made<'a>(out: Out) -> &'a mut EeAppOptionsPlayerFields {
    // SAFETY: the glue host's static, alive for the process
    unsafe { &mut *(out(Op::PlayerRecord, 0, 0, 0, 0, 0, 0) as *mut EeAppOptionsPlayerFields) }
}

/// `sEELobbyHostMe`'s record (the host's own player: `HostMe`).
fn host_me<'a>(out: Out) -> &'a mut EeAppOptionsPlayerFields {
    // SAFETY: the glue host's static, alive for the process
    unsafe { &mut *(out(Op::HostMe, 0, 0, 0, 0, 0, 0) as *mut EeAppOptionsPlayerFields) }
}

/// The start's copied player's type (the glue host's `sEELobbyStartPlayer.mType`; the copy had no other reader).
static START_TYPE: AtomicUsize = AtomicUsize::new(0);

/// `gMouse->mPointer = (long)a`.
#[cfg(not(test))]
fn mouse_set_pointer(a: isize) {
    use crate::rts::mouse::MouseCpp;
    let mouse = crate::gamecpp::globals::get!(gMouse) as usize;
    // SAFETY: the game's live mouse (the lobby sets its pointer only while it runs), its record
    unsafe { (*ee_base::shim::ShimFfi.fields(mouse)).mPointer = a as c_long };
}
#[cfg(test)]
fn mouse_set_pointer(_: isize) {}

/// `(long)x` of an `unsigned long` member, as the `intptr_t` the case returned.
fn ul(x: c_ulong) -> isize {
    x as c_long as isize
}

/// `(unsigned long)(long)a`: the case's `= (long)a` into an `unsigned long` member.
fn to_ul(a: isize) -> c_ulong {
    a as c_long as c_ulong
}

/// The leaf field op `op` with its first argument `a` (`None`: not a field op).
fn field(op: Op, a: isize, out: Out) -> Option<isize> {
    // SAFETY: the ops' contract: `a` is a live `EEGameOptions*` (the options' reads) or `EEGameOptionsPlayer*` (a
    // player's reads), each its record's address
    let o = || unsafe { &*(a as *const EeAppOptionsFields) };
    let p = || unsafe { &*(a as *const EeAppOptionsPlayerFields) };
    Some(match op {
        Op::OptGetMapSize => ul(o().mMapSize),
        Op::OptGetResources => ul(o().mResources),
        Op::OptGetEpochStart => o().mEpochStart as isize,
        Op::OptGetEpochEnd => o().mEpochEnd as isize,
        Op::OptGetVariant => ul(o().mVariant),
        Op::OptGetDifficulty => ul(o().mDifficulty),
        Op::OptGetGameSpeed => ul(o().mGameSpeed),
        Op::OptGetUnitLimit => ul(o().mUnitLimit),
        Op::OptGetWondersForVictory => ul(o().mWondersForVictory),
        Op::OptGetRevealMap => o().mRevealMap as isize,
        Op::OptGetAllowCustomCivs => o().mAllowCustomCivs as isize,
        Op::OptGetLockTeams => o().mLockTeams as isize,
        Op::OptGetLockSpeed => o().mLockSpeed as isize,
        Op::OptGetVictory => o().mVictory as isize,
        Op::PlayerGetType => ul(p().mType),
        Op::PlayerGetLoadedType => p().mLoadedType as isize,
        Op::PlayerGetSlot => ul(p().mSlot),
        Op::PlayerGetColor => ul(p().mColor),
        Op::PlayerGetTeam => ul(p().mTeam),
        Op::PlayerGetStartingCitizens => ul(p().mStartingCitizens),
        Op::PlayerGetIsLocal => p().mIsLocal as isize,
        Op::PlayerGetIsReady => p().mIsReady as isize,
        Op::PlayerGetB36 => p().mB36 as isize,
        _ => return set(op, a, out),
    })
}

/// The writes: the game's options' fields (`gWorld.mLobbyOptions`) and the player being made's.
fn set(op: Op, a: isize, out: Out) -> Option<isize> {
    let b = a != 0;
    match op {
        Op::OptionsSetMultiplayer => lobby().mIsMultiplayer = true,
        Op::OptionsClearCheats => lobby().mCheatCodes = false,
        Op::OptSetLoadType => lobby().mLoadType = to_ul(a),
        Op::OptSetMapSize => lobby().mMapSize = to_ul(a),
        Op::OptSetResources => lobby().mResources = to_ul(a),
        Op::OptSetEpochStart => lobby().mEpochStart = a as c_long,
        Op::OptSetEpochEnd => lobby().mEpochEnd = a as c_long,
        Op::OptSetVariant => lobby().mVariant = to_ul(a),
        Op::OptSetDifficulty => lobby().mDifficulty = to_ul(a),
        Op::OptSetGameSpeed => lobby().mGameSpeed = to_ul(a),
        Op::OptSetUnitLimit => lobby().mUnitLimit = to_ul(a),
        Op::OptSetWondersForVictory => lobby().mWondersForVictory = to_ul(a),
        Op::OptSetRevealMap => lobby().mRevealMap = b,
        Op::OptSetAllowCustomCivs => lobby().mAllowCustomCivs = b,
        Op::OptSetLockTeams => lobby().mLockTeams = b,
        Op::OptSetLockSpeed => lobby().mLockSpeed = b,
        Op::OptSetVictory => lobby().mVictory = b,
        Op::PlayerType => return Some(made(out).mType as isize),
        Op::PlayerSetType => made(out).mType = to_ul(a),
        Op::PlayerSetLoadedType => made(out).mLoadedType = a as c_long,
        Op::PlayerSetSlot => made(out).mSlot = to_ul(a),
        Op::PlayerSetColor => made(out).mColor = to_ul(a),
        Op::PlayerSetTeam => made(out).mTeam = to_ul(a),
        Op::PlayerSetStartingCitizens => made(out).mStartingCitizens = to_ul(a),
        Op::PlayerSetIsLocal => made(out).mIsLocal = b,
        Op::PlayerSetIsReady => made(out).mIsReady = b,
        Op::PlayerSetB36 => made(out).mB36 = b,
        // R6 WON lobby and network round 42: the host's player, the start's player type, the window mode, the mouse
        Op::HostMeReady => host_me(out).mIsReady = true,
        Op::HostMeHuman => host_me(out).mType = 1,
        // `sEELobbyStartPlayer = gWorld.GetLobbyOptions().mPlayers[a]`: only its type was read (`StartPlayerType`)
        Op::StartPlayerCopy => {
            let lobby = lobby() as *mut EeAppOptionsFields as isize;
            // SAFETY: `&mPlayers[a]` of the live options, a player's record address
            let player =
                unsafe { &*(out(Op::OptionsPlayerAt, lobby, a, 0, 0, 0, 0) as *const EeAppOptionsPlayerFields) };
            START_TYPE.store(player.mType as usize, Ordering::Relaxed);
        }
        Op::StartPlayerType => return Some(START_TYPE.load(Ordering::Relaxed) as isize),
        // SAFETY: gGamePreferences' settings, alive for the process
        Op::FullScreen => return Some(unsafe { (*crate::gamecpp::global_objects::settings()).mFullScreen } as isize),
        Op::MouseSetPointer => mouse_set_pointer(a),
        _ => return None,
    }
    Some(0)
}

/// `ee_won_eeglue_set_game_host(host)` with the field ops bound to the game's records.
#[no_mangle]
pub extern "C" fn ee_app_won_glue_set_game_host(host: EeWonEeGlueHostFn) {
    ee_won_lobby::gluesplit::set_field_layer(field);
    ee_won_lobby::eeglue::ee_won_eeglue_set_game_host(host);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reads_cast_as_the_cases_did() {
        let opts = EeAppOptionsFields { mMapSize: 3, mEpochStart: -1, mRevealMap: true, ..Default::default() };
        let pl = EeAppOptionsPlayerFields { mType: 2, mLoadedType: -1, mB36: true, ..Default::default() };
        let out = |_: Op, _: isize, _: isize, _: isize, _: isize, _: isize, _: isize| 0;
        let a = &opts as *const _ as isize;
        assert_eq!(field(Op::OptGetMapSize, a, &out), Some(3));
        assert_eq!(field(Op::OptGetEpochStart, a, &out), Some(-1));
        assert_eq!(field(Op::OptGetRevealMap, a, &out), Some(1));
        let a = &pl as *const _ as isize;
        assert_eq!(field(Op::PlayerGetType, a, &out), Some(2));
        assert_eq!(field(Op::PlayerGetLoadedType, a, &out), Some(-1));
        assert_eq!(field(Op::PlayerGetB36, a, &out), Some(1));
        assert_eq!(field(Op::OptGetMapTypeIndex, a, &out), None);
    }

    #[test]
    fn the_player_being_made_is_written_through_its_record() {
        let pl = std::cell::UnsafeCell::new(EeAppOptionsPlayerFields::default());
        let at = pl.get() as isize;
        let out = move |op: Op, _: isize, _: isize, _: isize, _: isize, _: isize, _: isize| {
            assert_eq!(op, Op::PlayerRecord);
            at
        };
        assert_eq!(field(Op::PlayerSetColor, 5, &out), Some(0));
        assert_eq!(field(Op::PlayerSetIsReady, 7, &out), Some(0));
        assert_eq!(field(Op::PlayerType, 0, &out), Some(0));
        // SAFETY: the test's own record, no other reference live
        let r = unsafe { &*pl.get() };
        assert_eq!((r.mColor, r.mIsReady), (5, true));
    }
}
