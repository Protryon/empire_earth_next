// The host of the game's actions whole in Rust (ee/EEARust.h; ee_screens game_actions.rs; port addition, no original
// address): the world's reads and calls of the original Actions units (EEAAddChatMessage.cpp through
// EEAUserPauseGame.cpp) and of Scenario Editor Actions/EEAQuickSaveLoad.cpp and EESEAQuickSaveLoad.cpp, whose
// decisions are Rust now, and the COMDATs those units emitted out of line. Unit flags: the exe module set.
#include <windows.h>
#include <list>
#include "lle/LowLevelEngine.h"
#include "lle/SESoundManager.h"
#include "lle/NEMessage.h"
#include "lle/UITextLabel.h"
#include "lle/UResourceFile.h"
#include "lle/NESynchronousServer.h"
#include "ee/EmpireEarth.h"
#include "ee/EECommunications.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEMouse.h"
#include "ee/EEMessage.h"
#include "ee/EEUserInterface.h"
#include "ee/EEMap.h"
#include "ee/EEDoppelganger.h"
#include "ee/EEAreaUtilities.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEUIManager.h"
#include "ee/EEWonNet.h"
#include "rust/sim/cp.h"
#include "rust/won_lobby/wonnet.h"
#include "ee/EECalamityClass.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEClient.h"
#include "ee/EEServer.h"
#include "ee/EEScreenEvent.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EESELoadThread.h"
#include "ee/EESaveLoad.h"
#include "ee/EEPhysics.h"
#include "ee/EEGameSound.h"
#include "ee/EESoundObject.h"
#include "ee/EEARust.h"
#include "ee/EECombatGoals.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/units.h"

// ------------------------------------------------------------------------------------------------ the host
// The game's actions' host (ee_screens game_actions.rs: EE_SCREENS_GA_OP_*; ee/EEARust.h). The original units'
// ranges: EEAAddChatMessage 0x1000..0x16c0, EEABootClientFromCanceledGame ..0x173b, EEABuild ..0x1a8d, EEACalamity
// ..0x1de1, EEACenterCamera ..0x1fc4, EEAJoinOrHostAGame 0x2086..0x289f, EEALasso ..0x2a84, EEAMiniMap ..0x2fb0,
// EEAMouseClick ..0x4352, EEAPlayerEvent ..0x4413, EEARemovePlayer ..0x4444, EEAResetAllPlayerInfo ..0x4613,
// EEASaveGame ..0x470f, EEAScroll ..0x4a0b, EEAServerMigration ..0x505b, EEAUpgradeImprovement ..0x5280,
// EEAUserPauseGame ..0x52f3, EEAQuickSaveLoad 0x1a5529..0x1a5881, EESEAQuickSaveLoad 0x1aa70e..0x1aa723.
// The C++ constants game_actions.rs names are checked against the headers by its game_actions_cpp_consts_tests.rs
// (they were static_asserts here); ee/EEARust.h's kinds are its constants.


GETransformation gMiniMapTransformation;

// the points and rectangles the cases write into f are the Rust records' floats
static_assert(sizeof(GE2DPoint) == 8 && sizeof(GE3DPoint) == 12 && sizeof(GERectangle) == 16 && sizeof(GE3DPlane) == 24, "f");

// A unit argument: an EEUnit*, or with inComplex an EEComplexUnit*
static EEUnit* AsUnit(void* p, int64_t inComplex)
{
    return inComplex ? static_cast<EEUnit*>(static_cast<EEComplexUnit*>(p)) : static_cast<EEUnit*>(p);
}

// Its complex unit (none for a NULL unit)
static EEComplexUnit* AsComplex(void* p, int64_t inComplex)
{
    return inComplex ? static_cast<EEComplexUnit*>(p) : (p != NULL ? AsUnit(p, 0)->GetComplexUnit() : NULL);
}

// The join's and the migration's connection request (the original's NEMClientConnectionRequest)
static NEMessage* NewConnectionRequest(EEARust* a, bool inBehindFirewall)
{
    return EENewNEMRecord(kNetMessageClientConnectionRequest, {inBehindFirewall, gBinaryChecksum}, {gGameVersion, a->mPlayerName});
}

// the objects game_actions_host.rs's sequences keep between cases (the UI thread's)
static UWideString sMessage, sFormat;      // a chat or message box line and its format
static UString sAddress;                    // the connection's address
static std::vector<EEUnit*> sFarmers;       // a farm's drop sites

#define GA_A (static_cast<EEARust*>(r))
#define GA_U AsUnit(p, i[1])
#define GA_C AsComplex(p, i[1])
#define GA_CLASS (AsUnit(p, i[1])->GetUnitClass())
#define GA_PL (gWorld.GetCurrentPlayer())
#define GA_TILE static_cast<EETile*>(p)
#define GA_CAM (gWorld.mCameraControl)
#define GA_K(op, field) (EE_SCREENS_GA_OP_##op << 8 | EE_SCREENS_GA_##field)
#define GA_F2 (*reinterpret_cast<GE2DPoint*>(f))
#define GA_F3 (*reinterpret_cast<GE3DPoint*>(f))
#define GA_LONG(k) (*reinterpret_cast<long*>(&i[k]))   // a long kept in slot k (its low bytes)
#define GA_SERVER static_cast<EEServer*>(gCommunications)
#define GA_CLIENT static_cast<EEClient*>(gCommunications)
#define GA_SYNC static_cast<NESynchronousClient*>(gCommunications)
#define GA_CHAT static_cast<UITextLabel*>(p)
#define GA_FORM gUIManager->GetScenarioEditorForm()
#define GA_ENTRY gWorld.mPlayers[GA_A->mPlayers[i[1]]]
#define GA_SPEC static_cast<FSFileSpec*>(p)

// One case each (game_actions_host.rs composes them): inOp an op (EE_SCREENS_GA_OP_*) or, for the ops with fields,
// op << 8 | field (EE_SCREENS_GA_*, EE_SCREENS_GAH_*)
extern "C" int64_t ee_screenscpp_ga(uint32_t inOp, EeScreensGaFields* r, void* p, int64_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_GA_OP_POST: gUserInterface->PostAction(GA_A); return 0;
    case EE_SCREENS_GA_OP_SEND: gCommunications->ProcessLocalUserInput(static_cast<EEMessage*>(p), kSlotNone); return 0;
    case EE_SCREENS_GA_OP_MESSAGE_RELEASE: static_cast<EEMessage*>(p)->Dereference(); return 0;
    case EE_SCREENS_GA_OP_SELECT_UNITS:   // the box selection's record (0x4e, 0x4f, 0x50)
        return (intptr_t) static_cast<EEMessage*>(EENewSelectUnits(*static_cast<const GERectangle*>(p), i[1], (unsigned char)i[0]));
    case EE_SCREENS_GA_OP_SAVED_GROUP_RESET: GA_PL->mSavedGroups.Reset(0x15, 1); return 0;
    case EE_SCREENS_GA_OP_PICK: return (intptr_t)gUnitPicker.PickUnit(GE2DPoint(f[0], f[1]), i[0] != 0);
    case EE_SCREENS_GA_OP_CAN_GATHER:
        return static_cast<EEComplexUnit*>(p)->CanGather(reinterpret_cast<EEUnit*>(i[0]), reinterpret_cast<EEUnit*>(i[0])->GetTileX(), reinterpret_cast<EEUnit*>(i[0])->GetTileY(), false, false);
    case EE_SCREENS_GA_OP_CAN_HEAL: return ee_units_lf_can_heal((uint64_t)(uintptr_t)static_cast<EEComplexUnit*>(p), (uint64_t)(uintptr_t)reinterpret_cast<EEComplexUnit*>(i[0])) != 0;
    case EE_SCREENS_GA_OP_ACTION: return (intptr_t) static_cast<EEAction*>(GA_A);
    // the units (i1 set: p an EEComplexUnit*)
    case GA_K(UNIT, U_PROTECTED): return GA_C->IsProtected();
    case GA_K(UNIT, U_SEEN): return EECombatIsSeenBy(GA_U, GA_PL, true);
    case GA_K(UNIT, U_IMPROVEMENT_LEVEL): return GA_U->mStats->mImprovement.GetLevel(i[2]);
    // the unit classes (of the unit p)
    case GA_K(CLASS, C_LAND_BUILDING): return ee_units_uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, GA_CLASS, NULL, 0, 0, 0, NULL) != 0;
    // the current player
    case EE_SCREENS_GAH_P_EVENT: return ee_units_events_next(GA_PL->mEvents.mList, &reinterpret_cast<EETileLocation*>(&i[1])->mX, &reinterpret_cast<EETileLocation*>(&i[1])->mY);   // (ee_units player_events.rs)
    case EE_SCREENS_GAH_PT_CALL: return EEPointUnitOrTileXY(GE2DPoint(f[0], f[1]), *reinterpret_cast<EETile**>(&i[1]), GA_LONG(2), GA_LONG(3), i[0] != 0);
    // the tile p
    case GA_K(TILE, T_DOPPEL_COUNT): return GA_TILE->GetNumDoppelgangers();
    case GA_K(TILE, T_DOPPEL_PLAYER): return (intptr_t)GA_TILE->GetDoppelganger(i[1])->mPlayer;
    case GA_K(TILE, T_DOPPEL_UNIT): return (intptr_t)GA_TILE->GetDoppelganger(i[1])->mUnit;
    // a farm's drop sites
    case EE_SCREENS_GAH_FD_CLEAR: sFarmers.clear(); return 0;
    case EE_SCREENS_GAH_FD_FILL: ee_units_uu_farm_drop_sites((uint64_t)(uintptr_t)static_cast<EEComplexUnit*>(p), &sFarmers); return 0;
    case EE_SCREENS_GAH_FD_SIZE: return sFarmers.size();
    case EE_SCREENS_GAH_FD_FIRST_ID: return sFarmers[0]->GetUnitID();
    // the map
    case EE_SCREENS_GAH_M_CLOSEST: gWorld.mMap->GetClosestTile(&GA_F3, &GA_LONG(1), &GA_LONG(2)); return 0;
    // the effects
    case EE_SCREENS_GAH_FX_CREATE: gWorld.mEffectManager->CreateEffect(static_cast<EEUnit*>(p), GA_F3, EEGraphicEffect::Get(i[0]), reinterpret_cast<EEEffectHandle*>(&i[1]), 0); return 0;
    case EE_SCREENS_GAH_FX_LOCAL: ee_gamecpp_fw_set_local(gWorld.mEffectManager->GetEffect(*reinterpret_cast<EEEffectHandle*>(&i[2]))->mRecord, (long)(i[1])); return 0;
    // the mini map, the edge scroll
    case GA_K(MINI_MAP, MM_APPLY): gMiniMapTransformation.Apply(GA_A->mPoint, GA_F2); return 0;
    case GA_K(SCROLL, S_EDGES): *reinterpret_cast<GERectangle*>(f) = GA_A->mEdges; return 0;
    case GA_K(SCROLL, S_POLL_RUNNING): return GA_A->mPoll.GetIsRunning();
    case GA_K(SCROLL, S_POLL): return GA_A->mPoll.Poll();
    case GA_K(SCROLL, S_POLL_START): GA_A->mPoll.Start(); return 0;
    case GA_K(SCROLL, S_POLL_STOP): GA_A->mPoll.Stop(); return 0;
    // the screens', the lobby's and the network's (only a LAN or WON game reaches most)
    case EE_SCREENS_GAH_N_CHAT_APPEND: GA_CHAT->AppendText(GA_A->mText); return 0;
    case EE_SCREENS_GAH_N_CHAT_BAR: return (intptr_t)GA_CHAT->GetScrollBar();
    case EE_SCREENS_GAH_N_CHAT_MAX: return GA_CHAT->GetScrollBar()->GetSlider()->GetMaxRange();
    case EE_SCREENS_GAH_N_CHAT_CURRENT: return GA_CHAT->GetScrollBar()->GetSlider()->GetCurrentRangeValue();
    case EE_SCREENS_GAH_N_CHAT_START_LINE: GA_CHAT->SetStartingDisplayLine(i[1]); return 0;
    case EE_SCREENS_GAH_N_STRING: gResource->GetString(i[1], sMessage); return 0;
    case EE_SCREENS_GAH_N_SHOW: gUIManager->DisplayMessage(sMessage, true, NULL, i[2] ? (void (*)(UIForm*))ee_screens_join_restart_client : NULL, true); return 0;
    case EE_SCREENS_GAH_N_PAUSE: EEServerCast(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_N_UNPAUSE: EEServerCast(gCommunications)->UnpauseGame(); return 0;
    case GA_K(NET, N_VALID_NAME): return EEIsValidName(i[1] ? GA_A->mGameName : GA_A->mPlayerName);
    case EE_SCREENS_GAH_N_CLIENT_START: GA_CLIENT->StartThreads(); return 0;
    case EE_SCREENS_GAH_N_NEW_SERVER:
        gCommunications = new EEServer(GA_A->mGameName, gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, i[1] != 0);
        return 0;
    case EE_SCREENS_GAH_N_SERVER_START: GA_SERVER->StartThreads(); return 0;
    case GA_K(NET, N_PUBLISHED): return GA_SERVER->GetGameWasPublished();
    case EE_SCREENS_GAH_N_PLAYER_NAME: gPlayerName = GA_A->mPlayerName; return 0;
    case EE_SCREENS_GAH_N_HOST_NAME: gGamePreferences.mSettings.mHostGameName = GA_A->mGameName; return 0;
    case EE_SCREENS_GAH_N_OPT_COPY: gWorld.mLobbyOptions = gGamePreferences.GetLastGameOptions(); return 0;
    case EE_SCREENS_GAH_N_FORMAT: gResource->GetString(i[1], sFormat); return 0;
    case EE_SCREENS_GAH_N_PRINT_TEXT: sprintf(sMessage, sFormat, (const char*)GA_A->mText); return 0;
    case EE_SCREENS_GAH_N_PRINT_GAME: sprintf(sMessage, sFormat, (const char*)GA_A->mGameName); return 0;
    case EE_SCREENS_GAH_N_CHAT_LOG: gUserInterface->AddChatLogEntry(sMessage, 0); return 0;
    case EE_SCREENS_GAH_N_ADDRESS_GAME: sAddress = GA_A->mGameName; return 0;
    case EE_SCREENS_GAH_N_ADDRESS_NAME: sAddress = GA_A->mName; return 0;
    case EE_SCREENS_GAH_N_SEARCH_OFF: gCommunications->SearchForGame(false); return 0;
    case EE_SCREENS_GAH_N_CONNECT: return GA_SYNC->Connect(sAddress, UString("EEService"), UWideString(""));
    case EE_SCREENS_GAH_N_NEW_REQUEST: return (intptr_t)NewConnectionRequest(GA_A, i[1] != 0);
    case EE_SCREENS_GAH_N_SEND_START: GA_SYNC->SendStartConnectMessage(static_cast<NEMessage*>(p)); return 0;
    case EE_SCREENS_GAH_N_INPUT: gCommunications->ProcessLocalUserInput(static_cast<NEMessage*>(p), kSlotNone); return 0;
    case EE_SCREENS_GAH_N_EVENT: return (intptr_t)EECreateScreenEvent(i[1]);
    case EE_SCREENS_GAH_N_OPEN_EVENT: gUIManager->GetFormByID(kFormLobby)->SetFormOpenEvent(static_cast<UIEvent*>(p)); return 0;
    case EE_SCREENS_GAH_N_SIERRA_ID: gGamePreferences.mSettings.mSierraUserID = GA_A->mPlayerName; return 0;
    case GA_K(NET, N_DETECTED_COUNT): return GA_SYNC->GetDetectedGameCount();
    case GA_K(NET, N_DETECTED): return GA_SYNC->GetDetectedGame(i[1], GA_A->mFileName, GA_A->mDescription, GA_A->mDetectedName);
    case GA_K(NET, N_DETECTED_MATCH): return GA_A->mDescription == "EEService" && GA_A->mDetectedName == GA_A->mGameName;
    case GA_K(NET, N_CONNECT_DETECTED): return GA_SYNC->Connect(GA_A->mFileName, GA_A->mDescription, GA_A->mDetectedName);
    case EE_SCREENS_GAH_N_CLEAR_TEXT: GA_A->mText = UWideString(); return 0;   // the dropped host's name, the new host's and its address
    case EE_SCREENS_GAH_N_CLEAR_GAME_NAME: GA_A->mGameName = UWideString(); return 0;
    case EE_SCREENS_GAH_N_CLEAR_NAME: GA_A->mName = UString(); return 0;
    case EE_SCREENS_GAH_N_KEEP_TEXT: GA_A->mText = gWorld.mPlayers[i[1]]->mName; return 0;
    case EE_SCREENS_GAH_N_KEEP_HUMAN: GA_A->mName = gWorld.mPlayers[i[1]]->mHumanName; return 0;
    case EE_SCREENS_GAH_N_KEEP_GAME_NAME: GA_A->mGameName = gWorld.mPlayers[i[1]]->mName; return 0;
    case EE_SCREENS_GAH_N_NEW_MIGRATED:
        gCommunications = new EEServer(UWideString("Migrated Server"), gGamePreferences.mSettings.GetNetworkAdapter(), (unsigned long)i[1], (unsigned long)i[2], false, false);
        return 0;
    case EE_SCREENS_GAH_N_SEND_TO_SERVER: GA_SERVER->SetSendToSlotForPlayer(gWorld.mCurrentPlayer, kSlotServer); return 0;
    case EE_SCREENS_GAH_N_WAIT_START: GA_SERVER->StartWaitingForReconnects(i[1]); return 0;
    case EE_SCREENS_GAH_N_MY_SLOT_NONE: GA_SYNC->SetMySendToSlot(kSlotNone); return 0;
    case EE_SCREENS_GAH_N_NEW_RECONNECT:   // the tick, the player
        return (intptr_t)static_cast<NEMessage*>(EENewNEMRecord(kNetMessageClientReconnectionRequest, {gCommunications->GetNumberOfCTsProcessedInPhysics(), gWorld.mCurrentPlayer}));
    // the scenario editor's and the saved games'
    case EE_SCREENS_GAH_E_APPLY_IMPROVEMENT:
        ee_units_player_econ(EEPlayerRefs(static_cast<EEUnit*>(p)->GetPlayer()), EE_UNITS_ECON_APPLY_IMPROVEMENT, NULL, static_cast<EEUnit*>(p)->GetUnitClass()->GetUnitType(), (long)GA_A->mImprovement, i[1] != 0, 0, 0, 0.0f, NULL);
        return 0;
    case EE_SCREENS_GAH_E_SHOW_UNIT: GA_FORM->UnitCall(EE_SCREENS_SEUN_SHOW_UNIT, 0, static_cast<EEUnit*>(p)); return 0;
    case EE_SCREENS_GAH_E_HELP: GA_FORM->UpdateHelpString(); return 0;
    case GA_K(EDITOR, E_RESET_COUNT): return GA_A->mPlayers.size();
    case EE_SCREENS_GAH_E_APPLY_CIV: ee_screens_civ_apply_file((const char*)GA_ENTRY->mCivilizationFile, GA_ENTRY); return 0;
    case EE_SCREENS_GAH_E_POST406:
        GA_FORM->GetLoadThread()->Post406(reinterpret_cast<void*>(GA_A->mPlayers[i[1]]), reinterpret_cast<void*>(GA_ENTRY->GetTechTree()->mStartEpoch));
        return 0;
    case GA_K(EDITOR, E_RESET_POST403): GA_FORM->GetLoadThread()->Post403(reinterpret_cast<void*>(GA_A->mPlayers[i[1]]), false); return 0;
    case GA_K(EDITOR, E_RESET_POST407):
        GA_FORM->GetLoadThread()->Post407(reinterpret_cast<void*>(GA_A->mPlayers[i[1]]), reinterpret_cast<void*>(GA_ENTRY->GetTechTree()->mStartEpoch));
        return 0;
    case GA_K(EDITOR, E_SAVE): return SaveGame(GA_A->mFileName, TMGetTime(), GA_A->mFlag, GA_A->mDescription);
    case EE_SCREENS_GAH_E_PAUSE: static_cast<NESynchronousServer*>(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_E_UNPAUSE: static_cast<NESynchronousServer*>(gCommunications)->UnpauseGame(); return 0;
    case EE_SCREENS_GAH_E_SPEC_QUICK: GA_SPEC->SetFile(UString("EEQuickSave") + GA_A->mName); return 0;
    case EE_SCREENS_GAH_E_SPEC_FILE_NAME: GA_SPEC->SetFile(GA_A->mFileName); return 0;
    case EE_SCREENS_GAH_E_TEXT_NAME: GA_A->mFileName = GetSaveTextName(UString("EEQuickSave") + GA_A->mName, true); return 0;
    case EE_SCREENS_GAH_E_WRITE: ee_gamecpp_ps_write_save(&GA_A->mFileName, TMGetTime(), static_cast<FSFile*>(static_cast<FSMemoryFile*>(p)), static_cast<FSFile*>(static_cast<FSMemoryFile*>(p))); return 0;
    case EE_SCREENS_GAH_E_SAVE_INTO: static_cast<FSMemoryFile*>(p)->Save(*reinterpret_cast<FSFileSpec*>(i[1])); return 0;
    case GA_K(EDITOR, E_RESUME_GROUP): GA_FORM->ResumeCurrentGroup(); return 0;
    case GA_K(EDITOR, E_OBJECT_SELECTION):   // the trigger tab's object screen's UpdateSelection (it was EESEARust.cpp's)
        GA_FORM->TriggerSubOp(EE_SCREENS_SE_TRIGGER_SCREEN_OBJECT, EE_SCREENS_SEOB_UPDATE_SELECTION);
        return 0;
    case GA_K(EDITOR, E_LOAD_TEXT): GA_FORM->SetLoadText(GA_A->mText); return 0;
    }
    return 0;
}

// ------------------------------------------------------------------------------------------------ the originals' COMDATs
// (out of line in these units after their first users)

// Returns whether a player name is non-empty and free of control, quote, backslash and @ characters
bool EEIsValidName(const UWideString& inName)
{
    return ee_screens_valid_name(inName, inName.GetLength());   // (ee_screens single_player.rs valid_name)
}

// Returns whether the tile is visible to a player (or the player sees everything)
bool EETile::IsVisibleTo(EEPlayer* inPlayer)
{
    return (this->mVisibility[inPlayer->mPlayerID >> 1] >> ((inPlayer->mPlayerID & 1) << 4) & 0xff) > 0 ||
           inPlayer->mSeesAll;
}

extern "C" uintptr_t ee_screenscpp_cbh_reset_players_from(const unsigned long* inPlayers, size_t inCount)
{
    return (uintptr_t) new EEAResetAllPlayerInfo(std::vector<unsigned long>(inPlayers, inPlayers + inCount));
}
