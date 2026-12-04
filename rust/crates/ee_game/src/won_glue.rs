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

/// The game's `ServerNew` callback (constructs `EEServer` via C++ `new` so `EEDeleteCommunications` can `delete` it).
#[cfg(not(test))]
static SERVER_NEW: AtomicUsize = AtomicUsize::new(0);

/// Rust-owned `EEGameOptionsPlayer` (`EeAppOptionsPlayerFields` followed by `UWideString`).
#[cfg(not(test))]
#[repr(C)]
struct LobbyPlayer {
    fields: EeAppOptionsPlayerFields,
    name: *mut ee_base::ustring::EeUWideString,
}

#[cfg(not(test))]
fn static_lobby_player(cell: &std::sync::OnceLock<usize>) -> isize {
    *cell.get_or_init(|| {
        let mut fields = EeAppOptionsPlayerFields::default();
        // SAFETY: initializing a fresh player record
        unsafe { crate::app::ffi::ee_app_options_player_default(&mut fields) };
        let name = ee_base::ustring::ee_uwstring_new();
        Box::into_raw(Box::new(LobbyPlayer { fields, name })) as usize
    }) as isize
}

#[cfg(not(test))]
fn lobby_player_record() -> isize {
    static PLAYER: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static_lobby_player(&PLAYER)
}

#[cfg(not(test))]
fn lobby_host_me() -> isize {
    static HOST_ME: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static_lobby_player(&HOST_ME)
}

/// Rust-owned `UWideString` (`EeUWideString*` wrapper) for `sEELocalAddress` / `NEProtocol::GetLocalAddress`.
#[cfg(not(test))]
fn static_wide_string(cell: &std::sync::OnceLock<usize>) -> usize {
    *cell.get_or_init(|| Box::into_raw(Box::new(ee_base::ustring::ee_uwstring_new())) as usize)
}

/// Rust-owned `EEAction` subclass with one pointer payload (`EEALobbyAction` or `EESimEditorAction`).
#[repr(C)]
struct RefCounterLayout {
    kind: usize,
    ref_count: c_ulong,
}

#[repr(C)]
struct ActionHeadLayout {
    counter: RefCounterLayout,
    is_undoable: bool,
    class: u8,
}

#[repr(C)]
struct RustSimpleAction {
    head: ActionHeadLayout,
    payload: usize,
}

unsafe extern "C" fn free_rust_simple_action(p: *mut c_void) {
    // SAFETY: allocated by `new_rust_simple_action` with `Box::into_raw`
    drop(unsafe { Box::from_raw(p.cast::<RustSimpleAction>()) });
}

/// Allocates a counted `EEAction` (`EeRefKind::Action`) with `class` (`kEEActionLobbyCall` = 1 or `kEEActionSimStep` = 2)
/// and one pointer-sized payload (`mFunc` or `mState`).
pub(crate) fn new_rust_simple_action(class: u8, payload: usize) -> usize {
    // SAFETY: registers our Box destructor for `EeRefKind::Action`
    let kind = unsafe {
        ee_base::util::refcount::ee_ref_kind(ee_base::util::refcount::EeRefKind::Action, free_rust_simple_action)
    };
    Box::into_raw(Box::new(RustSimpleAction {
        head: ActionHeadLayout { counter: RefCounterLayout { kind, ref_count: 1 }, is_undoable: false, class },
        payload,
    })) as usize
}

/// `WonPackShiftHost`: answers `EeWonImageHost::PackShift` in the game.
#[cfg(not(test))]
extern "C" fn pack_shift_host(op: ee_won_gui::imgobj::EeWonImageHost, _: isize, _: isize, _: isize, _: isize) -> isize {
    match op {
        ee_won_gui::imgobj::EeWonImageHost::PackShift if !ee_won_gui::gamewin::ee_won_wm_default().is_null() => {
            ee_render::ge::manager_ffi::ee_ge_texpack_logical_shift() as isize
        }
        _ => 0,
    }
}

/// `WonGuiRef`: `AddRef`/`Release` on a `RefCount*`.
#[cfg(not(test))]
unsafe extern "C" fn won_gui_ref(p: *mut c_void, hold: i32) {
    // SAFETY: live RefCount
    unsafe { ee_won_net::rc::hold(p, hold != 0) };
}

/// `ImgTextBrowse`: opens a URL from a `GUIStringData*`.
#[cfg(not(test))]
unsafe extern "C" fn img_text_browse(in_text: *mut c_void) -> isize {
    extern "C" {
        fn PlatOpenURL(url: *const std::ffi::c_char) -> core::ffi::c_int;
    }
    let mut url = ee_won_lobby::gluesplit::game::utf8_of(in_text as isize);
    url.push(0);
    // SAFETY: NUL-terminated UTF-8 URL
    (unsafe { PlatOpenURL(url.as_ptr().cast()) } != 0) as isize
}

/// `RefCountFree`: frees a Rust-made `RefCount` whose last reference went (was `ee/EEWonNet.h`).
#[cfg(not(test))]
unsafe extern "C" fn won_rc_free(object: *mut c_void) {
    // SAFETY: live Rust-made RefCount (rckind.rs)
    unsafe { ee_won_gui::guistrobj::ee_won_gstr_free(object.cast()) };
}

/// `WonHooks::Core()`: the game's WON network core table (was `ee/wonapi/WONRouting.h`).
#[cfg(not(test))]
const WON_CORE_HOOKS: ee_won_net::cppcore::EeWonCoreHooks = ee_won_net::cppcore::EeWonCoreHooks {
    ref_add: Some(ee_won_net::rc::ee_won_rc_add),
    ref_release: Some(ee_won_net::rc::ee_won_rc_release),
    completion_call: None,
    object_of: None,
    socketop_duplicate: Some(ee_won_net::virt::ee_won_virt_socketop_duplicate),
    new_op: Some(ee_won_net::netmade::ee_won_netmade_op),
    new_completion: Some(ee_won_net::opobj::ee_won_completion_new_rc),
    new_socket_op: Some(ee_won_net::netmade::ee_won_netmade_socketop),
    new_queue_socket: Some(ee_won_net::netmade::ee_won_netmade_queue_socket),
    new_udp_recv_op: Some(ee_won_net::netmade::ee_won_netmade_udp_recvop),
    udp_check: None,
    udp_response_check: core::ptr::null_mut(),
    socket_bind_local: Some(ee_won_net::netmade::ee_won_netmade_bind_local),
    bytes_of: Some(ee_won_net::buffer::ee_won_bytes_made_of),
    socketop_continue: Some(ee_won_net::virt::ee_won_virt_socketop_continue),
    socketop_start: Some(ee_won_net::virt::ee_won_virt_socketop_start),
    socket_thread_add: Some(ee_won_net::cppcore::ee_won_cpp_socket_thread_add),
    bytes_adopt: Some(ee_won_net::buffer::ee_won_bytes_made_adopt),
    transform: None,
    socket_duplicate: Some(ee_won_net::netmade::ee_won_netmade_duplicate),
    socket_hook: Some(ee_won_net::virt::ee_won_virt_socket_hook),
    new_route_op: Some(ee_won_net::netmade::ee_won_netmade_route_op),
    route_virtual: Some(ee_won_net::virt::ee_won_virt_route),
    new_http_conn: Some(ee_won_net::rustref::ee_won_rustref_new_conn),
};

/// Forwards a WON front-end host op to `won_front::front_host` (called by the tiny `EEWonFrontHost.inl` shim).
///
/// # Safety
/// `op` must be a valid `EeWonFrontOp` discriminant and `a`, `b`, `c` its arguments.
#[no_mangle]
pub unsafe extern "C" fn ee_app_won_front_host(op: u32, a: isize, b: isize, c: isize) -> isize {
    // SAFETY: caller passes a valid `EeWonFrontOp` discriminant from `EEWonFrontHost.inl`
    let op: ee_won_lobby::wonfront::EeWonFrontOp = unsafe { core::mem::transmute(op) };
    // SAFETY: forwarded from `EEWonFrontHost.inl`
    unsafe { crate::won_front::front_host(op, a, b, c) }
}

/// Ensures WON lobby glue & front host are registered once (pure Rust; replaces `EEWonFrontHost.inl` static init).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn init_won_glue() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        ee_app_won_glue_init(None);
    });
}

/// One-time static initialization for the WON lobby in the game (replaces `WONLobbyPrv.cpp`'s static initializers).
#[no_mangle]
pub extern "C" fn ee_app_won_glue_init(server_new: Option<unsafe extern "C" fn()>) {
    #[cfg(not(test))]
    {
        SERVER_NEW.store(server_new.map_or(0, |f| f as usize), Ordering::Release);
        ee_won_net::rc::ee_won_rc_set_free(Some(won_rc_free));
        // SAFETY: `&WON_CORE_HOOKS` is a `'static` table of Rust hooks
        unsafe { ee_won_net::netmade::ee_won_netmade_bind(&WON_CORE_HOOKS) };
        ee_won_lobby::wonfront::ee_won_front_set_host(Some(crate::won_front::front_host));
        ee_won_lobby::resource::init_rust_slots();
        ee_won_gui::gamewin::ee_won_wm_set_image_host(pack_shift_host);
        ee_won_gui::gfxrun::ee_won_graphics_register(None, ee_won_gui::records::EE_WON_SCHEME_COLORS_AT);
        ee_won_gui::compobj::ee_won_comp_host_register(Some(ee_won_gui::compobj::ee_won_comp_game_host));
        ee_won_gui::gamewin::ee_won_gui_ref_register(Some(won_gui_ref));
        let alloc_hosts =
            ee_won_lobby::lobbyalloc::EeWonLobbyAllocHosts { ctl: None, dialog: None, browse: Some(img_text_browse) };
        // SAFETY: valid struct pointer for the duration of the call
        unsafe { ee_won_lobby::lobbyalloc::ee_won_lobby_alloc_hosts(&alloc_hosts) };
        ee_won_lobby::lobbytext::ee_won_lobbytext_dialog_at(1, ee_won_gui::records::EE_WON_COMBO_PARTS_AT);
        ee_won_lobby::gluesplit::set_field_layer(field);
        ee_won_lobby::eesound::ee_won_eesound_register(Some(sound_host));
        ee_won_lobby::eegame::set_game_layer(eegame_layer);
        ee_won_lobby::eeglue::ee_won_eeglue_set_game_host(Some(glue_host));
    }
    #[cfg(test)]
    let _ = server_new;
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
        // `NewGUIStringData(StringToWString(std::string(gGameVersion), -1))` (no reference; R6 WON round 52)
        G::VersionTextNew => {
            Some(ee_won_lobby::gluesplit::game::new_utf8(&crate::gamecpp::server_direct::game_version()))
        }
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

/// The game's entry points into the lobby (EELobbyGlueHost.cpp's functions until R6 WON round 53; the renderer's and
/// the user interface's shims call them): the lobby lock, the lobby's frame for RenderLobby, the lobby's state and
/// the glue's calls.
#[cfg(not(test))]
pub mod entry {
    use super::*;
    use core::ffi::c_int;
    use ee_base::plat_sys::thread::imp as plat;
    use ee_won_gui::platwm::{self as wm, EeWonPlatWm};
    use ee_won_lobby::eeglue::EeWonEeGlueCall as GL;

    /// `gEELobbyCriticalSection` (the platform's recursive mutex, made at its first use).
    fn mutex() -> *mut plat::PlatMutex {
        static MUTEX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        // SAFETY: a new mutex, kept for the process
        *MUTEX.get_or_init(|| unsafe { plat::PlatMutexCreate() } as usize) as *mut plat::PlatMutex
    }
    /// `EELobbyLock()`: the lobby's lock (shared with the renderer).
    pub fn lobby_lock() {
        // SAFETY: the process's mutex
        unsafe { plat::PlatMutexLock(mutex()) };
    }
    /// `EELobbyUnlock()`.
    pub fn lobby_unlock() {
        // SAFETY: the process's mutex, entered by this thread
        unsafe { plat::PlatMutexUnlock(mutex()) };
    }
    /// `EELobbyIsShown()`.
    pub fn lobby_shown() -> bool {
        ee_app_won_lobby_state(1)
    }
    /// `EEIsLobbyOpen()`.
    pub fn lobby_open() -> bool {
        ee_app_won_lobby_state(0)
    }
    /// `EELobbyGetSurfaceSize`: the lobby's screens are laid out for 1024 x 768; its surface keeps that size and
    /// RenderLobby shows it letterboxed in the window.
    pub fn lobby_surface_size(width: ee_base::shim::ShimOut<c_int>, height: ee_base::shim::ShimOut<c_int>) {
        // SAFETY: the caller's outputs
        unsafe { (*width.0, *height.0) = (1024, 768) };
    }
    /// The lobby root window's platform manager (none before the root is made or after it is gone).
    fn root() -> Option<*const EeWonPlatWm> {
        let p = ROOT_PLAT.load(Ordering::Acquire);
        (p != 0).then_some(p as *const EeWonPlatWm)
    }
    /// `EELobbySetPresentation`: RenderLobby's pixel scale (the caller holds the lobby lock).
    pub fn lobby_set_presentation(scale: f32, left: f32, top: f32, width: f32, height: f32) {
        let Some(m) = root().filter(|_| lobby_shown()) else { return };
        // SAFETY: the live root's manager (the lock held)
        unsafe {
            wm::ee_won_plat_wm_present(m, left, top, width, height);
            wm::ee_won_plat_wm_set_scale(m, scale);
        }
    }
    /// `EELobbyLockFrame`: the lobby's composited frame (false while it is not shown or has none yet).
    #[allow(clippy::not_unsafe_ptr_arg_deref)] // the renderer's frame (graphics.rs's shim)
    pub fn lobby_lock_frame(f: *mut crate::rts::graphics::EeRtsLobbyFrame) -> bool {
        let Some(m) = root().filter(|_| lobby_shown()) else { return false };
        // SAFETY: the live root's manager (the lock held); the caller's frame
        unsafe {
            let f = &mut *f;
            ee_won_gui::platloop::ee_won_plat_wm_lock_frame_out(
                m,
                &mut f.pixels,
                &mut f.width,
                &mut f.height,
                &mut f.pitch,
                &mut f.logical_width,
                &mut f.logical_height,
                &mut f.serial,
            )
        }
    }
    /// `EELobbyUnlockFrame`.
    pub fn lobby_unlock_frame() {
        if let Some(m) = root() {
            // SAFETY: the live root's manager
            unsafe { wm::ee_won_plat_wm(m, wm::EeWonPlatWmCall::UnlockFrame, 0, 0) };
        }
    }
    /// `EESetQuitFlag()`.
    pub fn set_quit_flag() {
        glue(GL::SetQuitFlag, 0);
    }
    /// `EELobbyShutdown()`.
    pub fn lobby_shutdown() {
        glue(GL::Shutdown, 0);
    }
    /// `EELobbyOpen` (the action the lobby posts).
    extern "C" fn open() {
        glue(GL::Open, 0);
    }
    /// `EEStartExternalLobby()`: asks the user interface thread to open the external lobby.
    pub fn start_external_lobby() {
        glue(GL::PostAction, open as *const () as isize);
    }
}

/// The lobby root window's platform manager (`gEELobbyRootWindow->mRust`, which the C++ `RootNew` answers;
/// cleared before `RootClear` lets the root go).
#[cfg(not(test))]
static ROOT_PLAT: AtomicUsize = AtomicUsize::new(0);
/// `gEELobbyRootWindow`: the lobby's root window manager (a Rust-made WindowManager, one reference held).
#[cfg(not(test))]
static ROOT: AtomicUsize = AtomicUsize::new(0);

/// cbindgen:ignore
#[cfg(not(test))]
mod ui_sys {
    // ee_game screens (ui_thread_ffi.rs): the game window's event
    extern "C" {
        pub fn ee_screens_ui_event(
            kind: u32,
            virtual_key: u32,
            text: *const std::ffi::c_char,
            cursor: i32,
            length: i32,
        );
    }
}

/// `EELobbyForwardEvent`: the game window's events the lobby passes on while it owns the event loop (the game
/// window's own; WONLobbyPrv.cpp's until R6 WON round 54).
#[cfg(not(test))]
unsafe extern "C" fn forward_event(event: *const c_void) {
    // SAFETY: the loop's live PlatInputEvent
    let e = unsafe { &*(event as *const ee_base::plat_ui::event::PlatInputEvent) };
    // SAFETY: the union's key and text parts, read whatever the event (as the C++ read them)
    let (key, text) = unsafe { (e.data.key.virtual_key, &e.data.text) };
    // SAFETY: the text's bytes, cursor and length
    unsafe {
        ui_sys::ee_screens_ui_event(
            e.event_type,
            key,
            text.text.as_ptr() as *const std::ffi::c_char,
            text.cursor,
            text.length,
        )
    };
}

/// `gEELobbyWindowManager`: the lobby's WONAPI core (`WONAPICoreEx`'s Rust object; no C++ object since R6 WON
/// round 53).
#[cfg(not(test))]
static CORE: AtomicUsize = AtomicUsize::new(0);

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

/// `EELobbySendConnectStatus` (the user event the lobby posts): the glue's SendConnectStatus.
#[cfg(not(test))]
unsafe extern "C" fn send_connect_status(connected: i32) {
    glue(ee_won_lobby::eeglue::EeWonEeGlueCall::SendConnectStatus, connected as isize);
}

/// cbindgen:ignore
#[cfg(not(test))]
mod crt {
    extern "C" {
        pub fn rand() -> core::ffi::c_int;
    }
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
fn game_host(op: Op, a: isize, b: isize, _out: Out) -> Option<isize> {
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
        Op::PlayerNew => clear_player(lobby_player_record() as usize),
        Op::HostMeNew => clear_player(lobby_host_me() as usize),
        Op::PlayerCommit => copy_player(gobj::opt_slot(lobby_options_ptr(), a as u32), lobby_player_record() as usize),
        Op::PlayerCopyTo => copy_player(p(a), lobby_player_record() as usize),
        Op::PlayerRecord => lobby_player_record(),
        Op::HostMe => lobby_host_me(),
        Op::ServerNew => {
            let f = SERVER_NEW.load(Ordering::Acquire);
            if f != 0 {
                // SAFETY: callback registered by `ee_app_won_glue_init`
                unsafe { std::mem::transmute::<usize, unsafe extern "C" fn()>(f)() };
            } else {
                #[cfg(not(test))]
                // SAFETY: pure-Rust replacement for `EEWonFrontHost.inl`'s `WonLobbyServerNew`
                unsafe {
                    let adapter = crate::gamecpp::global_objects::pref().mNetworkAdapter as c_ulong;
                    *core::ptr::addr_of_mut!(crate::gamecpp::globals::gCommunications) =
                        crate::gamecpp::session_objs::server_new(c"TestGame".as_ptr(), adapter, 0, 0, false, false);
                }
            }
            0
        }
        Op::ProtocolLocalAddress => {
            static PROTO_ADDR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            unsafe extern "C" fn set_wide(ctx: *mut c_void, bytes: *const u8, len: usize) {
                // SAFETY: valid slice from `ee_net_pr_local_address`
                let s = unsafe { std::slice::from_raw_parts(bytes, len) };
                crate::gamecpp::wstr::assign(ctx as usize, s);
            }
            let addr = static_wide_string(&PROTO_ADDR);
            // SAFETY: live `NEProtocol*` and our static `UWideString`
            unsafe {
                ee_net::net::ffi_protocol::ee_net_pr_local_address(
                    a as *const ee_net::net::ffi_protocol::EeNetProtocol,
                    b as u32,
                    set_wide,
                    addr as *mut c_void,
                );
            }
            addr as isize
        }
        Op::GameAddressSet | Op::GameAddressRef => {
            static LOCAL_ADDR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let addr = static_wide_string(&LOCAL_ADDR);
            if op == Op::GameAddressSet {
                let host = ee_won_lobby::gluesplit::game::game_address_host(a);
                crate::gamecpp::wstr::assign(addr, &host);
                0
            } else {
                addr as isize
            }
        }
        Op::ActionNew => new_rust_simple_action(1, a as usize) as isize,
        Op::ActionDereference => {
            crate::screens::obj_direct::ref_release(a as usize);
            0
        }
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

/// `ShellExecuteA(GetDesktopWindow(), "open", path, NULL, directory, SW_SHOWNORMAL) > 32` (Sierra Update is a Windows
/// program: elsewhere it never opens, so it never launches).
#[cfg(all(not(test), windows))]
fn shell_open(path: &[u8], directory: &[u8]) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteA;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetDesktopWindow, SW_SHOWNORMAL};
    let z = |b: &[u8]| b.iter().copied().chain([0]).collect::<Vec<u8>>();
    let (path, directory) = (z(path), z(directory));
    // SAFETY: NUL-ended texts for the call
    let r = unsafe {
        ShellExecuteA(
            GetDesktopWindow(),
            c"open".as_ptr().cast(),
            path.as_ptr(),
            std::ptr::null(),
            directory.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    r as isize > 32
}

/// EELobbyJoinGame's locals (`sEELobbyJoinAddress`, `sEELobbyJoinService`, `sEELobbyJoinGameName`,
/// `sEELobbyJoinName`: EELobbyGlueHost.cpp's statics until R6 WON round 52), the game's UTF-8 texts.
#[cfg(not(test))]
struct Join {
    address: Vec<u8>,
    service: Vec<u8>,
    game_name: Vec<u8>,
    name: Vec<u8>,
}
#[cfg(not(test))]
static JOIN: std::sync::Mutex<Join> =
    std::sync::Mutex::new(Join { address: Vec::new(), service: Vec::new(), game_name: Vec::new(), name: Vec::new() });

/// `sEELobbyJoinRequest`: the joiner's connection request (the client and the communications own it once sent).
#[cfg(not(test))]
static JOIN_REQUEST: AtomicUsize = AtomicUsize::new(0);

/// `new NEMRecord(kNetMessageClientConnectionRequest, {behind_firewall, gBinaryChecksum}, {gGameVersion, name})`.
#[cfg(not(test))]
fn connection_request(behind_firewall: bool, name: &[u8]) -> usize {
    use crate::gamecpp::{server_direct as sd, wstr};
    let checksum: u32 = crate::gamecpp::globals::get!(gBinaryChecksum);
    let values = [behind_firewall as u32, checksum];
    let id = ee_net::msgid::NEMessageID::kNetMessageClientConnectionRequest as u8;
    let m = crate::lle::nemsg::make_fixed(id, values.as_ptr(), values.len());
    // (the members: the firewall flag, the version, the player's name, the checksum)
    wstr::assign(sd::record_string(m, 1), &sd::game_version());
    wstr::assign(sd::record_string(m, 2), name);
    m
}

/// EELobbySavedGame (EELobbyGlueHost.cpp's struct until R6 WON round 52): a saved game's header (`EEPSaveGameHeader`)
/// and file (`FSFileSpec`), the game's objects.
#[cfg(not(test))]
struct SavedGame {
    header: usize,
    spec: usize,
}

/// A saved game SaveAlloc made.
#[cfg(not(test))]
fn save<'a>(s: isize) -> &'a SavedGame {
    // SAFETY: the glue's live saved game
    unsafe { &*(s as *const SavedGame) }
}

/// `sEELobbySaveLength` (the file's length GetLength wrote).
#[cfg(not(test))]
static SAVE_LENGTH: AtomicUsize = AtomicUsize::new(0);

/// `offsetof(EEPSaveGameHeader, mGameOptions)`: the options follow the header's record, at their pointer alignment
/// (EELobbyGlueHost.cpp asserts it).
#[cfg(not(test))]
const SAVE_HEADER_OPTIONS_AT: usize =
    std::mem::size_of::<crate::gamecpp::persist_parts::EeGameSaveHeaderFields>().next_multiple_of(8);

/// `gEELobbyPlatformWindow` (EELobbyGlueHost.cpp's `SmartPtr<Window>` until R6 WON round 52): the lobby's window,
/// one reference held.
#[cfg(not(test))]
static LOBBY_WINDOW: AtomicUsize = AtomicUsize::new(0);

/// The lobby window's statements on its Rust parts (gamewin.rs): its platform window's forwarded keys and
/// `Create(WONRectangle(0, 0, 100, 100))`, its style, `Show(a)`, `InvalidateRoot()`, and its root's
/// `Fn2F6140(a, 3, root, 0, 0, 0, 0, 0)` and `AddChild(a)` (the lobby screen).
#[cfg(not(test))]
fn lobby_window(op: Op, a: isize) -> isize {
    use ee_won_gui::platwin::{ee_won_plat_win, EeWonPlatWinCall as P};
    use ee_won_gui::winobj::{ee_won_win_call, EeWonWinCall as W, EeWonWinField};
    let Some(w) = ee_won_gui::gamewin::parts(LOBBY_WINDOW.load(Ordering::Acquire) as isize) else { return 0 };
    let plat = |c: P, x: isize| {
        // SAFETY: the window's live platform window (none once freed)
        (!w.plat.is_null()).then(|| unsafe { ee_won_plat_win(w.plat, c, x, 0, 0, 0) });
    };
    // SAFETY: the window's live Rust window
    let win = |c: W, x: isize, y: isize| unsafe { ee_won_win_call(w.win, c, x, y) };
    match op {
        Op::WindowForwardKeys => plat(P::SetForwardKeys, 1),
        Op::WindowCreate => plat(P::Create, [0i32, 0, 100, 100].as_ptr() as isize),
        Op::WindowSetStyle => {
            win(W::SetField, EeWonWinField::Style as isize, a);
        }
        Op::WindowShow => {
            win(W::Show, (a != 0) as isize, 0);
        }
        Op::WindowInvalidateRoot => {
            win(W::InvalidateRoot, 0, 0);
        }
        Op::RootLayoutScreen => ee_won_gui::layoutobj::add_same_size(w.root, a),
        _ => {
            let ct = ee_won_gui::compmem::get(w.root).ct as *const ee_won_gui::ctobj::EeWonContainer;
            // SAFETY: the root's live Rust container
            unsafe { ee_won_gui::ctobj::ee_won_ct_call(ct, ee_won_gui::ctobj::EeWonCtCall::AddChild, a, 0, 0) };
        }
    }
    0
}

/// EELobbyGlueHost.cpp's cases on the game's files, strings, messages, players and communications (R6 WON round 52):
/// EELobbyRunSierraUpdate's file and message (the file an `FSFileSpec` of the game's, the message the UTF-8 text a
/// Box holds), a WONFile's name and size, the player and map type names, the network object's delete and the client.
#[cfg(not(test))]
fn lobby_host(op: Op, a: isize, b: isize) -> Option<isize> {
    use crate::gamecpp::global_objects as gobj;
    use crate::gamecpp::server_direct as files;
    use crate::screens::game_cpp::{Cpp, EeScreensShimText as Text, Ffi};
    use ee_base::fs::spec::EeFsSpec;
    use ee_won_lobby::gluesplit::game as lobby_game;
    let spec = |f: isize| f as usize as *mut EeFsSpec;
    let message = |m: isize| m as *mut Vec<u8>;
    Some(match op {
        // EELobbyRunSierraUpdate's file and message
        Op::SierraFileNew => crate::gamecpp::hp(crate::gamecpp::O::FileSpecNew, 0, &[]) as isize,
        Op::SierraFileFree => {
            files::file_free(a as usize);
            0
        }
        Op::SierraSetVolume => {
            files::file_set_volume_startup(a as usize);
            0
        }
        Op::SierraSetDirectory => {
            use ee_base::ustring::{ee_ustring_append_text, ee_ustring_assign, ee_ustring_startup_path};
            // SAFETY: a live spec; the startup directory Rust's; a C string
            unsafe {
                let dir = (*spec(a)).directory.us();
                ee_ustring_assign(dir, (*ee_ustring_startup_path(true)).usc());
                ee_ustring_append_text(dir, c"Sierra Update\\".as_ptr());
            }
            0
        }
        Op::SierraSetFile => {
            files::file_set_file(a as usize, b"SierraUp.exe");
            0
        }
        #[cfg(windows)]
        Op::SierraOpen => files::file_open(a as usize, 1) as isize,
        #[cfg(windows)]
        Op::SierraClose => {
            files::file_close(a as usize);
            0
        }
        #[cfg(windows)]
        Op::SierraLaunch => {
            // SAFETY: a live spec
            let s = unsafe { &*spec(a) };
            let directory = [s.volume.bytes(), s.directory.bytes()].concat();
            shell_open(&[directory.as_slice(), s.file.bytes()].concat(), &directory) as isize
        }
        #[cfg(not(windows))]
        Op::SierraOpen | Op::SierraClose | Op::SierraLaunch => 0,
        Op::MessageNew => Box::into_raw(Box::new(Vec::<u8>::new())) as isize,
        Op::SierraFailMessage => {
            let id = 32817; // IDS_UNABLE_TO_LAUNCH_UPDATE_UTILITY
                            // SAFETY: a message MessageNew made
            unsafe { *message(a) = crate::screens::game_calls::string(id) };
            0
        }
        Op::MessageShow => {
            // SAFETY: a message MessageNew made
            Ffi.display_message(Text::of(unsafe { &*message(a) }), true);
            0
        }
        Op::MessageFree => {
            // SAFETY: a message MessageNew made, not used again
            drop(unsafe { Box::from_raw(message(a)) });
            0
        }
        // a saved game file's name and size (`WONFile(a)`)
        Op::FileName | Op::FileSize => {
            // SAFETY: the glue's NUL-ended path
            let path = unsafe { std::ffi::CStr::from_ptr(a as *const std::ffi::c_char) }.to_bytes();
            let mut f = ee_won_net::wonfile::EeWonFile::new(path);
            if op == Op::FileSize {
                f.size() as isize
            } else {
                lobby_game::held_utf8(f.file_name())
            }
        }
        // the names: a saved game's player (`EELobbyToGUIString`), the lobby's map type and the player being made
        // (`EELobbyToWideString`), the game's player name from the staging client
        Op::OptionsPlayerName => {
            lobby_game::held_utf8(&crate::gamecpp::wstr::bytes(gobj::opt_slot_name(a as usize, b as u32)))
        }
        Op::OptionMapTypeName => {
            let to = crate::gamecpp::records::lobby_options_ptr() + gobj::OPT_MAP_TYPE;
            crate::gamecpp::wstr::assign(to, &lobby_game::utf8_of(a));
            0
        }
        Op::PlayerSetName => {
            let p = lobby_player_record() as usize;
            crate::gamecpp::wstr::assign(p + gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0), &lobby_game::utf8_of(a));
            0
        }
        Op::SetPlayerNameFromClient => {
            let to = gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_PLAYER_NAME;
            crate::gamecpp::wstr::assign(to, &lobby_game::my_client_name());
            0
        }
        // a saved game's header and file (EELobbyGetSavedGameInfo's and EELobbyLoadSavedGame's locals)
        Op::SaveAlloc => {
            let header = crate::gamecpp::persist_parts::ee_gamecpp_hdr_new() as usize;
            let spec = crate::gamecpp::hp(crate::gamecpp::O::FileSpecNew, 0, &[]);
            Box::into_raw(Box::new(SavedGame { header, spec })) as isize
        }
        Op::SaveFree => {
            // SAFETY: a saved game SaveAlloc made, not used again
            let s = unsafe { Box::from_raw(a as *mut SavedGame) };
            files::file_free(s.spec);
            // SAFETY: the header ee_gamecpp_hdr_new made, not used after
            unsafe { crate::gamecpp::persist_parts::ee_gamecpp_hdr_delete(s.header as *mut core::ffi::c_void) };
            0
        }
        Op::SaveSetFile => {
            // SAFETY: the glue's NUL-ended path
            let path = unsafe { std::ffi::CStr::from_ptr(b as *const std::ffi::c_char) }.to_bytes();
            files::file_set_file(save(a).spec, path);
            0
        }
        Op::SaveOpen => files::file_open(save(a).spec, 1) as isize,
        Op::SaveClose => {
            files::file_close(save(a).spec);
            0
        }
        Op::SaveLengthClear => {
            SAVE_LENGTH.store(0, Ordering::Relaxed);
            0
        }
        Op::SaveGetLength => {
            let mut length: c_ulong = 0;
            // SAFETY: the saved game's live spec
            unsafe { ee_base::fs::cppfile::ee_fs_file_get_length(spec(save(a).spec as isize), &mut length) };
            SAVE_LENGTH.store(length as usize, Ordering::Relaxed);
            0
        }
        Op::SaveLengthValue => SAVE_LENGTH.load(Ordering::Relaxed) as c_ulong as isize,
        Op::SaveSetMajor | Op::SaveSetMinor => {
            let h = crate::gamecpp::persist_parts::hdr(save(a).header);
            // SAFETY: the saved game's live header
            unsafe {
                if op == Op::SaveSetMajor {
                    (*h).mMajorVersion = gobj::kSaveGameMajorVersion;
                } else {
                    (*h).mMinorVersion = gobj::kSaveGameMinorVersion;
                }
            }
            0
        }
        Op::SaveLoadFile => {
            let s = save(a);
            let r = crate::gamecpp::persist_parts::ee_gamecpp_hdr_load_from_file(s.header as _, s.spec as _);
            (r == 0) as isize
        }
        // SAFETY: the saved game's live header
        Op::SaveChecksum => (unsafe { (*crate::gamecpp::persist_parts::hdr(save(a).header)).mChecksum }) as isize,
        // the original copied the header's options into the saved game's own; the glue reads them before the free
        Op::SaveOptions => (save(a).header + SAVE_HEADER_OPTIONS_AT) as isize,
        // the lobby's window (its statements in ee_won_lobby eewindow.rs)
        Op::WindowNew | Op::WindowClear => {
            let new =
                if op == Op::WindowNew { ee_won_gui::gamewin::ee_won_win_made_new() } else { std::ptr::null_mut() };
            // SAFETY: the new window (or none) and the old one's reference
            unsafe { ee_won_net::rc::add(new) };
            let old = LOBBY_WINDOW.swap(new as usize, Ordering::AcqRel);
            // SAFETY: the reference LOBBY_WINDOW held
            unsafe { ee_won_net::rc::release(old as *mut c_void) };
            0
        }
        Op::WindowExists => (LOBBY_WINDOW.load(Ordering::Acquire) != 0) as isize,
        Op::WindowForwardKeys
        | Op::WindowSetStyle
        | Op::WindowCreate
        | Op::WindowShow
        | Op::WindowInvalidateRoot
        | Op::RootLayoutScreen
        | Op::RootAddScreen => lobby_window(op, a),
        // the host's and the joiner's connection requests (EELobbyHostGame's, EELobbyJoinGame's)
        Op::HostRequest => {
            let me = gobj::opt_player_name(lobby_host_me() as usize);
            let m = connection_request(a != 0, &crate::gamecpp::wstr::bytes(me));
            crate::gamecpp::net::global().local_input(m as *mut c_void, 0xff);
            0
        }
        Op::JoinSetService | Op::JoinSetGameName | Op::JoinSetAddress | Op::JoinSetName => {
            let mut j = JOIN.lock().unwrap_or_else(|e| e.into_inner());
            match op {
                Op::JoinSetService => j.service = b"EEService".to_vec(),
                Op::JoinSetGameName => j.game_name.clear(),
                Op::JoinSetAddress => j.address = lobby_game::my_game_host(),
                _ => j.name = lobby_game::my_client_name(),
            }
            0
        }
        Op::JoinConnect => {
            let j = JOIN.lock().unwrap_or_else(|e| e.into_inner());
            let z = |b: &[u8]| b.iter().copied().chain([0]).collect::<Vec<u8>>();
            let (address, service, game) = (z(&j.address), z(&j.service), z(&j.game_name));
            let client = crate::gamecpp::net::global().client;
            // SAFETY: the game's live client; three NUL-ended texts
            let r = unsafe {
                ee_net::net::ffi_client::ee_net_cl_connect_text(
                    client,
                    address.as_ptr().cast(),
                    service.as_ptr().cast(),
                    game.as_ptr().cast(),
                )
            };
            (r == 0) as isize
        }
        Op::JoinRequestNew => {
            let name = JOIN.lock().unwrap_or_else(|e| e.into_inner()).name.clone();
            JOIN_REQUEST.store(connection_request(a != 0, &name), Ordering::Release);
            0
        }
        Op::JoinSendStart => {
            let m = JOIN_REQUEST.load(Ordering::Acquire) as *mut c_void;
            ee_net::net::ffi_client::ee_net_cl_send_start_connect_message(crate::gamecpp::net::global().client, m);
            0
        }
        Op::JoinProcessRequest => {
            let m = JOIN_REQUEST.load(Ordering::Acquire) as *mut c_void;
            crate::gamecpp::net::global().local_input(m, 0xff);
            0
        }
        // the network objects
        Op::CommDelete => {
            Ffi.delete_communications();
            0
        }
        Op::ClientNew => {
            Ffi.new_client();
            0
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
    if let Some(r) = lobby_host(op, a, b) {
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
        // the game form's open event once a game is done (wonfront.rs's event, EELobbyGameDoneEvent's call)
        Op::GameDoneEventNew => ee_won_lobby::wonfront::lobby_game_done_event(),
        Op::EventDereference => {
            ee_won_lobby::wonfront::event_deref(a);
            0
        }
        // the lobby's boxes
        Op::BoxReadError | Op::BoxNotInGame | Op::BoxDissolved => {
            use ee_won_lobby::resource::EeWonLobbyRes as R;
            let named = |n: &std::ffi::CStr| lobby_game::ee_string(n);
            if op == Op::BoxDissolved {
                let r = |row| lobby_game::lobby_string(row);
                lobby_game::message_box(
                    r(R::RoutingLogic_GameDissolvedTitle_String),
                    r(R::RoutingLogic_GameDissolvedDetails_String),
                );
            } else if op == Op::BoxReadError {
                lobby_game::message_box(
                    named(c"gEELobbyInterface_LoadGameError"),
                    named(c"gEELobbyInterface_ErrorReadingFile"),
                );
            } else {
                let text = lobby_game::format_held(named(c"gEELobbyInterface_PlayerNotInGame"), a);
                lobby_game::message_box(named(c"gEELobbyInterface_LoadGameError"), &text as *const isize as isize);
                lobby_game::release(text);
            }
            0
        }
        // the lobby's WONAPI core (apicore.rs; the C++ hands its table)
        Op::CoreNew => {
            let table = ee_won_net::cppcore::core()
                .map_or(std::ptr::null(), |c| c as *const ee_won_net::cppcore::EeWonCoreHooks);
            // SAFETY: the library's static table and the socket thread's
            let core = unsafe {
                ee_won_net::apicore::ee_won_api_new(
                    std::ptr::null_mut(),
                    table,
                    ee_won_net::sockthread::ee_won_api_socket_hooks(),
                )
            };
            CORE.store(core as usize, Ordering::Release);
            0
        }
        Op::CoreSetPumpThread | Op::CoreStartup | Op::CoreShutdown | Op::CoreDelete => {
            use ee_won_net::apicore as api;
            let core = CORE.load(Ordering::Acquire) as *mut api::EeWonApiCore;
            // SAFETY: the core CoreNew made (freed once, by CoreDelete)
            unsafe {
                match op {
                    Op::CoreSetPumpThread => api::ee_won_api_set(core, 0, true),
                    Op::CoreStartup => api::ee_won_api_startup(core),
                    Op::CoreShutdown => api::ee_won_api_shutdown(core),
                    _ => api::ee_won_api_free(core),
                }
            }
            0
        }
        Op::CoreClear => {
            CORE.store(0, Ordering::Release);
            0
        }
        // the lobby lock and the root window's manager (the C++ makes and frees the root)
        Op::LobbyLock => {
            entry::lobby_lock();
            0
        }
        Op::LobbyUnlock => {
            entry::lobby_unlock();
            0
        }
        // `a->PostEvent(NewUserEvent(EELobbySendConnectStatus, b), true)` (the one manager's; EELobbyGlueHost.cpp's
        // until R6 WON round 54)
        Op::PostSendConnectStatus => {
            ee_won_gui::gamewin::post_event(
                ee_won_gui::wmobj::ee_won_wm_user_event(Some(send_connect_status), b as i32) as isize,
            );
            0
        }
        // `ProcessGuaranteedLocalUserInput(new EEMRecord(kMessageStartLoading, {(unsigned char)a, rand()}), 0xff)`
        Op::StartLoading => {
            // SAFETY: the CRT's generator, as the C++ called it
            let values = [i64::from(a as u8), i64::from(unsafe { crt::rand() })]
                .map(crate::gamecpp::mrecord::EeGamecppMrValue::integer);
            let id = ee_sim::message_ids::EEMessageID::kMessageStartLoading as u8;
            crate::screens::es_direct::guaranteed_local(crate::gamecpp::mrecord::new_record(id, &values) as *mut c_void);
            0
        }
        // the lobby's root window manager (`gEELobbyRootWindow`, a Rust-made WindowManager held here; its ops
        // EELobbyGlueHost.cpp's until R6 WON round 54)
        Op::RootNew => {
            let m = ee_won_gui::gamewin::new_manager();
            // SAFETY: the new manager, held until RootClear
            unsafe { ee_won_net::rc::add(m as *mut c_void) };
            ROOT.store(m as usize, Ordering::Release);
            ROOT_PLAT.store(ee_won_gui::gamewin::made::plat(m) as usize, Ordering::Release);
            0
        }
        Op::RootClear => {
            ROOT_PLAT.store(0, Ordering::Release);
            let m = ROOT.swap(0, Ordering::AcqRel);
            if m != 0 {
                // SAFETY: RootNew's reference
                unsafe { ee_won_net::rc::release(m as *mut c_void) };
            }
            0
        }
        Op::RootNoPopupWindows | Op::RootAddJpg | Op::RootAddPng | Op::RootSetEventForward | Op::RootCloseAll => {
            use ee_won_gui::gamewin::made;
            let m = ROOT.load(Ordering::Acquire) as isize;
            match op {
                Op::RootNoPopupWindows => made::set_popups_in_own_window(m, false),
                Op::RootAddJpg | Op::RootAddPng => made::add_decoder(m, op == Op::RootAddJpg),
                Op::RootSetEventForward => made::set_event_forward(m, Some(forward_event)),
                _ => made::close_all(m),
            }
            0
        }
        // `GetLobbyWindow()`: the default window manager
        Op::LobbyWindow => ee_won_gui::gamewin::ee_won_wm_default() as isize,
        Op::RootSetSurfaceSize => {
            let m = ROOT_PLAT.load(Ordering::Acquire) as *const ee_won_gui::platwm::EeWonPlatWm;
            // SAFETY: the live root's manager (made before this op)
            unsafe {
                ee_won_gui::platwm::ee_won_plat_wm(m, ee_won_gui::platwm::EeWonPlatWmCall::SetSurfaceSize, 1024, 768)
            };
            0
        }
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

    #[test]
    fn rust_simple_action_matches_action_head_layout() {
        use crate::screens::actions::ActionHead;
        assert_eq!(std::mem::size_of::<ActionHeadLayout>(), std::mem::size_of::<ActionHead>());
        assert_eq!(std::mem::offset_of!(ActionHeadLayout, is_undoable), std::mem::offset_of!(ActionHead, mIsUndoable));
        assert_eq!(std::mem::offset_of!(ActionHeadLayout, class), std::mem::offset_of!(ActionHead, mClass));
        assert_eq!(std::mem::offset_of!(RustSimpleAction, payload), std::mem::size_of::<ActionHead>());
    }
}
