// the members only the drivers use, cut from ee/wonapi/WONLobbyModel.h's LobbyGameList (R6 WON GUI round 40):
// included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    bool RemoveStaleGames(long inMaxAge) { return this->M(LobbyMC::GameListRemoveStale, inMaxAge, (intptr_t)time(NULL)) != 0; }
    LobbyGame* Next() { return (LobbyGame*)this->M(LobbyMC::GameListNext); } // NULL at the end, where the original read past it
