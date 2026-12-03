// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's Container (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    unsigned char GetNextFocusId() { return (unsigned char)this->CCall(EeWonCtCall::NextFocusId); }
    Component* NextChild(Component* c,bool f,bool w) { return (Component*)this->CCall(EeWonCtCall::NextChild,(intptr_t)c,f,w); }
    void ChildStateChanged(Component* c) { this->KCall(EeWonCompCall::ChildStateChanged,(intptr_t)c); }
    bool ChildInvalidated(Component* c) { return this->KCall(EeWonCompCall::ChildInvalidated,(intptr_t)c)!=0; }
    void AddChild(Component* c) { this->CCall(EeWonCtCall::AddChild,(intptr_t)c); }
    static intptr_t ObjectOf(Component* c) { return c != NULL ? (intptr_t)c->mCt : 0; }
