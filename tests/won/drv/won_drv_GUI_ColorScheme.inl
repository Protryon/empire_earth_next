// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's ColorScheme (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    DWORD GetStandardColor(int i) { return this->mColors[i]; }
    void SetStandardColor(int i,DWORD color) { this->mColors[i]=color; }
