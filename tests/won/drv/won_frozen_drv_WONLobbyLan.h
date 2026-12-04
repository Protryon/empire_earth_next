// LAN and direct-connect play: LobbyLanClient (Rust-made since R6 WON round 56) and LanLogic dialog slots.
#ifndef EE_WONAPI_WONLOBBYLAN_H
#define EE_WONAPI_WONLOBBYLAN_H
#include "ee/wonapi/WONLobbyLogic.h"
#include "ee/wonapi/WONLobbyModel.h"
namespace WONAPI {
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyLan.h"
#endif
enum { kLanDirectConnect, kLanName, kLanPort, kLanPassword }; // mDialog: 0x40 .. 0x4c
}
#endif
