// Frozen C++ LobbyLogicMgr and RustLogic for tests/won drivers (R6 WON round 56: the game's RustLogic is a
// Rust-made RcBoxed record in logicshell.rs). Included by WONLobbyLogic.h under EE_WON_DRIVER.
class RustLogic;
typedef RustLogic LobbyLogic;
class LobbyLogicMgr {
    intptr_t Call(EeWonLogicMgrCall c, intptr_t a = 0, intptr_t b = 0) { return WonRethrow(ee_won_logicmgr_call(this->mRust, c, a, b)); }
public:
    LobbyLogicMgr();
    ~LobbyLogicMgr();
    void AddLogic(LobbyLogic* l) { this->Call(EeWonLogicMgrCall::AddLogic, (intptr_t)l); }
    void Init(ComponentConfig* c) { this->Call(EeWonLogicMgrCall::Init, (intptr_t)c); }
    void Kill() { this->Call(EeWonLogicMgrCall::Kill); }
    #include EE_WON_DRV(Logic_LobbyLogicMgr)
    void DispatchTimerEvent() { this->Call(EeWonLogicMgrCall::DispatchTimerEvent); }
    void HandleComponentEvent(ComponentEvent* e);
    EeWonLogicMgr* mRust;
private:
    LobbyLogicMgr(const LobbyLogicMgr&);
    LobbyLogicMgr& operator=(const LobbyLogicMgr&);
};

class RustLogic : public RefCount {
public:
    typedef void* (*Maker)(RustLogic* inSelf);
    RustLogic(EeWonLogicShellKind inKind, Maker inMake);
    virtual ~RustLogic();
    void Kill();
    bool RemoveTrackedOp(AsyncOp* inOp) { return ee_won_op_tracker_remove(this->mTracker.p, inOp); }
    void KillHook() { this->V(EeWonLogicShellV::KillHook); }
    void InitComponent(ComponentConfig* inConfig) { WonRethrow(this->V(EeWonLogicShellV::InitComponent, (intptr_t)inConfig)); }
    void Reset() { this->V(EeWonLogicShellV::Reset); }
    void HandleControlEvent(int inControlId) { this->V(EeWonLogicShellV::HandleControlEvent, inControlId); }
    void HandleComponentEvent(ComponentEvent* inEvent);
    bool HostGame(LobbyGame* inGame) { return this->V(EeWonLogicShellV::HostGame, (intptr_t)inGame) != 0; }
    bool JoinGame(LobbyGame* inGame) { return this->V(EeWonLogicShellV::JoinGame, (intptr_t)inGame) != 0; }
    LobbyClient* GetMyClient() { return reinterpret_cast<LobbyClient*>(this->V(EeWonLogicShellV::GetMyClient)); }
    void SendToCaptain(const ByteBuffer* inBuffer) { this->VMessage(EeWonLogicShellV::SendToCaptain, inBuffer, NULL); }
    void BroadcastToGame(const ByteBuffer* inBuffer) { this->VMessage(EeWonLogicShellV::BroadcastToGame, inBuffer, NULL); }
    void SendToClient(LobbyClient* inClient, const ByteBuffer* inBuffer) { this->VMessage(EeWonLogicShellV::SendToClient, inBuffer, inClient); }
    void AdvertiseGame(LobbyGame* inGame) { this->V(EeWonLogicShellV::AdvertiseGame, (intptr_t)inGame); }
    void RemoveGameAdvertisement(LobbyGame* inGame) { this->V(EeWonLogicShellV::RemoveGameAdvertisement, (intptr_t)inGame); }
    void KickClient(LobbyClient* inClient, bool inBan) { this->V(EeWonLogicShellV::KickClient, (intptr_t)inClient, inBan); }
    void SetGameInProgress(bool inFlag) { this->V(EeWonLogicShellV::SetGameInProgress, inFlag); }
    void LeaveGame(LobbyGame* inGame) { this->V(EeWonLogicShellV::LeaveGame, (intptr_t)inGame); }
    void Suspend() { this->V(EeWonLogicShellV::Suspend); }
    void Resume();
    void Logout() { this->V(EeWonLogicShellV::Logout); }
    intptr_t V(EeWonLogicShellV inVirtual, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0);
    void VMessage(EeWonLogicShellV inVirtual, const ByteBuffer* inMessage, LobbyClient* inClient)
    { this->V(inVirtual, (intptr_t)inMessage, (intptr_t)inClient, inMessage != NULL ? (intptr_t)inMessage->data() : 0, inMessage != NULL ? (intptr_t)inMessage->length() : 0); }
    intptr_t Call(EeWonLogicCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0)
    { return ee_won_logic_call(static_cast<EeWonLogic*>(this->mRust), inCall, a, b, c); }
    intptr_t Call(EeWonRouteLogicCall inCall, intptr_t a = 0, intptr_t b = 0)
    { return ee_won_routelogic_call(static_cast<EeWonRouteLogic*>(this->mRust), inCall, a, b); }
    intptr_t Call(EeWonStagingCall inCall, void* a = NULL, void* b = NULL, intptr_t c = 0, intptr_t d = 0)
    { return ee_won_staging_call(static_cast<EeWonStaging*>(this->mRust), inCall, a, b, c, d); }
    intptr_t Call(EeWonLanCall inCall, void* a = NULL, void* b = NULL, intptr_t c = 0, intptr_t d = 0)
    { return ee_won_lan_call(static_cast<EeWonLan*>(this->mRust), inCall, a, b, c, d); }
    intptr_t Call(EeWonDlgLogicCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0, intptr_t e = 0)
    { return ee_won_dlglogic_call(static_cast<EeWonDlgLogic*>(this->mRust), inCall, a, b, c, d, e); }
    template <class C> void CallMessage(C inCall, const ByteBuffer* inMessage, LobbyClient* inClient)
    { this->Call(inCall, const_cast<ByteBuffer*>(inMessage), inClient, inMessage != NULL ? (intptr_t)inMessage->data() : 0, inMessage != NULL ? (intptr_t)inMessage->length() : 0); }
    template <class T> T* Slot(int inSlot) const { return static_cast<T*>(this->mSlot[inSlot].get()); }
    WonOpTracker mTracker;
    bool mKilled;
    EeWonLogicShellKind mKind;
    SmartPtr<RefCount> mSlot[3];
    std::string mText;
    SmartPtr<Component> mDialog[6];
    void* mRust;
};
typedef RustLogic NetLogic;
