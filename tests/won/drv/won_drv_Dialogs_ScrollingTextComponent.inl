// the members only the drivers use, cut from ee/wonapi/WONLobbyDialogs.h's ScrollingTextComponent (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void Start() { this->SCall(EeWonScrollTextCall::Start); }
    void Stop() { this->SCall(EeWonScrollTextCall::Stop); }
    void AddLine(const GUIString& inText, unsigned long inColor)
    {
        this->SCall(EeWonScrollTextCall::AddLine, (intptr_t)&inText, (intptr_t)(uint32_t)inColor);
    }
