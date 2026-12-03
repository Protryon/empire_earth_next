// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Graphics (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    DWORD GetStandardColor(int i) { return this->GCall(EeWonGfxCall::StandardColor, i); }
    void SetSysColor(int i) { this->GCall(EeWonGfxCall::SetSysColor, i); }
    void Translate(int dx, int dy) { this->GCall(EeWonGfxCall::Translate, dx, dy); }
    void DrawImage(Image* i, int x, int y) { this->GCall(EeWonGfxCall::DrawImage, x, y, 0, 0, 0, 0, 0, i); }
    void DrawImage(Image* i, int x, int y, int l, int t, int w, int h) { this->GCall(EeWonGfxCall::DrawImagePart, x, y, l, t, w, h, 0, i); }
    void DrawLine(int x1, int y1, int x2, int y2) { this->GCall(EeWonGfxCall::DrawLine, x1, y1, x2, y2); }
    void DrawRect(int x, int y, int w, int h) { this->GCall(EeWonGfxCall::DrawRect, x, y, w, h); }
    void FillRect(int x, int y, int w, int h) { this->GCall(EeWonGfxCall::FillRect, x, y, w, h); }
    void FillRectBlend(int x, int y, int w, int h, int n) { this->GCall(EeWonGfxCall::FillRectBlend, x, y, w, h, n); }
    void PushClipRect(int x, int y, int w, int h) { this->GCall(EeWonGfxCall::PushClip, x, y, w, h); }
    void PopClipRect() { this->GCall(EeWonGfxCall::PopClip); }
    void SetColor(DWORD c) { this->GCall(EeWonGfxCall::SetColor, (int)c); } //326ce0
    void DrawString(const GUIString& s, int x, int y) { this->GCall(EeWonGfxCall::DrawString, x, y, s.length(), 0, 0, 0, 0, &s); }
    void DrawString(const GUIString& s, unsigned short o, unsigned short n, int x, int y) { this->GCall(EeWonGfxCall::DrawStringPart, o, n, x, y, 0, 0, 0, &s); }
    void SetFont(Font* f) { ee_won_graphics_set_font(this->Rec(), f); }
    Font* GetFont() const { return (Font*)this->mG.font; }
    EeWonGraphics* Rec() { return &this->mG; }
