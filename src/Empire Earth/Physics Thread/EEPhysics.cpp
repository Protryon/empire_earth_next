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

// ==== EEPhysicsModel.cpp, EEPPatrolGroup.cpp (game core round 27: the models' singletons and their host are Rust's:
// ee_sim units pm.rs ee_units_pm_model, pm_host.rs; ee_game gamecpp pm_host.rs)
