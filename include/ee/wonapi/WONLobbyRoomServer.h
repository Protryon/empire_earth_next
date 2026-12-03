// The lobby's screens as the C++ sees them: the lobby container (the login, Internet and LAN screens' switch;
// ee_won_lobby lobbyscreens.rs) and the root screen (the Internet or LAN screen with its tabs; rootscreen.rs). Both
// are Rust-made Containers since R6 WON round 55; these are their views.
#ifndef EE_WONAPI_WONLOBBYROOMSERVER_H
#define EE_WONAPI_WONLOBBYROOMSERVER_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyRustCtrl.h"
#include "rust/won_lobby/lobbyscreens.h"
#include "rust/won_lobby/rootscreen.h"
namespace WONAPI {
class RootScreen : public Container {
public:
    RootScreen() = delete;
    void ShowLobbyTab() { ee_won_rootscreen_made_call(this, EeWonRootScreenCall::ShowLobbyTab, 0); }
};
class LobbyContainer : public Container {
public:
    LobbyContainer() = delete;
    intptr_t SC(EeWonLobbyScreensCall c, intptr_t a = 0) { return ee_won_lobbyscreens_game_call(this, c, a); }
    void ShowInternetScreen() { this->SC(EeWonLobbyScreensCall::ShowInternet); }
    void ShowLanScreen() { this->SC(EeWonLobbyScreensCall::ShowLan); }
    void ShowLoginScreen() { this->SC(EeWonLobbyScreensCall::ShowLogin); }
    bool OnInternetScreen() { return this->SC(EeWonLobbyScreensCall::OnInternet) != 0; }
    bool OnLanScreen() { return this->SC(EeWonLobbyScreensCall::OnLan) != 0; }
    bool OnLoginScreen() { return this->SC(EeWonLobbyScreensCall::OnLogin) != 0; }
    int GetGameScreenType() { return (int)this->SC(EeWonLobbyScreensCall::GameScreenType); }
    // the screens (borrowed; NULL before InitComponent; the login screen a control)
    Component* Login() { return (Component*)this->SC(EeWonLobbyScreensCall::Screen, 0); }
    RootScreen* Internet() { return (RootScreen*)this->SC(EeWonLobbyScreensCall::Screen, 1); }
    RootScreen* Lan() { return (RootScreen*)this->SC(EeWonLobbyScreensCall::Screen, 2); }
};
}
#endif
