// The lobby screens' controls in Rust (R6 WONLobby round 4): every control kind (GameBrowserCtrl, GameStagingCtrl,
// LobbyOptionsCtrl, GameUserListCtrl, ChatCtrl, RoomLabelCtrl, ServerListCtrl, LoginScreen, LoginHelpCtrl, MOTDCtrl,
// ...) is one ee_won lobbyctl.rs object. Since R6 WON round 52 the shell LobbyRustCtrl and its subclasses are gone: a
// control is a Rust-made Container (or Dialog: QuickPlayCtrl, LoginCtrl) holding its object and its layer
// (InitComponent, HandleComponentEvent, the browsers' Paint, the game list's TimerEvent; lobbyctl.rs
// ee_won_lobbyctl_make). The host is WONLobbyPrv.cpp's LobbyCtrlHost.
#ifndef EE_WONAPI_WONLOBBYRUSTCTRL_H
#define EE_WONAPI_WONLOBBYRUSTCTRL_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_lobby/lobbyctl.h"
#include "rust/won_lobby/srvlistctl.h"
#include "rust/won_lobby/netctl.h"
namespace WONAPI {
// a new control of the kind (WONLobbyPrv.cpp; no reference yet)
Component* LobbyNewCtrl(EeWonLobbyCtlKind inKind);
// a call on the control c's Rust object (c a lobby control)
inline intptr_t LobbyCtlCall(Component* c, EeWonLobbyCtlCall k, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0)
{ return ee_won_lobbyctl_call(ee_won_lobbyctl_of(c, UINT32_MAX), k, a, b, cc); }
}
#endif
