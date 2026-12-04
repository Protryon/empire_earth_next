// WONLobby dialogs and popup menus (Rust-made since R6 WON round 52).
#ifndef EE_WONAPI_WONLOBBYDIALOGS_H
#define EE_WONAPI_WONLOBBYDIALOGS_H
#include "ee/wonapi/WONDriver.h"
#include "rust/won_lobby/lobbydlg.h"
#include "rust/won_lobby/lobbypopup.h"
#include "rust/won_net/routeop.h"
#include "rust/won_gui/cfgkind.h"
namespace WONAPI {
WON_MODEL_FWD(LobbyGame);
WON_MODEL_FWD(LobbyClient);
WON_MODEL_FWD(LobbyFriend);
inline intptr_t LobbyDlgCall(Component* d, EeWonLobbyDlgCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0)
{ return ee_won_lobbydlg_call(ee_won_lobbydlg_of(d), c, a, b, cc); }
#ifdef EE_WON_DRIVER
Component* LobbyNewDialog(EeWonLobbyDlgKind inKind);
inline void SafeGetDialog(ComponentConfig* inConfig, SmartPtr<Component>& outPtr, EeWonLobbyDlgKind k,
                          const char* inName, const char* inFile, int inLine)
{
    Component* d = ComponentConfigGet(inConfig, inName);
    EeWonLobbyDlg* r = ee_won_lobbydlg_of(d);
    if (r == NULL || ee_won_lobbydlg_kind(r) != k) { ComponentConfigMissing(inName, inFile, inLine); d = NULL; }
    outPtr = d;
}
#endif
}
#endif
