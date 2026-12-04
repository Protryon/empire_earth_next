#include "rust/game/won_glue.h"
static intptr_t WonFrontHost(EeWonFrontOp inOp, intptr_t a, intptr_t b, intptr_t c) { return ee_app_won_front_host((uint32_t)inOp, a, b, c); }
#ifdef EE_EESERVER_H
static void WonLobbyServerNew()
{
    gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false);
}
[[maybe_unused]] static const bool sWonLobbyGameInit = (ee_app_won_glue_init(WonLobbyServerNew), true);
#endif
