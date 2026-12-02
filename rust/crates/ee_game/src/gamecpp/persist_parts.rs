//! The save's other chunks (game core lane, round 9): the players' (was EEPPlayerHelper.cpp, 0x14b22d..0x14b7a5:
//! the slot count, the local player, each player with its type and, for a computer player, its engine, AI id, the
//! next engine's state and the per-unit Lua state), the header's (EEPSaveGameHeader.cpp, 0x14b7a5..0x14bd64), the
//! multiplayer state's (EEPMultiplayerHelper.cpp: the physics and the network's tick counters), the calamities'
//! (EEPCalamityHelper.cpp: the active calamities and the contagions) and the checksum's (EEPChecksum.cpp). Each C++
//! call or member is a case of EEPPlayerHelper.cpp's `EEPHelpersOp` or EESaveLoad.cpp's `EECore9OpC`
//! ([`super::EeGameCpp`]'s lane C section); the methods forward here.

#![allow(non_snake_case)]
// the C++'s `inMajorVersion <= 0` on unsigned versions, kept as written
#![allow(clippy::unnecessary_cast, clippy::absurd_extreme_comparisons)]

use crate::gamecpp::{cpo, pobj};
use std::ffi::{c_long, c_ulong, c_void, CStr};

use ee_base::error::checksum::{
    ee_error_checksum_clear, ee_error_checksum_count, ee_error_checksum_entry, ee_error_checksum_push,
    ee_error_checksum_set_verbose, ee_error_checksum_verbose, EeErrorChecksum,
};
use ee_base::ustring::{ee_ustring_new_text, ee_ustring_save_file, EeUStringObj};
use ee_sim::tech::calamity_record::EeCalamityFields;
use ee_sim::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_ALLIES};

use super::persistent::{Pf, PF_FAILED, PF_OK};
use super::{h, hp, pa, Owned, O, P};
use crate::physics;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::ffi_server::{EeNetSvGet, EeNetSvSet};

/// `EEPPlayerHelper`'s members from `mLocalPlayerIndex` (+0x18) to `mLoaded` (+0x21).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePPlayerHelperFields {
    pub mLocalPlayerIndex: c_ulong,
    pub mMaxPlayers: c_ulong,
    pub mIsForLoading: bool,
    pub mLoaded: bool,
}

/// `kEECPEngineClassic`, `kEECPEngineNext` (cp_engine.rs).
const PP_ENGINE_CLASSIC: u8 = crate::cp_engine::EECPEngineKind::kEECPEngineClassic as u8;
const PP_ENGINE_NEXT: u8 = crate::cp_engine::EECPEngineKind::kEECPEngineNext as u8;
/// The bytes a saved script state may hold (64 MB).
const PP_STATE_LIMIT: c_ulong = 64 << 20;
/// The error of a helper not loaded (GetLocalPlayerIndex, GetPlayers).
const PP_NOT_LOADED: i64 = 13;

/// `&EEPPlayerHelper::mLocalPlayerIndex`: the plain members after the tag and the players' `std::vector` (three
/// pointers; EESaveLoad.cpp's static_assert).
pub(super) fn fields<'a>(helper: P) -> &'a mut EePPlayerHelperFields {
    // SAFETY: the helper's plain members, used before the next C++ call that changes them
    unsafe { &mut *((helper + 4 * std::mem::size_of::<P>()) as *mut EePPlayerHelperFields) }
}

/// `gPhysics`.
fn physics() -> *mut c_void {
    super::globals::get!(gPhysics).cast()
}

fn ver(major: c_ulong, minor: c_ulong) -> [i64; 2] {
    [major as i64, minor as i64]
}

/// `EEPPlayerHelper()`: for loading, three slots, local player 0.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pph_init(helper: *mut c_void) {
    *fields(helper as P) =
        EePPlayerHelperFields { mLocalPlayerIndex: 0, mMaxPlayers: 3, mIsForLoading: true, mLoaded: false };
}

/// `EEPPlayerHelper(EEWorld&)`: for saving, the world's existing players, slot count and current player.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pph_from_world(helper: *mut c_void, world: *mut c_void) {
    let (helper, w) = (helper as P, world as P);
    for i in 0..17 {
        let pl = crate::gamecpp::records::world_player(w, i as usize);
        if pl != 0 {
            h(O::PphPush, helper, &[pa(pl)]);
        }
    }
    // SAFETY: the world's long members
    let (current, max) =
        (crate::gamecpp::records::world(w).mCurrentPlayer, crate::gamecpp::records::world(w).mMaxPlayers);
    let f = fields(helper);
    f.mIsForLoading = false;
    f.mLocalPlayerIndex = current as c_ulong;
    f.mLoaded = false;
    f.mMaxPlayers = max as c_ulong;
}

/// `EEPPlayerHelper::GetLocalPlayerIndex`: the loaded local player index; 13 unless the chunk was loaded.
///
/// # Safety
/// `out` is the caller's live value.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_pph_local_index(helper: *mut c_void, out: *mut c_long) -> c_long {
    let f = *fields(helper as P);
    if f.mIsForLoading && f.mLoaded {
        // SAFETY: the caller's out value
        unsafe { *out = f.mLocalPlayerIndex as c_long };
        return PF_OK as c_long;
    }
    PP_NOT_LOADED as c_long
}

/// A length-prefixed byte block (a uint32 length, then the bytes; `limit` the most it may hold, `zero_fails` when 0 is
/// an error): the result and the bytes.
fn read_block(file: Pf, limit: c_ulong, zero_fails: bool, fill: u8) -> (i64, Vec<u8>) {
    let mut len: c_ulong = 0;
    let mut r = file.read_ulong(&mut len);
    if r != PF_OK {
        return (r, Vec::new());
    }
    if zero_fails && (len == 0 || len > limit) {
        return (PF_FAILED, Vec::new());
    }
    if len == 0 {
        return (r, Vec::new());
    }
    if len > limit {
        return (PF_FAILED, Vec::new());
    }
    let mut bytes = vec![fill; len as usize];
    let (rr, read) = file.read_chars(bytes.as_mut_ptr(), len);
    r = rr;
    if r == PF_OK && read != len {
        r = PF_FAILED;
    }
    (r, bytes)
}

/// `EEPPlayerHelper::Load`: the slot count, the local player index and each player (human or computer), then each
/// player's ally list filled with the allies that share line of sight; the first read error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pph_load(
    helper: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    let (helper, file) = (helper as P, Pf(file as P));
    let v = ver(major, minor);
    let mut r = PF_OK;
    if fields(helper).mIsForLoading {
        let mut count: c_ulong = 0;
        r = file.read_ulong(&mut count);
        if r == PF_OK {
            let f = fields(helper) as *mut EePPlayerHelperFields;
            // SAFETY: the helper's members, one address per read
            r = file.read_ulong(unsafe { std::ptr::addr_of_mut!((*f).mMaxPlayers) });
            if r == PF_OK {
                // SAFETY: as above
                r = file.read_ulong(unsafe { std::ptr::addr_of_mut!((*f).mLocalPlayerIndex) });
                if r == PF_OK {
                    let mut i = 0;
                    while i < count && r == PF_OK {
                        r = load_player(helper, file, major, minor, v);
                        fields(helper).mLoaded = true;
                        i += 1;
                    }
                }
            }
        }
    }
    let n = h(O::PsPphPlayerCount, helper, &[]);
    for i in 0..n {
        for j in 0..n {
            let pi = hp(O::PsPphPlayerAt, helper, &[i]);
            let pj = hp(O::PsPphPlayerAt, helper, &[j]);
            // SAFETY: the player's record
            if j != i
                // SAFETY: the helper's live players
                && unsafe { ee_sim::world::player_fields::allied_with(pj as u64, pi as u64) }
                && unsafe { (*crate::gamecpp::records::pl_saved(pj)).mSharedLOS }
            {
                player_op(pj as u64, EE_UNITS_LISTS_ALLIES, ListOp::Add(pi as u64));
            }
        }
    }
    r as c_long
}

/// One player of Load: its type, the player made and loaded, a computer player's engine and AI (0.251, 0.253), the
/// next engine's state (0.252) and the per-unit Lua state (0.280).
fn load_player(helper: P, file: Pf, major: c_ulong, minor: c_ulong, v: [i64; 2]) -> i64 {
    let mut kind: c_long = 0;
    let mut r = file.read_long(&mut kind);
    if r != PF_OK {
        return r;
    }
    let pl = match kind {
        0 => hp(O::NewHumanPlayer, 0, &[]),
        1 => hp(O::PphNewComputer, 0, &[]),
        3 => {
            h(O::PphVerifyType3, 0, &[]);
            0
        }
        _ => 0,
    };
    // an unknown player type (a corrupt save) makes no player: the load fails instead of calling through NULL
    r = if pl == 0 {
        PF_FAILED
    } else if ee_sim::units::player_kind::is_computer(pl as u64) {
        // SAFETY: a live computer player and the open file
        unsafe { ee_sim::cp::player_game::ee_cp_pl_load(pl as u64, major, minor, file.0 as u64) as i64 }
    } else {
        h(O::PphPlayerLoad, pl, &[v[0], v[1], pa(file.0)])
    };
    let cp = if pl != 0 { pobj(pl).mComputerPlayer as P } else { 0 };
    // port: a computer player's engine from 0.251, from 0.253 the next engine's AI id after it; an AI the manifest
    // no longer lists fails the load; a seat saved with the deleted C++ classic plays the manifest's "classic"
    if r == PF_OK && kind == 1 && cp != 0 && (major > 0 || minor >= 251) {
        let mut engine = PP_ENGINE_CLASSIC;
        r = file.read_u8(&mut engine);
        cpo(cp).mEngine = PP_ENGINE_NEXT;
        if r == PF_OK && engine == PP_ENGINE_NEXT {
            let mut ai: Vec<u8> = b"boom".to_vec();
            if major > 0 || minor >= 253 {
                let (rr, bytes) = read_block(file, 64, true, 0);
                r = rr;
                if r == PF_OK {
                    ai = bytes;
                }
            }
            // SAFETY: the id's bytes
            if r == PF_OK
                && ai != b"none"
                && unsafe { crate::cp_engine::ee_cp_engine_by_id(ai.as_ptr(), ai.len()) }.is_null()
            {
                // SAFETY: the loaded player's record
                let id = unsafe { (*ee_sim::world::player_fields::rts_of(pl as u64)).mPlayerID };
                crate::ai_host::engine_log(&format!(
                    "the saved game's player {id} plays the AI '{}', which Data/ai/ais.json does not list: the game cannot be loaded",
                    String::from_utf8_lossy(&ai)
                ));
                r = PF_FAILED;
            }
            if r == PF_OK {
                crate::ai_host::set_ai(cp as *mut c_void, &ai);
            }
        }
    }
    // port: from 0.252 the next engine's state and its script's memory (0 for none)
    if r == PF_OK && kind == 1 && cp != 0 && (major > 0 || minor >= 252) {
        let (rr, bytes) = read_block(file, PP_STATE_LIMIT, false, 0);
        r = rr;
        // SAFETY: the loaded computer player and the block's bytes
        if r == PF_OK
            && !bytes.is_empty()
            && !unsafe { ee_sim::ai::next_game::ee_ai_next_load(cp as *mut c_void, bytes.as_ptr(), bytes.len()) }
        {
            r = PF_FAILED;
        }
    }
    // port: from 0.280 the per-unit Lua interface's state (0 for none; EESaveHasUnitsLuaState)
    if r == PF_OK && kind == 1 && cp != 0 && ee_sim::save_versions::EESaveHasUnitsLuaState(major, minor) {
        let (rr, bytes) = read_block(file, PP_STATE_LIMIT, false, b' ');
        r = rr;
        // SAFETY: as above
        if r == PF_OK
            && !bytes.is_empty()
            && !unsafe { ee_sim::ai::units_bind::ee_ai_units_load(cp as *mut c_void, bytes.as_ptr(), bytes.len()) }
        {
            r = PF_FAILED;
        }
    }
    if r == PF_OK {
        h(O::PphPush, helper, &[pa(pl)]);
    }
    r
}

fn write_block(file: Pf, bytes: &[u8]) -> i64 {
    let mut r = file.write_ulong(bytes.len() as c_ulong);
    if r == PF_OK && !bytes.is_empty() {
        r = file.write_chars(bytes);
    }
    r
}

/// `EEPPlayerHelper::Save`: the player count, slot count, local player index and each player with its type (and a
/// computer player's engine, AI id, next engine's state and per-unit Lua state); fails for a loading chunk or no
/// players.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pph_save(
    helper: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    let (helper, file) = (helper as P, Pf(file as P));
    let count = h(O::PsPphPlayerCount, helper, &[]) as c_ulong;
    let f = *fields(helper);
    if f.mIsForLoading || count == 0 {
        return PF_FAILED as c_long;
    }
    let mut r = file.write_ulong(count);
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_ulong(f.mMaxPlayers);
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_ulong(f.mLocalPlayerIndex);
    if r != PF_OK {
        return r as c_long;
    }
    let mut i = 0;
    while i < count && r == PF_OK {
        let pl = hp(O::PsPphPlayerAt, helper, &[i as i64]);
        let kind = player_type(pl);
        r = file.write_long(kind);
        if r == PF_OK {
            r = if ee_sim::units::player_kind::is_computer(pl as u64) {
                // SAFETY: a live computer player and the open file
                unsafe { ee_sim::cp::player_game::ee_cp_pl_save(pl as u64, major, minor, file.0 as u64) as i64 }
            } else {
                h(O::PphPlayerSave, pl, &[major as i64, minor as i64, pa(file.0)])
            };
        }
        let cp = pobj(pl).mComputerPlayer as P;
        if r == PF_OK && kind == 1 {
            // port: the computer player's engine (Load: from 0.251)
            r = file.write_u8(cpo(cp).mEngine);
        }
        if r == PF_OK && kind == 1 && cpo(cp).mEngine == PP_ENGINE_NEXT {
            // port: the next engine's AI id (Load: from 0.253)
            let mut ai = ee_sim::ai::next_game::engine_ai(cp as *mut c_void);
            if ai.is_empty() {
                ai = crate::ai_host::classic_ai_id().unwrap_or_else(|| b"none".to_vec());
            }
            r = write_block(file, &ai);
        }
        if r == PF_OK && kind == 1 {
            // port: the next engine's state (Load: from 0.252); a script's failure is logged, its state goes
            let mut bytes = Vec::new();
            // SAFETY: the live computer player
            unsafe { ee_sim::ai::next_game::next_save(cp as *mut c_void, &mut bytes) };
            r = write_block(file, &bytes);
        }
        if r == PF_OK && kind == 1 {
            // port: the per-unit Lua interface's state (Load: from 0.280)
            let mut bytes = Vec::new();
            let units = cpo(cp).mUnitsState;
            // SAFETY: the live computer player and its per-unit state (or null)
            unsafe { ee_sim::ai::units_bind::units_save(cp as *mut c_void, units, &mut bytes) };
            r = write_block(file, &bytes);
        }
        i += 1;
    }
    r as c_long
}

/// GetPlayerType: 0 human, 1 computer, 3 both (asserts when neither).
fn player_type(pl: P) -> c_long {
    let computer = pobj(pl).mComputerPlayer as P != 0;
    let human = !pobj(pl).mHumanPlayer.is_null();
    h(O::PphVerifyPlayerType, 0, &[(computer || human) as i64]);
    if computer && human {
        return 3;
    }
    if human {
        return 0;
    }
    1
}

// ---------------------------------------------------------------------------------------------- the header

/// `EEPSaveGameHeader`'s strings and numbers, its first base (player/tech round 10; the class has no vtable, so the
/// record is at the header's address). The game options, media strings and chunk tags are C++ members after it.
#[repr(C)]
pub struct EeGameSaveHeaderFields {
    /// "Load game name"
    pub mName: ee_base::ustring::EeUStringObj,
    /// "Load game description"
    pub mDescription: ee_base::ustring::EeUStringObj,
    pub mMajorVersion: c_ulong,
    /// (LoadHeader: major 0 with minor < 0xc5 is too old)
    pub mMinorVersion: c_ulong,
    pub mPlayerNames: ee_base::ustring::EeUStringObj,
    pub mDate: ee_base::ustring::EeUStringObj,
    pub mL4E4: c_ulong,
    /// (3)
    pub mNumPlayers: c_ulong,
    pub mChecksum: c_ulong,
}

/// Header `header`'s record.
pub(crate) fn hdr(header: P) -> *mut EeGameSaveHeaderFields {
    header as *mut EeGameSaveHeaderFields
}

/// A header's string `s` loaded from (`save` false) or saved to `file` (`UString::Load` / `Save`).
fn hdr_string(s: &ee_base::ustring::EeUStringObj, file: Pf, save: bool) -> i64 {
    // SAFETY: the live header's string and the C++ file
    unsafe {
        if save {
            ee_base::ustring::ee_ustring_save_file(s.rec, file.0 as *mut c_void) as i64
        } else {
            ee_base::ustring::ee_ustring_load_file(s.rec, file.0 as *mut c_void) as i64
        }
    }
}

/// `EEPSaveGameHeader::Load`: the name and version part, then the body (a save older than 0.255 holds Windows-1252
/// text, converted as it loads); the first read error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_hdr_load(header: *mut c_void, file: *mut c_void) -> c_long {
    let (header, file) = (header as P, Pf(file as P));
    let mut r = load_header(header, file);
    if r == PF_OK {
        // SAFETY: the header's versions
        let (maj, min) = unsafe { ((*hdr(header)).mMajorVersion, (*hdr(header)).mMinorVersion) };
        ee_base::ustring::ee_ustring_set_legacy_text_load(!ee_sim::save_versions::EESaveTextIsUtf8(maj, min));
        r = load_body(header, file);
        ee_base::ustring::ee_ustring_set_legacy_text_load(false);
    }
    r as c_long
}

/// LoadHeader: the name, description and version; fails for saves older than 0.197.
fn load_header(header: P, file: Pf) -> i64 {
    // SAFETY: the live header's record
    let f = unsafe { &mut *hdr(header) };
    let mut r = hdr_string(&f.mName, file, false);
    if r != PF_OK {
        return r;
    }
    r = hdr_string(&f.mDescription, file, false);
    if r != PF_OK {
        return r;
    }
    r = file.read_ulong(&mut f.mMajorVersion);
    if r != PF_OK {
        return r;
    }
    r = file.read_ulong(&mut f.mMinorVersion);
    if r == PF_OK && f.mMajorVersion <= 0 && f.mMinorVersion < 0xc5 {
        r = PF_FAILED;
    }
    r
}

/// LoadBody: the player names, date, game options, player count, chunk tags, media strings and checksum.
fn load_body(header: P, file: Pf) -> i64 {
    let fp = pa(file.0);
    let f = hdr(header);
    // SAFETY (every use of `f`): the live header's record
    let mut r = hdr_string(unsafe { &(*f).mPlayerNames }, file, false);
    if r == PF_OK {
        r = hdr_string(unsafe { &(*f).mDate }, file, false);
    }
    if r == PF_OK {
        r = file.read_ulong(unsafe { std::ptr::addr_of_mut!((*f).mL4E4) });
    }
    if r == PF_OK {
        r = h(O::HdrOptionsLoad, header, &[fp]);
    }
    if r == PF_OK {
        r = file.read_ulong(unsafe { std::ptr::addr_of_mut!((*f).mNumPlayers) });
    }
    if r == PF_OK {
        h(O::PsHdrTagsClear, header, &[]);
        let mut count: c_long = 0;
        r = file.read_long(&mut count);
        if r == PF_OK {
            let mut i = 0;
            while i < count && r == PF_OK {
                let mut value: c_ulong = 0;
                r = file.read_ulong(&mut value);
                if r == PF_OK {
                    h(O::PsHdrTagsPush, header, &[value as c_long as i64]);
                }
                i += 1;
            }
            if r == PF_OK {
                r = h(O::HdrMediaLoad, header, &[fp]);
                if r == PF_OK {
                    r = file.read_ulong(unsafe { std::ptr::addr_of_mut!((*f).mChecksum) });
                }
            }
        }
    }
    r
}

/// `EEPSaveGameHeader::LoadFromFile`: a save file opened, copied into memory and its header read from there.
#[no_mangle]
pub extern "C" fn ee_gamecpp_hdr_load_from_file(header: *mut c_void, file: *mut c_void) -> c_long {
    let (header, file) = (header as P, file as P);
    let memory = Owned::new(O::PsMemFileNew1000, O::PsMemFileDelete);
    let mut r = Pf(file).open(1);
    if r != PF_OK {
        return r as c_long;
    }
    r = h(O::PsMemFileLoad, memory.0, &[pa(file)]);
    if r == PF_OK {
        Pf(file).close();
        r = ee_gamecpp_hdr_load(header as *mut c_void, memory.0 as *mut c_void) as i64;
        Pf(memory.0).close();
    }
    r as c_long
}

/// `EEPSaveGameHeader::Save`: the name and version part, then the body; the first write error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_hdr_save(header: *mut c_void, file: *mut c_void) -> c_long {
    let (header, file) = (header as P, Pf(file as P));
    let fp = pa(file.0);
    let f = hdr(header);
    // the header part
    // SAFETY (every read of `f`): the live header's record, read right before each write
    let mut r = hdr_string(unsafe { &(*f).mName }, file, true);
    if r != PF_OK {
        return r as c_long;
    }
    r = hdr_string(unsafe { &(*f).mDescription }, file, true);
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_ulong(unsafe { (*f).mMajorVersion });
    if r == PF_OK {
        r = file.write_ulong(unsafe { (*f).mMinorVersion });
    }
    if r != PF_OK {
        return r as c_long;
    }
    // the body
    r = hdr_string(unsafe { &(*f).mPlayerNames }, file, true);
    if r != PF_OK {
        return r as c_long;
    }
    r = hdr_string(unsafe { &(*f).mDate }, file, true);
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_ulong(unsafe { (*f).mL4E4 });
    if r != PF_OK {
        return r as c_long;
    }
    r = h(O::HdrOptionsSave, header, &[fp]);
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_ulong(unsafe { (*f).mNumPlayers });
    if r != PF_OK {
        return r as c_long;
    }
    let count = h(O::PsHdrTagsCount, header, &[]);
    r = file.write_long(count as c_long);
    if r != PF_OK {
        return r as c_long;
    }
    let mut i = 0;
    while i < count && r == PF_OK {
        r = file.write_ulong(h(O::PsHdrTagAt, header, &[i]) as c_long as c_ulong);
        i += 1;
    }
    if r != PF_OK {
        return r as c_long;
    }
    r = h(O::HdrMediaSave, header, &[fp]);
    if r == PF_OK {
        r = file.write_ulong(unsafe { (*f).mChecksum });
    }
    r as c_long
}

// ---------------------------------------------------------------------------------------------- the multiplayer state

/// `EEPMultiplayerHelper::Load`: the physics state and the eight network tick counters; only the server's or client's
/// physics tick restored from them; the first read error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pmh_load(major: c_ulong, minor: c_ulong, file: *mut c_void) -> c_long {
    let file = Pf(file as P);
    // the message number, the client's CT and PT, the communications' CT and last tick, the server's last CT, CT, PT
    let mut v: [c_ulong; 8] = [0; 8];
    // SAFETY: the game's physics and the live file (EEPhysics::Load)
    let mut r =
        unsafe { physics::ee_physics_load(physics(), file.0 as *mut c_void, major as u32, minor as u32) } as i64;
    for x in v.iter_mut() {
        if r != PF_OK {
            break;
        }
        r = file.read_ulong(x);
    }
    if r == PF_OK && super::net::present() {
        let comms = super::net::global();
        if !comms.server.is_null() {
            comms.sv_set(EeNetSvSet::CurrentPhysicsTick, v[7] as u32);
        } else {
            ee_net::net::ffi_client::ee_net_cl_set_current_physics_tick(comms.client, v[2] as u32);
        }
    }
    r as c_long
}

/// `EEPMultiplayerHelper::Save`: the physics state and the server's or client's network tick counters (nothing for
/// versions up to 0.12); the first write error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pmh_save(major: c_ulong, minor: c_ulong, file: *mut c_void) -> c_long {
    let file = Pf(file as P);
    if major <= 0 && minor <= 12 {
        return PF_OK as c_long;
    }
    let mut v: [c_ulong; 8] = [0; 8];
    let comms = super::net::global();
    v[3] = comms.get(EeNetCommsField::CtsProcessed) as c_ulong;
    // GetLastTickReceived: the field's `long` (-2 before the connection, -1 none) as an unsigned long
    v[4] = comms.get(EeNetCommsField::LastTickReceived) as i32 as c_long as c_ulong;
    if !comms.server.is_null() {
        v[5] = comms.sv_get(EeNetSvGet::LastCtMessageId) as c_ulong;
        v[6] = comms.current_ct() as c_ulong;
        v[7] = comms.sv_get(EeNetSvGet::CurrentPhysicsTick) as c_ulong;
        v[0] = ee_net::net::ffi_server::ee_net_sv_message_manager_current_number(comms.server) as c_ulong;
    } else {
        v[1] = comms.current_ct() as c_ulong;
        v[2] = ee_net::net::ffi_client::ee_net_cl_current_physics_tick(comms.client) as c_ulong;
    }
    // SAFETY: as Load's (EEPhysics::Save)
    let mut r =
        unsafe { physics::ee_physics_save(physics(), file.0 as *mut c_void, major as u32, minor as u32) } as i64;
    for &x in v.iter() {
        if r != PF_OK {
            return r as c_long;
        }
        r = file.write_ulong(x);
    }
    r as c_long
}

// ---------------------------------------------------------------------------------------------- the calamities

fn cal<'a>(calamity: P) -> &'a mut EeCalamityFields {
    // SAFETY: a live calamity's record, used before the next C++ call that changes it
    unsafe { &mut *crate::gamecpp::records::cal_fields(calamity) }
}

/// `EEPCalamityHelper::Load`: the active calamities, then the contagion manager; the contagion manager's error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pch_load(
    helper: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    let (helper, file) = (helper as P, Pf(file as P));
    h(O::PchClearCalamities, helper, &[]);
    if pch(helper).calamities == 0 {
        h(O::PchNewCalamities, helper, &[]);
    }
    let mut count: c_long = 0;
    file.read_long(&mut count);
    for _ in 0..count {
        let calamity = crate::gamecpp::calamity_objects::calamity_new(0, 0, false);
        // SAFETY: the new calamity and the load's file
        unsafe {
            crate::gamecpp::calamity_io::ee_gamecpp_calamity_io(calamity as *mut c_void, file.0 as *mut c_void, true)
        };
        h(O::PchPush, helper, &[pa(calamity)]);
    }
    h(O::PchContagionLoad, helper, &[major as i64, minor as i64, pa(file.0)]) as c_long
}

/// `EEPCalamityHelper::RepairPointers`: the loaded calamities reconnected to their caster and target units and their
/// media loaded (those whose units are gone deleted); then the contagions reconnected.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pch_repair(helper: *mut c_void) -> c_long {
    let helper = helper as P;
    if pch(helper).calamities == 0 {
        return 0;
    }
    let n = h(O::PchCount, helper, &[]);
    for i in 0..n {
        let calamity = hp(O::PchAt, helper, &[i]);
        let mut error = 0;
        let class = super::records::cal_links(calamity).mClass as P;
        if class == 0 {
            error = 3;
        }
        let caster_id = cal(calamity).mOriginatingUnitID;
        let caster = crate::gamecpp::gameops_direct::world_unit(0, &[caster_id as i64], &[]) as usize;
        super::calamity_objects::ee_gamecpp_calamity_set_unit(calamity as *mut c_void, caster as *mut c_void, false);
        if caster == 0 {
            if caster_id as u32 == u32::MAX {
                crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_media_list(
                    class as *mut c_void,
                    ee_sim::tech::calamity_class::EE_CALAMITY_MEDIA_LOAD,
                    crate::gamecpp::records::g_player(0) as *mut c_void,
                    false,
                );
            } else {
                error = 9;
            }
        } else {
            crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_media_list(
                class as *mut c_void,
                ee_sim::tech::calamity_class::EE_CALAMITY_MEDIA_LOAD,
                crate::gamecpp::gameops_direct::un_player(caster, &[], &[]) as usize as *mut c_void,
                false,
            );
        }
        if cal(calamity).mHasTargetUnit {
            let target =
                crate::gamecpp::gameops_direct::world_unit(0, &[cal(calamity).mTargetUnitID as i64], &[]) as usize;
            super::calamity_objects::ee_gamecpp_calamity_set_unit(
                calamity as *mut std::ffi::c_void,
                target as *mut std::ffi::c_void,
                true,
            );
            if target == 0 {
                error = 3;
            }
        }
        if error == 0 {
            crate::gamecpp::calamity_objects::ee_gamecpp_calamity_play_sound(calamity as *mut std::ffi::c_void);
        } else {
            h(O::PchDeleteAt, helper, &[i]);
        }
    }
    h(O::PchRestoreContagions, helper, &[]) as c_long
}

/// `EEPCalamityHelper::Save`: the calamity manager's active calamities (with their current target ids) and the world's
/// contagions.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pch_save(major: c_ulong, minor: c_ulong, file: *mut c_void) -> c_long {
    let file = Pf(file as P);
    let active = crate::gamecpp::calamity_objects::calamity_manager();
    h(O::PchVerifyActive, 0, &[(active != 0) as i64]);
    if active == 0 {
        return 0;
    }
    let list = {
        use ee_sim::world::unit_arrays::RawArray;
        crate::gamecpp::calamity_objects::mgr(active).mCalamities.as_slice().to_vec()
    };
    file.write_long(list.len() as c_long);
    for calamity in list {
        let calamity = calamity as P;
        let mut offset: c_long = 0;
        let class = crate::gamecpp::records::cal_links(calamity).mClass as *mut c_void;
        // SAFETY: the manager, a live calamity's class, a local out
        if !unsafe {
            crate::gamecpp::calamity_objects::ee_gamecpp_calamity_index(
                crate::gamecpp::calamity_objects::calamity_manager() as *mut c_void,
                class,
                true,
                &mut offset,
            )
        } {
            h(O::PchVerifyClassIndex, 0, &[]);
        }
        let target = crate::gamecpp::records::cal_links(calamity).mTargetUnit as P;
        let id = if target != 0 {
            // SAFETY: the target's record
            unsafe { (*crate::gamecpp::records::un_rts(target)).mUnitID }
        } else {
            c_ulong::MAX
        };
        cal(calamity).mTargetUnitID = id;
        // SAFETY: a live calamity and the save's file
        unsafe {
            crate::gamecpp::calamity_io::ee_gamecpp_calamity_io(calamity as *mut c_void, file.0 as *mut c_void, false)
        };
    }
    h(O::PchContagionSave, 0, &[major as i64, minor as i64, pa(file.0)]) as c_long
}

// ---------------------------------------------------------------------------------------------- the checksum

/// `EEPCalamityHelper`'s members (after the tag; EESaveLoad.cpp's static_assert).
#[repr(C)]
pub(super) struct PchRecord {
    tag: c_long,
    pub calamities: P,
    pub contagion: P,
}

/// A live calamity helper's members, used before the next C++ call that changes them.
pub(super) fn pch<'a>(helper: P) -> &'a PchRecord {
    // SAFETY: the callers' live helper
    unsafe { &*(helper as *const PchRecord) }
}

fn checksum_set(chunk: P) -> *mut EeErrorChecksum {
    // SAFETY: a live checksum chunk's ESChecksum::mRust (after the tag; EESaveLoad.cpp's static_assert)
    unsafe { *(chunk as *const *mut EeErrorChecksum).add(1) }
}

/// `EEPChecksum::Load`: the verbose flag and the described checksum entries; the first read error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pc_load(chunk: *mut c_void, file: *mut c_void) -> c_long {
    let (chunk, file) = (chunk as P, Pf(file as P));
    let set = checksum_set(chunk);
    // SAFETY: the chunk's live set
    unsafe { ee_error_checksum_clear(set) };
    let mut verbose = false;
    let mut r = file.read_bool(&mut verbose);
    if r != PF_OK {
        return r as c_long;
    }
    // SAFETY: as above
    unsafe { ee_error_checksum_set_verbose(set, verbose) };
    let mut count: c_long = 0;
    r = file.read_long(&mut count);
    if r != PF_OK {
        return r as c_long;
    }
    let description = Owned::new(O::UStrNew, O::UStrFree);
    let mut i = 0;
    while i < count && r == PF_OK {
        // SAFETY: a live string and the load's live file
        r = unsafe {
            ee_base::ustring::ee_ustring_load_file(super::wstr::narrow::state(description.0), file.0 as *mut c_void)
        } as _;
        if r != PF_OK {
            i += 1;
            continue;
        }
        let mut value: c_ulong = 0;
        r = file.read_ulong(&mut value);
        if r == PF_OK {
            // SAFETY: the description's text (a live C++ `UString`), live until the next change of the string
            unsafe { ee_error_checksum_push(set, (*(description.0 as *const EeUStringObj)).string(), value as u32) };
        }
        i += 1;
    }
    r as c_long
}

/// `EEPChecksum::Save`: the verbose flag and the described checksum entries; the first write error.
#[no_mangle]
pub extern "C" fn ee_gamecpp_pc_save(chunk: *mut c_void, file: *mut c_void) -> c_long {
    let (chunk, file) = (chunk as P, Pf(file as P));
    let set = checksum_set(chunk);
    // SAFETY: the chunk's live set
    let count = unsafe { ee_error_checksum_count(set) };
    let mut r = file.write_bool(unsafe { ee_error_checksum_verbose(set) });
    if r != PF_OK {
        return r as c_long;
    }
    r = file.write_long(count as c_long);
    if r != PF_OK {
        return r as c_long;
    }
    let mut i = 0;
    while i < count && r == PF_OK {
        let mut value: u32 = 0;
        // SAFETY: the entry's length, then its text into a buffer one longer
        let len = unsafe { ee_error_checksum_entry(set, i, std::ptr::null_mut(), 0, &mut value) };
        let mut text = vec![0u8; len + 1];
        unsafe { ee_error_checksum_entry(set, i, text.as_mut_ptr() as *mut _, text.len(), &mut value) };
        let text = CStr::from_bytes_until_nul(&text).map(|c| c.as_ptr()).unwrap_or(std::ptr::null());
        // SAFETY: a fresh string from the entry's text, saved to the live file and freed
        r = unsafe {
            let mut us = EeUStringObj { rec: ee_ustring_new_text(text) };
            let r = ee_ustring_save_file(us.usc(), file.0 as *mut c_void) as i64;
            us.free();
            r
        };
        if r == PF_OK {
            r = file.write_ulong(value as c_ulong);
        }
        i += 1;
    }
    r as c_long
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_helper_fields_mirror_the_class() {
        let l = std::mem::size_of::<c_ulong>();
        let f = EePPlayerHelperFields::default();
        let base = &f as *const _ as usize;
        assert_eq!(&f.mLoaded as *const _ as usize - base, 2 * l + 1);
    }

    #[test]
    fn the_engines_and_limits() {
        assert_eq!((PP_ENGINE_CLASSIC, PP_ENGINE_NEXT), (0, 1));
        assert_eq!(PP_STATE_LIMIT, 64 * 1024 * 1024);
    }
}
