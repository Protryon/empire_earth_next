//! The game's own bodies in Rust over the C++ objects (game core lane, round 7): each C++ call or member a body makes
//! is one host operation ([`EeGameCpp`]), answered by a one-statement case of `ee_gamecpp` / `ee_gamecpp_f`
//! (`src/Empire Earth/Empire Earth/EEGameOps.cpp`). The pattern of the EE-SIM driver's hosts (`sim_driver::sim_ops`):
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
pub mod graphics;
pub mod message;
pub mod startup;
pub mod state;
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
pub mod tile;
//
//

// ---- round 9, lane C: the persistent helpers (Persistent)
pub mod persist_parts;
pub mod persist_save;
pub mod persist_world;
pub mod persistent;
pub mod records;
//
//

// ---- round 9, lane D: the session, the civilization builder and the tech tree (Communications, Civ Builder, Tech Tree)
pub mod server;
//
//

// ---- round 9, lane E: the entry points, the start screen, the fixture's host (Empire Earth)
pub mod entry;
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
pub mod persist_more;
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
//
//

// ---- round 11, lane B: the Empire Earth directory's managers, the camera, the app captures
pub mod ambient_io;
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

/// The host operations. Each names the C++ it runs (see EEGameOps.cpp for the exact call).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGameCpp {
    // ---- the units (p: an EEUnit*, or an EEComplexUnit* for the Cx ops)
    UnGetComplex = 1,
    UnPlayer,
    UnTileNode,
    UnPosition,
    UnGetModel,
    UnKill,
    UnTakeHit,
    UnTechNode,
    UnCastComplex,
    CxLocation,
    CxSetTransformation,
    CxClearBuildTargets,
    CxNumGoalQueues,
    CxClearGoalQueue,
    CxClearGoals,
    CxSetDisabled,
    CxStartAction,
    CxHalt,
    CxSetBuilt,
    CxSetIsTinted,
    CxTakeOffMap,
    CxSetHitPoints,
    CxSetOpenFraction,
    CxGetEffect,
    CxIsCarried,
    CxOutermostCarrier,
    CxWaypointCount,
    CxNextWaypoint,
    CxGetPathStart,
    CxDropPath,
    CxEffectHeight,
    CxSet2DPosition,
    CxU0DC,
    GroupTell,
    CxSetLauncherClass,
    CxSetOwner,
    CxSetGoal,
    CxSetVelocity,
    CxMaxVelocity,
    CxSetProjectileStart,
    CxSetLocation,
    CxSetHeight,
    CxSetFlightTime,
    CxSetOrientation,
    CxPlayEffect,
    PlayUnitEffect,
    CxSightOffHere,
    CxSightOnHere,
    CxSetSight,
    CxIsProtected,
    CxSetIsDeletable,
    CxAreaEffectsAdd,
    CxAreaEffectsRemove,
    UpdateUnitTile,
    CombatFindDrop,
    NewAttackGround,
    NewAttackUnit,
    NewCastCalamity,
    NewLocation,
    // ---- the unit classes (p: an EEUnitClass*)
    UcActionChanged,
    UcIsLandBuilding,
    UcHeightAt,
    UcGroundLocation,
    UcCreateUnit,
    UcPlayCreationEffect,
    UcLastLinkedCarrier,
    UcLastLinked,
    // ---- the players (p: an EEPlayer*)
    PlCanAfford,
    PlPay,
    PlAddWonder,
    PlRemoveWonder,
    PlDeselect,
    PlOffMapInfo,
    OffMapSetReason,
    // ---- the world, the map, the physics
    WorldAddr,
    WorldCurrentPlayer,
    MapTile,
    TileUnits,
    TileHeight,
    MeshValidTile,
    MeshZ,
    MeshGetZ,
    PhysGetRandom,
    PhysRandomRange,
    ContagionHelper,
    ContagionCreate,
    ContagionDestroyVerify,
    AeHas,
    AeCreate,
    AeRadius,
    RefDereference,
    UnitSetContains,
    ContinentOfUnit,
    ViewportInverseApply,
    Verify,
    // ---- the effects (p: an EEGraphicEffect* where one is passed) and the sounds
    EffUnit,
    EffBetweenUnits,
    EffAt,
    EffPlaced,
    EffBetween,
    EffDestroy,
    SoVolume,
    SoPlayNode,
    SoPlay,
    NodeDereference,
    SoCalamityParams,
    ModelPart0,
    GeModelRadius,
    // ---- the calamities (p: an EECalamity*, an EECalamityClass* for the Kl ops, the host for the Host ops)
    CalTile,
    KlFields,
    KlUpdateSound,
    KlPlaySound,
    HostClass,
    HostCalamity,
    HostSound,
    HostUnits,
    HostUnitAt,
    HostUnitCount,
    HostPending,
    HostSetPending,
    HostTiles,
    HostScratch,
    VecUnitsClear,
    SortTilesNear,
    CxIsColor,
    CxSetColor,
    // ---- the world's bodies (world.rs): EEWorld (p the world), the game state (St: p the EEGameState), the
    // players, the units, the managers and globals they call
    AeClearEffects,
    CalamitiesDestroy,
    CalamitiesRestore,
    CampaignProgressDelete,
    CampaignProgressNew,
    CampaignRestoreCivilization,
    CommCTsProcessed,
    CommIsServer,
    CommNumHumanPlayers,
    CommServer,
    CommSetPlayerNumber,
    ContinentBuildRegions,
    ContinentRestoreRegions,
    CpRefreshResourceCenters,
    DummyHead,
    DumpBlankLines,
    DumpLeakTitle,
    DumpLeakedUnits,
    DumpModels,
    DumpTextures,
    EffClearEffects,
    EnvFnE123D,
    EnvSetEnabled,
    GfxEffectLoad,
    GfxEffectUnload,
    GhostDelete,
    GraphicsInitialiseScene,
    GraphicsReleaseScene,
    HumanGetName,
    HumanSetName,
    InfluenceAddUnit,
    LobbyCampaignNameLength,
    LogAfterGone,
    LogSkipRemoved,
    MapFogSeen,
    MemFileDelete,
    MemFileNew,
    MemFileRewind,
    MeshDereferenceTile,
    MeshReferenceTile,
    MiniMapDelete,
    MiniMapSetViewer,
    MusicSetIntensity,
    MusicStart,
    NewCalamityHelper,
    NewComputerPlayer,
    NewHumanPlayer,
    OptionsPlayerDelete,
    OptionsPlayerNew,
    PathFreePaths,
    PathRequestPending,
    PathReset,
    PickerLock,
    PickerReset,
    PickerUnlock,
    PlAddOwnSight,
    PlAddPendingUnits,
    PlCivApplyDeferred,
    PlCivApplyLevel21,
    PlCivSetName,
    PlColorIsPlayerColor,
    PlDelete,
    PlIsHuman,
    PlLoadButtons,
    PlLoadFrom,
    PlNumPending,
    PlRefreshTownGroups,
    PlReleasePending,
    PlRemoveOwnSight,
    PlRestartTowns,
    PlSaveTo,
    PlSetHackClassNone,
    PlSetPlayerColor,
    PlSetStance,
    PlUnloadClassButtons,
    PlUnloadClassMedia,
    PlUpgradeLoadMedia,
    PlUpgradeUnloadMedia,
    PlayerShareBonus,
    RefUnitDereference,
    ReportGameLoaded,
    SaveHasTowns,
    ScenarioPrepare,
    ServerIsPaused,
    ServerPause,
    ServerUnpause,
    SightRevealScopeNew,
    SightScopeDelete,
    SoundObjectLoad,
    SoundObjectUnload,
    SoundSetMuted,
    StPlayerIsLocalName,
    StReadLock,
    StReadUnlock,
    StrComputerName,
    StrFree,
    StrNew,
    TechApplySaved,
    UcAddToRegion,
    UcAddToTile,
    UiEditorClearSelection,
    UiEditorForm,
    UiPostPauseInformation,
    UiPostUpdateBackground,
    UnIsFoundation,
    UnLink,
    UnLoadMedia,
    UnNext,
    UnSightOffHere,
    UnSightOnHere,
    UnTileNext,
    UnTilePrev,
    UpgradeHitPoints,
    UpgradeUnitType,
    VariantFactor,
    WCalamityList,
    WCampaignNameLength,
    WClearContinents,
    WCopyGameOptions,
    WCreateGhostLock,
    WCreateInfluenceTable,
    WCreateMiniMap,
    WDeleteCalamityHelper,
    WDeleteEnvironment,
    WDeleteInfluence,
    WDeleteScenario,
    WFirstUnit,
    WGhostLock,
    WGhostUnlock,
    WOptionsPlayerColorFix,
    WOptionsPlayerGet,
    WOptionsPlayerSet,
    WSetCalamityHelper,
    WSetEffectManager,
    WSetFirstUnitRaw,
    WSetGameSpeed,
    WSetMap,
    WUnitsHead,
    WWriteLock,
    WWriteUnlock,
    WonNetClearGameList,
    WorldLayoutRegister,
    // ---- the calamity objects' bodies (calamity_objects.rs): EECalamity, EECalamityManager (Mgr), EECalamityClass,
    // the contagion functors (Fn), the cast tests' host
    AeHas2,
    CalDelete,
    CalEffectGenerationZero,
    CalNew,
    ContinentOfTile,
    EffFinishDamaged,
    EffGet,
    EffKindOf,
    FileClose,
    FileOpenRead,
    FileReadULong,
    FnEffect1,
    FnEffect2,
    FnEffect3,
    FnFields,
    FnNew,
    FnSetEffect1,
    FnSetEffect2,
    FnSetEffect3,
    GfxEffectGet,
    GfxEffectSize,
    KlDeleteFunctor,
    KlInitialize,
    KlLoadMedia,
    KlNew,
    KlUnloadMedia,
    MapAreaOnMap,
    MapIsEdgeTile,
    MeshIsSpaceMap,
    MgrCalamityAt,
    MgrCalamityCount,
    MgrCalamityErase,
    MgrCalamityPush,
    MgrClassAt,
    MgrClassCount,
    MgrClassSet,
    MgrClassesResize,
    MgrDeleteCalamities,
    MgrDeleteClasses,
    NodeReference,
    PickUnitAtMouse,
    PlLoadClassMedia,
    PlSetClassMedia,
    SoPlayOnce,
    SoSetParams,
    SoundObjectGet,
    SoundStop,
    SoundUnloadSample,
    TileFree,
    UcCreateUnitAt,
    UcInnerSphere,
    UnStatsAttack,
    VariantQuakeFactor,
    VecCalamityAt,
    VecCalamityCount,
    VecUnitsAt,
    VecUnitsCount,
    VecUnitsDelete,
    VecUnitsNew,
    WorldTileBlocked,
    WorldUnit,
    // ---- the calamity capture's (calamity_capture.rs, TEST ONLY)
    SoundObjectIndex,
    CalamityManager,
    MemFilePosition,
    MemFileNewDefault,
    CalSave,
    CalLoad,
    CalNewEmpty,
    CalEffectGenerationCount,
    CalEffectGenerationAt,
    ContagionRust,
    KlUpdate,
    KlStart,
    KlStop,
    KlCanCastAt,
    EffCount,
    EffDestroyedCount,
    // ---- the game state's bodies (state.rs; EEGameState.cpp's EEGameStateOp): St the state, Opt an
    // EEGameOptions*, OptPlayer an EEGameOptionsPlayer*
    StChecksumReset,
    StDeleteMap,
    StDeleteScenario,
    StDeleteEffects,
    StDeleteCalamity,
    StDeleteEnvironment,
    StNewMap,
    StNewScenarioManager,
    StNewEffectManager,
    StNewCalamityHelper,
    StNewEnvironmentManager,
    CalamityHelperReset,
    OptPlayer,
    OptPlayerAssign,
    OptMapType,
    OptCampaignNameLength,
    OptCopyCampaignName,
    OptCopyScenarioName,
    OptSetMapName,
    OptAssign,
    ResString,
    ResStringVerify,
    StrFormatFileError,
    StrAssignEmpty,
    ArchiveNew,
    ArchiveDelete,
    ArchiveSet,
    DataPathAddArchive,
    DataPathFindFile,
    UiSetLoadingText,
    FileSpecNew,
    FileSpecSetVolumeStartup,
    FileSpecSetStartupData,
    FileSpecSetFileW,
    CampaignNew,
    CampaignDelete,
    CampaignFileName,
    CampaignLoad,
    ValidateSaveGameFile,
    LoaderNew,
    LoaderDelete,
    LoaderLoad,
    PlSetNameFromSlot,
    NewWorldPlayer,
    NewHumanPlayerNamed,
    PlSetCivilizationPoints,
    ResourceLevelAmount,
    RulesSpeedFactor,
    VecPlayersNew,
    VecPlayersDelete,
    VecPlayersPush,
    VecPlayersSize,
    CreateRandomMap,
    LobbyMapTypeScenDefault,
    CxSetPoolSize,
    // ---- the message bodies (message.rs; Empire Earth.cpp EEGameStateOp: were EEMessage.cpp EEMessageOp)
    BehaviorAt,
    BuildGate,
    CanPlace,
    CivRequestUpgrades,
    CxQueueAddTime,
    CxQueueGoal,
    EffSetLocalTo,
    FormationCreate,
    FormationDereference,
    GateFourthPart,
    GateSecondPart,
    GoalClone,
    MainFormGroup0,
    MsgLoadSavedGame,
    MsgSaveGame,
    NewChatAction,
    NewLocationGoal2D,
    NewStartGameRecord,
    NewTimerExpiredEvent,
    PlAddEvent,
    PlAddResource,
    PlCivAddUpgrades,

    PlFlareReceived,
    PlTakeResource,
    PlaceUnit,
    PlayForLocalSelectionSound,
    ReplaceUnit,
    TrimAutoSaves,
    UcAsGate,
    UcReplantFarm,
    UcUnloadFailedText,
    UnloadGoalTransport,
    VecCivUpgradesDelete,
    VecCivUpgradesOfMsg,

    WRemovePlayerFromGame,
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
    PersistChecksum,
    PersistGeneric2,
    PersistMap,
    PersistPoint3,
    PersistPlayers,
    PersistScenario,
    PersistWorld,
    PersistMultiplayer,
    PersistEffects,
    PersistCalamity,
    PersistEnvironment,
    RegisterShutdownPersistents,
    NewFsPath,
    FileSpecSetArchiveName,
    DataArchivePresent,
    FsPathAddArchive,
    FsPathAddDirectory,
    FileSpecSetCivilizationDir,
    DataPathDereference,
    CivPathDereference,
    SetCivPath,
    SetDataPath,
    RectRoundToNearest,
    ViewportSetViewRectangle,
    NewMusicManager,
    NewGraphics,
    NewDataPreLoading,
    NewPhysics,
    ScreenModeCount,
    ScreenCurrentMode,
    DebugVideoModeActive,
    ScreenMode,
    ScreenSetMode,
    WindowClientOrigin,
    WindowHeight,
    RastPrimaryPresent,
    RastPrimaryClear,
    RastSecondaryPresent,
    RastSecondaryClear,
    DebugVideoModeChanged,
    MusicStop,
    SoundStopOneShots,
    CommDeleteDetached,
    GameStateClear,
    WindowRaise,
    IsMouseResume,
    IsKeyboardResume,
    IsMouseSuspend,
    IsKeyboardSuspend,
    ModelsRemoveAll,
    EffectTextureDereference,
    TexturesRemoveAll,
    ScreenReleaseWindow,
    FontDereference,
    DeleteGameWindow,
    DeleteTextureManager,
    DeleteModelManager,
    CommDelete,
    WonNetDeleteDetached,
    PhysShutdown,
    PhysDelete,
    PreloadShutdown,
    PreloadDelete,
    GfxShutdown,
    GfxDelete,
    MusicManagerDelete,
    UserInterfaceDelete,
    MouseRelease,
    ScreenCapture,
    GfxSetSecondarySurface,
    MouseSetWindowBounds,
    MouseLoad,
    TexturesRefreshAll,
    MousePointerPostSurface,
    GeInitialize,
    RasterizerIsPreferred,
    PrefSetRasterizerName,
    Screen32BitDevice,
    Screen32BitTexture,
    GameSizeFromPreferences,
    ScreenDesktopRect,
    PrefFullScreen,
    DisplayLogicalSize,
    CreateGameWindow,
    WindowSetFixedSize,
    WindowTextInputStart,
    ScreenCurrentModeIndex,
    SeInitialize,
    ConductorSetChannelGroups,
    ConductorSetState,
    ConductorSetReverb,
    ConductorSetVolumePref,
    ConductorSetIntensity0,
    StrFormatMusicFolder,
    ConductorSetMusicFolder,
    NewSoundManager,
    SoundMaxChannels,
    SoundSetMaxChannels,
    SoundSetMasterVolumePref,
    SoundSetCategoryPriority,
    SoundSetCategoryPercentage,
    SoundSetLatency,
    SoundManagerDestroy,
    SoundPoolDump,
    DbLoadStartingResources,
    DbLoadUnitBehavior,
    DbLoadGfxEffects,
    DbLoadWorld,
    DbLoadFamily,
    DbLoadTechTree,
    DbLoadColorTable,
    DbLoadAIUnitTargeting,
    DbLoadTerrain,
    DbLoadTerrainType,
    DbLoadCliffTerrain,
    DbLoadWeaponToHit,
    DbLoadCalamity,
    DbLoadUnitSet,
    DbLoadAreaEffect,
    DbLoadUpgrade,
    DbLoadCPBehavior,
    DbLoadGameVariant,
    DbLoadPremadeCivs,
    UiInitialize,
    FileSpecIsDirectory,
    FileSpecCreateDirectory,
    FileSpecSetUserCivilizationsDir,
    GfxEffectsSortMedia,
    TileSetUnitListPool,
    SoundsPoolInit,
    DoppelgangerSetPool,
    DoppelgangerSetComplexPool,
    InitPhysicsModels,
    NewMouse,
    MouseSetPositionXY,
    MouseSetSensitivityPref,
    CreateUnitClasses,
    NewUIManager,
    UiSetLeftHandedPref,
    UiSetBorderColors,
    NewArtificialIntelligence,
    NewCheatCodes,
    ContinentsShutdown,
    DeleteCheatCodes,
    DeleteArtificialIntelligence,
    DeleteUIManager,
    DeleteMouse,
    AeManagerClear,
    FreePhysicsModels,
    PathManagerClear,
    TileReleaseUnitListPool,
    DoppelgangerRelease,
    ReportLeakingUnits,
    ReleaseUnitClasses,
    AmbientClearSounds,
    CalamityClassesDestroy,
    DatabaseObjectsClear,
    MusicObjectsClear,
    TargetingTableUnload,
    TerrainTableUnload,
    TerrainTypesUnload,
    CliffTerrainUnload,
    UpgradeTableUnload,
    UnitBehaviorUnload,
    StartingResourcesUnload,
    WorldTableClear,
    CalamityManagerDestroy,
    DeleteResource,
    ComplexUnitReleasePool,
    NodePoolDumpStats,
    UStrHasSoundExtension,
    SoundLoad,
    SoundPlaySample,
    SoundRegisterOneShot,
    UStrWithExtension,
    // ---- the graphics thread object (graphics.rs; EEGraphics.cpp's EEGraphicsOp)
    UiCurrentFormPresent,
    UiRedrawAll,
    UiLockForCopy,
    WorldReadLock,
    WorldWriteLock,
    WorldReadUnlock,
    UiUnlockForCopy,
    WorldWriteUnlock,
    MouseLoadScreenIndex,
    CaptureIsPostGame,
    FileSpecSetFileC,
    FileSpecCreate,
    CaptureSave,
    CaptureDoneSet,
    //
    // ---- round 9, lane A (EECore9OpA's cases)
    // the unit picker (picker.rs; EEUnitPicker.cpp's EEPickerOp)
    PkCapacity,
    PkClassPickable,
    PkCount,
    PkCurrentPlayerAllied,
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
    PkGroupNonEmpty,
    PkLock,
    PkMainCameraInverse,
    PkPixelSize,
    PkPushId,
    PkTakeView,
    PkUnitReference,
    PkUnlock,
    // the render objects (render_object.rs; EERenderObject.cpp)
    RoPlayerId,
    RoViewedUnitId,
    RoSelectedViewedUnitId,
    RoGroupContainsComplex,
    RoCxFrame,
    RoCxCommandType,
    GobjLoadMedia,
    GobjUnloadMedia,
    RoAmbientColor,
    RoAmbientCountTree,
    RoAmbientCountUnit,
    RoBitmapDereference,
    RoCivilizationUnchanged,
    RoClassF170,
    RoClassShadowScale,
    RoClassUnitType,
    RoCliffTexturesCount,
    RoCliffTexturesPush,
    RoCollisionSphereMode,
    RoComplexInView,
    RoComplexIsFoundation,
    RoComplexLocation,
    RoDoppelAnimation,
    RoDoppelFrame,
    RoDoppelHitPoints,
    RoDoppelIsBuilt,
    RoDoppelIsComplex,
    RoDoppelIsFoundation,
    RoDoppelMaxHitPoints,
    RoDoppelModel,
    RoDoppelPlayer,
    RoDoppelPlayerColor,
    RoDoppelPlayerMember,
    RoDoppelScale,
    RoDoppelTransformation,
    RoDoppelUnit,
    RoEditorDrawText,
    RoEditorSelectUnits,
    RoFindWaypoint,
    RoFogColor,
    RoGeLineDelete,
    RoGeLineDraw,
    RoGeLineEnd,
    RoGeLineNew,
    RoGeLineOpacity,
    RoGeLineStart,
    RoGhostClass,
    RoGhostLock,
    RoGhostModel,
    RoGhostPlayerColor,
    RoGhostRecordCopy,
    RoGhostRecordDelete,
    RoGhostRecordNew,
    RoGhostRecordsBackSource,
    RoGhostRecordsCount,
    RoGhostRecordsPop,
    RoGhostRecordsPush,
    RoGhostScale,
    RoGhostTransformation,
    RoGhostUnitsChanged,
    RoGhostUnlock,
    RoGobjFrameCount,
    RoGobjModel,
    RoGobjShadowTexture,
    RoGobjTexture,
    RoGroupContains,
    RoHiddenUnitsMode,
    RoHideAllBackgrounds,
    RoLabelCivilizationName,
    RoLabelPlayerName,
    RoLightAttenuation0,
    RoLightAttenuation1,
    RoLightAttenuation2,
    RoLightColor,
    RoLightDirection,
    RoLightIntensity,
    RoLightStyle,
    RoLineDereference,
    RoLinePointSet,
    RoLinePointsResize,
    RoLineSetTexture,
    RoLineSetWidth,
    RoLinesBack,
    RoLinesClear,
    RoLinesCount,
    RoLinesPushBack,
    RoLoadTexture,
    RoMainGameDrawText,
    RoMainSelectUnits,
    RoMeshSetCliffTextures,
    RoMeshWaterTile,
    RoModelInView,
    RoMusicFollowsBattle,
    RoMusicIntensity,
    RoNewBitmap,
    RoNodeNext,
    RoNodeUnit,
    RoNodeUnitIsTree,
    RoObjectCount,
    RoObjectUnloadMedia,
    RoOrthographic,
    RoPickTriggerUnitsInRectangle,
    RoPickUnitUnreferenced,
    RoPickUnits,
    RoPickUnitsInRectangle,
    RoPickedClear,
    RoPickedIds,
    RoPickerAdd,
    RoPickerContains,
    RoRastAddLight,
    RoRastUpdateLight,
    RoRenderObject,
    RoRenderUnit,
    RoScaffoldingModel,
    RoSceneFade,
    RoScreenPoint,
    RoSelectionIsDrawn,
    RoSetLabelUnit,
    RoShowAllBackgrounds,
    RoSpaceStationHeight,
    RoSpaceTurretHeight,
    RoSunDirection,
    RoTextDelete,
    RoTextNew,
    RoTextSetCentred,
    RoTextSetColor,
    RoTextSetLocation,
    RoTextSetText,
    RoTextSetTransparent,
    RoTileDoppelganger,
    RoTileDoppelgangerCount,
    RoTileFirstNode,
    RoTileSeenBy,
    RoTriggerSelectUnits,
    RoTriggerSelectionIsDrawn,
    RoTurretPartCount,
    RoUnitAreaEffectCount,
    RoUnitAreaEffectKind,
    RoUnitAreaEffectStrength,
    RoUnitBarSet,
    RoUnitBarsClear,
    RoUnitBarsCount,
    RoUnitBarsResize,
    RoUnitComplexIsFoundation,
    RoUnitCount,
    RoUnitHitPoints,
    RoUnitHitPointsIsOne,
    RoUnitId,
    RoUnitIsObstacle,
    RoUnitIsTree,
    RoUnitLighting,
    RoUnitNameClear,
    RoUnitNameFromStats,
    RoUnitNextPart,
    RoUnitOrbitalSet,
    RoUnitOrbitalsResize,
    RoUnitPartsClear,
    RoUnitPhysicalFrame,
    RoUnitPhysicalScale,
    RoUnitSidePart,
    RoUnitStatsScale,
    RoUnitTileSize,
    RoUnitTint,
    RoUnitTurretSet,
    RoUnitTurretsResize,
    RoUnitWheelSet,
    RoUnitWheelsResize,
    RoWaypointLocation,
    RoWorldUnit,
    RoZoomLock,
    //
    //
    //
    // ---- round 9, lane B (EECore9OpB's cases)
    FxTileTerrainType,
    FxLandRipple,
    FxWorldPlacedEffect,
    FxTerrainColor,
    FxVertexColor,
    FxVertexNormal,
    FxComputeSound,
    FxPlayAnimationSound,
    FxPlayNodeNamed,
    FxSoundStop,
    FxSoundObjectUnload,
    FxSoundObjectLoad,
    FxCxGetClass,
    FxGatePart,
    FxDynComplex,
    FxIsFoundation,
    FxCxIsSidePart,
    FxCxTileX,
    FxCxTileY,
    FxUnitTile,
    FxDoppelgangerGet,
    FxDoppelgangerIsBuilt,
    FxHasDoppelganger,
    FxUnitOpacity,
    FxGeffObject,
    FxGeffLinked2,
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
    FxCxFnE123D,
    FxCxGetAnimation,
    FxCxIsCloaked,
    FxCxGetPlayer,
    FxUnGetHitPoints,
    FxUnMaxHitPoints,
    FxTileVisibleTo,
    FxTileSeenBy,
    FxPlIsAlly,
    FxGroupHasType,
    FxGroupUnit,
    FxGroupNumUnits,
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
    FxSurfaceDereference,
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
    FxBatchSetVertex,
    FxBatchPolygonsNew,
    FxPolygonSetIndices,
    FxBatchVerticesNew,
    FxBatchPolygonsDelete,
    FxBatchVerticesDelete,
    MpEffectRegionsFree,
    MpSetEffectRegions,
    MpDeleteTiles,
    MpNewTiles,
    MpSightEnabled,
    MpTileVecNew,
    MpTileVecDelete,
    MpSeedRandom,
    MpGlobalWaterSet,
    MpTextureSetId,
    MpValidTile,
    MpSetTextureSet,
    MpMeshRust,
    MpClosestTileToPoint,
    MpClosestTileToLine,
    MpFileReadUlong,
    MpDumpTitle,
    MpDumpTileTitle,
    MpDumpNewLine,
    MpDefaultTerrain,
    MpTerrainCount,
    MpTerrainGet,
    MpTerrainExists,
    MpTerrainTextureSet,
    MpTerrainLoad,
    MpTerrainUnload,
    MpTerrainTextureSetOf,
    MpTerrainAttach,
    MpTerrainSetTextureSet,
    MpNewTextureSet,
    MpRegisterTextureSet,
    MpTypeCount,
    MpTypeGet,
    MpTypeColorSet,
    MpColorSetNew,
    MpColorSetDelete,
    MpColorSetClear,
    MpColorSetPush,
    MpRegisterColorSet,
    MpColorCount,
    MpColorExists,
    MpColorsNew,
    MpColorsDelete,
    MpColorsPush,
    MpSetWaterState,
    MpSetColorTable,
    MpCliffFirst,
    MpCliffLast,
    MpPlaceOnGround,
    MpPlAlliedWith,
    MpAddSharedSight,
    MpRemoveSharedSight,
    MpAddOwnSight,
    MpRemoveOwnSight,
    MpTileVecClear,
    MpTileVecData,
    MpTileVecSize,
    MpOrthographic,
    MpDenormalizePerspective,
    MpDenormalizeOrthographic,
    MpLineDefine,
    MpLineSolveForZ,
    MpViewHalfWidth,
    MpViewXCenter,
    MpViewYCenter,
    MpViewFrontClip,
    MpViewRearClip,
    MmTail,
    MmRust,
    MmSetRust,
    MmTransforms,
    MmCorners,
    MmSetPixels,
    MmSetPixelsPerRow,
    MmUnitLock,
    MmUnitUnlock,
    MmUnitMemory,
    MmUnitBytesPerRow,
    MmUnitCopyToWorld,
    MmUnitClear,
    MmTerrainEnter,
    MmTerrainLeave,
    MmTerrainLock,
    MmTerrainUnlock,
    MmTerrainMemory,
    MmTerrainBytesPerRow,
    MmUiUpdate,
    MmDoppUnit,
    MmDoppPlayer,
    MmDoppPlayerField,
    MmDoppIsComplex,
    MmDoppOnTile,
    MmPackDark,
    MmPackColor2,
    MmPackShade,
    MmPackPlayerColor,
    MmTileDoppCount,
    MmTileDopp,
    MmTerrainColor,
    TlLoadImage,
    TlImageSetTile,
    TlImageValid,
    TlImageTileNull,
    TlImageSave,
    TlEraseImage,
    TlDumpImage,
    TlWriteUlong,
    CgUnitReference,
    CgUnitDereference,
    CgUnitsNew,
    CgUnitsDelete,
    CgUnitsCount,
    CgUnitsAt,
    CgUnitsInArea,
    CgCalamityIndex,
    CgWriteClassId,
    CgFileReadLong,
    CgFileWriteLong,
    CgSetClass,
    CgTileAddr,
    FxGeffParam2,
    //
    //
    //
    // ---- round 9, lane C (EECore9OpC's cases)
    PsSetLoadingScenario,
    PsClearLoadingScenario,
    PchClearCalamities,
    PchCalamities,
    PchNewCalamities,
    PchCalamityLoad,
    PchCalamitySave,
    PchPush,
    PchContagionLoad,
    PchCount,
    PchAt,
    PchPlaySound,
    PchDeleteAt,
    PchRestoreContagions,
    PchActive,
    PchVerifyActive,
    VecCalamitiesCount,
    PchClassIndex,
    PchVerifyClassIndex,
    PchGetTarget,
    PchContagionSave,
    PcRust,
    PcUStrText,
    PcSaveText,
    PphFields,
    PphPush,
    PphNewComputer,
    PphVerifyType3,
    PphPlayerLoad,
    PphPlayerSave,
    PphVerifyPlayerType,
    HdrNameLoad,
    HdrNameSave,
    HdrDescriptionLoad,
    HdrDescriptionSave,
    HdrPlayerNamesLoad,
    HdrPlayerNamesSave,
    HdrDateLoad,
    HdrDateSave,
    HdrOptionsLoad,
    HdrOptionsSave,
    HdrMediaLoad,
    HdrMediaSave,
    PwhFields,
    PwhScenario,
    PwhSetScenario,
    PwStSetScenario,
    PwMainFormLoad,
    PwMainFormSave,
    PwAreaEffectsLoad,
    PwAreaEffectsSave,
    PwTownsLoad,
    PwTownsSave,
    PwChainFirst,
    PwChainHead,
    PwTileNodeNext,
    PwNodePrev,
    PwComplexOfSavedId,
    PwHandleId,
    PwComplexOfId,
    PwForestCount,
    PwForestAt,
    PwForestRenewal,
    PwForestSetRenewal,
    PwForestSize,
    PwForestTiles,
    PwForestAtTile,
    PwPointsDelete,
    PwPointsCount,
    PwPointX,
    PwPointY,
    PwPlayerGetUnit,
    PwPlayerSetBucketFirst,
    PwUnitSetPrevious,
    PwUnitSetNext,
    PwCxGoalQueueCount,
    PwGatherGoalCast,
    PwGatherResource,
    PwGatherStorage,
    PwCxSetPlacement,
    PwComplexCreate,
    PwCxInitUnit,
    PwUnitCreate,
    PwUnitInit,
    PwUnitSetTile,
    PwRegisterUnit,
    PwTreeNodeIds,
    PwWorldGameSpeed,
    PfReadULong,
    PfReadLong,
    PfReadU16,
    PfReadI8,
    PfReadU8,
    PfReadF32,
    PfReadBool,
    PfReadChars,
    PfWriteULong,
    PfWriteLong,
    PfWriteU16,
    PfWriteI8,
    PfWriteU8,
    PfWriteF32,
    PfWriteBool,
    PfWriteChars,
    PvAfterLoad,
    PvAfterLoadLast,
    PsPersistentTag,
    PsPersistentDelete,
    PsNewChecksumChunk,
    PsWorldChecksum,
    PsNewSeedChunk,
    PsNewMapChunk,
    PsMapChunkUnown,
    PsMapChunkObject,
    PsNewCameraChunk,
    PsCameraChunkValue,
    PsNewScenarioChunk,
    PsScenarioChunkUnown,
    PsScenarioChunkObject,
    PsNewEffectsChunk,
    PsEffectsChunkUnown,
    PsEffectsChunkObject,
    PsNewEnvironmentChunk,
    PsEnvironmentChunkUnown,
    PsEnvironmentChunkObject,
    PsNewPlayerHelper,
    PsNewWorldHelper,
    PsNewMultiplayerHelper,
    PsNewCalamityHelper,
    PsCastChecksum,
    PsCastSeed,
    PsSeedValue,
    PsCastEffects,
    PsCastCamera,
    PsCastMap,
    PsCastPlayers,
    PsCastWorld,
    PsCastScenario,
    PsCastCalamities,
    PsCastEnvironment,
    PsHeaderNew,
    PsHeaderDelete,
    PsHdrSetName,
    PsHdrDefaultDescription,
    PsHdrVersions,
    PsHdrNumbers,
    PsHdrNamesClear,
    PsHdrNamesAppendPlayer,
    PsHdrNamesAppendSpace,
    PsHdrSetDate,
    PsHdrTagsClear,
    PsHdrTagsPush,
    PsHdrTagsCount,
    PsHdrTagAt,
    PsHdrMediaFromScenario,
    PsHdrOptionsFromWorld,
    PsSpecSetDirectory,
    PsSpecsDelete,
    PsSpecsCount,
    PsSpecLess,
    PsSpecsInsert,
    PsSpecsDeleteFirst,
    PsSpecsEraseFirst,
    PsSpecSetStartupDirectory,
    PsSpecSetFile,
    PsSpecOpen,
    PsSpecOpenAny,
    PsFileIsOpen,
    PsFileCloseAny,
    PsChunksNew,
    PsChunksDelete,
    PsChunksResize,
    PsChunksClear,
    PsChunkSavePersistent,
    PsChunkSaveToFile,
    PsChunkNew,
    PsChunkDelete,
    PsChunkLoadHeader,
    PsChunkGetSize,
    PsChunkSkip,
    PsChunkLoadFromFile,
    PsChunkLoadPersistent,
    PsMemFileNew,
    PsMemFileNew1000,
    PsMemFileDelete,
    PsMemFileSave,
    PsMemFileLoad,
    PsSaveTextName,
    PsMessageString,
    PsMessageStringVerify,
    PsResourceString,
    PsResourceStringVerify,
    PsGameState,
    PsValidateIntoMessage,
    PsSetMasterVolume,
    PsSetMusicVolume,
    PsShowSplash,
    PsOpenMainGameForm,
    PsWaitRenderNow,
    PsStClear,
    PsStReset,
    PsStInit,
    PsStWriteLock,
    PsStWriteUnlock,
    PsStFinishLoad,
    PsStOptionsFromHeader,
    PsStSetChecksum,
    PsStSetEffectManager,
    PsStSetMap,
    PsStSetEnvironmentManager,
    PsDebugCorrupt,
    PsDataPathFind,
    PsPphMaxPlayers,
    PsPphLocalIndex,
    PsPphPlayerCount,
    PsPphPlayerAt,
    PsWStrsNew,
    PsWStrsDelete,
    PsWStrsClear,
    PsWStrsPush,
    PsWStrsPushSlotName,
    PsWStrsCount,
    PsWStrsAt,
    PsWStrsContains,
    PsWStrClear,
    PsSprintfNumber,
    PsSprintfText,
    PsSprintfTwoNumbers,
    PsMasterVolume,
    PsMusicVolume,
    //
    //
    //
    // ---- round 9, lane D (EECore9OpD's cases)
    // the session host's C++ objects (server.rs; Empire Earth.cpp's EEGameStateOp since EEServer.cpp went)
    SsNewRecord0,
    SsMsgQueue,
    SsNewRemovePlayer,
    SsNewBootClient,
    SsNewServerMigration,
    SsPlNameFromMsg,
    //
    //
    // the client's bodies (server.rs; EEClient.cpp's EECore9OpD3)
    // the tech tree's host (tech_tree host.rs; EETechTree.cpp's EECore9OpD6, EETechTreeNode.cpp's EECore9OpD7)
    TkPostShowEpochName,
    TkMainGameForm,
    TkRefreshGroup,
    TkStatReset,
    TkEventsEnabled,
    TkAssert,
    TkEvent,
    TkEventEffects,
    TkEventEffect,
    TkAeTemplateLoad,
    TkAeTemplateUnload,
    TkFilePosition,
    TkInCostSet,
    TkVariant,
    TkClassHasRallyPoint,
    TkPushId,
    TkEpochCostFactor,
    TkCostSetFactor,
    TkStatsCostScale,
    TkJitFactor,
    //
    // ---- round 9, lane E (were EECore9OpE's cases; now EEStartupOp's)
    // the entry wiring (entry.rs; Empire Earth.cpp's EEStartupOp, EECommandLine.cpp's EECommandLineOp)
    RunFsInitialize,
    RunNewResource,
    RunUserInterface,
    EntrySpecFirstFile,
    EntrySpecNextFile,
    EntrySpecFileIsNot,
    EntrySpecVecNew,
    EntrySpecVecDelete,
    EntrySpecVecPush,
    EntrySpecVecSort,
    EntrySpecVecSize,
    EntrySpecVecGet,
    EntrySpecFullPath,
    EntryUStrData,
    EntryUStrSet,
    EntryNeInitialize,
    EntryRegisterNeMessages,
    EntryRegisterEeMessages,
    EntryArchiveCount,
    EntryArchiveTimestamp,
    EntryStrData,
    EntryVersionTrim,
    EntryVersionAppend,
    EntryNewClient,
    EntryClientSetTries,
    EntryClientStartThreads,
    EntryDeleteCommunicationsKeep,
    EntrySetPlayerName,
    EntrySetHostGameName,
    EntryPushMainMenu,
    EntryNewMultiPlayerEvent,
    EntryProcessOnMainMenu,
    EntryDereferenceEvent,
    EntryNewJoinOrHost,
    EntryPostAction,
    EntryDereferenceAction,
    EntryOpenSavedGame,
    EntryOptionsWriteLock,
    EntryOptionsWriteUnlock,
    EntryOptionsMapTypeOf,
    EntryNewServer,
    EntryServerStartThreads,
    EntryServerStopPing,
    //
    // ---- round 10, lane A (EECore10OpA's cases)
    // EEGraphics.cpp (render_to.rs), EEROUnits.cpp (ro_units.rs), EERenderSnapshot.cpp and EEMouse.cpp (ro_views.rs)
    GsClassScale,
    GsShadowModel,
    GsShadowTexture,
    GuCurrentViewedUnit,
    GuGroupFirstUnit,
    GuMainUiState,
    GuSelectedGroup,
    GuTargetHeight,
    GuTargetWidth,
    RtCaptureSetRenderTarget,
    RtCaptureSurface,
    RtCaptureWidth,
    RtCopyTo,
    RtCreateSurface,
    RtMeshFrontPlane,
    RtMeshLeftPlane,
    RtSetViewportOrthoRectangle,
    RtTargetPixelDepth,
    RtTargetPixelFormat,
    RtViewportOrthoRectangle,
    RtViewportViewRectangle,
    RtViewportYClipping,
    RtWorldLine,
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
    RuMainViewport,
    RuTextFont12,
    RuTextFont16,
    RuTextHeight,
    RuTextNew,
    RuWindowHeight,
    RuWindowWidth,
    SnBrushHighlightShown,
    SnBrushRectangle,
    SnCameraPitch,
    SnEditorPresent,
    SnMapColoredCount,
    SnMapColoredErase,
    SnMapColoredLock,
    SnMapColoredUnlock,
    TeDraw3DLine,
    // ---- round 10, lane B (EECore10OpB's cases)
    DtTerrainFields,
    DtTerrainUse,
    DtTerrainLock,
    DtTerrainNew,
    DtTerrainDelete,
    DtTerrainResize,
    DtTerrainAt,
    DtTerrainSet,
    DtDefaultTerrain,
    DtFirstCliffTerrain,
    DtTerrainFirstTexture,
    DtTerrainTextures,
    DtTerrainPreview,
    DtTerrainLoadTextureName,
    DtTerrainTextureName,
    DtTerrainCopyName,
    DtTerrainName,
    DtTerrainNameLength,
    DtTerrainPushClass,
    DtTerrainClassCount,
    DtTerrainClass0,
    DtTerrainColor,
    DtTerrainNewTextures,
    DtTerrainDeleteTextures,
    DtTerrainLoadTexture,
    DtTexSetFrame,
    DtTexDereference,
    DtMeshTextureSet,
    DtSetTexture,
    DtCliffNew,
    DtCliffDelete,
    DtCliffFields,
    DtCliffCopyName,
    DtCliffResize,
    DtCliffCount,
    DtCliffAt,
    DtCliffSet,
    DtCliffClear,
    DtFileReadRecord,
    DtFilePrint,
    DbtFields,
    DbtUse,
    DbtNew,
    DbtDelete,
    DbtResize,
    DbtCount,
    DbtAt,
    DbtSet,
    DbtCopyName,
    DbtName,
    DbtTexture,
    DbtCellU,
    DbtCellV,
    DbtLoadTexture,
    DbtReloadTexture,
    DbtPixelDepth,
    DbtScreenWidth,
    DbtTexWidth,
    DbtTexHeight,
    DbtTexMipDrop,
    DbtTexSurface,
    DbtTexSurfaceHeight,
    DbtBitmapTexture,
    DbtBitmapCoordinates,
    DbtBitmapScale,
    DbtHotKey,
    DanFields,
    DanNew,
    DanDelete,
    DanResize,
    DanCount,
    DanAt,
    DanSet,
    DanClear,
    DanMedia,
    DanSoundCount,
    DanSoundAt,
    DanSoundPush,
    DanSoundsClear,
    DanListPush,
    DanMediaGet,
    DanMediaLoad,
    DanMediaUnload,
    DxFindFile,
    DxOpen,
    DxLength,
    DxDelete,
    DxMessage,
    DxVerify,
    DxMemoryFile,
    DxRulesHandle,
    DxRulesRefresh,
    TbButtonGet,
    TbSwapButton,
    PchClearContagion,
    PchNewContagion,
    PchContagion,
    PchCopyCalamities,
    PchCopyContagion,
    DcVerify,
    DcSurfaceLoad,
    DcBytesPerRow,
    DcWidth,
    DcHeight,
    DcNew,
    DcDelete,
    DcSetColor,
    DcResize,
    DcCount,
    DcAt,
    DcSet,
    //
    // ---- round 10, lane C (EECore10OpC's cases)
    // the captures' C++ reads (civ_capture.rs, msg_capture.rs; EECivCapture.cpp, EEMessageCapture.cpp)
    // and the messages' records (mrecord.rs; EEMessageCapture.cpp)
    LcLongVecNew,
    LcLongVecDelete,
    LcLongVecSize,
    LcLongVecAt,
    //
    // ---- round 10, lane D (EECore10OpD's cases)
    // EEGameUtilities.cpp (utilities.rs)
    DuPlaySound,
    DuNewChecksum,
    DuWorldChecksum,
    DuChecksumTotal,
    DuErrorsNew,
    DuErrorsDelete,
    DuChecksumCompare,
    DuChecksumVerbose,
    DuErrorCount,
    DuErrorAt,
    DuChecksumDelete,
    DuSetErrorString,
    DuDebugOut,
    DuDevicesClear,
    DuPushRasterizer,
    DuPushScreen,
    DuModeCount,
    DuModeAt,
    Du32Bit,
    DuPushMode,
    DuSound1Frame,
    DuSound1,
    DuSound2Frame,
    DuSound2,
    DuSoundSample,
    DuNodeSample,
    DuNodeLooping,
    DuNodeSetParameters,
    DuNodeStop,
    DuCameraInverseApply,
    DuCameraNormalize,
    DuCxPosition,
    DuSetLocal,
    DuSelectedGroup,
    DuPickScreenTile,
    DuTileAt,
    DuLocationAt,
    DuMapHeight,
    DuIsClient,
    DuClientConnected,
    DuNotifyDisconnect,
    DuServerState,
    DuNewRemoveAll,
    // EEEMStorm.cpp (weather.rs)
    DsFields,
    DsStorm,
    DsRequest,
    DsArea,
    DsSetName,
    DsRandomPlayer,
    DsRandomTown,
    DsLargestLand,
    DsLargestAny,
    DsRandomPoint,
    DsGoal,
    DsLargestWater,
    DsRandomCliff,
    DsRandomHill,
    DsStart,
    DsRandomLong,
    DsPointsNew,
    DsPointsDelete,
    DsFindPath,
    DsCreateWeather,
    DsEffectReference,
    DsEffectBounds,
    DsSustain,
    DsCancelRequest,
    DsRequestPath,
    DsPathClear,
    DsPathPush,
    DsEndEffect,
    DsEffectRelease,
    DsPathResize,
    DsPathPointLoad,
    DsRectLoad,
    DsPointLoad,
    DsPathLen,
    DsPathPointSave,
    DsRectSave,
    DsPointSave,
    DsEffectHandle,
    DsDistance,
    DsPopPath,
    DsMove,
    DsTileCount,
    DsSetIntensity,
    DsResetColor,
    DsPathAt,
    DsCenter,
    // EEEnvironmentManager.cpp (weather.rs)
    DeNewStorm,
    DeStormPush,
    DeStormCount,
    DeStormAt,
    DeStormErase,
    DeStormDelete,
    DeStormResize,
    DeStormSet,
    DeStormClear,
    // EECheatCodes.cpp (cheats.rs)
    // EECivilization.cpp (civilization.rs)
    // EEVCWonder.cpp (civilization.rs)
    // EECameraControl.cpp (camera_host.rs)
    DkModelCenter,
    DkModelHeight,
    DkCameraFocus,
    DkLocationApply,
    DkSetWorldCamera,
    //
    // ---- round 10, lane E (were EECore10OpE's and EECore10OpE2's)
    // the start screen (start_screen.rs; PrefFullScreen)
    // update_saved_games (saved_games.rs; EECommandLine.cpp's EECommandLineOp)
    UsgSetDirectory,
    UsgDelete,
    UsgCreate,
    UsgFOpenWrite,
    UsgPuts,
    UsgFlush,
    UsgFirstFile,
    UsgFileName,
    UsgLoad,
    UsgSave,
    // EEWorld::RecordStatistics (world_stats.rs; EEWorld.cpp's EECore10OpE3)
    WsTiles,
    WsPlayer,
    WsBase,
    WsLevel,
    WsStatsSet,
    //
    // ---- round 11, lane A (EECore11OpA's cases)
    FwLayGobjFields,
    FwLayGobjModels,
    FwLayGobjTextures,
    FwLayGobjTagPoints,
    FwLayGobjTags,
    FwLayGobjModel,
    FwLayGobjDefaultPoint,
    FwLayGobjTopPoint,
    FwLayGobjTurretParts,
    FwLayGobjOrbitals,
    FwLayTurretPartModel,
    FwLayOrbitalModel,
    FwLayOrbitalSpeed,
    FwLayOrbitalAngle,
    FwLayGeffectFields,
    FwLayGeffectObject,
    FwLayGeffectLinked,
    FwLayComplexTurretAngles,
    FwLayStatsModel,
    FwLayGobjFileName,
    FwLayGobjTextureName,
    FwLayGobjShadowModelName,
    FwLayGobjShadowTextureName,
    FwLayGobjModelNames,
    FwLayGobjTextureNames,
    FwLayGobjTexture,
    FwLayGobjShadowModel,
    FwLayGobjShadowTexture,
    FwLayGobjSounds1,
    FwLayGobjSounds2,
    FwLayGobjBar,
    FwLayGobjMediaUse,
    FwLayGeffectNumLoads,
    FwUnitRef,
    FwUnitDeref,
    FwGeffRef,
    FwGeffDeref,
    FwGeffLoad,
    FwGeffUnload,
    FwGeffMedia,
    FwGeffGet,
    FwGeffCount,
    FwModelDeref,
    FwMediaLoad,
    FwMediaUnload,
    FwUnitDamaged,
    FwMapEffectRegions,
    FwViewport,
    FwScreen,
    FwDoppelgangerAny,
    FwCxSetScaledModel,
    FwTileBlocked,
    FwAreaEffect,
    FwGlowRows,
    FwManagerRust,
    FwMemoryNew,
    FwMemoryRewind,
    FwMemoryDelete,
    FwSaveMajor,
    FwSaveMinor,
    FwReadU32,
    FwReadI32,
    FwWriteU32,
    FwWriteI32,
    FwTickSeconds,
    FwTickTime,
    FwWorldSpeed,
    FwGameClock,
    FwMeshGetZ,
    MxCliffCount,
    MxCliffExists,
    MxFirstCliff,
    MxTileOnLine,
    MxLocationOnLine,
    MxMeshLoad,
    MxMeshSave,
    MxSpaceTile,
    MxTerrainLoadInto,
    MxPrimitive,
    RlLayUnitStride,
    RlLayUnitHealthBars,
    RlLayUnitTurretAngles,
    RlLayUnitTurretModels,
    RlLayUnitOrbitalAngles,
    RlLayUnitOrbitalModels,
    RlLayUnitWheelAngles,
    RlLayUnitWheelModels,
    RlLayUnitName,
    RlLayRecordStride,
    RlLayRecordHeights,
    RlLayRecordCells,
    RlLayRecordTileX,
    RlLayRecordTileY,
    RlLayLineStride,
    RlLayLinePoints,
    RlLayLineTexture,
    RlLayLineWidth,
    RlUnits,
    RlShadows,
    RlLabelUnit,
    RlLabelName,
    RlPickedIds,
    RlPickedCount,
    RlGhosts,
    RlLines,
    RlLinesCount,
    PzViewport,
    PzOrthographic,
    PzShowHidden,
    PzWindowWidth,
    PzEntries,
    PzPlanesNew,
    PzPlanesDelete,
    PzPlanesData,
    PzIdsClear,
    PzFrustumPlanes,
    PzCreateLock,
    PzDestroyLock,
    PzSetCapacity,
    PzNewEntries,
    PzDeleteEntries,
    PzSetOrthographic,
    PzSetShowHidden,
    RrModelDraw,
    RrCreateModel,
    RrCreateSubModel,
    RrDrawSky,
    RrTexture32,
    RrOpacityOwn,
    RrModelCenter,
    RrPhysicalFrame,
    RrModelRadius,
    RrPhysicalScale,
    RrBarDraw,
    RrBatchDraw,
    OvSetSpeed,
    OvSetModel,
    OvModelName,
    //
    // ---- round 11, lane B (EECore11OpB's cases)
    // EEPreferences.cpp (preferences.rs)
    // EEGameOptions.cpp (options.rs)
    // EECameraControl.cpp (camera_io.rs; the cases in EECore10OpD7)
    EcBackPlane,
    EcContainerId,
    EcFrontPlane,
    EcIsSeen,
    EcLeftPlane,
    EcLocation,
    EcLocationOnLine,
    EcRightPlane,
    EcScreenLine,
    EcValidPoint,
    EcValidTile,
    EcVelocity,
    // EEAmbientSoundManager.cpp (ambient_io.rs)
    EaResize,
    // EEMusicManager.cpp (music_io.rs)
    // EEGameLog.cpp (game_log.rs)
    // EEEnvironmentManager.cpp (weather.rs' ee_gamecpp_env_init; the cases in EECore10OpD3)
    // EEAppCaptureWorld.cpp (stats_capture.rs)
    //
    // ---- round 11, lane C (EECore11OpC's cases)
    C11ScenarioExtension,
    C11MsgNewRecord,
    C11UlongsCount,
    C11UlongsAt,
    C11PickUnits,
    C11CalHostNew,
    C11CalHostDelete,
    C11CalRectLoad,
    C11CalRectSave,
    C11CalTargetLoad,
    C11CalTargetSave,
    C11CalShakeLoad,
    C11CalShakeSave,
    C11CalGenerationLoad,
    C11CalGenerationSave,
    C11CalTargetId,
    C11CalCasterId,
    C11CalHandleRead,
    C11CalHandleWrite,
    C11CgChecksum,
    C11CgFunctor,
    C11CgDump,
    C11CgText,
    C11CgUnknown,
    C11CgRandom,
    C11CgDistance,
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
    C12GameWindowSize,
    C12WonNetCffdd,
    C12WonNetCfff2,
    C12PlayerEnemy,
    //
    // ---- round 13, fork A (EEStartupOp's cases)
    //
    // ---- round 13, fork B (EECore11OpE's cases)
    C13bGhostLockFree,
    //
    // ---- round 13, fork C (EECore9OpA's cases)
    //
    // ---- round 13, fork D (EECore11OpC2's cases)
    //
    // ---- round 14, fork B (EEStartupOp's cases)
    TexturesSetPath,
    ModelsSetPath,
    SoundSetPath,
    // ---- round 14, fork C (EERoViewsOp's cases)
    /// `&map->mColoredRectangles[a0]` (an RTSColoredRectangle)
    SnMapColoredAt,
    /// `*a0 = gWorld.mMap->mU1955DC.data()` -> its size (the grid runs, four longs each)
    TeMapGridRuns,
}

pub use EeGameCpp as O;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use super::EeGameCpp;

    extern "C" {
        // EEGameOps.cpp
        pub fn ee_gamecpp(op: EeGameCpp, p: usize, a: *const i64, f: *const f32) -> i64;
        pub fn ee_gamecpp_f(op: EeGameCpp, p: usize, a: *const i64, f: *const f32) -> f64;
    }
}

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
mod sys {
    use super::EeGameCpp;

    pub unsafe fn ee_gamecpp(op: EeGameCpp, _: usize, _: *const i64, _: *const f32) -> i64 {
        panic!("no C++ in the tests ({op:?})")
    }
    pub unsafe fn ee_gamecpp_f(op: EeGameCpp, _: usize, _: *const i64, _: *const f32) -> f64 {
        panic!("no C++ in the tests ({op:?})")
    }
}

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
    unsafe { &mut *ee_sim::cp::fields::fields_of(cp as u64) }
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
pub fn h(op: O, p: P, a: &[i64]) -> i64 {
    hf(op, p, a, &[])
}

/// An operation with integer and float arguments.
pub fn hf(op: O, p: P, a: &[i64], f: &[f32]) -> i64 {
    let (ai, fi) = args(a, f);
    // SAFETY: the host's operation over the C++ objects the caller holds (on the thread that owns them)
    unsafe { sys::ee_gamecpp(op, p, ai.as_ptr(), fi.as_ptr()) }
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
    let (ai, fi) = args(a, f);
    // SAFETY: as hf
    unsafe { sys::ee_gamecpp_f(op, p, ai.as_ptr(), fi.as_ptr()) as f32 }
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
        h(O::WorldAddr, 0, &[]);
    }
}
