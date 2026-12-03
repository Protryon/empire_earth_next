// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's SelectionColor (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    unsigned long GetBackgroundColor(Graphics&) const { return this->background; } //349500 (the graphics unused)
    unsigned long GetForegroundColor(Graphics&, unsigned long o) const { return ee_won_gui_sel_foreground(this->background, this->foreground, this->mode, (uint32_t)o); }
