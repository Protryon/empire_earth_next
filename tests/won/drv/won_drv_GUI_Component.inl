// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Component (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void Virtual08() { this->KCall(EeWonCompCall::SizeChanged); }
    void GetDesiredSize(int& w, int& h) { this->KCall(EeWonCompCall::DesiredSize,(intptr_t)&w,(intptr_t)&h); }
    void MouseEnter(int x, int y) { this->KCall(EeWonCompCall::MouseEnter,x,y); } // +0x24 (0x2f4cc0)
    void MouseDown(int x, int y, int b) { this->KCall(EeWonCompCall::MouseDown,x,y,b); }
    void MouseUp(int x, int y, int b) { this->KCall(EeWonCompCall::MouseUp,x,y,b); }
    void MouseMove(int x, int y) { this->KCall(EeWonCompCall::MouseMove,x,y); }
    void MouseDrag(int x, int y) { this->KCall(EeWonCompCall::MouseDrag,x,y); }
    void MouseHover(unsigned long d) { this->KCall(EeWonCompCall::MouseHover,(intptr_t)d); }
    void SetCursor(Cursor* c) { this->KCall(EeWonCompCall::SetCursor,(intptr_t)c); }
    void NotifyRootVisibility(bool v) { this->KCall(EeWonCompCall::NotifyRootVisibility,v); }
    bool TabFocus(bool f, bool i) { return this->KCall(EeWonCompCall::TabFocus,f,i)!=0; }
    void SetEnabled(bool e) { this->KCall(EeWonCompCall::SetEnabled,e); } // +0x90 (0x2f5610)
    bool Contains(int x,int y) { return this->KCall(EeWonCompCall::Contains,x,y)!=0; } // 0x2f5080: in parent coordinates
