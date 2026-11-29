// TEST ONLY: the host of the in-process UI fixture (rust/crates/ee_game/src/fixture: the thread, the ui-state file,
// the commands, the pointer hold, the box selection, the casts and the orders; tools/harness/fixture_game.py and
// posix_game.py drive it). It does nothing unless EE_TEST_UI names a directory. Here: EEFixtureHost (the UI's
// controls, the input devices, the game's messages and actions, the picker and the units' methods the fixture asks
// for, one EeFixtureOp each), the hooks' trampolines, the WON lobby's walk (its own message loop), the debug output,
// the fault handler and the legacy harness's communications mirror.
// Also the two EE-SIM hosts (TEST ONLY: the C++ calls of sim_driver sim_ops.rs and sed_host.rs that have no Rust path;
// were EESim.cpp and EESimEditor.cpp).
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <string>
#include <list>
#include <map>
#include <deque>
#include <mutex>
#include <atomic>
#include <vector>
#include <typeinfo>

#include "lle/LowLevelEngine.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/U2DSparseArray.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/Input System.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/UIListBox.h"
#include "lle/UILBString.h"
#include "lle/UIEditBox.h"
#include "lle/UICheckBox.h"
#include "lle/UIRadioButton.h"
#include "lle/UIComboBox.h"
#include "ee/EmpireEarth.h"
#include "ee/EEMouse.h"
#include "ee/EEARust.h"
#include "ee/EEMessage.h"
#include "ee/EECommunications.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEPlayer.h"
#include "ee/EEPhysics.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_gui/gamewin.h" // ee_won_win_queue_input
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/EEUnit.h"
#include "lle/USingleton.h"
#include "ee/EECalamity.h"
#include "ee/EECalamityClass.h"
#include "ee/EECalamityManager.h"
#include "ee/EEUGRust.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEAIArea.h"
#include "ee/EETown.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEUIFMGStatusButton.h"
#include "ee/EEUICSelectUnits.h"
#include "ee/EEScreenEvent.h"
#include <algorithm>
#include "rust/game/fixture.h"
#include "rust/won_lobby/lobbyprv.h"
#include "ee/EECombatGoals.h"
#include "rust/render/ge.h"
#include "rust/sim/tech.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEUnitHost.h"
#include "ee/EEMiniMap.h"
#include "ee/EECPTrace.h"
#include "ee/EEUIShell.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEAreaEffect.h"
#include "rust/game/sim_driver.h"
#include "rust/sim/units.h"
#include "rust/game/screens.h"
#include "rust/game/app.h"
#include "lle/UIEntityGroup.h"
#include "lle/UITriStateCheckBox.h"
#include "lle/GETerrainMesh.h"
#include "lle/GEText.h"
#include "lle/UIBitmap.h"
#include "lle/FSChunk.h"
#include "ee/EESMArea.h"
#include "ee/EESMCondition.h"
#include "ee/EESMEffect.h"
#include "ee/EESMObject.h"
#include "ee/EESMTrigger.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EESaveLoad.h"
#include "ee/EESEARust.h"
#include "ee/EESEUnit.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEUIFSETerrain.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EESELoadThread.h"
#include "ee/EECivilizationManager.h"
#include "ee/EECBUIListBox.h"
#include "ee/EECivilizationBuilder.h"
#include "rust/sim/app.h"
#include "rust/sim/scenario.h"

bool EEIsLobbyOpen();                        // EELobbyInterface.cpp: the external (WON) lobby is open

// (the WON lobby (TEST ONLY): its walk, commands and snapshot are the Rust fixture's (lobby.rs), run on the lobby's
// own message loop by a UserEvent: ee_fixture_lobby_work)
namespace {

// (the executed messages' hook and the debug output to stderr: ee_game fixture compound.rs)

// (TEST ONLY: a fault under the fixture prints its code, place and return addresses on stderr, which the harness
// keeps as game.log: sim_driver fault.rs, EE-SIM's own report)

const unsigned long kTriggerEvent = 0x3f0;

template <class T> T* As(uint64_t inHandle)
{
    return reinterpret_cast<T*>((uintptr_t)inHandle);
}

int64_t Handle(const void* inObject)
{
    return (int64_t)(uintptr_t)inObject;
}

#define FORM As<UIForm>(c->h)
#define CONTROL As<UIControl>(c->h)
#define LIST As<UILBString>(c->h)
#define GOAL static_cast<EEUGRust*>(As<EEUnitGoal>(c->h))
#define BUTTON As<EEUIFMGStatusButton>(c->h)
#define SELECT As<EEUICSelectUnits>(c->h)
#define CAMERA gWorld.mCameraControl
#define CALAMITIES EECalamityManager::GetInstance()

static_assert(kGoalGather == 6 && kGoalLocation == 1 && kGoalAttackUnit == 2 && kGoalAttackGround == 3 && kGoalPatrol == 9
              && kGoalBuildRepair == 4 && kGoalExplore == 10, "ee_game fixture compound.rs FIXTURE_GOAL_KINDS");

// One fixture call (rust/crates/ee_game/src/fixture/host.rs documents each operation's arguments and answers; the
// compound ones are compound.rs's over the Fx operations): one statement each
int64_t EEFixtureHost(EeFixtureCall* c)
{
    const int64_t* i = c->i;
    EEComplexUnit* u = As<EEComplexUnit>(c->h);
    switch (c->op) {
    case EeFixtureOp::ScreenEvent:   // as a dialog's answer posts it (the editor exercise's "exit without saving")
        ee_screens_event((uint32_t)i[0], As<UIForm>(c->h), NULL);
        return 0;
    case EeFixtureOp::Chat: gUserInterface->AddChatLogEntry(UWideString("TEST chat line: the chat display (EEUICChatLine)"), 0);
        return 1;
    case EeFixtureOp::UiUpdate: gUIManager->ForceUIUpdate();
        return 0;
    case EeFixtureOp::SelectControl:
        return Handle(kMainGameSelectUnits < FORM->GetControlCount() ? dynamic_cast<EEUICSelectUnits*>(FORM->GetControl(kMainGameSelectUnits)) : NULL);
    case EeFixtureOp::PlayerUnit: return Handle(As<EEPlayer>(c->h)->GetUnit((unsigned long)i[0]));
    case EeFixtureOp::CanDelete: return u->CanDelete() ? 1 : 0;
    case EeFixtureOp::Distance: c->f[0] = u->DistanceSquared3D(GE3DPoint(c->f[0], c->f[1], c->f[2]));
        return 0;
    case EeFixtureOp::CanGather: return u->CanGather(As<EEUnit>(c->h2), i[0], i[1], i[2] != 0, i[3] != 0) ? 1 : 0;
    case EeFixtureOp::CanGetTo: return gContinentManager.CanGetTo(u, i[0], i[1]) ? 1 : 0;
    case EeFixtureOp::SeenBy: return EECombatIsSeenBy(As<EEUnit>(c->h), As<EEPlayer>(c->h2), true) ? 1 : 0;
    case EeFixtureOp::PatrolAction: return u->mUnitClass->FindAction(kActionGetNextPatrolPoint) != NULL ? 1 : 0;
    case EeFixtureOp::LastQueued: return u->mGoalQueues.empty() || u->mGoalQueues[0].mGoals.empty() ? 0 : Handle(u->mGoalQueues[0].mGoals.back());
    case EeFixtureOp::CalamityCount: return CALAMITIES != NULL ? (int64_t)CALAMITIES->GetCalamityClassCount() : 0;
    // ---- the compound operations' finer ones (compound.rs)
    case EeFixtureOp::FxMessageType: return As<NEMessage>(c->h)->GetType();
    case EeFixtureOp::FxMessageLocal: return gWorld.GetCurrentPlayer() != NULL && gWorld.GetPlayerBySlot(As<NEMessage>(c->h)->GetOriginatingSlot()) == gWorld.GetCurrentPlayer();
    case EeFixtureOp::FxCurrentForm: return Handle(gUIManager->GetCurrentForm());
    case EeFixtureOp::FxFormMouseOver: return Handle(FORM->GetMouseOverControl());
    case EeFixtureOp::FxControlIndex: return (long)CONTROL->GetIndex();
    case EeFixtureOp::FxUiScreen: return gUIManager->GetScreen();
    case EeFixtureOp::FxScreenCount: return gUIManager->GetRasterizer()->GetScreenCount();
    case EeFixtureOp::FxWindowAt: return Handle(gUIManager->GetRasterizer()->GetWindow((unsigned long)i[0]));
    case EeFixtureOp::FxWindowWidth: return ee_ge_win_size(As<GEWindow>(c->h)->mRust, false);   // the game's (logical) pixels: the pointer's
    case EeFixtureOp::FxWindowHeight: return ee_ge_win_size(As<GEWindow>(c->h)->mRust, true);
    case EeFixtureOp::FxAsCheck: return Handle(dynamic_cast<UICheckBox*>(CONTROL));
    case EeFixtureOp::FxAsRadio: return Handle(dynamic_cast<UIRadioButton*>(CONTROL));
    case EeFixtureOp::FxAsStatusButton: return Handle(dynamic_cast<EEUIFMGStatusButton*>(CONTROL));
    case EeFixtureOp::FxListLine: ee_fixture_sink_text(c->sink, (const char*)LIST->GetData((unsigned long)i[0]));
        return 0;
    case EeFixtureOp::FxAsEdit: return Handle(dynamic_cast<UIEditBox*>(CONTROL));
    case EeFixtureOp::FxScreenEventOf: return dynamic_cast<EEScreenEvent*>(CONTROL->GetTriggerEvent(kTriggerEvent)) != NULL ? (int64_t)dynamic_cast<EEScreenEvent*>(CONTROL->GetTriggerEvent(kTriggerEvent))->mEvent : -1;
    case EeFixtureOp::FxMousePresent: return gMouse != NULL;
    case EeFixtureOp::FxMouseLock: gMouse->mInputLock->Enter();
        return 0;
    case EeFixtureOp::FxMouseUnlock: gMouse->mInputLock->Leave();
        return 0;
    case EeFixtureOp::FxMouseX: c->f[0] = gMouse->mPosition.GetX();
        return 0;
    case EeFixtureOp::FxMouseY: c->f[0] = gMouse->mPosition.GetY();
        return 0;
    case EeFixtureOp::FxModifierState: return gISKeyboard->GetModifierState() & (kModifierShift | kModifierControl);
    case EeFixtureOp::FxShiftModifier: return kModifierShift;
    case EeFixtureOp::FxSelectCaptured: return SELECT->GetForm()->GetIsMouseCaptured();
    case EeFixtureOp::FxSelectDragging: return SELECT->GetIsDragging();
    case EeFixtureOp::FxSelectDragX: c->f[0] = SELECT->GetDragEnd().GetX();
        return 0;
    case EeFixtureOp::FxSelectDragY: c->f[0] = SELECT->GetDragEnd().GetY();
        return 0;
    case EeFixtureOp::FxViewSide: c->f[0] = i[0] == 0 ? gViewport.GetViewRectangle().GetLeft() : i[0] == 1 ? gViewport.GetViewRectangle().GetTop() : i[0] == 2 ? gViewport.GetViewRectangle().GetRight() : gViewport.GetViewRectangle().GetBottom();
        return 0;
    case EeFixtureOp::FxMsgSelect: return Handle(static_cast<NEMessage*>(new EEMRecord(kMessageSelectTheseUnits, {std::vector<long>(c->ids, c->ids + c->n)})));
    case EeFixtureOp::FxMsgKill: return Handle(static_cast<NEMessage*>(new EEMRecord(kMessageKillUnit, {(unsigned char)0})));   // the first selected unit
    case EeFixtureOp::FxMsgPath: return Handle(static_cast<NEMessage*>(new EEMRecord(kMessagePathTo, {0.0f, c->f[0], c->f[1], false, true, false, false})));
    case EeFixtureOp::FxMsgStop: return Handle(static_cast<NEMessage*>(new EEMRecord(kMessageStopActiveGroup)));
    case EeFixtureOp::FxNewCenterCamera: return Handle(new EEACenterCamera);
    case EeFixtureOp::FxCenterCameraAt: As<EEACenterCamera>(c->h)->SetLocation(i[0], i[1]);
        return 0;
    case EeFixtureOp::FxActionDereference: As<EEAction>(c->h)->Dereference();
        return 0;
    case EeFixtureOp::FxStatusButtonShows: return BUTTON->mIsCommand && BUTTON->mButton == (unsigned long)i[0] && BUTTON->GetDisplayMode() == kDisplayModeShown;
    case EeFixtureOp::FxStatusButtonCenter: c->f[0] = i[0] == 0 ? (BUTTON->GetRectangle().GetLeft() + BUTTON->GetRectangle().GetRight()) * 0.5f : (BUTTON->GetRectangle().GetTop() + BUTTON->GetRectangle().GetBottom()) * 0.5f;
        return 0;
    case EeFixtureOp::FxPhysicsValue: return i[0] == 0 ? (int64_t)(long)gPhysics->mGameTime : i[0] == 1 ? (int64_t)(unsigned long)gPhysics->mNumTicksDone : (gPhysics->mGameOver ? 1 : 0);
    case EeFixtureOp::FxCommsPresent: return gCommunications != NULL;
    case EeFixtureOp::FxCommsValue: return i[0] == 0 ? (int64_t)gCommunications->GetNumberOfCTsProcessedInPhysics() : i[0] == 1 ? (int64_t)(long)gCommunications->GetLastTickReceived() : i[0] == 2 ? (gCommunications->GetIsGamePaused() ? 1 : 0) : (gCommunications->GetIsMultiplayerSession() ? 1 : 0);
    case EeFixtureOp::FxMapSize: return (long)gWorld.GetMap()->GetSize();
    case EeFixtureOp::FxActiveGroup: return gWorld.GetCurrentPlayer() != NULL ? Handle(gWorld.GetCurrentPlayer()->mActiveGroup) : 0;
    case EeFixtureOp::FxGroupUnitCount: return As<EEGroup>(c->h)->GetNumUnits();
    case EeFixtureOp::FxGroupUnit: return Handle(As<EEGroup>(c->h)->GetUnit((unsigned long)i[0]));
    case EeFixtureOp::FxPickUnit: return Handle(gUnitPicker.PickUnitUnreferenced(GE2DPoint(c->f[0], c->f[1]), (long)i[0]));
    case EeFixtureOp::FxPointUnitOrTile: return EEPointUnitOrTile(GE2DPoint(c->f[0], c->f[1]), *(EETile**)&c->h2, *(GE3DPoint*)&c->f[2], true);
    case EeFixtureOp::FxTileSeenByLocal: return As<EETile>(c->h)->IsSeenBy(gWorld.GetCurrentPlayer());
    case EeFixtureOp::FxNearestTown: return Handle(u->FindNearestTown());
    case EeFixtureOp::FxTownPatrolGroup: return Handle(As<EETown>(c->h)->mPatrolGroup);
    case EeFixtureOp::FxUnitPatrolGroup: return Handle(u->mPatrolGroup);
    case EeFixtureOp::FxGoalKind: return As<EEUnitGoal>(c->h)->mKind;
    case EeFixtureOp::FxGoalGatherResource: return Handle(GOAL->GetGatherResource());
    case EeFixtureOp::FxGoalAttackTarget: return Handle(GOAL->GetAttackTarget());
    case EeFixtureOp::FxGoalPatrolTarget: return Handle(GOAL->GetPatrolTarget());
    case EeFixtureOp::FxGoalPatrolGroup: return Handle(GOAL->GetPatrolGroup());
    case EeFixtureOp::FxGoalLocationAt: c->f[0] = i[0] == 0 ? GOAL->GetLocation().GetX() : GOAL->GetLocation().GetY();
        return 0;
    case EeFixtureOp::FxGoalGroundAt: c->f[0] = i[0] == 0 ? GOAL->GetGroundTarget().GetX() : GOAL->GetGroundTarget().GetY();
        return 0;
    case EeFixtureOp::FxBuildQueueSize: return (int64_t)u->mCitizenBuildQueue.size();
    case EeFixtureOp::FxBuildQueueAt: return Handle(u->mCitizenBuildQueue[(size_t)i[0]]);
    case EeFixtureOp::FxMessageInt: return (int64_t)As<EEMRecord>(c->h)->Get<int32_t>((unsigned long)i[0]);
    case EeFixtureOp::FxMessageBool: return As<EEMRecord>(c->h)->Get<bool>((unsigned long)i[0]) ? 1 : 0;
    case EeFixtureOp::FxMessageFloat: c->f[0] = As<EEMRecord>(c->h)->Get<float>((unsigned long)i[0]);
        return 0;
    case EeFixtureOp::FxCalamityClassAt: return Handle(CALAMITIES->GetCalamityClass((unsigned long)i[0]));
    case EeFixtureOp::FxCalamityClassEnum: return (unsigned long)As<EECalamityClass>(c->h)->mClassEnum;
    case EeFixtureOp::FxCalamityClassTarget: return (long)ee_calamity_class_target_kind((int32_t)As<EECalamityClass>(c->h)->mClassEnum);
    case EeFixtureOp::FxCastAtUnit: return CALAMITIES->CreateUnitCalamity((unsigned long)i[0], (unsigned long)i[1], (unsigned long)i[3], (unsigned long)i[2]) ? 1 : 0;
    case EeFixtureOp::FxCastAtLocation: return CALAMITIES->CreateLocationCalamity((unsigned long)i[0], (unsigned long)i[1], (long)i[3], (long)i[4], (unsigned long)i[2]) ? 1 : 0;
    case EeFixtureOp::FxCastGlobal: return CALAMITIES->CreateGlobalCalamity((unsigned long)i[0], (unsigned long)i[1], (unsigned long)i[2]) ? 1 : 0;
    case EeFixtureOp::FxCalamityCount: return (int64_t)CALAMITIES->mCalamities.size();
    case EeFixtureOp::FxCalamityEnumAt: return (unsigned long)CALAMITIES->mCalamities[(size_t)i[0]]->mClass->mClassEnum;
    case EeFixtureOp::FxCalamityTimeAlive: return (long)CALAMITIES->mCalamities[(size_t)i[0]]->GetTimeAlive();
    // ---- the WON lobby's walk (lobby.rs)
    case EeFixtureOp::FxLobbyOpen: return EEIsLobbyOpen() ? 1 : 0;
    case EeFixtureOp::FxLobbyManager: return Handle(WONAPI::GetLobbyWindow());
    case EeFixtureOp::FxLobbyRootWindow: return Handle(WONAPI::LobbyGetRootWindow());
    case EeFixtureOp::FxLobbyPostWork: As<WONAPI::WindowManager>(c->h)->PostEvent(WONAPI::NewUserEvent(ee_fixture_lobby_work, 0));
        return 0;
    case EeFixtureOp::FxWindowRoot: return Handle(As<WONAPI::Window>(c->h)->mRoot.get());
    case EeFixtureOp::FxManagerModal: return Handle(As<WONAPI::WindowManager>(c->h)->GetModalComponent());
    case EeFixtureOp::FxWindowMouse: { EeWonWinEvent e = {i[0] == 0 ? WONAPI::InputEvent_MouseMove : i[0] == 1 ? WONAPI::InputEvent_MouseDown : WONAPI::InputEvent_MouseUp, (int)i[1], (int)i[2], 0, 0, 0, 0, 0}; ee_won_win_queue_input(As<WONAPI::Window>(c->h), EeWonWinCall::HandleMouseEvent, &e); }
        return 0;
    case EeFixtureOp::FxWindowKeyChar: { EeWonWinEvent e = {WONAPI::InputEvent_KeyChar, 0, 0, 0, 0, (int)i[0], 0, 0}; ee_won_win_queue_input(As<WONAPI::Window>(c->h), EeWonWinCall::HandleKeyEvent, &e); }
        return 0;
    case EeFixtureOp::FxCompVisible: return As<WONAPI::Component>(c->h)->IsVisible() ? 1 : 0;
    case EeFixtureOp::FxCompControlId: return As<WONAPI::Component>(c->h)->mControlId;
    case EeFixtureOp::FxCompDisabled: return As<WONAPI::Component>(c->h)->IsDisabled() ? 1 : 0;
    case EeFixtureOp::FxCompWidth: return As<WONAPI::Component>(c->h)->Width();
    case EeFixtureOp::FxCompHeight: return As<WONAPI::Component>(c->h)->Height();
    case EeFixtureOp::FxCompLocalToRoot: As<WONAPI::Component>(c->h)->LocalToRoot(*(int*)&c->i[0], *(int*)&c->i[1]);
        return 0;
    case EeFixtureOp::FxCompRootWindow: return Handle(As<WONAPI::Component>(c->h)->GetRootWindow());
    case EeFixtureOp::FxCompNextSibling: return Handle(As<WONAPI::Component>(c->h)->GetNextSibling(true));
    case EeFixtureOp::FxAsLabel: return Handle(dynamic_cast<WONAPI::Label*>(As<WONAPI::Component>(c->h)));
    case EeFixtureOp::FxAsButton: return Handle(dynamic_cast<WONAPI::Button*>(As<WONAPI::Component>(c->h)));
    case EeFixtureOp::FxAsListArea: return Handle(dynamic_cast<WONAPI::ListArea*>(As<WONAPI::Component>(c->h)));
    case EeFixtureOp::FxAsContainer: return Handle(dynamic_cast<WONAPI::Container*>(As<WONAPI::Component>(c->h)));
    case EeFixtureOp::FxContainerFront: return Handle(As<WONAPI::Container>(c->h)->GetFrontChild());
    case EeFixtureOp::FxLabelHasText: return As<WONAPI::Label>(c->h)->mWrappedText.get() != NULL;
    case EeFixtureOp::FxLabelTextLen: return (int64_t)As<WONAPI::Label>(c->h)->mWrappedText->GetText().length();
    case EeFixtureOp::FxLabelTextAt: return (unsigned short)As<WONAPI::Label>(c->h)->mWrappedText->GetText().at((int)i[0]);
    case EeFixtureOp::FxButtonTextLen: return (int64_t)As<WONAPI::Button>(c->h)->GetText().length();
    case EeFixtureOp::FxButtonTextAt: return (unsigned short)As<WONAPI::Button>(c->h)->GetText().at((int)i[0]);
    case EeFixtureOp::FxButtonActivate: As<WONAPI::Button>(c->h)->Fn2F3440();   // Button::Activate
        return 0;
    case EeFixtureOp::FxListSelItem: return Handle(As<WONAPI::ListArea>(c->h)->GetSelItem());
    case EeFixtureOp::FxListItemCount: return As<WONAPI::ListArea>(c->h)->GetNumItems();
    case EeFixtureOp::FxListItemPos: return As<WONAPI::ListArea>(c->h)->GetItemPos(As<WONAPI::ListItem>(c->h2));
    case EeFixtureOp::FxListSetSel: As<WONAPI::ListArea>(c->h)->SetSelItem((int)i[0], true);
        return 0;
    case EeFixtureOp::FxLobbyShown: return EELobbyIsShown() ? 1 : 0;
    case EeFixtureOp::FxLobbyScreenType: return WONAPI::LobbyGetGameScreenType();
    case EeFixtureOp::FxLobbyOnLan: return WONAPI::LobbyOnLanScreen() ? 1 : 0;
    case EeFixtureOp::FxLobbyOnLogin: return WONAPI::LobbyOnLoginScreen() ? 1 : 0;
    case EeFixtureOp::FxMyGame: return Handle(ee_won_lobbyprv_staging_slot(0));
    case EeFixtureOp::FxMyClient: return Handle(ee_won_lobbyprv_staging_slot(1));
    case EeFixtureOp::FxGameIsHost: return As<WONAPI::LobbyGame>(c->h)->GetIsHost() ? 1 : 0;
    case EeFixtureOp::FxGameClientCount: return As<WONAPI::LobbyGame>(c->h)->GetClients().get() != NULL ? (int64_t)As<WONAPI::LobbyGame>(c->h)->GetClients()->GetCount() : 0;
    // AreAllReady reads the client list: a just-joined game has none yet (a fixture-only crash at Join Game)
    case EeFixtureOp::FxGameAllReady: return As<WONAPI::LobbyGame>(c->h)->GetClients().get() != NULL && As<WONAPI::LobbyGame>(c->h)->AreAllReady();
    case EeFixtureOp::FxClientReady: return As<WONAPI::LobbyClient>(c->h)->IsReady() ? 1 : 0;
    case EeFixtureOp::FxGameNameLen: return (int64_t)As<WONAPI::LobbyGame>(c->h)->GetName().length();
    case EeFixtureOp::FxGameNameAt: return (unsigned short)As<WONAPI::LobbyGame>(c->h)->GetName().at((int)i[0]);
    default:
        break;
    }
    return 0;
}

}   // namespace

// The test switches, when EE_TEST_UI names a directory (EERun, first, before the engine starts its clocks and
// threads): EE_TEST_TIME_FACTOR, EE_TEST_SEED, EE_TEST_NO_HUMAN_DEFEAT, EE_TEST_PORT_OFFSET (the Rust fixture's
// poll.rs); the debug output goes to stderr ("debugstring <text>")
// (EERun calls it through gEETestFixtureConfigure, which this unit sets at static initialization, and starts the
// fixture's thread itself: ee_fixture_start)
static void EETestFixtureConfigure()
{
    ee_fixture_configure(EEFixtureHost);
}
extern void (*gEETestFixtureConfigure)();   // EEGlobals.cpp
static const bool sEETestFixtureRegistered = (gEETestFixtureConfigure = EETestFixtureConfigure, true);

// TEST ONLY: the legacy debugger harness's communications mirror and its refresh are Rust's (fixture comms.rs),
// kept in the link by name (the probe and the presentation bridge find them in the map)
#if defined(_MSC_VER)
#pragma comment(linker, "/include:EETestCommsRefresh")
#pragma comment(linker, "/include:gEETestComms")
#endif

// ------------------------------------------------------------------------------------------------ EE-SIM's host
// TEST ONLY (was EESim.cpp): what EE-SIM's driver (ee_game sim_driver sim_ops.rs EeSimDriverSim) still asks of the
// C++ objects, one case each: the dynamic_casts and typeid, the std containers (the goal queues, the waypoints, the
// ignored targets, the area effects, the calamities), the members in no Rust record. The rest of the operations
// are answered by sim_ops.rs itself (the toolkit's Rust objects, the records, the Rust bodies the C++ forwarded to).

#define P64(x) ((int64_t)(intptr_t)(x))
#define UF ((UIForm*)p)
#define CTL ((UIControl*)p)
#define PL ((EEPlayer*)p)
#define UN ((EEUnit*)p)
#define CX ((EEComplexUnit*)p)
#define UC ((EEUnitClass*)p)

// The driver's C++ calls and members (sim_ops.rs EeSimDriverSim): p the object, a and f the arguments, s a text
extern "C" int64_t ee_simcpp_sim(EeSimDriverSim inOp, uintptr_t p, const int64_t* a, const float* f, const char* s)
{
    typedef EeSimDriverSim O;
    switch (inOp) {
    // the user interface
    case O::EditorForm: return P64(static_cast<UIForm*>(gUIManager->GetScenarioEditorForm()));
    case O::FormShellOf: return P64(EEUIShell::Of(UF));
    case O::ListOf: return P64(dynamic_cast<UILBString*>(CTL));
    case O::ScreenEventOf: return P64(dynamic_cast<EEScreenEvent*>((UIEvent*)p));
    case O::ScreenEventCode: return ((EEScreenEvent*)p)->mEvent;
    // the physics and the world
    case O::PlayerSetStance: ee_units_player_diplomacy(EEPlayerRefs(PL), 0, (EEPlayer*)a[0], 0, gWorld.GetMap() != NULL);
        break;
    case O::PlayerAddPendingUnits: PL->AddPendingUnits(false, true);
        break;
    // the platform switches
    case O::SetScenarioDialogs: gScenarioSimDialogs = a[0] != 0;
        break;
    // the units
    case O::ComplexSetLocation: CX->mPhysicalModel.SetLocation(*(const GETransformation*)a[0]);
        break;
    case O::IgnoredSave: return P64(new std::deque<EEComplexUnitAttacker>(CX->mIgnoredTargets));
    case O::IgnoredRestore: CX->mIgnoredTargets = *(std::deque<EEComplexUnitAttacker>*)a[0];
        break;
    case O::IgnoredFree: delete (std::deque<EEComplexUnitAttacker>*)p;
        break;
    // the unit classes
    case O::ClassStep: ee_units_pm_step0((int32_t)UC->mPhysicsModel->mKind, (EEComplexUnit*)a[0]);
        break;
    // the capture and its sweeps
    case O::PhysicsRandom: return gPhysics != NULL ? P64(&gPhysics->mRandom) : 0;
    case O::GroupCommandSweep: EEGroupCommandSweep();
        break;
    case O::MiniMapSnapshot: ee_app_capture_minimap_snapshot(gMiniMap->mRust, gMiniMap->mPixels, gMiniMap->mPixelsPerRow);
        break;
    case O::DialogShowing:
        return gScenarioSimDialogs && gWorld.mScenarioManager != NULL && gWorld.mScenarioManager->mIsShowingDialog;
    // the state dump (sim_driver dump.rs)
    case O::DmPhysLastOos: return gPhysics->mLastOutOfSynchChecksum;
    case O::DmPhysSetLastOos: gPhysics->mLastOutOfSynchChecksum = (unsigned long)a[0];
        break;
    case O::DmPhysInputs: return gPhysics->mInputMessagesProcessed;
    case O::DmTownHullCount: return ((EETown*)p)->GetHullPointCount();
    case O::DmTownHullX: return (long)((EETown*)p)->GetHullPoint((unsigned long)a[0]).GetX();
    case O::DmTownHullY: return (long)((EETown*)p)->GetHullPoint((unsigned long)a[0]).GetY();
    case O::DmCpDump: EECPOutOfSynchDump((FILE*)a[0]);
        break;
    case O::DmCxCommand: return CX->mCommand ? (long)CX->mCommand->mType : -1L;
    case O::DmCxWpCount: return CX->mWaypoints.size();
    case O::DmCxFrame: return (unsigned long)CX->mPhysicalModel.GetFrame();
    case O::DmCxQueues: return (long)CX->GetNumGoalQueues();
    case O::DmCxQueueSize: return CX->GetQueueGoals((long)a[0]).size();
    case O::DmCxGoal: return P64(CX->GetQueueGoals((long)a[0])[(size_t)a[1]]);
    case O::DmGoalDump: ((EEUnitGoal*)p)->DumpOutOfSynch((FILE*)a[0]);
        break;
    case O::DmCxContactHead: return P64(CX->mContacts.mHead);
    case O::DmNodeNext: return P64(((UListNode<EEComplexUnit*>*)p)->mNext);
    case O::DmNodeUnitId: return ((UListNode<EEComplexUnit*>*)p)->mData != NULL ? (unsigned long)((UListNode<EEComplexUnit*>*)p)->mData->GetUnitID() : 0UL;
    case O::DmCxAeCount: return CX->mAreaEffects.mItems.size();
    case O::DmCxAffectingCount: return CX->mAffectingAreaEffects.mItems.size();
    case O::DmCxAffectingUnitId: return CX->mAffectingAreaEffects.mItems[a[0]]->mUnit != NULL ? (unsigned long)CX->mAffectingAreaEffects.mItems[a[0]]->mUnit->GetUnitID() : 0UL;
    case O::DmCxSize: return sizeof(EEComplexUnit);
    case O::DmUnitSize: return sizeof(EEUnit);
    case O::DmCalCount: return ((EECalamityManager*)p)->mCalamities.size();
    case O::DmCalClass: return ((EECalamity*)p)->mClass != NULL ? (long)((EECalamity*)p)->mClass->mClassEnum : -1L;
    case O::DmCalTileX: return (unsigned long)((EECalamity*)p)->mTilePlaceHolder1.mX;
    case O::DmCalTileY: return (unsigned long)((EECalamity*)p)->mTilePlaceHolder1.mY;
    case O::DmMapRegions: return gWorld.mMap != NULL ? P64(gWorld.mMap->mUnitRegions) : 0;
    default: break;
    }
    return 0;
}

// The driver's texts: copied into sText, valid until the next text
extern "C" const char* ee_simcpp_sim_text(EeSimDriverSim inOp, uintptr_t p, int64_t a)
{
    typedef EeSimDriverSim O;
    static std::string sText;
    switch (inOp) {
    case O::ShellKindName: return (sText = ee_screens_shell_name(((EEUIShell*)p)->mState)).c_str();
    case O::FormTypeName: return (sText = typeid(*UF).name()).c_str();
    default: break;
    }
    return NULL;
}

// The driver's floats
extern "C" double ee_simcpp_sim_float(EeSimDriverSim inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeSimDriverSim O;
    switch (inOp) {
    // the state dump (sim_driver dump.rs)
    case O::DmCxWpX: return CX->mWaypoints[a[0]].mLocation.GetX();
    case O::DmCxWpY: return CX->mWaypoints[a[0]].mLocation.GetY();
    case O::DmCxWpZ: return CX->mWaypoints[a[0]].mLocation.GetZ();
    case O::DmCxWpDistance: return CX->mWaypoints[a[0]].mDistance;
    case O::DmCxWpStart: return CX->mWaypoints[a[0]].mStartDistance;
    case O::DmCxAeX: return CX->mAreaEffects.mItems[a[0]]->mLocation.mX;
    case O::DmCxAeY: return CX->mAreaEffects.mItems[a[0]]->mLocation.mY;
    default: break;
    }
    return 0.0;
}

#undef P64
#undef UF
#undef CTL
#undef PL
#undef UN
#undef CX
#undef UC

// the alignments the condition and effect types gave their labels (EESETSEffect.cpp, the types' host)
extern std::map<const void*, unsigned long> gSeetAlignments;
// EESaveLoad.cpp: the save's chunks (the map, the scenario, the players, the world, ...), in their order

// the plain layouts the Rust reads (GERectangle, GEColor, GETransformation)
static_assert(sizeof(GERectangle) == 16 && sizeof(GEColor) == 12 && sizeof(GETransformation) == 64, "plain layouts");

// ------------------------------------------------------------------------------------------------ the scripted editor's host
// (EE-SIM.exe --editor-script; was EESimEditor.cpp). The script's runner, its language, its steps and its digests are
// Rust (ee_game sim_driver editor.rs, sed_steps.rs, sed_digest.rs; the steps' calls with a Rust path: sed_host.rs
// `direct`). A step is an action of its own in the UI thread's action queue (so under the UI copy lock and the
// world's write lock, as every editor action runs) that runs the step's code, then a marker that posts itself again
// three times (an action posted by an action runs before it) and wakes the driver. While a step runs, TMGetTime
// answers a pinned time on the UI thread (2000, 3000, ... by step).

namespace {

// A step's action and end (sim_driver sed_run.rs: the steps, the marker's reposts, the end's rounds and the driver's
// wait; inState is the run's state)
class EESimEditorAction : public EEAction {
public:
    explicit EESimEditorAction(void* inState) : EEAction(false), mState(inState) {}
    virtual void Virtual4() { ee_sim_driver_sed_action(this, this->mState); }
    virtual void Virtual8() {}
    void* mState;
};

class EESimEditorDone : public UIEvent {
public:
    explicit EESimEditorDone(void* inState) : mState(inState) {}
    virtual long ProcessEvent(UIForm* inForm, UIEntity* inEntity) { return (long)ee_sim_driver_sed_done(this->mState); }
    void* mState;
};

// the protected virtuals a person's mouse reaches: a button's release, a combo box's chosen line, an edit box's Enter
struct ButtonAccess : UIButton {
    static void Up(UIButton* inButton) { (inButton->*(&ButtonAccess::ButtonUp))(); }
};
struct ComboAccess : UIComboBox {
    static void Change(UIComboBox* inBox) { (inBox->*(&ComboAccess::ChangeSelection))(); }
};
struct EditAccess : UIEditBox {
    static void Enter(UIEditBox* inBox) { (inBox->*(&EditAccess::ProcessEnterKey))(); }
};
struct CivListAccess : UILBString {
    static unsigned long Index(const UILBString* inList) { return (inList->*(&CivListAccess::GetSelectionIndex))(); }
    static bool Auto(const UILBString* inList) { return (inList->*(&CivListAccess::GetAutoSelect))(); }
    static bool Copied(const UILBString* inList) { return (inList->*(&CivListAccess::GetCopiedHasSelection))(); }
    static unsigned long Drawn(const UILBString* inList) { return (inList->*(&CivListAccess::GetDrawCount))(); }
};

std::string sText;                          // the last text answered (the UI thread's, while a step runs)

}   // namespace


#define P64(x) ((int64_t)(intptr_t)(x))
#define ED ((EEUIFScenarioEditor*)p)
#define CTL ((UIControl*)p)
#define LBS static_cast<UILBString*>(CTL)
#define CMB static_cast<UIComboBox*>(CTL)
#define TTL static_cast<EESEUITerrainTypeLB*>(CTL)
#define TCL static_cast<EESEUITerrainColorLB*>(CTL)
#define ACT ((EEAction*)p)
#define RUST static_cast<EEARust*>(ACT)
#define SM ((EEScenarioManager*)p)
#define TR ((EESMTrigger*)p)
#define EF ((EESMEffect*)p)
#define CO ((EESMCondition*)p)
#define AR ((EESMArea*)p)
#define PL ((EEPlayer*)p)
#define UN ((EEUnit*)p)
#define GH ((EEGhostUnit*)p)
#define SP ((FSFileSpec*)p)
#define MF ((FSMemoryFile*)p)
#define NM ((std::vector<UWideString>*)p)
#define SU ((EESEUnit*)p)
#define UF ((UIForm*)p)
#define CL static_cast<EECBUIListBox*>(CTL)
#define CV ((EECivilization*)p)
#define UPG ((std::vector<EECivUpgrade>*)p)

// The steps' C++ calls and members (sed_host.rs EeSimDriverSed): p the object, a and f the arguments, s a text
extern "C" int64_t ee_simcpp_sed(EeSimDriverSed inOp, uintptr_t p, const int64_t* a, const float* f, const char* s)
{
    typedef EeSimDriverSed O;
    switch (inOp) {
    case O::FormRust: return P64(ED->mRust);
    case O::SelectedUnit: return P64(ED->GetSelectedUnit((unsigned long)a[0]));
    case O::SelectedUnitId: return ED->GetSelectedUnit((unsigned long)a[0])->GetUnitID();
    case O::FormSetLoadText: ED->SetLoadText(UWideString(s));
        break;
    case O::TriggerStoring: return gB4C3220;
    // the controls
    case O::ShellOp: return EEUIShell::Op(CTL, (uint32_t)a[0], a[1], a[2]);
    case O::ShellOf: return P64(EEUIShell::Of(CTL));
    case O::ControlType: return CTL->GetType();
    case O::ControlBgColor: CTL->GetBgColor(*(GEColor*)a[0]);
        break;
    case O::ProcessEvent: return ((UIEvent*)p)->ProcessEvent(gUIManager->GetScenarioEditorForm(), (UIControl*)a[0]);
    case O::IsCheck: return dynamic_cast<UICheckBox*>(CTL) != NULL;
    case O::IsList: return dynamic_cast<UILBString*>(CTL) != NULL;
    case O::RadioCheck: static_cast<UIRadioButton*>(CTL)->Check();
        break;
    case O::ButtonUp: ButtonAccess::Up(static_cast<UIButton*>(CTL));
        break;
    case O::ComboTextLabel: return P64(CMB->GetTextLabel());
    case O::ComboChange: ComboAccess::Change(CMB);
        break;
    case O::FileComboSelect: return EEUIFileComboSelect(CTL, UWideString(s));
    case O::ListCopyData: LBS->CopyData();
        break;
    case O::ListGeText: return P64(LBS->GetGEText());
    case O::EditSetText: static_cast<UIEditBox*>(CTL)->SetText(UWideString(s));
        break;
    case O::EditSetNumber: static_cast<UIEditBox*>(CTL)->SetText((unsigned long)a[0]);
        break;
    case O::EditEnter: EditAccess::Enter(static_cast<UIEditBox*>(CTL));
        break;
    case O::TextFgColor: return P64(&((GEText*)p)->GetFgColor());
    case O::TextIsTransparent: return ee_ge_text_transparent(static_cast<const GEText*>(((GEText*)p))->mRust);
    case O::TextFont: return P64(((GEText*)p)->GetFont());
    case O::FontHeight: return ((GEFont*)p)->GetHeight();
    case O::BitmapGeBitmap: return P64(static_cast<UIBitmap*>(CTL)->GetBitmap());
    case O::GeBitmapCorners:
        ((GEBitmap*)p)->GetColorPerVertex(((GEColor*)a[0])[0], ((GEColor*)a[0])[1], ((GEColor*)a[0])[2], ((GEColor*)a[0])[3]);
        break;
    case O::GeBitmapTexture: return P64(((GEBitmap*)p)->GetTexture(0));
    case O::TerrainTypeCount: return TTL->GetLineCount();
    case O::TerrainTypeSelection: return TTL->GetCurrentSelection(*(unsigned long*)a[0]);
    case O::TerrainTypeTexture: return P64(TTL->GetData((unsigned long)a[0]).mTexture);
    case O::TerrainTypeColorSet: return TTL->GetData((unsigned long)a[0]).mColorSet;
    case O::TerrainTypePick: TTL->ChangeSelectionIndex((unsigned long)a[0], true, false);
        break;
    case O::TerrainColorCount: return TCL->GetLineCount();
    case O::TerrainColorSelection: return TCL->GetCurrentSelection(*(unsigned long*)a[0]);
    case O::TerrainColorSetSize: return TCL->GetData((unsigned long)a[0]).size();
    case O::TerrainColorSetFirst: return P64(&TCL->GetData((unsigned long)a[0])[0]);
    case O::TerrainColorPick: TCL->ChangeSelectionIndex((unsigned long)a[0], true, false);
        break;
    case O::AlignmentHas: return gSeetAlignments.count((const void*)p);
    case O::AlignmentGet: return gSeetAlignments[(const void*)p];
    case O::BrushRect: return P64(&((EEUIFSEBrushGroup*)p)->mRectangle);
    case O::BrushHighlight: return ((EEUIFSEBrushGroup*)p)->mIsHighlightShown;
    case O::BrushCentered: return ((EEUIFSEBrushGroup*)p)->mIsCentered;
    case O::BrushSize: return ((EEUIFSEBrushGroup*)p)->mBrushSize;
    case O::EdgeScrollEdges: return P64(&((EEAScroll*)p)->mEdges);
    case O::LoadThreadPostDone: return ((EESELoadThread*)p)->mThread->Post(EE_SCREENS_SE_LOAD_THREAD_MESSAGE_QUEUE_DONE, NULL, NULL, true);
    case O::LoadThreadWaitDone: ((EESELoadThread*)p)->mMessageQueueDone->Wait(kTSWaitInfinite);
        break;
    case O::LoadThreadClearDone: ((EESELoadThread*)p)->mMessageQueueDone->Clear();
        break;
    case O::UnitBuildWall: return P64(&SU->mBuildWall);
    case O::UnitBuildGate: return P64(&SU->mBuildGate);
    // the actions and messages
    case O::C12ActionNew: return P64(static_cast<EEAction*>(new EESimEditorAction((void*)p)));
    case O::C12DoneNew: return P64(static_cast<UIEvent*>(new EESimEditorDone((void*)p)));
    case O::C12Dereference: a[0] ? ((UIEvent*)p)->Dereference() : ((EEAction*)p)->Dereference();
        break;
    case O::SeaNew:
        return P64(static_cast<EEAction*>(
            new EESEARust((uint32_t)a[0], (void*)p, (int32_t)a[1], (int32_t)a[2], (int32_t)a[3], (int32_t)a[4])));
    case O::PaintNew: return P64(static_cast<EEAction*>(new EESEAPaintRust((uint32_t)a[0], (int32_t)a[1], (int32_t)a[2])));
    case O::PaintSetArea: return ee_screens_ga_paint_set_area(static_cast<EESEAPaint*>(ACT), (int32_t)((long)a[0]), (int32_t)((long)a[1]), (int32_t)((long)a[2]), (int32_t)((long)a[3]));
    case O::PostAction: gUserInterface->PostAction(ACT);
        break;
    case O::ClickNew: return P64(static_cast<EEAction*>(new EESEAMouseClick));
    case O::TsClickNew: return P64(static_cast<EEAction*>(new EESETSAMouseClick));
    case O::ClickSetMessage: RUST->SetMessage((EEMessage*)a[0]);
        break;
    case O::ClickExecute: RUST->Execute(f[0], f[1], false, 0, a[0] != 0, 0.0f, false);
        break;
    case O::LassoNew: return P64(static_cast<EEAction*>(new EESEALasso));
    case O::LassoSetSelect: RUST->mMessage = EENewSelectUnits(GERectangle(f[0], f[1], f[2], f[3]), (long)a[0], (unsigned char)a[1]);
        break;
    case O::LassoSelectInRectangle: RUST->SelectInRectangle(GERectangle(f[0], f[1], f[2], f[3]), 0);
        break;
    case O::QuickSaveNew: return P64(static_cast<EEAction*>(new EESEAQuickSaveLoad(UString(s))));
    case O::MRecord0: return P64(static_cast<EEMessage*>(new EEMRecord((unsigned char)a[0])));
    case O::MRecord1: return P64(static_cast<EEMessage*>(new EEMRecord((unsigned char)a[0], {(unsigned long)a[1]})));
    case O::MouseSetPosition: gMouse->mPosition = GE2DPoint(f[0], f[1]);
        break;
    // the world
    case O::MapTile: return P64(gWorld.mMap->RTSMap::GetTile((long)a[0], (long)a[1]));
    case O::MapGetTile: return P64(gWorld.GetMap()->GetTile((long)a[0], (long)a[1]));
    case O::TerrainColorType: return EETerrainTable::Get((long)a[0])->mColorType;
    case O::ViewportRect: return P64(&gViewport.GetViewRectangle());
    case O::OptionsPlayerColor: return gWorld.mGameOptions.mPlayers[a[0]].mColor;
    case O::OptionsPlayerB36: return gWorld.mGameOptions.mPlayers[a[0]].mB36;
    case O::PlayerResourceCap: return PL->mResourceCaps[a[0]];
    case O::PlayerEnemy: return (long)PL->mEnemies[a[0]];
    case O::PlayerPurchasedUpgrades: return PL->mCivilization.mPurchasedUpgrades.size();
    // the ghosts
    case O::GhostsChanged: gGhostUnitsChanged = true;
        break;
    case O::GhostCreate: EEGhostUnit::Create(GE2DPoint(f[0], f[1]), (long)a[0], gWorld.mPlayers[a[1]], f[2], false);
        break;
    case O::GhostUnitType: return GH->mUnitClass->GetUnitType();
    case O::GhostTileSize: return GH->mUnitClass->GetTileSize();
    case O::GhostSetFarmSlot: EEGhostUnit::SetFarmSlotTile(GH, (long)a[0]);
        break;
    case O::GhostSetPosition: GH->mTransformation.SetPosition(GE3DPoint(f[0], f[1], f[2]));
        break;
    case O::GhostSetTransformation: GH->mTransformation = *(const GETransformation*)a[0];
        break;
    case O::GhostLocationToTile: GH->mUnitClass->LocationToTile(GE3DPoint(f[0], f[1], f[2]), GH->mTileX, GH->mTileY);
        break;
    // the scenario manager
    case O::SmTriggerCount: return SM->mTriggers.size();
    case O::SmTriggerAt: return P64(SM->mTriggers[a[0]]);
    case O::SmConditionCount: return SM->mConditions.size();
    case O::SmConditionAt: return P64(SM->mConditions[a[0]]);
    case O::SmEffectCount: return SM->mEffects.size();
    case O::SmEffectAt: return P64(SM->mEffects[a[0]]);
    case O::SmPendingCount: return SM->mPendingEffects.size();
    case O::SmPendingAt: return P64(SM->mPendingEffects[a[0]]);
    case O::SmObjectCount: return SM->mObjects.size();
    case O::SmObjectAt: return P64(SM->mObjects[a[0]]);
    case O::SmAreaCount: return SM->mAreas.size();
    case O::SmAreaAt: return P64(SM->mAreas[a[0]]);
    case O::SmTimedCount: return (unsigned long)ee_scenario_timed_count(SM->mTimedEffects);
    case O::SmTimedEffect: return ee_scenario_timed_at(SM->mTimedEffects, (unsigned long)a[0]).mEffectIndex;
    case O::SmTimedTime: return ee_scenario_timed_at(SM->mTimedEffects, (unsigned long)a[0]).mTime;
    case O::NamesNew: return P64(new std::vector<UWideString>());
    case O::NamesCount: return NM->size();
    case O::NamesFree: delete NM;
        break;
    case O::SmFindCondition: return P64(SM->FindConditionByID((long)a[0]));
    case O::SmFindEffect: return P64(SM->FindEffectByID((long)a[0]));
    case O::SmFindObject: return P64(SM->FindObjectByID((long)a[0]));
    case O::SmGetTrigger: return P64(SM->GetTrigger((unsigned long)a[0]));
    case O::SmGetObject: return P64(SM->GetScenarioObject((unsigned long)a[0]));
    case O::SmGetArea: return P64(SM->GetArea((unsigned long)a[0]));
    case O::SmClearImportErrors: SM->mImportErrors.clear();
        break;
    case O::SmImportErrorCount: return SM->mImportErrors.size();
    case O::SmAddTimedEffect: ee_scenario_timed_add(SM->mTimedEffects, (long)a[0], (unsigned long)a[1], false);
        break;
    case O::SmNewEntry: SM->NewEntry((unsigned long)a[0]);
        break;
    case O::SmDeleteEntry: return SM->DeleteEntry((unsigned long)a[0], (unsigned long)a[1]);
    case O::SmDuplicateEntry: SM->DuplicateEntry((unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::TriggerConditionCount: return TR->mConditions.size();
    case O::TriggerConditionAt: return P64(TR->mConditions[a[0]]);
    case O::TriggerEffectCount: return TR->mEffects.size();
    case O::TriggerEffectAt: return P64(TR->mEffects[a[0]]);
    case O::TriggerGetConditionCount: return TR->GetConditionCount();
    case O::TriggerGetConditionAt: return P64(TR->GetConditionAt((unsigned long)a[0]));
    case O::TriggerGetEffectCount: return TR->GetEffectCount();
    case O::TriggerGetEffectAt: return P64(TR->GetEffectAt((unsigned long)a[0]));
    case O::TriggerSetIsOn: TR->SetIsOn(a[0] != 0);
        break;
    case O::TriggerSetIsLooping: TR->SetIsLooping(a[0] != 0);
        break;
    case O::TriggerSetConditionDuration: TR->SetConditionDuration((unsigned long)a[0]);
        break;
    case O::TriggerSetName: TR->SetName(UWideString(s));
        break;
    case O::TriggerSetText: TR->mText = UWideString(s);
        break;
    case O::ConditionSetChatText: CO->mChatText = s;
        break;
    case O::EffectSetDescription: EF->mDescription = s;
        break;
    case O::EffectSetMessage: EF->mMessage = s;
        break;
    case O::EffectSetNewName: EF->mNewName = s;
        break;
    case O::EffectObjectCount: return EF->mObjects.size();
    case O::EffectObjectAt: return EF->mObjects[a[0]];
    case O::EffectClearObjects: EF->mObjects.clear();
        break;
    case O::EffectPushObject: EF->mObjects.push_back((unsigned long)a[0]);
        break;
    case O::ObjectUnitCount: return ((EESMObject*)p)->GetUnitCount();
    case O::ObjectUnitAt: return ((EESMObject*)p)->GetUnitAt((unsigned long)a[0]);
    case O::AreaSelectMode: return AR->GetSelectMode();
    case O::AreaHasRectangle: return AR->GetHasRectangle();
    case O::AreaRect: return P64(&AR->GetRect());
    case O::AreaHasAnchor: return AR->GetHasAnchor();
    case O::AreaAnchorX: return AR->GetAnchor().GetX();
    case O::AreaAnchorY: return AR->GetAnchor().GetY();
    case O::AreaSetRectangle: AR->SetRectangle(GERectangle(f[0], f[1], f[2], f[3]));
        break;
    case O::AreaSetAnchor: AR->SetAnchor(U2DPoint<long>((long)a[0], (long)a[1]));
        break;
    // the files and the save
    case O::SpecNew: return P64(new FSFileSpec());
    case O::SpecSetDirectoryStartup: SP->SetDirectory(gStartupDirectory + s);
        break;
    case O::SpecSetFile: SP->SetFile(UString(s));
        break;
    case O::SpecOpenWrite: return SP->Open(kFileAccessWrite);
    case O::SpecFOpen: return SP->FOpen(const_cast<char*>(s));
    case O::SpecWrite: return SP->Write((const unsigned char*)a[0], (unsigned long)a[1], *(unsigned long*)a[2]);
    case O::SpecGets: return P64(fgets((char*)a[0], (int)a[1], (FILE*)*SP));
    case O::SpecPuts: fputs(s, (FILE*)*SP);
        break;
    case O::MemNew: return P64(new FSMemoryFile((unsigned long)a[0], a[1] != 0, (unsigned long)a[2]));
    case O::MemFree: delete MF;
        break;
    case O::MemLoad: return MF->Load(*(FSFileSpec*)a[0]);
    case O::MemLength: return MF->GetLength(*(unsigned long*)a[0]);
    case O::HeaderNew: return P64(new EEPSaveGameHeader());
    case O::HeaderLoad: return ((EEPSaveGameHeader*)p)->Load(kSaveGameMajorVersion, kSaveGameMinorVersion, *(FSMemoryFile*)a[0]);
        break;
    case O::PersistentTag: return ((FSPersistent*)p)->GetTagID();
    case O::PersistentFree: delete (FSPersistent*)p;
        break;
    case O::ChunkNew: return P64(new FSChunk());
    case O::ChunkFree: delete (FSChunk*)p;
        break;
    case O::ChunkSavePersistent:
        return ((FSChunk*)p)->SavePersistentToChunk(kSaveGameMajorVersion, kSaveGameMinorVersion, (FSPersistent*)a[0]);
    case O::ChunkSaveToFile: return ((FSChunk*)p)->SaveChunkToFile(*(FSMemoryFile*)a[0]);
    case O::ChunkLoadFromFile: return ((FSChunk*)p)->LoadChunkFromFile(*(FSMemoryFile*)a[0]);
    // the civilization builder (sed_civ.rs)
    case O::UiFormShellOf: return P64(EEUIShell::Of(UF));
    case O::IsCivList: return dynamic_cast<EECBUIListBox*>(CTL) != NULL;
    case O::CivListReset: CL->ResetSelection();
        break;
    case O::CivListTabbedTo: CL->TabbedTo();
        break;
    case O::CivListCopyData: return CL->CopyData();
    case O::ControlTabable: return CTL->GetTabable();
    case O::ListAutoSelect: return CivListAccess::Auto(LBS);
    case O::ListSelectionIndex: return CivListAccess::Index(LBS);
    case O::ListCopiedHasSelection: return CivListAccess::Copied(LBS);
    case O::ListDrawCount: return CivListAccess::Drawn(LBS);
    case O::ListDataEquals: return LBS->GetData((unsigned long)a[0]) == s;
    case O::ProcessEventOn: return ((UIEvent*)p)->ProcessEvent((UIForm*)a[0], (UIControl*)a[1]);
    case O::CivTimer: return EEProcessTimerExpired();
    case O::CivPurchasedCount: return CV->mPurchasedUpgrades.size();
    case O::CivPurchasedAt: return (unsigned long)CV->mPurchasedUpgrades[a[0]];
    case O::CivDeferredCount: return CV->mDeferredUpgrades.size();
    case O::CivDeferredAt: return (unsigned long)CV->mDeferredUpgrades[a[0]];
    case O::EditorCivilization: return P64(&ED->mC1A0);
    case O::PlayerCivilization: return P64(&PL->mCivilization);
    case O::CivSave: return CivBuilderSaveCivilization(UString(s), a[0] != 0);
    case O::CivLoad:
        return EELoadCivilization(UString(s), EEGetCivilizationDirectory(true), *(UWideString*)a[0],
                                  *(std::vector<EECivUpgrade>*)a[1]);
    case O::CivApply: return EEApplyCivilizationFile(*(UString*)a[0], PL);
    case O::WideNew: return P64(new UWideString());
    case O::UpgradesNew: return P64(new std::vector<EECivUpgrade>());
    case O::UpgradesCount: return UPG->size();
    case O::UpgradesAt: return (unsigned long)(*UPG)[a[0]];
    case O::UpgradesFree: delete UPG;
        break;
    case O::NarrowNew: return P64(new UString(s));
    default: break;
    }
    return 0;
}

// The steps' texts: copied into sText, valid until the next text
extern "C" const char* ee_simcpp_sed_text(EeSimDriverSed inOp, uintptr_t p, int64_t a, const char* s)
{
    typedef EeSimDriverSed O;
    switch (inOp) {
    case O::ControlTypeName: return (sText = typeid(*CTL).name()).c_str();
    case O::EventTypeName: return (sText = typeid(*(UIEvent*)p).name()).c_str();
    case O::ListData: return (sText = (const char*)LBS->GetData((unsigned long)a)).c_str();
    case O::EditText: return (sText = static_cast<UIEditBox*>(CTL)->GetText((unsigned long)a)).c_str();
    case O::LabelText: return (sText = (const char*)static_cast<UITextLabel*>(CTL)->GetText((unsigned long)a)).c_str();
    case O::TextText: return (sText = (const char*)((GEText*)p)->GetText()).c_str();
    case O::TerrainTypeName: return (sText = (const char*)TTL->GetData((unsigned long)a).mName).c_str();
    case O::PlayerName: return (sText = (const char*)PL->mName).c_str();
    case O::PlayerCivilizationFile: return (sText = (const char*)PL->mCivilizationFile).c_str();
    case O::NamesAt: return (sText = (const char*)(*NM)[a]).c_str();
    case O::SmImportError: return (sText = (const char*)SM->mImportErrors[a]).c_str();
    case O::SmMediaSection: return (sText = (const char*)SM->mMediaStrings.GetSection((unsigned long)a)).c_str();
    case O::SmExportFileName: return (sText = (const char*)SM->mExportFileName).c_str();
    case O::TriggerName: return (sText = (const char*)TR->mName).c_str();
    case O::TriggerText: return (sText = (const char*)TR->mText).c_str();
    case O::ConditionName: return (sText = (const char*)CO->mName).c_str();
    case O::ConditionText: return (sText = (const char*)CO->mText).c_str();
    case O::ConditionChatText: return (sText = (const char*)CO->mChatText).c_str();
    case O::EffectName: return (sText = (const char*)EF->mName).c_str();
    case O::EffectText: return (sText = (const char*)EF->mText).c_str();
    case O::EffectMessage: return (sText = (const char*)EF->mMessage).c_str();
    case O::EffectNewName: return (sText = (const char*)EF->mNewName).c_str();
    case O::EffectFileName: return (sText = (const char*)EF->mFileName).c_str();
    case O::EffectDescription: return (sText = (const char*)EF->mDescription).c_str();
    case O::ObjectName: return (sText = (const char*)((EESMObject*)p)->mName).c_str();
    case O::AreaName: return (sText = (const char*)AR->GetName()).c_str();
    case O::AreaText: return (sText = (const char*)AR->GetText()).c_str();
    case O::StartupPath: return (sText = (const char*)(gStartupVolume + gStartupDirectory)).c_str();
    case O::SaveTextName: return (sText = (const char*)GetSaveTextName(UString(s), a != 0)).c_str();
    case O::UiFormTypeName: return (sText = typeid(*UF).name()).c_str();
    case O::CivName: return (sText = (const char*)CV->mName).c_str();
    case O::WideText: return (sText = (const char*)*(UWideString*)p).c_str();
    case O::EditorSaveName:
        return (sText = (const char*)GetSaveTextName(UString("EEQuickSave") + gScenarioExtension, true)).c_str();
    default: break;
    }
    return NULL;
}
