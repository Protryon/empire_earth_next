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
