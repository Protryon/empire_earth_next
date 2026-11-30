// The Persistent folder's original units (EEOpenSaveGameFile.cpp stays a leaf) as one unit (game core lane, round 19):
// each original unit a section under its own comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include "rust/sim/units.h"
#include <stdio.h>
#include <utility>
#include <vector>
#include <string.h>
#include <deque>
#include <map>
#include <algorithm>
#include <memory>
#include <time.h>
#include <functional>

#include "lle/LowLevelEngine.h"
#include "lle/FSRestorable.h"
#include "lle/FSPersistent.h"
#include "lle/USingleton.h"
#include "ee/EECalamityManager.h"
#include "ee/EEPCalamityHelper.h"
#include "ee/EEPChecksum.h"
#include "lle/GETerrainMesh.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "ee/EEMap.h"
#include "ee/EEGameState.h"
#include "ee/EEScenarioManager.h"
#include "lle/FSArchive.h"
#include "ee/EEGameStateLoader.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEWorld.h"
#include "ee/EEPWorldHelper.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUnit.h"
#include "ee/EESaveGameFiles.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEAIForest.h"
#include "ee/EEAEManager.h"
#include "ee/EEPlayer.h"
#include "ee/EEUGRust.h"
#include "ee/EEPMultiplayerHelper.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEPPlayerHelper.h"
#include "ee/EmpireEarth.h"
#include "ee/EESaveLoad.h"
#include "lle/UResourceFile.h"
#include "lle/SESoundManager.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEUserInterface.h"
#include "ee/EEGameSound.h"
#include "lle/FSChunk.h"
#include "lle/FSPath.h"
#include "ee/EEPersistentTemplates.h"
#include "ee/EECalamity.h"
#include "ee/EEContagionManager.h"
#include "rust/game/gamecpp.h"

// ==== EEPCalamityHelper.cpp =======================================================================================
// C:\EEX\Empire Earth\Persistent\EEPCalamityHelper.cpp (__FILE__ 0x4c14d4, Save's ESVERIFYs). The saved calamities
// and contagion manager: 0x1497f4..0x149c3c. Unit flags: the exe module set. Data: the vtable
// 0x44220c.
#include "rust/game/cp_engine.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/units.h"
// Deletes the calamity list
void EEPCalamityHelper::ClearCalamities()
{
    delete std::exchange(this->mCalamities, nullptr);
}

// Deletes the contagion manager
void EEPCalamityHelper::ClearContagionManager()
{
    delete std::exchange(this->mContagionManager, nullptr);
}

// Copies another chunk's calamity list and contagion manager into fresh copies of its own
EEPCalamityHelper& EEPCalamityHelper::operator=(const EEPCalamityHelper& inOther)
{
    return *(EEPCalamityHelper*)ee_gamecpp_pch_assign(this, &inOther);   // (gamecpp persist_more.rs)
}

// Load, RepairPointers and Save are ee_game gamecpp persist_parts.rs (game core lane, round 9); their C++ calls and
// members are EEPCalamityOp's cases below.

// ------------------------------------------------------------------------- the calamities' C++ (gamecpp persist_parts.rs)

// the calamity manager's active calamities (GetCalamities' out value)
std::vector<EECalamity*>* EEActiveCalamities()
{
    std::vector<EECalamity*>* theList;
    USingleton<EECalamityManager>::GetInstance()->GetCalamities(theList);
    return theList;
}

#define P64(x) ((int64_t)(intptr_t)(x))
#define PCH ((EEPCalamityHelper*)p)
#define CL ((EECalamity*)p)
#define CALAMITIES (*(std::vector<EECalamity*>*)p)
#define CAFILE (*(FSFile*)a[2])

// ------------------------------------------------------------------------- round 10, lane B: the chunk's own C++
#undef P64
#undef PCH
#undef CL
#undef CALAMITIES
#undef CAFILE

// ==== EEPChecksum.cpp =============================================================================================
// C:\EEX\Empire Earth\Persistent\EEPChecksum.cpp (file name inferred: no __FILE__; the class family and its keys
// "EEPChecksum-..."). A saved ESChecksum: 0x149c3c..0x14a009 (where the unit ends is not checked yet).
// Unit flags: the exe's module set. Data: the vtables 0x442254/0x442234; the keys' guard byte 0x531a28.
// (GetChecksum, the FSPersistent slot nothing called, went in player/tech round 9.) Load and Save are ee_game
// gamecpp persist_parts.rs (game core lane, round 9); their C++ calls and members are
// EEPChecksumOp's cases below.

// ------------------------------------------------------------------------- the checksum's C++ (gamecpp persist_parts.rs)

#define P64(x) ((int64_t)(intptr_t)(x))
#undef P64

// ==== EEGameStateLoader.cpp =======================================================================================
// C:\EEX\Empire Earth\Persistent\EEGameStateLoader.cpp (file name inferred: no __FILE__, no RTTI).
// 0x14a009..0x14ac35: the saved-game loader (EEGameStateLoader, ee/EEGameStateLoader.h; EEGameState::Create and
// EESaveLoad 0x14d4fd use it), EELoadPersistent, the scenario flag GetIsLoadingScenario, EEGameState's map/effect/scenario
// setters and the COMDATs first used here. EEPCalamityHelper.cpp / EEPChecksum.cpp come before it,
// EEPMultiplayerHelper.cpp after. Unit flags: the exe module set.
void EEReportLoadFailure(const UString& inMessage, bool inArg, ESChecksum* inChecksum);  // 0x148362 (EEWorld.cpp's prototype)

// 0x531a40: set while Load reads a scenario (GetIsLoadingScenario's byte; provisional name)
bool sLoadingScenario;

// Creates a loader that restores a saved game into the given game state
EEGameStateLoader::EEGameStateLoader(EEGameState* inState)
{
    this->mState = inState;
}


// Returns whether a scenario file is being loaded right now
bool GetIsLoadingScenario()
{
    return sLoadingScenario;
}

// The loader's bodies are ee_game gamecpp persist_save.rs (game core lane, round 9): Load, LoadGame, the chunks'
// restore in tag order, the players' move into the game state, one chunk read out of a file and the map's default
// centre; the methods forward, and their C++ calls and members are EECore9OpC's cases (the scenario flag's here).

// Loads a saved game or scenario file into memory and restores the game state from it; returns whether it worked
bool EEGameStateLoader::Load(FSFile& inFile)
{
    return ee_gamecpp_loader_load(this->mState, &inFile);
}

// Reads one chunk (by tag) out of a saved game file without loading the rest; returns the read error
long EELoadPersistent(const UString& inFile, long inTagID, EEPersistent*& outPersistent)
{
    return ee_gamecpp_ps_load_persistent(&inFile, inTagID, reinterpret_cast<void**>(&outPersistent));
}

// Replaces the game state's effect manager, deleting the old one
void EEGameState::SetEffectManager(EEEffectManager* inManager)
{
    delete std::exchange(this->mEffectManager, inManager);
}

// Replaces the game state's map, deleting the old one
void EEGameState::SetMap(EEMap* inMap)
{
    delete std::exchange(this->mMap, inMap);
}

// Replaces the game state's scenario manager, deleting the old one
void EEGameState::SetScenarioManager(EEScenarioManager* inManager)
{
    delete std::exchange(this->mScenarioManager, inManager);
}

// ------------------------------------------------------------------------- the loader's C++ (gamecpp persist_save.rs)

// ------------------------------------------------------------------------- round 11, lane C: the loader's C++

// ==== EEPSaveGameHeader.cpp =======================================================================================
// C:\EEX\Empire Earth\Persistent\EEPSaveGameHeader.cpp (file name inferred: no __FILE__; the class family and its
// keys "EEPSaveGameHeader-..."). The header of a saved game: 0x14b7a5..0x14bd64. Unit flags: the exe's module set.
// Data: the vtable 0x4422a8; the five class static keys share the guard byte 0x531b58 (bits 1..0x10, `$S`).
// Creates a save header with placeholder name and description, version 0.1 and three players
EEPSaveGameHeader::EEPSaveGameHeader()
{
    this->mName = "Load game name";
    this->mDescription = "Load game description";
    this->mMajorVersion = 0;
    this->mL4E4 = 0;
    this->mChecksum = 0;
    this->mMinorVersion = 1;
    this->mNumPlayers = 3;
}

// The header's Load and Save are ee_game gamecpp persist_parts.rs (game core lane, round 9); the methods forward and
// their C++ calls and members are EEPHeaderOp's cases below.

// ------------------------------------------------------------------------- the header's C++ (gamecpp persist_parts.rs)

#define HDR ((EEPSaveGameHeader*)p)
#define AFILE (*(FSFile*)a[0])
#undef HDR
#undef AFILE

// ==== EEPWorldHelper.cpp ==========================================================================================
// C:\EEX\Empire Earth\Persistent\EEPWorldHelper.cpp (file name inferred: no __FILE__; the class family and its keys
// "EEPWorldHelper-..."). The saved state of the world: 0x14bd64..0x14c6b1. Unit flags: the exe's module set.
// Data: the vtable 0x4422bc; the 15 class static keys (guard bytes 0x531c58, 0x531bd0).
// The saved world's bodies are ee_game gamecpp persist_world.rs (game core lane, round 9): the constructors, Load,
// Save, Restore, the teams' load and save, the host of ee_sim's world_save.rs (the running state from save 0.254 on),
// its two parts of this file (the tech nodes not allowed, 0.282; the tiles' terrain types, 0.283) and the loaded
// ghosts' making. Their C++ calls and members are EEPWorldOp's cases below.

// Creates an empty saved-world chunk (no teams, improvements, team lock and cheats allowed)
EEPWorldHelper::EEPWorldHelper()
    : EEPersistent(kPersistentWorld)
{
    ee_gamecpp_pwh_init(this);
}

// Creates the saved-world chunk from the world's teams, time of day, zoom, speed, limits, victory and cheat settings
// and id counters
EEPWorldHelper::EEPWorldHelper(EEWorld& inWorld)
    : EEPersistent(kPersistentWorld)
{
    ee_gamecpp_pwh_from_world(this, &inWorld);
}

// port (save version 0.262): the dead attackers (and from 0.272/0.275 the units the goals hold out of the world). A
// unit's mLastAttacker holds a reference, so the running game keeps an attacker that died since as a unit out of the
// world, and reads it (the triggers, the AI, a predator's strike back); the save wrote its id and the load found no
// unit. The records are world_save.rs's until the first tick; a load makes a unit from one as its holders repair
// their pointers (EEComplexUnit::RepairPointers, the goals'), held by world_save.rs until the first tick.
EEComplexUnit* EEFindLoadedGhost(unsigned long inID)
{
    return EEUnitCast<EEComplexUnit>(static_cast<EEUnit*>(ee_gamecpp_find_loaded_ghost_unit(inID)));
}


// ------------------------------------------------------------------------- the saved world's C++ (gamecpp persist_world.rs)

int64_t EECommandLineOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EECommandLine.cpp

#define P64(x) ((int64_t)(intptr_t)(x))
void EEReportLoadFailure(const UString& inMessage, bool inArg, ESChecksum* inChecksum);  // EEWorld.cpp
extern bool sLoadingScenario;                                     // EEGameStateLoader.cpp
std::vector<EECalamity*>* EEActiveCalamities();                   // EEPCalamityHelper.cpp
void EEAfterLoadRust(void (*inRun)(uintptr_t), uintptr_t inData);  // EESaveLoad.cpp
#define PWH ((EEPWorldHelper*)p)
#define FILE_ (*(FSFile*)p)
#define VERSION (unsigned long)a[0], (unsigned long)a[1]
#define UNIT ((EEUnit*)p)
#define RTS ((RTSUnit*)p)
#define CX ((EEComplexUnit*)p)
#define PL ((EEPlayer*)p)
#define FOREST ((EEAIForest*)p)
#define POINTS (*(std::vector<U2DPoint<long> >*)p)

#define PPH ((EEPPlayerHelper*)p)
#define HDR ((EEPSaveGameHeader*)p)
#define AFILE (*(FSFile*)a[0])
#define PCH ((EEPCalamityHelper*)p)
#define CL ((EECalamity*)p)
#define CALAMITIES (*(std::vector<EECalamity*>*)p)
#define CAFILE (*(FSFile*)a[2])
#define SPEC ((FSFileSpec*)p)
#define CHUNKS (*(std::vector<FSChunk>*)p)
#define CHUNK ((FSChunk*)p)
#define SPECS (*(std::vector<FSFileSpec>*)p)
#define WSTRS (*(std::vector<UWideString>*)p)
#define WSTR (*(UWideString*)p)
#define ST ((EEGameState*)p)
#define MEM ((FSMemoryFile*)p)
#define PERSISTENT ((EEPersistent*)p)
extern EEGameState gGameState;
extern char gEmptyString[];             // 0x4e5b98 (the empty string; EECampaignProgress.cpp's declaration)
// The saved world's C++ calls and members (EESaveLoad.cpp's EECore9OpC default): one statement each
int64_t EEPWorldOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::PwhFields: return P64(&PWH->mTimeOfDay);
    case O::PwhScenario: return P64(PWH->mScenarioManager);
    case O::PwhSetScenario: PWH->mScenarioManager = (EEScenarioManager*)a[0];
        break;
    case O::PwStSetScenario: ((EEGameState*)p)->SetScenarioManager((EEScenarioManager*)a[0]);
        break;
    case O::PwMainFormLoad: return gUIManager->GetMainGameForm()->Load(VERSION, FILE_);
    case O::PwMainFormSave: return gUIManager->GetMainGameForm()->Save(VERSION, FILE_);
    case O::PwAreaEffectsLoad: return ee_screens_aes_load(&FILE_);
    case O::PwAreaEffectsSave: EEAESaveRunningState(FILE_);
        break;
    case O::PwTownsLoad: return EELoadTowns(FILE_, a[0] != 0);
    case O::PwTownsSave: EESaveTowns(FILE_);
        break;
    case O::PwChainFirst: return P64(gWorld.mUnits.mFirst);
    case O::PwChainHead: return P64(reinterpret_cast<RTSUnit*>(&gWorld.mUnits));
    case O::PwTileNodeNext: return P64(RTS->mTileNode->mNext);
    case O::PwNodePrev: return P64(((RTSUnitLink*)p)->mPrev);
    case O::PwComplexOfSavedId: return P64((EEComplexUnit*)EEUnitHandle<EEComplexUnit>::FromSavedID((uint32_t)a[0]));
    case O::PwHandleId: return EEUnitHandleID(CX);
    case O::PwComplexOfId: return P64(EEUnitCast<EEComplexUnit>(static_cast<EEUnit*>(gWorld.GetUnit((unsigned long)a[0]))));
    case O::PwForestCount: return (int64_t)gContinentManager.GetForests().size();
    case O::PwForestAt: return P64(gContinentManager.GetForests()[a[0]]);
    case O::PwForestRenewal: return (int64_t)FOREST->GetNextRenewal();
    case O::PwForestSetRenewal: FOREST->SetNextRenewal((unsigned long)a[0]);
        break;
    case O::PwForestSize: return (int64_t)(unsigned long)FOREST->GetNumTiles();
    case O::PwForestTiles: FOREST->GetTileSet().BuildPointList(*(std::vector<U2DPoint<long> >*)a[0], 1);
        break;
    case O::PwForestAtTile: return P64(gContinentManager.GetForestAt(U2DPoint<long>((long)a[0], (long)a[1])));
    case O::PwPointsDelete: delete &POINTS;
        break;
    case O::PwPointsCount: return (int64_t)POINTS.size();
    case O::PwPointX: return POINTS[a[0]].mX;
    case O::PwPointY: return POINTS[a[0]].mY;
    case O::PwPlayerGetUnit: return P64(PL->GetUnit((unsigned long)a[0]));
    case O::PwPlayerSetBucketFirst: PL->mUnitBuckets[a[0]].first = (size_t)a[1];
        break;
    case O::PwUnitSetPrevious: RTS->mPrevious = (RTSUnit*)a[0];
        break;
    case O::PwUnitSetNext: RTS->mNext = (RTSUnit*)a[0];
        break;
    case O::PwCxGoalQueueCount: return (int64_t)CX->mGoalQueues.size();
    case O::PwGatherGoalCast: return P64(EEGatherGoalCast((EEUnitGoal*)p));
    case O::PwGatherResource: return P64(((EEUGRust*)p)->GetGatherResource());
    case O::PwGatherStorage: return P64(((EEUGRust*)p)->GetGatherStorage());
    case O::PwCxSetPlacement: CX->mPhysicalModel.SetLocation(*(GETransformation*)a[0]);
        break;
    case O::PwComplexCreate: return P64(reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_cu_tiny(EE_UNITS_CU_T_DO_CREATE, NULL, NULL, 0, 0, 0.0f, 0.0f, 0.0f))));
    case O::PwCxInitUnit: CX->EEUnit::Init((EEUnitClass*)a[0], (EEPlayer*)a[1]);
        break;
    case O::PwUnitCreate: return P64(EEUnit::Create());
    case O::PwUnitInit: UNIT->Init((EEUnitClass*)a[0], (long)a[1], (long)a[2], (EEPlayer*)a[3]);
        break;
    case O::PwUnitSetTile: UNIT->mTile = (EEMapTile*)a[0];
        break;
    case O::PwRegisterUnit: ee_rts_unit_registry(static_cast<RTSUnit*>(UNIT), static_cast<RTSUnit*>(UNIT), true);
        break;
    case O::PwTreeNodeIds: ee_gamecpp_tech_node_ids(((EETechTree*)p), true, 0, (std::vector<long>*)a[0]);
        break;
    // (EEPMultiplayerOp) The multiplayer state's C++ calls (EEPSaveGameHeader.cpp's EEPHeaderOp default): one statement each
    // (EEPHelpersOp) The saved players' C++ calls and members (EEGameStateLoader.cpp's EEPLoaderOp default): one statement each
    case O::PphFields: return P64(&PPH->mLocalPlayerIndex);
    case O::PphPush: PPH->mPlayers.push_back((EEPlayer*)a[0]);
        break;
    case O::PphNewComputer: return P64(static_cast<EEPlayer*>(new EEComputerPlayer));
    case O::PphVerifyType3: ESVERIFY_AT(false, 251);
        break;
    case O::PphPlayerLoad: return PL->Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    case O::PphPlayerSave: return PL->Save((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    case O::PphVerifyPlayerType: ESVERIFY_AT(a[0] != 0, 274);
        break;
    // (EEPHeaderOp) The header's C++ calls and members (EEPPlayerHelper.cpp's EEPHelpersOp default): one statement each
    case O::HdrNameLoad: return HDR->mName.Load(AFILE);
    case O::HdrNameSave: return HDR->mName.Save(AFILE);
    case O::HdrDescriptionLoad: return HDR->mDescription.Load(AFILE);
    case O::HdrDescriptionSave: return HDR->mDescription.Save(AFILE);
    case O::HdrPlayerNamesLoad: return HDR->mPlayerNames.Load(AFILE);
    case O::HdrPlayerNamesSave: return HDR->mPlayerNames.Save(AFILE);
    case O::HdrDateLoad: return HDR->mDate.Load(AFILE);
    case O::HdrDateSave: return HDR->mDate.Save(AFILE);
    case O::HdrOptionsLoad: return HDR->mGameOptions.Load(HDR->mMajorVersion, HDR->mMinorVersion, AFILE);
    case O::HdrOptionsSave: return HDR->mGameOptions.Save(AFILE);
    case O::HdrMediaLoad: return HDR->mMediaStrings.Load(HDR->mMajorVersion, HDR->mMinorVersion, AFILE);
    case O::HdrMediaSave: return HDR->mMediaStrings.Save(HDR->mMajorVersion, HDR->mMinorVersion, AFILE);
    // (EEPChecksumOp) The checksum's C++ calls and members (EEPCalamityHelper.cpp's EEPCalamityOp default; the end of lane C): one
    // statement each
    case O::PcRust: return P64(static_cast<EEPChecksum*>((EEPersistent*)p)->GetRust());
    case O::PcUStrText: return P64((const char*)*(UString*)p);
    case O::PcSaveText: return UString((const char*)a[0]).Save(*(FSFile*)p);
    // (EECore11OpC8) the scenario extension's text (gamecpp persist_text.rs; EETechTree.cpp's EECore11OpC7 default)
    case O::C11ScenarioExtension: return (int64_t)(intptr_t)(const char*)gScenarioExtension;
    // (EEPLoaderOp) The loader's C++ (EEPWorldHelper.cpp's EEPWorldOp default): one statement each
    case O::PsSetLoadingScenario: return sLoadingScenario = ee_gamecpp_is_scenario_file(((FSFile*)p)->GetFile());
    case O::PsClearLoadingScenario: sLoadingScenario = false;
        break;
    // (EECore10OpB8) the chunk's constructor's, destructor's, Reset's and copy's C++ (gamecpp persist_more.rs; p the chunk): one
    // statement each
    case O::PchClearContagion: PCH->ClearContagionManager();
        break;
    case O::PchNewContagion: PCH->mContagionManager = new EEContagionManager;
        break;
    case O::PchContagion: return P64(PCH->mContagionManager);
    case O::PchCopyCalamities: *PCH->mCalamities = *((const EEPCalamityHelper*)a[0])->mCalamities;
        break;
    case O::PchCopyContagion: *PCH->mContagionManager = *((const EEPCalamityHelper*)a[0])->mContagionManager;
        break;
    // (EEPCalamityOp) The calamities' C++ calls and members (EEPMultiplayerHelper.cpp's EEPMultiplayerOp default): one statement each
    case O::PchClearCalamities: PCH->ClearCalamities();
        break;
    case O::PchCalamities: return P64(PCH->mCalamities);
    case O::PchNewCalamities: PCH->mCalamities = new std::vector<EECalamity*>;
        break;
    case O::PchCalamityLoad: return CL->Load((unsigned long)a[0], (unsigned long)a[1], CAFILE);
    case O::PchCalamitySave: return CL->Save((unsigned long)a[0], (unsigned long)a[1], CAFILE);
    case O::PchPush: PCH->mCalamities->push_back((EECalamity*)a[0]);
        break;
    case O::PchContagionLoad: return PCH->mContagionManager->Load((unsigned long)a[0], (unsigned long)a[1], CAFILE);
    case O::PchCount: return (int64_t)PCH->mCalamities->size();
    case O::PchAt: return P64((*PCH->mCalamities)[a[0]]);
    case O::PchPlaySound: CL->PlaySound();
        break;
    case O::PchDeleteAt: delete std::exchange((*PCH->mCalamities)[a[0]], nullptr);
        break;
    case O::PchRestoreContagions: return PCH->mContagionManager->RestorePointers(*PCH->mCalamities);
    case O::PchActive: return P64(EEActiveCalamities());
    case O::PchVerifyActive: ESVERIFY_AT(a[0] != 0, 334);
        break;
    case O::VecCalamitiesCount: return (int64_t)CALAMITIES.size();
    case O::PchClassIndex: return USingleton<EECalamityManager>::GetInstance()->GetCalamityClassIndex(CL->mClass, *(long*)a[0]);
    case O::PchVerifyClassIndex: ESVerify(__FILE__, 349, "EECalamityManager::Instance()->GetCalamityClassOffsetToSave(theCurrentCalamityClass, theCurrentClassOffset)");   // the original assert text
        break;
    case O::PchGetTarget: return CL->GetTargetUnit(*(EEUnit**)a[0]);
    case O::PchContagionSave: return gWorld.GetContagionManager()->Save((unsigned long)a[0], (unsigned long)a[1], CAFILE);
    // (EECore9OpC) The save and load bodies' C++ calls and members (EEGraphics.cpp's chain: EECore9OpB's default): one statement each
    case O::PfReadULong: return FILE_.Read(*(unsigned long*)a[0]);
    case O::PfReadLong: return FILE_.Read(*(long*)a[0]);
    case O::PfReadU16: return FILE_.Read(*(unsigned short*)a[0]);
    case O::PfReadI8: return FILE_.Read(*(signed char*)a[0]);
    case O::PfReadU8: return FILE_.Read(*(unsigned char*)a[0]);
    case O::PfReadF32: return FILE_.Read(*(float*)a[0]);
    case O::PfReadBool: return FILE_.Read(*(bool*)a[0]);
    case O::PfReadChars: return FILE_.Read((char*)a[0], (unsigned long)a[1], *(unsigned long*)a[2]);
    case O::PfWriteULong: return FILE_.Write(*(const unsigned long*)a[0]);
    case O::PfWriteLong: return FILE_.Write(*(const long*)a[0]);
    case O::PfWriteU16: return FILE_.Write(*(const unsigned short*)a[0]);
    case O::PfWriteI8: return FILE_.Write(*(const signed char*)a[0]);
    case O::PfWriteU8: return FILE_.Write(*(const unsigned char*)a[0]);
    case O::PfWriteF32: return FILE_.Write(*(const float*)a[0]);
    case O::PfWriteBool: return FILE_.Write(*(const bool*)a[0]);
    case O::PfWriteChars: return FILE_.Write((const char*)a[0], (unsigned long)a[1], *(unsigned long*)a[2]);
    case O::PvAfterLoad: EEAfterLoadRust((void (*)(uintptr_t))a[0], (uintptr_t)a[1]);
        break;
    case O::PvAfterLoadLast: EEAfterLoadLast([inRun = (void (*)(uintptr_t))a[0], inData = (uintptr_t)a[1]]() { inRun(inData); });
        break;
    case O::PsPersistentTag: return PERSISTENT->mTagID;
    case O::PsPersistentDelete: EEPersistentCall(kPersistentOpDelete, PERSISTENT);
        break;
    case O::PsNewChecksumChunk: return P64(static_cast<EEPersistent*>(new EEPChecksum(false)));
    case O::PsWorldChecksum: gWorld.GetChecksum(*static_cast<EEPChecksum*>(PERSISTENT));
        break;
    case O::PsNewSeedChunk: return P64(static_cast<EEPersistent*>(new EEPTGeneric<unsigned long>(gUserInterface->mRandomSeed, 2)));
    case O::PsNewMapChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEMap>(gWorld.GetMap(), 4)));
    case O::PsMapChunkUnown: static_cast<EEPTPRestorable<EEMap>*>(PERSISTENT)->mOwned = false;
        break;
    case O::PsMapChunkObject: return P64(static_cast<EEPTPRestorable<EEMap>*>(PERSISTENT)->mObject);
    case O::PsNewCameraChunk: return P64(static_cast<EEPersistent*>(new EEPTRestorable<GE3DPoint>(*(GE3DPoint*)a[0], 3)));
    case O::PsCameraChunkValue: return P64(&static_cast<EEPTRestorable<GE3DPoint>*>(PERSISTENT)->mValue);
    case O::PsNewScenarioChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEScenarioManager>(gWorld.mScenarioManager, 6)));
    case O::PsScenarioChunkUnown: static_cast<EEPTPRestorable<EEScenarioManager>*>(PERSISTENT)->mOwned = false;
        break;
    case O::PsScenarioChunkObject: return P64(static_cast<EEPTPRestorable<EEScenarioManager>*>(PERSISTENT)->mObject);
    case O::PsNewEffectsChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEffectManager>(gWorld.mEffectManager, 10)));
    case O::PsEffectsChunkUnown: static_cast<EEPTPRestorable<EEEffectManager>*>(PERSISTENT)->mOwned = false;
        break;
    case O::PsEffectsChunkObject: return P64(static_cast<EEPTPRestorable<EEEffectManager>*>(PERSISTENT)->mObject);
    case O::PsNewEnvironmentChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEnvironmentManager>(gWorld.mEnvironmentManager, 12)));
    case O::PsEnvironmentChunkUnown: static_cast<EEPTPRestorable<EEEnvironmentManager>*>(PERSISTENT)->mOwned = false;
        break;
    case O::PsEnvironmentChunkObject: return P64(static_cast<EEPTPRestorable<EEEnvironmentManager>*>(PERSISTENT)->mObject);
    case O::PsNewPlayerHelper: return P64(static_cast<EEPersistent*>(new EEPPlayerHelper(gWorld)));
    case O::PsNewWorldHelper: return P64(static_cast<EEPersistent*>(new EEPWorldHelper(gWorld)));
    case O::PsNewMultiplayerHelper: return P64(static_cast<EEPersistent*>(new EEPMultiplayerHelper()));
    case O::PsNewCalamityHelper: return P64(static_cast<EEPersistent*>(new EEPCalamityHelper()));
    case O::PsCastChecksum: return PERSISTENT->mTagID == kPersistentChecksum ? P64(p) : 0;
    case O::PsCastSeed: return PERSISTENT->mTagID == kPersistentSeed ? P64(p) : 0;
    case O::PsSeedValue: return (int64_t)((EEPTGeneric<unsigned long>*)p)->mValue;
    case O::PsCastEffects: return PERSISTENT->mTagID == kPersistentEffects ? P64(p) : 0;
    case O::PsCastCamera: return PERSISTENT->mTagID == kPersistentCamera ? P64(p) : 0;
    case O::PsCastMap: return PERSISTENT->mTagID == kPersistentMap ? P64(p) : 0;
    case O::PsCastPlayers: return PERSISTENT->mTagID == kPersistentPlayers ? P64(p) : 0;
    case O::PsCastWorld: return PERSISTENT->mTagID == kPersistentWorld ? P64(p) : 0;
    case O::PsCastScenario: return PERSISTENT->mTagID == kPersistentScenario ? P64(p) : 0;
    case O::PsCastCalamities: return PERSISTENT->mTagID == kPersistentCalamities ? P64(p) : 0;
    case O::PsCastEnvironment: return PERSISTENT->mTagID == kPersistentEnvironment ? P64(p) : 0;
    case O::PsHeaderNew: return P64(new EEPSaveGameHeader);
    case O::PsHeaderDelete: delete HDR;
        break;
    case O::PsHdrSetName: HDR->mName = *(const UString*)a[0];
        break;
    case O::PsHdrDefaultDescription: HDR->mDescription = UString("No game description provided.");
        break;
    case O::PsHdrVersions: return P64(&HDR->mMajorVersion);
    case O::PsHdrNumbers: return P64(&HDR->mL4E4);
    case O::PsHdrNamesClear: HDR->mPlayerNames = UString();
        break;
    case O::PsHdrNamesAppendPlayer: HDR->mPlayerNames += UString((const char*)gWorld.mPlayers[a[0]]->mName);
        break;
    case O::PsHdrNamesAppendSpace: HDR->mPlayerNames += " ";
        break;
    case O::PsHdrSetDate: HDR->mDate = GetDateText();
        break;
    case O::PsHdrTagsClear: HDR->mChunkTypes.clear();
        break;
    case O::PsHdrTagsPush: HDR->mChunkTypes.push_back((long)a[0]);
        break;
    case O::PsHdrTagsCount: return (int64_t)HDR->mChunkTypes.size();
    case O::PsHdrTagAt: return HDR->mChunkTypes[a[0]];
    case O::PsHdrMediaFromScenario: HDR->mMediaStrings = gWorld.mScenarioManager->mMediaStrings;
        break;
    case O::PsHdrOptionsFromWorld: HDR->mGameOptions = gWorld.mGameOptions;
        break;
    case O::PsSpecSetDirectory: SPEC->SetDirectory(*(const UString*)a[0]);
        break;
    case O::PsSpecsDelete: delete &SPECS;
        break;
    case O::PsSpecsCount: return (int64_t)SPECS.size();
    case O::PsSpecLess: return *SPEC < (*(std::vector<FSFileSpec>*)a[0])[a[1]];
    case O::PsSpecsInsert: SPECS.insert(SPECS.begin() + a[0], *(FSFileSpec*)a[1]);
        break;
    case O::PsSpecsDeleteFirst: SPECS[0].Delete();
        break;
    case O::PsSpecsEraseFirst: SPECS.erase(SPECS.begin());
        break;
    case O::PsSpecSetStartupDirectory: SPEC->SetDirectory(gStartupDirectory + *(const UString*)a[0]);
        break;
    case O::PsSpecSetFile: SPEC->SetFile(*(const UString*)a[0]);
        break;
    case O::PsSpecOpen: return SPEC->Open((unsigned long)a[0]);
    case O::PsSpecOpenAny: return FILE_.Open((unsigned long)a[0]);
    case O::PsFileIsOpen: return FILE_.GetIsOpen();
    case O::PsFileCloseAny: return FILE_.Close();
    case O::PsChunksNew: return P64(new std::vector<FSChunk>);
    case O::PsChunksDelete: delete &CHUNKS;
        break;
    case O::PsChunksResize: CHUNKS.resize((size_t)a[0]);
        break;
    case O::PsChunksClear: CHUNKS.clear();
        break;
    case O::PsChunkSavePersistent: return CHUNKS[a[0]].SavePersistentToChunk((unsigned long)a[1], (unsigned long)a[2], (EEPersistent*)a[3]);
    case O::PsChunkSaveToFile: return CHUNKS[a[0]].SaveChunkToFile(*(FSFile*)a[1]);
    case O::PsChunkNew: return P64(new FSChunk);
    case O::PsChunkDelete: delete CHUNK;
        break;
    case O::PsChunkLoadHeader: return (long)ee_fs_chunk_load_header(&CHUNK->mState, (FSFile*)a[0]);
    case O::PsChunkGetSize: return ee_fs_chunk_size(&static_cast<const FSChunk*>(CHUNK)->mState, (unsigned long*)a[0]);
    case O::PsChunkSkip: return (long)ee_fs_chunk_skip(&CHUNK->mState, (FSFile*)a[0]);
    case O::PsChunkLoadFromFile: return CHUNK->LoadChunkFromFile(*(FSFile*)a[0]);
    case O::PsChunkLoadPersistent: return ee_fs_chunk_load_persistent(&CHUNK->mState, reinterpret_cast<void**>(a[0]));
    case O::PsMemFileNew: return P64(new FSMemoryFile(0x400, true, 1000));
    case O::PsMemFileNew1000: return P64(new FSMemoryFile(1000, true, 1));
    case O::PsMemFileDelete: delete MEM;
        break;
    case O::PsMemFileSave: return MEM->Save(*(FSFile*)a[0]);
    case O::PsMemFileLoad: return MEM->Load(*(FSFile*)a[0]);
    case O::PsSaveTextName: *(UString*)a[0] = GetSaveTextName(SPEC->GetFile(), a[1] != 0);
        break;
    case O::PsMessageString: gResource->GetString((long)a[0], gLoadSaveErrorMessage);
        break;
    case O::PsMessageStringVerify: ESVERIFY_AT(::gResource->GetString((long)a[0], ::gLoadSaveErrorMessage) == keseOK, 669);
        break;
    case O::PsResourceString: gResource->GetString((long)a[0], WSTR);
        break;
    case O::PsResourceStringVerify: ESVERIFY_AT(::gResource->GetString((long)a[0], WSTR) == keseOK, 967);
        break;
    case O::PsGameState: return P64(&gGameState);
    case O::PsValidateIntoMessage: return EEValidateSaveGameFile(FILE_, gLoadSaveErrorMessage);
    case O::PsMapApplyVertexColors: ee_rts_map_apply_vertex_colors(gWorld.GetMap());
        break;
    case O::PsSetMasterVolume: gSoundManager->SetMasterVolume(f[0]);
        break;
    case O::PsSetMusicVolume: gConductor->GetConductor().SetVolume(f[0]);
        break;
    case O::PsShowSplash: gUIManager->SwapForm(gUIManager->GetFormByID(kFormSplash));
        break;
    case O::PsOpenMainGameForm: gUserInterface->OpenForm(gUIManager->GetMainGameForm());
        break;
    case O::PsWaitRenderNow: gGraphics->mRenderNow->Wait(kTSWaitInfinite);
        break;
    case O::PsStClear: ee_gamecpp_state_clear(ST);
        break;
    case O::PsStReset: ee_gamecpp_state_reset(ST);
        break;
    case O::PsStInit: ee_gamecpp_state_init(ST);
        break;
    case O::PsStWriteLock: ST->WriteLock();
        break;
    case O::PsStWriteUnlock: ST->WriteUnlock();
        break;
    case O::PsStFinishLoad: ST->FinishLoad((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::PsStOptionsFromHeader: ST->mGameOptions = ((EEPSaveGameHeader*)a[0])->mGameOptions;
        break;
    case O::PsStSetChecksum: ST->mChecksum = *(EEPChecksum*)a[0];
        break;
    case O::PsStSetEffectManager: ST->SetEffectManager((EEEffectManager*)a[0]);
        break;
    case O::PsStSetMap: ST->SetMap((EEMap*)a[0]);
        break;
    case O::PsStSetEnvironmentManager: ee_gamecpp_state_set_environment(ST, (EEEnvironmentManager*)a[0]);
        break;
    case O::PsRestorableOfEffects: return P64(static_cast<FSRestorable*>((EEEffectManager*)p));
    case O::PsRestorableOfEnvironment: return P64(static_cast<FSRestorable*>((EEEnvironmentManager*)p));
    case O::PsDebugCorrupt: ESDebugOut("EE load failure: Load game file is corrupt.\n");
        break;
    case O::PsDataPathFind: return gDataPath->FindFile(*(const UString*)a[0], *(FSFileSpec**)a[1]);
    case O::PsPphMaxPlayers: return (int64_t)((EEPPlayerHelper*)p)->mMaxPlayers;
    case O::PsPphLocalIndex: return ee_gamecpp_pph_local_index(((EEPPlayerHelper*)p), (long*)a[0]);
    case O::PsPphPlayerCount: return (int64_t)((EEPPlayerHelper*)p)->mPlayers.size();
    case O::PsPphPlayerAt: return P64(((EEPPlayerHelper*)p)->mPlayers[a[0]]);
    case O::PsWStrsNew: return P64(new std::vector<UWideString>);
    case O::PsWStrsDelete: delete &WSTRS;
        break;
    case O::PsWStrsClear: WSTRS.clear();
        break;
    case O::PsWStrsPush: WSTRS.push_back(*(UWideString*)a[0]);
        break;
    case O::PsWStrsPushSlotName: WSTRS.push_back(((EEGameOptions*)a[0])->mPlayers[a[1]].mName);
        break;
    case O::PsWStrsCount: return (int64_t)WSTRS.size();
    case O::PsWStrsAt: return P64(&WSTRS[a[0]]);
    case O::PsWStrsContains: return std::find(WSTRS.begin(), WSTRS.end(), *(UWideString*)a[0]) != WSTRS.end();
    case O::PsWStrClear: WSTR = gEmptyString;
        break;
    case O::PsSprintfNumber: sprintf(WSTR, *(UWideString*)a[0], (unsigned long)a[1]);
        break;
    case O::PsSprintfText: sprintf(WSTR, *(UWideString*)a[0], (const char*)*(UWideString*)a[1]);
        break;
    case O::PsSprintfTwoNumbers: sprintf(WSTR, *(UWideString*)a[0], (size_t)a[1], (unsigned long)a[2]);
        break;
    default: return EECommandLineOp(inOp, p, a, f);
    }
    return 0;
}

double EECore9OpD7F(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EETechTree.cpp
double EEPWorldOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::PwWorldGameSpeed: return ((EEWorld*)p)->GetGameSpeed();
    // (EECore9OpCF)
    case O::PsMasterVolume: return gSoundManager->GetMasterVolume();
    case O::PsMusicVolume: return gConductor->GetConductor().GetVolume();
    default: return EECore9OpD7F(inOp, p, a, f);
    }
}

// out of line from ee/EEPPlayerHelper.h (its Rust function headers stay out of it)
EEPPlayerHelper::EEPPlayerHelper() : EEPersistent(kPersistentPlayers) { ee_gamecpp_pph_init(this); }
EEPPlayerHelper::EEPPlayerHelper(EEWorld& inWorld) : EEPersistent(kPersistentPlayers) { ee_gamecpp_pph_from_world(this, &inWorld); }
#undef P64
#undef PWH
#undef FILE_
#undef VERSION
#undef UNIT
#undef RTS
#undef CX
#undef PL
#undef FOREST
#undef POINTS
#undef PPH
#undef HDR
#undef AFILE
#undef PCH
#undef CL
#undef CALAMITIES
#undef CAFILE
#undef SPEC
#undef CHUNKS
#undef CHUNK
#undef SPECS
#undef WSTRS
#undef WSTR
#undef ST
#undef MEM
#undef PERSISTENT

// ==== EESaveLoad.cpp ==============================================================================================
// C:\EEX\Empire Earth\Persistent\EESaveLoad.cpp (__FILE__ 0x4c1b64): saving and loading a game, 0x14c6b1..0x14e839.
// Unit flags: the exe's module set.
// the last save/load error message (0x531c70; EESaveLoad's functions pass it as their error out-parameter, and the
// game and the scenario editor read it; provisional name)
UWideString gLoadSaveErrorMessage;


void EEReportLoadFailure(const UString& inMessage, bool inArg, ESChecksum* inChecksum);  // 0x148362 (EEWorld.cpp's prototype)

#include "ee/EEStringIDs.h"
#include "ee/EEPMultiplayerHelper.h"
class EEGameState;
extern EEGameState gGameState;
extern char gEmptyString[];             // 0x4e5b98 (the empty string; EECampaignProgress.cpp's declaration)

// Saving and loading a game is ee_game gamecpp persist_save.rs (game core lane, round 9): the save's chunk list and
// header, the chunks' write, the auto-saves' trim, the sound muted around a save or a load (MuteForSaveLoad
// 0x14d195, UnmuteAfterSaveLoad 0x14d253, their volumes 0x531cac/0x531ca8), the save file's open, the file's
// validation and header check and the lobby's check of a save's players; the functions below forward, and their C++
// calls and members are EECore9OpC's cases.

// Returns a save file's name with its last three characters replaced by "txt", or unchanged when asked to keep it
UString GetSaveTextName(const UString& inName, bool inKeep)
{
    return UString(ee_gamecpp_save_text_name((const char*)inName, inName.GetLength(), inKeep));   // gamecpp persist_text.rs
}

// Returns the current date and time as text (asctime), or "Date/time failed."
UString GetDateText()
{
    return UString(ee_gamecpp_date_text());   // gamecpp persist_text.rs
}

// (a save's old text twin is deleted by gamecpp persist_save.rs: delete_text_twin)

// A Rust callback run at the loaded game's first tick (gamecpp persistent.rs after_load)
void EEAfterLoadRust(void (*inRun)(uintptr_t), uintptr_t inData)
{
    EEAfterLoad([inRun, inData]() { inRun(inData); });
}

// Deletes the files matching a pattern in a directory, lowest (FSFileSpec order) first, until at most a given number
// remain
long TrimAutoSaves(const UString& inPattern, const UString& inDirectory, unsigned long inMax)
{
    return ee_gamecpp_ps_trim_auto_saves(&inPattern, &inDirectory, inMax);
}

// Writes a whole saved game (header, then every chunk) to a file; returns the first error
long WriteSaveGame(const UString& inName, unsigned long inTime, FSFile& inFile, FSFile& inOther)
{
    return ee_gamecpp_ps_write_save(&inName, inTime, &inFile, &inOther);
}


// Opens and validates a saved game from a directory and loads it into the game state with the sound muted,
// optionally resuming the graphics after; returns the first error
long EELoadSavedGameFile(const UString& inFileName, bool inFlag1, bool inFlag2, UString inDirectory, bool inArg)
{
    return ee_gamecpp_ps_load_from_directory(&inFileName, inFlag1, inFlag2, &inDirectory, inArg);
}

// Saves the game to a file in a directory with the sound muted; returns the first error
long SaveGame(const UString& inFileName, unsigned long inTime, bool inFlag, UString inDescription)
{
    return ee_gamecpp_ps_save_game(&inFileName, inTime, inFlag, &inDescription);
}

// Checks a save's players against the lobby (scenario slots for a multiplayer scenario, else every lobby player must
// be a saved one and all saved humans present); lists the problems, returns whether there are none
bool EECheckSavedGameOptions(EEGameOptions& inSaved, EEGameOptions& inCurrent, bool inFlag,
                             std::vector<UWideString>& outMissing, long inCount)
{
    return ee_gamecpp_ps_check_saved_options(&inSaved, &inCurrent, inFlag, &outMissing, inCount);
}

// Returns whether a file holds a save game this build can load; on failure sets the error message (the header
// check's specific text, else the generic "save game invalid")
bool EEValidateSaveGameFile(FSFile& inFile, UWideString& outErrorMessage)
{
    return ee_gamecpp_ps_validate(&inFile, &outErrorMessage);
}

// ------------------------------------------------------------------------- round 9, lane C: this file's bodies' C++

static_assert(IDS_FILE_COULDNT_BE_OPENED == 7152 && IDS_SAVE_GAME_INCOMPATIBLE_WITH_THIS_VERSION == 7154 && IDS_SAVE_GAME_CONTAINS_INVALID_DATA == 7156 && IDS_SAVE_GAME_IS_MISSING_DATA_AND_CANNOT == 7157 && IDS_THERE_ARE_TOO_MANY_PLAYERS_IN_LOBBY == 10034 && IDS_PLAYER_DOES_NOT_EXIST_IN_SAVED == 10037 && IDS_THIS_SAVED_GAME_REQUIRES_PLAYERS == 10038 && IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY == 10039 && IDS_THIS_IS_NOT_VALID_MULTIPLAYER_SCENARIO == 10040 && IDS_ERROR_CREATING_FILE == 10049 && IDS_ERROR_SAVING_FILE == 10050 && IDS_INVALID_FILE_NAME == 10068 && kPersistentChecksum == 1 && kPersistentSeed == 2 && kPersistentCamera == 3 && kPersistentMap == 4 && kPersistentPlayers == 5 && kPersistentScenario == 6 && kPersistentWorld == 7 && kPersistentEffects == 10 && kPersistentMultiplayer == 8 && kPersistentEnvironment == 12 && kPersistentCalamities == 11, "gamecpp persist_save.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define FILE_ (*(FSFile*)p)
#define SPEC ((FSFileSpec*)p)
#define HDR ((EEPSaveGameHeader*)p)
#define CHUNKS (*(std::vector<FSChunk>*)p)
#define CHUNK ((FSChunk*)p)
#define SPECS (*(std::vector<FSFileSpec>*)p)
#define WSTRS (*(std::vector<UWideString>*)p)
#define WSTR (*(UWideString*)p)
#define ST ((EEGameState*)p)
#define MEM ((FSMemoryFile*)p)
#define PERSISTENT ((EEPersistent*)p)

// out of line from ee/EEPCalamityHelper.h (its Rust function headers stay out of it)
EEPCalamityHelper::EEPCalamityHelper() : EEPersistent(kPersistentCalamities) { ee_gamecpp_pch_reset(this, false, true); }
EEPCalamityHelper::~EEPCalamityHelper() { ee_gamecpp_pch_reset(this, true, false); }

// out of line from ee/EEPSaveGameHeader.h (its Rust function headers stay out of it)
long EEPSaveGameHeader::Load(FSFile& inFile) { return ee_gamecpp_hdr_load(this, &inFile); }
long EEPSaveGameHeader::LoadFromFile(FSFile& inFile) { return ee_gamecpp_hdr_load_from_file(this, &inFile); }

// ------------------------------------------------------------------------- the saved-game persistents by kind
// Player/tech round 9: the helpers have no vtable (the original's FSPersistent slots: CreateDefault, Load, Save, the
// deleting dtor, GetTagID); FSChunk's and FSPersistentList's calls (kFSCppCalls, lle/FSMemoryFile.h) and the save's
// (PsPersistentDelete) match on the helper's tag. The bodies are Rust's (ee_game gamecpp persist_parts.rs,
// persist_world.rs), the templates' and their objects' C++.
namespace {
// one kind's calls: a new default object, its load, its save, its delete
template <class T, class N, class L, class S>
int64_t EEPersistentKind(EEPersistentOp inOp, EEPersistent* inObject, N inNew, L inLoad, S inSave)
{
    T* const theObject = static_cast<T*>(inObject);
    switch (inOp) {
    case kPersistentOpCreateDefault: return (int64_t)(intptr_t)static_cast<EEPersistent*>(inNew());
    case kPersistentOpLoad: return inLoad(theObject);
    case kPersistentOpSave: return inSave(theObject);
    case kPersistentOpDelete: delete theObject;
        return 0;
    case kPersistentOpTag: return theObject->mTagID;
    }
    return 0;
}
}

static_assert(!std::is_polymorphic<EEPChecksum>::value && !std::is_polymorphic<EEPPlayerHelper>::value &&
              !std::is_polymorphic<EEPWorldHelper>::value && !std::is_polymorphic<EEPMultiplayerHelper>::value &&
              !std::is_polymorphic<EEPCalamityHelper>::value && !std::is_polymorphic<EEPSaveGameHeader>::value &&
              !std::is_polymorphic<EEPTGeneric<unsigned long> >::value && !std::is_polymorphic<EEPTRestorable<GE3DPoint> >::value &&
              !std::is_polymorphic<EEPTPRestorable<EEMap> >::value, "the saved-game helpers have no vtable: the tag is the kind");

int64_t EEPersistentCall(EEPersistentOp inOp, void* inPersistent, unsigned long ma, unsigned long mi, FSFile* inFile)
{
    EEPersistent* const p = static_cast<EEPersistent*>(inPersistent);
    if (p == NULL)
        return 0;                           // (a delete of none, as `delete` was)
    auto theLoad = [&](auto* o) { return (int64_t)o->Load(ma, mi, *inFile); };
    auto theSave = [&](auto* o) { return (int64_t)o->Save(ma, mi, *inFile); };
    const long theTag = p->mTagID;
    switch (theTag) {
    case kPersistentChecksum:
        return EEPersistentKind<EEPChecksum>(inOp, p, [] { return new EEPChecksum(true); },
            [&](EEPChecksum* o) { return (int64_t)ee_gamecpp_pc_load(static_cast<EEPersistent*>(o), inFile); },
            [&](EEPChecksum* o) { return (int64_t)ee_gamecpp_pc_save(static_cast<EEPersistent*>(o), inFile); });
    case kPersistentSeed:
        return EEPersistentKind<EEPTGeneric<unsigned long> >(inOp, p, [=] { return new EEPTGeneric<unsigned long>(theTag); }, theLoad, theSave);
    case kPersistentCamera:
        return EEPersistentKind<EEPTRestorable<GE3DPoint> >(inOp, p, [=] { return new EEPTRestorable<GE3DPoint>(GE3DPoint(), theTag); }, theLoad, theSave);
    case kPersistentMap:
        return EEPersistentKind<EEPTPRestorable<EEMap> >(inOp, p, [=] { return new EEPTPRestorable<EEMap>(new EEMap, theTag); }, theLoad, theSave);
    case kPersistentScenario:
        return EEPersistentKind<EEPTPRestorable<EEScenarioManager> >(inOp, p, [=] { return new EEPTPRestorable<EEScenarioManager>(new EEScenarioManager, theTag); }, theLoad, theSave);
    case kPersistentEffects:
        return EEPersistentKind<EEPTPRestorable<EEEffectManager> >(inOp, p, [=] { return new EEPTPRestorable<EEEffectManager>(new EEEffectManager, theTag); }, theLoad, theSave);
    case kPersistentEnvironment:
        return EEPersistentKind<EEPTPRestorable<EEEnvironmentManager> >(inOp, p, [=] { return new EEPTPRestorable<EEEnvironmentManager>(new EEEnvironmentManager, theTag); }, theLoad, theSave);
    case kPersistentPlayers:
        return EEPersistentKind<EEPPlayerHelper>(inOp, p, [] { return new EEPPlayerHelper; },
            [&](EEPPlayerHelper* o) { return (int64_t)ee_gamecpp_pph_load(o, ma, mi, inFile); },
            [&](EEPPlayerHelper* o) { return (int64_t)ee_gamecpp_pph_save(o, ma, mi, inFile); });
    case kPersistentWorld:
        return EEPersistentKind<EEPWorldHelper>(inOp, p, [] { return new EEPWorldHelper; },
            [&](EEPWorldHelper* o) { return (int64_t)ee_gamecpp_pwh_load(o, ma, mi, inFile); },
            [&](EEPWorldHelper* o) { return (int64_t)ee_gamecpp_pwh_save(o, ma, mi, inFile); });
    case kPersistentMultiplayer:
        return EEPersistentKind<EEPMultiplayerHelper>(inOp, p, [] { return new EEPMultiplayerHelper; },
            [&](EEPMultiplayerHelper*) { return (int64_t)ee_gamecpp_pmh_load(ma, mi, inFile); },
            [&](EEPMultiplayerHelper*) { return (int64_t)ee_gamecpp_pmh_save(ma, mi, inFile); });
    case kPersistentCalamities:
        return EEPersistentKind<EEPCalamityHelper>(inOp, p, [] { return new EEPCalamityHelper; },
            [&](EEPCalamityHelper* o) { return (int64_t)ee_gamecpp_pch_load(o, ma, mi, inFile); },
            [&](EEPCalamityHelper*) { return (int64_t)ee_gamecpp_pch_save(ma, mi, inFile); });
    }
    return inOp == kPersistentOpTag ? theTag : 0;
}
