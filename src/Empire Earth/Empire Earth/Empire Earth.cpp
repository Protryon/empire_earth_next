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
#include "ee/EEAmbientSound.h"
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
#include "ee/EETown.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEPathManager.h"
#include "ee/EEEMStorm.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EECPASGFlags.h"
#include "ee/EEGraphicEffect.h"
#include "lle/UResourceFile.h"
#include "ee/EEHumanPlayer.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEGameState.h"
#include "ee/EECPEngine.h"
#include "ee/EERulesWorld.h"
#include "ee/EEColorTable.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEPCalamityHelper.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "ee/EEGameStateLoader.h"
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
#include "ee/EEFormation.h"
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
// constructors and the forwarders.
// 0x524a88..0x524b34: the original's two EE-level trigonometry caller logs ("UMCos EE-Level", "UMSin EE-Level",
// ESCallerLog, never called), deleted with the class (LLE lane round 1)

// the host (ee_app ambient_ffi.rs): ee_game gamecpp ambient_io.rs; the context is the manager
#define EE_AMBIENT_HOST this, &this->mAnalyzer, this, ee_gamecpp_ambient_host
// no vtables: the manager's record at 0, the analyzer's counts next, a sound's record at 0 (ambient_io.rs)
static_assert(offsetof(EEAmbientSoundManager, mAnalyzer) == (sizeof(EeAppAmbientFields) + alignof(EeAppAmbientCounts) - 1) / alignof(EeAppAmbientCounts) * alignof(EeAppAmbientCounts) && offsetof(EEAmbientSoundManager, mIsPaused) == offsetof(EeAppAmbientFields, mIsPaused)
                  && offsetof(EEAmbientSound, mSoundID) == 0,
              "gamecpp ambient_io.rs");

// Creates the ambient sound manager, disabled and unpaused, updating every 10 frames
EEAmbientSoundManager::EEAmbientSoundManager() : mRandom(1)
{
    ee_app_ambient_default(this);
}

// Destroys the manager, stopping and discarding every ambient sound
EEAmbientSoundManager::~EEAmbientSoundManager()
{
    this->StopSounds();
    this->ClearSounds();
}

// Stops every ambient sound and pauses the manager
void EEAmbientSoundManager::Pause()
{
    ee_app_ambient_stop_sounds(EE_AMBIENT_HOST, true);
}

// Runs one ambient update: day phase, terrain and animal sounds, the fades, then resets the world counters
void EEAmbientSoundManager::Update()
{
    ee_app_ambient_update(EE_AMBIENT_HOST);
}

// Enables or disables the ambient sounds: loads every sound object, or stops and unloads them (slot 0 is skipped)
void EEAmbientSoundManager::SetEnabled(bool inEnabled)
{
    ee_app_ambient_set_enabled(EE_AMBIENT_HOST, inEnabled);
}

// Stops every ambient sound
void EEAmbientSoundManager::StopSounds()
{
    ee_app_ambient_stop_sounds(EE_AMBIENT_HOST, false);
}

// Discards every ambient sound
void EEAmbientSoundManager::ClearSounds()
{
    this->mSounds.clear();
}

// Unpauses the manager, running the next update straight away
void EEAmbientSoundManager::Restart()
{
    this->mIsPaused = false;
    this->mFrameCount = this->mNextUpdateFrame;
}

// out of line from ee/EEAmbientSoundManager.h (its Rust function headers stay out of it)
long EEAmbientSoundManager::Load(FSFile& inFile) { return ee_gamecpp_ambient_load(this, &inFile); }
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
// camera_host.rs). This unit keeps the forwarders, EEIsSeen and the host's one-statement cases.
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

// Returns whether the local player can see a unit
bool EEIsSeen(EEUnit* inUnit)
{
    return EECombatIsSeenBy(inUnit, gWorld.GetCurrentPlayer(), true);
}

// ------------------------------------------------------------------------- round 10, lane D: the camera

int64_t EECore11OpB(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEGameLog.cpp

#define P64(x) ((int64_t)(intptr_t)(x))
#define CAM ((EECameraControl*)p)
#define CX ((EEComplexUnit*)p)

// the C++ calls and members of the camera's bodies in Rust (gamecpp camera_host.rs): p the camera unless noted,
// one statement each; the end of lane D's cases
int64_t EECore10OpD7(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::DkModelCenter: *(GE3DPoint*)a[0] = CX->mPhysicalModel.GetModel()->GetCenterPoint();
        break;
    case O::DkLocationApply: CX->mPhysicalModel.GetLocation().Apply(*(const GE3DPoint*)a[0], *(GE3DPoint*)a[1]);
        break;
    case O::DkSetWorldCamera: gWorld.SetCameraTransformation(CAM->mView);   // a GETransformation (split.rs CPP_VALUES)
        break;
    // round 11, lane B: the camera's host (gamecpp camera_io.rs)
    case O::EcContainerId: return EEUnitHandleID(CX->mContainer);
    case O::EcLocation: *(GETransformation*)a[0] = CX->mPhysicalModel.GetLocation();
        break;
    case O::EcIsSeen: return EEIsSeen((EEUnit*)p);
    case O::EcValidTile: return gWorld.GetMap()->mTerrainMesh.GetIsValidTile(UMFloorUnsigned(f[0]), UMFloorUnsigned(f[1]));
    case O::EcValidPoint: return gWorld.GetMap()->mTerrainMesh.GetIsValidPoint(UMFloorUnsigned(f[0]), UMFloorUnsigned(f[1]));
    case O::EcFrontPlane: *(EeGe3DPlane*)a[0] = *EECameraRust<EeGe3DPlane>(gWorld.GetMap()->mTerrainMesh.GetFrontPlane());
        break;
    case O::EcBackPlane: *(EeGe3DPlane*)a[0] = *EECameraRust<EeGe3DPlane>(gWorld.GetMap()->mTerrainMesh.GetBackPlane());
        break;
    case O::EcLeftPlane: *(EeGe3DPlane*)a[0] = *EECameraRust<EeGe3DPlane>(gWorld.GetMap()->mTerrainMesh.GetLeftPlane());
        break;
    case O::EcRightPlane: *(EeGe3DPlane*)a[0] = *EECameraRust<EeGe3DPlane>(gWorld.GetMap()->mTerrainMesh.GetRightPlane());
        break;
    case O::EcScreenLine: gWorld.GetMap()->GetScreenLine(GE2DPoint(f[0], f[1]), *(GE3DLine*)a[0]);
        break;
    case O::EcLocationOnLine: return gWorld.mMap->GetLocationOnLine(*(GE3DLine*)a[0], *(GE3DPoint*)a[1], true) != NULL;
    default: return EECore11OpB(inOp, p, a, f);
    }
    return 0;
}

double EECore11OpBF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEGameLog.cpp
double EECore10OpD7F(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::DkModelHeight: return CX->mPhysicalModel.GetModel()->GetBoundingBox(0).GetHeight();
    case O::DkCameraFocus: return CX->mStats->GetCameraFocus();
    case O::EcVelocity: return CX->GetVelocity();
    default: return EECore11OpBF(inOp, p, a, f);
    }
}


// out of line from ee/EECameraControl.h (its Rust function headers stay out of it)
void EECameraControl::GetLocation(float inStep, GE3DPoint& outLocation) { ee_app_camera_point(this, 1, inStep, EECameraRust<EeGe3DPoint>(outLocation)); }
void EECameraControl::SetLocation(const GE3DPoint& inLocation, bool inIsImmediate, bool inFollowTerrain) { ee_app_camera_set_location(EE_CAMERA_HOST, EECameraRust<EeGe3DPoint>(inLocation), inIsImmediate, inFollowTerrain); }
void EECameraControl::SetMode(long inMode) { ee_app_camera_set_mode(EE_CAMERA_HOST, inMode); }
void EECameraControl::ClearUnitA() { ee_app_camera_clear_unit_a(EE_CAMERA_HOST); }
void EECameraControl::ClearUnitB() { ee_app_camera_clear_unit_b(EE_CAMERA_HOST); }
void EECameraControl::SetZoom(float inZoom) { ee_app_camera_set_zoom(EE_CAMERA_HOST, inZoom); }
void EECameraControl::GetOffset(float inStep, GE3DPoint& outPoint) { ee_app_camera_point(this, 0, inStep, EECameraRust<EeGe3DPoint>(outPoint)); }
void EECameraControl::GetViewTurn(float inStep, GETransformation& outTransformation) { ee_app_camera_turn(this, 0, inStep, EECameraRust<EeGeTransformation>(outTransformation)); }
void EECameraControl::GetOffsetTurn(float inStep, GETransformation& outTransformation) { ee_app_camera_turn(this, 1, inStep, EECameraRust<EeGeTransformation>(outTransformation)); }
void EECameraControl::SetOffset(const GE3DPoint& inPoint, bool inFlag) { ee_app_camera_set_offset(EE_CAMERA_HOST, EECameraRust<EeGe3DPoint>(inPoint), inFlag); }
void EECameraControl::SetViewTurn(const GETransformation& inTransformation, bool inFlag) { ee_app_camera_set_view_turn(EE_CAMERA_HOST, EECameraRust<EeGeTransformation>(inTransformation), inFlag); }
void EECameraControl::SetOffsetTurn(const GETransformation& inTransformation, bool inFlag) { ee_app_camera_set_offset_turn(EE_CAMERA_HOST, EECameraRust<EeGeTransformation>(inTransformation), inFlag); }
void EECameraControl::GetUnitTurn(EEUnit* inUnit, GETransformation& outTransformation) { ee_app_camera_unit_turn(EE_CAMERA_HOST, EECameraID(inUnit), EECameraRust<EeGeTransformation>(outTransformation)); }
void EECameraControl::StartPath() { ee_app_camera_start_path(EE_CAMERA_HOST); }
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
long EELoadSavedGameFile(const UString& inFileName, bool inFlag1, bool inFlag2, UString inDirectory, bool inArg);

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
    case O::EntrySetPlayerName: gPlayerName = UWideString((const char*)a[0]);
        break;
    case O::EntrySetHostGameName: gGamePreferences.mSettings.mHostGameName = UWideString((const char*)a[0]);
        break;
    case O::EntryPushMainMenu: gUIManager->Push(gUIManager->GetFormByID(kFormMainMenu));
        break;
    case O::EntryNewMultiPlayerEvent: return P64(EECreateScreenEvent(EE_SCREENS_MAIN_MULTI_PLAYER));
    case O::EntryProcessOnMainMenu: ((UIEvent*)p)->ProcessEvent(gUIManager->GetFormByID(kFormMainMenu), NULL);
        break;
    case O::EntryDereferenceEvent: ((UIEvent*)p)->Dereference();
        break;
    case O::EntryNewJoinOrHost: return P64(static_cast<EEAction*>(new EEAJoinOrHostAGame((long)a[0], UWideString((const char*)a[1]), UWideString((const char*)a[2]))));
    case O::EntryPostAction: gUserInterface->PostAction((EEAction*)p);
        break;
    case O::EntryDereferenceAction: ((EEAction*)p)->Dereference();
        break;
    case O::EntryOpenSavedGame: return EEOpenSaveGameFile(UString((const char*)a[0]), "Saved Games\\", *(FSFileSpec**)a[1]);
    case O::EntryOptionsWriteLock: gWorld.mLobbyOptions.mLock->WriteLock();
        break;
    case O::EntryOptionsWriteUnlock: gWorld.mLobbyOptions.mLock->WriteUnlock();
        break;
    case O::EntryOptionsMapTypeOf: gWorld.mLobbyOptions.mMapType = UWideString((const char*)SPEC->GetFile());
        break;
    case O::EntryNewServer: gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true);
        break;
    case O::EntryServerStartThreads: SERVER->StartThreads();
        break;
    case O::EntryServerStopPing: SERVER->StopPing();
        break;
    // "update_saved_games" (gamecpp saved_games.rs)
    case O::UsgSetDirectory: SPEC->SetDirectory(gStartupDirectory + (const char*)a[0]);
        break;
    case O::UsgDelete: SPEC->Delete();
        break;
    case O::UsgCreate: SPEC->Create();
        break;
    case O::UsgFOpenWrite: return SPEC->FOpen("w");
    case O::UsgPuts: fputs((const char*)a[0], (FILE*)*SPEC);
        break;
    case O::UsgFlush: fflush((FILE*)*SPEC);
        break;
    case O::UsgFirstFile: return SPEC->GetFirstFile((const char*)a[0], *(FSFileSpec*)a[1]);
    case O::UsgFileName: return P64((const char*)SPEC->GetFile());
    case O::UsgLoad: return EELoadSavedGameFile((const char*)a[0], true, false, (const char*)a[1], 0);
    case O::UsgSave: return SaveGame((const char*)a[0], (unsigned long)a[1], false, (const char*)a[2]);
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
// Constructs the storm's "Storm-Data" key at startup and destroys it at exit (wrapper, constructor, registrar,
// destructor)
UString EEEMStorm::sStormData("Storm-Data");
// Constructs the storm's "Environment-Data" key at startup and destroys it at exit (wrapper, constructor,
// registrar, destructor)
UString EEEMStorm::sEnvironmentData("Environment-Data");
// Constructs the black storm colour at startup and registers its destructor
GEColor gStormColor;                        // (read by Step: the environment manager's colour when a rain storm ends)

// (the storms' route planners and shaper, EEStormModifiers.h before: ee_sim::astar modifier_obj.rs)

// ------------------------------------------------------------------------- round 10, lane D: the storm

int64_t EECore10OpD7(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EECameraControl.cpp (the environment manager's, the cheats', the civilization's and the wonder's: EEGameLog.cpp)

static_assert(sizeof(EEEffectHandle) == 4 && kStormRain == 1 && kStormSnow == 2 && kStormHurricane == 3 && kStormBlizzard == 4
                  && kGraphicEffectRain == 0x54 && kGraphicEffectSnow == 0xac
                  && sizeof(EECPASGFlags) == (sizeof(long) + 17 + sizeof(long) - 1) / sizeof(long) * sizeof(long)
                  && sizeof(U2DRectangle<long>) == 4 * sizeof(long) && sizeof(EEAIAStarBounds) == 4 * sizeof(long),
              "gamecpp weather.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define S ((EEEMStorm*)p)
#define PL ((EEPlayer*)p)
#define POINTS(i) (*(std::vector<U2DPoint<long> >*)a[i])

// the C++ calls and members of the storm's bodies in Rust (gamecpp weather.rs): p the storm unless noted, one
// statement each
int64_t EECore10OpD2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::DsFields: return P64(static_cast<EeAppStormFields*>(S));
    case O::DsStorm: return P64(&S->mStorm);
    case O::DsRequest: return P64(&S->mRequest);
    case O::DsArea: return P64(&S->mArea);
    case O::DsStart: return P64(&S->mStart);
    case O::DsGoal: return P64(&S->mGoal);
    case O::DsSetName: S->mName = EEEMStorm::GetTypeName((long)a[0]);
        break;
    case O::DsRandomPlayer: return P64(gWorld.mPlayers[gPhysics->GetRandom(1L, gWorld.mNumPlayers - 1)]);
    case O::DsRandomTown: return P64(static_cast<EEAIArea*>(reinterpret_cast<EETown*>((uintptr_t)ee_units_lists_at(PL->mLists, EE_UNITS_LISTS_TOWNS, (unsigned long)gPhysics->GetRandom(0L, (long)(unsigned long)ee_units_lists_len(PL->mLists, EE_UNITS_LISTS_TOWNS) - 1)))));
    case O::DsLargestLand: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryLand)]));
    case O::DsLargestAny: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryNone)]));
    case O::DsLargestWater: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryWater)]));
    case O::DsRandomCliff: return P64(static_cast<EEAIArea*>(static_cast<EEAIContinent*>(gContinentManager.GetRandomContinent(kContinentCategoryCliff, gPhysics->mRandom))));
    case O::DsRandomHill: return P64(static_cast<EEAIArea*>(static_cast<EEAIHill*>(gContinentManager.GetRandomArea(kAIAreaHill, gPhysics->mRandom, 0))));
    case O::DsRandomPoint: { EeHerdPoint q = ee_cp_area_random_point((void*)p); *(U2DPoint<long>*)a[0] = U2DPoint<long>(q.mX, q.mY); }
        break;
    case O::DsRandomLong: return gPhysics->GetRandom((long)a[0], (long)a[1]);
    case O::DsPointsNew: return P64(new std::vector<U2DPoint<long> >);
    case O::DsPointsDelete: delete (std::vector<U2DPoint<long> >*)p;
        break;
    case O::DsFindPath: gPathManager.FindPath(NULL, gWorld.GetMap(), S->mStart, S->mGoal, *(EEAIAStarBounds*)a[0], POINTS(1), 4, 0x6e, (EeAStarModifier*)a[2], &POINTS(3));
        break;
    case O::DsCreateWeather: gWorld.mEffectManager->CreateWeatherEffect(*(std::vector<U2DPoint<long> >*)p, (EEGraphicEffect*)a[0], (EEEffectHandle*)a[1]);
        break;
    case O::DsEffectReference: ((EEE3DRust*)p)->Reference();
        break;
    case O::DsEffectRelease: ((EEE3DRust*)p)->Release();
        break;
    case O::DsEffectBounds: ee_gamecpp_fx_storm_bounds(S->mStorm->mRecord, reinterpret_cast<EeGameCppTileBounds*>(&S->mArea));
        break;
    case O::DsEffectHandle: return ((EEE3DRust*)p)->GetHandle().mValue;
    case O::DsSustain: S->mStorm->mRecord->storm.sustained = a[0] != 0;
        break;
    case O::DsEndEffect: S->mStorm->mRecord->storm.elapsed = S->mStorm->mRecord->storm.duration;
        break;
    case O::DsSetIntensity: S->mStorm->mRecord->storm.intensity = f[0];
        break;
    case O::DsTileCount: return (int64_t)((EEE3DRust*)p)->GetTileCount();
    case O::DsCenter: *(U2DPoint<long>*)a[0] = ((EEE3DRust*)p)->GetCenterPoint();
        break;
    case O::DsCancelRequest: gPathManager.CancelAutoPathRequest((EEAutoPathRequest*)p);
        break;
    case O::DsRequestPath: return P64(gPathManager.RequestPath(0, S->mStart, S->mGoal, (EECPASGFlags*)a[1], 1, 500, (EeAStarModifier*)a[0], 0));
    case O::DsPathClear: S->mPath.clear();
        break;
    case O::DsPathPush: S->mPath.push_back(U2DPoint<long>((long)a[0], (long)a[1]));
        break;
    case O::DsPathLen: return (int64_t)S->mPath.size();
    case O::DsPathAt: *(U2DPoint<long>*)a[1] = S->mPath[a[0]];
        break;
    case O::DsPathResize: S->mPath.resize((size_t)a[0]);
        break;
    case O::DsPopPath: S->mPath.pop_back();
        break;
    case O::DsDistance: return S->mStorm->GetCenterPoint().DistanceToSquared(a[0] != 0 ? S->mGoal : S->mPath.back());
    case O::DsMove: S->mStorm->Move(a[0] != 0 ? S->mGoal : S->mPath.back(), S->mArea);
        break;
    case O::DsResetColor: S->mManager->mC18 = gStormColor;
        break;
    case O::DsPathPointLoad: return S->mPath[a[0]].Load(*(FSFile*)a[1]);
    case O::DsPathPointSave: return S->mPath[a[0]].Save(*(FSFile*)a[1]);
    case O::DsRectLoad: return ((U2DRectangle<long>*)p)->Load(*(FSFile*)a[0]);
    case O::DsRectSave: return ((U2DRectangle<long>*)p)->Save(*(FSFile*)a[0]);
    case O::DsPointLoad: return ((U2DPoint<long>*)p)->Load(*(FSFile*)a[0]);
    case O::DsPointSave: return ((U2DPoint<long>*)p)->Save(*(FSFile*)a[0]);
    default: return EECore10OpD7(inOp, p, a, f);
    }
    return 0;
}
#undef P64
#undef S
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
    : FSPersistent(kPersistentEnvironment)
{
    ee_gamecpp_env_init(this);
}

// (round 10, lane D: the environment manager's cases are EEGameLog.cpp's EECore11OpB, round 11 lane B)

// out of line from ee/EEEnvironmentManager.h (its Rust function headers stay out of it)
long EEEnvironmentManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_env_load(this, &inFile); }
long EEEnvironmentManager::RepairPointers(unsigned long inFirst, unsigned long inSecond) { return ee_gamecpp_env_repair(this); }
long EEEnvironmentManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_env_save(this, &outFile); }
EEEnvironmentManager::~EEEnvironmentManager() { ee_gamecpp_env_delete_storms(this); }
void EEEnvironmentManager::Tick(unsigned long inTime) { if (this->mNextStep <= inTime && this->mIsEnabled == true) ee_gamecpp_env_step(this, inTime); }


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

// Returns the number of game variants
unsigned long EEGetNumberOfGameVariants()
{
    return gGameVariants.size();
}

// Returns the number of starting resource levels
unsigned long EEGetNumberOfResourceLevels()
{
    return EEStartingResources::sTable.size();
}

// out of line from ee/EEGameOptions.h (its Rust function headers stay out of it)
EEGameOptions::EEGameOptions() { ee_gamecpp_options_init(this); }
EEGameOptions::EEGameOptions(const EEGameOptions& inOther) { ee_gamecpp_options_copy(this, &inOther); }
long EEGameOptions::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_options_load(this, inMajorVersion, inMinorVersion, &inFile); }
long EEGameOptions::Save(FSFile& outFile) { return ee_gamecpp_options_save(this, &outFile); }

// ==== EEGameState.cpp =============================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameState.cpp (__FILE__ 0x4bfa30 family, Create's asserts). 0x1304e4..0x131b7c
// Clear, RepairRestorables, Init, Create, Reset, the manager setters, EEGetPlayerColor and the
// vector<EETeam>/ESChecksum COMDATs. EEMusicManager.cpp's chains start at 0x131b7c. Unit flags: the exe module set.
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")
extern long gDefaultTerrain;                // EETerrainTable.cpp


// Returns the colour of a player colour index (the default colour past the table's end)
GEColor EEGetPlayerColor(unsigned long inIndex)
{
    return EEColorTable::GetColor(inIndex);
}

// Returns a starting resource level by index
EEStartingResources* EEGetResourceLevel(long inIndex)
{
    return EEStartingResources::sTable[inIndex];
}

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
    case O::StDeleteMap: delete ST->mMap;
        break;
    case O::StDeleteScenario: delete ST->mScenarioManager;
        break;
    case O::StDeleteEffects: delete ST->mEffectManager;
        break;
    case O::StDeleteCalamity: delete ST->mCalamityHelper;
        break;
    case O::StDeleteEnvironment: delete ST->mEnvironmentManager;
        break;
    case O::StRestorableRepair: ((FSRestorable*)p)->RepairPointers((long)a[0], (unsigned long)a[1]);
        break;
    case O::StNewMap: ST->mMap = new EEMap((long)a[0], (long)a[1], (unsigned long)a[2], gDefaultTerrain);
        break;
    case O::StNewScenarioManager: ST->mScenarioManager = new EEScenarioManager;
        break;
    case O::StNewEffectManager: ST->mEffectManager = new EEEffectManager;
        break;
    case O::StNewCalamityHelper: ST->mCalamityHelper = new EEPCalamityHelper;
        break;
    case O::StNewEnvironmentManager: ST->mEnvironmentManager = new EEEnvironmentManager;
        break;
    case O::CalamityHelperReset: ee_gamecpp_pch_reset(((EEPCalamityHelper*)p), true, true);
        break;
    // the options and their slots
    case O::OptPlayer: return P64(&OPT->mPlayers[a[0]]);
    case O::OptPlayerAssign: *SLOT = *(EEGameOptionsPlayer*)a[0];
        break;
    case O::OptMapType: return P64(&OPT->mMapType);
    case O::OptCampaignNameLength: return OPT->mCampaignName.GetLength();
    case O::OptCopyCampaignName: OPT->mCampaignName = ((EEGameOptions*)a[0])->mCampaignName;
        break;
    case O::OptCopyScenarioName: OPT->mScenarioName = ((EEGameOptions*)a[0])->mScenarioName;
        break;
    case O::OptSetMapName: OPT->mMapName = WSTR(0);
        break;
    case O::OptAssign: *OPT = *(EEGameOptions*)a[0];
        break;
    // the strings, the files and the data path
    case O::ResString: return gResource->GetString((long)a[0], *(UWideString*)p);
    case O::ResStringVerify: ESVERIFY_AT(::gResource->GetString((long)a[0], *(UWideString*)p) == keseOK, (long)a[1]);
        break;
    case O::StrFormatFileError: sprintf(*(UWideString*)p, "%s\n\"%s\"", (const char*)*(UWideString*)p, (const char*)WSTR(0));
        break;
    case O::StrAssignEmpty: *(UWideString*)p = gEmptyString;
        break;
    case O::ArchiveNew: return P64(new FSArchive);
    case O::ArchiveDelete: delete (FSArchive*)p;
        break;
    case O::ArchiveSet: ((FSArchive*)p)->SetArchive(*(FSFileSpec*)a[0]);
        break;
    case O::DataPathAddArchive: gDataPath->AddArchive(*(FSArchive*)p, true);
        break;
    case O::DataPathFindFile: return gDataPath->FindFile(UString(WSTR(0)), *(FSFileSpec**)a[1]);
    case O::UiSetLoadingText: gUserInterface->SetLoadingText((long)a[0]);
        break;
    case O::FileSpecNew: return P64(new FSFileSpec);
    case O::FileSpecSetVolumeStartup: ((FSFileSpec*)p)->SetVolume(gStartupVolume);
        break;
    case O::FileSpecSetStartupData: ((FSFileSpec*)p)->SetDirectory(gStartupDirectory + "data\\" + (a[0] ? "Saved Games\\" : "Scenarios\\"));
        break;
    case O::FileSpecSetFileW: ((FSFileSpec*)p)->SetFile((const char*)WSTR(0));
        break;
    case O::CampaignNew: return P64(new EECampaign);
    case O::CampaignDelete: delete (EECampaign*)p;
        break;
    case O::CampaignFileName: *(UWideString*)p = UWideString("Campaigns\\") + ((EEGameOptions*)a[0])->mCampaignName + gCampaignExtension;
        break;
    case O::CampaignLoad: return ((EECampaign*)p)->Load(WSTR(0), WSTR(1), false);
    case O::ValidateSaveGameFile: return EEValidateSaveGameFile(*(FSFileSpec*)p, WSTR(0));
    case O::LoaderNew: return P64(new EEGameStateLoader(&gGameState));
    case O::LoaderDelete: delete (EEGameStateLoader*)p;
        break;
    case O::LoaderLoad: return ((EEGameStateLoader*)p)->Load(*(FSFileSpec*)a[0]);
    // the players
    case O::PlSetNameFromSlot: PL->mName = ((EEGameOptionsPlayer*)a[0])->mName;
        break;
    case O::NewWorldPlayer: return P64(static_cast<EEPlayer*>(new EEHumanPlayer(UWideString("World"), 0)));
    case O::NewHumanPlayerNamed: return P64(static_cast<EEPlayer*>(new EEHumanPlayer(SLOT->mName, (unsigned long)a[0])));
    case O::PlSetCivilizationPoints: PL->SetCivilizationPoints((long)a[0]);
        break;
    case O::ResourceLevelAmount: return EEGetResourceLevel((long)a[0])->mAmounts[a[1]];
    case O::VecPlayersNew: return P64(new std::vector<EEPlayer*>);
    case O::VecPlayersDelete: delete (std::vector<EEPlayer*>*)p;
        break;
    case O::VecPlayersPush: ((std::vector<EEPlayer*>*)p)->push_back((EEPlayer*)a[0]);
        break;
    case O::VecPlayersSize: return (int64_t)((std::vector<EEPlayer*>*)p)->size();
    case O::CreateRandomMap: return EERandomMap::CreateRandomMap(OPT, *(std::vector<EEPlayer*>*)a[0], (unsigned long)a[1], OPT->mMapType, (unsigned long)a[2], (EEMap*)a[3], *(GE3DPoint*)a[4]);
    case O::LobbyMapTypeScenDefault: gWorld.mLobbyOptions.mMapType = UWideString(UString("ScenDefault") + gScenarioExtension);
        break;
    case O::CxSetPoolSize: EEComplexUnit::SetPoolSize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    // ---- the message bodies' C++ calls and members (gamecpp message.rs, msg_host.rs, msg_objs.rs, persistent.rs; were
    // EEMessage.cpp's EEMessageOp, game core round 24): the C++ objects with no Rust path yet (the saved games' C++
    // functions, the C++ records, actions and events made with new, std::vectors of C++ types, EEPlayer's virtuals
    // and event list, the goals' and gates' C++ members, the main game form's main group): one statement each
    case O::MsgLoadSavedGame: return EELoadSavedGameFile(UString(((EEMRecord*)p)->mString), true, a[0] != 0, UString("data\\Saved Games\\"), 1);
    case O::MsgSaveGame: return SaveGame(UString(((EEMRecord*)p)->mString), (unsigned long)a[0], a[1] != 0, UString("data\\Saved Games\\"));
    case O::TrimAutoSaves: TrimAutoSaves(UString("AutoSave") + UString("*") + gSavedGameExtension, UString("data\\") + UString("Saved Games\\"), gAutoSaveCount);
        break;
    case O::NewStartGameRecord: return P64(static_cast<NEMessage*>(new NEMRecord(kNetMessageStartGame, {(unsigned long)a[0]})));
    case O::NewChatAction: return P64(static_cast<EEAction*>(new EEAAddChatMessage(((EEMRecord*)p)->mString, a[0] != 0)));
    case O::NewTimerExpiredEvent: return P64(static_cast<UIEvent*>(new EEScreenEvent(EE_SCREENS_EV_TIMER_EXPIRED)));
    case O::VecCivUpgradesOfMsg: return P64(new std::vector<EECivUpgrade>(((EEMRecord*)p)->GetList<EECivUpgrade>()));
    case O::VecCivUpgradesDelete: delete (std::vector<EECivUpgrade>*)p;
        break;
    case O::CivRequestUpgrades: EECBRequestUpgrades((unsigned char)a[0], ((EEMRecord*)p)->mString, *(std::vector<EECivUpgrade>*)a[1]);
        break;
    case O::PlAddEvent: PL->mEvents.AddEvent(U2DPoint<long>((long)a[0], (long)a[1]), (long)a[2], (EEPlayer*)a[3], (long)a[4], a[5] != 0);
        break;
    case O::PlFlareReceived: PL->FlareReceived((EEPlayer*)a[0], U2DPoint<long>((long)a[1], (long)a[2]));
        break;
    case O::PlCivAddUpgrades: PL->mCivilization.AddUpgrades(*(std::vector<EECivUpgrade>*)a[0], (long)a[1], true);
        break;
    case O::PlAddResource: PL->AddResource((long)a[0], (long)a[1]);
        break;
    case O::PlTakeResource: PL->TakeResource((long)a[0], (long)a[1]);
        break;
    case O::PlayForLocalSelectionSound: ee_gamecpp_play_for_local(PL, ((EEComplexUnit*)a[0])->mStats->GetSelectionSound(-1));
        break;
    case O::WRemovePlayerFromGame: ((EEWorld*)p)->RemovePlayerFromGame(a[0] != 0, (unsigned long)a[1]);
        break;
    case O::FormationCreate: return P64(EEFormation::Create((long)a[0]));
    case O::FormationDereference: ((EEFormation*)p)->Dereference();
        break;
    case O::CxQueueAddTime: ((EEComplexUnit*)p)->mGoalQueues[a[0]].AddTime((unsigned long)a[1]);
        break;
    case O::BehaviorAt: return P64(EEUnitBehavior::sTable[a[0]]);
    case O::CxQueueGoal: ((EEComplexUnit*)p)->QueueGoal((EEUnitGoal*)a[0], (long)a[1]);
        break;
    case O::NewLocationGoal2D: return P64(static_cast<EEUnitGoal*>(EEUGRust::NewLocation(GE2DPoint(long(a[0]), long(a[1])), false, false, false, 0.0f, false, false)));
    case O::GoalClone: return P64(((EEUnitGoal*)p)->Clone());
    case O::UnloadGoalTransport: return P64(((EEUGRust*)p)->GetUnloadTransport());
    case O::UcUnloadFailedText: return (long)ee_units_uck_dispatch(EE_UNITS_BODY_GET_UNLOAD_FAILED_TEXT_ID, EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>((EEUnitClass*)p), NULL, 0, 0, 0, NULL);
    case O::UcAsGate: return P64(EEUnitClassOfKind<EE_CLASS_KIND_GATE>((EEUnitClass*)p));
    case O::GateSecondPart: return P64(((EEUnitClass*)p)->GetSecondPart((EEComplexUnit*)a[0]));
    case O::GateFourthPart: return P64(((EEUnitClass*)p)->GetFourthPart((EEComplexUnit*)a[0]));
    case O::UcReplantFarm: ((EEUnitClass*)p)->ReplantFarm((EEComplexUnit*)a[0], (EEPlayer*)a[1]);
        break;
    case O::ReplaceUnit: return P64(EEReplaceUnit((EEComplexUnit*)p, (unsigned long)a[0], (EEUnitClass*)a[1]));
    case O::PlaceUnit: EEPlaceUnit((EEComplexUnit*)p, (EEUnitClass*)a[0], (EEPlayer*)a[1], U2DPoint<long>((long)a[2], (long)a[3]), true);
        break;
    case O::CanPlace: return EECanPlace(PL, (long)a[0], (GE3DPoint*)a[1], (long)a[2], (long)a[3], 0, 0);
    case O::EffSetLocalTo: ee_gamecpp_fw_set_local(((EEEffect*)p)->mRecord, (long)a[0]);
        break;
    case O::BuildGate: EEBuildGate(*(EETileCoordinate*)a[0], (long)a[1], (long)a[2], (long)a[3]);
        break;
    case O::MainFormGroup0: return P64(gUIManager->GetMainGameForm()->mMainGroup);
    case O::C11MsgNewRecord: return P64(static_cast<NEMessage*>(new EEMRecord((unsigned char*)p)));
    case O::C11UlongsCount: return (int64_t)((std::vector<unsigned long>*)p)->size();
    case O::C11UlongsAt: return (int64_t)(*(std::vector<unsigned long>*)p)[a[0]];
    case O::C11PickUnits: ee_gamecpp_pz_box(&gUnitPicker, (const GERectangle*)a[0], false, gWorld.GetCurrentPlayer(), (long)a[1], (std::vector<unsigned long>*)p);
        break;
    case O::LcLongVecNew: return (int64_t)(intptr_t)(new std::vector<long>);
    case O::LcLongVecDelete: delete (std::vector<long>*)p;
        break;
    case O::LcLongVecSize: return (int64_t)((std::vector<long>*)p)->size();
    case O::LcLongVecAt: return (*(std::vector<long>*)p)[a[0]];
    // game core round 24 (were EEServer.cpp's; gamecpp server.rs, mrecord.rs): the C++ objects the session makes
    case O::SsNewRecord0: return P64(static_cast<NEMessage*>(new EEMRecord((unsigned char)a[0])));
    case O::SsMsgQueue: gPhysics->QueueServerMessage((NEMessage*)a[0]);
        break;
    case O::SsNewRemovePlayer: return P64(static_cast<EEAction*>(new EEARemovePlayer((unsigned char)a[0], a[1] != 0)));
    case O::SsNewBootClient: return P64(static_cast<EEAction*>(new EEABootClientFromCanceledGame((long)a[0])));
    case O::SsNewServerMigration: return P64(static_cast<EEAction*>(new EEAServerMigration));
    case O::SsPlNameFromMsg: static_cast<EEHumanPlayer*>(PL)->SetName(((EEMRecord*)a[0])->mString);
        break;
    default: return EEStartupOp(inOp, p, a, f);   // the start-up's (below)
    }
    return 0;
}

double EECore9OpAF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EERenderObject.cpp
double EEGameStateOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::RulesSpeedFactor: return EERuleFloat(EEGetRules().mGameOptions.mSpeeds[a[0]].mFactor);
    default: return EECore9OpAF(inOp, p, a, f);
    }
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
// keeps the constructor's and destructor's forwarders and the songs' two trampolines.
extern "C" {
void* ee_musiccpp_random_song(int32_t inEpoch) { return EEMusicObject::GetRandom(inEpoch); }
int32_t ee_musiccpp_song_score_id(void* inSong) { return (int32_t)static_cast<EEMusicObject*>(inSong)->mScoreID; }
}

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
void EEApplyPortSettings(const EEGameSettings& inSettings) { ee_gamecpp_prefs_apply_port(const_cast<EEGameSettings*>(&inSettings)); }

// Creates the default game settings (Direct3D, volumes, scroll speeds, display, network and game options): the plain
// members' are ee_app settings.rs's, the strings empty
EEGameSettings::EEGameSettings()
{
    ee_app_settings_default(this);
    this->mRasterizerName = "Direct3D";
}

// (EEGamePreferences::Load, the settings read from config.yaml: ee_game gamecpp preferences.rs ee_gamecpp_prefs_load,
// which the start-up calls)

// out of line from ee/EEGamePreferences.h (its Rust function headers stay out of it)
void EEGamePreferences::SetLastGameOptions(const EEGameOptions& inOptions) { ee_gamecpp_prefs_set_last_options(this, &inOptions); }
long EEGamePreferences::Save() { return ee_gamecpp_prefs_save(this); }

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
void EEDumpLeakedUnits(FSFileSpec& inFile);
void EEReportLoadFailure(const UString& inMessage, bool inArg, ESChecksum* inChecksum);
void EEUpgradeHitPoints(EEUnitClassUpgrade* inUpgrade, long inType, float inFactor, EEPlayer* inPlayer);

// Takes a player out of the game: marks them out, drops them from their teams, reveals the map to them (except a lost
// scenario), stamps their end time and ends any cinematic; for the local player it redraws the minimap. Its own
// lines: the test profile's harness hook (tools/build.py HARNESS_HOOKS)
void EEWorld::RemovePlayerFromGame(bool inHasWon, unsigned long inPlayerID)
{
    ee_gamecpp_world_remove_player(this, inHasWon, inPlayerID);
}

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

// Grants each player the wonder power 4 population share bonus when they hold it with no enemy holder or only allies
// hold it, and takes it away when only enemies hold it (mixed allies and enemies: no change)
void EEWorld::ApplyShareBonus()
{
    EEPlayerShareBonus(false);   // (ee_units player_units.rs: the player lane, round 2)
}

// Adds the world's state and the game's random seed to a sync checksum
void EEWorld::GetChecksum(ESChecksum& ioChecksum)
{
    ee_rts_world_checksum(this, &ioChecksum);   // the players' and the map's (rts world.rs)
    unsigned long theSeed = gUserInterface->mRandomSeed;
    ioChecksum.AddChecksum("EEWorld", theSeed);
}

// Returns the calamity helper's contagion (plague) manager
EEContagionManager* EEWorld::GetContagionManager()
{
    return (static_cast<EEPCalamityHelper*>(this->mCalamityHelper))->mContagionManager;
}

// Returns whether a map tile's height is below 0
bool EEWorld::IsTileBlocked(unsigned long inX, unsigned long inY)
{
    return this->mMap->GetTile(inX, inY)->GetHeight() < 0.0f;
}

// Replaces the world's map, deleting the old one
void EEWorld::SetMap(EEMap* inMap)
{
    delete this->mMap;
    this->mMap = inMap;
}

// Replaces the scenario manager, deleting the old one
void EEWorld::SetScenarioManager(EEScenarioManager* inManager)
{
    delete this->mScenarioManager;
    this->mScenarioManager = inManager;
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

// Builds the post-game statistics: the history's fields here, the scores, the computers' top-ups, the records' order
// and flags and the computers' play times in Rust (ee_sim app statistics.rs), then the records filled
extern "C" void ee_gamecpp_world_record_statistics(uintptr_t inWorld);   // gamecpp world_stats.rs (cbindgen:ignore: its
                                                                        // statistics imports name a generic)
void EEWorld::RecordStatistics()
{
    ee_gamecpp_world_record_statistics((uintptr_t)this);
}

// Undoes the wonder power 4 population share bonus ApplyShareBonus gave or took for every player
void EEWorld::RemoveShareBonus()
{
    EEPlayerShareBonus(true);   // (ee_units player_units.rs)
}

// Moves a unit to its place in the world's unit list, which is sorted by tile x
void EEWorld::ResortUnit(RTSUnit* inUnit)
{
    ee_gamecpp_world_resort(static_cast<EEUnit*>(inUnit));
}

// Moves the world and viewport camera unless a scenario camera move is running (SetCamera 0x1394b2 unforced): the
// world's camera (RTSWorld's 0x14810b) takes the transformation, its view line, yaw and pitch
void EEWorld::SetCameraTransformation(const GETransformation& inTransformation)
{
    if (this->mScenarioManager == NULL || !this->mScenarioManager->mIsMovingCamera) {
        GEVector theForward(0.0f, 1.0f, 0.0f);
        GEVector theDirection;
        this->mTransformation = inTransformation;
        GE3DPoint thePosition(inTransformation.GetX(), inTransformation.GetY(), inTransformation.GetZ());
        inTransformation.Apply(theForward, theDirection);
        this->mLine.SetStart(thePosition);
        this->mLine.SetDirection(theDirection);
        this->mCameraYaw = ee_ge_um_arctan2(-theDirection.GetX(), theDirection.GetY());
        this->mCameraPitch = ee_ge_um_arccos(-theDirection.GetZ()) - 1.5707964f;
        gViewport.SetCamera(inTransformation);
    }
}

// Replaces the environment (weather) manager, deleting the old one
void EEWorld::SetEnvironmentManager(EEEnvironmentManager* inManager)
{
    delete this->mEnvironmentManager;
    this->mEnvironmentManager = inManager;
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
    case EE_UNITS_GAME_OVER_REMOVE: gWorld.RemovePlayerFromGame(inB != 0, (unsigned long)inA); return 0;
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

// RTSWorld's members (rts world.rs)
void EEWorld::UpdatePlayerPopulationLimit(bool inRecount) { ee_rts_world_update_population_limit(this, inRecount); }
void EEWorld::FlushQueuedPlacements() { ee_rts_world_flush_queued_placements(this); }
void EEWorld::AddUnitEntry(RTSUnit* inUnit, RTSUnit* inInsertAfter) { ee_rts_world_add_unit_entry(this, inUnit, inInsertAfter); }
void EEWorld::SetPlayer(long inIndex, EEPlayer* inPlayer) { ee_rts_world_set_player(this, inIndex, inPlayer); }

// The C++ calls of RTSWorld's bodies (ee_game rts world.rs WorldCpp; were RTSWorld.cpp's)
extern "C" {
EeRtsWorldFields* ee_rtswcpp_fields(EEWorld* inWorld) { return inWorld; }
bool ee_rtswcpp_player_is_active(EEPlayer* inPlayer) { return inPlayer->IsActive() == true; }
void ee_rtswcpp_player_recount(EEPlayer* inPlayer) { inPlayer->RecountPopulation(); }
void ee_rtswcpp_player_delete(EEPlayer* inPlayer) { delete inPlayer; }
void ee_rtswcpp_player_clear(EEPlayer* inPlayer) { inPlayer->Clear(); }
void ee_rtswcpp_player_checksum(EEPlayer* inPlayer, ESChecksum* ioChecksum) { inPlayer->GetChecksum(*ioChecksum); }
RTSUnit* ee_rtswcpp_player_unit(EEPlayer* inPlayer, unsigned long inUnitID) { return inPlayer->GetUnit(inUnitID); }
void ee_rtswcpp_map_delete(EEMap* inMap) { delete inMap; }
void ee_rtswcpp_checksum_add_world(ESChecksum* ioChecksum, unsigned long inPlayers) { ioChecksum->AddChecksum("RTSWorld", inPlayers); }
void ee_rtswcpp_unit_reference(RTSUnit* inUnit) { inUnit->Reference(); }
void ee_rtswcpp_unit_dereference(RTSUnit* inUnit) { inUnit->Dereference(); }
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
double EEGameStateOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// The world bodies' C++ calls and members (EeGameCpp's world section; EEGameOps.cpp's default case): one statement each
int64_t EEWorldOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the world's members (an address for each plain one)
    case O::WFirstUnit: return P64(W->mUnits.mFirst);
    case O::WUnitsHead: return P64(reinterpret_cast<RTSUnit*>(&W->mUnits));
    case O::WCalamityList: return P64(static_cast<EEPCalamityHelper*>(W->mCalamityHelper)->mCalamities);
    case O::WCampaignNameLength: return W->mGameOptions.mCampaignName.GetLength();
    // the world's own setters and calls
    case O::WSetFirstUnitRaw: W->mUnits.mFirst = (RTSUnit*)a[0];
        break;
    case O::WDeleteEnvironment: delete W->mEnvironmentManager;
        break;
    case O::WDeleteScenario: delete W->mScenarioManager;
        break;
    case O::WDeleteCalamityHelper: delete W->mCalamityHelper;
        break;
    case O::WDeleteInfluence: delete W->mInfluenceTable;
        break;
    case O::WCreateGhostLock: TSScheduler::CreateCriticalSection(W->mGhostUnitsLock);
        break;
    case O::WGhostLock: W->mGhostUnitsLock->Enter();
        break;
    case O::WGhostUnlock: W->mGhostUnitsLock->Leave();
        break;
    case O::C13bGhostLockFree: TSScheduler::DestroyCriticalSection(W->mGhostUnitsLock);   // the world's dtor (world.rs ee_gamecpp_world_destroy)
        break;
    case O::GhostDelete: delete (EEGhostUnit*)p;
        break;
    case O::C12PlayerEnemy: return ((EEPlayer*)p)->mEnemies[a[0]] != 0;
    case O::WWriteLock: W->mLock->WriteLock();
        break;
    case O::WWriteUnlock: W->mLock->WriteUnlock();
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
    case O::WClearContinents: gContinentManager.Clear(W->mMap);
        break;
    case O::WCreateMiniMap: W->CreateMiniMap((EEGameState*)a[0]);
        break;
    case O::WSetGameSpeed: W->SetGameSpeed(f[0]);
        break;
    case O::WSetCalamityHelper: if ((FSPersistent*)a[0] != W->mCalamityHelper) {   // 0x13c1ad: the same object is kept
            delete W->mCalamityHelper;
            W->mCalamityHelper = (FSPersistent*)a[0];
        }
        break;
    case O::WOptionsPlayerColorFix: W->mGameOptions.mPlayers[a[0] - 1].mColor = EEColorTable::FindIndex(W->mPlayers[a[0]]->mColor);
        break;
    case O::WOptionsPlayerGet: *(EEGameOptionsPlayer*)a[1] = W->mGameOptions.mPlayers[a[0]];
        break;
    case O::WOptionsPlayerSet: W->mGameOptions.mPlayers[a[0]] = *(EEGameOptionsPlayer*)a[1];
        break;
    case O::WorldLayoutRegister: EEWorldLayoutRegister();   // port: where Rust's views read the world's objects (ee/EEWorldLayout.h)
        break;
    // the game state
    case O::LobbyCampaignNameLength: return gWorld.mLobbyOptions.mCampaignName.GetLength();
        break;
    case O::StReadLock: ST->ReadLock();
        break;
    case O::StReadUnlock: ST->ReadUnlock();
        break;
    case O::StPlayerIsLocalName: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)PL->mName), reinterpret_cast<const unsigned char*>((const char*)(a[0] ? gWonPlayerName : gPlayerName))) == 0;
    case O::ReportGameLoaded: EEReportLoadFailure(UString("Game loaded."), false, &ST->mChecksum);
        break;
    // the players
    case O::PlReleasePending: PL->ReleasePendingUnits();
        break;
    case O::PlAddPendingUnits: PL->AddPendingUnits(a[0] != 0, a[1] != 0);
        break;
    case O::PlNumPending: return (unsigned long)ee_units_lists_len(PL->mLists, EE_UNITS_LISTS_PENDING);
    case O::PlSaveTo: PL->EEPlayer::Save((unsigned long)a[0], (unsigned long)a[1], *(FSMemoryFile*)a[2]);
        break;
    case O::PlLoadFrom: PL->EEPlayer::Load((unsigned long)a[0], (unsigned long)a[1], *(FSMemoryFile*)a[2]);
        break;
    case O::PlRepairPointers: PL->RepairPointers((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::PlUpgradeLoadMedia: PL->mUnitClassUpgrades[a[0]]->LoadMedia(PL, (long)a[1]);
        break;
    case O::PlUpgradeUnloadMedia: PL->mUnitClassUpgrades[a[0]]->UnloadMedia(PL);
        break;
    case O::PlLoadButtons: PL->LoadUnitClassButtons((long)a[0]);
        break;
    case O::PlUnloadClassMedia: PL->UnloadUnitClassMedia((unsigned long)a[0]);
        break;
    case O::PlUnloadClassButtons: PL->UnloadUnitClassButtons((unsigned long)a[0]);
        break;
    case O::PlSetHackClassNone: PL->SetHackUnitClass(kNoUnitClass);
        break;
    case O::PlSetStance: ee_units_player_diplomacy(EEPlayerRefs(PL), 0, (EEPlayer*)a[0], (unsigned long)(long)a[1], (EEMap*)a[2] != NULL);
        break;
    case O::PlColorIsPlayerColor: return EEGetPlayerColor((unsigned long)a[0]) == PL->mColor;
    case O::PlSetPlayerColor: PL->SetColor(EEGetPlayerColor((unsigned long)a[0]));
        break;
    case O::PlCivApplyDeferred: ee_gamecpp_civ_apply_deferred(&PL->mCivilization, PL);
        break;
    case O::PlCivApplyLevel21: ee_gamecpp_civ_apply_level21(&PL->mCivilization);
        break;
    case O::PlCivSetName: PL->mCivilization.SetName(*(UWideString*)a[0]);
        break;
    case O::PlRefreshTownGroups: PL->RefreshTownGroups();
        break;
    case O::PlAddOwnSight: PL->AddOwnSight((EEMapTile*)a[0], (long)a[1], (long)a[2]);
        break;
    case O::PlRemoveOwnSight: PL->RemoveOwnSight((EEMapTile*)a[0]);
        break;
    case O::PlRestartTowns: PL->RestartTowns();
        break;
    case O::PlIsHuman: return PL->IsHuman();
    case O::HumanGetName: *(UWideString*)a[0] = static_cast<EEHumanPlayer*>(PL)->GetName();
        break;
    case O::HumanSetName: static_cast<EEHumanPlayer*>(PL)->SetName(*(UWideString*)a[0]);
        break;
    case O::PlDelete: delete PL;
        break;
    case O::NewHumanPlayer: return P64(static_cast<EEPlayer*>(new EEHumanPlayer));
    case O::NewComputerPlayer: return P64(static_cast<EEPlayer*>(new EEComputerPlayer(*(UWideString*)p, (unsigned long)a[0])));
    case O::CpRefreshResourceCenters: ((EEComputerPlayer*)p)->RefreshResourceCenters();
        break;
    case O::SaveHasTowns: return EESaveHasTowns((unsigned long)a[0], (unsigned long)a[1]);
    case O::PlayerShareBonus: EEPlayerShareBonus(a[0] != 0);
        break;
    case O::TechApplySaved: ((EETechTree*)p)->ApplySavedState(gWorld.mLoadingSavedGame, true);
        break;
    case O::UpgradeUnitType: return ((EEUnitClassUpgrade*)p)->GetUnitClass()->mUnitType;
    case O::UpgradeHitPoints: EEUpgradeHitPoints((EEUnitClassUpgrade*)p, (long)a[0], f[0], (EEPlayer*)a[1]);
        break;
    case O::OptionsPlayerNew: return P64(new EEGameOptionsPlayer);
    case O::OptionsPlayerDelete: delete (EEGameOptionsPlayer*)p;
        break;
    // the units
    case O::UnNext: return P64(static_cast<EEUnit*>(UN->mNext));
    case O::UnTileNext: return P64(static_cast<EEUnit*>(UN->mTileNode->mNext));
    case O::UnTilePrev: return P64(static_cast<EEUnit*>(UN->mTileNode->mPrev));
    case O::UnIsFoundation: return UN->IsFoundation();
    case O::UnLoadMedia: UN->LoadMedia(a[0] != 0);
        break;
    case O::UnSightOnHere: UN->SightOnHere();
        break;
    case O::UnSightOffHere: UN->SightOffHere();
        break;
    case O::UnLink: ee_rts_unit_link(((RTSUnit*)p), (RTSUnit*)a[0]);
        break;
    case O::DummyHead: return P64(RTSDummyHead((RTSUnit*)p));
    case O::RefUnitDereference: ((RTSUnit*)p)->Dereference();
        break;
    case O::UcAddToTile: UC->AddToTile((EEUnit*)a[0]);
        break;
    case O::UcAddToRegion: UC->AddToRegion((EEUnit*)a[0]);
        break;
    case O::LogSkipRemoved: fprintf(stderr, "EE-UNITLIST: placement skips a removed unit (id %08lx, %s, tile %ld,%ld)\n", UN->mUnitID, (const char*)UN->mUnitClass->mName, UN->mTileX, UN->mTileY);
        break;
    case O::LogAfterGone: fprintf(stderr, "EE-UNITLIST: placement after a unit no longer in the list (id %08lx), from the head\n", ((RTSUnit*)p)->mUnitID);
        break;
    // the map, the managers and the globals
    case O::MapFogSeen: ((EEMap*)p)->FogSeen((EEPlayer*)a[0]);
        break;
    case O::MeshReferenceTile: gWorld.mMap->mTerrainMesh.ReferenceTile((long)a[0], (long)a[1]);
        break;
    case O::MeshDereferenceTile: gWorld.mMap->mTerrainMesh.DereferenceTile((long)a[0], (long)a[1]);
        break;
    case O::SightRevealScopeNew: return P64(new EESightScope(kSightRevealMap, NULL));   // TSGT (TEST ONLY)
    case O::SightScopeDelete: delete (EESightScope*)p;
        break;
    case O::InfluenceAddUnit: ee_cp_influence_unit(((EEInfluenceTable*)p)->mTable, true, (uint64_t)(uintptr_t)((EEUnit*)a[0]), (int32_t)((long)a[1]), (int32_t)((long)a[2]));
        break;
    case O::MiniMapDelete: delete gMiniMap;
        break;
    case O::MiniMapSetViewer: gMiniMap->mViewingPlayer = (EEPlayer*)a[0];
        break;
    case O::PickerLock: gUnitPicker.GetLock()->Enter();
        break;
    case O::PickerReset: ee_gamecpp_picker_reset(&gUnitPicker);
        break;
    case O::PickerUnlock: gUnitPicker.GetLock()->Leave();
        break;
    case O::UiEditorForm: return P64(gUIManager->GetScenarioEditorForm());
    case O::UiEditorClearSelection: gUIManager->GetScenarioEditorForm()->ClearSelection();
        break;
    case O::UiPostUpdateBackground: gUserInterface->PostUpdateBackgroundMedia();
        break;
    case O::UiPostPauseInformation: gUserInterface->PostPauseInformation(a[0] != 0);
        break;
    case O::EnvSetEnabled: ee_gamecpp_env_set_enabled(((EEEnvironmentManager*)p), a[0] != 0);
        break;
    case O::EnvFnE123D: ((EEEnvironmentManager*)p)->FnE123D();
        break;
    case O::PathFreePaths: gPathManager.FreePaths();
        break;
    case O::PathReset: gPathManager.Reset();
        break;
    case O::PathRequestPending: gPathManager.RequestPendingPaths((EEMap*)a[0]);
        break;
    case O::EffClearEffects: ee_gfx_manager_clear(((EEEffectManager*)p)->mRust);
        break;
    case O::AeClearEffects: ee_screens_aem_clear_effects((uintptr_t)&gAEManager);
        break;
    case O::CalamitiesDestroy: USingleton<EECalamityManager>::GetInstance()->DestroyCalamities();
        break;
    case O::CalamitiesRestore: USingleton<EECalamityManager>::GetInstance()->Restore(((EEGameState*)a[0])->mMajorVersion, ((EEGameState*)a[0])->mMinorVersion, *(std::vector<EECalamity*>*)p);
        break;
    case O::NewCalamityHelper: return P64(static_cast<FSPersistent*>(new EEPCalamityHelper));
    case O::SoundSetMuted: gSoundManager->SetIsMuted(a[0] != 0);
        break;
    case O::WonNetClearGameList: ee_won_wonnet_call(gWonNet, EeWonNetCall::ClearGameList, 0, 0, 0);
        break;
    case O::ScenarioPrepare: gWorld.mScenarioManager->Prepare();
        break;
    case O::CommNumHumanPlayers: return gCommunications->GetNumHumanPlayers();
    case O::CommSetPlayerNumber: gCommunications->SetPlayerNumber((unsigned long)a[0]);
        break;
    case O::CommIsServer: return gCommunications->IsServer();
    case O::CommCTsProcessed: return gCommunications->GetNumberOfCTsProcessedInPhysics();
    case O::CommServer: return P64(EEServerCast(gCommunications));
    case O::ServerIsPaused: return ((EEServer*)p)->GetIsGamePaused();
    case O::ServerPause: ((EEServer*)p)->PauseGame();
        break;
    case O::ServerUnpause: ((EEServer*)p)->UnpauseGame();
        break;
    case O::ContinentRestoreRegions: ee_astar_cm_restore_loaded(&gContinentManager.mRecord);
        break;
    case O::ContinentBuildRegions: gContinentManager.BuildRegions((EEMap*)a[0]);
        break;
    case O::GraphicsReleaseScene: gGraphics->PostReleaseScene();
        break;
    case O::GraphicsInitialiseScene: gGraphics->PostInitialiseScene();
        break;
    case O::MusicSetIntensity: gMusicManager->SetIntensity((long)a[0]);
        break;
    case O::MusicStart: gMusicManager->Start();
        break;
    case O::CampaignProgressNew: return P64(new EECampaignProgress);
    case O::CampaignProgressDelete: delete (EECampaignProgress*)p;
        break;
    case O::CampaignRestoreCivilization: ((EECampaignProgress*)p)->RestoreCivilization(UWideString(gDefaultCampaignUser), ((EEGameState*)a[0])->mGameOptions.mCampaignName, ((EEGameState*)a[0])->mGameOptions.mScenarioName, ((EEGameState*)a[0])->mGameOptions.mCampaignChecksum);
        break;
    case O::StrNew: return P64(new UWideString);
    case O::StrFree: delete (UWideString*)p;
        break;
    case O::StrComputerName: gResource->GetString(IDS_COMPUTER, *(UWideString*)p);
        break;
    case O::MemFileNew: return P64(new FSMemoryFile((unsigned long)a[0], a[1] != 0, (long)a[2]));
    case O::MemFileRewind: ((FSMemoryFile*)p)->SetPosition(0, kFileOriginBegin, false);
        break;
    case O::MemFileDelete: delete (FSMemoryFile*)p;
        break;
    case O::GfxEffectLoad: EEGraphicEffect::Get((long)a[0])->Load(a[1] != 0);
        break;
    case O::GfxEffectUnload: EEGraphicEffect::Get((long)a[0])->Unload();
        break;
    case O::SoundObjectLoad: EESoundObject::Get((long)a[0])->LoadMedia();
        break;
    case O::SoundObjectUnload: EESoundObject::Get((long)a[0])->UnloadMedia();
        break;
    // DumpMedia's report (p the file)
    case O::DumpBlankLines: fprintf(FILE_SPEC, "\n\n");
        break;
    case O::DumpTextures: ee_ge_texman_dump(gTextureManager->mRust, &FILE_SPEC);
        break;
    case O::DumpModels: ee_ge_modman_dump(gModelManager->mRust, &FILE_SPEC);
        break;
    case O::DumpLeakedUnits: EEDumpLeakedUnits(FILE_SPEC);
        break;
    case O::DumpLeakTitle: fprintf(FILE_SPEC, "REFERENCE COUNTED MEMORY LEAKS\n\n");   // the reference-leak report: its title (nothing tracks references)
        break;
    // RecordStatistics' C++ calls and members (gamecpp world_stats.rs; p the world)
    case O::WsTiles: return ee_gamecpp_map_tile_count(W->mMap);
    case O::WsPlayer: *(EeAppStatsPlayer*)a[2] = {PL0->GetPlayerID(), PL0->IsHuman(), PlatMbsCmp(reinterpret_cast<const unsigned char*>((const char*)PL0->mName), reinterpret_cast<const unsigned char*>((const char*)*(UWideString*)a[1])) == 0, PL0->mObserverMode, PL0->mDisconnected, PL0->mGameResult, PL0->mSavedGroups.mStats};
        break;
    case O::WsBase: return EEStartingResources::sTable[W->mGameOptions.mResources]->mAmounts[a[0]];
    case O::WsLevel: return EEGetResourceLevel(W->mGameOptions.mResources)->mAmounts[a[0]];
    case O::WsStatsSet: gWorld.mPlayers[a[0]]->mSavedGroups.Set((long)a[1], (long)a[2]);
        break;
    default: return EEGameStateOp(inOp, p, a, f);   // the game state bodies' (EEGameState.cpp)
    }
    return 0;
}

double EEWorldOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::VariantFactor: return EEGameVariant::GetGameVariant(W->mGameOptions.GetVariant())->GetFactor((long)a[0]);
    default: return EEGameStateOpF(inOp, p, a, f);
    }
    return 0.0;
}

// out of line from ee/EEWorld.h (its Rust function headers stay out of it)
void EEWorld::Clear() { ee_gamecpp_world_clear(this); }
void EEWorld::Reset() { ee_gamecpp_world_reset(this); }
void EEWorld::SetNumPlayers(unsigned long inNumPlayers) { ee_gamecpp_world_set_count(this, false, inNumPlayers); }
void EEWorld::SetPopulationLimit(unsigned long inLimit) { ee_gamecpp_world_set_count(this, true, inLimit); }
void EEWorld::PlaceQueuedUnits() { ee_gamecpp_world_place_queued(this); }
void EEWorld::ReleaseResourceUser(EEUnit* inUnit) { ee_gamecpp_world_resource_users(this, inUnit, -1); }
void EEWorld::AddResourceUser(EEUnit* inUnit) { ee_gamecpp_world_resource_users(this, inUnit, 1); }
void EEWorld::ScreenToWorld(const GE2DPoint& inPoint, GE3DPoint& outPoint) { ee_gamecpp_world_screen_to_world((const float(*)[2])&inPoint.mX, (float(*)[3])&outPoint.mX); }
EEPlayer* EEWorld::GetPlayerBySlot(unsigned char inSlot) { return (EEPlayer*)ee_gamecpp_world_player_by_slot(this, inSlot); }
void EEWorld::SetDiplomaticStance(unsigned long inPlayerID, long inOther, long inStance) { ee_gamecpp_world_set_stance(this, inPlayerID, inOther, inStance); }
long EEWorld::PauseGame() { return ee_gamecpp_world_pause(true); }
void EEWorld::RemoveDisconnectedPlayer(unsigned long inPlayer) { ee_gamecpp_world_remove_disconnected(this, inPlayer); }
long EEWorld::UnpauseGame() { return ee_gamecpp_world_pause(false); }
void EEWorld::StartGame(EEGameState* inState, bool inLocked) { ee_gamecpp_world_start_game(this, inState, inLocked); }
void EEWorld::ActivateUnit(EEComplexUnit* inUnit) { ee_gamecpp_world_activate(inUnit); }
void EEWorld::DeactivateUnit(EEComplexUnit* inUnit) { ee_gamecpp_world_deactivate(inUnit); }
unsigned long EEWorld::GetResourceUsers(EEUnit* inUnit) { return ee_gamecpp_world_resource_users(this, inUnit, 0); }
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
#include "ee/EEPChecksum.h"
#include "ee/EEPPlayerHelper.h"
#include "ee/EEPWorldHelper.h"
#include "ee/EEPMultiplayerHelper.h"
#include "ee/EEPersistentTemplates.h"

#include "ee/EEGlobalStorage.h"

class FSPath;
// The ones no header this unit includes declares:
extern UString gU530B88, gCampaignExtension, gPhysicsThreadName, gGraphicsThreadName, gMousePointerThreadName,
    gScenarioEditorThreadName;
extern EEEvent gEvent;
extern EEToHitTable gToHitTable;
extern EEAIUnitTargetingTable gAIUnitTargetingTable;
extern EETerrainTable gTerrainTable;
extern EETerrainColorTable gTerrainColorTable;
extern EETerrainTypeTable gTerrainTypeTable;
extern EEComputerPlayerBehaviorTable gComputerPlayerBehaviorTable;

// The game's globals (gWorld, gPhysics, gUIManager, the subsystem pointers, the save version, ...) are Rust's
// storage (ee_game gamecpp global_objects.rs and globals.rs; ee/EEGlobalStorage.h). The 38 global objects are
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
// chain at 0x53eb93 (wrapper)
EE_CONSTRUCT_GLOBAL(EETechTree, gTechTree, );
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
// chain at 0x53ecc6 (wrapper)
EE_CONSTRUCT_GLOBAL(EETerrainTable, gTerrainTable, );
// chain at 0x53ecf0 (wrapper)
EE_CONSTRUCT_GLOBAL(EETerrainColorTable, gTerrainColorTable, );
// chain at 0x53ed1b (wrapper)
EE_CONSTRUCT_GLOBAL(EETerrainTypeTable, gTerrainTypeTable, );
// chain at 0x53ed71 (wrapper)
EE_CONSTRUCT_GLOBAL(EEGameState, gGameState, );
// chain at 0x53ed9b (wrapper)
EE_CONSTRUCT_GLOBAL(EEComputerPlayerBehaviorTable, gComputerPlayerBehaviorTable, );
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

unsigned long EEGetFileChecksum(FSFileSpec& inDirectory, const UString& inPattern, long inUseFileTimes)
{
    return ee_gamecpp_entry_file_checksum(&inDirectory, &inPattern, inUseFileTimes);
}

#include "ee/EEMessage.h"

#include "lle/UIFontTable.h"
#include "ee/EERenderLists.h"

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
    ee_gamecpp_state_clear(this);
}

// the game view in 1600 x 1200 layout units -> the window (reloaded at each use: named consts; 0x44217c, 0x4413bc)

// Sets the viewport to the rectangle (given in 1600x1200 layout units, scaled to the window unless the camera is
// free) and stops camera following
void EESetGameViewRectangle(const GERectangle& inRectangle)
{
    ee_gamecpp_startup_game_view(reinterpret_cast<const EeGeRectangle*>(&inRectangle));
}


// Database shutdown is defined with the startup family below.

#include "ee/EEDisplayDevices.h"

extern std::vector<GETexture*> gU4E8EF0; // defined in EERenderObject.cpp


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



// Cleanup routines defined in other units
void EEReportLeakingUnits();

// ------------------------------------------------------------------------- the start-up's C++ (gamecpp startup.rs)

#include <utility>
#include "rust/ui/bgtableobj.h"
#include "rust/game/tech_tree.h"
#include "rust/render/dx7.h"
#include "rust/render/ge.h"

int64_t EEGraphicsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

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
    case O::WindowHide: PlatWindowShow(gGameWindow->GetOSRepresentation(), 0);
        break;
    case O::MessageShowError: PlatMessageShow(WSTR, *(UWideString*)a[0], PLAT_MESSAGE_ERROR | PLAT_MESSAGE_SYSTEM_MODAL | PLAT_MESSAGE_FOREGROUND);
        break;
    case O::NewUserInterface: gUserInterface = new EEUserInterface;
        break;
    // the graphics: the managers, the window, the render objects, the fonts
    case O::NewTextureManager: gTextureManager = new GETextureManager(gDataPath);
        break;
    case O::NewModelManager: gModelManager = new GEModelManager(gDataPath);
        break;
    case O::TexturesSetPath: ee_ge_texman_set_path(gTextureManager->mRust, gDataPath);
        break;
    case O::ModelsSetPath: ee_ge_modman_set_path(gModelManager->mRust, gDataPath);
        break;
    case O::SoundSetPath: gSoundManager->SetPath(gDataPath);
        break;
    case O::PrefFullScreen: return SETTINGS.GetFullScreen();
    case O::PrefSave: gGamePreferences.Save();
        break;
    case O::PrefSetRasterizerName: SETTINGS.mRasterizerName = gRasterizer->GetName();
        break;
    case O::WindowResize: ee_ge_win_resize(gGameWindow->mRust, (unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::WindowHeight: return ee_ge_win_size(gGameWindow->mRust, true);
    case O::WindowClientOrigin: *(GE2DPoint*)a[0] = gGameWindow->GetClientOrigin();
        break;
    case O::WindowRaise: PlatWindowRaise(gGameWindow->GetOSRepresentation());
        break;
    case O::WindowSetFixedSize: PlatWindowSetFixedSize(gGameWindow->GetOSRepresentation(), 1);
        break;
    case O::WindowTextInputStart: PlatTextInputStart(gGameWindow->GetOSRepresentation(), 0, 0, 0, 0);
        break;
    case O::DisplayLogicalSize: return PlatWindowGetDisplayLogicalSize(NULL, (int32_t*)a[0], (int32_t*)a[1]);
    case O::CreateGameWindow: return gRasterizer->GetScreen(SCREEN_ID)->CreateAWindow(GE2DPoint(f[0], f[1]), (unsigned long)a[0], (unsigned long)a[1], UString("Empire Earth Expansion"), UString("Empire Earth: The Art of Conquest"), gGameWindow, (long)a[2], NULL);
    case O::DeleteGameWindow: delete std::exchange(gGameWindow, nullptr);
        break;
    case O::GameSizeFromPreferences: GXGameSize((unsigned long)SETTINGS.mUIScale, !SETTINGS.GetFullScreen(), &gGameWindowWidth, &gGameWindowHeight);
        break;
    case O::RectRoundToNearest: ((GERectangle*)a[0])->RoundToNearest();
        break;
    case O::ViewportSetViewRectangle: gViewport.SetViewRectangle(*(GERectangle*)a[0]);
        break;
    case O::RasterizerIsPreferred: return gRasterizer->GetName() == SETTINGS.mRasterizerName;
    case O::RastActivateScreen: return gRasterizer->ActivateScreen(SCREEN_ID, gTextureManager, gGameWindow, SETTINGS.GetScreenMode(), a[0] != 0, (long)a[1]);
    case O::RastPrimaryPresent: return gRasterizer->GetPrimarySurface((unsigned long)a[0]) != NULL;
    case O::RastSecondaryPresent: return gRasterizer->GetSecondarySurface((unsigned long)a[0]) != NULL;
    case O::RastPrimaryClear: gRasterizer->GetPrimarySurface((unsigned long)a[0])->Clear(*(GERectangle*)a[1], sStartupBlack, 1.0f);
        break;
    case O::RastSecondaryClear: gRasterizer->GetSecondarySurface((unsigned long)a[0])->Clear(*(GERectangle*)a[1], sStartupBlack, 1.0f);
        break;
    case O::ScreenModeCount: return ee_dx7sc_mode_count(static_cast<const GEScreen*>(gRasterizer->GetScreen((unsigned long)a[0]))->mDX7);
    case O::ScreenCurrentMode: *(GEVideoMode*)a[1] = gRasterizer->GetScreen((unsigned long)a[0])->GetCurrentMode();
        break;
    case O::ScreenMode: *(GEVideoMode*)a[2] = gRasterizer->GetScreen((unsigned long)a[0])->GetMode((unsigned long)a[1]);
        break;
    case O::ScreenSetMode: (long)ee_dx7sc_set_mode(gRasterizer->GetScreen((unsigned long)a[0])->mDX7, (unsigned long)a[1]);
        break;
    case O::ScreenCapture: return gRasterizer->GetScreen(SCREEN_ID)->Capture(gGameWindow, SETTINGS.GetFullScreen());
    case O::ScreenReleaseWindow: gRasterizer->GetScreen(SCREEN_ID)->Release(gGameWindow);
        break;
    case O::ScreenCurrentModeIndex: return ee_dx7sc_current_mode_index(static_cast<const GEScreen*>(gRasterizer->GetScreen(SCREEN_ID))->mDX7);
    case O::ScreenDesktopRect: *(GERectangle*)a[0] = gRasterizer->GetScreen(SCREEN_ID)->GetDesktopRectangle();
        break;
    case O::Screen32BitDevice: return ee_dx7sc_flag(gRasterizer->GetScreen(SCREEN_ID)->mDX7, 5);
    case O::Screen32BitTexture: return ee_dx7sc_flag(gRasterizer->GetScreen(SCREEN_ID)->mDX7, 6);
    case O::DebugVideoModeActive: ESDebugOut("!::EESetVideoMode: Requested video mode is already active.\n");
        break;
    case O::DebugVideoModeChanged: ESDebugOut("!::EESetVideoMode: Video mode changed to %ldx%ldx%ld at %ldHz.\n", ((GEVideoMode*)a[0])->mWidth, ((GEVideoMode*)a[0])->mHeight, ((GEVideoMode*)a[0])->mBitCount, ((GEVideoMode*)a[0])->mRefreshRate);
        break;
    case O::DeleteTextureManager: delete std::exchange(gTextureManager, nullptr);
        break;
    case O::DeleteModelManager: delete std::exchange(gModelManager, nullptr);
        break;
    case O::ModelsRemoveAll: gModelManager->RemoveAllModels();
        break;
    case O::TexturesRemoveAll: gTextureManager->RemoveAllTextures();
        break;
    case O::TexturesRefreshAll: return gTextureManager->RefreshAllTextures();
    case O::EffectTextureDereference: gU4E8EF0[a[0]]->Dereference();
        break;
    case O::UStrNew: return P64(new UString);
    case O::UStrFree: delete (UString*)p;
        break;
    case O::UStrFromW: USTR = (const char*)*(UWideString*)a[0];
        break;
    case O::FontCreate: return P64(UIFontTable::FindOrCreateFont(USTR, (unsigned long)a[0], 2, (unsigned long)a[1]));
    case O::FontDereference: ((GEFont*)p)->Dereference();
        break;
    case O::PersistChecksum: FSPersistentList::RegisterPersistent(new EEPChecksum(true));
        break;
    case O::PersistGeneric2: FSPersistentList::RegisterPersistent(new EEPTGeneric<unsigned long>(2));
        break;
    case O::PersistMap: FSPersistentList::RegisterPersistent(new EEPTPRestorable<EEMap>(4));
        break;
    case O::PersistPoint3: FSPersistentList::RegisterPersistent(new EEPTRestorable<GE3DPoint>(GE3DPoint(), 3));
        break;
    case O::PersistPlayers: FSPersistentList::RegisterPersistent(new EEPPlayerHelper);
        break;
    case O::PersistScenario: FSPersistentList::RegisterPersistent(new EEPTPRestorable<EEScenarioManager>(6));
        break;
    case O::PersistWorld: FSPersistentList::RegisterPersistent(new EEPWorldHelper);
        break;
    case O::PersistMultiplayer: FSPersistentList::RegisterPersistent(new EEPMultiplayerHelper);
        break;
    case O::PersistEffects: FSPersistentList::RegisterPersistent(new EEPTPRestorable<EEEffectManager>(0xa));
        break;
    case O::PersistCalamity: FSPersistentList::RegisterPersistent(new EEPCalamityHelper);
        break;
    case O::PersistEnvironment: FSPersistentList::RegisterPersistent(new EEPTPRestorable<EEEnvironmentManager>(0xc));
        break;
    // the data paths and folders
    case O::NewFsPath: return P64(new FSPath);
    case O::FsPathAddArchive: ((FSPath*)p)->AddArchive(*(FSArchive*)a[0], true);
        break;
    case O::FsPathAddDirectory: ((FSPath*)p)->AddDirectory(*(FSFileSpec*)a[0], true);
        break;
    case O::FileSpecSetArchiveName: SPEC->SetFile("data" + gU530B88);
        break;
    case O::FileSpecSetCivilizationDir: SPEC->SetDirectory(EEGetCivilizationDirectory(true));
        break;
    case O::FileSpecSetUserCivilizationsDir: SPEC->SetDirectory(gStartupDirectory + "Users\\default\\" + (const char*)*(UWideString*)a[0] + "\\");
        break;
    case O::FileSpecIsDirectory: return SPEC->IsDirectory();
    case O::FileSpecCreateDirectory: SPEC->CreateDirectory();
        break;
    case O::DataArchivePresent: return PlatPathGetAttributes(gStartupVolume + gStartupDirectory + "data\\data" + gU530B88) != PLAT_ATTR_INVALID;
    case O::DataPathDereference: gDataPath->Dereference();
        break;
    case O::CivPathDereference: gCivilizationDataPath->Dereference();
        break;
    case O::SetDataPath: gDataPath = (FSPath*)p;
        break;
    case O::SetCivPath: gCivilizationDataPath = (FSPath*)p;
        break;
    // the threads
    case O::NewMusicManager: gMusicManager = new EEMusicManager(&gConductor->GetConductor(), 0);
        break;
    case O::MusicManagerDelete: delete std::exchange(gMusicManager, nullptr);
        break;
    case O::MusicStop: gMusicManager->Stop();
        break;
    case O::MousePointerPostSurface: ee_rts_mouse_pointer_post(0x405, gRasterizer->GetPrimarySurface(SCREEN_ID));
        break;
    case O::NewGraphics: gGraphics = new EEGraphics(gRasterizer, SCREEN_ID, gMouse, gUIManager, 0);
        break;
    case O::GfxShutdown: gGraphics->Shutdown();
        break;
    case O::GfxDelete: delete std::exchange(gGraphics, nullptr);
        break;
    case O::GfxSetSecondarySurface: ee_rts_graphics_set_surface(gGraphics, gRasterizer->GetSecondarySurface(SCREEN_ID));
        break;
    case O::NewDataPreLoading: gDataPreLoading = new EEDataPreLoading(0);
        break;
    case O::PreloadShutdown: ee_gamecpp_startup_quit_thread(gDataPreLoading->mThread, gDataPreLoading->mThreadDone);
        break;
    case O::PreloadDelete: delete std::exchange(gDataPreLoading, nullptr);
        break;
    case O::NewPhysics: gPhysics = new EEPhysics(gGraphics, (EeTimeTimer*)p);
        break;
    case O::PhysShutdown: ee_gamecpp_startup_quit_thread(gPhysics->mThread, gPhysics->mThreadDone);
        break;
    case O::PhysDelete: delete std::exchange(gPhysics, nullptr);
        break;
    case O::CommDelete: EEDeleteCommunications(gCommunications);
        break;
    case O::CommDeleteDetached: EEDeleteCommunications(std::exchange(gCommunications, nullptr));
        break;
    case O::WonNetDeleteDetached: ee_won_wonnet_free(std::exchange(gWonNet, nullptr));
        break;
    case O::UserInterfaceDelete: delete std::exchange(gUserInterface, nullptr);
        break;
    case O::WorldClear: gWorld.Clear();
        break;
    case O::GameStateClear: ee_gamecpp_state_clear(&gGameState);
        break;
    case O::IsMouseResume: gISMouse->Resume();
        break;
    case O::IsMouseSuspend: gISMouse->Suspend();
        break;
    case O::IsKeyboardResume: gISKeyboard->Resume();
        break;
    case O::IsKeyboardSuspend: gISKeyboard->Suspend();
        break;
    // the sound
    case O::ConductorSetChannelGroups: return gConductor->GetConductor().SetChannelGroupCount((unsigned long)a[0]);
    case O::ConductorSetState: return gConductor->GetConductor().SetConductorState((long)a[0]);
    case O::ConductorSetReverb: gConductor->GetConductor().SetReverb((long)a[0]);
        break;
    case O::ConductorSetVolumePref: gConductor->GetConductor().SetVolume(SETTINGS.mMusicVolume);
        break;
    case O::ConductorSetIntensity0: gConductor->GetConductor().SetIntensity(0, false);
        break;
    case O::StrFormatMusicFolder: sprintf(WSTR, "%s%s%s", (const char*)gStartupVolume, (const char*)gStartupDirectory, "Data\\Music\\");
        break;
    case O::ConductorSetMusicFolder: return gConductor->GetConductor().SetMusicFolder(WSTR);
    case O::NewSoundManager: gSoundManager = SESoundManager::Create(gDataPath, gConductor, 50, 0);
        break;
    case O::SoundMaxChannels: return gSoundManager->GetMaxChannels();
    case O::SoundSetMaxChannels: gSoundManager->SetMaxChannels((unsigned long)a[0]);
        break;
    case O::SoundSetMasterVolumePref: gSoundManager->SetMasterVolume(SETTINGS.mSoundVolume);
        break;
    case O::SoundSetCategoryPriority: gSoundManager->SetCategoryPriority((unsigned long)a[0], (long)a[1]);
        break;
    case O::SoundSetCategoryPercentage: gSoundManager->SetCategoryPercentage((unsigned long)a[0], f[0]);
        break;
    case O::SoundSetLatency: gSoundManager->SetLatency((unsigned long)a[0]);
        break;
    case O::SoundStopOneShots: gSoundManager->StopAllOneShotSounds();
        break;
    case O::SoundManagerDestroy: SESoundManager::Destroy(std::exchange(gSoundManager, nullptr));
        break;
    case O::SoundPoolDump: SESoundManager::DumpMemoryPoolInfo();
        break;
    case O::SoundsPoolInit: SESoundManager::InitializeSoundsPool((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2]);
        break;
    case O::SoundLoad: return gSoundManager->Load(USTR, (unsigned long)a[0], 1);
    case O::SoundPlaySample: return gSoundManager->Play((unsigned long)a[0], 1.0f, 0.0f, 1.0f, false, NULL);
    case O::SoundRegisterOneShot: gSoundManager->RegisterOneShotSound((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::UStrHasSoundExtension: return USTR.GetLength() > 4 && (USTR.GetSubstring(USTR.GetLength() - 4, 4).EqualsIgnoreCase(".wav", 4) || USTR.GetSubstring(USTR.GetLength() - 4, 4).EqualsIgnoreCase(".mp3", 4));
    case O::UStrWithExtension: USTR = *(const UString*)a[0] + (a[1] ? ".mp3" : ".wav");
        break;
    case O::AmbientClearSounds: gAmbientSoundManager.ClearSounds();
        break;
    // the database
    case O::DbLoadStartingResources: return EEStartingResources::Load(SPEC);
    case O::DbLoadUnitBehavior: return EEUnitBehavior::Load(SPEC);
    case O::DbLoadGfxEffects: return EEGraphicEffect::LoadTable(SPEC);
    case O::DbLoadWorld: return gWorldTable.Load(SPEC);
    case O::DbLoadFamily: return EETerrainTypeTable::LoadDamageTables(SPEC);
    case O::DbLoadTechTree: return ee_gamecpp_tech_load_file(&gTechTree, &*SPEC);
    case O::DbLoadColorTable: return EEColorTable::Load(SPEC);
    case O::DbLoadAIUnitTargeting: return EEAIUnitTargetingTable::Load(SPEC);
    case O::DbLoadTerrain: return EETerrainTable::Load(SPEC);
    case O::DbLoadTerrainType: return EETerrainTypeTable::Load(SPEC);
    case O::DbLoadCliffTerrain: return EECliffTerrainTable::Load(SPEC);
    case O::DbLoadWeaponToHit: return EEToHitTable::Load(SPEC);
    case O::DbLoadCalamity: return ee_gamecpp_calamity_load_classes(EECalamityManager::GetInstance(), SPEC);
    case O::DbLoadUnitSet: return gUnitSetManager.Load(SPEC);
    case O::DbLoadAreaEffect: return gAEManager.Load(SPEC);
    case O::DbLoadUpgrade: return EEUCUpgradeTable::Load(SPEC);
    case O::DbLoadCPBehavior: return EECPBehavior::Load(SPEC);
    case O::DbLoadGameVariant: return EEGameVariant::Load(SPEC);
    case O::DbLoadPremadeCivs: return ee_screens_civm_load((uintptr_t)static_cast<FSFile*>(SPEC), 1);
    case O::UiInitialize: return ee_ui_initialize();
    case O::GfxEffectsSortMedia: EEGraphicEffect::SortMediaByKind();
        break;
    case O::TileSetUnitListPool: EETile::SetUnitListPoolSize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::TileReleaseUnitListPool: EETile::ReleaseUnitListPool();
        break;
    case O::DoppelgangerSetPool: gDoppelgangerManager.SetPoolSize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::DoppelgangerSetComplexPool: gDoppelgangerManager.SetComplexPoolSize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::DoppelgangerRelease: gDoppelgangerManager.Release();
        break;
    case O::PathManagerClear: gPathManager.Clear();
        break;
    case O::ReportLeakingUnits: EEReportLeakingUnits();
        break;
    case O::ReleaseUnitClasses: EEUnitClass::ReleaseUnitClasses();
        break;
    case O::CalamityClassesDestroy: ee_gamecpp_calamity_destroy_classes(EECalamityManager::GetInstance());
        break;
    case O::DatabaseObjectsClear: gDatabaseObjects.Clear();
        break;
    case O::MusicObjectsClear: EEMusicObject::ClearAll();
        break;
    case O::TargetingTableUnload: EEAIUnitTargetingTable::Unload();
        break;
    case O::TerrainTableUnload: EETerrainTable::Unload();
        break;
    case O::TerrainTypesUnload: EETerrainTypeTable::Unload();
        break;
    case O::CliffTerrainUnload: EECliffTerrainTable::Unload();
        break;
    case O::UpgradeTableUnload: EEUCUpgradeTable::Unload();
        break;
    case O::UnitBehaviorUnload: EEUnitBehavior::Unload();
        break;
    case O::StartingResourcesUnload: EEStartingResources::Unload();
        break;
    case O::WorldTableClear: gWorldTable.Clear();
        break;
    case O::CalamityManagerDestroy: USingleton<EECalamityManager>::DestroyInstance();
        break;
    case O::DeleteResource: delete gResource;
        break;
    case O::ComplexUnitReleasePool: EEComplexUnit::ReleasePool();
        break;
    case O::NodePoolDumpStats: UList<EEComplexUnit*>::sNodePool.DumpStats(false);
        break;
    // the game objects
    case O::InitPhysicsModels: EEInitPhysicsModels();
        break;
    case O::FreePhysicsModels: EEFreePhysicsModels();
        break;
    case O::NewMouse: gMouse = new EEMouse;
        break;
    case O::MouseLoad: return gMouse->Load(gRasterizer->GetScreen(SCREEN_ID));
    case O::MouseRelease: gMouse->Release();
        break;
    case O::DeleteMouse: delete std::exchange(gMouse, nullptr);
        break;
    case O::MouseSetWindowBounds: gMouse->SetBounds(GERectangle(0.0f, 0.0f, (float)ee_ge_win_size(gGameWindow->mRust, false), (float)ee_ge_win_size(gGameWindow->mRust, true)));
        break;
    case O::MouseSetPositionXY: gMouse->SetPosition(GE2DPoint(f[0], f[1]));
        break;
    case O::MouseSetSensitivityPref: gMouse->SetSensitivity(SETTINGS.mMouseSensitivity);
        break;
    case O::CreateUnitClasses: EEUnitClass::CreateUnitClasses();
        break;
    case O::NewUIManager: gUIManager = gEEGameUI.mNewManager(gRasterizer, SETTINGS.GetScreenMode() + 1, SCREEN_ID, "db\\");
        break;
    case O::DeleteUIManager: delete std::exchange(gUIManager, nullptr);
        break;
    case O::UiSetLeftHandedPref: UIManager::SetMouseLeftHanded(SETTINGS.mRightHandMouseOrientation == false);
        break;
    case O::UiSetBorderColors: UIControl::SetBorderColors(GEColor(f[0], f[1], f[2]), GEColor(f[3], f[4], f[5]));
        break;
    case O::NewArtificialIntelligence: gArtificialIntelligence = new EEArtificialIntelligence;
        break;
    case O::DeleteArtificialIntelligence: delete std::exchange(gArtificialIntelligence, nullptr);
        break;
    case O::NewCheatCodes: gCheatCodes = new EECheatCodes;
        break;
    case O::DeleteCheatCodes: delete std::exchange(gCheatCodes, nullptr);
        break;
    case O::ContinentsShutdown: EEAIContinentManager::Shutdown();
        break;
    case O::AeManagerClear: ee_screens_aem_clear((uintptr_t)&gAEManager);
        break;
    // the entry's bodies (gamecpp entry.rs)
    case O::EntrySpecFirstFile: return SPEC->GetFirstFile(*(const UString*)a[0], *(FSFileSpec*)a[1]);
    case O::EntrySpecNextFile: return SPEC->GetNextFile(*(FSFileSpec*)a[0]);
    case O::EntrySpecFileIsNot: return PlatStrICmp(SPEC->GetFile(), (const char*)a[0]) != 0;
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
    case O::EntrySpecFullPath: *(UString*)a[0] = SPEC->GetVolume() + SPEC->GetDirectory() + SPEC->GetFile();
        break;
    case O::EntryUStrData: return P64((const char*)USTR);
    case O::EntryUStrSet: USTR = (const char*)a[0];
        break;
    case O::EntryNeInitialize: return NEInitialize(*SPEC);
    case O::EntryRegisterNeMessages: NEMessage::RegisterKnownMessages();
        break;
    // the game's message factory for every game message type (0x41..0xfd: gamecpp msg_objs.rs) and the game
    // records' deletion (a message's last Dereference: ee_game lle nemsg.rs, by the kind)
    case O::EntryRegisterEeMessages: NEMessage::RegisterBuilder(0x41, 0xfd, [](unsigned char* inMemory) { return (NEMessage*)ee_gamecpp_msg_build(inMemory); });
        ee_ne_game_free_register([](void* inMessage) { delete static_cast<EEMRecord*>(static_cast<NEMessage*>(inMessage)); });
        break;
    case O::EntryArchiveCount: return gDataPath->GetArchiveCount();
    case O::EntryArchiveTimestamp: return gDataPath->GetArchive((unsigned long)a[0]).GetTag(UWideString("Timestamp"), WSTR) == kErrorOK;
    case O::EntryStrData: return P64((const char*)WSTR);
    case O::EntryVersionTrim: gGameVersion = gGameVersion.GetIndexedSubstring(gGameVersion.Find("v", 0), gGameVersion.GetLength() - 1);
        break;
    case O::EntryVersionAppend: gGameVersion += (const char*)a[0];
        break;
    // round 12, fork D (gamecpp window_pump.rs)
    case O::C12GameWindowSize: return gGameWindow == NULL ? 0 : a[0] == 0 ? ee_ge_win_size(gGameWindow->mRust, false) : ee_ge_win_size(gGameWindow->mRust, true);
    case O::C12WonNetCffdd: ee_won_wonnet_call((EeWonNet*)p, EeWonNetCall::FnCFFDD, 0, 0, 0);
        break;
    case O::C12WonNetCfff2: ee_won_wonnet_call((EeWonNet*)p, EeWonNetCall::FnCFFF2, 0, 0, 0);
        break;
    case O::RunFsInitialize: FSInitialize("");
        break;
    case O::RunNewResource: return (gResource = new UResourceFile((HINSTANCE)a[0])) != NULL;   // the language resources are linked into the exe
    case O::RunUserInterface: return (long)ee_screens_ui_run(gUserInterface);
    default: return EEGraphicsOp(inOp, p, a, f);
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
std::vector<EEDisplayRasterizer> gDisplayRasterizers;

// (the bodies: ee_game gamecpp utilities.rs)

// Shows a load or sync failure message in the main game form; with a checksum, appends the game state's checksum
// and whether it matches (logging the differences in verbose mode), taking the world's read lock when asked
void EEReportLoadFailure(const UString& inMessage, bool inLock, ESChecksum* inChecksum)
{
    ee_gamecpp_report_load_failure((const char*)inMessage, inLock, inChecksum);
}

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

// Creates the local-only click confirmation effect on a unit or on the ground
void EEMakeCalamityEffect(const GE3DPoint& inLocation, EEUnit* inUnit)
{
    ee_gamecpp_make_click_effect(&inLocation, inUnit);
}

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
#define RZ ((GERasterizer*)p)
#define SCR ((GEScreen*)p)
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
    case O::DuPlaySound: return gSoundManager->Play(((EESoundObject*)p)->GetSampleID(), ((EESoundObject*)p)->GetVolume(), 0.0f, 1.0f, false, NULL);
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
    case O::DuDebugOut: ESDebugOut("%s", (const char*)a[0]);
        break;
    case O::DuSetErrorString: gUIManager->GetMainGameForm()->SetErrorString(UWideString((const char*)a[0]), 0x1c);
        break;
    // the display devices
    case O::DuDevicesClear: gDisplayRasterizers.clear();
        break;
    case O::DuPushRasterizer: gDisplayRasterizers.push_back(EEDisplayRasterizer{UWideString(RZ->GetName()), {}, (unsigned long)a[0]});
        break;
    case O::DuPushScreen: gDisplayRasterizers.back().mScreens.push_back(EEDisplayScreen{UWideString(SCR->GetName()), {}, (unsigned long)a[0]});
        break;
    case O::DuModeCount: return ee_dx7sc_mode_count(static_cast<const GEScreen*>(SCR)->mDX7);
    case O::DuModeAt: *(GEVideoMode*)a[1] = SCR->GetMode((unsigned long)a[0]);
        break;
    case O::Du32Bit: return ee_dx7sc_flag(SCR->mDX7, 5);
    case O::DuPushMode: gDisplayRasterizers.back().mScreens.back().mModes.push_back(EEDisplayMode{UWideString((const char*)a[0]), *(const GEVideoMode*)a[1], (unsigned long)a[2]});
        break;
    // a graphic object's frame sound
    case O::DuSound1Frame: return GO->mSound1Frames[a[0]];
    case O::DuSound2Frame: return GO->mSound2Frames[a[0]];
    case O::DuSound1: return P64(GO->mSounds1[a[0]]);
    case O::DuSound2: return P64(GO->mSounds2[a[0]]);
    case O::DuSoundSample: return ((EESoundObject*)p)->GetSampleID();
    case O::DuNodeSample: return gSoundManager->GetSampleID(NODE);
    case O::DuNodeLooping: return gSoundManager->GetIsLooping(NODE);
    case O::DuNodeSetParameters: gSoundManager->SetSoundParameters(NODE, f[0], f[1], f[2]);
        break;
    case O::DuNodeStop: gSoundManager->Stop(NODE, a[0] != 0);
        break;
    // the camera point, the click effect, the screen point's tile
    case O::DuCameraInverseApply: gU4E8F08.GetCameraInverse().Apply(*(GE3DPoint*)p, PT(0));
        break;
    case O::DuCameraNormalize: gOrthographicView ? gU4E8F08.NormalizeOrthographicCameraPoint(PT(0), PT(1), *(float*)a[2]) : gU4E8F08.NormalizePerspectiveCameraPoint(PT(0), PT(1), *(float*)a[2]);
        break;
    case O::DuCxPosition: ((EEComplexUnit*)p)->GetPosition(PT(0));
        break;
    case O::DuSetLocal: ee_gamecpp_fw_set_local(((EEEffect*)p)->mRecord, (long)(::gWorld.GetCurrentPlayer()->mPlayerID));
        break;
    case O::DuSelectedGroup: return P64(::gWorld.GetCurrentPlayer()->mSelectedGroup);
    case O::DuPickScreenTile: return P64(::gWorld.mMap->PickScreenTile(SP(0), *(long*)a[1], *(long*)a[2], a[3] != 0));
    case O::DuTileAt: return P64(::gWorld.mMap->GetTileAt(SP(0), *(long*)a[1], *(long*)a[2]));
    case O::DuLocationAt: return P64(::gWorld.mMap->GetLocationAt(SP(0), PT(1), a[2] != 0));
    // leaving the game
    case O::DuIsClient: return gCommunications->IsClient() == true;
    case O::DuClientConnected: return static_cast<EEClient*>(gCommunications)->GetConnection() != NULL;
    case O::DuNotifyDisconnect: gCommunications->ProcessLocalUserInput(new NEMRecord(kNetMessageClientDisconnectionNotification, {true}), kSlotNone);
        break;
    case O::DuServerState: return static_cast<NESynchronousServer*>(gCommunications)->GetGameState();
    case O::DuNewRemoveAll: return P64(new EEARemovePlayer(0xfe, true));
    default: return EECore10OpD2(inOp, p, a, f);
    }
    return 0;
}

double EECore10OpDF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::DuMapHeight: return ::gWorld.mMap->GetHeight(PT(0));
    default: return EECore10OpD7F(inOp, p, a, f);
    }
}

// out of line from ee/EEEMStorm.h (its Rust function headers stay out of it)
EEEMStorm::EEEMStorm(long inType, EEEnvironmentManager* inManager) : mManager(inManager) { ee_gamecpp_storm_init(this, inType); }
EEEMStorm::~EEEMStorm() { ee_gamecpp_storm_release(this); }
long EEEMStorm::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_storm_load(this, &inFile); }
long EEEMStorm::Restore() { return ee_gamecpp_storm_restore(this); }
long EEEMStorm::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_storm_save(this, &outFile); }

