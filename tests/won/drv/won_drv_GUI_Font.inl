// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Font (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    int GetStyle() { return this->mDescriptor.mStyle; }
    int GetCharacterWidth(int inChar) { return ee_won_plat_font_char_width(this->mRust, inChar); }
    int GetAscent() { return ee_won_plat_font_metric(this->mRust, 1); }
    int GetDescent() { return ee_won_plat_font_metric(this->mRust, 2); }
    int GetSize() { return this->mDescriptor.mSize; }
