// The Scenario Editor's units as one unit (game core lane, round 19): each original unit a section under its own
// comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include <string>

#include "lle/LowLevelEngine.h"
#include "lle/GERhombus.h"
#include "lle/UITriStateCheckBox.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUIManager.h"
#include "ee/EECivilization.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEScenarioManager.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIShell.h"
#include "rust/game/screens.h"
#include "ee/EESEARust.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/GETerrainMesh.h"
#include "ee/EEMap.h"
#include "rust/game/screens.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "rust/sim/scenario.h"
#include "ee/EESELoadThread.h"
#include "rust/game/gamecpp.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEDatabaseTables.h"
#include "lle/GESurface.h"
#include "lle/GETexture.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "rust/sim/scenario.h"
#include "rust/sim/units.h"
#include "rust/sim/scenario.h"
#include "lle/UIESliderChange.h"
#include "rust/sim/tech.h"
#include "ee/EERulesWorld.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/scenario.h"
#include "rust/sim/tech.h"
#include "rust/game/gamecpp.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/tech.h"
#include "ee/EEMiniMap.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEScreenEvent.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/units.h"
#include "lle/UIEntityGroup.h"
#include "lle/GEViewport.h"
#include "ee/EEMouse.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EESMArea.h"
#include "ee/EESMEffect.h"
#include "lle/USingleton.h"
#include "ee/EECalamityManager.h"
#include "ee/EEMedia.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EESMCondition.h"
#include "ee/EESMObject.h"
#include "ee/EESMTrigger.h"
#include "ee/EECPBehavior.h"
#include "ee/EEUICSelectUnits.h"
#include "ee/EESEUICTriggerSelectUnits.h"
#include "lle/Input System.h"
#include "lle/UResourceFile.h"
#include "ee/EESEUnit.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEUICCommandUnits.h"
#include "ee/EESEUICCommandUnits.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/UIHotKey.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEUIMiniMap.h"
#include "lle/UIFullBackground.h"
#include "ee/EEGamePreferences.h"
#include "ee/EERenderObject.h"
#include "ee/EEROTerrain.h"
#include "ee/EEAmbientSoundManager.h"
#include "ee/EEMusicManager.h"
#include "ee/EERandomMapGenerators.h"
#include "ee/EEUIFMGStatusBox.h"
#include "ee/EEUIBUpgrade.h"
#include "ee/EEUIFMGAttribute.h"
#include "ee/EEUIFMGStatusBar.h"
#include "ee/EEUICPortrait.h"
#include "lle/UIBitmap.h"
#include "ee/EEUIFSETerrain.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEButtonObject.h"
#include "rust/game/app.h"
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"

// ==== EESEEvents.cpp ==============================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESEEvents.cpp (file name inferred: no __FILE__; class prefix EESEE). The
// scenario editor's UI events: 0x16f892..0x16ff5f. The trigger tab's events (0x16f892..0x16fd46: its buttons, the
// object, area, condition, effect and trigger screens' events) are EEScreenEvent codes handled by ee_screens
// scenario_editor.rs over this unit's host, ee_screenscpp_se (docs/RUST_PLAN.md "R6 game screens"); the events with
// per-instance state (the slider's label, the check box's controls, the scenario combo box's refill) are EESEERust
// events (ee_screens editor_events.rs, ee/EESEARust.h).
// The host also serves the editor form's and its tabs' events (the toolbar, the hot keys, the elevation tool, the
// player tab's epoch, the effects' radios, the instructions' "///" expansion: the units that newed them).
// After RTSPlayer.cpp (..0x16f892), before EESEIAExport.cpp's Virtual4 0x16ff5f. Unit flags: the exe module set.
void FillPlaceComboBox(bool inAreas, UITextLabel* inLabel, UIComboBox* inComboBox);   // EESETSEffect.cpp

// ---- the host of the editor's events (ee_screens scenario_editor.rs): inForm is the scenario editor's form,
// inEntity the event's control. The toolkit's ops and the texts are answered in Rust (editor_direct.rs), the calls
// on the editor's Rust objects and the statement sequences composed there (editor_tabsx.rs, over
// ee_screenscpp_sex's single statements); these are the ops left.

// the exit question's answers (on the question's form)
static void EESESaveBeforeExit(UIForm* inForm) { ee_screens_event(EE_SCREENS_SE_SAVE_BEFORE_EXIT, inForm, NULL); }
static void EESEExitWithoutSaving(UIForm* inForm) { ee_screens_event(EE_SCREENS_SE_EXIT_WITHOUT_SAVING, inForm, NULL); }

extern "C" uint32_t ee_screenscpp_se(void* inForm, void* inEntity, uint32_t inOp, uint32_t inA, uint32_t inB)
{
    EEUIFScenarioEditor* theEditor = static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(inForm));
    switch (inOp) {
    case EE_SCREENS_SE_OP_OPEN_CIV_BUILDER: return (uint32_t)gUserInterface->OpenCivilizationBuilder(&theEditor->mC1A0, true);
    case EE_SCREENS_SE_OP_IN_EDITOR: return gUIManager->GetInScenarioEditor() == true;
    }
    return 0;
}

namespace {

EEUIFScenarioEditor* SexEditor(void* const* p) { return static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[1])); }

}   // namespace

// the events' single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEX_*: p0 the object, p1 the editor)
extern "C" int32_t ee_screenscpp_sex(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEX_NEW_CENTER: return EESEOut(i, static_cast<EEAction*>(new EEACenterCamera));
    case EE_SCREENS_SEX_CENTER_UNIT: ee_screens_ga_set_unit(static_cast<EEARust*>(static_cast<EEACenterCamera*>(static_cast<EEAction*>(p[0]))), SexEditor(p)->GetSelectedUnit((unsigned long)(uint32_t)i[0]));
        return 0;
    case EE_SCREENS_SEX_CENTER_LOCATION: static_cast<EEACenterCamera*>(static_cast<EEAction*>(p[0]))->SetLocation((long)i[0], (long)i[1]);
        return 0;
    case EE_SCREENS_SEX_PLACE_FILL: FillPlaceComboBox(i[0] != 0, static_cast<UITextLabel*>(SexEditor(p)->GetControlById(0x96d)), static_cast<UIComboBox*>(SexEditor(p)->GetControlById(0x999)));
        return 0;
    case EE_SCREENS_SEX_PLACE_FIRST: static_cast<UIComboBox*>(SexEditor(p)->GetControlById(0x999))->SetCurrentSelection(0);
        return 0;
    case EE_SCREENS_SEX_NEW_SAVE_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_SAVE)));
    case EE_SCREENS_SEX_NEW_TEST_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_TEST)));
    case EE_SCREENS_SEX_ASK_EXIT: gUIManager->DisplayYesNoCancel(gSefxText, 1, NULL, EESESaveBeforeExit, EESEExitWithoutSaving);
        return 0;
    case EE_SCREENS_SEX_CHECK_ID: return (int32_t)static_cast<UIControl*>(static_cast<UIEntity*>(p[0]))->GetId();
    case EE_SCREENS_SEX_CHECK_STATE: return (int32_t)static_cast<UITriStateCheckBox*>(static_cast<UIEntity*>(p[0]))->GetCheckState();
    }
    return 0;
}

// ==== EESEInstructions.cpp ========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESEInstructions.cpp (__FILE__ in the ctor's ESVERIFYs). 0x1705a2..0x172125: the text
// import answer and button (now in EESEIAExport.cpp with the other import and export classes), the instructions tab
// and the ??_G of its events, with the functions of EEABuild.cpp folded in. Unit flags: the exe module set.
// ---- the tab's host (editor_instructions.rs: the ops from 700; editor_trigx.rs composes the sequences over the
// single statements below, EE_SCREENS_SEINX_*)

// (a struct for EESMMediaStrings' friendship: Load's and Store's transfers)
struct EESEInstructionsHost {
    static UWideString& Media(int32_t inString);
    static int32_t Statement(uint32_t inOp, void* const* p, int32_t* i, float* f);
};

namespace {

const char* const kSeinDirectories[3] = {"Scenarios\\", "Sounds\\", "Movies\\"};
const unsigned long kSeinFileIDs[3] = {0x44d, 0x44f, 0x451};

// the scenarios' *.jpg, the movies' *.mpg, the sounds' *.mp3
UString SeinPattern(int32_t inFiles)
{
    return inFiles == EE_SCREENS_SEIN_FILES_MAP     ? UString("*") + ".jpg"
           : inFiles == EE_SCREENS_SEIN_FILES_MOVIE ? UString("*") + ".mpg"
                                                    : UString("*.mp3");
}

// the originals' locals: the three directories, the export file, the text and the name moved between the media
// strings and the controls
FSFileSpec sSeinDirectories[3];
FSFileSpec sSeinFile;
UWideString sSeinText;
UWideString sSeinName;

}   // namespace

// the media string i (EE_SCREENS_SEINX_M_*)
UWideString& EESEInstructionsHost::Media(int32_t inString)
{
    EESMMediaStrings& m = ::gWorld.mScenarioManager->mMediaStrings;
    switch (inString) {
    case EE_SCREENS_SEINX_M_MAP: return m.mMapFile;
    case EE_SCREENS_SEINX_M_MOVIE: return m.mMovieFile;
    case EE_SCREENS_SEINX_M_SOUND: return m.mSoundFile;
    case EE_SCREENS_SEINX_M_INSTRUCTIONS: return m.mInstructions;
    case EE_SCREENS_SEINX_M_AFTERMATH: return m.mAftermath;
    case EE_SCREENS_SEINX_M_HINTS: return m.mHints;
    }
    return m.mHistory;
}

int32_t EESEInstructionsHost::Statement(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    switch (inOp) {
    case EE_SCREENS_SEIN_OP_FILE_ENTRIES: EEUIFileComboEntries(static_cast<UIControl*>(p[0])); return 0;
    case EE_SCREENS_SEINX_DIR_RESET: sSeinDirectories[i[0]] = FSFileSpec(); return 0;
    case EE_SCREENS_SEINX_DIR_VOLUME: sSeinDirectories[i[0]].SetVolume(gStartupVolume); return 0;
    case EE_SCREENS_SEINX_DIR_DIRECTORY: sSeinDirectories[i[0]].SetDirectory(gStartupDirectory + "data\\" + kSeinDirectories[i[0]]); return 0;
    case EE_SCREENS_SEINX_NEW_PATH: *theOut = new FSPath; return 0;
    case EE_SCREENS_SEINX_ADD_DIRECTORY: static_cast<FSPath*>(p[0])->AddDirectory(sSeinDirectories[i[0]], true); return 0;
    case EE_SCREENS_SEINX_IS_DIRECTORY: return sSeinDirectories[i[0]].IsDirectory();
    case EE_SCREENS_SEINX_CREATE_DIRECTORY: ESVERIFY_AT(sSeinDirectories[i[0]].CreateDirectory() == keseOK, 536 + 3 * i[0]); return 0;
    case EE_SCREENS_SEINX_PATH_RELEASE: static_cast<FSPath*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SEINX_NEW_FILE_COMBO:
        *theOut = EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), SeinPattern(i[0]), kSeinFileIDs[i[0]], gSeplScreenFont,
                                        GE2DPoint(f[0], f[1]), 150, static_cast<UIForm*>(p[1]), (unsigned long)i[1]);
        return 0;
    case EE_SCREENS_SEINX_COMBO_GETEXT: *theOut = static_cast<UIComboBox*>(p[0])->GetGEText(); return 0;
    case EE_SCREENS_SEINX_YELLOW: static_cast<GEText*>(p[0])->SetFgColor(GEColor(0.99607843f, 0.96862745f, 0.1254902f)); return 0;
    case EE_SCREENS_SEINX_LIST_BLUE: static_cast<UIComboBox*>(p[0])->SetListBoxSelectedBgColor(GEColor(0.0f, 0.0f, 1.0f)); return 0;
    case EE_SCREENS_SEINX_BOX_OPACITY: static_cast<UIComboBox*>(p[0])->SetTextBoxBgOpacity(0.4f); return 0;
    case EE_SCREENS_SEINX_ADD_CONTROL: static_cast<UIForm*>(p[0])->AddControl(static_cast<UIComboBox*>(p[1]), 7); return 0;
    case EE_SCREENS_SEINX_NEW_IMPORT: *theOut = static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_TEXT_IMPORT)); return 0;
    case EE_SCREENS_SEINX_NEW_EXPORT: *theOut = static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_TEXT_EXPORT)); return 0;
    case EE_SCREENS_SEINX_SET_BUTTON_UP: static_cast<UIControl*>(p[0])->SetTriggerEvent(kControlTriggerButtonUp, static_cast<UIEvent*>(p[1])); return 0;
    case EE_SCREENS_SEINX_EVENT_RELEASE: static_cast<UIEvent*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SEINX_TEXT_MEDIA: sSeinText = Media(i[0]); return 0;
    case EE_SCREENS_SEINX_TEXT_EXPORT: sSeinText = ::gWorld.mScenarioManager->mExportFileName; return 0;
    case EE_SCREENS_SEINX_FILE_SELECT: return EEUIFileComboSelect(static_cast<UIComboBox*>(p[0]), sSeinText);
    case EE_SCREENS_SEINX_TEXT_LENGTH: return (int32_t)sSeinText.GetLength();
    case EE_SCREENS_SEINX_LABEL_TEXT: static_cast<UIComboBox*>(p[0])->GetTextLabel()->SetText(sSeinText); return 0;
    case EE_SCREENS_SEINX_EDIT_MEDIA: static_cast<UIEditBox*>(p[0])->SetText(Media(i[0])); return 0;
    case EE_SCREENS_SEINX_EDIT_ALL_TEXT: static_cast<UIEditBox*>(p[0])->GetAllText(sSeinText); return 0;
    case EE_SCREENS_SEINX_SET_MEDIA: Media(i[0]) = sSeinText; return 0;
    case EE_SCREENS_SEINX_SET_MEDIA_LABEL: Media(i[0]) = static_cast<UIComboBox*>(p[0])->GetTextLabel()->GetText(0); return 0;
    case EE_SCREENS_SEINX_FILE_RESET: sSeinFile = FSFileSpec(); return 0;
    case EE_SCREENS_SEINX_FILE_VOLUME: sSeinFile.SetVolume(gStartupVolume); return 0;
    case EE_SCREENS_SEINX_FILE_DIRECTORY: sSeinFile.SetDirectory(gStartupDirectory + "data\\" + "Scenarios\\"); return 0;
    case EE_SCREENS_SEINX_FILE_NAME: sSeinFile.SetFile((const char*)sSeinText); return 0;
    case EE_SCREENS_SEINX_FILE_OPEN: return sSeinFile.FOpen("r") == 0;
    case EE_SCREENS_SEINX_FILE_CLOSE: sSeinFile.Close(); return 0;
    case EE_SCREENS_SEINX_NAME_STEM: sSeinName.CopyString(sSeinText, sSeinText.GetLength() - 4); return 0;
    case EE_SCREENS_SEINX_EDIT_STEM: static_cast<UIEditBox*>(p[0])->SetText(sSeinName); return 0;
    case EE_SCREENS_SEINX_EDIT_EMPTY: static_cast<UIEditBox*>(p[0])->SetText(gEmptyString); return 0;
    }
    return 0;
}

extern "C" int32_t ee_screenscpp_seinx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    return EESEInstructionsHost::Statement(inOp, p, i, f);
}

// ==== EESELoadThread.cpp ==========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESELoadThread.cpp (__FILE__ 0x4c2f70, the ctor's ESVERIFYs). The scenario
// editor's loading thread: 0x172125..0x172b0f (ctor, the inline EESEAChangeLoadText members it is the first user of,
// dtor, the handlers, Main, HandleMessage, the posting wrappers). After EESEInstructions.cpp (..0x172125), before the
// next unit's globals chain 0x172b0f. Unit flags: the exe module set. The bodies (and the text actions'
// answers below) are Rust's (ee_game screens editor_selt.rs); this unit is their single statements.
// the questions' answers (the callbacks DisplayQuestion takes; were EESEIAExport.cpp's, 0x16ff5f..0x1705a2): the export
// of the spec, the import of the info (ee_screens editor_selt.rs)
static void EESEExportTextAnswer(UIForm* inFile) { ee_screens_seia_answer(inFile, false); }
static void EESEImportTextAnswer(UIForm* inInfo) { ee_screens_seia_answer(inInfo, true); }

namespace {

EESELoadThread* T(const uintptr_t* p) { return reinterpret_cast<EESELoadThread*>(p[0]); }
EEPlayer* P(const uintptr_t* p) { return reinterpret_cast<EEPlayer*>(p[1]); }
EETerrainTable* R(const uintptr_t* p) { return reinterpret_cast<EETerrainTable*>(p[1]); }
EEUnitClass* K(const uintptr_t* p) { return reinterpret_cast<EEUnitClass*>(p[1]); }
FSFileSpec* S(const uintptr_t* p) { return reinterpret_cast<FSFileSpec*>(p[1]); }
void** Q(const uintptr_t* p) { return reinterpret_cast<void**>(p[2]); }
EEUIManager* M(const uintptr_t* p) { return static_cast<EEUIManager*>(reinterpret_cast<UIForm*>(p[0])->GetManager()); }
int64_t H(const void* inObject) { return (int64_t)(uintptr_t)inObject; }
// the statement's text (p2, a2 bytes)
UWideString Text(const uintptr_t* p, const int64_t* a) { return UWideString(std::string((const char*)p[2], (size_t)a[2]).c_str()); }
EEUIFErrorCallback Answer(const int64_t* a) { return a[0] != 0 ? EESEImportTextAnswer : EESEExportTextAnswer; }

// a text into the caller's buffer (p2, a3 bytes): its whole length
int64_t Write(const UWideString& inText, const uintptr_t* p, const int64_t* a) { return EESEWrite((void*)p[2], (int32_t)a[3], inText); }

}   // namespace

// the load thread's and the text actions' single statements (editor_selt.rs EE_SCREENS_SELTX_*)
extern "C" int64_t ee_screenscpp_seltx(uint32_t inOp, const uintptr_t* p, const int64_t* a)
{
    switch (inOp) {
    case EE_SCREENS_SELTX_SET_DONE: T(p)->mIsDone = a[0] != 0;
        return 0;
    case EE_SCREENS_SELTX_SET_EDITOR: T(p)->mEditor = reinterpret_cast<EEUIFScenarioEditor*>(p[1]);
        return 0;
    case EE_SCREENS_SELTX_CREATE_EVENT_CREATED: ESVERIFY_AT(TSScheduler::CreateEvent(T(p)->mThreadCreated) == keseOK, 80);
        return 0;
    case EE_SCREENS_SELTX_CREATE_EVENT_DONE: ESVERIFY_AT(TSScheduler::CreateEvent(T(p)->mThreadDone) == keseOK, 81);
        return 0;
    case EE_SCREENS_SELTX_CREATE_EVENT_QUEUE: ESVERIFY_AT(TSScheduler::CreateEvent(T(p)->mMessageQueueDone) == keseOK, 82);
        return 0;
    case EE_SCREENS_SELTX_CREATE_THREAD: ESVERIFY_AT(TSScheduler::CreateThread(T(p)->mThread, EESELoadThread::Main, (void*)T(p)) == keseOK, 85); return 0;
    case EE_SCREENS_SELTX_SET_PRIORITY: ESVERIFY_AT(T(p)->mThread->SetPriority((long)a[0]) == keseOK, 86);
        return 0;
    case EE_SCREENS_SELTX_WAIT_CREATED: T(p)->mThreadCreated->Wait(kTSWaitInfinite);
        return 0;
    case EE_SCREENS_SELTX_SET_NAME: T(p)->mThread->SetName(gScenarioEditorThreadName);
        return 0;
    case EE_SCREENS_SELTX_NEW_LOAD_TEXT: T(p)->mChangeLoadText = new EESEAChangeLoadText;
        return 0;
    case EE_SCREENS_SELTX_LOAD_TEXT_RELEASE: T(p)->mChangeLoadText->Dereference();
        return 0;
    case EE_SCREENS_SELTX_DESTROY_EVENT_CREATED: TSScheduler::DestroyEvent(T(p)->mThreadCreated);
        return 0;
    case EE_SCREENS_SELTX_DESTROY_EVENT_DONE: TSScheduler::DestroyEvent(T(p)->mThreadDone);
        return 0;
    case EE_SCREENS_SELTX_DESTROY_EVENT_QUEUE: TSScheduler::DestroyEvent(T(p)->mMessageQueueDone);
        return 0;
    case EE_SCREENS_SELTX_DESTROY_THREAD: TSScheduler::DestroyThread(T(p)->mThread);
        return 0;
    case EE_SCREENS_SELTX_SIGNAL_CREATED: T(p)->mThreadCreated->Set();
        return 0;
    case EE_SCREENS_SELTX_PRIORITY_ABOVE_NORMAL: T(p)->mThread->SetPriority(PLAT_PRIORITY_ABOVE_NORMAL);
        return 0;
    case EE_SCREENS_SELTX_IS_DONE: return T(p)->mIsDone;
    case EE_SCREENS_SELTX_RECEIVE: return T(p)->mThread->Receive(*reinterpret_cast<unsigned long*>(p[1]), Q(p)[0], Q(p)[1]);
    case EE_SCREENS_SELTX_DELETE: delete T(p);
        return 0;
    case EE_SCREENS_SELTX_LEAVE_EDITOR: gUserInterface->LeaveScenarioEditor();
        return 0;
    case EE_SCREENS_SELTX_START_TEST: gUserInterface->StartScenarioTest();
        return 0;
    case EE_SCREENS_SELTX_START_TEST2: gUserInterface->StartScenarioTest2();
        return 0;
    case EE_SCREENS_SELTX_POST_EVENT: gUserInterface->PostEvent(reinterpret_cast<UIEvent*>(p[1]), NULL);
        return 0;
    case EE_SCREENS_SELTX_DEREFERENCE: reinterpret_cast<UReferenceCounter*>(p[1])->Dereference();
        return 0;
    case EE_SCREENS_SELTX_SHOW_LOADED: ee_screens_ui_show_loaded(gUserInterface, reinterpret_cast<UReferenceCounter*>(p[1]));
        return 0;
    case EE_SCREENS_SELTX_QUEUE_DONE: T(p)->mMessageQueueDone->Set();
        return 0;
    case EE_SCREENS_SELTX_READ_LOCK: gWorld.mLock->ReadLock();
        return 0;
    case EE_SCREENS_SELTX_READ_UNLOCK: gWorld.mLock->ReadUnlock();
        return 0;
    case EE_SCREENS_SELTX_WRITE_LOCK: gWorld.mLock->WriteLock();
        return 0;
    case EE_SCREENS_SELTX_WRITE_UNLOCK: gWorld.mLock->WriteUnlock();
        return 0;
    case EE_SCREENS_SELTX_PLAYER: return H(gWorld.mPlayers[a[0]]);
    case EE_SCREENS_SELTX_POST_TEXT: T(p)->mChangeLoadText->Post(Text(p, a));
        return 0;
    case EE_SCREENS_SELTX_LOAD_ALL_MEDIA: ee_units_player_rest(P(p), EE_UNITS_PLAYER_REST_LOAD_ALL_CLASS_MEDIA, 0, 0, 0);
        return 0;
    case EE_SCREENS_SELTX_UNLOAD_ALL_MEDIA: ee_units_player_rest(P(p), EE_UNITS_PLAYER_REST_UNLOAD_ALL_CLASS_MEDIA, 0, 0, 0);
        return 0;
    case EE_SCREENS_SELTX_TERRAIN: return H(EETerrainTable::Get((unsigned long)a[0]));
    case EE_SCREENS_SELTX_TERRAIN_NAME_ID: return EETerrainTable::Get((unsigned long)a[0])->mNameID;
    case EE_SCREENS_SELTX_TERRAIN_LOAD: R(p)->Load(gWorld.mMap->mTerrainMesh);
        return 0;
    case EE_SCREENS_SELTX_TERRAIN_UNLOAD: R(p)->Unload(gWorld.mMap->mTerrainMesh);
        return 0;
    case EE_SCREENS_SELTX_TERRAIN_CLASSES: return (int64_t)R(p)->GetNumUnitClasses();
    case EE_SCREENS_SELTX_TERRAIN_CLASS: return (int64_t)R(p)->GetUnitClass((unsigned long)a[0]);
    case EE_SCREENS_SELTX_CLASS: return H(gUnitClassTable[a[0]]);
    case EE_SCREENS_SELTX_SET_CLASS_MEDIA: P(p)->SetUnitClassMedia((long)a[0], 0x7f);
        return 0;
    case EE_SCREENS_SELTX_LOAD_CLASS_BUTTONS: P(p)->LoadUnitClassButtons((long)a[0]);
        return 0;
    case EE_SCREENS_SELTX_UNLOAD_CLASS_MEDIA: P(p)->UnloadUnitClassMedia((long)a[0]);
        return 0;
    case EE_SCREENS_SELTX_UNLOAD_CLASS_BUTTONS: P(p)->UnloadUnitClassButtons((long)a[0]);
        return 0;
    case EE_SCREENS_SELTX_CLASS_LAND_BUILDING: return K(p)->IsLandBuilding();
    case EE_SCREENS_SELTX_GHOST: EEGhostUnit::Create(T(p)->mEditor->GetMouseLocation(), (long)a[0], P(p),
                            a[1] != 0 ? ee_screens_seun_angle(T(p)->mEditor->GetUnitTab()) : 0.0f, false);
        return 0;
    case EE_SCREENS_SELTX_RELOAD_TECH: ee_units_player_rest(P(p), EE_UNITS_PLAYER_REST_RELOAD_TECH_TREE, 0, a[0] != 0, 0);
        return 0;
    case EE_SCREENS_SELTX_FLUSH_PLACEMENTS: gWorld.FlushQueuedPlacements();
        return 0;
    case EE_SCREENS_SELTX_ADD_PENDING: P(p)->AddPendingUnits(0, 0);
        return 0;
    case EE_SCREENS_SELTX_REMOVE_KILLED: ee_rts_player_remove_killed_units(P(p));
        return 0;
    case EE_SCREENS_SELTX_RELEASE_PENDING: P(p)->ReleasePendingUnits();
        return 0;
    case EE_SCREENS_SELTX_FOPEN_W: return S(p)->FOpen("w");
    case EE_SCREENS_SELTX_FOPEN_R: return S(p)->FOpen("r");
    case EE_SCREENS_SELTX_CLOSE: S(p)->Close();
        return 0;
    case EE_SCREENS_SELTX_FEOF: return feof((FILE*)*S(p)) != 0;
    case EE_SCREENS_SELTX_FGETS: return fgets(reinterpret_cast<char*>(p[2]), (int)a[3], (FILE*)*S(p)) != NULL;
    case EE_SCREENS_SELTX_REFRESH_GROUP: gUIManager->GetScenarioEditorForm()->RefreshCurrentGroup();
        return 0;
    case EE_SCREENS_SELTX_RESUME_GROUP: gUIManager->GetScenarioEditorForm()->ResumeCurrentGroup();
        return 0;
    case EE_SCREENS_SELTX_WRITE_HEADER: return (int64_t)(unsigned long)fprintf((FILE*)*S(p), "{Version_%ld}\n\n", (long)a[0]);
    case EE_SCREENS_SELTX_EXPORT_TEXT: return ee_scenario_en_text(gWorld.mScenarioManager, &(*S(p)), true, 0, false);
    case EE_SCREENS_SELTX_IMPORT_TEXT: return ee_scenario_en_text(gWorld.mScenarioManager, &(*S(p)), false, (unsigned long)a[0], a[1] != 0);
    case EE_SCREENS_SELTX_ERROR_COUNT: return (int64_t)gWorld.mScenarioManager->mImportErrors.size();
    case EE_SCREENS_SELTX_ERROR: return Write(gWorld.mScenarioManager->mImportErrors[(size_t)a[0]], p, a);
    case EE_SCREENS_SELTX_NAME_CHANGED: return UWideString(S(p)->GetFile()) != gWorld.mScenarioManager->mExportFileName;
    case EE_SCREENS_SELTX_SET_EXPORT_NAME: gWorld.mScenarioManager->mExportFileName = UWideString(S(p)->GetFile());
        return 0;
    case EE_SCREENS_SELTX_MESSAGE: gUIManager->DisplayMessage(Text(p, a), 1, NULL, NULL, true);
        return 0;
    case EE_SCREENS_SELTX_FORM_MESSAGE: M(p)->DisplayMessage(Text(p, a), 1, NULL, NULL, true);
        return 0;
    case EE_SCREENS_SELTX_QUESTION: gUIManager->DisplayQuestion(Text(p, a), 1, reinterpret_cast<UIForm*>(p[1]), Answer(a), NULL);
        return 0;
    case EE_SCREENS_SELTX_FORM_QUESTION: M(p)->DisplayQuestion(Text(p, a), 1, reinterpret_cast<UIForm*>(p[1]), Answer(a), NULL);
        return 0;
    case EE_SCREENS_SELTX_SPEC_NEW: return H(new FSFileSpec);
    case EE_SCREENS_SELTX_SPEC_COPY: return H(new FSFileSpec(*S(p)));
    case EE_SCREENS_SELTX_SPEC_DELETE: delete S(p);
        return 0;
    case EE_SCREENS_SELTX_SPEC_VOLUME: S(p)->SetVolume(gStartupVolume);
        return 0;
    case EE_SCREENS_SELTX_SPEC_DIRECTORY: S(p)->SetDirectory(gStartupDirectory + "data\\" + "Scenarios\\");
        return 0;
    case EE_SCREENS_SELTX_SPEC_FILE: S(p)->SetFile((const char*)Text(p, a));
        return 0;
    case EE_SCREENS_SELTX_POST_TEXT_ACTION: gUserInterface->PostAction(new EESEARust((uint32_t)a[0], reinterpret_cast<void*>(p[1])));
        return 0;
    }
    return 0;
}

// ==== EESERBUnitTypes.cpp =========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESERBUnitTypes.cpp (file name inferred): the class family of the scenario
// editor's player tab, EESEPlayerScreen (vtable 0x4430dc), its controls EESERBUnitTypes/EESECBMaxPlayer/
// EESEUIBDiplomacy and the player-count action: 0x573218..0x57acf6. The player tab, its player rows and its game
// options page are whole in Rust (ee_screens editor_players.rs; the class EESEPlayerScreen is gone: its group,
// editor_groups_ffi.rs, holds the object), and this unit is its host (ee_screenscpp_sepl). Unit flags: the exe module set.
// the diplomacy buttons' shared bitmaps (once EESEUIBDiplomacy's statics 0x531fc0/0x531fc8/0x531fd0): normal,
// focused, pressed, each for allies (0) and enemies (1)
static GEBitmap* sSeplDiplomacy[3][2];

extern FSPath* gCivilizationDataPath;
UString gSECivilizationExtension(".civ");   // (once EESESCComboBox.cpp's unit global)
// the player tab's techs by kind (once EESEPSSetPlayers' four class statics: units, buildings, heroes, technologies)
static std::vector<long> sSeplV531FB0, sSeplBuildingTechs, sSeplV531F88, sSeplTechnologyTechs;

// The player tab whole in Rust (ee_screens editor_players.rs): EESEPlayerScreen's constructor (0x573313), CreatePlayerControls (0x5737f9), CreateTechControls (0x57509c), the
// destructor (0x5733bf), SetPlayerCount (0x573653), Leave (0x5737ac), GetPlayerCount (0x575a1f), Refresh
// (0x575a3e), Load (0x575c0b), Enter (0x575c48), MarkPlayerChanged (0x575d58), Store (0x575d7e),
// CopyFirstPlayerToAll (0x575eb2), ApplyPlayerSettings (0x575ee5), BuildTechTypeLists (0x575f38), FillTechLists
// (0x5760ad), SelectPage (0x5761c8), RebuildTechLists (0x5766ed); the game options page EESEGamePage (0x576be4 ..
// 0x578342) and the player rows EESEPlayerRow (0x578a29 .. 0x57a53e) are the object's records.

// the screen's font while a screen's object makes its controls (the player tab, the trigger screens' objects)
// the unit tab's lists (EESEUnit.cpp; declared in ee/EESEUnit.h)

// The diplomacy buttons (once EESEUIBDiplomacy > UIButton, vtable 0x443298: a kind over the button shell, ee_game
// shells_editor.rs; its state 0 allies, 1 enemies, toggled by ButtonUp): their bitmaps cut from the editor's button
// texture (0x1768a6), released (0x176b18), and a button's bitmaps and help text for its state (UpdateBitmaps), then
// the form's help text when inHelp (ButtonUp): ee_game screens editor_seplx.rs
static void EESEDiplomacyShow(UIButton* inButton, unsigned long inState, bool inHelp) { ee_screens_sepl_diplomacy_show(inButton, inState, inHelp); }
static const bool sDiplomacyShowRegistered = (gEEUIShellDiplomacyShow = EESEDiplomacyShow, true);   // ee/EEUIShell.h

// ---- the player tab's host (editor_players.rs; EE_SCREENS_SEPL_OP_*): the controls it makes and drives, the
// players and the world it loads from and stores to

namespace {

GEFont* SeplFont(uint32_t inFont)
{
    switch (inFont) {
    case EE_SCREENS_SEPL_FONT_530: return gU531930;
    case EE_SCREENS_SEPL_FONT_534: return gU531934;
    case EE_SCREENS_SEPL_FONT_538: return gU531938;
    case EE_SCREENS_SEPL_FONT_ARIAL18: return gFontArial18;
    default: return gSeplScreenFont;
    }
}

// a text's colour by the record's flags: yellow, white, red (transparent), or none (editor_seunx.rs sepl_color)
void SeplColor(GEText* inText, uint32_t inFlags) { ee_screens_sepl_color(inText->GetRust(), inFlags); }

std::vector<UWideString> sSeplLines;   // EE_SCREENS_SEPL_OP_LINE_PUSH's lines, for the next combo box

// the civilization combo's fill, pick and apply (EESEPlayerRow::Load 0x579fee, ApplySettings 0x57a53e) and the epochs'
// combo: ee_game screens editor_seplx.rs over the statements below (EE_SCREENS_SEPX_CIV_* ...)
std::set<UString> sSepxFiles;          // EE_SCREENS_SEPX_FILES_LIST's custom civilization files
std::vector<UWideString> sSepxLines;   // EE_SCREENS_SEPX_LINES_PUSH's lines

}   // namespace

// a line for the next combo box made with pending lines (the map tab's host, EEUIFSEMap.cpp)
void SeplLinePush(const UWideString& inLine) { sSeplLines.push_back(inLine); }

// The ops (editor_players.rs; p: three handles, i: four integers, f: four floats). The plain world reads (the
// player count, a player's presence, computer player, enemies and id) are Rust's (ee_game editor_world.rs).
static UIControl* SeplControl(void* const* p) { return static_cast<UIControl*>(p[0]); }
extern "C" int32_t ee_screenscpp_sepl(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEPL_OP_DELETE: delete SeplControl(p); return 0;
    case EE_SCREENS_SEPL_OP_COLOR: return (int32_t)EEUIShell::Op(SeplControl(p), EE_SCREENS_SKOP_COLOR);
    case EE_SCREENS_SEPL_OP_SET_COLOR: EEUIShell::Op(SeplControl(p), EE_SCREENS_SKOP_SET_COLOR, i[0]); return 0;
    case EE_SCREENS_SEPL_OP_RADIO_CHECK: static_cast<UIRadioButton*>(SeplControl(p))->Check(); return 0;
    case EE_SCREENS_SEPL_OP_DIPLOMACY: return (int32_t)EEUIShell::Op(SeplControl(p), EE_SCREENS_SKOP_DIPLOMACY_STATE);
    case EE_SCREENS_SEPL_OP_SET_DIPLOMACY: EEUIShell::Op(SeplControl(p), EE_SCREENS_SKOP_DIPLOMACY_SET, i[0]); return 0;
    case EE_SCREENS_SEPL_OP_NAME_TO_EDIT: static_cast<UIEditBox*>(SeplControl(p))->SetText(gWorld.mPlayers[i[0]]->mName); return 0;
    case EE_SCREENS_SEPL_OP_NAME_FROM_EDIT: gWorld.mPlayers[i[0]]->mName = UWideString(static_cast<UIEditBox*>(SeplControl(p))->GetText(0)); return 0;
    case EE_SCREENS_SEPL_OP_NAME_TO_LABEL: static_cast<UITextLabel*>(SeplControl(p))->SetText(gWorld.mPlayers[i[0]]->mName); return 0;
    case EE_SCREENS_SEPL_OP_SET_STANCE: gWorld.SetDiplomaticStance(i[0], i[1], i[2]); return 0;
    case EE_SCREENS_SEPL_OP_MINIMAP_RECOLOR: ee_gamecpp_minimap_recolor(gMiniMap); return 0;
    }
    return 0;
}

static EEPlayer* SepxPlayer(int32_t* i) { return gWorld.mPlayers[i[0]]; }
static EEComputerPlayer* SepxAI(int32_t* i) { return gWorld.mPlayers[i[0]]->mComputerPlayer; }
static std::vector<long>* SepxTechs(int32_t inList)
{
    static std::vector<long>* const kLists[4] = {&sSeplV531FB0, &sSeplBuildingTechs, &sSeplV531F88, &sSeplTechnologyTechs};
    return kLists[inList];
}
static std::vector<long> sSepxIDs;   // EE_SCREENS_SEPX_TT_IDS's node ids
static UIButton* SepxButton(void* const* p) { return static_cast<UIButton*>(p[0]); }
static GETexture* SepxTexture(void* const* p) { return static_cast<EEUIFScenarioEditor*>(p[0])->GetButtonTexture(); }
static unsigned long SepxScreen(void* const* p) { return static_cast<EEUIFScenarioEditor*>(p[0])->GetManager()->GetScreen(); }
static GEBitmap*& SepxBitmap(int32_t* i) { return sSeplDiplomacy[i[0]][i[1]]; }
static UWideString SepxTextIn(void* const* p, int32_t* i) { return UWideString(std::string((const char*)p[1], (size_t)i[2]).c_str()); }
static const UString& SepxFile(int32_t* i) { return *std::next(sSepxFiles.begin(), i[0]); }

// a text into the caller's buffer (p1, i3 bytes): its whole length
static int32_t SepxWrite(const UWideString& inText, void* const* p, int32_t* i) { return EESEWrite(p[1], i[3], inText); }

// the maker's statements' arguments (editor_sepl.rs make): the record p0, the form p1, the made control p2, the
// rectangle f (left, top, right, bottom)
static const EeScreensSeplCtl& C(void* const* p) { return *static_cast<const EeScreensSeplCtl*>(p[0]); }
static UIForm* F(void* const* p) { return static_cast<UIForm*>(p[1]); }
static UIControl* H(void* const* p) { return static_cast<UIControl*>(p[2]); }
static GEFont* SepxFont(void* const* p) { return SeplFont(C(p).font); }
static UWideString sSepxText;   // the maker's text (EE_SCREENS_SEPX_SET_TEXT: SeplText, editor_seplx.rs prestep)
static UWideString SepxText(void* const* p) { return sSepxText; }
static GERectangle SepxRect(const float* f) { return GERectangle(f[0], f[1], f[2], f[3]); }

// the shared maker's single statements (editor_sepl.rs EE_SCREENS_SEPX_*: the Rust composes the host's sequences)
extern "C" int32_t ee_screenscpp_sepx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIControl* c = static_cast<UIControl*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_POPULATION: gWorld.SetPopulationLimit(i[0]);
        return 0;
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_OPT_UNIT_LIMIT: return (int32_t)(gWorld.mGameOptions.mUnitLimit = i[0]);
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_OPT_WONDERS: return (int32_t)(gWorld.mGameOptions.mWondersForVictory = i[0]);
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_OPT_VICTORY: return gWorld.mGameOptions.mVictory = i[0] != 0;
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_OPT_TEAMS: return gWorld.mGameOptions.mLockTeams = i[0] != 0;
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_OPT_CHEATS: return gWorld.mGameOptions.mCheatCodes = i[0] != 0;
    case EE_SCREENS_SEPX_CAP: return (int32_t)SepxPlayer(i)->mResourceCaps[i[2]];
    case EE_SCREENS_SEPX_SET_CAP: return (int32_t)(SepxPlayer(i)->mResourceCaps[i[2]] = i[3]);
    case EE_SCREENS_SEPX_SET_LOS: ee_units_player_diplomacy(EEPlayerRefs(SepxPlayer(i)), 3, NULL, 0, i[3] != 0);
        return 0;
    case EE_SCREENS_SEPX_OPTIONS_COLOR: return (int32_t)gWorld.mGameOptions.mPlayers[i[0] - 1].mColor;
    case EE_SCREENS_SEPX_SET_OPTIONS_COLOR: return (int32_t)(gWorld.mGameOptions.mPlayers[i[0] - 1].mColor = (unsigned long)i[3]);
    case EE_SCREENS_SEPX_OPTIONS_CPU: return gWorld.mGameOptions.mPlayers[i[0] - 1].mB36;
    case EE_SCREENS_SEPX_SET_OPTIONS_CPU: return gWorld.mGameOptions.mPlayers[i[0] - 1].mB36 = i[3] != 0;
    case EE_SCREENS_SEPX_SET_CITIZENS: ee_cp_pl_set_citizen_percentage((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SepxAI(i)), (float)i[3] * kHeightEpsilon);
        return 0;
    case EE_SCREENS_SEPX_AI_SET + 0: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SepxAI(i)), i[3] != 0);
        return 0;
    case EE_SCREENS_SEPX_EVENT_START_EPOCH: return EESEOut(i, static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_START_EPOCH, p[1])));
    case EE_SCREENS_SEPX_EVENT_SLIDER: return EESEOut(i, static_cast<UIEvent*>(new UIESliderChange(static_cast<UITextLabel*>(p[1]), 1.0f, 0)));
    case EE_SCREENS_SEPX_EVENT_UNIT_LIMIT: return EESEOut(i, static_cast<UIEvent*>(EESEENewUnitLimit(static_cast<UITextLabel*>(p[1]), 1.0f, 0)));
    case EE_SCREENS_SEPX_EVENT_DISPLAY_EPOCH: return EESEOut(i, EECreateScreenEvent(EE_SCREENS_SE_DISPLAY_EPOCH));
    case EE_SCREENS_SEPX_EVENT_SCREEN: return EESEOut(i, EECreateScreenEvent((uint32_t)i[0]));
    case EE_SCREENS_SEPX_SET_TRIGGER: c->SetTriggerEvent((unsigned long)i[0], static_cast<UIEvent*>(p[1]));
        return 0;
    case EE_SCREENS_SEPX_EVENT_RELEASE: static_cast<UIEvent*>(p[1])->Dereference();
        return 0;
    case EE_SCREENS_SEPX_COUNT_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_PLAYER_COUNT, NULL, i[0])));
    case EE_SCREENS_SEPX_POST_ACTION: gUserInterface->PostAction(static_cast<EEAction*>(p[0]));
        return 0;
    case EE_SCREENS_SEPX_ACTION_RELEASE: static_cast<EEAction*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEPX_TECH_REBUILD: return (int32_t)EEUIShell::Op(c, EE_SCREENS_SKOP_TECH_REBUILD);
    case EE_SCREENS_SEPX_TECH_CLEAR: return (int32_t)EEUIShell::Op(c, EE_SCREENS_SKOP_TECH_CLEAR);
    case EE_SCREENS_SEPX_TECH_ADD: return (int32_t)EEUIShell::Op(c, EE_SCREENS_SKOP_TECH_ADD, (*SepxTechs(i[0]))[(size_t)i[1]]);
    case EE_SCREENS_SEPX_UNIT_LIMIT_MIN: return (int32_t)EERuleLong(EEGetRules().mGameOptions.mUnitLimitMinimum);
    case EE_SCREENS_SEPX_UNIT_LIMIT_MAX: return (int32_t)EERuleLong(EEGetRules().mGameOptions.mUnitLimitMaximum);
    case EE_SCREENS_SEPX_UNIT_LIMIT_DEFAULT: return (int32_t)EERuleLong(EEGetRules().mGameOptions.mUnitLimitDefault);
    case EE_SCREENS_SEPX_COLOR_DIFFERS: return gWorld.mPlayers[i[0]]->mColor != EEGetPlayerColor((unsigned long)EEUIShell::Op(c, EE_SCREENS_SKOP_COLOR));
    case EE_SCREENS_SEPX_SET_PLAYER_COLOR: gWorld.mPlayers[i[0]]->SetColor(EEGetPlayerColor((unsigned long)EEUIShell::Op(c, EE_SCREENS_SKOP_COLOR))); return 0;
    case EE_SCREENS_SEPX_MINIMAP: return gMiniMap != NULL;
    case EE_SCREENS_SEPX_MINIMAP_REDRAW: ee_gamecpp_minimap_redraw(gMiniMap);
        return 0;
    case EE_SCREENS_SEPX_POST_406:
        gUIManager->GetScenarioEditorForm()->GetLoadThread()->Post406(reinterpret_cast<void*>((uintptr_t)i[0]), reinterpret_cast<void*>((intptr_t)gWorld.GetPlayer(i[0])->GetTechTree()->mStartEpoch));
        return 0;
    case EE_SCREENS_SEPX_POST_403: gUIManager->GetScenarioEditorForm()->GetLoadThread()->Post403(reinterpret_cast<void*>((uintptr_t)i[0]), i[1] != 0);
        return 0;
    case EE_SCREENS_SEPX_POST_407:
        gUIManager->GetScenarioEditorForm()->GetLoadThread()->Post407(reinterpret_cast<void*>((uintptr_t)i[0]), reinterpret_cast<void*>((intptr_t)gWorld.GetPlayer(i[0])->GetTechTree()->mStartEpoch));
        return 0;
    case EE_SCREENS_SEPX_TT_IDS_CLEAR: sSepxIDs.clear();
        return 0;
    case EE_SCREENS_SEPX_TT_IDS: ee_gamecpp_tech_node_ids(&gTechTree, true, 0, &sSepxIDs);
        return 0;
    case EE_SCREENS_SEPX_TT_COUNT: return (int32_t)sSepxIDs.size();
    case EE_SCREENS_SEPX_TT_CLEAR: SepxTechs(i[0])->clear();
        return 0;
    case EE_SCREENS_SEPX_TT_CLASS: return (int32_t)gTechTree.Get(sSepxIDs[(size_t)i[0]])->mData->mUnitClass;
    case EE_SCREENS_SEPX_TT_CLASS_EXISTS: return gUnitClassTable[i[0]] != NULL;
    case EE_SCREENS_SEPX_TT_LAND_BUILDING: return gUnitClassTable[i[0]]->IsLandBuilding();
    case EE_SCREENS_SEPX_TT_AI_KIND: return (int32_t)gUnitClassTable[i[0]]->mAIKind;
    case EE_SCREENS_SEPX_TT_PUSH: SepxTechs(i[1])->push_back(sSepxIDs[(size_t)i[0]]);
        return 0;
    case EE_SCREENS_SEPX_FT_COUNT: return (int32_t)SepxTechs(i[0])->size();
    case EE_SCREENS_SEPX_FT_SHOWN: return gWorld.mPlayers[i[1]]->GetTechTree()->Get((*SepxTechs(i[0]))[(size_t)i[2]])->mData->mShowInEditor == true;
    case EE_SCREENS_SEPX_FT_OBSOLETED: return gWorld.mPlayers[i[1]]->GetTechTree()->Get((*SepxTechs(i[0]))[(size_t)i[2]])->mScenEditorObsoleted;
    case EE_SCREENS_SEPX_FONT_HEIGHT: return (int32_t)SeplFont((uint32_t)i[0])->GetHeight();
    case EE_SCREENS_SEPX_MAKE_LABEL:
        return EESEOut(i, static_cast<UIControl*>(new UITextLabel(SepxText(p), SepxFont(p), C(p).id, SepxRect(f), F(p), 0, C(p).index, (unsigned long)C(p).extra[0])));
    case EE_SCREENS_SEPX_MAKE_EDIT:
        return EESEOut(i, static_cast<UIControl*>(new UIEditBox(C(p).id, SepxFont(p), C(p).extra[0], C(p).extra[1] != 0, SepxRect(f), F(p), C(p).index, 2, C(p).extra[2] != 0, false)));
    case EE_SCREENS_SEPX_MAKE_COMBO:
        return EESEOut(i, static_cast<UIControl*>(new UIComboBox(C(p).id, 1, std::vector<UWideString>(), SepxFont(p), SepxRect(f), 400, F(p), C(p).index, 0, 2)));
    case EE_SCREENS_SEPX_MAKE_COMBO_EPOCHS:
        return EESEOut(i, static_cast<UIControl*>(new UIComboBox(C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), 400, F(p), C(p).index, 0, 2)));
    case EE_SCREENS_SEPX_MAKE_MAX_PLAYER:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellCombo(EE_SCREENS_SK_MAX_PLAYER, {}, C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), SepxFont(p)->GetHeight() << 4, F(p), C(p).index, 0, 2)));
    case EE_SCREENS_SEPX_MAKE_CHECK:
        return EESEOut(i, static_cast<UIControl*>(new UICheckBox(C(p).id, SepxText(p), SepxFont(p), SepxRect(f), F(p), C(p).index, 0, false)));
    case EE_SCREENS_SEPX_MAKE_SLIDER: return EESEOut(i, static_cast<UIControl*>(new UISlider(C(p).id, SepxRect(f), 0, F(p), C(p).index, 2)));
    case EE_SCREENS_SEPX_MAKE_UNIT_TYPE:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellRadio(EE_SCREENS_SK_UNIT_TYPES, {}, C(p).id, SepxText(p), SepxFont(p), SepxRect(f), F(p), C(p).index, 0, false, C(p).extra[0] != 0, false)));
    case EE_SCREENS_SEPX_MAKE_TECH_LIST:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellList(EE_SCREENS_SK_TECH_LIST, {}, C(p).id, std::vector<UWideString>(), SepxFont(p), false, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_SELECT:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_SELECT, {(int64_t)SepxFont(p)}, C(p).id, NULL, NULL, NULL, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_TAB:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellRadio(EE_SCREENS_SK_TAB, {(int64_t)SepxFont(p)}, C(p).id, UWideString(""), SepxFont(p), SepxRect(f), F(p), C(p).index, 3, true, C(p).extra[0] != 0, false)));
    case EE_SCREENS_SEPX_MAKE_SET_PLAYERS:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_SET_PLAYERS, {(int64_t)SepxFont(p)}, 0x144, NULL, NULL, NULL, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_COLOR:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_COLOR, {C(p).extra[0]}, C(p).id, NULL, NULL, NULL, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_DIPLOMACY:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_DIPLOMACY, {}, C(p).id, sSeplDiplomacy[0][1], sSeplDiplomacy[1][1], sSeplDiplomacy[2][1], SepxRect(f), F(p), C(p).index, 0)));
    case EE_SCREENS_SEPX_MAKE_RADIO:
        return EESEOut(i, static_cast<UIControl*>(new UIRadioButton(C(p).id, SepxText(p), SepxFont(p), SepxRect(f), F(p), C(p).index, 0, false, C(p).extra[0] != 0, false)));
    case EE_SCREENS_SEPX_MAKE_TRISTATE:
        return EESEOut(i, static_cast<UIControl*>(new UITriStateCheckBox(C(p).id, SepxText(p), SepxFont(p), SepxRect(f), F(p), C(p).index, 0)));
    case EE_SCREENS_SEPX_MAKE_OBJ_EDIT:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellEdit(EE_SCREENS_SK_OBJECT_EDIT, {}, C(p).id, SepxFont(p), C(p).extra[0], C(p).extra[1] != 0, SepxRect(f), F(p), C(p).index, 2, false, false)));
    case EE_SCREENS_SEPX_MAKE_SHELL_COMBO:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellCombo((uint32_t)i[0], {}, C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), (unsigned long)C(p).list_height, F(p), C(p).index, (unsigned long)C(p).max_chars, (unsigned long)C(p).extra[2])));
    case EE_SCREENS_SEPX_MAKE_TRIGGER_COMBO:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellCombo((uint32_t)i[0], {(int64_t)(unsigned long)C(p).number}, C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), (unsigned long)C(p).list_height, F(p), C(p).index, (unsigned long)C(p).max_chars, (unsigned long)C(p).extra[2])));
    case EE_SCREENS_SEPX_MAKE_SCENARIO_COMBO:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellCombo((uint32_t)i[0], {(int64_t)C(p).number, (int64_t)(unsigned long)C(p).string}, C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), (unsigned long)C(p).list_height, F(p), C(p).index, (unsigned long)C(p).max_chars, (unsigned long)C(p).extra[2])));
    case EE_SCREENS_SEPX_MAKE_PLAIN_COMBO:
        return EESEOut(i, static_cast<UIControl*>(new UIComboBox(C(p).id, 1, sSepxLines, SepxFont(p), SepxRect(f), (unsigned long)C(p).list_height, F(p), C(p).index, (unsigned long)C(p).max_chars, (unsigned long)C(p).extra[2])));
    case EE_SCREENS_SEPX_MAKE_BUTTON:
        return EESEOut(i, static_cast<UIControl*>(new UIButton(C(p).id, NULL, NULL, NULL, SepxRect(f), F(p), C(p).index, (unsigned long)C(p).extra[0])));
    case EE_SCREENS_SEPX_MAKE_ARROW:
        return EESEOut(i, static_cast<UIControl*>(new UIButton(C(p).id, C(p).extra[0] != 0 ? F(p)->GetManager()->GetSBBitmapRightNormal() : F(p)->GetManager()->GetSBBitmapLeftNormal(), NULL, C(p).extra[0] != 0 ? F(p)->GetManager()->GetSBBitmapRightPressed() : F(p)->GetManager()->GetSBBitmapLeftPressed(), SepxRect(f), F(p), C(p).index, 0)));
    case EE_SCREENS_SEPX_MAKE_LIST_PLAIN:
        return EESEOut(i, static_cast<UIControl*>(new UILBString(C(p).id, std::vector<UWideString>(), SepxFont(p), false, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_LIST_EFFECT:
        return EESEOut(i, static_cast<UIControl*>(new UILBString(C(p).id, std::vector<UWideString>(), SepxFont(p), true, SepxRect(f), F(p), C(p).index, 2)));
    case EE_SCREENS_SEPX_MAKE_LIST_OBJECT:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellList(EE_SCREENS_SK_UNIT_LIST, {}, C(p).id, std::vector<UWideString>(), SepxFont(p), false, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_MAKE_LIST_UNIT:
        return EESEOut(i, static_cast<UIControl*>(new EEUIShellList((uint32_t)i[0], {}, C(p).id, std::vector<UWideString>(), SepxFont(p), false, SepxRect(f), F(p), C(p).index, 3)));
    case EE_SCREENS_SEPX_ALIGN: static_cast<UITextLabel*>(H(p))->SetAlignment((unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEPX_BG: H(p)->SetBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEPX_RADIO_LABEL_BG: static_cast<UIRadioButton*>(H(p))->GetTextLabel()->SetBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_LABEL: SeplColor(static_cast<UITextLabel*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_EDIT: SeplColor(static_cast<UIEditBox*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_COMBO: SeplColor(static_cast<UIComboBox*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_LIST: SeplColor(static_cast<UILBString*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_BUTTON: SeplColor(static_cast<UIButton*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_CHECK: SeplColor(static_cast<UICheckBox*>(H(p))->GetTextLabel()->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_RADIO: SeplColor(static_cast<UIRadioButton*>(H(p))->GetTextLabel()->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COLOR_TRISTATE: SeplColor(static_cast<UITriStateCheckBox*>(H(p))->GetTextLabel()->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_EDIT_TEXT: static_cast<UIEditBox*>(H(p))->SetText(SepxText(p));
        return 0;
    case EE_SCREENS_SEPX_COMBO_TEXT_BG: static_cast<UIComboBox*>(H(p))->SetTextBoxBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEPX_COMBO_SELECT_BLUE: static_cast<UIComboBox*>(H(p))->SetListBoxSelectedBgColor(GEColor(0.0f, 0.0f, 1.0f));
        return 0;
    case EE_SCREENS_SEPX_COMBO_SELECT: static_cast<UIComboBox*>(H(p))->SetCurrentSelection((unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEPX_COMBO_ALWAYS_DIRTY: static_cast<UIComboBox*>(H(p))->SetListBoxAlwaysDirty(true);
        return 0;
    case EE_SCREENS_SEPX_SLIDER_PAGE: static_cast<UISlider*>(H(p))->SetPageSize(i[0]);
        return 0;
    case EE_SCREENS_SEPX_SLIDER_RANGE: static_cast<UISlider*>(H(p))->SetRange(i[0], i[1]);
        return 0;
    case EE_SCREENS_SEPX_SLIDER_VALUE: static_cast<UISlider*>(H(p))->SetCurrentRangeValue(i[0]);
        return 0;
    case EE_SCREENS_SEPX_LIST_SCROLL_BG: static_cast<UILBString*>(H(p))->SetScrollBarBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEPX_LIST_SELECT_BLUE: static_cast<UILBString*>(H(p))->GetSelectedBackground()->SetColor(GEColor(0.0f, 0.0f, 1.0f));
        return 0;
    case EE_SCREENS_SEPX_BUTTON_TEXT: static_cast<UIButton*>(H(p))->SetText(SepxText(p), SepxFont(p));
        return 0;
    case EE_SCREENS_SEPX_HIDE: H(p)->SetDisplayMode(kDisplayModeHidden);
        return 0;
    case EE_SCREENS_SEPX_ADD_CONTROL: F(p)->AddControl(H(p), (unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEPX_CIV_COUNT: return (int32_t)(unsigned long)ee_tech_civ_civilization_count();
    case EE_SCREENS_SEPX_CIV_NAME_ID: return gCivilizationManager.GetCivilization((unsigned long)i[0]).mNameID;
    case EE_SCREENS_SEPX_CIV_FILE: return SepxWrite(UWideString(gCivilizationManager.GetCivilization((unsigned long)i[0]).mFileName), p, i);
    case EE_SCREENS_SEPX_FILES_CLEAR: sSepxFiles.clear();
        return 0;
    case EE_SCREENS_SEPX_FILES_LIST: gCivilizationDataPath->ListFiles(UString("*") + gSECivilizationExtension, sSepxFiles);
        return 0;
    case EE_SCREENS_SEPX_FILES_COUNT: return (int32_t)sSepxFiles.size();
    case EE_SCREENS_SEPX_FILE_STEM: return SepxWrite(UWideString(SepxFile(i).GetIndexedSubstring(0, SepxFile(i).GetLength() - 5)), p, i);
    case EE_SCREENS_SEPX_PLAYER_CIV: return SepxWrite(UWideString((const char*)SepxPlayer(i)->mCivilizationFile), p, i);
    case EE_SCREENS_SEPX_PLAYER_CIV_CLEAR: SepxPlayer(i)->mCivilization.mPurchasedUpgrades.clear();
        return 0;
    case EE_SCREENS_SEPX_PLAYER_CIV_POINTS: SepxPlayer(i)->mCivilization.mAvailablePoints = SepxPlayer(i)->mCivilization.mMaxPoints;
        return 0;
    case EE_SCREENS_SEPX_PLAYER_SET_CIV: SepxPlayer(i)->mCivilizationFile = UString(std::string((const char*)p[1], (size_t)i[2]).c_str());
        return 0;
    case EE_SCREENS_SEPX_PLAYER_APPLY_CIV: EEApplyCivilizationFile(SepxPlayer(i)->mCivilizationFile, SepxPlayer(i));
        return 0;
    case EE_SCREENS_SEPX_LINES_CLEAR: sSepxLines.clear();
        return 0;
    case EE_SCREENS_SEPX_LINES_PUSH: sSepxLines.push_back(SepxTextIn(p, i));
        return 0;
    case EE_SCREENS_SEPX_COMBO_APPEND_LINES: static_cast<UIComboBox*>(c)->AppendStringArray(sSepxLines);
        return 0;
    case EE_SCREENS_SEPX_DIPLO_WIDTH: return (int32_t)SepxTexture(p)->GetWidth();
    case EE_SCREENS_SEPX_DIPLO_NEW: SepxBitmap(i) = new GEBitmap;
        return 0;
    case EE_SCREENS_SEPX_DIPLO_TEXTURE: SepxBitmap(i)->SetTexture(SepxTexture(p), SepxScreen(p));
        return 0;
    case EE_SCREENS_SEPX_DIPLO_COORDS: ee_screens_bitmap_uvs(SepxBitmap(i)->GetRust(), f[0], f[2], f[1], f[3]); return 0;
    case EE_SCREENS_SEPX_DIPLO_SCALE: ee_ge_bmp_set_xy_scale(SepxBitmap(i)->mRust, f[0], f[0]);
        return 0;
    case EE_SCREENS_SEPX_DIPLO_RELEASE: SepxBitmap(i)->Dereference();
        return 0;
    case EE_SCREENS_SEPX_DIPLO_PRESSED: SepxButton(p)->SetPressedBitmap(sSeplDiplomacy[2][i[0]]);
        return 0;
    case EE_SCREENS_SEPX_DIPLO_FOCUSED: SepxButton(p)->SetFocusedBitmap(sSeplDiplomacy[1][i[0]]);
        return 0;
    case EE_SCREENS_SEPX_DIPLO_NORMAL: SepxButton(p)->SetNormalBitmap(sSeplDiplomacy[0][i[0]]);
        return 0;
    case EE_SCREENS_SEPX_DIPLO_UPDATE_HELP: SepxButton(p)->GetForm()->UpdateHelpString();
        return 0;
    case EE_SCREENS_SEPX_SET_TEXT: sSepxText = SepxTextIn(p, i);
        return 0;
    case EE_SCREENS_SEPX_LINES_TAKE_PENDING: sSepxLines.swap(sSeplLines);
        return 0;
    case EE_SCREENS_SEPX_PENDING_CLEAR: sSeplLines.clear();
        return 0;
    case EE_SCREENS_SEPX_PENDING_PUSH: sSeplLines.push_back(SepxTextIn(p, i));
        return 0;
    case EE_SCREENS_SEPX_SETS_COUNT: return (int32_t)gUnitSetManager.GetSize();
    case EE_SCREENS_SEPX_SET_SHOWN: return gUnitSetManager.GetSet(i[0]) != NULL && gUnitSetManager.GetSet(i[0])->ShowInEditor() == true;
    case EE_SCREENS_SEPX_SET_NAME: return SepxWrite(UWideString(gUnitSetManager.GetSet(i[0])->GetName()), p, i);
    case EE_SCREENS_SEPX_SCREEN_FONT: return EESEOut(i, gSeplScreenFont);
    case EE_SCREENS_SEPX_SET_SCREEN_FONT: gSeplScreenFont = static_cast<GEFont*>(p[0]);
        return 0;
    case EE_SCREENS_SEPX_BRUSH_SIZE: return (int32_t)EEUIShell::Op(c, EE_SCREENS_SKOP_BRUSH_SIZE);
    }
    return 0;
}

// ==== EESETriggerScreen.cpp =======================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESETriggerScreen.cpp (file name inferred: no __FILE__; RTTI class
// EESETriggerScreen). The editor's trigger tab: 0x17b0b7..0x17ccf3 (ctor, the ??_G pair, dtor, the event handlers and
// slots in source order, the sub-screen factory, then the COMDATs this unit is the first user of: the list and radio
// button ??_G, EEScenarioManager::GetCondition, the events' ??_G, the hide-UI event's SetRectangles). After the "?" unit
// 0x17acf6..0x17b0b7 (a globals chain), before EESETSArea.cpp (0x17ccf3). Unit flags: the exe module set.
bool gB4C3220 = true;

// ---- the trigger tab's host (editor_tscreen.rs; EE_SCREENS_SETS_OP_*): its tab and bitmap buttons, the sub-screens,
// the views, the list

namespace {

UWideString SetsBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

std::vector<UWideString> sSetsNames;                           // EE_SCREENS_SETS_OP_NAMES' kept names
GERectangle sSetsClip;                                          // EE_SCREENS_SETS_OP_DRAW's kept clip
const GERectangle kSetsPanel(0.0f, 448.0f, 1023.0f, 606.0f);   // the tab's +0x18

}   // namespace

// The ops (editor_tscreen.rs; p: three handles, i: four integers, f: four floats; editor_trigx.rs composes the
// sequences)
extern "C" int32_t ee_screenscpp_sets(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SETS_OP_FONT_HEIGHT: return (int32_t)gU531930->GetHeight();
    case EE_SCREENS_SETS_OP_REDRAW: gUIManager->RedrawAll(); return 0;
    case EE_SCREENS_SETS_OP_STORING: gB4C3220 = i[0] != 0; return 0;
    }
    return 0;
}

// the tab's single statements (editor_trigx.rs EE_SCREENS_SETSX_*, 400..: p0 and p1 the objects, p2 the out word of
// a made or found one, i and f the numbers)
extern "C" int32_t ee_screenscpp_setsx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    UIForm* theForm = static_cast<UIForm*>(p[0]);
    UIRadioButton* t = static_cast<UIRadioButton*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SETSX_NEW_TAB:
        *theOut = new UIRadioButton(2000 + (unsigned long)i[0], SetsBytes(p[1], i[2]), gU531930,
                                    GERectangle(f[0], f[1], f[2], f[3]), theForm, (unsigned long)i[1], 2, true, i[0] == 0,
                                    false);
        return 0;
    case EE_SCREENS_SETSX_UP_CHECKED_NULL: t->SetUpCheckedBitmap(NULL); return 0;
    case EE_SCREENS_SETSX_DOWN_CHECKED_NULL: t->SetDownCheckedBitmap(NULL); return 0;
    case EE_SCREENS_SETSX_DOWN_UNCHECKED_NULL: t->SetDownUncheckedBitmap(NULL); return 0;
    case EE_SCREENS_SETSX_UP_UNCHECKED_NULL: t->SetUpUncheckedBitmap(NULL); return 0;
    case EE_SCREENS_SETSX_LABEL_RECT: t->GetTextLabel()->SetRectangle(GERectangle(f[0], f[1], f[2], f[3])); return 0;
    case EE_SCREENS_SETSX_BG_OPACITY: t->SetBgOpacity(f[0]); return 0;
    case EE_SCREENS_SETSX_RADIO_GETEXT: *theOut = t->GetTextLabel()->GetGEText(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 0: *theOut = theForm->GetManager()->GetAlphaSortUpBitmap(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 1: *theOut = theForm->GetManager()->GetAlphaSortDownBitmap(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 2: *theOut = theForm->GetManager()->GetSBBitmapUpNormal(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 3: *theOut = theForm->GetManager()->GetSBBitmapUpPressed(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 4: *theOut = theForm->GetManager()->GetSBBitmapDownNormal(); return 0;
    case EE_SCREENS_SETSX_BITMAP + 5: *theOut = theForm->GetManager()->GetSBBitmapDownPressed(); return 0;
    case EE_SCREENS_SETSX_NEW_IMAGE_BUTTON:
        *theOut = new UIButton(i[0], static_cast<GEBitmap*>(p[1]), NULL, static_cast<GEBitmap*>(*theOut),
                               GERectangle(GE2DPoint(305.0f, f[0]), static_cast<GEBitmap*>(p[1])->GetWidth(),
                                           static_cast<GEBitmap*>(p[1])->GetHeight()),
                               theForm, (unsigned long)i[1], 0);
        return 0;
    case EE_SCREENS_SETSX_NEW_SHOW_IDS:
        *theOut = static_cast<UICheckBox*>(new EEUIShellCheck(
            EE_SCREENS_SK_SHOW_IDS, {}, 0x7de, gEmptyString, gU531930,
            GERectangle(GE2DPoint(305.0f, f[0]), (float)(unsigned long)theForm->GetManager()->GetCheckOn()->GetWidth(),
                        (float)(unsigned long)theForm->GetManager()->GetCheckOn()->GetHeight()),
            theForm, (unsigned long)i[0], 0, false));
        return 0;
    case EE_SCREENS_SETSX_SCREEN_EVENT: *theOut = EECreateScreenEvent((uint32_t)i[0]); return 0;
    case EE_SCREENS_SETSX_SET_TRIGGER: static_cast<UIControl*>(p[0])->SetTriggerEvent((unsigned long)i[0], static_cast<UIEvent*>(p[1])); return 0;
    case EE_SCREENS_SETSX_EVENT_RELEASE: static_cast<UIEvent*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SETSX_ADD_CONTROL: theForm->AddControl(static_cast<UIControl*>(p[1]), 14); return 0;
    case EE_SCREENS_SETSX_NAMES_CLEAR: sSetsNames.clear(); return 0;
    case EE_SCREENS_SETSX_SUB_NAMES + EE_SCREENS_SE_TRIGGER_SCREEN_TRIGGER:
        ee_screens_setr_get_names(static_cast<EeScreensSeTrigger*>(p[1]), &sSetsNames);
        return 0;
    case EE_SCREENS_SETSX_SUB_NAMES + EE_SCREENS_SE_TRIGGER_SCREEN_CONDITION:
        ee_screens_secd_names(static_cast<EeScreensSeConditionScreen*>(p[1]), &sSetsNames);
        return 0;
    case EE_SCREENS_SETSX_SUB_NAMES + EE_SCREENS_SE_TRIGGER_SCREEN_EFFECT:
        ee_screens_sefx_names(static_cast<EeScreensSeEffectScreen*>(p[1]), &sSetsNames);
        return 0;
    case EE_SCREENS_SETSX_SUB_NAMES + EE_SCREENS_SE_TRIGGER_SCREEN_OBJECT:
        ee_screens_seob_get_names(static_cast<EeScreensSeObject*>(p[1]), &sSetsNames);
        return 0;
    case EE_SCREENS_SETSX_SUB_NAMES + EE_SCREENS_SE_TRIGGER_SCREEN_AREA: ee_screens_sear_names(static_cast<EeScreensSeArea*>(p[1]), &sSetsNames); return 0;
    case EE_SCREENS_SETSX_LIST_APPEND_NAMES: static_cast<UILBString*>(p[0])->AppendStringArray(sSetsNames); return 0;
    case EE_SCREENS_SETSX_EDITOR: *theOut = static_cast<EEUIFScenarioEditor*>(static_cast<UIControl*>(p[0])->GetForm()); return 0;
    case EE_SCREENS_SETSX_CONTROL_BY_ID: *theOut = static_cast<EEUIFScenarioEditor*>(p[0])->GetControlById((unsigned long)i[0]); return 0;
    case EE_SCREENS_SETSX_SET_DISPLAY: static_cast<UIControl*>(p[0])->SetDisplayMode((unsigned long)i[0]); return 0;
    case EE_SCREENS_SETSX_SET_GAME_VIEW: static_cast<EEUIFScenarioEditor*>(p[0])->SetGameView(GERectangle(f[0], f[1], f[2], f[3]), false); return 0;
    case EE_SCREENS_SETSX_GAME_VIEW_RECT: EESetGameViewRectangle(GERectangle(f[0], f[1], f[2], f[3])); return 0;
    case EE_SCREENS_SETSX_CHECKED_EVENT:   // (the hide-UI box's event, an EESEERust: its Rust event)
        *theOut = static_cast<EESEERust*>(t->GetTriggerEvent(kControlTriggerChecked))->mEvent;
        return 0;
    case EE_SCREENS_SETSX_SET_CHECKED: static_cast<UICheckBox*>(p[0])->SetChecked(true); return 0;
    case EE_SCREENS_SETSX_GROUP_ENABLE: static_cast<EEUIFScenarioEditor*>(p[0])->GetEntityGroupById((unsigned long)i[0])->Enable(); return 0;
    case EE_SCREENS_SETSX_CLEAR_529066: gB529066 = false; return 0;
    case EE_SCREENS_SETSX_CLEAR_FOLLOWING: gCameraFollowing = false; return 0;
    case EE_SCREENS_SETSX_CLEAR_529068: gB529068 = false; return 0;
    case EE_SCREENS_SETSX_MINIMAP: return gMiniMap != NULL;
    case EE_SCREENS_SETSX_MINIMAP_REFRESH: gMiniMap->RefreshView(); return 0;
    case EE_SCREENS_SETSX_REDRAW_ALL: gUIManager->RedrawAll(); return 0;
    case EE_SCREENS_SETSX_ALL_DIRTY: gUIManager->GetCurrentForm()->SetAllControlsDirty(); return 0;
    case EE_SCREENS_SETSX_WAS_UI_HIDDEN: return gUIManager->GetScenarioEditorForm()->GetWasUIHidden();
    case EE_SCREENS_SETSX_CLIP_PANEL: return static_cast<const GERectangle*>(p[0])->And(kSetsPanel, sSetsClip);
    case EE_SCREENS_SETSX_DRAW_PANEL:
        gUIManager->GetScenarioEditorForm()->UIForm::DrawBackground(gUIManager->GetScenarioEditorForm()->GetPanelBackground(),
                                                                    sSetsClip, GERectangle(0.0f, 0.0f, 256.0f, 256.0f),
                                                                    kSetsPanel);
        return 0;
    }
    return 0;
}

// MISSING 0x57cadf: EEScenarioManager::GetCondition's COMDAT (inline, ee/EEScenarioManager.h); no user written in this
// unit yet, so it is not emitted here

// ==== EESETSArea.cpp ==============================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESETSArea.cpp (file name inferred: no __FILE__; RTTI class EESETSArea).
// The trigger screen's area sub-screen: 0x17ccf3..0x17daa8 (ctor, ??_G, dtor, the slots in vtable order of their
// bodies with the COMDATs of their first uses: EESMArea::SetRectangle/SetAnchor, EEUIFScenarioEditor::SetPaintArea,
// EESEAPaintArea's ctor, EEScenarioManager::GetArea, then the ??_G of the base and of the two events). After
// EESETriggerScreen.cpp, before the condition controls' unit (EESETSCComboBox.cpp 0x17daa8). Unit flags: the exe
// module set.
//
// The sub-screen whole in Rust (ee_screens editor_area.rs): EESETSArea holds its object and forwards its slots with
// the base's selection. This unit is its host (ee_screenscpp_sear): the scenario's areas, the trigger tab's boxes,
// the editor's paint area, the mouse, the map's picking and the paint action.
// Sets the map rectangle the editor highlights
// (defined in this unit: every caller calls it out of line)
void EEUIFScenarioEditor::SetPaintArea(const GERectangle& inRectangle) { this->GetBrushGroup()->mRectangle = inRectangle; }

// ---- the sub-screen's host (editor_area.rs: the ops from 600; editor_trigx.rs composes the sequences)

namespace {

EEUIFScenarioEditor* SearEditor() { return gUIManager->GetScenarioEditorForm(); }

UWideString SearBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

// the point a pick or ground read takes, its tile's coordinates, the screen line and its ground location (the
// originals' locals)
GE2DPoint sSearPoint;
long sSearX = 0;
long sSearY = 0;
GE3DLine sSearLine;
GE3DPoint sSearLocation;
float sSearT = 0.0f;

}   // namespace

// the sub-screen's single statements (editor_trigx.rs EE_SCREENS_SEARX_*, 500..: p0 the area or the action, p2 the
// out word of a found or made one or a text's buffer (capacity i3), a text p1's i0 bytes)
extern "C" int32_t ee_screenscpp_searx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    EESMArea* theArea = static_cast<EESMArea*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SEAR_OP_NAMES: ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)(EE_SCENARIO_NAMES_USER_AREAS), 0, 0, &(*static_cast<std::vector<UWideString>*>(p[0]))); return 0;
    case EE_SCREENS_SEAR_OP_HIGHLIGHT: SearEditor()->GetBrushGroup()->SetIsHighlightShown(i[0] != 0); return 0;
    case EE_SCREENS_SEAR_OP_PAINT_AREA: SearEditor()->SetPaintArea(GERectangle(f[0], f[1], f[2], f[3])); return 0;
    case EE_SCREENS_SEAR_OP_UI_HIDDEN: return SearEditor()->GetIsUIHidden();
    case EE_SCREENS_SEAR_OP_IN_VIEW: return gViewport.GetViewRectangle().Contains(i[0] ? gMouse->mPosition : GE2DPoint(f[0], f[1]));
    case EE_SCREENS_SEAR_OP_PAINT_CORNER: ee_screens_sew_area_corner(static_cast<EESEARust*>(p[0])->mAction, i[0], i[1]); return 0;
    case EE_SCREENS_SEAR_OP_PAINT_RELEASE: static_cast<EESEARust*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SEARX_AREA: *theOut = gWorld.mScenarioManager->GetArea((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEARX_NAME: return EESEWrite(p[2], i[3], theArea->GetName());
    case EE_SCREENS_SEARX_TEXT: return EESEWrite(p[2], i[3], theArea->GetText());
    case EE_SCREENS_SEARX_RECT + 0: f[0] = theArea->GetRect().GetLeft(); return 0;
    case EE_SCREENS_SEARX_RECT + 1: f[0] = theArea->GetRect().GetTop(); return 0;
    case EE_SCREENS_SEARX_RECT + 2: f[0] = theArea->GetRect().GetRight(); return 0;
    case EE_SCREENS_SEARX_RECT + 3: f[0] = theArea->GetRect().GetBottom(); return 0;
    case EE_SCREENS_SEARX_ANCHOR_X: return (int32_t)theArea->GetAnchor().GetX();
    case EE_SCREENS_SEARX_ANCHOR_Y: return (int32_t)theArea->GetAnchor().GetY();
    case EE_SCREENS_SEARX_HAS: return (theArea->GetHasRectangle() ? 1 : 0) | (theArea->GetHasAnchor() ? 2 : 0);
    case EE_SCREENS_SEARX_SELECT_MODE: return (int32_t)theArea->GetSelectMode();
    case EE_SCREENS_SEARX_SET_NAME: theArea->mName = SearBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEARX_SET_TEXT: theArea->mText = SearBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEARX_GET_SELECTION: static_cast<UIComboBox*>(p[1])->GetCurrentSelection(theArea->mSelectMode); return 0;
    case EE_SCREENS_SEARX_SET_RECT: theArea->SetRectangle(GERectangle(f[0], f[1], f[2], f[3])); return 0;
    case EE_SCREENS_SEARX_SET_ANCHOR: theArea->SetAnchor(U2DPoint<long>(i[0], i[1])); return 0;
    case EE_SCREENS_SEARX_POINT: sSearPoint = i[0] != 0 ? gMouse->mPosition : GE2DPoint(f[0], f[1]); return 0;
    case EE_SCREENS_SEARX_XY_RESET: sSearX = sSearY = 0; return 0;
    case EE_SCREENS_SEARX_LOCATION_RESET: sSearLocation = GE3DPoint(); return 0;
    case EE_SCREENS_SEARX_PICK: return gWorld.mMap->PickScreenTile(sSearPoint, sSearX, sSearY, true) != NULL;
    case EE_SCREENS_SEARX_TILE_AT: *theOut = gWorld.mMap->GetTileAt(sSearPoint, sSearX, sSearY); return 0;
    case EE_SCREENS_SEARX_SCREEN_LINE: gWorld.mMap->GetScreenLine(sSearPoint, sSearLine); return 0;
    case EE_SCREENS_SEARX_SOLVE: sSearLine.SolveForZ(static_cast<EETile*>(p[0])->GetHeight(), sSearT, sSearLocation); return 0;
    case EE_SCREENS_SEARX_GROUND_X: sSearX = (long)sSearLocation.GetX(); return 0;
    case EE_SCREENS_SEARX_GROUND_Y: sSearY = (long)sSearLocation.GetY(); return 0;
    case EE_SCREENS_SEARX_X: return (int32_t)sSearX;
    case EE_SCREENS_SEARX_Y: return (int32_t)sSearY;
    case EE_SCREENS_SEARX_LBUTTON_DOWN: return UIManager::GetLMouseButton()->GetValue() > 0;
    case EE_SCREENS_SEARX_LBUTTON_PRESSED: return UIManager::GetLMouseButton()->JustPressed();
    case EE_SCREENS_SEARX_LBUTTON_UNPRESSED: return UIManager::GetLMouseButton()->JustUnpressed();
    case EE_SCREENS_SEARX_NEW_PAINT: *theOut = new EESEARust(EE_SCREENS_SEW_PAINT_AREA, NULL, i[0], i[1]); return 0;
    case EE_SCREENS_SEARX_BOUNDS_VIEW: gMouse->SetBounds(gViewport.GetViewRectangle()); return 0;
    case EE_SCREENS_SEARX_VIEW_LEFT: f[0] = gViewport.GetViewRectangle().GetLeft();
        return 0;
    case EE_SCREENS_SEARX_VIEW_TOP: f[0] = gViewport.GetViewRectangle().GetTop();
        return 0;
    case EE_SCREENS_SEARX_VIEW_RIGHT: f[0] = gViewport.GetViewRectangle().GetRight();
        return 0;
    case EE_SCREENS_SEARX_VIEW_BOTTOM: f[0] = gViewport.GetViewRectangle().GetBottom();
        return 0;
    case EE_SCREENS_SEARX_SET_EDGES: SearEditor()->GetEdgeScroll()->mEdges = GERectangle(f[0], f[1], f[2], f[3]);
        return 0;
    case EE_SCREENS_SEARX_BOUNDS_WINDOW: gMouse->SetBounds(GERectangle(0.0f, 0.0f, (float)ee_ge_win_size(gGameWindow->mRust, false), (float)ee_ge_win_size(gGameWindow->mRust, true))); return 0;
    case EE_SCREENS_SEARX_WINDOW_WIDTH: f[0] = (float)ee_ge_win_size(gGameWindow->mRust, false);
        return 0;
    case EE_SCREENS_SEARX_WINDOW_HEIGHT: f[0] = (float)ee_ge_win_size(gGameWindow->mRust, true);
        return 0;
    case EE_SCREENS_SEARX_PAINT_AREA:   // (left, top, right, bottom)
        ee_screens_sew_area(static_cast<EESEARust*>(p[0])->mAction, i);
        return 0;
    case EE_SCREENS_SEARX_PAINT_RELEASE: static_cast<EESEARust*>(p[0])->Dereference(); return 0;
    }
    return 0;
}

// ==== EESETSEffect.cpp ============================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESETSEffect.cpp (file name inferred: no __FILE__; RTTI class EESETSEffect). The
// trigger screen's effect sub-screen: 0x182629..0x182dda (ctor, ??_G, dtor, ChangeEffectAction/Type, the slots in the
// order of their bodies, the GetEffect COMDAT and EESEEChangeEffectType's ??_G), the twin of EESETSCondition.cpp.
// After EESETSEComboBox.cpp, before EESETSETAI.cpp. Unit flags: the exe module set.
// Its seven effect types (EESETSEffectType and every EESETSET* class, once EESETSETAI.cpp .. EESETSETSetObjectStance.cpp,
// 0x182dda..0x18efb7) are whole in Rust (ee_screens editor_effects.rs), as the condition screen's seven condition
// types (EESETSConditionType and its EESETSCT* classes, once EESETSConditionType.cpp; editor_conditions.rs): this
// unit keeps their two hosts, ee_screenscpp_seet and ee_screenscpp_sect, one template over the effect or condition
// screen's controls by array and index.
// The screen is whole in Rust (ee_screens editor_subscreens.rs) with its seven effect types (editor_effects.rs): the
// constructor (0x582629), the destructor (0x5829a4), ChangeEffectAction (0x582a3b), ChangeEffectType (0x582a69),
// Sort, MoveDown, MoveUp, Delete, Duplicate, Activate (0x582b22), Store (0x582b96), GetNames, Load (0x582c55), New,
// RefreshControls, Show and Hide are its slots; the class forwards.

// ------------------------------------------------------------------------------------------------ the types' host

// the place combo boxes (once EESEEvents.cpp's, EESETSETPlayer.cpp's and EESETSETGame.cpp's; the sequences are
// ee_screens editor_trigx.rs')
void FillScenarioComboBox(UIComboBox* inComboBox, UITextLabel* inLabel, bool inAreas) { ee_screens_trgx_fill_scenario(inComboBox, inLabel, inAreas); }

void FillAreaObjectComboBox(UITextLabel* inLabel, UIComboBox* inComboBox, bool inAreas) { ee_screens_trgx_fill_area_object(inLabel, inComboBox, inAreas); }

void FillPlaceComboBox(bool inAreas, UITextLabel* inLabel, UIComboBox* inComboBox) { ee_screens_trgx_fill_place(inAreas, inLabel, inComboBox); }

namespace {

// the technologies by their editor names (editor_trigx.rs tech_less: as EESETSConditionType.cpp's
// EESETSCTResearchNameLess; once EESETSETPlayer.cpp)
struct SeetTechNameLess {
    bool operator()(const long& inLeft, const long& inRight) const { return ee_screens_trgx_tech_less(inLeft, inRight); }
};

}   // namespace

// TEST ONLY: the alignment each label was last given through the host (the editor gate's `align`; the toolkit's label
// keeps it without a getter)
std::map<const void*, unsigned long> gSeetAlignments;

namespace {

std::vector<UWideString> sSeetNames[2];   // the kept names: EE_SCREENS_SEET_OP_NAMES' (0) and the sequences' (1)
std::vector<long> sSeetTechs;             // EE_SCREENS_SEET_OP_TECHS' kept technologies
UWideString sSeetText;                    // the kept formatted text (EE_SCREENS_SEETX_FORMAT_*)

UWideString SeetBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

GEFont* SeetFont(int32_t inFont) { return inFont == EE_SCREENS_SEPL_FONT_538 ? gU531938 : gU531934; }

UIControl* SeetControl(const int32_t* i) { return reinterpret_cast<UIControl*>((uintptr_t)((uint64_t)(uint32_t)i[0] | ((uint64_t)(uint32_t)i[1] << 32))); }

// the controls by array (EE_SCREENS_SEET_A_*): the effect screen's and the condition screen's records are Rust's
// (ee_screens editor_direct.rs: made, freed, their slots and the toolkit's ops); the cases below read a member
// through it

struct SeetC {
    void* mControls;
    bool mCondition;
    template <class T = UIControl>
    T* At(int32_t a, int32_t k) const
    {
        return static_cast<T*>(static_cast<UIControl*>(ee_screens_seet_slot(mControls, mCondition, (uint32_t)a, (uint32_t)k)));
    }
    UITextLabel* Label(int32_t k) const { return At<UITextLabel>(EE_SCREENS_SEET_A_LABEL, k); }
    UILBString* List(int32_t k) const { return At<UILBString>(EE_SCREENS_SEET_A_LIST, k); }
    UISlider* Slider(int32_t k) const { return At<UISlider>(EE_SCREENS_SEET_A_SLIDER, k); }
};

// The ops both hosts share that the toolkit's Rust does not answer and that are not composed in Rust
// (editor_trigx.rs: p0 the controls, p1 the entry or a handle, p2 a buffer or an out word; i0 the control array, i1
// its index, i2 and i3 the arguments; f the floats)
int32_t SeetOp(uint32_t inOp, const SeetC& c, void* const* p, int32_t* i, float* f)
{
    int32_t a = i[0];
    int32_t k = i[1];
    switch (inOp) {
    case EE_SCREENS_SEET_OP_SET_RECT: c.At(a, k)->SetRectangle(GERectangle(GE2DPoint(f[0], f[1]), GE2DPoint(f[2], f[3]))); return 0;
    case EE_SCREENS_SEET_OP_EVENT_PUSH: ee_screens_see_push_control((static_cast<EESEERust*>(static_cast<UIEvent*>(p[1])))->mEvent, static_cast<void*>(c.At(a, k))); return 0;
    case EE_SCREENS_SEET_OP_EVENT_PROCESS: static_cast<UIEvent*>(p[1])->ProcessEvent(gUIManager->GetScenarioEditorForm(), c.At(a, k)); return 0;
    case EE_SCREENS_SEET_OP_CHECK: c.At<UIRadioButton>(EE_SCREENS_SEET_A_RADIO, k)->Check(); return 0;
    case EE_SCREENS_SEET_OP_PLAYER: return (int32_t)EEUIShell::Op(c.At(EE_SCREENS_SEET_A_PLAYER, k), EE_SCREENS_SKOP_SELECTED_PLAYER);
    case EE_SCREENS_SEET_OP_SET_PLAYER: EEUIShell::Op(c.At(EE_SCREENS_SEET_A_PLAYER, k), EE_SCREENS_SKOP_SET_SELECTED_PLAYER, (uint32_t)i[2]); return 0;
    case EE_SCREENS_SEET_OP_PLAYER_FLAGS: EEUIShell::Op(c.At(EE_SCREENS_SEET_A_PLAYER, k), EE_SCREENS_SKOP_SET_FLAGS, i[2]); return 0;
    case EE_SCREENS_SEET_OP_SCEN_MODE: EEUIShell::Op(c.At(EE_SCREENS_SEET_A_SCEN, k), EE_SCREENS_SKOP_SET_MODE, i[2]); return 0;
    case EE_SCREENS_SEET_OP_LIST_INSERT: c.List(k)->InsertLine(SeetBytes(p[2], i[2]), (unsigned long)i[3]); return 0;
    case EE_SCREENS_SEET_OP_LIST_DELETE: c.List(k)->DeleteLine((unsigned long)i[2]); return 0;
    case EE_SCREENS_SEET_OP_FORM_DISPLAY:
        c.At(EE_SCREENS_SEET_A_TEXT, 0)->GetForm()->GetControlById((unsigned long)i[2])->SetDisplayMode((unsigned long)i[3]);
        return 0;
    case EE_SCREENS_SEET_OP_SLIDER_MODIFIER:
        ee_ui_slider_change_set(static_cast<UIESliderChange*>(c.Slider(k)->GetTriggerEvent(kControlTriggerRangeChanged))->mRust, 0, f[0], 0);
        return 0;
    case EE_SCREENS_SEET_OP_EVENT_RELEASE: static_cast<UIEvent*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SEET_OP_SET_NAME_BOX: gUIManager->GetScenarioEditorForm()->GetTriggerBox(false)->SetText(SeetBytes(p[2], i[2])); return 0;
    case EE_SCREENS_SEET_OP_NAME_BOX: return EESEWrite(p[2], k, gUIManager->GetScenarioEditorForm()->GetTriggerBox(false)->GetText(0));
    case EE_SCREENS_SEET_OP_NAME: return EESEWrite(p[2], k, sSeetNames[0][(size_t)i[2]]);
    case EE_SCREENS_SEET_OP_CALAMITY_COUNT: return (int32_t)EECalamityManager::GetInstance()->GetCalamityClassCount();
    case EE_SCREENS_SEET_OP_GRAPHIC_COUNT: return (int32_t)EEGraphicEffect::GetCount();
    case EE_SCREENS_SEET_OP_BEHAVIOR_COUNT: return (int32_t)(sizeof(gCPBehaviors) / sizeof(EECPBehavior));
    case EE_SCREENS_SEET_OP_UNIT_TYPE_COUNT: return (int32_t)EEUnitClass::GetUnitTypes().size();
    case EE_SCREENS_SEET_OP_UNIT_NAME: return (int32_t)gUnitClassTable[i[2]]->mNameStringID;
    case EE_SCREENS_SEET_OP_TECH: return (int32_t)sSeetTechs[(size_t)i[2]];
    case EE_SCREENS_SEET_OP_SET_TEXT_BOX: gUIManager->GetScenarioEditorForm()->GetTriggerBox(true)->SetText(SeetBytes(p[2], i[2])); return 0;
    case EE_SCREENS_SEET_OP_PLAYER_COUNT:
        return (int32_t)static_cast<EEUIFScenarioEditor*>(c.At(EE_SCREENS_SEET_A_TEXT, 0)->GetForm())->PlayerCall(EE_SCREENS_SEPL_PLAYER_COUNT);
    case EE_SCREENS_SEET_OP_SET_PLAYER_COUNT: EEUIShell::Op(c.At(EE_SCREENS_SEET_A_PLAYER, k), EE_SCREENS_SKOP_SET_PLAYER_COUNT, (uint32_t)i[2]); return 0;
    }
    return 0;
}

}   // namespace

// The effect screen's and types' host (editor_subscreens.rs, editor_effects.rs): the shared ops over the effect
// screen's controls (editor_direct.rs answers the toolkit's first, editor_trigx.rs composes the sequences); the
// effect's objects, the effects' names
extern "C" int32_t ee_screenscpp_seet(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    EESMEffect* theEffect = static_cast<EESMEffect*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEET_OP_GET_NAMES:
        ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)(EE_SCENARIO_NAMES_USER_EFFECTS), 0, 0, &(*static_cast<std::vector<UWideString>*>(p[1])));
        return 0;
    case EE_SCREENS_SEET_OP_OBJECT_COUNT: return (int32_t)theEffect->mObjects.size();
    case EE_SCREENS_SEET_OP_OBJECT: return (int32_t)theEffect->mObjects[(size_t)i[2]];
    }
    return SeetOp(inOp, SeetC{p[0], false}, p, i, f);
}

// The condition screen's and types' host (editor_subscreens.rs, editor_conditions.rs): the shared ops over the
// condition screen's controls (as the effect screen's); the conditions' names
extern "C" int32_t ee_screenscpp_sect(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEET_OP_GET_NAMES:
        ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)(EE_SCENARIO_NAMES_USER_CONDITIONS), 0, 0, &(*static_cast<std::vector<UWideString>*>(p[1])));
        return 0;
    }
    return SeetOp(inOp, SeetC{p[0], true}, p, i, f);
}

// The trigger tab family's single statements (editor_trigx.rs EE_SCREENS_SEETX_*, 0..199: the Rust composes the
// hosts' sequences; p0 and p1 the objects, i and f the numbers, p2 the out word of an object or the buffer of a
// text (capacity i3), a text passed in p1's i0 bytes, or p0's for a statement on no object)
extern "C" int32_t ee_screenscpp_seetx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    switch (inOp) {
    case EE_SCREENS_SEETX_ALIGN: static_cast<UITextLabel*>(p[0])->SetAlignment((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEETX_ALIGN_NOTE: gSeetAlignments[p[0]] = (unsigned long)i[0]; return 0;
    case EE_SCREENS_SEETX_RADIO_TEXT: static_cast<UIRadioButton*>(p[0])->SetText(SeetBytes(p[1], i[0]), SeetFont(i[1])); return 0;
    case EE_SCREENS_SEETX_CHECK_TEXT: static_cast<UICheckBox*>(p[0])->SetText(SeetBytes(p[1], i[0]), SeetFont(i[1])); return 0;
    case EE_SCREENS_SEETX_CHECK_GETEXT: *theOut = static_cast<UICheckBox*>(p[0])->GetTextLabel()->GetGEText(); return 0;
    case EE_SCREENS_SEETX_RADIO_GETEXT: *theOut = static_cast<UIRadioButton*>(p[0])->GetTextLabel()->GetGEText(); return 0;
    case EE_SCREENS_SEETX_LIST_GETEXT: *theOut = static_cast<UILBString*>(p[0])->GetGEText(); return 0;
    case EE_SCREENS_SEETX_YELLOW: static_cast<GEText*>(p[0])->SetFgColor(GEColor(254.0f / 255.0f, 247.0f / 255.0f, 32.0f / 255.0f)); return 0;
    case EE_SCREENS_SEETX_TRANSPARENT: static_cast<GEText*>(p[0])->SetIsTransparent(true); return 0;
    case EE_SCREENS_SEETX_EDIT_FONT_530: static_cast<UIEditBox*>(p[0])->GetGEText()->SetFont(gU531930); return 0;
    case EE_SCREENS_SEETX_COMBO_FONT_530: static_cast<UIComboBox*>(p[0])->GetGEText()->SetFont(gU531930); return 0;
    case EE_SCREENS_SEETX_COMBO_LIST_FONT_530: static_cast<UIComboBox*>(p[0])->GetListBox()->GetGEText()->SetFont(gU531930); return 0;
    case EE_SCREENS_SEETX_NAMES_CLEAR: sSeetNames[i[0]].clear(); return 0;
    case EE_SCREENS_SEETX_NAMES_GET: ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)i[1], 0, 0, &(sSeetNames[i[0]])); return 0;
    case EE_SCREENS_SEETX_NAMES_COUNT: return (int32_t)sSeetNames[i[0]].size();
    case EE_SCREENS_SEETX_NAMES_AT: return EESEWrite(p[2], i[3], sSeetNames[i[0]][(size_t)i[1]]);
    case EE_SCREENS_SEETX_COMBO_APPEND_NAMES: static_cast<UIComboBox*>(p[0])->AppendStringArray(sSeetNames[i[0]]); return 0;
    case EE_SCREENS_SEETX_LIST_BG_OPACITY: static_cast<UILBString*>(p[0])->SetBgOpacity(f[0]); return 0;
    case EE_SCREENS_SEETX_LIST_SCROLL_OPACITY: static_cast<UILBString*>(p[0])->SetScrollBarBgOpacity(f[0]); return 0;
    case EE_SCREENS_SEETX_EV_SCREEN: *theOut = EECreateScreenEvent((uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_EV_SEE: *theOut = static_cast<UIEvent*>(new EESEERust((uint32_t)i[0])); return 0;
    case EE_SCREENS_SEETX_EV_SLIDER: *theOut = static_cast<UIEvent*>(new UIESliderChange(static_cast<UITextLabel*>(p[0]), f[0], (long)i[0])); return 0;
    case EE_SCREENS_SEETX_EV_SLIDER_FORMAT:
        *theOut = static_cast<UIEvent*>(EESEENewSliderChange(static_cast<UITextLabel*>(p[0]), static_cast<const char*>(p[1]), f[0], f[1]));
        return 0;
    case EE_SCREENS_SEETX_EV_USE_OBJECT_AREA:
        *theOut = static_cast<UIEvent*>(
            EESEENewUseObjectArea(static_cast<UITextLabel*>(p[0]), static_cast<UIComboBox*>(p[1]), SeetControl(i)));
        return 0;
    case EE_SCREENS_SEETX_EV_OBJECTS: *theOut = static_cast<UIEvent*>(EESEENewObjects((uint32_t)i[0], p[1], p[0])); return 0;
    case EE_SCREENS_SEETX_EVENT_ADD_STRING: static_cast<UIESliderChange*>(static_cast<UIEvent*>(p[1]))->AddString(f[0], SeetBytes(p[0], i[0])); return 0;
    case EE_SCREENS_SEETX_FORMAT_NUMBER: sprintf(sSeetText, SeetBytes(p[1], i[0]), (unsigned long)(uint32_t)i[1]); return 0;
    case EE_SCREENS_SEETX_FORMAT_FLOAT: sprintf(sSeetText, static_cast<const char*>(p[0]), (double)f[0]); return 0;
    case EE_SCREENS_SEETX_KEPT_TEXT: return EESEWrite(p[2], i[3], sSeetText);
    case EE_SCREENS_SEETX_OBJECT: *theOut = gWorld.mScenarioManager->GetScenarioObject((unsigned long)(uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_OBJECT_NAME: return EESEWrite(p[2], i[3], static_cast<EESMObject*>(p[0])->mName);
    case EE_SCREENS_SEETX_TRIGGER: *theOut = gWorld.mScenarioManager->GetTrigger((unsigned long)(uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_TRIGGER_NAME: return EESEWrite(p[2], i[3], static_cast<EESMTrigger*>(p[0])->mName);
    case EE_SCREENS_SEETX_CALAMITY: *theOut = EECalamityManager::GetInstance()->GetCalamityClass((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEETX_GRAPHIC: *theOut = EEGraphicEffect::Get((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_SETTABLE: return gCPBehaviors[i[0]].mIsSettable == true ? 1 : 0;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_INT1_MIN: return gCPBehaviors[i[0]].mIntValue1Min;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_INT1_MAX: return gCPBehaviors[i[0]].mIntValue1Max;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_INT2_MIN: return gCPBehaviors[i[0]].mIntValue2Min;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_INT2_MAX: return gCPBehaviors[i[0]].mIntValue2Max;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_FLOAT_MIN: return gCPBehaviors[i[0]].mFloatSliderMin;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_FLOAT_MAX: return gCPBehaviors[i[0]].mFloatSliderMax;
    case EE_SCREENS_SEETX_BEHAVIOR + EE_SCREENS_SEET_B_FLOAT_SCALE: return gCPBehaviors[i[0]].mFloatSliderScale;
    case EE_SCREENS_SEETX_UNIT_TYPE_CLASS: *theOut = gUnitClassTable[EEUnitClass::GetUnitTypes()[(size_t)i[0]]]; return 0;
    case EE_SCREENS_SEETX_TECHS_CLEAR: sSeetTechs.clear(); return 0;
    case EE_SCREENS_SEETX_TECHS_NODE_IDS: ee_gamecpp_tech_node_ids(&gTechTree, true, 0, &sSeetTechs); return 0;
    case EE_SCREENS_SEETX_EPOCH_COUNT: return (int32_t)(long)ee_tech_epoch_count();
    case EE_SCREENS_SEETX_TECHS_PUSH: sSeetTechs.push_back((long)(unsigned long)(uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_TECHS_COUNT: return (int32_t)sSeetTechs.size();
    case EE_SCREENS_SEETX_TECHS_AT: return (int32_t)sSeetTechs[(size_t)i[0]];
    case EE_SCREENS_SEETX_TECH_SHOWN: return gTechTree.Get(i[0])->mData->mShowInEditor == true;
    case EE_SCREENS_SEETX_TECH_NO_UNIT: return gTechTree.Get(i[0])->mData->mMakesUnit == false;
    case EE_SCREENS_SEETX_TECHS_ERASE: sSeetTechs.erase(sSeetTechs.begin() + i[0]); return 0;
    case EE_SCREENS_SEETX_TECHS_SORT: std::sort(sSeetTechs.begin(), sSeetTechs.end(), SeetTechNameLess()); return 0;
    case EE_SCREENS_SEETX_TECH_NODE: *theOut = gTechTree.Get(i[0]); return 0;
    case EE_SCREENS_SEETX_CLASS_EXISTS: return gUnitClassTable[i[0]] != NULL;
    case EE_SCREENS_SEETX_CLASS_NAME_ID: return (int32_t)gUnitClassTable[i[0]]->mNameStringID;
    case EE_SCREENS_SEETX_TRIGGER_CALL: gUIManager->GetScenarioEditorForm()->TriggerCall((uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_TRIGGER_BOX: *theOut = gUIManager->GetScenarioEditorForm()->GetTriggerBox(i[0] != 0); return 0;
    case EE_SCREENS_SEETX_EFFECT_ENTRY: *theOut = gWorld.mScenarioManager->GetEffect((unsigned long)(uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_EFFECT_FIELDS: *theOut = static_cast<EeScenarioEffectFields*>(static_cast<EESMEffect*>(p[0])); return 0;
    case EE_SCREENS_SEETX_CONDITION_ENTRY: *theOut = gWorld.mScenarioManager->GetCondition((unsigned long)(uint32_t)i[0]); return 0;
    case EE_SCREENS_SEETX_CONDITION_FIELDS: *theOut = static_cast<EeScenarioConditionFields*>(static_cast<EESMCondition*>(p[0])); return 0;
    case EE_SCREENS_SEETX_EFFECT_TEXT + 0: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mNewName);
    case EE_SCREENS_SEETX_EFFECT_TEXT + 1: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mMessage);
    case EE_SCREENS_SEETX_EFFECT_TEXT + 2: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mFileName);
    case EE_SCREENS_SEETX_EFFECT_TEXT + 3: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mDescription);
    case EE_SCREENS_SEETX_EFFECT_TEXT + 4: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mText);
    case EE_SCREENS_SEETX_EFFECT_TEXT + 5: return EESEWrite(p[2], i[3], static_cast<EESMEffect*>(p[0])->mName);
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 0: static_cast<EESMEffect*>(p[0])->mNewName = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 1: static_cast<EESMEffect*>(p[0])->mMessage = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 2: static_cast<EESMEffect*>(p[0])->mFileName = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 3: static_cast<EESMEffect*>(p[0])->mDescription = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 4: static_cast<EESMEffect*>(p[0])->mText = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_EFFECT_TEXT + 5: static_cast<EESMEffect*>(p[0])->mName = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_CONDITION_TEXT + 0: return EESEWrite(p[2], i[3], static_cast<EESMCondition*>(p[0])->mChatText);
    case EE_SCREENS_SEETX_CONDITION_TEXT + 1: return EESEWrite(p[2], i[3], static_cast<EESMCondition*>(p[0])->mText);
    case EE_SCREENS_SEETX_CONDITION_TEXT + 2: return EESEWrite(p[2], i[3], static_cast<EESMCondition*>(p[0])->mName);
    case EE_SCREENS_SEETX_SET_CONDITION_TEXT + 0: static_cast<EESMCondition*>(p[0])->mChatText = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_CONDITION_TEXT + 1: static_cast<EESMCondition*>(p[0])->mText = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_CONDITION_TEXT + 2: static_cast<EESMCondition*>(p[0])->mName = SeetBytes(p[1], i[0]); return 0;
    case EE_SCREENS_SEETX_SET_OBJECTS:
        static_cast<EESMEffect*>(p[0])->mObjects.assign(static_cast<const uint32_t*>(p[1]), static_cast<const uint32_t*>(p[1]) + i[0]);
        return 0;
    case EE_SCREENS_SEETX_SM_SORT: ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_SORT, (unsigned long)i[0], 0, 0, NULL); return 0;
    case EE_SCREENS_SEETX_SM_MOVE: ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_MOVE, (unsigned long)i[0], (unsigned long)(uint32_t)i[1], i[2] != 0, NULL); return 0;
    case EE_SCREENS_SEETX_SM_DELETE: gWorld.mScenarioManager->DeleteEntry((unsigned long)i[0], (unsigned long)(uint32_t)i[1]); return 0;
    case EE_SCREENS_SEETX_SM_DUPLICATE: gWorld.mScenarioManager->DuplicateEntry((unsigned long)i[0], (unsigned long)(uint32_t)i[1]); return 0;
    case EE_SCREENS_SEETX_SM_NEW: gWorld.mScenarioManager->NewEntry((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEETX_SHELL_OP: return (int32_t)EEUIShell::Op(static_cast<UIControl*>(p[0]), (uint32_t)i[0], (uint32_t)i[1]);
    case EE_SCREENS_SEETX_CLASS_CATEGORY: return (int32_t)gUnitClassTable[i[0]]->mCategory;
    case EE_SCREENS_SEETX_CLASS_SELECTABLE_AT: return gUnitClassTable[i[0]]->mIsScenarioSelectable == true;
    case EE_SCREENS_SEETX_CLASS_COUNT: return (int32_t)EEUnitClassCount();
    }
    return 0;
}

// ==== EESETSObject.cpp ============================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESETSObject.cpp (file name inferred: no __FILE__; RTTI class EESETSObject).
// The trigger screen's object sub-screen: 0x18efb7..0x19393b (the ctor first, as EESETSArea/EESETSTrigger; then the
// out-of-line inlines it refused, the small control classes EESETSOUnitList/EESETSAMouseClick/EESETSALasso/
// EESETSAComboBox/EESETSAEditBox, the ??_G block, the dtor and the slots, the unit type sort's COMDATs and the event
// ??_Gs). After EESETSETSetObjectStance.cpp, before EESETSTrigger.cpp (0x19393b). Unit flags: the exe module set.
// Unit action names are the real EEUnitAction::sActionNames table at 0x563668.

// 0x563678: the unit action ids by name (the object screen's action combo box) are EEUnitAction::sActionIDs
// The unit type combo box's sort (0x19330c, the std::sort instantiation 0x193077..0x19370e): type 0 first, then the
// unit classes by name (provisional name; the comparison is ee_screens editor_trigx.rs unit_type_less)
struct EESETSOUnitTypeNameLess {
    bool operator()(const unsigned long& inA, const unsigned long& inB) const { return ee_screens_trgx_unit_type_less(inA, inB); }
};

// The object screen whole in Rust (ee_screens editor_object.rs): the constructor (0x58efb7), the destructor
// (0x591973), Sort, MoveDown, MoveUp, Delete, ClearUnitList, Deactivate, Refresh, Duplicate, Activate (0x591d63),
// Store (0x5920f1), GetNames, GetIsSelectOnMap, Hide, Load (0x5925a2), New, UpdateSelection (0x592ad3),
// CheckChanged, Show and MouseMove are its members; the class forwards. The control classes below stay C++, and
// this unit is the screen's host (ee_screenscpp_seob).

// ---- the host (editor_object.rs: the ops from 100; the action names and the toolkit's texts are answered in Rust,
// editor_direct.rs)

namespace {

EEUIFScenarioEditor* SeobEditor(void* inControl) { return static_cast<EEUIFScenarioEditor*>(static_cast<UIControl*>(inControl)->GetForm()); }

UWideString SeobBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

std::vector<unsigned long> sSeobTypes;   // EE_SCREENS_SEOB_OP_UNIT_TYPES' kept unit types
std::vector<unsigned long> sSeobUnits;   // EE_SCREENS_SEOB_OP_SELECT_OBJECT_UNITS' kept units

}   // namespace

// the screen's single statements (editor_trigx.rs EE_SCREENS_SEOBX_*, 200..: p0 and p1 the objects, p2 the out
// word of a made or found one, i and f the numbers, a text p1's i0 bytes)
extern "C" int32_t ee_screenscpp_seobx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    EESMObject* o = static_cast<EESMObject*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SEOB_OP_UNIT_SET_COUNT: return (int32_t)gUnitSetManager.GetSize();
    case EE_SCREENS_SEOB_OP_UNIT_SET_SHOWN: return gUnitSetManager.GetSet(i[0]) != NULL && gUnitSetManager.GetSet(i[0])->ShowInEditor() == true;
    case EE_SCREENS_SEOB_OP_CLEAR_SELECTION: SeobEditor(p[0])->ClearSelection(); return 0;
    case EE_SCREENS_SEOB_OP_PLAYER_COUNT: return (int32_t)SeobEditor(p[0])->PlayerCall(EE_SCREENS_SEPL_PLAYER_COUNT);
    case EE_SCREENS_SEOB_OP_GET_NAMES:
        ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)(EE_SCENARIO_NAMES_USER_OBJECTS), 0, 0, &(*static_cast<std::vector<UWideString>*>(p[0])));
        return 0;
    case EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID: return (int32_t) static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[0]))->GetSelectedUnit(i[0])->mUnitID;
    case EE_SCREENS_SEOB_OP_SELECTED_COUNT: return (int32_t) (unsigned long)ee_screens_sefm_selected(static_cast<const EEUIFScenarioEditor*>(static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[0])))->mRust, -1);
    case EE_SCREENS_SEOB_OP_START_SELECTION: static_cast<EESEUICTriggerSelectUnits*>(p[0])->StartSelection(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEOBX_NEW_CLICK: *theOut = new EESETSAMouseClick; return 0;
    case EE_SCREENS_SEOBX_NEW_LASSO: *theOut = new EESETSALasso; return 0;
    case EE_SCREENS_SEOBX_NEW_SELECT:
        *theOut = new EESEUICTriggerSelectUnits(static_cast<UIForm*>(p[0]), EE_SCREENS_SE_TS_OBJECT_SELECT_UNITS, (unsigned long)i[0],
                                                static_cast<EESETSAMouseClick*>(p[1]), static_cast<EESETSALasso*>(*theOut));
        return 0;
    case EE_SCREENS_SEOBX_ADD_CONTROL: static_cast<UIForm*>(p[0])->AddControl(static_cast<EESEUICTriggerSelectUnits*>(p[1]), 0); return 0;
    case EE_SCREENS_SEOBX_LASSO_RELEASE: static_cast<EESETSALasso*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SEOBX_CLICK_RELEASE: static_cast<EESETSAMouseClick*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SEOBX_TYPES_CLEAR: sSeobTypes.clear(); return 0;
    case EE_SCREENS_SEOBX_TYPES_PUSH: sSeobTypes.push_back((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEOBX_TYPES_SORT: std::sort(sSeobTypes.begin(), sSeobTypes.end(), EESETSOUnitTypeNameLess()); return 0;
    case EE_SCREENS_SEOBX_TYPES_COUNT: return (int32_t)sSeobTypes.size();
    case EE_SCREENS_SEOBX_TYPES_AT: return (int32_t)sSeobTypes[(size_t)i[0]];
    case EE_SCREENS_SEOBX_SET_PARENT: ee_scenario_en_object_set_parent(o, (long)i[1]); return 0;
    case EE_SCREENS_SEOBX_SET_NAME: o->SetName(SeobBytes(p[1], i[0])); return 0;
    case EE_SCREENS_SEOBX_SET_UNITS:
        o->SetUnits(std::vector<unsigned long>(static_cast<const uint32_t*>(p[1]), static_cast<const uint32_t*>(p[1]) + i[0]));
        return 0;
    case EE_SCREENS_SEOBX_UNITS_GET: o->GetUnits(sSeobUnits); return 0;
    case EE_SCREENS_SEOBX_UNITS_COUNT: return (int32_t)sSeobUnits.size();
    case EE_SCREENS_SEOBX_UNITS_AT: return (int32_t)sSeobUnits[(size_t)i[0]];
    case EE_SCREENS_SEOBX_WORLD_UNIT: *theOut = static_cast<EEUnit*>(gWorld.GetUnit((unsigned long)(uint32_t)i[0])); return 0;
    case EE_SCREENS_SEOBX_SELECT_UNIT: SeobEditor(p[0])->SelectUnit(static_cast<EEUnit*>(p[1])); return 0;
    case EE_SCREENS_SEOBX_SELECTED_COUNT: return (int32_t) (unsigned long)ee_screens_sefm_selected(static_cast<const EEUIFScenarioEditor*>(static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[0])))->mRust, -1);
    case EE_SCREENS_SEOBX_SELECTED_NAME_ID:
        return (int32_t) static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[0]))->GetSelectedUnit(i[0])->mUnitClass->mNameStringID;
    case EE_SCREENS_SEOBX_IN_VIEW: return gViewport.GetViewRectangle().Contains(GE2DPoint(f[0], f[1]));
    case EE_SCREENS_SEOBX_LBUTTON_JUST: return UIManager::GetLMouseButton()->JustPressed();
    case EE_SCREENS_SEOBX_RBUTTON_JUST: return UIManager::GetRMouseButton()->JustPressed();
    }
    return 0;
}

// ==== EESETSTrigger.cpp ===========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESETSTrigger.cpp (file name inferred: no __FILE__; RTTI class EESETSTrigger).
// The trigger screen's trigger sub-screen: 0x19393b..0x196ebe (ctor, its combo box class's inline ctor and
// MouseRButtonUp, the ??_G pair, the dtor, the slots and members in vtable order of their bodies, the trigger's
// GetConditionCount COMDAT, then the trigger events' ??_G). After EESETSObject.cpp (whose range ends with
// vector<UWideString>::operator= 0x1937b1), before EESETSUICBPlayer.cpp (0x196ebe). Unit flags: the exe module set.

// The trigger screen whole in Rust (ee_screens editor_trigger.rs): the constructor (0x59393b), the destructor
// (0x595fde), Sort, MoveDown, MoveUp, Delete, UpdateSecondConditionRow, UpdateSecondEffectRow, Duplicate, Activate,
// Store (0x596415), ChangeOperator, GetNames, Hide, Load (0x596785), New, RemoveEntry, ShowOperator, Show and the
// rows' steps are its members; the class forwards. EESETSTriggerUIComboBox stays C++ (above), and this unit is the
// screen's host (ee_screenscpp_setr).

// ---- the host (editor_trigger.rs: the ops from 200)

namespace {

UWideString SetrBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

UWideString sSetrText;   // the kept remove button's text (EE_SCREENS_SETRX_FORMAT_REMOVE)

}   // namespace

// the screen's single statements (editor_trigx.rs EE_SCREENS_SETRX_*, 300..: p0 the trigger or a control, p2 the out
// word of a found object or a text's buffer (capacity i3), a text p1's i0 bytes)
extern "C" int32_t ee_screenscpp_setrx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    EESMTrigger* t = static_cast<EESMTrigger*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SETR_OP_GET_NAMES: ee_scenario_en_list(gWorld.mScenarioManager, EE_SCENARIO_LS_NAMES, (unsigned long)(EE_SCENARIO_NAMES_TRIGGERS), 0, 0, &(*static_cast<std::vector<UWideString>*>(p[0]))); return 0;
    case EE_SCREENS_SETR_OP_NEW_EVENT: *static_cast<UIEvent**>(p[0]) = EECreateScreenEvent(EE_SCREENS_SE_TRIGGER_OPERATOR); return 0;
    case EE_SCREENS_SETR_OP_RELEASE_EVENT: static_cast<UIEvent*>(p[0])->Dereference(); return 0;
    case EE_SCREENS_SETRX_SET_NAME: t->SetName(SetrBytes(p[1], i[0])); return 0;
    case EE_SCREENS_SETRX_SET_TEXT: t->SetText(SetrBytes(p[1], i[0])); return 0;
    case EE_SCREENS_SETRX_NAME: return EESEWrite(p[2], i[3], t->mName);
    case EE_SCREENS_SETRX_TEXT: return EESEWrite(p[2], i[3], t->mText);
    case EE_SCREENS_SETRX_CONDITION: *theOut = t->GetCondition((unsigned long)i[0]); return 0;
    case EE_SCREENS_SETRX_CONDITION_VALUE: return (int32_t) static_cast<EESMTConditionWrapper*>(p[0])->mValue;
    case EE_SCREENS_SETRX_CONDITION_OPERATOR: return (int32_t) static_cast<EESMTConditionWrapper*>(p[0])->mOperator;
    case EE_SCREENS_SETRX_EFFECT: *theOut = t->GetEffect((unsigned long)i[0]); return 0;
    case EE_SCREENS_SETRX_EFFECT_INDEX: return (int32_t) static_cast<EESMTEffectWrapper*>(p[0])->mEffectIndex;
    case EE_SCREENS_SETRX_EFFECT_OPERATOR: return (int32_t) static_cast<EESMTEffectWrapper*>(p[0])->mOperator;
    case EE_SCREENS_SETRX_SET_CONDITION_OPERATOR: ee_scenario_trigger_member(t, EE_SCENARIO_TRM_SET_OPERATOR, 0, (int64_t)((unsigned long)i[0]), (long)i[1], 0); return 0;
    case EE_SCREENS_SETRX_SET_EFFECT_OPERATOR: t->SetEffectOperator((unsigned long)i[0], (long)i[1]); return 0;
    case EE_SCREENS_SETRX_DELETE_CONDITION: ee_scenario_trigger_member(t, EE_SCENARIO_TRM_DELETE, 0, (int64_t)((unsigned long)i[0]), 0, 0); return 0;
    case EE_SCREENS_SETRX_DELETE_EFFECT: ee_scenario_trigger_member(t, EE_SCENARIO_TRM_DELETE, 1, (int64_t)((unsigned long)i[0]), 0, 0); return 0;
    case EE_SCREENS_SETRX_FORMAT_REMOVE:
        sprintf(sSetrText, "%s %s", (const char*)SetrBytes(p[1], i[0]), (const char*)static_cast<UITextLabel*>(p[0])->GetText(0));
        return 0;
    case EE_SCREENS_SETRX_BUTTON_KEPT_TEXT: static_cast<UIButton*>(p[0])->SetText(sSetrText, gU531934); return 0;
    case EE_SCREENS_SETRX_CONDITION_IS_OBJECT:
        return gWorld.mScenarioManager->GetCondition((unsigned long)(uint32_t)i[0])->GetType() == EE_SCENARIO_SM_CONDITION_OBJECT;
    case EE_SCREENS_SETRX_CONDITION_COUNT: return (int32_t)gWorld.mScenarioManager->mConditions.size();
    case EE_SCREENS_SETRX_TRIGGER_TAB: *theOut = gUIManager->GetScenarioEditorForm()->GetTriggerTab(); return 0;
    case EE_SCREENS_SETRX_RADIO_CHECK: static_cast<UIRadioButton*>(p[0])->Check(); return 0;
    case EE_SCREENS_SETRX_COMBO_LABEL_TEXT: static_cast<UITextLabel*>(static_cast<UIComboBox*>(p[0])->GetTextLabel())->SetText(SetrBytes(p[1], i[0])); return 0;
    case EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_CONDITIONS: return (int32_t)t->GetConditionCount();
    case EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_EFFECTS: return (int32_t)t->GetEffectCount();
    case EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_ON: t->SetIsOn(i[0] != 0); return 0;
    case EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_DURATION: t->SetConditionDuration((unsigned long)(long)i[0]); return 0;
    case EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_LOOPING: t->SetIsLooping(i[0] != 0); return 0;
    case EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_CINEMATIC: t->SetIsInCinematic(i[0] != 0); return 0;
    case EE_SCREENS_SETRX_SET_CONDITION: ee_scenario_trigger_member(t, EE_SCENARIO_TRM_SET, 0, (int64_t)((unsigned long)i[0]), i[1] != 0, (int64_t)((unsigned long)i[2])); return 0;
    case EE_SCREENS_SETRX_SET_EFFECT: ee_scenario_trigger_member(t, EE_SCENARIO_TRM_SET, 1, (int64_t)((unsigned long)i[0]), (int64_t)(unsigned long)((long)i[1]), (int64_t)((unsigned long)i[2])); return 0;
    }
    return 0;
}

// ==== EESEUnit.cpp ================================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EESEUnit.cpp (file name inferred: no __FILE__; RTTI class EESEUnit). The scenario
// editor's unit tab: 0x199afd..0x19cc39. Its helper controls first, in definition order (EEUIFSELBUnitList,
// EEUIFSELBCargoList, EEUIFSEBUnitType, EEUIFSEBRotation, EEUIFSEBRemoveCargo: not alphabetical, so one unit), then
// the tab's ctor, the inline action ctors it refused, the members, and EEUIBuildWall's ctor COMDAT (first user: the
// ctor) with the build modes' ??_Gs. After EESEUITechListBox.cpp, before EEUIFScenarioEditor.cpp (0x19cc39). Unit
// flags: the exe module set.
// cdecl helpers of other units (provisional names; types inferred)
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer);  // 0x23eb4c (wall ghosts)
void EEClearGateHighlights(EEPlayer* inPlayer, long inUnitType);  // 0x21176e: restores the colour of inPlayer's walls
bool EEFindGateWall(const EETileCoordinate& inTile, long& ioDirection);  // 0x2116a2: a gate fits on inTile's wall

// The upgrade panel is a real 0x60-byte class (new at 0x59b976 in the tab's ctor); both its ctor counters
// are mutable
#include "ee/EEStringIDs.h"

// The sort radio buttons' event (RTTI EEUIFSEESortUnitList > UIEvent; vtable 0x444e88; new 0xc): an EESEERust
// (ee_screens editor_events.rs)

// (the unit tab's controls are shell kinds: ee_game shells_unit.rs)

// (the unit type buttons' cell width, the .rdata float 0x444e7c: editor_seunx.rs's W)

// ---- the unit tab's host (editor_unit.rs; EE_SCREENS_SEUN_OP_*): the tab's own controls, the actions, the world,
// the mouse, the build tools and the unit classes

namespace {

EEUIFScenarioEditor* SeunEditor(void* inControl) { return static_cast<EEUIFScenarioEditor*>(static_cast<UIControl*>(inControl)->GetForm()); }

EESEUnit* SeunTab(void* inTab) { return static_cast<EESEUnit*>(inTab); }

// the click and the lasso (EEActions) as their classes; the pair of them a statement takes
EESEAMouseClick* SeunClick(void* inAction) { return static_cast<EESEAMouseClick*>(static_cast<EEAction*>(inAction)); }

EESEALasso* SeunLasso(void* inAction) { return static_cast<EESEALasso*>(static_cast<EEAction*>(inAction)); }

void* const* SeunPair(void* inPair) { return static_cast<void* const*>(inPair); }

// the statements' locals (editor_seunx.rs): a string, the wall's tiles
UWideString sSeunxText;
std::vector<EETileCoordinate> sSeunxTiles;

}   // namespace

// The unit tab's host (editor_unit.rs EE_SCREENS_SEUN_OP_*, from 300; p: three handles, i: four integers, f: four
// floats; the class table's count and placement flags are Rust's, ee_game editor_world.rs) and its single statements
// (editor_seunx.rs EE_SCREENS_SEUNX_*: p0 the made object's out slot, else as named; the Rust composes the host's
// sequences; the type buttons' texture coordinates are Rust's, ee_render bmpobj.rs)
extern "C" int32_t ee_screenscpp_seunx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEUN_OP_SORT_EVENT: EESEOutSlot(p) = static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_SORT_UNIT_LIST)); return 0;
    case EE_SCREENS_SEUN_OP_GATE_HIGHLIGHTS:
        EEClearGateHighlights(gWorld.GetPlayer(SeunTab(p[0])->mBuildGate.mPlayer), SeunTab(p[0])->mBuildGate.mWallType);
        return 0;
    case EE_SCREENS_SEUN_OP_REDRAW: static_cast<UIControl*>(p[0])->GetForm()->GetManager()->RedrawAll(); return 0;
    case EE_SCREENS_SEUN_OP_CLEAR_SELECTION: SeunEditor(p[0])->ClearSelection(); return 0;
    case EE_SCREENS_SEUN_OP_SHOW_UNIT: ee_screens_seup_show(p[0], p[1]); return 0;
    case EE_SCREENS_SEUN_OP_TYPE_MODE: return ee_screens_shell_unit_type_mode();
    case EE_SCREENS_SEUN_OP_LIST_TOP: static_cast<UILBString*>(p[0])->SetScrollBarCurrentRange(0); return 0;
    case EE_SCREENS_SEUN_OP_CARGO_CLEAR: EEUIShell::Op(static_cast<UIControl*>(p[0]), EE_SCREENS_SKOP_CARGO_CLEAR); return 0;
    case EE_SCREENS_SEUN_OP_SELECTED_COUNT: return (int32_t)(unsigned long)ee_screens_sefm_selected(static_cast<const EEUIFScenarioEditor*>(SeunEditor(p[1]))->mRust, -1);
    case EE_SCREENS_SEUN_OP_CARGO_ADD:
        EEUIShell::Op(static_cast<UIControl*>(p[0]), EE_SCREENS_SKOP_CARGO_ADD, (int64_t)SeunEditor(p[1])->GetSelectedUnit((unsigned long)i[0])->mComplexUnit->mCargo.mData[(unsigned long)i[1]]);
        return 0;
    case EE_SCREENS_SEUN_OP_GATE_PLAYER:   // (the build tools' Cancel: editor_unit.rs cancel_gate, cancel_wall)
        EESEOutSlot(p) = gWorld.mPlayers[static_cast<EEUIBuildGate*>(p[1])->mPlayer];
        return 0;
    case EE_SCREENS_SEUN_OP_WALL_PLAYER: EESEOutSlot(p) = gWorld.mPlayers[static_cast<EEUIBuildWall*>(p[1])->mPlayer]; return 0;
    case EE_SCREENS_SEUN_OP_UNLOAD_GATE:
        static_cast<EEPlayer*>(p[1])->UnloadUnitClassMedia(static_cast<EEUnitClass*>(static_cast<EEUIBuildGate*>(p[2])->mUnitClass)->mUnitType);
        return 0;
    case EE_SCREENS_SEUN_OP_UNLOAD_WALL:
        static_cast<EEPlayer*>(p[1])->UnloadUnitClassMedia(static_cast<EEPlayer*>(p[1])->mTechnologies->GetData(static_cast<EEUIBuildWall*>(p[2])->mTechnology)->mUnitClass);
        return 0;
    case EE_SCREENS_SEUN_OP_LIST_SORT: EEUIShell::Op(static_cast<UIControl*>(p[0]), EE_SCREENS_SKOP_UL_SORT, i[0]); return 0;
    case EE_SCREENS_SEUN_OP_LIST_EMPTY: EEUIShell::Op(static_cast<UIControl*>(p[0]), EE_SCREENS_SKOP_UL_CLEAR); return 0;
    case EE_SCREENS_SEUN_OP_LIST_ADD: EEUIShell::Op(static_cast<UIControl*>(p[0]), EE_SCREENS_SKOP_UL_ADD, i[0]); return 0;
    case EE_SCREENS_SEUN_OP_IN_VIEW: return gViewport.GetViewRectangle().Contains(GE2DPoint(f[0], f[1])) ? 1 : 0;
    case EE_SCREENS_SEUN_OP_START_SELECTION: static_cast<EEUICSelectUnits*>(p[0])->StartSelection(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEUN_OP_START_COMMAND: static_cast<EESEUICCommandUnits*>(p[0])->StartCommand(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEUN_OP_ROTATION_KEYS: static_cast<UIControl*>(p[0])->UpdateKeyboard(); return 0;
    case EE_SCREENS_SEUNX_NEW_BITMAP: EESEOutSlot(p) = new GEBitmap; return 0;
    case EE_SCREENS_SEUNX_BUTTON_TEXTURE: EESEOutSlot(p) = static_cast<EEUIFScenarioEditor*>(EESEForm(p))->GetButtonTexture(); return 0;
    case EE_SCREENS_SEUNX_TEXTURE_WIDTH: return (int32_t)static_cast<GETexture*>(p[1])->GetWidth();
    case EE_SCREENS_SEUNX_BITMAP_TEXTURE_FORM:
        static_cast<GEBitmap*>(p[0])->SetTexture(static_cast<GETexture*>(p[1]), static_cast<UIForm*>(p[2])->GetManager()->GetScreen());
        return 0;
    case EE_SCREENS_SEUNX_BITMAP_RUST: EESEOutSlot(p) = static_cast<GEBitmap*>(p[1])->GetRust(); return 0;
    case EE_SCREENS_SEUNX_BITMAP_SCALE: ee_ge_bmp_set_xy_scale(static_cast<GEBitmap*>(p[1])->mRust, f[0], f[1]); return 0;
    case EE_SCREENS_SEUNX_TYPE_RADIO:   // i: index, id, checked; f the rectangle
        EESEOutSlot(p) = static_cast<UIRadioButton*>(new EEUIShellRadio(EE_SCREENS_SK_UNIT_TYPE_BUTTON, {}, i[1], UWideString(""), gU531930,
                                                                         EESERect(f), EESEForm(p), i[0], 0, true, i[2] != 0, false));
        return 0;
    case EE_SCREENS_SEUNX_RADIO_UP_CHECKED: static_cast<UIRadioButton*>(p[1])->SetUpCheckedBitmap(static_cast<GEBitmap*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_RADIO_DOWN_CHECKED: static_cast<UIRadioButton*>(p[1])->SetDownCheckedBitmap(static_cast<GEBitmap*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_RADIO_DOWN_UNCHECKED: static_cast<UIRadioButton*>(p[1])->SetDownUncheckedBitmap(static_cast<GEBitmap*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_RADIO_UP_UNCHECKED: static_cast<UIRadioButton*>(p[1])->SetUpUncheckedBitmap(static_cast<GEBitmap*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_RADIO_NO_FOCUS: static_cast<UIRadioButton*>(p[1])->SetFocusedBitmap(NULL); return 0;
    case EE_SCREENS_SEUNX_RADIO_DRAW_OFFSET: static_cast<UIRadioButton*>(p[1])->SetBitmapDrawOffset(GE2DPoint(0.0f, 0.0f)); return 0;
    case EE_SCREENS_SEUNX_RADIO_TRIGGER: static_cast<UIRadioButton*>(p[1])->SetTriggerEvent(kControlTriggerButtonUp, static_cast<UIEvent*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_RADIO_STRING_ID: static_cast<UIRadioButton*>(p[1])->SetStringTableID((unsigned long)i[0]); return 0;
    case EE_SCREENS_SEUNX_ADD_RADIO: EESEForm(p)->AddControl(static_cast<UIRadioButton*>(p[2]), (unsigned long)i[0]); return 0;
    case EE_SCREENS_SEUNX_STRING_REMOVE: gResource->GetString(IDS_SE_REMOVE, sSeunxText); return 0;
    case EE_SCREENS_SEUNX_NEW_BUTTON:   // the remove cargo and rotation buttons: i index, kind, id, border; f the rectangle
        EESEOutSlot(p) = static_cast<UIButton*>(new EEUIShellButton(i[1], {}, i[2], NULL, NULL, NULL, EESERect(f), EESEForm(p), i[0], i[3]));
        return 0;
    case EE_SCREENS_SEUNX_BUTTON_SET_TEXT: static_cast<UIButton*>(p[1])->SetText(sSeunxText, gSeplScreenFont); return 0;
    case EE_SCREENS_SEUNX_BUTTON_OPAQUE: static_cast<UIButton*>(p[1])->SetBgOpacity(1.0f); return 0;
    case EE_SCREENS_SEUNX_BUTTON_TEXT_WHITE: static_cast<UIButton*>(p[1])->GetGEText()->SetFgColor(GEColor(1.0f, 1.0f, 1.0f)); return 0;
    case EE_SCREENS_SEUNX_BUTTON_TEXT_TRANSPARENT: static_cast<UIButton*>(p[1])->GetGEText()->SetIsTransparent(true); return 0;
    case EE_SCREENS_SEUNX_ADD_BUTTON: EESEForm(p)->AddControl(static_cast<UIButton*>(p[2]), (unsigned long)i[0]); return 0;
    case EE_SCREENS_SEUNX_ROTATION_STRING: static_cast<UIButton*>(p[1])->SetStringTableID(IDS_ROTATE); return 0;
    case EE_SCREENS_SEUNX_ACTION_CLICK: EESEOutSlot(p) = static_cast<EEAction*>(new EESEAMouseClick); return 0;
    case EE_SCREENS_SEUNX_ACTION_LASSO: EESEOutSlot(p) = static_cast<EEAction*>(new EESEALasso); return 0;
    case EE_SCREENS_SEUNX_ACTION_PLACE_UNIT: EESEOutSlot(p) = static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_PLACE_UNIT)); return 0;
    case EE_SCREENS_SEUNX_ACTION_PLACE_GATE: EESEOutSlot(p) = static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_PLACE_GATE)); return 0;
    case EE_SCREENS_SEUNX_ACTION_PLACE_WALL: EESEOutSlot(p) = static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_PLACE_WALL)); return 0;
    case EE_SCREENS_SEUNX_ACTION_MOVE_UNIT: EESEOutSlot(p) = static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_MOVE_UNIT)); return 0;
    case EE_SCREENS_SEUNX_SELECT_UNITS:   // p2 the click and the lasso
        EESEOutSlot(p) = new EEUICSelectUnits(EESEForm(p), 0x3f6, i[0], SeunClick(SeunPair(p[2])[0]), SeunLasso(SeunPair(p[2])[1]));
        return 0;
    case EE_SCREENS_SEUNX_ADD_SELECT_UNITS: EESEForm(p)->AddControl(static_cast<EEUICSelectUnits*>(p[2]), 0); return 0;
    case EE_SCREENS_SEUNX_COMMAND_UNITS: EESEOutSlot(p) = new EESEUICCommandUnits(EESEForm(p), 0x3f7, i[0], SeunClick(p[2])); return 0;
    case EE_SCREENS_SEUNX_ADD_COMMAND_UNITS: EESEForm(p)->AddControl(static_cast<EESEUICCommandUnits*>(p[2]), 0); return 0;
    case EE_SCREENS_SEUNX_LOAD_SCENUNIT:
        EESEOutSlot(p) = gTextureManager->LoadTexture("textures\\scenunit",
                                               GETextureDescription{1, 0, gTexturePixelDepth, 0, false, false, true, false});
        return 0;
    case EE_SCREENS_SEUNX_TEX_FRAME: ee_ge_tex_set_frame(static_cast<GETexture*>(p[1])->mRust, 0); return 0;
    case EE_SCREENS_SEUNX_TEX_ALPHA: static_cast<GETexture*>(p[1])->SetStageAlphaMode(kStageOpTexture, -1); return 0;
    case EE_SCREENS_SEUNX_TEX_COLOR: static_cast<GETexture*>(p[1])->SetStageColorMode(kStageOpTexture, -1); return 0;
    case EE_SCREENS_SEUNX_TEX_MIN: static_cast<GETexture*>(p[1])->SetStageMinFilterMode(0, -1); return 0;
    case EE_SCREENS_SEUNX_TEX_MAG: static_cast<GETexture*>(p[1])->SetStageMagFilterMode(0, -1); return 0;
    case EE_SCREENS_SEUNX_TEX_MIP: static_cast<GETexture*>(p[1])->SetStageMipFilterMode(kMipFilterNone, -1); return 0;
    case EE_SCREENS_SEUNX_TEX_BIAS: ee_ge_tex_set_stage_bias(static_cast<GETexture*>(p[1])->mRust, -1.0f); return 0;
    case EE_SCREENS_SEUNX_TEX_WRAP: static_cast<GETexture*>(p[1])->SetStageTextureAddressingMode(kAddressingWrap, -1); return 0;
    case EE_SCREENS_SEUNX_BITMAP_TEXTURE_SCREEN: static_cast<GEBitmap*>(p[1])->SetTexture(static_cast<GETexture*>(p[2]), gScreenIndex); return 0;
    case EE_SCREENS_SEUNX_UPGRADE_PANEL:
        EESEOutSlot(p) = ee_screens_seup_new(static_cast<unsigned long*>(p[2]), static_cast<unsigned long*>(p[2]) + 1, EESEForm(p));
        return 0;
    case EE_SCREENS_SEUNX_RELEASE_ACTION: static_cast<EEAction*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SEUNX_RELEASE_BITMAP: static_cast<GEBitmap*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SEUNX_RELEASE_EVENT: static_cast<UIEvent*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SEUNX_DELETE_PANEL: ee_screens_seup_free(p[1]); return 0;
    case EE_SCREENS_SEUNX_LOCK_ENTER: gWorld.mGhostUnitsLock->Enter(); return 0;
    case EE_SCREENS_SEUNX_LOCK_LEAVE: gWorld.mGhostUnitsLock->Leave(); return 0;
    case EE_SCREENS_SEUNX_CLEAR_GHOSTS: ee_gamecpp_world_clear_ghosts(&gWorld); return 0;
    case EE_SCREENS_SEUNX_PREVIEW_PLACEMENT: EEPreviewPlacement(gMouse->mPosition); return 0;
    case EE_SCREENS_SEUNX_MOUSE_TILE:
        EEPointUnitOrTileXY(gMouse->mPosition, *static_cast<EETile**>(p[0]), *static_cast<long*>(p[1]),
                            *static_cast<long*>(p[2]), true);
        return 0;
    case EE_SCREENS_SEUNX_TILES_CLEAR: sSeunxTiles.clear(); return 0;
    case EE_SCREENS_SEUNX_TILES_PUSH: sSeunxTiles.push_back(EETileCoordinate((long)i[0], (long)i[1])); return 0;
    case EE_SCREENS_SEUNX_PREVIEW_WALL: EEPreviewWall(sSeunxTiles, SeunTab(p[1])->mBuildWall.mTechnology, SeunTab(p[1])->mBuildWall.mPlayer); return 0;
    case EE_SCREENS_SEUNX_FIND_GATE_WALL: return EEFindGateWall(EETileCoordinate((long)i[0], (long)i[1]), *static_cast<long*>(p[2]));
    case EE_SCREENS_SEUNX_CREATE_GATE:
        ee_units_ghost_create_gate(0.0f, static_cast<EEUnitClass*>(SeunTab(p[1])->mBuildGate.mUnitClass), gWorld.GetPlayer(SeunTab(p[1])->mBuildGate.mPlayer));
        return 0;
    case EE_SCREENS_SEUNX_PREVIEW_GATE: EEGhostUnit::PreviewGate(gMouse->mPosition, *static_cast<long*>(p[2])); return 0;
    case EE_SCREENS_SEUNX_GAME_VIEW: EESetGameViewRectangle(GERectangle(f[0], f[1], f[2], f[3])); return 0;
    case EE_SCREENS_SEUNX_CLEAR_B529066: gB529066 = false; return 0;
    case EE_SCREENS_SEUNX_CLEAR_FOLLOWING: gCameraFollowing = false; return 0;
    case EE_SCREENS_SEUNX_CLEAR_B529068: gB529068 = false; return 0;
    case EE_SCREENS_SEUNX_MINIMAP: return gMiniMap != NULL;
    case EE_SCREENS_SEUNX_MINIMAP_REFRESH: gMiniMap->RefreshView(); return 0;
    case EE_SCREENS_SEUNX_REDRAW_ALL: gUIManager->RedrawAll(); return 0;
    case EE_SCREENS_SEUNX_ALL_DIRTY: gUIManager->GetCurrentForm()->SetAllControlsDirty(); return 0;
    case EE_SCREENS_SEUNX_PANEL_AND:   // the clipped panel into *p0
        return SeunTab(p[1])->mPanelRectangle.And(*static_cast<const GERectangle*>(p[2]), *static_cast<GERectangle*>(p[0]));
    case EE_SCREENS_SEUNX_DRAW_PANEL:   // p0 the clipped panel
        SeunTab(p[1])->mForm->DrawBackground(static_cast<GEBitmap*>(p[2]), *static_cast<GERectangle*>(p[0]),
                                             GERectangle(0.0f, 0.0f, 255.0f, 255.0f), SeunTab(p[1])->mPanelRectangle);
        return 0;
    case EE_SCREENS_SEUNX_ROTATION_ANGLE: return (int32_t)(uint32_t)EEUIShell::Op(static_cast<UIControl*>(p[1]), EE_SCREENS_SKOP_ROTATION_ANGLE);
    case EE_SCREENS_SEUNX_PANEL_LEFT: SeunTab(p[1])->mPanelRectangle.SetLeft(f[0]); return 0;
    case EE_SCREENS_SEUNX_PANEL_TOP: SeunTab(p[1])->mPanelRectangle.SetTop(f[0]); return 0;
    case EE_SCREENS_SEUNX_PANEL_RIGHT: SeunTab(p[1])->mPanelRectangle.SetRight(f[0]); return 0;
    case EE_SCREENS_SEUNX_PANEL_BOTTOM: SeunTab(p[1])->mPanelRectangle.SetBottom(f[0]); return 0;
    case EE_SCREENS_SEUNX_PANEL_DIRTY:
        static_cast<UIControl*>(p[2])->GetForm()->GetManager()->AddDirtyRectangle(SeunTab(p[1])->mPanelRectangle,
                                                                                 static_cast<UIControl*>(p[2])->GetForm());
        return 0;
    case EE_SCREENS_SEUNX_GATE_FIELDS: EESEOutSlot(p) = &SeunTab(p[1])->mBuildGate; return 0;
    case EE_SCREENS_SEUNX_WALL_FIELDS: EESEOutSlot(p) = &SeunTab(p[1])->mBuildWall; return 0;
    case EE_SCREENS_SEUNX_PLAYER: EESEOutSlot(p) = gWorld.GetPlayer(i[0]); return 0;
    case EE_SCREENS_SEUNX_TYPE_AT: return (int32_t)(long)EEUIShell::Op(static_cast<UIControl*>(p[1]), EE_SCREENS_SKOP_UL_TYPE_AT, (unsigned long)i[0]);
    case EE_SCREENS_SEUNX_NODE_UNIT_CLASS: return (int32_t)ee_gamecpp_tech_obj_unit_class(static_cast<EETechTreeNode*>(p[1]), 0);
    case EE_SCREENS_SEUNX_POST_402:
        SeunEditor(p[1])->GetLoadThread()->Post402(reinterpret_cast<void*>((long)i[0]), reinterpret_cast<void*>((long)i[1]));
        return 0;
    case EE_SCREENS_SEUNX_SELECTED_COMPLEX: EESEOutSlot(p) = SeunEditor(p[1])->GetSelectedUnit((unsigned long)i[0])->mComplexUnit; return 0;
    case EE_SCREENS_SEUNX_CARGO_UNITS: return (int32_t)static_cast<EEComplexUnit*>(p[1])->GetNumCargoUnits();
    case EE_SCREENS_SEUNX_L_DOUBLE: return UIManager::GetLMouseButton()->JustDoublePressed();
    case EE_SCREENS_SEUNX_L_PRESSED: return UIManager::GetLMouseButton()->JustPressed();
    case EE_SCREENS_SEUNX_L_RELEASED: return UIManager::GetLMouseButton()->JustUnpressed();
    case EE_SCREENS_SEUNX_L_DOWN: return UIManager::GetLMouseButton()->GetValue() != 0;
    case EE_SCREENS_SEUNX_R_PRESSED: return UIManager::GetRMouseButton()->JustPressed();
    case EE_SCREENS_SEUNX_R_RELEASED: return UIManager::GetRMouseButton()->JustUnpressed();
    case EE_SCREENS_SEUNX_PICK_UNIT: EESEOutSlot(p) = gUnitPicker.PickUnit(GE2DPoint(f[0], f[1]), 0); return 0;
    case EE_SCREENS_SEUNX_UNIT_DEREFERENCE: static_cast<EEUnit*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SEUNX_GET_UNIT: EESEOutSlot(p) = static_cast<EEUnit*>(gWorld.GetUnit((unsigned long)(uint32_t)i[0])); return 0;
    case EE_SCREENS_SEUNX_GATE_WALL_OF_UNIT: SeunTab(p[1])->mBuildGate.mWallType = ee_gamecpp_tech_obj_unit_class(static_cast<EEUnit*>(p[2])->GetTechTreeNode(), 0); return 0;
    case EE_SCREENS_SEUNX_UNIT_KILL: static_cast<EEUnit*>(p[1])->Kill(0, 0, 0); return 0;
    case EE_SCREENS_SEUNX_GATE_UPDATE: EEUIBuildGateUpdate(&SeunTab(p[1])->mBuildGate, GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEUNX_WALL_UPDATE: EEUIBuildWallUpdate(&SeunTab(p[1])->mBuildWall, GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEUNX_KEY_DELETE: gISKeyboard->GetEntity(kKeyDelete, *static_cast<ISEntity**>(p[0])); return 0;
    case EE_SCREENS_SEUNX_KEY_SHIFT: gISKeyboard->GetEntity(kKeyShift, *static_cast<ISEntity**>(p[0])); return 0;
    case EE_SCREENS_SEUNX_KEY_PRESSED: return static_cast<ISEntity*>(p[1])->JustPressed();
    case EE_SCREENS_SEUNX_KEY_DOWN: return static_cast<ISEntity*>(p[1])->GetValue() != 0;
    case EE_SCREENS_SEUNX_CURRENT_PLAYER: return (int32_t)gWorld.GetCurrentPlayer()->GetPlayerID();
    case EE_SCREENS_SEUNX_DELETE_ACTION:   // i: the shift flag, the player
        EESEOutSlot(p) = static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_DELETE_UNIT, NULL, -1, i[1], i[0] != 0));
        return 0;
    }
    return 0;
}

// the editor's gate and wall placement modes (once EESETSUICBPlayer.cpp): the unit tab places or ends them
// (their Cancel and Build: the placements' records' own, mEditor; placement_ffi.rs calls these)
extern "C" void ee_screenscpp_se_gate_build() { gUIManager->GetScenarioEditorForm()->UnitCall(EE_SCREENS_SEUN_PLACE_GATE); }
extern "C" void ee_screenscpp_se_gate_cancel(void* inGate)
{ gUIManager->GetScenarioEditorForm()->UnitCall(EE_SCREENS_SEUN_CANCEL_GATE, 0, inGate); }   // (editor_unit.rs cancel_gate)
extern "C" void ee_screenscpp_se_wall_build() { gUIManager->GetScenarioEditorForm()->UnitCall(EE_SCREENS_SEUN_PLACE_WALL); }
extern "C" void ee_screenscpp_se_wall_cancel(void* inWall)
{ gUIManager->GetScenarioEditorForm()->UnitCall(EE_SCREENS_SEUN_CANCEL_WALL, 0, inWall); }   // (editor_unit.rs cancel_wall)

// ==== EEUIFScenarioEditor.cpp =====================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFScenarioEditor.cpp (file name inferred: no __FILE__; RTTI class
// EEUIFScenarioEditor). The scenario editor's main form: 0x19cc39..0x1a0315 (its events' handlers, the ctor, the
// members, then the inline event classes; the parts once kept as EEUIEGrabScroll.cpp 0x19e2d2 and the head of
// EEUIEOpenCivBuilder.cpp 0x19eba9 are one unit with it). After EESEUnit.cpp. Unit flags: the exe module set.
//
// The form whole in Rust (ee_screens editor_form.rs): EEUIFScenarioEditor holds its object (the controls, events,
// tabs, state and selection as slots) and forwards; the trigger-only save (Ctrl+S, once EEUIESaveScenarioTriggersOnly)
// is an EESEERust whose report Rust writes over the scenario's records. The form's host is Rust too (editor_sefmx.rs:
// the controls only the form makes and the world it reads and posts to, composed of this unit's single statements,
// ee_screenscpp_sefmx).
static_assert(sizeof(EEUIFSEBrushGroup) == sizeof(EeScreensSeBrushGroup) &&
                  offsetof(EEUIFSEBrushGroup, mButtons) == offsetof(EeScreensSeBrushGroup, buttons) &&
                  offsetof(EEUIFSEBrushGroup, mTitle) == offsetof(EeScreensSeBrushGroup, title) &&
                  offsetof(EEUIFSEBrushGroup, mBrushSize) == offsetof(EeScreensSeBrushGroup, brush_size) &&
                  offsetof(EEUIFSEBrushGroup, mIsCentered) == offsetof(EeScreensSeBrushGroup, centered),
              "editor_seplx.rs's brush group");
extern bool gSightUpdatesEnabled;

// Draws the full-view background or the bottom panel, then the current tab group; returns the full view's result
long EEUIFScenarioEditor::DrawBackground(const GERectangle& inRectangle)
{
    float theRectangle[4] = {inRectangle.GetLeft(), inRectangle.GetTop(), inRectangle.GetRight(), inRectangle.GetBottom()};
    return ee_screens_sefm_call(this->mRust, EE_SCREENS_SEFM_DRAW_BACKGROUND, 0, NULL, theRectangle);
}

// Sets the editor's game view rectangle and disables the current tab group while the UI is hidden
void EEUIFScenarioEditor::SetGameView(const GERectangle& inRectangle, bool inIsUIHidden)
{
    float theRectangle[4] = {inRectangle.GetLeft(), inRectangle.GetTop(), inRectangle.GetRight(), inRectangle.GetBottom()};
    ee_screens_sefm_call(this->mRust, EE_SCREENS_SEFM_SET_GAME_VIEW, inIsUIHidden ? 1 : 0, NULL, theRectangle);
}

// ---- the form's host (editor_form.rs: the ops from 800)

namespace {

// the keys the form reads or binds (editor_form.rs EE_SCREENS_SEFM_KEY_*)
const unsigned long sSefmKeys[EE_SCREENS_SEFM_KEY_COUNT] = {
    kKeySemicolon, kKeySlash, kKeyT, kKeyShift, kKeyAlt, kKey1, kKey2, kKey3, kKey4, kKey5, kKey6, kKey7, kKey8,
    kKeyRBracket, kKeyLBracket, kKeyGrave, kKeyHome, kKeyS, kKeyL, kKeyTab, kKeyD, kKeyControl, kKeyNone};

GETextureDescription SefmDescription(unsigned long inPixelDepth, bool inHasAlpha) { return GETextureDescription{1, 0, inPixelDepth, 0, false, false, inHasAlpha, true}; }

}   // namespace

// ---- the form's host whole in Rust (ee_screens editor_sefmx.rs composes every EE_SCREENS_SEFM_OP_* op and Close of
// these single statements, EE_SCREENS_SEFMX_*): p0 the statement's object, p1 the form, p2 a second object; a made
// object's handle answers in i0 (low 32 bits) and i1 (high)

UWideString gSefxText;   // EE_SCREENS_SEFMX_STRING's (the other editor statement hosts' texts too)

namespace {

GERectangle SefxRect(const void* inFloats, int inFirst) { return GERectangle(static_cast<const float*>(inFloats)[inFirst], static_cast<const float*>(inFloats)[inFirst + 1], static_cast<const float*>(inFloats)[inFirst + 2], static_cast<const float*>(inFloats)[inFirst + 3]); }
const EeScreensSefmButton& SefxButton(void* const* p) { return *static_cast<const EeScreensSefmButton*>(p[2]); }
const uint32_t* SefxBits(void* const* p) { return static_cast<const uint32_t*>(p[0]); }
UIEvent* const* SefxEvents(void* const* p) { return static_cast<UIEvent* const*>(p[0]); }
EEScenarioManager* SefxManager() { return gWorld.mScenarioManager; }
FSFileSpec* SefxFile(void* const* p) { return static_cast<FSFileSpec*>(p[0]); }
GETexture* SefxTexture(void* const* p) { return static_cast<GETexture*>(p[0]); }
unsigned long sSefxIndex;          // EE_SCREENS_SEFMX_NEW_BRUSH_GROUP's index (advanced by the group)
EEUnit* sSefxUnit;                 // EE_SCREENS_SEFMX_RESOLVE's
ISEntity* sSefxKey;                // EE_SCREENS_SEFMX_KEY_FETCH's
GETransformation sSefxTurn;        // the camera turns' (a fresh one each sequence: EE_SCREENS_SEFMX_TURN_RESET)

}   // namespace

extern "C" int32_t ee_screenscpp_sefmx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    return EEUIFScenarioEditor::Statement(inOp, p, i, f);
}

int32_t EEUIFScenarioEditor::Statement(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIControl* c = static_cast<UIControl*>(p[0]);
    EEUIFScenarioEditor* theForm = static_cast<EEUIFScenarioEditor*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEFMX_BUTTON_TEXTURE: return EESEOut(i, gRasterizer->GetTextureManager(theForm->GetManager()->GetScreen())->LoadTexture("textures\\SE Buttons", SefmDescription(gTexturePixelDepth, true)));
    case EE_SCREENS_SEFMX_TEXTURE_REFERENCE: SefxTexture(p)->Reference();
        return 0;
    case EE_SCREENS_SEFMX_NEW_SCROLL: return EESEOut(i, new EEAScroll);
    case EE_SCREENS_SEFMX_NEW_POLL: return EESEOut(i, new TMPoll(500, 0, false));
    case EE_SCREENS_SEFMX_POLL_START: static_cast<TMPoll*>(p[0])->Start();
        return 0;
    case EE_SCREENS_SEFMX_SCREEN_COUNT: return (int32_t)(static_cast<GERasterizer*>(ee_ge_rast_active()))->GetScreenCount();
    case EE_SCREENS_SEFMX_SCREEN_ACTIVATED: return (static_cast<GERasterizer*>(ee_ge_rast_active()))->GetIsScreenActivated((unsigned long)i[0]);
    case EE_SCREENS_SEFMX_SCREEN: return EESEOut(i, (static_cast<GERasterizer*>(ee_ge_rast_active()))->GetScreen((unsigned long)i[0]));
    case EE_SCREENS_SEFMX_PART_TEXTURE: return EESEOut(i, static_cast<GEScreen*>(p[0])->GetTextureManager()->LoadTexture("textures\\scenpart", SefmDescription(16, false)));
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 0: ee_ge_tex_set_frame(SefxTexture(p)->mRust, 0);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 1: SefxTexture(p)->SetStageAlphaMode(kStageOpTexture, -1);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 2: SefxTexture(p)->SetStageColorMode(kStageOpTexture, -1);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 3: SefxTexture(p)->SetStageMinFilterMode(0, -1);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 4: SefxTexture(p)->SetStageMagFilterMode(0, -1);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 5: SefxTexture(p)->SetStageMipFilterMode(kMipFilterNone, -1);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 6: ee_ge_tex_set_stage_bias(SefxTexture(p)->mRust, -1.0f);
        return 0;
    case EE_SCREENS_SEFMX_TEXTURE_SETUP + 7: SefxTexture(p)->SetStageTextureAddressingMode(kAddressingWrap, -1);
        return 0;
    case EE_SCREENS_SEFMX_NEW_BITMAP: return EESEOut(i, new GEBitmap);
    case EE_SCREENS_SEFMX_BITMAP_TEXTURE: static_cast<GEBitmap*>(p[0])->SetTexture(static_cast<GETexture*>(p[2]), (unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_SCREEN_INDEX: return (int32_t)gScreenIndex;
    case EE_SCREENS_SEFMX_NEW_FULL_BACKGROUND: return EESEOut(i, new UIFullBackground("textures\\Scenfull", 4, 3, theForm, 1024, 768));
    case EE_SCREENS_SEFMX_NEW_MINI_MAP: return EESEOut(i, static_cast<UIControl*>(new EEUIMiniMap(GERectangle(GE2DPoint(f[0], f[1]), f[2], f[2]), theForm, (unsigned long)i[0], 8, 3)));
    case EE_SCREENS_SEFMX_ADD_CONTROL: theForm->AddControl(c, (unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_HIDE: c->SetDisplayMode(kDisplayModeHidden);
        return 0;
    case EE_SCREENS_SEFMX_NEW_PLAYER_COMBO: return EESEOut(i, static_cast<UIControl*>(new UIComboBox(0x149, 1, std::vector<UWideString>(), gU531938, GERectangle(GE2DPoint(0.0f, 0.0f), 140.0f, 20.0f), 400, theForm, (unsigned long)i[0], 0, 2)));
    case EE_SCREENS_SEFMX_COMBO_TEXTBOX_OPACITY: static_cast<UIComboBox*>(c)->SetTextBoxBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEFMX_COMBO_SELECTED_BG: static_cast<UIComboBox*>(c)->SetListBoxSelectedBgColor(GEColor(f[0], f[1], f[2]));
        return 0;
    case EE_SCREENS_SEFMX_COMBO_GETEXT: return EESEOut(i, static_cast<UIComboBox*>(c)->GetGEText());
    case EE_SCREENS_SEFMX_LABEL_GETEXT: return EESEOut(i, static_cast<UITextLabel*>(c)->GetGEText());
    case EE_SCREENS_SEFMX_BUTTON_GETEXT: return EESEOut(i, static_cast<UIButton*>(c)->GetGEText());
    case EE_SCREENS_SEFMX_TEXT_FG: static_cast<GEText*>(p[0])->SetFgColor(GEColor(f[0], f[1], f[2]));
        return 0;
    case EE_SCREENS_SEFMX_TEXT_TRANSPARENT: static_cast<GEText*>(p[0])->SetIsTransparent(true);
        return 0;
    case EE_SCREENS_SEFMX_BG_OPACITY: c->SetBgOpacity(f[0]);
        return 0;
    case EE_SCREENS_SEFMX_BG_COLOR: c->SetBgColor(GEColor(f[0], f[1], f[2]));
        return 0;
    case EE_SCREENS_SEFMX_ALWAYS_DIRTY: c->SetAlwaysDirty(true);
        return 0;
    case EE_SCREENS_SEFMX_STRING_ID: c->SetStringTableID((unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_SET_TRIGGER: c->SetTriggerEvent((unsigned long)i[0], static_cast<UIEvent*>(p[2]));
        return 0;
    case EE_SCREENS_SEFMX_SET_DIRTY: c->SetDirty(true);
        return 0;
    case EE_SCREENS_SEFMX_SCREEN_EVENT: return EESEOut(i, EECreateScreenEvent((unsigned long)i[0]));
    case EE_SCREENS_SEFMX_SEE_EVENT: return EESEOut(i, static_cast<UIEvent*>(new EESEERust((uint32_t)i[0], p[2])));
    case EE_SCREENS_SEFMX_EVENT_RELEASE: static_cast<UIEvent*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_NEW_LOAD_LABEL: return EESEOut(i, static_cast<UIControl*>(new UITextLabel(UWideString(gEmptyString), gU531930, 9, GERectangle(GE2DPoint(500.0f, 0.0f), 300.0f, (float)gU531930->GetHeight()), theForm, 0, (unsigned long)i[0], 0)));
    case EE_SCREENS_SEFMX_NEW_HELP_LABEL: return EESEOut(i, static_cast<UIControl*>(new UITextLabel(UWideString(gEmptyString), gU531934, 0x10, GERectangle(GE2DPoint(0.0f, 0.0f), 400.0f, 400.0f), theForm, 1, (unsigned long)i[0], 0)));
    case EE_SCREENS_SEFMX_LABEL_ALIGN: static_cast<UITextLabel*>(c)->SetAlignment((unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_LABEL_FIT: static_cast<UITextLabel*>(c)->SetFitRectToText(true);
        return 0;
    case EE_SCREENS_SEFMX_FORM_TOOL_TIPS: theForm->SetUseToolTips(true);
        return 0;
    case EE_SCREENS_SEFMX_FORM_HELP_DELAY: theForm->SetHelpTextTimeDelay((unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_INDEX_SET: sSefxIndex = (unsigned long)(uint32_t)i[0];
        return 0;
    case EE_SCREENS_SEFMX_INDEX_GET: return (int32_t)(uint32_t)sSefxIndex;
    case EE_SCREENS_SEFMX_NEW_BRUSH_GROUP: return EESEOut(i, new EEUIFSEBrushGroup(sSefxIndex, GE2DPoint(f[0], f[1]), theForm, gU531930));
    case EE_SCREENS_SEFMX_NEW_UNDO_ACTION: return EESEOut(i, static_cast<EEAction*>(new EEARust(EE_SCREENS_GA_EDITOR_UNDO)));
    case EE_SCREENS_SEFMX_NEW_REDO_ACTION: return EESEOut(i, static_cast<EEAction*>(new EEARust(EE_SCREENS_GA_EDITOR_REDO)));
    case EE_SCREENS_SEFMX_NEW_ACTION_BUTTON: return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_ACTION_BUTTON, {(int64_t)p[0]}, i[0], NULL, NULL, NULL, GERectangle(GE2DPoint(f[0], f[1]), 65.0f, 25.0f), theForm, (unsigned long)i[1], 0)));
    case EE_SCREENS_SEFMX_BASE_COPY_DATA: return (int32_t)theForm->UIForm::CopyData();
    case EE_SCREENS_SEFMX_BASE_UPDATE_KEYBOARD: return (int32_t)theForm->UIForm::UpdateKeyboard();
    case EE_SCREENS_SEFMX_BASE_UPDATE_MOUSE: return (int32_t)theForm->UIForm::UpdateMouse();
    case EE_SCREENS_SEFMX_SET_RECTANGLE: theForm->SetRectangle(GERectangle(f[0], f[1], f[2], f[3]));
        return 0;
    case EE_SCREENS_SEFMX_CIVILIZATION_POINTS: theForm->mC1A0.SetPointsAndMax(gWorldTable.GetLongValue(kWorldCivilizationBuilderPoints));
        return 0;
    case EE_SCREENS_SEFMX_MUSIC_TEXT: theForm->SetMusicFileName(gSefxText);
        return 0;
    case EE_SCREENS_SEFMX_STRING: gResource->GetString((unsigned long)i[0], gSefxText);
        return 0;
    case EE_SCREENS_SEFMX_BUTTON_TEXT: static_cast<UIButton*>(c)->SetText(gSefxText, gU531930);
        return 0;
    case EE_SCREENS_SEFMX_FONT_SMALL: gSeplScreenFont = gU531930;
        return 0;
    case EE_SCREENS_SEFMX_FONT_LARGE: gSeplScreenFont = gU531938;
        return 0;
    case EE_SCREENS_SEFMX_NEW_UNIT_PARTS: return EESEOut(i, new EESEUnit(theForm));
    case EE_SCREENS_SEFMX_NEW_TAB_GROUP: return EESEOut(i, ee_screens_segr_new((uint32_t)i[0], theForm, theForm->GetEdgeScroll(), theForm->GetBrushGroup(), theForm->GetPlayerComboBox(), p[0], static_cast<uint32_t*>(p[2])));
    case EE_SCREENS_SEFMX_NEW_MAIN_RADIO: return EESEOut(i, static_cast<UIControl*>(new EEUIShellRadio(EE_SCREENS_SK_MAIN_BUTTON, {(int64_t)(unsigned char)SefxButton(p).flag, (int64_t)theForm->GetButtonTexture(), (int64_t)SefxButton(p).tab, SefxBits(p)[0], SefxBits(p)[1], SefxBits(p)[2], SefxBits(p)[3]}, SefxButton(p).id, UWideString(""), gU531930, GERectangle(GE2DPoint(SefxButton(p).rect[0], SefxButton(p).rect[1]), 32.0f, 32.0f), theForm, SefxButton(p).index, 0, false, SefxButton(p).checked != 0, false)));
    case EE_SCREENS_SEFMX_FORM_BUTTON_TEXTURE: return EESEOut(i, theForm->GetButtonTexture());
    case EE_SCREENS_SEFMX_FORM_SCREEN: return (int32_t)theForm->GetManager()->GetScreen();
    case EE_SCREENS_SEFMX_BITMAP_STRETCH: static_cast<GEBitmap*>(p[0])->ComputeStretchedCoordsAndScale(SefxRect(p[2], 0), SefxRect(p[2], 0), SefxRect(p[2], 4), (unsigned long)i[0]);
        return 0;
    case EE_SCREENS_SEFMX_NEW_BUTTON: return EESEOut(i, static_cast<UIControl*>(new UIButton((unsigned long)i[0], static_cast<GEBitmap*>(p[0]), NULL, static_cast<GEBitmap*>(p[2]), GERectangle(f[0], f[1], f[2], f[3]), theForm, (unsigned long)i[1], 0)));
    case EE_SCREENS_SEFMX_BITMAP_RELEASE: static_cast<GEBitmap*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_NEW_QUICK_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEAQuickSaveLoad(gScenarioExtension)));
    case EE_SCREENS_SEFMX_NEW_HIDE_UI: return EESEOut(i, static_cast<UIControl*>(new UICheckBox(EE_SCREENS_SE_SCENARIO_EDITOR_HIDE_UI_CHECK_BOX, UWideString(gEmptyString), gU531934, GERectangle(GE2DPoint(849.0f, 718.0f), 20.0f, 20.0f), theForm, (unsigned long)i[0], 0, false)));
    case EE_SCREENS_SEFMX_HIDE_UI_HELP: c->SetStringTableID(IDS_HIDE_UI);
        return 0;
    case EE_SCREENS_SEFMX_CHECK_SET: static_cast<UICheckBox*>(c)->SetChecked(true);
        return 0;
    case EE_SCREENS_SEFMX_FORM_WHEEL_EVENT: theForm->SetMouseWheelMoveEvent(static_cast<UIEvent*>(p[0]));
        return 0;
    case EE_SCREENS_SEFMX_FORM_MIDDLE_PRESSED: theForm->SetMouseMiddleButtonPressedEvent(static_cast<UIEvent*>(p[0]));
        return 0;
    case EE_SCREENS_SEFMX_FORM_MIDDLE_UNPRESSED: theForm->SetMouseMiddleButtonUnpressedEvent(static_cast<UIEvent*>(p[0]));
        return 0;
    case EE_SCREENS_SEFMX_NEW_HOT_KEY: return EESEOut(i, new UIHotKey);
    case EE_SCREENS_SEFMX_HOT_KEY_KEY: static_cast<UIHotKey*>(p[0])->SetKey(sSefmKeys[i[0]]);
        return 0;
    case EE_SCREENS_SEFMX_HOT_KEY_JUST_PRESSED: static_cast<UIHotKey*>(p[0])->SetJustPressedEvent(static_cast<UIEvent*>(p[1]));
        return 0;
    case EE_SCREENS_SEFMX_HOT_KEY_PRESSED: static_cast<UIHotKey*>(p[0])->SetPressedEvent(static_cast<UIEvent*>(p[2]));
        return 0;
    case EE_SCREENS_SEFMX_HOT_KEY_JUST_UNPRESSED: static_cast<UIHotKey*>(p[0])->SetJustUnpressedEvent(static_cast<UIEvent*>(p[2]));
        return 0;
    case EE_SCREENS_SEFMX_FORM_ADD_HOT_KEY: theForm->AddHotKey(*static_cast<UIHotKey*>(p[0]), 0);
        return 0;
    case EE_SCREENS_SEFMX_HOT_KEY_DELETE: delete static_cast<UIHotKey*>(p[0]);
        return 0;
    case EE_SCREENS_SEFMX_FORM_ADD_HOT_KEY_KEYS: theForm->AddHotKey(sSefmKeys[i[0]], sSefmKeys[i[1]], sSefmKeys[i[2]], kKeyNone, SefxEvents(p)[0], SefxEvents(p)[1], SefxEvents(p)[2], SefxEvents(p)[3], (unsigned long)i[3], false);
        return 0;
    case EE_SCREENS_SEFMX_GRAB_SCROLL: return EESEOut(i, EECreateGrabScroll(1));
    case EE_SCREENS_SEFMX_RELEASE_GRAB_SCROLL: ee_screens_camera_grab_reset(1);
        return 0;
    case EE_SCREENS_SEFMX_CHECK_DIRECT: EEUIShell::Op(c, EE_SCREENS_SKOP_CHECK_DIRECT);
        return 0;
    case EE_SCREENS_SEFMX_RADIO_CHECK: static_cast<UIRadioButton*>(c)->Check();
        return 0;
    case EE_SCREENS_SEFMX_DEREF_TEXTURE: SefxTexture(p)->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_DEREF_ACTION: static_cast<EEAction*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_DEREF_SCROLL: static_cast<EEAScroll*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_DELETE_CONTROL: delete c;
        return 0;
    case EE_SCREENS_SEFMX_DELETE_TAB_GROUP: delete static_cast<EESEUnit*>(ee_screens_segr_free(static_cast<EeScreensSeGroup*>(p[0])));
        return 0;
    case EE_SCREENS_SEFMX_DELETE_POLL: delete static_cast<TMPoll*>(p[0]);
        return 0;
    case EE_SCREENS_SEFMX_DELETE_BRUSH_GROUP: delete static_cast<EEUIFSEBrushGroup*>(p[0]);
        return 0;
    case EE_SCREENS_SEFMX_DELETE_FULL_BACKGROUND: delete static_cast<UIFullBackground*>(p[0]);
        return 0;
    case EE_SCREENS_SEFMX_CLEAR_RENDER: gGraphics->PostClearRenderObjects();
        return 0;
    case EE_SCREENS_SEFMX_PUSH_BASE_RENDER: gGraphics->PostPushRenderObject(gU56534C);
        return 0;
    case EE_SCREENS_SEFMX_POST_GRAPHICS_ALL: EEPostGraphicsAll();
        return 0;
    case EE_SCREENS_SEFMX_REDRAW_ALL: gUIManager->RedrawAll();
        return 0;
    case EE_SCREENS_SEFMX_CURRENT_FORM_DIRTY: gUIManager->GetCurrentForm()->SetAllControlsDirty();
        return 0;
    case EE_SCREENS_SEFMX_BRUSH_HIGHLIGHT: static_cast<EEUIFSEBrushGroup*>(p[0])->mIsHighlightShown = i[0] != 0;
        return 0;
    case EE_SCREENS_SEFMX_RESOLVE: EEUnitHandleResolve((uint32_t)i[0], sSefxUnit);
        return 0;
    case EE_SCREENS_SEFMX_RESOLVED: return EESEOut(i, sSefxUnit);
    case EE_SCREENS_SEFMX_UNIT_ID: return (int32_t)EEUnitHandle<EEUnit>(static_cast<EEUnit*>(p[0])).GetSavedID();
    case EE_SCREENS_SEFMX_UNIT_REFERENCE: static_cast<EEUnit*>(p[0])->Reference();
        return 0;
    case EE_SCREENS_SEFMX_UNIT_DEREFERENCE: static_cast<EEUnit*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEFMX_UNIT_PLACED: return static_cast<EEUnit*>(p[0])->GetTileNode() != NULL;
    case EE_SCREENS_SEFMX_UNIT_CARGO_ROOM: return static_cast<EEUnit*>(p[0])->GetComplexUnit()->mCargoRoom > 0;
    case EE_SCREENS_SEFMX_UNIT_CARGO_COUNT: return static_cast<EEUnit*>(p[0])->GetComplexUnit()->GetNumCargoUnits() > 0;
    case EE_SCREENS_SEFMX_GAME_VIEW: EESetGameViewRectangle(GERectangle(f[0], f[1], f[2], f[3]));
        return 0;
    case EE_SCREENS_SEFMX_NEW_LOAD_THREAD: return EESEOut(i, new EESELoadThread(static_cast<EEUIFScenarioEditor*>(p[2]), 0));
    case EE_SCREENS_SEFMX_POST_401: static_cast<EESELoadThread*>(p[0])->Post401();
        return 0;
    case EE_SCREENS_SEFMX_POST_404: static_cast<EESELoadThread*>(p[0])->Post404();
        return 0;
    case EE_SCREENS_SEFMX_POST_405: static_cast<EESELoadThread*>(p[0])->Post405();
        return 0;
    case EE_SCREENS_SEFMX_REFERENCE: static_cast<UReferenceCounter*>(p[2])->Reference();
        return 0;
    case EE_SCREENS_SEFMX_THREAD_POST: static_cast<EESELoadThread*>(p[0])->mThread->Post((unsigned long)i[0], p[2], NULL, true);
        return 0;
    case EE_SCREENS_SEFMX_REBUILD_ACTIVE_UNITS: ee_gamecpp_world_rebuild_active(&gWorld);
        return 0;
    case EE_SCREENS_SEFMX_CAMERA_MODE: gWorld.mCameraControl.SetMode(i[0]);
        return 0;
    case EE_SCREENS_SEFMX_CAMERA_MODE_PREFERRED: gWorld.mCameraControl.SetMode(gGamePreferences.mSettings.mZoomStyle);
        return 0;
    case EE_SCREENS_SEFMX_CAMERA_OFFSET_TURN: gWorld.mCameraControl.SetOffsetTurn(sSefxTurn, i[0] != 0);
        return 0;
    case EE_SCREENS_SEFMX_CAMERA_CHANGED: ee_app_camera_set_changed(&gWorld.mCameraControl);
        return 0;
    case EE_SCREENS_SEFMX_REFRESH_UNITS: ee_gamecpp_world_sight_all(&gWorld, false);
        return 0;
    case EE_SCREENS_SEFMX_SIGHT_UPDATES_OFF: gSightUpdatesEnabled = false;
        return 0;
    case EE_SCREENS_SEFMX_TURN_RESET: sSefxTurn = GETransformation();
        return 0;
    case EE_SCREENS_SEFMX_TURN_YPR: sSefxTurn.SetOrientationYPR(f[0], f[1], f[2]);
        return 0;
    case EE_SCREENS_SEFMX_TURN_VIEW: gWorld.mCameraControl.SetViewTurn(sSefxTurn, false);
        return 0;
    case EE_SCREENS_SEFMX_LOAD_BACKGROUND: static_cast<UIFullBackground*>(p[0])->LoadBackground(SefmDescription(gTexturePixelDepth, true));
        return 0;
    case EE_SCREENS_SEFMX_DRAW_FULL: return (int32_t)static_cast<UIFullBackground*>(p[0])->DrawBackground(GERectangle(f[0], f[1], f[2], f[3]));
    case EE_SCREENS_SEFMX_UNLOAD_BACKGROUND: ((UIFullBackground*)theForm->GetSlot(EE_SCREENS_SEFM_FULL_BACKGROUND))->UnloadBackground();
        return 0;
    case EE_SCREENS_SEFMX_FADE_IN: gGraphics->PostFadeIn(0);
        return 0;
    case EE_SCREENS_SEFMX_MUSIC_PAUSE: gMusicManager->Pause();
        return 0;
    case EE_SCREENS_SEFMX_AMBIENT_STOP: gAmbientSoundManager.StopSounds();
        return 0;
    case EE_SCREENS_SEFMX_AMBIENT_PAUSE: gAmbientSoundManager.Pause();
        return 0;
    case EE_SCREENS_SEFMX_SCROLL_EDGES: static_cast<EEAScroll*>(p[0])->mEdges = GERectangle(0.0f, 0.0f, (float)ee_ge_win_size(gGameWindow->mRust, false) - 1.0f, (float)ee_ge_win_size(gGameWindow->mRust, true) - 1.0f);
        return 0;
    case EE_SCREENS_SEFMX_FREE_CAMERA: gFreeCamera = i[0] != 0;
        return 0;
    case EE_SCREENS_SEFMX_B529065: gB529065 = i[0] != 0;
        return 0;
    case EE_SCREENS_SEFMX_B529066_OFF: gB529066 = false;
        return 0;
    case EE_SCREENS_SEFMX_FOLLOWING_OFF: gCameraFollowing = false;
        return 0;
    case EE_SCREENS_SEFMX_B529068_OFF: gB529068 = false;
        return 0;
    case EE_SCREENS_SEFMX_VIEW_LEFT: f[0] = gViewport.GetViewRectangle().GetLeft();
        return 0;
    case EE_SCREENS_SEFMX_VIEW_TOP: f[0] = gViewport.GetViewRectangle().GetTop();
        return 0;
    case EE_SCREENS_SEFMX_VIEW_RIGHT: f[0] = gViewport.GetViewRectangle().GetRight();
        return 0;
    case EE_SCREENS_SEFMX_VIEW_BOTTOM: f[0] = gViewport.GetViewRectangle().GetBottom();
        return 0;
    case EE_SCREENS_SEFMX_MINIMAP: return gMiniMap != NULL;
    case EE_SCREENS_SEFMX_MINIMAP_REFRESH_VIEW: gMiniMap->RefreshView();
        return 0;
    case EE_SCREENS_SEFMX_MINIMAP_UPDATE: EEUIMiniMap::Update(gMiniMap);
        return 0;
    case EE_SCREENS_SEFMX_MINIMAP_REDRAW: ee_gamecpp_minimap_redraw(gMiniMap);
        return 0;
    case EE_SCREENS_SEFMX_FORM_OPEN: theForm->UIForm::Open();
        return 0;
    case EE_SCREENS_SEFMX_FORM_CLOSE: theForm->UIForm::Close();
        return 0;
    case EE_SCREENS_SEFMX_NEW_EXIT_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_EXIT)));
    case EE_SCREENS_SEFMX_POST_ACTION: gUserInterface->PostAction(static_cast<EEAction*>(p[0]));
        return 0;
    case EE_SCREENS_SEFMX_PREVIEW_PLACEMENT: EEPreviewPlacement(gMouse->mPosition);
        return 0;
    case EE_SCREENS_SEFMX_ADD_DIRTY: theForm->GetManager()->AddDirtyRectangle(GERectangle(f[0], f[1], f[2], f[3]), theForm);
        return 0;
    case EE_SCREENS_SEFMX_SCROLL_UPDATE: static_cast<EEAScroll*>(p[0])->Update(gMouse->mPosition);
        return 0;
    case EE_SCREENS_SEFMX_DRAW_PANEL: theForm->UIForm::DrawBackground(static_cast<GEBitmap*>(p[0]), GERectangle(f[0], f[1], f[2], f[3]), GERectangle(0.0f, 0.0f, 256.0f, 256.0f), SefxRect(p[2], 0));
        return 0;
    case EE_SCREENS_SEFMX_KEY_FETCH: gISKeyboard->GetEntity(sSefmKeys[i[0]], sSefxKey);
        return 0;
    case EE_SCREENS_SEFMX_KEY_JUST_PRESSED: return sSefxKey->JustPressed() ? 1 : 0;
    case EE_SCREENS_SEFMX_KEY_DOWN: return sSefxKey->GetValue() != 0;
    case EE_SCREENS_SEFMX_GRID: static_cast<EEROTerrain*>(gU56535C)->StepGridMode(i[0] != 0);
        return 0;
    case EE_SCREENS_SEFMX_MOUSE_X: f[0] = theForm->GetMouseLocation().GetX();
        return 0;
    case EE_SCREENS_SEFMX_MOUSE_Y: f[0] = theForm->GetMouseLocation().GetY();
        return 0;
    case EE_SCREENS_SEFMX_MOUSE_BOUNDS_WINDOW: gMouse->SetBounds(GERectangle(0.0f, 0.0f, (float)ee_ge_win_size(gGameWindow->mRust, false), (float)ee_ge_win_size(gGameWindow->mRust, true)));
        return 0;
    case EE_SCREENS_SEFMX_SM_COUNT + EE_SCREENS_SEFM_LIST_TRIGGERS: return (int32_t)SefxManager()->mTriggers.size();
    case EE_SCREENS_SEFMX_SM_COUNT + EE_SCREENS_SEFM_LIST_CONDITIONS: return (int32_t)SefxManager()->mConditions.size();
    case EE_SCREENS_SEFMX_SM_COUNT + EE_SCREENS_SEFM_LIST_EFFECTS: return (int32_t)SefxManager()->mEffects.size();
    case EE_SCREENS_SEFMX_SM_COUNT + EE_SCREENS_SEFM_LIST_OBJECTS: return (int32_t)SefxManager()->mObjects.size();
    case EE_SCREENS_SEFMX_SM_COUNT + EE_SCREENS_SEFM_LIST_AREAS: return (int32_t)SefxManager()->mAreas.size();
    case EE_SCREENS_SEFMX_SM_RECORD + EE_SCREENS_SEFM_LIST_TRIGGERS: return EESEOut(i, static_cast<EeScenarioTriggerFields*>(SefxManager()->GetTrigger((unsigned long)i[1])));
    case EE_SCREENS_SEFMX_SM_RECORD + EE_SCREENS_SEFM_LIST_CONDITIONS: return EESEOut(i, static_cast<EeScenarioConditionFields*>(SefxManager()->GetCondition((unsigned long)i[1])));
    case EE_SCREENS_SEFMX_SM_RECORD + EE_SCREENS_SEFM_LIST_EFFECTS: return EESEOut(i, static_cast<EeScenarioEffectFields*>(SefxManager()->GetEffect((unsigned long)i[1])));
    case EE_SCREENS_SEFMX_SM_RECORD + EE_SCREENS_SEFM_LIST_OBJECTS: return EESEOut(i, static_cast<EeScenarioObjectFields*>(SefxManager()->GetScenarioObject((unsigned long)i[1])));
    case EE_SCREENS_SEFMX_SM_EXISTS + EE_SCREENS_SEFM_LIST_CONDITIONS: return SefxManager()->GetCondition((unsigned long)i[1]) != NULL;
    case EE_SCREENS_SEFMX_SM_EXISTS + EE_SCREENS_SEFM_LIST_EFFECTS: return SefxManager()->GetEffect((unsigned long)i[1]) != NULL;
    case EE_SCREENS_SEFMX_SM_EXISTS + EE_SCREENS_SEFM_LIST_OBJECTS: return SefxManager()->GetScenarioObject((unsigned long)i[1]) != NULL;
    case EE_SCREENS_SEFMX_SM_EXISTS + EE_SCREENS_SEFM_LIST_AREAS: return SefxManager()->GetArea((unsigned long)i[1]) != NULL;
    case EE_SCREENS_SEFMX_SM_NAME + EE_SCREENS_SEFM_LIST_TRIGGERS: return EESEOut(i, &SefxManager()->GetTrigger((unsigned long)i[1])->mName);
    case EE_SCREENS_SEFMX_SM_NAME + EE_SCREENS_SEFM_LIST_CONDITIONS: return EESEOut(i, &SefxManager()->GetCondition((unsigned long)i[1])->mName);
    case EE_SCREENS_SEFMX_SM_NAME + EE_SCREENS_SEFM_LIST_EFFECTS: return EESEOut(i, &SefxManager()->GetEffect((unsigned long)i[1])->mName);
    case EE_SCREENS_SEFMX_SM_NAME + EE_SCREENS_SEFM_LIST_OBJECTS: return EESEOut(i, &SefxManager()->GetScenarioObject((unsigned long)i[1])->mName);
    case EE_SCREENS_SEFMX_SM_NAME + EE_SCREENS_SEFM_LIST_AREAS: return EESEOut(i, &SefxManager()->GetArea((unsigned long)i[1])->mName);
    case EE_SCREENS_SEFMX_SM_TRIGGER_TEXT: return EESEOut(i, &SefxManager()->GetTrigger((unsigned long)i[1])->mText);
    case EE_SCREENS_SEFMX_SM_EFFECT_OBJECTS: return (int32_t)SefxManager()->GetEffect((unsigned long)i[1])->mObjects.size();
    case EE_SCREENS_SEFMX_SM_EFFECT_OBJECT: return (int32_t)SefxManager()->GetEffect((unsigned long)i[1])->mObjects[(unsigned long)i[2]];
    case EE_SCREENS_SEFMX_SM_TRIGGER_CONDITIONS: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->mConditions.size();
    case EE_SCREENS_SEFMX_SM_TRIGGER_EFFECTS: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->mEffects.size();
    case EE_SCREENS_SEFMX_SM_CONDITION_NOT: return SefxManager()->GetTrigger((unsigned long)i[1])->GetCondition((unsigned long)i[2])->mIsNot ? 1 : 0;
    case EE_SCREENS_SEFMX_SM_CONDITION_VALUE: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->GetCondition((unsigned long)i[2])->mValue;
    case EE_SCREENS_SEFMX_SM_CONDITION_OPERATOR: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->GetCondition((unsigned long)i[2])->mOperator;
    case EE_SCREENS_SEFMX_SM_EFFECT_DELAY: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->GetEffect((unsigned long)i[2])->mDelay;
    case EE_SCREENS_SEFMX_SM_EFFECT_INDEX: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->GetEffect((unsigned long)i[2])->mEffectIndex;
    case EE_SCREENS_SEFMX_SM_EFFECT_OPERATOR: return (int32_t)SefxManager()->GetTrigger((unsigned long)i[1])->GetEffect((unsigned long)i[2])->mOperator;
    case EE_SCREENS_SEFMX_FILE_NEW: return EESEOut(i, new FSFileSpec);
    case EE_SCREENS_SEFMX_FILE_VOLUME: SefxFile(p)->SetVolume(gStartupVolume);
        return 0;
    case EE_SCREENS_SEFMX_FILE_DIRECTORY: SefxFile(p)->SetDirectory(gStartupDirectory);
        return 0;
    case EE_SCREENS_SEFMX_FILE_TRIGGERS: SefxFile(p)->SetFile("ScenarioTriggers.scn");
        return 0;
    case EE_SCREENS_SEFMX_FILE_CREATE: SefxFile(p)->Create();
        return 0;
    case EE_SCREENS_SEFMX_FILE_OPEN_WRITE: return (int32_t)SefxFile(p)->Open(kFileAccessWrite);
    case EE_SCREENS_SEFMX_FILE_OPEN_READ: return (int32_t)SefxFile(p)->Open(kFileAccessRead);
    case EE_SCREENS_SEFMX_FILE_CLOSE: SefxFile(p)->Close();
        return 0;
    case EE_SCREENS_SEFMX_FILE_DELETE: delete SefxFile(p);
        return 0;
    case EE_SCREENS_SEFMX_SM_SAVE: SefxManager()->Save(kSaveGameMajorVersion, kSaveGameMinorVersion, *SefxFile(p));
        return 0;
    case EE_SCREENS_SEFMX_SM_LOAD: SefxManager()->Load(kSaveGameMajorVersion, kSaveGameMinorVersion, *SefxFile(p));
        return 0;
    case EE_SCREENS_SEFMX_TEXT_OPEN: return EESEOut(i, PlatFOpen(UString(gStartupVolume + gStartupDirectory + "ScenarioTriggers.txt"), "w"));
    case EE_SCREENS_SEFMX_TEXT_WRITE: fwrite(p[0], 1, (size_t)i[0], static_cast<FILE*>(p[2]));
        return 0;
    case EE_SCREENS_SEFMX_TEXT_CLOSE: fclose(static_cast<FILE*>(p[0]));
        return 0;
    case EE_SCREENS_SEFMX_FORM_RUST: return EESEOut(i, theForm->mRust);
    case EE_SCREENS_SEFMX_MANAGER_EDITOR: return EESEOut(i, static_cast<UIForm*>(gUIManager->GetScenarioEditorForm()));
    }
    return 0;
}

// ==== EEUIFSEElevation.cpp ========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFSEElevation.cpp (file name inferred: no __FILE__; RTTI class
// EEUIFSEElevation). The editor's elevation tab: 0x1a098e..0x1a1397 (the ctor, EEUIEElevationTool's ??_G, the tab's
// ??_G, dtor and slots). After the form's unit (0x1a0315..: EEUIFSEBrushGroup), before EEUIFSEESElevation.cpp
// (0x1a1397). Unit flags: the exe module set.
//
// The tab whole in Rust (ee_screens editor_elevation.rs): its group editor_groups_ffi.rs holds it (the class
// EEUIFSEElevation is gone). This unit
// is the tab's host (ee_screenscpp_seel): the controls only the tab makes and the world it reads.
// ---- the tab's host (editor_elevation.rs: the ops from 900)

namespace {

UISlider* SeelxSlider(void* const* p) { return static_cast<UISlider*>(static_cast<UIControl*>(p[0])); }
EEUIFSEBrushGroup* SeelxBrushes(void* const* p) { return static_cast<EEUIFScenarioEditor*>(static_cast<UIForm*>(p[0]))->GetBrushGroup(); }
EETile* sSeelxTile;      // EE_SCREENS_SEELX_POINT's and _TILE's
GE3DPoint sSeelxPoint;   // EE_SCREENS_SEELX_POINT's
long sSeelxX;            // EE_SCREENS_SEELX_TILE's
long sSeelxY;

}   // namespace

// the tab's host whole in Rust (ee_screens editor_tabsx.rs composes the EE_SCREENS_SEEL_OP_* ops of these single
// statements, EE_SCREENS_SEELX_*)
extern "C" int32_t ee_screenscpp_seelx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIForm* theForm = static_cast<UIForm*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEELX_NEW_PAINT: return EESEOut(i, static_cast<UIControl*>(new EEUIShellControl(EE_SCREENS_SK_PAINT_ELEVATION, {(int64_t)static_cast<void* const*>(p[2])[0], (int64_t)static_cast<void* const*>(p[2])[1]}, EE_SCREENS_SE_ELEVATION_PAINT, GERectangle(GE2DPoint(0.0f, 0.0f), 1024.0f, 606.0f), theForm, (unsigned long)i[0], 0)));
    case EE_SCREENS_SEELX_NEW_ELEVATION_SLIDER: return EESEOut(i, static_cast<UIControl*>(new EEUIShellSlider(EE_SCREENS_SK_ELEVATION_SLIDER, {}, EE_SCREENS_SE_ELEVATION_ELEVATION_SLIDER, GERectangle(GE2DPoint(f[0], f[1]), 20.0f, (float)(unsigned long)f[2]), 1, theForm, (unsigned long)i[0], 2)));
    case EE_SCREENS_SEELX_NEW_STRENGTH_SLIDER: return EESEOut(i, static_cast<UIControl*>(new UISlider(EE_SCREENS_SE_ELEVATION_STRENGTH_SLIDER, GERectangle(GE2DPoint(f[0], f[1]), 20.0f, f[2]), 1, theForm, (unsigned long)i[0], 2)));
    case EE_SCREENS_SEELX_SLIDER_RANGE: SeelxSlider(p)->SetRange(0, i[0]);
        return 0;
    case EE_SCREENS_SEELX_SLIDER_MAX: return (int32_t)SeelxSlider(p)->GetMaxRange();
    case EE_SCREENS_SEELX_SLIDER_SET: SeelxSlider(p)->SetCurrentRangeValue(i[0]);
        return 0;
    case EE_SCREENS_SEELX_SLIDER_VALUE: return (int32_t)SeelxSlider(p)->GetCurrentRangeValue();
    case EE_SCREENS_SEELX_SLIDER_PAGE: SeelxSlider(p)->SetPageSize(1);
        return 0;
    case EE_SCREENS_SEELX_NEW_SLIDER_CHANGE: return EESEOut(i, static_cast<UIEvent*>(new UIESliderChange(static_cast<UITextLabel*>(p[2]), -4.0f, 0x28)));
    case EE_SCREENS_SEELX_MOUSE_X: f[0] = gMouse->mPosition.GetX();
        return 0;
    case EE_SCREENS_SEELX_MOUSE_Y: f[0] = gMouse->mPosition.GetY();
        return 0;
    case EE_SCREENS_SEELX_IS_CURRENT: return static_cast<UIForm*>(p[0]) == static_cast<UIForm*>(p[0])->GetManager()->GetCurrentForm();
    case EE_SCREENS_SEELX_VIEW_HOLDS: return gViewport.GetViewRectangle().Contains(GE2DPoint(f[0], f[1]));
    case EE_SCREENS_SEELX_HIGHLIGHT_SHOWN: SeelxBrushes(p)->mIsHighlightShown = i[0] != 0;
        return 0;
    case EE_SCREENS_SEELX_SET_HIGHLIGHT: ee_screens_sebr_group_highlight(reinterpret_cast<EeScreensSeBrushGroup*>(SeelxBrushes(p)), f[0], f[1], i[0] != 0);
        return 0;
    case EE_SCREENS_SEELX_POINT: EEPointUnitOrTile(GE2DPoint(f[0], f[1]), sSeelxTile, sSeelxPoint, false);
        return 0;
    case EE_SCREENS_SEELX_POINT_X: f[0] = sSeelxPoint.GetX();
        return 0;
    case EE_SCREENS_SEELX_POINT_Y: f[0] = sSeelxPoint.GetY();
        return 0;
    case EE_SCREENS_SEELX_TILE: EEPointUnitOrTileXY(GE2DPoint(f[0], f[1]), sSeelxTile, sSeelxX, sSeelxY, false);
        return 0;
    case EE_SCREENS_SEELX_TILE_X: return (int32_t)sSeelxX;
    case EE_SCREENS_SEELX_TILE_Y: return (int32_t)sSeelxY;
    case EE_SCREENS_SEELX_FONT_HEIGHT: return (int32_t)gSeplScreenFont->GetHeight();
    }
    return 0;
}

// ==== EEUIFSEMap.cpp ==============================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFSEMap.cpp (__FILE__ 0x4c5148, the ctor's ESVERIFYs). The editor's map tab:
// 0x1a18f1..0x1a3f10 (UIBMap::ButtonUp, UIRBMap's Check/HideControls, EEUIFSEEMapType::ProcessEvent, the tab's ctor,
// the helper classes' ??_G, the tab's ??_G/dtor/members, then the vector push_back and EETerrainTable::GetNumTables
// COMDATs). After EEUIFSEMainButton.cpp (0x1a147f), before EEUIFSEPaint.cpp (0x1a3f10). Unit flags: the exe module
// set.
//
// The tab whole in Rust (ee_screens editor_map.rs; its group editor_groups_ffi.rs holds it: the class EEUIFSEMap is
// gone). This unit is the tab's host
// (ee_screenscpp_semp): the controls only the tab makes and the world it reads and posts to.
void SeplLinePush(const UWideString& inLine);   // a line for the next combo box made with pending lines (the same)

// ---- the tab's host (editor_map.rs: the ops from 500)

// the tab's single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEMPX_*: the Rust composes the host's ops)
extern "C" int32_t ee_screenscpp_sempx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIForm* theForm = static_cast<UIForm*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEMP_OP_TERRAIN_COUNT: return (int32_t)EETerrainTable::GetNumTables();
    case EE_SCREENS_SEMPX_TERRAIN_EXISTS: return EETerrainTable::Get((unsigned long)i[0]) != NULL;
    case EE_SCREENS_SEMPX_TERRAIN_IN_EDITOR: return EETerrainTable::Get((unsigned long)i[0])->mIsInEditor;
    case EE_SCREENS_SEMPX_TERRAIN_ID: return (int32_t)EETerrainTable::Get((unsigned long)i[0])->mID;
    case EE_SCREENS_SEMPX_TERRAIN_NAME: return (int32_t)EETerrainTable::Get((unsigned long)i[0])->mNameID;
    case EE_SCREENS_SEMPX_GENERATORS: return (int32_t)EERMGetNumberOfGenerators();
    case EE_SCREENS_SEMPX_PUSH_GENERATOR: SeplLinePush(EERMGetGeneratorDisplayName((unsigned long)i[0]));
        return 0;
    case EE_SCREENS_SEMPX_MAP_SIZES: return (int32_t)EEGetRules().mGameOptions.mMapSizes.size();
    case EE_SCREENS_SEMPX_MAP_SIZE_NAME: gResource->GetString(EEGetRules().mGameOptions.mMapSizes[(size_t)i[0]].mNameID, gSefxText);
        return 0;
    case EE_SCREENS_SEMPX_PUSH_TEXT: SeplLinePush(gSefxText);
        return 0;
    case EE_SCREENS_SEMPX_RADIO_HEIGHT: return (int32_t)(unsigned long)theForm->GetManager()->GetRadioOn()->GetHeight();
    case EE_SCREENS_SEMPX_FONT_HEIGHT: return (int32_t)(unsigned long)gSeplScreenFont->GetHeight();
    case EE_SCREENS_SEMPX_NEW_RADIO: return EESEOut(i, static_cast<UIControl*>(new EEUIShellRadio(EE_SCREENS_SK_MAP_RADIO, {}, (unsigned long)i[0], gSefxText, gSeplScreenFont, GERectangle(GE2DPoint(f[0], f[1]), 100.0f, (float)(unsigned long)f[2]), theForm, (unsigned long)i[2], 0, false, i[3] != 0, false)));
    case EE_SCREENS_SEMPX_RADIO_LABEL: return EESEOut(i, static_cast<UIControl*>(static_cast<UIRadioButton*>(static_cast<UIControl*>(p[0]))->GetTextLabel()));
    case EE_SCREENS_SEMPX_NEW_BUTTON: return EESEOut(i, static_cast<UIControl*>(new EEUIShellButton(EE_SCREENS_SK_MAP_BUTTON, {(int64_t)p[2]}, 0x65, NULL, NULL, NULL, GERectangle(GE2DPoint(f[0], f[1]), 260.0f, (float)(unsigned long)(gSeplScreenFont->GetHeight() + 10.0f)), theForm, (unsigned long)i[2], 2)));
    case EE_SCREENS_SEMPX_BUTTON_TEXT: static_cast<UIButton*>(static_cast<UIControl*>(p[0]))->SetText(gSefxText, gSeplScreenFont);
        return 0;
    case EE_SCREENS_SEMPX_ELEVATION_DIRECTORY: static_cast<FSFileSpec*>(p[0])->SetDirectory(gStartupDirectory + "data\\" + "Scenarios\\" + "Elevation Maps\\");
        return 0;
    case EE_SCREENS_SEMPX_NEW_PATH: return EESEOut(i, new FSPath);
    case EE_SCREENS_SEMPX_PATH_ADD: static_cast<FSPath*>(p[0])->AddDirectory(*static_cast<FSFileSpec*>(p[2]), true);
        return 0;
    case EE_SCREENS_SEMPX_PATH_RELEASE: static_cast<FSPath*>(p[0])->Dereference();
        return 0;
    case EE_SCREENS_SEMPX_NEW_FILE_COMBO: return EESEOut(i, static_cast<UIControl*>(EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), UString("*") + ".dat", EE_SCREENS_SE_MAP_ELEVATION_FILE, gSeplScreenFont, GE2DPoint(f[0], f[1]), 200, theForm, (unsigned long)i[2])));
    case EE_SCREENS_SEMPX_FILE_COMBO_HELP: static_cast<UIControl*>(p[0])->SetStringTableID(IDS_ELEVATION_FILE_TO_USE_WITH_BLANK);
        return 0;
    case EE_SCREENS_SEMPX_BLANK_MAP: (new EESEARust(EE_SCREENS_SEW_BLANK_MAP, NULL, i[0], i[1], i[2]))->Dereference();
        return 0;
    case EE_SCREENS_SEMPX_RANDOM_MAP: (new EESEARust(EE_SCREENS_SEW_RANDOM_MAP, NULL, i[0], i[1]))->Dereference();
        return 0;
    case EE_SCREENS_SEMPX_RANDOM_NEW: return EESEOut(i, new URandomIntegers);
    case EE_SCREENS_SEMPX_RANDOM_SEED: static_cast<URandomIntegers*>(p[0])->SetSeed(TMGetTime());
        return 0;
    case EE_SCREENS_SEMPX_RANDOM_DRAW: return (int32_t)static_cast<URandomIntegers*>(p[0])->Generate(0, 1000000);
    case EE_SCREENS_SEMPX_RANDOM_DELETE: delete static_cast<URandomIntegers*>(p[0]);
        return 0;
    case EE_SCREENS_SEMPX_PROCESS_SELECTION: static_cast<UIControl*>(p[0])->GetTriggerEvent(kControlTriggerSelectionChanged)->ProcessEvent(NULL, static_cast<UIControl*>(p[0]));
        return 0;
    case EE_SCREENS_SEMPX_FILE_ENTRIES: EEUIFileComboEntries(static_cast<UIControl*>(p[0]));
        return 0;
    }
    return 0;
}

// ==== EEUIFSEUpgradePanel.cpp =====================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFSEUpgradePanel.cpp (file name inferred: no __FILE__, no RTTI). The unit tab's
// upgrade panel: 0x1a4e99..0x1a5529 (ctor, dtor, ShowUnit). After EEUIFSEUndo.cpp (0x1a4dbe..0x1a4e99), before
// EESEACreateBlankMap.cpp (0x1a5529). Unit flags: the exe module set.
// the shared empty byte string (the original references it at 0x1a4eb4; no other string has its contents)

// The panel whole in Rust (ee_screens editor_tabsx.rs SeupPanel: the status box and its controls as handles; once
// EEUIFSEUpgradePanel, a class of those pointers with its ctor, dtor and ShowUnit): its single statements here

namespace {

GERectangle SeupxRect(const float* f) { return GERectangle(f[0], f[1], f[2], f[3]); }
UILayoutUtility* SeupxLayout(void* const* p) { return static_cast<UILayoutUtility*>(p[2]); }
EEUIFMGStatusBox* SeupxBox(void* const* p) { return static_cast<EEUIFMGStatusBox*>(p[0]); }
// a control's handle (its UIControl*) as its own class
template <class T>
T* SeupxAs(void* inControl) { return static_cast<T*>(static_cast<UIControl*>(inControl)); }

}   // namespace

// the panel's single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEUPX_*: p0 the box or a control, p1 the
// form or a control, p2 the layout or a control)
extern "C" int32_t ee_screenscpp_seupx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    EEUIFScenarioEditor* theForm = static_cast<EEUIFScenarioEditor*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEUPX_NEW_BOX: return EESEOut(i, new EEUIFMGStatusBox(theForm));
    case EE_SCREENS_SEUPX_NEW_PORTRAIT: return EESEOut(i, static_cast<UIControl*>(new EEUICPortrait(theForm, SeupxRect(f), (unsigned long)i[0], (unsigned long)i[1], false)));
    case EE_SCREENS_SEUPX_PORTRAIT_RIGHT: f[0] = static_cast<UIControl*>(p[0])->GetRectangle().GetRight();
        return 0;
    case EE_SCREENS_SEUPX_PORTRAIT_TOP: f[0] = static_cast<UIControl*>(p[0])->GetRectangle().GetTop();
        return 0;
    case EE_SCREENS_SEUPX_NEW_NAME_LABEL: return EESEOut(i, static_cast<UIControl*>(new UITextLabel(UWideString(gEmptyString), gFontTahoma12, (unsigned long)i[0], GERectangle(GE2DPoint(f[0], f[1]), f[2], f[3]), theForm, 0, (unsigned long)i[1], 0)));
    case EE_SCREENS_SEUPX_NEW_LAYOUT: return EESEOut(i, new UILayoutUtility);
    case EE_SCREENS_SEUPX_LAYOUT_LEFT: SeupxLayout(p)->SetLeft(0, f[0]);
        return 0;
    case EE_SCREENS_SEUPX_LAYOUT_RIGHT: SeupxLayout(p)->SetRight(0, f[0]);
        return 0;
    case EE_SCREENS_SEUPX_LAYOUT_TOP: SeupxLayout(p)->SetTop(3, f[0]);
        return 0;
    case EE_SCREENS_SEUPX_LAYOUT_BOTTOM: SeupxLayout(p)->SetBottom(3, f[0]);
        return 0;
    case EE_SCREENS_SEUPX_LAYOUT_CALCULATE: SeupxLayout(p)->CalculateRectangle(theForm->GetRectangle(), *reinterpret_cast<GERectangle*>(f), false);
        return 0;
    case EE_SCREENS_SEUPX_LAYOUT_DELETE: delete SeupxLayout(p);
        return 0;
    case EE_SCREENS_SEUPX_NEW_BAR: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGStatusBar((unsigned long)i[0], (unsigned long)i[1], SeupxLayout(p), 0x400, 0x300, SeupxRect(f), theForm, true, true, false)));
    case EE_SCREENS_SEUPX_NEW_ATTRIBUTE: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGAttribute(gFontTahoma10, theForm, SeupxRect(f), (unsigned long)i[1], (unsigned long)i[0], GEColor(0.0f, 0.0f, 0.0f), true, 0)));
    case EE_SCREENS_SEUPX_NEW_ROW_LABEL: return EESEOut(i, static_cast<UIControl*>(new UITextLabel(UWideString(gEmptyString), gFontTahoma12, (unsigned long)i[0], GERectangle(GE2DPoint(f[0], f[1]), f[2], f[3]), theForm, 0, (unsigned long)i[1], 0)));
    case EE_SCREENS_SEUPX_BOX_ROW: ee_screens_status_box_set_controls(SeupxBox(p), (int64_t)(long)(i[2]), static_cast<UIControl*>(p[1]), static_cast<UIControl*>(p[2]));
        return 0;
    case EE_SCREENS_SEUPX_NEW_ARMOR_LABEL: return EESEOut(i, static_cast<UIControl*>(new UITextLabel(gSefxText, gFontTahoma12, (unsigned long)i[0], GERectangle(156.0f, 634.0f, 240.0f, 650.0f), theForm, 0, (unsigned long)i[1], 0)));
    case EE_SCREENS_SEUPX_BOX_PORTRAIT: SeupxBox(p)->mC8C = SeupxAs<EEUICPortrait>(p[1]);
        return 0;
    case EE_SCREENS_SEUPX_BOX_NAME: SeupxBox(p)->mC90 = SeupxAs<UITextLabel>(p[1]);
        return 0;
    case EE_SCREENS_SEUPX_BOX_LEFT_BAR: SeupxBox(p)->mC84 = SeupxAs<EEUIFMGStatusBar>(p[1]);
        return 0;
    case EE_SCREENS_SEUPX_BOX_MIDDLE_BAR: SeupxBox(p)->mC88 = SeupxAs<EEUIFMGStatusBar>(p[1]);
        return 0;
    case EE_SCREENS_SEUPX_BOX_ARMOR: SeupxBox(p)->mC98 = SeupxAs<UITextLabel>(p[1]);
        return 0;
    case EE_SCREENS_SEUPX_DELETE_BOX: delete SeupxBox(p);
        return 0;
    case EE_SCREENS_SEUPX_DELETE_PORTRAIT: delete SeupxAs<EEUICPortrait>(p[0]);
        return 0;
    case EE_SCREENS_SEUPX_DELETE_LABEL: delete SeupxAs<UITextLabel>(p[0]);
        return 0;
    case EE_SCREENS_SEUPX_DELETE_BAR: delete SeupxAs<EEUIFMGStatusBar>(p[0]);
        return 0;
    case EE_SCREENS_SEUPX_DELETE_ATTRIBUTE: delete SeupxAs<EEUIFMGAttribute>(p[0]);
        return 0;
    case EE_SCREENS_SEUPX_FILL: SeupxBox(p)->Fill(static_cast<EEUnit*>(p[1]));
        return 0;
    }
    return 0;
}

// ==== EEUIFSETerrain.cpp ==========================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFSETerrain.cpp (__FILE__ 0x4c561c, the ctor's ESVERIFYs). The scenario
// editor's terrain tab: 0x1aaad4..0x1ac48b (the list boxes' draw/copy members, the paint type check, the paint
// control's CreatePaintAction, the change events, the tab's ctor, then the list boxes' inline COMDATs). After
// EESEATestScenario.cpp, before EEUIFSETRBPaintType.cpp.
// The terrain name order (0x1aee71): the localized terrain names compared without case (editor_setnx.rs
// terrain_less). It has no state and returns via ret 8 (provisional name).
struct EESETerrainNameLess {
    bool operator()(EETerrainTable* inFirst, EETerrainTable* inSecond) { return ee_screens_setnx_terrain_less(inFirst->mNameID, inSecond->mNameID); }
};

// The type and colour lists' change events (EEUIETerrainTypeChange 0x1ab6d7, EEUIETerrainColorChange 0x1ab4bc) are
// EESEERust kinds (ee_screens editor_events.rs: EE_SCREENS_SEE_TERRAIN_TYPE, _COLOR; the tab's change in Rust)

namespace {

// the statements' locals (editor_setnx.rs): the in-editor terrains, a string, the two lists' lines
std::vector<EETerrainTable*> sSetnxTerrains;
UWideString sSetnxText;
std::vector<EESEUITTData> sSetnxLines;
std::vector<std::vector<GEColor> > sSetnxColors;

EESEUITerrainTypeLB* SetnxTypes(void* inControl) { return static_cast<EESEUITerrainTypeLB*>(static_cast<UIControl*>(inControl)); }

EESEUITerrainColorLB* SetnxColors(void* inControl) { return static_cast<EESEUITerrainColorLB*>(static_cast<UIControl*>(inControl)); }

EETerrainTable* SetnxTerrain(void* inTerrain) { return static_cast<EETerrainTable*>(inTerrain); }

UIBitmap* SetnxPreview(void* inControl) { return static_cast<UIBitmap*>(static_cast<UIControl*>(inControl)); }

// the list boxes as their own members pass them (`this`)
EESEUITerrainColorLB* SetlbColors(void* inList) { return static_cast<EESEUITerrainColorLB*>(inList); }

EESEUITerrainTypeLB* SetlbTypes(void* inList) { return static_cast<EESEUITerrainTypeLB*>(inList); }

}   // namespace

// The terrain tab's host (editor_terrain.rs EE_SCREENS_SETN_OP_*, from 1000: p0 the control or the out slot, p1 the
// form) and its single statements (editor_setnx.rs EE_SCREENS_SETNX_*: p0 the made object's out slot, else as named;
// the Rust composes the host's sequences; the bitmaps' stretch and tint are Rust's, ee_render bmpobj.rs)
extern "C" int32_t ee_screenscpp_setnx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SETN_OP_TYPE_TABLE: *static_cast<void**>(p[0]) = EETerrainTypeTable::Get(i[0]); return 0;
    case EE_SCREENS_SETN_OP_ADD: EESEForm(p)->AddControl(static_cast<UIControl*>(p[0]), (unsigned long)i[0]); return 0;
    case EE_SCREENS_SETN_OP_LINE_TEXTURE: return SetnxTypes(p[0])->GetData((unsigned long)i[0]).mTexture != NULL;
    case EE_SCREENS_SETN_OP_COLOR_SELECT: SetnxColors(p[0])->ChangeSelectionIndex((unsigned long)i[0], false, true); return 0;
    case EE_SCREENS_SETN_OP_FIRE: static_cast<UIControl*>(p[0])->FireTriggerEvent(kControlTriggerSelectionChanged); return 0;
    case EE_SCREENS_SETN_OP_DIRTY: SetnxPreview(p[0])->SetDirty(true); return 0;
    case EE_SCREENS_SETN_OP_COLOR_COUNT: return (int32_t)SetnxColors(p[0])->GetData((unsigned long)i[0]).size();
    case EE_SCREENS_SETNX_TT_COUNT: return (int32_t)EETerrainTypeTable::GetCount();
    case EE_SCREENS_SETNX_TT_IN_EDITOR: return EETerrainTypeTable::Get(i[0]) != NULL && EETerrainTypeTable::Get(i[0])->mIsInEditor;
    case EE_SCREENS_SETNX_TT_GET: EESEOutSlot(p) = EETerrainTypeTable::Get(i[0]); return 0;
    case EE_SCREENS_SETNX_T_CLEAR: sSetnxTerrains.clear(); return 0;
    case EE_SCREENS_SETNX_T_COUNT: return (int32_t)EETerrainTable::GetNumTables();
    case EE_SCREENS_SETNX_T_IN_EDITOR: return EETerrainTable::Get(i[0]) != NULL && EETerrainTable::Get(i[0])->mIsInEditor;
    case EE_SCREENS_SETNX_T_PUSH: sSetnxTerrains.push_back(EETerrainTable::Get(i[0])); return 0;
    case EE_SCREENS_SETNX_T_SIZE: return (int32_t)sSetnxTerrains.size();
    case EE_SCREENS_SETNX_T_SORT: std::sort(sSetnxTerrains.begin(), sSetnxTerrains.end(), EESETerrainNameLess()); return 0;
    case EE_SCREENS_SETNX_T_AT: EESEOutSlot(p) = sSetnxTerrains[(size_t)i[0]]; return 0;
    case EE_SCREENS_SETNX_T_CLASS_COUNT: return (int32_t)SetnxTerrain(p[1])->mUnitClasses.size();
    case EE_SCREENS_SETNX_T_PREVIEW: *static_cast<GETexture**>(p[2]) = SetnxTerrain(p[1])->mPreviewTexture; return 0;
    case EE_SCREENS_SETNX_T_CLASS: return (int32_t)SetnxTerrain(p[1])->mUnitClasses[0];
    case EE_SCREENS_SETNX_STRING: gResource->GetString(i[0], sSetnxText); return 0;
    case EE_SCREENS_SETNX_TEXT: EESEOutSlot(p) = (void*)(const char*)sSetnxText; return 0;
    case EE_SCREENS_SETNX_FONT_HEIGHT: return (int32_t)gSeplScreenFont->GetHeight();
    case EE_SCREENS_SETNX_RADIO_ON_HEIGHT: f[0] = EESEForm(p)->GetManager()->GetRadioOn()->GetHeight(); return 0;
    case EE_SCREENS_SETNX_NEW_RADIO:   // the paint type's and the brush group's (editor_brush.rs): i kind, id, index, checked
        EESEOutSlot(p) = static_cast<UIRadioButton*>(new EEUIShellRadio(i[0], EESEArgs(p[2]), i[1], sSetnxText, gSeplScreenFont,
                                                                         EESERect(f), EESEForm(p), i[2], 0, false, i[3] != 0, false));
        return 0;
    case EE_SCREENS_SETNX_LABEL_BG: static_cast<UIRadioButton*>(p[1])->GetTextLabel()->SetBgOpacity(0.4f); return 0;
    case EE_SCREENS_SETNX_LABEL_TRANSPARENT: static_cast<UIRadioButton*>(p[1])->GetTextLabel()->GetGEText()->SetIsTransparent(true); return 0;
    case EE_SCREENS_SETNX_LABEL_YELLOW: static_cast<UIRadioButton*>(p[1])->GetTextLabel()->GetGEText()->SetFgColor(GEColor(f[0], f[1], f[2])); return 0;
    case EE_SCREENS_SETNX_RADIO_CONTROL: EESEOutSlot(p) = static_cast<UIControl*>(static_cast<UIRadioButton*>(p[1])); return 0;
    case EE_SCREENS_SETNX_LINES_NEW: sSetnxLines = std::vector<EESEUITTData>((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_LINE_NAME: gResource->GetString(static_cast<EETerrainTable* const*>(p[1])[i[0]]->mNameID, sSetnxLines[(size_t)i[0]].mName); return 0;
    case EE_SCREENS_SETNX_LINE_COLOR_SET: sSetnxLines[(size_t)i[0]].mColorSet = i[1]; return 0;
    case EE_SCREENS_SETNX_TYPE_LIST_NEW:
        EESEOutSlot(p) = new EESEUITerrainTypeLB(EE_SCREENS_SE_TERRAIN_TERRAIN_TYPE, gU531934, sSetnxLines, EESERect(f), EESEForm(p), i[0], 2);
        return 0;
    case EE_SCREENS_SETNX_LINES_CLEAR: sSetnxLines.clear(); return 0;
    case EE_SCREENS_SETNX_TYPE_EVENT: EESEOutSlot(p) = static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_TERRAIN_TYPE, p[1])); return 0;
    case EE_SCREENS_SETNX_TYPE_TRIGGER:
        static_cast<EESEUITerrainTypeLB*>(p[1])->SetTriggerEvent(kControlTriggerSelectionChanged, static_cast<UIEvent*>(p[2]));
        return 0;
    case EE_SCREENS_SETNX_EVENT_RELEASE: static_cast<UIEvent*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SETNX_TYPE_TEXT_TRANSPARENT: static_cast<EESEUITerrainTypeLB*>(p[1])->mText->SetIsTransparent(true); return 0;
    case EE_SCREENS_SETNX_TYPE_TEXT_YELLOW: static_cast<EESEUITerrainTypeLB*>(p[1])->mText->SetFgColor(GEColor(f[0], f[1], f[2])); return 0;
    case EE_SCREENS_SETNX_TYPE_SELECTED_CLEAR: static_cast<EESEUITerrainTypeLB*>(p[1])->GetSelectedBackground()->SetOpacity(0.0f); return 0;
    case EE_SCREENS_SETNX_TYPE_BG: static_cast<EESEUITerrainTypeLB*>(p[1])->SetBgOpacity(0.4f); return 0;
    case EE_SCREENS_SETNX_TYPE_ADD: EESEForm(p)->AddControl(static_cast<EESEUITerrainTypeLB*>(p[2]), 3); return 0;
    case EE_SCREENS_SETNX_TYPE_CONTROL: EESEOutSlot(p) = static_cast<UIControl*>(static_cast<EESEUITerrainTypeLB*>(p[1])); return 0;
    case EE_SCREENS_SETNX_COLORS_NEW: sSetnxColors = std::vector<std::vector<GEColor> >((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_TYPE_FIRST_COLOR: return (int32_t)static_cast<EETerrainTypeTable* const*>(p[1])[i[0]]->mFirstColor;
    case EE_SCREENS_SETNX_TYPE_LAST_COLOR: return (int32_t)static_cast<EETerrainTypeTable* const*>(p[1])[i[0]]->mLastColor;
    case EE_SCREENS_SETNX_COLORS_PUSH: sSetnxColors[(size_t)i[0]].push_back(EETerrainColorTable::Get(i[1])->mColor); return 0;
    case EE_SCREENS_SETNX_COLOR_LIST_NEW:
        EESEOutSlot(p) = new EESEUITerrainColorLB(EE_SCREENS_SE_TERRAIN_TERRAIN_COLOR_TYPE, sSetnxColors, 16, false, EESERect(f), EESEForm(p), i[0], 2);
        return 0;
    case EE_SCREENS_SETNX_COLORS_CLEAR: sSetnxColors.clear(); return 0;
    case EE_SCREENS_SETNX_COLOR_EVENT: EESEOutSlot(p) = static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_TERRAIN_COLOR, p[1])); return 0;
    case EE_SCREENS_SETNX_COLOR_TRIGGER:
        static_cast<EESEUITerrainColorLB*>(p[1])->SetTriggerEvent(kControlTriggerSelectionChanged, static_cast<UIEvent*>(p[2]));
        return 0;
    case EE_SCREENS_SETNX_COLOR_SELECT: static_cast<EESEUITerrainColorLB*>(p[1])->ChangeSelectionIndex((unsigned long)i[0], false, true); return 0;
    case EE_SCREENS_SETNX_COLOR_SELECTED_CLEAR: static_cast<EESEUITerrainColorLB*>(p[1])->GetSelectedBackground()->SetOpacity(0.0f); return 0;
    case EE_SCREENS_SETNX_COLOR_BG: static_cast<EESEUITerrainColorLB*>(p[1])->SetBgOpacity(0.4f); return 0;
    case EE_SCREENS_SETNX_COLOR_ADD: EESEForm(p)->AddControl(static_cast<EESEUITerrainColorLB*>(p[2]), 3); return 0;
    case EE_SCREENS_SETNX_COLOR_CONTROL: EESEOutSlot(p) = static_cast<UIControl*>(static_cast<EESEUITerrainColorLB*>(p[1])); return 0;
    case EE_SCREENS_SETNX_PAINT_NEW:
        EESEOutSlot(p) = new EEUIShellControl(EE_SCREENS_SK_TERRAIN_PAINT, EESEArgs(p[2]), 205, EESERect(f), EESEForm(p), i[0], 0);
        return 0;
    case EE_SCREENS_SETNX_ADD_CONTROL: EESEForm(p)->AddControl(static_cast<UIControl*>(p[2]), 3); return 0;
    case EE_SCREENS_SETNX_NEW_BITMAP: EESEOutSlot(p) = new GEBitmap; return 0;
    case EE_SCREENS_SETNX_UIBITMAP_NEW:
        EESEOutSlot(p) = new UIBitmap(EE_SCREENS_SE_TERRAIN_BITMAP, static_cast<GEBitmap*>(p[2]), EESERect(f), EESEForm(p), i[0]);
        return 0;
    case EE_SCREENS_SETNX_BITMAP_RELEASE: static_cast<GEBitmap*>(p[1])->Dereference(); return 0;
    case EE_SCREENS_SETNX_UIBITMAP_ADD: EESEForm(p)->AddControl(static_cast<UIBitmap*>(p[2]), 3); return 0;
    case EE_SCREENS_SETNX_UIBITMAP_CONTROL: EESEOutSlot(p) = static_cast<UIControl*>(static_cast<UIBitmap*>(p[1])); return 0;
    case EE_SCREENS_SETNX_LOAD_PREVIEWS: ee_gamecpp_db_terrain_previews(true); return 0;
    case EE_SCREENS_SETNX_RELEASE_PREVIEWS: ee_gamecpp_db_terrain_previews(false); return 0;
    case EE_SCREENS_SETNX_COLORS_SELECTION: return (int32_t)SetnxColors(p[1])->GetCurrentSelection(*static_cast<unsigned long*>(p[2]));
    case EE_SCREENS_SETNX_TYPES_SELECTION: return (int32_t)SetnxTypes(p[1])->GetCurrentSelection(*static_cast<unsigned long*>(p[2]));
    case EE_SCREENS_SETNX_LINE_TEXTURE: EESEOutSlot(p) = SetnxTypes(p[1])->GetData((unsigned long)i[0]).mTexture; return 0;
    case EE_SCREENS_SETNX_CLASS_EXISTS: return gUnitClassTable[i[0]] != NULL;
    case EE_SCREENS_SETNX_CLASS_BUTTON_TEXTURE: EESEOutSlot(p) = gUnitClassTable[i[0]]->mButton->mTexture; return 0;
    case EE_SCREENS_SETNX_PREVIEW_TEXTURE:
        SetnxPreview(p[1])->GetBitmap()->SetTexture(static_cast<GETexture*>(p[2]), SetnxTypes(p[0])->GetScreenIndex());
        return 0;
    case EE_SCREENS_SETNX_TEXTURE_WIDTH: return (int32_t)static_cast<GETexture*>(p[1])->GetWidth();
    case EE_SCREENS_SETNX_TEXTURE_HEIGHT: return (int32_t)static_cast<GETexture*>(p[1])->GetHeight();
    case EE_SCREENS_SETNX_PREVIEW_BITMAP: EESEOutSlot(p) = SetnxPreview(p[1])->GetBitmap()->GetRust(); return 0;
    case EE_SCREENS_SETNX_PREVIEW_RECT: *static_cast<GERectangle*>(p[2]) = SetnxPreview(p[1])->GetRectangle(); return 0;
    case EE_SCREENS_SETNX_SCREEN: return (int32_t)static_cast<UIControl*>(p[1])->GetScreenIndex();
    case EE_SCREENS_SETNX_LINE_COLORS: EESEOutSlot(p) = (void*)SetnxColors(p[1])->GetData((unsigned long)i[0]).data(); return 0;
    case EE_SCREENS_SETNX_POST_408: static_cast<EEUIFScenarioEditor*>(EESEForm(p))->GetLoadThread()->Post408(reinterpret_cast<void*>((intptr_t)i[0])); return 0;
    case EE_SCREENS_SETNX_POST_409: static_cast<EEUIFScenarioEditor*>(EESEForm(p))->GetLoadThread()->Post409(reinterpret_cast<void*>((intptr_t)i[0])); return 0;
    case EE_SCREENS_SETNX_PAINT_CENTERED: EEUIShell::Op(static_cast<UIControl*>(p[1]), EE_SCREENS_SKOP_PAINT_SET_CENTERED, i[0] != 0); return 0;
    case EE_SCREENS_SETNX_PAINT_TERRAIN: EESEOutSlot(p) = static_cast<EESEAPaint*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_TERRAIN, i[0], i[1])); return 0;
    case EE_SCREENS_SETNX_PAINT_BULLDOZER: EESEOutSlot(p) = static_cast<EESEAPaint*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_BULLDOZER)); return 0;
    // the list boxes (p1 the list, as its own class passed it)
    case EE_SCREENS_SETNX_C_BASE_COPY: return (int32_t)SetlbColors(p[1])->UIListBox<std::vector<GEColor> >::CopyData();
    case EE_SCREENS_SETNX_C_FOCUS_ON: SetlbColors(p[1])->SetCopiedHasFocus(true); return 0;
    case EE_SCREENS_SETNX_C_COPY_COUNT: return (int32_t)SetlbColors(p[1])->mCopyLineArray.size();
    case EE_SCREENS_SETNX_C_LINE_SIZE: return (int32_t)SetlbColors(p[1])->mCopyLineArray[(size_t)i[0]].size();
    case EE_SCREENS_SETNX_C_COPY_RECT: *static_cast<GERectangle*>(p[2]) = SetlbColors(p[1])->GetCopyTextRectangle(); return 0;
    case EE_SCREENS_SETNX_C_LINE_HEIGHT: return (int32_t)SetlbColors(p[1])->GetLineHeight();
    case EE_SCREENS_SETNX_RHOMBUS_NEW: EESEOutSlot(p) = new GERhombus; return 0;
    case EE_SCREENS_SETNX_RHOMBUS_RECT: static_cast<GERhombus*>(p[1])->SetRectangle(*static_cast<const GERectangle*>(p[2])); return 0;
    case EE_SCREENS_SETNX_C_RHOMBUS_COLOR: static_cast<GERhombus*>(p[2])->SetColor(SetlbColors(p[1])->mCopyLineArray[(size_t)i[0]][(size_t)i[1]]); return 0;
    case EE_SCREENS_SETNX_C_DRAW_RHOMBUS:
        SetlbColors(p[1])->GetRasterizer()->Draw(static_cast<GERhombus*>(p[2]), SetlbColors(p[1])->GetScreenIndex());
        return 0;
    case EE_SCREENS_SETNX_RHOMBUS_DELETE: delete static_cast<GERhombus*>(p[1]); return 0;
    case EE_SCREENS_SETNX_C_BASE_DRAW: return (int32_t)SetlbColors(p[1])->UIListBox<std::vector<GEColor> >::DrawPolygons();
    case EE_SCREENS_SETNX_T_COPY_COUNT: return (int32_t)SetlbTypes(p[1])->mCopyLineArray.size();
    case EE_SCREENS_SETNX_T_COPY_HAS_TEXTURE: return SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mTexture != NULL;
    case EE_SCREENS_SETNX_T_COPY_RELEASE: SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mTexture->Dereference(); return 0;
    case EE_SCREENS_SETNX_T_COPY_CLEAR: SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mTexture = NULL; return 0;
    case EE_SCREENS_SETNX_T_COPY_REFERENCE: SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mTexture->Reference(); return 0;
    case EE_SCREENS_SETNX_T_BASE_COPY: return (int32_t)SetlbTypes(p[1])->UIListBox<EESEUITTData>::CopyData();
    case EE_SCREENS_SETNX_T_BITMAP_RELEASE: SetlbTypes(p[1])->mBitmap->Dereference(); return 0;
    case EE_SCREENS_SETNX_T_TEXT_DELETE: delete SetlbTypes(p[1])->mText; return 0;
    case EE_SCREENS_SETNX_T_COPY_TEXT_DELETE: delete SetlbTypes(p[1])->mCopyText; return 0;
    case EE_SCREENS_SETNX_T_COPY_TEXT: *SetlbTypes(p[1])->mCopyText = *SetlbTypes(p[1])->mText; return 0;
    case EE_SCREENS_SETNX_T_HAS_SELECTION: return SetlbTypes(p[1])->GetCopiedHasSelection();
    case EE_SCREENS_SETNX_T_FOCUS_OFF: SetlbTypes(p[1])->SetCopiedHasFocus(false); return 0;
    case EE_SCREENS_SETNX_T_SET_FRAMED: SetlbTypes(p[1])->mIsSelectionFramed = i[0] != 0; return 0;
    case EE_SCREENS_SETNX_T_FOCUS_COLOR: SetlbTypes(p[1])->SetCopiedFocusedRectColor(SetlbTypes(p[1])->GetFocusedRectColor()); return 0;
    case EE_SCREENS_SETNX_T_FRAMED: return SetlbTypes(p[1])->mIsSelectionFramed;
    case EE_SCREENS_SETNX_LINE_NEW:
        EESEOutSlot(p) = new GELine(GE2DPoint(), GE2DPoint(), SetlbTypes(p[1])->GetCopiedFocusedRectColor(),
                             SetlbTypes(p[1])->GetCopiedFocusedRectColor(), 1.0f);
        return 0;
    case EE_SCREENS_SETNX_T_BASE_DRAW: return (int32_t)SetlbTypes(p[1])->UIListBox<EESEUITTData>::DrawPolygons();
    case EE_SCREENS_SETNX_T_COPY_TEXTURE: EESEOutSlot(p) = SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mTexture; return 0;
    case EE_SCREENS_SETNX_T_BITMAP_TEXTURE: SetlbTypes(p[1])->mBitmap->SetTexture(static_cast<GETexture*>(p[2]), SetlbTypes(p[1])->GetScreenIndex()); return 0;
    case EE_SCREENS_SETNX_T_COPY_RECT: *static_cast<GERectangle*>(p[2]) = SetlbTypes(p[1])->GetCopyTextRectangle(); return 0;
    case EE_SCREENS_SETNX_T_LINE_HEIGHT: return (int32_t)SetlbTypes(p[1])->GetLineHeight();
    case EE_SCREENS_SETNX_T_BITMAP: EESEOutSlot(p) = SetlbTypes(p[1])->mBitmap->GetRust(); return 0;
    case EE_SCREENS_SETNX_T_BITMAP_AT: SetlbTypes(p[1])->mBitmap->SetLocation(static_cast<const GERectangle*>(p[2])->GetTopLeft()); return 0;
    case EE_SCREENS_SETNX_T_DRAW_BITMAP: return (int32_t)SetlbTypes(p[1])->GetRasterizer()->Draw(SetlbTypes(p[1])->mBitmap, SetlbTypes(p[1])->GetScreenIndex());
    case EE_SCREENS_SETNX_T_SELECTED_RECT: *static_cast<GERectangle*>(p[2]) = SetlbTypes(p[1])->GetCopiedSelectedBackground()->GetRectangle(); return 0;
    case EE_SCREENS_SETNX_LINE_START: static_cast<GELine*>(p[1])->SetStartPoint(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SETNX_LINE_END: static_cast<GELine*>(p[1])->SetEndPoint(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SETNX_T_DRAW_LINE: return (int32_t)SetlbTypes(p[1])->GetRasterizer()->Draw(static_cast<GELine*>(p[2]), SetlbTypes(p[1])->GetScreenIndex());
    case EE_SCREENS_SETNX_LINE_DELETE: delete static_cast<GELine*>(p[1]); return 0;
    case EE_SCREENS_SETNX_T_SCROLL_TEXT: SetlbTypes(p[1])->DrawScrollBarText(); return 0;
    case EE_SCREENS_SETNX_T_CONTROL_TEXT: SetlbTypes(p[1])->UIControl::DrawTextA(); return 0;
    case EE_SCREENS_SETNX_T_DRAW_COUNT: return (int32_t)SetlbTypes(p[1])->GetDrawCount();
    case EE_SCREENS_SETNX_T_TEXT_AT: SetlbTypes(p[1])->mCopyText->SetLocation(GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SETNX_T_TEXT_NAME: SetlbTypes(p[1])->mCopyText->SetText(SetlbTypes(p[1])->mCopyLineArray[(size_t)i[0]].mName); return 0;
    case EE_SCREENS_SETNX_T_DRAW_TEXT: return (int32_t)SetlbTypes(p[1])->GetForm()->DrawClippedText(EESERect(f), SetlbTypes(p[1])->mCopyText, SetlbTypes(p[1]));
    case EE_SCREENS_SETNX_T_DATA_HAS_TEXTURE: return SetnxTypes(p[1])->mData[(size_t)i[0]].mTexture != NULL;
    case EE_SCREENS_SETNX_T_DATA_RELEASE: SetnxTypes(p[1])->mData[(size_t)i[0]].mTexture->Dereference(); return 0;
    case EE_SCREENS_SETNX_T_DATA_SET: SetnxTypes(p[1])->mData[(size_t)i[0]].mTexture = static_cast<GETexture*>(p[2]); return 0;
    case EE_SCREENS_SETNX_T_DATA_REFERENCE: SetnxTypes(p[1])->mData[(size_t)i[0]].mTexture->Reference(); return 0;
    }
    return 0;
}

// ==== EEUIFSETRBPaintType.cpp =====================================================================================
// C:\EEX\Empire Earth\Scenario Editor\EEUIFSETRBPaintType.cpp (file name inferred: no __FILE__). 0x1ac48b..0x1afa90,
// with the functions of EEUIESLLoadScreen.cpp folded in (the editor's tool bar events, EESMDialogMessage's
// Load/Save; the load screen event is a screen code, ee_screens save_load.rs). Unit flags: the exe module set.
// These are genuine original RTTI classes. Their original header placement is provisional;
// first construction is in the editor toolbar builder 0x19f0b1 (CreateToolbarButtons, EEUIFScenarioEditor.cpp).
// All three are sizeof(UIEvent) = 0x0c, with no additional fields.


// 0x1ac48b..0x1af2a9 (the EEUIFSETRBPaintType ctor, EEUIFSETerrain's members and the unit's template COMDATs)
// moved to EEUIFSETerrain.cpp (one translation unit; its UIListBox<vector<GEColor> > /
// UIListBox<EESEUITTData> COMDATs are what that file compiles).

// The host of the editor form's events whole in Rust (EE_SCREENS_SEE_OP_*; EESEERust in ee/EESEARust.h)
void FillScenarioComboBox(UIComboBox* inComboBox, UITextLabel* inLabel, bool inAreas);   // EESETSEffect.cpp
void FillAreaObjectComboBox(UITextLabel* inLabel, UIComboBox* inComboBox, bool inAreas);   // EESETSEffect.cpp

// (the host's ops, EE_SCREENS_SEE_OP_*, are Rust's: the toolkit's in editor_direct.rs, the sequences and the Rust
// objects' calls in editor_tabsx.rs, the rest over ee_screenscpp_seex below: editor_whole_ffi.rs)

namespace {

std::vector<UWideString> sSeexNames;   // EE_SCREENS_SEEX_NAMES_*'s epoch titles

}   // namespace

// the events' single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEEX_*: p0 the object, p1 a second)
extern "C" int32_t ee_screenscpp_seex(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEEX_REFERENCE: static_cast<EEAction*>(p[0])->Reference();
        return 0;
    case EE_SCREENS_SEEX_NEW_VIEWPORT: return EESEOut(i, static_cast<UIEvent*>(new EESEERust(EE_SCREENS_SEE_CHANGE_VIEWPORT)));
    case EE_SCREENS_SEEX_EVENT_RUST: return EESEOut(i, static_cast<EESEERust*>(static_cast<UIEvent*>(p[0]))->mEvent);
    case EE_SCREENS_SEEX_POST_EVENT: return (int32_t)gUserInterface->PostEvent(static_cast<UIEvent*>(p[0]), NULL);
    case EE_SCREENS_SEEX_NEW_QUICK_SAVE: return EESEOut(i, static_cast<EEAction*>(new EESEARust(EE_SCREENS_SEW_QUICK_SAVE, static_cast<EEAction*>(p[0]))));
    case EE_SCREENS_SEEX_PRINT: sprintf(gSefxText, static_cast<const char*>(p[1]), (double)f[0]);
        return 0;
    case EE_SCREENS_SEEX_LABEL_TEXT: static_cast<UITextLabel*>(p[0])->SetText(gSefxText);
        return 0;
    case EE_SCREENS_SEEX_FILL_SCENARIO: FillScenarioComboBox(static_cast<UIComboBox*>(p[0]), static_cast<UITextLabel*>(p[1]), i[0] != 0);
        return 0;
    case EE_SCREENS_SEEX_FILL_AREA_OBJECT: FillAreaObjectComboBox(static_cast<UITextLabel*>(static_cast<UIForm*>(p[0])->GetControlById(i[0])), static_cast<UIComboBox*>(static_cast<UIForm*>(p[0])->GetControlById(i[1])), i[2] != 0);
        return 0;
    case EE_SCREENS_SEEX_NAMES_CLEAR: sSeexNames.clear();
        return 0;
    case EE_SCREENS_SEEX_EPOCH_TITLE: gResource->GetString((long)ee_tech_epoch_title_id((int32_t)(long)((unsigned long)i[0])), gSefxText);
        return 0;
    case EE_SCREENS_SEEX_NAMES_PUSH: sSeexNames.push_back(gSefxText);
        return 0;
    case EE_SCREENS_SEEX_COMBO_CLEAR: static_cast<UIComboBox*>(p[0])->DeleteAllEntries();
        return 0;
    case EE_SCREENS_SEEX_COMBO_APPEND: static_cast<UIComboBox*>(p[0])->AppendStringArray(sSeexNames);
        return 0;
    case EE_SCREENS_SEEX_EPOCH_COUNT: return (int32_t)(long)ee_tech_epoch_count();
    case EE_SCREENS_SEEX_HAS_EDITOR: return gUIManager->GetScenarioEditorForm() != NULL;
    }
    return 0;
}

// (EESMDialogMessage::Load and Save: Scenario Manager/EEScenarioManager.cpp, with its constructors)
