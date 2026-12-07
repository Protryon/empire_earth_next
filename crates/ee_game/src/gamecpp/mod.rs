//! The game's own bodies in Rust over the C++ objects (game core lane, round 7): each C++ call or member a body makes
//! is one host operation ([`EeGameCpp`]), answered by a one-statement case of `ee_gamecpp` / `ee_gamecpp_f`
//! (`src/Empire Earth/Empire Earth/Empire Earth.cpp`; EEGameOps.cpp until game core round 25, whose cases
//! went to Rust: gameops_direct.rs). The pattern of the EE-SIM driver's hosts (`sim_driver::sim_ops`):
//! `p` the object, `a` the integer (and pointer) arguments, `f` the float arguments; a pointer is answered as an
//! integer, a float by `ee_gamecpp_f`.
//!
//! Plain members are read and written in place through the C++ classes' Rust records (`EeUnitsUnitFields`,
//! `EeCalamityFields`, ...: one case answers the base's address). The GE value types cross as their Rust mirrors
//! (`Ge3DPoint`, `GeTransformation`: the C++ casts the pointer back), and their algorithms are ee_base's, the ones the
//! C++ inlines forward to.
//!
//! Every C++ call that writes a capture record is made from Rust in the order the C++ made it.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

pub mod calamity;
pub mod calamity_capture;
pub mod calamity_objects;
pub mod editor_actions_host;
pub mod game_actions_cpp_host;
pub(crate) mod gameops_direct;
mod gfxops_direct;
pub mod graphics;
pub mod message;
pub mod startup;
pub mod state;
pub mod unit_ai_host;
pub mod unit_class_host;
pub mod unit_complex_host;
pub mod world;

// ---- round 9, lane A: the render objects (EERenderObject.cpp, the Graphics Thread's units)
pub mod picker;
pub mod render_object;
//
//

// ---- round 9, lane B: the effects' host and the map (EEEffectHost.cpp, Map)
pub mod calamity_hosts;
pub mod effect_host;
pub mod map;
pub mod minimap;
pub mod pm_host;
pub mod tile;
//
//

// ---- round 9, lane C: the persistent helpers (Persistent)
pub mod persist_parts;
pub mod persist_save;
pub mod persist_world;
pub mod persistent;
pub mod player_alloc;
pub mod player_hosts;
pub mod records;
//
//

// ---- round 9, lane D: the session, the civilization builder and the tech tree (Communications, Civ Builder, Tech Tree)
pub mod server;
pub mod sim_calls;
//
//

// ---- round 9, lane E: the entry points, the start screen, the fixture's host (Empire Earth)
pub mod entry;
pub(crate) mod unit_objs;
//
//

// ---- round 10, lane A: the Graphics Thread (EEGraphics.cpp's RenderTo, EEROUnits.cpp and the other draw units)
pub mod render_to;
pub mod ro_units;
pub mod ro_views;
//

// ---- round 10, lane B: the Database, the Tech Tree's loads and copies, Persistent
pub mod db_media;
pub mod db_text;
pub mod tech_capture;
//
//

// ---- round 10, lane C: Communications, the Civilization Builder's area effects and captures, Calamities, Map
pub mod mrecord;
pub mod msg_capture;
//
//

// ---- round 10, lane D: the Empire Earth directory's managers and utilities
pub mod camera_host;
pub mod cheats;
pub(crate) mod rmap_host;
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod scenario_host;
#[cfg(not(test))]
pub(crate) mod scenario_world;
pub mod utilities;
pub mod weather;
//
//

// ---- round 10, lane E: the entry, the start screen, the test drivers
/// cbindgen:ignore
pub mod saved_games;
/// cbindgen:ignore
pub mod start_screen;
/// cbindgen:ignore
pub mod world_stats;
//
//

// ---- round 11, lane A: the Graphics Thread and the Map
pub mod fx_world;
pub mod map_more;
pub mod ro_lists;
pub mod ro_misc;
pub mod ro_raster;
pub mod unit_gfx;
pub mod unit_map;
pub mod unit_media;
//
//

// ---- round 11, lane B: the Empire Earth directory's managers, the camera, the app captures
pub mod ambient_io;
pub(crate) mod app_direct;
#[cfg(not(test))]
pub(crate) mod app_direct_ops;
pub mod camera_io;
pub mod music_io;
pub mod options;
pub mod preferences;
pub mod stats_capture;
pub mod stats_history;
//
//

// ---- round 11, lane C: Communications, Calamities, Database, Tech Tree, Persistent
pub mod calamity_io;
pub mod msg_host;
pub mod msg_objs;
pub mod net;
pub mod persist_text;
pub mod session_objs;
// ---- game core round 24: the messages' strings and chat lines (were EEMessage.cpp's cases)
pub mod msg_direct;
pub mod server_direct;
pub mod wstr;
//
//

// ---- round 11, lane E: the test drivers, the entry, the world
//
//

// ---- round 12, fork A: the Graphics Thread and the Map (EECore11OpA)
#[cfg(test)]
mod cpp_consts_tests;
//
//

// ---- round 12, fork B: Player, Physics Thread, Data Pre-Loading, Campaign, Random Map (EECore11OpE)
//
//

// ---- round 12, fork C: Communications, Calamities, Database, Tech Tree, Persistent (EECore11OpC)
//
//

// ---- round 12, fork D: the Empire Earth directory (EECore11OpB)
//
/// cbindgen:ignore
pub mod globals;
pub mod posix_main;
pub mod teams;
/// cbindgen:ignore
pub mod window_pump;
//

// ---- round 13, fork A: the Empire Earth directory's start-up, globals and managers (EEStartupOp)
//
pub mod global_objects;
//

// ---- round 13, fork B: the world, the game state, Physics Thread, Player, Random Map, Campaign, Data Pre-Loading (EECore11OpE)
//
//

// ---- round 13, fork C: the test drivers, the actions, the Graphics Thread and the Map (EECore9OpA)
//
pub mod rast;
//

// ---- round 13, fork D: Communications, Persistent, Database, Tech Tree, Calamities, Civilization Builder (EECore11OpC2)
//
//

use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// The host operations. Each names the C++ it runs (see Empire Earth.cpp for the exact call).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGameCpp {
    // ---- the world's bodies (world.rs): EEWorld (p the world), the game state (St: p the EEGameState), the
    // players, the units, the managers and globals they call
    CampaignProgressDelete = 1,
    CampaignProgressNew,
    CampaignRestoreCivilization,
    GraphicsReleaseScene,
    HumanGetName,
    HumanSetName,
    MemFileDelete,
    MemFileNew,
    MemFileRewind,
    MiniMapDelete,
    MusicSetIntensity,
    OptionsPlayerDelete,
    OptionsPlayerNew,
    PickerLock,
    PickerUnlock,
    PlAddPendingUnits,
    PlCivSetName,
    PlLoadButtons,
    PlUnloadClassButtons,
    PlUnloadClassMedia,
    PlUpgradeLoadMedia,
    PlUpgradeUnloadMedia,
    // the player's C++ callees (player_hosts.rs; player/tech round 13)
    SoundObjectLoad,
    SoundObjectUnload,
    StPlayerIsLocalName,
    StrFree,
    StrNew,
    TechApplySaved,
    UiEditorClearSelection,
    UiEditorForm,
    WCreateInfluenceTable,
    WCreateMiniMap,
    WDeleteInfluence,
    WDeleteScenario,
    WOptionsPlayerColorFix,
    WOptionsPlayerGet,
    WOptionsPlayerSet,
    WSetEffectManager,
    WSetMap,
    // ---- the calamity objects' bodies (calamity_objects.rs): EECalamity, EECalamityManager (Mgr), EECalamityClass,
    // the contagion functors (Fn), the cast tests' host
    // ---- the calamity capture's (calamity_capture.rs, TEST ONLY)
    // ---- the game state's bodies (state.rs; EEGameState.cpp's EEGameStateOp): St the state, Opt an
    // EEGameOptions*, OptPlayer an EEGameOptionsPlayer*
    StDeleteMap,
    StDeleteScenario,
    StDeleteEffects,
    StDeleteEnvironment,
    StNewEmptyMap,
    StNewScenarioManager,
    StNewEffectManager,
    StNewEnvironmentManager,
    OptPlayer,
    OptPlayerAssign,
    ArchiveNew,
    ArchiveDelete,
    ArchiveSet,
    DataPathFindFile,
    FileSpecNew,
    FileSpecSetVolumeStartup,
    FileSpecSetStartupData,
    CampaignNew,
    CampaignDelete,
    RulesSpeedFactor,
    // ---- the message bodies (message.rs; Empire Earth.cpp EEGameStateOp: were EEMessage.cpp EEMessageOp)

    // ---- the start-up and shutdown (startup.rs; Empire Earth.cpp's EEStartupOp)
    WindowHide,
    MessageShowError,
    NewUserInterface,
    UStrNew,
    UStrFree,
    NewTextureManager,
    NewModelManager,
    WindowResize,
    RastActivateScreen,
    UStrFromW,
    FontCreate,
    FileSpecSetArchiveName,
    DataArchivePresent,
    FsPathAddArchive,
    FsPathAddDirectory,
    FileSpecSetCivilizationDir,
    RectRoundToNearest,
    ViewportSetViewRectangle,
    NewMusicManager,
    NewGraphics,
    NewDataPreLoading,
    ScreenModeCount,
    ScreenCurrentMode,
    ScreenMode,
    ScreenSetMode,
    WindowClientOrigin,
    WindowHeight,
    RastPrimaryClear,
    RastSecondaryClear,
    DebugVideoModeChanged,
    MusicStop,
    CommDeleteDetached,
    WindowRaise,
    ScreenReleaseWindow,
    DeleteGameWindow,
    DeleteTextureManager,
    DeleteModelManager,
    CommDelete,
    PreloadShutdown,
    PreloadDelete,
    GfxShutdown,
    GfxDelete,
    MusicManagerDelete,
    UserInterfaceDelete,
    ScreenCapture,
    GfxSetSecondarySurface,
    MouseSetWindowBounds,
    MousePointerPostSurface,
    GeInitialize,
    RasterizerIsPreferred,
    PrefSetRasterizerName,
    Screen32BitDevice,
    Screen32BitTexture,
    GameSizeFromPreferences,
    ScreenDesktopRect,
    DisplayLogicalSize,
    CreateGameWindow,
    WindowSetFixedSize,
    WindowTextInputStart,
    ScreenCurrentModeIndex,
    StrFormatMusicFolder,
    FileSpecIsDirectory,
    FileSpecCreateDirectory,
    FileSpecSetUserCivilizationsDir,
    GfxEffectsSortMedia,
    NewMouse,
    MouseSetPositionXY,
    MouseSetSensitivityPref,
    NewUIManager,
    UiSetBorderColors,
    DeleteCheatCodes,
    DeleteArtificialIntelligence,
    DeleteUIManager,
    DeleteMouse,
    // ---- the graphics thread object (graphics.rs)
    UiCurrentFormPresent,
    UiRedrawAll,
    UiLockForCopy,
    WorldReadLock,
    WorldWriteLock,
    WorldReadUnlock,
    UiUnlockForCopy,
    WorldWriteUnlock,
    FileSpecCreate,
    //
    // ---- round 9, lane A (EECore9OpA's cases)
    // the unit picker (picker.rs; EEUnitPicker.cpp's EEPickerOp)
    PkCapacity,
    PkCount,
    PkEntry,
    PkEntryAssignPhysical,
    PkEntryId,
    PkEntryReleaseModel,
    PkEntrySetFrame0,
    PkEntrySetId,
    PkEntrySetLocation,
    PkEntrySetModel,
    PkEntrySetScale,
    PkEntryUnit,
    PkFogAttributes,
    PkLock,
    PkMainCameraInverse,
    PkPixelSize,
    PkTakeView,
    PkUnlock,
    // the render objects (render_object.rs; EERenderObject.cpp)
    RoPlayerId,
    RoViewedUnitId,
    RoSelectedViewedUnitId,
    RoCxFrame,
    GobjLoadMedia,
    GobjUnloadMedia,
    RoAmbientColor,
    RoCollisionSphereMode,
    RoComplexIsFoundation,
    RoComplexLocation,
    RoEditorDrawText,
    RoEditorSelectUnits,
    RoFogColor,
    RoGeLineDelete,
    RoGeLineDraw,
    RoGeLineEnd,
    RoGeLineNew,
    RoGeLineOpacity,
    RoGeLineStart,
    RoGhostLock,
    RoGhostUnlock,
    RoGobjFrameCount,
    RoGobjModel,
    RoGobjShadowTexture,
    RoGobjTexture,
    RoHideAllBackgrounds,
    RoLightAttenuation0,
    RoLightAttenuation1,
    RoLightAttenuation2,
    RoLightColor,
    RoLightDirection,
    RoLightIntensity,
    RoLightStyle,
    RoLoadTexture,
    RoMainGameDrawText,
    RoNewBitmap,
    RoNodeUnitIsTree,
    RoOrthographic,
    RoSelectionRectangle,
    RoRastAddLight,
    RoRastUpdateLight,
    RoSceneFade,
    RoSelectionIsDrawn,
    RoShowAllBackgrounds,
    RoSunDirection,
    RoTextDelete,
    RoTextNew,
    RoTextSetCentred,
    RoTextSetColor,
    RoTextSetLocation,
    RoTextSetText,
    RoTextSetTransparent,
    RoUnitComplexIsFoundation,
    RoUnitHitPoints,
    RoUnitId,
    RoUnitIsObstacle,
    RoUnitIsTree,
    RoStatsName,
    RoUnitNextPart,
    RoUnitPhysicalFrame,
    RoUnitPhysicalScale,
    RoUnitTileSize,
    RoUnitTint,
    //
    //
    //
    // ---- round 9, lane B (EECore9OpB's cases)
    FxTileTerrainType,
    FxWorldPlacedEffect,
    FxTerrainColor,
    FxVertexNormal,
    FxComputeSound,
    FxPlayAnimationSound,
    FxPlayNodeNamed,
    FxSoundStop,
    FxSoundObjectUnload,
    FxSoundObjectLoad,
    FxGatePart,
    FxDynComplex,
    FxIsFoundation,
    FxUnitTile,
    FxDoppelgangerGet,
    FxHasDoppelganger,
    FxGeffLinked1TagKind,
    FxQueueGoalCount,
    FxQueueGoalAt,
    FxQueueGoalGetAt,
    FxLocationGoalCast,
    FxLoadGarrisonCast,
    FxAttackUnitCast,
    FxGoalForcedMove,
    FxGoalAutoWaypoint,
    FxGoalLocation,
    FxGoalLoadContainer,
    FxGoalAttackTarget,
    FxCxIsCloaked,
    FxUnMaxHitPoints,
    FxTileVisibleTo,
    FxTileSeenBy,
    FxPlIsAlly,
    FxGroupUnit,
    FxVisibleBottomLeft,
    FxVisibleDimensions,
    FxTagPoints,
    FxModelTagList,
    FxTagCount,
    FxWeaponPoint,
    FxCreateSurface,
    FxFindTexture,
    FxSurfaceLoadPng,
    FxFileSpecDelete,
    FxSurfaceLock,
    FxSurfaceMemory,
    FxSurfaceBytesPerRow,
    FxSurfaceUnlock,
    FxCreateVolcanoModel,
    FxModelReference,
    FxMaterialPolygonStart,
    FxMaterialPolygonLength,
    FxMaterialVertexStart,
    FxMaterialVertexLength,
    FxStoreMesh,
    FxModelComputeNormals,
    FxModelComputeBounds,
    FxModelSetPostTransform,
    FxModelPrepare,
    FxModelCenter,
    FxModelSetTexture,
    FxMemoryLength,
    FxMemoryData,
    MpViewHalfWidth,
    MpViewXCenter,
    MpViewYCenter,
    MpViewFrontClip,
    MpViewRearClip,
    //
    //
    //
    // ---- round 9, lane C (EECore9OpC's cases: all Rust's since player/tech round 13, EESaveLoad.cpp gone)
    //
    //
    //
    // ---- round 9, lane D (EECore9OpD's cases)
    // the session host's C++ objects (server.rs; Empire Earth.cpp's EEGameStateOp since EEServer.cpp went)
    //
    //
    // the client's bodies (server.rs; EEClient.cpp's EECore9OpD3)
    // the tech tree's host (tech_tree host.rs; EETechTree.cpp's EECore9OpD6, EETechTreeNode.cpp's EECore9OpD7)
    //
    // ---- round 9, lane E (were EECore9OpE's cases; now EEStartupOp's)
    // the entry wiring (entry.rs; Empire Earth.cpp's EEStartupOp, EECommandLine.cpp's EECommandLineOp)
    EntryNewClient,
    EntryClientStartThreads,
    EntryDeleteCommunicationsKeep,
    EntryDereferenceEvent,
    EntryPostAction,
    EntryOptionsWriteLock,
    EntryOptionsWriteUnlock,
    EntryNewServer,
    //
    // ---- round 10, lane A (EECore10OpA's cases)
    // EEGraphics.cpp (render_to.rs), EEROUnits.cpp (ro_units.rs), EERenderSnapshot.cpp and EEMouse.cpp (ro_views.rs)
    GsShadowModel,
    GsShadowTexture,
    GuCurrentViewedUnit,
    GuGroupFirstUnit,
    GuTargetHeight,
    GuTargetWidth,
    RtCreateSurface,
    RtMeshFrontPlane,
    RtMeshLeftPlane,
    RtSetViewportOrthoRectangle,
    RtTargetPixelDepth,
    RtTargetPixelFormat,
    RtViewportOrthoRectangle,
    RtViewportViewRectangle,
    RuBarDelete,
    RuBarNew,
    RuBarPresent,
    RuBarSetColors,
    RuBarSetRect,
    RuLineColor,
    RuLineCoordinates,
    RuLineEnd,
    RuLineInitColor,
    RuLineInitCoordinates,
    RuLineInitTexture,
    RuLineStart,
    RuLinesDelete,
    RuLinesDraw,
    RuLinesNew,
    RuTextFont12,
    RuTextFont16,
    RuTextHeight,
    RuTextNew,
    RuWindowHeight,
    RuWindowWidth,
    SnBrushHighlightShown,
    SnBrushRectangle,
    SnEditorPresent,
    // ---- round 10, lane B (EECore10OpB's cases)
    //
    // ---- round 10, lane C (EECore10OpC's cases)
    // the captures' C++ reads (civ_capture.rs, msg_capture.rs; EECivCapture.cpp, EEMessageCapture.cpp)
    // and the messages' records (mrecord.rs; EEMessageCapture.cpp)
    //
    // ---- round 10, lane D (EECore10OpD's cases)
    // EEGameUtilities.cpp (utilities.rs)
    DuDebugOut,
    // EEEMStorm.cpp (weather.rs)
    // EEEnvironmentManager.cpp (weather.rs)
    // EECheatCodes.cpp (cheats.rs)
    // EECivilization.cpp (civilization.rs)
    // EEVCWonder.cpp (civilization.rs)
    // EECameraControl.cpp (camera_host.rs)
    DkModelHeight,
    //
    // ---- round 10, lane E (were EECore10OpE's and EECore10OpE2's)
    // the start screen (start_screen.rs; PrefFullScreen)
    // update_saved_games (saved_games.rs; EECommandLine.cpp's EECommandLineOp)
    // EEWorld::RecordStatistics (world_stats.rs; EEWorld.cpp's EECore10OpE3)
    //
    // ---- round 11, lane A (EECore11OpA's cases)
    FwGeffRef,
    FwGeffDeref,
    FwGeffLoad,
    FwGeffUnload,
    FwGeffMedia,
    FwModelDeref,
    FwMediaLoad,
    FwMediaUnload,
    FwViewport,
    FwDoppelgangerAny,
    FwTileBlocked,
    FwAreaEffect,
    FwGlowRows,
    FwManagerRust,
    FwMemoryNew,
    FwMemoryRewind,
    FwMemoryDelete,
    FwReadU32,
    FwReadI32,
    FwWriteU32,
    FwWriteI32,
    PzViewport,
    PzOrthographic,
    PzShowHidden,
    PzEntries,
    PzPlanesNew,
    PzPlanesDelete,
    PzPlanesData,
    PzFrustumPlanes,
    PzCreateLock,
    PzSetCapacity,
    PzNewEntries,
    PzSetOrthographic,
    PzSetShowHidden,
    RrModelDraw,
    RrCreateModel,
    RrCreateSubModel,
    RrDrawSky,
    RrTexture32,
    RrPhysicalFrame,
    RrPhysicalScale,
    RrBarDraw,
    OvSetSpeed,
    OvSetModel,
    OvModelName,
    //
    // ---- round 11, lane B (EECore11OpB's cases)
    // EEPreferences.cpp (preferences.rs)
    // EEGameOptions.cpp (options.rs)
    // EECameraControl.cpp (camera_io.rs; the cases in EECore10OpD7)
    // EEAmbientSoundManager.cpp (ambient_io.rs)
    // EEMusicManager.cpp (music_io.rs)
    // EEGameLog.cpp (game_log.rs)
    // EEEnvironmentManager.cpp (weather.rs' ee_gamecpp_env_init; the cases in EECore10OpD3)
    // EEAppCaptureWorld.cpp (stats_capture.rs)
    //
    // ---- round 11, lane C (EECore11OpC's cases)
    //
    // ---- round 11, lane E (EECore11OpE's cases)
    //
    // ---- round 12, fork A (EECore11OpA's cases)
    //
    // ---- round 12, fork B (EECore11OpE's cases)
    //
    // ---- round 12, fork C (EECore11OpC's cases)
    //
    // ---- round 12, fork D (EECore11OpB's cases)
    //
    //
    // ---- round 13, fork A (EEStartupOp's cases)
    //
    // ---- round 13, fork B (EECore11OpE's cases)
    //
    // ---- round 13, fork C (EECore9OpA's cases)
    //
    // ---- round 13, fork D (EECore11OpC2's cases)
    //
    // ---- round 14, fork B (EEStartupOp's cases)
    // ---- round 14, fork C (EERoViewsOp's cases)
}

pub use EeGameCpp as O;

/// An object as the host passes it (a C++ pointer; 0 is NULL).
pub type P = usize;

/// Player `pl`'s `mColor` (red, green, blue; its `EeUnitsPlayerObjects` record).
pub fn pcolor(pl: P) -> [f32; 3] {
    let c = pobj(pl).mColor;
    [c.red, c.green, c.blue]
}

/// Player `pl`'s pointer members in place (`EeUnitsPlayerObjects`, a base of `EEPlayer`: ee_sim player_objects.rs).
pub fn pobj<'a>(pl: P) -> &'a mut ee_sim::units::player_objects::EeUnitsPlayerObjects {
    // SAFETY: a live player (an `EEPlayer*` the caller holds), read or written in place on the thread that owns it
    unsafe { &mut *ee_sim::world::player_fields::objects_of(pl as u64) }
}

/// Computer player `cp`'s record (`EeCpFields`), read or written in place (`cp` a live `EEComputerPlayer*`).
pub fn cpf<'a>(cp: P) -> &'a mut ee_sim::cp::fields::EeCpFields {
    // SAFETY: a live computer player the caller holds, on the thread that owns it
    unsafe { &mut *records::cp_fields(cp) }
}

/// Computer player `cp`'s pointer members and engine (`EeCpObjects`), read or written in place.
pub fn cpo<'a>(cp: P) -> &'a mut ee_sim::cp::objects::EeCpObjects {
    // SAFETY: as `cpf`
    unsafe { &mut *ee_sim::cp::objects::objects_of(cp as u64) }
}

fn args(a: &[i64], f: &[f32]) -> ([i64; 8], [f32; 8]) {
    let mut ai = [0i64; 8];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 8];
    fi[..f.len()].copy_from_slice(f);
    (ai, fi)
}

/// An operation with integer arguments.
/// `EEUnit::Reference()` on a unit (its head's counter; were EEContagionManager.cpp's `CgUnitReference`).
pub(crate) fn unit_reference(u: P) {
    // SAFETY: the callers hand live units
    ee_sim::units::cu_fwd_view::unit_reference(u as u64)
}

/// `EEUnit::Dereference()` on a unit (the count down, or its `LastDereference`; were `CgUnitDereference`).
pub(crate) fn unit_dereference(u: P) {
    // SAFETY: as `unit_reference`
    ee_sim::units::cu_fwd_view::unit_dereference(u as u64)
}

/// Releases a `UReferenceCounter`-backed object (`Dereference()`).
pub(crate) fn release_counted(p: P) {
    // SAFETY: live counted object owned by caller
    unsafe { ee_render::ge::cppobj::release(p) }
}

/// Whether unit `u` is a complex unit currently marked as a foundation.
pub(crate) fn is_foundation(u: P) -> bool {
    let cx = records::complex_of(u);
    cx != 0 && records::cx(cx).mIsFoundation
}

/// Sets player `pl`'s color and shade color from the player color table at `color_index`.
pub(crate) fn set_player_color(pl: P, color_index: usize) {
    let mut c = [0.0f32; 3];
    ee_data::tables::ee_data_player_color(color_index, 0, &mut c);
    let po = pobj(pl);
    ee_sim::units::player_rest::set_player_color(&mut po.mColor, &mut po.mShadeColor, c);
}

/// Loads graphic effect table entry `index` (`EEGraphicEffect::Load`).
pub(crate) fn gfx_effect_load(index: u32, on_demand: bool) {
    let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(index) as usize;
    if eff != 0 {
        crate::preload_media::effect_load(eff, on_demand);
    }
}

/// Unloads graphic effect table entry `index` (`EEGraphicEffect::Unload`).
pub(crate) fn gfx_effect_unload(index: u32) {
    let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(index) as usize;
    if eff != 0 {
        crate::preload_media::effect_unload(eff);
    }
}

/// Writes `bytes` to a C `FILE*` stream (`fwrite`).
pub(crate) fn fwrite_bytes(file: P, bytes: &[u8]) {
    if file != 0 && !bytes.is_empty() {
        // SAFETY: live `FILE*`
        unsafe { libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), file as *mut libc::FILE) };
    }
}

/// C++ `std::vector<T>`-compatible three-pointer buffer shared with `ee_sim` tile/unit helpers.
#[repr(C)]
pub(crate) struct PtrVec<T> {
    begin: *mut T,
    end: *mut T,
    cap_end: *mut T,
}

impl<T: Copy> PtrVec<T> {
    pub(crate) fn new() -> Self {
        Self { begin: core::ptr::null_mut(), end: core::ptr::null_mut(), cap_end: core::ptr::null_mut() }
    }

    pub(crate) unsafe fn with_vec<R>(&mut self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
        let mut v = if self.begin.is_null() {
            Vec::new()
        } else {
            let len = self.end.offset_from(self.begin) as usize;
            let cap = self.cap_end.offset_from(self.begin) as usize;
            Vec::from_raw_parts(self.begin, len, cap)
        };
        let r = f(&mut v);
        let mut v = core::mem::ManuallyDrop::new(v);
        if v.capacity() == 0 {
            self.begin = core::ptr::null_mut();
            self.end = core::ptr::null_mut();
            self.cap_end = core::ptr::null_mut();
        } else {
            self.begin = v.as_mut_ptr();
            self.end = self.begin.add(v.len());
            self.cap_end = self.begin.add(v.capacity());
        }
        r
    }

    pub(crate) fn clear(&mut self) {
        // SAFETY: `self` owns its backing buffer
        unsafe { self.with_vec(|v| v.clear()) };
    }

    #[cfg(not(test))]
    pub(crate) fn assign(&mut self, src: &[T]) {
        // SAFETY: `self` owns its backing buffer
        unsafe {
            self.with_vec(|v| {
                v.clear();
                v.extend_from_slice(src);
            });
        }
    }

    pub(crate) fn as_slice(&self) -> &[T] {
        if self.begin.is_null() || self.end <= self.begin {
            &[]
        } else {
            // SAFETY: `begin..end` is initialized and owned by `self`
            unsafe { core::slice::from_raw_parts(self.begin, self.end.offset_from(self.begin) as usize) }
        }
    }
}

impl<T> Drop for PtrVec<T> {
    fn drop(&mut self) {
        if !self.begin.is_null() {
            // SAFETY: owned by `with_vec`
            unsafe {
                let len = self.end.offset_from(self.begin) as usize;
                let cap = self.cap_end.offset_from(self.begin) as usize;
                drop(Vec::from_raw_parts(self.begin, len, cap));
            }
        }
    }
}

/// `fputs(text, file)` on a C stream of the dumps (were `C11CgText`).
pub(crate) fn crt_fputs(file: P, text: *const std::ffi::c_char) {
    extern "C" {
        fn fputs(text: *const std::ffi::c_char, file: *mut std::ffi::c_void) -> std::ffi::c_int;
    }
    // SAFETY: a NUL-terminated text and the caller's open `FILE*`
    unsafe { fputs(text, file as *mut std::ffi::c_void) };
}

/// `gPhysics->mRandom.Generate()` (were `C11CgRandom`): the physics' generator at the layout's offset.
pub(crate) fn physics_random() -> f32 {
    let at = core::mem::offset_of!(crate::physics::EePhysicsObject, random);
    // SAFETY: the live physics (the callers run on the physics thread or under the world) and its URandom member
    unsafe {
        ee_base::random::ee_urandom_generate((globals::get!(gPhysics) as usize + at) as *mut ee_base::random::EeURandom)
    }
}

pub fn h(op: O, p: P, a: &[i64]) -> i64 {
    hf(op, p, a, &[])
}

/// An operation with integer and float arguments.
pub fn hf(op: O, p: P, a: &[i64], f: &[f32]) -> i64 {
    let (ai, fi) = args(a, f);
    if let Some(v) = gameops_direct::counted(op, p) {
        return v;
    }
    if let Some(v) = gfxops_direct::int(op, p, &ai, &fi) {
        return v;
    }
    #[cfg(not(test))]
    if let Some(v) = app_direct_ops::int(op, p, &ai, &fi) {
        return v;
    }
    #[cfg(test)]
    panic!("no C++ in the tests ({op:?})");
    #[cfg(not(test))]
    panic!("unhandled EeGameCpp op {op:?}")
}

/// An operation answering a pointer.
/// `&player->mName` (its `UWideString` handle in the record `EeUnitsPlayerNames`; 0 for no player).
pub fn player_name(pl: P) -> P {
    if pl == 0 {
        return 0;
    }
    // SAFETY: a live player's record (an address, not a read)
    unsafe { std::ptr::addr_of!((*ee_sim::units::player_objects::names_of(pl as u64)).mName) as P }
}

pub fn hp(op: O, p: P, a: &[i64]) -> P {
    h(op, p, a) as P
}

/// An operation answering a float (a C++ float, widened).
pub fn hd(op: O, p: P, a: &[i64], f: &[f32]) -> f32 {
    let (ai, _) = args(a, f);
    gfxops_direct::float(op, p, &ai).unwrap_or_else(|| panic!("unhandled float op {op:?}")) as f32
}

/// A pointer to a Rust value the C++ reads or writes for the call's duration (as an argument).
pub fn ptr<T>(x: &mut T) -> i64 {
    x as *mut T as usize as i64
}

/// A pointer to a Rust value the C++ only reads.
pub fn cptr<T>(x: &T) -> i64 {
    x as *const T as usize as i64
}

/// A pointer argument.
pub fn pa(p: P) -> i64 {
    p as i64
}

/// A record the C++ object derives from, by the address its cast answers (`op`).
///
/// # Safety
/// `op` answers the address of a live `T` for `p`; the caller reads or writes it before its next C++ call.
pub unsafe fn rec<T>(op: O, p: P) -> *mut T {
    hp(op, p, &[]) as *mut T
}

/// A C++ object the Rust made (its `new` op) and deletes when it goes (its `delete` op, on the object).
pub struct Owned(pub P, O);

impl Owned {
    pub fn new(make: O, delete: O) -> Owned {
        Owned(hp(make, 0, &[]), delete)
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        h(self.1, self.0, &[]);
    }
}

/// Returns a shared reference to a live `EeTsLock` handle.
pub(crate) fn ts_lock<'a>(lock: P) -> &'a ee_base::ts::EeTsLock {
    records::at_head_mut::<ee_base::ts::EeTsLock>(lock, 0)
}

/// Reads a NUL-terminated C string as bytes (empty slice for null).
pub(crate) fn cstr_bytes<'a>(p: *const std::ffi::c_char) -> &'a [u8] {
    if p.is_null() {
        b""
    } else {
        // SAFETY: caller passes a live NUL-terminated C string
        unsafe { std::ffi::CStr::from_ptr(p).to_bytes() }
    }
}

/// `((FSFileSpec*)spec)->SetFile(name)` (the spec's record, ee_base fs spec.rs).
pub(crate) fn spec_set_file(spec: P, name: *const std::ffi::c_char) {
    records::at_head_mut::<ee_base::fs::spec::EeFsSpec>(spec, 0).file.assign_bytes(cstr_bytes(name));
}

/// `spec->SetDirectory(gStartupDirectory + subdir)`.
pub(crate) fn spec_set_startup_dir(spec: P, subdir: &[u8]) {
    // SAFETY: live `FSFileSpec*` and startup path global
    unsafe {
        let startup_dir = ee_base::ustring::ee_ustring_startup_path(true) as *const ee_base::fs::spec::EeFsString;
        let mut dir = (*startup_dir).bytes().to_vec();
        dir.extend_from_slice(subdir);
        (*(spec as *mut ee_base::fs::spec::EeFsSpec)).directory.assign_bytes(&dir);
    }
}

/// `((FSFileSpec*)spec)->Delete()`.
pub(crate) fn spec_delete(spec: P) {
    ee_base::fs::CppFile(spec as *mut std::ffi::c_void).delete();
}

/// `((FSFileSpec*)spec)->Create()`.
pub(crate) fn spec_create(spec: P) {
    ee_base::fs::CppFile(spec as *mut std::ffi::c_void).create();
}

/// A transformation's position.
pub fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint::new(t.x(), t.y(), t.z())
}

/// `SetX`, `SetY`, `SetZ` of a transformation.
pub fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_pad_to_eight_and_the_positions_are_column_three() {
        let (a, f) = args(&[1, 2], &[0.5]);
        assert_eq!(a, [1, 2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(f[0], 0.5);
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, 1.0, 2.0, 3.0);
        assert_eq!(position(&t), Ge3DPoint::new(1.0, 2.0, 3.0));
        assert_eq!(t.m[3], [0.0, 0.0, 0.0, 1.0]);
        let mut x = 5i32;
        assert_eq!(ptr(&mut x) as usize, &x as *const i32 as usize);
    }

    #[test]
    #[should_panic(expected = "no C++")]
    fn a_host_call_in_a_test_is_a_bug() {
        crate::gamecpp::gameops_direct::world_addr(0, &[], &[]);
    }
}
