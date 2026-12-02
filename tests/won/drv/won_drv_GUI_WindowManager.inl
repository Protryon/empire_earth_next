// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's WindowManager (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void GetSystemColorScheme() { ee_won_plat_wm_classic_colors((uint32_t*)this->mColorScheme->mColors); }
    void PaintAndComposite() { this->Call(EeWonPlatWmCall::PaintAndComposite); }
