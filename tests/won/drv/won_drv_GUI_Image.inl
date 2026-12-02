// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Image (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void DrawEntire(DisplayContext* c,int x,int y) { this->Draw(c,x,y,0,0,this->GetWidth(),this->GetHeight()); }
    Graphics& GetGraphics() { return *(Graphics*)this->Call(EeWonImageCall::Graphics); }
    uint32_t* GetPixels() { return (uint32_t*)this->Get(EeWonImageField::Pixels); }
    int GetPitchPixels() { return (int)this->Get(EeWonImageField::PitchPixels); }
    void SetDoTransparency(bool v) { this->Call(EeWonImageCall::SetTransparency,v); }
    void Draw(DisplayContext* c,int x,int y,int l,int t,int w,int h) { ee_won_image_draw(this->mRust,(intptr_t)c,x,y,l,t,w,h); }
    int GetPixelWidth() { return (int)this->Get(EeWonImageField::PixelWidth); }
    int GetPixelHeight() { return (int)this->Get(EeWonImageField::PixelHeight); }
    float GetScale() const { uint32_t s=(uint32_t)this->Get(EeWonImageField::Scale); float f; memcpy(&f,&s,4); return f; }
    EeWonSurface* GetSurface() { return (EeWonSurface*)this->Get(EeWonImageField::Surface); }
