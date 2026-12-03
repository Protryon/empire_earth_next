// the members only the drivers use, cut from ee/wonapi/WONLobbyStretchImage.h's StretchImage (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void SetImage(RawImage* i) { this->Call(EeWonImageCall::StretchSetImage,(intptr_t)i); } // the cache not marked
    void CopyAttributes(StretchImage* f) { this->Call(EeWonImageCall::StretchCopy,(intptr_t)f); } // and the size
    void SetTile(bool h,bool v) { this->Call(EeWonImageCall::StretchSetTile,h,v); }
    void SetSkipCenter(bool b) { this->Call(EeWonImageCall::StretchSetSkip,b); }
    void SetBorders(int l,int t,int r,int b) { this->Call(EeWonImageCall::StretchSetBorders,l,t,r,b); }
