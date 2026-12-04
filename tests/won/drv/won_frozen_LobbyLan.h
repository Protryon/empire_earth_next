// Frozen C++ LobbyLanClient for tests/won drivers (R6 WON round 56). Included by WONLobbyLan.h under EE_WON_DRIVER.
class LobbyLanClient : public LobbyClient {
public:
    LobbyLanClient() : mSocket(NULL) {}
    RefCount* mSocket;
};
