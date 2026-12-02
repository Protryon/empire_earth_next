// the members only the drivers use, cut from ee/wonapi/WONLobbyModelObj.h's LobbyGame (R6 WON GUI round 40):
// included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    bool IsSameGame(LobbyGame* inOther) { return this->M(LobbyMC::GameIsSameGame, (intptr_t)inOther) != 0; }
    void ReadGroup(LobbyGroup* inGroup) { this->M(LobbyMC::GameReadGroup, (intptr_t)inGroup); }
    void HandleHostGame(LobbyClient* inClient) { this->M(LobbyMC::GameHandleHost, (intptr_t)inClient); }
    short GetJoinStatus() { return (short)this->M(LobbyMC::GameJoinStatus); }
    void SetMaxPlayers(long inSlots) { this->MSet(LobbyMF::GameOpenSlots, inSlots); }
    long GetSkill() const { return (long)this->MGet(LobbyMF::GameSkill); }
    bool GetAskToJoin() const { return this->MGet(LobbyMF::GameAskToJoin) != 0; }
    bool IsFull() { return this->M(LobbyMC::GameIsFull) != 0; }
    bool IsInProgress() const { return this->MGet(LobbyMF::GameInProgress) != 0; }
    long GetMaxPlayers() { return (long)this->MGet(LobbyMF::GameOpenSlots); }
    unsigned short GetPing() { return (unsigned short)this->MGet(LobbyMF::GamePing); }
    bool GetInviteOnly() const { return this->MGet(LobbyMF::GameInviteOnly) != 0; }
    void SetPassword(const GUIString& inPassword) { this->MSetText(LobbyMF::GamePassword, inPassword); }
    bool GetHasPassword() const { return this->MGet(LobbyMF::GameHasPassword) != 0; }
    long GetNumPlayers() { return (long)this->MGet(LobbyMF::GameNumPlayers); }
    short HandleJoinRequest(ReadBuffer& inBuffer, LobbyClient* inClient, WriteBuffer& outBuffer)
    { return (short)LobbyModelBuf(this, EeWonModelBufCall::HandleJoinRequest, (intptr_t)&inBuffer, (intptr_t)inClient, (intptr_t)&outBuffer); }
