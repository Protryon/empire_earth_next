#ifndef EE_WONAPI_WONLOBBYSCREENS_H
#define EE_WONAPI_WONLOBBYSCREENS_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyRustCtrl.h"
#include "rust/won_lobby/lobbyscreens.h"
namespace WONAPI {
class JoinedRoomEvent;
class LeftRoomEvent;
class ClientChangedEvent;
// (UserListCtrl, QuickPlayCtrl, GameUserListCtrl and UpdateAccountCtrl are their shells made with their kinds)
// GameBrowserCtrl (the help and news browser tabs: its home location lobbyctl.rs's), LoginScreen and its panels,
// LoginHelpCtrl and MOTDCtrl are lobbyctl.rs controls with no C++ class (R6 WON round 52: WONLobbyRustCtrl.h).

// LobbyContainer (0x94 bytes): switches between the login, internet and LAN screens. Since R6 WON lobby/net round 40
// its three screens (mInternetScreen +0x88, mLanScreen +0x8c, mLoginScreen +0x90) and every method are ee_won_lobby
// lobbyscreens.rs's (the host in WONLobbyPrv.cpp). RootScreen is only forward-declared here (WONLobbyRoomServer.h
// includes this header).
class RootScreen;
class LobbyContainer : public ScreenContainer {
public:
    virtual ~LobbyContainer() { this->SC(EeWonLobbyScreensCall::Drop); }
    void InitComponent(ComponentInit&);
    intptr_t SC(EeWonLobbyScreensCall c, intptr_t a = 0);
    void ShowInternetScreen() { this->SC(EeWonLobbyScreensCall::ShowInternet); }
    void ShowLanScreen() { this->SC(EeWonLobbyScreensCall::ShowLan); }
    void ShowLoginScreen() { this->SC(EeWonLobbyScreensCall::ShowLogin); }
    bool OnInternetScreen() { return this->SC(EeWonLobbyScreensCall::OnInternet) != 0; }
    bool OnLanScreen() { return this->SC(EeWonLobbyScreensCall::OnLan) != 0; }
    bool OnLoginScreen() { return this->SC(EeWonLobbyScreensCall::OnLogin) != 0; }
    int GetGameScreenType() { return (int)this->SC(EeWonLobbyScreensCall::GameScreenType); }
    Component* Login(); // the screens (borrowed; NULL before InitComponent; the login screen a control)
    RootScreen* Internet();
    RootScreen* Lan();
    EE_WON_COMP_HOOKS(LobbyContainer, EE_WCH_InitComponent)
};

}
#endif
