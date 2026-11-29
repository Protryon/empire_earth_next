// The Empire Earth lobby's glue (R6 WONLobby round 6). The colour button and its chooser (EELobbyColorButton.cpp)
// are Rust objects (rust/crates/ee_won_lobby/src/eecolor.rs), as are the glue's decisions (eeglue.rs: the original
// EELobbyInit.cpp and EELobbyMisc.cpp, and EELobbyInterface.cpp's options, players, adapter, run loop and return
// from a game). This unit is the classes the lobby's factories make (their virtuals forward), one function per entry
// point the game and the lobby call, the two hosts (each op the original's statements on a game object, a lobby
// object, a string or a global, with no decision), and what the game owns: the lobby's window and its frames for the
// renderer (EELobbyOpen, Show, Hide, Close), the game's network objects (EELobbyHostGame, EELobbyJoinGame,
// EELobbyStartHostedGame), Sierra Update and the lobby lock.
// port: the lobby no longer has windows of its own. Its windows are rectangles of one lobby surface
// (ee/wonapi/WONLobbyPlatform.h) the size of the back buffer; the graphics thread shows its frames in the game's
// window while the lobby is shown (RTSGraphics::RenderLobby), on every system.
#include <windows.h>
#include <stdio.h>
#include <string>
#include <vector>
#include <list>

#include "lle/LowLevelEngine.h"
#include "lle/GEColor.h"
#include "lle/GESurface.h"
#include "lle/GETextureCoordinate.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "GEWindow.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GEVertexArray.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/GEBitmap.h"
#include "lle/FSFileSpec.h"
#include "lle/UResourceFile.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/TMPoll.h"
#include "lle/TSCriticalSection.h"
#include "lle/TSScheduler.h"
#include "lle/SEMixer.h"
#include "lle/SESMInstanceNode.h"
#include "lle/SESoundManager.h"
#include "lle/Input System.h"
#include "lle/ISKeyboard.h"
#include "lle/ISMouse.h"
#include "lle/UIControl.h"
#include "lle/UIEvent.h"
#include "lle/UIEntityGroup.h"
#include "lle/UIBackground.h"
#include "lle/UIFontTable.h"
#include "lle/UIHotKey.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/UIButton.h"
#include "lle/NEMessage.h"
#include "lle/NEProtocol.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/NESynchronousServer.h"
#include "lle/NESynchronousClient.h"

#include "ee/EmpireEarth.h"
#include "ee/EECommunications.h"
#include "ee/EEGameOptions.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EERandomMapGenerators.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEGameSound.h"
#include "lle/FSRestorable.h"
#include "ee/EESMMediaStrings.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEMouse.h"
#include "ee/EEClient.h"
#include "ee/EEServer.h"
#include "ee/EEWonNet.h"
#include "ee/EEUIManager.h"
#include "ee/EEUserInterface.h"
#include "ee/EEAction.h"
#include "ee/EEMessage.h"
#include "ee/EEStringIDs.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyPlatform.h"
#include "ee/RTSGraphics.h"
#include "platform/PlatWindow.h"
#include "ee/wonapi/EELobbyGameCode.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/WONLobbyModel.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "platform/PlatFile.h"
#include "rust/won_lobby/eecolor.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/won_lobby/lobbyprv.h"
#include "rust/game/won_glue.h"
#include "rust/won_lobby/rows.h"
#include "rust/won_lobby/eesound.h"
#include <stdlib.h>
#include "rust/won_lobby/eeresource.h"
#include "rust/won_gui/listenobj.h" // the color button's listener
#include "ee/wonapi/WONLobbyGuard.h"

using namespace WONAPI;

extern EEGameOptions& gLobbyGameOptions;    // 0x93030c (the lobby defaults; as EEGameOptions.cpp declares it)
extern char gEmptyString[];                 // 0x8e5b98 (pooled ""; as EEWonNet.cpp declares it)

typedef EeWonEeGlueCall GL;
static intptr_t Glue(GL inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) { return ee_won_eeglue_call(inCall, a, b, c); }

// ---- EELobbyResource.cpp until R6 WON GUI round 41 (the EE lobby's text resources)
// C:\EEX\Empire Earth\WONAPI\WONLobby\GameCode\EmpireEarth\EELobbyResource.cpp (file name inferred: no __FILE__;
// it sorts after EELobbyPlayerOptionsCtrl.cpp and before the sound classes). The game lobby's text resources, in the
// shape of WONAPI's generated resource units: 73 GUIString globals (init chains 0x69a43d..0x69b1ed, definition order
// = table order), the loader registration, the section loader and the reset: 0x69a43d..0x69ce06 (the
// GUIString::operator= COMDAT closes it). Every name here is a provisional name. R6 WONLobby round 5: each string's
// section and key are ee_won's eeresource.rs rows (in this table's order); the loader and the reset run over them.
// R6 WONLobby round 6: the 73 globals are one array of the rows' strings (row i the original's table entry i); the
// lobby's code names a string by its global's name through its row (EE_LOBBY_STRING, EELobbyGameCode.h). Their init
// chains (0x69a43d..0x69b1ed: four SYNTHETIC functions each) went with them. R6 WON GUI round 40: the strings and
// the reset are eeresource.rs's (the getters inline in EELobbyGameCode.h).

// 0x8d0ec8: the strings by id (EELobbyResource_GetString), the original's 73 globals in their order
static const size_t kEELobbyStringCount = 73;

// the loader's and the reset's statements (R6 WON round 34: their loops are ee_won's eeresource.rs; a read that
// throws is kept and the loader rethrows it, never through a Rust frame)
static intptr_t EELobbyResourceHost(EeWonEeResOp inOp, void* inTable, intptr_t a, intptr_t b, intptr_t c)
{
    switch (inOp) {
    case EeWonEeResOp::Config: return WON_GUARDED(static_cast<ResourceConfigTable*>(inTable)->SafeGetConfig(reinterpret_cast<const char*>(a)));
    case EeWonEeResOp::Read: return WON_GUARDED_V(*static_cast<GUIString*>(ee_won_eeresource_string((size_t)a)) = reinterpret_cast<ResourceConfig*>(b)->SafeGetString(reinterpret_cast<const char*>(c)));
    }
    return 0;
}

// Loads the game options, player options, connect, file dialog, game status and lobby texts from resources (ee_won's
// rows in order: a section is looked up where it changes, as the original's statements did)
static void EELobbyResource_Load(ResourceConfigTable* inTable)
{
    WonRethrow(ee_won_eeresource_load(inTable, kEELobbyStringCount, EELobbyResourceHost));
}

// ---- the colour button and chooser (EELobbyColorButton.cpp's classes; the Rust objects' shells)

typedef EeWonEeColorCall CC;
static intptr_t ColorHost(void*, EeWonEeColorOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d, intptr_t e,
                          intptr_t f);

EELobbyColorButton::EELobbyColorButton() : mRust(ee_won_eecolor_new(this, EeWonEeColorKind::Button, ColorHost))
{
    this->SetButtonFlags(0x40, true);
}
EELobbyColorButton::~EELobbyColorButton() { ee_won_eecolor_free(this->mRust); }
bool EELobbyColorButton::SetColor(int inColor) { return ee_won_eecolor_call(this->mRust, CC::SetColor, inColor, 0, 0) != 0; }
int EELobbyColorButton::GetColor() { return (int)ee_won_eecolor_call(this->mRust, CC::GetColor, 0, 0, 0); }
void EELobbyColorButton::Paint(Graphics& inGraphics) { ee_won_eecolor_call(this->mRust, CC::Paint, (intptr_t)&inGraphics, 0, 0); }
bool EELobbyColorButton::HandleActivate() { return ee_won_eecolor_call(this->mRust, CC::Activate, 0, 0, 0) != 0; }
void EELobbyColorButton::HandleComponentEvent(ComponentEvent* inEvent)
{
    ee_won_eecolor_call(this->mRust, CC::Event, (intptr_t)inEvent, inEvent->mEv.kind == ComponentEvent_EndPopup, 0);
}

EELobbyColorChooser::EELobbyColorChooser() : mRust(ee_won_eecolor_new(this, EeWonEeColorKind::Chooser, ColorHost)) {}
EELobbyColorChooser::~EELobbyColorChooser() { ee_won_eecolor_free(this->mRust); }
// Returns the chooser's fixed size of 120 x 120 pixels
void EELobbyColorChooser::GetDesiredSize(int& outWidth, int& outHeight) { outWidth = outHeight = 120; }
void EELobbyColorChooser::Paint(Graphics& inGraphics) { ee_won_eecolor_call(this->mRust, CC::Paint, (intptr_t)&inGraphics, 0, 0); }
void EELobbyColorChooser::MouseExit() { ee_won_eecolor_call(this->mRust, CC::MouseExit, 0, 0, 0); }
void EELobbyColorChooser::MouseDown(int inA, int inB, int inC) { ee_won_eecolor_call(this->mRust, CC::MouseDown, inA, inB, inC); }
void EELobbyColorChooser::MouseMove(int inX, int inY) { ee_won_eecolor_call(this->mRust, CC::MouseMove, inX, inY, 0); }
void EELobbyColorChooser::AddedToParent() { ee_won_eecolor_call(this->mRust, CC::AddedToParent, 0, 0, 0); }

static intptr_t ColorHost(void*, EeWonEeColorOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d, intptr_t e,
                          intptr_t f)
{
    typedef EeWonEeColorOp Op;
    Component* aComp = reinterpret_cast<Component*>(a);
    Graphics* g = reinterpret_cast<Graphics*>(a);
    switch (inOp) {
    case Op::Invalidate: aComp->Invalidate(); return 0;
    case Op::Width: return aComp->Width();
    case Op::Height: return aComp->Height();
    case Op::IsDisabled: return reinterpret_cast<Button*>(a)->IsDisabled() ? 1 : 0;
    case Op::IsPressed: return reinterpret_cast<Button*>(a)->IsPressed() ? 1 : 0;
    case Op::BasePaint: aComp->BaseCall(EeWonCompCall::Paint, b); return 0;
    case Op::SetColor: g->SetColor((unsigned long)b); return 0;
    case Op::SetMenuBackColor: g->SetSysColor(StandardColor_MenuBack); return 0;
    case Op::FillRect: g->FillRect((int)b, (int)c, (int)d, (int)e); return 0;
    case Op::DrawRect: g->DrawRect((int)b, (int)c, (int)d, (int)e); return 0;
    case Op::Draw3DFrame: LobbyDraw3DFrame(*g, (int)b, (int)c, (int)d, (int)e, f != 0); return 0;
    case Op::DrawFrame: LobbyDrawFrame(*g, (int)b, (int)c, (int)d, (int)e, f != 0); return 0;
    case Op::ChooserRust: return (intptr_t)reinterpret_cast<EELobbyColorChooser*>(a)->mRust;
    case Op::SetDesiredSize: aComp->SetDesiredSize((int)b, (int)c); return 0;
    case Op::AddListener: aComp->AddListener(ee_won_listener_comp(reinterpret_cast<Component*>(b))); return 0;
    case Op::Parent: return (intptr_t)aComp->mParent;
    case Op::ClosePopup: aComp->GetRoot()->ClosePopup(reinterpret_cast<Component*>(b)); return 0;
    case Op::LocalToRoot: aComp->LocalToRoot(*reinterpret_cast<int*>(b), *reinterpret_cast<int*>(c)); return 0;
    case Op::FireColorChanged: aComp->Fn2F5380(100064, 0); return 0;
    case Op::BaseEvent: reinterpret_cast<Button*>(a)->BaseCall(EeWonCompCall::HandleEvent, b); return 0;
    case Op::BaseAddedToParent: aComp->BaseCall(EeWonCompCall::AddedToParent); return 0;
    case Op::BaseMouseExit: aComp->BaseCall(EeWonCompCall::MouseExit); return 0;
    case Op::MyGame: return (intptr_t)ee_won_lobbyprv_staging_slot(0);
    case Op::GameRust: return (intptr_t) reinterpret_cast<LobbyGame*>(a)->mEE;
    case Op::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    // the statements of ChooserNew and OpenPopup (eecolor.rs composes them, R6 WON round 35)
    case Op::ChooserAlloc: return (intptr_t) new EELobbyColorChooser;
    case Op::ChooserAddRef: reinterpret_cast<EELobbyColorChooser*>(a)->AddRef(); return 0;
    case Op::PopupNew: return (intptr_t) new PopupParams(reinterpret_cast<Component*>(b), 0x23e7, aComp, (int)c, (int)d);
    case Op::PopupAvoidHeight: reinterpret_cast<PopupParams*>(b)->mAvoidRect.height = (int)c; return 0;
    case Op::PopupAvoidY: reinterpret_cast<PopupParams*>(b)->mAvoidRect.y = (int)c; return 0;
    case Op::PopupInput: reinterpret_cast<PopupParams*>(b)->mInputComponent = aComp; return 0;
    case Op::PopupOpen: aComp->GetRoot()->OpenPopup(*reinterpret_cast<PopupParams*>(b)); return 0;
    case Op::PopupFree: delete reinterpret_cast<PopupParams*>(b); return 0;
    }
    return 0;
}

// ---- the classes the lobby's factories make

// ---- the lobby's sounds (EELobbySound.cpp: ee_won_gui soundobj.rs objects with ee_won_lobby eesound.rs hooks; each op
// one call on the game's managers)

static intptr_t EELobbySoundHost(void*, EeWonEeSoundOp inOp, intptr_t a)
{
    typedef EeWonEeSoundOp Op;
    switch (inOp) {
    case Op::HasUiManager: return gUIManager != NULL;
    case Op::MusicVolumeOn: gUIManager->SetMusicVolume(gGamePreferences.mSettings.GetMusicVolume()); return 0;
    case Op::MusicVolumeOff: gUIManager->SetMusicVolume(0.0f); return 0;
    case Op::HasSoundManager: return gSoundManager != NULL;
    case Op::Unload: gSoundManager->Unload((unsigned long)a); return 0;
    case Op::Play: return (intptr_t)(uint32_t)gSoundManager->Play((unsigned long)a, 1.0f, 0.0f, 1.0f, false, NULL);
    case Op::Stop: gSoundManager->Stop((unsigned long)a, false); return 0;
    case Op::Load: return (intptr_t)(uint32_t)gSoundManager->Load(reinterpret_cast<const char*>(a), 0, 1);
    }
    return 0;
}

[[maybe_unused]] static const bool sEELobbySoundHost = (ee_won_eesound_register(EELobbySoundHost), true);

// Creates the lobby config with the EEFileTransferPort key (default 8889)

// the game form's open event once a game is done (vtable 0x84c6e8; ??_G ICF-folded 0x5e60e7)
class EELobbyGameDoneEvent : public UIEvent {
public:
    EELobbyGameDoneEvent() : mCount(0) {}
    virtual ~EELobbyGameDoneEvent() {}
    virtual long ProcessEvent(UIForm* inForm, UIEntity*) { Glue(GL::GameDone, (intptr_t)inForm, (intptr_t)&this->mCount); return keseOK; }
    int32_t mCount;                         // +0x0c
};

// the game's actions the lobby posts to the user interface: one function to call (vtable 0x84c6c4)
class EEALobbyAction : public EEAction {
public:
    EEALobbyAction(void (*inFunc)()) : mFunc(inFunc) {}
    virtual void Virtual4() { this->mFunc(); }  // +0x04 0x2972c3
    virtual void Virtual8() {}              // +0x08 (ICF-folded 0x1720c6)
    void (*mFunc)();                        // +0x0c
};

// port: EEUserInterface::ProcessActions holds the UI manager's copy lock and the world's write lock around every
// action, and the lobby runs inside one; the graphics thread presents the lobby (RTSGraphics::RenderLobby), so the run
// loop releases them while the lobby runs and takes them back, in ProcessActions' order, before the action returns
// (the locks are gluesplit.rs's LocksRelease and LocksRetake, one op per lock: R6 WON round 32)

static LobbyPlayer* EELobbyNewPlayer() { return new LobbyPlayer(EeWonModelKind::EePlayer); }
template <EeWonLobbyCtlKind K> static Component* EELobbyNewCtrl() { return new LobbyRustCtrl(K); } // a control kind's
static void EELobbyGetComponents(ComponentConfig* inConfig) { Glue(GL::GetComponents, (intptr_t)inConfig); }
static void EELobbySendConnectStatus(int inConnected) { Glue(GL::SendConnectStatus, inConnected); }

// (the lobby's texts, eeglue.rs's EeWonEeGlueText, are gluesplit.rs's but a map type's name: R6 WON GUI round 40)

// a saved game's header, options and file (EELobbyGetSavedGameInfo's and EELobbyLoadSavedGame's locals)
struct EELobbySavedGame {
    EEPSaveGameHeader mHeader;
    EEGameOptions mOptions;
    FSFileSpec mSpec;
};

static EEGameOptionsPlayer sEELobbyPlayer;
static unsigned long sEELobbyMapIndex; // OptGetMapTypeIndex's (EERMFindGenerator's index)
// the locals of the cases gluesplit.rs composes (R6 WON round 32)
static ResourceConfigTablePtr sEELobbyResources;
static GEColor sEELobbyColor;
static unsigned long sEELobbySaveLength;
static std::list<LobbyNetAddress> sEELobbyAddressList;
// a text with one reference the Rust gives back
static intptr_t HeldData(const GUIString& inText)
{
    inText.mData->AddRef();
    return (intptr_t)inText.mData.get();
}
static intptr_t FindHeldDialog(ComponentConfig* inConfig, EeWonLobbyDlgKind inKind, const char* inName, int inLine)
{
    SmartPtr<LobbyRustDialog> aPtr;
    SafeGetDialog(inConfig, aPtr, inKind, inName, "EELobbyInit.cpp", inLine);
    if (aPtr.get() != NULL) aPtr->AddRef();
    return (intptr_t)aPtr.get();
}  // the game player being made (EELobbyFillPlayers' local)

// the lobby's window and WONAPI core (the game's; eewindow.rs's functions over them, the renderer under the lock)
SmartPtr<PlatWindowManager> gEELobbyRootWindow;
SmartPtr<Window> gEELobbyPlatformWindow;
static WONAPICoreEx* gEELobbyWindowManager;
static bool gEELobbyOpen;
static bool gEELobbyShown;
// port: the lobby's screens are laid out for 1024x768 (the original switched the display mode); its surface keeps
// that size and RTSGraphics::RenderLobby shows it letterboxed in the window
static const int kEELobbySurfaceWidth = 1024;
static const int kEELobbySurfaceHeight = 768;
static unsigned long sEELobbyStartTime;
// the network game functions' locals (eegamefn.rs): the host's player, the join's strings and request, the local address
// handed out (the start's player copy is ee_game won_glue.rs's)
static EEGameOptionsPlayer sEELobbyHostMe;
static UString sEELobbyJoinAddress;
static UString sEELobbyJoinService;
static UWideString sEELobbyJoinGameName;
static UWideString sEELobbyJoinName;
static NEMessage* sEELobbyJoinRequest;
static UWideString sEELocalAddress;
void EELobbyInit();

// ---- what the game owns (EELobbyMisc.cpp's and EELobbyInterface.cpp's)

static CriticalSection gEELobbyCriticalSection;

// Enters the lobby's critical section (shared with the renderer)
void EELobbyLock() { gEELobbyCriticalSection.Enter(); }
// Leaves the lobby's critical section
void EELobbyUnlock() { gEELobbyCriticalSection.Leave(); }

// Converts a game wide string (player or map name) to a lobby GUI string
GUIString EELobbyToGUIString(const UWideString& inText) { return GUIString(StringToWString(std::string(inText), -1)); }
// Converts a lobby GUI string to a game wide string
UWideString EELobbyToWideString(const GUIString& inText) { return UWideString(WStringToString(inText, -1).c_str()); }

// Returns the saved games directory (data\Saved Games)
// port: one text made once (the original's function-local static was emptied and appended to on every call)
static const GUIString sEELobbySavedGames("data\\Saved Games\\");
const GUIString& EELobbyFn2988E9() { return sEELobbySavedGames; }

// Returns whether the game is multiplayer when the flag is set, true otherwise
bool EEIsMultiplayerGame(bool inFlag) { return inFlag ? gWorld.mLobbyOptions.mIsMultiplayer : true; }

// (EELobbyGetVersion's two statements are the game host's VersionTextNew and VersionChecksum, below: eesplit.rs,
// R6 WON round 35)

// Returns the lobby game's host address in a multiplayer lobby game, else the protocol's local address
UWideString& EEGetLocalAddress(NEProtocol* inProtocol, unsigned long inAdapter)
{
    return *reinterpret_cast<UWideString*>(Glue(GL::LocalAddress, (intptr_t)inProtocol, (intptr_t)inAdapter));
}

// Hosts the lobby game: replaces the connection with a new game server and, once the game is published, sends the
// host's own connection request; returns whether it was published

// Posts a function for the user interface thread to call
// (its statements are GlueHost's ActionNew, UiPostAction and ActionDereference: eeglue.rs, R6 WON round 35)
void EELobbyPostAction(void (*inFunc)()) { Glue(GL::PostAction, (intptr_t)inFunc); }

// port: the game window's events the lobby passes on while it owns the event loop (close, quit, size, focus,
// exposure, the keys of its main window): handled as the game window's own (EEUserInterface::HandleEvent)
static void EELobbyForwardEvent(const PlatInputEvent& inEvent) { EEUserInterface::HandleEvent(inEvent); }

// Opens the external lobby: WONAPI core, window manager, the lobby window and the lobby screen in it; then shows it
// and runs it until it is left
// port: the window manager and window are the platform backend's (WONLobbyPlatform.h): the lobby window fills the
// lobby surface (the back buffer's size), so the original's title, icon and owner window are gone
void EELobbyOpen() { Glue(GL::Open); }

// port: the lobby's frame for RTSGraphics::RenderLobby (RTSGraphics.h). The caller holds EELobbyLock, under which
// EELobbyShow and EELobbyHide change gEELobbyShown (and EELobbyClose hides before it lets the manager go), so the
// manager outlives every locked frame.
bool EELobbyLockFrame(const uint32_t*& outPixels, int& outWidth, int& outHeight, int& outPitch, int& outLogicalWidth,
                      int& outLogicalHeight, uint32_t& outSerial)
{
    if (!gEELobbyShown || gEELobbyRootWindow.get() == NULL)
        return false;
    return gEELobbyRootWindow->LockFrame(outPixels, outWidth, outHeight, outPitch, outLogicalWidth, outLogicalHeight,
                                         outSerial);
}

// port: RenderLobby's pixel scale (the lobby at the window's pixels; the caller holds EELobbyLock)
void EELobbySetPresentation(float inScale, float inLeft, float inTop, float inWidth, float inHeight)
{
    if (gEELobbyShown && gEELobbyRootWindow.get() != NULL) {
        gEELobbyRootWindow->SetPresentRect(inLeft, inTop, inWidth, inHeight);
        gEELobbyRootWindow->SetPixelScale(inScale);
    }
}

void EELobbyGetSurfaceSize(int& outWidth, int& outHeight)
{
    outWidth = kEELobbySurfaceWidth;
    outHeight = kEELobbySurfaceHeight;
}

void EELobbyUnlockFrame()
{
    if (gEELobbyRootWindow.get() != NULL)
        gEELobbyRootWindow->UnlockFrame();
}

// Shows the lobby in the game's place, keeping the cursor where it was, and suspends the game's input
// port: the lobby is drawn into the game's window (RTSGraphics::RenderLobby), so the game window stays; its input is
// suspended in both modes (the mouse leaves relative mode), the system pointer shows and the lobby gets typed text.
// inFlag asked the original to flip to the GDI surface (full screen), which has no meaning here.
void EELobbyShow(bool inFlag) { Glue(GL::Show, inFlag); }

// Starts loading the hosted game: closes it to new players, counts the humans, sends the start message with a random
// seed and saves the options as the last game's
void EELobbyStartHostedGame() { Glue(GL::StartHostedGame); }

// Joins the lobby game: makes this a client, resets the game options and connects to the host's address
void EELobbyJoinGame() { Glue(GL::JoinGame); }

// Hides the lobby and gives the game back its window, resuming input and the game's cursor
// port: the reverse of EELobbyShow: the game's pointer goes where the system pointer is, the system pointer hides
// again (the game draws its own) with its default shape; typed text stays on (the game window always takes it)
void EELobbyHide() { Glue(GL::Hide); }

// Runs Sierra Update and quits the game, or tells the player it is missing
void EELobbyRunSierraUpdate() { Glue(GL::RunSierraUpdate); }

// Pushes the game form (form 30), hooking it to return to the lobby once the game is done
void EELobbyShowGameScreen() { Glue(GL::ShowGameScreen); }

void EELobbyReturnFromGame() { Glue(GL::ReturnFromGame); }
// Asks the user interface thread to return to the lobby
void EELobbyPostReturnFromGame() { EELobbyPostAction(EELobbyReturnFromGame); }

// Closes the external lobby, its windows and its WONAPI core, and restores the game's music volume
void EELobbyClose() { Glue(GL::Close); }

bool EEIsLobbyOpen() { return gEELobbyOpen; }
bool EELobbyIsShown() { return gEELobbyShown; }
void EESetQuitFlag() { Glue(GL::SetQuitFlag); }

// Asks the user interface thread to open the external lobby
void EEStartExternalLobby() { EELobbyPostAction(EELobbyOpen); }

static intptr_t GlueHost(EeWonEeGlueOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d, intptr_t e, intptr_t)
{
    typedef EeWonEeGlueOp Op;
    EELobbySavedGame* aSave = reinterpret_cast<EELobbySavedGame*>(a);
    Graphics* g = reinterpret_cast<Graphics*>(a);
    std::vector<LobbyNetAddress>* anAddresses = reinterpret_cast<std::vector<LobbyNetAddress>*>(a);
    FSFileSpec* aFile = reinterpret_cast<FSFileSpec*>(a);
    EEGameOptions* anOptions = reinterpret_cast<EEGameOptions*>(a);
    EEGameOptionsPlayer* aPlayer = reinterpret_cast<EEGameOptionsPlayer*>(a);
    switch (inOp) {
    case Op::GameRust: return (intptr_t) reinterpret_cast<LobbyGame*>(a)->mEE;
    case Op::GameIsHost: return reinterpret_cast<LobbyGame*>(a)->GetIsHost() ? 1 : 0;
    case Op::ItemGame: return ee_won_lobby_rows_ctl_op(EeWonLobbyCtlOp::RowGame, a, 0, 0); // a game list row's (rows.rs)
    case Op::DialogRust: return (intptr_t)reinterpret_cast<LobbyRustDialog*>(a)->mLobbyDlg;
    case Op::AddRef: reinterpret_cast<RefCount*>(a)->AddRef(); return 0;
    case Op::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    case Op::SetColor: g->SetColor((unsigned long)b); return 0;
    case Op::FontHeight: return g->GetFont()->GetHeight();
    case Op::ListFontHeight: return reinterpret_cast<MultiListArea*>(a)->mFont->GetHeight();
    // the column's handlers are srvlistctl.rs's calls into this glue (LobbyNetCtrlHost.cpp's EeColumn)
    case Op::SetColumnHandlers: ee_won_lobbyctl_ee_column((int)a); return 0;
    case Op::NumMapTypes: return (intptr_t)EERMGetNumberOfGenerators();
    case Op::SetProductName: LobbySetProductName(L"EEAOC", NULL); return 0;
    case Op::ComboClear: reinterpret_cast<ComboBox*>(a)->Clear(true); return 0;
    case Op::ComboAddMapType: reinterpret_cast<ComboBox*>(a)->AddString(EELobbyToGUIString(EERMGetGeneratorDisplayName((unsigned long)b))); return 0;
    case Op::LobbyClose: EELobbyClose(); return 0;
    case Op::ResourceDestroy: ee_won_eeresource_destroy(); return 0;
    case Op::LobbyWindow: return (intptr_t)GetLobbyWindow();
    case Op::PostSendConnectStatus:
        reinterpret_cast<WindowManager*>(a)->PostEvent(NewUserEvent(EELobbySendConnectStatus, (int)b), true);
        return 0;
    case Op::SaveOpen: return aSave->mSpec.Open(1) == keseOK ? 1 : 0;
    case Op::SaveClose: aSave->mSpec.Close(); return 0;
    case Op::SaveChecksum: return (intptr_t)aSave->mHeader.mChecksum;
    case Op::SaveOptions: aSave->mOptions = aSave->mHeader.mGameOptions; return (intptr_t)&aSave->mOptions;
    case Op::SaveFree: delete aSave; return 0;
    case Op::BoxReadError:
        LobbyMessageBox(EE_LOBBY_STRING(gEELobbyInterface_LoadGameError), EE_LOBBY_STRING(gEELobbyInterface_ErrorReadingFile));
        return 0;
    case Op::BoxNotInGame: LobbyMessageBox(EE_LOBBY_STRING(gEELobbyInterface_LoadGameError), LobbyFormatString(EE_LOBBY_STRING(gEELobbyInterface_PlayerNotInGame), EELobbyStr(a)));
        return 0;
    case Op::OptionsPlayerName: return HeldData(EELobbyToGUIString(reinterpret_cast<const EEGameOptions*>(a)->mPlayers[b].mName));
    case Op::FileName: return HeldData(GUIString(WONFile(reinterpret_cast<const char*>(a)).GetFileName()));
    case Op::FileSize: return (intptr_t)WONFile(reinterpret_cast<const char*>(a)).GetSize();
    case Op::ClientPlayer: return (intptr_t)reinterpret_cast<LobbyClient*>(a)->GetPlayer().mPtr;
    case Op::DefaultOptions: return (intptr_t)&gGamePreferences.GetSettings().mGameOptions;
    case Op::OptionMapTypeName: gWorld.mLobbyOptions.mMapType = EELobbyToWideString(EELobbyStr(a)); return 0;
    case Op::OptionMapTypeGenerator: gWorld.mLobbyOptions.mMapType = EERMGetGeneratorName((unsigned long)a); return 0;
    case Op::OptionsEnd: gWorld.mLobbyOptions.mLock->WriteUnlock(); return 0;
    case Op::PlayerNew: sEELobbyPlayer = EEGameOptionsPlayer(); return 0;
    case Op::PlayerSetName: sEELobbyPlayer.mName = EELobbyToWideString(EELobbyStr(a)); return 0;
    case Op::PlayerCommit: gWorld.mLobbyOptions.mPlayers[a] = sEELobbyPlayer; return 0;
    case Op::PlayerCopyTo: *reinterpret_cast<EEGameOptionsPlayer*>(a) = sEELobbyPlayer; return 0;
    case Op::LocalHost: return (intptr_t)WONAPI::IPAddr::GetLocalHost();
    case Op::AddressesCount: return (intptr_t)anAddresses->size();
    case Op::AddressHandle: return (intptr_t)(*anAddresses)[b].mHandle;
    case Op::AddressesFree: delete anAddresses; return 0;
    case Op::SetNetworkAdapter: gNetworkAdapter = (unsigned long)a; return 0;
    case Op::FormHide: reinterpret_cast<UIForm*>(a)->GetControl((long)b)->SetDisplayMode(0); return 0;
    case Op::IsLobbyOpen: return EEIsLobbyOpen() ? 1 : 0;
    case Op::IsShown: return EELobbyIsShown() ? 1 : 0;
    case Op::PostReturnFromGame: EELobbyPostReturnFromGame(); return 0;
    case Op::LobbyRun: return LobbyRun();
    case Op::PostStartHostedGame: EELobbyPostAction(EELobbyStartHostedGame); return 0;
    case Op::ShowGameScreen: EELobbyShowGameScreen(); return 0;
    case Op::LobbySuspend: LobbySuspend(); return 0;
    case Op::Hide: EELobbyHide(); return 0;
    case Op::JoinGame: EELobbyJoinGame(); return 0;
    case Op::SierraUpdate: EELobbyRunSierraUpdate(); return 0;
    case Op::Show: EELobbyShow(true); return 0;
    case Op::GameForm: return (intptr_t)gUIManager->GetFormByID(30);
    case Op::CurrentForm: return (intptr_t)gUIManager->GetCurrentForm();
    case Op::PopForm: gUIManager->Pop(); return 0;
    case Op::LobbyResume: LobbyResume(); return 0;
    // the statements of the lobby window's functions (R6 WONLobby round 29: eewindow.rs)
    case Op::SetOpenTrue: gEELobbyOpen = true;
        return 0;
    case Op::SetOpenFalse: gEELobbyOpen = false;
        return 0;
    case Op::CoreNew: gEELobbyWindowManager = new WONAPICoreEx;
        return 0;
    case Op::CoreSetPumpThread: gEELobbyWindowManager->SetDoPumpThread(true);
        return 0;
    case Op::CoreStartup: gEELobbyWindowManager->Startup();
        return 0;
    case Op::RootNew: gEELobbyRootWindow = new PlatWindowManager;
        return 0;
    case Op::RootNoPopupWindows: gEELobbyRootWindow->SetPopupsInOwnWindow(false);
        return 0;
    case Op::RootAddJpg: JPGDecoder::Add(&gEELobbyRootWindow->mImageDecoder);
        return 0;
    case Op::RootAddPng: PNGDecoder::Add(&gEELobbyRootWindow->mImageDecoder);
        return 0;
    case Op::SecondarySurface: return (intptr_t)gRasterizer->GetSecondarySurface(gScreenIndex);
    case Op::RootSetSurfaceSize: gEELobbyRootWindow->SetSurfaceSize(kEELobbySurfaceWidth, kEELobbySurfaceHeight);
        return 0;
    case Op::RootSetEventForward: gEELobbyRootWindow->SetEventForward(EELobbyForwardEvent);
        return 0;
    case Op::WindowNew: gEELobbyPlatformWindow = CreateNativeWindow();
        return 0;
    case Op::WindowForwardKeys: static_cast<PlatGUIWindow*>(gEELobbyPlatformWindow.get())->SetForwardKeyMsgToParent(true);
        return 0;
    case Op::WindowSetStyle: gEELobbyPlatformWindow->SetStyle((long)a);
        return 0;
    case Op::WindowCreate: gEELobbyPlatformWindow->Create(WONRectangle(0, 0, 100, 100));
        return 0;
    case Op::GlueInit: EELobbyInit();
        return 0;
    case Op::ScreenHold: return (intptr_t)LobbyGetContainer()->CreateRef();
    case Op::RootLayoutScreen: gEELobbyPlatformWindow->mRoot->Fn2F6140(reinterpret_cast<Container*>(a), 3, gEELobbyPlatformWindow->mRoot.get(), 0, 0, 0, 0, 0);
        return 0;
    case Op::RootAddScreen: gEELobbyPlatformWindow->mRoot->AddChild(reinterpret_cast<Container*>(a));
        return 0;
    case Op::LobbyStart: LobbyStart();
        return 0;
    case Op::WindowExists: return gEELobbyPlatformWindow.get() != NULL;
    case Op::GameOsWindow: return (intptr_t)gGameWindow->GetOSRepresentation();
    case Op::MouseExists: return gMouse != NULL;
    case Op::MousePosition: *reinterpret_cast<GE2DPoint*>(a) = gMouse->mPosition;
        return 0;
    case Op::SurfaceWidth: return (long)reinterpret_cast<GESurface*>(a)->GetWidth();
    case Op::SurfaceHeight: return (long)reinterpret_cast<GESurface*>(a)->GetHeight();
    case Op::WindowShow: gEELobbyPlatformWindow->Show(a != 0);
        return 0;
    case Op::LobbyLock: EELobbyLock();
        return 0;
    case Op::LobbyUnlock: EELobbyUnlock();
        return 0;
    case Op::SetShown: gEELobbyShown = a != 0;
        return 0;
    case Op::KeyboardExists: return gISKeyboard != NULL;
    case Op::KeyboardSuspend: gISKeyboard->Suspend();
        return 0;
    case Op::KeyboardResume: gISKeyboard->Resume();
        return 0;
    case Op::MouseInputExists: return gISMouse != NULL;
    case Op::MouseInputSuspend: gISMouse->Suspend();
        return 0;
    case Op::MouseInputResume: gISMouse->Resume();
        return 0;
    case Op::TextInputStart: PlatTextInputStart(reinterpret_cast<PlatWindow*>(a), 0, 0, 0, 0);
        return 0;
    case Op::CursorShow: PlatCursorShow((int)a);
        return 0;
    case Op::CursorSetDefault: PlatCursorSet(NULL);
        return 0;
    case Op::ClientSize: PlatWindowGetClientSize(reinterpret_cast<PlatWindow*>(a), &reinterpret_cast<int32_t*>(b)[0], &reinterpret_cast<int32_t*>(b)[1]);
        return 0;
    case Op::MouseWarp: PlatMouseWarp(reinterpret_cast<PlatWindow*>(a), (int32_t)b, (int32_t)c);
        return 0;
    case Op::MouseGetState: PlatMouseGetState(reinterpret_cast<PlatWindow*>(a), &reinterpret_cast<int32_t*>(b)[0], &reinterpret_cast<int32_t*>(b)[1]);
        return 0;
    case Op::WindowInvalidateRoot: gEELobbyPlatformWindow->InvalidateRoot();
        return 0;
    case Op::RedrawAll: gUIManager->RedrawAll();
        return 0;
    case Op::MouseSetPosition: gMouse->SetPosition(GE2DPoint(reinterpret_cast<const float*>(a)[0], reinterpret_cast<const float*>(a)[1]));
        return 0;
    case Op::RootCloseAll: gEELobbyRootWindow->CloseAllWindows();
        return 0;
    case Op::GlueLobbyShutdown: LobbyShutdown();
        return 0;
    case Op::CoreShutdown: gEELobbyWindowManager->Shutdown();
        return 0;
    case Op::CoreDelete: delete gEELobbyWindowManager;
        return 0;
    case Op::CoreClear: gEELobbyWindowManager = NULL;
        return 0;
    case Op::WindowClear: gEELobbyPlatformWindow = NULL;
        return 0;
    case Op::RootClear: gEELobbyRootWindow = NULL;
        return 0;
    case Op::HasUiManager: return gUIManager != NULL;
    case Op::MusicVolumeRestore: gUIManager->SetMusicVolume(gGamePreferences.GetSettings().GetMusicVolume());
        return 0;
    case Op::GameDoneEventNew: return (intptr_t)new EELobbyGameDoneEvent;
    case Op::GameFormSetOpenEvent: gUIManager->GetFormByID(30)->SetFormOpenEvent(reinterpret_cast<EELobbyGameDoneEvent*>(a));
        return 0;
    case Op::EventDereference: reinterpret_cast<EELobbyGameDoneEvent*>(a)->Dereference();
        return 0;
    case Op::PushGameForm: gUIManager->Push(gUIManager->GetFormByID(30));
        return 0;
    // the statements of the network game functions (R6 WONLobby round 30: eegamefn.rs)
    case Op::HostMeNew: sEELobbyHostMe = EEGameOptionsPlayer();
        return 0;
    case Op::HostMe: return (intptr_t)&sEELobbyHostMe;
    case Op::SetPlayerNameFromClient: gPlayerName = EELobbyToWideString(static_cast<LobbyClient*>(ee_won_lobbyprv_staging_slot(1))->GetName());
        return 0;
    case Op::CommExists: return gCommunications != NULL;
    case Op::CommDelete: delete gCommunications;
        return 0;
    case Op::CommClear: gCommunications = NULL;
        return 0;
    case Op::CommIsServer: return gCommunications->IsServer() == true;
    case Op::ServerNew: gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false);
        return 0;
    case Op::ServerStartThreads: static_cast<EEServer*>(gCommunications)->StartThreads();
        return 0;
    case Op::ServerPublished: return static_cast<EEServer*>(gCommunications)->GetGameWasPublished() ? 1 : 0;
    case Op::HostRequest: gCommunications->ProcessLocalUserInput(new NEMRecord(kNetMessageClientConnectionRequest, {a != 0, gBinaryChecksum}, {gGameVersion, sEELobbyHostMe.mName}), 0xff);
        return 0;
    case Op::ClientNew: gCommunications = new EEClient;
        return 0;
    case Op::ClientStartThreads: static_cast<EEClient*>(gCommunications)->StartThreads();
        return 0;
    case Op::ClientStartThreadsDynamic: dynamic_cast<EEClient*>(gCommunications)->StartThreads();
        return 0;
    case Op::JoinSetService: sEELobbyJoinService = "EEService";
        return 0;
    case Op::JoinSetGameName: sEELobbyJoinGameName = gEmptyString;
        return 0;
    case Op::JoinSetAddress: sEELobbyJoinAddress = static_cast<LobbyGame*>(ee_won_lobbyprv_staging_slot(0))->GetAddress().GetHostString(true).c_str();
        return 0;
    case Op::JoinSetName: sEELobbyJoinName = EELobbyToWideString(static_cast<LobbyClient*>(ee_won_lobbyprv_staging_slot(1))->GetName());
        return 0;
    case Op::JoinConnect: return static_cast<NESynchronousClient*>(gCommunications)->Connect(sEELobbyJoinAddress, sEELobbyJoinService, sEELobbyJoinGameName) == 0;
    case Op::JoinRequestNew: sEELobbyJoinRequest = new NEMRecord(kNetMessageClientConnectionRequest, {a != 0, gBinaryChecksum}, {gGameVersion, sEELobbyJoinName});
        return 0;
    case Op::JoinSendStart: static_cast<NESynchronousClient*>(gCommunications)->SendStartConnectMessage(sEELobbyJoinRequest);
        return 0;
    case Op::JoinProcessRequest: gCommunications->ProcessLocalUserInput(sEELobbyJoinRequest, 0xff);
        return 0;
    case Op::OptionsReadLock: gWorld.mLobbyOptions.mLock->ReadLock();
        return 0;
    case Op::StartTimeSet: sEELobbyStartTime = TMGetTime();
        return 0;
    case Op::ServerAllowNewPlayersOff: static_cast<EEServer*>(gCommunications)->AllowNewPlayers(false);
        return 0;
    case Op::ServerSetLoadingState: static_cast<EEServer*>(gCommunications)->SetGameState(2);
        return 0;
    case Op::ServerClearLoadResponses: static_cast<EEServer*>(gCommunications)->mNumLoadResponses = false;
        return 0;
    case Op::ServerStopPing: static_cast<EEServer*>(gCommunications)->StopPing();
        return 0;
    case Op::ServerResetXfer: static_cast<EEServer*>(gCommunications)->ResetXfer();
        return 0;
    case Op::ServerSetLoadState: static_cast<EEServer*>(gCommunications)->mLoadState = true;
        return 0;
    case Op::SeedRandom: srand(TMGetTime());
        return 0;
    case Op::StartLoading: gCommunications->ProcessGuaranteedLocalUserInput(new EEMRecord(kMessageStartLoading, {(unsigned char)a, rand()}), 0xff);
        return 0;
    case Op::SetLastGameOptions: gGamePreferences.SetLastGameOptions(gWorld.mLobbyOptions);
        return 0;
    case Op::OptionsReadUnlock: gWorld.mLobbyOptions.mLock->ReadUnlock();
        return 0;
    case Op::SierraFileNew: return (intptr_t)new FSFileSpec;
    case Op::MessageNew: return (intptr_t)new UWideString;
    case Op::SierraSetVolume: aFile->SetVolume(gStartupVolume);
        return 0;
    case Op::SierraSetDirectory: aFile->SetDirectory(gStartupDirectory + UString("Sierra Update\\"));
        return 0;
    case Op::SierraSetFile: aFile->SetFile("SierraUp.exe");
        return 0;
#ifdef _WIN32   // Sierra Update is a Windows program (elsewhere the file is never opened)
    case Op::SierraOpen: return aFile->Open(1) == keseOK;
    case Op::SierraClose: aFile->Close();
        return 0;
    case Op::SierraLaunch: return (INT_PTR)ShellExecuteA(GetDesktopWindow(), "open", aFile->GetVolume() + aFile->GetDirectory() + aFile->GetFile(), NULL, aFile->GetVolume() + aFile->GetDirectory(), SW_SHOWNORMAL) > 32;
#endif
    case Op::HasUserInterface: return gUserInterface != NULL;
    case Op::PostQuit: gUserInterface->GetThread()->Post(0x12, NULL, NULL, false);
        return 0;
    case Op::SierraFailMessage: gResource->GetString(IDS_UNABLE_TO_LAUNCH_UPDATE_UTILITY, *reinterpret_cast<UWideString*>(a));
        return 0;
    case Op::MessageShow: gUIManager->DisplayMessage(*reinterpret_cast<UWideString*>(a), true, NULL, 0, true);
        return 0;
    case Op::MessageFree: delete reinterpret_cast<UWideString*>(a);
        return 0;
    case Op::SierraFileFree: delete aFile;
        return 0;
    case Op::IsMultiplayerGame: return EEIsMultiplayerGame(true) ? 1 : 0;
    case Op::ProtocolLocalAddress: return (intptr_t)&reinterpret_cast<NEProtocol*>(a)->GetLocalAddress((unsigned long)b);
    case Op::GameAddressSet: sEELocalAddress = reinterpret_cast<LobbyGame*>(a)->GetAddress().GetHostString(true).c_str();
        return 0;
    case Op::GameAddressRef: return (intptr_t)&sEELocalAddress;
    // the statements of the cases gluesplit.rs composes (R6 WON round 32)
    case Op::MapTypeTextHeld: return HeldData(EELobbyToGUIString(EERMGetGeneratorDisplayName((unsigned long)a)));
    case Op::GfxTextWidthHeld: return g->GetFont()->GetStringWidth(GUIString(reinterpret_cast<GUIStringData*>(b)), 0, reinterpret_cast<GUIStringData*>(b)->mLength);
    case Op::FactoryGame: LobbyGame::SetGameFactory(EELobbyNewGame); return 0;
    case Op::FactoryPlayer: LobbyPlayer::SetPlayerFactory(EELobbyNewPlayer); return 0;
    case Op::ResInit: sEELobbyResources = new ResourceConfigTable; sEELobbyResources->RegisterGlueResourceFunc(EELobbyResource_Load); return 0;
    case Op::ResAllocGameOptions: sEELobbyResources->AddAllocator("GameOptionsCtrl", NewConfigOf<ContainerConfig>, EELobbyNewCtrl<EeWonLobbyCtlKind::GameOptions>); return 0;
    case Op::ResAllocPlayerOptions: sEELobbyResources->AddAllocator("PlayerOptionsCtrl", NewConfigOf<ContainerConfig>, EELobbyNewCtrl<EeWonLobbyCtlKind::PlayerOptions>); return 0;
    case Op::ResAllocColorButton: sEELobbyResources->AddAllocator("EELobbyColorButton", NewConfigOf<EeWonCfgKind::Button>, NewComponentOf<EELobbyColorButton>); return 0;
    case Op::ResAllocFileDialog: sEELobbyResources->AddAllocator("EELobbyFileDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::File>); return 0;
    case Op::ResAllocConnectDialog: sEELobbyResources->AddAllocator("EELobbyConnectDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::Connect>); return 0;
    // EELobbyAddResources: the LobbyGlobal section with the lobby music
    case Op::ResAddMusic: sEELobbyResources->AddConfig("LobbyGlobal", NULL)->AddSound("LobbyMusic", (Sound*)ee_won_eesound_music()); return 0;
    case Op::ResAddLoader: LobbyAddComponentLoader(sEELobbyResources.mPtr, EELobbyGetComponents); return 0;
    case Op::ResDone: sEELobbyResources = NULL; return 0;
    case Op::PlayerColorGet: sEELobbyColor = EEGetPlayerColor((long)a); return 0;
    case Op::PlayerColorRed: *reinterpret_cast<float*>(a) = sEELobbyColor.GetRed(); return 0;
    case Op::PlayerColorGreen: *reinterpret_cast<float*>(a) = sEELobbyColor.GetGreen(); return 0;
    case Op::PlayerColorBlue: *reinterpret_cast<float*>(a) = sEELobbyColor.GetBlue(); return 0;
    case Op::FindConnectDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::Connect, "EELobbyConnectDialog", 329);
    case Op::FindFileDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::File, "EELobbyFileDialog", 328);
    case Op::SaveAlloc: return (intptr_t)new EELobbySavedGame;
    case Op::SaveSetFile: aSave->mSpec.SetFile(reinterpret_cast<const char*>(b)); return 0;
    case Op::SaveLengthClear: sEELobbySaveLength = 0; return 0;
    case Op::SaveGetLength: aSave->mSpec.GetLength(sEELobbySaveLength); return 0;
    case Op::SaveLengthValue: return (intptr_t)sEELobbySaveLength;
    case Op::SaveSetMajor: aSave->mHeader.SetMajorVersion(kSaveGameMajorVersion); return 0;
    case Op::SaveSetMinor: aSave->mHeader.SetMinorVersion(kSaveGameMinorVersion); return 0;
    case Op::SaveLoadFile: return aSave->mHeader.LoadFromFile(aSave->mSpec) == keseOK ? 1 : 0;
    case Op::OptionsWriteLock: gWorld.mLobbyOptions.mLock->WriteLock(); return 0;
    case Op::OptionsCopyLobby: gWorld.mLobbyOptions = gLobbyGameOptions; return 0;
    case Op::AddressListFill: LobbyGetNetAddresses(sEELobbyAddressList, false); return 0;
    case Op::AddressVectorNew: return (intptr_t)new std::vector<LobbyNetAddress>(sEELobbyAddressList.begin(), sEELobbyAddressList.end());
    case Op::AddressListClear: sEELobbyAddressList.clear(); return 0;
    case Op::WorldWriteUnlock: gWorld.mLock->WriteUnlock(); return 0;
    case Op::UiUnlockCopy: gUIManager->UnlockUIForCopyData(); return 0;
    case Op::UiLockCopy: gUIManager->LockUIForCopyData(); return 0;
    case Op::WorldWriteLock: gWorld.mLock->WriteLock(); return 0;
    // StringUnits' (gluesplit.rs composes it, R6 WON round 33)
    case Op::ActionNew: return (intptr_t) new EEALobbyAction(reinterpret_cast<void (*)()>(a));
    case Op::UiPostAction: gUserInterface->PostAction(reinterpret_cast<EEALobbyAction*>(a)); return 0;
    case Op::ActionDereference: reinterpret_cast<EEALobbyAction*>(a)->Dereference(); return 0;
    case Op::BoxDissolved: LobbyMessageBox(LOBBY_STRING(RoutingLogic_GameDissolvedTitle_String), LOBBY_STRING(RoutingLogic_GameDissolvedDetails_String)); return 0;
    // the fields of the options and players (gluesplit.rs maps the field to its op, R6 WON round 35; the plain
    // fields' ops are ee_game won_glue.rs's on the records since round 41)
    case Op::MapIndexClear: sEELobbyMapIndex = 0; return 0;
    case Op::OptGetMapTypeIndex: EERMFindGenerator(anOptions->mMapType, sEELobbyMapIndex); return (long)sEELobbyMapIndex;
    case Op::OptionsPlayerAt: return (intptr_t)&anOptions->mPlayers[b];
    case Op::PlayerRecord: return (intptr_t)static_cast<EeAppOptionsPlayerFields*>(&sEELobbyPlayer); // (won_glue.rs reads and writes it)
    case Op::PlayerGetNameEmpty: return aPlayer->mName == "" ? 1 : 0;
    }
    return 0;
}

// the host from the start: EELobbyOpen's statements are the Rust's before EELobbyInit sets it again (R6 WONLobby round 29)
[[maybe_unused]] static const bool sGlueHostSet = (ee_app_won_glue_set_game_host(GlueHost), true);

// ---- the entry points (EELobbyInit.cpp's and EELobbyMisc.cpp's; the Rust's)

// Sets the lobby up for Empire Earth: the server list's epoch and map type columns, the factories, the game's
// components, resources, epoch and map type options, player colours and the product name
void EELobbyInit()
{
    ee_app_won_glue_set_game_host(GlueHost);
    Glue(GL::Init);
}
void EELobbyShutdown() { Glue(GL::Shutdown); }
LobbyRustDialog* EELobbyGetFileDialog() { return reinterpret_cast<LobbyRustDialog*>(Glue(GL::FileDialog)); }
void EELobbyPostConnectStatus(bool inConnected) { Glue(GL::PostConnectStatus, inConnected); }
bool EELobbyLoadSavedGame(const char* inFile) { return Glue(GL::LoadSavedGame, (intptr_t)inFile) != 0; }
void EELobbyFillMapTypeCombo(ComboBox* inCombo) { Glue(GL::FillMapTypeCombo, (intptr_t)inCombo); }

// ---- EELobbyGameHost.cpp (merged here in WON lobby/net 43; the cases on Rust objects are eegame.rs game_rust_op's):
// the EE lobby game's shell and host. EELobbyGame and its player slots are one Rust object (eegame.rs); each op is
// the original's statements on a buffer, a client, the file transfer, the lobby or a global, with no decision. A read
// keeps the ReadBufferException it threw (WON_GUARDED) for the shell to rethrow.

// ---- the saved game's transfer (ee_won eexfer.rs): the shell, a completion running a callback on the window
// thread (LobbyCompletion's), the host

static intptr_t EELobbyTransferHost(void* inObj, EeWonEeXferOp inOp, intptr_t a, intptr_t b, intptr_t c);

// LobbyCompletion<EELobbyFileTransfer>: the callback runs on the window thread, the transfer held
class EELobbyTransferCompletion : public LobbyCompletionBase {
public:
    EELobbyTransferCompletion(EELobbyFileTransfer* inTransfer, EeWonEeXferCall inCall)
        : mTransfer(inTransfer), mCall(inCall) {}
    virtual void Run(AsyncOp* inOp) { ee_won_eexfer_call(this->mTransfer->mRust, this->mCall, (intptr_t)inOp, 0); }
    SmartPtr<EELobbyFileTransfer> mTransfer;
    EeWonEeXferCall mCall;
};

EELobbyFileTransfer::EELobbyFileTransfer() : mRust(ee_won_eexfer_new(this, EELobbyTransferHost)) {}
EELobbyFileTransfer::~EELobbyFileTransfer() { ee_won_eexfer_free(this->mRust); }

static intptr_t EELobbyTransferHost(void* inObj, EeWonEeXferOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonEeXferOp Op;
    EELobbyFileTransfer* aTransfer = static_cast<EELobbyFileTransfer*>(inObj);
    AsyncOp* anOp = reinterpret_cast<AsyncOp*>(a);
    QueueSocket* aSocket = static_cast<QueueSocket*>(reinterpret_cast<AsyncSocket*>(a));
    switch (inOp) {
    case Op::SavedGameInfo: Glue(GL::SavedGameInfo, a, b, c); return 0;
    case Op::Time: return (intptr_t)(uint32_t)(unsigned long)PlatTimeMilliseconds64();
    case Op::GameProgress:
        reinterpret_cast<LobbyGame*>(a)->EE(EeWonEeGameCall::UpdateTransferProgress, (int)b, (int)c);
        return 0;
    case Op::Bind: return aSocket->Fn2B0D90((unsigned short)b, 0);
    case Op::HostValid: return aTransfer->mHost.IsValid() ? 1 : 0;
    case Op::Open: return (intptr_t)PlatFOpen(reinterpret_cast<const char*>(a), "rb");
    case Op::Read: return (intptr_t)fread(reinterpret_cast<void*>(b), 1, (size_t)c, reinterpret_cast<FILE*>(a));
    case Op::Close: fclose(reinterpret_cast<FILE*>(a)); return 0;
    // R6 WON round 34: the statements of the compound cases eesplit.rs composes (the sockets, the completions, the
    // receive op and the queued ops)
    case Op::NewQueueSocket: return (intptr_t) static_cast<AsyncSocket*>(new QueueSocket(0));
    case Op::SetRepeatCompletion: aSocket->SetRepeatCompletion(new EELobbyTransferCompletion(aTransfer, (EeWonEeXferCall)b)); return 0;
    case Op::SetRepeatAccept: aSocket->SetRepeatOp(new SocketOp(EeWonCoreSocketOp::Accept)); return 0;
    case Op::SetCloseCompletion: aSocket->SetCloseCompletion(new EELobbyTransferCompletion(aTransfer, (EeWonEeXferCall)b)); return 0;
    case Op::OpSetCompletion: anOp->SetCompletion(new EELobbyTransferCompletion(aTransfer, (EeWonEeXferCall)b)); return 0;
    case Op::OpSetFilePath: static_cast<SocketOp*>(anOp)->SetFilePath(std::string(reinterpret_cast<const char*>(b), (size_t)c)); return 0;
    case Op::OpSetProgress: static_cast<SocketOp*>(anOp)->SetProgressCompletion(new EELobbyTransferCompletion(aTransfer, EeWonEeXferCall::OnProgress), 10000); return 0;
    case Op::QueueConnect: aSocket->QueueOp(new SocketOp(EeWonCoreSocketOp::Connect, NULL, NULL, aTransfer->mHost.GetValue()), -1); return 0;
    case Op::QueueOpOn: aSocket->QueueOp(static_cast<SocketOp*>(reinterpret_cast<AsyncOp*>(b)), -1); return 0;
    }
    return 0;
}

typedef EeWonEeGameCall GC;

// EELobbyGame's notifications to the lobby's controls: a player slot (type 100063) or a game option (100062)
// changed, its number in the event's Value (the original's EELobbySyncPlayerEvent / EELobbySyncOptionEvent, mParam
// +0x20; Rust events since R6 WON lobby and network round 37, lobbyevt.rs)
static LobbyEvent* EELobbySyncEvent(int inType, LobbyEvtKind inKind, int inValue)
{
    const intptr_t aArgs[] = {inValue};
    return LobbyEvtNew(inType, inKind, aArgs);
}

static intptr_t EELobbyGameHost(void* inGame, EeWonEeGameOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d);


// ---- the shell (R6 WON lobby and network round 37: EELobbyGame folded into LobbyGame, whose hooks are the Rust
// game's when it holds one)

// the EE factory's game: every game option 0, its eight slots (the Rust game's) and no saved game file here
LobbyGame* WONAPI::EELobbyNewGame() { return new LobbyGame(EELobbyGameHost); }

// ---- the host

// a message's text as a new GUIStringData with one reference (ReadWString's; a short buffer throws)
static GUIStringData* ReadText(ReadBuffer* inBuffer)
{
    std::wstring aText;
    inBuffer->ReadWString(aText, 2);
    GUIStringData* aData = NewGUIStringData(aText);
    aData->AddRef();
    return aData;
}

static intptr_t EELobbyGameHost(void* inGame, EeWonEeGameOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonEeGameOp Op;
    LobbyGame* aGame = static_cast<LobbyGame*>(inGame);
    WriteBuffer* aWrite = reinterpret_cast<WriteBuffer*>(a);
    LobbyClient* aClient = reinterpret_cast<LobbyClient*>(a);
    EELobbyFileTransfer* aTransfer = reinterpret_cast<EELobbyFileTransfer*>(a);
    switch (inOp) {
    // the references (also the Rust game's own answer; this one when the game is not the model's)
    case Op::AddRef: reinterpret_cast<RefCount*>(a)->AddRef(); return 0;
    case Op::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    // a read past the message's end: the exception kept (WonGuard), kWonThrown answered, the shell rethrows it
    case Op::ReadByte: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadByte());
    case Op::ReadShort: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadShort());
    case Op::ReadBool: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadBool() ? 1 : 0);
    case Op::ReadLong: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadLong());
    case Op::ReadWString: return WON_GUARDED(ReadText(reinterpret_cast<ReadBuffer*>(a)));
    case Op::NewBuffer: return (intptr_t) new WriteBuffer(0, true);
    case Op::BroadcastToGame: LobbyBroadcastToGame(aWrite->ToByteBuffer(true).get()); return 0;
    case Op::SendToCaptain: LobbySendToCaptain(aWrite->ToByteBuffer(true).get()); return 0;
    case Op::SendToClient: LobbySendToClient(reinterpret_cast<LobbyClient*>(b), aWrite->ToByteBuffer(true).get()); return 0;
    case Op::FreeBuffer: delete aWrite; return 0;
    case Op::SyncPlayer: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncPlayer, LobbyEvtKind::EELobbySyncPlayer, (int)a), true); return 0;
    case Op::SyncOption: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncOption, LobbyEvtKind::EELobbySyncOption, (int)a), true); return 0;
    case Op::TeamChanged: LobbyBroadcastEvent(PlayerTeamChangedEvent(aClient, b != 0), true); return 0;
    case Op::LobbyEvent: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case Op::SameTeamBox: LobbyMessageBox(EE_LOBBY_STRING(gEELobbyGame_StartGameError), EE_LOBBY_STRING(gEELobbyGame_EveryoneOnSameTeam)); return 0;
    case Op::NumMapTypes: return (intptr_t)EERMGetNumberOfGenerators();
    // EELobbyGetVersion's statements (eesplit.rs composes Version, R6 WON round 35): the text EELobbyToGUIString makes
    case Op::VersionTextNew: return (intptr_t) NewGUIStringData(StringToWString(std::string(gGameVersion), -1));
    case Op::VersionChecksum: return (intptr_t)gBinaryChecksum;
    case Op::TransferNew: return (intptr_t) new EELobbyFileTransfer;
    // the transfer's statements eesplit.rs composes
    case Op::TransferRust: return (intptr_t)aTransfer->mRust;
    case Op::TransferHostFromGame: aTransfer->mHost = aGame->GetAddress(); return 0;
    case Op::TransferHostSetPort: aTransfer->mHost.SetPort((unsigned short)b); return 0;
    }
    return 0;
}
