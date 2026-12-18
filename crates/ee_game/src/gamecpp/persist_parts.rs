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

use ee_base::fs::ResultCode as _;
use std::ffi::{c_void, CStr};

use ee_base::error::checksum::ErrorChecksum;
use ee_base::fs::FileHandle;
use ee_base::ustring::{UString, UWideString};
use ee_sim::tech::calamity_record::RepairedCasts;

use super::persistent::{Pf, PF_FAILED, PF_OK};
use super::P;
use crate::physics;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_net::net::ffi_server::{EeNetSvGet, EeNetSvSet};

/// `EEPPlayerHelper`'s members from `mLocalPlayerIndex` (+0x18) to `mLoaded` (+0x21).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePPlayerHelperFields {
    pub mLocalPlayerIndex: u32,
    pub mMaxPlayers: u32,
    pub mIsForLoading: bool,
    pub mLoaded: bool,
}

/// `kEECPEngineClassic`, `kEECPEngineNext` (cp_engine.rs).
const PP_ENGINE_CLASSIC: u8 = crate::cp_engine::EECPEngineKind::kEECPEngineClassic as u8;
const PP_ENGINE_NEXT: u8 = crate::cp_engine::EECPEngineKind::kEECPEngineNext as u8;
/// The bytes a saved script state may hold (64 MB).
const PP_STATE_LIMIT: u32 = 64 << 20;
/// port: a computer's own difficulty in a save when it has none (the game's)
const PP_NO_DIFFICULTY: u8 = 0xff;
/// The error of a helper not loaded (GetLocalPlayerIndex, GetPlayers).
const PP_NOT_LOADED: i64 = 13;

/// `EEPPlayerHelper` (player/tech round 12: a Rust allocation; the class and ee/EEPPlayerHelper.h went): the tag,
/// the saved players and the plain members (behind the chunk's lock), the save's source.
#[repr(C)]
pub(super) struct PlayerChunk {
    tag: i32,
    roster: std::sync::Mutex<Roster>,
    source: Option<&'static crate::sim_world::WorldCell>,
}

/// A players chunk's changing part: the players and the plain members.
struct Roster {
    players: Vec<P>,
    fields: EePPlayerHelperFields,
}

/// A new players chunk: for saving, the world's players (`source`), else for loading (three slots, local
/// player 0).
pub(super) fn new_players(source: Option<&'static crate::sim_world::WorldCell>) -> P {
    let p = Box::into_raw(Box::new(PlayerChunk {
        tag: super::persist_save::PS_TAG_PLAYERS as i32,
        roster: std::sync::Mutex::new(Roster {
            players: Vec::new(),
            fields: EePPlayerHelperFields { mLocalPlayerIndex: 0, mMaxPlayers: 3, mIsForLoading: true, mLoaded: false },
        }),
        source,
    })) as P;
    if let Some(owner) = source {
        pph_from_world(p, &owner.shared());
    }
    p
}

/// Frees a chunk [`new_players`] made.
///
/// # Safety
/// `p` came from [`new_players`] and is not used again.
pub(super) fn delete_players(p: P) {
    drop(super::take_boxed::<PlayerChunk>(p));
}

/// A live players chunk, shared (made by [`new_players`]).
fn chunk<'a>(helper: P) -> &'a PlayerChunk {
    super::records::ref_of(core::ptr::with_exposed_provenance::<PlayerChunk>(helper))
}

/// The players chunk's players and plain members, for one operation.
fn with_roster<R>(helper: P, f: impl FnOnce(&mut Roster) -> R) -> R {
    f(&mut chunk(helper).roster.lock().unwrap_or_else(|e| e.into_inner()))
}

/// A copy of the players chunk's plain members.
pub(super) fn fields(helper: P) -> EePPlayerHelperFields {
    with_roster(helper, |r| r.fields)
}

/// A copy of the players chunk's players (GetPlayers).
pub(super) fn players(helper: P) -> Vec<P> {
    with_roster(helper, |r| r.players.clone())
}

/// `ESVERIFY_AT` of the save and load bodies (the file was EESaveLoad.cpp's cases).
fn verify(ok: bool, line: u32, expression: &CStr) {
    if !ok {
        ee_base::error::verify_bytes(b"C:\\EEX\\Empire Earth\\Persistent\\EESaveLoad.cpp", line, expression.to_bytes());
    }
}

/// `gPhysics`.
fn physics() -> *mut c_void {
    super::globals::get!(gPhysics).cast()
}

/// `EEPPlayerHelper(EEWorld&)`: for saving, the world's existing players, slot count and current player.
fn pph_from_world(helper: P, shared: &ee_sim::world::game_hooks::SharedWorld) {
    let found: Vec<P> = (0..17).map(|i| crate::gamecpp::records::player_at(shared, i)).filter(|&pl| pl != 0).collect();
    let (current, max) = (
        crate::gamecpp::records::world_fields(shared).mCurrentPlayer,
        crate::gamecpp::records::world_fields(shared).mMaxPlayers,
    );
    with_roster(helper, |r| {
        r.players.extend(found);
        let f = &mut r.fields;
        f.mIsForLoading = false;
        f.mLocalPlayerIndex = current as u32;
        f.mLoaded = false;
        f.mMaxPlayers = max as u32;
    });
}

/// `EEPPlayerHelper::GetLocalPlayerIndex`: the loaded local player index; 13 unless the chunk was loaded.
pub(super) fn pph_local_index(helper: P, out: &mut i32) -> i32 {
    let f = fields(helper);
    if f.mIsForLoading && f.mLoaded {
        *out = f.mLocalPlayerIndex as i32;
        return PF_OK as i32;
    }
    PP_NOT_LOADED as i32
}

/// A length-prefixed byte block (a uint32 length, then the bytes; `limit` the most it may hold, `zero_fails` when 0 is
/// an error): the result and the bytes.
fn read_block(file: Pf, limit: u32, zero_fails: bool, fill: u8) -> (i64, Vec<u8>) {
    let mut len: u32 = 0;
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
    let (rr, read) = file.read_chars(&mut bytes);
    r = rr;
    if r == PF_OK && read != len {
        r = PF_FAILED;
    }
    (r, bytes)
}

/// `EEPPlayerHelper::Load`: the slot count, the local player index and each player (human or computer), then each
/// player's ally list filled with the allies that share line of sight; the first read error.
pub(super) fn ee_gamecpp_pph_load(
    destination: super::persistent::LoadDestination<'_>,
    helper: *mut c_void,
    major: u32,
    minor: u32,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (helper, file) = (helper as P, Pf(file));
    let mut count = 0;
    let mut r = PF_OK;
    with_roster(helper, |roster| {
        let f = &mut roster.fields;
        if f.mIsForLoading {
            r = file.read_ulong(&mut count);
            if r == PF_OK {
                r = file.read_ulong(&mut f.mMaxPlayers);
            }
            if r == PF_OK {
                r = file.read_ulong(&mut f.mLocalPlayerIndex);
            }
        }
    });
    if r != PF_OK || count == 0 {
        with_roster(helper, |roster| roster.publish(destination.owner, None, true, sim_world));
        return r as i32;
    }
    for index in 0..count {
        let loaded = load_player(destination, file, major, minor, sim_world);
        r = with_roster(helper, |roster| {
            roster.publish(destination.owner, Some(loaded), index + 1 == count, sim_world)
        });
        if r != PF_OK {
            break;
        }
    }
    r as i32
}

struct StagedPlayer {
    player: P,
    script: Option<(ee_sim::ai::CpHandle, Vec<u8>)>,
}

impl Roster {
    /// File and AI callbacks finish before borrowing the destination. Only
    /// successful seats enter the roster. Even a failed read restores sight
    /// for the prefix already present, in archive order.
    fn publish(
        &mut self,
        _owner: &crate::sim_world::WorldCell,
        loaded: Option<Result<StagedPlayer, i64>>,
        last: bool,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        let mut status = PF_OK;
        let mut script = None;
        if let Some(read) = loaded {
            match read {
                Ok(StagedPlayer { player, script: Some(data) }) => script = Some((player, data)),
                Ok(staged) => self.players.push(staged.player),
                Err(error) => status = error,
            }
            if script.is_none() {
                self.fields.mLoaded = true;
            }
        }
        if script.is_some() || ((last || status != PF_OK) && self.players.len() > 1) {
            ({
                let world = &mut *sim_world;
                if let Some((player, (computer, bytes))) = script {
                    if ee_sim::ai::units_bind::units_load(world, computer, &bytes) {
                        self.players.push(player);
                    } else {
                        status = PF_FAILED;
                    }
                    self.fields.mLoaded = true;
                }
                if last || status != PF_OK {
                    ee_sim::units::player_diplomacy::restore_shared_sight(world, &self.players);
                }
            });
        }
        status
    }
}

/// One player of Load: its type, the player made and loaded, a computer player's engine and AI (0.251, 0.253), the
/// next engine's state (0.252) and the per-unit Lua state (0.280).
fn load_player(
    destination: super::persistent::LoadDestination<'_>,
    file: Pf,
    major: u32,
    minor: u32,
    sim_world: &mut ee_sim::World,
) -> Result<StagedPlayer, i64> {
    let owner = destination.owner;
    let archive = ee_sim::units::player_save::SaveFile { file: file.0, major, minor, source: destination.source };
    let mut kind: i32 = 0;
    let mut r = file.read_long(&mut kind);
    if r != PF_OK {
        return Err(r);
    }
    let pl = match kind {
        0 => super::player_alloc::new(owner, super::player_alloc::NewKind::Human, 0, 0, sim_world),
        1 => super::player_alloc::new(owner, super::player_alloc::NewKind::Computer, 0, 0, sim_world),
        3 => {
            verify(false, 251, c"false");
            0
        }
        _ => 0,
    };
    // an unknown player type (a corrupt save) makes no player: the load fails instead of calling through NULL
    r = if pl == 0 {
        PF_FAILED
    } else {
        super::player_archive::load_player(owner, pl as u64, archive, sim_world) as i64
    };
    let cp = if pl != 0 { super::records::with_player(pl, |p| p.objects.mComputerPlayer, sim_world).raw() } else { 0 };
    // port: a computer player's engine from 0.251, from 0.253 the next engine's AI id after it; an AI the manifest
    // no longer lists fails the load; a seat saved with the deleted C++ classic plays the manifest's "classic"
    if r == PF_OK && kind == 1 && cp != 0 && (major > 0 || minor >= 251) {
        let mut engine = PP_ENGINE_CLASSIC;
        r = file.read_u8(&mut engine);
        if r == PF_OK && engine == PP_ENGINE_NEXT {
            let mut ai: Vec<u8> = b"boom".to_vec();
            if major > 0 || minor >= 253 {
                let (rr, bytes) = read_block(file, 64, true, 0);
                r = rr;
                if r == PF_OK {
                    ai = bytes;
                }
            }
            if r == PF_OK && ai != b"none" && crate::cp_engine::entry_by_id(&ai).is_none() {
                // SAFETY: the loaded player's record
                let id = super::records::player_rts(pl, sim_world).mPlayerID;
                crate::ai_host::engine_log(&sim_world.shared.log,&format!(
                    "the saved game's player {id} plays the AI '{}', which Data/ai/ais.json does not list: the game cannot be loaded",
                    String::from_utf8_lossy(&ai)
                ));
                r = PF_FAILED;
            }
            if r == PF_OK {
                crate::ai_host::set_ai(owner, cp as *mut c_void, &ai, sim_world);
            }
        }
    }
    // port: from 0.252 the next engine's state and its script's memory (0 for none)
    if r == PF_OK && kind == 1 && cp != 0 && (major > 0 || minor >= 252) {
        let (rr, bytes) = read_block(file, PP_STATE_LIMIT, false, 0);
        r = rr;
        if r == PF_OK
            && !bytes.is_empty()
            && !ee_sim::ai::next_game::next_load(owner, ee_sim::ai::CpHandle::from(cp as u64), &bytes, sim_world)
        {
            r = PF_FAILED;
        }
    }
    if r != PF_OK {
        return Err(r);
    }
    // The optional per-unit Lua payload first appeared in 0.280.
    let script = if kind == 1 && cp != 0 && ee_sim::save_versions::EESaveHasUnitsLuaState(major, minor) {
        let (status, bytes) = read_block(file, PP_STATE_LIMIT, false, b' ');
        if status != PF_OK {
            return Err(status);
        }
        (!bytes.is_empty()).then_some((ee_sim::ai::CpHandle::from(cp as u64), bytes))
    } else {
        None
    };
    // port: from 0.286 the computer's own difficulty (0xff: none, the game's; EESaveHasComputerDifficulty)
    if kind == 1 && cp != 0 && ee_sim::save_versions::EESaveHasComputerDifficulty(major, minor) {
        let mut difficulty = PP_NO_DIFFICULTY;
        let status = file.read_u8(&mut difficulty);
        if status != PF_OK {
            return Err(status);
        }
        let own = (difficulty != PP_NO_DIFFICULTY).then_some(difficulty);
        ({
            let world = &mut *sim_world;
            if let Some(cp) = world.player_by_handle_mut(cp as u64).and_then(|p| p.computer_mut()) {
                cp.objects.mOwnDifficulty = own;
            }
        });
    }
    Ok(StagedPlayer { player: pl, script })
}

fn write_block(file: Pf, bytes: &[u8]) -> i64 {
    let Ok(length) = u32::try_from(bytes.len()) else { return PF_FAILED };
    let status = file.write_ulong(length);
    if status != PF_OK || bytes.is_empty() {
        return status;
    }
    let (status, written) = file.write_chars_count(bytes);
    if status == PF_OK && written != length {
        PF_FAILED
    } else {
        status
    }
}

/// `EEPPlayerHelper::Save`: the player count, slot count, local player index and each player with its type (and a
/// computer player's engine, AI id, next engine's state and per-unit Lua state); fails for a loading chunk or no
/// players.
pub(super) fn ee_gamecpp_pph_save(
    helper: *mut c_void,
    major: u32,
    minor: u32,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (helper, file) = (helper as P, Pf(file));
    let saved = players(helper);
    let count = saved.len() as u32;
    let f = fields(helper);
    if f.mIsForLoading || count == 0 {
        return PF_FAILED as i32;
    }
    let owner = chunk(helper).source.expect("player save owner");
    let mut r = file.write_ulong(count);
    if r != PF_OK {
        return r as i32;
    }
    r = file.write_ulong(f.mMaxPlayers);
    if r != PF_OK {
        return r as i32;
    }
    r = file.write_ulong(f.mLocalPlayerIndex);
    if r != PF_OK {
        return r as i32;
    }
    let mut i = 0;
    while i < count && r == PF_OK {
        let pl = saved[i as usize];
        let kind = player_type(pl, sim_world);
        r = file.write_long(kind);
        if r == PF_OK {
            r = super::player_archive::save_player(
                owner,
                pl as u64,
                ee_sim::units::player_save::SaveFile {
                    file: file.0,
                    major,
                    minor,
                    source: ee_sim::save_versions::LoadSource::SavedGame,
                },
                sim_world,
            ) as i64;
        }
        let cp = super::records::with_player(pl, |p| p.objects.mComputerPlayer, sim_world).raw();
        if r == PF_OK && kind == 1 {
            // Keep the 0.251 discriminator for readers that also support classic saves.
            r = file.write_u8(PP_ENGINE_NEXT);
        }
        if r == PF_OK && kind == 1 {
            // port: the next engine's AI id (Load: from 0.253)
            let mut ai = ee_sim::ai::next_game::engine_ai_in(owner, ee_sim::ai::CpHandle::from(cp as u64), sim_world);
            if ai.is_empty() {
                ai = crate::ai_host::classic_ai_id().unwrap_or_else(|| b"none".to_vec());
            }
            r = write_block(file, &ai);
        }
        if r == PF_OK && kind == 1 {
            // port: the next engine's state (Load: from 0.252); a script's failure is logged, its state goes
            let mut bytes = Vec::new();
            ee_sim::ai::next_game::next_save(owner, ee_sim::ai::CpHandle::from(cp as u64), &mut bytes, sim_world);
            r = write_block(file, &bytes);
        }
        if r == PF_OK && kind == 1 {
            // port: the per-unit Lua interface's state (Load: from 0.280)
            let mut bytes = Vec::new();
            ee_sim::ai::units_bind::units_save(owner, ee_sim::ai::CpHandle::from(cp as u64), &mut bytes, sim_world);
            r = write_block(file, &bytes);
        }
        if r == PF_OK && kind == 1 {
            // port: the computer's own difficulty (Load: from 0.286)
            let own = {
                let world = &*sim_world;
                world.player_by_handle(cp as u64).and_then(|p| p.computer()).and_then(|cp| cp.objects.mOwnDifficulty)
            };
            r = file.write_u8(own.unwrap_or(PP_NO_DIFFICULTY));
        }
        i += 1;
    }
    r as i32
}

/// GetPlayerType: 0 human, 1 computer, 3 both (asserts when neither).
fn player_type(pl: P, sim_world: &ee_sim::World) -> i32 {
    let computer = !super::records::with_player(pl, |p| p.objects.mComputerPlayer, sim_world).is_null();
    let human = !super::records::with_player(pl, |p| p.objects.mHumanPlayer, sim_world).is_null();
    verify(computer || human, 274, c"a[0] != 0");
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
#[derive(Default)]
pub struct EeGameSaveHeaderFields {
    /// "Load game name"
    pub mName: ee_base::ustring::UString,
    /// "Load game description"
    pub mDescription: ee_base::ustring::UString,
    pub mMajorVersion: u32,
    /// (LoadHeader: major 0 with minor < 0xc5 is too old)
    pub mMinorVersion: u32,
    pub mPlayerNames: ee_base::ustring::UString,
    pub mDate: ee_base::ustring::UString,
    pub mL4E4: u32,
    /// (3)
    pub mNumPlayers: u32,
    pub mChecksum: u32,
    /// the chunks' tags in save order (was a C++ `std::vector<long>`)
    pub mChunkTypes: Vec<i32>,
}

/// The header's own part: its record and the scenario's seven media strings (`EESMMediaStrings`), owned by the
/// header and borrowed through its lock ([`with_header`], [`edit_header`], [`hdr_media`]).
#[derive(Default)]
struct HeaderPart {
    fields: EeGameSaveHeaderFields,
    media: [super::global_objects::UWideStringM; 7],
}

/// `EEPSaveGameHeader` (player/tech round 13: a Rust allocation; its C++ constructor and destructor went): its own
/// part behind a lock, and the game options (`EEGameOptions`), an options record handed out by address
/// ([`hdr_options`]; the options' own lock).
#[derive(Default)]
struct HeaderM {
    part: std::sync::Mutex<HeaderPart>,
    options: super::global_objects::GameOptionsM,
}

/// The lock of header `header`'s own part, shared (the options next to it are reached by address only).
fn header_part<'a>(header: P) -> &'a std::sync::Mutex<HeaderPart> {
    super::records::ref_of(core::ptr::with_exposed_provenance(header + std::mem::offset_of!(HeaderM, part)))
}

/// Header `header`'s part for one operation (no header access inside `f`).
fn with_part<R>(header: P, f: impl FnOnce(&mut HeaderPart) -> R) -> R {
    f(&mut header_part(header).lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Read header `header`'s record.
pub(crate) fn with_header<R>(header: P, f: impl FnOnce(&EeGameSaveHeaderFields) -> R) -> R {
    with_part(header, |part| f(&part.fields))
}

/// Change header `header`'s record (no header access inside `f`).
pub(crate) fn edit_header<R>(header: P, f: impl FnOnce(&mut EeGameSaveHeaderFields) -> R) -> R {
    with_part(header, |part| f(&mut part.fields))
}

/// A copy of header `header`'s chunk tags.
pub(crate) fn hdr_tags(header: P) -> Vec<i32> {
    with_header(header, |f| f.mChunkTypes.clone())
}

/// `&header->mGameOptions`.
pub(crate) fn hdr_options(header: P) -> P {
    header + std::mem::offset_of!(HeaderM, options)
}

/// `&header->mMediaStrings`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn hdr_media<T>(header: P, f: impl FnOnce(&mut [UWideString; 7]) -> T) -> T {
    with_part(header, |part| f(&mut part.media))
}

/// `new EEPSaveGameHeader`: the members made in order (the strings, the options, the media strings), then the
/// constructor's body ([`hdr_init`]).
pub fn ee_gamecpp_hdr_new(sim_world: &ee_sim::World) -> *mut c_void {
    let mut record = Box::<HeaderM>::default();
    super::options::init(sim_world.tech().epoch_count(), core::ptr::from_mut(&mut record.options).expose_provenance());
    let header = Box::into_raw(record) as P;
    hdr_init(header);
    header as *mut c_void
}

/// `delete header` of a header [`ee_gamecpp_hdr_new`] made (NULL: nothing): the chunk tags, then the members in
/// reverse order.
///
/// # Safety
/// `header` is NULL or a header [`ee_gamecpp_hdr_new`] made, not used after.
pub fn ee_gamecpp_hdr_delete(header: *mut c_void) {
    hdr_delete_usize(header as usize);
}

/// A header Rust makes and deletes when it goes (was `Owned::new(O::PsHeaderNew, O::PsHeaderDelete)`).
pub(crate) struct Header(pub P);

impl Header {
    pub(crate) fn new(sim_world: &ee_sim::World) -> Header {
        Header(ee_gamecpp_hdr_new(sim_world) as P)
    }
}

impl Drop for Header {
    fn drop(&mut self) {
        hdr_delete_usize(self.0);
    }
}

/// `new EEPSaveGameHeader` (the screens' shim; game_cpp.rs).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn hdr_new_usize(sim_world: &ee_sim::World) -> usize {
    ee_gamecpp_hdr_new(sim_world) as usize
}

/// `delete header` (the screens' shim; game_cpp.rs).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn hdr_delete_usize(header: usize) {
    if header == 0 {
        return;
    }
    with_part(header, |part| {
        part.fields.mChunkTypes = Vec::new();
        for m in part.media.iter_mut().rev() {
            super::wstr::free_wide(m);
        }
    });
    super::options::destruct_in_place(hdr_options(header));
    with_part(header, |part| {
        let f = &mut part.fields;
        for s in [&mut f.mDate, &mut f.mPlayerNames, &mut f.mDescription, &mut f.mName] {
            super::wstr::free_narrow(s);
        }
    });
    drop(super::take_boxed::<HeaderM>(header));
}

/// `EEPSaveGameHeader()`'s body (player/tech round 12: was EESaveLoad.cpp's): a placeholder name and description,
/// version 0.1, three players (the strings made by [`ee_gamecpp_hdr_new`]).
fn hdr_init(header: P) {
    edit_header(header, |f| {
        f.mName.assign_str("Load game name");
        f.mDescription.assign_str("Load game description");
        f.mMajorVersion = 0;
        f.mL4E4 = 0;
        f.mChecksum = 0;
        f.mMinorVersion = 1;
        f.mNumPlayers = 3;
        f.mChunkTypes = Vec::new();
    });
}

/// A header's string `s` loaded from (`save` false) or saved to `file` (`UString::Load` / `Save`).
fn load_header_text(s: &mut UString, file: Pf) -> i64 {
    if !s.is_allocated() {
        return PF_FAILED;
    }
    s.load(&mut { file.0 }).code() as i64
}

fn save_header_text(s: &UString, file: Pf) -> i64 {
    if !s.is_allocated() {
        return PF_FAILED;
    }
    save_text(s, file)
}

fn save_text(rec: &UString, file: Pf) -> i64 {
    rec.save(&mut { file.0 }).code() as i64
}

/// `EEPSaveGameHeader::Load`: the name and version part, then the body (a save older than 0.255 holds Windows-1252
/// text, converted as it loads); the first read error.
pub(crate) fn load_save_header(header: P, memory: &mut super::persistent::MemFile, sim_world: &ee_sim::World) -> i64 {
    use ee_base::fs::TextDecoding;
    let file = Pf(memory.handle());
    // The name and description precede the version and have always been auto-detected.
    memory.with_state(|s| s.set_text_decoding(TextDecoding::Auto));
    let result = load_header(header, file);
    if result != PF_OK {
        return result;
    }
    if !with_header(header, |f| ee_sim::save_versions::EESaveTextIsUtf8(f.mMajorVersion, f.mMinorVersion)) {
        memory.with_state(|s| s.set_text_decoding(TextDecoding::Windows1252));
    }
    // The save version governs all chunks, including preview scans. Their
    // individual version numbers describe the payload layouts only.
    let result = load_body(header, file, sim_world);
    if result != PF_OK {
        memory.with_state(|s| s.set_text_decoding(TextDecoding::Auto));
    }
    result
}

/// LoadHeader: the name, description and version; fails for saves older than 0.197.
fn load_header(header: P, file: Pf) -> i64 {
    edit_header(header, |f| load_header_fields(f, file))
}

fn load_header_fields(f: &mut EeGameSaveHeaderFields, file: Pf) -> i64 {
    let mut r = load_header_text(&mut f.mName, file);
    if r != PF_OK {
        return r;
    }
    r = load_header_text(&mut f.mDescription, file);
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

/// `mMediaStrings.Load` / `Save` (ee_scenario entry.rs): the header's seven strings through a scenario media
/// record (copied in, and back after a load).
fn media_io(header: P, file: Pf, save: bool) -> i64 {
    #[cfg(not(test))]
    {
        use ee_sim::wide_text::WideText;
        let mut media = ee_sim::scenario::elements::EESMMediaStrings::new();
        hdr_media(header, |strings| {
            for (k, src) in strings.iter().enumerate() {
                *media.string(k) =
                    if !src.is_allocated() { WideText::null() } else { WideText::from_bytes(src.bytes()) };
            }
        });
        let r = ee_sim::scenario::entry::ee_scenario_en_media_io(&mut media, file.0, save);
        if !save {
            hdr_media(header, |strings| {
                for (src, dst) in media.as_array().into_iter().zip(strings.iter_mut()) {
                    dst.assign_bytes(src.bytes());
                }
            });
        }
        r as i64
    }
    #[cfg(test)]
    {
        let _ = (header, file, save);
        0
    }
}

/// LoadBody: the player names, date, game options, player count, chunk tags, media strings and checksum.
fn load_body(header: P, file: Pf, sim_world: &ee_sim::World) -> i64 {
    let mut r = edit_header(header, |f| {
        let mut r = load_header_text(&mut f.mPlayerNames, file);
        if r == PF_OK {
            r = load_header_text(&mut f.mDate, file);
        }
        if r == PF_OK {
            r = file.read_ulong(&mut f.mL4E4);
        }
        r
    });
    if r == PF_OK {
        let (maj, min) = with_header(header, |f| (f.mMajorVersion, f.mMinorVersion));
        r = super::options::load(hdr_options(header), maj, min, file.0, sim_world) as i64;
    }
    if r == PF_OK {
        r = edit_header(header, |f| file.read_ulong(&mut f.mNumPlayers));
    }
    if r == PF_OK {
        edit_header(header, |f| f.mChunkTypes.clear());
        let mut count: i32 = 0;
        r = file.read_long(&mut count);
        if r == PF_OK {
            let mut i = 0;
            while i < count && r == PF_OK {
                let mut value: u32 = 0;
                r = file.read_ulong(&mut value);
                if r == PF_OK {
                    edit_header(header, |f| f.mChunkTypes.push(value as i32));
                }
                i += 1;
            }
            if r == PF_OK {
                r = media_io(header, file, false);
                if r == PF_OK {
                    r = edit_header(header, |f| file.read_ulong(&mut f.mChecksum));
                }
            }
        }
    }
    r
}

/// `EEPSaveGameHeader::LoadFromFile`: a save file opened, copied into memory and its header read from there.
pub fn ee_gamecpp_hdr_load_from_file(header: *mut c_void, file: FileHandle, sim_world: &ee_sim::World) -> i32 {
    let header = header as P;
    let mut memory = super::persistent::MemFile::new(1000, 1);
    let mut r = Pf(file).open(1);
    if r != PF_OK {
        return r as i32;
    }
    r = memory.load(file);
    if r == PF_OK {
        Pf(file).close();
        r = load_save_header(header, &mut memory, sim_world);
        Pf(memory.handle()).close();
    }
    r as i32
}

/// `EEPSaveGameHeader::Save`: the name and version part, then the body; the first write error.
pub fn ee_gamecpp_hdr_save(header: *mut c_void, file: FileHandle) -> i32 {
    let (header, file) = (header as P, Pf(file));
    // the header part
    let mut r = with_header(header, |f| {
        let mut r = save_header_text(&f.mName, file);
        if r != PF_OK {
            return r;
        }
        r = save_header_text(&f.mDescription, file);
        if r != PF_OK {
            return r;
        }
        r = file.write_ulong(f.mMajorVersion);
        if r == PF_OK {
            r = file.write_ulong(f.mMinorVersion);
        }
        if r != PF_OK {
            return r;
        }
        // the body
        r = save_header_text(&f.mPlayerNames, file);
        if r != PF_OK {
            return r;
        }
        r = save_header_text(&f.mDate, file);
        if r != PF_OK {
            return r;
        }
        file.write_ulong(f.mL4E4)
    });
    if r != PF_OK {
        return r as i32;
    }
    r = super::options::save(hdr_options(header), file.0) as i64;
    if r != PF_OK {
        return r as i32;
    }
    r = with_header(header, |f| file.write_ulong(f.mNumPlayers));
    if r != PF_OK {
        return r as i32;
    }
    let tags = hdr_tags(header);
    r = file.write_long(tags.len() as i32);
    if r != PF_OK {
        return r as i32;
    }
    for tag in tags {
        if r != PF_OK {
            break;
        }
        r = file.write_ulong(tag as u32);
    }
    if r != PF_OK {
        return r as i32;
    }
    r = media_io(header, file, true);
    if r == PF_OK {
        r = with_header(header, |f| file.write_ulong(f.mChecksum));
    }
    r as i32
}

// ---------------------------------------------------------------------------------------------- the multiplayer state

/// `EEPMultiplayerHelper::Load`: the physics state and the eight network tick counters; only the server's or client's
/// physics tick restored from them; the first read error.
pub(super) fn pmh_load(
    major: u32,
    minor: u32,
    file: Pf,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let v = match physics::load_multiplayer(physics() as usize, file.0, (major, minor), destination.session, sim_world)
    {
        Ok(counters) => counters,
        Err(status) => return status,
    };
    if super::net::present() {
        let comms = super::net::global();
        if comms.is_server() {
            comms.sv_set(EeNetSvSet::CurrentPhysicsTick, v[7] as u32);
        } else if let Some(client) = comms.client {
            client.set_current_physics_tick(v[2] as u32).ok();
        }
    }
    PF_OK as i32
}

/// `EEPMultiplayerHelper::Save`: the physics state and the server's or client's network tick counters (nothing for
/// versions up to 0.12); the first write error.
pub fn pmh_save(major: u32, minor: u32, file: Pf, sim_world: &mut ee_sim::World) -> i32 {
    if major <= 0 && minor <= 12 {
        return PF_OK as i32;
    }
    let mut v: [u32; 8] = [0; 8];
    let comms = super::net::global();
    v[3] = comms.get(EeNetCommsField::CtsProcessed) as u32;
    // GetLastTickReceived: the field's `long` (-2 before the connection, -1 none) as an unsigned long
    v[4] = comms.get(EeNetCommsField::LastTickReceived) as i32 as i32 as u32;
    if let Some(server) = comms.server {
        v[5] = comms.sv_get(EeNetSvGet::LastCtMessageId) as u32;
        v[6] = comms.current_ct() as u32;
        v[7] = comms.sv_get(EeNetSvGet::CurrentPhysicsTick) as u32;
        // (a freed server: no message numbered yet)
        v[0] = server.message_manager_current_number().unwrap_or(0);
    } else {
        v[1] = comms.current_ct() as u32;
        // (no live client: the tick a game starts at)
        v[2] = comms.client.and_then(|c| c.current_physics_tick()).unwrap_or(0);
    }
    // SAFETY: as Load's (EEPhysics::Save)
    let mut r = physics::physics_save(physics() as usize, file.0, sim_world) as i64;
    for &x in v.iter() {
        if r != PF_OK {
            return r as i32;
        }
        r = file.write_ulong(x);
    }
    r as i32
}

// ---------------------------------------------------------------------------------------------- the calamities

/// `EEPCalamityHelper::Load`: the active calamities, then the contagion manager; the contagion manager's error.
pub fn pch_load(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    helper: P,
    major: u32,
    minor: u32,
    file: Pf,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut list = Vec::new();
    let mut count: i32 = 0;
    file.read_long(&mut count);
    for _ in 0..count {
        let mut calamity = ee_sim::world::heads::CalamityHead::empty();
        // Load fills only the record. No address escapes the file operation.
        super::calamity_io_call(db, std::ptr::from_mut(&mut calamity).expose_provenance(), file.0, true, sim_world);
        list.push(db.stage_restore(calamity, (major, minor)));
    }
    // the chunk's contagion manager and the open file (EEContagionManager::Load)
    with_pch(helper, |c| {
        c.staged = Some(list);
        c.contagion_manager().load(
            &mut crate::gamecpp::calamity_io::contagion(owner),
            file.0,
            major,
            minor,
            ee_sim::save_versions::EESaveHasContagionCounter(major, minor),
            sim_world,
        )
    })
}

/// `EEPCalamityHelper::RepairPointers`: the loaded calamities reconnected to their caster and target units and their
/// media loaded (those whose units are gone deleted); then the contagions reconnected.
pub fn pch_repair(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    helper: P,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let Some(staged) = with_pch(helper, |c| c.staged.take()) else {
        return 0;
    };
    let mut list = RepairedCasts::repair(owner, shared, staged, sim_world);
    let ids = list.handles();
    // the chunk's contagion manager (EEContagionManager::RestorePointers)
    with_pch(helper, |c| {
        c.calamities = Some(list);
        c.contagion_manager().restore(&mut crate::gamecpp::calamity_io::contagion(owner), &ids, sim_world);
    });
    0
}

/// `EEPCalamityHelper::Save`: the calamity manager's active calamities (with their current target ids) and the world's
/// contagions.
pub fn pch_save(source: P, major: u32, minor: u32, file: Pf, sim_world: &ee_sim::World) -> i32 {
    let _source = with_pch(source, |c| c.save_source).expect("calamity save source");
    let world_helper = crate::gamecpp::records::world_fields(&sim_world.shared).mCalamityHelper as P;
    let owner = calamity_owner(world_helper).filter(|env| env.calamities.loaded());
    verify(owner.is_some(), 334, c"a[0] != 0");
    let Some(owner) = owner else { return 0 };
    // Contagion helpers refer to the indices of the same ordered cast list.
    // Capture both before entering the legacy file writer.
    let (list, contagions) = {
        let world = &*sim_world;
        (world.active_casts.active_handles(), world.contagions.archive(world.units()))
    };
    save_active_calamities(&owner.calamities, &list, file, sim_world);
    contagions.save(
        &mut crate::gamecpp::calamity_io::GameContagion,
        file.0,
        ee_sim::save_versions::EESaveHasContagionCounter(major, minor),
        &list,
    )
}

/// The file writer obtains the current ID from the retained unit. A
/// pending disaster unit can gain an ID after binding. Updating the cast's
/// cached ID here would change the simulation checksum just by saving.
fn save_active_calamities(
    classes: &ee_sim::tech::calamity_record::Calamities,
    list: &[P],
    file: Pf,
    sim_world: &ee_sim::World,
) {
    file.write_long(list.len() as i32);
    for &calamity in list {
        let found = classes.class_index(crate::gamecpp::records::calamity_links(calamity).mClass as u64).is_some();
        verify(
            found,
            349,
            c"EECalamityManager::Instance()->GetCalamityClassOffsetToSave(theCurrentCalamityClass, theCurrentClassOffset)",
        );
        // SAFETY: a live calamity and the open file (EECalamity::Save)
        super::calamity_io_call(classes, calamity, file.0, false, sim_world);
    }
}

// ---------------------------------------------------------------------------------------------- the checksum

/// `EEPCalamityHelper` (player/tech round 12: a Rust allocation; units round 22: its C++ header and the world's
/// GetContagionManager went, the C++ names it only as `class EEPCalamityHelper*`): the tag, the loaded calamities (null until a load; were a C++
/// `std::vector<EECalamity*>*`) and the staged contagion manager (transferred to World on installation).
#[repr(C)]
struct PchChunk {
    tag: i32,
    record: std::sync::Mutex<PchRecord>,
}

/// A calamity chunk's changing part.
pub(super) struct PchRecord {
    save_source: Option<&'static crate::sim_world::WorldCell>,
    pub(super) owner: Option<std::sync::Arc<ee_sim::world::environment::Environment>>,
    // Owned only until repair. Failed or interrupted loads drop these records directly.
    staged: Option<Vec<Option<ee_sim::world::heads::CalamityHead>>>,
    // Repaired boxes move to the live manager at world installation.
    pub(super) calamities: Option<RepairedCasts>,
    contagion: Option<Box<ContagionManager>>,
}

/// Only an installed chunk owns a live session. A staging chunk uses the
/// destination database passed to pch_load while the old world is still running.
pub(crate) fn calamity_owner(helper: P) -> Option<std::sync::Arc<ee_sim::world::environment::Environment>> {
    if helper == 0 {
        return None;
    }
    with_pch(helper, |c| c.owner.clone())
}

/// A live calamity chunk's members, for one operation (made by [`new_calamities`]; `f` must not reach the same
/// chunk again).
pub(super) fn with_pch<R>(helper: P, f: impl FnOnce(&mut PchRecord) -> R) -> R {
    let chunk = super::records::ref_of(core::ptr::with_exposed_provenance::<PchChunk>(helper));
    f(&mut chunk.record.lock().unwrap_or_else(|e| e.into_inner()))
}

type ContagionManager = ee_sim::tech::contagion_store::EeContagionManager;

impl PchRecord {
    /// The loaded calamities (`*mCalamities`), if any.
    #[cfg(test)]
    fn calamities(&mut self) -> Option<&mut RepairedCasts> {
        self.calamities.as_mut()
    }
    /// The contagion manager (`mContagionManager`).
    pub(super) fn contagion_manager(&mut self) -> &mut ContagionManager {
        self.contagion.as_mut().expect("staged contagion manager")
    }

    pub(super) fn take_contagions(&mut self) -> ContagionManager {
        *self.contagion.take().expect("install staged contagions only once")
    }
    /// The destructor's part (`clear`: the calamity list and the contagion manager deleted) and the constructor's
    /// (`fresh`: a new contagion manager); Reset does both.
    pub(super) fn reset(&mut self, clear: bool, fresh: bool) {
        if clear {
            self.staged = None;
            self.calamities = None;
            self.contagion = None;
        }
        if fresh {
            self.contagion = Some(Box::default());
        }
    }
}

/// A save chunk borrows the same live session as the map and players.
pub(super) fn save_calamities(owner: &'static crate::sim_world::WorldCell) -> P {
    let chunk = new_calamities();
    with_pch(chunk, |c| c.save_source = Some(owner));
    chunk
}

/// An empty calamity chunk with a fresh contagion manager.
pub(super) fn new_calamities() -> P {
    let mut record = PchRecord { save_source: None, owner: None, staged: None, calamities: None, contagion: None };
    record.reset(false, true);
    let tag = super::persist_save::PS_TAG_CALAMITIES as i32;
    Box::into_raw(Box::new(PchChunk { tag, record: std::sync::Mutex::new(record) })) as P
}

/// `delete` of a calamity chunk [`new_calamities`] made (nothing for null).
pub(super) fn delete_calamities(helper: P) {
    if helper != 0 {
        // SAFETY: made by `new_calamities`, freed once
        let mut c = super::take_boxed::<PchChunk>(helper).record.into_inner().unwrap_or_else(|e| e.into_inner());
        c.reset(true, false);
    }
}

/// `EEPChecksum::Load`: the verbose flag and the described checksum entries; the first read error.
pub fn pc_load(chunk: P, file: Pf) -> i32 {
    super::persistent::with_checksum(chunk, |set| load_checksum(set, file))
}

fn load_checksum(set: &mut ErrorChecksum, file: Pf) -> i32 {
    set.clear();
    let mut verbose = false;
    let mut r = file.read_bool(&mut verbose);
    if r != PF_OK {
        return r as i32;
    }
    set.verbose = verbose;
    let mut count: i32 = 0;
    r = file.read_long(&mut count);
    if r != PF_OK {
        return r as i32;
    }
    let mut description = ee_base::ustring::UString::new();
    let mut i = 0;
    while i < count && r == PF_OK {
        r = load_header_text(&mut description, file);
        if r != PF_OK {
            i += 1;
            continue;
        }
        let mut value: u32 = 0;
        r = file.read_ulong(&mut value);
        if r == PF_OK {
            set.push(description.bytes(), value);
        }
        i += 1;
    }
    r as i32
}

/// `EEPChecksum::Save`: the verbose flag and the described checksum entries; the first write error.
pub fn pc_save(chunk: P, file: Pf) -> i32 {
    super::persistent::with_checksum(chunk, |set| save_checksum(set, file))
}

fn save_checksum(set: &ErrorChecksum, file: Pf) -> i32 {
    let count = set.entries.len();
    let mut r = file.write_bool(set.verbose);
    if r != PF_OK {
        return r as i32;
    }
    r = file.write_long(count as i32);
    if r != PF_OK {
        return r as i32;
    }
    let mut i = 0;
    while i < count && r == PF_OK {
        let entry = &set.entries[i];
        let us = UString::from_bytes(&entry.description);
        r = save_text(&us, file);
        if r == PF_OK {
            r = file.write_ulong(entry.checksum);
        }
        i += 1;
    }
    r as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staged_calamity_chunk_cannot_alias_the_live_session() {
        use std::sync::Arc;
        let live = new_calamities();
        let pending = new_calamities();
        let mut first = ee_sim::World::new();
        let mut second = ee_sim::World::new();
        let activate = |world: &mut ee_sim::World| {
            let class = ee_sim::tech::calamity_class::ClassSnapshot { handle: 1, kind: 20, ..Default::default() };
            let mut head = Box::new(ee_sim::world::heads::CalamityHead::empty());
            head.links.mClass = class.handle as usize;
            world.active_casts.activate_order(head, &class).0
        };
        let live_handle = activate(&mut first);
        let pending_handle = activate(&mut second);
        assert_ne!(live_handle, pending_handle);
        with_pch(live, |c| c.owner = Some(first.shared.environment.clone()));
        assert!(calamity_owner(pending).is_none());
        let in_flight = calamity_owner(live).unwrap();
        let retired = Arc::downgrade(&in_flight);
        delete_calamities(live);
        with_pch(pending, |c| c.owner = Some(second.shared.environment.clone()));
        assert!(!Arc::ptr_eq(&in_flight, &calamity_owner(pending).unwrap()));
        assert_eq!(first.active_casts.active_handles(), [live_handle]);
        drop(first);
        assert_eq!(second.active_casts.active_handles(), [pending_handle]);
        drop(in_flight);
        assert!(retired.upgrade().is_none());
        delete_calamities(pending);
    }

    #[test]
    fn header_version_changes_decoding_only_after_the_description_and_resets_on_failure() {
        let sim_world = &mut ee_sim::World::new();
        use ee_base::fs::{FsFile, TextDecoding};
        for (minor, player) in [(254_u32, "\u{c3}\u{a9}"), (255, "é")] {
            let header = Header::new(sim_world);
            let mut memory = super::super::persistent::MemFile::new(64, 1);
            let text = [3, 0, 0, 0, 0xc3, 0xa9, 0];
            memory.with_state(|file| {
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.write(&0_u32.to_le_bytes()), Ok(4));
                assert_eq!(file.write(&minor.to_le_bytes()), Ok(4));
                assert_eq!(file.write(&text), Ok(7));
                assert_eq!(file.set_position(0, 0), Ok(()));
                file.set_text_decoding(TextDecoding::Windows1252);
            });
            // Stop before the date to exercise the failed header cleanup.
            assert_ne!(load_save_header(header.0, &mut memory, sim_world), PF_OK);
            with_header(header.0, |f| {
                assert_eq!(f.mName.bytes(), "é".as_bytes());
                assert_eq!(f.mDescription.bytes(), "é".as_bytes());
                assert_eq!(f.mPlayerNames.bytes(), player.as_bytes());
            });
            assert_eq!(memory.with_state(|s| s.text_decoding()), TextDecoding::Auto);
        }
    }

    #[test]
    fn new_headers_own_distinct_names_media_and_chunk_lists() {
        let sim_world = &mut ee_sim::World::new();
        let a = Header::new(sim_world);
        let b = Header::new(sim_world);
        with_header(a.0, |f| {
            assert_eq!(f.mName.bytes(), b"Load game name");
            assert_eq!(f.mNumPlayers, 3);
            assert_eq!(f.mMinorVersion, 1);
        });
        edit_header(a.0, |f| f.mName.assign_str("First"));
        hdr_media(a.0, |media| media[6].assign_str("intro"));
        edit_header(a.0, |f| f.mChunkTypes.push(77));
        assert_eq!(hdr_tags(a.0), [77]);
        drop(a);
        assert_eq!(with_header(b.0, |f| f.mName.bytes().to_vec()), b"Load game name");
        assert_eq!(hdr_media(b.0, |media| media[6].length()), 0);
        assert!(hdr_tags(b.0).is_empty());
    }

    #[test]
    fn a_header_is_borrowed_through_its_lock_from_two_threads() {
        let sim_world = &mut ee_sim::World::new();
        let header = Header::new(sim_world);
        let h = header.0;
        // Each edit is the only reference while it runs: another thread waits for it.
        std::thread::scope(|scope| {
            for t in 0..2 {
                scope.spawn(move || {
                    for i in 0..200 {
                        edit_header(h, |f| {
                            let before = f.mChunkTypes.len();
                            f.mChunkTypes.push(t * 1000 + i);
                            f.mChecksum = f.mChecksum.wrapping_add(1);
                            assert_eq!(f.mChunkTypes.len(), before + 1);
                        });
                    }
                });
            }
        });
        with_header(h, |f| {
            assert_eq!(f.mChunkTypes.len(), 400);
            assert_eq!(f.mChecksum, 400);
        });
        // The options are outside the part's lock: reachable while it is held, and not inside it.
        let options = hdr_options(h);
        with_header(h, |_| assert_ne!(options, 0));
        assert!(!header_part(h).is_poisoned());
        // A copy outlives the borrow; nothing hands out a reference past the closure.
        let tags = hdr_tags(h);
        edit_header(h, |f| f.mChunkTypes.clear());
        assert_eq!(tags.len(), 400);
    }

    #[test]
    fn saving_a_registered_storm_archives_its_id_without_changing_the_live_checksum() {
        use ee_sim::tech::calamity_class::{ClassSnapshot, EeCalamityClassFields};
        use ee_sim::world::{heads::CalamityHead, Unit};

        let mut fields = EeCalamityClassFields { mClassEnum: 4, mID: 0, ..Default::default() };
        let class = std::ptr::from_mut(&mut fields).expose_provenance();
        let snapshot = ClassSnapshot { handle: class as u64, kind: 4, ..Default::default() };
        // The save reads the target's ID from the game's World, its owner.
        let world = crate::sim_world::cell();
        let caller = std::panic::Location::caller();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = u32::MAX;
        let (key, target) = world.update(caller, |world| world.units_mut().insert(unit, false));
        let db = world.shared().environment.calamities.clone();
        db.replace_classes(vec![Some(snapshot)]);
        let mut storm = Box::new(CalamityHead::empty());
        storm.links.mClass = class;
        storm.links.mTargetUnit = target as usize;
        storm.fields.mHasTargetUnit = true;
        let (handle, _) = world.update(caller, |world| world.active_casts.activate_order(storm, &snapshot));
        // The roster assigns an ID after the pending storm is bound.
        world.update(caller, |world| world.units_mut().get_mut(key).unwrap().rts.mUnitID = 0x0100_0037);
        let checksum = world.update(caller, |world| world.active_casts.sync_checksum());
        let memory = crate::gamecpp::persistent::MemFile::new(512, 1);
        let file = Pf(memory.handle());
        let handles = world.update(caller, |world| world.active_casts.active_handles());
        assert_eq!(handles, [handle]);
        world.command(|sim_world| save_active_calamities(&db, &handles, file, sim_world));
        assert_eq!(crate::gamecpp::records::calamity_fields(handle).mTargetUnitID, u32::MAX);
        assert_eq!(world.update(caller, |world| world.active_casts.sync_checksum()), checksum);

        crate::gamecpp::mem_file_rewind(file.0);
        let mut count = 0;
        assert_eq!(file.read_long(&mut count), 0);
        assert_eq!(count, 1);
        let mut decoded = CalamityHead::empty();
        let record = std::ptr::from_mut(&mut decoded).expose_provenance();
        assert_eq!(
            world.command(|sim_world| crate::gamecpp::calamity_io_call(&db, record, file.0, true, sim_world)),
            0
        );
        assert!(decoded.fields.mHasTargetUnit);
        assert_eq!(decoded.fields.mTargetUnitID, 0x0100_0037);
    }

    #[test]
    fn repair_preserves_missing_class_slots_without_loading_media() {
        let sim_world = &mut ee_sim::World::new();
        let owner = crate::sim_world::WorldCell::isolated();
        let helper = new_calamities();
        let missing = ee_sim::world::heads::CalamityHead::empty();
        let mut missing_with_caster = ee_sim::world::heads::CalamityHead::empty();
        missing_with_caster.fields.mOriginatingUnitID = 123;
        let shared = owner.shared();
        let db = &shared.environment.calamities;
        let staged = vec![db.stage_restore(missing, (0, 30)), db.stage_restore(missing_with_caster, (0, 30))];
        with_pch(helper, |c| c.staged = Some(staged));
        assert_eq!(pch_repair(&owner, &owner.shared(), helper, sim_world), 0);
        assert!(with_pch(helper, |c| c.staged.is_none()));
        assert_eq!(with_pch(helper, |c| c.calamities().unwrap().handles()), [0, 0]);
        assert_eq!(pch_repair(&owner, &owner.shared(), helper, sim_world), 0);
        assert_eq!(with_pch(helper, |c| c.calamities().unwrap().handles()), [0, 0]);
        delete_calamities(helper);
    }

    #[test]
    fn pre_030_contagions_do_not_resolve_casters_or_publish_helper_links() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_class::{ClassSnapshot, EeCalamityClassFields};
        let owner = crate::sim_world::WorldCell::isolated();
        let helper = new_calamities();
        let db = ee_sim::tech::calamity_record::Calamities::default();
        let mut class = EeCalamityClassFields { mClassEnum: 7, mID: 0, ..Default::default() };
        let handle = std::ptr::from_mut(&mut class).expose_provenance();
        db.replace_classes(vec![Some(ClassSnapshot { handle: handle as u64, kind: 7, ..Default::default() })]);
        let mut plague = ee_sim::world::heads::CalamityHead::empty();
        plague.links.mClass = handle;
        let memory = crate::gamecpp::persistent::MemFile::new(512, 1);
        let file = Pf(memory.handle());
        assert_eq!(file.write_long(1), 0);
        let record = std::ptr::from_mut(&mut plague).expose_provenance();
        assert_eq!(crate::gamecpp::calamity_io_call(&db, record, file.0, false, sim_world), 0);
        // One helper referencing slot zero, one saved unit ID, helper ID
        // and spread timer. Version 0.29 has no update timer or counter.
        for word in [1, 0, 1, 123, 5, 0] {
            assert_eq!(file.write_ulong(word), 0);
        }
        crate::gamecpp::mem_file_rewind(file.0);
        assert_eq!(pch_load(&owner, &db, helper, 0, 29, file, sim_world), 0);
        assert!(with_pch(helper, |c| matches!(c.staged.as_deref(), Some([None]))));
        assert!(with_pch(helper, |c| c.contagion_manager().helper_mut(5).is_some()));
        assert_eq!(pch_repair(&owner, &owner.shared(), helper, sim_world), 0);
        assert_eq!(with_pch(helper, |c| c.calamities().unwrap().handles()), [0]);
        assert!(with_pch(helper, |c| c.contagion_manager().helpers().next().is_none()));
        delete_calamities(helper);
    }

    #[test]
    fn failed_seat_publishes_sight_for_the_loaded_prefix_only() {
        use ee_sim::units::player_lists::PlayerList;
        let owner = crate::sim_world::WorldCell::isolated();
        let [first, second] = owner.update(std::panic::Location::caller(), |world| {
            [1, 2].map(|id| {
                let mut player = Box::new(ee_sim::world::Player::new());
                player.rts.mPlayerID = id;
                player.saved.mSharedLOS = true;
                player.lists = Some(Box::default());
                world.register_unplaced_player(player) as P
            })
        });
        let helper = new_players(None);
        let mut guard = chunk(helper).roster.lock().unwrap();
        let roster = &mut *guard;
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
                .update(|sim_world| roster.publish(&owner, None, true, sim_world)),
            PF_OK
        );
        assert!(!roster.fields.mLoaded);
        for player in [first, second] {
            let read = Ok(StagedPlayer { player, script: None });
            assert_eq!(
                (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| roster.publish(
                    &owner,
                    Some(read),
                    false,
                    sim_world
                )),
                PF_OK
            );
        }
        assert!(roster.fields.mLoaded);
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| roster.publish(
                &owner,
                Some(Err(PF_FAILED)),
                false,
                sim_world
            )),
            PF_FAILED
        );
        assert_eq!(roster.players, [first, second]);
        owner.inspect(std::panic::Location::caller(), |world| {
            for (me, other) in [(first, second), (second, first)] {
                let lists = world.player_by_handle(me as u64).unwrap().lists.as_ref().unwrap();
                assert_eq!(lists[PlayerList::Allies], [other as u64]);
            }
        });
        drop(guard);
        delete_players(helper);
    }

    #[test]
    fn helper_chunks_are_borrowed_shared_and_changed_from_two_threads() {
        let players_chunk = new_players(None);
        let calamities = new_calamities();
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    for i in 0..500 {
                        with_roster(players_chunk, |r| r.players.push(i));
                        with_pch(calamities, |c| c.contagion_manager().helpers().count());
                        assert!(fields(players_chunk).mIsForLoading);
                    }
                });
            }
        });
        // a shared borrow of the chunk, its members changed only under its lock
        assert!(std::ptr::eq(chunk(players_chunk), chunk(players_chunk)));
        assert_eq!(players(players_chunk).len(), 1000);
        assert!(calamity_owner(calamities).is_none());
        delete_players(players_chunk);
        delete_calamities(calamities);
    }

    #[test]
    fn the_player_helper_fields_mirror_the_class() {
        let l = std::mem::size_of::<u32>();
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
