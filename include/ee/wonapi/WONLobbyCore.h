// WONLobby global entry points for the game build (full header frozen in tests/won/drv/won_frozen_drv_WONLobbyCore.h).
#ifndef EE_WONAPI_WONLOBBYCORE_H
#define EE_WONAPI_WONLOBBYCORE_H
#ifdef EE_WON_DRIVER
#include "won_frozen_drv_WONLobbyCore.h"
#else
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_lobby/gameprv.h"
namespace WONAPI {
inline bool LobbyOnLoginScreen() { return ee_won_lobby_on_login_screen(); }
inline bool LobbyOnLanScreen() { return ee_won_lobby_on_lan_screen(); }
inline int LobbyGetGameScreenType() { return ee_won_lobby_game_screen_type(); }
inline Window* LobbyGetRootWindow() { return (Window*)ee_won_lobby_root_window(); }
inline Container* LobbyGetContainer() { return (Container*)ee_won_lobby_get_container(); }
inline WindowManager* GetLobbyWindow() { return WindowManager::GetDefaultWindowManager(); }
}
#endif
#endif
