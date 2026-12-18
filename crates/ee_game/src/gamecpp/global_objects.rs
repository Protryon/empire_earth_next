//! Storage for the game's process-lifetime objects. The legacy names and member offsets
//! in REFS are checked against the recorded Windows layout in tests. Live code reads
//! settings fields directly instead of keeping a second set of pointers to them.
#![allow(non_upper_case_globals, non_snake_case)]

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::mem::offset_of;

use ee_base::ustring::{UString, UWideString};

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::app::settings::EeAppSettingsFields;

/// A storage holds this many times its `EE_GAME_SIZE_*` bytes (ee/EEGlobalStorage.h's static_assert reads it).
pub const EE_GAME_STORAGE_FACTOR: usize = 2;

// The objects' sizes on Windows (`sizeof`: build/clang/layout.json; UString 8, UWideString 8, std::vector 24);
// each storage is EE_GAME_STORAGE_FACTOR times its size.
pub const EE_GAME_SIZE_gU530BC8: usize = 8;
pub const EE_GAME_SIZE_gSavedGameExtension: usize = 8;
pub const EE_GAME_SIZE_gScenarioExtension: usize = 8;
pub const EE_GAME_SIZE_gU530B88: usize = 8;
pub const EE_GAME_SIZE_gCampaignExtension: usize = 8;
pub const EE_GAME_SIZE_gGamePreferences: usize = 2096;
pub const EE_GAME_SIZE_gWorld: usize = 3712;
pub const EE_GAME_SIZE_gTechTree: usize = 88;
pub const EE_GAME_SIZE_gPathManager: usize = 16;
pub const EE_GAME_SIZE_gGameState: usize = 1680;
pub const EE_GAME_SIZE_gCampaignAOCRoman: usize = 8;
pub const EE_GAME_SIZE_gCampaignAOCPacific: usize = 8;
pub const EE_GAME_SIZE_gCampaignAOCAsian: usize = 8;
pub const EE_GAME_SIZE_gCampaignEEDemo: usize = 8;
pub const EE_GAME_SIZE_gCampaignEELearning: usize = 8;
pub const EE_GAME_SIZE_gU52A280: usize = 8;

/// An object's storage: zeroed bytes, aligned to 16 (a compiler assumes that alignment for a global object of 16
/// bytes or more: clang's movaps on the session's members).
#[repr(C, align(16))]
pub struct Storage<const N: usize>(UnsafeCell<[u8; N]>);

// SAFETY: game global object storage accessed under the game's thread/lock protocol.
unsafe impl<const N: usize> Sync for Storage<N> {}

impl<const N: usize> Storage<N> {
    pub const fn zeroed() -> Self {
        Self(UnsafeCell::new([0; N]))
    }

    pub const fn as_mut_ptr(&self) -> *mut u8 {
        self.0.get().cast()
    }

    pub const fn as_ptr(&self) -> *const u8 {
        self.0.get().cast_const().cast()
    }
}

macro_rules! ee_objects {
    ($($(#[$attr:meta])* $name:ident: $size:expr;)*) => {
        $(
            $(#[$attr])*
            pub static $name: Storage<{ $size * EE_GAME_STORAGE_FACTOR }> = Storage::zeroed();
        )*
        /// The objects' names and Windows sizes, for the tests.
        #[cfg(test)]
        pub(crate) const OBJECTS: &[(&str, usize)] = &[$((stringify!($name), $size),)*];
    };
}

ee_objects! {
    gU530BC8: EE_GAME_SIZE_gU530BC8;
    gSavedGameExtension: EE_GAME_SIZE_gSavedGameExtension;
    gScenarioExtension: EE_GAME_SIZE_gScenarioExtension;
    gU530B88: EE_GAME_SIZE_gU530B88;
    gCampaignExtension: EE_GAME_SIZE_gCampaignExtension;
    gGamePreferences: EE_GAME_SIZE_gGamePreferences;
    gTechTree: EE_GAME_SIZE_gTechTree;
    #[cfg(test)]
    gPathManager: EE_GAME_SIZE_gPathManager;
    gGameState: EE_GAME_SIZE_gGameState;
    gCampaignAOCRoman: EE_GAME_SIZE_gCampaignAOCRoman;
    gCampaignAOCPacific: EE_GAME_SIZE_gCampaignAOCPacific;
    gCampaignAOCAsian: EE_GAME_SIZE_gCampaignAOCAsian;
    gCampaignEEDemo: EE_GAME_SIZE_gCampaignEEDemo;
    gCampaignEELearning: EE_GAME_SIZE_gCampaignEELearning;
    gU52A280: EE_GAME_SIZE_gU52A280;
    // "2002.8.17.v1.00" (was Empire Earth.cpp's UWideString gGameVersion)
    gGameVersion: EE_GAME_SIZE_gU530BC8;
}

/// The default settings have a stable identity distinct from the live preferences.
static DEFAULT_SETTINGS: Storage<{ core::mem::size_of::<GameSettingsM>() }> = Storage::zeroed();

pub fn default_settings() -> usize {
    DEFAULT_SETTINGS.as_mut_ptr() as usize
}

/// `gMiniMapTransformation` (was Empire Earth.cpp's `GETransformation gMiniMapTransformation`).
static MINI_MAP_TRANSFORMATION: std::sync::Mutex<ee_base::math::types::GeTransformation> =
    std::sync::Mutex::new(ee_base::math::types::GeTransformation {
        m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
    });

pub fn minimap_transformation() -> ee_base::math::types::GeTransformation {
    *MINI_MAP_TRANSFORMATION.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_minimap_transformation(t: ee_base::math::types::GeTransformation) {
    *MINI_MAP_TRANSFORMATION.lock().unwrap_or_else(|e| e.into_inner()) = t;
}

/// The save-game version (.rdata 0x4420ac/0x4420b0; the original wrote 0/250). The port's minor versions:
/// 251 the computer slots' engine (EEGameOptionsPlayer, EEPPlayerHelper; docs/AI_LUA_PLAN.md S0); 252 the next
/// engine's state and its script's memory after each computer player (docs/AI_LUA_PLAN.md 3.2); 253 the next engine's
/// AI id after each computer player's engine, and the lobby choices' new numbering (ee/EECPEngine.h); 254 the running
/// game's own values (ee/EESaveGameFiles.h EESaveHasLiveState, docs/RUST_PLAN.md R5a.2); 255 the UTF-8 text
/// (EESaveTextIsUtf8); 256 more of the running state (the AI's schedule, timers, targets and path requests, the path
/// manager, the area effects, contacts and tile order: EESaveHasRunningState); 257 the units' order in each map region
/// (EESaveHasRegionOrder); 258 the computer players' experiment timers (EESaveHasExperimentTimers); 259 their count of
/// units in production (EESaveHasProductionCount); 260 the towns' ids, order and counters (EESaveHasTowns); 261 the
/// computer players' gatherer lists as saved (EESaveHasGathererOrder); 262 the dead attackers the units still hold
/// (EESaveHasGhosts); 263 the continent manager as it is, with the herds' and towns' serials
/// (EESaveHasContinentRegions); 264 the attack sub groups' positions (EESaveHasSubGroupPosition); 265 the computer
/// players' claim ranges and danger zones (EESaveHasResourceState); 266 the order of the units their unit managers
/// track (EESaveHasUnitManagerOrder); 267 their repair and site timers (EESaveHasCivilizationTimers); 268 the towns'
/// areas (EESaveHasTownAreas); 269 the computer players' manager timers (EESaveHasManagerTimers); 270 the order of each
/// player's unit list (EESaveHasPlayerUnitOrder); 271 the computer players' intelligence files
/// (EESaveHasIntelligence); 272 the ghosts' resources and the gather goals' dead resources (EESaveHasGhostResources);
/// 273 the contagion manager's last helper id (EESaveHasContagionCounter); 274 the next engine's site walkers
/// (EECPNextState::mExplore: its state block's version 4); 275 the attack goals' dying targets and the goals' units out
/// of the world (EESaveHasGoalGhosts); 276 the units' tile searches in progress (EESaveHasPathSearches); 277 the wall
/// manager's path request (EESaveHasWallRequest); 278 the graph searches in progress (EESaveHasGraphSearches); 279 the
/// players' active groups (EESaveHasActiveGroups); 280 the per-unit Lua interface's state after the next engine's
/// (ee/EECPNextUnits.h, EESaveHasUnitsLuaState); 281 the computer players without the C++ managers' timers and
/// intelligence files, main's next engine state block (EESaveHasLuaOnlyComputers); 282 the players' tech nodes that
/// are not allowed (EESaveHasTechAllowed), the location goals' group path state; 283 every map tile's terrain type
/// (EESaveHasTileTypes); 284 the base goal's path attempt count (EESaveHasGoalPathAttempts),
/// 285 the model scale of complex units retained as ghosts (EESaveHasGhostScale); port: 286 each computer player's own
/// difficulty (EESaveHasComputerDifficulty); port: 287 the game options' Lock Difficulty (EESaveHasLockDifficulty).
pub static kSaveGameMajorVersion: u32 = ee_sim::save_versions::CURRENT.0;
/// See [`kSaveGameMajorVersion`].
pub static kSaveGameMinorVersion: u32 = ee_sim::save_versions::CURRENT.1;

// ---- the members' paths: C-layout mirrors of the C++ classes, for the offsets only (never instantiated)

/// `UString` (one pointer wide).
type UStringM = UString;

/// `UWideString` (one pointer wide).
pub(crate) type UWideStringM = UWideString;

/// `EEGameOptionsPlayer` (ee/EEGameOptions.h): its plain members' base, then the name.
#[repr(C)]
#[derive(Default)]
struct GameOptionsPlayerM {
    base: EeAppOptionsPlayerFields,
    mName: UWideStringM,
}

/// `EEGameOptions`: the plain members' base, the 16 slots, the four names, the lock.
#[repr(C)]
#[derive(Default)]
pub(crate) struct GameOptionsM {
    base: EeAppOptionsFields,
    mPlayers: [GameOptionsPlayerM; 16],
    mCampaignName: UWideStringM,
    mScenarioName: UWideStringM,
    mMapType: UWideStringM,
    mMapName: UWideStringM,
    mLock: *mut c_void,
}

impl GameOptionsM {
    /// Entering the editor always selects its default file. The load flag
    /// previously changed only when a simulation world was published.
    pub(crate) fn select_default_scenario(&mut self, published: bool, name: &[u8]) {
        if published {
            self.base.mLoadType = 1;
        }
        self.mMapType.assign(&ee_base::ustring::UWideString::from_bytes(name));
    }

    /// Session registers refer to a zero-based lobby slot.
    pub(super) fn lobby_slot_mut(&mut self, index: usize) -> (&mut EeAppOptionsPlayerFields, &mut UWideStringM) {
        let slot = &mut self.mPlayers[index];
        (&mut slot.base, &mut slot.mName)
    }

    /// The editor numbers players from 1. Slot zero belongs to player 1.
    pub(crate) fn player_mut(&mut self, id: i32) -> Option<&mut EeAppOptionsPlayerFields> {
        let index = usize::try_from(id).ok()?.checked_sub(1)?;
        self.mPlayers.get_mut(index).map(|slot| &mut slot.base)
    }

    pub(crate) fn fields_mut(&mut self) -> &mut EeAppOptionsFields {
        &mut self.base
    }
}

/// Access one options record while its owner is live. The callback must
/// finish the local edit before calling back into the world.
pub(crate) fn with_world_options<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    apply: impl FnOnce(&mut GameOptionsM) -> R,
) -> R {
    edit_options_record(world_member::<u8>(shared, offset_of!(WorldM, mGameOptions)) as usize, 0, apply)
}

pub(crate) fn with_lobby_options<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    apply: impl FnOnce(&mut GameOptionsM) -> R,
) -> R {
    edit_options_record(world_member::<u8>(shared, offset_of!(WorldM, mLobbyOptions)) as usize, 0, apply)
}

/// `EEGameSettings` (ee/EEGamePreferences.h): the plain members' base, the options, the strings.
#[repr(C)]
struct GameSettingsM {
    base: EeAppSettingsFields,
    mGameOptions: GameOptionsM,
    mHostGameName: UWideStringM,
    mLoadGameName: UWideStringM,
    mLastQuickSave: UWideStringM,
    mLastAutoSave: UWideStringM,
    mPlayerName: UWideStringM,
    mSierraUserID: UWideStringM,
    mSierraGameName: UWideStringM,
    mRasterizerName: UStringM,
    mInstalledFromVolume: UStringM,
    mInstalledFromDirectory: UStringM,
    mLastGameFile: UStringM,
    mLastScenarioFile: UStringM,
    mWonNetPassword: UStringM,
    mScenarioAI: UStringM,
}

/// `EEGamePreferences`: the settings.
#[repr(C)]
struct GamePreferencesM {
    mSettings: GameSettingsM,
}

/// `EEPathManager`'s first members: the Rust manager, the region size (no vtable since game core round 25).
#[cfg(test)]
#[repr(C)]
struct PathManagerM {
    mRust: *mut c_void,
    mLC8: i32,
}

/// `EEGameState`'s first members: its record (`EeGameStateFields`), the options.
#[repr(C)]
struct GameStateM {
    fields: ee_sim::records::EeGameStateFields,
    mGameOptions: GameOptionsM,
    /// (an `ESChecksum`: its Rust set)
    mChecksum: *mut ee_base::error::checksum::ErrorChecksum,
}

/// `EEWorld` (ee/EEWorld.h): its two records, the reserved chain slot, the two options and camera control.
#[repr(C)]
pub(crate) struct WorldM {
    pub(crate) rts: ee_sim::records::EeRtsWorldFields,
    pub(crate) fields: ee_sim::records::EeWorldFields,
    // Preserve following record offsets; the chain head is now owned by Units.
    reserved_chain_head: usize,
    pub(crate) mGameOptions: GameOptionsM,
    pub(crate) mLobbyOptions: GameOptionsM,
    // Keep the original host layout. CameraTargets owns the live camera.
    reserved_camera: core::mem::MaybeUninit<crate::app::camera::EeAppCameraFields>,
}

/// A member of the settings: its offset in `EEGamePreferences`.
#[cfg(test)]
macro_rules! pref {
    ($($f:tt)+) => { offset_of!(GamePreferencesM, mSettings.$($f)+) };
}

#[cfg(test)]
macro_rules! ee_refs {
    ($($name:ident = $object:ident + $offset:expr, $path:literal;)*) => {
        /// The references: name, object, offset, and the member's path in build/clang/layout.json.
        #[cfg(test)]
        pub(crate) const REFS: &[(&str, &str, usize, &str)] =
            &[$((stringify!($name), stringify!($object), $offset, $path),)*];
    };
}

// data the original placed inside gGamePreferences, gPathManager and gGameState (it addressed
// them as globals); the original's offsets are in the C++ headers' comments
#[cfg(test)]
ee_refs! {
    gDifficultyLevel2 = gGamePreferences + pref!(mGameOptions.base.mDifficulty), "mSettings.mGameOptions.mDifficulty";
    gPlayerName = gGamePreferences + pref!(mPlayerName), "mSettings.mPlayerName";
    gHostedGameName = gGamePreferences + pref!(mSierraGameName), "mSettings.mSierraGameName";
    gLoadSavedGameName = gGamePreferences + pref!(mLastGameFile), "mSettings.mLastGameFile";
    gLoadScenarioName = gGamePreferences + pref!(mLastScenarioFile), "mSettings.mLastScenarioFile";
    gZoomLock = gGamePreferences + pref!(base.mZoomLock), "mSettings.mZoomLock";
    gDifficultyLevel = gGamePreferences + pref!(base.mComputerPlayerDifficultyLevel),
        "mSettings.mComputerPlayerDifficultyLevel";
    gGameWindowHeight = gGamePreferences + pref!(base.mGameWindowHeight), "mSettings.mGameWindowHeight";
    gGameWindowWidth = gGamePreferences + pref!(base.mGameWindowWidth), "mSettings.mGameWindowWidth";
    gEffectDetail = gGamePreferences + pref!(base.mEffectDetail), "mSettings.mEffectDetail";
    gScreenIndex = gGamePreferences + pref!(base.mScreenID), "mSettings.mScreenID";
    gHiddenUnitsMode = gGamePreferences + pref!(base.mL5BC), "mSettings.mL5BC";
    gZoomEnabled = gGamePreferences + pref!(base.mZoomEnabled), "mSettings.mZoomEnabled";
    gAmbientSoundEnabled = gGamePreferences + pref!(base.mAmbientSounds), "mSettings.mAmbientSounds";
    gMusicFollowsBattle = gGamePreferences + pref!(base.mMusicEnabled), "mSettings.mMusicEnabled";
    gOrthographicView = gGamePreferences + pref!(base.mB5D6), "mSettings.mB5D6";
    gUnitLighting = gGamePreferences + pref!(base.mUnitLighting), "mSettings.mUnitLighting";
    gEEAIRegionSize = gPathManager + offset_of!(PathManagerM, mLC8), "mLC8";
    gGameStateLoadType = gGameState + offset_of!(GameStateM, mGameOptions.base.mLoadType), "mGameOptions.mLoadType";
}

// ---- the members' addresses, for Rust's direct use (the settings' and options' plain members, strings, lock)

/// `&gGameState`.
pub fn state() -> usize {
    gGameState.as_mut_ptr() as usize
}

/// `EEGameState::mGameOptions`.
pub const STATE_OPTIONS: usize = offset_of!(GameStateM, mGameOptions);
/// `EEGameState::mChecksum` (`ESChecksum::mRust`).
pub const STATE_CHECKSUM: usize = offset_of!(GameStateM, mChecksum);

/// `&gGamePreferences`.
pub fn prefs() -> usize {
    gGamePreferences.as_mut_ptr() as usize
}

/// `&gGamePreferences.mSettings`: the object's address, for its string and option slots (`+ SET_*`). Its plain
/// members (the base, EeAppSettingsFields) are read through [`with_settings`] and written through
/// [`with_settings_mut`], never through this address.
pub fn settings_addr() -> usize {
    prefs() + PREFS_SETTINGS
}

// ---- the settings' plain members: gGamePreferences owns them; shared reads, one scoped writer

/// The borrow state of one plain record inside a process-lifetime object (the data stays in the object's storage,
/// where the members around it live). The lock keeps threads apart; the thread's count catches re-entry, which the
/// lock alone would turn into a deadlock: a read nested in a write, or any access nested in a write, panics.
pub(crate) struct RecordLock {
    name: &'static str,
    lock: std::sync::RwLock<()>,
    /// This thread's live access: 0 none, n > 0 shared reads, -1 the mutable one.
    held: &'static std::thread::LocalKey<core::cell::Cell<isize>>,
}

/// One live access (a RefCell borrow that also excludes other threads), released on drop (also on a panic).
pub(crate) struct RecordAccess {
    owner: &'static RecordLock,
    hold: Hold,
}

enum Hold {
    /// A shared read inside another shared read on this thread (that one holds the lock).
    Nested,
    Shared(#[allow(dead_code)] std::sync::RwLockReadGuard<'static, ()>),
    Exclusive(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>),
}

impl RecordLock {
    const fn new(name: &'static str, held: &'static std::thread::LocalKey<core::cell::Cell<isize>>) -> Self {
        Self { name, lock: std::sync::RwLock::new(()), held }
    }

    /// A shared access: nests in other shared ones on this thread, panics inside the mutable one.
    pub(crate) fn shared(&'static self) -> RecordAccess {
        let hold = self.held.with(|held| match held.get() {
            -1 => panic!("{} was read while its mutable access is live on this thread", self.name),
            0 => {
                let guard = self.lock.read().unwrap_or_else(std::sync::PoisonError::into_inner);
                held.set(1);
                Hold::Shared(guard)
            }
            n => {
                held.set(n + 1);
                Hold::Nested
            }
        });
        RecordAccess { owner: self, hold }
    }

    /// The only access: waits out other threads, panics if this thread holds any access already.
    pub(crate) fn exclusive(&'static self) -> RecordAccess {
        let hold = self.held.with(|held| {
            assert_eq!(held.get(), 0, "{} written while another access to it is live on this thread", self.name);
            let guard = self.lock.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            held.set(-1);
            Hold::Exclusive(guard)
        });
        RecordAccess { owner: self, hold }
    }
}

impl Drop for RecordAccess {
    fn drop(&mut self) {
        let exclusive = matches!(self.hold, Hold::Exclusive(_));
        self.owner.held.with(|held| held.set(if exclusive { 0 } else { held.get() - 1 }));
    }
}

thread_local! {
    static MAP_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static STRINGS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static SETTINGS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static WORLD_RTS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static WORLD_FIELDS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static OPTIONS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static CALAMITIES_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static STATES_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static ENVIRONMENTS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
    static STATE_CHECKSUMS_HELD: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
}

// Legacy map callbacks run during the lifetime of the map published by the
// world. A tile belongs to that same map, so both access paths share a lock.
// Do not carry a handle across world replacement or call game code while editing.
static MAP_RECORDS: RecordLock = RecordLock::new("map and tile records", &MAP_HELD);
pub(crate) fn with_map<R>(m: usize, read: impl FnOnce(&ee_sim::world::Map) -> R) -> R {
    read_record(&MAP_RECORDS, m, 0, read)
}
pub(crate) fn edit_map<R>(m: usize, edit: impl FnOnce(&mut ee_sim::world::Map) -> R) -> R {
    edit_record(&MAP_RECORDS, m, 0, edit)
}
pub(crate) fn with_tile<R>(tile: usize, read: impl FnOnce(&ee_sim::world::Tile) -> R) -> R {
    read_record(&MAP_RECORDS, tile, 0, read)
}
pub(crate) fn edit_tile<R>(tile: usize, edit: impl FnOnce(&mut ee_sim::world::Tile) -> R) -> R {
    edit_record(&MAP_RECORDS, tile, 0, edit)
}
static STRINGS: RecordLock = RecordLock::new("legacy string operations", &STRINGS_HELD);
pub(super) fn edit_wide<R>(address: usize, f: impl FnOnce(&mut UWideStringM) -> R) -> R {
    edit_record(&STRINGS, address, 0, f)
}
pub(super) fn edit_narrow<R>(address: usize, f: impl FnOnce(&mut UString) -> R) -> R {
    edit_record(&STRINGS, address, 0, f)
}
pub(super) fn default_fields() -> EeAppSettingsFields {
    read_record(&SETTINGS, default_settings(), 0, |s: &EeAppSettingsFields| *s)
}
pub(super) fn rasterizer_name() -> UString {
    read_record(&SETTINGS, settings_addr(), SET_RASTERIZER_NAME, UString::clone)
}
pub(super) fn set_rasterizer_name(bytes: &[u8]) {
    edit_record(&SETTINGS, settings_addr(), SET_RASTERIZER_NAME, |s: &mut UString| s.assign_bytes(bytes))
}
/// gGamePreferences.mSettings' plain members.
static SETTINGS: RecordLock = RecordLock::new("the settings", &SETTINGS_HELD);
/// the session's `RTSWorld` record.
static WORLD_RTS: RecordLock = RecordLock::new("the session's RTSWorld record", &WORLD_RTS_HELD);
/// the session's `EEWorld` record.
static WORLD_FIELDS: RecordLock = RecordLock::new("the session's EEWorld record", &WORLD_FIELDS_HELD);
/// Every `EEGameOptions` record: the session's game and lobby options, each game state's, the settings' last options and
/// the screens' copies (one lock: an edit of one inside an access to another panics as well).
static OPTIONS: RecordLock = RecordLock::new("the game options records", &OPTIONS_HELD);
/// Every calamity record (`CalamityHead`), calamity class record (`EeCalamityClassFields`) and its contagion
/// functor (`ContagionFunctor`).
static CALAMITIES: RecordLock = RecordLock::new("the calamity records", &CALAMITIES_HELD);
/// Every game state's record (`EeGameStateFields`: gGameState's and the ones the loaders and the lobby make).
static STATES: RecordLock = RecordLock::new("the game state records", &STATES_HELD);
/// Every environment manager's record (`EeEnvironmentFields`).
static ENVIRONMENTS: RecordLock = RecordLock::new("the environment manager records", &ENVIRONMENTS_HELD);
/// Every game state's checksum set (`EEGameState::mChecksum`, its `ESChecksum::mRust`) and the pointer to it.
static STATE_CHECKSUMS: RecordLock = RecordLock::new("the game states' checksum sets", &STATE_CHECKSUMS_HELD);

/// The plain members' place in gGamePreferences' storage (the storage's own provenance; offset 0 of the
/// object at PREFS_SETTINGS, so as aligned as the storage).
fn settings_place() -> *mut EeAppSettingsFields {
    gGamePreferences.as_mut_ptr().wrapping_add(PREFS_SETTINGS).cast()
}

/// Read the live settings (`gGamePreferences.GetSettings()`). Shared reads nest; a read inside
/// [`with_settings_mut`]'s closure panics. [`settings_snapshot`] copies them all.
pub fn with_settings<R>(f: impl FnOnce(&EeAppSettingsFields) -> R) -> R {
    let _access = SETTINGS.shared();
    // SAFETY: validity: gGamePreferences is a static, so the place lives for the program; it is aligned (above),
    // and zeroed storage or what init_game_settings and the writers leave there is a valid EeAppSettingsFields
    // (plain integers, floats, bools, char arrays; zero is valid for each). Exclusivity: only with_settings and
    // with_settings_mut make references to the place, each under a SETTINGS access. A writer holds its lock
    // for writing (no other thread reads meanwhile) and marks its thread -1 (a nested read panics), so no &mut
    // is live while this shared reference is. The higher-ranked closure cannot let the reference escape `_access`.
    f(unsafe { &*settings_place() })
}

/// Change the live settings. The access is exclusive for the closure's run: any settings access inside it
/// (a callback that reads or writes them) panics instead of aliasing, so keep the closure to the fields.
pub fn with_settings_mut<R>(f: impl FnOnce(&mut EeAppSettingsFields) -> R) -> R {
    let _access = SETTINGS.exclusive();
    // SAFETY: as in with_settings. The write lock excludes every other thread's access and this thread held
    // none (asserted), and its mark (-1) panics any nested access, so this is the only reference while it lives.
    f(unsafe { &mut *settings_place() })
}

/// A copy of the live settings' plain members.
pub fn settings_snapshot() -> EeAppSettingsFields {
    with_settings(|s| *s)
}

// SharedWorld owns both legacy records. The locks serialize access across sessions
// but never select which session supplies the storage.

/// The offset of the aligned member comes from the WorldM layout.
fn world_member<T>(shared: &ee_sim::world::game_hooks::SharedWorld, offset: usize) -> *mut T {
    shared.host_world_ptr().wrapping_add(offset).cast()
}

/// Read one of the session's records under its lock.
fn read_member<T, R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    lock: &'static RecordLock,
    offset: usize,
    f: impl FnOnce(&T) -> R,
) -> R {
    let _access = lock.shared();
    // SAFETY: validity: the session owns stable, aligned host storage, aligned as its `WorldM` field
    // (`offset` is one, and `T` its type: the two callers below pair them); zeroed storage or what init_globals
    // and the writers leave there is a valid record (raw pointers, integers, floats, bools, math structs: zero is
    // valid for each). Exclusivity: in ee_game only read_member and edit_member make references to these members,
    // each under the member's RecordLock access, and a writer holds the write lock and marks its thread, so no
    // `&mut` is live while this `&` is. The higher-ranked closure keeps the reference inside the access.
    // Published world views copy the record through this same lock.
    f(unsafe { &*world_member(shared, offset) })
}

/// Change one of the session's records under its lock (no access to it inside `f`).
fn edit_member<T, R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    lock: &'static RecordLock,
    offset: usize,
    f: impl FnOnce(&mut T) -> R,
) -> R {
    let _access = lock.exclusive();
    // SAFETY: as in read_member; the write lock excludes every other thread's access, and the thread's mark (-1)
    // panics any nested access on this one, so this is the only reference to the member while it lives.
    f(unsafe { &mut *world_member(shared, offset) })
}

/// Read the session's `RTSWorld` record. [`world_rts`] copies it.
pub fn with_world_rts<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    f: impl FnOnce(&ee_sim::records::EeRtsWorldFields) -> R,
) -> R {
    read_member(shared, &WORLD_RTS, offset_of!(WorldM, rts), f)
}

/// Change the session's `RTSWorld` record (no access to it inside `f`).
pub fn with_world_rts_mut<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    f: impl FnOnce(&mut ee_sim::records::EeRtsWorldFields) -> R,
) -> R {
    edit_member(shared, &WORLD_RTS, offset_of!(WorldM, rts), f)
}

/// Read the session's `EEWorld` record. [`world_fields`] copies it.
pub fn with_world_fields<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    f: impl FnOnce(&ee_sim::records::EeWorldFields) -> R,
) -> R {
    read_member(shared, &WORLD_FIELDS, offset_of!(WorldM, fields), f)
}

/// Change the session's `EEWorld` record (no access to it inside `f`).
pub fn with_world_fields_mut<R>(
    shared: &ee_sim::world::game_hooks::SharedWorld,
    f: impl FnOnce(&mut ee_sim::records::EeWorldFields) -> R,
) -> R {
    edit_member(shared, &WORLD_FIELDS, offset_of!(WorldM, fields), f)
}

/// A copy of the session's `RTSWorld` record.
pub fn world_rts(shared: &ee_sim::world::game_hooks::SharedWorld) -> ee_sim::records::EeRtsWorldFields {
    with_world_rts(shared, |r| *r)
}

/// A copy of the session's `EEWorld` record.
pub fn world_fields(shared: &ee_sim::world::game_hooks::SharedWorld) -> ee_sim::records::EeWorldFields {
    with_world_fields(shared, |f| *f)
}

/// Read the calamity record at `c` (a `CalamityHead`, published by ee_sim or the game's staging).
pub fn with_calamity<R>(c: usize, f: impl FnOnce(&ee_sim::world::heads::CalamityHead) -> R) -> R {
    read_record(&CALAMITIES, c, 0, f)
}

/// Change the calamity record at `c`.
pub fn edit_calamity<R>(c: usize, f: impl FnOnce(&mut ee_sim::world::heads::CalamityHead) -> R) -> R {
    edit_record(&CALAMITIES, c, 0, f)
}

/// A copy of the calamity's plain members.
pub fn calamity_fields(c: usize) -> ee_sim::tech::calamity_record::EeCalamityFields {
    with_calamity(c, |h| h.fields)
}

/// A copy of the calamity's links (units, class, sounds, effect handle, places).
pub fn calamity_links(c: usize) -> ee_sim::tech::calamity_record::EeCalamityLinks {
    with_calamity(c, |h| h.links)
}

/// A copy of the calamity class record at `kl`.
pub fn calamity_class(kl: usize) -> ee_sim::tech::calamity_class::EeCalamityClassFields {
    read_record(&CALAMITIES, kl, 0, |k: &ee_sim::tech::calamity_class::EeCalamityClassFields| *k)
}

/// Change the calamity class record at `kl`.
pub fn edit_calamity_class<R>(
    kl: usize,
    f: impl FnOnce(&mut ee_sim::tech::calamity_class::EeCalamityClassFields) -> R,
) -> R {
    edit_record(&CALAMITIES, kl, 0, f)
}

/// A copy of the contagion functor at `fu` (a class's, made by `functor_new`).
pub fn contagion_functor(fu: usize) -> ee_sim::tech::contagion_functor::ContagionFunctor {
    read_record(&CALAMITIES, fu, 0, |f: &ee_sim::tech::contagion_functor::ContagionFunctor| *f)
}

/// Change the contagion functor at `fu`.
pub fn edit_contagion_functor<R>(
    fu: usize,
    f: impl FnOnce(&mut ee_sim::tech::contagion_functor::ContagionFunctor) -> R,
) -> R {
    edit_record(&CALAMITIES, fu, 0, f)
}

/// Read the plain members of the game state at `st`.
pub fn with_state<R>(st: usize, f: impl FnOnce(&ee_sim::records::EeGameStateFields) -> R) -> R {
    read_record(&STATES, st, offset_of!(ee_sim::world::heads::GameStateHead, fields), f)
}

/// Change the plain members of the game state at `st`.
pub fn edit_state<R>(st: usize, f: impl FnOnce(&mut ee_sim::records::EeGameStateFields) -> R) -> R {
    edit_record(&STATES, st, offset_of!(ee_sim::world::heads::GameStateHead, fields), f)
}

/// The checksum set of the game state at `st` (its address; made with the state, never replaced).
fn state_checksum_set(st: usize) -> usize {
    read_record(&STATE_CHECKSUMS, st, STATE_CHECKSUM, |set: &*mut ee_base::error::checksum::ErrorChecksum| {
        set.expose_provenance()
    })
}

/// Read the checksum set of the game state at `st` (`EEGameState::mChecksum`).
pub fn with_state_checksum<R>(st: usize, f: impl FnOnce(&ee_base::error::checksum::ErrorChecksum) -> R) -> R {
    read_record(&STATE_CHECKSUMS, state_checksum_set(st), 0, f)
}

/// Change the checksum set of the game state at `st`.
pub fn edit_state_checksum<R>(st: usize, f: impl FnOnce(&mut ee_base::error::checksum::ErrorChecksum) -> R) -> R {
    edit_record(&STATE_CHECKSUMS, state_checksum_set(st), 0, f)
}

/// A copy of the plain members of the game state at `st`.
pub fn state_record(st: usize) -> ee_sim::records::EeGameStateFields {
    with_state(st, |r| *r)
}

/// Read the environment manager's record at `m`.
pub fn with_environment<R>(m: usize, f: impl FnOnce(&ee_sim::records::EeEnvironmentFields) -> R) -> R {
    read_record(&ENVIRONMENTS, m, offset_of!(ee_sim::world::heads::EnvironmentManagerHead, fields), f)
}

/// Change the environment manager's record at `m`.
pub fn edit_environment<R>(m: usize, f: impl FnOnce(&mut ee_sim::records::EeEnvironmentFields) -> R) -> R {
    edit_record(&ENVIRONMENTS, m, offset_of!(ee_sim::world::heads::EnvironmentManagerHead, fields), f)
}

/// The settings allocation is fixed at startup. Limit this access to the
/// options' scalar base, leaving strings and player slots untouched.
fn with_last_options<R>(f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    edit_options(settings_addr() + SET_OPTIONS, f)
}

// ---- records the game hands out by address: the `EEGameOptions` records (the plain members at an options record's
// address, a slot's at a slot's) and the calamity and calamity class records. Their owners include SharedWorld (game and lobby
// options), the game states, the settings and the screens' copies for the options; ee_sim's `Calamities` (the
// active list's boxed records, the class rows) and the game's staged copies for the calamities; the game states
// (gGameState, the loaders' and the lobby's) and the environment managers (boxed by weather.rs, owned by their
// game state) for theirs. Each is live while
// its address is handed out. Each family shares a RecordLock.

/// A part of the record at `address`: `offset` into it.
fn record_place<T>(address: usize, offset: usize) -> *mut T {
    assert!(address != 0, "no record at address 0");
    (address + offset) as *mut T
}

/// Read a part of a handed-out record under its family's lock.
fn read_record<T, R>(lock: &'static RecordLock, address: usize, offset: usize, f: impl FnOnce(&T) -> R) -> R {
    let _access = lock.shared();
    // SAFETY: validity: `address` is a live record of the lock's family, handed out by its owner (see above) and
    // initialized when made, and `offset`/`T` name one of its parts (the family's accessors below pair them), so
    // aligned. Exclusivity: in ee_game only read_record and edit_record make references to these parts, each under
    // the family's lock, and a writer holds the write lock and marks its thread, so no `&mut` is live while this `&`
    // is. The closure keeps the reference inside the access. WorldView copies the session's options through this lock.
    // The simulation steps active calamities under its own list lock. No game code runs under that lock.
    f(unsafe { &*record_place(address, offset) })
}

/// Change a part of a handed-out record under its family's lock (no access of the family inside `f`).
fn edit_record<T, R>(lock: &'static RecordLock, address: usize, offset: usize, f: impl FnOnce(&mut T) -> R) -> R {
    let _access = lock.exclusive();
    // SAFETY: as in read_record; the write lock excludes every other thread's access, and the thread's mark (-1)
    // panics any nested access on this one, so this is the only reference while it lives.
    f(unsafe { &mut *record_place(address, offset) })
}

fn read_options_record<T, R>(o: usize, offset: usize, f: impl FnOnce(&T) -> R) -> R {
    read_record(&OPTIONS, o, offset, f)
}

fn edit_options_record<T, R>(o: usize, offset: usize, f: impl FnOnce(&mut T) -> R) -> R {
    edit_record(&OPTIONS, o, offset, f)
}

/// Read the plain members of the options record at `o`.
pub fn with_options<R>(o: usize, f: impl FnOnce(&EeAppOptionsFields) -> R) -> R {
    read_options_record(o, offset_of!(ee_sim::world::heads::GameOptionsHead, fields), f)
}

/// Change the plain members of the options record at `o`.
pub fn edit_options<R>(o: usize, f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    edit_options_record(o, offset_of!(ee_sim::world::heads::GameOptionsHead, fields), f)
}

/// A copy of the plain members of the options record at `o`.
pub fn options(o: usize) -> EeAppOptionsFields {
    with_options(o, |r| *r)
}

/// Change the plain members of the options slot at `slot`.
pub fn edit_options_player<R>(slot: usize, f: impl FnOnce(&mut EeAppOptionsPlayerFields) -> R) -> R {
    edit_options_record(slot, offset_of!(ee_sim::world::heads::GameOptionsPlayerHead, fields), f)
}

/// A copy of the plain members of the options slot at `slot`.
pub fn options_player(slot: usize) -> EeAppOptionsPlayerFields {
    read_options_record(slot, offset_of!(ee_sim::world::heads::GameOptionsPlayerHead, fields), |r| *r)
}

/// The options record's own lock (`mLock`, made by its constructor; null before).
pub fn options_lock(o: usize) -> usize {
    read_options_record(o, OPT_LOCK, |lock: &*mut c_void| *lock as usize)
}

/// Store the options record's lock; the one it held comes back for its owner to free.
pub fn set_options_lock(o: usize, lock: *mut ee_base::ts::ReadWriteLock) -> *mut ee_base::ts::ReadWriteLock {
    edit_options_record(o, OPT_LOCK, |held: &mut *mut c_void| core::mem::replace(held, lock.cast()).cast())
}

/// Snapshot the scalar parts before config or string callbacks. The last
/// game's map type and the other string members are managed separately.
pub(super) fn config_records() -> crate::app::settings::Records {
    crate::app::settings::Records { settings: settings_snapshot(), options: with_last_options(|live| *live) }
}

/// Publish just the pass that completed, preserving changes to the other record.
pub(super) fn commit_config(records: &crate::app::settings::Records, game_options: bool) {
    if game_options {
        with_last_options(|live| *live = records.options);
    } else {
        with_settings_mut(|live| *live = records.settings);
    }
}

/// The two narrow strings used by the load screens. Do not pass addresses from
/// the screens, since other settings slots hold wide strings or scalar values.
#[derive(Clone, Copy)]
pub(crate) enum LoadName {
    SavedGame,
    Scenario,
}

impl LoadName {
    fn slot(self) -> usize {
        let offset = match self {
            Self::SavedGame => SET_LAST_GAME_FILE,
            Self::Scenario => SET_LAST_SCENARIO_FILE,
        };
        settings_addr() + offset
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        super::wstr::narrow::bytes(self.slot())
    }

    #[cfg(not(test))]
    pub(crate) fn assign(self, value: &ee_base::ustring::UString) {
        super::wstr::narrow::assign_record(self.slot(), value);
    }
}

pub(crate) enum NetworkName {
    Player,
    Host,
    Sierra,
}

/// Change one preference without borrowing the other fields of the live settings.
pub(crate) fn set_network_name(which: NetworkName, value: &[u8]) {
    let preferences = gGamePreferences.as_mut_ptr().cast::<GamePreferencesM>();
    // SAFETY: these three string slots are initialized by init_game_settings.
    // The UI action dispatch serializes their updates with other preference writes.
    unsafe {
        let target = match which {
            NetworkName::Player => &mut (*preferences).mSettings.mPlayerName,
            NetworkName::Host => &mut (*preferences).mSettings.mHostGameName,
            NetworkName::Sierra => &mut (*preferences).mSettings.mSierraUserID,
        };
        target.assign_bytes(value);
    }
}

/// `EEGamePreferences::mSettings`.
pub const PREFS_SETTINGS: usize = offset_of!(GamePreferencesM, mSettings);
// EEGameSettings' members (the plain ones are its base, at 0)
pub const SET_OPTIONS: usize = offset_of!(GameSettingsM, mGameOptions);
pub const SET_HOST_GAME_NAME: usize = offset_of!(GameSettingsM, mHostGameName);
pub const SET_LAST_QUICK_SAVE: usize = offset_of!(GameSettingsM, mLastQuickSave);
pub const SET_LAST_AUTO_SAVE: usize = offset_of!(GameSettingsM, mLastAutoSave);
pub const SET_PLAYER_NAME: usize = offset_of!(GameSettingsM, mPlayerName);
pub const SET_SIERRA_USER_ID: usize = offset_of!(GameSettingsM, mSierraUserID);
pub const SET_SIERRA_GAME_NAME: usize = offset_of!(GameSettingsM, mSierraGameName);
pub const SET_RASTERIZER_NAME: usize = offset_of!(GameSettingsM, mRasterizerName);
pub const SET_INSTALLED_VOLUME: usize = offset_of!(GameSettingsM, mInstalledFromVolume);
pub const SET_INSTALLED_DIRECTORY: usize = offset_of!(GameSettingsM, mInstalledFromDirectory);
pub const SET_LAST_GAME_FILE: usize = offset_of!(GameSettingsM, mLastGameFile);
pub const SET_LAST_SCENARIO_FILE: usize = offset_of!(GameSettingsM, mLastScenarioFile);
pub const SET_WON_NET_PASSWORD: usize = offset_of!(GameSettingsM, mWonNetPassword);
/// `EEGameSettings.mScenarioAI` (the `ai.scenario_engine` setting; a `UString`)
pub const SET_SCENARIO_AI: usize = offset_of!(GameSettingsM, mScenarioAI);
/// the last game options' map type
pub const SET_MAP_TYPE: usize = offset_of!(GameSettingsM, mGameOptions) + offset_of!(GameOptionsM, mMapType);
// EEGameOptions' members (the plain ones are its base, at 0)
pub const OPT_CAMPAIGN_NAME: usize = offset_of!(GameOptionsM, mCampaignName);
pub const OPT_SCENARIO_NAME: usize = offset_of!(GameOptionsM, mScenarioName);
pub const OPT_MAP_TYPE: usize = offset_of!(GameOptionsM, mMapType);
pub const OPT_MAP_NAME: usize = offset_of!(GameOptionsM, mMapName);
pub const OPT_LOCK: usize = offset_of!(GameOptionsM, mLock);

/// `&o->mPlayers[i]` (its plain members, the slot's base).
pub fn opt_slot(o: usize, i: u32) -> usize {
    o + offset_of!(GameOptionsM, mPlayers) + i as usize * core::mem::size_of::<GameOptionsPlayerM>()
}

/// `&o->mPlayers[i].mName`.
pub fn opt_slot_name(o: usize, i: u32) -> usize {
    opt_slot(o, i) + offset_of!(GameOptionsPlayerM, mName)
}

/// `&player->mName` of an `EEGameOptionsPlayer`.
pub fn opt_player_name(player: usize) -> usize {
    player + offset_of!(GameOptionsPlayerM, mName)
}

/// Copy the live lobby settings for the preloader. The copy owns all strings and its lock.
pub(crate) fn copy_lobby_options(owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &ee_sim::World) -> usize {
    let other = super::records::lobby_options_ptr(&sim_world.shared);
    let mut opts = Box::<GameOptionsM>::default();
    for slot in &mut opts.mPlayers {
        slot.base = crate::app::game_options::player_default();
    }
    let o = Box::into_raw(opts).expose_provenance();
    crate::gamecpp::options::copy_construct(owner, o, other, sim_world);
    o
}

/// Destroys and frees an `EEGameOptions` allocated by [`copy_lobby_options`] (was `delete options`).
///
/// # Safety
/// `ptr` was returned by [`copy_lobby_options`] (or 0) and is not used again.
pub(crate) fn delete_game_options(ptr: usize) {
    if ptr == 0 {
        return;
    }
    let mut opts = super::take_boxed::<GameOptionsM>(ptr);
    let lock = opts.mLock as usize;
    if lock != 0 {
        super::LOCKS.remove(lock);
    }
    super::wstr::free_wide(&mut opts.mCampaignName);
    super::wstr::free_wide(&mut opts.mScenarioName);
    super::wstr::free_wide(&mut opts.mMapType);
    super::wstr::free_wide(&mut opts.mMapName);
    for slot in &mut opts.mPlayers {
        super::wstr::free_wide(&mut slot.mName);
    }
}

/// Initializes an `EEGameOptions` in place (was `EEGameOptions::EEGameOptions`).
#[cfg(not(test))]
fn init_game_options(epochs: i32, o: &mut GameOptionsM) {
    for slot in &mut o.mPlayers {
        slot.base = crate::app::game_options::player_default();
        slot.mName = UWideStringM::new();
    }
    o.mCampaignName = UWideStringM::new();
    o.mScenarioName = UWideStringM::new();
    o.mMapType = UWideStringM::new();
    o.mMapName = UWideStringM::new();
    o.mLock = core::ptr::null_mut();
    crate::gamecpp::options::init(epochs, core::ptr::from_mut(o).expose_provenance());
}

/// The initial rasterizer name shared by startup and Reset to Defaults.
#[cfg(not(test))]
pub(crate) const DEFAULT_RASTERIZER_NAME: &str = "Direct3D";

/// Initializes an `EEGameSettings` in place (was `EEGameSettings::EEGameSettings`).
#[cfg(not(test))]
fn init_game_settings(epochs: i32, s: &mut GameSettingsM) {
    init_game_options(epochs, &mut s.mGameOptions);
    s.mHostGameName = UWideStringM::new();
    s.mLoadGameName = UWideStringM::new();
    s.mLastQuickSave = UWideStringM::new();
    s.mLastAutoSave = UWideStringM::new();
    s.mPlayerName = UWideStringM::new();
    s.mSierraUserID = UWideStringM::new();
    s.mSierraGameName = UWideStringM::new();
    s.mRasterizerName = UStringM::new();
    s.mInstalledFromVolume = UStringM::new();
    s.mInstalledFromDirectory = UStringM::new();
    s.mLastGameFile = UStringM::new();
    s.mLastScenarioFile = UStringM::new();
    s.mWonNetPassword = UStringM::new();
    s.base = Default::default();
    s.mRasterizerName.assign_str(DEFAULT_RASTERIZER_NAME);
}

/// Constructs all Rust-owned global objects in original link order (was `EE_CONSTRUCT_GLOBAL` in Empire Earth.cpp).
/// Called once at startup from `ee_rust_init`.
#[cfg(not(test))]
pub(crate) unsafe fn init_globals(
    _owner: &'static crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    sim_world: &mut ee_sim::World,
) {
    use core::mem::{align_of, size_of};
    // Every slot starts zeroed, is constructed once, and outlives all game threads.
    // Check capacity and alignment before projecting the concrete startup records.
    const {
        assert!(size_of::<GamePreferencesM>() <= EE_GAME_SIZE_gGamePreferences * EE_GAME_STORAGE_FACTOR);
        assert!(size_of::<WorldM>() <= ee_sim::world::game_hooks::HostWorldStorage::CAPACITY);
        assert!(size_of::<GameStateM>() <= EE_GAME_SIZE_gGameState * EE_GAME_STORAGE_FACTOR);
        assert!(size_of::<UString>() <= EE_GAME_SIZE_gU530BC8 * EE_GAME_STORAGE_FACTOR);
        assert!(size_of::<UWideString>() <= EE_GAME_SIZE_gU530BC8 * EE_GAME_STORAGE_FACTOR);
        assert!(align_of::<GamePreferencesM>() <= 16 && align_of::<WorldM>() <= 16);
        assert!(align_of::<GameStateM>() <= 16);
        assert!(align_of::<UString>() <= 16 && align_of::<UWideString>() <= 16);
    }
    gGameVersion.as_mut_ptr().cast::<UWideString>().write(UWideString::from_bytes(b"2002.8.17.v1.00"));
    let epochs = {
        let world = &*sim_world;
        world.tech().epoch_count()
    };
    init_game_settings(epochs, &mut *DEFAULT_SETTINGS.as_mut_ptr().cast::<GameSettingsM>());
    gU530BC8.as_mut_ptr().cast::<UWideString>().write(UWideString::new());
    for (slot, text) in [
        (&gSavedGameExtension, ".ees"),
        (&gScenarioExtension, ".scn"),
        (&gU530B88, ".ssa"),
        (&gCampaignExtension, ".ssa"),
    ] {
        slot.as_mut_ptr().cast::<UString>().write(UString::from_bytes(text.as_bytes()));
    }
    init_game_settings(epochs, &mut (*gGamePreferences.as_mut_ptr().cast::<GamePreferencesM>()).mSettings);

    sim_world.shared.initialize_host_records(|storage| {
        let w = storage.cast::<WorldM>().as_ptr();
        (*w).reserved_chain_head = 0;
        init_game_options(epochs, &mut (*w).mGameOptions);
        init_game_options(epochs, &mut (*w).mLobbyOptions);
    });
    let w = sim_world.shared.host_world_ptr();
    crate::gamecpp::camera_io::initialize(camera);
    crate::rts::world::ffi::construct_direct(w as usize, &sim_world.shared);
    crate::gamecpp::world::init(sim_world);

    ({
        let world = &mut *sim_world;
        ee_sim::astar::pm::install(world);
        ee_sim::astar::world_view::install_manager(world);
    });

    let st = gGameState.as_mut_ptr().cast::<GameStateM>();
    init_game_options(epochs, &mut (*st).mGameOptions);
    (*st).mChecksum = Box::into_raw(Box::new(ee_base::error::checksum::ErrorChecksum::new(true)));
    crate::gamecpp::state::initialize(crate::gamecpp::state::StagedGame::current());

    crate::gamecpp::ambient_io::init_game();

    for (slot, text) in [
        (&gCampaignAOCRoman, "AOCRoman"),
        (&gCampaignAOCPacific, "AOCPacific"),
        (&gCampaignAOCAsian, "AOCAsian"),
        (&gCampaignEEDemo, "EEDemo"),
        (&gCampaignEELearning, "EELearningCampaign"),
        (&gU52A280, "een1ve1s_"),
    ] {
        slot.as_mut_ptr().cast::<UWideString>().write(UWideString::from_bytes(text.as_bytes()));
    }
}

/// The C++ class each storage holds, as build/clang/layout.json names it (the tests).
#[cfg(test)]
fn class_of(object: &str) -> &'static str {
    match object {
        "gGamePreferences" => "EEGamePreferences",
        "gPathManager" => "EEPathManager",
        "gGameState" => "EEGameState",
        "gWorld" => "EEWorld",
        "gTechTree" => "EETechTree",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn editor_scenario_defaults_keep_the_load_flag_until_world_publication() {
        let mut options = GameOptionsM { mMapType: UWideStringM::new(), ..GameOptionsM::default() };
        options.base.mLoadType = 3;
        options.select_default_scenario(false, b"ScenDefault.scn");
        assert_eq!(options.base.mLoadType, 3);
        assert_eq!(options.mMapType.bytes(), b"ScenDefault.scn");
        options.select_default_scenario(true, b"ScenDefault.scx\0ignored");
        assert_eq!(options.base.mLoadType, 1);
        assert_eq!(options.mMapType.bytes(), b"ScenDefault.scx");
        crate::gamecpp::wstr::free_wide(&mut options.mMapType);
    }

    #[test]
    fn editor_options_reject_invalid_one_based_player_slots() {
        let mut options = super::GameOptionsM::default();
        for id in [i32::MIN, -1, 0, 17, i32::MAX] {
            assert!(options.player_mut(id).is_none());
        }
        options.player_mut(1).unwrap().mColor = 7;
        options.player_mut(16).unwrap().mEngine = 3;
        assert_eq!(options.mPlayers[0].base.mColor, 7);
        assert_eq!(options.mPlayers[15].base.mEngine, 3);
    }

    use super::*;

    fn panics(f: impl FnOnce()) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
    }

    #[test]
    fn tile_access_cannot_overlap_an_edit_of_its_map() {
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        map.reserve_tiles(1);
        let (_, tile) = map.take_next_tile(3.0).unwrap();
        let key = map.as_handle() as usize;
        let tile = tile as usize;
        assert!(panics(|| edit_map(key, |_| with_tile(tile, |_| ()))));
        assert!(panics(|| with_map(key, |_| edit_tile(tile, |_| ()))));
        edit_tile(tile, |t| t.set_height(4.0));
        assert_eq!(with_tile(tile, |t| t.height()), 4.0);
    }

    #[test]
    fn settings_reads_nest_and_writes_cannot_alias() {
        let zoom = with_settings(|outer| with_settings(|inner| (outer.mZoomEnabled, inner.mZoomEnabled)));
        assert_eq!(zoom.0, zoom.1);
        // a write inside a read, a read or a write inside a write: each would alias the &mut, so each panics
        assert!(panics(|| with_settings(|_| with_settings_mut(|_| ()))));
        assert!(panics(|| with_settings_mut(|_| with_settings(|_| ()))));
        assert!(panics(|| with_settings_mut(|_| with_settings_mut(|_| ()))));
        assert!(panics(|| with_settings_mut(|_| {
            settings_snapshot();
        })));
        // the panics released their accesses (and the lock's poison is ignored): both kinds work again
        SETTINGS_HELD.with(|held| assert_eq!(held.get(), 0));
        // (the value is left as it is: other tests read the live settings in parallel)
        let level = with_settings_mut(|s| s.mComputerPlayerDifficultyLevel);
        assert_eq!(with_settings(|s| s.mComputerPlayerDifficultyLevel), level);
    }

    #[test]
    fn settings_writers_exclude_other_threads() {
        let (entered, release) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
        let writer = std::thread::spawn(move || {
            with_settings_mut(|_| {
                entered.0.send(()).unwrap();
                release.1.recv().unwrap();
            })
        });
        entered.1.recv().unwrap();
        // the writer is inside its closure: a read here would alias it, so it cannot start
        assert!(SETTINGS.lock.try_read().is_err());
        release.0.send(()).unwrap();
        writer.join().unwrap();
        with_settings(|_| ());
    }

    #[test]
    fn world_records_are_borrowed_one_writer_at_a_time() {
        let sim_world = ee_sim::World::new();
        // nested reads are fine; any access nested in a writer panics instead of aliasing its `&mut`
        assert!(with_world_rts(&sim_world.shared, |a| with_world_rts(&sim_world.shared, |b| a.mNumPlayers
            == b.mNumPlayers)));
        assert!(panics(|| with_world_rts_mut(&sim_world.shared, |_| {
            world_rts(&sim_world.shared);
        })));
        assert!(panics(|| with_world_fields_mut(&sim_world.shared, |_| with_world_fields_mut(
            &sim_world.shared,
            |_| ()
        ))));
        assert!(panics(|| with_world_fields(&sim_world.shared, |_| with_world_fields_mut(&sim_world.shared, |_| ()))));
        // the two records are disjoint members: a writer of one may read the other
        let current = with_world_rts_mut(&sim_world.shared, |_| world_fields(&sim_world.shared).mCurrentPlayer);
        assert_eq!(world_fields(&sim_world.shared).mCurrentPlayer, current);
        WORLD_RTS_HELD.with(|held| assert_eq!(held.get(), 0));
        WORLD_FIELDS_HELD.with(|held| assert_eq!(held.get(), 0));
    }

    #[test]
    fn options_records_are_borrowed_one_writer_at_a_time() {
        let record = Box::new(GameOptionsM::default());
        let o = &*record as *const GameOptionsM as usize;
        let slot = opt_slot(o, 3);
        edit_options(o, |r| r.mUnitLimit = 75);
        edit_options_player(slot, |r| r.mTeam = 2);
        assert_eq!(options(o).mUnitLimit, 75);
        assert_eq!(options_player(slot).mTeam, 2);
        assert!(with_options(o, |a| with_options(o, |b| a.mUnitLimit == b.mUnitLimit)));
        // one lock for every options record: any access nested in a writer panics, a writer inside a reader too
        assert!(std::panic::catch_unwind(|| edit_options(o, |_| options_player(slot))).is_err());
        assert!(std::panic::catch_unwind(|| with_options(o, |_| edit_options_player(slot, |_| ()))).is_err());
        assert!(std::panic::catch_unwind(|| options(0)).is_err());
        OPTIONS_HELD.with(|held| assert_eq!(held.get(), 0));
        assert_eq!(record.mPlayers[3].base.mTeam, 2);
    }

    #[test]
    fn calamity_records_are_borrowed_one_writer_at_a_time() {
        use ee_sim::tech::calamity_class::EeCalamityClassFields;
        let record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        let class = Box::new(EeCalamityClassFields::default());
        let c = &*record as *const ee_sim::world::heads::CalamityHead as usize;
        let kl = &*class as *const EeCalamityClassFields as usize;
        edit_calamity(c, |h| h.links.mClass = kl as _);
        edit_calamity_class(kl, |k| k.mClassFlags = 5);
        assert_eq!(calamity_links(c).mClass as usize, kl);
        assert_eq!(calamity_class(kl).mClassFlags, 5);
        assert!(with_calamity(c, |a| with_calamity(c, |b| a.links.mClass == b.links.mClass)));
        // one lock for the calamities and their classes: any access nested in a writer panics, a writer inside a reader too
        assert!(std::panic::catch_unwind(|| edit_calamity(c, |_| calamity_class(kl))).is_err());
        assert!(std::panic::catch_unwind(|| with_calamity(c, |_| edit_calamity_class(kl, |_| ()))).is_err());
        assert!(std::panic::catch_unwind(|| calamity_fields(0)).is_err());
        // the class's contagion functor is under the same lock
        let functor = Box::new(ee_sim::tech::contagion_functor::ContagionFunctor::default());
        let fu = &*functor as *const ee_sim::tech::contagion_functor::ContagionFunctor as usize;
        edit_contagion_functor(fu, |f| f.fields.mUpdates = 3);
        assert_eq!(contagion_functor(fu).fields.mUpdates, 3);
        assert!(std::panic::catch_unwind(|| edit_calamity(c, |_| contagion_functor(fu))).is_err());
        CALAMITIES_HELD.with(|held| assert_eq!(held.get(), 0));
        assert_eq!(class.mClassFlags, 5);
        assert_eq!(functor.fields.mUpdates, 3);
    }

    #[test]
    fn state_and_environment_records_are_borrowed_one_writer_at_a_time() {
        let state = Box::new(ee_sim::records::EeGameStateFields::default());
        let st = &*state as *const ee_sim::records::EeGameStateFields as usize;
        edit_state(st, |r| r.mNumPlayersMade = 4);
        assert_eq!(state_record(st).mNumPlayersMade, 4);
        assert!(with_state(st, |a| with_state(st, |b| a.mNumPlayersMade == b.mNumPlayersMade)));
        assert!(std::panic::catch_unwind(|| edit_state(st, |_| state_record(st))).is_err());
        assert!(std::panic::catch_unwind(|| with_state(st, |_| edit_state(st, |_| ()))).is_err());
        STATES_HELD.with(|held| assert_eq!(held.get(), 0));
        assert_eq!(state.mNumPlayersMade, 4);

        let environment = Box::new(ee_sim::records::EeEnvironmentFields::default());
        let m = &*environment as *const ee_sim::records::EeEnvironmentFields as usize;
        edit_environment(m, |e| e.mWind = 2.5);
        assert_eq!(with_environment(m, |e| e.mWind), 2.5);
        assert!(std::panic::catch_unwind(|| edit_environment(m, |_| with_environment(m, |e| e.mWind))).is_err());
        // separate families: a state edit inside an environment edit is fine
        assert_eq!(edit_environment(m, |_| state_record(st).mNumPlayersMade), 4);
        ENVIRONMENTS_HELD.with(|held| assert_eq!(held.get(), 0));
        assert_eq!(environment.mWind, 2.5);
    }

    #[test]
    fn a_states_checksum_set_is_borrowed_one_writer_at_a_time() {
        let set = Box::new(ee_base::error::checksum::ErrorChecksum::new(true));
        // a state's storage up to and including its `mChecksum` pointer
        let mut state = vec![0usize; STATE_CHECKSUM / size_of::<usize>() + 1];
        state[STATE_CHECKSUM / size_of::<usize>()] = std::ptr::from_ref(&*set).expose_provenance();
        let st = state.as_ptr().expose_provenance();
        edit_state_checksum(st, |c| c.push(b"one", 7));
        assert_eq!(with_state_checksum(st, |c| c.total()), 7);
        assert!(with_state_checksum(st, |a| with_state_checksum(st, |b| a.total() == b.total())));
        assert!(std::panic::catch_unwind(|| edit_state_checksum(st, |_| with_state_checksum(st, |_| ()))).is_err());
        // a separate family from the state records
        assert_eq!(edit_state_checksum(st, |c| with_state(st, |_| c.total())), 7);
        STATE_CHECKSUMS_HELD.with(|held| assert_eq!(held.get(), 0));
        assert_eq!(set.entries.len(), 1);
    }

    #[test]
    fn symbols_and_counts() {
        assert_eq!(OBJECTS.len(), 16);
        for retired in ["gAmbientSoundManager", "gGraphicsThreadName", "gDataPreLoadingThreadName"] {
            assert!(!OBJECTS.iter().any(|o| o.0 == retired));
        }
        assert!(!OBJECTS.iter().any(|o| o.0 == "gWorld"));
        assert!(!OBJECTS.iter().any(|o| o.0 == "gMultiplayerString"));
        assert_eq!(REFS.len(), 19);
        assert!(REFS.iter().all(|r| r.0 != "gGameStateIsMultiplayer"));
        let mut names: Vec<_> = OBJECTS.iter().map(|o| o.0).chain(REFS.iter().map(|r| r.0)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), OBJECTS.len() + REFS.len());
    }

    #[test]
    fn references_point_into_their_objects() {
        assert_eq!(PREFS_SETTINGS + SET_PLAYER_NAME, pref!(mPlayerName));
        assert!(core::mem::size_of::<PathManagerM>() <= core::mem::size_of_val(&gPathManager));
        assert_eq!(LoadName::SavedGame.slot() - prefs(), pref!(mLastGameFile));
        assert_eq!(LoadName::Scenario.slot() - prefs(), pref!(mLastScenarioFile));
        assert_ne!(LoadName::SavedGame.slot(), LoadName::Scenario.slot());
        assert_ne!(settings_addr(), default_settings());
        for (name, object, offset, _) in REFS {
            let (_, size) = OBJECTS.iter().find(|(key, _)| key == object).unwrap();
            assert!(*offset < *size * EE_GAME_STORAGE_FACTOR, "{name} exceeds {object}");
        }
        assert_eq!(core::mem::align_of::<Storage<8>>(), 16);
        assert_eq!(kSaveGameMinorVersion, 287);
    }

    type Layout = std::collections::HashMap<String, (u64, std::collections::HashMap<String, u64>)>;

    /// layout.json (`{"class": {"fields": {"path": offset, ...}, "size": n}, ...}`, one key per line) -> class ->
    /// (size, fields).
    fn parse_layout(text: &str) -> Layout {
        let mut layout = Layout::new();
        let mut class: Option<String> = None;
        let mut fields = std::collections::HashMap::new();
        let key = |line: &str| {
            line.strip_prefix('"').and_then(|l| l.rsplit_once("\": ")).map(|(k, v)| (k.to_string(), v.to_string()))
        };
        for line in text.lines() {
            let Some((k, v)) = key(line.trim()) else { continue };
            if v == "{" && k != "fields" {
                class = Some(k);
                fields = std::collections::HashMap::new();
            } else if k == "size" {
                if let Some(c) = class.take() {
                    layout.insert(c, (v.trim_end_matches(',').parse().unwrap_or(0), std::mem::take(&mut fields)));
                }
            } else if let Ok(n) = v.trim_end_matches(',').parse() {
                fields.insert(k, n);
            }
        }
        layout
    }

    // A standalone player and a slot in the options array use the same field accessors.
    // The optional computer difficulty moves the aligned name from byte 40 to byte 48.
    #[test]
    fn player_slot_and_standalone_player_share_the_name_offset_and_stride() {
        use crate::gamecpp::OptPlayerObj;
        let offset = opt_slot_name(0, 1) - opt_slot(0, 1);
        assert_eq!(offset, 48);
        assert_eq!(offset, offset_of!(OptPlayerObj, name));
        assert_eq!(opt_slot(0, 2) - opt_slot(0, 1), core::mem::size_of::<OptPlayerObj>());
    }

    /// The Windows build's record layouts (tools/harness/layout_gen.py: build/clang/layout.json), when a build left
    /// them: every reference's offset, and every object's size within its storage.
    #[test]
    fn offsets_match_the_build_layout() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/clang/layout.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("{}: no build layout, not checked", path.display());
            return;
        };
        let layout = parse_layout(&text);
        let field = |class: &str, path: &str| -> Option<u64> {
            let fields = &layout.get(class)?.1;
            // (an empty member prefixed its successors' names with "(empty)." until layout_gen.py's depth fix, LLE/UI
            // round 2)
            fields.get(path).or_else(|| fields.get(&format!("(empty).{path}"))).copied()
        };
        let size = |class: &str| layout.get(class).map(|r| r.0).unwrap_or_else(|| panic!("{class}: no record"));
        if !cfg!(windows) {
            return; // the layouts are the Windows build's
        }
        for (name, object, offset, path) in REFS {
            let class = class_of(object);
            if !layout.contains_key(class) {
                continue; // class is now 100% Rust-owned (header deleted)
            }
            assert_eq!(field(class, path), Some(*offset as u64), "{name}: {class}.{path}");
        }
        for (name, bytes) in OBJECTS {
            let class = class_of(name);
            // (EE_CONSTRUCT_GLOBAL's static_assert checks every size; the dump sees most of the classes)
            let Some(&(real, _)) = layout.get(class) else { continue };
            assert!(real as usize <= bytes * EE_GAME_STORAGE_FACTOR, "{name}: {class} is {real} bytes");
        }
        for (class, bytes) in [("UString", EE_GAME_SIZE_gSavedGameExtension), ("UWideString", EE_GAME_SIZE_gU52A280)] {
            if layout.contains_key(class) {
                assert_eq!(size(class), bytes as u64, "{class}");
            }
        }
        if layout.contains_key("EEGameOptions") {
            assert_eq!(size("EEGameOptions"), core::mem::size_of::<GameOptionsM>() as u64);
            assert_eq!(field("EEGameOptions", "mPlayers"), Some((opt_slot(0, 0)) as u64));
            assert_eq!(field("EEGameOptions", "mLock"), Some(OPT_LOCK as u64));
        }
        if layout.contains_key("EEGameState") {
            assert_eq!(field("EEGameState", "mChecksum"), Some(STATE_CHECKSUM as u64));
            assert_eq!(field("EEGameState", "mGameOptions"), Some(STATE_OPTIONS as u64));
        }
        if layout.contains_key("EEWorld") {
            // WorldM ends after the camera. Older layouts also include the
            // vote now owned by the simulation, after all referenced fields.
            let prefix = field("EEWorld", "mVoting").unwrap_or_else(|| size("EEWorld"));
            assert_eq!(
                prefix.next_multiple_of(core::mem::align_of::<WorldM>() as u64),
                core::mem::size_of::<WorldM>() as u64
            );
            assert_eq!(field("EEWorld", "mGameOptions"), Some(offset_of!(WorldM, mGameOptions) as u64));
            assert_eq!(field("EEWorld", "mLobbyOptions"), Some(offset_of!(WorldM, mLobbyOptions) as u64));
            assert_eq!(field("EEWorld", "mCameraControl"), Some(offset_of!(WorldM, reserved_camera) as u64));
        }
        if layout.contains_key("EEGameSettings") {
            assert_eq!(field("EEGameSettings", "mWonNetPassword"), Some(SET_WON_NET_PASSWORD as u64));
            assert_eq!(field("EEGameSettings", "mGameOptions.mMapType"), Some(SET_MAP_TYPE as u64));
            assert_eq!(field("EEGamePreferences", "mSettings"), Some(PREFS_SETTINGS as u64));
            assert_eq!(size("EEGameSettings"), core::mem::size_of::<GameSettingsM>() as u64);
        }
    }
}
