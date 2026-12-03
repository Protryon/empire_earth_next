// The Scenario Editor's units as one unit (game core lane, round 19): each original unit a section under its own
// comment, in link order, with one include list.
#include <windows.h>
#include "rust/sim/cp.h"
#include "rust/game/gamecpp.h"
#include <string>

#include "lle/LowLevelEngine.h"
#include "lle/UITriStateCheckBox.h"
#include "ee/EEColorTable.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEWorld.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIShell.h"
#include "ee/EESEARust.h"
#include "rust/game/ai_host.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EESELoadThread.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEDatabaseTables.h"
#include "rust/game/tech_tree.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEMouse.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EECalamityManager.h"
#include "ee/EEUICSelectUnits.h"
#include "lle/UResourceFile.h"
#include "ee/EESEUnit.h"
#include "ee/EEUICCommandUnits.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "ee/EEUIMiniMap.h"
#include "lle/UIFullBackground.h"
#include "ee/EEUIFMGStatusBox.h"
#include "ee/EEUIFMGAttribute.h"
#include "ee/EEUIFMGStatusBar.h"
#include "ee/EEUICPortrait.h"
#include "lle/UIBitmap.h"
#include "ee/EEUIFSETerrain.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEButtonObject.h"
#include "rust/ui/tableobj.h"

// The editor's control maker (ee_game editor_shells.rs; scenario/RTS round 5): a shell (ee/EEUIShell.h) over the
// toolkit base inBase of the kind inKind and its inCount arguments, or a tri-state check box, combo box or string
// list (EE_SCREENS_SHELL_TRISTATE, _COMBO, _LIST: no table maker takes their lines); the constructor's arguments at m
// (the controls table makers' record: its text the characters), the lines it starts with at inLines
extern "C" UIControl* ee_screenscpp_shell_new(const EeUiTableMake* m, uint32_t inBase, uint32_t inKind, const int64_t* inArgs,
                                             uint32_t inCount, const UWideString* inLines, uint32_t inLineCount)
{
    const std::vector<int64_t> a(inArgs, inArgs + inCount);
    const std::vector<UWideString> theLines(inLines, inLines + inLineCount);
    const GERectangle r(m->rect.left, m->rect.top, m->rect.right, m->rect.bottom);
    UIForm* theForm = reinterpret_cast<UIForm*>(m->form);
    GEFont* theFont = reinterpret_cast<GEFont*>(m->font);
    const UWideString theText(m->chars != NULL ? m->chars : "");
    GEBitmap* const b[3] = {reinterpret_cast<GEBitmap*>(m->normal), reinterpret_cast<GEBitmap*>(m->focused), reinterpret_cast<GEBitmap*>(m->pressed)};
    switch (inBase) {
    case EEUIShell::kButton: return new EEUIShellButton(inKind, a, m->id, b[0], b[1], b[2], r, theForm, m->index, m->border);
    case EEUIShell::kRadio: return new EEUIShellRadio(inKind, a, m->id, theText, theFont, r, theForm, m->index, m->border, m->flag_a, m->flag_b, m->flag_c);
    case EEUIShell::kCheck: return new EEUIShellCheck(inKind, a, m->id, theText, theFont, r, theForm, m->index, m->border, m->flag_a);
    case EEUIShell::kCombo: return new EEUIShellCombo(inKind, a, m->id, (unsigned long)m->style, theLines, theFont, r, (unsigned long)m->list_height, theForm, m->index, (unsigned long)m->max_chars, m->border);
    case EEUIShell::kList: return new EEUIShellList(inKind, a, m->id, theLines, theFont, m->flag_a, r, theForm, m->index, m->border);
    case EEUIShell::kEdit: return new EEUIShellEdit(inKind, a, m->id, theFont, (unsigned long)m->max_chars, m->flag_a, r, theForm, m->index, m->border, m->flag_b, m->flag_c);
    case EEUIShell::kSlider: return new EEUIShellSlider(inKind, a, m->id, r, (unsigned long)m->style, theForm, m->index, m->border);
    case EEUIShell::kControl: return new EEUIShellControl(inKind, a, m->id, r, theForm, m->index, m->border);
    case EE_SCREENS_SHELL_TRISTATE: return new UITriStateCheckBox(m->id, theText, theFont, r, theForm, m->index, m->border);
    case EE_SCREENS_SHELL_COMBO: return new UIComboBox(m->id, (unsigned long)m->style, theLines, theFont, r, (unsigned long)m->list_height, theForm, m->index, (unsigned long)m->max_chars, m->border);
    default: return new UILBString(m->id, theLines, theFont, m->flag_a, r, theForm, m->index, m->border);
    }
}

// ==== EESEInstructions.cpp ========================================================================================
namespace {

const unsigned long kSeinFileIDs[3] = {0x44d, 0x44f, 0x451};

// the scenarios' *.jpg, the movies' *.mpg, the sounds' *.mp3
UString SeinPattern(int32_t inFiles)
{
    return inFiles == EE_SCREENS_SEIN_FILES_MAP     ? UString("*") + ".jpg"
           : inFiles == EE_SCREENS_SEIN_FILES_MOVIE ? UString("*") + ".mpg"
                                                    : UString("*.mp3");
}

}   // namespace

extern "C" int32_t ee_screenscpp_seinx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    switch (inOp) {
    case EE_SCREENS_SEINX_NEW_FILE_COMBO:
        *theOut = EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), SeinPattern(i[0]), kSeinFileIDs[i[0]], gSeplScreenFont,
                                        GE2DPoint(f[0], f[1]), 150, static_cast<UIForm*>(p[1]), (unsigned long)i[1]);
        return 0;
    }
    return 0;
}

// ==== EESELoadThread.cpp ==========================================================================================
namespace {

EESELoadThread* T(const uintptr_t* p) { return reinterpret_cast<EESELoadThread*>(p[0]); }
EEPlayer* P(const uintptr_t* p) { return reinterpret_cast<EEPlayer*>(p[1]); }
FSFileSpec* S(const uintptr_t* p) { return reinterpret_cast<FSFileSpec*>(p[1]); }
EEUIManager* M(const uintptr_t* p) { return static_cast<EEUIManager*>(reinterpret_cast<UIForm*>(p[0])->GetManager()); }
int64_t H(const void* inObject) { return (int64_t)(uintptr_t)inObject; }
// the statement's text (p2, a2 bytes)
UWideString Text(const uintptr_t* p, const int64_t* a) { return UWideString(std::string((const char*)p[2], (size_t)a[2]).c_str()); }
// the questions' answers (were EESEIAExport.cpp's, 0x16ff5f..0x1705a2; ee_screens question_answers_ffi.rs: the export of
// the spec, the import of the info)
EEUIFErrorCallback Answer(const int64_t* a) { return reinterpret_cast<EEUIFErrorCallback>(const_cast<void*>(ee_screens_question_answer(EE_SCREENS_QA_SEIA, a[0] != 0 ? 1 : 0))); }


}   // namespace

// the load thread's and the text actions' single statements (editor_selt.rs EE_SCREENS_SELTX_*)
extern "C" int64_t ee_screenscpp_seltx(uint32_t inOp, const uintptr_t* p, const int64_t* a)
{
    switch (inOp) {
    case EE_SCREENS_SELTX_POST_TEXT: T(p)->mChangeLoadText->Post(Text(p, a));
        return 0;
    case EE_SCREENS_SELTX_SET_CLASS_MEDIA: P(p)->SetUnitClassMedia((long)a[0], 0x7f);
        return 0;
    case EE_SCREENS_SELTX_GHOST: EEGhostUnit::Create(T(p)->mEditor->GetMouseLocation(), (long)a[0], P(p),
                            a[1] != 0 ? ee_screens_seun_angle(T(p)->mEditor->GetUnitTab()) : 0.0f, false);
        return 0;
    case EE_SCREENS_SELTX_FEOF: return feof((FILE*)*S(p)) != 0;
    case EE_SCREENS_SELTX_FGETS: return fgets(reinterpret_cast<char*>(p[2]), (int)a[3], (FILE*)*S(p)) != NULL;
    case EE_SCREENS_SELTX_WRITE_HEADER: return (int64_t)(unsigned long)fprintf((FILE*)*S(p), "{Version_%ld}\n\n", (long)a[0]);
    case EE_SCREENS_SELTX_MESSAGE: gUIManager->DisplayMessage(Text(p, a), 1, NULL, NULL, true);
        return 0;
    case EE_SCREENS_SELTX_FORM_MESSAGE: M(p)->DisplayMessage(Text(p, a), 1, NULL, NULL, true);
        return 0;
    case EE_SCREENS_SELTX_QUESTION: gUIManager->DisplayQuestion(Text(p, a), 1, reinterpret_cast<UIForm*>(p[1]), Answer(a), NULL);
        return 0;
    case EE_SCREENS_SELTX_FORM_QUESTION: M(p)->DisplayQuestion(Text(p, a), 1, reinterpret_cast<UIForm*>(p[1]), Answer(a), NULL);
        return 0;
    case EE_SCREENS_SELTX_SPEC_COPY: return H(new FSFileSpec(*S(p)));
    }
    return 0;
}

// ==== EESERBUnitTypes.cpp =========================================================================================
// The diplomacy buttons (once EESEUIBDiplomacy > UIButton, vtable 0x443298: a kind over the button shell, ee_game
// shells_editor.rs; its state 0 allies, 1 enemies, toggled by ButtonUp): their bitmaps cut from the editor's button
// texture (0x1768a6), released (0x176b18), and a button's bitmaps and help text for its state (UpdateBitmaps), then
// the form's help text when inHelp (ButtonUp): ee_game screens editor_seplx.rs
static void EESEDiplomacyShow(UIButton* inButton, unsigned long inState, bool inHelp) { ee_screens_sepl_diplomacy_show(inButton, inState, inHelp); }
static const bool sDiplomacyShowRegistered = (gEEUIShellDiplomacyShow = EESEDiplomacyShow, true);   // ee/EEUIShell.h

// ---- the player tab's host (editor_players.rs; EE_SCREENS_SEPL_OP_*): the controls it makes and drives, the
// players and the world it loads from and stores to

namespace {

// a text's colour by the record's flags: yellow, white, red (transparent), or none (editor_seunx.rs sepl_color)
void SeplColor(GEText* inText, uint32_t inFlags) { ee_screens_sepl_color(inText->GetRust(), inFlags); }

}   // namespace

static EEPlayer* SepxPlayer(int32_t* i) { return gWorld.mPlayers[i[0]]; }
static EEPlayer* SepxAI(int32_t* i) { return reinterpret_cast<EEPlayer*>(gWorld.mPlayers[i[0]]->mComputerPlayer); }

// a text into the caller's buffer (p1, i3 bytes): its whole length
static int32_t SepxWrite(const UWideString& inText, void* const* p, int32_t* i) { return EESEWrite(p[1], i[3], inText); }

// the maker's statements' made control p2 (editor_sepl.rs make)
static UIControl* H(void* const* p) { return static_cast<UIControl*>(p[2]); }

// the shared maker's single statements (editor_sepl.rs EE_SCREENS_SEPX_*: the Rust composes the host's sequences)
extern "C" int32_t ee_screenscpp_sepx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIControl* c = static_cast<UIControl*>(p[0]);
    switch (inOp) {
    case EE_SCREENS_SEPX_WORLD_SET + EE_SCREENS_SEPL_WORLD_POPULATION: ee_gamecpp_world_set_count(&gWorld, true, i[0]);
        return 0;
    case EE_SCREENS_SEPX_SET_CITIZENS: ee_cp_pl_set_citizen_percentage((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SepxAI(i)), (float)i[3] * kHeightEpsilon);
        return 0;
    case EE_SCREENS_SEPX_OPTIONS_ENGINE: return (int32_t)gWorld.mGameOptions.mPlayers[i[0] - 1].mEngine;
    case EE_SCREENS_SEPX_SET_OPTIONS_ENGINE: return (int32_t)(gWorld.mGameOptions.mPlayers[i[0] - 1].mEngine = (unsigned long)i[3]);
    case EE_SCREENS_SEPX_APPLY_ENGINE:
        if (i[0] >= 1 && i[0] <= 16 && gWorld.mPlayers[i[0]] != NULL && gWorld.mPlayers[i[0]]->mComputerPlayer != NULL) {
            ee_ai_host_engine_set(gWorld.mPlayers[i[0]]->mComputerPlayer, (uint64_t)i[3]);
        }
        return 0;
    case EE_SCREENS_SEPX_AI_SET + 0: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SepxAI(i)), i[3] != 0);
        return 0;


    case EE_SCREENS_SEPX_EVENT_SLIDER: return EESEOut(i, static_cast<UIEvent*>(UISliderChangeNew(p[1], 1.0f, 0)));
    case EE_SCREENS_SEPX_EVENT_UNIT_LIMIT: return EESEOut(i, static_cast<UIEvent*>(EESEENewUnitLimit(static_cast<UITextLabel*>(p[1]), 1.0f, 0)));
    case EE_SCREENS_SEPX_COLOR_DIFFERS: return gWorld.mPlayers[i[0]]->mColor != EEColorTable::GetColor((unsigned long)EEUIShell::Op(c, EE_SCREENS_SKOP_COLOR));
    case EE_SCREENS_SEPX_SET_PLAYER_COLOR: gWorld.mPlayers[i[0]]->SetColor(EEColorTable::GetColor((unsigned long)EEUIShell::Op(c, EE_SCREENS_SKOP_COLOR))); return 0;
    case EE_SCREENS_SEPX_POST_406:
        gUIManager->GetScenarioEditorForm()->GetLoadThread()->Post406(reinterpret_cast<void*>((uintptr_t)i[0]), reinterpret_cast<void*>((intptr_t)gWorld.GetPlayer(i[0])->GetTechTree()->mStartEpoch));
        return 0;
    case EE_SCREENS_SEPX_POST_407:
        gUIManager->GetScenarioEditorForm()->GetLoadThread()->Post407(reinterpret_cast<void*>((uintptr_t)i[0]), reinterpret_cast<void*>((intptr_t)gWorld.GetPlayer(i[0])->GetTechTree()->mStartEpoch));
        return 0;
    case EE_SCREENS_SEPX_COLOR_LIST: SeplColor(static_cast<UILBString*>(H(p))->GetGEText(), (uint32_t)i[0]);
        return 0;
    case EE_SCREENS_SEPX_CIV_NAME_ID: return gCivilizationManager.GetCivilization((unsigned long)i[0]).mNameID;
    case EE_SCREENS_SEPX_CIV_FILE: return SepxWrite(UWideString(gCivilizationManager.GetCivilization((unsigned long)i[0]).mFileName), p, i);
    case EE_SCREENS_SEPX_PLAYER_APPLY_CIV: ee_screens_civ_apply_file((const char*)SepxPlayer(i)->mCivilizationFile, SepxPlayer(i));
        return 0;
    }
    return 0;
}

// ==== EESETSEffect.cpp ============================================================================================
// TEST ONLY: the alignment each label was last given through the host (the editor gate's `align`; the toolkit's label
// keeps it without a getter)
std::map<const void*, unsigned long> gSeetAlignments;

namespace {

UWideString sSeetText;                    // the kept formatted text (EE_SCREENS_SEETX_FORMAT_*)

UWideString SeetBytes(const void* inBytes, int32_t inLength)
{
    return UWideString(std::string(static_cast<const char*>(inBytes), (size_t)(inLength > 0 ? inLength : 0)).c_str());
}

// the one op both hosts share that Rust does not answer (the calamity manager is made at its first use here)
int32_t SeetOp(uint32_t inOp)
{
    return inOp == EE_SCREENS_SEET_OP_CALAMITY_COUNT ? (int32_t)EECalamityManager::GetInstance()->GetCalamityClassCount() : 0;
}

}   // namespace

// The effect screen's and types' host (editor_subscreens.rs, editor_effects.rs): the shared ops over the effect
// screen's controls (editor_direct.rs answers the toolkit's first, editor_trigx.rs composes the sequences); the
// effect's objects, the effects' names
extern "C" int32_t ee_screenscpp_seet(uint32_t inOp, void* const* p, int32_t* i, float* f)
{ return SeetOp(inOp); }

// The condition screen's and types' host (editor_subscreens.rs, editor_conditions.rs): the shared ops over the
// condition screen's controls (as the effect screen's); the conditions' names
extern "C" int32_t ee_screenscpp_sect(uint32_t inOp, void* const* p, int32_t* i, float* f)
{ return SeetOp(inOp); }

// The trigger tab family's single statements (editor_trigx.rs EE_SCREENS_SEETX_*, 0..199: the Rust composes the
// hosts' sequences; p0 and p1 the objects, i and f the numbers, p2 the out word of an object or the buffer of a
// text (capacity i3), a text passed in p1's i0 bytes, or p0's for a statement on no object)
extern "C" int32_t ee_screenscpp_seetx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    switch (inOp) {
    case EE_SCREENS_SEETX_ALIGN_NOTE: gSeetAlignments[p[0]] = (unsigned long)i[0]; return 0;
    case EE_SCREENS_SEETX_LIST_GETEXT: *theOut = static_cast<UILBString*>(p[0])->GetGEText(); return 0;
    case EE_SCREENS_SEETX_COMBO_LIST_FONT_530: static_cast<UIComboBox*>(p[0])->GetListBox()->GetGEText()->SetFont(gU531930); return 0;
    case EE_SCREENS_SEETX_EV_SLIDER: *theOut = static_cast<UIEvent*>(UISliderChangeNew(p[0], f[0], (long)i[0])); return 0;
    case EE_SCREENS_SEETX_FORMAT_NUMBER: sprintf(sSeetText, SeetBytes(p[1], i[0]), (unsigned long)(uint32_t)i[1]); return 0;
    case EE_SCREENS_SEETX_FORMAT_FLOAT: sprintf(sSeetText, static_cast<const char*>(p[0]), (double)f[0]); return 0;
    case EE_SCREENS_SEETX_KEPT_TEXT: return EESEWrite(p[2], i[3], sSeetText);
    case EE_SCREENS_SEETX_CALAMITY: *theOut = ((EECalamityClass*)ee_gamecpp_calamity_class_of(EECalamityManager::GetInstance(), (unsigned long)i[0])); return 0;
    }
    return 0;
}

// ==== EESETSObject.cpp ============================================================================================
// the screen's single statements (editor_trigx.rs EE_SCREENS_SEOBX_*, 200..: p0 and p1 the objects, p2 the out
// word of a made or found one, i and f the numbers, a text p1's i0 bytes)
extern "C" int32_t ee_screenscpp_seobx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    void** theOut = static_cast<void**>(p[2]);
    switch (inOp) {
    case EE_SCREENS_SEOBX_NEW_SELECT:
        *theOut = new EEUICSelectUnits(static_cast<UIForm*>(p[0]), EE_SCREENS_SE_TS_OBJECT_SELECT_UNITS, (unsigned long)i[0],
                                       static_cast<EESETSAMouseClick*>(p[1]), static_cast<EESETSALasso*>(*theOut), true);
        return 0;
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

// the statements' locals (editor_seunx.rs): the wall's tiles
std::vector<EETileCoordinate> sSeunxTiles;

}   // namespace

// The unit tab's host (editor_unit.rs EE_SCREENS_SEUN_OP_*, from 300; p: three handles, i: four integers, f: four
// floats; the class table's count and placement flags are Rust's, ee_game editor_world.rs) and its single statements
// (editor_seunx.rs EE_SCREENS_SEUNX_*: p0 the made object's out slot, else as named; the Rust composes the host's
// sequences; the type buttons' texture coordinates are Rust's, ee_render bmpobj.rs)
extern "C" int32_t ee_screenscpp_seunx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEUNX_SELECT_UNITS:   // p2 the click and the lasso
        EESEOutSlot(p) = new EEUICSelectUnits(EESEForm(p), 0x3f6, i[0], SeunClick(SeunPair(p[2])[0]), SeunLasso(SeunPair(p[2])[1]));
        return 0;
    case EE_SCREENS_SEUNX_COMMAND_UNITS: EESEOutSlot(p) = new EEUICCommandUnits(EESEForm(p), 0x3f7, i[0], SeunClick(p[2]), true); return 0;
    case EE_SCREENS_SEUNX_MOUSE_TILE:
        EEPointUnitOrTileXY(gMouse->mPosition, *static_cast<EETile**>(p[0]), *static_cast<long*>(p[1]),
                            *static_cast<long*>(p[2]), true);
        return 0;
    case EE_SCREENS_SEUNX_TILES_CLEAR: sSeunxTiles.clear(); return 0;
    case EE_SCREENS_SEUNX_TILES_PUSH: sSeunxTiles.push_back(EETileCoordinate((long)i[0], (long)i[1])); return 0;
    case EE_SCREENS_SEUNX_PREVIEW_WALL: EEPreviewWall(sSeunxTiles, SeunTab(p[1])->mBuildWall.mTechnology, SeunTab(p[1])->mBuildWall.mPlayer); return 0;
    case EE_SCREENS_SEUNX_PANEL_AND:   // the clipped panel into *p0
        return SeunTab(p[1])->mPanelRectangle.And(*static_cast<const GERectangle*>(p[2]), *static_cast<GERectangle*>(p[0]));
    case EE_SCREENS_SEUNX_DRAW_PANEL:   // p0 the clipped panel
        SeunTab(p[1])->mForm->DrawBackground(static_cast<GEBitmap*>(p[2]), *static_cast<GERectangle*>(p[0]),
                                             GERectangle(0.0f, 0.0f, 255.0f, 255.0f), SeunTab(p[1])->mPanelRectangle);
        return 0;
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
    case EE_SCREENS_SEUNX_GATE_WALL_OF_UNIT: SeunTab(p[1])->mBuildGate.mWallType = ee_gamecpp_tech_obj_unit_class(static_cast<EEUnit*>(p[2])->GetTechTreeNode(), 0); return 0;
    case EE_SCREENS_SEUNX_GATE_UPDATE: EEUIBuildGateUpdate(&SeunTab(p[1])->mBuildGate, GE2DPoint(f[0], f[1])); return 0;
    case EE_SCREENS_SEUNX_WALL_UPDATE: EEUIBuildWallUpdate(&SeunTab(p[1])->mBuildWall, GE2DPoint(f[0], f[1])); return 0;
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

// ---- the form's host (editor_form.rs: the ops from 800)

// ---- the form's host whole in Rust (ee_screens editor_sefmx.rs composes every EE_SCREENS_SEFM_OP_* op and Close of
// these single statements, EE_SCREENS_SEFMX_*): p0 the statement's object, p1 the form, p2 a second object; a made
// object's handle answers in i0 (low 32 bits) and i1 (high)

extern "C" int32_t ee_screenscpp_sefmx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIControl* c = static_cast<UIControl*>(p[0]);
    EEUIFScenarioEditor* theForm = static_cast<EEUIFScenarioEditor*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEFMX_NEW_FULL_BACKGROUND: return EESEOut(i, new UIFullBackground("textures\\Scenfull", 4, 3, theForm, 1024, 768));
    case EE_SCREENS_SEFMX_NEW_MINI_MAP: return EESEOut(i, static_cast<UIControl*>(new EEUIMiniMap(GERectangle(GE2DPoint(f[0], f[1]), f[2], f[2]), theForm, (unsigned long)i[0], 8, 3)));
    case EE_SCREENS_SEFMX_CIVILIZATION_POINTS: theForm->mC1A0.SetPointsAndMax(gWorldTable.GetLongValue(kWorldCivilizationBuilderPoints));
        return 0;
    case EE_SCREENS_SEFMX_NEW_UNIT_PARTS: return EESEOut(i, new EESEUnit(theForm));
    case EE_SCREENS_SEFMX_NEW_QUICK_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEAQuickSaveLoad(gScenarioExtension)));
    case EE_SCREENS_SEFMX_DELETE_TAB_GROUP: delete static_cast<EESEUnit*>(ee_screens_segr_free(static_cast<EeScreensSeGroup*>(p[0])));
        return 0;
    case EE_SCREENS_SEFMX_DELETE_FULL_BACKGROUND: delete static_cast<UIFullBackground*>(p[0]);
        return 0;
    case EE_SCREENS_SEFMX_LOAD_BACKGROUND: static_cast<UIFullBackground*>(p[0])->LoadBackground(GETextureDescription{1, 0, gTexturePixelDepth, 0, false, false, true, true});
        return 0;
    case EE_SCREENS_SEFMX_DRAW_FULL: return (int32_t)static_cast<UIFullBackground*>(p[0])->DrawBackground(GERectangle(f[0], f[1], f[2], f[3]));
    case EE_SCREENS_SEFMX_UNLOAD_BACKGROUND: ((UIFullBackground*)theForm->GetSlot(EE_SCREENS_SEFM_FULL_BACKGROUND))->UnloadBackground();
        return 0;
    case EE_SCREENS_SEFMX_SCROLL_EDGES: static_cast<EEAScroll*>(p[0])->mEdges = GERectangle(0.0f, 0.0f, (float)ee_ge_win_size(gGameWindow->mRust, false) - 1.0f, (float)ee_ge_win_size(gGameWindow->mRust, true) - 1.0f);
        return 0;
    // the editor events' statements made in C++ (editor_tabsx.rs sex; once EESEEvents.cpp's), the civilization builder
    case EE_SCREENS_SEFMX_SEX + EE_SCREENS_SEX_ASK_EXIT:
        gUIManager->DisplayYesNoCancel(UWideString(ee_screens_sefx_text()), 1, NULL, reinterpret_cast<EEUIFErrorCallback>(const_cast<void*>(ee_screens_question_answer(EE_SCREENS_QA_SE_EXIT, 0))),
                                       reinterpret_cast<EEUIFErrorCallback>(const_cast<void*>(ee_screens_question_answer(EE_SCREENS_QA_SE_EXIT, 1))));
        return 0;
    // the elevation tab's statements made in C++ (editor_tabsx.rs seelx; once EEUIFSEElevation.cpp's)
    case EE_SCREENS_SEFMX_SEELX + EE_SCREENS_SEELX_NEW_SLIDER_CHANGE: return EESEOut(i, static_cast<UIEvent*>(UISliderChangeNew(p[2], -4.0f, 0x28)));
    case EE_SCREENS_SEFMX_OPEN_CIV_BUILDER: return (int32_t)gUserInterface->OpenCivilizationBuilder(&theForm->mC1A0, true);
    }
    return 0;
}

// ==== EEUIFSEMap.cpp ==============================================================================================
// the tab's single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEMPX_*: the Rust composes the host's ops)
extern "C" int32_t ee_screenscpp_sempx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    UIForm* theForm = static_cast<UIForm*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEMPX_NEW_FILE_COMBO: return EESEOut(i, static_cast<UIControl*>(EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), UString("*") + ".dat", EE_SCREENS_SE_MAP_ELEVATION_FILE, gSeplScreenFont, GE2DPoint(f[0], f[1]), 200, theForm, (unsigned long)i[2])));
    case EE_SCREENS_SEMPX_PROCESS_SELECTION: static_cast<UIControl*>(p[0])->GetTriggerEvent(kControlTriggerSelectionChanged)->ProcessEvent(NULL, static_cast<UIControl*>(p[0]));
        return 0;
    }
    return 0;
}

// ==== EEUIFSEUpgradePanel.cpp =====================================================================================
namespace {

GERectangle SeupxRect(const float* f) { return GERectangle(f[0], f[1], f[2], f[3]); }

}   // namespace

// the panel's single statements (ee_screens editor_tabsx.rs EE_SCREENS_SEUPX_*: p0 the box or a control, p1 the
// form or a control, p2 the layout or a control)
extern "C" int32_t ee_screenscpp_seupx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    EEUIFScenarioEditor* theForm = static_cast<EEUIFScenarioEditor*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEUPX_NEW_PORTRAIT: return EESEOut(i, static_cast<UIControl*>(new EEUICPortrait(theForm, SeupxRect(f), (unsigned long)i[0], (unsigned long)i[1], false)));
    case EE_SCREENS_SEUPX_NEW_BAR: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGStatusBar((unsigned long)i[0], (unsigned long)i[1], static_cast<UILayoutUtility*>(p[2]), 0x400, 0x300, SeupxRect(f), theForm, true, true, false)));
    case EE_SCREENS_SEUPX_NEW_ATTRIBUTE: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGAttribute(gFontTahoma10, theForm, SeupxRect(f), (unsigned long)i[1], (unsigned long)i[0], GEColor(0.0f, 0.0f, 0.0f), true, 0)));
    case EE_SCREENS_SEUPX_FILL: static_cast<EEUIFMGStatusBox*>(p[0])->Fill(static_cast<EEUnit*>(p[1]));
        return 0;
    }
    return 0;
}

// ==== EEUIFSETerrain.cpp ==========================================================================================
namespace {

// the statements' locals (editor_setnx.rs): the two lists' lines
std::vector<EESEUITTData> sSetnxLines;
std::vector<std::vector<GEColor> > sSetnxColors;

EESEUITerrainTypeLB* SetnxTypes(void* inControl) { return static_cast<EESEUITerrainTypeLB*>(static_cast<UIControl*>(inControl)); }

UIBitmap* SetnxPreview(void* inControl) { return static_cast<UIBitmap*>(static_cast<UIControl*>(inControl)); }

}   // namespace

// The terrain tab's host (editor_terrain.rs EE_SCREENS_SETN_OP_*, from 1000: p0 the control or the out slot, p1 the
// form) and its single statements (editor_setnx.rs EE_SCREENS_SETNX_*: p0 the made object's out slot, else as named;
// the Rust composes the host's sequences; the bitmaps' stretch and tint are Rust's, ee_render bmpobj.rs)
extern "C" int32_t ee_screenscpp_setnx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SETNX_LINES_NEW: sSetnxLines = std::vector<EESEUITTData>((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_LINE_NAME: gResource->GetString(static_cast<EETerrainTable* const*>(p[1])[i[0]]->mNameID, sSetnxLines[(size_t)i[0]].mName); return 0;
    case EE_SCREENS_SETNX_LINE_COLOR_SET: sSetnxLines[(size_t)i[0]].mColorSet = i[1]; return 0;
    case EE_SCREENS_SETNX_TYPE_LIST_NEW:
        EESEOutSlot(p) = new EESEUITerrainTypeLB(EE_SCREENS_SE_TERRAIN_TERRAIN_TYPE, sSetnxLines, EESERect(f), EESEForm(p), i[0], 2);
        return 0;
    case EE_SCREENS_SETNX_LINES_CLEAR: sSetnxLines.clear(); return 0;
    case EE_SCREENS_SETNX_COLORS_NEW: sSetnxColors = std::vector<std::vector<GEColor> >((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_COLORS_PUSH: sSetnxColors[(size_t)i[0]].push_back(EETerrainColorTable::Get(i[1])->mColor); return 0;
    case EE_SCREENS_SETNX_COLOR_LIST_NEW:
        EESEOutSlot(p) = new EESEUITerrainColorLB(EE_SCREENS_SE_TERRAIN_TERRAIN_COLOR_TYPE, sSetnxColors, 16, false, EESERect(f), EESEForm(p), i[0], 2);
        return 0;
    case EE_SCREENS_SETNX_COLORS_CLEAR: sSetnxColors.clear(); return 0;
    case EE_SCREENS_SETNX_UIBITMAP_NEW:
        EESEOutSlot(p) = new UIBitmap(EE_SCREENS_SE_TERRAIN_BITMAP, static_cast<GEBitmap*>(p[2]), EESERect(f), EESEForm(p), i[0]);
        return 0;
    case EE_SCREENS_SETNX_CLASS_BUTTON_TEXTURE: EESEOutSlot(p) = gUnitClassTable[i[0]]->mButton->mTexture; return 0;
    case EE_SCREENS_SETNX_PREVIEW_TEXTURE:
        SetnxPreview(p[1])->GetBitmap()->SetTexture(static_cast<GETexture*>(p[2]), SetnxTypes(p[0])->GetScreenIndex());
        return 0;
    case EE_SCREENS_SETNX_PREVIEW_BITMAP: EESEOutSlot(p) = SetnxPreview(p[1])->GetBitmap()->GetRust(); return 0;
    case EE_SCREENS_SETNX_PAINT_TERRAIN: EESEOutSlot(p) = static_cast<EESEAPaint*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_TERRAIN, i[0], i[1])); return 0;
    case EE_SCREENS_SETNX_PAINT_BULLDOZER: EESEOutSlot(p) = static_cast<EESEAPaint*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_BULLDOZER)); return 0;
    }
    return 0;
}
