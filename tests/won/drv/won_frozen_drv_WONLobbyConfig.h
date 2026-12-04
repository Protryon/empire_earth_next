// WONLobby configuration: ConfigParser (opaque; drivers keep class) and WONLobbyPrv (Rust-owned in gameprv.rs since
// R6 WON round 56; drivers keep frozen class under EE_WON_DRIVER).
#ifndef EE_WONAPI_WONLOBBYCONFIG_H
#define EE_WONAPI_WONLOBBYCONFIG_H
#include "rust/won_net/config.h"
#include "rust/won_net/cfgparser.h"
#include "rust/won_net/regkey.h"
#include "ee/wonapi/WONDriver.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyLogic.h"
namespace WONAPI {
class ConfigParser;
#include EE_WON_DRV(Config_Parser)
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyConfig.h"
#endif
#include EE_WON_DRV(Config_HostFn)
}
#endif
