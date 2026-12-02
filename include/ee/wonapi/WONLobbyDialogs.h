// WONLobby dialogs and popup menus.
#ifndef EE_WONAPI_WONLOBBYDIALOGS_H
#define EE_WONAPI_WONLOBBYDIALOGS_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_lobby/lobbydlg.h"
#include "rust/won_lobby/lobbypopup.h"
#include "rust/won_lobby/scrolltext.h"
#include "rust/won_net/routeop.h"
#include "rust/won_gui/cfgkind.h"
namespace WONAPI {
class LobbyGame;
class LobbyClient;
// The lobby's dialogs (R6 WONLobby rounds 1-3): LanName, Password, AddFriend, DirectConnect, LanPort, CreateRoom,
// CreateGame, AdminAction, Status, OkCancel, Room, Tou, BadUser, ChooseAdapter and Credits are one Rust object each
// (ee_won lobbydlg.rs: the controls held, the scalars, every method). Since R6 WON round 52 a lobby dialog is a
// Rust-made Dialog with that object and its layer (lobbydlg.rs ee_won_lobbydlg_make: the C++ LobbyRustDialog shell
// gone); the C++ calls its object by the component. The host is WONLobbyPrv.cpp's LobbyDialogHost.
Component* LobbyNewDialog(EeWonLobbyDlgKind inKind);
template <EeWonLobbyDlgKind K> Component* NewLobbyDialog() { return LobbyNewDialog(K); }
// a lobby dialog's call (its Rust object's)
inline intptr_t LobbyDlgCall(Component* d, EeWonLobbyDlgCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0)
{ return ee_won_lobbydlg_call(ee_won_lobbydlg_of(d), c, a, b, cc); }
// SafeGetComponent of a lobby dialog: the named component must be one of kind k
inline void SafeGetDialog(ComponentConfig* inConfig, SmartPtr<Component>& outPtr, EeWonLobbyDlgKind k,
                          const char* inName, const char* inFile, int inLine)
{
    Component* d = ComponentConfigGet(inConfig, inName);
    EeWonLobbyDlg* r = ee_won_lobbydlg_of(d);
    if (r == NULL || ee_won_lobbydlg_kind(r) != k) { ComponentConfigMissing(inName, inFile, inLine); d = NULL; }
    outPtr = d;
}
// Credits (R6 WONLobby round 3): ScrollingTextComponent's lines (each a GUIString copy and its colour), scroll clock,
// paint and fades are ee_won scrolltext.rs (its host is in CreditsDialog.cpp); CreditsDialog is the lobby dialog kind
// Credits (its two buttons, the scrolling text it holds and places, AddLine's widening).
class ScrollingTextComponent : public Component {
public:
    ScrollingTextComponent();
    virtual ~ScrollingTextComponent();
    void Paint(Graphics& inGraphics) { this->SCall(EeWonScrollTextCall::Paint, (intptr_t)&inGraphics); }
    bool TimerEvent(int inDelta) { return this->SCall(EeWonScrollTextCall::Timer, inDelta) != 0; }
    #include EE_WON_DRV(Dialogs_ScrollingTextComponent) // the drivers' members
    void Reset() { this->SCall(EeWonScrollTextCall::Reset); }
    void AddLine(const GUIString& inText, unsigned long inColor)
    {
        this->SCall(EeWonScrollTextCall::AddLine, (intptr_t)&inText, (intptr_t)(uint32_t)inColor);
    }
    EeWonScrollText* mScroll;
private:
    intptr_t SCall(EeWonScrollTextCall c, intptr_t a = 0, intptr_t b = 0) { return ee_won_scrolltext_call(this->mScroll, c, a, b); }
    EE_WON_COMP_HOOKS(ScrollingTextComponent, EE_WCH_Paint EE_WCH_TimerEvent)
};
class LobbyGame;

class LobbyClient;
class LobbyFriend;
// The options popups (R6 WONLobby round 3): ClientOptionsPopup, GameOptionsPopup and FriendOptionsPopup are one Rust
// object each (ee_won lobbypopup.rs: the menu, the subject and the room flags held, Init's rules, the click's action),
// on a Rust-made Container since R6 WON round 52 (lobbypopup.rs ee_won_lobbypopup_make: the C++ LobbyRustPopup shell
// gone). The host is WONLobbyPrv.cpp's LobbyPopupHost.
// the options popups (ClientOptionsPopup, GameOptionsPopup, FriendOptionsPopup until WON round 22: Init forwards):
// a new popup of kind k, its Init(a, b, c) and LobbyOpenPopup as a standard popup
void LobbyOpenRustPopup(EeWonLobbyPopupKind k, intptr_t a, intptr_t b = 0, intptr_t c = 0);

}
#endif
