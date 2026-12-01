// UDPManagerSendRecvOp's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
void SetMsgTimeout(DWORD theTimeout) { ee_won_udpsendrecvop_set_timeout(this->mUdp, static_cast<uint32_t>(theTimeout)); }
void SetNumRetransmits(int theNum) { ee_won_udpsendrecvop_set_retry_limit(this->mUdp, theNum); }
// the request datagram
void SetOutgoing(const ByteBuffer* theMsg)
{ ee_won_udpsendrecvop_set_outgoing(this->mUdp, const_cast<RefCount*>(static_cast<const RefCount*>(theMsg))); }
const ByteBuffer* GetOutgoing() const
{ return static_cast<const ByteBuffer*>(static_cast<RefCount*>(ee_won_udpsendrecvop_outgoing(this->mUdp))); }
int GetAttemptCount() const { return ee_won_udpsendrecvop_attempts(this->mUdp); }
int GetNumRetransmits() const { return ee_won_udpsendrecvop_retry_limit(this->mUdp); }
unsigned long GetMsgTimeout() const { return ee_won_udpsendrecvop_timeout(this->mUdp); }
// (R6 WON round 39)
void SetUDPManager(UDPManager* theManager) { ee_won_udpsendrecvop_set_manager(this->mUdp, static_cast<RefCount*>(theManager)); }
// the reply wait
UDPManagerRecvOp* GetRecvOp() const
{ return static_cast<UDPManagerRecvOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(ee_won_udpsendrecvop_recv_op(this->mUdp)))); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
void SetDestAddr(const IPAddr& theAddr) { ee_won_udpsendrecvop_set_address(this->mUdp, theAddr.GetValue()); }
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    virtual void RunHook() { ee_won_udpsendrecvop_run(this->mUdp); }
    virtual void CleanupHook() { ee_won_udpsendrecvop_cleanup(this->mUdp); }
// the reply check only the drivers' subclasses override (R6 WON lobby and network round 45: the game's requests
// are checked by their Rust bodies)
    // the reply wait's check: the request's virtual CheckResponse (cppcore.rs gives a wait this function)
    static WONStatus StaticCheckResponse(ReadBuffer& inMessage, void* inParam)
    { return static_cast<UDPManagerSendRecvOp*>(inParam)->CheckResponse(inMessage); }
    virtual WONStatus CheckResponse(ReadBuffer&) { return 0; } //2ad870: any response (folded with others)
