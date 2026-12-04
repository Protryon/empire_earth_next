// C:\EEX\Empire Earth\User Interface Thread: the UI thread's units in one (LLE/UI round 2).
// Unit flags: the exe module set.
//
// port: the original's User Interface Thread units were one compiled file each (link/exe/units.txt's ranges
// 0x254911..0x27aa0b; EEFOFindNewTargetNearOldTarget.cpp, 0x23dd54..0x2544e9, stays its own unit), and the port added
// two hosts without an address (EEUIRustControl.cpp, EEUIShell.cpp). Each is a section here, headed by its path and
// keeping its comment (its address range, what is whole in Rust); a reference elsewhere to one of them
// (EEUIFMainGame.cpp's shims, EEUIShell.cpp's shells, ...) names its section. The includes are one list.
#include <windows.h>
#include <list>   // WONRouting.h's std::list
#include <map>
#include <vector>
#include "lle/LowLevelEngine.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "ee/EmpireEarth.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEUIManager.h"
#include "ee/EEScreensShims.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEUIFMainGame.h"
#include "lle/UIButton.h"
#include "ee/EEGameSound.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEUserInterface.h"
#include "lle/GEViewport.h"
#include "ee/EEButtonObject.h"
#include "ee/EEStringIDs.h"
#include "ee/EEUIShell.h"
#include "lle/NESynchronousCommunications.h"
#include "ee/EEMessage.h"
#include "ee/EECommunications.h"
#include "ee/EEGhostUnit.h"
#include "lle/NESynchronousServer.h"
#include "ee/EEServer.h"
#include "lle/UIControlsTable.h"
#include "ee/EECBUIListBox.h"
#include "lle/UIBackgroundTable.h"
#include "ee/EEUIMiniMap.h"
#include "ee/EEUICWonNetRoomsBox.h"
#include "ee/EEUICWonNetGamesBox.h"
#include "ee/EEUICWonNetStatBox.h"
#include "ee/EEClient.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EESEARust.h"
#include "ee/EEGlobalStorage.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EECampaignProgress.h"
#include "ee/EECivilizationManager.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEScreenEvent.h"
#include "lle/UIEntityGroup.h"
#include "lle/UIFontTable.h"
#include "lle/UICheckBox.h"
#include "lle/UIRadioButton.h"
#include "lle/UIEditBox.h"
#include "lle/UIComboBox.h"
#include "lle/UITextLabel.h"
#include "lle/UResourceFile.h"
#include "ee/wonapi/WONRouting.h"
#include "rust/won_lobby/wonnet.h"
#include "rust/game/campaign.h"
#include "rust/ui/lle_table.h"
#include "rust/game/screens.h"

// ==== EEUIBGenericBackground.cpp ====================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIBGenericBackground.cpp (file name inferred: no __FILE__; RTTI class
// EEUIBGenericBackground). The tinted, framed form background: 0x254911..0x255c2a (the four GERectangle `$E` chains
// of the frame's texture cells, ctor, ??_G, dtor, the frame pieces, DrawBackground, Open, then 0x2556e6;
// EEUIBColor ends at 0x254911, EEUIBSavedGroup starts at 0x255c2a). Unit flags: the exe module set.

// ---- the one-statement shims of ee_screens backgrounds_calls.rs (UI lane round 8: the frame's fill and pieces,
// Open, the map's LoadBackground): each one call, no logic
static_assert(sizeof(GEColor) == 3 * sizeof(float), "the generic background's mColor: hud_fields.rs [f32; 3]");

// ==== EEUIBuildGate.cpp =============================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIBuildGate.cpp (file name inferred: no __FILE__; RTTI class
// EEUIBuildGate). The gate placement mode: 0x25619b..0x25643d (the members in alphabetical order; ctor and ??_G are
// inline in the header, emitted by the scenario editor form's unit; EEUIBuildWall follows at 0x25643d). Unit flags:
// the exe module set.
// cdecl helpers (the units range 0x21048f..0x216d57; types inferred) (provisional names)

// the gate placement's world calls (placement_ffi.rs: Initialize, Terminate, ClearGhostUnits)
extern "C" void ee_screenscpp_pl_gate_load_media(int32_t inPlayer, EEUnitClass* inClass)
{ gWorld.GetPlayer(inPlayer)->SetUnitClassMedia(inClass->mUnitType, 0x7f); }
extern "C" void ee_screenscpp_pl_gate_unload_media(int32_t inPlayer, EEUnitClass* inClass)
{ gWorld.GetPlayer(inPlayer)->UnloadUnitClassMedia(inClass->mUnitType); }

// ==== EEUIBuildWall.cpp =============================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIBuildWall.cpp (file name inferred: no __FILE__; RTTI class
// EEUIBuildWall). The wall placement mode: 0x25643d..0x256845 (the members in alphabetical order; Cancel is ICF-folded
// into EEUIBuildGate's 0x2561b6; ctor and ??_G are inline in the header, emitted by the scenario editor form's unit;
// EEUIBUpgrade follows at 0x256845). Unit flags: the exe module set.
// the placements' world calls (placement_ffi.rs: Initialize, Terminate, the gate's ClearGhostUnits)
extern "C" void ee_screenscpp_pl_wall_load_media(int32_t inPlayer, int32_t inTechnology)
{ gWorld.GetPlayer(inPlayer)->SetUnitClassMedia(gWorld.GetPlayer(inPlayer)->mTechnologies->Get(inTechnology)->mData->mUnitClass, 0x7f); }
extern "C" void ee_screenscpp_pl_wall_unload_media(int32_t inPlayer, int32_t inTechnology)
{ gWorld.GetPlayer(inPlayer)->UnloadUnitClassMedia(gWorld.GetPlayer(inPlayer)->GetTechTree()->Get(inTechnology)->mData->mUnitClass); }

// ==== EEUIFError.cpp ================================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIFError.cpp (__FILE__ 0x4cd490). The game's message box:
// 0x260c27..0x2624a6 (EEUIFEBOK, EEUIFEBCancel, EEUIFError; EEUIFileComboBox's ctor at 0x2624a6). The form and its
// buttons are kinds over the shells (ee_game shells_dialog.rs); this unit keeps the box's host. Unit flags: the exe
// module set.
// the layout's registers (the UI thread's; the box's Display inputs are dialog_inputs_ffi.rs')

// A new box (7 controls, 1 group, no id; its constructor ee_screens dialog.rs construct) shown as inKind
// (EEUIFErrorDisplay, ee/EEUIManager.h, through the game's UI table)
static void EEUIFErrorShow(UIManager* inManager, unsigned long inKind, const UWideString& inMessage,
                           unsigned long inAlignment, void* inData, EEUIFErrorCallback inFirst,
                           EEUIFErrorCallback inSecond, UIForm* inCloseForm, bool inFlag)
{
    ee_screens_dialog_show(static_cast<UIForm*>(new EEUIShellForm(EE_SCREENS_SK_DIALOG, {}, 7, 1, inManager, (unsigned long)-1, true)),
                           (uint32_t)inKind, &inMessage, (uint32_t)inAlignment, inData, reinterpret_cast<const void*>(inFirst),
                           reinterpret_cast<const void*>(inSecond), inCloseForm, inFlag);
}
static const bool sErrorDisplayRegistered = (gEEGameUI.mErrorDisplay = EEUIFErrorShow, true);

// ==== EEUIFMainGame.cpp =============================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIFMainGame.cpp (__FILE__ 0x262e73). The in-game form: 0x26272b..0x26783d
// (the default player names' init chain first). Unit flags: the exe's module set.
// the command buttons' part of the host (EEUIFMGStatusButton.cpp)
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer);

// (EEUIFMGFormCall, one call of the form's work in Rust: ee/EEUIFMainGame.h; its strings follow the Rust record as
// hud_direct.rs FormCallHead has them)
static_assert(offsetof(EEUIFMGFormCall, mText) == sizeof(EeScreensFormCallObjects), "hud_direct.rs FormCallHead");

extern "C" void ee_screenscpp_preview_wall(const long (*inTiles)[2], size_t inCount, long inTechnology, long inPlayer)
{
    std::vector<EETileCoordinate> v(reinterpret_cast<const EETileCoordinate*>(inTiles), reinterpret_cast<const EETileCoordinate*>(inTiles) + inCount);
    EEPreviewWall(v, inTechnology, inPlayer);
}
std::map<const void*, unsigned long> gSeetAlignments;   // TEST ONLY (EETestFixture.cpp)
extern "C" void ee_screenscpp_seetx_align_note(const void* inObj, uint32_t inAlign) { gSeetAlignments[inObj] = inAlign; }

// ==== EEUIFMGMainGroup.cpp ==========================================================================================
extern "C" int64_t ee_screenscpp_mg_research_count(uintptr_t inUnit)
{ return reinterpret_cast<EEUnit*>(inUnit)->mUnitClass->GetNumResearchTechnologies(); }
extern "C" int64_t ee_screenscpp_mg_research_tech(uintptr_t inUnit, int64_t inIndex)
{ return reinterpret_cast<EEUnit*>(inUnit)->mUnitClass->mResearchTechnologies[inIndex]; }

// the command buttons as the rest of the game shows them (the saved group's selection: ee/EEGameUI.h)
static const bool sShowCommandsRegistered =
    (gEEGameUI.mShowCommands = [](EEUIFMGMainGroup* inGroup, EEUnit* inUnit) { ee_screens_mg_show_commands((uintptr_t)inGroup, (uintptr_t)inUnit); }, true);

// ==== EEUIFMGStatusBox.cpp ==========================================================================================
// the icons' load, unload and reload as the game's media calls them (Empire Earth.cpp: ee/EEGameUI.h)
static const bool sIconsRegistered = (gEEGameUI.mLoadIcons = ee_screens_sb_load_icons,
                                      gEEGameUI.mUnloadIcons = ee_screens_sb_unload_icons,
                                      gEEGameUI.mReloadIcons = []() { return (long)ee_screens_sb_reload_icons(); }, true);

// ==== EEUIManager.cpp ===============================================================================================
// C:\EEX\Empire Earth\User Interface Thread\EEUIManager.cpp (file name inferred: no __FILE__; RTTI class
// EEUIManager, vtable 0x44ae90). The game's UI manager: 0x271319..0x2753b1 (EEUIMiniMap.cpp's chains follow). The
// ctor (registers the event factories below and the form-event factory), ??_G, dtor, then the factories in address
// order, each followed by the ??_G bodies of the events it creates first, then the overrides, the message boxes,
// StartScenarioEditor and the callback vectors' COMDATs. The factories have provisional names (by the forms they
// serve); their case ids and classes come from emulating the original dispatch. Unit flags: the exe module set.
// Creates the game's UI manager: registers the control and form event factories (the game settings one
// twice), loads the UI database and finds the main game form
UIManager::UIManager(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen,
                     const UString& inUnused)
    : mRust(ee_ui_manager_new(this, ee_ui_manager_host, inRasterizer, gSoundManager, inNumberOfSurfaces,
                              gTexturePixelDepth, gResource, inScreen))
{
    // (ee_ui_manager_start: Init's ops read the manager through the forwarders, so it runs after mRust is set; the
    // original's one factory per form, registered campaign editor, chat log, civilization builder, game settings,
    // save/load, main game, main screen, post-game summary, scenario intro, scenario load, single player load, game
    // settings again, WON server select, debug sound: one Rust table in that order but WON's, whose ids are its own;
    // the port's controls, the forms, the music and the save form's event: ee_screens ui_manager.rs)
    ee_ui_manager_start(this->mRust);
    ee_screens_ui_manager_new(this, EEUIManagerCall(this).Ptr());
}

// Destroys the UI manager: its scenario editor form, its game members, then the Rust manager
UIManager::~UIManager()
{
    delete this->GetScenarioEditorForm();
    ee_screens_ui_manager_fields_drop(this);
    ee_ui_manager_destroy(this->mRust);
}

// The game's members (once EEUIManager's overrides: CreateUserDefinedBackground 0x274564, CreateUserDefinedControl
// 0x274647, CreateForm 0x274c94, UpdateKeyboard 0x2750a9, UpdateMouse 0x2751ab; ee_screens ui_manager_calls.rs and
// ui_manager.rs; the original's keyboard and mouse first stopped a playing movie)
UIBackground* UIManager::CreateUserDefinedBackground(const UIBackgroundTable& inTable)
{ return reinterpret_cast<UIBackground*>(ee_screens_um_create_background((uintptr_t)this, (uintptr_t)&inTable)); }
UIControl* UIManager::CreateUserDefinedControl(UIControlsTable& inTable)
{ return reinterpret_cast<UIControl*>(ee_screens_um_create_control((uintptr_t)this, (uintptr_t)&inTable)); }
UIForm* UIManager::CreateForm(const UIDbDataForms& inData)
{ return reinterpret_cast<UIForm*>(ee_screens_um_create_form((uintptr_t)this, (uintptr_t)&inData)); }
long UIManager::UpdateKeyboard() { return (long)ee_screens_ui_manager_update_keyboard(EEUIManagerCall(this).Ptr()); }
long UIManager::UpdateMouse(const GE2DPoint& inMouseLocation)
{ return (long)ee_screens_ui_manager_update_mouse(EEUIManagerCall(this, &inMouseLocation).Ptr()); }

// Creates a game form's event for a control id; NULL for an id no factory knows. The original's factories per form
// (EECreateGameSettingsEvent, EECreateSaveLoadEvent, EECreateDebugSoundEvent, EECreateCampaignEditorEvent,
// EECreateChatLogEvent, EECreateCivilizationBuilderEvent, EECreateMainGameEvent, EECreateMainScreenEvent with the
// single player and play campaign factories 0x674200 and 0x673836 folded in, EECreatePostGameSummaryEvent,
// EECreateScenarioIntroEvent, EECreateScenarioLoadEvent, EECreateSinglePlayerLoadEvent) are one Rust table in their
// registration order (ee_screens factories.rs). The save/load screens' kind comes from the screen and the editor;
// their Cancel opens the form the load was made for; the main game form's unit reload is C++.
UIEvent* EECreateGameEvent(UIForm* inForm, unsigned long inID)
{
    return reinterpret_cast<UIEvent*>(ee_screens_um_game_event((uintptr_t)inForm, (uint32_t)inID));   // (ui_manager_calls.rs)
}

// Creates the event a form fires when it opens, closes or activates; NULL for other ids (ee_screens factories.rs;
// WON's server select open is C++)
UIEvent* EECreateFormEvent(UIManager* inManager, unsigned long inID) { return reinterpret_cast<UIEvent*>(ee_screens_um_form_event((uint32_t)inID)); }

// Creates the WON server select form's cancel event; NULL for other ids
UIEvent* EECreateWonNetServerSelectEvent(UIForm* inForm, unsigned long inID) { return reinterpret_cast<UIEvent*>(ee_screens_um_wns_event((uint32_t)inID)); }

// ---- the remaining C++ factory shims of ee_screens ui_manager_calls.rs
#define UMG(x) reinterpret_cast<EEUIManager*>(x)
#define UMF(x) reinterpret_cast<UIForm*>(x)
#define UMCT(x) (*reinterpret_cast<UIControlsTable*>(x))
#define UMBT(x) (*reinterpret_cast<const UIBackgroundTable*>(x))
extern "C" void ee_screenscpp_um_register_game_event(uintptr_t inManager)
{ UMG(inManager)->RegisterControlEventCallback(EECreateGameEvent); }
extern "C" void ee_screenscpp_um_register_wns_event(uintptr_t inManager)
{ UMG(inManager)->RegisterControlEventCallback(EECreateWonNetServerSelectEvent); }
extern "C" void ee_screenscpp_um_register_form_event(uintptr_t inManager)
{ UMG(inManager)->RegisterFormEventCallback(EECreateFormEvent); }
extern "C" void ee_screenscpp_um_new_server()
{ gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true); }
extern "C" void ee_screenscpp_um_new_editor(uintptr_t inManager)
{ UMG(inManager)->mScenarioEditorForm = new EEUIFScenarioEditor(UMG(inManager)); }
extern "C" void ee_screenscpp_um_delete_editor(uintptr_t inManager) { delete UMG(inManager)->GetScenarioEditorForm(); }
extern "C" uintptr_t ee_screenscpp_um_base_create_form(uintptr_t inManager, uintptr_t inData)
{ return (uintptr_t)new UIForm(UMG(inManager), *reinterpret_cast<const UIDbDataForms*>(inData), true); }
extern "C" uintptr_t ee_screenscpp_um_new_main_game(uintptr_t inManager, uintptr_t inData)
{ return (uintptr_t)static_cast<UIForm*>(new EEUIFMainGame(UMG(inManager), *reinterpret_cast<const UIDbDataForms*>(inData))); }
extern "C" uintptr_t ee_screenscpp_ct_new_cb_list_box(uintptr_t inTable, uintptr_t inForm, uintptr_t inStrings)
{ return (uintptr_t)static_cast<UIControl*>(new EECBUIListBox(UMCT(inTable), UMCT(inTable).GetID(), *reinterpret_cast<std::vector<UWideString>*>(inStrings), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness(), UMCT(inTable).GetStartChecked())); }
extern "C" uintptr_t ee_screenscpp_ct_new_rooms_box(uintptr_t inTable, uintptr_t inForm)
{ return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetRoomsBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }
extern "C" uintptr_t ee_screenscpp_ct_new_games_box(uintptr_t inTable, uintptr_t inForm)
{ return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetGamesBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }
extern "C" uintptr_t ee_screenscpp_ct_new_stat_box(uintptr_t inTable, uintptr_t inForm)
{ return (uintptr_t)static_cast<UIControl*>(new EEUICWonNetStatBox(UMCT(inTable).GetID(), UMCT(inTable).GetFont(), EEScratch<GERectangle>(kScratchUMRect).GetTopLeft(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetWidth(), (unsigned long)EEScratch<GERectangle>(kScratchUMRect).GetHeight(), UMF(inForm), UMCT(inTable).GetFormIndex(), UMCT(inTable).GetBorderThickness())); }

// the manager's construction as the game's start makes it (Empire Earth.cpp: ee/EEGameUI.h)
static const bool sManagerRegistered =
    (gEEGameUI.mNewManager = [](GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen,
                                const UString& inUnused) { return new EEUIManager(inRasterizer, inNumberOfSurfaces,
                                                                                  inScreen, inUnused); },
     true);
#undef UMG
#undef UMF
#undef UMCT
#undef UMBT

// ==== EEUIMiniMap.cpp ===============================================================================================
// the media and the update as the game calls them (Empire Earth.cpp, the world, the mini map: ee/EEGameUI.h)
static const bool sMiniMapRegistered = (gEEGameUI.mMiniMapLoadMedia = EEUIMiniMap::LoadMedia,
                                        gEEGameUI.mMiniMapUnloadMedia = EEUIMiniMap::UnloadMedia,
                                        gEEGameUI.mMiniMapUpdate = EEUIMiniMap::Update, true);

// ==== EEUserInterface.cpp ===========================================================================================
// The action queues' host (actions_ffi.rs picks): an action's reference and release (the run and the undoable flag:
// the Rust's, by the action's class: its head, then the class's members)
static_assert(offsetof(EEAction, mClass) == offsetof(EEAction, mIsUndoable) + 1 && offsetof(EEAction, mIsUndoable) == sizeof(UReferenceCounter)
                  && sizeof(EEAction) == sizeof(UReferenceCounter) + sizeof(void*) && offsetof(EEARust, mKind) == sizeof(EEAction),
              "screens actions_ffi.rs ActionHead, RustAction");
static_assert(offsetof(EEARust, mPoint) == sizeof(EEAction) + sizeof(EeScreensGaFields)
                  && offsetof(EEARust, mEdges) == offsetof(EEARust, mPoint) + sizeof(GE2DPoint),
              "screens ui15a_direct.rs GaTail");
static_assert(offsetof(EEGhostUnit, mTransformation) == sizeof(EeUnitsGhostFields),
              "screens ui15a_direct.rs ghost_transform");

// The remaining C++ delete/factory shims of ee_game/src/screens/game_cpp.rs
extern "C" void ee_screenscpp_uim_delete_form(uintptr_t inForm) { delete (UIForm*)inForm; }
extern "C" void ee_screenscpp_new_client() { gCommunications = new EEClient; }

// ==== EEUIShell.cpp =================================================================================================
// Remaining C++ shell op (paint action new); all control shells are Rust-allocated (ee_game screens ui_make.rs).
extern "C" int64_t ee_screenscpp_shell(void*, uint32_t inOp, int64_t a, int64_t b, float*)
{
    if (inOp == EE_SCREENS_SH_PAINT_NEW) return (int64_t)static_cast<EESEAPaint*>(new EESEAPaintRust((uint32_t)a, (char)b));
    return 0;
}

// ==== the game classes' Rust records ================================================================================
// The offset of each class's Rust record (its second base), for uit_direct.rs's reads and writes of the members
#define EE_REC(C, R) (intptr_t)static_cast<R*>(reinterpret_cast<C*>(0x1000)) - 0x1000
#define EE_MEM(C, M) ((intptr_t)&(reinterpret_cast<C*>(0x1000)->M) - 0x1000)
static_assert(offsetof(EEUIFErrorCallbackData, mData) == sizeof(void*) && sizeof(EEUIFErrorCallbackData) == 2 * sizeof(void*),
              "screens uit_globals.rs ErrorCallbackData");
static_assert(sizeof(EEGroup) == sizeof(EeUnitsGroup), "screens uit_world.rs group_count: an EEGroup is its record");
static_assert(sizeof(EEUIFSEBrushGroup) == sizeof(EeScreensSeBrushGroup) &&
                  offsetof(EEUIFSEBrushGroup, mButtons) == offsetof(EeScreensSeBrushGroup, buttons) &&
                  offsetof(EEUIFSEBrushGroup, mTitle) == offsetof(EeScreensSeBrushGroup, title) &&
                  offsetof(EEUIFSEBrushGroup, mBrushSize) == offsetof(EeScreensSeBrushGroup, brush_size) &&
                  offsetof(EEUIFSEBrushGroup, mIsCentered) == offsetof(EeScreensSeBrushGroup, centered),
              "editor_seplx.rs brush group");
static_assert(offsetof(EEUIFScenarioEditor, mC1A0) == sizeof(void*), "editor_more_direct.rs editor mC1A0");
static_assert(offsetof(EEARust, mText) == offsetof(EEARust, mPoll) + sizeof(TMPoll), "editor_more_direct.rs ActionWithText");

// ==== EEScreens (folded from UI Events/EEScreens.cpp) ===============================================================
EE_CONSTRUCT_GLOBAL(UString, gMultiplayerString, (""));
#define CEC EEScratch<EECampaign>(kScratchCampaignEditorCampaign)
extern "C" void ee_screenscpp_cem_make(void* inAt) { EEScratchMake<EECampaign>(inAt); }
static_assert(sizeof(EECampaign) == 88 && offsetof(EECampaign, mAuthorEmail) == 24 && offsetof(EECampaign, mRequiredCiv) == 80, "es_direct.rs CAMPAIGN_*");
extern "C" void ee_screenscpp_cem_scenarios_clear() { EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).clear(); }
extern "C" void ee_screenscpp_cem_scenarios_add(EeScreensShimText inText) { EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).push_back(EEShimText(inText)); }
extern "C" void ee_screenscpp_cem_set_scenarios() { CEC.SetCampaignScenarios(EEScratch<std::vector<UWideString>>(kScratchCEMScenarios)); }
extern "C" void ee_screenscpp_cem_lines_clear() { EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).clear(); }
extern "C" uint32_t ee_screenscpp_cem_list()
{ return (uint32_t)ee_campaign_list_scenario_files(&CEC, &(EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)), &(EEScratch<UWideString>(kScratchCampaignEditorKept)), false, false); }
extern "C" uint32_t ee_screenscpp_cem_scenario_count() { return (uint32_t)CEC.GetScenarios().size(); }
extern "C" void ee_screenscpp_cem_scenario(uint32_t inIndex, void* inOut) { EEShimOut(inOut, CEC.GetScenarios()[inIndex]); }
extern "C" uint32_t ee_screenscpp_cem_line_count() { return (uint32_t)EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).size(); }
extern "C" void ee_screenscpp_cem_line(uint32_t inIndex, void* inOut) { EEShimOut(inOut, EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)[inIndex]); }
extern "C" int32_t ee_screenscpp_open_save_game_file(EeScreensShimText inName, EeScreensShimText inDirectory, uintptr_t* inSpec)
{ return (int32_t)EEOpenSaveGameFile(EEShimString(inName), EEShimString(inDirectory), *reinterpret_cast<FSFileSpec**>(inSpec)); }
extern "C" void ee_screenscpp_pdcs_civs_clear() { EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).clear(); }
extern "C" void ee_screenscpp_pdcs_civs_get() { ee_screens_civm_civilizations((uintptr_t)&(EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)), 0, true); }
extern "C" uint32_t ee_screenscpp_pdcs_civs_count() { return (uint32_t)EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).size(); }
extern "C" uint32_t ee_screenscpp_tt_pdcs_civ_name_id(uint32_t inIndex) { return (uint32_t)EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)[inIndex].mNameID; }
extern "C" void ee_screenscpp_tt_pdcs_civ_file(uint32_t inIndex, void* inOut)
{ EEShimOut(inOut, UWideString(EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)[inIndex].GetFileName())); }
extern "C" void ee_screenscpp_tt_spec_scan_server(uintptr_t inSpec)
{ fscanf(*reinterpret_cast<FSFileSpec*>(inSpec), "%s%s", EEScratch<char[32]>(kScratchServerHost), EEScratch<char[20]>(kScratchServerPort)); }
extern "C" void ee_screenscpp_tt_list_clear() { EEScratch<std::vector<UWideString>>(kScratchTextList).clear(); }
extern "C" void ee_screenscpp_tt_adapters_enumerate() { EEScratch<NEProtocol*>(kScratchAdaptersProtocol)->EnumerateNetworkAdapters(EEScratch<std::vector<UWideString>>(kScratchTextList)); }
extern "C" uint32_t ee_screenscpp_tt_list_count() { return (uint32_t)EEScratch<std::vector<UWideString>>(kScratchTextList).size(); }
extern "C" void ee_screenscpp_tt_list_item(uint32_t inIndex, void* inOut) { EEShimOut(inOut, EEScratch<std::vector<UWideString>>(kScratchTextList)[inIndex]); }
extern "C" void ee_screenscpp_tt_cs_scenarios() { EEScratch<std::vector<UWideString>>(kScratchTextList) = EECampaignOf(EECampaignForm()).GetScenarios(); }
extern "C" void ee_screenscpp_tt_cs_progress_completed() { ee_campaign_progress_completed(EEScratch<EECampaignProgress*>(kScratchTextProgress)->mRust, &(EEScratch<std::vector<UWideString>>(kScratchTextList))); }
#undef CEC

// ==== WON Front Host (EEWonFrontHost.inl kept intact) ===============================================================
static void OnGamePassword(const char* inPassword);
static WONAPI::AuthContext* WonNetUser() { return static_cast<WONAPI::AuthContext*>(ee_won_wonnet_objects(gWonNet)->user); }
static WONAPI::DirList& WonNetServers() { return *static_cast<WONAPI::DirList*>(ee_won_wonnet_objects(gWonNet)->servers); }
static UIEvent* EEWonFrontEventNew(EeWonFrontCall inCall) { return new UIEvent(EeUiEventKind::WonFront, (uintptr_t)inCall); }
#include "ee/EEWonFrontHost.inl"
static const bool sWonFrontHostSet = (ee_won_front_set_host(WonFrontHost), true);
static void OnGamePassword(const char* inPassword) { ee_won_front_call(EeWonFrontCall::AgOnGamePassword, NULL, (intptr_t)inPassword); }
extern "C" intptr_t ee_screenscpp_rec_offset(uint32_t inKind)
{
    static const intptr_t kOffsets[] = {
        0 /* EEUIBGenericBackground: Rust-made */, 0 /* EEUICPortrait: Rust-made */,
        0 /* EEUIMiniMap: Rust-made */, 0 /* EEUIBUpgrade: Rust-made */,
        0 /* EEUIFMGAttribute: Rust-made */, 0 /* EEUIFMGStatusBar: Rust-made */,
        0 /* EEUIFMGStatusButton: Rust-made */, 0 /* EEUIFMGStatusButton objects: Rust-made */,
        EE_REC(EEUIManager, EeScreensUiManagerFields), EE_REC(EEUIFMainGame, EeScreensMainFormFields),
        EE_REC(EEUIFMainGame, EeScreensMainFormObjects), EE_REC(EEARust, EeScreensGaFields),
        0 /* EEUICCommandUnits: Rust-made */, EE_REC(EEUserInterface, EeScreensUserInterfaceFields),
        EE_REC(EEButtonObject, EeDataButtonFields), 0 /* EESMDialogMessage: its record is its first member */,
        EE_REC(EESelectedGroup, EeUnitsGroup), EE_REC(EEGhostUnit, EeUnitsGhostFields),
        0 /* the scenario intro's manager: Rust-made (form_managers.rs) */,
        0 /* EEUIShellControl: Rust-made */,
        0 /* EEUICSelectUnits: Rust-made */, EE_MEM(EEUnitClass, mName), EE_MEM(EEUnitClassUpgrade, mName),
        EE_MEM(EEUIFMainGame, mStrings)};
    return kOffsets[inKind];
}
#undef EE_REC
#undef EE_MEM
