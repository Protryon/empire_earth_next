// the members only the drivers use, cut from ee/wonapi/WONLobbyModel.h's LobbyFriend (R6 WON GUI round 40):
// included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void ClearLocation() { this->M(LobbyMC::FriendClearLocation); }
    void SetStatusFromClient(LobbyClient* inClient) { this->M(LobbyMC::FriendSetStatusFromClient, (intptr_t)inClient); }
    void StartLocate(unsigned long inTime) { this->M(LobbyMC::FriendStartLocate, (intptr_t)inTime); }
    void EndLocate(unsigned long inTime) { this->M(LobbyMC::FriendEndLocate, (intptr_t)inTime); }
    unsigned long GetUserId() { return (unsigned long)this->MGet(LobbyMF::FriendUserId); }
    unsigned char GetFlags() const { return (unsigned char)this->MGet(LobbyMF::FriendFlags); }
    void SetLocation(const IPAddr& inAddress, const GUIString& inLocation, int inFlags)
    {
        this->M(LobbyMC::FriendSetLocation, (intptr_t)inAddress.GetValue(), (intptr_t)inLocation.mData.get(), inFlags);
    }
