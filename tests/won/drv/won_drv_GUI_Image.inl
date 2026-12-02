// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Image (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void DrawEntire(DisplayContext* c,int x,int y) { this->Draw(c,x,y,0,0,this->GetWidth(),this->GetHeight()); }
    Graphics& GetGraphics() { return *(Graphics*)this->Call(EeWonImageCall::Graphics); }
    uint32_t* GetPixels() { return (uint32_t*)this->Get(EeWonImageField::Pixels); }
    int GetPitchPixels() { return (int)this->Get(EeWonImageField::PitchPixels); }
    void SetDoTransparency(bool v) { this->Call(EeWonImageCall::SetTransparency,v); }
