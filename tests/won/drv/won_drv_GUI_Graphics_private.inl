// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Graphics (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    DWORD GCall(EeWonGfxCall c, int a = 0, int b = 0, int cc = 0, int d = 0, int e = 0, int f = 0, int g = 0, const void* p = NULL)
    { return ee_won_graphics_call(this->Rec(), c, a, b, cc, d, e, f, g, p); }
