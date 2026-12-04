// Frozen C++ model shell classes for tests/won drivers (R6 WON round 56: the game's model shells are Rust-made
// RcBoxedExtra records, modelobj.rs). Included by WONLobbyModelObj.h under EE_WON_DRIVER.
#include "rust/won_lobby/modelbuf.h"
class LobbyModelObject : public RefCount {
public:
    explicit LobbyModelObject(EeWonModelKind inKind);
    virtual ~LobbyModelObject();
    intptr_t MGet(LobbyMF inField) const { return ee_won_model_get(this->mModel, inField); }
    void MSet(LobbyMF inField, intptr_t inValue) { ee_won_model_set(this->mModel, inField, inValue); }
    intptr_t M(LobbyMC inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) const
    {
        return ee_won_model_call(this->mModel, inCall, a, b, c, (intptr_t)GetEmptyGUIStringData());
    }
    GUIString MText(LobbyMF inField) const { return GUIString((GUIStringData*)this->MGet(inField)); }
    void MSetText(LobbyMF inField, const GUIString& inText) { this->MSet(inField, (intptr_t)inText.mData.get()); }
    IPAddr MAddr(LobbyMF inField) const
    {
        return IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)this->MGet(inField)));
    }
    void MSetAddr(LobbyMF inField, const IPAddr& inAddr) { this->MSet(inField, (intptr_t)inAddr.GetValue()); }
    EeWonModel* mModel; // owned
};
inline intptr_t LobbyModelBuf(void* inObj, EeWonModelBufCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0)
{ return ee_won_modelbuf_game_call(inObj, inCall, a, b, c); }
inline ConstSmartPtr<ByteBuffer> LobbyAdoptBuffer(intptr_t inHeld)
{
    ConstSmartPtr<ByteBuffer> aBuffer(reinterpret_cast<ByteBuffer*>(inHeld));
    reinterpret_cast<ByteBuffer*>(inHeld)->Release();
    return aBuffer;
}
template <class T> SmartPtr<T> LobbyModelHeld(intptr_t inObj)
{
    SmartPtr<T> aPtr((T*)inObj);
    if (inObj != 0) ((T*)inObj)->Release();
    return aPtr;
}

class LobbyPlayer : public LobbyModelObject {
public:
    explicit LobbyPlayer(EeWonModelKind inKind = EeWonModelKind::Player) : LobbyModelObject(inKind) {}
    bool ReadFromBuffer(ReadBuffer& inBuffer) { return LobbyModelBuf(this, EeWonModelBufCall::PlayerReadFrom, (intptr_t)&inBuffer) != 0; }
    void WriteToBuffer(WriteBuffer& outBuffer) { LobbyModelBuf(this, EeWonModelBufCall::PlayerWriteTo, (intptr_t)&outBuffer); }
    static LobbyPlayer* CreatePlayer() { return new LobbyPlayer(EeWonModelKind::EePlayer); }
    bool GetReady() const { return this->MGet(LobbyMF::PlayerReady) != 0; }
    void SetPing(unsigned short inPing) { this->MSet(LobbyMF::PlayerPing, inPing); }
#include EE_WON_DRV(Model_LobbyPlayer)
};

class LobbyClient : public LobbyModelObject {
public:
    LobbyClient() : LobbyModelObject(EeWonModelKind::Client) {}
    void SetCaptain(bool inCaptain, bool inGame) { this->M(LobbyMC::ClientSetCaptain, inCaptain, inGame); }
    bool IsReady() { return this->M(LobbyMC::ClientIsReady) != 0; }
    unsigned long GetWONUserId() const { return (unsigned long)this->MGet(LobbyMF::ClientWonUserId); }
    void SetGroupId(unsigned short inId, bool inGame) { this->M(LobbyMC::ClientSetGroupId, inId, inGame); }
    bool IsIgnored() const { return this->MGet(LobbyMF::ClientIgnored) != 0; }
    bool IsBlocked() const { return this->MGet(LobbyMF::ClientBlocked) != 0; }
    GUIString GetName() const { return this->MText(LobbyMF::ClientName); }
    void SetName(const GUIString& inName) { this->MSetText(LobbyMF::ClientName, inName); }
    void SetBlocked(bool inBlocked) { this->MSet(LobbyMF::ClientBlocked, inBlocked); }
    void SetIgnored(bool inIgnored) { this->MSet(LobbyMF::ClientIgnored, inIgnored); }
    SmartPtr<LobbyPlayer> GetPlayer() const { return SmartPtr<LobbyPlayer>((LobbyPlayer*)this->MGet(LobbyMF::ClientPlayer)); }
#include EE_WON_DRV(Model_LobbyClient)
};

class LobbyClientList : public LobbyModelObject {
public:
    LobbyClientList() : LobbyModelObject(EeWonModelKind::ClientList) {}
    void Clear() { this->M(LobbyMC::ListClear); }
    void AddClient(LobbyClient* inClient) { this->M(LobbyMC::ListAdd, (intptr_t)inClient); }
    LobbyClient* FindClient(unsigned short inId) { return (LobbyClient*)this->M(LobbyMC::ListFind, inId); }
    SmartPtr<LobbyClient> RemoveClient(unsigned short inId) { return LobbyModelHeld<LobbyClient>(this->M(LobbyMC::ListRemove, inId)); }
    LobbyClient* FindClientByWONId(unsigned long inId) { return (LobbyClient*)this->M(LobbyMC::ListFindByWonId, (intptr_t)inId); }
    size_t GetCount() const { return (size_t)this->M(LobbyMC::ListCount); }
#include EE_WON_DRV(Model_LobbyClientList)
};

#include EE_WON_DRV(Model_LobbyClientIterator)

class LobbyGame : public LobbyModelObject {
public:
    ConstSmartPtr<ByteBuffer> GetJoinRequest() { return LobbyAdoptBuffer(LobbyModelBuf(this, EeWonModelBufCall::JoinRequest)); }
    bool AreAllReady() { return this->M(LobbyMC::GameAllReady) != 0; }
    ConstSmartPtr<ByteBuffer> GetJoinReply(ReadBuffer& inBuffer, LobbyClient* inClient)
    { return LobbyAdoptBuffer(LobbyModelBuf(this, EeWonModelBufCall::JoinReply, (intptr_t)&inBuffer, (intptr_t)inClient)); }
    short HandleJoinReply(ReadBuffer& inBuffer) { return (short)LobbyModelBuf(this, EeWonModelBufCall::HandleJoinReply, (intptr_t)&inBuffer); }
    GUIString GetStatusString(short inStatus)
    {
        GUIStringData* aData = (GUIStringData*)LobbyModelBuf(this, EeWonModelBufCall::StatusString, inStatus);
        GUIString aText(aData);
        aData->Release();
        return aText;
    }
    LobbyGame(EeWonEeGameHostFn inEEHost = NULL)
        : LobbyModelObject(EeWonModelKind::Game), mEE(inEEHost ? ee_won_eegame_new_model(this, inEEHost) : NULL) {}
    ~LobbyGame() { ee_won_eegame_free(this->mEE); }
    EeWonEeGame* mEE;
    intptr_t EE(EeWonEeGameCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0)
    { return ee_won_eegame_call(this->mEE, inCall, a, b, c, d); }
    void SetName(const GUIString& inName) { this->MSetText(LobbyMF::GameName, inName); }
    void SetAddress(const IPAddr& inAddress) { this->MSetAddr(LobbyMF::GameAddress, inAddress); }
    LobbyClient* FindClient(unsigned short inId) { return (LobbyClient*)this->M(LobbyMC::GameFindClient, inId); }
    bool MatchesRoomSpec(long inFlags) { return this->M(LobbyMC::GameMatchesRoomSpec, inFlags) != 0; }
    void WriteDetails(WriteBuffer& outBuffer) { if (this->mEE) this->EE(EeWonEeGameCall::WriteDetailsHook, (intptr_t)&outBuffer); }
    void HandleGameMessage(unsigned char inType, ReadBuffer& inBuffer, LobbyClient* inFrom)
    { if (this->mEE) WonRethrow(this->EE(EeWonEeGameCall::HandleGameMessageHook, inType, (intptr_t)&inBuffer, (intptr_t)inFrom)); }
    void WriteSummary(WriteBuffer& outBuffer) { LobbyModelBuf(this, EeWonModelBufCall::WriteSummary, (intptr_t)&outBuffer); }
    bool ReadSummary(ReadBuffer& inBuffer) { return LobbyModelBuf(this, EeWonModelBufCall::ReadSummary, (intptr_t)&inBuffer) != 0; }
    void RemoveClient(LobbyClient* inClient) { this->M(LobbyMC::GameRemoveClient, (intptr_t)inClient); }
    bool ReadDetails(ReadBuffer& inBuffer) { return LobbyModelBuf(this, EeWonModelBufCall::ReadDetails, (intptr_t)&inBuffer) != 0; }
    void SetPing(unsigned short inPing) { this->MSet(LobbyMF::GamePing, inPing); }
    static LobbyGame* CreateGame(LobbyGameType inType);
    unsigned short GetGroupId() const { return (unsigned short)this->MGet(LobbyMF::GameGroupId); }
    GUIString GetName() const { return this->MText(LobbyMF::GameName); }
    GUIString GetPassword() const { return this->MText(LobbyMF::GamePassword); }
    IPAddr GetAddress() const { return this->MAddr(LobbyMF::GameAddress); }
    SmartPtr<LobbyClientList> GetClients() const { return SmartPtr<LobbyClientList>((LobbyClientList*)this->MGet(LobbyMF::GameClients)); }
    unsigned short GetCaptainId() const { return (unsigned short)this->MGet(LobbyMF::GameCaptainId); }
    void SetGameType(long inType) { this->MSet(LobbyMF::GameType, inType); }
    void SetGroupId(unsigned short inId) { this->MSet(LobbyMF::GameGroupId, inId); }
    bool GetIsHost() const { return this->MGet(LobbyMF::GameIsHost) != 0; }
#include EE_WON_DRV(Model_LobbyGame)
};
static_assert(offsetof(LobbyModelObject, mModel) == 2 * sizeof(void*), "modelobj.rs SHELL_MODEL");
static_assert(offsetof(LobbyGame, mEE) == 3 * sizeof(void*), "modelobj.rs shell_ee");
