// Lobby resource slots bound to Rust (ee_won_lobby::resource).
#ifndef EE_WONAPI_WONLOBBYRESOURCEGLOBALS_H
#define EE_WONAPI_WONLOBBYRESOURCEGLOBALS_H
#include "ee/wonapi/WONLobbyResource.h"
#include "rust/won_lobby/resource.h"

struct LobbyResourceSlot {
    WONAPI::GUIString mString;
    WONAPI::SmartPtr<WONAPI::Image> mImage;
    WONAPI::SmartPtr<WONAPI::Sound> mSound;
};
extern LobbyResourceSlot gLobbyResources[];
static_assert(sizeof(WONAPI::GUIString) == sizeof(void*), "resource.rs string_data");
inline const bool gLobbyResourcesBound = (ee_won_lobbyres_bind(gLobbyResources, sizeof(LobbyResourceSlot)), true);
#ifdef EE_WON_DRIVER
#define LOBBY_STRING(theName) (gLobbyResources[(int)EeWonLobbyRes::theName].mString)
#define LOBBY_IMAGE(theName) (gLobbyResources[(int)EeWonLobbyRes::theName].mImage)
#define LOBBY_SOUND(theName) (gLobbyResources[(int)EeWonLobbyRes::theName].mSound)
#include "rust/won_lobby/lobbyids.h"
typedef int LobbyResourceId;
#endif

#endif
