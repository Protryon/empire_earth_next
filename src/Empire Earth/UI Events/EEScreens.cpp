// C:\EEX\Empire Earth\UI Events: the UI events' units in one (LLE/UI round 2). Unit flags: the exe module set.
//
// port: EEScreens.cpp (the port's host of the screens, units.EXTRA_UNITS) and the original unit left beside it,
// EEUIEWonNetArenaGameEvents.cpp (0x1e9fed..0x1eafcb), are each a section here, headed by its path and keeping its
// comment (EEUIEScenarioIntroEvents.cpp's manager is Rust's whole: ee_game screens form_managers.rs, sci_calls.rs). The screen event class and its
// factory are ee/EEScreenEvent.h's (inline: EEScreenEvent.cpp is gone). The includes are one list.
#include <windows.h>
#include <list>   // WONRouting.h's std::list (MSVC's headers reach it, libstdc++'s do not: a POSIX census found it)
#include "lle/LowLevelEngine.h"
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/SESoundManager.h"
#include "lle/Input System.h"
#include "lle/UIEntityGroup.h"
#include "lle/UIHotKey.h"
#include "lle/NEMessage.h"
#include "lle/UIListBox.h"
#include "lle/UIScrollBar.h"
#include "lle/UResourceFile.h"
#include "lle/NESynchronousServer.h"
#include "lle/UIFileListBox.h"
#include "lle/UIBFull.h"
#include "lle/UIBitmap.h"
#include "lle/UIFileComboBox.h"
#include "ee/EmpireEarth.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EECommunications.h"
#include "ee/EEGameState.h"
#include "ee/EEWorld.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEServer.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EEScreenEvent.h"
#include "ee/EEGlobalStorage.h"
#include "ee/EEMouse.h"
#include "ee/EEGameSound.h"
#include "ee/EEMusicManager.h"
#include "ee/EEAmbientSoundManager.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEMessage.h"
#include "ee/EEARust.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EECampaignProgress.h"
#include "ee/EEUIBMapBackground.h"
#include "ee/EEStringIDs.h"
#include "ee/EEUICPing.h"
#include "ee/EECPEngine.h"
#include "ee/EERandomMapGenerators.h"
#include "ee/EEStartingResources.h"
#include "ee/EEGameVariant.h"
#include "ee/EERulesWorld.h"
#include "ee/EEPhysics.h"
#include "ee/EEPlayer.h"
#include "lle/NESynchronousClient.h"
#include "ee/EEClient.h"
#include "ee/EEUIFMGMainGroup.h"
#include "ee/EEUIShell.h"
#include "ee/EEMap.h"
#include "ee/EEGraphicObject.h"
#include "ee/EECBUIListBox.h"
#include "ee/EECivilizationManager.h"
#include "lle/UIGraph.h"
#include "lle/UIStatusBar.h"
#include "ee/EECheatCodes.h"
#include "ee/EEUnit.h"
#include "ee/EEGraphics.h"
#include "ee/EEScreensShims.h"
#include "gx/GX.h"   // GXGameSize
#include "lle/UIBlinkingButton.h"
#include "lle/UIFontTable.h"
#include "ee/wonapi/WONRouting.h" // AuthContext (WONAuthContext.h)
#include "ee/EEUICWonNetGamesBox.h"
#include "ee/EEUICWonNetRoomsBox.h"
#include "ee/EEUICWonNetStatBox.h"
#include "rust/won_lobby/wonnet.h"
#include "rust/base/math.h"
#include "rust/game/app.h"
#include "rust/game/campaign.h"
#include "rust/game/cp_engine.h"
#include "rust/game/gamecpp.h"
#include "rust/game/physics.h"
#include "rust/game/screens.h"
#include "rust/sim/tech.h"
#include "rust/sim/units.h"
#include "rust/render/ge.h"

// ==== EEScreens.cpp =================================================================================================
// C:\EEX\Empire Earth\UI Events\EEScreens.cpp (NEW, no original address: units.EXTRA_UNITS). The host of the game
// screens that are Rust's whole (rust/crates/ee_game/src/screens menus.rs: the main menu, the editors' sub-menu, the single
// player and play campaign screens; settings_form.rs: the game settings; docs/RUST_PLAN.md "R6 game screens", step
// 2; lobby_form.rs: the lobby and its load screens; main_game_options.rs: the in-game options menu; main_game.rs:
// the main game form's events; chat.rs: the chat forms' events; hot_keys.rs: the hot keys; diplomacy.rs; camera.rs:
// the camera, scroll and zoom events; civ_builder.rs: the civilization builder's events; campaign_editor.rs: the
// campaign editor's events): EEScreenEvent's
// ProcessEvent, the C++ events the screens still hang on other forms, and the toolkit's and the game's calls the Rust
// dispatchers make (ee_screenscpp_*; the plain toolkit calls are ee_screens toolkit.rs's, on the toolkit's Rust
// objects). It replaces EEUIEMainScreenEvents.cpp, EEUIEMultiplayerScreenEvents.cpp,
// EEUIEEmpireEarthEditorsEvents.cpp, EEUIESinglePlayerEvents.cpp, EEUIEPlayCampaignEvents.cpp,
// EEUIEGameSettingsEvents.cpp, EEUIELobbyEvents.cpp, EEUIEMainGameOptionsEvents.cpp, EEUIEMainGameEvents.cpp,
// EEUIEChatEvents.cpp, EEUIEHotKeyEvents.cpp, EEUIEDiplomacyEvents.cpp, EEUIECameraEvents.cpp,
// EEUIEScrollZoomEvents.cpp, EEUIEWheelZoom.cpp, EEUIEFormationChange.cpp, EECBUIEvents.cpp and
// EEUIECampaignEditorEvents.cpp.
extern float gCameraMaxZoom;   // port: EECameraControl.cpp (the farther zoom-out; 1.0 in the original)

// 0x562fd8 (EEUserInterface.cpp keeps the WON password in it): stored in EEGlobals.cpp (ee/EEGlobalStorage.h),
// constructed here, where its definition was
EE_CONSTRUCT_GLOBAL(UString, gMultiplayerString, (""));

// The screens' events for ee_screens toolkit.rs (its event group): a new event of the code
extern "C" void* ee_screenscpp_event_new(uint32_t inCode) { return EECreateScreenEvent(inCode); }

// ---- the campaign editor's (campaign_editor.rs): inForm is the editor's form (24); its model is Rust's
// (campaign_model.rs: the original's EECampaignEditorBehavior gCampaignEditor, 0x562df0), over the edited campaign

// (the model's host, the original's ee_screenscpp_ce_campaign and _text, is Rust's over the shims below:
// ee_screens campaign_model_calls.rs; each one call, no logic)
#define CEC EEScratch<EECampaign>(kScratchCampaignEditorCampaign)
// the campaign made in its slot (Rust reads and writes its strings in place: ee_game screens es_direct.rs)
extern "C" void ee_screenscpp_cem_make(void* inAt) { EEScratchMake<EECampaign>(inAt); }
static_assert(sizeof(EECampaign) == 88 && offsetof(EECampaign, mAuthorEmail) == 24 && offsetof(EECampaign, mRequiredCiv) == 80, "es_direct.rs CAMPAIGN_*");
extern "C" void ee_screenscpp_cem_scenarios_clear() { EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).clear(); }
extern "C" void ee_screenscpp_cem_scenarios_add(EeScreensShimText inText)
{ EEScratch<std::vector<UWideString>>(kScratchCEMScenarios).push_back(EEShimText(inText)); }
extern "C" void ee_screenscpp_cem_set_scenarios() { CEC.SetCampaignScenarios(EEScratch<std::vector<UWideString>>(kScratchCEMScenarios)); }
extern "C" void ee_screenscpp_cem_lines_clear() { EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).clear(); }
extern "C" uint32_t ee_screenscpp_cem_list()
{ return (uint32_t)ee_campaign_list_scenario_files(&CEC, &(EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)), &(EEScratch<UWideString>(kScratchCampaignEditorKept)), false, false); }
extern "C" uint32_t ee_screenscpp_cem_scenario_count() { return (uint32_t)CEC.GetScenarios().size(); }
extern "C" void ee_screenscpp_cem_scenario(uint32_t inIndex, void* inOut)
{ EEShimOut(inOut, CEC.GetScenarios()[inIndex]); }
extern "C" uint32_t ee_screenscpp_cem_line_count() { return (uint32_t)EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines).size(); }
extern "C" void ee_screenscpp_cem_line(uint32_t inIndex, void* inOut)
{ EEShimOut(inOut, EEScratch<std::vector<UWideString>>(kScratchCampaignEditorLines)[inIndex]); }

// ---- the remaining one-statement shims of ee_game/src/screens/game_cpp.rs
static UIForm* F(uintptr_t inForm) { return reinterpret_cast<UIForm*>(inForm); }
extern "C" uintptr_t ee_screenscpp_slider_event_new(uintptr_t inForm, uint32_t inLabel)
{ return (uintptr_t)UISliderChangeNew(F(inForm)->GetControl(inLabel), 1.0f, 0); }
extern "C" uintptr_t ee_screenscpp_map_background_new(uint32_t inId, EeScreensShimText inFile, uintptr_t inDescription, uintptr_t inForm, uint32_t inPriority)
{ return (uintptr_t) static_cast<UIBackground*>(new EEUIBMapBackground(inId, EEShimString(inFile), *reinterpret_cast<const GETextureDescription*>(inDescription), GERectangle(), UILayoutUtility(), F(inForm), inPriority, 0, 0, true)); }
extern "C" void ee_screenscpp_new_local_server()
{ gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true); }
extern "C" int32_t ee_screenscpp_open_save_game_file(EeScreensShimText inName, EeScreensShimText inDirectory, uintptr_t* inSpec)
{ return (int32_t)EEOpenSaveGameFile(EEShimString(inName), EEShimString(inDirectory), *reinterpret_cast<FSFileSpec**>(inSpec)); }
extern "C" void ee_screenscpp_pdcs_civs_clear() { EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).clear(); }
extern "C" void ee_screenscpp_pdcs_civs_get() { ee_screens_civm_civilizations((uintptr_t)&(EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs)), 0, true); }
extern "C" uint32_t ee_screenscpp_pdcs_civs_count() { return (uint32_t)EEScratch<std::vector<EECivilizationEntry>>(kScratchPdcsCivs).size(); }
extern "C" void ee_screenscpp_tp_save_action(EeScreensShimText inName, EeScreensShimText inDescription)
{ EEScratch<UIForm*>(kScratchSaveObject) = reinterpret_cast<UIForm*>(static_cast<EEAction*>(new EEASaveGame(EEShimString(inName), true, EEShimString(inDescription)))); }
extern "C" void ee_screenscpp_uh_post_screen_shot(int32_t inSize, bool inPlain) { gUserInterface->PostScreenShot(inSize, inPlain, false); }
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

// ==== EEUIEWonNetArenaGameEvents.cpp ================================================================================
// C:\EEX\Empire Earth\UI Events\EEUIEWonNetArenaGameEvents.cpp (file name inferred: no __FILE__; class prefix
// EEUIEWNAG). The WON game room form's (0x20) events: 0x1e9fed..0x1eafcb. Unit flags: the exe module set.
// R6 WON round 32: the bodies are Rust (ee_won_lobby wonfront.rs); each ProcessEvent is one call, and this unit
// holds the screens' host (ee/EEWonFrontHost.inl), set at static initialisation.
static void OnGamePassword(const char* inPassword);
// gWonNet's user and server list: the Rust object's slots (R6 WON lobby and network round 35)
static WONAPI::AuthContext* WonNetUser() { return static_cast<WONAPI::AuthContext*>(ee_won_wonnet_objects(gWonNet)->user); }
static WONAPI::DirList& WonNetServers() { return *static_cast<WONAPI::DirList*>(ee_won_wonnet_objects(gWonNet)->servers); }

// the screens' event of a call (the UIEvent kind WonFront, LLE/UI round 11; the WON driver makes its own)
static UIEvent* EEWonFrontEventNew(EeWonFrontCall inCall) { return new UIEvent(EeUiEventKind::WonFront, (uintptr_t)inCall); }
#include "ee/EEWonFrontHost.inl"
static const bool sWonFrontHostSet = (ee_won_front_set_host(WonFrontHost), true);


// the password prompt's callback: joins the selected WON game with the password typed
static void OnGamePassword(const char* inPassword) { ee_won_front_call(EeWonFrontCall::AgOnGamePassword, NULL, (intptr_t)inPassword); }
