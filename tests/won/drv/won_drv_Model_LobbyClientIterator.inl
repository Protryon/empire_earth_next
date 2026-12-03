// the drivers' part cut from ee/wonapi/WONLobbyModelObj.h (R6 WON round 54): included there when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// Generic non-owning client iterator: 0x3a5f70..0x3a6140. It walks as the map's iterator walked: the next client
// after the last one returned.
class LobbyClientIterator {
public:
    LobbyClientIterator(LobbyClientList* inList) : mList(inList) { this->Rewind(); }
    bool HasMore() { return this->mList != NULL && this->mList->M(LobbyMC::ListIterHasMore, (intptr_t)&this->mItr) != 0; }
    LobbyClient* Next() { return this->mList != NULL ? (LobbyClient*)this->mList->M(LobbyMC::ListIterNext, (intptr_t)&this->mItr) : NULL; }
    void Rewind() { ee_won_model_cursor_reset(&this->mItr); }
private:
    LobbyClientList* mList;                 // NULL: no clients
    EeWonModelCursor mItr;
};
