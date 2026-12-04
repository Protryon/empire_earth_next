// The Empire Earth folder's original units as one unit (game core lane, round 19): each original unit a section under
// its own comment, in link order, with one include list.
#include <windows.h>
#include "rust/sim/units.h"
#include "rust/game/preload_media.h"
#include "rust/render/gfx.h"
#include "rust/sim/astar.h"
#include "rust/sim/cp.h"
#include "rust/game/gamecpp.h"
#include <vector>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <mbstring.h>
#include <algorithm>
#include <string>
#include <list>
#include <map>
#include <deque>

#include "lle/LowLevelEngine.h"
#include "lle/SESoundManager.h"
#include "ee/EEAmbientSoundManager.h"
#include "lle/GEViewport.h"
#include "lle/GEModel.h"
#include "ee/EmpireEarth.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEUnit.h"
#include "ee/EECombatGoals.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousServer.h"
#include "ee/EECommunications.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEServer.h"
#include "ee/EEClient.h"
#include "ee/EEARust.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/EEScreenEvent.h"
#include "ee/EESaveLoad.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEPhysics.h"
#include "ee/EEPlayer.h"
#include "ee/RTSUnit.h"
#include "rust/base/math.h"
#include "rust/game/rts.h"
#include "ee/EEAIHill.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEPathManager.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EECPASGFlags.h"
#include "ee/EEGraphicEffect.h"
#include "lle/UResourceFile.h"
#include "ee/EEGameState.h"
#include "ee/EECPEngine.h"
#include "ee/EERulesWorld.h"
#include "ee/EEColorTable.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EEScenarioManager.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "ee/EERandomMapClass.h"
#include "ee/EEMusicObject.h"
#include "ee/EEMusicManager.h"
#include "gx/GX.h"
#include "platform/PlatSim.h"
#include "lle/GETextureManager.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GEModelManager.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEMiniMap.h"
#include "ee/EEWonNet.h"
#include "rust/won_lobby/wonnet.h"
#include "ee/EECalamityManager.h"
#include "ee/EEInfluenceTable.h"
#include "ee/EEGameSound.h"
#include "ee/EECampaignProgress.h"
#include "ee/EEGameVariant.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEAEManager.h"
#include "ee/EEStringIDs.h"
#include "ee/EEWorldLayout.h"
#include "platform/PlatMessage.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEMessage.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEUGRust.h"
#include "ee/EESoundObject.h"
#include "ee/EEMedia.h"
#include "ee/EEUIFMGMainGroup.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"

// ==== EEAmbientSoundManager.cpp ===================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEAmbientSoundManager.cpp (name from RTTI EEAmbientSoundManager; no __FILE__).
// 0x124ee2..0x1273d7: the ambient sounds (ctor, ??_G, dtor, the day-phase handlers, Load, the per-frame update and
// its animal/water/terrain parts), then the COMDATs: vector<EEAmbientSound>, EEAmbientSound's implicit copy members
// and inline members, the world analyzer's ??_G, the manager's inline Random/CheckState. The sound slots are indices
// into mSounds (7 wind, 9/10/14/18 animals, 11/15/19 terrain, 20..27 water, forest and space).
// Also EEAmbientSound.cpp's 0x124a88..0x124ee2 (the ambient sound and the world analyzer's counters; the unit is
// folded in here).
//
// The ambient sounds are whole in Rust (rust/crates/ee_game/src/app ambient.rs, app and world lane round 1): the manager's, the
// sounds' and the analyzer's plain members are records the classes derive from, every decision is Rust over the host
// (the sound objects and instances, the random generator, the world's reads; ee_game gamecpp ambient_io.rs, game
// core lane round 11, with Load and the analyzer's counting of the rendered units). This unit keeps the
// constructor and the destructor; callers call the members' Rust (ambient_io.rs game_*) directly.
// 0x524a88..0x524b34: the original's two EE-level trigonometry caller logs ("UMCos EE-Level", "UMSin EE-Level",
// ESCallerLog, never called), deleted with the class (LLE lane round 1)

// the host (ee_app ambient_ffi.rs): ee_game gamecpp ambient_io.rs; the context is the manager
#define EE_AMBIENT_HOST this, &this->mAnalyzer, this, ee_gamecpp_ambient_host
// no vtables: the manager's record at 0, the analyzer's counts next, a sound's record at 0 (ambient_io.rs)
static_assert(offsetof(EEAmbientSoundManager, mAnalyzer) == (sizeof(EeAppAmbientFields) + alignof(EeAppAmbientCounts) - 1) / alignof(EeAppAmbientCounts) * alignof(EeAppAmbientCounts) && offsetof(EEAmbientSoundManager, mIsPaused) == offsetof(EeAppAmbientFields, mIsPaused),
              "gamecpp ambient_io.rs");
// the generator and the sounds' vector Rust reads in place (ambient_io.rs AmbientHead; the sounds are its SoundM)
struct EEAmbientManagerMirror { EeAppAmbientFields mFields; EeAppAmbientCounts mCounts; uint32_t mRandom[4]; void* mSounds[3]; };
static_assert(offsetof(EEAmbientSoundManager, mRandom) == offsetof(EEAmbientManagerMirror, mRandom) && sizeof(URandom) == 16
                  && offsetof(EEAmbientSoundManager, mSounds) == offsetof(EEAmbientManagerMirror, mSounds),
              "gamecpp ambient_io.rs");
// the members the Rust reads in place (gamecpp music_io.rs EeGamecppMusicMembers: the manager's address)
static_assert(offsetof(EEMusicManager, mRandom) == 0 && offsetof(EEMusicManager, mRequestedIntensity) == 16 + 10 * sizeof(void*) + 5 * sizeof(long),
              "gamecpp music_io.rs");
static_assert(kUnitCategoryResource == 1 && kTechEpochPrehistoric == 0, "gamecpp cheats.rs");

// Creates the ambient sound manager, disabled and unpaused, updating every 10 frames
EEAmbientSoundManager::EEAmbientSoundManager() : mRandom(1)
{
    ee_app_ambient_default(this);
}

// Destroys the manager, stopping and discarding every ambient sound
EEAmbientSoundManager::~EEAmbientSoundManager()
{
    ee_app_ambient_stop_sounds(EE_AMBIENT_HOST, false);
    ee_gamecpp_ambient_clear(this);
}

#undef EE_AMBIENT_HOST

// ==== EECameraControl.cpp =========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EECameraControl.cpp (name from RTTI EECameraControl; no __FILE__).
// 0x127584..0x12a54a: gGameVersion's init chain (owner unit inferred), the seven file-static angle limits (0x1275b6..),
// the camera (ctor, ??_G, dtor, the key list, the height clamp, the clipping planes, the interpolation helpers, the
// follow/zoom/scroll movers, the per-frame update), the vector<EECameraKey> COMDATs and EEIsSeen. The unnamed
// 0x1273d7 unit ends at 0x127584, EECheatCodes.cpp starts at 0x12a54a. Names are provisional.
//
// The camera is whole in Rust (rust/crates/ee_game/src/app camera.rs, app and world lane round 1): its plain members are the
// record EeAppCameraFields the class derives from, every body is Rust over the host (the followed units' handles,
// the key list, the units, the terrain mesh, the viewport and the world's switches: ee_game gamecpp camera_io.rs,
// camera_host.rs). This unit keeps the constructor, MoveTo, EEIsSeen and the host's one-statement cases; callers call
// the other members' Rust (rust/game/app.h ee_app_camera_*) directly.
// the camera's Rust mirrors of the GE value classes (they share their storage: the static_assert below), its
// followed units' ids and its host (ee_app camera_ffi.rs; the context is the camera)
template <class R, class T> inline const R* EECameraRust(const T& inValue) { return reinterpret_cast<const R*>(&inValue); }
template <class R, class T> inline R* EECameraRust(T& inValue) { return reinterpret_cast<R*>(&inValue); }
static uint32_t EECameraID(EEUnit* inUnit) { return inUnit != NULL ? EEUnitHandleID(inUnit) : (uint32_t)EE_APP_CAMERA_NO_UNIT; }
#define EE_CAMERA_HOST this, this, ee_gamecpp_camera_host

// the GE value classes and their Rust mirrors share their storage (lle/GERust.h)
static_assert(sizeof(GE3DPoint) == sizeof(EeGe3DPoint) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
                  sizeof(GE3DLine) == sizeof(EeGe3DLine) && sizeof(GEQuaternion) == sizeof(EeGeQuaternion) &&
                  sizeof(EECameraKey) == sizeof(EeAppCameraKey) && offsetof(EECameraKey, mChanged) == offsetof(EeAppCameraKey, mChanged),
              "GE mirrors");

// Constructs the game version string "2002.8.17.v1.00" and registers its destructor to run at exit
UWideString gGameVersion("2002.8.17.v1.00");

extern bool& gFarRearClipping;               // 0x5308d2 (set: the far rear clipping distance; provisional name)

// The limits (0x441e48..0x441eb8), the pitch limits, the clipping distances and the move speeds are Rust's (ee_app
// camera.rs, ee_gfx camera.rs).

// Creates the camera controller with no followed unit or target point, mode 0, zoom 0.5 and no path
EECameraControl::EECameraControl()
{
    ee_gamecpp_camera_new(this, this);
}

void EECameraControl::MoveTo(EEUnit* inUnitA, GE3DPoint inLocationA, bool inFlagA, float inDuration,
                               EEUnit* inUnitB, GE3DPoint inLocationB, bool inFlagB, float inZoom, float inTurnYaw,
                               float inTurnPitch)
{
    EeAppCameraMove theMove = {EECameraID(inUnitA), *EECameraRust<EeGe3DPoint>(inLocationA), inFlagA, inDuration,
                               EECameraID(inUnitB), *EECameraRust<EeGe3DPoint>(inLocationB), inFlagB, inZoom, inTurnYaw,
                               inTurnPitch};
    ee_app_camera_move_to(EE_CAMERA_HOST, &theMove);
}

// ------------------------------------------------------------------------- round 10, lane D: the camera


// (EECore10OpD7 / EECore10OpD7F: all cases ported to Rust)
#undef EE_CAMERA_HOST
#undef P64
#undef CAM
#undef CX

// ==== EECommandLine.cpp ===========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EECommandLine.cpp (file name inferred: no __FILE__, no class of its own; the
// command-line parser Empire Earth.cpp calls after startup (0x12d703; the first pass, 0x12d9e5, only chose whether
// to play the intro movies and is gone with them) with their
// commands "hostgame", "joinbyip", "update_saved_games", "loadgame", "balancer"; placed between EECivilization.cpp
// and the storm unit EEEMStorm.cpp (0x12dba8..), so the name sorts between them). 0x12cac8..0x12dba8: four file
// static UString $E chains ("-", "/t", "\"", "Text-"), loadgame, the saved game / scenario conversion, the command
// matcher, hostgame / joinbyip, EEUIEMSEMultiPlayer's ??_G, the parsers and vector<UString>::clear's COMDATs.
// Unit flags: the exe module set.
extern bool& gGameStateIsMultiplayer;        // 0x52fa88 (cleared when a local server starts; provisional name)

// (EEConvertGameFile and EEUpdateSavedGames, "update_saved_games": ee_game gamecpp saved_games.rs over EECommandLineOp)

// ------------------------------------------------------------------------- the command line's C++ (gamecpp entry.rs)

#define P64(x) ((int64_t)(intptr_t)(x))
#define SPEC ((FSFileSpec*)p)
#define SERVER static_cast<EEServer*>(gCommunications)

// The command line's C++ calls and members (EeGameCpp's lane E section; EEPWorldHelper.cpp's EEPWorldOp default): one
// statement each; the end of the chain

int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEROUnits.cpp
int64_t EECommandLineOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::EntryNewClient: gCommunications = new EEClient;
        break;
    case O::EntryClientSetTries: static_cast<EEClient*>(gCommunications)->SetMaxNumConnectionTrys((long)a[0]);
        break;
    case O::EntryClientStartThreads: static_cast<EEClient*>(gCommunications)->StartThreads();
        break;
    case O::EntryDeleteCommunicationsKeep: EEDeleteCommunications(gCommunications);
        break;
    case O::EntryProcessOnMainMenu: ((UIEvent*)p)->ProcessEvent(gUIManager->GetFormByID(kFormMainMenu), NULL);
        break;
    case O::EntryNewJoinOrHost: return P64(static_cast<EEAction*>(new EEAJoinOrHostAGame((long)a[0], UWideString((const char*)a[1]), UWideString((const char*)a[2]))));
    case O::EntryNewServer: gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true);
        break;
    case O::EntryServerStartThreads: SERVER->StartThreads();
        break;
    case O::EntryServerStopPing: SERVER->StopPing();
        break;
    // "update_saved_games" (gamecpp saved_games.rs)
    default: return EERoUnitsOp(inOp, p, a, f);
    }
    return 0;
}
#undef P64
#undef SPEC
#undef SERVER

// ==== EEEMStorm.cpp ===============================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEEMStorm.cpp (name from RTTI EEEMStorm; no __FILE__). 0x12dba8..0x12ed4e: the
// storm keys and colours ($E chains), the storm route planners (Snow/Rain +4), GetTypeName, EEEMStorm (ctor .. Update)
// and EEAIBPGModifierStormShaper. EECommandLine.cpp ends at 0x12dba8, EEEnvironmentManager.cpp starts at 0x12ed4e.
// Unit flags: the exe's module set. (provisional names)
// (the storm itself, its two unreferenced keys "Storm-Data" and "Environment-Data" and gStormColor, the default
// colour Step's reset writes: ee_game gamecpp weather.rs' Storm, game core round 25)

// (the storms' route planners and shaper, EEStormModifiers.h before: ee_sim::astar modifier_obj.rs)

// ------------------------------------------------------------------------- round 10, lane D: the storm

int64_t EECore10OpD7(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EECameraControl.cpp (the environment manager's, the cheats', the civilization's and the wonder's: EEGameLog.cpp)

static_assert(sizeof(EEEffectHandle) == 4 && kStormRain == 1 && kStormSnow == 2 && kStormHurricane == 3 && kStormBlizzard == 4
                  && kGraphicEffectRain == 0x54 && kGraphicEffectSnow == 0xac
                  && sizeof(EECPASGFlags) == (sizeof(long) + 17 + sizeof(long) - 1) / sizeof(long) * sizeof(long)
                  && sizeof(U2DRectangle<long>) == 4 * sizeof(long) && sizeof(EEAIAStarBounds) == 4 * sizeof(long),
              "gamecpp weather.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define PL ((EEPlayer*)p)
#define POINTS(i) (*(std::vector<U2DPoint<long> >*)a[i])

// the C++ calls of the storm's bodies in Rust (gamecpp weather.rs), one statement each
int64_t EECore10OpD2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::DsLargestLand: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryLand)]));
    case O::DsLargestAny: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryNone)]));
    case O::DsLargestWater: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryWater)]));
    case O::DsRandomCliff: return P64(static_cast<EEAIArea*>(static_cast<EEAIContinent*>(gContinentManager.GetRandomContinent(kContinentCategoryCliff, gPhysics->mRandom))));
    case O::DsRandomHill: return P64(static_cast<EEAIArea*>(static_cast<EEAIHill*>(gContinentManager.GetRandomArea(kAIAreaHill, gPhysics->mRandom, 0))));
    case O::DsPointsNew: return P64(new std::vector<U2DPoint<long> >);
    case O::DsPointsDelete: delete (std::vector<U2DPoint<long> >*)p;
        break;
    case O::DsFindPath: gPathManager.FindPath(NULL, gWorld.GetMap(), *(U2DPoint<long>*)p, *(U2DPoint<long>*)a[4], *(EEAIAStarBounds*)a[0], POINTS(1), 4, 0x6e, (EeAStarModifier*)a[2], &POINTS(3));
        break;
    case O::DsCreateWeather: gWorld.mEffectManager->CreateWeatherEffect(*(std::vector<U2DPoint<long> >*)p, (EEGraphicEffect*)a[0], (EEEffectHandle*)a[1]);
        break;
    case O::DsCancelRequest: gPathManager.CancelAutoPathRequest((EEAutoPathRequest*)p);
        break;
    case O::DsRequestPath: return P64(gPathManager.RequestPath(0, *(U2DPoint<long>*)p, *(U2DPoint<long>*)a[2], (EECPASGFlags*)a[1], 1, 500, (EeAStarModifier*)a[0], 0));
    default: ESVERIFY_AT(inOp == EeGameCpp::UnGetComplex, 1);   // the end of the chain
    }
    return 0;
}
#undef P64
#undef PL
#undef POINTS

// ==== EEEnvironmentManager.cpp ====================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEEnvironmentManager.cpp (name from RTTI EEEnvironmentManager; no __FILE__).
// 0x12ed4e..0x12f4b2: the weather manager (ctor, ??_G, dtor, the storm test, CreateDefault, the update, Load,
// RepairPointers, Save, the effect switch, the storm list, the wind). EEEMStorm.cpp ends at 0x12ed4e, EEGameOptions.cpp
// starts at 0x12f4b2. Unit flags: the exe's module set (provisional names).
// Creates the weather manager, disabled, with no storms, calm wind and at most three storms at a time (the wind's
// limits: ee_game gamecpp weather.rs)
EEEnvironmentManager::EEEnvironmentManager()
{
    ee_gamecpp_env_init(this);
}

// (round 10, lane D: the environment manager's cases are EEGameLog.cpp's EECore11OpB, round 11 lane B)

// out of line from ee/EEEnvironmentManager.h (its Rust function headers stay out of it)
long EEEnvironmentManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_env_load(this, &inFile); }
long EEEnvironmentManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_env_save(this, &outFile); }
EEEnvironmentManager::~EEEnvironmentManager() { ee_gamecpp_env_delete_storms(this); }


// ==== EEGameOptions.cpp ===========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameOptions.cpp (__FILE__ 0x4bf9c4, the ctors' CreateReadWriteLock asserts).
// 0x12f4b2..0x1304e4: the empty player slot's `$E` chain, EEGameOptionsPlayer, EEGameOptions and
// the two table-size helpers; EEGameState::Clear 0x1304e4 starts the next unit. Unit flags: the exe module set.
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")

// (0x529b38, the empty slot every constructor and SetDefaults copied into the sixteen players: a default slot,
// ee_game gamecpp options.rs's EoSlotEmpty)

#include "ee/EEStartingResources.h"

// Creates an empty, closed player slot with no name, colour, team or starting citizens
EEGameOptionsPlayer::EEGameOptionsPlayer()
{
    ee_app_options_player_default(this);
    this->mName = gEmptyString;
}

// Destroys the game options, releasing their lock
EEGameOptions::~EEGameOptions()
{
    TSScheduler::DestroyReadWriteLock(this->mLock);
}

// Copies other game options, replacing each out-of-range setting (load type, resources, variant, epochs, map,
// size, difficulty, speed, wonders, unit limit) with a default (ee_app game_options.rs assign); copies names, flags
// and all sixteen slots as they are. A new game's map type must be a known generator's, else the first one's.
EEGameOptions& EEGameOptions::operator=(const EEGameOptions& inOther)
{
    ee_gamecpp_options_assign(this, &inOther);
    return *this;
}

// out of line from ee/EEGameOptions.h (its Rust function headers stay out of it)
EEGameOptions::EEGameOptions() { ee_gamecpp_options_init(this); }
EEGameOptions::EEGameOptions(const EEGameOptions& inOther) { ee_gamecpp_options_copy(this, &inOther); }

// ==== EEGameState.cpp =============================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameState.cpp (__FILE__ 0x4bfa30 family, Create's asserts). 0x1304e4..0x131b7c
// Clear, RepairRestorables, Init, Create, Reset, the manager setters, EEGetPlayerColor and the
// vector<EETeam>/ESChecksum COMDATs. EEMusicManager.cpp's chains start at 0x131b7c. Unit flags: the exe module set.
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")
extern long gDefaultTerrain;                // EETerrainTable.cpp


// ------------------------------------------------------------------------- the state bodies' C++ (gamecpp state.rs)

int64_t EEStartupOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // below
extern long& gAutoSaveCount;                 // 0x5308b8 (the auto-save count LoadOrSave passes on; provisional name)

#define P64(x) ((int64_t)(intptr_t)(x))
#define ST ((EEGameState*)p)
#define OPT ((EEGameOptions*)p)
#define SLOT ((EEGameOptionsPlayer*)p)
#define PL ((EEPlayer*)p)
#define WSTR(i) (*(UWideString*)a[i])

// The game state's C++ calls and members (EeGameCpp's state section; EEWorld.cpp's EEWorldOp default): one statement
// each
int64_t EEGameStateOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::StChecksumReset: ST->mChecksum = ESChecksum(false);
        break;
    // the game objects a state or a saved-game chunk owns (p the object; gamecpp state.rs, persistent.rs)
    case O::StDeleteMap: delete (EEMap*)p;
        break;
    case O::StDeleteScenario: delete (EEScenarioManager*)p;
        break;
    case O::StDeleteEffects: delete (EEEffectManager*)p;
        break;
    case O::StDeleteEnvironment: delete (EEEnvironmentManager*)p;
        break;
    case O::StNewMap: return P64(new EEMap((long)a[0], (long)a[1], (unsigned long)a[2], gDefaultTerrain));
    case O::StNewEmptyMap: return P64(new EEMap);
    case O::PwUnitCreate: return P64(EEUnit::Create());   // a bare unit for a saved player's load (gamecpp player_hosts.rs)
    case O::StNewScenarioManager: return P64(new EEScenarioManager);
    case O::StNewEffectManager: return P64(new EEEffectManager);
    case O::StNewEnvironmentManager: return P64(new EEEnvironmentManager);
    // the options and their slots
    case O::OptPlayerAssign: *SLOT = *(EEGameOptionsPlayer*)a[0];
        break;
    // the strings, the files and the data path
    case O::FileSpecNew: return P64(new FSFileSpec);
    case O::CampaignNew: return P64(new EECampaign);
    case O::CampaignDelete: delete (EECampaign*)p;
        break;
    // the players
    // ---- the message bodies' C++ calls and members (gamecpp message.rs, msg_host.rs, msg_objs.rs, persistent.rs; were
    // EEMessage.cpp's EEMessageOp, game core round 24): the C++ objects with no Rust path yet (the saved games' C++
    // functions, the C++ records, actions and events made with new, std::vectors of C++ types, EEPlayer's virtuals
    // and event list, the goals' and gates' C++ members, the main game form's main group): one statement each
    case O::NewChatAction: return P64(static_cast<EEAction*>(new EEAAddChatMessage(((EEMRecord*)p)->mString, a[0] != 0)));
    // game core round 24 (were EEServer.cpp's; gamecpp server.rs, mrecord.rs): the C++ objects the session makes
    // game core round 24, fork E (were EEGameLog.cpp's; gamecpp ambient_io.rs, weather.rs): the ambient sounds'
    // std::vector and the environment manager's storms (C++ objects and a std::vector of them)
    default: return EEStartupOp(inOp, p, a, f);   // the start-up's (below)
    }
    return 0;
}
#undef P64
#undef ST
#undef OPT
#undef SLOT
#undef PL
#undef WSTR

// ==== EEMusicManager.cpp ==========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEMusicManager.cpp (__FILE__ 0x4bfd1c). The music thread: 0x131b7c..0x13242b (the
// two fade globals and the thread name first, then the class in definition order; the two fades are file statics,
// each after its first user). Unit flags: the exe's module set. Data: the fade constants 0x441fb0/0x441fb4, the vtable
// 0x441fbc, the song delay constants 0x441fc0/0x441fc4.
// The decisions (the thread's step, start, pause, stop, the song changes, the fades, the intensity rules, the time
// to the next song) are Rust: rust/crates/ee_audio/src/sound music.rs (docs/RUST_PLAN.md R3.6); the thread, its events,
// the wait, the members, the conductor and the trampolines ee_musiccpp_* are ee_game gamecpp music_io.rs. This file
// keeps the constructor's and destructor's forwarders and the songs' score trampoline (the random song is
// preload_media.rs').
extern "C" int32_t ee_musiccpp_song_score_id(void* inSong) { return (int32_t)static_cast<EEMusicObject*>(inSong)->mScoreID; }

// (the music thread, MusicManagerMain: ee_game gamecpp music_io.rs ee_gamecpp_music_main)

// Requests a new music intensity, delaying a drop by five seconds; the music thread applies it
void EEMusicManager::SetIntensity(unsigned long inIntensity)
{
    ee_music_request_intensity(this, (uint32_t)inIntensity);
    this->mSetIntensity->Set();
}

// out of line from ee/EEMusicManager.h (its Rust function headers stay out of it)
EEMusicManager::EEMusicManager(SEConductor* inConductor, long inThreadPriority) : mConductor(inConductor) { ee_gamecpp_music_init(this, inThreadPriority); }
EEMusicManager::~EEMusicManager() { ee_gamecpp_music_destroy(this); }

// ==== EEPreferences.cpp ===========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEPreferences.cpp (file name inferred: no __FILE__ or RTTI; it sorts between
// EEMusicManager.cpp and EETeam.cpp). 0x13242b..0x136b6d: the game preferences (config.yaml; the original: the registry). EEGamePreferences::sDefaultSettings'
// init chain first, then EEGameSettings' dtor and ctor (the defaults), EEGamePreferences' ctor/dtor, IsNotKorean,
// the resource defaults, Load (+ the game options), Save (+ the game options) and SetLastGameOptions.
// The settings file calls are the Rust's (ee_game app settings.rs; the original's URegistry member at +0).
// (gx/GX.h: out of line, for EEScreens.cpp and Empire Earth.cpp, which declare it without the header)
void GXGameSize(unsigned long inPercent, bool inWindowed, unsigned long* outWidth, unsigned long* outHeight)
{
    gx_game_size(inPercent, inWindowed, outWidth, outHeight);
}


// the settings are kept in config.yaml (platform/PlatConfig.h; the original kept them in the registry key
// HKCU\Software\Mad Doc Software\EE-AOC and its "Game Options" subkey)

// 0x529b90 (init chain 0x13242b: ctor 0x132435, atexit 0x13243f, guarded dtor 0x13244b)
EEGameSettings EEGamePreferences::sDefaultSettings;

// port: see EEGamePreferences.h (the camera's farthest zoom, the renderer's and the mixer's settings)

// Creates the default game settings (Direct3D, volumes, scroll speeds, display, network and game options): the plain
// members' are ee_app settings.rs's, the strings empty
EEGameSettings::EEGameSettings()
{
    ee_app_settings_default(this);
    this->mRasterizerName = "Direct3D";
}

// (EEGamePreferences::Load, the settings read from config.yaml: ee_game gamecpp preferences.rs ee_gamecpp_prefs_load,
// which the start-up calls)

// ==== EEWorld.cpp =================================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEWorld.cpp (name from RTTI EEWorld; no __FILE__). 0x137ba3..0x13e967: the game
// world (ctor, ??_G, dtor, the team/diplomacy helpers, the game setup from an EEGameState, the end-of-game statistics,
// the owning setters, the vtable slots), then a file-scope UString("default") whose init chain sits mid-file at
// 0x13c740, the rest of the members (0x13c772..0x13cdb9) and the unit's template COMDATs up to Empire Earth.cpp's
// chains (0x13e967). EEVoting.cpp ends at 0x137ba3. Unit flags: the exe's module set. Names are provisional unless a
// header names them.
// Unit-local declarations of functions and globals no header declares yet (provisional names)
extern bool gLocalPlayerOut;                // 0x4e6099 (ee/EEMessage.h)
extern bool gSightUpdatesEnabled;
extern bool& gAmbientSoundEnabled;           // 0x5308de (the ambient sound switch)
extern bool& gDisplayWeatherEffects;
extern long gHerdUnreadValue;                       // 0x4e5e40 (only use: cleared with `and dword ptr, 0`: an integer)
extern float gViewportHalfWidth;
extern float gViewportXCenter;
extern float gViewportYCenter;
extern UWideString& gWonPlayerName;          // 0x53077c (the WON player name)
extern UString gDefaultCampaignUser;        // 0x52a170 ("default"; defined below, its init chain mid-file)
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")
void EEReportLoadFailure(const UString& inMessage, bool inArg, ESChecksum* inChecksum);

// Creates the game world: the engine's part first (the lock, no players or map, normal game speed and view, a
// population limit of 800: the original's RTSWorld ctor, rts world.rs), then the default settings (time of day 0.35,
// cheats and unit improvements allowed), no managers and empty statistics
EEWorld::EEWorld()
{
    ee_rts_world_construct(this);
    ee_gamecpp_world_init(this);   // the members (ee_game gamecpp world.rs)
}

// Destroys the world, deleting its influence table, ghost units and effect, scenario, environment and calamity
// managers, then the engine's part (the lock, then the map: the original's RTSWorld dtor)
EEWorld::~EEWorld()
{
    ee_gamecpp_world_destroy(this);   // (gamecpp world.rs)
    ee_rts_world_destruct(this);
}

// Adds the world's state and the game's random seed to a sync checksum
void EEWorld::GetChecksum(ESChecksum& ioChecksum)
{
    ee_rts_world_checksum(this, &ioChecksum);   // the players' and the map's (rts world.rs)
    unsigned long theSeed = gUserInterface->mRandomSeed;
    ioChecksum.AddChecksum("EEWorld", theSeed);
}

// Replaces the world's map, deleting the old one
void EEWorld::SetMap(EEMap* inMap)
{
    delete this->mMap;
    this->mMap = inMap;
}

// Creates the influence table for a map and the world's player count
void EEWorld::CreateInfluenceTable(EEMap* inMap)
{
    delete this->mInfluenceTable;   // SetInfluenceTable 0x13c201
    this->mInfluenceTable = new EEInfluenceTable(inMap->mSize, this->mNumPlayers);
}

// Replaces the minimap with a new one for the world's map, viewed by the game state's local player
void EEWorld::CreateMiniMap(EEGameState* inState)
{
    delete gMiniMap;
    gMiniMap = new EEMiniMap((static_cast<GERasterizer*>(ee_ge_rast_active()))->GetScreen(gScreenIndex), 0, static_cast<EEPlayer*>(ee_gamecpp_state_player(inState->mLocalPlayer)));
    ee_gamecpp_minimap_set_map(gMiniMap, this->mMap);
    gEEGameUI.mMiniMapUpdate(gMiniMap);   // EEUIMiniMap::Update (ee/EEGameUI.h)
}

// A file-scope global defined mid-file (its init chain sits between MovePlayerToSlot and UnloadMedia; no reader):
UString gDefaultCampaignUser("default");

// The end-of-game check's world calls (ee_units game_over.rs reads the players and units through the world views)
extern "C" int64_t ee_units_game_over_host(int32_t inOp, int64_t inA, int64_t inB)
{
    switch (inOp) {
    case EE_UNITS_GAME_OVER_DEFEAT_RULE: return EEGetRules().mGameOptions.mDefeatWithoutRecovery;
    case EE_UNITS_GAME_OVER_TEAM_STATE: return ee_gamecpp_wonder_state((size_t)inA);
    case EE_UNITS_GAME_OVER_IS_HUMAN: return gWorld.mPlayers[inA]->IsHuman();
    case EE_UNITS_GAME_OVER_REMOVE: ee_gamecpp_world_remove_player(&gWorld, inB != 0, (unsigned long)inA); return 0;
    case EE_UNITS_GAME_OVER_SET_RESULT: gWorld.mPlayers[inA]->SetGameResult((long)inB); return 0;
    case EE_UNITS_GAME_OVER_CAN_TRAIN: {
        // New (gameoptions.yaml defeat_without_recovery): the means to train a citizen
        EEPlayer* thePlayer = gWorld.mPlayers[inA];
        EETechTreeNode* theCitizen = thePlayer->mTechnologies != NULL ? thePlayer->mTechnologies->Get(kTechCitizen) : NULL;
        return theCitizen == NULL || thePlayer->Dispatch(EE_UNITS_PLAYER_CAN_AFFORD, theCitizen, kUnitTypeCitizen, 1, true) != 0;
    }
    }
    return 0;
}

// Updates the physics timing after the game speed changed
void EEWorld::GameSpeedChanged()
{
    gPhysics->UpdateTiming();
}

// Returns the unit with the id (its top byte is the player), 0 if none
EEUnit* EEWorld::GetUnit(unsigned long inUnitID)
{
    return static_cast<EEUnit*>(static_cast<RTSUnit*>(ee_rts_world_unit(this, inUnitID)));
}

// The C++ calls of RTSWorld's bodies (ee_game rts world.rs WorldCpp; were RTSWorld.cpp's)
extern "C" {
EeRtsWorldFields* ee_rtswcpp_fields(EEWorld* inWorld) { return inWorld; }
void ee_rtswcpp_map_delete(EEMap* inMap) { delete inMap; }
void ee_rtswcpp_checksum_add_world(ESChecksum* ioChecksum, unsigned long inPlayers) { ioChecksum->AddChecksum("RTSWorld", inPlayers); }
}

// ------------------------------------------------------------------------- the world bodies' C++ (gamecpp world.rs)

#define P64(x) ((int64_t)(intptr_t)(x))
#define W ((EEWorld*)p)
#define PL0 (W->mPlayers[a[0]])
#define PL1 (W->mPlayers[a[1]])
#define ST ((EEGameState*)p)
#define PL ((EEPlayer*)p)
#define UN ((EEUnit*)p)
#define CX ((EEComplexUnit*)p)
#define UC ((EEUnitClass*)p)
#define FILE_SPEC (*(FSFileSpec*)p)

int64_t EEGameStateOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// the constants the Rust passes (ee_game gamecpp calamity.rs `k`, `cap`)
static_assert(kActionAttackEnemyUnit == 2001 && kActionCalamityPreCast == 2030 && kActionSpecialLocation == 2032 && kActionIdle == 5000 && kActionOpen == 15000 && kMovementAir == 1 && kMovementSea == 4 && kUnitTypeCapitol == 0x29 && kUnitCategoryGate == 0x19 && kGoalCastCalamity == 11 && kTechConscriptionSpell == 1920 && kEffect2DLightning == 0x8 && kEffect3DDisease == 0x23 && kEffect3DTracerBeam == 0x40 && kCalamityStartSound == 2, "gamecpp calamity.rs");

// The game's bodies' C++ calls and members (ee_game gamecpp: EeGameCpp; were EEGameOps.cpp's entry, game core round 25):
// the world section first, then the game state's and the start-up's; one statement each
extern "C" int64_t ee_gamecpp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the world's members (an address for each plain one)
    // the world's own setters and calls
    case O::WDeleteEnvironment: delete W->mEnvironmentManager;
        break;
    case O::WDeleteScenario: delete W->mScenarioManager;
        break;
    case O::WDeleteInfluence: delete W->mInfluenceTable;
        break;
    case O::GhostDelete: delete (EEGhostUnit*)p;
        break;
    case O::WCopyGameOptions: W->mGameOptions = gGameState.mGameOptions;
        break;
    case O::WSetMap: W->SetMap((EEMap*)a[0]);
        break;
    case O::WSetEffectManager: delete W->mEffectManager;   // the owning setter 0x13a219
        W->mEffectManager = (EEEffectManager*)a[0];
        break;
    case O::WCreateInfluenceTable: W->CreateInfluenceTable((EEMap*)a[0]);
        break;
    case O::WCreateMiniMap: W->CreateMiniMap((EEGameState*)a[0]);
        break;
    case O::WOptionsPlayerGet: *(EEGameOptionsPlayer*)a[1] = W->mGameOptions.mPlayers[a[0]];
        break;
    case O::WOptionsPlayerSet: W->mGameOptions.mPlayers[a[0]] = *(EEGameOptionsPlayer*)a[1];
        break;
    case O::WorldLayoutRegister: EEWorldLayoutRegister();   // port: where Rust's views read the world's objects (ee/EEWorldLayout.h)
        break;
    // the game state
    // the players
    case O::PlUpgradeLoadMedia: PL->mUnitClassUpgrades[a[0]]->Media(EE_UNITS_UPGRADE_MEDIA_LOAD, (long)a[1], PL, NULL);
        break;
    case O::PlUpgradeUnloadMedia: PL->mUnitClassUpgrades[a[0]]->Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD, 0, PL, NULL);
        break;
    // the player's C++ callees (gamecpp player_hosts.rs; were EEPlayer.cpp's host cases, player/tech round 13)
    case O::PlNewPatrolGoal: return P64((EEUnitGoal*)ee_units_goal_new_io(9, true, EE_UNITS_GOAL_NEW_PATROL, (uint64_t)a[0], EEUnitGoal::H((EEComplexUnit*)p), NULL));
    case O::PlHotKeyRemove: gUIManager->GetMainGameForm()->RemoveHotKey(kKeyD, kKeyControl, kKeyNone, kKeyNone, 0);
        break;
    case O::PlHotKeyAdd: gUIManager->GetMainGameForm()->AddHotKey(kKeyD, kKeyControl, kKeyNone, kKeyNone, EECreateScreenEvent(ee_screens_hot_key_unit_selection((int32_t)a[0], false, false, false)), NULL, NULL, NULL, 0, false);
        break;
    case O::PlHerdsPush: ((std::vector<EEHerd*>*)p)->push_back((EEHerd*)a[0]);
        break;
    case O::PlDumpCount: if (((EEUnitStats*)p)->mMediaCount > 0) fprintf(*(FSFileSpec*)a[0], "\t%s has a media count of %ld\n", (const char*)((EEUnitStats*)p)->mUnitClass->mName, ((EEUnitStats*)p)->mMediaCount);
        break;
    case O::TechApplySaved: ((EETechTree*)p)->ApplySavedState(gWorld.mLoadingSavedGame, true);
        break;
    case O::OptionsPlayerNew: return P64(new EEGameOptionsPlayer);
    case O::OptionsPlayerDelete: delete (EEGameOptionsPlayer*)p;
        break;
    // the map, the managers and the globals
    case O::SightRevealScopeNew: return P64(new EESightScope(kSightRevealMap, NULL));   // TSGT (TEST ONLY)
    case O::SightScopeDelete: delete (EESightScope*)p;
        break;
    case O::MiniMapDelete: delete gMiniMap;
        break;
    case O::PickerLock: gUnitPicker.GetLock()->Enter();
        break;
    case O::PickerUnlock: gUnitPicker.GetLock()->Leave();
        break;
    case O::UiEditorClearSelection: gUIManager->GetScenarioEditorForm()->ClearSelection();
        break;
    case O::CampaignProgressNew: return P64(new EECampaignProgress);
    case O::CampaignProgressDelete: delete (EECampaignProgress*)p;
        break;
    case O::CampaignRestoreCivilization: ((EECampaignProgress*)p)->RestoreCivilization(UWideString(gDefaultCampaignUser), ((EEGameState*)a[0])->mGameOptions.mCampaignName, ((EEGameState*)a[0])->mGameOptions.mScenarioName, ((EEGameState*)a[0])->mGameOptions.mCampaignChecksum);
        break;
    case O::MemFileNew: return P64(new FSMemoryFile((unsigned long)a[0], a[1] != 0, (long)a[2]));
    case O::MemFileDelete: delete (FSMemoryFile*)p;
        break;
    // DumpMedia's report (p the file)
    // RecordStatistics' C++ calls and members (gamecpp world_stats.rs; p the world)
    case O::WsPlayer: *(EeAppStatsPlayer*)a[2] = {PL0->GetPlayerID(), PL0->IsHuman(), PlatMbsCmp(reinterpret_cast<const unsigned char*>((const char*)PL0->mName), reinterpret_cast<const unsigned char*>((const char*)*(UWideString*)a[1])) == 0, PL0->mObserverMode, PL0->mDisconnected, PL0->mGameResult, PL0->mSavedGroups.mStats};
        break;
    default: return EEGameStateOp(inOp, p, a, f);   // the game state bodies' (EEGameState.cpp)
    }
    return 0;
}

#undef P64
#undef W
#undef PL0
#undef PL1
#undef ST
#undef PL
#undef UN
#undef CX
#undef UC
#undef FILE_SPEC

// ==== Empire Earth.cpp ============================================================================================
// C:\EEX\Empire Earth\Empire Earth\Empire Earth.cpp (__FILE__ 0x13f2ae's asserts). The game's main unit:
// 0x13e967..0x14622a (its 49 global objects' init chains first, with the inline tables' deleting dtors between them,
// then the functions). Unit flags: the exe's module set. Global names are provisional unless another unit already
// bound them.
#include "rust/game/gamecpp.h"
// TEST ONLY: the UI fixture (EETestFixture.cpp registers its configure step here, at static initialization: this unit
// names no symbol of the test drivers, so they stay out of its dependencies) and the headless simulation's driver
// (ee_game fixture and sim_driver, called directly)
void GXGameSize(unsigned long inPercent, bool inWindowed, unsigned long* outWidth, unsigned long* outHeight);   // gx/GX.h
#include <stdio.h>
#include <string.h>
#include <string>
#include "lle/GETexture.h"

#include "ee/EEEvent.h"
#include "ee/EEDatabase.h"
#include "ee/EEAIUnitTargetingTable.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EECivPowersManager.h"
#include "lle/FSChunk.h"          // FSPersistentList

#include "ee/EEGlobalStorage.h"

class FSPath;
// The ones no header this unit includes declares:
extern UString gU530B88, gCampaignExtension, gPhysicsThreadName, gGraphicsThreadName, gMousePointerThreadName,
    gScenarioEditorThreadName;
extern EEEvent gEvent;
extern EEToHitTable gToHitTable;
extern EEAIUnitTargetingTable gAIUnitTargetingTable;
extern EETerrainTypeTable gTerrainTypeTable;

// The game's globals (gWorld, gPhysics, gUIManager, the subsystem pointers, the save version, ...) are Rust's
// storage (ee_game gamecpp global_objects.rs and globals.rs; ee/EEGlobalStorage.h). The 36 global objects are
// constructed here, where their definitions were, in the order of the original's init chains (0x53e967..0x53f27c),
// each registering its destructor with atexit as its definition did.
// chain at 0x53e999 (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gU530BC8, );
// chain at 0x53e9f7 (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gSavedGameExtension, (".ees"));
// chain at 0x53ea29 (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gScenarioExtension, (".scn"));
// chain at 0x53ea5b (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gU530B88, (".ssa"));
// chain at 0x53ea8d (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gCampaignExtension, (".ssa"));
// chain at 0x53eabf (wrapper)
EE_CONSTRUCT_GLOBAL(GEViewport, gViewport, );
// chain at 0x53eaeb (wrapper)
EE_CONSTRUCT_GLOBAL(EEGamePreferences, gGamePreferences, );
// chain at 0x53eb15 (wrapper)
EE_CONSTRUCT_GLOBAL(EEWorld, gWorld, );
// chain at 0x53eb3f (wrapper)
EE_CONSTRUCT_GLOBAL(EEEvent, gEvent, );
// chain at 0x53eb69 (wrapper)
EE_CONSTRUCT_GLOBAL(EEDatabase, gDatabaseObjects, );
// chain at 0x53ebbd (wrapper)
EE_CONSTRUCT_GLOBAL(EEToHitTable, gToHitTable, );
// chain at 0x53ec06 (wrapper)
EE_CONSTRUCT_GLOBAL(EEAIUnitTargetingTable, gAIUnitTargetingTable, );
// chain at 0x53ec32 (wrapper)
EE_CONSTRUCT_GLOBAL(EEPathManager, gPathManager, );
// chain at 0x53ec5c (wrapper)
EE_CONSTRUCT_GLOBAL(EEAIContinentManager, gContinentManager, );
// chain at 0x53ec86 (wrapper)
EE_CONSTRUCT_GLOBAL(EEWorldTable, gWorldTable, );
// (chains at 0x53ecc6, 0x53ecf0: gTerrainTable and gTerrainColorTable, objects nothing read; gone, game core round 27:
// their classes are views of Rust allocations)
// chain at 0x53ed1b (wrapper)
EE_CONSTRUCT_GLOBAL(EETerrainTypeTable, gTerrainTypeTable, );
// chain at 0x53ed71 (wrapper)
EE_CONSTRUCT_GLOBAL(EEGameState, gGameState, );
// (chain at 0x53ed9b: EEComputerPlayerBehaviorTable, an empty class nothing read; gone, game core round 25)
// chain at 0x53ede4 (wrapper)
EE_CONSTRUCT_GLOBAL(EEUnitSetManager, gUnitSetManager, );
// chain at 0x53ee26 (wrapper)
EE_CONSTRUCT_GLOBAL(EEAEManager, gAEManager, );
// chain at 0x53ee50 (wrapper)
EE_CONSTRUCT_GLOBAL(EEAmbientSoundManager, gAmbientSoundManager, );
// chain at 0x53ee7a (wrapper)
EE_CONSTRUCT_GLOBAL(EECivilizationManager, gCivilizationManager, );
// chain at 0x53eea4 (wrapper)
EE_CONSTRUCT_GLOBAL(EEDoppelgangerManager, gDoppelgangerManager, );
// chain at 0x53eece (wrapper)
EE_CONSTRUCT_GLOBAL(EECivPowersManager, gCivPowersManager, );
// chain at 0x53eef8 (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCRoman, ("AOCRoman"));
// chain at 0x53ef2a (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCPacific, ("AOCPacific"));
// chain at 0x53ef5c (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCAsian, ("AOCAsian"));
// chain at 0x53ef8e (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignEEDemo, ("EEDemo"));
// chain at 0x53efc0 (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignEELearning, ("EELearningCampaign"));
// chain at 0x53eff2 (wrapper)
EE_CONSTRUCT_GLOBAL(UWideString, gU52A280, ("een1ve1s_"));
// chain at 0x53f024 (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gPhysicsThreadName, ("Physics"));
// chain at 0x53f056 (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gGraphicsThreadName, ("Graphics"));
// chain at 0x53f088 (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gDataPreLoadingThreadName, ("DataPreLd"));
// chain at 0x53f0ba (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gMousePointerThreadName, ("MousePtr"));
// chain at 0x53f0ec (wrapper)
EE_CONSTRUCT_GLOBAL(UString, gScenarioEditorThreadName, ("ScenEdit"));
extern FSPath* gCivilizationDataPath;

extern HINSTANCE gInstance;                 // 0x5319d8 (WinMain's instance: gamecpp globals.rs, set by entry.rs)

// (the loading splash screen, EEStartScreen: ee_game gamecpp start_screen.rs; the start-up and shutdown bodies, the
// game timer sTimer 0x5319ec and the start-up video mode 0x52a1a8: startup.rs, which calls them by path)

// Sums a checksum over the directory's files matching the pattern (name order, one encrypted name skipped): file
// bytes, or write time and size when asked
#include <algorithm>
// The original's sort helpers (0x547719..) call FSFileSpec's GetFile (vtable +0x1c), then UString's operator<;
// the comparison object is empty (one byte)
struct EEFileNameSorter {
    bool operator()(const FSFileSpec& inFirst, const FSFileSpec& inSecond) const
    {
        return inFirst.GetFile() < inSecond.GetFile();
    }
};

#include "ee/EEMessage.h"

#include "lle/UIFontTable.h"

// the game view and water ripple constants (.rdata 0x442090..0x4420a8, read from memory by both graphics initializers)
#include "lle/Input System.h"

#include "ee/EEMouse.h"
#include "ee/EEDataPreLoading.h"

#include "lle/UIControl.h"

#include <list>

#include <typeinfo>

// Creates the game state, empty
EEGameState::EEGameState()
    : mChecksum(true)
{
    ee_gamecpp_state_init(this);
}

// Destroys the game state, clearing it
EEGameState::~EEGameState()
{
    ee_gamecpp_state_destroy(this);
}

// the game view in 1600 x 1200 layout units -> the window (reloaded at each use: named consts; 0x44217c, 0x4413bc)


// Database shutdown is defined with the startup family below.




#include "ee/EEButtonObject.h"


#include "lle/Graphics Engine.h"




#include "ee/EEUnitBehavior.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEAnimal.h"
#include "ee/EEUCUpgradeTable.h"
#include "ee/EECPBehavior.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEArtificialIntelligence.h"
#include "ee/EECheatCodes.h"
#include "EEDataTextSpecs.h"

// The generated specs against the record structs the loaders read (the rest are checked by eedata.py check (c)
// against their sources' static_asserts; were EEDataTextFile.cpp's)
static_assert(sizeof(EEWorldTableEntry) == kEEDTSize_EEWorldTableEntry, "dbworld record layout");
static_assert(sizeof(EECPBehavior) == kEEDTSize_EECPBehavior, "dbcpbehavior record layout");
static_assert(sizeof(EeTechTreeRecord) == kEEDTSize_EETechTreeRecord, "dbtechtree record layout");
static_assert(sizeof(EEUnitClassRecord) == kEEDTSize_EEUnitClassRecord, "dbobjects record layout");



// Cleanup routines defined in other units

// ------------------------------------------------------------------------- the start-up's C++ (gamecpp startup.rs)

#include <utility>
#include "rust/ui/bgtableobj.h"
#include "rust/game/tech_tree.h"
#include "rust/render/dx7.h"
#include "rust/render/ge.h"

int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// the constants startup.rs passes
static_assert(IDS_ARIAL == 1 && IDS_TIMES_NEW_ROMAN == 2 && IDS_COURIER_NEW == 3 && IDS_TAHOMA == 4 && IDS_CIVILIZATIONS == 29783 && IDS_EMPIRE_EARTH_ART_OF_CONQUEST_REQUIRES_SOUND == 5865 && IDS_ERROR_CANT_RUN_16EA == 5866 && kSoundHotKeyAlarm == 0x3c2 && kPixelFormatZPrefer16 == 12, "gamecpp startup.rs");
static_assert(sizeof(GEVideoMode) == 5 * sizeof(unsigned long) && sizeof(GE2DPoint) == 2 * sizeof(float) && sizeof(GERectangle) == sizeof(EeGeRectangle), "gamecpp startup.rs");

// the start-up directory as a file spec (the engines' initialisations take one)
static FSFileSpec& EEStartupDirectorySpec()
{
    static FSFileSpec theDirectory;
    theDirectory.SetDirectory(gStartupDirectory);
    return theDirectory;
}

#define P64(x) ((int64_t)(intptr_t)(x))
#define WSTR (*(UWideString*)p)
#define USTR (*(UString*)p)
#define SPEC ((FSFileSpec*)p)
#define SPECS ((std::vector<FSFileSpec>*)p)
#define SETTINGS gGamePreferences.mSettings
#define SCREEN_ID gGamePreferences.mSettings.GetScreenID()
static GEColor sStartupBlack(0.0f, 0.0f, 0.0f);   // the surfaces' clear colour (GESurface::Clear takes a reference)

// The start-up's C++ calls and members (EeGameCpp's start-up section; EEGameStateOp's default): one
// statement each
int64_t EEStartupOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the floating point, the engines
    case O::GeInitialize: return GEInitialize(EEStartupDirectorySpec(), gInstance);
    case O::SeInitialize: return ee_sound_initialize(&EEStartupDirectorySpec(), gGameWindow);
    case O::RegisterShutdownPersistents: return URegisterShutdown(FSPersistentList::Shutdown);
    case O::NewUserInterface: gUserInterface = new EEUserInterface;
        break;
    // the graphics: the managers, the window, the render objects, the fonts
    case O::NewTextureManager: gTextureManager = new GETextureManager(gDataPath);
        break;
    case O::NewModelManager: gModelManager = new GEModelManager(gDataPath);
        break;
    case O::PrefSetRasterizerName: SETTINGS.mRasterizerName = gRasterizer->GetName();
        break;
    case O::CreateGameWindow: return gRasterizer->GetScreen(SCREEN_ID)->CreateAWindow(GE2DPoint(f[0], f[1]), (unsigned long)a[0], (unsigned long)a[1], UString("Empire Earth Expansion"), UString("Empire Earth: The Art of Conquest"), gGameWindow, (long)a[2], NULL);
    case O::DeleteGameWindow: delete std::exchange(gGameWindow, nullptr);
        break;
    case O::RasterizerIsPreferred: return gRasterizer->GetName() == SETTINGS.mRasterizerName;
    case O::RastActivateScreen: return gRasterizer->ActivateScreen(SCREEN_ID, gTextureManager, gGameWindow, SETTINGS.GetScreenMode(), a[0] != 0, (long)a[1]);
    case O::ScreenCapture: return gRasterizer->GetScreen(SCREEN_ID)->Capture(gGameWindow, SETTINGS.GetFullScreen());
    case O::ScreenReleaseWindow: gRasterizer->GetScreen(SCREEN_ID)->Release(gGameWindow);
        break;
    case O::DeleteTextureManager: delete std::exchange(gTextureManager, nullptr);
        break;
    case O::DeleteModelManager: delete std::exchange(gModelManager, nullptr);
        break;
    case O::FontCreate: return P64(UIFontTable::FindOrCreateFont(USTR, (unsigned long)a[0], 2, (unsigned long)a[1]));
    case O::PersistRegister: FSPersistentList::RegisterPersistent((void*)p);   // a prototype Rust allocated (gamecpp persistent.rs)
        break;
    // the data paths and folders
    case O::NewFsPath: return P64(new FSPath);
    // the threads
    case O::NewMusicManager: gMusicManager = new EEMusicManager(&gConductor->GetConductor(), 0);
        break;
    case O::MusicManagerDelete: delete std::exchange(gMusicManager, nullptr);
        break;
    case O::NewGraphics: gGraphics = new EEGraphics(gRasterizer, SCREEN_ID, gMouse, gUIManager, 0);
        break;
    case O::GfxDelete: delete std::exchange(gGraphics, nullptr);
        break;
    case O::NewDataPreLoading: gDataPreLoading = new EEDataPreLoading(0);
        break;
    case O::PreloadDelete: delete std::exchange(gDataPreLoading, nullptr);
        break;
    case O::CommDelete: EEDeleteCommunications(gCommunications);
        break;
    case O::CommDeleteDetached: EEDeleteCommunications(std::exchange(gCommunications, nullptr));
        break;
    case O::UserInterfaceDelete: delete std::exchange(gUserInterface, nullptr);
        break;
    // the sound
    case O::SoundsPoolInit: SESoundManager::InitializeSoundsPool((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2]);
        break;
    // the database
    case O::DbLoadStartingResources: return EEStartingResources::Load(SPEC);
    case O::DbLoadUnitBehavior: return EEUnitBehavior::Load(SPEC);
    case O::DbLoadWorld: return gWorldTable.Load(SPEC);
    case O::DbLoadFamily: return EETerrainTypeTable::LoadDamageTables(SPEC);
    case O::DbLoadColorTable: return EEColorTable::Load(SPEC);
    case O::DbLoadAIUnitTargeting: return EEAIUnitTargetingTable::Load(SPEC);
    case O::DbLoadTerrainType: return EETerrainTypeTable::Load(SPEC);
    case O::DbLoadWeaponToHit: return EEToHitTable::Load(SPEC);
    case O::DbLoadCalamity: return ee_gamecpp_calamity_load_classes(EECalamityManager::GetInstance(), SPEC);
    case O::DbLoadUnitSet: return gUnitSetManager.Load(SPEC);
    case O::DbLoadAreaEffect: return gAEManager.Load(SPEC);
    case O::DbLoadUpgrade: return EEUCUpgradeTable::Load(SPEC);
    case O::DbLoadCPBehavior: return EECPBehavior::Load(SPEC);
    case O::DbLoadGameVariant: return EEGameVariant::Load(SPEC);
    case O::DoppelgangerSetPool: gDoppelgangerManager.mPool.SetSize((unsigned long)a[0], (unsigned long)a[1], 1);
        break;
    case O::DoppelgangerSetComplexPool: gDoppelgangerManager.mComplexPool.SetSize((unsigned long)a[0], (unsigned long)a[1], 1);
        break;
    case O::CalamityManagerDestroy: USingleton<EECalamityManager>::DestroyInstance();
        break;
    case O::DeleteResource: delete gResource;
        break;
    case O::NodePoolDumpStats: UList<EEComplexUnit*>::sNodePool.DumpStats(false);
        break;
    // the game objects
        break;
    case O::MouseLoad: return gMouse->Load(gRasterizer->GetScreen(SCREEN_ID));
    case O::MouseRelease: gMouse->Release();
        break;
    case O::NewUIManager: gUIManager = gEEGameUI.mNewManager(gRasterizer, SETTINGS.GetScreenMode() + 1, SCREEN_ID, "db\\");
        break;
    case O::DeleteUIManager: delete std::exchange(gUIManager, nullptr);
        break;
    case O::NewArtificialIntelligence: gArtificialIntelligence = new EEArtificialIntelligence;
        break;
    case O::DeleteArtificialIntelligence: delete std::exchange(gArtificialIntelligence, nullptr);
        break;
    case O::NewCheatCodes: gCheatCodes = new EECheatCodes;
        break;
    case O::DeleteCheatCodes: delete std::exchange(gCheatCodes, nullptr);
        break;
    // the entry's bodies (gamecpp entry.rs)
    case O::EntrySpecVecNew: return P64(new std::vector<FSFileSpec>);
    case O::EntrySpecVecDelete: delete SPECS;
        break;
    case O::EntrySpecVecPush: SPECS->push_back(*(FSFileSpec*)a[0]);
        break;
    case O::EntrySpecVecSort: std::sort(SPECS->begin(), SPECS->end(), EEFileNameSorter());
        break;
    case O::EntrySpecVecSize: return (int64_t)SPECS->size();
    case O::EntrySpecVecGet: *(FSFileSpec*)a[1] = (*SPECS)[(size_t)a[0]];
        break;
    case O::EntryNeInitialize: return NEInitialize(*SPEC);
    case O::EntryRegisterNeMessages: NEMessage::RegisterKnownMessages();
        break;
    // the game's message factory for every game message type (0x41..0xfd: gamecpp msg_objs.rs) and the game
    // records' deletion (a message's last Dereference: ee_game lle nemsg.rs, by the kind)
    case O::EntryRegisterEeMessages: NEMessage::RegisterBuilder(0x41, 0xfd, [](unsigned char* inMemory) { return (NEMessage*)ee_gamecpp_msg_build(inMemory); });
        break;
    case O::EntryArchiveTimestamp: return gDataPath->GetArchive((unsigned long)a[0]).GetTag(UWideString("Timestamp"), WSTR) == kErrorOK;
    // round 12, fork D (gamecpp window_pump.rs)
    case O::RunNewResource: return (gResource = new UResourceFile((HINSTANCE)a[0])) != NULL;   // the language resources are linked into the exe
    default: return EECore9OpA(inOp, p, a, f);
    }
    return 0;
}

#undef P64
#undef WSTR
#undef USTR
#undef SPEC
#undef SPECS
#undef SETTINGS
#undef SCREEN_ID

// ==== EEGameUtilities.cpp =========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameUtilities.cpp (file name inferred: no __FILE__, no RTTI of its
// own). 0x1482e4..0x1497f4: RTSWorld.cpp and the separate __ftol object end at 0x1482e4, EEPCalamityHelper.cpp starts
// at 0x1497f4. Game-wide helpers: the display-device list gDisplayRasterizers (its `$E` chain opens the unit; Empire
// Earth.cpp fills the settings from it), the local player's sound, the checksum report, the device enumeration, a
// graphic object's frame sound and the camera-space point helper; then the vector COMDATs of the display structs.
// The .rdata 4.0f at 0x4421fc (the sound falloff) and the ESChecksum vtable copy 0x442204 are this unit's.
// Unit flags: the exe module set.
// chain at 0x5482e4 (wrapper)
//   object 0x5319f8  ctor 0x1482ee, registrar 0x148306, atexit dtor 0x148312

// (the bodies: ee_game gamecpp utilities.rs)

// Starts, restarts or updates the sound of a graphic object's animation frame at a location; returns the
// referenced sound instance now playing (the given one when nothing changes)
SESMInstanceNode* PlayAnimationSound(const GE3DPoint& inLocation, EEGraphicObject* inGraphicObject, long inAnimation,
                           SESMInstanceNode* inSound, unsigned long inFrame, bool inStart)
{
    return (SESMInstanceNode*)ee_gamecpp_play_animation_sound(&inLocation, inGraphicObject, inAnimation, inSound, inFrame, inStart);
}

// ---- the game's helpers the actions, the ghosts and the data loading thread use (they were
// EEWonNetAvailableGameFormManager.cpp's: in the UI's unit they put the actions and the ghost units in one
// dependency cycle with the UI; tools/cpp_deps.py, PORT_LEARNINGS "Cycle cuts, round 3")

// Finds the tile under a screen point (picking the visible tile first); false when only the plain map lookup hit
bool EEPointUnitOrTileXY(const GE2DPoint& inPoint, EETile*& outTile, long& outX, long& outY, bool inFlag)
{
    return ee_gamecpp_point_tile_xy(&inPoint, (void**)&outTile, &outX, &outY, inFlag);
}

// Finds the ground point under a screen point; without a pick it uses the tile centre at terrain height and
// returns false
bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag)
{
    return ee_gamecpp_point_unit_or_tile(&inPoint, (void**)&outTile, &outPoint, inFlag);
}

// ------------------------------------------------------------------------- round 10, lane D: the Empire Earth directory's managers and utilities

int64_t EECore10OpD2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEEMStorm.cpp
double EECore10OpD7F(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EECameraControl.cpp

static_assert(kGraphicEffectCommandConfirmationMouseClickNoUnit == 0xd1 && kGraphicEffectCommandConfirmationMouseClickUnit == 0xd3
                  && kServerStateOpen == 0 && kServerStateRunning == 3 && kServerStatePaused == 4
                  && sizeof(GEVideoMode) == 5 * sizeof(unsigned long),
              "gamecpp utilities.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define GO ((EEGraphicObject*)p)
#define NODE ((SESMInstanceNode*)p)
#define CS ((ESChecksum*)p)
#define ERRORS ((std::vector<UString>*)p)
#define SP(i) (*(const GE2DPoint*)a[i])
#define PT(i) (*(GE3DPoint*)a[i])

// the C++ calls and members of lane D's bodies in Rust (gamecpp utilities.rs; EeGameCpp's round 10 lane D section):
// one statement each; the other files' cases follow (EEEMStorm.cpp, EEEnvironmentManager.cpp, EECheatCodes.cpp,
// EECivilization.cpp, EECameraControl.cpp)
int64_t EECore10OpD(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the failure report
    case O::DuNewChecksum: return P64(new ESChecksum(CS->GetIsVerboseMode()));
    case O::DuWorldChecksum: gWorld.GetChecksum(*CS);
        break;
    case O::DuChecksumTotal: return CS->GetTotalChecksum();
    case O::DuChecksumCompare: return CS->Compare(*(ESChecksum*)a[0], *(std::vector<UString>*)a[1]);
    case O::DuChecksumVerbose: return CS->GetIsVerboseMode();
    case O::DuChecksumDelete: delete CS;
        break;
    case O::DuErrorsNew: return P64(new std::vector<UString>);
    case O::DuErrorsDelete: delete ERRORS;
        break;
    case O::DuErrorCount: return (int64_t)ERRORS->size();
    case O::DuErrorAt: return P64((const char*)(*ERRORS)[a[0]]);
    case O::DuSetErrorString: gUIManager->GetMainGameForm()->SetErrorString(UWideString((const char*)a[0]), 0x1c);
        break;
    case O::DuNotifyDisconnect: gCommunications->ProcessLocalUserInput(EENewNEMRecord(kNetMessageClientDisconnectionNotification, {true}), kSlotNone);
        break;
    default: return EECore10OpD2(inOp, p, a, f);
    }
    return 0;
}

long EEOpenSaveGameFile(const UString& inName, const UString& inDirectory, FSFileSpec*& outFile)
{
    return gDataPath->FindFile(inDirectory + inName, outFile);
}

EECampaign::EECampaign()
{
    this->mDirectory = (const char*)(gStartupDirectory + "data\\");
    this->mRequiredCiv = "";
    this->mBackgroundImage = "";
}

extern "C" int64_t ee_campaign_vec_op(uint32_t inOp, uintptr_t p, const char* inText)
{
    if (inOp == 0) return (int64_t)(intptr_t)new std::vector<UWideString>;
    if (inOp == 1) { delete (std::vector<UWideString>*)p; return 0; }
    if (inOp == 2) { ((std::vector<UWideString>*)p)->clear(); return 0; }
    ((std::vector<UWideString>*)p)->push_back(UWideString(inText));
    return 0;
}

long EEProcessTimerExpired() { return ee_screens_cb_timer_expired(); }
long CivBuilderSaveCivilization(const UString& inName, bool inOverwrite)
{
    return ee_screens_cb_save_civilization(reinterpret_cast<const uint8_t*>((const char*)inName), strlen(inName), inOverwrite);
}
#include "lle/GETextureSet.h"
#include "ee/EEDatabaseTables.h"

EEMap::EEMap() { ee_rts_map_construct(this, 0.40824828f); this->mTerrainMesh = new GETerrainMesh; ee_gamecpp_mx_construct_empty(this); }
EEMap::EEMap(long inWidth, long inHeight, unsigned long inPlayerCount, long inTerrain) { ee_rts_map_construct(this, 0.40824828f); this->mTerrainMesh = new GETerrainMesh; ee_gamecpp_mx_construct(this, inWidth, inHeight, inPlayerCount, inTerrain); }
EEMap::~EEMap() { ee_gamecpp_map_destroy(this); ee_rts_map_destruct(this); delete this->mTerrainMesh; }
long EEMap::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_mx_load(this, &inFile, inMajorVersion, inMinorVersion); }
long EEMap::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_mx_save(this, &outFile, inMajorVersion, inMinorVersion); }
void EEMap::GetGroundPoint(const GE3DPoint& inPoint, GE3DPoint& outPoint) { ee_gamecpp_map_ground_point(this->mTerrainMesh->GetRust(), reinterpret_cast<const EeGe3DPoint*>(&inPoint), reinterpret_cast<EeGe3DPoint*>(&outPoint)); }
EEMiniMap::EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer) { ee_rts_minimap_construct(this, inPlayer, inScreen); ee_gamecpp_minimap_construct(this, inMap); }
void EEMiniMap::RefreshView() { if (this->mL12174) ee_gamecpp_minimap_refresh(this); }

int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::MpDeleteTiles: delete[] ((EEMap*)p)->mTileArray; break;
    case O::MpNewTiles: ((EEMap*)p)->mTileArray = new EETile[a[0]]; break;
    case O::MpTileVecNew: return (int64_t)(intptr_t)new std::vector<EETileCoordinate>;
    case O::MpTileVecDelete: delete (std::vector<EETileCoordinate>*)p; break;
    case O::MpTileVecClear: ((std::vector<EETileCoordinate>*)p)->clear(); break;
    case O::MpNewTextureSet: return (int64_t)(intptr_t)new GETextureSet(((EETerrainTable*)p)->mColumns, ((EETerrainTable*)p)->mRows, ((EETerrainTable*)p)->mTextureTileCoverage);
    case O::TlLoadImage: return (int64_t)(intptr_t)gDoppelgangerManager.Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    case O::TlEraseImage: ((EETile*)p)->mDoppelgangers.erase(((EETile*)p)->mDoppelgangers.begin() + a[0]); break;
    default: return EECommandLineOp(inOp, p, a, f);
    }
    return 0;
}

extern "C" void ee_screenscpp_civm_civs_clear(uintptr_t inList) { ((std::vector<EECivilizationEntry>*)inList)->clear(); }
extern "C" void ee_screenscpp_civm_civs_push(uintptr_t inList, uintptr_t inEntry) { ((std::vector<EECivilizationEntry>*)inList)->push_back(*(const EECivilizationEntry*)inEntry); }

void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer) { ee_units_ub_body(EE_UNITS_UB_DO_PREVIEW_WALL, (uint64_t)(uintptr_t)&inTiles, 0, inTechnology, inPlayer, 0); }
extern "C" void* ee_units_uu_host_tiles_new() { return new std::vector<U2DPoint<long> >; }
extern "C" void ee_units_uu_host_tiles_delete(void* inTiles) { delete static_cast<std::vector<U2DPoint<long> >*>(inTiles); }
extern "C" void* ee_units_uu_host_units_new() { return new std::vector<EEUnit*>; }
extern "C" void ee_units_uu_host_units_delete(void* inUnits) { delete static_cast<std::vector<EEUnit*>*>(inUnits); }
extern "C" void ee_units_uu_host_tiles_set(void* outTiles, const long (*inTiles)[2], uint32_t inCount) { static_cast<std::vector<U2DPoint<long> >*>(outTiles)->assign(reinterpret_cast<const U2DPoint<long>*>(inTiles), reinterpret_cast<const U2DPoint<long>*>(inTiles) + inCount); }
extern "C" void ee_units_uu_host_units_set(void* outUnits, const uint64_t* inUnits, uint32_t inCount) { static_cast<std::vector<EEUnit*>*>(outUnits)->assign(reinterpret_cast<EEUnit* const*>(inUnits), reinterpret_cast<EEUnit* const*>(inUnits) + inCount); }
extern "C" void ee_scenariocpp_strings_push_text(void* p, const char* s) { static_cast<std::vector<UWideString>*>(p)->push_back(UWideString(s)); }

EE_CONSTRUCT_GLOBAL_AS(std::vector<EEUnitClass*>, gUnitClassTable, gUnitClassTable, (EEUnitClassCount()));
EEUnitClass::EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel) : UReferenceCounter(URefKind<EEUnitClass>(EeRefKind::UnitClass)) { ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, this, inRecord, inIsComplex, inPhysicsModel); }
EEUnitClass::~EEUnitClass() { ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, this, NULL, 0, 0, 0, NULL, NULL); }
extern "C" void ee_units_uc_cpp_research_resize(void* inClass, size_t inSize) { static_cast<EEUnitClass*>(inClass)->mResearchTechnologies.resize(inSize); }
extern "C" void ee_units_uc_cpp_table_assign(size_t inSize) { gUnitClassTable.assign(inSize, NULL); }
extern "C" uint64_t ee_units_uc_cpp_new_class(long inIsComplex, void* inRecord, void* inPM) { return (uint64_t)(uintptr_t)new EEUnitClass(inIsComplex, static_cast<EEUnitClassRecord*>(inRecord), static_cast<EEPhysicsModel*>(inPM)); }
uint64_t EEUnitClassUpgrade::Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue) { EeUnitsUpgradeMedia m = {reinterpret_cast<void**>(&this->mButton), const_cast<bool*>(&this->mIsLoadingMedia), static_cast<EeUnitsUnitClassUpgradeFields*>(this), this, inPlayer}; return ee_units_upgrade_media(&m, inOp, inArg, inValue); }

#include "rust/sim/world.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEComplexDoppelganger.h"
#include "ee/EEDoppelgangerManager.h"
UMemoryPool<EEComplexUnit> EEComplexUnit::sMemoryPool;
void EEUnitStoreMoved(const void* inModel)
{
    EEComplexUnit* u = reinterpret_cast<EEComplexUnit*>(const_cast<char*>(static_cast<const char*>(inModel)) - offsetof(EEComplexUnit, mPhysicalModel));
    if (u->mInUnitStore) { const GETransformation& loc = u->mPhysicalModel.GetLocation(); ee_units_store_set_location((uint32_t)u->mUnitID, (uintptr_t)u, UFloatBits(loc.GetX()), UFloatBits(loc.GetY()), UFloatBits(loc.GetZ())); }
}
EEUnitVectorItem::EEUnitVectorItem(EEComplexUnit* inUnit) { this->mGoals = ee_units_gq_new((uint64_t)(uintptr_t)inUnit); }
EEUnitVectorItem::EEUnitVectorItem(const EEUnitVectorItem& inItem) { this->mGoals = ee_units_gq_copy(inItem.mGoals); }
EEUnitVectorItem::~EEUnitVectorItem() { ee_units_gq_free(this->mGoals); }
EEUnitVectorItem& EEUnitVectorItem::operator=(const EEUnitVectorItem& inItem) { ee_units_gq_assign(this->mGoals, inItem.mGoals); return *this; }
EEComplexUnit::EEComplexUnit() : mWaypoints(ee_units_waypoints_new()) { this->mAreaEffects = EeAreaEffectList(); this->mAffectingAreaEffects = EeAreaEffectList(); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, static_cast<EEUnit*>(this), NULL, 0, 0); }
EEComplexUnit::~EEComplexUnit() { ee_units_unit_call(EE_UNITS_VC_FREE_NODE, this, 0, 0, 0, 0); ee_screens_ael_clear(&this->mAffectingAreaEffects); ee_screens_ael_clear(&this->mAreaEffects); ee_units_cu_arrays_free(this); ee_units_waypoints_free(this->mWaypoints); }
void EEComplexUnit::Init(EEUnitClass* inClass, const GETransformation& inPlacement, EEPlayer* inPlayer, unsigned long inGoalQueueCount) { ee_units_cu_init(this, inClass, &inPlacement, inPlayer, (uint32_t)inGoalQueueCount); }
EEUnit* EEUnit::Create(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer) { EEUnit* u = new EEUnit; u->Init(inClass, inX, inY, inPlayer); return u; }
extern "C" uint64_t ee_units_unit_create(void* inClass, long inX, long inY, void* inPlayer) { return (uint64_t)(uintptr_t)EEUnit::Create(static_cast<EEUnitClass*>(inClass), inX, inY, static_cast<EEPlayer*>(inPlayer)); }
EEUnit::EEUnit() { ee_rts_unit_construct(this); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, this, NULL, 0, 0); }
EEUnit::~EEUnit() { ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, this, NULL, 0, 0); this->mObjectKind.mValue = 0; ESVERIFY_AT(this->mIsValid == false, 62); ee_units_store_remove_object((uint64_t)(uintptr_t)this); delete this->mTileNode; }
bool EEUnit::CanGather(EEUnit* inUnit, long inX, long inY, bool inIsVisible, bool inIgnoreAmount) { return ee_units_eu_can_gather(this, inUnit, inX, inY, inIsVisible, inIgnoreAmount) != 0; }
void EEUnit::Init(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer) { ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, this, inClass, (int64_t)(uint32_t)inX | (int64_t)((uint64_t)(uint32_t)inY << 32), (int64_t)(uintptr_t)inPlayer); }
void EEUnit::Init(EEUnitClass* inClass, EEPlayer* inPlayer) { ee_units_eu_more(EE_UNITS_EUM_DO_INIT_COMPLEX, this, inClass, 0, (int64_t)(uintptr_t)inPlayer); }
void EEUnit::MoveTo(long inX, long inY, bool inUpdateTiles) { ee_units_eu_body(EE_UNITS_EU_DO_MOVE_TO, this, inX, inY, inUpdateTiles); }
void EEUnit::LastDereference() { ee_units_unit_call(EE_UNITS_VC_LAST_DEREFERENCE, this, 0, 0, 0, 0); }
RTSUnit* RTSResolveUnitID(uint32_t inUnitID) { return static_cast<RTSUnit*>(ee_rts_unit_resolve(inUnitID)); }
uint32_t EEUnitHandleID(const RTSUnit* inUnit) { return ee_rts_unit_handle_id(inUnit); }
bool RTSIsDummyHead(const void* inLink) { return inLink == static_cast<const void*>(&gWorld.mUnits); }
extern "C" uint64_t ee_units_ghost_new(uint64_t inClass, uint64_t inPlayer, bool inNoMedia) { return (uint64_t)(uintptr_t)new EEGhostUnit(reinterpret_cast<EEUnitClass*>((uintptr_t)inClass)->GetUnitType(), reinterpret_cast<EEPlayer*>((uintptr_t)inPlayer), inNoMedia); }
extern "C" int32_t ee_units_cgq_intersects(void* inContext, uint64_t inCandidate, const float (*inLine)[6], int32_t inSegment, uint32_t inLOD, float inScale) { return (*(EEComplexUnit**)inContext)->mPhysicalModel.Intersects(&((EEComplexUnit*)(uintptr_t)inCandidate)->mPhysicalModel, inSegment ? GE3DLine(GE3DPoint((*inLine)[0], (*inLine)[1], (*inLine)[2]), GEVector((*inLine)[3], (*inLine)[4], (*inLine)[5])) : GE3DLine(), inSegment != 0, inLOD, 1.0f, 1.0f, inScale); }
extern "C" void ee_units_cu_leaked_push(uintptr_t inUnit);
extern "C" int64_t ee_units_cu_cpp_pool(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC)
{
    EEComplexUnit* u = static_cast<EEComplexUnit*>(inUnit);
    switch (inOp) {
    case EE_UNITS_CU_T_POOL_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEComplexUnit : EEComplexUnit::sMemoryPool.New());
    case EE_UNITS_CU_T_NODE_POOL_SET_SIZE: UList<EEComplexUnit*>::sNodePool.SetSize((unsigned long)inB, (unsigned long)inC, 3); return 0;
    case EE_UNITS_CU_T_POOL_SET_SIZE: return EEComplexUnit::sMemoryPool.SetSize((unsigned long)inB, (unsigned long)inC, 1);
    case EE_UNITS_CU_T_POOL_DUMP_STATS: EEComplexUnit::sMemoryPool.DumpStats(false); return 0;
    case EE_UNITS_CU_T_POOL_RELEASE: EEComplexUnit::sMemoryPool.Release(); return 0;
    case EE_UNITS_CU_S_LEAKED_GET: { std::vector<EEComplexUnit*> v; EEComplexUnit::sMemoryPool.GetUsed(v); for (EEComplexUnit* p : v) ee_units_cu_leaked_push((uintptr_t)p); return 0; }
    case EE_UNITS_CU_S_POOL_DELETE: EEComplexUnit::sMemoryPool.Delete(u); return 0;
    case EE_UNITS_CU_CONTACT_ADD_HEAD: u->mContacts.AddHead(reinterpret_cast<EEComplexUnit*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_CONTACTS_CLEAR: u->mContacts.Clear(); return 0;
    case EE_UNITS_CU_CONTACTS_REMOVE: u->mContacts.Remove(reinterpret_cast<UListNode<EEComplexUnit*>*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_RESET_GOAL_QUEUES: u->mGoalQueues.clear(); return 0;
    case EE_UNITS_CU_RESIZE_GOAL_QUEUES: u->mGoalQueues.resize((size_t)inB, EEUnitVectorItem(u)); return 0;
    }
    return 0;
}
extern "C" void ee_units_eu_cpp_delete(void* inUnit) { delete static_cast<EEUnit*>(inUnit); }
extern "C" int64_t ee_units_dm_cpp(int32_t inOp, uint64_t inA, int64_t inB, int64_t)
{
    switch (inOp) {
    case EE_UNITS_DM_NEW: return (uint64_t)(uintptr_t)(inB != 0 ? static_cast<EEDoppelganger*>(gDoppelgangerManager.mComplexPool.New()) : gDoppelgangerManager.mPool.New());
    case EE_UNITS_DM_COMPLEX_POOL_DELETE: gDoppelgangerManager.mComplexPool.Delete(reinterpret_cast<EEComplexDoppelganger*>((uintptr_t)inA)); return 0;
    case EE_UNITS_DM_POOL_DELETE: gDoppelgangerManager.mPool.Delete(reinterpret_cast<EEDoppelganger*>((uintptr_t)inA)); return 0;
    case EE_UNITS_DM_TILE_ADD: reinterpret_cast<EEMapTile*>((uintptr_t)inA)->AddDoppelganger(reinterpret_cast<EEDoppelganger*>((uintptr_t)inB)); return 0;
    case EE_UNITS_DM_DG_POOL_DUMP: gDoppelgangerManager.mPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_POOL_RELEASE: gDoppelgangerManager.mPool.Release(); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_DUMP: gDoppelgangerManager.mComplexPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_RELEASE: gDoppelgangerManager.mComplexPool.Release(); return 0;
    }
    return 0;
}

#include "ee/EESEARust.h"
#include "ee/EEUIShell.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEUIMiniMap.h"
void EESEAChangeLoadText::Post(const UWideString& inText) { this->mText = inText; gUserInterface->PostAction(this); }
extern "C" void* ee_screenscpp_see_wrap(EeScreensSeeEvent* inEvent) { return static_cast<UIEvent*>(EESEENew(inEvent)); }
extern "C" void* ee_screenscpp_sea_new(uint32_t inKind, void* inObject, const int32_t* inArgs) { return static_cast<EEAction*>(new EESEARust(inKind, inObject, inArgs[0], inArgs[1], inArgs[2], inArgs[3])); }
extern "C" void* ee_screenscpp_ga_new(uint32_t inKind) { return static_cast<EEAction*>(new EEARust(inKind)); }
static unsigned long sSeaxSel;
extern "C" intptr_t ee_screenscpp_seax_cpp(uint32_t inOp, void* p, void* q, float*, int32_t* i, float*)
{
    switch (inOp) {
    case EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_SET_MESSAGE: static_cast<EEAMouseClick*>(static_cast<EEAction*>(p))->SetMessage(static_cast<EEMessage*>(q)); return 0;
    case EE_SCREENS_SEAX_RADIO_CHECKED: return static_cast<UIRadioButton*>(gUIManager->GetScenarioEditorForm()->GetControlById(i[0]))->GetIsChecked() == true;
    case EE_SCREENS_SEAX_SCREEN_EVENT_NEW: return (intptr_t)EECreateScreenEvent((uint32_t)i[0]);
    case EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER: delete std::exchange(gWorld.mScenarioManager, new EEScenarioManager); return 0;
    case EE_SCREENS_SEAX_NEW_ENVIRONMENT_MANAGER: delete std::exchange(gWorld.mEnvironmentManager, new EEEnvironmentManager); return 0;
    case EE_SCREENS_SEAX_MAP_NEW: return (intptr_t)new EEMap(i[0], i[1], (unsigned long)i[2], i[3]);
    case EE_SCREENS_SEAX_MAP_SET: gWorld.SetMap(static_cast<EEMap*>(p)); return 0;
    case EE_SCREENS_SEAX_PAINT_NEW: return (intptr_t)static_cast<EEAction*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_TERRAIN, i[0], EETerrainTable::Get(i[0])->mColorType));
    case EE_SCREENS_SEAX_MINIMAP_UPDATE: EEUIMiniMap::Update(gMiniMap); return 0;
    case EE_SCREENS_SEAX_OPTIONS_NEW: return (intptr_t)new EEGameOptions;
    case EE_SCREENS_SEAX_OPTIONS_DELETE: delete static_cast<EEGameOptions*>(p); return 0;
    case EE_SCREENS_SEAX_ELEVATION_SELECTION: static_cast<UIComboBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(EE_SCREENS_SE_MAP_ELEVATION_FILE))->GetCurrentSelection(sSeaxSel); return 0;
    case EE_SCREENS_SEAX_SELECTION_GET: return (intptr_t)sSeaxSel;
    case EE_SCREENS_SEAX_SPEC_FILE: static_cast<FSFileSpec*>(p)->SetFile(UString(static_cast<UIComboBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(EE_SCREENS_SE_MAP_ELEVATION_FILE))->GetListBox()->GetData(sSeaxSel) + (i[0] != 0 ? ".txt" : ".dat"))); return 0;
    case EE_SCREENS_SEAX_EDIT_INT: return static_cast<UIEditBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(i[0]))->GetTextAsInt(0);
    }
    return 0;
}

#include "lle/UITextLabel.h"
#include "ee/EESELoadThread.h"
#include "ee/EESaveLoad.h"
GETransformation gMiniMapTransformation;
bool EEIsValidName(const UWideString& inName) { return ee_screens_valid_name(inName, inName.GetLength()); }
extern "C" uintptr_t ee_screenscpp_cbh_reset_players_from(const unsigned long* inPlayers, size_t inCount) { return (uintptr_t) new EEAResetAllPlayerInfo(std::vector<unsigned long>(inPlayers, inPlayers + inCount)); }
static UWideString sGaMsg, sGaFmt;
static UString sGaAddr;
extern "C" int64_t ee_screenscpp_ga_cpp(uint32_t inOp, EeScreensGaFields* r, void* p, int64_t* i, float* f)
{
    EEARust* a = static_cast<EEARust*>(r);
    UITextLabel* chat = static_cast<UITextLabel*>(p);
    EEUIFScenarioEditor* form = gUIManager->GetScenarioEditorForm();
    NESynchronousClient* sync = static_cast<NESynchronousClient*>(gCommunications);
    EEServer* srv = static_cast<EEServer*>(gCommunications);
    switch (inOp) {
    case EE_SCREENS_GA_OP_POST: gUserInterface->PostAction(a); return 0;
    case EE_SCREENS_GA_OP_SELECT_UNITS: return (intptr_t)static_cast<EEMessage*>(EENewSelectUnits(*static_cast<const GERectangle*>(p), i[1], (unsigned char)i[0]));
    case EE_SCREENS_GA_OP_ACTION: return (intptr_t)static_cast<EEAction*>(a);
    case EE_SCREENS_GA_OP_MINI_MAP << 8 | EE_SCREENS_GA_MM_APPLY: gMiniMapTransformation.Apply(a->mPoint, *reinterpret_cast<GE2DPoint*>(f)); return 0;
    case EE_SCREENS_GA_OP_SCROLL << 8 | EE_SCREENS_GA_S_EDGES: *reinterpret_cast<GERectangle*>(f) = a->mEdges; return 0;
    case EE_SCREENS_GA_OP_SCROLL << 8 | EE_SCREENS_GA_S_POLL_RUNNING: return a->mPoll.GetIsRunning();
    case EE_SCREENS_GA_OP_SCROLL << 8 | EE_SCREENS_GA_S_POLL: return a->mPoll.Poll();
    case EE_SCREENS_GA_OP_SCROLL << 8 | EE_SCREENS_GA_S_POLL_START: a->mPoll.Start(); return 0;
    case EE_SCREENS_GA_OP_SCROLL << 8 | EE_SCREENS_GA_S_POLL_STOP: a->mPoll.Stop(); return 0;
    case EE_SCREENS_GAH_N_CHAT_APPEND: chat->AppendText(a->mText); return 0;
    case EE_SCREENS_GAH_N_CHAT_BAR: return (intptr_t)chat->GetScrollBar();
    case EE_SCREENS_GAH_N_CHAT_MAX: return chat->GetScrollBar()->GetSlider()->GetMaxRange();
    case EE_SCREENS_GAH_N_CHAT_CURRENT: return chat->GetScrollBar()->GetSlider()->GetCurrentRangeValue();
    case EE_SCREENS_GAH_N_CHAT_START_LINE: chat->SetStartingDisplayLine(i[1]); return 0;
    case EE_SCREENS_GAH_N_STRING: gResource->GetString(i[1], sGaMsg); return 0;
    case EE_SCREENS_GAH_N_SHOW: gUIManager->DisplayMessage(sGaMsg, true, NULL, i[2] ? (void (*)(UIForm*))ee_screens_join_restart_client : NULL, true); return 0;
    case EE_SCREENS_GAH_N_PAUSE: EEServerCast(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_N_UNPAUSE: EEServerCast(gCommunications)->UnpauseGame(); return 0;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_VALID_NAME: return EEIsValidName(i[1] ? a->mGameName : a->mPlayerName);
    case EE_SCREENS_GAH_N_CLIENT_START: static_cast<EEClient*>(gCommunications)->StartThreads(); return 0;
    case EE_SCREENS_GAH_N_NEW_SERVER: gCommunications = new EEServer(a->mGameName, gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, i[1] != 0); return 0;
    case EE_SCREENS_GAH_N_SERVER_START: srv->StartThreads(); return 0;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_PUBLISHED: return srv->GetGameWasPublished();
    case EE_SCREENS_GAH_N_PLAYER_NAME: gPlayerName = a->mPlayerName; return 0;
    case EE_SCREENS_GAH_N_HOST_NAME: gGamePreferences.mSettings.mHostGameName = a->mGameName; return 0;
    case EE_SCREENS_GAH_N_OPT_COPY: gWorld.mLobbyOptions = gGamePreferences.GetLastGameOptions(); return 0;
    case EE_SCREENS_GAH_N_FORMAT: gResource->GetString(i[1], sGaFmt); return 0;
    case EE_SCREENS_GAH_N_PRINT_TEXT: sprintf(sGaMsg, sGaFmt, (const char*)a->mText); return 0;
    case EE_SCREENS_GAH_N_PRINT_GAME: sprintf(sGaMsg, sGaFmt, (const char*)a->mGameName); return 0;
    case EE_SCREENS_GAH_N_CHAT_LOG: gUserInterface->AddChatLogEntry(sGaMsg, 0); return 0;
    case EE_SCREENS_GAH_N_ADDRESS_GAME: sGaAddr = a->mGameName; return 0;
    case EE_SCREENS_GAH_N_ADDRESS_NAME: sGaAddr = a->mName; return 0;
    case EE_SCREENS_GAH_N_SEARCH_OFF: gCommunications->SearchForGame(false); return 0;
    case EE_SCREENS_GAH_N_CONNECT: return sync->Connect(sGaAddr, UString("EEService"), UWideString(""));
    case EE_SCREENS_GAH_N_NEW_REQUEST: return (intptr_t)EENewNEMRecord(kNetMessageClientConnectionRequest, {i[1] != 0, gBinaryChecksum}, {gGameVersion, a->mPlayerName});
    case EE_SCREENS_GAH_N_SEND_START: sync->SendStartConnectMessage(static_cast<NEMessage*>(p)); return 0;
    case EE_SCREENS_GAH_N_EVENT: return (intptr_t)EECreateScreenEvent(i[1]);
    case EE_SCREENS_GAH_N_OPEN_EVENT: gUIManager->GetFormByID(kFormLobby)->SetFormOpenEvent(static_cast<UIEvent*>(p)); return 0;
    case EE_SCREENS_GAH_N_SIERRA_ID: gGamePreferences.mSettings.mSierraUserID = a->mPlayerName; return 0;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_DETECTED_COUNT: return sync->GetDetectedGameCount();
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_DETECTED: return sync->GetDetectedGame(i[1], a->mFileName, a->mDescription, a->mDetectedName);
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_DETECTED_MATCH: return a->mDescription == "EEService" && a->mDetectedName == a->mGameName;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_CONNECT_DETECTED: return sync->Connect(a->mFileName, a->mDescription, a->mDetectedName);
    case EE_SCREENS_GAH_N_CLEAR_TEXT: a->mText = UWideString(); return 0;
    case EE_SCREENS_GAH_N_CLEAR_GAME_NAME: a->mGameName = UWideString(); return 0;
    case EE_SCREENS_GAH_N_CLEAR_NAME: a->mName = UString(); return 0;
    case EE_SCREENS_GAH_N_KEEP_TEXT: a->mText = gWorld.mPlayers[i[1]]->mName; return 0;
    case EE_SCREENS_GAH_N_KEEP_HUMAN: a->mName = gWorld.mPlayers[i[1]]->mHumanName; return 0;
    case EE_SCREENS_GAH_N_KEEP_GAME_NAME: a->mGameName = gWorld.mPlayers[i[1]]->mName; return 0;
    case EE_SCREENS_GAH_N_NEW_MIGRATED: gCommunications = new EEServer(UWideString("Migrated Server"), gGamePreferences.mSettings.GetNetworkAdapter(), (unsigned long)i[1], (unsigned long)i[2], false, false); return 0;
    case EE_SCREENS_GAH_N_SEND_TO_SERVER: srv->SetSendToSlotForPlayer(gWorld.mCurrentPlayer, kSlotServer); return 0;
    case EE_SCREENS_GAH_N_WAIT_START: srv->StartWaitingForReconnects(i[1]); return 0;
    case EE_SCREENS_GAH_N_MY_SLOT_NONE: sync->SetMySendToSlot(kSlotNone); return 0;
    case EE_SCREENS_GAH_N_NEW_RECONNECT: return (intptr_t)static_cast<NEMessage*>(EENewNEMRecord(kNetMessageClientReconnectionRequest, {gCommunications->GetNumberOfCTsProcessedInPhysics(), gWorld.mCurrentPlayer}));
    case EE_SCREENS_GAH_E_APPLY_IMPROVEMENT: ee_units_player_econ(EEPlayerRefs(static_cast<EEUnit*>(p)->GetPlayer()), EE_UNITS_ECON_APPLY_IMPROVEMENT, NULL, static_cast<EEUnit*>(p)->GetUnitClass()->GetUnitType(), (long)a->mImprovement, i[1] != 0, 0, 0, 0.0f, NULL); return 0;
    case EE_SCREENS_GAH_E_SHOW_UNIT: form->UnitCall(EE_SCREENS_SEUN_SHOW_UNIT, 0, static_cast<EEUnit*>(p)); return 0;
    case EE_SCREENS_GAH_E_HELP: form->UpdateHelpString(); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESET_COUNT: return a->mPlayers.size();
    case EE_SCREENS_GAH_E_APPLY_CIV: ee_screens_civ_apply_file((const char*)gWorld.mPlayers[a->mPlayers[i[1]]]->mCivilizationFile, gWorld.mPlayers[a->mPlayers[i[1]]]); return 0;
    case EE_SCREENS_GAH_E_POST406: form->GetLoadThread()->Post406(reinterpret_cast<void*>(a->mPlayers[i[1]]), reinterpret_cast<void*>(gWorld.mPlayers[a->mPlayers[i[1]]]->GetTechTree()->mStartEpoch)); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESET_POST403: form->GetLoadThread()->Post403(reinterpret_cast<void*>(a->mPlayers[i[1]]), false); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESET_POST407: form->GetLoadThread()->Post407(reinterpret_cast<void*>(a->mPlayers[i[1]]), reinterpret_cast<void*>(gWorld.mPlayers[a->mPlayers[i[1]]]->GetTechTree()->mStartEpoch)); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_SAVE: return SaveGame(a->mFileName, TMGetTime(), a->mFlag, a->mDescription);
    case EE_SCREENS_GAH_E_PAUSE: static_cast<NESynchronousServer*>(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_E_UNPAUSE: static_cast<NESynchronousServer*>(gCommunications)->UnpauseGame(); return 0;
    case EE_SCREENS_GAH_E_SPEC_QUICK: static_cast<FSFileSpec*>(p)->SetFile(UString("EEQuickSave") + a->mName); return 0;
    case EE_SCREENS_GAH_E_SPEC_FILE_NAME: static_cast<FSFileSpec*>(p)->SetFile(a->mFileName); return 0;
    case EE_SCREENS_GAH_E_TEXT_NAME: a->mFileName = GetSaveTextName(UString("EEQuickSave") + a->mName, true); return 0;
    case EE_SCREENS_GAH_E_WRITE: ee_gamecpp_ps_write_save(&a->mFileName, TMGetTime(), static_cast<FSFile*>(static_cast<FSMemoryFile*>(p)), static_cast<FSFile*>(static_cast<FSMemoryFile*>(p))); return 0;
    case EE_SCREENS_GAH_E_SAVE_INTO: static_cast<FSMemoryFile*>(p)->Save(*reinterpret_cast<FSFileSpec*>(i[1])); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESUME_GROUP: form->ResumeCurrentGroup(); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_OBJECT_SELECTION: form->TriggerSubOp(EE_SCREENS_SE_TRIGGER_SCREEN_OBJECT, EE_SCREENS_SEOB_UPDATE_SELECTION); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_LOAD_TEXT: form->SetLoadText(a->mText); return 0;
    }
    return 0;
}

