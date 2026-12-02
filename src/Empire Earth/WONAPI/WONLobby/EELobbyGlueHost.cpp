// The Empire Earth lobby's glue (EELobbyInit.cpp, EELobbyMisc.cpp, EELobbyInterface.cpp, EELobbyGameHost.cpp): its
// decisions and the game's entry points are Rust (ee_won_lobby eeglue.rs, eewindow.rs, eegamefn.rs, eegame.rs; ee_game
// won_glue.rs, which answers the hosts' ops on the game's Rust objects first). This unit is the hosts' cases on the
// C++ objects left (the lobby's window manager, resources, factories, dialogs, game server and events), each op the
// original's statements with no decision.
#include <windows.h>
#include <stdlib.h>
#include <string>
#include <list>
#include "lle/LowLevelEngine.h"
#include "lle/NEMessage.h"
#include "lle/NEProtocol.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/NESynchronousServer.h"
#include "ee/EECommunications.h"
#include "ee/EEGameOptions.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEServer.h"
#include "ee/EEWonNet.h"
#include "ee/EEUserInterface.h"
#include "ee/EEAction.h"
#include "ee/EEMessage.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyPlatform.h"
#include "ee/wonapi/EELobbyGameCode.h"
#include "ee/wonapi/WONLobbyModel.h"
#include "ee/wonapi/WONLobbyConfig.h" // gLobbyData (SetProductName)
#include "ee/wonapi/WONLobbyGuard.h"
#include "rust/won_lobby/eecolor.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/game/won_glue.h"
#include "rust/won_lobby/eesound.h"
#include "rust/won_lobby/eeresource.h"

using namespace WONAPI;

typedef EeWonEeGlueCall GL;
static intptr_t Glue(GL inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) { return ee_won_eeglue_call(inCall, a, b, c); }

// ---- the EE lobby's text resources (EELobbyResource.cpp; its 73 strings are eeresource.rs's rows): the loader's
// statements (a read that throws is kept and the loader rethrows it, never through a Rust frame)
static intptr_t EELobbyResourceHost(EeWonEeResOp inOp, void* inTable, intptr_t a, intptr_t b, intptr_t c)
{
    switch (inOp) {
    case EeWonEeResOp::Config: return WON_GUARDED(static_cast<ResourceConfigTable*>(inTable)->SafeGetConfig(reinterpret_cast<const char*>(a)));
    case EeWonEeResOp::Read: return WON_GUARDED_V(*static_cast<GUIString*>(ee_won_eeresource_string((size_t)a)) = reinterpret_cast<ResourceConfig*>(b)->SafeGetString(reinterpret_cast<const char*>(c)));
    }
    return 0;
}
static void EELobbyResource_Load(ResourceConfigTable* inTable) { WonRethrow(ee_won_eeresource_load(inTable, 73, EELobbyResourceHost)); }

// ---- the colour button and chooser (Rust-made, eecolor.rs): their host
static intptr_t ColorHost(void*, EeWonEeColorOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t, intptr_t, intptr_t)
{
    typedef EeWonEeColorOp Op;
    Component* aComp = reinterpret_cast<Component*>(a);
    switch (inOp) {
    case Op::ChooserRust: return (intptr_t)ee_won_eecolor_of(aComp, EeWonEeColorKind::Chooser);
    case Op::ClosePopup: aComp->GetRoot()->ClosePopup(reinterpret_cast<Component*>(b)); return 0;
    case Op::ChooserAlloc: return (intptr_t)ee_won_eecolor_make(EeWonEeColorKind::Chooser, ColorHost);
    case Op::PopupOpen: aComp->GetRoot()->OpenPopup(*reinterpret_cast<PopupParams*>(b)); return 0;
    }
    return 0;
}
static Component* NewColorButton() { return static_cast<Component*>(ee_won_eecolor_make(EeWonEeColorKind::Button, ColorHost)); }

// ---- the glue's host (eeglue.rs's ops on the game's and the lobby's C++ objects; ee_game won_glue.rs answers the
// rest first)

// the game's actions the lobby posts to the user interface: one function to call (vtable 0x84c6c4; the queue's Rust
// calls it, actions_ffi.rs LobbyAction)
class EEALobbyAction : public EEAction {
public:
    EEALobbyAction(void (*inFunc)()) : mFunc(inFunc) { this->mClass = kEEActionLobbyCall; }
    void (*mFunc)();                        // +0x0c
};
static_assert(offsetof(EEALobbyAction, mFunc) == sizeof(EEAction), "screens actions_ffi.rs LobbyAction");

static LobbyPlayer* EELobbyNewPlayer() { return new LobbyPlayer(EeWonModelKind::EePlayer); }
template <EeWonLobbyCtlKind K> static Component* EELobbyNewCtrl() { return LobbyNewCtrl(K); } // a control kind's
static void EELobbyGetComponents(ComponentConfig* inConfig) { Glue(GL::GetComponents, (intptr_t)inConfig); }
static void EELobbySendConnectStatus(int inConnected) { Glue(GL::SendConnectStatus, inConnected); }

// a saved game's options (won_glue.rs reads them in its header)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(EEPSaveGameHeader, mGameOptions) == (sizeof(EeGameSaveHeaderFields) + 7) / 8 * 8, "won_glue.rs SAVE_HEADER_OPTIONS_AT");
#pragma clang diagnostic pop

static EEGameOptionsPlayer sEELobbyPlayer; // the game player being made (EELobbyFillPlayers' local)
static EEGameOptionsPlayer sEELobbyHostMe; // the host's player
static UWideString sEELocalAddress; // the local address handed out
static ResourceConfigTablePtr sEELobbyResources;
static SmartPtr<PlatWindowManager> gEELobbyRootWindow; // the lobby's window manager (eewindow.rs)
static intptr_t FindHeldDialog(ComponentConfig* inConfig, EeWonLobbyDlgKind inKind, const char* inName, int inLine)
{
    SmartPtr<Component> aPtr;
    SafeGetDialog(inConfig, aPtr, inKind, inName, "EELobbyInit.cpp", inLine);
    if (aPtr.get() != NULL) aPtr->AddRef();
    return (intptr_t)aPtr.get();
}
// port: the game window's events the lobby passes on while it owns the event loop: the game window's own
static void EELobbyForwardEvent(const PlatInputEvent& inEvent) { EEUserInterface::HandleEvent(inEvent); }

static intptr_t GlueHost(EeWonEeGlueOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t, intptr_t, intptr_t)
{
    typedef EeWonEeGlueOp Op;
    switch (inOp) {
    case Op::SetProductName: if (gLobbyData.get() != NULL) gLobbyData->InitAuth(L"EEAOC", NULL); return 0;
    case Op::LobbyWindow: return (intptr_t)GetLobbyWindow();
    case Op::PostSendConnectStatus: reinterpret_cast<WindowManager*>(a)->PostEvent(NewUserEvent(EELobbySendConnectStatus, (int)b), true); return 0;
    case Op::CoreNew: return (intptr_t)WonCore(); // (won_glue.rs makes the core on it)
    case Op::RootNew: gEELobbyRootWindow = new PlatWindowManager;
        return (intptr_t)gEELobbyRootWindow->mRust; // (won_glue.rs keeps it for the renderer)
    case Op::RootNoPopupWindows: gEELobbyRootWindow->SetPopupsInOwnWindow(false); return 0;
    case Op::RootAddJpg: JPGDecoder::Add(&gEELobbyRootWindow->mImageDecoder); return 0;
    case Op::RootAddPng: PNGDecoder::Add(&gEELobbyRootWindow->mImageDecoder); return 0;
    case Op::RootSetEventForward: gEELobbyRootWindow->SetEventForward(EELobbyForwardEvent); return 0;
    case Op::ScreenHold: return (intptr_t)LobbyGetContainer()->CreateRef();
    case Op::RootCloseAll: gEELobbyRootWindow->CloseAllWindows(); return 0;
    case Op::GlueLobbyShutdown: LobbyShutdown(); return 0;
    case Op::RootClear: gEELobbyRootWindow = NULL; return 0;
    case Op::HostMe: return (intptr_t)&sEELobbyHostMe;
    case Op::ServerNew: gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false); return 0;
    case Op::StartLoading: gCommunications->ProcessGuaranteedLocalUserInput(new EEMRecord(kMessageStartLoading, {(unsigned char)a, rand()}), 0xff); return 0;
    case Op::ProtocolLocalAddress: return (intptr_t)&reinterpret_cast<NEProtocol*>(a)->GetLocalAddress((unsigned long)b);
    case Op::GameAddressSet: sEELocalAddress = reinterpret_cast<LobbyGame*>(a)->GetAddress().GetHostString(true).c_str(); return 0;
    case Op::GameAddressRef: return (intptr_t)&sEELocalAddress;
    case Op::FactoryGame: LobbyGame::SetGameFactory(EELobbyNewGame); return 0;
    case Op::FactoryPlayer: LobbyPlayer::SetPlayerFactory(EELobbyNewPlayer); return 0;
    case Op::ResInit: sEELobbyResources = new ResourceConfigTable; sEELobbyResources->RegisterGlueResourceFunc(EELobbyResource_Load); return 0;
    case Op::ResAllocGameOptions: sEELobbyResources->AddAllocator("GameOptionsCtrl", NewConfigOf<EeWonCfgKind::Container>, EELobbyNewCtrl<EeWonLobbyCtlKind::GameOptions>); return 0;
    case Op::ResAllocPlayerOptions: sEELobbyResources->AddAllocator("PlayerOptionsCtrl", NewConfigOf<EeWonCfgKind::Container>, EELobbyNewCtrl<EeWonLobbyCtlKind::PlayerOptions>); return 0;
    case Op::ResAllocColorButton: sEELobbyResources->AddAllocator("EELobbyColorButton", NewConfigOf<EeWonCfgKind::Button>, NewColorButton); return 0;
    case Op::ResAllocFileDialog: sEELobbyResources->AddAllocator("EELobbyFileDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::File>); return 0;
    case Op::ResAllocConnectDialog: sEELobbyResources->AddAllocator("EELobbyConnectDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::Connect>); return 0;
    // EELobbyAddResources: the LobbyGlobal section with the lobby music
    case Op::ResAddMusic: sEELobbyResources->AddConfig("LobbyGlobal", NULL)->AddSound("LobbyMusic", (Sound*)ee_won_eesound_music()); return 0;
    case Op::ResAddLoader: LobbyAddComponentLoader(sEELobbyResources.mPtr, EELobbyGetComponents); return 0;
    case Op::ResDone: sEELobbyResources = NULL; return 0;
    case Op::FindConnectDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::Connect, "EELobbyConnectDialog", 329);
    case Op::FindFileDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::File, "EELobbyFileDialog", 328);
    case Op::ActionNew: return (intptr_t) new EEALobbyAction(reinterpret_cast<void (*)()>(a));
    case Op::ActionDereference: reinterpret_cast<EEALobbyAction*>(a)->Dereference(); return 0;
    case Op::PlayerRecord: return (intptr_t)static_cast<EeAppOptionsPlayerFields*>(&sEELobbyPlayer); // (won_glue.rs reads and writes it)
    }
    return 0;
}
// the host from the start (EELobbyOpen's statements run before the glue's init)
[[maybe_unused]] static const bool sGlueHostSet = (ee_app_won_glue_set_game_host(GlueHost), true);

// ---- the EE lobby game's host (EELobbyGameHost.cpp; the game and its slots are eegame.rs's Rust object, which
// answers the rest): each op the original's statements on a buffer, a client, the transfer or the lobby. A read
// keeps the ReadBufferException it threw (WON_GUARDED) for the shell to rethrow.

// the saved game's transfer (eexfer.rs: its ops the game's Rust)
EELobbyFileTransfer::EELobbyFileTransfer() : mRust(ee_won_eexfer_new(this, NULL)) {}
EELobbyFileTransfer::~EELobbyFileTransfer() { ee_won_eexfer_free(this->mRust); }

// a slot (100063) or option (100062) changed, its number the event's Value (lobbyevt.rs's events)
static LobbyEvent* EELobbySyncEvent(int inType, LobbyEvtKind inKind, int inValue)
{
    const intptr_t aArgs[] = {inValue};
    return LobbyEvtNew(inType, inKind, aArgs);
}
// a message's text as a new GUIStringData with one reference (ReadWString's; a short buffer throws)
static GUIStringData* ReadText(ReadBuffer* inBuffer)
{
    std::wstring aText;
    inBuffer->ReadWString(aText, 2);
    GUIStringData* aData = NewGUIStringData(aText);
    aData->AddRef();
    return aData;
}

static intptr_t EELobbyGameHost(void*, EeWonEeGameOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t)
{
    typedef EeWonEeGameOp Op;
    switch (inOp) {
    case Op::ReadByte: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadByte());
    case Op::ReadShort: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadShort());
    case Op::ReadBool: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadBool() ? 1 : 0);
    case Op::ReadLong: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadLong());
    case Op::ReadWString: return WON_GUARDED(ReadText(reinterpret_cast<ReadBuffer*>(a)));
    case Op::SyncPlayer: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncPlayer, LobbyEvtKind::EELobbySyncPlayer, (int)a), true); return 0;
    case Op::SyncOption: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncOption, LobbyEvtKind::EELobbySyncOption, (int)a), true); return 0;
    case Op::TeamChanged: LobbyBroadcastEvent(PlayerTeamChangedEvent(reinterpret_cast<LobbyClient*>(a), b != 0), true); return 0;
    case Op::LobbyEvent: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case Op::TransferNew: return (intptr_t) new EELobbyFileTransfer;
    case Op::TransferRust: return (intptr_t)reinterpret_cast<EELobbyFileTransfer*>(a)->mRust;
    }
    return 0;
}
// the EE factory's game (the Rust game's options and slots)
LobbyGame* WONAPI::EELobbyNewGame() { return new LobbyGame(EELobbyGameHost); }
