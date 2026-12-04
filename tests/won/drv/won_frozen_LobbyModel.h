// Frozen C++ model classes for tests/won drivers (R6 WON round 56). Included by WONLobbyModel.h under EE_WON_DRIVER.
class LobbyFriend : public LobbyModelObject {
public:
    LobbyFriend(const GUIString& inName, unsigned long inUserId) : LobbyModelObject(EeWonModelKind::Friend)
    {
        this->MSetText(LobbyMF::FriendName, inName);
        this->MSet(LobbyMF::FriendUserId, (intptr_t)inUserId);
    }
    GUIString GetName() const { return this->MText(LobbyMF::FriendName); }
    IPAddr GetAddress() const { return this->MAddr(LobbyMF::FriendAddress); }
#include EE_WON_DRV(Model_LobbyFriend)
};

class LobbyGroup : public LobbyModelObject {
public:
    LobbyGroup() : LobbyModelObject(EeWonModelKind::Group) {}
    void AddClient(LobbyClient* inClient, unsigned char inFlags) { this->M(LobbyMC::GroupAdd, (intptr_t)inClient, inFlags); }
    SmartPtr<LobbyClient> RemoveClient(unsigned short inId) { return LobbyModelHeld<LobbyClient>(this->M(LobbyMC::GroupRemove, inId)); }
    LobbyClient* SetCaptain(unsigned short inId, LobbyClient** outOld) { return (LobbyClient*)this->M(LobbyMC::GroupSetCaptain, inId, (intptr_t)outOld); }
    LobbyClient* FindClient(unsigned short inId) { return (LobbyClient*)this->M(LobbyMC::GroupFind, inId); }
    unsigned short GetId() { return (unsigned short)this->MGet(LobbyMF::GroupId); }
    GUIString GetName() const { return this->MText(LobbyMF::GroupName); }
    unsigned short GetCaptainId() const { return (unsigned short)this->MGet(LobbyMF::GroupCaptainId); }
    SmartPtr<LobbyClientList> GetClients() const { return SmartPtr<LobbyClientList>((LobbyClientList*)this->MGet(LobbyMF::GroupClients)); }
#include EE_WON_DRV(Model_LobbyGroup)
};

class LobbyServer : public LobbyModelObject {
public:
    LobbyServer() : LobbyModelObject(EeWonModelKind::Server) {}
    SmartPtr<LobbyClient> RemoveClient(unsigned short inId) { return LobbyModelHeld<LobbyClient>(this->M(LobbyMC::ServerRemoveClient, inId)); }
    LobbyClient* FindClientByWONId(unsigned long inId) { return (LobbyClient*)this->M(LobbyMC::ServerFindByWonId, (intptr_t)inId); }
    LobbyClient* GetMyClient() { return (LobbyClient*)this->M(LobbyMC::ServerMyClient); }
    unsigned short GetMyClientId() const { return (unsigned short)this->MGet(LobbyMF::ServerMyClientId); }
    GUIString GetName() const { return this->MText(LobbyMF::ServerName); }
    IPAddr GetAddress() const { return this->MAddr(LobbyMF::ServerAddress); }
    SmartPtr<LobbyClientList> GetClients() const { return SmartPtr<LobbyClientList>((LobbyClientList*)this->MGet(LobbyMF::ServerClients)); }
#include EE_WON_DRV(Model_LobbyServer)
};

class LobbyServerList : public LobbyModelObject {
public:
    LobbyServerList() : LobbyModelObject(EeWonModelKind::ServerList) {}
    void UpdateFromDirectory(const EeWonDirList* inEntities) { ee_won_lobby_dir_update(this, inEntities, NULL); }
    LobbyServer* FindServer(const IPAddr& inAddress) { return (LobbyServer*)this->M(LobbyMC::ServerListFind, (intptr_t)inAddress.GetValue()); }
    size_t GetCount() const { return (size_t)this->M(LobbyMC::ServerListCount); }
    bool IsEmpty() const { return this->GetCount() == 0; }
    IPAddr AddressAt(size_t i) const
    {
        return IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)this->M(LobbyMC::ServerListAddressAt, (intptr_t)i)));
    }
};

class LobbyGameList : public LobbyModelObject {
public:
    LobbyGameList(int inType) : LobbyModelObject(EeWonModelKind::GameList) { this->MSet(LobbyMF::GameListType, inType); }
    void Clear() { this->M(LobbyMC::GameListClear); }
    void Rewind() { this->M(LobbyMC::GameListRewind); }
    bool IsEmpty() { return this->M(LobbyMC::GameListIsEmpty) != 0; }
    long GetType() const { return (long)this->MGet(LobbyMF::GameListType); }
#include EE_WON_DRV(Model_LobbyGameList)
};
