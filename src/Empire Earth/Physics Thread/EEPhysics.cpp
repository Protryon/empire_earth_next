// The Physics Thread's original units as one unit (game core lane, round 19): each original unit a section under its
// own comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/rts.h"
#include "rust/game/gamecpp.h"
#include <stdio.h>
#include <vector>
#include <stdlib.h>
#include <functional>
#include <math.h>
#include <string.h>
#include <algorithm>

#include "lle/LowLevelEngine.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "rust/sim/units.h"
#include "ee/EEPhysics.h"
#include "ee/EEGraphics.h"
#include "lle/NEMessage.h"
#include "lle/Input System.h"
#include "lle/GERhombus.h"
#include "rust/sim/units.h"
#include "ee/EmpireEarth.h"
#include "ee/EEMessage.h"
#include "ee/EEAEManager.h"
#include "lle/NESynchronousCommunications.h"
#include "ee/EECommunications.h"
#include "lle/NESynchronousServer.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEScenarioManager.h"
#include "lle/UIBlinkingButton.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "rust/sim/units.h"
#include "lle/USingleton.h"
#include "lle/GETerrainMesh.h"
#include "lle/NESynchronousClient.h"
#include "ee/EECalamityManager.h"
#include "ee/EEContagionManager.h"
#include "ee/EEPathManager.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EECivPowersManager.h"
#include "ee/EEUserInterface.h"
#include "ee/EEArtificialIntelligence.h"
#include "ee/EEMap.h"
#include "ee/EEGameLog.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEUGRust.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EECombatGoals.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EESaveGameFiles.h"
#include "rust/game/game_log.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/units.h"

// ==== EEAirTrafficControl.cpp =====================================================================================
// (0x14e839..0x151c28: the class is Rust's whole: ee_units atc.rs, its host included, atc_save.rs, atc_views.rs)

// ==== EEPhysics.cpp ===============================================================================================
// C:\EEX\Empire Earth\Physics Thread\EEPhysics.cpp (__FILE__ 0x4c1e80). The physics thread: 0x151c28..0x15436d (the
// "EEPhysics Data" key's init chain, the class in definition order, the inline COMDATs of other classes after their
// first users). Unit flags: the exe's module set.
// chain at 0x551c28 (wrapper)
//   object 0x931ce0  ctor __imp_??0UString@@QAE@PBD@Z  dtor __imp_??1UString@@UAE@XZ

extern unsigned long& gContinentManagerChecksum;  // 0x530d10 (the continent manager's checksum; provisional name)

// Creates the physics simulation: the engine's part first (the thread, its events, the timer: the original's
// RTSPhysics ctor, 1 tick a second, priority 0xf), then makes its save-game lock, resets its clocks and starts the
// thread's main loop
EEPhysics::EEPhysics(EEGraphics* inGraphics, EeTimeTimer* inTimer)
    : mRandom(1), mInputMessagesProcessed(0), mLastOutOfSynchChecksum(0)
{
    ee_rts_physics_construct(this, inGraphics, inTimer, 1, 0xf);   // (rts physics.rs)
    ee_physics_construct(this);   // (physics.rs)
}

// Destroys the physics simulation, releasing its save-game lock, then the engine's part (the original's RTSPhysics
// dtor: the thread stopped, its events and lock freed)
EEPhysics::~EEPhysics()
{
    TSScheduler::DestroyCriticalSection(this->mSaveGameLock);
    ee_rts_physics_destruct(this);
}
// its own lines: the test profile's harness hook (tools/build.py HARNESS_HOOKS)
void EEPhysics::Tick()
{
    ee_physics_tick(this);
}
// The engine loop's C++ calls (ee_game rts physics.rs PhysicsCpp; were RTSPhysics.cpp's)
extern "C" {
EeRtsPhysicsFields* ee_rtsphyscpp_fields(EEPhysics* inPhysics) { return inPhysics; }
const char* ee_rtsphyscpp_thread_name() { return gPhysicsThreadName; }
uint32_t ee_rtsphyscpp_random_seed(EEPhysics* inPhysics) { return inPhysics->mRandom.GetSeed(); }
void ee_rtsphyscpp_set_random_seed(EEPhysics* inPhysics, uint32_t inSeed) { inPhysics->mRandom.SetSeed(inSeed); }
float ee_rtsphyscpp_random(EEPhysics* inPhysics) { return inPhysics->mRandom.Generate(); }
void ee_rtsphyscpp_tick(EEPhysics* inPhysics) { inPhysics->Tick(); }
void ee_rtsphyscpp_debug_out(const char* inText) { ESDebugOut("%s", inText); }

// an FSFile's write of an unsigned long (rts units.rs)
long ee_rtscpp_write_ulong(FSFile* inFile, unsigned long inValue) { return inFile->Write(inValue); }
}

// its own lines: the test profile's harness hook (tools/build.py HARNESS_HOOKS)
void EEPhysics::ReportStatistics()
{
    ee_physics_report_statistics(this);
}

// Returns the game speed and elapsed game time as text ("<speed> hh:mm:ss")
UWideString EEPhysics::GetTimeString()
{
    char theText[64];
    ee_physics_time_string(this, theText, sizeof theText);
    return UWideString(theText);
}

// port: the loaded values the load's rebuilding set again (EEAfterLoad), then those that wait for the others
// (EEAfterLoadLast), run at the loaded game's first tick (R5a.2, "load equals continue"; the loaded seed is Rust's:
// ee_physics_loaded_seed)
// (ee/EESaveGameFiles.h; the lists and their run are physics.rs')
void EEAfterLoad(std::function<void()> inFixup)
{
    ee_physics_after_load(false, new std::function<void()>(inFixup));
}

void EEAfterLoadLast(std::function<void()> inFixup)
{
    ee_physics_after_load(true, new std::function<void()>(inFixup));
}

// TEST ONLY: the UI fixture's view of each executed input (EETestFixtureOrders.cpp: the orders' verdicts), called
// before (0) and after (1) the message executes, under the world's write lock; NULL unless the fixture runs
// (EEGlobals.cpp's)
extern void (*gEEMessageExecutedTestHook)(NEMessage* inMessage, int inPhase);

// New (port): the game log's human orders and selections (TEST ONLY; ee_sim units order_log.rs): its host, a class's
// (inOp 0) or a technology's (1) name, or the line written (2)
extern "C" size_t ee_units_order_log_host(uint8_t inOp, int64_t inKey, uint8_t* ioText, size_t inCapacity)
{
    if (inOp == 2) {
        ee_game_log_line((const char*)ioText);
        return 0;
    }
    return ee_ai_name_copy(inOp, inKey, ioText, inCapacity);   // ee_ai names_db.rs
}

// The just-in-time manufacturing chat line (Tick's resource timer)
// A won campaign scenario recorded in the campaign progress (EndGame)
// The Shift key (0xe1) is up (CheckShiftMode)

#define P64(x) ((int64_t)(intptr_t)(x))
#define PH ((EEPhysics*)p)
#define MSG ((NEMessage*)p)
#define REC ((NEMRecord*)p)
#define PL ((EEPlayer*)p)
#define SERVER (static_cast<NESynchronousServer*>(gCommunications))

// The physics' calls (ee_game physics.rs EePhysCpp): p the physics or the object named, a the integers, f the floats
extern "C" int64_t ee_physcpp(EePhysCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EePhysCpp O;
    switch (inOp) {
    // the physics
    case O::Rec: return P64(static_cast<EeUnitsPhysicsSaved*>(PH));
    case O::CreateSaveLock: return TSScheduler::CreateCriticalSection(PH->mSaveGameLock) == keseOK;
    case O::StartMainLoop: PH->mStartThreadMainLoop->Set();
        break;
    case O::InputMessages: return PH->mInputMessagesProcessed;
    case O::SetInputMessages: PH->mInputMessagesProcessed = (long)a[0];
        break;
    case O::SetLastChecksum: PH->mLastOutOfSynchChecksum = (unsigned long)a[0];
        break;
    case O::ThreadPost: return PH->mThread != NULL ? PH->mThread->Post((unsigned long)a[0], NULL, NULL, true) : 0;
    case O::PlayerUpdate: PL->UpdatePlayer();
        break;
    case O::FixupRun: (*(std::function<void()>*)p)();
        break;
    case O::FixupDelete: delete (std::function<void()>*)p;
        break;
    case O::ServerLockEnter: PH->mServerMessageQueueLock->Enter();
        break;
    case O::ServerLockLeave: PH->mServerMessageQueueLock->Leave();
        break;
    case O::SaveLockEnter: PH->mSaveGameLock->Enter();
        break;
    case O::SaveLockLeave: PH->mSaveGameLock->Leave();
        break;
    case O::LoadSaveCount: return (int64_t)PH->mLoadSaveRequests.size();
    case O::LoadSaveAt: return P64(PH->mLoadSaveRequests[(size_t)a[0]]);
    case O::LoadSaveSetNull: PH->mLoadSaveRequests[(size_t)a[0]] = NULL;
        break;
    case O::LoadSaveClear: PH->mLoadSaveRequests.clear();
        break;
    case O::LoadSavePush: PH->mLoadSaveRequests.push_back((NEMessage*)a[0]);
        break;
    case O::SwapCount: return (int64_t)PH->mUnitSwaps.size();
    case O::SwapOld: return P64(PH->mUnitSwaps[(size_t)a[0]].mOld);
    case O::SwapNew: return P64(PH->mUnitSwaps[(size_t)a[0]].mNew);
    case O::SwapPush: PH->mUnitSwaps.push_back(EEPUnitSwap{(EEComplexUnit*)a[0], (EEComplexUnit*)a[1]});
        break;
    case O::SwapClear: PH->mUnitSwaps.clear();
        break;
    // the captures (TEST ONLY)
    case O::TestHookCall: gEEMessageExecutedTestHook(MSG, (int)a[0]);
        break;
    // the communications
    case O::ProcessLocalInput: gCommunications->ProcessLocalUserInput(MSG, (unsigned char)a[0]);
        break;
    case O::LogChecksumResponse: SERVER->LogChecksumResponse(REC);
        break;
    case O::LogResponse: SERVER->LogResponse(MSG);
        break;
    case O::PauseGame: SERVER->PauseGame();
        break;
    // the world
    case O::ScenarioCanShowDialog: return gWorld.mScenarioManager && !gScenarioSimDialogs;
    case O::UnitNext: return P64(((RTSUnit*)p)->mTileNode->mNext);
    case O::CheckUnitList: ee_rts_unit_check_list(static_cast<const RTSDummyUnit*>(&gWorld.mUnits), static_cast<const char*>("EEPhysics::FlushWorld (start)"));   // EE_CHECK_UNIT_LIST (ee/RTSDummyHeader.h)
        break;
    // a player
    case O::PlayerUnitsSwapped: ee_units_player_units_swapped_kind(PL, ((EEPhysics*)a[0])->mUnitSwaps.data(), ((EEPhysics*)a[0])->mUnitSwaps.size(), &((EEPhysics*)a[0])->mUnitSwaps);
        break;
    case O::PlayerAvailablePoints: return static_cast<unsigned long>(PL->mCivilization.GetAvailablePoints());
    case O::PlayerSavedGroupLast: return ee_units_stats_value(PL->mSavedGroups.mStats, (unsigned long)a[0], 1);
    // the other systems
    case O::IsMainGameForm: return gUIManager->GetCurrentForm() != NULL && gUIManager->GetCurrentForm()->GetKind() == EeUiFormKind::MainGame;
    case O::OptionsButtonBlink: (static_cast<UIBlinkingButton*>(gUIManager->GetMainGameForm()->GetControl(kMainGameIngameOptions)))->SetIsBlinking(true);
        break;
    case O::ShiftKey: return gISKeyboard != NULL ? gISKeyboard->GetEntity(kKeyShift, *(ISEntity**)a[0]) : -1;
    case O::EntityValue: return ((ISEntity*)p)->GetValue();
    case O::SetLastAutoSave: gGamePreferences.mSettings.mLastAutoSave = UWideString((const char*)a[0]);
        break;
    default: ESVERIFY_AT(false, 1);
    }
    return 0;
}

#undef PH
#undef MSG
#undef REC
#undef PL
#undef SERVER

// (UpdateUnits, the unit loop's host: ee_game physics.rs update_units)
// (gPhysicsSteppingUnit and gPhysicsAfterTickHook, TEST ONLY, are EEGlobals.cpp's)

// (the unit's last global gCampaignUser 0x531cd0, "default": the campaign progress's user, physics.rs campaign_text)
#undef P64

// ==== EEPhysicsModel.cpp ==========================================================================================
// C:\EEX\Empire Earth\Physics Thread\EEPhysicsModel.cpp (file name inferred: no __FILE__; RTTI EEPhysicsModel; one
// unit per physics-model class, alphabetical link order). Range 0x1543b7..0x156df8 (each unit ends with its own
// inline-COMDAT cluster).
// The singletons' creation/destruction (0x1543b7 / 0x1550ba) open the unit: they `new` every subclass.
//
// New (the physics models' lane, round 1): the models are whole in Rust (ee_units pm.rs, pm_ground.rs, pm_air.rs),
// with every EEPM* class (EEPMLand.cpp .. EEPMSubmergedNaval.cpp, deleted). The world lane, round 2: the projectile's
// and missile's steps, the unit's group-aware rates and the TEST ONLY PMST record are Rust too (pm_flight.rs,
// pm_note.rs). This unit keeps the singletons, the forwarders and the C++ the models call (ee_units_pm_host_*,
// pm_host.rs), one call each: the unit's setters, its goals' virtuals, the map's and the mesh's reads, the effects, the
// carrier's tag points.
extern EEToHitTable gToHitTable;           // 0x5318e8 (Empire Earth.cpp; as EECPAttackSubGroupUnit.cpp declares it)

// The twelve physics model singletons (land to spaceship; EEUnitClass +0x110 points at one); the original's 0x531d58
// array of `new`s. This unit's .data is 0x4c2368..0x4c2380 (after EEPhysics.cpp's RTTI, before the EEPMProjectile type
// descriptor): 0.5f (the trample minimum: ee_units pm_flight.rs), 0.75f, 1.0f, 4000, 2000, 1.
static EEPhysicsModel sPhysicsModels[12] = {EEPhysicsModel(0), EEPhysicsModel(1), EEPhysicsModel(2), EEPhysicsModel(3), EEPhysicsModel(4), EEPhysicsModel(5), EEPhysicsModel(6), EEPhysicsModel(7), EEPhysicsModel(8), EEPhysicsModel(9), EEPhysicsModel(10), EEPhysicsModel(11)};
EEPhysicsModel* gPhysicsModels[12] = {&sPhysicsModels[0], &sPhysicsModels[1], &sPhysicsModels[2], &sPhysicsModels[3], &sPhysicsModels[4], &sPhysicsModels[5], &sPhysicsModels[6], &sPhysicsModels[7], &sPhysicsModels[8], &sPhysicsModels[9], &sPhysicsModels[10], &sPhysicsModels[11]};
long gUnitAIWaitScale = 4000;               // 0x4c2374 (EEUnitAI 0x22eca0's wait scale; provisional name)
extern unsigned long gCollisionPeriod;      // 0x4c237c (the collision period; it and gCollisionDetectionUnit 0x4c2378 are Rust's: gamecpp globals.rs)

// Reads world table entry 79's float (the trample's minimum squared distance) for the models
void EEInitPhysicsModels() { ee_units_pm_set_trample_min(gWorldTable.GetFloatValue(kWorldTrampleMinDistanceSquared)); }

// (the singletons are static)
void EEFreePhysicsModels() {}

// The unit's rates (its active group's when the group moves together): ee_units pm_flight.rs rate

// NEAR: register choice only (ecx vs eax for the class pointer)
// Returns whether the unit swims: it has a swim animation, stands on deep water and cruises above the ground
bool EEComplexUnit::IsSwimming()
{
    return this->HasSwimAnimation() && this->mTile && this->mTile->mTerrainType == kTerrainDeepWater
        && this->mUnitClass->GetCruiseAltitude()
            > ::gWorld.mMap->mTerrainMesh.GetMeshZ(this->mPhysicalModel.GetLocation().GetX(), this->mPhysicalModel.GetLocation().GetY());
}

// Returns whether the unit can move on terrain kind 1 and its model has more than one frame of animation 2
bool EEComplexUnit::HasSwimAnimation()
{
    return ee_units_cls_can_move_on_terrain(this->mUnitClass, this != NULL ? this->mStats : NULL, (int32_t)1) != 0 && this->GetModel()->mFrameCounts[2] > 1;
}

// ---- the C++ the Rust models call (ee_units pm_host.rs; each the original statement it replaces)

static EEComplexUnit* PMUnit(uint64_t inObject)
{
    return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(inObject));
}

static uint64_t PMObject(const void* inPointer)
{
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(inPointer));
}

// a matrix from Rust as a transformation
static GETransformation PMMatrix(const float* inMatrix) { return GETransformation(reinterpret_cast<const float(*)[4]>(inMatrix)); }

// the collision period, the world's collision detection flags (the tick's: pm_host.rs tick)
extern "C" uint32_t ee_units_pm_host_collision(uint8_t inFlags)
{
    return inFlags ? (uint32_t)gWorld.mCollisionDetectionFlags : (uint32_t)gCollisionPeriod;
}

extern "C" void ee_units_pm_host_set_transformation(uint64_t inObject, const float* inMatrix)
{
    PMUnit(inObject)->SetTransformation(PMMatrix(inMatrix), true);
}

extern "C" void ee_units_pm_host_refresh_transformation(uint64_t inObject)
{
    PMUnit(inObject)->SetTransformation(PMUnit(inObject)->mPhysicalModel.GetLocation(), true);
}

extern "C" void ee_units_pm_host_set_location(uint64_t inObject, const float* inMatrix)
{
    PMUnit(inObject)->mPhysicalModel.SetLocation(PMMatrix(inMatrix));
}

extern "C" void ee_units_pm_host_set_location_point(uint64_t inObject, float inX, float inY, float inZ)
{
    PMUnit(inObject)->SetLocation(GE3DPoint(inX, inY, inZ), true);
}

extern "C" void ee_units_pm_host_update_tile(uint64_t inObject, float* ioMatrix, long* outTile)
{
    EEUpdateUnitTile(reinterpret_cast<GETransformation*>(ioMatrix), PMUnit(inObject), &outTile[0], &outTile[1]);
}

extern "C" void ee_units_pm_host_set_scale(uint64_t inObject, float inScale)
{
    PMUnit(inObject)->mPhysicalModel.SetScale(inScale);
}

extern "C" int32_t ee_units_pm_host_model_parts(uint64_t inObject)
{
    return (int32_t)PMUnit(inObject)->GetModel()->GetNumParts();
}

extern "C" uint32_t ee_units_pm_host_frame_time(uint64_t inObject, uint32_t inAnimation)
{
    return (uint32_t)PMUnit(inObject)->GetModel()->mFrameTimes[inAnimation];
}

// the goals' reads: pm_host.rs GOAL_* (inGoal the unit's mGoalState, or the cast a case returned)
extern "C" uint64_t ee_units_pm_host_goal(int32_t inWhich, uint64_t inGoal, float* outPoint)
{
    EEUnitGoal* theGoal = reinterpret_cast<EEUnitGoal*>(static_cast<uintptr_t>(inGoal));
    switch (inWhich) {
    case 0: return PMObject(EEAttackUnitCast(theGoal));
    case 1: return PMObject(static_cast<EEUGRust*>(theGoal)->GetAttackTarget());
    case 2: return PMObject(EEHealGoalCast(theGoal));
    case 3: return PMObject(static_cast<EEUGRust*>(theGoal)->GetHealTarget());
    case 4: return PMObject(static_cast<EEUGRust*>(theGoal)->GetGatherResource());
    case 5: return PMObject(static_cast<EEUGRust*>(theGoal)->GetBuildTarget());
    case 6: return PMObject(EECastCalamityGoalCast(theGoal));
    case 7: static_cast<EEUGRust*>(theGoal)->GetCalamityTargetLocation(*reinterpret_cast<GE3DPoint*>(outPoint)); return 0;
    case 8: theGoal->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(outPoint)); return 0;
    case 9: return EEGoalHasLocation(theGoal) ? 1 : 0;
    default: outPoint[0] = ee_units_goal_location_yaw_any(theGoal->Base()); return 0;
    }
}

extern "C" uint8_t ee_units_pm_host_is_swimming(uint64_t inObject)
{
    return PMUnit(inObject)->IsSwimming() ? 1 : 0;
}

// the trample: the shared damage function (ee_combat damage.rs; combat.yaml trample_damage/_threshold) and the hit
extern "C" uint8_t ee_units_pm_host_trample_damage(uint64_t inObject, uint64_t inOther, long* outAmount)
{
    return EECombatComputeDamage(kDamageTrample, PMUnit(inObject), PMUnit(inOther), PMUnit(inObject)->mStats->GetAttack(), PMUnit(inObject)->mUnitClass->mAmmoType,
                                 PMUnit(inObject)->mUnitClass->mWeapon, 0.0f, *outAmount) ? 1 : 0;
}

// the unit's class is a gate class (the contact's gate test: pm_host.rs contact_gate)
extern "C" uint8_t ee_units_pm_host_is_gate_class(uint64_t inObject)
{
    return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(PMUnit(inObject)->mUnitClass) ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_is_edge_tile(int32_t inX, int32_t inY)
{
    return ::gWorld.mMap->IsEdgeTile(inX, inY) ? 1 : 0;
}

extern "C" void ee_units_pm_host_ground_point(float inX, float inY, float inZ, float* outPoint)
{
    ::gWorld.mMap->GetGroundPoint(GE3DPoint(inX, inY, inZ), *reinterpret_cast<GE3DPoint*>(outPoint));
}

extern "C" float ee_units_pm_host_terrain_tilt(const float* inMatrix, uint8_t inRoll)
{
    return inRoll ? ::gWorld.mMap->GetTerrainRoll(PMMatrix(inMatrix)) : ::gWorld.mMap->GetTerrainPitch(PMMatrix(inMatrix));
}

// the terrain mesh's left, right, front and back planes (each its point and normal: six floats)
extern "C" const float* ee_units_pm_host_edge_plane(int32_t inWhich)
{
    switch (inWhich) {
    case 0: return &::gWorld.mMap->mTerrainMesh.GetLeftPlane().GetPoint().mX;
    case 1: return &::gWorld.mMap->mTerrainMesh.GetRightPlane().GetPoint().mX;
    case 2: return &::gWorld.mMap->mTerrainMesh.GetFrontPlane().GetPoint().mX;
    default: return &::gWorld.mMap->mTerrainMesh.GetBackPlane().GetPoint().mX;
    }
}

// the terrain mesh: its tile at the point's floors is valid (1.0f), its height at the point (pm_host.rs mesh_ground)
extern "C" float ee_units_pm_host_mesh(int32_t inWhich, float inX, float inY)
{
    switch (inWhich) {
    case 0: return ::gWorld.GetMap()->mTerrainMesh.GetIsValidTile(UMFloorUnsigned(inX), UMFloorUnsigned(inY)) ? 1.0f : 0.0f;
    default: return ::gWorld.GetMap()->mTerrainMesh.GetMeshZ(inX, inY);
    }
}

// the effects: pm_host.rs EFFECT_* (the class's splash placed at the point, its death effect on the unit, the impact
// decal, the land ripple)
extern "C" void ee_units_pm_host_effect(int32_t inWhich, uint64_t inObject, float* inPoint)
{
    GE3DPoint& thePoint = *reinterpret_cast<GE3DPoint*>(inPoint);
    switch (inWhich) {
    case 0: gWorld.mEffectManager->CreatePlacedEffect(thePoint, PMUnit(inObject)->mUnitClass->mSplashEffect, NULL); break;
    case 1: gWorld.mEffectManager->CreateUnitEffect(PMUnit(inObject), PMUnit(inObject)->mUnitClass->mDeathEffect, NULL, 0, 0, 0); break;
    case 2: EEPlaceImpactDecal(PMUnit(inObject), thePoint); break;
    default: gWorld.GetEffectManager()->CreatePlacedEffect(thePoint, EEGraphicEffect::Get(kGraphicEffectLandRipple), NULL); break;
    }
}

// the carrier's tag points (pm_host.rs CARRIER_*: the animation's list, its count, the location scaled by the stats, a
// point at the frame)
extern "C" uint64_t ee_units_pm_host_carrier(int32_t inWhich, uint64_t inOf, int32_t inIndex, float* ioMatrix, float* outPoint)
{
    switch (inWhich) {
    case 0: return PMObject(PMUnit(inOf)->GetModel()->mTagPoints[PMUnit(inOf)->mAnimation]);
    case 1: return (uint64_t)reinterpret_cast<EETagPointList*>(static_cast<uintptr_t>(inOf))->mPoints.size();
    case 2: EETagPointList::Scale(*reinterpret_cast<GETransformation*>(ioMatrix), PMUnit(inOf)->mStats->GetScale()); return 0;
    default: PMUnit(inOf)->GetModel()->mTagPoints[PMUnit(inOf)->mAnimation]->mPoints[inIndex]->GetPoint(PMUnit(inOf)->mPhysicalModel.GetFrame(), *reinterpret_cast<GETransformation*>(ioMatrix), *reinterpret_cast<GE3DPoint*>(outPoint)); return 0;
    }
}

// a gate's last linked carrier and last linked part (pm_host.rs gate_links)
extern "C" uint64_t ee_units_pm_host_gate_link(int32_t inWhich, uint64_t inObject)
{
    return PMObject(inWhich == 0 ? EEUnitClassOfKind<EE_CLASS_KIND_GATE>(PMUnit(inObject)->GetUnitClass())->GetLastLinkedCarrier(PMUnit(inObject))
                                 : EEUnitClassOfKind<EE_CLASS_KIND_GATE>(PMUnit(inObject)->GetUnitClass())->GetLastLinked(PMUnit(inObject)));
}

// the projectile's and the missile's steps' reads and writes (pm_flight.rs: the steps are Rust)
extern "C" float ee_units_pm_host_launch_speed(uint64_t inObject, uint8_t inLauncher)
{
    return PMUnit(inObject)->mPlayer->mUnitClassUpgrades[(inLauncher ? PMUnit(inObject)->mLauncherClass : PMUnit(inObject)->mUnitClass)->mUnitType]->mLaunchSpeed;
}

extern "C" void ee_units_pm_host_drop_target(uint64_t inObject, float* outPoint)
{
    EECombatFindDropLocation(PMUnit(inObject), NULL, *reinterpret_cast<GE3DPoint*>(outPoint));
}

// TEST ONLY (PMST): the blocking unit's id, 0xfffffffe for none
extern "C" uint32_t ee_units_pm_host_blocking_id(uint64_t inObject)
{
    return PMUnit(inObject)->mBlockingUnit ? (uint32_t)PMUnit(inObject)->mBlockingUnit->mUnitID : 0xfffffffeu;
}

// out of line from ee/EEPhysicsModel.h (its Rust function headers stay out of it)
void EEPhysicsModel::Step(EEComplexUnit* inUnit) { ee_units_pm_step((int32_t)this->mKind, inUnit); }

// ==== EEPPatrolGroup.cpp ==========================================================================================
// (0x16066d..0x16100f: a patrol group is Rust's object, ee_units patrol_group.rs; its holders call ee_units_pg_*)
// Replaces the patrol route with the given tiles: kills points on no listed tile, adds missing ones and orders the
// points as listed, as a closed loop
void EEPGSetPatrolPoints(EEPPatrolGroup* inGroup, const std::vector<U2DPoint<long> >& inPoints, unsigned long inPlayerID)
{
    ee_units_pg_set_points(inGroup, inPoints.empty() ? NULL : &inPoints[0].mX, (uint32_t)inPoints.size(), (uint32_t)inPlayerID);
}
