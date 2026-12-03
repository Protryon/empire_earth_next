// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's WrappedText (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    static WrappedText* New() { return (WrappedText*)ee_won_wrapt_new(); } //34a7e0
    void SetText(const GUIString& t) { this->W(EeWonWbText::SetText, (intptr_t)&t); } //34acc0
    void SetWrap(bool w) { this->W(EeWonWbText::SetWrap, w); } //34ad20
