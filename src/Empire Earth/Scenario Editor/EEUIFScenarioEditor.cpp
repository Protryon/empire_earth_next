// The Scenario Editor's remaining C++ control/action constructors, sorted terrain list vectors, and calamity singleton ops.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include "rust/ui/tableobj.h"

#include "lle/LowLevelEngine.h"
#include "lle/UITriStateCheckBox.h"
#include "lle/UResourceFile.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEUIShell.h"
#include "ee/EESEARust.h"
#include "ee/EECalamityManager.h"
#include "ee/EEUICSelectUnits.h"
#include "ee/EESEUnit.h"
#include "ee/EEUICCommandUnits.h"
#include "ee/EEUIMiniMap.h"
#include "ee/EEUIFMGAttribute.h"
#include "ee/EEUIFMGStatusBar.h"
#include "ee/EEUICPortrait.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EEUIFSETerrain.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEDatabaseTables.h"

// ==== Control shell maker =========================================================================================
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

// ==== Diplomacy button callback (registered for EEUserInterface.cpp's EE_SCREENS_SH_SE_DIPLOMACY) =================
static void EESEDiplomacyShow(UIButton* inButton, unsigned long inState, bool inHelp) { ee_screens_sepl_diplomacy_show(inButton, inState, inHelp); }
static const bool sDiplomacyShowRegistered = (gEEUIShellDiplomacyShow = EESEDiplomacyShow, true);

// ==== EESEInstructions ============================================================================================
namespace {
const unsigned long kSeinFileIDs[3] = {0x44d, 0x44f, 0x451};
UString SeinPattern(int32_t inFiles)
{
    return inFiles == EE_SCREENS_SEIN_FILES_MAP ? UString("*") + ".jpg" : inFiles == EE_SCREENS_SEIN_FILES_MOVIE ? UString("*") + ".mpg" : UString("*.mp3");
}
}   // namespace

extern "C" int32_t ee_screenscpp_seinx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    if (inOp == EE_SCREENS_SEINX_NEW_FILE_COMBO)
        *static_cast<void**>(p[2]) = EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), SeinPattern(i[0]), kSeinFileIDs[i[0]], gSeplScreenFont, GE2DPoint(f[0], f[1]), 150, static_cast<UIForm*>(p[1]), (unsigned long)i[1]);
    return 0;
}

// ==== EESETSEffect / EESETSObject =================================================================================
std::map<const void*, unsigned long> gSeetAlignments;   // TEST ONLY (EETestFixture.cpp)

namespace {
int32_t SeetOp(uint32_t inOp) { return inOp == EE_SCREENS_SEET_OP_CALAMITY_COUNT ? (int32_t)EECalamityManager::GetInstance()->GetCalamityClassCount() : 0; }
}   // namespace

extern "C" int32_t ee_screenscpp_seet(uint32_t inOp, void* const*, int32_t*, float*) { return SeetOp(inOp); }
extern "C" int32_t ee_screenscpp_sect(uint32_t inOp, void* const*, int32_t*, float*) { return SeetOp(inOp); }

extern "C" int32_t ee_screenscpp_seetx(uint32_t inOp, void* const* p, int32_t* i, float*)
{
    switch (inOp) {
    case EE_SCREENS_SEETX_ALIGN_NOTE: gSeetAlignments[p[0]] = (unsigned long)i[0]; return 0;
    case EE_SCREENS_SEETX_CALAMITY: *static_cast<void**>(p[2]) = ((EECalamityClass*)ee_gamecpp_calamity_class_of(EECalamityManager::GetInstance(), (unsigned long)i[0])); return 0;
    }
    return 0;
}

extern "C" int32_t ee_screenscpp_seobx(uint32_t inOp, void* const* p, int32_t* i, float*)
{
    void** theOut = static_cast<void**>(p[2]);
    if (inOp == EE_SCREENS_SEOBX_NEW_SELECT)
        *theOut = new EEUICSelectUnits(static_cast<UIForm*>(p[0]), EE_SCREENS_SE_TS_OBJECT_SELECT_UNITS, (unsigned long)i[0], static_cast<EESETSAMouseClick*>(p[1]), static_cast<EESETSALasso*>(*theOut), true);
    return 0;
}

// ==== EESEUnit ====================================================================================================
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer);

namespace {
EESEAMouseClick* SeunClick(void* inAction) { return static_cast<EESEAMouseClick*>(static_cast<EEAction*>(inAction)); }
EESEALasso* SeunLasso(void* inAction) { return static_cast<EESEALasso*>(static_cast<EEAction*>(inAction)); }
std::vector<EETileCoordinate> sSeunxTiles;
}   // namespace

extern "C" int32_t ee_screenscpp_seunx(uint32_t inOp, void* const* p, int32_t* i, float*)
{
    switch (inOp) {
    case EE_SCREENS_SEUNX_SELECT_UNITS: EESEOutSlot(p) = new EEUICSelectUnits(EESEForm(p), 0x3f6, i[0], SeunClick(static_cast<void* const*>(p[2])[0]), SeunLasso(static_cast<void* const*>(p[2])[1])); return 0;
    case EE_SCREENS_SEUNX_COMMAND_UNITS: EESEOutSlot(p) = new EEUICCommandUnits(EESEForm(p), 0x3f7, i[0], SeunClick(p[2]), true); return 0;
    case EE_SCREENS_SEUNX_TILES_CLEAR: sSeunxTiles.clear(); return 0;
    case EE_SCREENS_SEUNX_TILES_PUSH: sSeunxTiles.push_back(EETileCoordinate((long)i[0], (long)i[1])); return 0;
    case EE_SCREENS_SEUNX_PREVIEW_WALL: EEPreviewWall(sSeunxTiles, static_cast<EESEUnit*>(p[1])->mBuildWall.mTechnology, static_cast<EESEUnit*>(p[1])->mBuildWall.mPlayer); return 0;
    }
    return 0;
}

// ==== EEUIFScenarioEditor / EEUIFSEMap / EEUIFSEUpgradePanel ======================================================
extern "C" int32_t ee_screenscpp_sefmx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SEFMX_NEW_MINI_MAP: return EESEOut(i, static_cast<UIControl*>(new EEUIMiniMap(GERectangle(GE2DPoint(f[0], f[1]), f[2], f[2]), static_cast<EEUIFScenarioEditor*>(p[1]), (unsigned long)i[0], 8, 3)));
    case EE_SCREENS_SEFMX_NEW_QUICK_ACTION: return EESEOut(i, static_cast<EEAction*>(new EESEAQuickSaveLoad(gScenarioExtension)));
    }
    return 0;
}

extern "C" int32_t ee_screenscpp_sempx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    if (inOp == EE_SCREENS_SEMPX_NEW_FILE_COMBO)
        return EESEOut(i, static_cast<UIControl*>(EEUIShellNewFileCombo(static_cast<FSPath*>(p[0]), UString("*") + ".dat", EE_SCREENS_SE_MAP_ELEVATION_FILE, gSeplScreenFont, GE2DPoint(f[0], f[1]), 200, static_cast<UIForm*>(p[1]), (unsigned long)i[2])));
    return 0;
}

extern "C" int32_t ee_screenscpp_seupx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    EEUIFScenarioEditor* theForm = static_cast<EEUIFScenarioEditor*>(p[1]);
    switch (inOp) {
    case EE_SCREENS_SEUPX_NEW_PORTRAIT: return EESEOut(i, static_cast<UIControl*>(new EEUICPortrait(theForm, EESERect(f), (unsigned long)i[0], (unsigned long)i[1], false)));
    case EE_SCREENS_SEUPX_NEW_BAR: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGStatusBar((unsigned long)i[0], (unsigned long)i[1], static_cast<UILayoutUtility*>(p[2]), 0x400, 0x300, EESERect(f), theForm, true, true, false)));
    case EE_SCREENS_SEUPX_NEW_ATTRIBUTE: return EESEOut(i, static_cast<UIControl*>(new EEUIFMGAttribute(gFontTahoma10, theForm, EESERect(f), (unsigned long)i[1], (unsigned long)i[0], GEColor(0.0f, 0.0f, 0.0f), true, 0)));
    }
    return 0;
}

// ==== EEUIFSETerrain ==============================================================================================
namespace {
std::vector<EESEUITTData> sSetnxLines;
std::vector<std::vector<GEColor> > sSetnxColors;
}   // namespace

extern "C" int32_t ee_screenscpp_setnx(uint32_t inOp, void* const* p, int32_t* i, float* f)
{
    switch (inOp) {
    case EE_SCREENS_SETNX_LINES_NEW: sSetnxLines = std::vector<EESEUITTData>((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_LINE_NAME: gResource->GetString(static_cast<EETerrainTable* const*>(p[1])[i[0]]->mNameID, sSetnxLines[(size_t)i[0]].mName); return 0;
    case EE_SCREENS_SETNX_LINE_COLOR_SET: sSetnxLines[(size_t)i[0]].mColorSet = i[1]; return 0;
    case EE_SCREENS_SETNX_TYPE_LIST_NEW: EESEOutSlot(p) = new EESEUITerrainTypeLB(EE_SCREENS_SE_TERRAIN_TERRAIN_TYPE, sSetnxLines, EESERect(f), EESEForm(p), i[0], 2); return 0;
    case EE_SCREENS_SETNX_LINES_CLEAR: sSetnxLines.clear(); return 0;
    case EE_SCREENS_SETNX_COLORS_NEW: sSetnxColors = std::vector<std::vector<GEColor> >((size_t)i[0]); return 0;
    case EE_SCREENS_SETNX_COLORS_PUSH: sSetnxColors[(size_t)i[0]].push_back(EETerrainColorTable::Get(i[1])->mColor); return 0;
    case EE_SCREENS_SETNX_COLOR_LIST_NEW: EESEOutSlot(p) = new EESEUITerrainColorLB(EE_SCREENS_SE_TERRAIN_TERRAIN_COLOR_TYPE, sSetnxColors, 16, false, EESERect(f), EESEForm(p), i[0], 2); return 0;
    case EE_SCREENS_SETNX_COLORS_CLEAR: sSetnxColors.clear(); return 0;
    }
    return 0;
}

// ==== Layout checks ===============================================================================================
static_assert(sizeof(EEUIFSEBrushGroup) == sizeof(EeScreensSeBrushGroup) &&
                  offsetof(EEUIFSEBrushGroup, mButtons) == offsetof(EeScreensSeBrushGroup, buttons) &&
                  offsetof(EEUIFSEBrushGroup, mTitle) == offsetof(EeScreensSeBrushGroup, title) &&
                  offsetof(EEUIFSEBrushGroup, mBrushSize) == offsetof(EeScreensSeBrushGroup, brush_size) &&
                  offsetof(EEUIFSEBrushGroup, mIsCentered) == offsetof(EeScreensSeBrushGroup, centered),
              "editor_seplx.rs brush group");
static_assert(offsetof(EEUIFScenarioEditor, mC1A0) == sizeof(void*), "editor_more_direct.rs editor mC1A0");
static_assert(offsetof(EEARust, mText) == offsetof(EEARust, mPoll) + sizeof(TMPoll), "editor_more_direct.rs ActionWithText");
