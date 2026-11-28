// The Empire Earth folder's original units as one unit (game core lane, round 19): each original unit a section under
// its own comment, in link order, with one include list.
#include <windows.h>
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
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEAmbientSound.h"
#include "ee/EEAmbientSoundManager.h"
#include "lle/GEViewport.h"
#include "lle/GETerrainMesh.h"
#include "lle/GEModel.h"
#include "ee/EmpireEarth.h"
#include "ee/RTSWorld.h"
#include "ee/EEGraphics.h"
#include "ee/EECameraKey.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEUnit.h"
#include "ee/EECombatGoals.h"
#include "rust/render/geval.h"
#include "rust/game/app.h"
#include "rust/game/gamecpp.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousClient.h"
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
#include "lle/U2DSparseArray.h"
#include "ee/EEPhysics.h"
#include "ee/EEPlayer.h"
#include "ee/EEAIArea.h"
#include "ee/EEAIHill.h"
#include "ee/EETown.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEPathManager.h"
#include "ee/EEEMStorm.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EECPASGFlags.h"
#include "ee/EEEffectManager.h"
#include "lle/GEColor.h"
#include "lle/FSRestorable.h"
#include "lle/FSPersistent.h"
#include "ee/EEGraphicEffect.h"
#include "lle/UResourceFile.h"
#include "lle/UIFormManager.h"
#include "ee/EEHumanPlayer.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEGameState.h"
#include "ee/EECPEngine.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EERulesWorld.h"
#include "ee/EEColorTable.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEPCalamityHelper.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "ee/EEGameStateLoader.h"
#include "ee/EERandomMapClass.h"
#include "ee/EEStartingResources.h"
#include "rust/game/cp_engine.h"
#include "ee/RTSGraphics.h"
#include "ee/EEMusicObject.h"
#include "ee/EEMusicManager.h"
#include "gx/GX.h"
#include "platform/PlatSim.h"
#include "lle/GETextureManager.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/GEModelManager.h"
#include "lle/USingleton.h"
#include "lle/UIControl.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEMiniMap.h"
#include "ee/EEWonNet.h"
#include "ee/EECalamityManager.h"
#include "ee/EEInfluenceTable.h"
#include "ee/EECPTrace.h"
#include "ee/EEArtificialIntelligence.h"
#include "ee/EEButtonObject.h"
#include "ee/EEGameSound.h"
#include "ee/EECampaignProgress.h"
#include "ee/EECivilizationBuilder.h"
#include "ee/EEGameVariant.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEAEManager.h"
#include "ee/EEStringIDs.h"
#include "ee/EEWorldLayout.h"
#include "rust/game/civilization.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "rust/sim/ai.h"
#include "rust/sim/scenario.h"
#include "rust/sim/units.h"
#include "EEDataText.h"   // EEDbFindFile: the db tables' text forms
#include "platform/PlatMessage.h"
#include "rust/game/sim_driver.h"
#include "ee/EEUIFMainGame.h"
#include "lle/NESynchronousCommunications.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEDisplayDevices.h"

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

// Destroys the camera controller (members only)
EECameraControl::~EECameraControl()
{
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
    case O::DkTileY: return ((EEUnit*)p)->GetTileY();
    case O::DkSetOrtho: gViewport.SetOrthographicRectangle(GERectangle(f[0], f[1], f[2], f[3]));
        break;
    case O::DkSetWorldCamera: gWorld.SetCameraTransformation(CAM->mView);   // a GETransformation (split.rs CPP_VALUES)
        break;
    case O::DkSetFieldOfView: ee_ge_viewport_set_field_of_view(&gViewport, f[0]);
        break;
    case O::DkClearB529066: gB529066 = false;
        break;
    case O::DkClearFollowing: gCameraFollowing = false;
        break;
    case O::DkClearB529068: gB529068 = false;
        break;
    // round 11, lane B: the camera's host (gamecpp camera_io.rs)
    case O::EcContainerId: return EEUnitHandleID(CX->mContainer);
    case O::EcLocation: *(GETransformation*)a[0] = CX->mPhysicalModel.GetLocation();
        break;
    case O::EcIsSeen: return EEIsSeen((EEUnit*)p);
    case O::EcFarRearClipping: return gFarRearClipping;
    case O::EcWorldTransformation: *(GETransformation*)a[0] = gWorld.mTransformation;
        break;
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
    case O::EcSetFrontClipping: ee_ge_viewport_set_front(&gViewport, f[0]);
        break;
    case O::EcSetRearClipping: ee_ge_viewport_set_rear(&gViewport, f[0]);
        break;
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
    case O::EcViewportHalfHeight: return gViewport.GetHalfHeight();
    case O::EcViewportCameraX: return gViewport.GetCamera().GetX();
    case O::EcViewportCameraY: return gViewport.GetCamera().GetY();
    case O::EcViewportCameraZ: return gViewport.GetCamera().GetZ();
    default: return EECore11OpBF(inOp, p, a, f);
    }
}

// out of line from ee/EECameraControl.h (its Rust function headers stay out of it)
void EECameraControl::Update(float inElapsedTime) { ee_gamecpp_camera_update(this, inElapsedTime); }

// out of line from ee/EECameraControl.h (its Rust function headers stay out of it)

void EECameraControl::GetLocation(float inStep, GE3DPoint& outLocation)
{ ee_app_camera_point(this, 1, inStep, EECameraRust<EeGe3DPoint>(outLocation)); }

void EECameraControl::Revolve(const GE3DPoint& inAngles)
{ ee_app_camera_revolve(EE_CAMERA_HOST, inAngles.GetX(), inAngles.GetY()); }

void EECameraControl::Rotate(const GE3DPoint& inAngles)
{ ee_app_camera_rotate(EE_CAMERA_HOST, inAngles.GetX(), inAngles.GetY()); }

void EECameraControl::SetLocation(const GE3DPoint& inLocation, bool inIsImmediate, bool inFollowTerrain)
{ ee_app_camera_set_location(EE_CAMERA_HOST, EECameraRust<EeGe3DPoint>(inLocation), inIsImmediate, inFollowTerrain); }

void EECameraControl::SetMode(long inMode) { ee_app_camera_set_mode(EE_CAMERA_HOST, inMode); }
void EECameraControl::ClearUnitA() { ee_app_camera_clear_unit_a(EE_CAMERA_HOST); }
void EECameraControl::ClearUnitB() { ee_app_camera_clear_unit_b(EE_CAMERA_HOST); }
void EECameraControl::Scroll(float inDX, float inDY) { ee_app_camera_scroll(EE_CAMERA_HOST, inDX, inDY); }
void EECameraControl::SetZoom(float inZoom) { ee_app_camera_set_zoom(EE_CAMERA_HOST, inZoom); }
void EECameraControl::ResetPath() { ee_app_camera_reset_path(EE_CAMERA_HOST); }

void EECameraControl::GetOffset(float inStep, GE3DPoint& outPoint)
{ ee_app_camera_point(this, 0, inStep, EECameraRust<EeGe3DPoint>(outPoint)); }

void EECameraControl::GetViewTurn(float inStep, GETransformation& outTransformation)
{ ee_app_camera_turn(this, 0, inStep, EECameraRust<EeGeTransformation>(outTransformation)); }

void EECameraControl::GetOffsetTurn(float inStep, GETransformation& outTransformation)
{ ee_app_camera_turn(this, 1, inStep, EECameraRust<EeGeTransformation>(outTransformation)); }

void EECameraControl::SetOffset(const GE3DPoint& inPoint, bool inFlag)
{ ee_app_camera_set_offset(EE_CAMERA_HOST, EECameraRust<EeGe3DPoint>(inPoint), inFlag); }

void EECameraControl::SetViewTurn(const GETransformation& inTransformation, bool inFlag)
{ ee_app_camera_set_view_turn(EE_CAMERA_HOST, EECameraRust<EeGeTransformation>(inTransformation), inFlag); }

void EECameraControl::SetOffsetTurn(const GETransformation& inTransformation, bool inFlag)
{ ee_app_camera_set_offset_turn(EE_CAMERA_HOST, EECameraRust<EeGeTransformation>(inTransformation), inFlag); }

void EECameraControl::GetUnitTurn(EEUnit* inUnit, GETransformation& outTransformation)
{ ee_app_camera_unit_turn(EE_CAMERA_HOST, EECameraID(inUnit), EECameraRust<EeGeTransformation>(outTransformation)); }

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
    case O::EntryDeleteCommunicationsKeep: delete gCommunications;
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
    case O::EntryNotMultiplayer: gGameStateIsMultiplayer = false;
        break;
    case O::EntryNewServer: gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true);
        break;
    case O::EntryServerStartThreads: SERVER->StartThreads();
        break;
    case O::EntrySetGameStateLoadType: gGameStateLoadType = (long)a[0];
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
    case O::DsRandomTown: return P64(static_cast<EEAIArea*>(PL->GetTown(gPhysics->GetRandom(0L, (long)PL->GetNumTowns() - 1))));
    case O::DsLargestLand: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryLand)]));
    case O::DsLargestAny: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryNone)]));
    case O::DsLargestWater: return P64(static_cast<EEAIArea*>(gContinentManager.GetContinents()[(unsigned short)gContinentManager.GetLargestContinent(kContinentCategoryWater)]));
    case O::DsRandomCliff: return P64(static_cast<EEAIArea*>(static_cast<EEAIContinent*>(gContinentManager.GetRandomContinent(kContinentCategoryCliff, gPhysics->mRandom))));
    case O::DsRandomHill: return P64(static_cast<EEAIArea*>(static_cast<EEAIHill*>(gContinentManager.GetRandomArea(kAIAreaHill, gPhysics->mRandom, 0))));
    case O::DsRandomPoint: *(U2DPoint<long>*)a[0] = ((EEAIArea*)p)->GetRandomPoint();
        break;
    case O::DsMapSize: return gWorld.GetMap()->mSize;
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
    case O::DsEffectBounds: S->mStorm->GetBounds(S->mArea);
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

// ==== EEGameOptions.cpp ===========================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameOptions.cpp (__FILE__ 0x4bf9c4, the ctors' CreateReadWriteLock asserts).
// 0x12f4b2..0x1304e4: the empty player slot's `$E` chain, EEGameOptionsPlayer, EEGameOptions and
// the two table-size helpers; EEGameState::Clear 0x1304e4 starts the next unit. Unit flags: the exe module set.
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")

// (0x529b38, the empty slot every constructor and SetDefaults copied into the sixteen players: a default slot,
// ee_game gamecpp options.rs's EoSlotEmpty)

#include "ee/EEStartingResources.h"
#include "rust/game/app.h"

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

long EEGameOptions::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile)
{ return ee_gamecpp_options_load(this, inMajorVersion, inMinorVersion, &inFile); }

long EEGameOptions::Save(FSFile& outFile) { return ee_gamecpp_options_save(this, &outFile); }
bool EEGameOptions::CanBuyCivilization() { return ee_gamecpp_options_can_buy_civilization(this); }

// ==== EEGameState.cpp =============================================================================================
// C:\EEX\Empire Earth\Empire Earth\EEGameState.cpp (__FILE__ 0x4bfa30 family, Create's asserts). 0x1304e4..0x131b7c
// Clear, RepairRestorables, Init, Create, Reset, the manager setters, EEGetPlayerColor and the
// vector<EETeam>/ESChecksum COMDATs. EEMusicManager.cpp's chains start at 0x131b7c. Unit flags: the exe module set.
extern char gEmptyString[];                 // 0x4e5b98 (pooled "")
extern long gDefaultTerrain;                // EETerrainTable.cpp

bool EEGameState::Create(EEGameOptions& inOptions, UWideString& outErrorMessage)
{
    return ee_gamecpp_state_create(this, &inOptions, &outErrorMessage);
}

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

int64_t EEMessageOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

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
    case O::StTail: return P64(static_cast<EeGameStateFields*>(ST));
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
    case O::StOptionsPtr: return P64(&ST->mGameOptions);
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
    case O::CalamityHelperReset: ((EEPCalamityHelper*)p)->Reset();
        break;
    // the options and their slots
    case O::OptFields: return P64(static_cast<EeAppOptionsFields*>(OPT));
    case O::OptPlayer: return P64(&OPT->mPlayers[a[0]]);
    case O::OptPlayerAssign: *SLOT = *(EEGameOptionsPlayer*)a[0];
        break;
    case O::OptMapType: return P64(&OPT->mMapType);
    case O::OptCampaignNameLength: return OPT->mCampaignName.GetLength();
    case O::OptGetCampaignMapName: return ee_gamecpp_options_campaign_map_name(OPT, &(WSTR(0)));
    case O::OptCopyCampaignName: OPT->mCampaignName = ((EEGameOptions*)a[0])->mCampaignName;
        break;
    case O::OptCopyScenarioName: OPT->mScenarioName = ((EEGameOptions*)a[0])->mScenarioName;
        break;
    case O::OptSetMapName: OPT->mMapName = WSTR(0);
        break;
    case O::OptGetMapDimensions: ee_gamecpp_options_map_dimensions(OPT, (long*)a[0], (long*)a[1]);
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
    case O::CpEngineResolve: return (unsigned long)ee_cp_engine_resolve((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2], (unsigned long)a[3]);
    case O::CpEngineSet: EECPEngineSet((EEComputerPlayer*)p, (unsigned long)a[0]);
        break;
    case O::WorldTableLong: return gWorldTable.GetLongValue((EEWorldConstant)a[0]);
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
    case O::RandomNew: return P64(new URandomIntegers);
    case O::RandomDelete: delete (URandomIntegers*)p;
        break;
    case O::RandomSetSeed: ((URandomIntegers*)p)->SetSeed((long)a[0]);
        break;
    case O::RandomGenerate: return ((URandomIntegers*)p)->Generate((long)a[0], (long)a[1]);
    case O::LobbyMapTypeScenDefault: gWorld.mLobbyOptions.mMapType = UWideString(UString("ScenDefault") + gScenarioExtension);
        break;
    case O::CxSetPoolSize: EEComplexUnit::SetPoolSize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    default: return EEMessageOp(inOp, p, a, f);   // the message bodies' (EEMessage.cpp)
    }
    return 0;
}

double EECore9OpAF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EERenderObject.cpp
double EEGameStateOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::RulesSpeedFactor: return EERuleFloat(EEGetRules().mGameOptions.mSpeeds[a[0]].mFactor);
    case O::PrefMaxSounds: return gGamePreferences.mSettings.GetMaxNumberOfSounds();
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
// the wait and the members' reads are ee_game gamecpp music_io.rs (game core lane round 11). This file keeps the
// constructor's and destructor's forwarders and the trampolines ee_musiccpp_* the Rust reaches the rest through.
// The C++ side of the Rust music manager: the members, the conductor, the songs, the world and the preferences
static EEMusicManager* Of(void* inContext) { return static_cast<EEMusicManager*>(inContext); }

extern "C" {
// (ee_musiccpp_get, _set: ee_game gamecpp music_io.rs)
void* ee_musiccpp_music(void* inContext) { return Of(inContext)->mMusic; }
void ee_musiccpp_set_music(void* inContext, void* inSong) { Of(inContext)->mMusic = static_cast<EEMusicObject*>(inSong); }
float ee_musiccpp_random(void* inContext) { return Of(inContext)->mRandom.Generate(); }
void ee_musiccpp_request_stop(void* inContext) { Of(inContext)->Stop(); }
void ee_musiccpp_last_error() { PlatGetLastError(); }
// (ee_musiccpp_current_epoch: ee_game gamecpp music_io.rs)
float ee_musiccpp_music_volume() { return gGamePreferences.mSettings.GetMusicVolume(); }
void ee_musiccpp_sleep(uint32_t inMilliseconds) { PlatSleep(inMilliseconds); }
void* ee_musiccpp_random_song(int32_t inEpoch) { return EEMusicObject::GetRandom(inEpoch); }
void ee_musiccpp_song_load(void* inSong) { static_cast<EEMusicObject*>(inSong)->LoadScore(); }
int32_t ee_musiccpp_song_score_id(void* inSong) { return (int32_t)static_cast<EEMusicObject*>(inSong)->mScoreID; }
int32_t ee_musiccpp_song_unload(void* inSong) { return (int32_t)static_cast<EEMusicObject*>(inSong)->UnloadScore(); }
// (ee_musiccpp_song_reverb: ee_game gamecpp music_io.rs)
float ee_musiccpp_volume(void* inContext) { return Of(inContext)->mConductor->GetVolume(); }
void ee_musiccpp_set_volume(void* inContext, float inVolume) { Of(inContext)->mConductor->SetVolume(inVolume); }
void ee_musiccpp_stop(void* inContext) { Of(inContext)->mConductor->Stop(); }
void* ee_musiccpp_score(void* inContext, int32_t inID) { return Of(inContext)->mConductor->GetScore(inID); }
void ee_musiccpp_set_repeat_count(void* inScore, uint32_t inCount)
{
    static_cast<SEScore*>(inScore)->SetRepeatCount(inCount);
}
void ee_musiccpp_set_intensity(void* inContext, uint32_t inIntensity, bool inImmediate)
{
    Of(inContext)->mConductor->SetIntensity(inIntensity, inImmediate);
}
void ee_musiccpp_set_reverb_style(void* inContext, const float* inReverb)
{
    Of(inContext)->mConductor->SetReverbStyle(inReverb[0], inReverb[1], inReverb[2], inReverb[3]);
}
void ee_musiccpp_play(void* inContext, int32_t inID) { Of(inContext)->mConductor->Play(inID); }
void ee_musiccpp_transition_to(void* inContext, int32_t inID, uint32_t inCommand, uint32_t inFlags)
{
    Of(inContext)->mConductor->TransitionTo(inID, inCommand, inFlags);
}
void ee_musiccpp_global_set_intensity(uint32_t inIntensity, bool inImmediate)
{
    gConductor->GetConductor().SetIntensity(inIntensity, inImmediate);
}
}

// (the music thread, MusicManagerMain: ee_game gamecpp music_io.rs ee_gamecpp_music_main)

// Requests a new music intensity, delaying a drop by five seconds; the music thread applies it
void EEMusicManager::SetIntensity(unsigned long inIntensity)
{
    ee_music_request_intensity(this, (uint32_t)inIntensity);
    this->mSetIntensity->Set();
}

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

#include "lle/LowLevelEngine.h"

#include "ee/EEGameOptions.h"
#include "ee/EEGamePreferences.h"
#include "rust/game/app.h"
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
    this->mFullScreen = true;   // (also Rust's default) the test profile's windowed overlay patches this line (tools/build.py)
    this->mRasterizerName = "Direct3D";
}

// Reads every game setting from config.yaml, writing the default for each missing value (no blood in Korean),
// then loads the game options; returns their result (the rows and the rest: ee_game gamecpp preferences.rs, ee_app
// settings.rs)
long EEGamePreferences::Load()
{
    long theResult = ee_gamecpp_prefs_load(this);
    // (also after_load's) full screen is window mode 0; the test profile's windowed overlay patches this line
    this->mSettings.mFullScreen = this->mSettings.mWindowMode == 0;
    return theResult;
}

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

// Creates the game world with default settings (time of day 0.35, cheats and unit improvements allowed), no managers
// and empty statistics
EEWorld::EEWorld()
{
    ee_gamecpp_world_init(this);   // the members (ee_game gamecpp world.rs)
}

// Destroys the world, deleting its influence table, ghost units and effect, scenario, environment and calamity managers
EEWorld::~EEWorld()
{
    ee_gamecpp_world_destroy(this);   // (gamecpp world.rs)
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
    RTSWorld::GetChecksum(ioChecksum);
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
    gMiniMap = new EEMiniMap(GERasterizer::GetActiveRasterizer()->GetScreen(gScreenIndex), 0, static_cast<EEPlayer*>(ee_gamecpp_state_player(inState->mLocalPlayer)));
    gMiniMap->SetMap(this->mMap);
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

// Moves the world and viewport camera unless a scenario camera move is running (SetCamera 0x1394b2 unforced)
void EEWorld::SetCameraTransformation(const GETransformation& inTransformation)
{
    if (this->mScenarioManager == NULL || !this->mScenarioManager->mIsMovingCamera) {
        RTSWorld::SetCameraTransformation(inTransformation);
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
    case EE_UNITS_GAME_OVER_SCENARIO: return gWorld.mGameOptions.mIsScenarioGame;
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
    return static_cast<EEUnit*>(this->RTSWorld::GetUnit(inUnitID));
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
    case O::WOptions: return P64(static_cast<EeAppOptionsFields*>(&W->mGameOptions));
    case O::WSunDirection: return P64(&W->mSunDirection);
    case O::WMoonDirection: return P64(&W->mMoonDirection);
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
    case O::RtsClear: W->RTSWorld::Clear();
        break;
    case O::RtsReset: W->RTSWorld::Reset();
        break;
    case O::RtsSetPopulationLimit: W->RTSWorld::SetPopulationLimit((unsigned long)a[0]);
        break;
    case O::RtsSetNumPlayers: W->RTSWorld::SetNumPlayers((unsigned long)a[0]);
        break;
    case O::WorldLayoutRegister: EEWorldLayoutRegister();   // port: where Rust's views read the world's objects (ee/EEWorldLayout.h)
        break;
    // the game state
    case O::StOptions: return P64(static_cast<EeAppOptionsFields*>(&ST->mGameOptions));
    case O::LobbyOptions: return P64(static_cast<EeAppOptionsFields*>(&gWorld.mLobbyOptions));
    case O::LobbyCampaignNameLength: return gWorld.mLobbyOptions.mCampaignName.GetLength();
    case O::LobbyCampaignMapName: return ee_gamecpp_options_campaign_map_name(&gWorld.mLobbyOptions, (UWideString*)p);
    case O::StMapCenter: return P64(&ST->mMapCenter);
        break;
    case O::StReadLock: ST->ReadLock();
        break;
    case O::StReadUnlock: ST->ReadUnlock();
        break;
    case O::StPlayerIsLocalName: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)PL->mName), reinterpret_cast<const unsigned char*>((const char*)(a[0] ? gWonPlayerName : gPlayerName))) == 0;
    case O::ReportGameLoaded: EEReportLoadFailure(UString("Game loaded."), false, &ST->mChecksum);
        break;
    // the players
    case O::PlFirstUnit: return P64(PL->mFirstUnit);
    case O::PlReleasePending: PL->ReleasePendingUnits();
        break;
    case O::PlAddPendingUnits: PL->AddPendingUnits(a[0] != 0, a[1] != 0);
        break;
    case O::PlNumPending: return PL->GetNumPendingUnits();
    case O::PlPendingAt: return P64(static_cast<RTSUnit*>(ee_rts_player_pending_unit(PL, (unsigned long)a[0])));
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
    case O::PlSetStance: PL->SetDiplomaticStance((EEPlayer*)a[0], (long)a[1], (EEMap*)a[2]);
        break;
    case O::PlSetEndTimeNow: PL->mSavedGroups.mEndTime = gPhysics->mGameTime;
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
    case O::SetDeferComputerRestore: gDeferComputerPlayerRestore = a[0] != 0;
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
    case O::UnLink: ((RTSUnit*)p)->Link((RTSUnit*)a[0]);
        break;
    case O::UnUnlink: ee_rts_unit_unlink(((RTSUnit*)p));
        break;
    case O::RtsUpdateTile: ee_rts_unit_update_tile(((RTSUnit*)p), (EEMap*)a[0]);
        break;
    case O::DummyHead: return P64(RTSDummyHead((RTSUnit*)p));
    case O::CxClearCollisionState: ee_units_cu_clear_collision_state(CX);
        break;
    case O::CxMakeAreaEffects: ee_units_cu_body(EE_UNITS_CU_DO_MAKE_AREA_EFFECTS, CX, 0, 0, 0);
        break;
    case O::CxClearContacts: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_CONTACTS, CX, 0, 0, 0);
        break;
    case O::CxFindContacts: ee_units_cu_body(EE_UNITS_CU_DO_FIND_CONTACTS, CX, 0, 0, 0);
        break;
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
    case O::InfluenceAddUnit: ((EEInfluenceTable*)p)->AddUnit((EEUnit*)a[0], (long)a[1], (long)a[2]);
        break;
    case O::MiniMapDelete: delete gMiniMap;
        break;
    case O::MiniMapSetViewer: gMiniMap->mViewingPlayer = (EEPlayer*)a[0];
        break;
    case O::PickerLock: gUnitPicker.GetLock()->Enter();
        break;
    case O::PickerReset: gUnitPicker.Reset();
        break;
    case O::PickerUnlock: gUnitPicker.GetLock()->Leave();
        break;
    case O::UiManagerPresent: return gUIManager != NULL;
    case O::UiEditorForm: return P64(gUIManager->GetScenarioEditorForm());
    case O::UiEditorClearSelection: gUIManager->GetScenarioEditorForm()->ClearSelection();
        break;
    case O::UserInterfacePresent: return gUserInterface != NULL;
    case O::UiPostUpdateBackground: gUserInterface->PostUpdateBackgroundMedia();
        break;
    case O::UiPostPauseInformation: gUserInterface->PostPauseInformation(a[0] != 0);
        break;
    case O::DisplayWeatherEffects: return gDisplayWeatherEffects;
    case O::EnvSetEnabled: ((EEEnvironmentManager*)p)->SetEnabled(a[0] != 0);
        break;
    case O::EnvFnE123D: ((EEEnvironmentManager*)p)->FnE123D();
        break;
    case O::PathFreePaths: gPathManager.FreePaths();
        break;
    case O::PathReset: gPathManager.Reset();
        break;
    case O::PathRequestPending: gPathManager.RequestPendingPaths((EEMap*)a[0]);
        break;
    case O::EffClearEffects: ((EEEffectManager*)p)->ClearEffects();
        break;
    case O::AeClearEffects: gAEManager.ClearEffects();
        break;
    case O::CalamitiesDestroy: USingleton<EECalamityManager>::GetInstance()->DestroyCalamities();
        break;
    case O::CalamitiesRestore: USingleton<EECalamityManager>::GetInstance()->Restore(((EEGameState*)a[0])->mMajorVersion, ((EEGameState*)a[0])->mMinorVersion, *(std::vector<EECalamity*>*)p);
        break;
    case O::NewCalamityHelper: return P64(static_cast<FSPersistent*>(new EEPCalamityHelper));
    case O::SetLocalPlayerOut: gLocalPlayerOut = a[0] != 0;
        break;
    case O::SetSightUpdates: gSightUpdatesEnabled = a[0] != 0;
        break;
    case O::SetHerdUnreadValue: gHerdUnreadValue = (long)a[0];
        break;
    case O::SetCameraFollowing: gCameraFollowing = a[0] != 0;
        break;
    case O::SoundManagerPresent: return gSoundManager != NULL;
    case O::SoundSetMuted: gSoundManager->SetIsMuted(a[0] != 0);
        break;
    case O::WonNetPresent: return gWonNet != NULL;
    case O::WonNetClearGameList: gWonNet->ClearGameList();
        break;
    case O::CivBuilderFree: ee_screens_cb_free_civilization();   // the edited civilization deleted (ee_screens civ_whole.rs)
        break;
    case O::SimNoHumanDefeat: return gPlatSimNoHumanDefeat;
    case O::SimNoHumanDefeatHit: gPlatSimNoHumanDefeatHits++;
        break;
    case O::ScenarioEndCinematic: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_END_CINEMATIC, NULL, 0, 0);
        break;
    case O::ScenarioPrepare: gWorld.mScenarioManager->Prepare();
        break;
    case O::ScenarioApplyPendingEffects: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_APPLY_PENDING, NULL, 0, 0);
        break;
    case O::CommNumHumanPlayers: return gCommunications->GetNumHumanPlayers();
    case O::CommSetPlayerNumber: gCommunications->SetPlayerNumber((unsigned long)a[0]);
        break;
    case O::CommIsServer: return gCommunications->IsServer();
    case O::CommCTsProcessed: return gCommunications->GetNumberOfCTsProcessedInPhysics();
    case O::CommServer: return P64(dynamic_cast<EEServer*>(gCommunications));
    case O::ServerIsPaused: return ((EEServer*)p)->GetIsGamePaused();
    case O::ServerPause: ((EEServer*)p)->PauseGame();
        break;
    case O::ServerUnpause: ((EEServer*)p)->UnpauseGame();
        break;
    case O::ContinentRestoreRegions: EERestoreContinentRegions();
        break;
    case O::ContinentBuildRegions: gContinentManager.BuildRegions((EEMap*)a[0]);
        break;
    case O::UpdateLandContinents: ee_units_ck_body(EE_UNITS_CK_DO_UPDATE_LAND_CONTINENTS, 0, 0, 0, 0);
        break;
    case O::AiCollectComputerPlayers: ee_ai_collect_computer_players();
        break;
    case O::GraphicsReleaseScene: gGraphics->PostReleaseScene();
        break;
    case O::GraphicsInitialiseScene: gGraphics->PostInitialiseScene();
        break;
    case O::MusicSetIntensity: gMusicManager->SetIntensity((long)a[0]);
        break;
    case O::MusicStart: gMusicManager->Start();
        break;
    case O::AmbientEnable: gAmbientSoundManager.SetEnabled(gAmbientSoundEnabled);
        break;
    case O::AmbientRestart: gAmbientSoundManager.Restart();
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
    case O::DumpTextures: gTextureManager->DumpAllLoadedMedia(FILE_SPEC);
        break;
    case O::DumpModels: gModelManager->DumpAllLoadedMedia(FILE_SPEC);
        break;
    case O::DumpLeakedUnits: EEDumpLeakedUnits(FILE_SPEC);
        break;
    case O::DumpLeakTitle: fprintf(FILE_SPEC, "REFERENCE COUNTED MEMORY LEAKS\n\n");   // the reference-leak report: its title (nothing tracks references)
        break;
    // RecordStatistics' C++ calls and members (gamecpp world_stats.rs; p the world)
    case O::WsTiles: return W->mMap->GetTileCount();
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
    case O::ViewportOrthoWidth: return gViewport.GetOrthographicRectangle().GetWidth();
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

void EEWorld::ScreenToWorld(const GE2DPoint& inPoint, GE3DPoint& outPoint)
{ ee_gamecpp_world_screen_to_world((const float(*)[2])&inPoint.mX, (float(*)[3])&outPoint.mX); }

EEPlayer* EEWorld::GetPlayerBySlot(unsigned char inSlot)
{ return (EEPlayer*)ee_gamecpp_world_player_by_slot(this, inSlot); }

void EEWorld::SetDiplomaticStance(unsigned long inPlayerID, long inOther, long inStance)
{ ee_gamecpp_world_set_stance(this, inPlayerID, inOther, inStance); }

long EEWorld::PauseGame() { return ee_gamecpp_world_pause(true); }
void EEWorld::RemoveDisconnectedPlayer(unsigned long inPlayer) { ee_gamecpp_world_remove_disconnected(this, inPlayer); }
long EEWorld::UnpauseGame() { return ee_gamecpp_world_pause(false); }
void EEWorld::StartGame(EEGameState* inState, bool inLocked) { ee_gamecpp_world_start_game(this, inState, inLocked); }
EEGhostUnit* EEWorld::GetGhostUnit(size_t inIndex) { return (EEGhostUnit*)ee_app_ghost_at(inIndex); }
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
// TEST ONLY: the UI fixture (EETestFixture.cpp registers its configure step here, at static initialization: this unit
// names no symbol of the test drivers, so they stay out of its dependencies) and the headless simulation's driver
// (ee_game fixture and sim_driver, called directly)
void GXGameSize(unsigned long inPercent, bool inWindowed, unsigned long* outWidth, unsigned long* outHeight);   // gx/GX.h
#include <stdio.h>
#include <string.h>
#include <string>
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GERasterizer.h"

#include "ee/EmpireEarth.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEEvent.h"
#include "ee/EEDatabase.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEAIUnitTargetingTable.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEPathManager.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEGameState.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EEAEManager.h"
#include "ee/EEAmbientSoundManager.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EECivPowersManager.h"
#include "lle/UResourceFile.h"
#include "rust/base/time.h"
#include "lle/FSChunk.h"          // FSPersistentList
#include "ee/EEMap.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEPChecksum.h"
#include "ee/EEPPlayerHelper.h"
#include "ee/EEPWorldHelper.h"
#include "ee/EEPMultiplayerHelper.h"
#include "ee/EEPCalamityHelper.h"
#include "ee/EEPersistentTemplates.h"
#include "lle/GEModelManager.h"
#include "lle/SESoundManager.h"
#include "ee/EEMusicManager.h"
#include "ee/EEGameSound.h"
#include "ee/EEGraphics.h"
#include "ee/EECPNextUnits.h"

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

HINSTANCE gInstance;                        // 0x5319d8 (WinMain's instance, set by 0x540d73)

// (the loading splash screen, EEStartScreen: ee_game gamecpp start_screen.rs; the start-up and shutdown bodies, the
// game timer sTimer 0x5319ec and the start-up video mode 0x52a1a8: startup.rs, which calls them by path)

// Sums a checksum over the directory's files matching the pattern (name order, one encrypted name skipped): file
// bytes, or write time and size when asked
#include <algorithm>
#include "ee/EEStringIDs.h"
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

#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/NEProtocol.h"
#include "lle/NEMessage.h"
#include "ee/EEMessage.h"

#include "lle/UIFontTable.h"
#include "ee/EERenderObject.h"
#include "ee/EERenderLists.h"
#include "ee/EEROTerrain.h"
#include "ee/EEROGroundShadows.h"
#include "ee/EEROUnits.h"
#include "ee/EEROWater.h"
#include "ee/EEROEffects.h"

// the game view and water ripple constants (.rdata 0x442090..0x4420a8, read from memory by both graphics initializers)
#include "lle/Input System.h"
#include "ee/EEUserInterface.h"

#include "lle/GERhombus.h"
#include "ee/EEMouse.h"
#include "ee/RTSMousePointer.h"
#include "ee/EEDataPreLoading.h"
#include "ee/EEPhysics.h"

#include "lle/UIControl.h"
#include "ee/EEUIManager.h"

#include <list>
#include "lle/NESynchronousCommunications.h"
#include "ee/EECommunications.h"

#include <typeinfo>
#include "ee/EEUnit.h"

// Creates the game state, empty
EEGameState::EEGameState()
    : mChecksum(true)
{
    this->Init();
}

// Destroys the game state, clearing it
EEGameState::~EEGameState()
{
    this->Clear();
}

// the game view in 1600 x 1200 layout units -> the window (reloaded at each use: named consts; 0x44217c, 0x4413bc)

// Sets the viewport to the rectangle (given in 1600x1200 layout units, scaled to the window unless the camera is
// free) and stops camera following
void EESetGameViewRectangle(const GERectangle& inRectangle)
{
    ee_gamecpp_startup_game_view(reinterpret_cast<const EeGeRectangle*>(&inRectangle));
}

#ifdef _WIN32
static HANDLE sInstanceMutex;
#endif

// Creates the single-instance mutex; returns false when another copy of the game already holds it
// (called by the start-up 0x540d73)
bool EECreateInstanceMutex()
{
#ifdef _WIN32   // (the test harness finds the GetLastError call here: keep it direct)
    // TEST ONLY: under the UI fixture (EE_TEST_UI), EE_TEST_INSTANCE=<name> names the mutex per instance, so that a
    // two-instance test (tools/harness/lan_game.py) can run both games on one machine
    std::string theName("MadDocSoftwarePresentsEmpireEarthExpansion");
    const char* theInstance = getenv("EE_TEST_INSTANCE");
    if (getenv("EE_TEST_UI") != NULL && theInstance != NULL && *theInstance != 0)
        theName += std::string("-") + theInstance;
    sInstanceMutex = CreateMutex(NULL, FALSE, theName.c_str());
    if (sInstanceMutex != NULL && GetLastError() == 0)
        return true;
    return false;
#else
    return PlatSystemSingleInstance("MadDocSoftwarePresentsEmpireEarthExpansion") != 0;
#endif
}

// Closes the single-instance mutex and saves the preferences
// (no direct caller: registered as a shutdown routine)
void EEReleaseInstanceMutex(bool inShutdown)
{
#ifdef _WIN32
    CloseHandle(sInstanceMutex);
#endif
    gGamePreferences.Save();
}

// Database shutdown is defined with the startup family below.

#include "ee/EEDisplayDevices.h"

extern std::vector<GETexture*> gU4E8EF0; // defined in EERenderObject.cpp

#include "ee/EEWonNet.h"

#include "ee/EEButtonObject.h"

// port: the menus' resolution. Their controls are laid out for 1024x768 (pixel sizes; the forms anchor to their
// edges), so they keep its height of 768 and take the game resolution's aspect ratio: the frame scales to the window
// without the 4:3 stretch, and each control keeps its designed proportions. A game resolution under 768 lines is used
// as it is.
unsigned long EEMenuHeight()
{
    return gGameWindowHeight > 768 ? 768 : gGameWindowHeight;
}

unsigned long EEMenuWidth()
{
    return ee_gamecpp_menu_width(gGameWindowWidth, gGameWindowHeight);   // (gamecpp posix_main.rs)
}

#include "lle/Graphics Engine.h"

// Starts the graphics engine, picks the preferred rasterizer, validates screen, depths and resolution (falling
// back to 800x600x16), creates and captures the game window; returns true
bool EEInitializeDisplay()
{
    return ee_gamecpp_startup_display();
}

#ifdef _WIN32
#include <objbase.h>
#endif

#pragma optimize("g", off)   // rule 4, owner 2026-11-01: WinMain is no-/Og (memory locals, constant push 1/pop eax test)
// Runs the game: single-instance check, start-up, splash and intro, the user interface loop, then shutdown;
// returns 1 when the original Empire Earth install is missing, else 0
// (the previous instance and show command arguments are unused)
// (EESimPreferences, the window's event pump and the native message hook: gamecpp entry.rs, window_pump.rs)

// The game's run (ee_game gamecpp entry.rs): the Rust library's start first, the window system, the engine, the
// start-up under the splash screen, the menus, the command line and the user interface's run, then the shutdown
static int EERun(HINSTANCE inInstance, char* inCommandLine)
{
    return ee_gamecpp_entry_run((void*)inInstance, inCommandLine);
}

#ifdef _WIN32
// the Windows entry point (the previous instance and show command arguments are unused)
int WINAPI WinMain(HINSTANCE inInstance, HINSTANCE inPreviousInstance, LPSTR inCommandLine, int inShowCommand)
{
    return EERun(inInstance, inCommandLine);
}
#else
// The POSIX entry point: EE-SIM's run (ee-aoc --sim ..., or an ee-sim executable), else the game. The arguments'
// test, the command line, the data root's check and entry and --smoke-test are ee_game gamecpp posix_main.rs's.
int EESimMain(int argc, char** argv);   // EESim.cpp (TEST ONLY): the headless simulation, "ee-aoc --sim ..."

int main(int argc, char** argv)
{
    int theSkip = ee_gamecpp_posix_sim_skip(argc, argv);
    if (theSkip >= 0) {
        int theResult = EESimMain(argc - theSkip, argv + theSkip);
        if (theResult != -1)
            return theResult;
        argc = 1;   // the simulation's own options are not the game's command line
    }
    char* theCommandLine = NULL;
    int theCode = ee_gamecpp_posix_start(argc, argv, &theCommandLine);
    if (theCode >= 0)
        return theCode;
    int theResult = EERun(NULL, theCommandLine);
    if (gPlatSimMode)
        ee_sim_driver_game_ended(theResult);   // (does not return)
    return theResult;
}
#endif
#pragma optimize("g", on)   // ??_GUResourceFile 0x54494d (no-/Og in the original) is emitted under WinMain's state

// Loads and starts a .wav or .mp3 sound (a bare name tries .wav, then .mp3), registering it as a one-shot when
// asked; returns the sample and instance, -1 on failure
void EELoadSound(const UString& inName, unsigned long inType, unsigned long& outSample,
                 unsigned long& outInstance, unsigned long inFlag)
{
    ee_gamecpp_startup_load_sound(&inName, inType, &outSample, &outInstance, inFlag);
}

#include "ee/EEStartingResources.h"
#include "ee/EEMedia.h"
#include "lle/USingleton.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EESoundObject.h"
#include "ee/EEMusicObject.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEAnimal.h"
#include "ee/EEColorTable.h"
#include "ee/EEUCUpgradeTable.h"
#include "ee/EECPBehavior.h"
#include "ee/EEGameVariant.h"
#include "ee/EECalamityManager.h"
#include "ee/EERandomMapClass.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEArtificialIntelligence.h"
#include "ee/EECheatCodes.h"

#include "lle/User Interface.h"

// Starts the sound engine and music conductor from the preferences and creates the sound manager; returns false
// if the sound engine fails, else true
bool EEInitializeSounds()
{
    return ee_gamecpp_startup_sounds();
}

// Cleanup routines defined in other units
void EEReportLeakingUnits();

// ------------------------------------------------------------------------- the start-up's C++ (gamecpp startup.rs)

#include <utility>
#include "rust/audio/sound.h"
#include "rust/game/gamecpp.h"
#include "rust/game/physics.h"
#include "rust/game/preload.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "rust/ui/bgtableobj.h"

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

// The start-up's C++ calls and members (EeGameCpp's start-up section; EEMessage.cpp's EEMessageOp default): one
// statement each
int64_t EEStartupOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the floating point, the engines
    case O::IsInitialize: return ISInitialize(gInstance, gGameWindow, gResource, 100, 250);
    case O::GeInitialize: return GEInitialize(EEStartupDirectorySpec(), gInstance);
    case O::SeInitialize: return SEInitialize(EEStartupDirectorySpec(), gGameWindow);
    case O::RegisterShutdownMutex: return URegisterShutdown(EEReleaseInstanceMutex);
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
    case O::TexturesSetPath: gTextureManager->SetTexturePath(gDataPath);
        break;
    case O::ModelsSetPath: gModelManager->SetModelPath(gDataPath);
        break;
    case O::SoundSetPath: gSoundManager->SetPath(gDataPath);
        break;
    case O::PrefScreenID: return SCREEN_ID;
    case O::PrefGameBitDepthValid: return !(SETTINGS.mGameBitDepth != 32 && SETTINGS.mGameBitDepth != 16);
    case O::PrefTextureBitDepthValid: return !(SETTINGS.mTextureBitDepth != 32 && SETTINGS.mTextureBitDepth != 16);
    case O::PrefSetGameBitDepth16: SETTINGS.mGameBitDepth = 16;
        break;
    case O::PrefSetTextureBitDepth16: SETTINGS.mTextureBitDepth = 16;
        break;
    case O::PrefFullScreen: return SETTINGS.GetFullScreen();
    case O::PrefSave: gGamePreferences.Save();
        break;
    case O::PrefSetRasterizerName: SETTINGS.mRasterizerName = gRasterizer->GetName();
        break;
    case O::WindowResize: gGameWindow->Resize((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::WindowHeight: return gGameWindow->GetHeight();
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
    case O::GameWindowWidth: return gGameWindowWidth;
    case O::GameWindowHeight: return gGameWindowHeight;
    case O::SetGameWindowFallback: gGameWindowWidth = 800, gGameWindowHeight = 600, SETTINGS.mGameBitDepth = 16;
        break;
    case O::MenuWidth: return EEMenuWidth();
    case O::MenuHeight: return EEMenuHeight();
    case O::RectRoundToNearest: ((GERectangle*)a[0])->RoundToNearest();
        break;
    case O::ViewportSetViewRectangle: gViewport.SetViewRectangle(*(GERectangle*)a[0]);
        break;
    case O::SceneFlagsClear: gB529066 = false, gCameraFollowing = false, gB529068 = false;
        break;
    case O::RasterizerSelect: gRasterizer = GERasterizer::GetRasterizer((unsigned long)a[0]);
        break;
    case O::RasterizerIsPreferred: return gRasterizer->GetName() == SETTINGS.mRasterizerName;
    case O::RastActivate: return gRasterizer->Activate();
    case O::RastIsActivated: return gRasterizer->GetIsActivated();
    case O::RastDeactivate: gRasterizer->Deactivate();
        break;
    case O::RastScreenCount: return gRasterizer->GetScreenCount();
    case O::RastSetScreenID: gRasterizer->SetScreenID(SCREEN_ID);
        break;
    case O::SetScreenIndexZero: gScreenIndex = 0;
        break;
    case O::RastActivateScreen: return gRasterizer->ActivateScreen(SCREEN_ID, gTextureManager, gGameWindow, SETTINGS.GetScreenMode(), a[0] != 0, (long)a[1]);
    case O::RastClearStart: gRasterizer->Clear(GEColor(0.0f, 0.0f, 0.0f), GERectangle(0.0f, 0.0f, 640.0f, 480.0f), (unsigned long)a[0]);
        break;
    case O::RastShowScene: gRasterizer->ShowScene((unsigned long)a[0]);
        break;
    case O::RastPrimaryPresent: return gRasterizer->GetPrimarySurface((unsigned long)a[0]) != NULL;
    case O::RastSecondaryPresent: return gRasterizer->GetSecondarySurface((unsigned long)a[0]) != NULL;
    case O::RastPrimaryClear: gRasterizer->GetPrimarySurface((unsigned long)a[0])->Clear(*(GERectangle*)a[1], sStartupBlack, 1.0f);
        break;
    case O::RastSecondaryClear: gRasterizer->GetSecondarySurface((unsigned long)a[0])->Clear(*(GERectangle*)a[1], sStartupBlack, 1.0f);
        break;
    case O::RastSetFog: gRasterizer->SetFog((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetFogColor: gRasterizer->SetFogColor(GEColor(f[0], f[1], f[2]), (unsigned long)a[0]);
        break;
    case O::RastSetFogType: gRasterizer->SetFogType((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetAmbientColor: gRasterizer->SetAmbientColor(GEColor(f[0], f[1], f[2]), (unsigned long)a[0]);
        break;
    case O::RastSetAmbientIntensity: gRasterizer->SetAmbientIntensity(f[0], (unsigned long)a[0]);
        break;
    case O::RastSetColorKeying: gRasterizer->SetColorKeying((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetCullingCW: gRasterizer->SetCulling(kCullCW);
        break;
    case O::RastSetLighting: gRasterizer->SetLighting((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetProjectionMode: gRasterizer->SetProjectionMode((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetShading: gRasterizer->SetShading((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetSpecular: gRasterizer->SetSpecular((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetZBufferOff: gRasterizer->SetZBuffer(kZBufferDisabled, (unsigned long)a[0]);
        break;
    case O::RastSetZCompareLessEqual: gRasterizer->SetZCompare(kCompareLessEqual, (unsigned long)a[0]);
        break;
    case O::RastSetDithering: gRasterizer->SetDithering((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetAntiAliasingPref: gRasterizer->SetAntiAliasing(SETTINGS.mAntiAliasing != false, (unsigned long)a[0]);
        break;
    case O::RastSetAlphaTesting: gRasterizer->SetAlphaTesting((long)a[0], (unsigned long)a[1]);
        break;
    case O::RastSetAlphaCompareGreater: gRasterizer->SetAlphaTestingCompareState(kCompareGreater, (unsigned long)a[0]);
        break;
    case O::RastSetAlphaRef: gRasterizer->SetAlphaTestingRefValue(f[0], (unsigned long)a[0]);
        break;
    case O::RastSetVSyncPref: gRasterizer->SetWaitForVSync(SETTINGS.mWaitForVSync, (unsigned long)a[0]);
        break;
    case O::RastSetWaterRipple: gRasterizer->SetWaterRippleEffect(f[0], f[1], f[2]);
        break;
    case O::ScreenModeCount: return gRasterizer->GetScreen((unsigned long)a[0])->GetModeCount();
    case O::ScreenCurrentMode: *(GEVideoMode*)a[1] = gRasterizer->GetScreen((unsigned long)a[0])->GetCurrentMode();
        break;
    case O::ScreenMode: *(GEVideoMode*)a[2] = gRasterizer->GetScreen((unsigned long)a[0])->GetMode((unsigned long)a[1]);
        break;
    case O::ScreenSetMode: gRasterizer->GetScreen((unsigned long)a[0])->SetMode((unsigned long)a[1]);
        break;
    case O::ScreenCapture: return gRasterizer->GetScreen(SCREEN_ID)->Capture(gGameWindow, SETTINGS.GetFullScreen());
    case O::ScreenReleaseWindow: gRasterizer->GetScreen(SCREEN_ID)->Release(gGameWindow);
        break;
    case O::ScreenCurrentModeIndex: return gRasterizer->GetScreen(SCREEN_ID)->GetCurrentModeIndex();
    case O::ScreenDesktopRect: *(GERectangle*)a[0] = gRasterizer->GetScreen(SCREEN_ID)->GetDesktopRectangle();
        break;
    case O::Screen32BitDevice: return gRasterizer->GetScreen(SCREEN_ID)->Get32BitDeviceSupport();
    case O::Screen32BitTexture: return gRasterizer->GetScreen(SCREEN_ID)->Get32BitTextureSupport();
    case O::DebugVideoModeActive: ESDebugOut("!::EESetVideoMode: Requested video mode is already active.\n");
        break;
    case O::DebugVideoModeChanged: ESDebugOut("!::EESetVideoMode: Video mode changed to %ldx%ldx%ld at %ldHz.\n", ((GEVideoMode*)a[0])->mWidth, ((GEVideoMode*)a[0])->mHeight, ((GEVideoMode*)a[0])->mBitCount, ((GEVideoMode*)a[0])->mRefreshRate);
        break;
    case O::NewRoTerrain: gU56535C = new EEROTerrain;
        break;
    case O::NewRoGroundShadows: gU565358 = new EEROGroundShadows;
        break;
    case O::NewRoUnits: gU565354 = new EEROUnits;
        break;
    case O::NewRoWater: gU565350 = new EEROWater;
        break;
    case O::NewRoEffects: gU565360 = new EEROEffects;
        break;
    case O::DeleteRoWater: delete std::exchange(gU565350, nullptr);
        break;
    case O::DeleteRoGroundShadows: delete std::exchange(gU565358, nullptr);
        break;
    case O::DeleteRo4C: delete std::exchange(gU56534C, nullptr);
        break;
    case O::DeleteRoTerrain: delete std::exchange(gU56535C, nullptr);
        break;
    case O::DeleteRoUnits: delete std::exchange(gU565354, nullptr);
        break;
    case O::DeleteRoEffects: delete std::exchange(gU565360, nullptr);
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
    // the media
    case O::UiLoadIcons: gEEGameUI.mLoadIcons();
        break;
    case O::UiUnloadIcons: gEEGameUI.mUnloadIcons();
        break;
    case O::UiReloadIcons: gEEGameUI.mReloadIcons();
        break;
    case O::UiMiniMapLoadMedia: gEEGameUI.mMiniMapLoadMedia();
        break;
    case O::UiMiniMapUnloadMedia: gEEGameUI.mMiniMapUnloadMedia();
        break;
    case O::RoUnitsLoadMedia: EEROUnits::LoadMedia();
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
    case O::NewMousePointer: gMousePointer = new RTSMousePointer(gMouse, gGameWindow, 0);
        break;
    case O::MousePointerPost: gMousePointer->mThread->Post((unsigned long)a[0], NULL, NULL, true);
        break;
    case O::MousePointerShown: return gMousePointer->mIsShown;
    case O::MousePointerShutdown: ee_gamecpp_startup_quit_thread(gMousePointer->mThread, gMousePointer->mThreadDone);
        break;
    case O::MousePointerDelete: delete std::exchange(gMousePointer, nullptr);
        break;
    case O::MousePointerPostSurface: gMousePointer->mThread->Post(0x405, gRasterizer->GetPrimarySurface(SCREEN_ID), NULL, true);
        break;
    case O::NewGraphics: gGraphics = new EEGraphics(gRasterizer, SCREEN_ID, gMouse, gUIManager, 0);
        break;
    case O::GfxShutdown: gGraphics->Shutdown();
        break;
    case O::GfxDelete: delete std::exchange(gGraphics, nullptr);
        break;
    case O::GfxPostMessage50AAndWait: ee_gamecpp_gfx_post_50a_and_wait(gGraphics);
        break;
    case O::GfxSetSecondarySurface: ee_rts_graphics_set_surface(gGraphics, gRasterizer->GetSecondarySurface(SCREEN_ID));
        break;
    case O::NewDataPreLoading: gDataPreLoading = new EEDataPreLoading(0);
        break;
    case O::PreloadShutdown: ee_gamecpp_startup_quit_thread(gDataPreLoading->mThread, gDataPreLoading->mThreadDone);
        break;
    case O::PreloadDelete: delete std::exchange(gDataPreLoading, nullptr);
        break;
    case O::PreloadWaitForQueue: (long)ee_preload_wait_for_queue(gDataPreLoading);
        break;
    case O::NewPhysics: gPhysics = new EEPhysics(gGraphics, (EeTimeTimer*)p);
        break;
    case O::PhysShutdown: ee_gamecpp_startup_quit_thread(gPhysics->mThread, gPhysics->mThreadDone);
        break;
    case O::PhysDelete: delete std::exchange(gPhysics, nullptr);
        break;
    case O::PhysPostInit: ee_physics_post(gPhysics, 0x509);
        break;
    case O::CommDelete: delete gCommunications;
        break;
    case O::CommDeleteDetached: delete std::exchange(gCommunications, nullptr);
        break;
    case O::WonNetDeleteDetached: delete std::exchange(gWonNet, nullptr);
        break;
    case O::UserInterfaceDelete: delete std::exchange(gUserInterface, nullptr);
        break;
    case O::WorldClear: gWorld.Clear();
        break;
    case O::GameStateClear: gGameState.Clear();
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
    case O::MixerGet: return (long)ee_sound_mixer_get((uint32_t)0, reinterpret_cast<EeSoundMixer**>(&gConductor));
    case O::MixerUse: return (long)ee_sound_mixer_use(reinterpret_cast<EeSoundMixer*>(gConductor));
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
    case O::AmbientStop: gAmbientSoundManager.StopSounds();
        break;
    case O::AmbientSetEnabled: gAmbientSoundManager.SetEnabled(a[0] != 0);
        break;
    case O::AmbientLoad: gAmbientSoundManager.Load(*SPEC);
        break;
    case O::AmbientClearSounds: gAmbientSoundManager.ClearSounds();
        break;
    // the database
    case O::LoadRules: ee_gamecpp_db_load_rules(gDataPath);
        break;
    case O::TerrainColorsLoad: return EETerrainColorTable::Load();
    case O::DbLoadStartingResources: return EEStartingResources::Load(SPEC);
    case O::DbLoadUnitBehavior: return EEUnitBehavior::Load(SPEC);
    case O::DbLoadSounds: return EESoundObject::LoadTable(SPEC);
    case O::DbLoadGraphics: return EEGraphicObject::LoadTable(SPEC);
    case O::DbLoadGfxEffects: return EEGraphicEffect::LoadTable(SPEC);
    case O::DbLoadMusic: return EEMusicObject::LoadTable(SPEC);
    case O::DbLoadWorld: return gWorldTable.Load(SPEC);
    case O::DbLoadFamily: return EETerrainTypeTable::LoadDamageTables(SPEC);
    case O::DbLoadButtons: return EEButtonObject::Load(SPEC);
    case O::DbLoadTechTree: return gTechTree.Load(*SPEC);
    case O::DbLoadAnimals: return EEAnimal::Load(SPEC);
    case O::DbLoadColorTable: return EEColorTable::Load(SPEC);
    case O::DbLoadAIUnitTargeting: return EEAIUnitTargetingTable::Load(SPEC);
    case O::DbLoadTerrain: return EETerrainTable::Load(SPEC);
    case O::DbLoadTerrainType: return EETerrainTypeTable::Load(SPEC);
    case O::DbLoadCliffTerrain: return EECliffTerrainTable::Load(SPEC);
    case O::DbLoadCivPowers: return gCivPowersManager.Load(SPEC);
    case O::DbLoadCivilization: return gCivilizationManager.Load(SPEC);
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
    case O::AnimalsUnload: EEAnimal::Unload();
        break;
    case O::CalamityClassesDestroy: ee_gamecpp_calamity_destroy_classes(EECalamityManager::GetInstance());
        break;
    case O::DatabaseObjectsClear: gDatabaseObjects.Clear();
        break;
    case O::ButtonsUnload: EEButtonObject::Unload();
        break;
    case O::MusicObjectsClear: EEMusicObject::ClearAll();
        break;
    case O::ColorTableUnload: EEColorTable::Unload();
        break;
    case O::TargetingTableUnload: EEAIUnitTargetingTable::Unload();
        break;
    case O::TerrainTableUnload: EETerrainTable::Unload();
        break;
    case O::TerrainColorsUnload: EETerrainColorTable::Unload();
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
    case O::GameVariantUnload: EEGameVariant::Unload();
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
    case O::LobbyOptionsSetDefaults: ee_gamecpp_options_set_defaults(&gWorld.mLobbyOptions);
        break;
    case O::WorldOptionsSetDefaults: ee_gamecpp_options_set_defaults(&gWorld.mGameOptions);
        break;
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
    case O::MouseSetWindowBounds: gMouse->SetBounds(GERectangle(0.0f, 0.0f, (float)gGameWindow->GetWidth(), (float)gGameWindow->GetHeight()));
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
    case O::NewGameTimer: return P64(ee_time_timer_new(0, 0, true));
    case O::DeleteGameTimer: ee_time_timer_free((EeTimeTimer*)p);
        break;
    case O::ContinentsShutdown: EEAIContinentManager::Shutdown();
        break;
    case O::AeManagerClear: gAEManager.Clear();
        break;
    case O::CpOnAttackPlayer: EECPUnitsOnAttackPlayer((EEComputerPlayer*)p, (long)a[0], a[1] != 0);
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
    case O::EntryRegisterEeMessages: EEMessage::RegisterKnownMessages();
        break;
    case O::EntryArchiveCount: return gDataPath->GetArchiveCount();
    case O::EntryArchiveTimestamp: return gDataPath->GetArchive((unsigned long)a[0]).GetTag(UWideString("Timestamp"), WSTR) == kErrorOK;
    case O::EntryStrData: return P64((const char*)WSTR);
    case O::EntryVersionTrim: gGameVersion = gGameVersion.GetIndexedSubstring(gGameVersion.Find("v", 0), gGameVersion.GetLength() - 1);
        break;
    case O::EntryVersionAppend: gGameVersion += (const char*)a[0];
        break;
    case O::RunInstanceMutex: return EECreateInstanceMutex();
    // round 12, fork D (gamecpp window_pump.rs)
    case O::C12GameWindowSize: return gGameWindow == NULL ? 0 : a[0] == 0 ? gGameWindow->GetWidth() : gGameWindow->GetHeight();
    case O::C12WonNetCffdd: ((EEWonNet*)p)->FnCFFDD(0);
        break;
    case O::C12WonNetCfff2: ((EEWonNet*)p)->FnCFFF2();
        break;
    case O::RunComInit:
#ifdef _WIN32
        return CoInitialize(NULL);
#endif
        break;
    case O::RunComUninit:
#ifdef _WIN32
        CoUninitialize();
#endif
        break;
    case O::RunSetInstance: gInstance = (HINSTANCE)a[0];
        break;
    case O::RunFsInitialize: FSInitialize("");
        break;
    case O::RunNewResource: return (gResource = new UResourceFile((HINSTANCE)a[0])) != NULL;   // the language resources are linked into the exe
    case O::RunPreferencesLoad: return gGamePreferences.Load();
    case O::RunUserInterface: return gUserInterface->Run((void*)&(const UString&)UString((const char*)a[0]));
    default: return EEGraphicsOp(inOp, p, a, f);
    }
    return 0;
}

// The deferred COMDATs at the end of the unit (0x14494d..0x14622a: the inline-class deleting dtors and every template
// instantiation) are compiled without /Og, while every user function is -O1: the file ends with an unmatched
// `#pragma optimize("g", off)` (VC6 compiles deferred inline/template bodies at the end of the TU with the pragma
// state in force there; probe build/scratch_exe-core/probes/p2.cpp). Evidence: with it vector<EEUnitSet*>::_Buy
// 0x54541f goes 17.65 -> exact and nothing else changes.
#pragma optimize("g", off)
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
    case O::DuPixelFormatA8R8G8B8: return kPixelFormatA8R8G8B8;
    case O::DuActiveRasterizer: return P64(GERasterizer::GetActiveRasterizer());
    case O::DuDevicesClear: gDisplayRasterizers.clear();
        break;
    case O::DuRasterizerCount: return GERasterizer::GetRasterizerCount();
    case O::DuRasterizerAt: return P64(GERasterizer::GetRasterizer((unsigned long)a[0]));
    case O::DuActivate: return RZ->Activate();
    case O::DuDeactivate: RZ->Deactivate();
        break;
    case O::DuPushRasterizer: gDisplayRasterizers.push_back(EEDisplayRasterizer{UWideString(RZ->GetName()), {}, (unsigned long)a[0]});
        break;
    case O::DuScreenCount: return RZ->GetScreenCount();
    case O::DuScreenAt: return P64(RZ->GetScreen((unsigned long)a[0]));
    case O::DuPushScreen: gDisplayRasterizers.back().mScreens.push_back(EEDisplayScreen{UWideString(SCR->GetName()), {}, (unsigned long)a[0]});
        break;
    case O::DuVideoMemory: return RZ->GetTotalVideoMemory((unsigned long)a[0], *(unsigned long*)a[1]);
    case O::DuModeCount: return SCR->GetModeCount();
    case O::DuModeAt: *(GEVideoMode*)a[1] = SCR->GetMode((unsigned long)a[0]);
        break;
    case O::Du32Bit: return SCR->Get32BitDeviceSupport();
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
    case O::DuSetLocal: ((EEEffect*)p)->SetLocalTo(::gWorld.GetCurrentPlayer()->mPlayerID);
        break;
    case O::DuSelectedGroup: return P64(::gWorld.GetCurrentPlayer()->mSelectedGroup);
    case O::DuPickScreenTile: return P64(::gWorld.mMap->PickScreenTile(SP(0), *(long*)a[1], *(long*)a[2], a[3] != 0));
    case O::DuTileAt: return P64(::gWorld.mMap->GetTileAt(SP(0), *(long*)a[1], *(long*)a[2]));
    case O::DuLocationAt: return P64(::gWorld.mMap->GetLocationAt(SP(0), PT(1), a[2] != 0));
    // leaving the game
    case O::DuIsClient: return gCommunications->IsClient() == true;
    case O::DuClientConnected: return static_cast<EEClient*>(gCommunications)->GetConnection() != NULL;
    case O::DuRemoveSelf: gCommunications->ExecuteRemovePlayer(::gWorld.mCurrentPlayer, false, false, true);
        break;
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
