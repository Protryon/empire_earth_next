// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's WindowManager (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void GetSystemColorScheme() { ee_won_plat_wm_classic_colors((uint32_t*)this->mColorScheme->mColors); }
    void PaintAndComposite() { this->Call(EeWonPlatWmCall::PaintAndComposite); }
    void SetSurfaceSize(int w, int h) { this->Call(EeWonPlatWmCall::SetSurfaceSize, w, h); }
    void UnlockFrame() { this->Call(EeWonPlatWmCall::UnlockFrame); }
    void SetDirty() { this->Call(EeWonPlatWmCall::SetDirty); }
    void ProcessEvents() { this->WmCall(EeWonWmCall::ProcessEvents); } //32f760
    SmartPtr<Image> DecodeDelayImage(const char* p)
    { SmartPtr<Image> i; i.mPtr = (Image*)this->WmCall(EeWonWmCall::DecodeDelayImage, (intptr_t)p, (intptr_t)strlen(p)); return i; } //32ccf0
    SmartPtr<RawImage> DecodeImageRaw(const char* p)
    { SmartPtr<RawImage> i; i.mPtr = (RawImage*)this->WmCall(EeWonWmCall::DecodeImageRaw, (intptr_t)p, (intptr_t)strlen(p)); return i; } //32d160
    void CloseAllWindows() { this->WmCall(EeWonWmCall::CloseAllWindows); }
    void ExitMessageLoop() { this->WmCall(EeWonWmCall::ExitMessageLoop); } //32ddf0
    void EndPopup(Component* c) { this->WmCall(EeWonWmCall::EndPopup, (intptr_t)c); } //32e4d0
    int MessageLoop() { return (int)this->WmCall(EeWonWmCall::MessageLoop); } //32e7d0
    void DeliverEvent(WindowEventBase* e) { this->WmCall(EeWonWmCall::DeliverEvent, (intptr_t)e); } //32ef20
    void SubscribeToBroadcast(Component* c, bool s) { this->WmCall(EeWonWmCall::SubscribeToBroadcast, (intptr_t)c, s ? 1 : 0); } //32f3f0
    void SetPopupsInOwnWindow(bool inOwn) { this->WmSet(EeWonWmField::OwnWindow, inOwn ? 1 : 0); }
    void WmSet(EeWonWmField f, intptr_t v) { this->WmCall(EeWonWmCall::SetField, (intptr_t)f, v); }
