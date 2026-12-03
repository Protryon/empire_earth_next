// the members only the drivers use, cut from ee/wonapi/WONLobbyStretchImage.h's StretchCenterImage (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void SetStretchImage(Image* i) { this->Call(EeWonImageCall::SetStretchImage,(intptr_t)i); }
    void SetCenterImage(Image* i) { this->Call(EeWonImageCall::SetCenterImage,(intptr_t)i); }
