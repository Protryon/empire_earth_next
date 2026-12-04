// WONLobby data model: friends, groups, servers and game lists (Rust-made since R6 WON round 56; WONLobbyModelObj.h).
#ifndef EE_WONAPI_WONLOBBYMODEL_H
#define EE_WONAPI_WONLOBBYMODEL_H
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_lobby/dirread.h"
namespace WONAPI {
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyModel.h"
#endif
}
#endif
