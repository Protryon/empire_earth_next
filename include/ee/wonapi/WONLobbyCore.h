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
inline Container* LobbyGetContainer() { return (Container*)ee_won_lobby_get_container(); }
}
#endif
#endif
