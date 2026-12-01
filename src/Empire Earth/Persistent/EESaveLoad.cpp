// The Persistent folder's original units (EEOpenSaveGameFile.cpp stays a leaf) as one unit (game core lane, round 19).
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "ee/EECalamityManager.h"
#include "ee/EEPChecksum.h"
#include "ee/EEMap.h"
#include "ee/EEPlayer.h"
#include "ee/EEGameState.h"
#include "ee/EEScenarioManager.h"
#include "lle/FSArchive.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEWorld.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUnit.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEAIForest.h"
#include "ee/EEAEManager.h"
#include "ee/EEUGRust.h"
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
#include "rust/sim/units.h"

// The Persistent folder's original units, all ee_game gamecpp Rust now but for what is below (player/tech round 12
// folded their section comments): EEPCalamityHelper.cpp 0x1497f4 (__FILE__ 0x4c14d4; persist_parts.rs), EEPChecksum.cpp
// 0x149c3c (persist_parts.rs), EEGameStateLoader.cpp 0x14a009 (persist_save.rs), EEPPlayerHelper.cpp 0x14b22d
// (persist_parts.rs), EEPSaveGameHeader.cpp 0x14b7a5 (vtable 0x4422a8; persist_parts.rs), EEPWorldHelper.cpp 0x14bd64
// (persist_world.rs), EESaveLoad.cpp 0x14c6b1..0x14e839 (__FILE__ 0x4c1b64; persist_save.rs). The chunks are Rust
// allocations (persistent.rs) but for the checksum, the template chunks and the header.

EEPSaveGameHeader::EEPSaveGameHeader() { ee_gamecpp_hdr_init(this); }   // (persist_parts.rs)

// ------------------------------------------------------------------------- the saved world's C++ (gamecpp persist_world.rs)

int64_t EECommandLineOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EECommandLine.cpp

#define P64(x) ((int64_t)(intptr_t)(x))
#define FILE_ (*(FSFile*)p)
#define VERSION (unsigned long)a[0], (unsigned long)a[1]
#define UNIT ((EEUnit*)p)
#define CX ((EEComplexUnit*)p)
#define PL ((EEPlayer*)p)
#define FOREST ((EEAIForest*)p)
#define POINTS (*(std::vector<U2DPoint<long> >*)p)

#define HDR ((EEPSaveGameHeader*)p)
#define AFILE (*(FSFile*)a[0])
#define CL ((EECalamity*)p)
#define SPEC ((FSFileSpec*)p)
#define SPECS (*(std::vector<FSFileSpec>*)p)
#define WSTRS (*(std::vector<UWideString>*)p)
#define WSTR (*(UWideString*)p)
#define ST ((EEGameState*)p)
#define PERSISTENT ((EEPersistent*)p)
extern EEGameState gGameState;
extern char gEmptyString[];             // 0x4e5b98 (the empty string; EECampaignProgress.cpp's declaration)
// The saved world's C++ calls and members (EESaveLoad.cpp's EECore9OpC default): one statement each
int64_t EEPWorldOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::PwMainFormLoad: return gUIManager->GetMainGameForm()->Load(VERSION, FILE_);
    case O::PwMainFormSave: return gUIManager->GetMainGameForm()->Save(VERSION, FILE_);
    case O::PwAreaEffectsLoad: return ee_screens_aes_load(&FILE_);
    case O::PwAreaEffectsSave: EEAESaveRunningState(FILE_);
        break;
    case O::PwTownsLoad: return EELoadTowns(FILE_, a[0] != 0);
    case O::PwTownsSave: EESaveTowns(FILE_);
        break;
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
    case O::PwRegisterUnit: ee_rts_unit_registry(static_cast<RTSUnit*>(UNIT), static_cast<RTSUnit*>(UNIT), true);
        break;
    // (EEPHelpersOp) The saved players' C++ calls and members (EEGameStateLoader.cpp's EEPLoaderOp default): one statement each
    case O::PphNewComputer: return P64(EEPlayer::NewComputer());
    case O::PphPlayerLoad: return PL->Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    case O::PphPlayerSave: return PL->Save((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    // (EEPHeaderOp) The header's C++ calls and members (EEPPlayerHelper.cpp's EEPHelpersOp default): one statement each
    case O::HdrOptionsLoad: return ee_gamecpp_options_load(&HDR->mGameOptions, HDR->mMajorVersion, HDR->mMinorVersion, &AFILE);
    case O::HdrOptionsSave: return ee_gamecpp_options_save(&HDR->mGameOptions, &AFILE);
    case O::HdrMediaLoad: return HDR->mMediaStrings.Load(HDR->mMajorVersion, HDR->mMinorVersion, AFILE);
    case O::HdrMediaSave: return HDR->mMediaStrings.Save(HDR->mMajorVersion, HDR->mMinorVersion, AFILE);
    // (EEPCalamityOp) The calamity manager's (persist_parts.rs)
    case O::PchActive: return P64(&USingleton<EECalamityManager>::GetInstance()->mCalamities);   // (GetCalamities' out value)
    case O::PchClassIndex: return USingleton<EECalamityManager>::GetInstance()->GetCalamityClassIndex(CL->mClass, *(long*)a[0]);
    // (EECore9OpC) The save and load bodies' C++ calls and members (EEGraphics.cpp's chain: EECore9OpB's default): one statement each
    case O::PvAfterLoad: EEAfterLoad([inRun = (void (*)(uintptr_t))a[0], inData = (uintptr_t)a[1]]() { inRun(inData); });
        break;
    case O::PvAfterLoadLast: EEAfterLoadLast([inRun = (void (*)(uintptr_t))a[0], inData = (uintptr_t)a[1]]() { inRun(inData); });
        break;
    case O::PsNewChecksumChunk: return P64(static_cast<EEPersistent*>(new EEPChecksum(false)));
    case O::PsWorldChecksum: gWorld.GetChecksum(*static_cast<EEPChecksum*>(PERSISTENT));
        break;
    case O::PsNewMapChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEMap>(gWorld.GetMap(), 4)));
    case O::PsNewScenarioChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEScenarioManager>(gWorld.mScenarioManager, 6)));
    case O::PsNewEffectsChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEffectManager>(gWorld.mEffectManager, 10)));
    case O::PsNewEnvironmentChunk: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEnvironmentManager>(gWorld.mEnvironmentManager, 12)));
    // the saved-game persistents' C++ by kind (gamecpp persistent.rs's match on the tag: player/tech round 10)
    case O::PkNewChecksum: return P64(static_cast<EEPersistent*>(new EEPChecksum(true)));
    case O::PkNewMap: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEMap>(new EEMap, kPersistentMap)));
    case O::PkNewScenario: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEScenarioManager>(new EEScenarioManager, kPersistentScenario)));
    case O::PkNewEffects: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEffectManager>(new EEEffectManager, kPersistentEffects)));
    case O::PkNewEnvironment: return P64(static_cast<EEPersistent*>(new EEPTPRestorable<EEEnvironmentManager>(new EEEnvironmentManager, kPersistentEnvironment)));
    case O::PkDeleteChecksum: delete static_cast<EEPChecksum*>(PERSISTENT);
        break;
    case O::PkDeleteMap: delete static_cast<EEPTPRestorable<EEMap>*>(PERSISTENT);
        break;
    case O::PkDeleteScenario: delete static_cast<EEPTPRestorable<EEScenarioManager>*>(PERSISTENT);
        break;
    case O::PkDeleteEffects: delete static_cast<EEPTPRestorable<EEEffectManager>*>(PERSISTENT);
        break;
    case O::PkDeleteEnvironment: delete static_cast<EEPTPRestorable<EEEnvironmentManager>*>(PERSISTENT);
        break;
    case O::PsHeaderNew: return P64(new EEPSaveGameHeader);
    case O::PsHeaderDelete: delete HDR;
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
    case O::PsValidateIntoMessage: return ee_gamecpp_ps_validate(&FILE_, &gLoadSaveErrorMessage);
    case O::PsShowSplash: gUIManager->SwapForm(gUIManager->GetFormByID(kFormSplash));
        break;
    case O::PsOpenMainGameForm: gUserInterface->OpenForm(gUIManager->GetMainGameForm());
        break;
    case O::PsWaitRenderNow: gGraphics->mRenderNow->Wait(kTSWaitInfinite);
        break;
    case O::PsStWriteLock: ST->WriteLock();
        break;
    case O::PsStWriteUnlock: ST->WriteUnlock();
        break;
    case O::PsStOptionsFromHeader: ST->mGameOptions = ((EEPSaveGameHeader*)a[0])->mGameOptions;
        break;
    case O::PsStSetChecksum: ST->mChecksum = *(EEPChecksum*)a[0];
        break;
    case O::PsDataPathFind: return gDataPath->FindFile(*(const UString*)a[0], *(FSFileSpec**)a[1]);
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
    default: return EECore9OpD7F(inOp, p, a, f);
    }
}

// the last save/load error message (0x531c70; EESaveLoad's functions pass it as their error out-parameter, and the
// game and the scenario editor read it; provisional name)
UWideString gLoadSaveErrorMessage;

#include "ee/EEStringIDs.h"
// Returns a save file's name with its last three characters replaced by "txt", or unchanged when asked to keep it
UString GetSaveTextName(const UString& inName, bool inKeep)
{
    return UString(ee_gamecpp_save_text_name((const char*)inName, inName.GetLength(), inKeep));   // gamecpp persist_text.rs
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

static_assert(IDS_FILE_COULDNT_BE_OPENED == 7152 && IDS_SAVE_GAME_INCOMPATIBLE_WITH_THIS_VERSION == 7154 && IDS_SAVE_GAME_CONTAINS_INVALID_DATA == 7156 && IDS_SAVE_GAME_IS_MISSING_DATA_AND_CANNOT == 7157 && IDS_THERE_ARE_TOO_MANY_PLAYERS_IN_LOBBY == 10034 && IDS_PLAYER_DOES_NOT_EXIST_IN_SAVED == 10037 && IDS_THIS_SAVED_GAME_REQUIRES_PLAYERS == 10038 && IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY == 10039 && IDS_THIS_IS_NOT_VALID_MULTIPLAYER_SCENARIO == 10040 && IDS_ERROR_CREATING_FILE == 10049 && IDS_ERROR_SAVING_FILE == 10050 && IDS_INVALID_FILE_NAME == 10068 && kPersistentChecksum == 1 && kPersistentSeed == 2 && kPersistentCamera == 3 && kPersistentMap == 4 && kPersistentPlayers == 5 && kPersistentScenario == 6 && kPersistentWorld == 7 && kPersistentEffects == 10 && kPersistentMultiplayer == 8 && kPersistentEnvironment == 12 && kPersistentCalamities == 11, "gamecpp persist_save.rs");

// ------------------------------------------------------------------------- the saved-game persistents by kind
// Player/tech round 9: the helpers have no vtable; round 10: FSChunk's and FSPersistentList's calls (kFSCppCalls,
// lle/FSMemoryFile.h) match on the helper's tag in Rust (gamecpp persistent.rs), over the bodies' Rust and the
// templates' records; their new and delete are EEPWorldOp's Pk cases.
static_assert(!std::is_polymorphic<EEPChecksum>::value && !std::is_polymorphic<EEPSaveGameHeader>::value &&
              !std::is_polymorphic<EEPTPRestorable<EEMap> >::value, "the saved-game helpers have no vtable: the tag is the kind");

static_assert(offsetof(EEPTPRestorable<EEMap>, mObject) == sizeof(void*) && offsetof(EEPTPRestorable<EEMap>, mOwned) == 2 * sizeof(void*) &&
              offsetof(EEEffectManager, mRust) == 0 && offsetof(EEPChecksum, mRust) == sizeof(void*) &&
              offsetof(EEPSaveGameHeader, mName) == 0,
              "the chunk records of gamecpp persistent.rs, persist_parts.rs, persist_world.rs, persist_save.rs");
