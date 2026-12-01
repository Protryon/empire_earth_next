//! The EE lobby glue's field ops on the game's records (R6 WON lobby and network round 41): the options' and the
//! players' fields the glue reads and writes (ee_won_lobby gluesplit.rs maps a field to its op) were one C++ case
//! each in EELobbyGlueHost.cpp; they are answered here on `EeAppOptionsFields` and `EeAppOptionsPlayerFields`, the
//! records `EEGameOptions` and `EEGameOptionsPlayer` derive from (first and only bases, so the C++ object's address
//! is the record's). The game's options are `gWorld.mLobbyOptions` (gamecpp `LobbyOptions`); the player being made
//! is the glue host's `sEELobbyPlayer` (its `PlayerRecord` op). Bound with the game's glue host
//! ([`ee_app_won_glue_set_game_host`]); the drivers' scripted hosts still see every op.

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ee_won_lobby::eeglue::{EeWonEeGlueHostFn, EeWonEeGlueOp as Op};
use ee_won_lobby::gluesplit::Out;

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};

/// `gWorld.mLobbyOptions`' record.
fn lobby<'a>() -> &'a mut EeAppOptionsFields {
    crate::gamecpp::records::lobby_options()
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

/// `ee_won_eeglue_set_game_host(host)` with the field ops bound to the game's records, every op first answered by
/// the game host layer ([`host`]: EELobbyGlueHost.cpp's cases on the game's Rust objects, R6 WON lobby and network
/// round 45), and the lobby's sounds' host (the sounds' ops are all the game's Rust: [`sound_host`]).
#[no_mangle]
pub extern "C" fn ee_app_won_glue_set_game_host(host: EeWonEeGlueHostFn) {
    ee_won_lobby::gluesplit::set_field_layer(field);
    CPP_HOST.store(host.map_or(0, |f| f as usize), Ordering::Release);
    ee_won_lobby::eesound::ee_won_eesound_register(Some(sound_host));
    ee_won_lobby::eegame::set_game_layer(eegame_layer);
    ee_won_lobby::eeglue::ee_won_eeglue_set_game_host(host.map(|_| glue_host as GlueFn));
}

/// The EE game host's ops on the game (EELobbyGlueHost.cpp's EELobbyGameHost cases until R6 WON lobby and network
/// round 46): the random map types' count and the binary checksum (`EELobbyGetVersion`'s).
#[cfg(not(test))]
fn eegame_layer(op: ee_won_lobby::eegame::EeWonEeGameOp) -> Option<isize> {
    use ee_won_lobby::eegame::EeWonEeGameOp as G;
    match op {
        G::NumMapTypes => Some(ee_sim::rmap::object::ee_rmap_generator_count() as isize),
        G::VersionChecksum => Some(crate::gamecpp::globals::get!(gBinaryChecksum) as isize),
        _ => None,
    }
}
#[cfg(test)]
fn eegame_layer(_: ee_won_lobby::eegame::EeWonEeGameOp) -> Option<isize> {
    None
}

type GlueFn = unsafe extern "C" fn(Op, isize, isize, isize, isize, isize, isize) -> isize;

/// The C++ glue host (EELobbyGlueHost.cpp's GlueHost): the ops [`host`] does not answer.
static CPP_HOST: AtomicUsize = AtomicUsize::new(0);

/// `gEELobbyOpen` and `gEELobbyShown` (EELobbyGlueHost.cpp's statics until R6 WON lobby and network round 45).
static LOBBY_OPEN: AtomicBool = AtomicBool::new(false);
static LOBBY_SHOWN: AtomicBool = AtomicBool::new(false);

/// `sEELobbyAddressList` (the hosts of LobbyGetNetAddresses' list) and `sEELobbyColor` (EELobbyGlueHost.cpp's).
#[cfg(not(test))]
static ADDRESSES: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());
#[cfg(not(test))]
static PLAYER_COLOR: std::sync::Mutex<[f32; 3]> = std::sync::Mutex::new([0.0; 3]);

/// `EEIsLobbyOpen()` (`which` 0) or `EELobbyIsShown()` (1).
#[no_mangle]
pub extern "C" fn ee_app_won_lobby_state(which: i32) -> bool {
    if which == 0 { &LOBBY_OPEN } else { &LOBBY_SHOWN }.load(Ordering::Acquire)
}

/// The game's glue host: [`host`]'s answer, else the C++ host's case.
unsafe extern "C" fn glue_host(op: Op, a: isize, b: isize, c: isize, d: isize, e: isize, f: isize) -> isize {
    if let Some(r) = host(op, a, b, c) {
        return r;
    }
    let h = CPP_HOST.load(Ordering::Acquire);
    if h == 0 {
        return 0;
    }
    // SAFETY: the host function `ee_app_won_glue_set_game_host` stored
    unsafe { std::mem::transmute::<usize, GlueFn>(h)(op, a, b, c, d, e, f) }
}

/// An op of the C++ glue host alone (its statics' addresses: `PlayerRecord`, `HostMe`).
#[cfg(not(test))]
fn cpp_out(op: Op, a: isize, b: isize, c: isize, d: isize, e: isize, f: isize) -> isize {
    let h = CPP_HOST.load(Ordering::Acquire);
    if h == 0 {
        return 0;
    }
    // SAFETY: the host function `ee_app_won_glue_set_game_host` stored
    unsafe { std::mem::transmute::<usize, GlueFn>(h)(op, a, b, c, d, e, f) }
}

/// A call into the glue (`EELobbyShow(a)` ...: `Glue(call, a)`); 0.
#[cfg(not(test))]
fn glue(call: ee_won_lobby::eeglue::EeWonEeGlueCall, a: isize) -> isize {
    // SAFETY: the calls' arguments as the C++ entry points gave them
    unsafe { ee_won_lobby::eeglue::ee_won_eeglue_call(call, a, 0, 0) };
    0
}

/// `EELobbyReturnFromGame` (the action the lobby posts).
#[cfg(not(test))]
extern "C" fn return_from_game() {
    glue(ee_won_lobby::eeglue::EeWonEeGlueCall::ReturnFromGame, 0);
}

/// `EELobbyStartHostedGame` (the action the lobby posts).
#[cfg(not(test))]
extern "C" fn start_hosted_game() {
    glue(ee_won_lobby::eeglue::EeWonEeGlueCall::StartHostedGame, 0);
}

/// `sEELobbyMapIndex` (OptGetMapTypeIndex's: EERMFindGenerator's index, kept when the type is not found).
#[cfg(not(test))]
static MAP_INDEX: AtomicUsize = AtomicUsize::new(0);

/// A read/write lock member (`TSReadWriteLock*`, the Thread System's Rust lock) at `at`: read (0), read unlock (1),
/// write (2) or write unlock (3).
#[cfg(not(test))]
fn rw_lock(at: usize, how: u8) -> isize {
    use ee_base::ts::{ee_ts_lock_read, ee_ts_lock_read_unlock, ee_ts_lock_write, ee_ts_lock_write_unlock, EeTsLock};
    // SAFETY: the live object's lock member (made by its constructor)
    unsafe {
        let lock = *(at as *const *const EeTsLock);
        match how {
            0 => ee_ts_lock_read(lock),
            1 => ee_ts_lock_read_unlock(lock),
            2 => ee_ts_lock_write(lock),
            _ => ee_ts_lock_write_unlock(lock),
        }
    }
    0
}

/// `*to = *from` of two `EEGameOptionsPlayer`s (their records, then the names); 0.
#[cfg(not(test))]
fn copy_player(to: usize, from: usize) -> isize {
    use crate::gamecpp::global_objects as gobj;
    let name = gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0);
    // SAFETY: two live slots' records
    unsafe { *(to as *mut EeAppOptionsPlayerFields) = *(from as *const EeAppOptionsPlayerFields) };
    crate::gamecpp::wstr::assign_from(to + name, from + name);
    0
}

/// `*p = EEGameOptionsPlayer()` (the default record, the name ""); 0.
#[cfg(not(test))]
fn clear_player(p: usize) -> isize {
    use crate::gamecpp::global_objects as gobj;
    // SAFETY: a live slot's record
    unsafe { crate::app::ffi::ee_app_options_player_default(p as *mut EeAppOptionsPlayerFields) };
    crate::gamecpp::preferences::set_text(p + gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0), true, b"");
    0
}

/// EELobbyGlueHost.cpp's cases on the game's options, communications, rasterizer, window and user interface
/// (R6 WON lobby and network round 46): the options' and the world's locks, the default options, the slots and the
/// players being made, the map type's generator; the server's and the client's Rust objects (gamecpp net.rs); the
/// lobby's surfaces; the UI thread's quit post and action queue.
#[cfg(not(test))]
fn game_host(op: Op, a: isize, b: isize, out: Out) -> Option<isize> {
    use crate::gamecpp::global_objects as gobj;
    use crate::gamecpp::globals::get;
    use crate::gamecpp::records::{g_rts, lobby_options_ptr, server_fields};
    use ee_net::net::ffi_server::EeNetSvSet;
    let lobby_lock = || lobby_options_ptr() + gobj::OPT_LOCK;
    let defaults = || gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_OPTIONS;
    let net = crate::gamecpp::net::global;
    let comm = || get!(gCommunications) as usize;
    let p = |x: isize| x as usize;
    Some(match op {
        // the options' and the world's locks
        Op::OptionsReadLock => rw_lock(lobby_lock(), 0),
        Op::OptionsReadUnlock => rw_lock(lobby_lock(), 1),
        Op::OptionsWriteLock => rw_lock(lobby_lock(), 2),
        Op::OptionsEnd => rw_lock(lobby_lock(), 3),
        Op::WorldWriteLock => rw_lock(&g_rts().mLock as *const _ as usize, 2),
        Op::WorldWriteUnlock => rw_lock(&g_rts().mLock as *const _ as usize, 3),
        // the options and their slots
        Op::DefaultOptions => defaults() as isize,
        Op::OptionsPlayerAt => gobj::opt_slot(p(a), b as u32) as isize,
        Op::OptionsCopyLobby => {
            crate::gamecpp::options::ee_gamecpp_options_assign(
                lobby_options_ptr() as *mut c_void,
                defaults() as *const c_void,
            );
            0
        }
        Op::SetLastGameOptions => {
            crate::gamecpp::preferences::ee_gamecpp_prefs_set_last_options(
                gobj::prefs() as *mut c_void,
                lobby_options_ptr() as *const c_void,
            );
            0
        }
        Op::PlayerGetNameEmpty => {
            let name = p(a) + gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0);
            crate::gamecpp::preferences::get_text(name, true).is_empty() as isize
        }
        Op::PlayerNew => clear_player(p(out(Op::PlayerRecord, 0, 0, 0, 0, 0, 0))),
        Op::HostMeNew => clear_player(p(out(Op::HostMe, 0, 0, 0, 0, 0, 0))),
        Op::PlayerCommit => {
            copy_player(gobj::opt_slot(lobby_options_ptr(), a as u32), p(out(Op::PlayerRecord, 0, 0, 0, 0, 0, 0)))
        }
        Op::PlayerCopyTo => copy_player(p(a), p(out(Op::PlayerRecord, 0, 0, 0, 0, 0, 0))),
        // the map type: a generator's name, a name's generator
        Op::OptionMapTypeGenerator => {
            let name = ee_sim::rmap::object::ee_rmap_generator_text(a as c_ulong, false);
            // SAFETY: the generator's NUL-ended name ("" past the table)
            let name = unsafe { std::ffi::CStr::from_ptr(name) }.to_bytes();
            crate::gamecpp::preferences::set_text(lobby_options_ptr() + gobj::OPT_MAP_TYPE, true, name);
            0
        }
        Op::MapIndexClear => {
            MAP_INDEX.store(0, Ordering::Relaxed);
            0
        }
        Op::OptGetMapTypeIndex => {
            let mut index = MAP_INDEX.load(Ordering::Relaxed) as c_ulong;
            let name =
                std::ffi::CString::new(crate::gamecpp::wstr::bytes(p(a) + gobj::OPT_MAP_TYPE)).unwrap_or_default();
            // SAFETY: a C string, our out value (EERMFindGenerator: the index set only when found)
            unsafe { ee_sim::rmap::object::ee_rmap_find_generator(name.as_ptr(), &mut index) };
            MAP_INDEX.store(index as usize, Ordering::Relaxed);
            index as c_long as isize
        }
        // the communications (their Rust objects)
        Op::CommIsServer => !net().server.is_null() as isize,
        Op::ServerStartThreads => {
            ee_net::net::ffi_server::ee_net_sv_start_threads(net().server);
            0
        }
        Op::ServerPublished => {
            (ee_net::net::ffi_server::ee_net_sv_get(
                net().server,
                ee_net::net::ffi_server::EeNetSvGet::GameWasPublished,
            ) != 0) as isize
        }
        Op::ServerAllowNewPlayersOff => {
            ee_net::net::ffi_server::ee_net_sv_allow_new_players(net().server, false);
            0
        }
        Op::ServerSetLoadingState => {
            net().sv_set(EeNetSvSet::GameState, 2);
            0
        }
        Op::ServerStopPing => {
            net().sv_set(EeNetSvSet::Ping, 0);
            0
        }
        Op::ServerResetXfer => {
            let server = net().server;
            // SAFETY: the live server's protocol 0 and its server socket
            unsafe {
                ee_net::net::ffi_protocol::ee_net_pr_reset(
                    ee_net::net::ffi_server::ee_net_sv_protocol(server).cast(),
                    ee_net::net::ffi_server::ee_net_sv_server(server),
                    true,
                    0,
                )
            };
            0
        }
        // SAFETY (the two): gCommunications is the live EEServer
        Op::ServerClearLoadResponses => {
            unsafe { (*server_fields(comm())).mNumLoadResponses = 0 };
            0
        }
        Op::ServerSetLoadState => {
            unsafe { (*server_fields(comm())).mLoadState = 1 };
            0
        }
        Op::ClientStartThreads | Op::ClientStartThreadsDynamic => {
            ee_net::net::ffi_client::ee_net_cl_start_threads(net().client);
            0
        }
        // the user interface thread: the quit post, the action queue
        Op::PostQuit => {
            let thread = crate::gamecpp::records::user_interface().mThread;
            // SAFETY: the UI object's live thread
            unsafe {
                ee_base::ts::ee_ts_thread_post(thread.cast(), 0x12, std::ptr::null_mut(), std::ptr::null_mut(), false)
            };
            0
        }
        Op::UiPostAction => {
            extern "C" {
                fn ee_screens_actions_post(action: *mut c_void);
            }
            // SAFETY: the caller's live action (screens actions_ffi.rs)
            unsafe { ee_screens_actions_post(a as *mut c_void) };
            0
        }
        // the lobby's surfaces and the game window
        Op::SecondarySurface => crate::gamecpp::rast::rast().secondary_surface() as isize,
        // SAFETY (the two): the caller's live GESurface
        Op::SurfaceWidth => (unsafe { ee_render::ge::cppobj::surface_logical_size(p(a), false) }) as c_long as isize,
        Op::SurfaceHeight => (unsafe { ee_render::ge::cppobj::surface_logical_size(p(a), true) }) as c_long as isize,
        Op::GameOsWindow => {
            let window = get!(gGameWindow) as usize;
            // SAFETY: gGameWindow is the live game window (a GEWindow: its only member is its Rust object)
            unsafe {
                let w = ee_render::ge::cppobj::plain::<ee_render::ge::smallobj::EeGeWin>(window);
                ee_render::ge::smallobj::ee_ge_win_os(w) as isize
            }
        }
        _ => return None,
    })
}

/// EELobbyGlueHost.cpp's cases on the game's Rust objects (`None`: the C++ host's): the UI manager's forms and music
/// (ee_ui direct.rs), the input devices and the platform's window, pointer and text input (ee_base), the game's mouse
/// record, the random map types, the preferences, the lobby's state and the glue's own entry points.
#[cfg(not(test))]
fn host(op: Op, a: isize, b: isize, c: isize) -> Option<isize> {
    if let Some(r) = game_host(op, a, b, &cpp_out) {
        return Some(r);
    }
    use crate::gamecpp::globals::{get, have, set};
    use crate::rts::mouse::MouseCpp;
    use ee_base::input::system as input;
    use ee_base::shim::ShimFfi;
    use ee_ui::direct;
    use ee_ui::managerobj::EeUiManagerCall as M;
    use ee_won_lobby::eeglue::EeWonEeGlueCall as GL;
    use ee_won_lobby::gluesplit::game as lobby_game;
    extern "C" {
        fn PlatTextInputStart(window: *mut c_void, x: i32, y: i32, width: i32, height: i32);
        fn PlatCursorShow(show: i32);
        fn PlatCursorSet(cursor: *mut c_void);
        fn PlatWindowGetClientSize(window: *mut c_void, width: *mut i32, height: *mut i32);
        fn PlatMouseWarp(window: *mut c_void, x: i32, y: i32);
        fn PlatMouseGetState(window: *mut c_void, x: *mut i32, y: *mut i32) -> u32;
    }
    let ui = || get!(gUIManager);
    let manager = |call: M, x: isize| {
        direct::manager_call(ui(), call, x, 0, 0);
        0
    };
    let game_form = || direct::form_by_id(ui(), 30) as isize;
    let mouse = || get!(gMouse) as usize;
    let map_name = |i: isize| {
        let p = ee_sim::rmap::object::ee_rmap_generator_text(i as c_ulong, true);
        // SAFETY: the generator's live NUL-ended name (NULL past the table)
        lobby_game::held_utf8(if p.is_null() { &[] } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_bytes() })
    };
    let w = |x: isize| x as *mut c_void;
    Some(match op {
        // the server list's columns, the lobby's resources and the glue's entry points
        Op::SetColumnHandlers => {
            ee_won_lobby::srvlistctl::ee_won_lobbyctl_ee_column(a as i32);
            0
        }
        Op::ResourceDestroy => {
            ee_won_lobby::eeresource::ee_won_eeresource_destroy();
            0
        }
        Op::LobbyClose => glue(GL::Close, 0),
        Op::ShowGameScreen => glue(GL::ShowGameScreen, 0),
        Op::Hide => glue(GL::Hide, 0),
        Op::JoinGame => glue(GL::JoinGame, 0),
        Op::SierraUpdate => glue(GL::RunSierraUpdate, 0),
        Op::Show => glue(GL::Show, 1),
        Op::GlueInit => glue(GL::Init, 0),
        Op::PostReturnFromGame => glue(GL::PostAction, return_from_game as *const () as isize),
        Op::PostStartHostedGame => glue(GL::PostAction, start_hosted_game as *const () as isize),
        // the random map types
        Op::NumMapTypes => ee_sim::rmap::object::ee_rmap_generator_count() as isize,
        Op::MapTypeTextHeld => map_name(a),
        Op::ComboAddMapType => {
            let t = map_name(b);
            let r = lobby_game::combo_add(a, t);
            lobby_game::release(t);
            r?;
            0
        }
        Op::GfxTextWidthHeld => lobby_game::text_width(a, b),
        // the lobby's run functions (lobbyrun.rs over WONLobbyPrv.cpp's host)
        Op::LobbyRun => ee_won_lobby::lobbyrun::game_run(ee_won_lobby::lobbyrun::EeWonRunCall::Run) as i32 as isize,
        Op::LobbySuspend => {
            ee_won_lobby::lobbyrun::game_run(ee_won_lobby::lobbyrun::EeWonRunCall::Suspend);
            0
        }
        Op::LobbyResume => {
            ee_won_lobby::lobbyrun::game_run(ee_won_lobby::lobbyrun::EeWonRunCall::Resume);
            0
        }
        Op::LobbyStart => {
            ee_won_lobby::lobbyrun::game_run(ee_won_lobby::lobbyrun::EeWonRunCall::Start);
            0
        }
        // the local addresses (LobbyGetNetAddresses' hosts: the glue reads only their handles) and the local host
        Op::LocalHost => ee_won_net::ipobj::ee_won_ipaddr_local_host() as isize,
        Op::AddressListFill => {
            unsafe extern "C" fn sink(list: *mut c_void, _: *const u8, _: usize, host: u32) {
                // SAFETY: the list below, for the call
                unsafe { (*(list as *mut Vec<isize>)).push(host as c_long as isize) };
            }
            let mut list = ADDRESSES.lock().unwrap_or_else(|e| e.into_inner());
            list.clear();
            // SAFETY: the sink and its list, for the call
            unsafe {
                ee_won_net::ffi_net::ee_won_ipaddr_local_addresses(
                    false,
                    sink,
                    &mut *list as *mut Vec<isize> as *mut c_void,
                )
            };
            0
        }
        Op::AddressVectorNew => {
            Box::into_raw(Box::new(ADDRESSES.lock().unwrap_or_else(|e| e.into_inner()).clone())) as isize
        }
        Op::AddressListClear => {
            ADDRESSES.lock().unwrap_or_else(|e| e.into_inner()).clear();
            0
        }
        // SAFETY (the three): a vector AddressVectorNew made, not yet freed
        Op::AddressesCount => unsafe { (*(a as *const Vec<isize>)).len() as isize },
        Op::AddressHandle => unsafe { (&*(a as *const Vec<isize>))[b as usize] },
        Op::AddressesFree => {
            drop(unsafe { Box::from_raw(a as *mut Vec<isize>) });
            0
        }
        // `sEELobbyColor = EEGetPlayerColor(a)` and its channels (EEColorTable's main colour: ee_data's table)
        Op::PlayerColorGet => {
            let mut rgb = PLAYER_COLOR.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: three floats
            unsafe { ee_data::tables::ee_data_player_color(a as c_ulong as usize, 0, rgb.as_mut_ptr()) };
            0
        }
        Op::PlayerColorRed | Op::PlayerColorGreen | Op::PlayerColorBlue => {
            let k = [Op::PlayerColorRed, Op::PlayerColorGreen, Op::PlayerColorBlue].iter().position(|&x| x == op);
            // SAFETY: the caller's float
            unsafe { *(a as *mut f32) = PLAYER_COLOR.lock().unwrap_or_else(|e| e.into_inner())[k.unwrap_or(0)] };
            0
        }
        // the lobby's state, the preferences, the options
        Op::SetOpenTrue | Op::SetOpenFalse => {
            LOBBY_OPEN.store(op == Op::SetOpenTrue, Ordering::Release);
            0
        }
        Op::SetShown => {
            LOBBY_SHOWN.store(a != 0, Ordering::Release);
            0
        }
        Op::IsLobbyOpen => LOBBY_OPEN.load(Ordering::Acquire) as isize,
        Op::IsShown => LOBBY_SHOWN.load(Ordering::Acquire) as isize,
        Op::SetNetworkAdapter => {
            crate::gamecpp::global_objects::pref().mNetworkAdapter = a as c_long;
            0
        }
        Op::IsMultiplayerGame => lobby().mIsMultiplayer as isize,
        // `sEELobbyStartTime = TMGetTime()`: the time had no reader
        Op::StartTimeSet => 0,
        Op::SeedRandom => {
            // SAFETY: the C library's generator (the start's rand() reads it)
            unsafe { libc::srand(ee_base::time::ee_time_get()) };
            0
        }
        // the UI manager (its Rust object: ee_ui direct.rs)
        Op::HasUiManager => have!(gUIManager) as isize,
        Op::GameForm => game_form(),
        Op::CurrentForm => direct::manager_call(ui(), M::CurrentForm, 0, 0, 0),
        Op::PopForm => manager(M::Pop, 0),
        Op::PushGameForm => manager(M::Push, game_form()),
        Op::RedrawAll => manager(M::RedrawAll, 0),
        Op::UiLockCopy => manager(M::LockForCopy, 0),
        Op::UiUnlockCopy => manager(M::LockForCopy, 1),
        Op::MusicVolumeRestore => music_volume(crate::gamecpp::global_objects::pref().mMusicVolume),
        Op::GameFormSetOpenEvent => {
            direct::form_call(game_form() as direct::Cpp, ee_ui::formobj::EeUiFormCall::SetEvent, 0, a);
            0
        }
        Op::FormHide => {
            let control = direct::control(w(a), b as c_ulong);
            direct::control_call(control, ee_ui::controlobj::EeUiControlCall::SetDisplayMode, 0, 0);
            0
        }
        // the communications and the user interface (their pointers)
        Op::CommExists => have!(gCommunications) as isize,
        Op::CommClear => {
            set!(gCommunications, core::ptr::null_mut());
            0
        }
        Op::HasUserInterface => have!(gUserInterface) as isize,
        // the input devices (ee_base input)
        Op::KeyboardExists => !input::system_keyboard().is_null() as isize,
        Op::KeyboardSuspend => {
            ee_base::input::ffi::ee_input_keyboard_suspend(input::system_keyboard());
            0
        }
        Op::KeyboardResume => {
            input::ee_input_keyboard_resume_now(input::system_keyboard());
            0
        }
        Op::MouseInputExists => !input::system_mouse().is_null() as isize,
        Op::MouseInputSuspend => {
            input::ee_input_mouse_suspend_window(input::system_mouse());
            0
        }
        Op::MouseInputResume => {
            input::ee_input_mouse_resume_window(input::system_mouse());
            0
        }
        // the game's mouse (its record)
        Op::MouseExists => have!(gMouse) as isize,
        Op::MousePosition => {
            // SAFETY: the live mouse's position into the caller's GE2DPoint
            unsafe { *(a as *mut ee_base::math::types::Ge2DPoint) = *ShimFfi.position(mouse()) };
            0
        }
        Op::MouseSetPosition => {
            let m = mouse();
            // SAFETY: the live mouse's position and bounds; `a` two floats (SetPosition's statements)
            unsafe {
                let at = ShimFfi.position(m);
                let xy = a as *const f32;
                (*at).x = *xy;
                (*at).y = *xy.add(1);
                ee_render::gfx::ffi::ee_gfx_mouse_clamp(at, ShimFfi.bounds(m));
            }
            0
        }
        // the platform's window, pointer and text input (each the caller's window and outputs, as the C++ passed them)
        Op::TextInputStart => {
            // SAFETY: as above
            unsafe { PlatTextInputStart(w(a), 0, 0, 0, 0) };
            0
        }
        Op::CursorShow => {
            // SAFETY: as above
            unsafe { PlatCursorShow(a as i32) };
            0
        }
        Op::CursorSetDefault => {
            // SAFETY: as above
            unsafe { PlatCursorSet(core::ptr::null_mut()) };
            0
        }
        Op::ClientSize => {
            let out = b as *mut i32;
            // SAFETY: as above
            unsafe { PlatWindowGetClientSize(w(a), out, out.add(1)) };
            0
        }
        Op::MouseWarp => {
            // SAFETY: as above
            unsafe { PlatMouseWarp(w(a), b as i32, c as i32) };
            0
        }
        Op::MouseGetState => {
            let out = b as *mut i32;
            // SAFETY: as above
            unsafe { PlatMouseGetState(w(a), out, out.add(1)) };
            0
        }
        _ => return None,
    })
}
#[cfg(test)]
fn host(_: Op, _: isize, _: isize, _: isize) -> Option<isize> {
    None
}

/// `gUIManager->SetMusicVolume(v)` (the UI manager's Rust object); 0.
#[cfg(not(test))]
fn music_volume(v: f32) -> isize {
    let ui = crate::gamecpp::globals::get!(gUIManager);
    ee_ui::direct::manager_call_f(
        ui,
        ee_ui::managerobj::EeUiManagerCall::SetMusicVolume,
        0,
        0,
        0,
        &mut [v, 0.0, 0.0, 0.0],
    );
    0
}

/// The lobby's sounds' host (EELobbySound.cpp's ops; EELobbyGlueHost.cpp's until R6 WON lobby and network round 45):
/// the UI manager's music volume and the sound manager's samples (both Rust objects).
#[cfg(not(test))]
unsafe extern "C" fn sound_host(_: *mut c_void, op: ee_won_lobby::eesound::EeWonEeSoundOp, a: isize) -> isize {
    use crate::gamecpp::globals::{get, have};
    use ee_audio::sound::managerobj as sm;
    use ee_won_lobby::eesound::EeWonEeSoundOp as S;
    let m = || get!(gSoundManager) as *const sm::EeSoundManager;
    // SAFETY (each): the game's live sound manager (the callers test HasSoundManager first, as the C++ did)
    match op {
        S::HasUiManager => have!(gUIManager) as isize,
        S::MusicVolumeOn => music_volume(crate::gamecpp::global_objects::pref().mMusicVolume),
        S::MusicVolumeOff => music_volume(0.0),
        S::HasSoundManager => have!(gSoundManager) as isize,
        S::Unload => {
            unsafe { sm::ee_sound_manager_unload(m(), a as u32) };
            0
        }
        S::Play => (unsafe { sm::ee_sound_manager_play(m(), a as u32, 1.0, 0.0, 1.0, false) }) as isize,
        S::Stop => {
            unsafe { sm::ee_sound_manager_stop(m(), a as u32, false) };
            0
        }
        S::Load => (unsafe { sm::ee_sound_manager_load(m(), a as *const std::ffi::c_char, 0, 1) }) as isize,
    }
}
#[cfg(test)]
unsafe extern "C" fn sound_host(_: *mut c_void, _: ee_won_lobby::eesound::EeWonEeSoundOp, _: isize) -> isize {
    0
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
