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
// C:\EEX\Empire Earth\Physics Thread\EEAirTrafficControl.cpp (name from RTTI EEAirTrafficControl and the Dump strings;
// no __FILE__). 0x14e839..0x151c28: the key chain ("EEAirTrafficControl Data"), the class in address order, then the
// std::vector / std::deque COMDATs its members instantiate. EEPhysics.cpp starts at 0x151c28. Unit flags: the exe's
// module set.
// port (the units' state lane, round 1): the class is Rust's whole (ee_units atc.rs: the bodies over this host;
// atc_save.rs: Load and Save; atc_views.rs: the units' plain reads in place). The host is the units' world calls; the
// Rust state is borrowed anew around each, as a call here may come back into the same control (a plane's Kill takes
// its weight off the used cargo; a rerouted plane's ActionChanged queues it at its new airport).
static int64_t EEATCHost(void* inContext, int32_t inOp, void* inUnit, void* inOther, EeUnitsAtcIo* io)
{
    EEComplexUnit* theUnit = static_cast<EEComplexUnit*>(inUnit);
    EEComplexUnit* theOther = static_cast<EEComplexUnit*>(inOther);
    switch (inOp) {
    case EE_UNITS_ATC_REFERENCE: theUnit->Reference(); return 0;
    case EE_UNITS_ATC_DEREFERENCE: theUnit->Dereference(); return 0;
    case EE_UNITS_ATC_SET_CLEARANCE: theUnit->mIsClearanceGranted = io->a != 0; return 0;
    case EE_UNITS_ATC_FIND_PASSENGER: return ee_units_cu_body(EE_UNITS_CU_DO_FIND_PASSENGER, theUnit, (unsigned long)io->a, 0, 0);
    case EE_UNITS_ATC_CLEAR_EXITING: theUnit->SetExitingUnitID(-1); return 0;
    case EE_UNITS_ATC_KILL: ee_units_unit_call(EE_UNITS_VC_KILL, theUnit, 1, 0, 0, 0); return 0;
    case EE_UNITS_ATC_SET_HOME_BASE: ee_units_cu_body(EE_UNITS_CU_DO_SET_HOME_BASE, theUnit, (int64_t)(uintptr_t)theOther, 0, 0); return 0;
    case EE_UNITS_ATC_REQUEST_LANDING: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, theUnit, (long)(kActionRequestLanding), 0, 0); return 0;
    case EE_UNITS_ATC_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, theUnit->GetUnitClass(), theUnit, 0, 0, 0, 0.0f); return 0;
    case EE_UNITS_ATC_RESOLVE: return (int64_t)(intptr_t)EEUnitCast<EEComplexUnit>(::gWorld.GetUnit((uint32_t)io->a));
    case EE_UNITS_ATC_DUMP_LINE: fputs(static_cast<const char*>(inUnit), static_cast<FILE*>(inContext)); return 0;
    }
    return 0;
}

// Creates a player's air traffic control with no airports and no air cargo capacity
EeUnitsAtc* EEATCNew()
{
    return ee_units_atc_new(&EEATCHost);
}

// Returns the squared distance in tiles between the two units (atc.rs tile_distance_squared)

// The file's primitives for Load and Save (EESavePrimitive) and a unit's id for Save
static int32_t EEATCFile(void* inFile, int32_t inOp, uint32_t inIndex, EeUnitsPlayerSaveIo* io)
{
    return ee_units_save_primitive(&(*static_cast<FSFile*>(inFile)), inOp, io);
}

static unsigned long EEATCUnitID(void* inUnit)
{
    return static_cast<EEComplexUnit*>(inUnit)->GetUnitID();
}

// Reads the airports, their queued planes (as unit ids) and the air cargo totals; returns the first read error
long EEATCLoad(EeUnitsAtc* inATC, FSFile* inFile)
{
    return ee_units_atc_load(inATC, inFile, &EEATCFile);
}

// Writes the airports, their queued planes (unit id and request) and the air cargo totals; returns the first error
long EEATCSave(EeUnitsAtc* inATC, FSFile* inFile)
{
    return ee_units_atc_save(inATC, inFile, &EEATCFile, &EEATCUnitID);
}

// Hands replaced aircraft's cargo weight and queue entries to their replacements
void EEATCReplaceUnits(EeUnitsAtc* inATC, std::vector<EEPUnitSwap>& inSwaps)
{
    ee_units_atc_replace(inATC, reinterpret_cast<const EeAStarUnit*>(inSwaps.data()), inSwaps.size());
}

// The original's BlocksTakeoffs (ICF-folded into 0x4bb118), UpdateLandings 0x550277 and UpdateTakeoffs 0x550487:
// atc.rs update_landings and update_takeoffs. The std::vector / std::deque / sort COMDATs of the original's members
// (0x54ea04, 0x550549..0x551be8) are gone with them.

// ==== EEPhysics.cpp ===============================================================================================
// C:\EEX\Empire Earth\Physics Thread\EEPhysics.cpp (__FILE__ 0x4c1e80). The physics thread: 0x151c28..0x15436d (the
// "EEPhysics Data" key's init chain, the class in definition order, the inline COMDATs of other classes after their
// first users). Unit flags: the exe's module set.
// chain at 0x551c28 (wrapper)
//   object 0x931ce0  ctor __imp_??0UString@@QAE@PBD@Z  dtor __imp_??1UString@@UAE@XZ

extern UString gCampaignUser;              // 0x531cd0 (defined at the end of this unit; provisional name)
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
size_t ee_rtsphyscpp_messages_size(EEPhysics* inPhysics) { return inPhysics->mServerMessages.size(); }
NEMessage* ee_rtsphyscpp_messages_front(EEPhysics* inPhysics) { return inPhysics->mServerMessages.front(); }
void ee_rtsphyscpp_messages_pop_front(EEPhysics* inPhysics) { inPhysics->mServerMessages.pop_front(); }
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
#define CX ((EEComplexUnit*)p)
#define FP(i) ((FILE*)a[i])
#define SERVER (static_cast<NESynchronousServer*>(gCommunications))

extern "C" double ee_physcpp_f(EePhysCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// The physics' calls (ee_game physics.rs EePhysCpp): p the physics or the object named, a the integers, f the floats
extern "C" int64_t ee_physcpp(EePhysCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EePhysCpp O;
    switch (inOp) {
    // the physics
    case O::Rec: return P64(static_cast<EeUnitsPhysicsSaved*>(PH));
    case O::RandomSeed: return PH->mRandom.GetSeed();
    case O::CreateSaveLock: return TSScheduler::CreateCriticalSection(PH->mSaveGameLock) == keseOK;
    case O::StartMainLoop: PH->mStartThreadMainLoop->Set();
        break;
    case O::SetRandomSeed: PH->mRandom.SetSeed((unsigned long)a[0]);
        break;
    case O::InputMessages: return PH->mInputMessagesProcessed;
    case O::SetInputMessages: PH->mInputMessagesProcessed = (long)a[0];
        break;
    case O::SetLastChecksum: PH->mLastOutOfSynchChecksum = (unsigned long)a[0];
        break;
    case O::ThreadPost: return PH->mThread != NULL ? PH->mThread->Post((unsigned long)a[0], NULL, NULL, true) : 0;
    case O::UnitStep: CX->Step();
        break;
    case O::PlayerUpdate: PL->UpdatePlayer();
        break;
    case O::FixupRun: (*(std::function<void()>*)p)();
        break;
    case O::FixupDelete: delete (std::function<void()>*)p;
        break;
    case O::UnitOrderReset: ee_units_order_reset_world();   // New (R5b.4): the stepped units as a fixup ordered them (ee/EEUnitStore.h)
        break;
    case O::ServerLockEnter: PH->mServerMessageQueueLock->Enter();
        break;
    case O::ServerLockLeave: PH->mServerMessageQueueLock->Leave();
        break;
    case O::ServerQueueSize: return (int64_t)PH->mServerMessages.size();
    case O::ServerQueueFront: return P64(PH->mServerMessages.front());
    case O::ServerQueuePopFront: PH->mServerMessages.pop_front();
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
    // a message
    case O::MsgSetOriginatingSlot: MSG->SetOriginatingSlot((unsigned char)a[0]);
        break;
    case O::RecBool: return REC->Get<bool>((unsigned long)a[0]);
    case O::RecU8: return REC->Get<unsigned char>((unsigned long)a[0]);
    case O::RecU32: return REC->Get<uint32_t>((unsigned long)a[0]);
    case O::GameCast: return P64(EEGameMessageCast(MSG));
    case O::RecordBytes: return P64(static_cast<EEMRecord*>((EEMessage*)p)->mRecord);
    case O::NewChecksumResponse: return P64(new NEMRecord(kNetMessageWorldDatabaseChecksumResponse, {(unsigned long)a[0], (unsigned long)a[1]}));
    case O::NewReportStatistics: return P64(new EEMRecord(kMessageReportStatistics, {(unsigned long)a[0], (unsigned long)a[1]}));
    case O::NewExitShiftMode: return P64(new EEMRecord(kMessageExitShiftMode, {(long)a[0]}));
    case O::NewCivTimerExpired: return P64(new EEMRecord(kMessageCivTimerExpired, {(unsigned char)a[0]}));
    // the captures (TEST ONLY)
    case O::CaptureExecuted: ee_gamecpp_msgcap_executed(MSG);
        break;
    case O::UnitStoreCheck: (unsigned long)ee_units_us_check((unsigned long)a[0]);
        break;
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
    case O::ScenarioUpdate: ee_scenario_en_manager(gWorld.mScenarioManager, EE_SCENARIO_MN_UPDATE);
        break;
    case O::ScenarioCanShowDialog: return gWorld.mScenarioManager && !gScenarioSimDialogs;
    case O::ScenarioShowDialog: ee_scenario_en_manager(gWorld.mScenarioManager, EE_SCENARIO_MN_SHOW_DIALOG);
        break;
    case O::ScenarioReplaceUnit: gWorld.mScenarioManager->ReplaceUnit((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::EnvironmentTick: gWorld.mEnvironmentManager->Tick((unsigned long)a[0]);
        break;
    case O::UnitNext: return P64(((RTSUnit*)p)->mTileNode->mNext);
    case O::UnitChecksum: return (long)ee_units_unit_call(EE_UNITS_VC_GET_CHECKSUM, (void*)(uintptr_t)p, (unsigned long)a[0], 0, 0, 0);
    case O::UnitDump: ee_units_unit_call(EE_UNITS_VC_OUT_OF_SYNCH_DUMP, (void*)(uintptr_t)p, (int64_t)(uintptr_t)FP(0), (unsigned long)a[1], 0, 0);
        break;
    case O::ContagionSwapUnit: ee_contagion_manager_swap_unit(gWorld.GetContagionManager()->mRust, (uint64_t)(uintptr_t)((EEUnit*)a[0]), (uint64_t)(uintptr_t)((EEUnit*)a[1]));
        break;
    case O::ContagionDump: ee_contagion_manager_dump(gWorld.GetContagionManager()->mRust, (uint64_t)(uintptr_t)(FP(0)));
        break;
    case O::MapDump: gWorld.mMap->DumpOutOfSynch(FP(0));
        break;
    case O::CampaignNameLength: return gWorld.mGameOptions.mCampaignName.GetLength();
    case O::CanBuyCivilization: return ee_gamecpp_options_can_buy_civilization(&gWorld.mGameOptions);
    case O::CheckUnitList: ee_rts_unit_check_list(static_cast<const RTSDummyUnit*>(&gWorld.mUnits), static_cast<const char*>("EEPhysics::FlushWorld (start)"));   // EE_CHECK_UNIT_LIST (ee/RTSDummyHeader.h)
        break;
    // a player
    case O::PlayerAddPendingUnits: PL->AddPendingUnits(0, 1);
        break;
    case O::PlayerUnitsSwapped: ee_units_player_units_swapped_kind(PL, ((EEPhysics*)a[0])->mUnitSwaps.data(), ((EEPhysics*)a[0])->mUnitSwaps.size(), &((EEPhysics*)a[0])->mUnitSwaps);
        break;
    case O::PlayerAvailablePoints: return static_cast<unsigned long>(PL->mCivilization.GetAvailablePoints());
    case O::PlayerSavedGroupLast: return ee_units_stats_value(PL->mSavedGroups.mStats, (unsigned long)a[0], 1);
    case O::PlayerRunningGroups: return ee_units_player_groups_len(PL->mGroupLists, EE_UNITS_PLAYER_GROUPS_RUNNING);
    case O::PlayerRunningGroup: return P64(static_cast<EEGroup*>(ee_units_player_groups_at(PL->mGroupLists, EE_UNITS_PLAYER_GROUPS_RUNNING, (unsigned long)a[0])));
    case O::PlayerAirTraffic: return P64(PL->mAirTraffic[a[0]]);
    // a unit
    case O::UnitReference: CX->Reference();
        break;
    case O::UnitDereference: CX->Dereference();
        break;
    // the other systems
    case O::PathManagerUpdate: gPathManager.Update();
        break;
    case O::PathManagerDump: gPathManager.DumpOutOfSynch(FP(0));
        break;
    case O::AreaEffectsTick: ee_screens_aem_tick((uintptr_t)&gAEManager, f[0]);
        break;
    case O::EffectManagerUpdate: ee_gfx_manager_update(gWorld.mEffectManager->mRust);
        break;
    case O::EffectReplaceUnit: gWorld.mEffectManager->ReplaceUnit((EEUnit*)a[0], (EEUnit*)a[1]);
        break;
    case O::CalamityUpdate: ee_gamecpp_calamity_update_all(EECalamityManager::GetInstance(), f[0]);
        break;
    case O::CalamityDump: ee_gamecpp_calamity_dump_all(EECalamityManager::GetInstance(), FP(0));
        break;
    case O::CalamityChecksum: return ee_gamecpp_calamity_checksum_all(EECalamityManager::GetInstance());
    case O::AiUpdate: gArtificialIntelligence->Update();
        break;
    case O::HasJitPower: return gCivPowersManager.HasPower(gWorld.GetCurrentPlayer(), kCivPowerJustInTimeManufacturing);
    case O::IsMainGameForm: return gUIManager->GetCurrentForm() != NULL && gUIManager->GetCurrentForm()->GetKind() == EeUiFormKind::MainGame;
    case O::OptionsButtonBlink: (static_cast<UIBlinkingButton*>(gUIManager->GetMainGameForm()->GetControl(kMainGameIngameOptions)))->SetIsBlinking(true);
        break;
    case O::ShiftKey: return gISKeyboard != NULL ? gISKeyboard->GetEntity(kKeyShift, *(ISEntity**)a[0]) : -1;
    case O::EntityValue: return ((ISEntity*)p)->GetValue();
    case O::SetLastAutoSave: gGamePreferences.mSettings.mLastAutoSave = UWideString((const char*)a[0]);
        break;
    case O::SavedGameExtension: snprintf((char*)a[0], (size_t)a[1], "%s", (const char*)gSavedGameExtension);
        break;
    case O::CivBuilderBlink: ee_screens_cb_set_blinking(a[0] != 0);
        break;
    case O::FileOpen: return P64(PlatFOpen((const char*)a[0], "w"));
    case O::FileClose: fclose((FILE*)p);
        break;
    case O::ContinentChecksum: return gContinentManagerChecksum;
    case O::CampaignText: return snprintf((char*)a[1], (size_t)a[2], "%s", a[0] == 0 ? (const char*)gCampaignUser : a[0] == 1 ? (const char*)gWorld.mGameOptions.mCampaignName : (const char*)gWorld.mGameOptions.mScenarioName);
    case O::Srand: srand((unsigned int)a[0]);
        break;
    case O::Rand: return rand();
    case O::Verify: ESVERIFY_AT(a[0] != 0, (long)a[1]);
        break;
    default: return (int64_t)ee_physcpp_f(inOp, p, a, f);
    }
    return 0;
}

extern "C" double ee_physcpp_f(EePhysCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EePhysCpp O;
    switch (inOp) {
    case O::Random: return PH->mRandom.Generate();
    case O::TimeOfDay: return gWorld.GetTimeOfDay();
    default: ESVERIFY_AT(false, 1);
    }
    return 0.0;
}

#undef PH
#undef MSG
#undef REC
#undef PL
#undef CX
#undef FP
#undef SERVER

// (UpdateUnits, the unit loop's host: ee_game physics.rs update_units)
// (gPhysicsSteppingUnit and gPhysicsAfterTickHook, TEST ONLY, are EEGlobals.cpp's)

// the unit's last global (0x531cd0, "default" 0x4b5210): its init chain follows the template COMDATs
// (EndGame: the campaign progress's user; not EEUIECampaignSelectScreenEvents.cpp's gCampaignDefaultUser 0x562ee0)
UString gCampaignUser("default");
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

extern "C" float ee_units_pm_host_random()
{
    return gPhysics->GetRandom();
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

extern "C" void ee_units_pm_host_set_location_xy(uint64_t inObject, float inX, float inY)
{
    ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_LOCATION_XY, PMUnit(inObject), NULL, true, 0, inX, inY, 0.0f);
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

extern "C" uint64_t ee_units_pm_host_tile_of(uint64_t inObject)
{
    return PMObject(PMUnit(inObject)->mTile);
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
    case 7: ee_units_goal_point(EE_UNITS_GOAL_CALAMITY_TARGET_LOCATION, theGoal->Base(), 0, reinterpret_cast<float(*)[3]>(outPoint), false); return 0;
    case 8: theGoal->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(outPoint)); return 0;
    case 9: return EEGoalHasLocation(theGoal) ? 1 : 0;
    default: outPoint[0] = ee_units_goal_location_yaw_any(theGoal->Base()); return 0;
    }
}

extern "C" void ee_units_pm_host_path_start(uint64_t inObject, float* outPoint, float* outLength)
{
    (long)ee_units_waypoints_start(PMUnit(inObject)->mWaypoints.mList, &(*reinterpret_cast<GE3DPoint*>(outPoint)).mX, &(*outLength));
}

// the class flies over (a class method)
extern "C" uint8_t ee_units_pm_host_flies_over(uint64_t inUnit)
{
    return ee_units_uck_dispatch(EE_UNITS_BODY_FLIES_OVER, (reinterpret_cast<EEUnit*>(static_cast<uintptr_t>(inUnit))->mUnitClass), NULL, 0, 0, 0, NULL) != 0 == true ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_has_arrived(uint64_t inObject, float inDistance)
{
    return ee_units_ucn_has_arrived(EEUnitClass::H((PMUnit(inObject)->mUnitClass)), EEUnitClass::H((PMUnit(inObject))), inDistance) ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_is_swimming(uint64_t inObject)
{
    return PMUnit(inObject)->IsSwimming() ? 1 : 0;
}

extern "C" void ee_units_pm_host_place_on_ground(uint64_t inObject, float inX, float inY, float inZ)
{
    ee_units_cu_more(EE_UNITS_CUM_DO_PLACE_ON_GROUND, PMUnit(inObject), 0, 0, 0, inX, inY, inZ, NULL, NULL);
}

extern "C" float ee_units_pm_host_height_at(uint64_t inObject, float inX, float inY, float inZ)
{
    return ee_units_ucn_height_at(EEUnitClass::H((PMUnit(inObject)->GetUnitClass())), EEUnitClass::H((PMUnit(inObject))), inX, inY, inZ);
}

extern "C" void ee_units_pm_host_set_animation(uint64_t inObject, int32_t inA, int32_t inB, uint8_t inPaused)
{
    ee_units_cu_body(EE_UNITS_CU_DO_SET_ANIMATION, PMUnit(inObject), (long)(inA), (long)(inB), inPaused != 0);
}

extern "C" void ee_units_pm_host_set_blocking_unit(uint64_t inObject, uint64_t inBlocker)
{
    // an EEUnit or EEComplexUnit: RTSUnit is the first base of both
    ee_units_cu_body(EE_UNITS_CU_DO_SET_BLOCKING_UNIT, PMUnit(inObject), (int64_t)(uintptr_t)(reinterpret_cast<RTSUnit*>(static_cast<uintptr_t>(inBlocker))), 0, 0);
}

extern "C" void ee_units_pm_host_clear_goal_queue(uint64_t inObject)
{
    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, PMUnit(inObject), 0, 0, 0);
}

extern "C" void ee_units_pm_host_start_action(uint64_t inObject, int32_t inAction)
{
    ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, PMUnit(inObject), (long)(inAction), 0, 0);
}

extern "C" void ee_units_pm_host_action_changed(uint64_t inObject)
{
    ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, PMUnit(inObject)->mUnitClass, PMUnit(inObject), 0, 0, 0, 0.0f);
}

extern "C" uint8_t ee_units_pm_host_can_stand_on(uint64_t inObject, int32_t inX, int32_t inY)
{
    return ee_units_uu_can_stand_on(inX, inY, (uint64_t)(uintptr_t)(PMUnit(inObject))) ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_friendly(uint64_t inObject, uint64_t inOther)
{
    return PMUnit(inOther)->mPlayer == PMUnit(inObject)->mPlayer
        || PMUnit(inObject)->mPlayer->mEnemies[PMUnit(inOther)->mPlayer->mPlayerID] == 0 ? 1 : 0;
}

// the trample: the shared damage function (ee_combat damage.rs; combat.yaml trample_damage/_threshold) and the hit
extern "C" uint8_t ee_units_pm_host_trample_damage(uint64_t inObject, uint64_t inOther, long* outAmount)
{
    return EECombatComputeDamage(kDamageTrample, PMUnit(inObject), PMUnit(inOther), PMUnit(inObject)->mStats->GetAttack(), PMUnit(inObject)->mUnitClass->mAmmoType,
                                 PMUnit(inObject)->mUnitClass->mWeapon, 0.0f, *outAmount) ? 1 : 0;
}

extern "C" void ee_units_pm_host_take_hit(uint64_t inObject, uint64_t inAttacker, long inAmount)
{
    ee_units_eu_take_hit(PMUnit(inObject), PMUnit(inAttacker), inAmount, (uint32_t)PMUnit(inAttacker)->mPlayer->mPlayerID, 1);
}

// the unit's class is a gate class (the contact's gate test: pm_host.rs contact_gate)
extern "C" uint8_t ee_units_pm_host_is_gate_class(uint64_t inObject)
{
    return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(PMUnit(inObject)->mUnitClass) ? 1 : 0;
}

extern "C" uint64_t ee_units_pm_host_tile(int32_t inX, int32_t inY)
{
    return PMObject(::gWorld.mMap->GetTile(inX, inY));
}

extern "C" uint8_t ee_units_pm_host_is_edge_tile(int32_t inX, int32_t inY)
{
    return ::gWorld.mMap->IsEdgeTile(inX, inY) ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_can_move_on_terrain(uint64_t inObject, int32_t inTerrain)
{
    return ee_units_cls_can_move_on_terrain((PMUnit(inObject)->mUnitClass), (PMUnit(inObject)) != NULL ? (PMUnit(inObject))->mStats : NULL, (int32_t)inTerrain) != 0 ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_passable_by(uint64_t inUnit, uint64_t inObject)
{
    return ee_units_unit_call(EE_UNITS_VC_IS_PASSABLE_BY, (void*)(uintptr_t)inUnit, (int64_t)(uintptr_t)PMUnit(inObject), 0, 0, 0) != 0 ? 1 : 0;
}

extern "C" uint8_t ee_units_pm_host_unbuilt_land_building(uint64_t inUnit)
{
    return reinterpret_cast<EEUnit*>(static_cast<uintptr_t>(inUnit))->mUnitClass->IsLandBuilding()
        && !reinterpret_cast<EEUnit*>(static_cast<uintptr_t>(inUnit))->mComplexUnit->mIsBuilt ? 1 : 0;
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

// OrientOnCarrier's last call: the class's RouteDockWaypoint(unit)
extern "C" void ee_units_pm_host_route_dock_waypoint(uint64_t inObject)
{
    ee_units_ucn_route_dock_waypoint(EEUnitClass::H((PMUnit(inObject)->mUnitClass)), EEUnitClass::H((PMUnit(inObject))));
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

extern "C" void ee_units_pm_host_set_velocity(uint64_t inObject, float inVelocity)
{
    ee_units_cu_set_velocity(PMUnit(inObject), PMUnit(inObject), inVelocity);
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
// C:\EEX\Empire Earth\Physics Thread\EEPPatrolGroup.cpp (name from RTTI EEPPatrolGroup; no __FILE__). 0x16066d..0x16100f:
// the patrol points a group of units walks. EEPMLand.cpp's last function ended at 0x16066d, RTSPhysics.cpp starts at
// 0x16100f. Unit flags: the exe's module set.
//
// port (the units' state lane, round 1): a patrol group is Rust's object (ee_units patrol_group.rs: its state and
// every member's body; the class and its forwarders are gone, the holders call ee_units_pg_*). Here: the C++ the
// bodies call (ee_units_pg_host_*), each the original statement it replaced, and SetPatrolPoints' vector adapter.
static uint64_t PGObject(const void* inPointer)
{
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(inPointer));
}

static EEComplexUnit* PGUnit(uint64_t inObject)
{
    return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(inObject));
}

static FSFile* PGFile(uint64_t inFile)
{
    return reinterpret_cast<FSFile*>(static_cast<uintptr_t>(inFile));
}

static EEPPatrolGroup* PGGroup(uint64_t inObject)
{
    return reinterpret_cast<EEPPatrolGroup*>(static_cast<uintptr_t>(inObject));
}

// Replaces the patrol route with the given tiles: kills points on no listed tile, adds missing ones and orders the
// points as listed, as a closed loop
void EEPGSetPatrolPoints(EEPPatrolGroup* inGroup, const std::vector<U2DPoint<long> >& inPoints, unsigned long inPlayerID)
{
    ee_units_pg_set_points(inGroup, inPoints.empty() ? NULL : &inPoints[0].mX, (uint32_t)inPoints.size(), (uint32_t)inPlayerID);
}

// ---- the C++ the Rust bodies call (ee_units patrol_group.rs; each the original statement it replaced)

extern "C" float ee_units_pg_host_distance(uint64_t inUnit, int32_t inX, int32_t inY)
{
    return ee_units_cu_distance_squared_to_tile(&PGUnit(inUnit)->mPhysicalModel.GetLocation().mMatrix, inX, inY);
}

// the map's tile at ((long)x, (long)y) HasUnit(probe) (AddPoint's first point)
extern "C" uint8_t ee_units_pg_host_tile_has(float inX, float inY, uint64_t inProbe)
{
    return ::gWorld.mMap->GetTile((long)inX, (long)inY)->HasUnit(PGUnit(inProbe)) ? 1 : 0;
}

// a path point of the player's at (x, y) (patrol_group.rs create_point gives it the group)
extern "C" uint64_t ee_units_pg_host_create_point(float inX, float inY, uint32_t inPlayerID)
{
    return PGObject((EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT, (gUnitClassTable[kUnitTypePathPoint]), NULL, EEUnitClass::H(NULL), (int64_t)(uint32_t)((long)inX) | (int64_t)((uint64_t)(uint32_t)((long)inY) << 32), (int64_t)((long)inPlayerID) * 2 + 0, NULL));
}

// the unit-side calls: patrol_group.rs EE_UNITS_PG_*
extern "C" uint64_t ee_units_pg_host_unit(int32_t inWhich, uint64_t inUnit, uint64_t inOther)
{
    EEComplexUnit* theUnit = PGUnit(inUnit);
    switch (inWhich) {
    case EE_UNITS_PG_SET_GROUP:
        ee_units_cu_body(EE_UNITS_CU_DO_SET_PATROL_GROUP, theUnit, (int64_t)(uintptr_t)(PGGroup(inOther)), 0, 0);
        return 0;
    case EE_UNITS_PG_GROUP_OF:
        return PGObject(theUnit->GetPatrolGroup());
    case EE_UNITS_PG_KILL:
        ee_units_unit_call(EE_UNITS_VC_KILL, theUnit, 1, 0, 0, 0);
        return 0;
    case EE_UNITS_PG_KILL_UNIT:
        ee_rts_player_kill_unit(theUnit->GetPlayer(), static_cast<RTSUnit*>(theUnit), false);
        return 0;
    case EE_UNITS_PG_REMOVE_GROUP:
        ee_units_player_rest(theUnit->GetPlayer(), EE_UNITS_PLAYER_REST_REMOVE_PATROL, (uint64_t)(uintptr_t)(PGGroup(inOther)), 0, 0);
        return 0;
    case EE_UNITS_PG_FIND_UNIT:
        return PGObject(EEUnitCast<EEComplexUnit>(::gWorld.GetUnit((long)(int32_t)(uint32_t)inOther)));
    case EE_UNITS_PG_SELECT:
    case EE_UNITS_PG_SELECT_FLAG:
        return ee_units_selection(reinterpret_cast<EEPlayer*>(static_cast<uintptr_t>(inOther)), 1, static_cast<EEUnit*>(theUnit), 0, NULL, 0, inWhich == EE_UNITS_PG_SELECT_FLAG, false) ? 1 : 0;
    default:
        return 0;
    }
}

extern "C" uint8_t ee_units_pg_host_live_state(uint32_t inMajorVersion, uint32_t inMinorVersion)
{
    return EESaveHasLiveState(inMajorVersion, inMinorVersion) ? 1 : 0;
}

// the saved game's typed calls (unsigned long, bool)
extern "C" int32_t ee_units_pg_host_write(uint64_t inFile, int32_t inWhich, uint32_t inValue)
{
    return inWhich == EE_UNITS_PG_WRITE_U32 ? (int32_t)PGFile(inFile)->Write((unsigned long)inValue) : (int32_t)PGFile(inFile)->Write(inValue != 0);
}

extern "C" int32_t ee_units_pg_host_read_u32(uint64_t inFile, unsigned long* ioValue)
{
    return (int32_t)PGFile(inFile)->Read(*ioValue);
}

extern "C" int32_t ee_units_pg_host_read_bool(uint64_t inFile, bool* ioValue)
{
    return (int32_t)PGFile(inFile)->Read(*ioValue);
}
