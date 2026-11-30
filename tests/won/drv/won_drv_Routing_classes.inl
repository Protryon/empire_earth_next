// the classes only the drivers use, cut whole from ee/wonapi/WONRouting.h in R6 WON lobby and network round 45 (no
// game user): included after RoutingConnection when EE_WON_DRIVER is defined
// A request helper's values in parameter order: numbers, texts (UTF-16), data types, a buffer (or none), recipients
class RoutingRequestValues {
public:
    #include EE_WON_DRV(Routing_RoutingRequestValues) // the drivers' members
    // the values are a Rust builder's (rust/crates/ee_won_net/src/routereq.rs, R6 WON round 34)
    RoutingRequestValues() : mReq(ee_won_routereq_new()) {}
    ~RoutingRequestValues() { ee_won_routereq_free(this->mReq); }
    RoutingRequestValues& N(long long inNum) { return this->Add(inNum, NULL, 0); }
    RoutingRequestValues& W(const std::wstring& inText)
    { ee_won_routereq_wide(this->mReq, inText.data(), sizeof(wchar_t), inText.length()); return *this; }
    RoutingRequestValues& S(const std::string& inBytes) { return this->Add(0, inBytes.data(), inBytes.size()); }
    RoutingRequestValues& D(const ByteBuffer* inData)
    { return inData == NULL ? this->Add(0, NULL, 0) : this->Add(1, inData->data(), inData->length()); }
    RoutingRequestValues& L(const std::list<unsigned short>& inIds)
    { ee_won_routereq_ids(this->mReq, std::vector<uint16_t>(inIds.begin(), inIds.end()).data(), inIds.size()); return *this; }
    void Run(RefCount* inConn, int inKind, CompletionBase<AsyncOpPtr>* inCompletion)
    { ee_won_routereq_run(this->mReq, inConn, inKind, static_cast<RefCount*>(inCompletion)); }
private:
    RoutingRequestValues(const RoutingRequestValues&);
    RoutingRequestValues& operator=(const RoutingRequestValues&);
    RoutingRequestValues& Add(long long inNum, const void* inBytes, size_t inLength)
    { ee_won_routereq_add(this->mReq, inNum, static_cast<const uint8_t*>(inBytes), inLength); return *this; }
    EeWonRouteReq* mReq; // owned
};
// The client, group and member model, the ignore list, the chat commands and the snapshots are a Rust object since
// net round 17 (rust/crates/ee_won_net/src/smartroute.rs EeWonSmartRoute: the maps +0x1c0..0x1d7, the iterators, the
// default group, this client's record, id and async flags, the command table and settings, the last input's state,
// the handled records, the ignore set and its file; RoutingOpCompleteHook 2c0be0's steps, HandleInput, FindClient
// 2c35a0, IgnoreClient 2c37d0, LoadIgnoreSet 2c3110, SaveIgnoreSet 2c3460 and the copies). The class hands each
// finished op's fields in and sends the request a chat input makes; its readers read the model's records over the
// C ABI (ee_won_smart_get, ee_won_smart_find; SmartRoutingConnection.cpp's copies are gone since R6 WONLobby round 12)
#define EE_WON_SMART_ROUTE_RUST 1 // the model is a Rust object (won_smartroute_test reads it so)
class SmartRoutingConnection : public RoutingConnection {
public:
    // (the SDK's MatchResult and InputCommand enums name the model's numbers, smartroute.rs; no game code names
    // one: the drivers' are tests/won/won_net37_orig.h)
    // 2bfb00 (the 0x258 allocation is this class): the ignore file under the WON directory, the default chat commands
    SmartRoutingConnection() : mModel(ee_won_smart_new_default(sizeof(wchar_t))) {}
    // 2c4120: this client's id and record forgotten, then the routing connection closed
    virtual void CloseHook() { ee_won_smart_close_hook(this->mModel, this->GetDataLock(), this->GetRouteObject()); }
    // 2c0be0: the maps updated from a finished op by its type; a chat, invitation or join attempt from an ignored
    // client loses its completion
    virtual void RoutingOpCompleteHook(RoutingOp* inOp)
    { ee_won_smart_routeop_hook(this->mModel, this->GetDataLock(), inOp->mRust, static_cast<RefCount*>(inOp)); }
    #include EE_WON_DRV(Routing_SmartRoutingConnection) // the drivers' members
    EeWonSmartRoute* mModel; // owned
protected:
    virtual ~SmartRoutingConnection() { ee_won_smart_free(this->mModel); }
};

