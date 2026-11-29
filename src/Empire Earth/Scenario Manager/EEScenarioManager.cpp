// The Scenario Manager's original units as one unit (game core lane, round 19): each original unit a section under its
// own comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include <vector>
#include <algorithm>
#include <mbstring.h>
#include <stdlib.h>
#include <set>

#include "lle/LowLevelEngine.h"
#include "ee/EEScenarioManager.h"
#include "ee/EESMCondition.h"
#include "ee/EESMEffect.h"
#include "ee/EESMObject.h"
#include "ee/EESMArea.h"
#include "ee/EESMTrigger.h"
#include "lle/UResourceFile.h"
#include "ee/EmpireEarth.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "rust/game/rts.h"
#include "rust/sim/units.h"
#include "ee/EEPhysics.h"
#include "ee/EEDebugTrace.h"
#include "lle/SESoundManager.h"
#include "GEWindow.h"
#include "ee/EEMouse.h"
#include "ee/EEUserInterface.h"
#include "lle/UIForm.h"
#include "rust/sim/scenario.h"
#include "rust/sim/units.h"
#include "lle/UIManager.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEGameSound.h"
#include "lle/NESynchronousCommunications.h"
#include "ee/EECommunications.h"
#include "ee/EEScenarioHost.h"
#include "lle/USingleton.h"
#include "ee/EECalamityManager.h"   // (also defines DeleteVectorContents)
#include "ee/EEComputerPlayer.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEUGRust.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EETown.h"
#include "ee/EEAIRandom.h"
#include "ee/EEStringIDs.h"
#include "ee/EECombatGoals.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEButtonObject.h"
#include "ee/EEEvent.h"
#include "ee/EEGameVariant.h"
#include "ee/EEUnitSetManager.h"
#include "rust/game/app.h"
#include "rust/sim/units.h"

// ==== EEScenarioManager.cpp =======================================================================================
// C:\EEX\Empire Earth\Scenario Manager\EEScenarioManager.cpp (file name inferred: no __FILE__): 0x1afa90..0x1ba02f,
// with the functions of EESMDialogMessage.cpp folded in. Unit flags: the exe module set.
bool gScenarioSimDialogs = false;

extern float gF4BE374;                       // 0x4be374 (= 1.0f; Update ends the cinematic when it is 1; provisional name)
extern float& gSideScrollSpeed;               // 0x530828 (MoveCameraToStart's camera step scale; provisional name)

// Creates a scenario holding only the default entries (see Reset)
EEScenarioManager::EEScenarioManager()
    : FSPersistent(kPersistentScenario), EeScenarioManagerFields()
{
    this->mTimedEffects = ee_scenario_timed_new();
    this->Reset();
}

static GE3DPoint sRoundStart;   // MoveCameraToStart's point (the original's local; manager_compose.rs)

// Update's world (ee_scenario round.rs): each operation the original's statement at its place
extern "C" int64_t ee_scenariocpp_round_op(EEScenarioManager* theManager, uint32_t inOp, int64_t inA, int64_t inB, float inTime)
{
    switch (inOp) {
    case EE_SCENARIO_ROUND_TICK_SECONDS: return ee_scenario_f32_bits(gPhysics->GetTickSeconds());
    case EE_SCENARIO_ROUND_MESSAGE_COUNT: return (int64_t)theManager->mMessages.size();
    case EE_SCENARIO_ROUND_DIALOG_PAUSED: return gCommunications == NULL || gCommunications->GetIsGamePaused();
    case EE_SCENARIO_ROUND_MESSAGE_AT: return (int64_t)(intptr_t)static_cast<EeScenarioMessageFields*>(&theManager->mMessages[(size_t)inA]);
    case EE_SCENARIO_ROUND_MOVE_CAMERA: ee_scenario_en_round(theManager, EE_SCENARIO_MN_MOVE_CAMERA, NULL, 0, 0); return 0;
    case EE_SCENARIO_ROUND_TRIGGER_COUNT: return (int64_t)theManager->mTriggers.size();
    case EE_SCENARIO_ROUND_EVALUATE_TRIGGER: ee_scenario_en_trigger_evaluate(theManager->GetTrigger((unsigned long)inA), inTime); return 0;
    case EE_SCENARIO_ROUND_EFFECT_EXISTS: return theManager->mEffects[(unsigned long)inA] != NULL;
    case EE_SCENARIO_ROUND_EXECUTE: ee_scenario_en_effect_execute(theManager->mEffects[(unsigned long)inA], inB != 0); return 0;
    case EE_SCENARIO_ROUND_CLEAR_CHAT: theManager->mLastChatText.Clear(); return 0;
    case EE_SCENARIO_ROUND_CAPTURE_RECORD: ee_scenario_en_cap_update(theManager, inA != 0);   // TEST ONLY (SMUP)
        return 0;
    case EE_SCENARIO_ROUND_DELETE_TRIGGERS: DeleteVectorContents(theManager->mTriggers);
        return 0;
    case EE_SCENARIO_ROUND_DELETE_CONDITIONS: DeleteVectorContents(theManager->mConditions);
        return 0;
    case EE_SCENARIO_ROUND_DELETE_EFFECTS: DeleteVectorContents(theManager->mEffects);
        return 0;
    case EE_SCENARIO_ROUND_DELETE_OBJECTS: DeleteVectorContents(theManager->mObjects);
        return 0;
    case EE_SCENARIO_ROUND_DELETE_AREAS: DeleteVectorContents(theManager->mAreas);
        return 0;
    case EE_SCENARIO_ROUND_DELETE_PENDING: DeleteVectorContents(theManager->mPendingEffects);
        return 0;
    case EE_SCENARIO_ROUND_TIMED_FREE: ee_scenario_timed_free(theManager->mTimedEffects);
        return 0;
    case EE_SCENARIO_ROUND_TIMED_FORGET: theManager->mTimedEffects = NULL;
        return 0;
    case EE_SCENARIO_ROUND_EFFECT_NEW: return (int64_t)(intptr_t) new EESMEffect;
    case EE_SCENARIO_ROUND_EFFECT_COPY: ((EESMEffect*)(intptr_t)inA)->Copy(*(const EESMEffect*)(intptr_t)inB);
        return 0;
    case EE_SCENARIO_ROUND_PENDING_PUSH: theManager->mPendingEffects.push_back((EESMEffect*)(intptr_t)inA);
        return 0;
    case EE_SCENARIO_ROUND_EFFECTS: return (int64_t)theManager->mEffects.size();
    case EE_SCENARIO_ROUND_EFFECT_AT: return (int64_t)(intptr_t)theManager->mEffects[(size_t)inA];
    case EE_SCENARIO_ROUND_LINE_START: return (int64_t)(intptr_t)&(sRoundStart = gWorld.mLine.GetStart());
    case EE_SCENARIO_ROUND_SIDE_SCROLL_SPEED: return ee_scenario_f32_bits(gSideScrollSpeed);
    case EE_SCENARIO_ROUND_CAMERA_SET_START: gWorld.mCameraControl.SetLocation(sRoundStart, false, true);
        return 0;
    case EE_SCENARIO_ROUND_LETTERBOX: return ee_scenario_f32_bits(gF4BE374);
    case EE_SCENARIO_ROUND_LATENCY: gSoundManager->SetLatency((long)inA);
        return 0;
    case EE_SCENARIO_ROUND_TRIGGER_FIELDS: return (int64_t)(uintptr_t)static_cast<EeScenarioTriggerFields*>(theManager->GetTrigger((unsigned long)inA));
    case EE_SCENARIO_ROUND_POST_HIDE: gUserInterface->PostHideMessages();
        return 0;
    case EE_SCENARIO_ROUND_STOP_SOUNDS: gSoundManager->StopAllOneShotSounds();
        return 0;
    case EE_SCENARIO_ROUND_MESSAGE_ERASE: theManager->mMessages.erase(theManager->mMessages.begin() + (size_t)inA);
        return 0;
    case EE_SCENARIO_ROUND_DELAY_WONDERS: ee_units_player_rest(gWorld.GetPlayer((unsigned long)inA), EE_UNITS_PLAYER_REST_DELAY_WONDER_TIMERS, 0, (long)inB, 0);
        return 0;
    case EE_SCENARIO_ROUND_PLAYER_HUMAN: return gWorld.GetPlayer((unsigned long)inA)->IsHuman();
    case EE_SCENARIO_ROUND_UNSELECT: ee_units_player_body(gWorld.GetPlayer((unsigned long)inA), EE_UNITS_PLAYER_DO_UNSELECT_ALL, 0, 0, 0, 0.0f);
        return 0;
    case EE_SCENARIO_ROUND_COPY_SELECTION:
        ee_units_group_with(gWorld.GetPlayer((unsigned long)inA)->mSelectedGroup, 2, gWorld.GetPlayer((unsigned long)inA)->mActiveGroup);
        return 0;
    case EE_SCENARIO_ROUND_LETTERBOX_OUT: gGraphics->PostLetterboxOut(3000);
        return 0;
    case EE_SCENARIO_ROUND_LETTERBOX_IN: gGraphics->PostLetterboxIn(3000);
        return 0;
    case EE_SCENARIO_ROUND_FADE_IN: gGraphics->PostFadeIn(0);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_SET_ZOOM: gWorld.mCameraControl.SetZoom(theManager->mSavedZoom);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_SET_OFFSET: gWorld.mCameraControl.SetOffset(theManager->mK008.mOffset, true);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_SET_LOCATION: gWorld.mCameraControl.SetLocation(theManager->mK008.mFocus, true, false);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_SET_VIEW_TURN: gWorld.mCameraControl.SetViewTurn(theManager->mK008.mT00, true);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_SET_OFFSET_TURN: gWorld.mCameraControl.SetOffsetTurn(theManager->mK008.mT40, true);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_GET_OFFSET: gWorld.mCameraControl.GetOffset(gWorld.mCameraControl.mFraction, theManager->mK008.mOffset);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_GET_LOCATION: gWorld.mCameraControl.GetLocation(gWorld.mCameraControl.mFraction, theManager->mK008.mFocus);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_GET_VIEW_TURN: gWorld.mCameraControl.GetViewTurn(gWorld.mCameraControl.mFraction, theManager->mK008.mT00);
        return 0;
    case EE_SCENARIO_ROUND_CAMERA_GET_OFFSET_TURN: gWorld.mCameraControl.GetOffsetTurn(gWorld.mCameraControl.mFraction, theManager->mK008.mT40); return 0;
    case EE_SCENARIO_ROUND_SAVE_GAME_SPEED: return ee_scenario_f32_bits(gWorld.mSavedGameSpeed = gWorld.GetGameSpeed());
    case EE_SCENARIO_ROUND_RESTORE_GAME_SPEED: gWorld.SetGameSpeed(gWorld.mSavedGameSpeed);
        return 0;
    case EE_SCENARIO_ROUND_CLOSE_MAIN_FORM: gUserInterface->CloseForm(gUIManager->GetMainGameForm());
        return 0;
    case EE_SCENARIO_ROUND_FORM_UI_STATE: gUIManager->GetMainGameForm()->SetUIState((unsigned long)inA);
        return 0;
    case EE_SCENARIO_ROUND_FORM_CURSOR_LOCK: return gUIManager->GetMainGameForm()->mIsCursorLocked = inA != 0;
    case EE_SCENARIO_ROUND_MOUSE_POINTER: return gMouse->mPointer = (long)inA;
    case EE_SCENARIO_ROUND_MOUSE_CENTER: gMouse->SetPosition(GE2DPoint((float)(ee_ge_win_size(gGameWindow->mRust, false) / 2), (float)(ee_ge_win_size(gGameWindow->mRust, true) / 2))); return 0;
    case EE_SCENARIO_ROUND_MESSAGE_VOICED: return theManager->mMessages[(size_t)inA].mSound.GetLength() > 0;
    case EE_SCENARIO_ROUND_POST_DIALOG: gUserInterface->PostDialogMessage(theManager->mMessages[(size_t)inA]);
        return 0;
    case EE_SCENARIO_ROUND_MESSAGE_MOVE_TO:
        gWorld.mCameraControl.MoveTo(gWorld.GetUnit(theManager->mMessages[(size_t)inA].mUnitID), GE3DPoint(-10000.0f, 0.0f, 0.0f), true,
                                     (float)theManager->mMessages[(size_t)inA].mScrollSpeed, NULL, GE3DPoint(-10000.0f, 0.0f, 0.0f), false, 0.1f, 0.0f, 0.0f);
        return 0;
    case EE_SCENARIO_ROUND_MESSAGE_MOVE_TO_FACING:
        gWorld.mCameraControl.MoveTo(gWorld.GetUnit(theManager->mMessages[(size_t)inA].mUnitID), GE3DPoint(-10000.0f, 0.0f, 0.0f), true,
                                     (float)theManager->mMessages[(size_t)inA].mScrollSpeed, gWorld.GetUnit(theManager->mMessages[(size_t)inA].mUnitID),
                                     GE3DPoint(-10000.0f, 0.0f, 0.0f), false, 0.1f, 3.1415927f, 0.0f);
        return 0;
    case EE_SCENARIO_ROUND_PENDING_COUNT: return (int64_t)theManager->mPendingEffects.size();
    case EE_SCENARIO_ROUND_PENDING_EXISTS: return theManager->mPendingEffects[(size_t)inA] != NULL;
    case EE_SCENARIO_ROUND_PENDING_EXECUTE: ee_scenario_en_effect_execute(theManager->mPendingEffects[(size_t)inA], 0);
        return 0;
    case EE_SCENARIO_ROUND_MEDIA_COUNT: return (int64_t)theManager->mUnitClassMedia.size();
    case EE_SCENARIO_ROUND_MEDIA_UNLOAD:
        gWorld.GetPlayer(theManager->mUnitClassMedia[(size_t)inA].mPlayer)->GetUpgrade(theManager->mUnitClassMedia[(size_t)inA].mUnitClass)->UnloadMedia(gWorld.GetPlayer(theManager->mUnitClassMedia[(size_t)inA].mPlayer));
        return 0;
    case EE_SCENARIO_ROUND_MEDIA_TRACE:
        EEDebugTrace("Scenario:: Unloading Media for %S for player %d", gWorld.GetPlayer(theManager->mUnitClassMedia[(size_t)inA].mPlayer)->GetUpgrade(theManager->mUnitClassMedia[(size_t)inA].mUnitClass)->GetUnitClass()->GetName(),
                     theManager->mUnitClassMedia[(size_t)inA].mPlayer);
        return 0;
    case EE_SCENARIO_ROUND_MEDIA_CLEAR: theManager->mUnitClassMedia.clear();
        return 0;
    case EE_SCENARIO_ROUND_OBJECT_COUNT: return (int64_t)theManager->mObjects.size();
    case EE_SCENARIO_ROUND_OBJECT_REPLACE: theManager->mObjects[(size_t)inA]->ReplaceUnit((long)(inB >> 32), (long)(int32_t)inB);
        return 0;
    }
    return 0;
}

namespace {

template<class T> int32_t EESMListIO(EESMStream* inStream, std::vector<T*>& ioList, uint32_t inOp, uint32_t inKind,
                                     unsigned long inIndex, void* ioValue)
{
    switch (inOp) {
    case EE_SCENARIO_IO_ELEMENT_NEW: *static_cast<void**>(ioValue) = new T;
        return 0;
    case EE_SCENARIO_IO_ELEMENT_READ: return (int32_t)static_cast<T*>(ioValue)->Load(inStream->mMajor, inStream->mMinor, *inStream->mFile);
    case EE_SCENARIO_IO_ELEMENT_KEEP: ioList.push_back(static_cast<T*>(ioValue));
        return 0;
    case EE_SCENARIO_IO_ELEMENT_FREE: delete static_cast<T*>(ioValue);
        return 0;
    case EE_SCENARIO_IO_ELEMENT_SAVE: return (int32_t)ioList[inIndex]->Save(inStream->mMajor, inStream->mMinor, *inStream->mFile);
    case EE_SCENARIO_IO_ELEMENT_COUNT: *static_cast<unsigned long*>(ioValue) = ioList.size(); return 0;
    }
    return 0;
}

}   // namespace

// a loaded condition naming object 0 (it is dropped)
static bool EESMConditionNamesObjectZero(EESMCondition* inCondition)
{
    return inCondition->mType == EE_SCENARIO_SM_CONDITION_OBJECT && inCondition->mObjectIndex == 0;
}

int32_t EESMManagerIO(EESMStream* inStream, uint32_t inOp, uint32_t inSlot, unsigned long inIndex, void* ioValue)
{
    EEScenarioManager* theManager = inStream->mManager;
    FSFile& theFile = *inStream->mFile;
    switch (inOp) {   // the manager's own (manager_compose.rs element_load, messages), its media strings
    case EE_SCENARIO_IO_MEDIA: return (int32_t)theManager->mMediaStrings.Load(inStream->mMajor, inStream->mMinor, theFile);
    case EE_SCENARIO_IO_MEDIA_SAVE: return (int32_t)theManager->mMediaStrings.Save(inStream->mMajor, inStream->mMinor, theFile);
    case EE_SCENARIO_IO_LOADING_SCENARIO: return GetIsLoadingScenario();
    case EE_SCENARIO_IO_CONDITION_OBJECT_ZERO: return EESMConditionNamesObjectZero(static_cast<EESMCondition*>(ioValue));
    case EE_SCENARIO_IO_MESSAGES_COUNT: *static_cast<unsigned long*>(ioValue) = theManager->mMessages.size();
        return 0;
    case EE_SCENARIO_IO_MESSAGES_RESIZE: theManager->mMessages.resize(*static_cast<unsigned long*>(ioValue));
        return 0;
    case EE_SCENARIO_IO_MESSAGE_LOAD: return (int32_t)theManager->mMessages[inIndex].Load(inStream->mMajor, inStream->mMinor, theFile);
    case EE_SCENARIO_IO_MESSAGE_SAVE: return (int32_t)theManager->mMessages[inIndex].Save(inStream->mMajor, inStream->mMinor, theFile);
    }
    switch (inSlot) {
    case EE_SCENARIO_ELEMENT_TRIGGERS: return EESMListIO(inStream, theManager->mTriggers, inOp, inSlot, inIndex, ioValue);
    case EE_SCENARIO_ELEMENT_CONDITIONS: return EESMListIO(inStream, theManager->mConditions, inOp, inSlot, inIndex, ioValue);
    case EE_SCENARIO_ELEMENT_EFFECTS: return EESMListIO(inStream, theManager->mEffects, inOp, inSlot, inIndex, ioValue);
    case EE_SCENARIO_ELEMENT_OBJECTS: return EESMListIO(inStream, theManager->mObjects, inOp, inSlot, inIndex, ioValue);
    case EE_SCENARIO_ELEMENT_AREAS: return EESMListIO(inStream, theManager->mAreas, inOp, inSlot, inIndex, ioValue);
    case EE_SCENARIO_ELEMENT_PENDING: return EESMListIO(inStream, theManager->mPendingEffects, inOp, inSlot, inIndex, ioValue);
    }
    return 0;
}

// ------------------------------------------------------------------------------------------------ the lists
// The editor's list operations, the name lists and the id searches are ee_scenario lists.rs (with the index upkeep
// each change makes: the Renumber/Remap broadcasts over every element, the elements' own and EERemapID); the vectors
// and elements stay here, reached by operation (EESMListOp)

namespace {
thread_local UWideString sSMListText;   // a resource string read for the lists (the original's local)

unsigned long& EESMListID(EESMObject* inObject) { return inObject->mL64; }
template<class T> unsigned long& EESMListID(T* inElement) { return inElement->mID; }
void EESMListSetName(EESMObject* inObject, const char* inName) { inObject->SetName(inName); }
template<class T> void EESMListSetName(T* inElement, const char* inName) { inElement->mName = inName; }
void* EESMListFields(void*) { return NULL; }
void* EESMListFields(EeScenarioConditionFields* inFields) { return inFields; }
void* EESMListFields(EeScenarioEffectFields* inFields) { return inFields; }
void* EESMListFields(EeScenarioObjectFields* inFields) { return inFields; }

// One list's operations (EE_SCENARIO_LIST_OP_*)
template<class T> void* EESMListEdit(std::vector<T*>& ioList, uint32_t inOp, size_t inIndex, void* inElement, const char* inText)
{
    T* theElement = static_cast<T*>(inElement);
    switch (inOp) {
    case EE_SCENARIO_LIST_OP_COUNT: return (void*)(uintptr_t)ioList.size();
    case EE_SCENARIO_LIST_OP_AT: return inIndex < ioList.size() ? ioList[inIndex] : NULL;
    case EE_SCENARIO_LIST_OP_SET: ioList[inIndex] = theElement; break;
    case EE_SCENARIO_LIST_OP_INSERT: ioList.insert(ioList.begin() + inIndex, theElement); break;
    case EE_SCENARIO_LIST_OP_ERASE: ioList.erase(ioList.begin() + inIndex); break;
    case EE_SCENARIO_LIST_OP_PUSH: ioList.push_back(theElement); break;
    case EE_SCENARIO_LIST_OP_CREATE: return new T;
    case EE_SCENARIO_LIST_OP_COPY: theElement->Copy(*ioList[inIndex]); break;
    case EE_SCENARIO_LIST_OP_DESTROY: delete theElement; break;
    case EE_SCENARIO_LIST_OP_NAME: return (void*)(const char*)theElement->mName;
    case EE_SCENARIO_LIST_OP_SET_NAME: EESMListSetName(theElement, inText); break;
    case EE_SCENARIO_LIST_OP_ID: return (void*)(uintptr_t)EESMListID(theElement);
    case EE_SCENARIO_LIST_OP_SET_ID: EESMListID(theElement) = (unsigned long)inIndex; break;
    case EE_SCENARIO_LIST_OP_FIELDS: return EESMListFields(theElement);
    }
    return NULL;
}

}   // namespace

// (inContext the list host's context: the manager, the name list out)
extern "C" void* ee_scenariocpp_list_op(EeScenarioListContext* inContext, uint32_t inOp, uint32_t inList, uintptr_t inIndex, void* inElement, const char* inText)
{
    EEScenarioManager* m = static_cast<EEScenarioManager*>(inContext->manager);
    switch (inOp) {
    case EE_SCENARIO_LIST_OP_OBJECT_COUNT: return (void*)(uintptr_t)static_cast<EESMEffect*>(inElement)->mObjects.size();
    case EE_SCENARIO_LIST_OP_OBJECTS: return static_cast<EESMEffect*>(inElement)->mObjects.data();
    case EE_SCENARIO_LIST_OP_ENTRY_COUNT:
        return (void*)(uintptr_t)(inList ? static_cast<EESMTrigger*>(inElement)->mEffects.size() : static_cast<EESMTrigger*>(inElement)->mConditions.size());
    case EE_SCENARIO_LIST_OP_ENTRY:
        return inList ? (void*)&static_cast<EESMTrigger*>(inElement)->mEffects[inIndex]->mEffectIndex : (void*)&static_cast<EESMTrigger*>(inElement)->mConditions[inIndex]->mValue;
    case EE_SCENARIO_LIST_OP_RESOURCE: gResource->GetString((unsigned long)inIndex, sSMListText);
        return NULL;
    case EE_SCENARIO_LIST_OP_TEXT: return (void*)(const char*)sSMListText;
    case EE_SCENARIO_LIST_OP_MEDIA: gWorld.GetPlayer(inList)->mUnitClassUpgrades[inIndex]->LoadMedia(gWorld.GetPlayer(inList), 0x7f);
        return NULL;
    case EE_SCENARIO_LIST_OP_MEDIA_KEEP: m->mUnitClassMedia.push_back({(long)inList, (long)inIndex});
        return NULL;
    case EE_SCENARIO_LIST_OP_ANCHOR: static_cast<EESMArea*>(inElement)->SetAnchor(U2DPoint<long>((long)(int32_t)inList, (long)(intptr_t)inIndex)); return NULL;
    case EE_SCENARIO_LIST_OP_OUT_NAME: static_cast<std::vector<UWideString>*>(inContext->names)->push_back(UWideString(inText)); return NULL;
    }
    switch (inList) {
    case EE_SCENARIO_LIST_TRIGGERS: return EESMListEdit(m->mTriggers, inOp, inIndex, inElement, inText);
    case EE_SCENARIO_LIST_CONDITIONS: return EESMListEdit(m->mConditions, inOp, inIndex, inElement, inText);
    case EE_SCENARIO_LIST_EFFECTS: return EESMListEdit(m->mEffects, inOp, inIndex, inElement, inText);
    case EE_SCENARIO_LIST_OBJECTS: return EESMListEdit(m->mObjects, inOp, inIndex, inElement, inText);
    case EE_SCENARIO_LIST_AREAS: return EESMListEdit(m->mAreas, inOp, inIndex, inElement, inText);
    case EE_SCENARIO_LIST_PENDING: return EESMListEdit(m->mPendingEffects, inOp, inIndex, inElement, inText);
    }
    return NULL;
}

// ------------------------------------------------------------------------------------------------ the text file
// The trigger text file of the instructions tab (EESEIAExport, EESEIAImport) is ee_scenario text.rs: ExportText
// 0x1b23dc, ImportTriggerText 0x1b3ae9 with ValidateText 0x1b52bb, ImportText 0x1b4a95 and the line parsers
// (ParseConditionID 0x1b463b, ParseEffectID 0x1b46bf, ParsePlayerName 0x1b4796). The elements' texts, the players'
// names, the media strings' sections, the file and the language's error formats stay here, reached by operation
// (EESMTextOp)

namespace {
thread_local char sSMTextBuffer[0x200];   // a read line (the original's local)
thread_local UWideString sSMTextFormat;   // an import error's format and message (text.rs HostText::error)
thread_local UWideString sSMTextMessage;

// an element's text by slot (EE_SCENARIO_TEXT_*: an effect's three, a condition's chat text)
UWideString& EESMText(void* inElement, uint32_t inSlot)
{
    EESMEffect* theEffect = static_cast<EESMEffect*>(inElement);
    switch (inSlot) {
    case EE_SCENARIO_TEXT_DESCRIPTION: return theEffect->mDescription;
    case EE_SCENARIO_TEXT_MESSAGE: return theEffect->mMessage;
    case EE_SCENARIO_TEXT_NEW_NAME: return theEffect->mNewName;
    }
    return static_cast<EESMCondition*>(inElement)->mChatText;
}

}   // namespace

// (inContext the text host's context: the manager, the file)
extern "C" void* ee_scenariocpp_text_op(EeScenarioTextContext* inContext, uint32_t inOp, uint32_t inSlot, long inValue, void* inElement,
                                       const char* inText, const char* inText2)
{
    EEScenarioManager* m = static_cast<EEScenarioManager*>(inContext->manager);
    FILE* theFile = *static_cast<FSFileSpec*>(inContext->file);
    EEPlayer* thePlayer;
    switch (inOp) {
    case EE_SCENARIO_TEXT_OP_GET: return (void*)(const char*)EESMText(inElement, inSlot);
    case EE_SCENARIO_TEXT_OP_SET: EESMText(inElement, inSlot) = inText; break;
    case EE_SCENARIO_TEXT_OP_PLAYER_NAME: thePlayer = gWorld.GetPlayer(inValue); return thePlayer != NULL ? (void*)(const char*)thePlayer->mName : NULL;
    case EE_SCENARIO_TEXT_OP_SET_PLAYER_NAME: gWorld.GetPlayer(inValue)->mName = inText; break;
    case EE_SCENARIO_TEXT_OP_WRITE: return fprintf(theFile, "%s", inText) < 0 ? NULL : inContext;
    case EE_SCENARIO_TEXT_OP_EOF: return feof(theFile) ? inContext : NULL;
    case EE_SCENARIO_TEXT_OP_READ: return fgets(sSMTextBuffer, sizeof(sSMTextBuffer), theFile);
    case EE_SCENARIO_TEXT_OP_CLEAR_ERRORS: m->mImportErrors.clear(); break;
    case EE_SCENARIO_TEXT_OP_ERROR_FORMAT: gResource->GetString((unsigned long)inValue, sSMTextFormat);
        break;
    case EE_SCENARIO_TEXT_OP_ERROR_PRINT_ID: sprintf(sSMTextMessage, sSMTextFormat, inValue, inText);
        break;
    case EE_SCENARIO_TEXT_OP_ERROR_PRINT_TEXTS: sprintf(sSMTextMessage, sSMTextFormat, inText, inText2);
        break;
    case EE_SCENARIO_TEXT_OP_ERROR_PUSH: m->mImportErrors.push_back(sSMTextMessage);
        break;
    case EE_SCENARIO_TEXT_OP_MEDIA: return (void*)(const char*)m->mMediaStrings.GetSection(inSlot);
    case EE_SCENARIO_TEXT_OP_SET_MEDIA: m->mMediaStrings.GetSection(inSlot) = inText; break;
    }
    return NULL;
}

// ==== EESMEffect.cpp ==============================================================================================
// C:\EEX\Empire Earth\Scenario Manager\EESMEffect.cpp (file name inferred: no __FILE__): the scenario trigger
// effects, 0x1bb5a5..0x1c1ca9 plus the inline and template COMDATs after them. Unit flags: the exe module set.
// Reset's and Copy's single statements (effect_copy.rs EE_SCENARIO_EC_*): the texts by number, the record, the objects
extern UWideString EESMEffect::* const kSMETexts[EE_SCENARIO_EC_TEXTS];   // (EEScenarioHost.cpp reads it)
UWideString EESMEffect::* const kSMETexts[EE_SCENARIO_EC_TEXTS] = {&EESMEffect::mName, &EESMEffect::mText, &EESMEffect::mMessage, &EESMEffect::mS64, &EESMEffect::mS78, &EESMEffect::mNewName, &EESMEffect::mFileName, &EESMEffect::mDescription};
EESMEffect* SMEEffectOf(void* inEffect) { return static_cast<EESMEffect*>(inEffect); }
const EESMEffect* SMEEffectOf(const void* inEffect) { return static_cast<const EESMEffect*>(inEffect); }
extern "C" int64_t ee_scenariocpp_effect(uint32_t inOp, void* a, const void* b, int64_t k)
{
    switch (inOp) {
    case EE_SCENARIO_EC_TEXT_CLEAR: SMEEffectOf(a)->*kSMETexts[k] = "";
        return 0;
    case EE_SCENARIO_EC_TEXT_COPY: SMEEffectOf(a)->*kSMETexts[k] = SMEEffectOf(b)->*kSMETexts[k];
        return 0;
    case EE_SCENARIO_EC_FIELDS: return (int64_t)(intptr_t)static_cast<EeScenarioEffectFields*>(SMEEffectOf(a));
    case EE_SCENARIO_EC_OBJECTS_CLEAR: SMEEffectOf(a)->mObjects.clear();
        return 0;
    case EE_SCENARIO_EC_OBJECTS_COPY: SMEEffectOf(a)->mObjects = SMEEffectOf(b)->mObjects;
        return 0;
    }
    return 0;
}

#include "lle/GETerrainMesh.h"
#include "ee/EEMap.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EESoundObject.h"

#include "ee/EEGraphicEffect.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEMiniMap.h"
#include "lle/UIFormManager.h"
#include "ee/EEUISCIFormManager.h"
#include "ee/EECalamityClass.h"

extern char gEmptyString[];                 // 0x4e5b98 (pooled "")

#include "ee/EEUnitBehavior.h"

#include "ee/EEHerd.h"
#include "rust/base/math.h"
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/scenario.h"
#include "rust/sim/units.h"
#include "rust/sim/tech.h"

// what one effect's run keeps between its world calls (entry.rs makes and frees it: EE_SCENARIO_WORLD_RUN_*) (ee_scenario effect.rs, effect_ai.rs, task.rs): the
// calamity point and class, the units a calamity found in an area, the graphic effect, the expanded message, the
// camera move's points, the AI's location, task, strategy, requirement and unit ids, the task effects' group, goal,
// load and rejected lists, calamity technologies, and the placement's location, transformation, roll and pitch
// (each as the original's local, so what one player's or unit's pass leaves the next starts from)
// (the points and transformations: the Rust record EeScenarioRunState, its second base, ee_scenario run_state.rs)
struct EESMEffectRun : EESMHostContext, EeScenarioRunState {
    explicit EESMEffectRun(EESMEffect* inEffect) : EESMHostContext(), EeScenarioRunState(ee_scenario_run_state_new()),
        mCalamity(NULL), mGraphic(NULL), mGroup(NULL), mGoal(NULL) { this->mEffect = inEffect; }
    EECalamityClass* mCalamity;
    std::vector<EEUnit*> mSeen;
    EEGraphicEffect* mGraphic;
    UWideString mText;
    EEActiveGroup* mGroup;
    EEUGRust* mGoal;
    std::vector<EEComplexUnit*> mLoad;
    std::vector<EEComplexUnit*> mRejected;
    std::vector<long> mNodeIDs;
    std::vector<long> mCalamities;
    // the single statements' objects (world_compose.rs): the group's searches, the group's and a unit's new goal,
    // the unit a kill holds, the facing's transformation and point, the town patrol's town, group and
    // target, the calamity's tile walk, the weather's tiles
    EEComplexUnit* mFound[2] = {NULL, NULL};
    EEUGRust* mGroupGoal = NULL;
    EEUGRust* mUnitGoal = NULL;
    EEUnit* mHeld = NULL;
    EETown* mTown = NULL;
    EEPPatrolGroup* mPatrol = NULL;
    EEComplexUnit* mPatrolTarget = NULL;
    EEMapTile* mMapTile = NULL;
    RTSTileUnitNode* mNode = NULL;
    std::vector<U2DPoint<long> > mTiles;
    // Create Units' (on its own run, ee_scenario entry.rs): the units it made, its placement (one for the loop, as the
    // original's: a placement may answer true without writing it), its wall pieces and its transformation
    std::vector<unsigned long> mCreatedUnits;
    std::vector<EEUnit*> mWallPieces;
};
static_assert(offsetof(EESMEffectRun, mPoint) == sizeof(EESMHostContext), "run_state.rs: the values after the host context");

namespace {

EEUnit* SMEUnit(int64_t inID) { return gWorld.GetUnit((unsigned long)inID); }
EEUnit* SMEUnitOrNull(int64_t inID) { return inID < 0 ? NULL : gWorld.GetUnit((unsigned long)inID); }
EEComplexUnit* SMEComplex(int64_t inID) { return gWorld.GetUnit((unsigned long)inID)->mComplexUnit; }
EEPlayer* SMEPlayer(int64_t inIndex) { return gWorld.GetPlayer((unsigned long)inIndex); }
EEComputerPlayer* SMEComputer(int64_t inIndex) { return dynamic_cast<EEComputerPlayer*>(SMEPlayer(inIndex)); }
int64_t SMEPackTile(const U2DPoint<long>& inTile) { return ee_scenario_pack_xy(inTile.GetX(), inTile.GetY()); }
int64_t SMEID(EEUnit* inUnit) { return inUnit != NULL ? (int64_t)(uint32_t)inUnit->mUnitID : -1; }
int64_t SMEPtr(const void* inObject) { return (int64_t)(intptr_t)inObject; }
// a run's value as its GE class (the class derives from the Rust record's field type)
template<class T, class R> T& SMEGe(R& inValue) { return static_cast<T&>(inValue); }

// the campaign's sound folder ("" outside a campaign)
UString SMESoundPath()
{
    UString thePath;
    if (gWorld.mGameOptions.mCampaignName.GetLength() > 0 && gWorld.mGameOptions.mCampaignChecksum > 0)
        thePath = gU52A280;
    else
        thePath = gEmptyString;
    return thePath;
}

}   // namespace

// a class attribute's and Set AI Variable's world calls (ca_compose.rs, ai_store.rs EE_SCENARIO_WK_*: the Rust
// composes EE_SCENARIO_WORLD_CA_* and _AI_STORE and reads and writes the upgrade's, class's and computer player's
// records itself): one statement each, on handles
std::vector<EEHerd*> sSMEHerds;   // GetHerdsOfType's list (the original's local)
EEPlayer* SMEPlayerOf(int64_t inHandle) { return (EEPlayer*)(intptr_t)inHandle; }
EEUnitClassUpgrade* SMEUpgradeOf(int64_t inHandle) { return (EEUnitClassUpgrade*)(intptr_t)inHandle; }
EEUnitClass* SMEClassOf(int64_t inHandle) { return (EEUnitClass*)(intptr_t)inHandle; }
EEUnit* SMEUnitOf(int64_t inHandle) { return (EEUnit*)(intptr_t)inHandle; }
extern "C" int64_t ee_scenariocpp_world_class(void*, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WK_CAPTURE:   // TEST ONLY: SMCU (ee/EEScenarioCapture.h)
        ee_scenario_en_cap_unit_change(1, (const long*)(intptr_t)a[0], NULL, SMEPlayerOf(a[1]), SMEUpgradeOf(a[2]), (unsigned int)a[3]);
        return 0;
    case EE_SCENARIO_WK_EFFECT_NEW: return SMEPtr(new EESMEffect);
    case EE_SCENARIO_WK_EFFECT_ADD:
        ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_ADD_PENDING, &(*(EESMEffect*)(intptr_t)a[0]), 0, 0);
        return 0;
    case EE_SCENARIO_WK_EFFECT_FREE:
        delete (EESMEffect*)(intptr_t)a[0];
        return 0;
    case EE_SCENARIO_WK_SET_RANGE:
        SMEUpgradeOf(a[0])->SetRange(ee_scenario_bits_f32(a[1]));
        return 0;
    case EE_SCENARIO_WK_SET_VELOCITY:
        SMEUpgradeOf(a[0])->SetMaxVelocity(ee_scenario_bits_f32(a[1]));
        return 0;
    case EE_SCENARIO_WK_SIGHT_OFF:
        SMEUnitOf(a[0])->mComplexUnit->SightOffHere();
        return 0;
    case EE_SCENARIO_WK_SIGHT_ON:
        SMEUnitOf(a[0])->SightOnHere();
        return 0;
    case EE_SCENARIO_WK_HERDS_CLEAR:
        sSMEHerds.clear();
        return 0;
    case EE_SCENARIO_WK_HERDS:
        ee_units_player_rest(SMEPlayerOf(a[0]), EE_UNITS_PLAYER_REST_HERDS_OF_TYPE, (uint64_t)(uintptr_t)&sSMEHerds, (long)a[1], 0);
        return 0;
    case EE_SCENARIO_WK_HERD_COUNT: return (int64_t)sSMEHerds.size();
    case EE_SCENARIO_WK_HERD_AT: return SMEPtr(sSMEHerds[(size_t)a[0]]);
    case EE_SCENARIO_WK_HERD_ACTIVE: return ((EEHerd*)(intptr_t)a[0])->mIsActive = a[1] != 0;
    case EE_SCENARIO_WK_AI_FIELDS: return SMEPtr(static_cast<EeCpFields*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))));
    case EE_SCENARIO_WK_AI_NEXT_ATTACK_NOW: ee_cp_pl_set_next_attack_time((uint64_t)(uintptr_t)static_cast<EEPlayer*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))), gPhysics->mGameTime); return 0;
    }
    return 0;
}

// EEChangeUnit's calls on the context's unit (ee_scenario unit_change.rs EE_SCENARIO_WORLD_CU_*): its values (the
// statements' reads), the draws and each change's statement
extern "C" int64_t ee_scenariocpp_world_cu(EESMHostContext* inContext, uint32_t inOp, const int64_t* a)
{
    EEUnit* theUnit = inContext->mUnit;
    if (inOp == EE_SCENARIO_WORLD_CU_RANDOM)
        return gPhysics->GetRandom((long)a[0], (long)a[1]);
    EEComplexUnit* theComplex = theUnit != NULL ? theUnit->GetComplexUnit() : NULL;
    long* theVariable = a[0] >= EE_SCENARIO_CU_VARIABLE && a[0] < EE_SCENARIO_CU_VARIABLE + 3
                            ? &theComplex->mUnitVariables[(size_t)(a[0] - EE_SCENARIO_CU_VARIABLE)] : NULL;
    switch (a[0]) {
    case EE_SCENARIO_CU_HIT_POINTS: theUnit->SetHitPoints((long)a[1]); break;
    case EE_SCENARIO_CU_RESOURCE_AMOUNT: theUnit->SetResourceAmount((long)a[1]); break;
    case EE_SCENARIO_CU_RESOURCE_TYPE: theUnit->SetResourceType((unsigned long)a[1]); break;
    case EE_SCENARIO_CU_FLIGHT_TIME: theComplex->SetFlightTime((long)a[1]); break;
    case EE_SCENARIO_CU_GARRISON: theComplex->AddGarrison((long)a[1], theComplex->mGarrisonPopulation); break;
    case EE_SCENARIO_CU_SCALE: theComplex->mPhysicalModel.SetScale(ee_scenario_bits_f32(a[1])); break;
    case EE_SCENARIO_CU_PAUSED:
        ee_units_cu_body(EE_UNITS_CU_DO_SET_ANIMATION, theComplex, (long)(theComplex->mAnimation), (long)(theComplex->mPhysicalModel.GetFrame()), a[1] != 0);
        break;
    case EE_SCENARIO_CU_BUILT: theComplex->SetBuilt(a[1] != 0, 1, 1); break;
    default: *theVariable = (long)a[1]; break;
    }
    return 0;
}

// Create Units' unit's single statements (world_compose.rs create_unit, EE_SCENARIO_WC_*): the context's object,
// location, created list, wall pieces and transformation; classes and units are handles the Rust hands back
extern "C" int64_t ee_scenariocpp_world_create(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WC_OBJECT_UNIT_CLASS: return SMEPtr(gWorld.GetUnit(inRun->mObject->mUnits[(unsigned long)a[0]])->GetUnitClass());
    case EE_SCENARIO_WC_FIND_PLACEMENT: return ee_scenario_en_find_placement(inRun->mObject, (unsigned long)a[0], &inRun->mCreateLocation.mX, &inRun->mCreateLocation.mY, true);
    case EE_SCENARIO_WC_PLAN_WALL:
        ee_units_uu_plan_wall(SMEGe<GE2DPoint>(inRun->mCreateLocation).mX, SMEGe<GE2DPoint>(inRun->mCreateLocation).mY, SMEGe<GE2DPoint>(inRun->mCreateLocation).mX, SMEGe<GE2DPoint>(inRun->mCreateLocation).mY, (uint64_t)a[0], (uint64_t)(uintptr_t)gWorld.GetPlayer((unsigned long)a[1]), false, 1, &inRun->mWallPieces);
        return 0;
    case EE_SCENARIO_WC_PIECES_FIRST: return SMEPtr(*inRun->mWallPieces.begin());
    case EE_SCENARIO_WC_PIECES_CLEAR: inRun->mWallPieces.clear();
        return 0;
    case EE_SCENARIO_WC_CREATE: return SMEPtr(SMEClassOf(a[0])->CreateUnit((long)SMEGe<GE2DPoint>(inRun->mCreateLocation).GetX(), (long)SMEGe<GE2DPoint>(inRun->mCreateLocation).GetY(), (long)a[1], false, NULL));
    case EE_SCENARIO_WC_SET_BUILT: SMEUnitOf(a[0])->GetComplexUnit()->SetBuilt(1, 0, 1);
        return 0;
    case EE_SCENARIO_WC_REFUEL: SMEUnitOf(a[0])->GetComplexUnit()->SetFlightTime(SMEUnitOf(a[0])->GetStats()->mFlightTime);
        return 0;
    case EE_SCENARIO_WC_REARM: SMEUnitOf(a[0])->GetComplexUnit()->SetAmmunition(SMEUnitOf(a[0])->GetUnitClass()->mAmmunition);
        return 0;
    case EE_SCENARIO_WC_T_ORIENT: SMEGe<GETransformation>(inRun->mCreateTransform).SetOrientationYPR(ee_scenario_bits_f32(a[0]), 0.0f, 0.0f);
        return 0;
    case EE_SCENARIO_WC_T_APPLY: SMEUnitOf(a[0])->GetComplexUnit()->SetTransformation(SMEGe<GETransformation>(inRun->mCreateTransform), true);
        return 0;
    case EE_SCENARIO_WC_SET_POWER: SMEUnitOf(a[0])->GetComplexUnit()->SetPower(SMEUnitOf(a[0])->GetStats()->mPower);
        return 0;
    case EE_SCENARIO_WC_PENDING: gWorld.GetPlayer((unsigned long)a[0])->AddPendingUnits(false, true);
        return 0;
    case EE_SCENARIO_WC_FLUSH: gWorld.FlushQueuedPlacements();
        return 0;
    case EE_SCENARIO_WC_PLACE_ON_GROUND: gWorld.mMap->PlaceUnitOnGround(SMEUnitOf(a[0]));
        return 0;
    case EE_SCENARIO_WC_SOUND: return SMEUnitOf(a[0])->GetStats()->mCreationSound != NULL;
    case EE_SCENARIO_WC_PUSH_CREATED: inRun->mCreatedUnits.push_back(SMEUnitOf(a[0])->GetUnitID());
        return 0;
    case EE_SCENARIO_WC_SOUND_PLAY:
        gSoundManager->Play(SMEUnitOf(a[0])->GetStats()->mCreationSound->mSampleID, SMEUnitOf(a[0])->GetStats()->mCreationSound->mVolume, 0.0f, 1.0f, false, NULL);
        return 0;
    }
    return 0;
}

// the effect run's single statements (ee_scenario world_compose.rs EE_SCENARIO_WX_*: the Rust composes the
// sequences the effects make of them)
extern "C" int64_t ee_scenariocpp_world_atom(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WX_DETACH: SMEUnit(a[0])->GetPlayer()->DetachUnitFromAI(SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_GROUP_CREATE: return SMEPtr(inRun->mGroup = EEActiveGroup::New(SMEPlayer(a[0])));
    case EE_SCENARIO_WX_GROUP_PEND: ee_units_player_groups_push(SMEPlayer(a[0])->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_REFUEL: SMEComplex(a[0])->GetComplexUnit()->SetFlightTime(SMEComplex(a[0])->GetStats()->mFlightTime);
        return 0;
    case EE_SCENARIO_WX_REARM: SMEComplex(a[0])->GetComplexUnit()->SetAmmunition(SMEComplex(a[0])->GetUnitClass()->mAmmunition);
        return 0;
    case EE_SCENARIO_WX_GROUP_FIND: return SMEPtr(inRun->mFound[0] = reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_group_get(inRun->mGroup, 4, (int64_t)(unsigned long)kUnitKindCitizen))));
    case EE_SCENARIO_WX_GROUP_FIND_NAVAL: return SMEPtr(inRun->mFound[1] = reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_group_get(inRun->mGroup, 4, (int64_t)(unsigned long)kUnitKindNavalCitizen))));
    case EE_SCENARIO_WX_FOUND: return inRun->mFound[a[0]] != NULL;
    case EE_SCENARIO_WX_FOUND_CAN_GATHER:
        return inRun->mFound[a[0]]->CanGather(SMEUnit(a[1]), SMEUnit(a[1])->GetTileX(), SMEUnit(a[1])->GetTileY(), true, false);
    case EE_SCENARIO_WX_GROUP_SPREAD_AT_UNIT: ee_units_ag_spread_around_tile((uint64_t)(uintptr_t)inRun->mGroup, (int32_t)SMEUnit(a[0])->GetTileX(), (int32_t)SMEUnit(a[0])->GetTileY(), 0);
        return 0;
    case EE_SCENARIO_WX_GROUP_SPREAD_AROUND: ee_units_ag_spread_around_unit((uint64_t)(uintptr_t)inRun->mGroup, (uint64_t)(uintptr_t)SMEUnit(a[0]), (int32_t)SMEUnit(a[0])->GetTileX(), (int32_t)SMEUnit(a[0])->GetTileY()); return 0;
    case EE_SCENARIO_WX_GROUP_CLEAR_GOAL: ee_units_group_do(inRun->mGroup, 16, NULL);
        return 0;
    case EE_SCENARIO_WX_GOAL_GATHER: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewGather(SMEUnit(a[0]), NULL, true));
    case EE_SCENARIO_WX_GOAL_ATTACK: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewAttackUnit(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0)), SMEUnit(a[0]), true, false));
    case EE_SCENARIO_WX_GOAL_DROPOFF: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewGather(NULL, SMEUnit(a[0])->GetComplexUnit(), true));
    case EE_SCENARIO_WX_GOAL_TILE:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewLocation(GE2DPoint((float)(long)a[0], (float)(long)a[1]), true, true, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_GOAL_PATROL_POINT:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(SMEUnit(a[0])->GetComplexUnit()->mPatrolGroup, SMEUnit(a[0])->GetComplexUnit(), true));
    case EE_SCENARIO_WX_GOAL_PATROL_NEW: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(true));
    case EE_SCENARIO_WX_GOAL_MOVE:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewLocation(GE2DPoint(ee_scenario_bits_f32(a[0]), ee_scenario_bits_f32(a[1])), true, a[2] != 0, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_GOAL_EXPLORE: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewExplore(true));
    case EE_SCENARIO_WX_GOAL_TOWN_PATROL: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(inRun->mPatrol, inRun->mPatrolTarget, true));
    case EE_SCENARIO_WX_GROUP_SET_GOAL: ee_units_group_set_goal(inRun->mGroup, static_cast<EEUnitGoal*>(inRun->mGroupGoal), false);
        return 0;
    case EE_SCENARIO_WX_GROUP_ACTION: return inRun->mGroup->mFields.mAction = (long)a[0];
    case EE_SCENARIO_WX_GROUP_PLAN: ee_units_ag_plan((uint64_t)(uintptr_t)inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_UGOAL_HEAL: return SMEPtr(inRun->mUnitGoal = EEUGRust::NewHealUnit(SMEComplex(a[0]), true));
    case EE_SCENARIO_WX_UGOAL_LOCATION:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(GE2DPoint(ee_scenario_bits_f32(a[0]), ee_scenario_bits_f32(a[1])), true, a[2] != 0, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_UGOAL_CAST:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewCastCalamity(SMEComplex(a[0]), SMEUnitOrNull(a[1]), (long)a[2], (long)a[3], inRun->mCalamities[(size_t)a[4]], true));
    case EE_SCENARIO_WX_UGOAL_UNLOAD:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewUnloadTransport(SMEComplex(a[0]), (long)ee_scenario_bits_f32(a[1]), (long)ee_scenario_bits_f32(a[2]), true));
    case EE_SCENARIO_WX_UGOAL_POINT:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(ee_scenario_bits_f32(a[0]), ee_scenario_bits_f32(a[1]), 0.0f, true, true, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_UGOAL_FACE:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(&GE3DPoint(SMEComplex(a[0])->mPhysicalModel.GetLocation()), true, true, true, ee_scenario_bits_f32(a[1]), false, false));
    case EE_SCENARIO_WX_UNIT_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)SMEComplex(a[0]), (uint64_t)(uintptr_t)inRun->mUnitGoal, 0, (int32_t)0);
        return 0;
    case EE_SCENARIO_WX_UGOAL_CAN_UNLOAD: return inRun->mUnitGoal->CanUnloadAtDestination();
    case EE_SCENARIO_WX_UGOAL_DELETE: delete inRun->mUnitGoal;
        return 0;
    case EE_SCENARIO_WX_GOAL_CAST_GARRISON: return SMEPtr(inRun->mGoal = EELoadGarrisonGoalCast(SMEComplex(a[0])->GetGoal()));
    case EE_SCENARIO_WX_GOAL_CAST_TRANSPORT: return SMEPtr(inRun->mGoal = EELoadTransportGoalCast(SMEComplex(a[0])->GetGoal()));
    case EE_SCENARIO_WX_GOAL_ADD_LOAD: inRun->mGoal->AddLoadUnits(inRun->mLoad);
        return 0;
    case EE_SCENARIO_WX_GOAL_NEW_LOAD: return SMEPtr(inRun->mGoal = EEUGRust::NewLoad((long)a[0], SMEComplex(a[1]), inRun->mLoad, true));
    case EE_SCENARIO_WX_SET_RUN_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)SMEComplex(a[0]), (uint64_t)(uintptr_t)inRun->mGoal, 0, (int32_t)0);
        return 0;
    case EE_SCENARIO_WX_SET_RUN_GOAL_CLONE: ee_units_unit_set_goal((uint64_t)(uintptr_t)SMEComplex(a[0]), (uint64_t)(uintptr_t)(inRun->mGoal->Clone()), 0, (int32_t)0);
        return 0;
    case EE_SCENARIO_WX_GROUP_UNIT_IS_NOT: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])) != SMEUnit(a[1]);
    case EE_SCENARIO_WX_LOAD_PUSH_GROUP_UNIT: inRun->mLoad.push_back(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])));
        return 0;
    case EE_SCENARIO_WX_FILTER_LOADABLE:
        EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(SMEUnit(a[0])->GetUnitClass())->FilterLoadable(&inRun->mLoad, SMEUnit(a[0])->GetComplexUnit(), &inRun->mRejected);
        return 0;
    case EE_SCENARIO_WX_GROUP_FINISH: ee_units_group_do(inRun->mGroup, 15, NULL);
        return 0;
    case EE_SCENARIO_WX_GROUP_ADD_REJECTED: ee_units_group_do(inRun->mGroup, true ? 13 : 14, inRun->mRejected[(size_t)a[0]]);
        return 0;
    case EE_SCENARIO_WX_ORDER_REPAIR: ee_units_cu_body(EE_UNITS_CU_DO_ORDER_REPAIR, SMEComplex(a[0]), (int64_t)(uintptr_t)(SMEUnit(a[1])), 0, 0);
        return 0;
    case EE_SCENARIO_WX_ACKNOWLEDGE: ee_gamecpp_play_for_local(SMEPlayer(a[0]), static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetStats()->GetAcknowledgeSound(-1)); return 0;
    case EE_SCENARIO_WX_FIRST_TILE_X: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileX();
    case EE_SCENARIO_WX_FIRST_TILE_Y: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileY();
    case EE_SCENARIO_WX_PATROL_ADD_FIRST:
        ee_units_pg_add_point(inRun->mGroupGoal->GetPatrolGroup(), (float)static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileX(), (float)static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileY(), (uint32_t)a[0]);
        return 0;
    case EE_SCENARIO_WX_PATROL_ADD: ee_units_pg_add_point(inRun->mGroupGoal->GetPatrolGroup(), ee_scenario_bits_f32(a[1]), ee_scenario_bits_f32(a[2]), (uint32_t)a[0]);
        return 0;
    case EE_SCENARIO_WX_FIRST_ADD_PATROL: ee_units_lists_add(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetPlayer()->mLists, EE_UNITS_LISTS_PATROLS, (uint64_t)(uintptr_t)inRun->mGroupGoal->GetPatrolGroup());
        return 0;
    case EE_SCENARIO_WX_QUEUE_LOCATION:
        SMEComplex(a[0])->QueueGoal(EEUGRust::NewLocation(GE2DPoint(ee_scenario_bits_f32(a[1]), ee_scenario_bits_f32(a[2])), true, a[3] != 0, false, 0.0f, false, 0), (unsigned long)a[4]);
        return 0;
    case EE_SCENARIO_WX_QUEUE_ADD_TIME: SMEComplex(a[0])->mGoalQueues[(size_t)a[1]].AddTime((long)a[2]);
        return 0;
    case EE_SCENARIO_WX_CAL_CLEAR: inRun->mCalamities.clear();
        return 0;
    case EE_SCENARIO_WX_NODE_IDS: ee_gamecpp_tech_node_ids(SMEPlayer(a[0])->GetTechTree(), true, 0, &inRun->mNodeIDs);
        return 0;
    case EE_SCENARIO_WX_NODE_COUNT: return (int64_t)inRun->mNodeIDs.size();
    case EE_SCENARIO_WX_NODE_CALAMITY: return (int64_t)SMEPlayer(a[0])->GetTechTree()->Get(inRun->mNodeIDs[(size_t)a[1]])->mData->mCalamity;
    case EE_SCENARIO_WX_NODE_AVAILABLE: return SMEPlayer(a[0])->GetTechTree()->Get(inRun->mNodeIDs[(size_t)a[1]])->GetIsAvailable();
    case EE_SCENARIO_WX_CAL_PUSH: inRun->mCalamities.push_back(inRun->mNodeIDs[(size_t)a[0]]);
        return 0;
    case EE_SCENARIO_WX_CAL_COUNT: return (int64_t)inRun->mCalamities.size();
    case EE_SCENARIO_WX_CAL_CONTAINS:
        return SMEPlayer(a[1])->GetTechTree()->Get(inRun->mCalamities[(size_t)a[2]])->Contains(SMEComplex(a[0])->GetUnitClass()->GetUnitType());
    case EE_SCENARIO_WX_CAL_HAS: return inRun->mCalamity != NULL;
    case EE_SCENARIO_WX_CAL_KIND: return (int64_t)(long)ee_calamity_class_target_kind((int32_t)inRun->mCalamity->mClassEnum);
    case EE_SCENARIO_WX_CAL_IS_VALID_TARGET: return ee_gamecpp_calamity_class_valid_target(inRun->mCalamity, SMEComplex(a[0]), SMEUnit(a[1]));
    case EE_SCENARIO_WX_CAL_IS_VALID_LOCATION: return ee_gamecpp_calamity_class_valid_location(inRun->mCalamity, SMEComplex(a[0]), (long)a[1], (long)a[2]);
    case EE_SCENARIO_WX_OBJECT_EVALUATE: return ee_scenario_en_object_evaluate(gWorld.mScenarioManager->GetScenarioObject((unsigned long)a[0]), false);
    case EE_SCENARIO_WX_HOLD: return SMEPtr(inRun->mHeld = SMEUnit(a[0]));
    case EE_SCENARIO_WX_HELD_KILL: inRun->mHeld->Kill(a[0] != 0, false, false);
        return 0;
    case EE_SCENARIO_WX_HELD_ON_NODE: return inRun->mHeld->mTileNode != NULL;
    case EE_SCENARIO_WX_HELD_PLAYER_KILL: ee_rts_player_kill_unit(inRun->mHeld->GetPlayer(), static_cast<RTSUnit*>(inRun->mHeld), false);
        return 0;
    case EE_SCENARIO_WX_FACE_ORIENT: SMEGe<GETransformation>(inRun->mFace).SetOrientationYPR(ee_scenario_bits_f32(a[0]), ee_scenario_bits_f32(a[1]), ee_scenario_bits_f32(a[2]));
        return 0;
    case EE_SCENARIO_WX_FACE_APPLY: SMEComplex(a[0])->SetTransformation(SMEGe<GETransformation>(inRun->mFace), true);
        return 0;
    case EE_SCENARIO_WX_PLACE_ON_GROUND: SMEComplex(a[0])->PlaceOnGround(SMEGe<GE3DPoint>(inRun->mFacePoint));
        return 0;
    case EE_SCENARIO_WX_MAIN_FORM: return gUIManager->GetMainGameForm() != NULL;
    case EE_SCENARIO_WX_REFRESH_GROUP: return gUIManager->GetMainGameForm()->mRefreshGroup = true;
    case EE_SCENARIO_WX_UNIT_GROUP_CREATE: return SMEPtr(inRun->mGroup = EEActiveGroup::New(SMEComplex(a[0])->mPlayer));
    case EE_SCENARIO_WX_UNIT_GROUP_PEND: ee_units_player_groups_push(SMEComplex(a[0])->mPlayer->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_GROUP_ADD_COMPLEX: ee_units_group_do(inRun->mGroup, true ? 13 : 14, SMEComplex(a[0]));
        return 0;
    case EE_SCENARIO_WX_GATE_SECOND:
        return SMEPtr(EEUnitClassOfKind<EE_CLASS_KIND_GATE>(SMEComplex(a[0])->GetUnitClass())->GetSecondPart(SMEComplex(a[0])));
    case EE_SCENARIO_WX_GATE_FOURTH:
        return SMEPtr(EEUnitClassOfKind<EE_CLASS_KIND_GATE>(SMEComplex(a[0])->GetUnitClass())->GetFourthPart(SMEComplex(a[0])));
    case EE_SCENARIO_WX_TOWN_FIND: return SMEPtr(inRun->mTown = SMEComplex(a[0])->FindNearestTown());
    case EE_SCENARIO_WX_TOWN_PATROL: return SMEPtr(inRun->mPatrol = inRun->mTown->mPatrolGroup);
    case EE_SCENARIO_WX_PATROL_NEAREST:
        return SMEPtr(inRun->mPatrolTarget = static_cast<EEComplexUnit*>(ee_units_pg_nearest(inRun->mPatrol, SMEComplex(a[0])->GetTileX(), SMEComplex(a[0])->GetTileY())));
    case EE_SCENARIO_WX_BEHAVIOR_IS: return SMEComplex(a[0])->mBehavior == EEUnitBehavior::sTable[(size_t)a[1]];
    case EE_SCENARIO_WX_SET_BEHAVIOR: return SMEPtr(SMEComplex(a[0])->mBehavior = EEUnitBehavior::sTable[(size_t)a[1]]);
    case EE_SCENARIO_WX_SET_GAME_RESULT: SMEPlayer(a[0])->SetGameResult((unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WX_REMOVE_PLAYER: gWorld.RemovePlayerFromGame(a[0] != 0, (unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WX_FADE_IN: gGraphics->PostFadeIn(3000);
        return 0;
    case EE_SCENARIO_WX_FADE_OUT: gGraphics->PostFadeOut(3000);
        return 0;
    case EE_SCENARIO_WX_TECH_REPLACE_QUEUED:
        EEReplaceQueuedTechnology(SMEPlayer(a[0]), gUnitClassTable[SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mData->mUnitClass], 100000);
        return 0;
    case EE_SCENARIO_WX_MINIMAP_REDRAW: ee_gamecpp_minimap_redraw(gMiniMap);
        return 0;
    case EE_SCENARIO_WX_CIV_ADD: SMEPlayer(a[0])->mCivilization.AddPoints((long)a[1]);
        return 0;
    case EE_SCENARIO_WX_CIV_BLINK: ee_screens_cb_set_blinking(true);
        return 0;
    case EE_SCENARIO_WX_TRUMPETS: return EESoundObject::Get(kSoundTrumpets) != NULL;
    case EE_SCENARIO_WX_TRUMPETS_PLAY: EESoundObject::Get(kSoundTrumpets)->Play();
        return 0;
    case EE_SCENARIO_WX_MAP_TILE: return SMEPtr(inRun->mMapTile = gWorld.mMap->GetTile((long)a[0], (long)a[1]));
    case EE_SCENARIO_WX_NODE_FIRST: return SMEPtr(inRun->mNode = inRun->mMapTile->mUnits);
    case EE_SCENARIO_WX_NODE_NEXT: return SMEPtr(inRun->mNode = inRun->mNode->mNext);
    case EE_SCENARIO_WX_NODE_NO_UNIT: return inRun->mNode->mUnit == NULL;
    case EE_SCENARIO_WX_NODE_SEEN: return std::find(inRun->mSeen.begin(), inRun->mSeen.end(), inRun->mNode->mUnit) != inRun->mSeen.end();
    case EE_SCENARIO_WX_NODE_REFUSED:
        return inRun->mCalamity->CanCastAt(NULL, SMEGe<GE3DPoint>(inRun->mPoint), inRun->mNode->mUnit->mTileX, inRun->mNode->mUnit->mTileY, true, inRun->mNode->mUnit) != 0;
    case EE_SCENARIO_WX_NODE_CREATE:
        USingleton<EECalamityManager>::GetInstance()->CreateUnitCalamity((unsigned long)a[0], -1, inRun->mNode->mUnit->GetUnitID(), 0);
        return 0;
    case EE_SCENARIO_WX_NODE_MARK: inRun->mSeen.push_back(inRun->mNode->mUnit);
        return 0;
    case EE_SCENARIO_WX_GFX_GET: return SMEPtr(static_cast<EeDataGraphicEffectFields*>(inRun->mGraphic = EEGraphicEffect::Get((unsigned long)a[0])));
    case EE_SCENARIO_WX_GFX_LOAD: inRun->mGraphic->Load(false);
        return 0;
    case EE_SCENARIO_WX_TILES_CLEAR: inRun->mTiles.clear();
        return 0;
    case EE_SCENARIO_WX_TILES_PUSH: inRun->mTiles.push_back(U2DPoint<long>((long)a[0], (long)a[1]));
        return 0;
    case EE_SCENARIO_WX_WEATHER_CREATE: gWorld.mEffectManager->CreateWeatherEffect(inRun->mTiles, inRun->mGraphic, NULL);
        return 0;
    case EE_SCENARIO_WX_PLACED_CREATE: gWorld.mEffectManager->CreatePlacedEffect(SMEGe<GE3DPoint>(inRun->mPoint), inRun->mGraphic, NULL);
        return 0;
    case EE_SCENARIO_WX_ENV_SET: ee_gamecpp_env_set_enabled(gWorld.mEnvironmentManager, a[0] != 0);
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 0: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))), a[1] != 0);
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 1: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mIsCheating = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 2: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanAttack = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 3: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanDefend = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 4: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanBuild = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 5: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanExplore = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 6: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mIgnoreOthers = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 7: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanGather = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_AIR: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteAirType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_LAND: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteLandType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_SEA: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteSeaType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, SMEComplex(a[0]), (long)a[1], 0, 0);
        return 0;
    case EE_SCENARIO_WX_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, SMEComplex(a[0])->GetUnitClass(), SMEComplex(a[0]), 0, 0, 0, 0.0f);
        return 0;
    case EE_SCENARIO_WX_SET_2D_FROM_T:
        SMEUnit(a[0])->GetComplexUnit()->Set2DPosition(U2DPoint<float>(SMEGe<GETransformation>(inRun->mTransformation).GetX(), SMEGe<GETransformation>(inRun->mTransformation).GetY()));
        return 0;
    case EE_SCENARIO_WX_AIRPORT_REMOVE:
        ee_units_atc_remove_airport(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mAirTraffic[SMEUnit(a[0])->GetUnitClass()->mAirTrafficType - 1], SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_AIRPORT_ADD:
        ee_units_atc_add_airport(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mAirTraffic[SMEUnit(a[0])->GetUnitClass()->mAirTrafficType - 1], SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_SELECTED_LOCALLY:
        return SMEUnit(a[0])->GetComplexUnit()->GetPlayer() == gWorld.GetCurrentPlayer() && ee_units_group_contains(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mActiveGroup, SMEUnit(a[0])->GetComplexUnit());
    case EE_SCENARIO_WX_POST_424: ee_screens_ui_post_icon_bar_once(gUserInterface);
        return 0;
    case EE_SCENARIO_WX_TAKE_OFF_MAP: ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, SMEUnit(a[0])->GetComplexUnit(), 0, 0, 0);
        return 0;
    case EE_SCENARIO_WX_OFF_MAP_INFO: return SMEPtr(ee_units_off_map_info(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>(SMEUnit(a[0])->GetComplexUnit())));
    case EE_SCENARIO_WX_OFF_MAP_REASON: return ee_units_off_map_info(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>(SMEUnit(a[0])->GetComplexUnit()))->mReason = 2;
    case EE_SCENARIO_WX_LAST_MAP_POSITION: SMEUnit(a[0])->GetComplexUnit()->mLastMapPosition = GE3DPoint(SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_TASK_FIND_PLACEMENT:
        return ee_scenario_en_find_placement(gWorld.mScenarioManager->GetScenarioObject(inRun->mEffect->mObject), (unsigned long)(SMEUnit(a[0])->GetUnitClass()->GetUnitType()), &inRun->mPlace.mX, &inRun->mPlace.mY, true);
    case EE_SCENARIO_WX_U0DC_X: return ee_scenario_f32_bits(SMEUnit(a[0])->GetComplexUnit()->mU0DC.GetX());
    case EE_SCENARIO_WX_U0DC_Y: return ee_scenario_f32_bits(SMEUnit(a[0])->GetComplexUnit()->mU0DC.GetY());
    case EE_SCENARIO_WX_PLACE_TILE: return SMEPtr(inRun->mMapTile = gWorld.mMap->GetTile((long)SMEGe<GE2DPoint>(inRun->mPlace).GetX(), (long)SMEGe<GE2DPoint>(inRun->mPlace).GetY()));
    case EE_SCENARIO_WX_PLACE_TILE_HEIGHT: return ee_scenario_f32_bits(inRun->mMapTile->GetHeight());
    case EE_SCENARIO_WX_TERRAIN_PITCH: return ee_scenario_f32_bits(inRun->mPitch = gWorld.mMap->GetTerrainPitch(SMEGe<GETransformation>(inRun->mGround)));
    case EE_SCENARIO_WX_TERRAIN_ROLL: return ee_scenario_f32_bits(inRun->mRoll = gWorld.mMap->GetTerrainRoll(SMEGe<GETransformation>(inRun->mGround)));
    case EE_SCENARIO_WX_T_ORIENT_HEADING:
        SMEGe<GETransformation>(inRun->mTransformation).SetOrientationYPR(ee_ge_um_arctan2(SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.GetLocation().mMatrix[1][0], SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.GetLocation().mMatrix[0][0]), inRun->mPitch, inRun->mRoll);
        return 0;
    case EE_SCENARIO_WX_T_APPLY: SMEUnit(a[0])->GetComplexUnit()->SetTransformation(SMEGe<GETransformation>(inRun->mTransformation), true);
        return 0;
    case EE_SCENARIO_WX_UNLOAD_CARGO:
        SMEUnit(a[0])->GetComplexUnit()->mContainer->UnloadCargoByID(SMEUnit(a[0])->GetComplexUnit()->mUnitID, SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_T_SET_LOCATION: SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.SetLocation(SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_TECH_NEEDS_MEDIA:
        return ee_gamecpp_tech_needs_unit_media(SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology), true) == true && !SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mIsUnitMediaLoaded;
    case EE_SCENARIO_WX_TECH_LOAD_MEDIA:
        SMEPlayer(a[0])->SetUnitClassMedia(SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mData->mUnitClass, 0x7f);
        return 0;
    case EE_SCENARIO_WX_CLASS_FLIES_OVER: return gUnitClassTable[a[0]]->FliesOver();
    }
    return 0;
}

// an effect run's world call (ee_scenario effect.rs EE_SCENARIO_WORLD_*): each the original's statement or
// statement sequence at its place, on the units by id, the players by index
// the effect run's text, sound, message, calamity, camera key and Change Unit statements (ee_scenario effect_text.rs
// EE_SCENARIO_WY_*: the Rust composes the sequences), on handles and the context
UWideString sSMEChat;                       // the chat box's text (the original's local)
std::vector<EEComplexUnit*> sSMEUnits;      // the garrison goal's empty unit list (the original's local)
EESMEffectRun* SMERunOf(EESMHostContext* inContext) { return static_cast<EESMEffectRun*>(inContext); }
EESMDialogMessage* SMEMessageOf(int64_t inHandle) { return (EESMDialogMessage*)(intptr_t)inHandle; }
EECameraKey* SMEKeyOf(int64_t inHandle) { return (EECameraKey*)(intptr_t)inHandle; }
extern "C" int64_t ee_scenariocpp_world_y(EESMHostContext* inContext, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WY_FLARE: SMEPlayerOf(a[0])->mEvents.AddEvent(U2DPoint<long>((long)a[1], (long)a[2]), 3, SMEPlayerOf(a[0]), -1, true);
        return 0;
    case EE_SCENARIO_WY_SOUND_LOAD: EELoadSound("Sounds\\" + SMESoundPath() + UString(inContext->mEffect->mFileName), 0x31, *(unsigned long*)(intptr_t)a[0], *(unsigned long*)(intptr_t)a[1], 0);
        return 0;
    case EE_SCENARIO_WY_SOUND_REGISTER: gSoundManager->RegisterOneShotSound((unsigned long)a[0], (unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WY_SCI_FORM: return SMEPtr(EEUISCIFormManager::Get());
    case EE_SCENARIO_WY_SECTION_CLEAR: gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) = UWideString(gEmptyString);
        return 0;
    case EE_SCENARIO_WY_SECTION_APPEND: gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) = gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) + (UWideString("\n") + inContext->mEffect->mDescription);
        return 0;
    case EE_SCENARIO_WY_SOUND_OBJECT: return SMEPtr(EESoundObject::Get((unsigned long)a[0]));
    case EE_SCENARIO_WY_SOUND_PLAY: ((EESoundObject*)(intptr_t)a[0])->Play();
        return 0;
    case EE_SCENARIO_WY_FORM_BLINK: ((EEUISCIFormManager*)(intptr_t)a[0])->SetBlinking(true);
        return 0;
    case EE_SCENARIO_WY_MSG_NEW: return SMEPtr(new EESMDialogMessage);
    case EE_SCENARIO_WY_MSG_TEXT: SMEMessageOf(a[0])->mText += SMERunOf(inContext)->mText;
        return 0;
    case EE_SCENARIO_WY_MSG_SOUND: SMEMessageOf(a[0])->mSound = (const char*)(SMESoundPath() + (const char*)inContext->mEffect->mFileName);
        return 0;
    case EE_SCENARIO_WY_MSG_ADD: gWorld.mScenarioManager->mMessages.push_back(*SMEMessageOf(a[0]));
        return 0;
    case EE_SCENARIO_WY_MSG_FREE: delete SMEMessageOf(a[0]);
        return 0;
    case EE_SCENARIO_WY_CHAT_LOG: gUserInterface->AddChatLogEntry(GEColor(), UWideString(), SMERunOf(inContext)->mText, (unsigned long)a[0], 1);
        return 0;
    case EE_SCENARIO_WY_CHAT_TEXT: sSMEChat = SMERunOf(inContext)->mText;
        return 0;
    case EE_SCENARIO_WY_CHAT_BOX: gUIManager->DisplayMessage(sSMEChat, 1, NULL, NULL, true);
        return 0;
    case EE_SCENARIO_WY_CAL_CLASS: return (SMERunOf(inContext)->mCalamity = USingleton<EECalamityManager>::GetInstance()->GetCalamityClass((EECalamityEnum)a[0])) != NULL;
    case EE_SCENARIO_WY_CAL_TYPE: return USingleton<EECalamityManager>::GetInstance()->GetCalamityType((EECalamityEnum)a[0], *(long*)(intptr_t)a[1]);
    case EE_SCENARIO_WY_CAL_TARGET_KIND: return (int64_t)(long)ee_calamity_class_target_kind((int32_t)SMERunOf(inContext)->mCalamity->mClassEnum);
    case EE_SCENARIO_WY_KEY_NEW: return SMEPtr(new EECameraKey);
    case EE_SCENARIO_WY_KEY_OFFSET: SMEKeyOf(a[0])->mOffset = gWorld.mCameraControl.GetEndOffset();
        return 0;
    case EE_SCENARIO_WY_KEY_FOCUS: ee_gamecpp_camera_unit_point(SMEUnitOf(a[1]), &(SMEKeyOf(a[0])->mFocus));
        return 0;
    case EE_SCENARIO_WY_KEY_TURN: gWorld.mCameraControl.GetUnitTurn(SMEUnitOf(a[1]), SMEKeyOf(a[0])->mT40);
        return 0;
    case EE_SCENARIO_WY_KEY_WAIT: SMEKeyOf(a[0])->mWait = ee_scenario_bits_f32(a[1]);
        return 0;
    case EE_SCENARIO_WY_KEY_CHANGED: return SMEKeyOf(a[0])->mChanged = a[1] != 0;
    case EE_SCENARIO_WY_KEY_RATE: SMEKeyOf(a[0])->mRate = ee_scenario_bits_f32(a[1]);
        return 0;
    case EE_SCENARIO_WY_KEY_ADD: ee_gamecpp_camera_add_key(&gWorld.mCameraControl, &(*SMEKeyOf(a[0])));
        return 0;
    case EE_SCENARIO_WY_KEY_FREE: delete SMEKeyOf(a[0]);
        return 0;
    case EE_SCENARIO_WY_CU_UNITS_CLEAR: sSMEUnits.clear();
        return 0;
    case EE_SCENARIO_WY_CU_QUEUE_GARRISON: inContext->mUnit->GetComplexUnit()->QueueGoal(EEUGRust::NewLoad(kGoalLoadGarrison, inContext->mUnit->GetComplexUnit(), sSMEUnits, false), 0);
        return 0;
    case EE_SCENARIO_WY_CU_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, inContext->mUnit->GetComplexUnit(), (long)a[0], 0, 0);
        return 0;
    case EE_SCENARIO_WY_CU_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, inContext->mUnit->GetComplexUnit()->GetUnitClass(), inContext->mUnit->GetComplexUnit(), 0, 0, 0, 0.0f);
        return 0;
    case EE_SCENARIO_WY_CU_KILL: inContext->mUnit->Kill(0, 0, 0);
        return 0;
    case EE_SCENARIO_WY_CU_RESOURCE_ZERO: inContext->mUnit->SetResourceAmount(0);
        return 0;
    case EE_SCENARIO_WY_CU_TAKEN: inContext->mUnit->GetPlayer()->UnitTaken(inContext->mUnit, false);
        return 0;
    case EE_SCENARIO_WY_CU_KILL_UNIT: ee_rts_player_kill_unit(inContext->mUnit->GetPlayer(), static_cast<RTSUnit*>(inContext->mUnit), false);
        return 0;
    }
    return 0;
}

extern "C" int64_t ee_scenariocpp_host_world(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WORLD_RUN_NEW: return SMEPtr(new EESMEffectRun((EESMEffect*)(intptr_t)a[0]));
    case EE_SCENARIO_WORLD_RUN_FREE: delete inRun; return 0;
    case EE_SCENARIO_WORLD_RUN_OBJECT: return SMEPtr(inRun->mObject = gWorld.mScenarioManager->GetScenarioObject(inRun->mEffect->mObject));
    case EE_SCENARIO_WORLD_RUN_CREATED: return (int64_t)inRun->mCreatedUnits.size();
    case EE_SCENARIO_WORLD_RUN_SET_UNITS: inRun->mObject->SetUnits(inRun->mCreatedUnits); return 0;
    // (the AI military effects' calls went with the C++ attack groups in main's stage 5: ee_scenario effect_ai.rs)
    case EE_SCENARIO_WORLD_GROUP_ADD: ee_units_group_do(inRun->mGroup, true ? 13 : 14, SMEUnit(a[0])->mComplexUnit); return 0;
    case EE_SCENARIO_WORLD_GROUP_COUNT: return (int64_t)ee_units_group_len(inRun->mGroup);
    case EE_SCENARIO_WORLD_GROUP_UNIT: return SMEID(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])));
    case EE_SCENARIO_WORLD_GROUP_FIRST: return SMEID(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0)));
    case EE_SCENARIO_WORLD_GROUP_KEEP_MOBILE: ee_units_ag_keep_mobile((uint64_t)(uintptr_t)inRun->mGroup); return 0;
    case EE_SCENARIO_WORLD_CAN_HEAL: return EECanHeal(SMEComplex(a[0]), SMEComplex(a[1]));
    case EE_SCENARIO_WORLD_LOAD_CLEAR: inRun->mLoad.clear(); return 0;
    case EE_SCENARIO_WORLD_LOAD_PUSH: inRun->mLoad.push_back(SMEComplex(a[0])); return 0;
    case EE_SCENARIO_WORLD_LOAD_COUNT: return (int64_t)inRun->mLoad.size();
    case EE_SCENARIO_WORLD_LOAD_AT: return SMEID(inRun->mLoad[(size_t)a[0]]);
    case EE_SCENARIO_WORLD_GOAL_VALID: return inRun->mGoal->IsLoadGarrisonValid();
    case EE_SCENARIO_WORLD_GOAL_DELETE: delete inRun->mGoal; return 0;
    case EE_SCENARIO_WORLD_GOAL_LOAD_TILE: return SMEPackTile(inRun->mGoal->GetLoadUnitTile());
    case EE_SCENARIO_WORLD_REJECTED_COUNT: return (int64_t)inRun->mRejected.size();
    case EE_SCENARIO_WORLD_GROUP_SPREAD: ee_units_ag_spread_around_tile((uint64_t)(uintptr_t)inRun->mGroup, (int32_t)(long)a[0], (int32_t)(long)a[1], 0); return 0;
    case EE_SCENARIO_WORLD_UPDATE_ACTIVE: ee_gamecpp_world_update_active(); return 0;
    case EE_SCENARIO_WORLD_PLAYER_IS_HUMAN: return SMEPlayer(a[0])->IsHuman();
    case EE_SCENARIO_WORLD_PLAYER_IS_COMPUTER: return SMEComputer(a[0]) != NULL;
    case EE_SCENARIO_WORLD_DIALOG_IDLE: return !gWorld.mScenarioManager->mIsShowingDialog && gWorld.mScenarioManager->mMessages.size() == 0;
    case EE_SCENARIO_WORLD_OBJECT_PICK: return ee_scenario_en_object_pick_unit_type(gWorld.mScenarioManager->GetScenarioObject((unsigned long)a[0]));

    case EE_SCENARIO_WORLD_CREATE_UNITS: ee_scenario_en_effect_create_units(inRun->mEffect); return 0;
    case EE_SCENARIO_WORLD_CLEAR_GOALS: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, SMEComplex(a[0]), (long)((unsigned long)a[1]), 0, 0); return 0;
    case EE_SCENARIO_WORLD_CLEAR_QUEUE: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, SMEComplex(a[0]), (unsigned long)a[1], 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_DELETABLE: SMEComplex(a[0])->SetIsDeletable(a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_SET_DISABLED: SMEComplex(a[0])->SetDisabled(a[1] != 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_COMMANDABLE: SMEComplex(a[0])->SetIsCommandable(a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_CONVERT: EEConvertUnit(static_cast<EEComplexUnit*>(SMEUnit(a[0])), (long)a[1], 0); return 0;
    case EE_SCENARIO_WORLD_RENAME_UNIT: SMEUnit(a[0])->GetStats()->SetName(inRun->mEffect->GetNewName()); return 0;
    case EE_SCENARIO_WORLD_RENAME_CLASS: SMEPlayer(a[0])->GetUpgrade(gUnitClassTable[a[1]]->GetUnitType())->SetName(inRun->mEffect->GetNewName()); return 0;

    case EE_SCENARIO_WORLD_COMPUTER_SET_ACTIVE: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SMEPlayer(a[0])->mComputerPlayer), a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_SET_STANCE: gWorld.SetDiplomaticStance((long)a[0], (long)a[1], (unsigned long)a[2]); return 0;
    case EE_SCENARIO_WORLD_NOTICE_TARGET: SMEPlayer(a[0])->NoticeTargetPlayer(SMEPlayer(a[1]), false); return 0;
    case EE_SCENARIO_WORLD_ADD_PENDING: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_ADD_PENDING, &(*inRun->mEffect), 0, 0); return 0;

    case EE_SCENARIO_WORLD_EXPAND_MESSAGE: inRun->mEffect->ExpandTokens(inRun->mEffect->mMessage, inRun->mText); return 0;
    case EE_SCENARIO_WORLD_DISPLAY_EMPTY: gUIManager->DisplayMessage(UWideString(), 1, NULL, NULL, true); return 0;

    case EE_SCENARIO_WORLD_SET_TIME_OF_DAY: ee_gamecpp_world_set_time_of_day(&gWorld, ee_scenario_bits_f32(a[0])); return 0;
    case EE_SCENARIO_WORLD_CAL_CAN_CAST:
        return inRun->mCalamity->CanCastAt(NULL, SMEGe<GE3DPoint>(inRun->mPoint), (long)a[0], (long)a[1], true, SMEUnitOrNull(a[2])) == 0;
    case EE_SCENARIO_WORLD_CAL_GLOBAL: USingleton<EECalamityManager>::GetInstance()->CreateGlobalCalamity((unsigned long)a[0], 0, 0); return 0;
    case EE_SCENARIO_WORLD_CAL_LOCATION:
        USingleton<EECalamityManager>::GetInstance()->CreateLocationCalamity((unsigned long)a[0], -1, (long)a[1], (long)a[2], 0);
        return 0;
    case EE_SCENARIO_WORLD_CAL_UNIT:
        USingleton<EECalamityManager>::GetInstance()->CreateUnitCalamity((unsigned long)a[0], -1, (unsigned long)a[1], 0);
        return 0;
    case EE_SCENARIO_WORLD_GFX_BETWEEN: gWorld.mEffectManager->CreateEffectBetweenUnits(SMEUnit(a[0]), SMEUnit(a[1]), inRun->mGraphic, NULL); return 0;
    case EE_SCENARIO_WORLD_GFX_UNIT: gWorld.mEffectManager->CreateUnitEffect(SMEUnit(a[0]), inRun->mGraphic, NULL, false, 0, 0); return 0;
    case EE_SCENARIO_WORLD_GFX_END: inRun->mGraphic->Unload(); return 0;
    case EE_SCENARIO_WORLD_START_CINEMATIC: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_START_CINEMATIC, NULL, 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_GAME_SPEED: gWorld.SetGameSpeed(ee_scenario_bits_f32(a[0])); return 0;
    case EE_SCENARIO_WORLD_END_CINEMATIC: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_END_CINEMATIC, NULL, 0, 0); return 0;
    case EE_SCENARIO_WORLD_TIMED_NOT_RUN: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_SET_TIMED_HAS_RUN, inRun->mEffect, 0, 0); return 0;

    case EE_SCENARIO_WORLD_CAMERA_START: gWorld.mCameraControl.StartPath(); return 0;
    case EE_SCENARIO_WORLD_CAMERA_MOVE:
        gWorld.mCameraControl.MoveTo(SMEUnitOrNull(a[0]), SMEGe<GE3DPoint>(inRun->mEnd), (a[2] & 1) != 0, (float)(long)a[3], SMEUnitOrNull(a[1]),
                         SMEGe<GE3DPoint>(inRun->mStart), (a[2] & 2) != 0, ee_scenario_bits_f32(a[4]), 0.0f, 0.0f);
        return 0;
    }
    return 0;
}

// ==== EESMObject.cpp ==============================================================================================
// C:\EEX\Empire Earth\Scenario Manager\EESMObject.cpp (file name inferred: no __FILE__): 0x1c5f73..0x1ca4ee,
// scenario objects and triggers (the trigger entries, once EESMTConditionWrapper.cpp and EESMTEffectWrapper.cpp, are
// Rust records).
// Unit flags: the exe module set.
// Creates an object named None that picks units on the map, owned by and selected by player 7, with no filters
// (the numbers: ee_scenario fields.rs object_defaults)
EESMObject::EESMObject() : EeScenarioObjectFields(ee_scenario_object_defaults()) { gResource->GetString(IDS_NONE, this->mName); }

namespace {

// a unit id handed over as 32 bits (ee_scenario objeval.rs), as the list holds it
EEUnit* SMUnit(int32_t inID) { return gWorld.GetUnit((unsigned long)(uint32_t)inID); }

}   // namespace

// Evaluate's and FindPlacement's reads, each the original's expression (objeval.rs EE_SCENARIO_READ_OBJ_* and the unit
// reads, placement.rs)
int64_t EESMObjectRead(EESMHostContext* inContext, uint32_t inOp, int32_t inA, int32_t inB, int32_t inC, int32_t inD)
{
    switch (inOp) {
    case EE_SCENARIO_READ_OBJ_UNIT_COUNT: return (int64_t)inContext->mObject->mUnits.size();
    case EE_SCENARIO_READ_OBJ_UNIT_AT: return (int64_t)(uint32_t)inContext->mObject->GetUnitAt((unsigned long)inA);
    case EE_SCENARIO_READ_OBJ_EVALUATE: return ee_scenario_en_object_evaluate(gWorld.mScenarioManager->GetScenarioObject((unsigned long)inA), inB != 0);
    case EE_SCENARIO_READ_UNIT_ATTRIBUTE:
        return inContext->mObject->GetUnitAttribute((unsigned long)inB, inC != 0, SMUnit(inA), 0, 0);
    case EE_SCENARIO_READ_UNIT_SEEN_BY: return EECombatIsSeenBy(SMUnit(inA), gWorld.mPlayers[inB], false);
    case EE_SCENARIO_READ_AREA_CONTAINS_TILE:
        return gWorld.mScenarioManager->GetArea((unsigned long)inA)->ContainsTile(U2DPoint<long>(inB, inC));
    case EE_SCENARIO_READ_OBJECT_UNIT_COUNT: return (int64_t)gWorld.mScenarioManager->GetScenarioObject((unsigned long)inA)->mUnits.size();
    case EE_SCENARIO_READ_OBJECT_UNIT_AT:
        return (int64_t)(uint32_t)gWorld.mScenarioManager->GetScenarioObject((unsigned long)inA)->mUnits[(size_t)inB];
    case EE_SCENARIO_READ_BLOCK_TAKES: return ee_units_uu_block_takes(0, inA, inB, inC, inD, inD, 0);
    case EE_SCENARIO_READ_UNIT_CAN_REACH_TILE:
        return SMUnit(inA)->mComplexUnit != NULL && SMUnit(inA)->mComplexUnit->CanReachTile(inB, inC);
    case EE_SCENARIO_READ_UNIT_IN_REACH:
        return SMUnit(inA)->mComplexUnit != NULL && SMUnit(inA)->mComplexUnit->IsInReach(SMUnit(inB));
    }
    return 0;
}

// the object reads' single statements (ee_scenario object_reads.rs EE_SCENARIO_WZ_*: the Rust composes the
// sequences of Evaluate's, FindPlacement's and the conditions' reads), on handles; through the world channel
UWideString sWZText[2];        // the chat test's two texts (the original's locals)
U2DPoint<long> sWZPoint;   // the centres' point (the original's local)
std::vector<U2DPoint<long> > sWZTiles;   // the host's tile list (the original's local)
template<class T> T* SMWzOf(int64_t inHandle) { return (T*)(intptr_t)inHandle; }
int64_t SMWzPtr(const void* inObject) { return (int64_t)(intptr_t)inObject; }
extern "C" int64_t ee_scenariocpp_world_object(EESMHostContext* inContext, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WZ_GROUP_CONTAINS: return ee_units_group_contains(SMWzOf<EEPlayer>(a[0])->mActiveGroup, SMWzOf<EEUnit>(a[1])->mComplexUnit);
    case EE_SCENARIO_WZ_AREA: return SMWzPtr(gWorld.mScenarioManager->GetArea((unsigned long)a[0]));
    case EE_SCENARIO_WZ_AREA_CONTAINS_UNIT: return ee_scenario_en_area_contains_unit(SMWzOf<EESMArea>(a[0]), SMWzOf<EEUnit>(a[1]));
    case EE_SCENARIO_WZ_FOOTPRINT_DISTANCE:
        return ee_scenario_f32_bits(EEGetFootprintDistance(static_cast<EEComplexUnit*>(SMWzOf<EEUnit>(a[0])), (long)a[1], (long)a[2], SMWzOf<long>(a[3]), SMWzOf<long>(a[4])));
    case EE_SCENARIO_WZ_NEAREST_TILE: ee_units_eu_nearest_footprint_tile(SMWzOf<EEUnit>(a[0]), SMWzOf<EEUnit>(a[1]), SMWzOf<long>(a[2]), SMWzOf<long>(a[3]));
        return 0;
    case EE_SCENARIO_WZ_CHAT_TEXT: sWZText[0] = inContext->mCondition->mChatText;
        return 0;
    case EE_SCENARIO_WZ_CHAT_LAST: sWZText[1] = gWorld.mScenarioManager->mLastChatText;
        return 0;
    case EE_SCENARIO_WZ_TEXT_LOWER: PlatMbsLwr((unsigned char*)(const char*)sWZText[a[0]]);
        return 0;
    case EE_SCENARIO_WZ_TEXT_FOUND: return sWZText[1].Find(sWZText[0], 0) != sWZText[1].GetLength();
    case EE_SCENARIO_WZ_POINT_X: return sWZPoint.mX;
    case EE_SCENARIO_WZ_POINT_Y: return sWZPoint.mY;
    case EE_SCENARIO_WZ_PREVIOUS_X: return (long)inContext->mUnit->GetComplexUnit()->mU0DC.GetX();
    case EE_SCENARIO_WZ_PREVIOUS_Y: return (long)inContext->mUnit->GetComplexUnit()->mU0DC.GetY();
    case EE_SCENARIO_WZ_TILES_CLEAR: sWZTiles.clear();
        return 0;
    case EE_SCENARIO_WZ_TILES_AREA: ee_scenario_en_area_tiles(gWorld.mScenarioManager->GetArea((unsigned long)a[0]), &sWZTiles);
        return 0;
    case EE_SCENARIO_WZ_TILES_NEAR_POINT: ee_units_uu_get_tiles_near_point(SMWzOf<const float[3]>(a[0]), ee_scenario_bits_f32(a[1]), &sWZTiles);
        return 0;
    case EE_SCENARIO_WZ_TILES_COUNT: return (int64_t)sWZTiles.size();
    case EE_SCENARIO_WZ_TILE_X: return sWZTiles[(size_t)a[0]].mX;
    case EE_SCENARIO_WZ_TILE_Y: return sWZTiles[(size_t)a[0]].mY;
    case EE_SCENARIO_WZ_CONTINENT_CENTER: gContinentManager.GetContinentCenter((unsigned short)a[0], sWZPoint);
        return 0;
    case EE_SCENARIO_WZ_TOWN_CENTER: sWZPoint = reinterpret_cast<EETown*>((uintptr_t)ee_units_lists_at(gWorld.GetPlayer((unsigned long)a[0])->mLists, EE_UNITS_LISTS_TOWNS, (unsigned long)a[1]))->GetHullCenter();
        return 0;
    case EE_SCENARIO_WZ_TILES_CONTINENT: gContinentManager.GetContinentTiles((unsigned short)a[0], sWZTiles);
        return 0;
    case EE_SCENARIO_WZ_TILES_TOWN: reinterpret_cast<EETown*>((uintptr_t)ee_units_lists_at(gWorld.GetPlayer((unsigned long)a[0])->mLists, EE_UNITS_LISTS_TOWNS, (unsigned long)a[1]))->GetTiles(sWZTiles);
        return 0;
    }
    return 0;
}

// Evaluate's changes of the object's list (objeval.rs EE_SCENARIO_WRITE_OBJ_*)
void EESMObjectWrite(EESMHostContext* inContext, uint32_t inOp, int64_t inB)
{
    std::vector<unsigned long>& theUnits = inContext->mObject->mUnits;
    switch (inOp) {
    case EE_SCENARIO_WRITE_OBJ_CLEAR: theUnits.clear(); break;
    case EE_SCENARIO_WRITE_OBJ_COPY_PARENT: gWorld.mScenarioManager->GetScenarioObject((unsigned long)inB)->GetUnits(theUnits); break;
    case EE_SCENARIO_WRITE_OBJ_ERASE: theUnits.erase(theUnits.begin() + (size_t)inB); break;
    case EE_SCENARIO_WRITE_OBJ_PUSH: theUnits.push_back((unsigned long)(uint32_t)inB); break;
    case EE_SCENARIO_WRITE_OBJ_SHUFFLE: EEAIRandomShuffle(theUnits.begin(), theUnits.end()); break;
    case EE_SCENARIO_WRITE_OBJ_TRUNCATE: theUnits.erase(theUnits.begin() + (size_t)inB, theUnits.end()); break;
    }
}

// (EEChangeUnit, the effects' unit change, is ee_scenario entry.rs ee_scenario_en_change_unit, called by path)

// ---- the trigger's members (ee_scenario trigger_members.rs: each a forward; the vectors and strings stay here, reached
// by ee_scenariocpp_trigger's single statements)

// the trigger members' single statements (trigger_members.rs EE_SCENARIO_TR_*): on trigger inTrigger, entry i, value v
extern "C" int64_t ee_scenariocpp_trigger(uint32_t inOp, EESMTrigger* t, int64_t i, int64_t v)
{
    switch (inOp) {
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_COUNT: return (int64_t)t->mConditions.size();
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_PUSH_NEW: t->mConditions.push_back(new EESMTConditionWrapper());
        return 0;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_BACK_EXISTS: return t->mConditions.back() != NULL;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_DELETE_BACK: delete t->mConditions.back();
        return 0;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_POP: t->mConditions.pop_back();
        return 0;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_DELETE_AT: delete t->mConditions[(size_t)i];
        return 0;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_ERASE: t->mConditions.erase(t->mConditions.begin() + (size_t)i);
        return 0;
    case EE_SCENARIO_TR_CONDITIONS + EE_SCENARIO_TR_AT: return (int64_t)(intptr_t)t->mConditions[(size_t)i];
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_COUNT: return (int64_t)t->mEffects.size();
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_PUSH_NEW: t->mEffects.push_back(new EESMTEffectWrapper());
        return 0;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_BACK_EXISTS: return t->mEffects.back() != NULL;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_DELETE_BACK: delete t->mEffects.back();
        return 0;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_POP: t->mEffects.pop_back();
        return 0;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_DELETE_AT: delete t->mEffects[(size_t)i];
        return 0;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_ERASE: t->mEffects.erase(t->mEffects.begin() + (size_t)i);
        return 0;
    case EE_SCENARIO_TR_EFFECTS + EE_SCENARIO_TR_AT: return (int64_t)(intptr_t)t->mEffects[(size_t)i];
    case EE_SCENARIO_TR_NAME_EMPTY: t->SetName("");
        return 0;
    case EE_SCENARIO_TR_TEXT_EMPTY: t->SetText("");
        return 0;
    case EE_SCENARIO_TR_COPY_NAME: t->mName = static_cast<EESMTrigger*>((void*)(intptr_t)i)->mName;
        return 0;
    case EE_SCENARIO_TR_COPY_TEXT: t->mText = static_cast<EESMTrigger*>((void*)(intptr_t)i)->mText;
        return 0;
    case EE_SCENARIO_TR_ADD_TIMED: ee_scenario_timed_add(gWorld.mScenarioManager->mTimedEffects, (long)i, (unsigned long)v, t->mIsInCinematic);
        return 0;
    }
    return 0;
}

// ==== EEEvent.cpp =================================================================================================
// C:\EEX\Empire Earth\Scenario Manager\EEEvent.cpp (file name inferred: no __FILE__): 0x1ca4ee..0x1cba2f,
// the data-driven events and event effects. Unit flags: the exe module set.
// The pathfinding functor of attribute 42 (its step: ee_sim scenario event.rs)
class EEUnitSetFunctorModifyPathfindingBehavior : public EEUnitSetFunctor {
public:
    EEUnitSetFunctorModifyPathfindingBehavior(EEPlayer* inPlayer, long inType, bool inEnabled)
        : mPlayer(inPlayer), mType(inType), mEnabled(inEnabled) {}
    virtual bool Execute(long inUnitType) { return ee_scenario_ev_pathfinding(this->mPlayer, this->mType, this->mEnabled, inUnitType); }
    void ForEachIn(EEUnitSet* inSet) { inSet->ForEach(this); }
    EEPlayer* mPlayer;
    long mType;
    bool mEnabled;
};

// this unit's global (ee/EEEvent.h): the switch (.data 0x4c5a84 = 1, between EESMObject's and EETechTree's data); the
// effect and event tables are ee_sim scenario event.rs'
bool gEventsEnabled = true;

// chain at 0x5ca4ee (wrapper)
//   object 0x95cf80  ctor ??0EEEvent@@QAE@XZ  dtor ??1EEEvent@@UAE@XZ
//   guarded dtor (byte ptr [0x95cf78], 1): a class static data member (statics of one class share the guard byte, one bit each) unless the ctor is guarded too (template static)
//   object bound as ?sEvents@EEEvent@@2PAV1@A

// (EEUnloadBuiltInGraphicObjects 0x1ca6d9 unloaded four graphic objects outside the media table: nothing ever set
// them, so it is gone with them; data lane round 3)

namespace {

unsigned long sEvRead = 0;   // a read's byte count (LoadEvents' theRead)
char sEvName[100];           // an event's name (read and dropped)

UWideString sEvText;         // an upgrade's new name (EE_SCENARIO_EV_NAME_TEXT)

}   // namespace

#define P(T, k) reinterpret_cast<T*>((uintptr_t)a[k])
#define R(x) (int64_t)(uintptr_t)(x)

// the events' single statements (ee_sim scenario event.rs EE_SCENARIO_EV_*: the Rust composes the effects)
extern "C" int64_t ee_scenariocpp_event(uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_EV_EVENTS_ENABLED: return gEventsEnabled;
    case EE_SCENARIO_EV_MAKE_AREA_EFFECTS:
        ee_units_cu_body(EE_UNITS_CU_DO_MAKE_AREA_EFFECTS, P(EEUnit, 0)->mComplexUnit, 0, 0, 0);
        return 0;
    case EE_SCENARIO_EV_SIGHT_OFF:
        P(EEUnit, 0)->SightOffHere();
        return 0;
    case EE_SCENARIO_EV_SIGHT_ON:
        P(EEUnit, 0)->SightOnHere();
        return 0;
    case EE_SCENARIO_EV_SET_FLIGHT:
        P(EEUnit, 0)->mComplexUnit->SetFlightTime((long)a[1]);
        return 0;
    case EE_SCENARIO_EV_SET_HIT_POINTS:
        P(EEUnit, 0)->SetHitPoints((long)a[1]);
        return 0;
    case EE_SCENARIO_EV_NODE_SET_BUTTON:
        ee_gamecpp_tech_node_set_button(P(EETechTreeNode, 0), (unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_EV_BUTTON: return R(EEButtonObject::Get((unsigned long)a[0]));
    case EE_SCENARIO_EV_SET_CLASS_BUTTON: P(EEPlayer, 0)->SetClassButton((unsigned long)a[1], P(EEButtonObject, 2)); return 0;
    case EE_SCENARIO_EV_GROUP_FIRST: return R(static_cast<EEComplexUnit*>(ee_units_group_unit(P(EEPlayer, 0)->mGroups[a[1]], 0)));
    case EE_SCENARIO_EV_UI_EXISTS: return gUserInterface != NULL;
    case EE_SCENARIO_EV_POST_REFRESH_GROUP:
        gUserInterface->PostRefreshSavedGroup(a[0]);
        return 0;
    case EE_SCENARIO_EV_POST_BACKGROUND:
        gUserInterface->PostUpdateBackgroundMedia();
        return 0;
    case EE_SCENARIO_EV_MEDIA: return R(static_cast<EEGraphicObject*>(EEMedia::Get(a[0])));
    case EE_SCENARIO_EV_UPGRADE_MODEL: return R(P(EEUnitClassUpgrade, 0)->mModel);
    case EE_SCENARIO_EV_SET_CLASS_MODEL: P(EEPlayer, 0)->SetClassModel((unsigned long)a[1], P(EEGraphicObject, 2)); return 0;
    case EE_SCENARIO_EV_SWAP_GRAPHIC: ee_units_cu_body(EE_UNITS_CU_DO_SWAP_GRAPHIC, P(EEComplexUnit, 0), (int64_t)(uintptr_t)(P(EEGraphicObject, 1)), (int64_t)(uintptr_t)(P(EEGraphicObject, 2)), 0); return 0;
    case EE_SCENARIO_EV_SOUND: return R(EESoundObject::Get(a[0]));
    case EE_SCENARIO_EV_SET_ACKNOWLEDGE: P(EEPlayer, 0)->SetClassAcknowledgeSound((unsigned long)a[1], P(EESoundObject, 2), (long)a[3]); return 0;
    case EE_SCENARIO_EV_SET_CREATION: P(EEPlayer, 0)->SetClassCreationSound((unsigned long)a[1], P(EESoundObject, 2)); return 0;
    case EE_SCENARIO_EV_SET_DEATH: P(EEPlayer, 0)->SetClassDeathSound((unsigned long)a[1], P(EESoundObject, 2)); return 0;
    case EE_SCENARIO_EV_SET_SELECTION: P(EEPlayer, 0)->SetClassSelectionSound((unsigned long)a[1], P(EESoundObject, 2), (long)a[3]); return 0;
    case EE_SCENARIO_EV_PLAY: P(EESoundObject, 0)->Play(); return 0;
    case EE_SCENARIO_EV_MAKE_OBSOLETE: P(EEPlayer, 0)->mTechnologies->MakeObsolete(a[1]); return 0;
    case EE_SCENARIO_EV_SET_PREREQUISITE: P(EEPlayer, 0)->mTechnologies->SetPrerequisite(a[1], a[2]); return 0;
    case EE_SCENARIO_EV_SET_CONTAINS: return gUnitSetManager.GetSet(a[0])->Contains(a[1]);
    case EE_SCENARIO_EV_COPY_LEVELS: P(EEUnitClassUpgrade, 0)->CopyUpgradeLevels(P(EEUnitClassUpgrade, 1)); return 0;
    case EE_SCENARIO_EV_REPLACE_QUEUED: EEReplaceQueuedTechnology(P(EEPlayer, 0), P(EEUnitClass, 1), (long)a[2]); return 0;
    case EE_SCENARIO_EV_MOVE_QUEUED: ee_units_queued_op(P(EEPlayer, 0)->mQueued, 1, (unsigned long)a[1], (unsigned long)a[2]); return 0;
    case EE_SCENARIO_EV_REPLACE_UNIT: return R(EEReplaceUnit(static_cast<EEComplexUnit*>(P(EEUnit, 0)), (unsigned long)a[1], P(EEUnitClass, 2)));
    case EE_SCENARIO_EV_SET_BEHAVIOR: P(EEComplexUnit, 0)->SetBehavior(P(EEComplexUnit, 0)->GetClass()->mBehavior); return 0;
    case EE_SCENARIO_EV_VARIANT_FACTOR: return ee_scenario_f32_bits(gGameVariants[gWorld.mGameOptions.GetVariant()]->GetFactor(a[0]));
    case EE_SCENARIO_EV_CLASSES_NEW: return R(new std::vector<EEUnitClass*>);
    case EE_SCENARIO_EV_CLASSES_IN_SET: EEUnitClass::GetClassesInSet((unsigned long)a[1], *P(std::vector<EEUnitClass*>, 0)); return 0;
    case EE_SCENARIO_EV_CLASSES_SIZE: return (int64_t)P(std::vector<EEUnitClass*>, 0)->size();
    case EE_SCENARIO_EV_CLASSES_AT: return R((*P(std::vector<EEUnitClass*>, 0))[(size_t)a[1]]);
    case EE_SCENARIO_EV_CLASSES_FREE: delete P(std::vector<EEUnitClass*>, 0); return 0;
    case EE_SCENARIO_EV_SET_RANGE: P(EEUnitClassUpgrade, 0)->SetRange(ee_scenario_bits_f32(a[1])); return 0;
    case EE_SCENARIO_EV_SET_MAX_VELOCITY: P(EEUnitClassUpgrade, 0)->SetMaxVelocity(ee_scenario_bits_f32(a[1])); return 0;
    case EE_SCENARIO_EV_UNIT_SET: return R(gUnitSetManager.GetSet(a[0]));
    case EE_SCENARIO_EV_PATHFINDING:
        EEUnitSetFunctorModifyPathfindingBehavior(P(EEPlayer, 1), (long)a[2], a[3] != 0).ForEachIn(P(EEUnitSet, 0));
        return 0;
    case EE_SCENARIO_EV_NAME_TEXT:
        gResource->GetString(UMFloatToLong(ee_scenario_bits_f32(a[0])), sEvText);
        return 0;
    case EE_SCENARIO_EV_SET_NAME_TEXT:
        P(EEUnitClassUpgrade, 0)->SetName(sEvText);
        return 0;
    case EE_SCENARIO_EV_FILE_OPEN: return P(FSFileSpec, 0)->Open(kFileAccessRead);
    case EE_SCENARIO_EV_FILE_LENGTH_INTO: return P(FSFileSpec, 0)->GetLength(*P(unsigned long, 1));
    case EE_SCENARIO_EV_EFFECTS_READ:
        return P(FSFileSpec, 0)->Read(P(char, 1), (unsigned long)a[2], sEvRead);   // (the Rust table's bytes: event.rs)
    case EE_SCENARIO_EV_READ_NAME: return P(FSFileSpec, 0)->Read(sEvName, 100, sEvRead);
    case EE_SCENARIO_EV_READ_EFFECTS:
        return P(FSFileSpec, 0)->Read(reinterpret_cast<char*>(P(EEEvent, 1)->mEffects), P(EEEvent, 1)->mNumEffects * 4, sEvRead);
    }
    return 0;
}

#undef P
#undef R

// Returns the button object with the given index, or NULL when out of range
EEButtonObject* EEButtonObject::Get(unsigned long inIndex)
{
    if (inIndex < EEButtonObject::sTable.size())
        return EEButtonObject::sTable[inIndex];
    return NULL;
}
