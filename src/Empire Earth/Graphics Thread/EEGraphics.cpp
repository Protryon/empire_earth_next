// Graphics Thread & User Interface Thread remaining C++ entry points, globals, layout registration, and shims.
#include <windows.h>
#include <map>
#include <new>
#include <type_traits>
#include <vector>
#include "rust/game/campaign.h"
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
#include "rust/render/dx7.h"
#include "rust/render/gfx.h"
#include "rust/sim/units.h"
#include "rust/ui/lle_table.h"
#include "rust/won_lobby/wonnet.h"
#include "rust/won_lobby/wonfront.h"
#include "rust/won_lobby/records.h"

#include "lle/LowLevelEngine.h"
#include "lle/GEPhysicalModel.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GETexture.h"
#include "lle/GETextureManager.h"
#include "lle/GEViewport.h"
#include "lle/NESynchronousServer.h"
#include "lle/UICheckBox.h"
#include "lle/UIFontTable.h"
#include "lle/UIForm.h"
#include "lle/UIListBox.h"
#include "lle/UIManager.h"
#include "lle/UITextLabel.h"
#include "lle/UResourceFile.h"
#include "platform/PlatSim.h"

#include "ee/EmpireEarth.h"
#include "ee/EEButtonObject.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EECampaignProgress.h"
#include "ee/EECBUIListBox.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEClient.h"
#include "ee/EECommunications.h"
#include "ee/EEEffectManager.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEGameSound.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEGlobalStorage.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEMap.h"
#include "ee/EEMouse.h"
#include "ee/EEPlayer.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EESEARust.h"
#include "ee/EEServer.h"
#include "ee/EEStringIDs.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIMiniMap.h"
#include "ee/EEUIShell.h"
#include "ee/EEUnit.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEUserInterface.h"
#include "ee/EEWorld.h"
#include "ee/wonapi/WONRouting.h"

#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// ==== EEGraphics / EEUnitPicker / EEOrbital =========================================================================
EEGraphics::EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager,
                       long inThreadPriority)
{
    ee_rts_graphics_construct(this, inRasterizer, inScreen, inMouse, inUIManager,
                              ee_dx7sc_flag(static_cast<const GEScreen*>(inRasterizer->GetScreen(inScreen))->mDX7, 1), inThreadPriority);
}

EEGraphics::~EEGraphics() { ee_rts_graphics_destruct(this); }

// Win32 Sleep (not PlatSleep): tools/harness/timeshim.c caps frame rate by Sleep's caller return address inside EEGraphics::Main.
unsigned long EEGraphics::Main(void* inGraphics)
{
    ee_rts_graphics_start(inGraphics);
    while (ee_rts_graphics_pass(inGraphics))
#ifdef _WIN32
        Sleep(1);
#else
        PlatSleep(1);
#endif
    return 0;
}

extern "C" unsigned long ee_rtsgcpp_main(void* inGraphics) { return EEGraphics::Main(inGraphics); }

EEUnitPicker gUnitPicker(0x600);
GEViewport gU4E8F08;
EEUnitPicker::EEUnitPicker(unsigned long inCapacity) { ee_gamecpp_pz_construct(this, inCapacity); }
EEUnitPicker::~EEUnitPicker() { ee_gamecpp_pz_destroy(this); }
EEUnit* EEUnitPicker::PickUnit(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, true); }
EEUnit* EEUnitPicker::PickUnitUnreferenced(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, false); }
EEOrbital::EEOrbital(GEModel* inModel) : mModel(NULL), mSpeed(0.0f), mAngle(0.0f) { ee_gamecpp_ov_orbital_init(this, inModel); }

int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EECore10OpD(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore10OpD(inOp, p, a, f); }
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore9OpB2(inOp, p, a, f); }

// ==== Effects layout registration and EEEffectManager forwarders ====================================================
#define FW_BASE(D, B) ((uint64_t)(reinterpret_cast<uintptr_t>(static_cast<B*>(reinterpret_cast<D*>((uintptr_t)0x10000))) - 0x10000))
#define FW_GOBJ(m) offsetof(EEGraphicObject, m)
#define FW_PHYSICAL(m) (offsetof(EEComplexUnit, mPhysicalModel) + offsetof(GEPhysicalModel, m))

void EEGfxObjectLayoutRegister()
{
    const EeGfxObjectLayout theLayout = {
        sizeof(EeGfxObjectLayout), FW_BASE(EEGraphicObject, EeDataGraphicObjectFields), FW_GOBJ(mModels), FW_GOBJ(mTextures),
        FW_GOBJ(mTagPoints), FW_GOBJ(mTags), FW_GOBJ(mModel), FW_GOBJ(mDefaultPoint), FW_GOBJ(mTopPoint),
        FW_GOBJ(mTurretParts), FW_GOBJ(mOrbitals), offsetof(EETurretPart, mModel), offsetof(EEOrbital, mModel),
        offsetof(EEOrbital, mSpeed), offsetof(EEOrbital, mAngle), FW_BASE(EEGraphicEffect, EeDataGraphicEffectFields),
        offsetof(EEGraphicEffect, mGraphicObject), FW_PHYSICAL(mScale), FW_PHYSICAL(mFrame), offsetof(EEComplexUnit, mTurretAngles),
        offsetof(EEUnitClassUpgrade, mModel), offsetof(EEGraphicEffect, mLinkedEffect1), FW_GOBJ(mFileName), FW_GOBJ(mTextureName),
        FW_GOBJ(mShadowModelName), FW_GOBJ(mShadowTextureName), FW_GOBJ(mModelNames), FW_GOBJ(mTextureNames), FW_GOBJ(mTexture),
        FW_GOBJ(mShadowModel), FW_GOBJ(mShadowTexture), FW_GOBJ(mSounds1), FW_GOBJ(mSounds2), FW_GOBJ(mBar),
        FW_BASE(EEGraphicObject, EeDataMediaUse), offsetof(EEGraphicEffect, mNumLoads), offsetof(EEUnitClassUpgrade, mName)};
    ee_gamecpp_fw_register(&theLayout);
}
static const bool kGfxLayoutRegistered = (EEGfxObjectLayoutRegister(), true);

long EEEffectManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_fw_load(this->mRust, &inFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_fw_save(this->mRust, &outFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex) { return ee_gamecpp_fw_unit_effect(this->mRust, inUnit, inEffect, reinterpret_cast<uint32_t*>(outHandle), inKeepsUnit, inTagPoint, inGoalIndex); }
long EEEffectManager::CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_between_units(this->mRust, inFrom, inTo, inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex) { return ee_gamecpp_fw_unit_to_point(this->mRust, inUnit, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle), inGoalIndex); }
long EEEffectManager::CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_placed(this->mRust, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_weather(this->mRust, reinterpret_cast<const long*>(inTiles.data()), inTiles.size(), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }

// ==== User Interface Thread shims & registrations (folded from EEUserInterface.cpp) =================================
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer);
std::map<const void*, unsigned long> gSeetAlignments;   // TEST ONLY (EETestFixture.cpp)
EE_CONSTRUCT_GLOBAL(UString, gMultiplayerString, (""));

static void EEUIFErrorShow(UIManager* inManager, unsigned long inKind, const UWideString& inMessage,
                           unsigned long inAlignment, void* inData, EEUIFErrorCallback inFirst,
                           EEUIFErrorCallback inSecond, UIForm* inCloseForm, bool inFlag)
{
    ee_screens_dialog_show(static_cast<UIForm*>(new EEUIShellForm(EE_SCREENS_SK_DIALOG, {}, 7, 1, inManager, (unsigned long)-1, true)),
                           (uint32_t)inKind, &inMessage, (uint32_t)inAlignment, inData, reinterpret_cast<const void*>(inFirst),
                           reinterpret_cast<const void*>(inSecond), inCloseForm, inFlag);
}

UIManager::UIManager(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen, const UString&)
    : mRust(ee_ui_manager_new(this, ee_ui_manager_host, inRasterizer, gSoundManager, inNumberOfSurfaces,
                              gTexturePixelDepth, gResource, inScreen))
{
    ee_ui_manager_start(this->mRust);
    ee_screens_ui_manager_new(this);
}

UIManager::~UIManager()
{
    delete this->GetScenarioEditorForm();
    ee_screens_ui_manager_fields_drop(this);
    ee_ui_manager_destroy(this->mRust);
}

static const bool sGameUIRegistered = (
    gEEGameUI.mErrorDisplay = EEUIFErrorShow,
    gEEGameUI.mShowCommands = [](EEUIFMGMainGroup* inGroup, EEUnit* inUnit) { ee_screens_mg_show_commands((uintptr_t)inGroup, (uintptr_t)inUnit); },
    gEEGameUI.mLoadIcons = ee_screens_sb_load_icons,
    gEEGameUI.mUnloadIcons = ee_screens_sb_unload_icons,
    gEEGameUI.mReloadIcons = []() { return (long)ee_screens_sb_reload_icons(); },
    gEEGameUI.mNewManager = [](GERasterizer* r, unsigned long n, unsigned long s, const UString& u) { return new EEUIManager(r, n, s, u); },
    gEEGameUI.mMiniMapLoadMedia = EEUIMiniMap::LoadMedia,
    gEEGameUI.mMiniMapUnloadMedia = EEUIMiniMap::UnloadMedia,
    gEEGameUI.mMiniMapUpdate = EEUIMiniMap::Update,
    true);

#define UMG(x) reinterpret_cast<EEUIManager*>(x)
#define UMF(x) reinterpret_cast<UIForm*>(x)
#define UMCT(x) (*reinterpret_cast<UIControlsTable*>(x))
#define CEC EEScratch<EECampaign>(kScratchCampaignEditorCampaign)
struct EeScreensShimText { const uint8_t* ptr; size_t len; };
static inline UWideString EEShimText(EeScreensShimText t) { return UWideString(std::string((const char*)t.ptr, t.len).c_str()); }
static inline UString EEShimString(EeScreensShimText t) { return UString(std::string((const char*)t.ptr, t.len).c_str()); }
static inline void EEShimOut(void* o, const UWideString& t) { ee_screens_shim_out(o, (const uint8_t*)(const char*)t, t.GetTCHARLength()); }
template <class T> static void EEScratchMake(void* at) { ::new (at) T(); }
template <class T> static T& EEScratch(EeScreensScratch slot) { return *static_cast<T*>(ee_screens_scratch(slot, sizeof(T), alignof(T), std::is_trivially_default_constructible<T>::value ? nullptr : EEScratchMake<T>)); }

struct EEUICWNGBLine : EeWonFrontGamesFields { UWideString mName; };
class EEUICWonNetGamesBox : public UIListBox<EEUICWNGBLine> {
public:
    EEUICWonNetGamesBox(unsigned long id, GEFont* f, const GE2DPoint& p, unsigned long w, unsigned long h, UIForm* fm, unsigned long idx, unsigned long b)
        : UIListBox<EEUICWNGBLine>(id, std::vector<EEUICWNGBLine>(), f->GetHeight(), false, GERectangle(p, (float)w, (float)h), fm, idx, b, EeUiListKind::WonGames)
        { ee_won_front_call(EeWonFrontCall::GamesConstruct, this, (intptr_t)f); }
    UWideString GetGameName(unsigned long i) { return i < this->mData.size() ? this->mData[i].mName : UWideString(""); }
    bool GetHasPassword(unsigned long i) { return i < this->mData.size() ? this->mData[i].mHasPassword : false; }
    bool GetIsInProgress(unsigned long i) { return i < this->mData.size() ? this->mData[i].mIsInProgress : false; }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontDrawCount() const { return this->GetDrawCount(); }
    unsigned long FrontLineHeight() const { return this->GetLineHeight(); }
    const EEUICWNGBLine& FrontCopyLine(unsigned long i) const { return this->mCopyLineArray[i]; }
    UWideString mPasswordLabel, mPrivateLabel, mInProgressLabel;
    float mPasswordWidth, mPrivateWidth, mInProgressWidth;
    GEText *mCopiedText, *mText;
};
struct EEUICWNRBLine : EeWonFrontRoomsFields { UWideString mName, mDescription; };
class EEUICWonNetRoomsBox : public UIListBox<EEUICWNRBLine> {
public:
    EEUICWonNetRoomsBox(unsigned long id, GEFont* f, const GE2DPoint& p, unsigned long w, unsigned long h, UIForm* fm, unsigned long idx, unsigned long b)
        : UIListBox<EEUICWNRBLine>(id, std::vector<EEUICWNRBLine>(), f->GetHeight(), false, GERectangle(p, (float)w, (float)h), fm, idx, b, EeUiListKind::WonRooms)
        { ee_won_front_call(EeWonFrontCall::RoomsConstruct, this, (intptr_t)f); }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontDrawCount() const { return this->GetDrawCount(); }
    unsigned long FrontLineHeight() const { return this->GetLineHeight(); }
    const EEUICWNRBLine& FrontCopyLine(unsigned long i) const { return this->mCopyLineArray[i]; }
    GEText *mCopiedText, *mText;
};
struct EEUICWNSBStat : EeWonFrontStatFields { UWideString mText; };
class EEUICWonNetStatBox : public UIListBox<EEUICWNSBStat> {
public:
    EEUICWonNetStatBox(unsigned long id, GEFont* f, const GE2DPoint& p, unsigned long w, unsigned long h, UIForm* fm, unsigned long idx, unsigned long b)
        : UIListBox<EEUICWNSBStat>(id, mStats, f->GetHeight(), false, GERectangle(p, (float)w, (float)h), fm, idx, b, EeUiListKind::WonStat)
        { ee_won_front_call(EeWonFrontCall::StatConstruct, this, (intptr_t)f); }
    void Refresh() { ee_won_front_call(EeWonFrontCall::StatRefresh, this, 0); }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontCopyCount() const { return (unsigned long)this->mCopyLineArray.size(); }
    const EEUICWNSBStat& FrontCopyLine(unsigned long i) const { return this->mCopyLineArray[i]; }
    void FrontClearCopiedSelection() { this->SetCopiedHasSelection(false); }
    GEText* mText;
    std::vector<EEUICWNSBStat> mStats;
    unsigned long mRowHeight;
};
extern "C" {
void ee_screenscpp_pl_gate_load_media(int32_t inPlayer, EEUnitClass* inClass) { gWorld.GetPlayer(inPlayer)->SetUnitClassMedia(inClass->mUnitType, 0x7f); }
void ee_screenscpp_pl_gate_unload_media(int32_t inPlayer, EEUnitClass* inClass) { gWorld.GetPlayer(inPlayer)->UnloadUnitClassMedia(inClass->mUnitType); }
void ee_screenscpp_pl_wall_load_media(int32_t inPlayer, int32_t inTechnology) { gWorld.GetPlayer(inPlayer)->SetUnitClassMedia(gWorld.GetPlayer(inPlayer)->mTechnologies->Get(inTechnology)->mData->mUnitClass, 0x7f); }
void ee_screenscpp_pl_wall_unload_media(int32_t inPlayer, int32_t inTechnology) { gWorld.GetPlayer(inPlayer)->UnloadUnitClassMedia(gWorld.GetPlayer(inPlayer)->GetTechTree()->Get(inTechnology)->mData->mUnitClass); }
void ee_screenscpp_preview_wall(const long (*inTiles)[2], size_t inCount, long inTechnology, long inPlayer) { std::vector<EETileCoordinate> v(reinterpret_cast<const EETileCoordinate*>(inTiles), reinterpret_cast<const EETileCoordinate*>(inTiles) + inCount); EEPreviewWall(v, inTechnology, inPlayer); }
void ee_screenscpp_seetx_align_note(const void* inObj, uint32_t inAlign) { gSeetAlignments[inObj] = inAlign; }
int64_t ee_screenscpp_mg_research_count(uintptr_t inUnit) { return reinterpret_cast<EEUnit*>(inUnit)->mUnitClass->GetNumResearchTechnologies(); }
int64_t ee_screenscpp_mg_research_tech(uintptr_t inUnit, int64_t inIndex) { return reinterpret_cast<EEUnit*>(inUnit)->mUnitClass->mResearchTechnologies[inIndex]; }
void ee_screenscpp_um_new_server() { gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true); }
void ee_screenscpp_um_new_editor(uintptr_t inManager) { UMG(inManager)->mScenarioEditorForm = new EEUIFScenarioEditor(UMG(inManager)); }
void ee_screenscpp_um_delete_editor(uintptr_t inManager) { delete UMG(inManager)->GetScenarioEditorForm(); }
uintptr_t ee_screenscpp_um_base_create_form(uintptr_t inManager, uintptr_t inData) { return (uintptr_t)new UIForm(UMG(inManager), *reinterpret_cast<const UIDbDataForms*>(inData), true); }
uintptr_t ee_screenscpp_um_new_main_game(uintptr_t inManager, uintptr_t inData) { return (uintptr_t)static_cast<UIForm*>(new EEUIFMainGame(UMG(inManager), *reinterpret_cast<const UIDbDataForms*>(inData))); }
uintptr_t ee_screenscpp_ct_new_cb_list_box(uintptr_t inTable, uintptr_t inForm, uintptr_t inStrings) { return (uintptr_t)static_cast<UIControl*>(new EECBUIListBox(UMCT(inTable), UMCT(inTable).GetID(), *reinterpret_cast<std::vector<UWideString>*>(inStrings), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness(), UMCT(inTable).GetStartChecked())); }
uintptr_t ee_screenscpp_ct_new_rooms_box(uintptr_t inTable, uintptr_t inForm) { return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetRoomsBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }
uintptr_t ee_screenscpp_ct_new_games_box(uintptr_t inTable, uintptr_t inForm) { return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetGamesBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }
uintptr_t ee_screenscpp_ct_new_stat_box(uintptr_t inTable, uintptr_t inForm) { return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetStatBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }
void ee_screenscpp_uim_delete_form(uintptr_t inForm) { delete (UIForm*)inForm; }
void ee_screenscpp_new_client() { gCommunications = new EEClient; }
int64_t ee_screenscpp_shell(void*, uint32_t inOp, int64_t a, int64_t b, float*) { return inOp == EE_SCREENS_SH_PAINT_NEW ? (int64_t)static_cast<EESEAPaint*>(new EESEAPaintRust((uint32_t)a, (char)b)) : 0; }
void ee_screenscpp_cem_make(void* inAt) { EEScratchMake<EECampaign>(inAt); }
void ee_screenscpp_cem_scenarios_clear() { EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).clear(); }
void ee_screenscpp_cem_scenarios_add(EeScreensShimText inText) { EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).push_back(EEShimText(inText)); }
void ee_screenscpp_cem_set_scenarios() { CEC.SetCampaignScenarios(EEScratch<std::vector<UWideString>>(kScratchCEMScenarios)); }
void ee_screenscpp_cem_lines_clear() { EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).clear(); }
uint32_t ee_screenscpp_cem_list() { return (uint32_t)ee_campaign_list_scenario_files(&CEC, &(EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)), &(EEScratch<UWideString>(kScratchCampaignEditorKept)), false, false); }
uint32_t ee_screenscpp_cem_scenario_count() { return (uint32_t)CEC.GetScenarios().size(); }
void ee_screenscpp_cem_scenario(uint32_t inIndex, void* inOut) { EEShimOut(inOut, CEC.GetScenarios()[inIndex]); }
uint32_t ee_screenscpp_cem_line_count() { return (uint32_t)EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).size(); }
void ee_screenscpp_cem_line(uint32_t inIndex, void* inOut) { EEShimOut(inOut, EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)[inIndex]); }
int32_t ee_screenscpp_open_save_game_file(EeScreensShimText inName, EeScreensShimText inDirectory, uintptr_t* inSpec) { return (int32_t)EEOpenSaveGameFile(EEShimString(inName), EEShimString(inDirectory), *reinterpret_cast<FSFileSpec**>(inSpec)); }
void ee_screenscpp_pdcs_civs_clear() { EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).clear(); }
void ee_screenscpp_pdcs_civs_get() { ee_screens_civm_civilizations((uintptr_t)&(EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)), 0, true); }
uint32_t ee_screenscpp_pdcs_civs_count() { return (uint32_t)EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).size(); }
uint32_t ee_screenscpp_tt_pdcs_civ_name_id(uint32_t inIndex) { return (uint32_t)EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)[inIndex].mNameID; }
void ee_screenscpp_tt_pdcs_civ_file(uint32_t inIndex, void* inOut) { EEShimOut(inOut, UWideString(EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)[inIndex].GetFileName())); }
void ee_screenscpp_tt_spec_scan_server(uintptr_t inSpec) { fscanf(*reinterpret_cast<FSFileSpec*>(inSpec), "%s%s", EEScratch<char[32]>(kScratchServerHost), EEScratch<char[20]>(kScratchServerPort)); }
void ee_screenscpp_tt_list_clear() { EEScratch<std::vector<UWideString>>(kScratchTextList).clear(); }
void ee_screenscpp_tt_adapters_enumerate() { EEScratch<NEProtocol*>(kScratchAdaptersProtocol)->EnumerateNetworkAdapters(EEScratch<std::vector<UWideString>>(kScratchTextList)); }
uint32_t ee_screenscpp_tt_list_count() { return (uint32_t)EEScratch<std::vector<UWideString>>(kScratchTextList).size(); }
void ee_screenscpp_tt_list_item(uint32_t inIndex, void* inOut) { EEShimOut(inOut, EEScratch<std::vector<UWideString>>(kScratchTextList)[inIndex]); }
void ee_screenscpp_tt_cs_scenarios() { EEScratch<std::vector<UWideString>>(kScratchTextList) = EECampaignOf(EECampaignForm()).GetScenarios(); }
void ee_screenscpp_tt_cs_progress_completed() { ee_campaign_progress_completed(EEScratch<EECampaignProgress*>(kScratchTextProgress)->mRust, &(EEScratch<std::vector<UWideString>>(kScratchTextList))); }
}
#undef UMG
#undef UMF
#undef UMCT
#undef CEC

// ==== WON Front Host (EEWonFrontHost.inl kept intact) ===============================================================
static void OnGamePassword(const char* inPassword);
static WONAPI::AuthContext* WonNetUser() { return static_cast<WONAPI::AuthContext*>(ee_won_wonnet_objects(gWonNet)->user); }
static WONAPI::DirList& WonNetServers() { return *static_cast<WONAPI::DirList*>(ee_won_wonnet_objects(gWonNet)->servers); }
static UIEvent* EEWonFrontEventNew(EeWonFrontCall inCall) { return new UIEvent(EeUiEventKind::WonFront, (uintptr_t)inCall); }
#include "ee/EEWonFrontHost.inl"
static const bool sWonFrontHostSet = (ee_won_front_set_host(WonFrontHost), true);
static void OnGamePassword(const char* inPassword) { ee_won_front_call(EeWonFrontCall::AgOnGamePassword, NULL, (intptr_t)inPassword); }

#define EE_REC(C, R) (intptr_t)static_cast<R*>(reinterpret_cast<C*>(0x1000)) - 0x1000
#define EE_MEM(C, M) ((intptr_t)&(reinterpret_cast<C*>(0x1000)->M) - 0x1000)
extern "C" intptr_t ee_screenscpp_rec_offset(uint32_t inKind)
{
    static const intptr_t kOffsets[] = {
        0, 0, 0, 0, 0, 0, 0, 0,
        EE_REC(EEUIManager, EeScreensUiManagerFields), EE_REC(EEUIFMainGame, EeScreensMainFormFields),
        EE_REC(EEUIFMainGame, EeScreensMainFormObjects), EE_REC(EEARust, EeScreensGaFields),
        0, EE_REC(EEUserInterface, EeScreensUserInterfaceFields),
        EE_REC(EEButtonObject, EeDataButtonFields), 0,
        EE_REC(EESelectedGroup, EeUnitsGroup), EE_REC(EEGhostUnit, EeUnitsGhostFields),
        0, 0, 0, EE_MEM(EEUnitClass, mName), EE_MEM(EEUnitClassUpgrade, mName), EE_MEM(EEUIFMainGame, mStrings)};
    return kOffsets[inKind];
}
#undef EE_REC
#undef EE_MEM

// ==== Layout checks =================================================================================================
static_assert(sizeof(EEMouse) == sizeof(EeRtsMouseFields) && sizeof(EEGroup) == sizeof(EeUnitsGroup), "mouse & group");
static_assert(offsetof(EEGhostUnit, mTransformation) == sizeof(EeUnitsGhostFields), "ghost transform");
static_assert(offsetof(GETextureDescription, mIs3DRenderable) == 4 * sizeof(long) && offsetof(GETextureDescription, mUseTexturePack) == 4 * sizeof(long) + 4, "TextureDescription");
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint) &&
              sizeof(GERectangle) == sizeof(EeGeRectangle) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
              sizeof(GEViewport) == sizeof(EeGeViewport) && sizeof(GEColor) == sizeof(EeGfxColor) &&
              sizeof(GE3DPlane) == sizeof(EeGe3DPlane) && sizeof(GEVector) == sizeof(EeGeVector) &&
              sizeof(GEVideoMode) == sizeof(EeRtsVideoMode) && sizeof(GESurfaceDescription) == sizeof(EeGeSurfaceDescription) &&
              sizeof(EETileCoordinate) == 2 * sizeof(long) && sizeof(GESurfaceDescription) == 9 * sizeof(unsigned long), "GE mirrors");
static_assert(sizeof(EEUnitPickerEntry) == sizeof(EeGfxPickEntry) && offsetof(EEUnitPickerEntry, mUnitID) == offsetof(EeGfxPickEntry, unit_id), "EEUnitPickerEntry");
static_assert(offsetof(EEUnitPicker, mViewport) == 0 &&
              offsetof(EEUnitPicker, mLock) == (sizeof(GEViewport) + sizeof(void*) - 1) / sizeof(void*) * sizeof(void*) &&
              offsetof(EEUnitPicker, mCount) == offsetof(EEUnitPicker, mLock) + 2 * sizeof(void*) + sizeof(long) &&
              offsetof(EEUnitPicker, mOrthographic) == offsetof(EEUnitPicker, mCount) + 2 * sizeof(long), "PickerFields");
static_assert(sizeof(std::vector<EETurretPart*>) == 3 * sizeof(void*) && sizeof(EEEffectHandle) == sizeof(uint32_t) && sizeof(U2DPoint<long>) == 2 * sizeof(long), "fx_world.rs");
static_assert(offsetof(EEGraphicEffect, mLinkedEffect3) == offsetof(EEGraphicEffect, mLinkedEffect1) + 2 * sizeof(void*) &&
              offsetof(EETile, mDoppelgangers) + sizeof(std::vector<EEDoppelganger*>) == sizeof(EETile), "fx & tile");
static_assert(offsetof(EEUIFMGFormCall, mText) == sizeof(EeScreensFormCallObjects) &&
              offsetof(EEUIFErrorCallbackData, mData) == sizeof(void*) && sizeof(EEUIFErrorCallbackData) == 2 * sizeof(void*), "screens records");
static_assert(offsetof(EEAction, mClass) == offsetof(EEAction, mIsUndoable) + 1 && offsetof(EEAction, mIsUndoable) == sizeof(UReferenceCounter) &&
              sizeof(EEAction) == sizeof(UReferenceCounter) + sizeof(void*) && offsetof(EEARust, mKind) == sizeof(EEAction) &&
              offsetof(EEARust, mPoint) == sizeof(EEAction) + sizeof(EeScreensGaFields) &&
              offsetof(EEARust, mEdges) == offsetof(EEARust, mPoint) + sizeof(GE2DPoint) &&
              offsetof(EEARust, mText) == offsetof(EEARust, mPoll) + sizeof(TMPoll), "EEARust");
static_assert(sizeof(EEUIFSEBrushGroup) == sizeof(EeScreensSeBrushGroup) && offsetof(EEUIFSEBrushGroup, mButtons) == offsetof(EeScreensSeBrushGroup, buttons) &&
              offsetof(EEUIFSEBrushGroup, mTitle) == offsetof(EeScreensSeBrushGroup, title) && offsetof(EEUIFSEBrushGroup, mBrushSize) == offsetof(EeScreensSeBrushGroup, brush_size) &&
              offsetof(EEUIFSEBrushGroup, mIsCentered) == offsetof(EeScreensSeBrushGroup, centered) &&
              offsetof(EEUIFScenarioEditor, mC1A0) == sizeof(void*) &&
              sizeof(EECampaign) == 88 && offsetof(EECampaign, mAuthorEmail) == 24 && offsetof(EECampaign, mRequiredCiv) == 80, "editor & campaign");
