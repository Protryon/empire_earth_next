// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Window (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    int GetStyle() const { return (int)this->WField(EeWonWinField::Style); }
    bool CanClose() { return this->WCall(EeWonWinCall::CanClose) != 0; } //32ab80
    void TimerEvent(DWORD e) { this->Rust(EeWonPlatWinCall::Timer, e); }
    void GetRect(WONRectangle& r, bool inClientArea) { this->Rust(EeWonPlatWinCall::GetRect, (intptr_t)&r, inClientArea); }
    bool PlatformIsVisible() { return this->Rust(EeWonPlatWinCall::IsVisible) != 0; }
    void ClosePopup(Component* c) { this->mManager->EndPopup(c); }
